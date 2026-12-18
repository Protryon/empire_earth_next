//! TEST ONLY notes around the unit classes' bodies (UCBD; the units' lane, round 10): each `ee_units_ucn_*` is an
//! `EEUnitClass` member's (or a building helper's) note and its body, the words in the order the C++ wrapper wrote
//! them (ee/EEUnitClassKinds.h `EEUCNote` until this round): the inputs, the body's call, the outputs. The note
//! builder is ucbd_note.rs's [`Note`]; each phase borrows the issuing world.

use super::{
    cls_host::{ClsGame, TransportView},
    cls_transport::{self as tr, Cls},
    unit_queries::UnitQueries,
};
use crate::units::ucbd_note::Note;
use crate::world::game_hooks::GameWorld;

/// UCBD wire IDs. Preserve these discriminants across capture versions.
#[repr(u32)]
enum CaptureTag {
    CanUnloadAt = 2,
    FindRendezvousTiles = 4,
    FindUnloadTiles = 5,
    FilterLoadable = 6,
    HasArrived = 7,
    CanLoad = 8,
    CanUnloadNear = 9,
    HasRoom = 10,
    GetHeightAt = 11,
    GetNextFlightState = 12,
    ApproachCarrier = 13,
    TakeOffFromCarrier = 14,
    ApproachRunway = 15,
    TakeOffFromRunway = 16,
    IsBombOnTarget = 17,
    IsAwayFromGoal = 18,
    LandableReturnToAirport = 19,
    RouteDockWaypoint = 20,
    FacingQuarter = 21,
    NavyYardFacing = 22,
    DockFacing = 23,
    TurnGatePart = 24,
    DoesWallGateFit = 25,
    AreTilesLevel = 26,
    AreEnemiesNear = 27,
    IsPasserNear = 28,
    GatePart = 29,
    SelectUnitToRelease = 30,
    GetSurroundingTiles = 31,
    FindBoardingLocation = 32,
    GetWallGateTiles = 33,
    FindNearestTargetBuilding = 35,
    FindResourceOfKind = 41,
    FindStorage = 43,
    HasGatherPoint = 45,
}

fn note(world: &crate::World, kind: CaptureTag) -> Note {
    Note::for_session(kind as u32, &world.unit_diagnostics, &world.shared.recording)
}

/// Take the operands and capture inputs from the same world generation.
fn prepare<R>(
    owner: &dyn GameWorld,
    kind: CaptureTag,
    read: impl FnOnce(&mut Note, &crate::World) -> R,
    sim_world: &crate::World,
) -> (Note, R) {
    use super::uc_body::UcHost;
    super::uc_body::game::Game::for_owner(owner).map_records(
        |world| {
            let mut n = note(world, kind);
            let value = read(&mut n, world);
            (n, value)
        },
        sim_world,
    )
}

fn begin(
    owner: &dyn GameWorld,
    kind: CaptureTag,
    inputs: impl FnOnce(&mut Note, &crate::World),
    sim_world: &crate::World,
) -> Note {
    prepare(
        owner,
        kind,
        |n, w| {
            if n.is_on() {
                inputs(n, w)
            }
        },
        sim_world,
    )
    .0
}

