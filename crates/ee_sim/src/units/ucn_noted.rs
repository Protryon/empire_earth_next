//! Dispatch unit actions and preserve UCBD input and result order for captures.
//! The dispatch class may differ from the unit's current class. Keep both in
//! one request and resolve world records only during the relevant phase.

use super::{
    cls_host::{ClsGame, TransportView},
    cls_transport::{self as tr, Cls},
    ucb_gate::GatePart,
    unit_queries::UnitQueries,
};
use crate::ids::{PlayerHandle, UnitClassHandle, UnitHandle};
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
    Note::of(world, kind as u32)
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
    class: Option<UnitClassHandle>,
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
            UnitQueries { unit, class: None }.inspect_target_for(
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
        n.commit(sim_world);
    }
}

use crate::units::uck_kinds as k;

// ---- EEUnitClassKinds.cpp's dispatchers

/// `CanUnloadAt` (note 2).
pub(super) fn can_unload_at(
    owner: &dyn GameWorld,
    UnitQueries { class, unit: transport }: UnitQueries,
    [x, y]: [i32; 2],
    sim_world: &crate::World,
) -> bool {
    let (mut n, r) = prepare(
        owner,
        CaptureTag::CanUnloadAt,
        |n, w| {
            if n.is_on() {
                n.c(w, class).u(w, UnitHandle::opt_u64(transport)).i(i64::from(x)).i(i64::from(y));
            }
            let mut view = TransportView::new(w, sim_world);
            let cls = view.class(class);
            tr::can_unload_at(&mut view, cls, transport, x, y, sim_world)
        },
        sim_world,
    );
    n.i(i64::from(r));
    n.commit(sim_world);
    r
}

/// `FilterLoadable` does not invoke gameplay. Capture both lists before
/// and after filtering while the same transport and map are borrowed.
pub(crate) fn filter_loadable_list(
    world: &crate::World,
    class: Option<UnitClassHandle>,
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
                target.unit().and_then(|u| w.class(u.unit.mUnitClass?)).and_then(super::cu_cargo::transport_handle);
            let mut rejected = Vec::new();
            filter_in(n, w, class, &mut kept, UnitHandle::opt_u64(target.handle), &mut rejected);
            (super::uh_body::ids_of(w, &kept), super::uh_body::ids_of(w, &rejected))
        },
        sim_world,
    );
    n.commit(sim_world);
    result
}

fn filter_in(
    n: &mut Note,
    w: &crate::World,
    class: Option<UnitClassHandle>,
    units: &mut Vec<u64>,
    transport: u64,
    rejected: &mut Vec<u64>,
) {
    if n.is_on() {
        n.c(w, class).ul(w, units).u(w, transport).ul(w, rejected);
    }
    let mut view = TransportView::new(w, w);
    let cls = view.class(class);
    tr::filter_loadable(&mut view, cls, units, UnitHandle::from_u64(transport), rejected, w);
    if n.is_on() {
        n.ul(w, units).ul(w, rejected);
    }
}

/// `FindBoardingLocation` (note 32).
pub(super) fn boarding_location(
    owner: &dyn GameWorld,
    unit: u64,
    transport: u64,
    at: [f32; 3],
    mut out: [f32; 3],
    sim_world: &crate::World,
) -> [f32; 3] {
    let (mut n, boarding) = prepare(
        owner,
        CaptureTag::FindBoardingLocation,
        |n, w| {
            let class = super::rec::unit_class_handle_in(w, transport);
            if n.is_on() {
                n.c(w, class).u(w, unit).u(w, transport).p(at);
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
            at,
            &mut out,
            sim_world,
        )
    });
    n.i(i64::from(r));
    n.p(out);
    n.commit(sim_world);
    out
}