/// Record the inputs and plan the first transport step in the same map view.
/// Release it before pathfinding, moving cargo or checking a line.
fn transport_input<R>(
    owner: &dyn GameWorld,
    kind: CaptureTag,
    class: u64,
    inputs: impl FnOnce(&mut Note, &crate::World),
    body: impl FnOnce(&mut TransportView<'_>, Cls) -> R,
    sim_world: &crate::World,
) -> (Note, R) {
    prepare(
        owner,
        kind,
        |n, w| {
            if n.is_on() {
                inputs(n, w);
            }
            let mut map = TransportView::new(w, sim_world);
            let cls = map.class(class);
            body(&mut map, cls)
        },
        sim_world,
    )
}

enum ResultNote {
    State(u64),
    Takeoff(u64),
}

impl ResultNote {
    fn commit(self, owner: &dyn GameWorld, mut n: Note, sim_world: &crate::World) {
        if n.is_on() {
            let unit = match self {
                Self::State(unit) | Self::Takeoff(unit) => unit,
            };
            UnitQueries { unit, class: 0 }.inspect_target_for(
                owner,
                |target| {
                    let w = target.world;
                    match self {
                        Self::State(unit) => {
                            n.s(w, unit);
                        }
                        Self::Takeoff(unit) => {
                            let scale = target.view().map_or(0.0, |u| u.model_scale());
                            n.s(w, unit).f(scale);
                        }
                    }
                },
                sim_world,
            );
        }
        n.commit();
    }
}

use crate::units::uck_kinds as k;

// ---- EEUnitClassKinds.cpp's dispatchers

/// `CanUnloadAt` (note 2).
pub fn ee_units_ucn_can_unload_at(
    owner: &dyn GameWorld,
    class: u64,
    transport: u64,
    x: i32,
    y: i32,
    sim_world: &crate::World,
) -> bool {
    let (mut n, r) = prepare(
        owner,
        CaptureTag::CanUnloadAt,
        |n, w| {
            if n.is_on() {
                n.c(w, class).u(w, transport).i(i64::from(x)).i(i64::from(y));
            }
            let mut view = TransportView::new(w, sim_world);
            let cls = view.class(class);
            tr::can_unload_at(&mut view, cls, transport, x, y, sim_world)
        },
        sim_world,
    );
    n.i(i64::from(r));
    n.commit();
    r
}

/// `FilterLoadable` does not invoke gameplay. Capture both lists before
/// and after filtering while the same transport and map are borrowed.
pub(crate) fn filter_loadable_list(
    world: &crate::World,
    class: u64,
    units: &mut Vec<u64>,
    transport: u64,
    rejected: &mut Vec<u64>,
) -> Note {
    let mut n = note(world, CaptureTag::FilterLoadable);
    filter_in(&mut n, world, class, units, transport, rejected);
    n
}

/// Filtering is read-only. Resolve both sides of the command and its
/// capture against one registry generation, including missing IDs.
pub(super) fn filter_order(
    owner: &dyn GameWorld,
    carrier: u32,
    ids: &[u32],
    sim_world: &crate::World,
) -> (Vec<u32>, Vec<u32>) {
    let (n, result) = prepare(
        owner,
        CaptureTag::FilterLoadable,
        |n, w| {
            let mut kept = super::uh_body::units_in(w, ids);
            let target = UnitQueries::order(carrier).resolve(w);
            let class =
                target.unit().and_then(|u| w.class(u.unit.mUnitClass?)).map_or(0, super::cu_cargo::transport_handle);
            let mut rejected = Vec::new();
            filter_in(n, w, class, &mut kept, target.handle, &mut rejected);
            (super::uh_body::ids_of(w, &kept), super::uh_body::ids_of(w, &rejected))
        },
        sim_world,
    );
    n.commit();
    result
}

fn filter_in(
    n: &mut Note,
    w: &crate::World,
    class: u64,
    units: &mut Vec<u64>,
    transport: u64,
    rejected: &mut Vec<u64>,
) {
    if n.is_on() {
        n.c(w, class).ul(w, units).u(w, transport).ul(w, rejected);
    }
    let mut view = TransportView::new(w, w);
    let cls = view.class(class);
    tr::filter_loadable(&mut view, cls, units, transport, rejected, w);
    if n.is_on() {
        n.ul(w, units).ul(w, rejected);
    }
}

/// `FindBoardingLocation` (note 32).
pub fn ee_units_ucn_boarding_location(
    owner: &dyn GameWorld,
    unit: u64,
    transport: u64,
    at: &[f32; 3],
    out: &mut [f32; 3],
    sim_world: &crate::World,
) -> bool {
    let (mut n, boarding) = prepare(
        owner,
        CaptureTag::FindBoardingLocation,
        |n, w| {
            let class = super::rec::unit_class_handle_in(w, transport);
            if n.is_on() {
                n.c(w, class).u(w, unit).u(w, transport).p(*at);
            }
            let flags = super::uck_dispatch::class_kinds(w, class);
            (flags & super::kinds::EE_CLASS_KIND_TRANSPORT != 0)
                .then(|| super::ucx_transports::Boarding::read(w, unit, transport))
        },
        sim_world,
    );
    let r = boarding.is_some_and(|plan| {
        super::ucx_transports::boarding_location(
            &mut super::uc_body::game::Game::for_owner(owner),
            plan,
            unit,
            transport,
            *at,
            out,
            sim_world,
        )
    });
    n.i(i64::from(r));
    n.p(*out);
    n.commit();
    r
}

/// `FindRendezvousTiles` (note 4).
pub fn ee_units_ucn_rendezvous_tiles(
    owner: &dyn GameWorld,
    class: u64,
    units: &[u64],
    transport: u64,
    out_transport: &mut [i32; 2],
    out_unit: &mut [i32; 2],
    sim_world: &crate::World,
) {
    let (mut n, ()) = transport_input(
        owner,
        CaptureTag::FindRendezvousTiles,
        class,
        |n, w| {
            n.c(w, class).ul(w, units).u(w, transport);
        },
        |map, cls| tr::rendezvous_tiles(map, cls, units, transport, out_transport, out_unit, sim_world),
        sim_world,
    );
    n.t(*out_transport).t(*out_unit);
    n.commit();
}

/// `FindUnloadTiles` (note 5).
pub fn ee_units_ucn_unload_tiles(
    owner: &dyn GameWorld,
    class: u64,
    transport: u64,
    destination: [i32; 2],
    out_unload: &mut [i32; 2],
    out_first: &mut [i32; 2],
    out_tile: &mut [i32; 2],
    sim_world: &mut crate::World,
) {
    let mut out = [*out_unload, *out_first, *out_tile];
    let (mut n, plan) = transport_input(
        owner,
        CaptureTag::FindUnloadTiles,
        class,
        |n, w| {
            n.c(w, class).u(w, transport).t(destination);
        },
        |map, cls| tr::Unload::read(map, cls, transport, destination, &mut out, sim_world),
        sim_world,
    );
    if let Some(plan) = plan {
        plan.finish(&mut ClsGame::new(owner), &mut out, sim_world);
        [*out_unload, *out_first, *out_tile] = out;
    }
    n.t(*out_unload).t(*out_first).t(*out_tile);
    n.commit();
}

/// `GetHeightAt` (note 11).
pub fn height_at_in(world: &crate::World, class: u64, unit: u64, point: [f32; 3]) -> f32 {
    let mut n = note(world, CaptureTag::GetHeightAt);
    if n.is_on() {
        n.c(world, class).u(world, unit).p(point);
    }
    let fields = super::host_fwd::class_fields_in(world, class).unwrap_or_default();
    let [x, y, z] = point;
    let r = super::cls_air::height_at(
        &mut super::uu_cases::View(world),
        &fields,
        unit,
        ee_base::math::types::Ge3DPoint { x, y, z },
        world,
    );
    n.f(r);
    n.commit();
    r
}

/// `GetSurroundingTiles` (note 31) records the caller’s tiles before and after the body.
pub(super) fn surrounding_tiles_in(
    world: &crate::World,
    (class, unit): (u64, u64),
    tiles: &mut Vec<[i32; 2]>,
    corners: i32,
    append: bool,
) {
    let mut n = note(world, CaptureTag::GetSurroundingTiles);
    if n.is_on() {
        n.c(world, class).u(world, unit).i(i64::from(corners)).i(i64::from(append)).ts(tiles);
    }
    k::game::collect_surrounding(world, (class, unit), corners, append, tiles);
    n.ts(tiles);
    n.commit();
}

/// `HasArrived` (note 7).
pub(super) fn has_arrived_in(world: &crate::World, unit: u64, value: f32) -> bool {
    let mut n = note(world, CaptureTag::HasArrived);
    let arrived = k::game::has_arrived(world, unit, value, &mut n);
    n.i(i64::from(arrived));
    n.commit();
    arrived
}

/// `HasRoom` (note 10).
pub(super) fn has_room_in(world: &mut crate::World, class: u64, unit: u64, cargo: u64) -> bool {
    let mut n = note(world, CaptureTag::HasRoom);
    if n.is_on() {
        n.c(world, class).u(world, unit).u(world, cargo);
    }
    let room = k::Room::read(world, UnitQueries { class, unit }, cargo);
    let fits = room.fits(
        world,
        |world, player| {
            super::player_econ::game::population_in(
                world,
                player,
                super::player_views::TotalPopulation { pending: false, garrisoned: false },
            )
        },
        crate::cp::player_game::production_limit,
    );
    n.i(i64::from(fits));
    n.commit();
    fits
}

/// `SelectUnitToRelease` (note 30).
pub(super) struct Selection(Note, Option<super::ucb_release::Departure>);
impl Selection {
    pub(super) fn prepare(world: &mut crate::World, class: u64, unit: u64) -> Self {
        let mut n = note(world, CaptureTag::SelectUnitToRelease);
        if n.is_on() {
            n.c(world, class).u(world, unit);
        }
        Self(n, k::game::select_to_release(world, class, unit))
    }
    pub(super) fn finish(self, owner: &dyn GameWorld, unit: u64, sim_world: &mut crate::World) -> bool {
        let Self(mut n, choice) = self;
        let selected = choice.is_some();
        if let Some(choice) = choice {
            super::ucb_release::finish_selection(
                &mut super::uc_body::game::Game::for_owner(owner),
                unit,
                choice,
                sim_world,
            );
        }
        n.i(i64::from(selected));
        n.commit();
        selected
    }
}

// ---- EEUnitClassAir.cpp: the landable's flight

/// `LandableReturnToAirport` (note 19).
pub fn ee_units_ucn_return_to_airport(
    owner: &dyn GameWorld,
    class: u64,
    unit: u64,
    sim_world: &mut crate::World,
) -> bool {
    let mut n = begin(
        owner,
        CaptureTag::LandableReturnToAirport,
        |n, w| {
            n.c(w, class).s(w, unit);
        },
        sim_world,
    );
    let r = crate::units::cls_carrier_host::ee_units_cr_return_to_airport(owner, class, unit, sim_world) != 0;
    n.i(i64::from(r));
    ResultNote::State(unit).commit(owner, n, sim_world);
    r
}

/// `RouteDockWaypoint` (note 20).
pub(super) fn dock_inputs(w: &crate::World, class: u64, unit: u64) -> Note {
    let mut n = note(w, CaptureTag::RouteDockWaypoint);
    if n.is_on() {
        n.c(w, class).s(w, unit).home(w, unit);
    }
    n
}

/// `IsBombOnTarget` (note 17).
pub fn ee_units_ucn_bomb_on_target(owner: &dyn GameWorld, class: u64, unit: u64, sim_world: &mut crate::World) -> bool {
    let (mut n, (launch, model)) = prepare(
        owner,
        CaptureTag::IsBombOnTarget,
        |n, world| {
            if n.is_on() {
                n.c(world, class).s(world, unit);
            }
            let model = super::host_fwd::UnitModel::linked(world, super::rec::unit_in(world, unit));
            (super::uca_air::BombLaunch::read(world, class, unit), model)
        },
        sim_world,
    );
    let launch = launch.with_weapon_tag(model);
    let r = super::uca_air::bomb_on_target(&mut super::uc_body::game::Game::for_owner(owner), unit, launch, sim_world);
    n.i(i64::from(r));
    n.commit();
    r
}

/// `GetNextFlightState` (note 12).
pub fn ee_units_ucn_next_flight_state(owner: &dyn GameWorld, class: u64, unit: u64, sim_world: &crate::World) -> u32 {
    let mut n = begin(
        owner,
        CaptureTag::GetNextFlightState,
        |n, w| {
            n.c(w, class).s(w, unit);
        },
        sim_world,
    );
    let r = crate::units::cls_host::ee_units_cls_next_flight_state(owner, unit, sim_world);
    n.i(i64::from(r));
    n.commit();
    r
}

/// Explicit carrier orders bypass runway selection and airport assignment.
#[derive(Clone, Copy)]
pub(super) enum Flight {
    CarrierApproach(bool),
    CarrierTakeoff,
    Approach(bool),
    Takeoff,
}

pub(super) enum FlightPlan {
    Assign(Option<crate::ids::AtcId>),
    Runway(Note, super::cls_air::RunwayStart, (i32, i32)),
    Land(Note, Option<super::cls_carrier::Landing>),
    Launch(Note, super::cls_carrier::DeckLaunch),
}

impl Flight {
    pub(super) fn prepare(self, step: super::step::UnitStep<'_>, class: u64) -> FlightPlan {
        use super::{
            cls_air, cls_carrier_host,
            uca_air::{Airfield, FlightRoute},
        };
        let unit = step.handle;
        let landing = matches!(self, Self::Approach(_) | Self::CarrierApproach(_));
        let world = &*step.world;
        let route = match self {
            Self::CarrierApproach(_) | Self::CarrierTakeoff => FlightRoute::Carrier,
            Self::Approach(_) | Self::Takeoff => Airfield::route_in(world, unit, landing),
        };
        match route {
            FlightRoute::Assign(control) => FlightPlan::Assign(control),
            FlightRoute::Runway((dx, dy)) => {
                let mut n =
                    note(world, if landing { CaptureTag::ApproachRunway } else { CaptureTag::TakeOffFromRunway });
                if n.is_on() {
                    n.c(world, class).s(world, unit);
                    if landing {
                        n.home(world, unit);
                    }
                    n.i(i64::from(dx)).i(i64::from(dy));
                }
                FlightPlan::Runway(n, cls_air::RunwayStart::begin(step, class, landing), (dx, dy))
            }
            FlightRoute::Carrier => {
                let mut n =
                    note(world, if landing { CaptureTag::ApproachCarrier } else { CaptureTag::TakeOffFromCarrier });
                if n.is_on() {
                    n.c(world, class).s(world, unit).home(world, unit);
                }
                if let Self::Approach(steep) | Self::CarrierApproach(steep) = self {
                    n.i(i64::from(steep));
                    FlightPlan::Land(n, cls_carrier_host::approach(step, class, steep))
                } else {
                    FlightPlan::Launch(n, cls_carrier_host::launch(step, class))
                }
            }
        }
    }
}
impl FlightPlan {
    pub(super) fn finish(
        self,
        owner: &dyn GameWorld,
        class: u64,
        unit: u64,
        flight: Flight,
        sim_world: &mut crate::World,
    ) {
        use super::{cls_air, cls_carrier::CarrierHost, uca_air};
        let landing = matches!(flight, Flight::Approach(_) | Flight::CarrierApproach(_));
        match self {
            Self::Assign(control) => uca_air::assign_takeoff(
                &mut super::uc_body::game::Game::for_owner(owner),
                (class, unit),
                control,
                sim_world,
            ),
            Self::Runway(n, start, (dx, dy)) => {
                let mut game = ClsGame::new(owner);
                if landing {
                    cls_air::approach_runway(&mut game, class, start, unit, dx, dy, sim_world);
                } else {
                    cls_air::take_off_from_runway(&mut game, class, start, unit, dx, dy, sim_world);
                }
                ResultNote::State(unit).commit(owner, n, sim_world);
            }
            Self::Land(n, approach) => {
                if let Some(approach) = approach {
                    ClsGame::new(owner).land(unit, approach, sim_world);
                }
                ResultNote::State(unit).commit(owner, n, sim_world);
            }
            Self::Launch(n, launch) => {
                launch.finish(&mut ClsGame::new(owner), class, unit, sim_world);
                ResultNote::Takeoff(unit).commit(owner, n, sim_world);
            }
        }
    }
}

/// `IsAwayFromGoal` (note 18).
pub fn ee_units_ucn_away_from_goal(owner: &dyn GameWorld, class: u64, unit: u64, sim_world: &crate::World) -> bool {
    let (mut n, r) = prepare(
        owner,
        CaptureTag::IsAwayFromGoal,
        |n, w| {
            if n.is_on() {
                n.c(w, class).s(w, unit).home(w, unit);
            }
            super::cls_carrier_host::away_from_goal(w, unit)
        },
        sim_world,
    );
    n.i(i64::from(r));
    n.commit();
    r
}

// ---- EEUnitClassPeople.cpp: the citizens' searches

/// The citizen keeps the original class while trying multiple centers.
/// A new mine search resolves the current class when starting the ring.
#[derive(Clone, Copy)]
pub(super) struct ResourceSearch<'a> {
    pub unit: u64,
    pub resource: u64,
    pub kind: u32,
    pub taken: &'a [u64],
    pub farms: bool,
}

impl<'a> ResourceSearch<'a> {
    pub(super) fn around(
        self,
        owner: &dyn GameWorld,
        center: u64,
        range: i32,
        sim_world: &mut crate::World,
    ) -> (u64, Option<u64>) {
        self.run(owner, Some((center, range)), sim_world)
    }

    pub(super) fn near_worker(self, owner: &dyn GameWorld, sim_world: &mut crate::World) -> u64 {
        self.run(owner, None, sim_world).0
    }

    /// Read the goal, assign its planet when needed and prepare the first
    /// ring before releasing the world for a shuffle.
    fn run(self, owner: &dyn GameWorld, fixed: Option<(u64, i32)>, sim_world: &mut crate::World) -> (u64, Option<u64>) {
        let mut cursor = ResourceCursor { request: self, fixed, fallback: None, ring: None };
        CitizenSearch::Resources(&mut cursor).run(owner, self.unit, sim_world)
    }
}

/// `FindStorage` (note 43).
pub fn ee_units_ucn_find_storage(
    owner: &dyn GameWorld,
    class: u64,
    unit: u64,
    any_storage: bool,
    sim_world: &mut crate::World,
) -> u64 {
    super::rust_goal::StorageRequest::Dispatched { class, any: any_storage }.find(owner, unit, sim_world)
}