/// `FindRendezvousTiles` (note 4).
pub(super) fn rendezvous_tiles(
    owner: &dyn GameWorld,
    UnitQueries { class, unit: transport }: UnitQueries,
    units: &[u64],
    [mut carrier, mut passenger]: [[i32; 2]; 2],
    sim_world: &crate::World,
) -> [[i32; 2]; 2] {
    let (mut n, ()) = transport_input(
        owner,
        CaptureTag::FindRendezvousTiles,
        class,
        |n, w| {
            n.c(w, class).ul(w, units).u(w, UnitHandle::opt_u64(transport));
        },
        |map, cls| tr::rendezvous_tiles(map, cls, units, transport, &mut carrier, &mut passenger, sim_world),
        sim_world,
    );
    n.t(carrier).t(passenger);
    n.commit(sim_world);
    [carrier, passenger]
}

/// `FindUnloadTiles` (note 5).
pub(super) fn unload_tiles(
    owner: &dyn GameWorld,
    UnitQueries { class, unit: transport }: UnitQueries,
    destination: [i32; 2],
    initial: [[i32; 2]; 3],
    sim_world: &mut crate::World,
) -> [[i32; 2]; 3] {
    let mut out = initial;
    let (mut n, plan) = transport_input(
        owner,
        CaptureTag::FindUnloadTiles,
        class,
        |n, w| {
            n.c(w, class).u(w, UnitHandle::opt_u64(transport)).t(destination);
        },
        |map, cls| tr::Unload::read(map, cls, transport, destination, &mut out, sim_world),
        sim_world,
    );
    if let Some(plan) = plan {
        plan.finish(&mut ClsGame::new(owner), &mut out, sim_world);
    } else {
        out = initial;
    }
    n.t(out[0]).t(out[1]).t(out[2]);
    n.commit(sim_world);
    out
}

/// `GetHeightAt` (note 11).
pub fn height_at_in(world: &crate::World, class: Option<UnitClassHandle>, unit: u64, point: [f32; 3]) -> f32 {
    let mut n = note(world, CaptureTag::GetHeightAt);
    if n.is_on() {
        n.c(world, class).u(world, unit).p(point);
    }
    let fields = super::host_fwd::class_fields_in(world, class).unwrap_or_default();
    let [x, y, z] = point;
    let r = super::cls_air::height_at(
        &mut super::uu_cases::View(world),
        &fields,
        UnitHandle::from_u64(unit),
        ee_base::math::types::Ge3DPoint { x, y, z },
        world,
    );
    n.f(r);
    n.commit(world);
    r
}

/// `GetSurroundingTiles` (note 31) records the caller’s tiles before and after the body.
pub(super) fn surrounding_tiles_in(
    world: &crate::World,
    (class, unit): (Option<UnitClassHandle>, u64),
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
    n.commit(world);
}

/// `HasArrived` (note 7).
pub(super) fn has_arrived_in(world: &crate::World, unit: u64, value: f32) -> bool {
    let mut n = note(world, CaptureTag::HasArrived);
    let arrived = k::game::has_arrived(world, unit, value, &mut n);
    n.i(i64::from(arrived));
    n.commit(world);
    arrived
}

/// `HasRoom` (note 10).
pub(super) fn has_room_in(world: &mut crate::World, class: Option<UnitClassHandle>, unit: u64, cargo: u64) -> bool {
    let mut n = note(world, CaptureTag::HasRoom);
    if n.is_on() {
        n.c(world, class).u(world, unit).u(world, cargo);
    }
    let room = k::Room::read(world, UnitQueries { class, unit: UnitHandle::from_u64(unit) }, cargo);
    let fits = room.fits(
        world,
        |world, player| {
            super::player_econ::game::population_in(
                world,
                PlayerHandle::from_u64(player),
                super::player_views::TotalPopulation { pending: false, garrisoned: false },
            )
        },
        crate::cp::player_game::production_limit,
    );
    n.i(i64::from(fits));
    n.commit(world);
    fits
}

/// `SelectUnitToRelease` (note 30).
pub(super) struct Selection(Note, Option<super::ucb_release::Departure>);
impl Selection {
    pub(super) fn prepare(world: &mut crate::World, class: Option<UnitClassHandle>, unit: u64) -> Self {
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
        n.commit(sim_world);
        selected
    }
}