impl super::rust_goal::StorageRequest {
    pub(super) fn find(self, owner: &dyn GameWorld, unit: u64, sim_world: &mut crate::World) -> u64 {
        CitizenSearch::Storage(self).run(owner, unit, sim_world).0
    }
}

/// The potentially large ring and its occupant iterator stay on the caller's
/// stack. No unit or terrain reference survives a shuffle or capture callback.
struct ResourceCursor<'a> {
    request: ResourceSearch<'a>,
    fixed: Option<(u64, i32)>,
    fallback: Option<(super::uc_rest::ResourceOrigin, u64)>,
    ring: Option<(Note, super::citizen::ResourceSearch<'a>)>,
}
impl<'a> ResourceCursor<'a> {
    fn advance(&mut self, world: &mut crate::World) -> (bool, Option<crate::world::game_hooks::GameplayShuffle>) {
        use super::{
            citizen::{ResourceRequest, ResourceSearch},
            citizen_host::Arena,
            uc_rest::ResourceOrigin,
        };
        use crate::astar::cm_unit::can_get_to_in;
        let super::ucn_noted::ResourceSearch { unit, resource: wanted, kind, taken, farms } = self.request;
        let fixed = self.fixed;
        loop {
            let (mut n, mut search) = if let Some((n, mut search)) = self.ring.take() {
                // Each reach query (including any planet assignment) ends
                // before ranking its candidate against the edited world.
                while let Some(candidate) = search.candidate(&mut Arena(&*world)) {
                    if can_get_to_in(world, unit, candidate.destination()) {
                        search.rank(&mut Arena(&*world), candidate);
                    }
                }
                (n, search)
            } else {
                let (class, category, center, range) = if let Some((origin, center)) = self.fallback.take() {
                    (origin.class, origin.category, center, origin.range)
                } else if let Some((center, range)) = fixed {
                    let (class, category) = super::rec::unit_and_class_in(world, unit)
                        .and_then(|(_, c)| c)
                        .map(|c| (c.as_handle(), c.fields.mCategory))
                        .unwrap_or_default();
                    (class, category, center, range)
                } else {
                    let origin = super::rec::unit_and_class_in(world, unit)
                        .map(|(u, c)| ResourceOrigin::read(world, u, c))
                        .unwrap_or_default();
                    let reachable = origin.storage != 0 && {
                        let (_, x, y) = crate::astar::cm_queries::unit_facts_in(world, unit);
                        can_get_to_in(world, origin.storage, (x, y))
                    };
                    let (center, retry) = origin.centers(unit, reachable);
                    let result = (origin.class, origin.category, center, origin.range);
                    self.fallback = retry.map(|at| (origin, at));
                    result
                };
                let mut n = note(world, CaptureTag::FindResourceOfKind);
                if n.is_on() {
                    n.c(world, class)
                        .u(world, unit)
                        .u(world, center)
                        .u(world, wanted)
                        .i(i64::from(range))
                        .i(i64::from(kind));
                    n.ul(world, taken).i(i64::from(farms));
                }
                let request = ResourceRequest { category, worker: unit, center, wanted, range, kind, taken, farms };
                (n, ResourceSearch::start(&mut Arena(&*world), request))
            };
            let more = search.next_ring(&mut Arena(&*world));
            if !more {
                n.u(world, search.result);
            }
            let shuffle = if more {
                search.tiles_for_shuffle().len() > 1
            } else {
                fixed.is_some() && search.result == 0 && taken.len() > 1
            };
            self.ring = Some((n, search));
            // A singleton ring needs no random draw or external delivery.
            if more && !shuffle && !world.has_outputs() {
                continue;
            }
            return (more, shuffle.then(|| world.gameplay_shuffle()));
        }
    }
}