// ---- EEUnitClassAir.cpp: the landable's flight

/// `LandableReturnToAirport` (note 19).
pub(super) fn return_to_airport(
    owner: &dyn GameWorld,
    UnitQueries { class, unit }: UnitQueries,
    sim_world: &mut crate::World,
) -> bool {
    let mut n = begin(
        owner,
        CaptureTag::LandableReturnToAirport,
        |n, w| {
            n.c(w, class).s(w, UnitHandle::opt_u64(unit));
        },
        sim_world,
    );
    let r = crate::units::cls_carrier_host::ee_units_cr_return_to_airport(owner, class, unit, sim_world) != 0;
    n.i(i64::from(r));
    ResultNote::State(UnitHandle::opt_u64(unit)).commit(owner, n, sim_world);
    r
}

/// `RouteDockWaypoint` (note 20).
pub(super) fn dock_inputs(w: &crate::World, class: Option<UnitClassHandle>, unit: u64) -> Note {
    let mut n = note(w, CaptureTag::RouteDockWaypoint);
    if n.is_on() {
        n.c(w, class).s(w, unit).home(w, unit);
    }
    n
}

/// `IsBombOnTarget` (note 17).
pub(super) fn bomb_on_target(
    owner: &dyn GameWorld,
    UnitQueries { class, unit }: UnitQueries,
    sim_world: &mut crate::World,
) -> bool {
    let (mut n, (launch, model)) = prepare(
        owner,
        CaptureTag::IsBombOnTarget,
        |n, world| {
            if n.is_on() {
                n.c(world, class).s(world, UnitHandle::opt_u64(unit));
            }
            let model = super::host_fwd::UnitModel::linked(world, super::rec::unit_in(world, unit));
            (super::uca_air::BombLaunch::read(world, class, UnitHandle::opt_u64(unit)), model)
        },
        sim_world,
    );
    let launch = launch.with_weapon_tag(model);
    let r = super::uca_air::bomb_on_target(
        &mut super::uc_body::game::Game::for_owner(owner),
        UnitHandle::opt_u64(unit),
        launch,
        sim_world,
    );
    n.i(i64::from(r));
    n.commit(sim_world);
    r
}

/// `GetNextFlightState` (note 12).
pub(super) fn next_flight_state(
    owner: &dyn GameWorld,
    UnitQueries { class, unit }: UnitQueries,
    sim_world: &crate::World,
) -> u32 {
    let mut n = begin(
        owner,
        CaptureTag::GetNextFlightState,
        |n, w| {
            n.c(w, class).s(w, UnitHandle::opt_u64(unit));
        },
        sim_world,
    );
    let r = crate::units::cls_host::ee_units_cls_next_flight_state(owner, unit, sim_world);
    n.i(i64::from(r));
    n.commit(sim_world);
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
    pub(super) fn prepare(self, step: super::step::UnitStep<'_>, class: Option<UnitClassHandle>) -> FlightPlan {
        use super::{
            cls_air, cls_carrier_host,
            uca_air::{Airfield, FlightRoute},
        };
        let unit = step.handle;
        let landing = matches!(self, Self::Approach(_) | Self::CarrierApproach(_));
        let world = &*step.world;
        let route = match self {
            Self::CarrierApproach(_) | Self::CarrierTakeoff => FlightRoute::Carrier,
            Self::Approach(_) | Self::Takeoff => {
                Airfield::route_in(world, crate::ids::UnitHandle::opt_u64(unit), landing)
            }
        };
        match route {
            FlightRoute::Assign(control) => FlightPlan::Assign(control),
            FlightRoute::Runway((dx, dy)) => {
                let mut n =
                    note(world, if landing { CaptureTag::ApproachRunway } else { CaptureTag::TakeOffFromRunway });
                if n.is_on() {
                    n.c(world, class).s(world, crate::ids::UnitHandle::opt_u64(unit));
                    if landing {
                        n.home(world, crate::ids::UnitHandle::opt_u64(unit));
                    }
                    n.i(i64::from(dx)).i(i64::from(dy));
                }
                FlightPlan::Runway(n, cls_air::RunwayStart::begin(step, class, landing), (dx, dy))
            }
            FlightRoute::Carrier => {
                let mut n =
                    note(world, if landing { CaptureTag::ApproachCarrier } else { CaptureTag::TakeOffFromCarrier });
                if n.is_on() {
                    n.c(world, class)
                        .s(world, crate::ids::UnitHandle::opt_u64(unit))
                        .home(world, crate::ids::UnitHandle::opt_u64(unit));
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
        class: Option<UnitClassHandle>,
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
                    cls_air::approach_runway(&mut game, class, start, UnitHandle::from_u64(unit), dx, dy, sim_world);
                } else {
                    cls_air::take_off_from_runway(
                        &mut game,
                        class,
                        start,
                        UnitHandle::from_u64(unit),
                        dx,
                        dy,
                        sim_world,
                    );
                }
                ResultNote::State(unit).commit(owner, n, sim_world);
            }
            Self::Land(n, approach) => {
                if let Some(approach) = approach {
                    ClsGame::new(owner).land(UnitHandle::from_u64(unit), approach, sim_world);
                }
                ResultNote::State(unit).commit(owner, n, sim_world);
            }
            Self::Launch(n, launch) => {
                launch.finish(&mut ClsGame::new(owner), class, UnitHandle::from_u64(unit), sim_world);
                ResultNote::Takeoff(unit).commit(owner, n, sim_world);
            }
        }
    }
}