enum CitizenSearch<'c, 'a> {
    Resources(&'c mut ResourceCursor<'a>),
    Storage(super::rust_goal::StorageRequest),
    Farm(Note, super::citizen::FarmSearch, Vec<u64>),
}
enum SearchPause<'c, 'a> {
    Ring(&'c mut ResourceCursor<'a>, bool, Option<crate::world::game_hooks::GameplayShuffle>),
    Clear(u64),
    Publish(super::gather_world::FarmNotes, CitizenSearch<'c, 'a>),
    Done(Note, u64),
}
impl<'c, 'a> CitizenSearch<'c, 'a> {
    fn advance(self, world: &mut crate::World, unit: u64) -> SearchPause<'c, 'a> {
        use super::{
            citizen::{storage_search, StoragePhase},
            citizen_host::Arena,
            gather_world::FarmNotes,
            rust_goal::StorageAction,
        };
        let (mut n, result) = match self {
            Self::Resources(cursor) => {
                let (more, shuffle) = cursor.advance(world);
                return SearchPause::Ring(cursor, more, shuffle);
            }

            Self::Storage(request) => {
                let (class, any) = match request.resolve(world, unit) {
                    StorageAction::Search(class, any) => (class, any),
                    StorageAction::Clear(group) => return SearchPause::Clear(group),
                };
                let mut n = note(world, CaptureTag::FindStorage);
                if n.is_on() {
                    n.c(world, class).u(world, unit).i(i64::from(any)).resource(world, unit);
                }
                let result = match storage_search(&mut Arena(&*world), unit, any) {
                    StoragePhase::Found(result) => result,
                    StoragePhase::Farm(search) => {
                        let mut notes = FarmNotes::default();
                        let sites = notes.drop_sites(world, search.farm);
                        // UUTL precedes any load edit. Without a recording
                        // there is no callback to separate the two phases.
                        if notes.pending() {
                            return SearchPause::Publish(notes, Self::Farm(n, search, sites));
                        }
                        search.finish(&mut Arena(&mut *world), sites)
                    }
                };
                (n, result)
            }
            Self::Farm(n, search, sites) => (n, search.finish(&mut Arena(&mut *world), sites)),
        };
        if n.is_on() {
            n.u(world, result).resource(world, unit);
        }
        SearchPause::Done(n, result)
    }
    fn run(mut self, owner: &dyn GameWorld, unit: u64, sim_world: &mut crate::World) -> (u64, Option<u64>) {
        loop {
            self = match self.advance(sim_world, unit) {
                SearchPause::Clear(group) => {
                    super::group_obj::clear(
                        &mut super::group_host::GameGroups::for_owner(owner),
                        group as usize as *mut _,
                        sim_world,
                    );
                    Self::Storage(super::rust_goal::StorageRequest::Cleared)
                }
                SearchPause::Publish(notes, next) => {
                    notes.publish();
                    next
                }
                SearchPause::Done(n, result) => {
                    n.commit();
                    return (result, None);
                }
                SearchPause::Ring(cursor, more, shuffle) => {
                    let (n, mut search) = cursor.ring.take().expect("prepared ring");
                    if more {
                        if shuffle.is_some_and(|order| !order.apply(owner, search.tiles_for_shuffle(), sim_world)) {
                            return (0, None);
                        }
                        cursor.ring = Some((n, search));
                    } else {
                        n.commit();
                        let taken = cursor.request.taken;
                        if search.result == 0 && cursor.fixed.is_some() && !taken.is_empty() {
                            let mine = match shuffle {
                                Some(order) => order.first(owner, taken, sim_world),
                                None => taken.first().copied(),
                            };
                            return (0, mine);
                        }
                        if search.result != 0 || cursor.fallback.is_none() {
                            return (search.result, None);
                        }
                    }
                    Self::Resources(cursor)
                }
            }
        }
    }
}

/// `HasGatherPoint` (note 45).
pub fn ee_units_ucn_has_gather_point(
    owner: &dyn GameWorld,
    class: u64,
    unit: u64,
    resource: u64,
    sim_world: &crate::World,
) -> bool {
    let (mut n, r) = prepare(
        owner,
        CaptureTag::HasGatherPoint,
        |n, w| {
            if n.is_on() {
                n.c(w, class).u(w, unit).u(w, resource);
            }
            super::citizen::has_gather_point(&mut super::citizen_host::Arena(w), unit, resource)
        },
        sim_world,
    );
    n.i(i64::from(r));
    n.commit();
    r
}

// ---- EEUnitClassTransports.cpp

/// `CanLoad` (note 8).
pub fn ee_units_ucn_can_load(
    owner: &dyn GameWorld,
    class: u64,
    transport: u64,
    unit: u64,
    sim_world: &mut crate::World,
) -> bool {
    let (mut n, boarding) = transport_input(
        owner,
        CaptureTag::CanLoad,
        class,
        |n, w| {
            n.c(w, class).u(w, transport).u(w, unit);
        },
        |map, cls| tr::Boarding::read(map, cls, transport, unit, sim_world),
        sim_world,
    );
    let r = boarding.finish(&mut ClsGame::new(owner), sim_world);
    n.i(i64::from(r));
    n.commit();
    r
}