/// `IsAwayFromGoal` (note 18).
pub(super) fn away_from_goal(
    owner: &dyn GameWorld,
    UnitQueries { class, unit }: UnitQueries,
    sim_world: &crate::World,
) -> bool {
    let (mut n, r) = prepare(
        owner,
        CaptureTag::IsAwayFromGoal,
        |n, w| {
            if n.is_on() {
                n.c(w, class).s(w, UnitHandle::opt_u64(unit)).home(w, UnitHandle::opt_u64(unit));
            }
            super::cls_carrier_host::away_from_goal(w, unit)
        },
        sim_world,
    );
    n.i(i64::from(r));
    n.commit(sim_world);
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
                    if can_get_to_in(world, crate::ids::UnitHandle::from_u64(unit), candidate.destination()) {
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
                        .map_or((None, 0), |c| (Some(c.as_handle()), c.fields.mCategory));
                    (class, category, center, range)
                } else {
                    let origin = super::rec::unit_and_class_in(world, unit)
                        .map(|(u, c)| ResourceOrigin::read(world, u, c))
                        .unwrap_or_default();
                    let reachable = origin.storage.is_some() && {
                        let (_, x, y) =
                            crate::astar::cm_queries::unit_facts_in(world, crate::ids::UnitHandle::from_u64(unit));
                        can_get_to_in(world, origin.storage, (x, y))
                    };
                    let (center, retry) = origin.centers(UnitHandle::from_u64(unit), reachable);
                    let result = (origin.class, origin.category, UnitHandle::opt_u64(center), origin.range);
                    self.fallback = retry.map(|at| (origin, at.raw_u64()));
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
                let request = ResourceRequest {
                    category,
                    worker: UnitHandle::from_u64(unit).expect("a citizen searches"),
                    center: UnitHandle::from_u64(center),
                    wanted: UnitHandle::from_u64(wanted),
                    range,
                    kind,
                    taken,
                    farms,
                };
                (n, ResourceSearch::start(&mut Arena(&*world), request))
            };
            let more = search.next_ring(&mut Arena(&*world));
            if !more {
                n.u(world, UnitHandle::opt_u64(search.result));
            }
            let shuffle = if more {
                search.tiles_for_shuffle().len() > 1
            } else {
                fixed.is_some() && search.result.is_none() && taken.len() > 1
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
    Farm(Note, super::citizen::FarmSearch, Vec<UnitHandle>),
}
enum SearchPause<'c, 'a> {
    Ring(&'c mut ResourceCursor<'a>, bool, Option<crate::world::game_hooks::GameplayShuffle>),
    Clear(crate::ids::GroupId),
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
                let (class, any) = match request.resolve(world, UnitHandle::from_u64(unit)) {
                    StorageAction::Search(class, any) => (class, any),
                    StorageAction::Clear(group) => return SearchPause::Clear(group),
                };
                let mut n = note(world, CaptureTag::FindStorage);
                if n.is_on() {
                    n.c(world, class).u(world, unit).i(i64::from(any)).resource(world, unit);
                }
                let result = match storage_search(
                    &mut Arena(&*world),
                    UnitHandle::from_u64(unit).expect("a citizen searches"),
                    any,
                ) {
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
            n.u(world, UnitHandle::opt_u64(result)).resource(world, unit);
        }
        SearchPause::Done(n, UnitHandle::opt_u64(result))
    }
    fn run(mut self, owner: &dyn GameWorld, unit: u64, sim_world: &mut crate::World) -> (u64, Option<u64>) {
        loop {
            self = match owner.update_in(sim_world, |world| self.advance(world, unit)) {
                SearchPause::Clear(group) => {
                    super::group_obj::clear(&mut super::group_host::GameGroups::for_owner(owner), group, sim_world);
                    Self::Storage(super::rust_goal::StorageRequest::Cleared)
                }
                SearchPause::Publish(notes, next) => {
                    notes.publish(sim_world);
                    next
                }
                SearchPause::Done(n, result) => {
                    n.commit(sim_world);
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
                        n.commit(sim_world);
                        let taken = cursor.request.taken;
                        if search.result.is_none() && cursor.fixed.is_some() && !taken.is_empty() {
                            let mine = match shuffle {
                                Some(order) => order.first(owner, taken, sim_world),
                                None => taken.first().copied(),
                            };
                            return (0, mine);
                        }
                        if search.result.is_some() || cursor.fallback.is_none() {
                            return (UnitHandle::opt_u64(search.result), None);
                        }
                    }
                    Self::Resources(cursor)
                }
            }
        }
    }
}