/// `CanUnloadNear` (note 9).
pub fn ee_units_ucn_can_unload_near(
    owner: &dyn GameWorld,
    class: u64,
    transport: u64,
    cargo: u64,
    unload: [i32; 2],
    first: [i32; 2],
    destination: [i32; 2],
    sim_world: &mut crate::World,
) -> bool {
    let (mut n, trial) = transport_input(
        owner,
        CaptureTag::CanUnloadNear,
        class,
        |n, w| {
            n.c(w, class).u(w, transport).u(w, cargo).t(unload).t(first).t(destination);
        },
        |map, cls| tr::Trial::read(map, cls, transport, cargo, unload, first, destination),
        sim_world,
    );
    let r = trial.is_some_and(|trial| trial.run(&mut ClsGame::new(owner), sim_world));
    n.i(i64::from(r));
    ResultNote::State(cargo).commit(owner, n, sim_world);
    r
}

// ---- EEUnitClassBuildings.cpp: the docks', gates' and walls' helpers

pub(super) fn dock_facing_in(world: &crate::World, x: i32, y: i32) -> i32 {
    let mut n = note(world, CaptureTag::DockFacing);
    n.i(i64::from(x)).i(i64::from(y));
    let result = super::cls_building::dock_facing(world, x as u32, y as u32);
    n.i(i64::from(result));
    n.commit();
    result
}

pub(super) fn navy_yard_facing_in(world: &crate::World, x: i32, y: i32) -> i32 {
    let mut n = note(world, CaptureTag::NavyYardFacing);
    n.i(i64::from(x)).i(i64::from(y));
    let result = super::cls_building::navy_yard_facing(world, x as u32, y as u32);
    n.i(i64::from(result));
    n.commit();
    result
}

fn quarter(world: &crate::World, n: &mut Note, [x, y]: [i32; 2]) -> i32 {
    n.i(i64::from(x)).i(i64::from(y));
    super::cls_building::facing_quarter(world, x, y)
}

pub fn facing_quarter_in(world: &crate::World, x: i32, y: i32) -> i32 {
    let mut n = note(world, CaptureTag::FacingQuarter);
    let result = quarter(world, &mut n, [x, y]);
    n.i(i64::from(result));
    n.commit();
    result
}

/// `FindNearestTargetBuilding` (note 35).
pub(super) fn nearest_target_building(world: &crate::World, class: u64, unit: u64) -> u64 {
    let mut n = note(world, CaptureTag::FindNearestTargetBuilding);
    if n.is_on() {
        n.c(world, class).u(world, unit);
    }
    let result = super::ucb_gate::nearest_target_building(world, unit);
    if n.is_on() {
        n.u(world, result);
    }
    n.commit();
    result
}

/// `DoesWallGateFit` (note 25): `units` a gate body's unit list (the units in the way, out).
pub fn ee_units_ucn_wall_gate_fit(
    owner: &dyn GameWorld,
    x: i32,
    y: i32,
    direction: i32,
    unit_type: u32,
    units: &mut Vec<u64>,
    sim_world: &crate::World,
) -> bool {
    super::uu_cases::read_records_in(
        owner,
        |reader| wall_gate_fit_in(reader, [x, y], direction, unit_type, units, sim_world),
        sim_world,
    )
}

/// Probe in wall-manager order, emitting one DoesWallGateFit note per
/// direction up to and including the first fit.
#[cfg(not(test))]
pub(crate) fn first_gate_side(world: &crate::World, tile: [i32; 2], unit_type: u32) -> i64 {
    let mut reader = super::uu_cases::View(world);
    let mut units = Vec::new();
    for side in 1..=4 {
        units.clear();
        if wall_gate_fit_in(&mut reader, tile, side, unit_type, &mut units, world) {
            return i64::from(side);
        }
    }
    0
}

pub(super) fn wall_gate_fit_in(
    reader: &mut super::uu_cases::View<'_>,
    tile: [i32; 2],
    direction: i32,
    unit_type: u32,
    units: &mut Vec<u64>,
    sim_world: &crate::World,
) -> bool {
    let mut n = note(reader.0, CaptureTag::DoesWallGateFit);
    n.t(tile).i(i64::from(direction)).i(i64::from(unit_type));
    let fits = super::ucb_gate::wall_gate_fit(reader, tile, direction, unit_type as i32, units, sim_world);
    n.i(i64::from(fits));
    if n.is_on() {
        n.ul(reader.0, units);
    }
    n.commit();
    fits
}