/// `HasGatherPoint` (note 45).
pub(super) fn has_gather_point(
    owner: &dyn GameWorld,
    UnitQueries { class, unit }: UnitQueries,
    resource: u64,
    sim_world: &crate::World,
) -> bool {
    let (mut n, r) = prepare(
        owner,
        CaptureTag::HasGatherPoint,
        |n, w| {
            if n.is_on() {
                n.c(w, class).u(w, UnitHandle::opt_u64(unit)).u(w, resource);
            }
            unit.zip(UnitHandle::from_u64(resource)).is_some_and(|(unit, resource)| {
                super::citizen::has_gather_point(&mut super::citizen_host::Arena(w), unit, resource)
            })
        },
        sim_world,
    );
    n.i(i64::from(r));
    n.commit(sim_world);
    r
}

// ---- EEUnitClassTransports.cpp

/// `CanLoad` (note 8).
pub(super) fn can_load(
    owner: &dyn GameWorld,
    UnitQueries { class, unit: transport }: UnitQueries,
    unit: u64,
    sim_world: &mut crate::World,
) -> bool {
    let (mut n, boarding) = transport_input(
        owner,
        CaptureTag::CanLoad,
        class,
        |n, w| {
            n.c(w, class).u(w, UnitHandle::opt_u64(transport)).u(w, unit);
        },
        |map, cls| tr::Boarding::read(map, cls, transport, UnitHandle::from_u64(unit), sim_world),
        sim_world,
    );
    let r = boarding.finish(&mut ClsGame::new(owner), sim_world);
    n.i(i64::from(r));
    n.commit(sim_world);
    r
}