/// `GetWallGateTiles` (note 33) appended to a Rust-owned list (the ghost preview's: units round 16, was
/// EEGhostUnit.cpp's `sGhostPoints`).
pub(crate) fn wall_gate_tiles_into(world: &crate::World, x: i32, y: i32, direction: i32, tiles: &mut Vec<[i32; 2]>) {
    fn list(n: &mut Note, tiles: &[[i32; 2]]) {
        n.i(tiles.len() as i64);
        for t in tiles {
            n.t(*t);
        }
    }
    let mut n = note(world, CaptureTag::GetWallGateTiles);
    n.t([x, y]).i(i64::from(direction));
    list(&mut n, tiles);
    tiles.extend(crate::units::cls_building::wall_gate_tiles([x, y], direction));
    list(&mut n, tiles);
    n.commit();
}

/// `AreEnemiesNear` (note 27) and `IsPasserNear` (note 28).
pub(super) fn gate_near_in(
    view: &mut super::uu_cases::View<'_>,
    class: u64,
    unit: u64,
    passers: bool,
    sim_world: &crate::World,
) -> bool {
    let tag = if passers { CaptureTag::IsPasserNear } else { CaptureTag::AreEnemiesNear };
    let mut n = note(view.0, tag);
    if n.is_on() {
        n.c(view.0, class).u(view.0, unit);
    }
    let result = if passers {
        super::cls_building::passer_near(view, unit, sim_world)
    } else {
        super::cls_building::enemies_near(view, unit, sim_world)
    };
    n.i(i64::from(result));
    n.commit();
    result
}

fn level(world: &crate::World, n: &mut Note, tiles: &[[i32; 2]]) -> bool {
    n.i(tiles.len() as i64);
    for t in tiles {
        n.t(*t);
    }
    super::cls_building::tiles_level(world, tiles)
}

pub(crate) fn tiles_level_in(world: &crate::World, tiles: &[[i32; 2]]) -> bool {
    let mut n = note(world, CaptureTag::AreTilesLevel);
    let result = level(world, &mut n, tiles);
    n.i(i64::from(result));
    n.commit();
    result
}

// ---- EEUnitClass.cpp: the facing test's host-read record

pub fn ee_units_ucn_faces_target(
    owner: &dyn GameWorld,
    class: u64,
    unit: u64,
    target: u64,
    tolerance: bool,
    sim_world: &crate::World,
) -> bool {
    crate::combat::cg_query::Aim::for_unit(
        owner,
        (class, unit),
        crate::combat::cg_query::AimAt::Target(target),
        tolerance,
        sim_world,
    )
}

pub fn ee_units_ucn_faces_point(
    owner: &dyn GameWorld,
    class: u64,
    unit: u64,
    x: f32,
    y: f32,
    tolerance: bool,
    sim_world: &crate::World,
) -> bool {
    crate::combat::cg_query::Aim::for_unit(
        owner,
        (class, unit),
        crate::combat::cg_query::AimAt::Point([x, y]),
        tolerance,
        sim_world,
    )
}

// ---- EEUnitClassBuildings.cpp: the gate pieces (units round 11; the C++ EEUCNote's last two users)

/// `EETurnGatePart(transformation, direction, index)` (note 24): the piece's animation; a turning piece faces its
/// yaw (`SetOrientationYPR(yaw, 0, 0)`).
pub fn turn_gate_part(
    world: &crate::World,
    t: &mut ee_base::math::types::GeTransformation,
    direction: i32,
    index: i32,
) -> i32 {
    let mut n = note(world, CaptureTag::TurnGatePart);
    n.i(i64::from(direction)).i(i64::from(index));
    let (action, turn) = crate::units::cls_building::gate_part_turn(direction, index);
    if let Some(yaw) = turn {
        t.set_orientation(ee_base::math::transform::RotationOrder::Ypr, yaw, 0.0, 0.0);
    }
    n.i(i64::from(action)).f(t.yaw());
    n.commit();
    action
}

/// `EEUnitClass::GetPart(gate, index)` (note 29): piece 0..4 of a gate along its linked chain (2 the gate itself, 4
/// the last linked, 0 the one before it, 3 and 1 the fourth and second parts; 0 for another index).
pub fn ee_units_ucn_gate_part(world: &crate::World, class: u64, gate: u64, index: i32) -> u64 {
    let mut n = note(world, CaptureTag::GatePart);
    n.c(world, class).u(world, gate).i(i64::from(index));
    let part = crate::units::uc_rest::gate_parts(world, gate).get(index as usize).copied().unwrap_or(0);
    n.u(world, part);
    n.commit();
    part
}

// ---- EEUnitClass.cpp: the shot and the attacked reaction with their CBXA records (units round 11)

/// `FireShot(unit)`: the world plan's shot (ee_combat world.rs fire_shot over the world host), then its CBXA record
/// with the shot's target.
pub fn ee_units_ucn_fire_shot(owner: &dyn GameWorld, class: u64, unit: u64, sim_world: &mut crate::World) {
    crate::combat::world::ShotTrigger::Direct { class }.run(owner, unit, sim_world);
}