/// `CanUnloadNear` (note 9).
pub(super) fn can_unload_near(
    owner: &dyn GameWorld,
    UnitQueries { class, unit: transport }: UnitQueries,
    cargo: u64,
    [unload, first, destination]: [[i32; 2]; 3],
    sim_world: &mut crate::World,
) -> bool {
    let (mut n, trial) = transport_input(
        owner,
        CaptureTag::CanUnloadNear,
        class,
        |n, w| {
            n.c(w, class).u(w, UnitHandle::opt_u64(transport)).u(w, cargo).t(unload).t(first).t(destination);
        },
        |map, cls| tr::Trial::read(map, cls, transport, UnitHandle::from_u64(cargo), unload, first, destination),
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
    n.commit(world);
    result
}

pub(super) fn navy_yard_facing_in(world: &crate::World, x: i32, y: i32) -> i32 {
    let mut n = note(world, CaptureTag::NavyYardFacing);
    n.i(i64::from(x)).i(i64::from(y));
    let result = super::cls_building::navy_yard_facing(world, x as u32, y as u32);
    n.i(i64::from(result));
    n.commit(world);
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
    n.commit(world);
    result
}

/// `FindNearestTargetBuilding` (note 35).
pub(super) fn nearest_target_building(world: &crate::World, class: Option<UnitClassHandle>, unit: u64) -> u64 {
    let mut n = note(world, CaptureTag::FindNearestTargetBuilding);
    if n.is_on() {
        n.c(world, class).u(world, unit);
    }
    let result = super::ucb_gate::nearest_target_building(world, unit);
    if n.is_on() {
        n.u(world, result);
    }
    n.commit(world);
    result
}

/// `DoesWallGateFit` (note 25): `units` a gate body's unit list (the units in the way, out).
pub(super) fn wall_gate_fit(
    owner: &dyn GameWorld,
    tile: [i32; 2],
    direction: i32,
    unit_type: u32,
    units: &mut Vec<u64>,
    sim_world: &crate::World,
) -> bool {
    super::uu_cases::read_records_in(
        owner,
        |reader| wall_gate_fit_in(reader, tile, direction, unit_type, units, sim_world),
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
    n.commit(reader.0);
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
    n.commit(world);
}

/// `AreEnemiesNear` (note 27) and `IsPasserNear` (note 28).
pub(super) fn gate_near_in(
    view: &mut super::uu_cases::View<'_>,
    class: Option<UnitClassHandle>,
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
        super::cls_building::passer_near(view, UnitHandle::from_u64(unit), sim_world)
    } else {
        super::cls_building::enemies_near(view, UnitHandle::from_u64(unit), sim_world)
    };
    n.i(i64::from(result));
    n.commit(view.0);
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
    n.commit(world);
    result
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
    n.commit(world);
    action
}

/// Resolve both effect posts in capture order before sampling either position.
pub fn gate_posts(world: &crate::World, class: &crate::world::UnitClass, gate: &crate::world::Unit) -> [u64; 2] {
    let query = UnitQueries { class: Some(class.as_handle()), unit: gate.key() };
    [GatePart::FirstPost, GatePart::SecondPost].map(|part| gate_part(world, query, part))
}

/// `EEUnitClass::GetPart(gate, index)` (note 29): piece 0..4 of a gate along its linked chain (2 the gate itself, 4
/// the last linked, 0 the one before it, 3 and 1 the fourth and second parts; 0 for another index).
pub(super) fn gate_part(world: &crate::World, UnitQueries { class, unit: gate }: UnitQueries, part: GatePart) -> u64 {
    let mut n = note(world, CaptureTag::GatePart);
    n.c(world, class).u(world, UnitHandle::opt_u64(gate)).i(part as i64);
    let part = crate::units::uc_rest::gate_parts(world, gate)[part as usize];
    n.u(world, UnitHandle::opt_u64(part));
    n.commit(world);
    UnitHandle::opt_u64(part)
}

// ---- EEUnitClass.cpp: the shot and the attacked reaction with their CBXA records (units round 11)

/// `FireShot(unit)`: the world plan's shot (ee_combat world.rs fire_shot over the world host), then its CBXA record
/// with the shot's target.
pub(crate) fn fire_shot(owner: &dyn GameWorld, UnitQueries { class, unit }: UnitQueries, sim_world: &mut crate::World) {
    crate::combat::world::ShotTrigger::Direct { class }.run(owner, unit, sim_world);
}
