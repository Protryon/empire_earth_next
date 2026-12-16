//! TEST ONLY notes around the unit classes' bodies (UCBD; the units' lane, round 10): each `ee_units_ucn_*` is an
//! `EEUnitClass` member's (or a building helper's) note and its body, the words in the order the C++ wrapper wrote
//! them (ee/EEUnitClassKinds.h `EEUCNote` until this round): the inputs, the body's call, the outputs. The note
//! builder is ucbd_note.rs's [`Note`]; each phase borrows the issuing world.

use super::{
    cls_host::{ClsGame, TransportView},
    cls_transport::{self as tr, Cls},
    unit_queries::UnitQueries,
};
use crate::combat::capture_units::game::{capture_read_for, ReadCapture};
use crate::combat::cg_query::CaptureScope;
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
fn prepare<R>(owner: &dyn GameWorld, kind: CaptureTag, read: impl FnOnce(&mut Note, &crate::World) -> R) -> (Note, R) {
    owner.inspect(|world| {
        let mut n = note(world, kind);
        let value = read(&mut n, world);
        (n, value)
    })
}

fn begin(owner: &dyn GameWorld, kind: CaptureTag, inputs: impl FnOnce(&mut Note, &crate::World)) -> Note {
    prepare(owner, kind, |n, w| {
        if n.is_on() {
            inputs(n, w)
        }
    })
    .0
}

/// The flight and transport bodies may reenter. Copy the class only for
/// those calls and release the borrow before pathfinding or moving units.
fn class_input(
    owner: &dyn GameWorld,
    kind: CaptureTag,
    class: u64,
    inputs: impl FnOnce(&mut Note, &crate::World),
) -> (Note, Cls) {
    prepare(owner, kind, |n, w| {
        if n.is_on() {
            inputs(n, w);
        }
        Cls(super::host_fwd::class_fields_in(w, class).unwrap_or_default())
    })
}

enum ResultNote {
    State(u64),
    Takeoff(u64),
    Resource(u64),
    Storage { worker: u64, result: u64 },
}

impl ResultNote {
    fn commit(self, owner: &dyn GameWorld, mut n: Note) {
        if n.is_on() {
            let unit = match self {
                Self::State(unit) | Self::Takeoff(unit) | Self::Resource(unit) => unit,
                Self::Storage { worker, .. } => worker,
            };
            UnitQueries { unit, class: 0 }.inspect_target_for(owner, |target| {
                let w = target.world;
                match self {
                    Self::State(unit) => {
                        n.s(w, unit);
                    }
                    Self::Takeoff(unit) => {
                        let scale = target.view().map_or(0.0, |u| u.model_scale());
                        n.s(w, unit).f(scale);
                    }
                    Self::Resource(result) => {
                        n.u(w, result);
                    }
                    Self::Storage { worker, result } => {
                        n.u(w, result).resource(w, worker);
                    }
                }
            });
        }
        n.commit();
    }
}

use crate::units::uck_kinds as k;

// ---- EEUnitClassKinds.cpp's dispatchers

/// `CanUnloadAt` (note 2).
pub fn ee_units_ucn_can_unload_at(owner: &dyn GameWorld, class: u64, transport: u64, x: i32, y: i32) -> bool {
    let (mut n, r) = prepare(owner, CaptureTag::CanUnloadAt, |n, w| {
        if n.is_on() {
            n.c(w, class).u(w, transport).i(i64::from(x)).i(i64::from(y));
        }
        let mut view = TransportView::new(w);
        let cls = view.class(class);
        tr::can_unload_at(&mut view, cls, transport, x, y)
    });
    n.i(i64::from(r));
    n.commit();
    r
}

/// `FilterLoadable` does not invoke gameplay. Capture both lists before
/// and after filtering while the same transport and map are borrowed.
pub fn filter_loadable_list(
    owner: &dyn GameWorld,
    class: u64,
    units: &mut Vec<u64>,
    transport: u64,
    rejected: &mut Vec<u64>,
) {
    let (n, ()) = prepare(owner, CaptureTag::FilterLoadable, |n, w| {
        if n.is_on() {
            n.c(w, class).ul(w, units).u(w, transport).ul(w, rejected);
        }
        let mut view = TransportView::new(w);
        let cls = view.class(class);
        tr::filter_loadable(&mut view, cls, units, transport, rejected);
        if n.is_on() {
            n.ul(w, units).ul(w, rejected);
        }
    });
    n.commit();
}

/// `FindBoardingLocation` (note 32).
pub fn ee_units_ucn_boarding_location(
    owner: &dyn GameWorld,
    class: u64,
    unit: u64,
    transport: u64,
    at: &[f32; 3],
    out: &mut [f32; 3],
) -> bool {
    let mut n = begin(owner, CaptureTag::FindBoardingLocation, |n, w| {
        n.c(w, class).u(w, unit).u(w, transport).p(*at);
    });
    let r = crate::units::uck_kinds::game::boarding_location_at(owner, [class, unit, transport], *at, out);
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
) {
    let (mut n, cls) = class_input(owner, CaptureTag::FindRendezvousTiles, class, |n, w| {
        n.c(w, class).ul(w, units).u(w, transport);
    });
    tr::rendezvous_tiles(&mut ClsGame::new(owner), cls, units, transport, out_transport, out_unit);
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
) {
    let (mut n, cls) = class_input(owner, CaptureTag::FindUnloadTiles, class, |n, w| {
        n.c(w, class).u(w, transport).t(destination);
    });
    let mut out = [*out_unload, *out_first, *out_tile];
    if tr::unload_tiles(&mut ClsGame::new(owner), cls, transport, destination, &mut out) {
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
pub fn ee_units_ucn_has_room(owner: &dyn GameWorld, class: u64, unit: u64, cargo: u64) -> bool {
    let mut n = begin(owner, CaptureTag::HasRoom, |n, w| {
        n.c(w, class).u(w, unit).u(w, cargo);
    });
    let r = k::game::has_room(owner, class, unit, cargo);
    n.i(i64::from(r));
    n.commit();
    r
}

/// `SelectUnitToRelease` (note 30).
pub fn ee_units_ucn_select_to_release(owner: &dyn GameWorld, class: u64, unit: u64) -> bool {
    let (mut n, choice) = super::step::UnitStep::for_owner(owner, unit, |step| {
        let mut n = note(step.world, CaptureTag::SelectUnitToRelease);
        if n.is_on() {
            n.c(step.world, class).u(step.world, unit);
        }
        let choice = k::game::select_to_release(step.world, class, unit);
        (n, choice)
    });
    let selected = choice.is_some();
    if let Some(choice) = choice {
        super::ucb_release::finish_selection(&mut super::uc_body::game::Game::for_owner(owner), unit, choice);
    }
    n.i(i64::from(selected));
    n.commit();
    selected
}

// ---- EEUnitClassAir.cpp: the landable's flight

/// `LandableReturnToAirport` (note 19).
pub fn ee_units_ucn_return_to_airport(owner: &dyn GameWorld, class: u64, unit: u64) -> bool {
    let mut n = begin(owner, CaptureTag::LandableReturnToAirport, |n, w| {
        n.c(w, class).s(w, unit);
    });
    let r = crate::units::cls_carrier_host::ee_units_cr_return_to_airport(owner, class, unit) != 0;
    n.i(i64::from(r));
    ResultNote::State(unit).commit(owner, n);
    r
}

/// `RouteDockWaypoint` (note 20).
pub fn ee_units_ucn_route_dock_waypoint(owner: &dyn GameWorld, class: u64, unit: u64) {
    let n = begin(owner, CaptureTag::RouteDockWaypoint, |n, w| {
        n.c(w, class).s(w, unit).home(w, unit);
    });
    crate::units::cls_carrier_host::ee_units_cr_route_dock_waypoint(owner, unit);
    ResultNote::State(unit).commit(owner, n);
}

/// `IsBombOnTarget` (note 17).
pub fn ee_units_ucn_bomb_on_target(owner: &dyn GameWorld, class: u64, unit: u64) -> bool {
    let mut n = begin(owner, CaptureTag::IsBombOnTarget, |n, w| {
        n.c(w, class).s(w, unit);
    });
    let r =
        crate::units::uca_air::bomb_on_target(&mut crate::units::uc_body::game::Game::for_owner(owner), class, unit);
    n.i(i64::from(r));
    n.commit();
    r
}

/// `ApproachCarrier` (note 13).
pub fn ee_units_ucn_approach_carrier(owner: &dyn GameWorld, class: u64, unit: u64, steep: bool) {
    let n = begin(owner, CaptureTag::ApproachCarrier, |n, w| {
        n.c(w, class).s(w, unit).home(w, unit).i(i64::from(steep));
    });
    crate::units::cls_carrier_host::ee_units_cr_approach_carrier(owner, class, unit, u8::from(steep));
    ResultNote::State(unit).commit(owner, n);
}

/// `TakeOffFromCarrier` (note 14): the unit's state and its model's scale after.
pub fn ee_units_ucn_take_off_from_carrier(owner: &dyn GameWorld, class: u64, unit: u64) {
    let n = begin(owner, CaptureTag::TakeOffFromCarrier, |n, w| {
        n.c(w, class).s(w, unit).home(w, unit);
    });
    crate::units::cls_carrier_host::ee_units_cr_take_off_from_carrier(owner, class, unit);
    ResultNote::Takeoff(unit).commit(owner, n);
}

/// `GetNextFlightState` (note 12).
pub fn ee_units_ucn_next_flight_state(owner: &dyn GameWorld, class: u64, unit: u64) -> u32 {
    let mut n = begin(owner, CaptureTag::GetNextFlightState, |n, w| {
        n.c(w, class).s(w, unit);
    });
    let r = crate::units::cls_host::ee_units_cls_next_flight_state(owner, unit);
    n.i(i64::from(r));
    n.commit();
    r
}

/// `ApproachRunway` (note 15).
pub fn ee_units_ucn_approach_runway(owner: &dyn GameWorld, class: u64, unit: u64, dx: i32, dy: i32) {
    let (n, cls) = class_input(owner, CaptureTag::ApproachRunway, class, |n, w| {
        n.c(w, class).s(w, unit).home(w, unit).i(i64::from(dx)).i(i64::from(dy));
    });
    super::cls_air::approach_runway(&mut ClsGame::new(owner), class, &cls.0, unit, dx, dy);
    ResultNote::State(unit).commit(owner, n);
}

/// `TakeOffFromRunway` (note 16).
pub fn ee_units_ucn_take_off_from_runway(owner: &dyn GameWorld, class: u64, unit: u64, dx: i32, dy: i32) {
    let (n, cls) = class_input(owner, CaptureTag::TakeOffFromRunway, class, |n, w| {
        n.c(w, class).s(w, unit).i(i64::from(dx)).i(i64::from(dy));
    });
    super::cls_air::take_off_from_runway(&mut ClsGame::new(owner), class, &cls.0, unit, dx, dy);
    ResultNote::State(unit).commit(owner, n);
}

/// `IsAwayFromGoal` (note 18).
pub fn ee_units_ucn_away_from_goal(owner: &dyn GameWorld, class: u64, unit: u64) -> bool {
    let mut n = begin(owner, CaptureTag::IsAwayFromGoal, |n, w| {
        n.c(w, class).s(w, unit).home(w, unit);
    });
    let r = crate::units::cls_carrier_host::ee_units_cr_is_away_from_goal(owner, unit) != 0;
    n.i(i64::from(r));
    n.commit();
    r
}

// ---- EEUnitClassPeople.cpp: the citizens' searches

/// `FindResourceOfKind` (note 41), excluding units already taken by this goal.
#[allow(clippy::too_many_arguments)]
pub fn ee_units_ucn_resource_of_kind(
    owner: &dyn GameWorld,
    class: u64,
    category: u32,
    unit: u64,
    center: u64,
    wanted: u64,
    range: i32,
    kind: u32,
    units: &[u64],
    farms: bool,
) -> u64 {
    let n = begin(owner, CaptureTag::FindResourceOfKind, |n, w| {
        n.c(w, class).u(w, unit).u(w, center).u(w, wanted).i(i64::from(range)).i(i64::from(kind));
        n.ul(w, units).i(i64::from(farms));
    });
    let r = crate::units::citizen_host::find_resource_of_kind_in(
        owner, category, unit, center, wanted, range, kind, units, farms,
    );
    ResultNote::Resource(r).commit(owner, n);
    r
}

/// `FindStorage` (note 43).
pub fn ee_units_ucn_find_storage(owner: &dyn GameWorld, class: u64, unit: u64, any_storage: bool) -> u64 {
    let n = begin(owner, CaptureTag::FindStorage, |n, w| {
        n.c(w, class).u(w, unit).i(i64::from(any_storage)).resource(w, unit);
    });
    let r = crate::units::citizen_host::find_storage_in(owner, unit, any_storage);
    ResultNote::Storage { worker: unit, result: r }.commit(owner, n);
    r
}

/// `HasGatherPoint` (note 45).
pub fn ee_units_ucn_has_gather_point(owner: &dyn GameWorld, class: u64, unit: u64, resource: u64) -> bool {
    let mut n = begin(owner, CaptureTag::HasGatherPoint, |n, w| {
        n.c(w, class).u(w, unit).u(w, resource);
    });
    let r = crate::units::citizen_host::has_gather_point_in(owner, unit, resource);
    n.i(i64::from(r));
    n.commit();
    r
}

// ---- EEUnitClassTransports.cpp

/// `CanLoad` (note 8).
pub fn ee_units_ucn_can_load(owner: &dyn GameWorld, class: u64, transport: u64, unit: u64) -> bool {
    let (mut n, cls) = class_input(owner, CaptureTag::CanLoad, class, |n, w| {
        n.c(w, class).u(w, transport).u(w, unit);
    });
    let r = tr::can_load(&mut ClsGame::new(owner), cls, transport, unit);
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
) -> bool {
    let (mut n, cls) = class_input(owner, CaptureTag::CanUnloadNear, class, |n, w| {
        n.c(w, class).u(w, transport).u(w, cargo).t(unload).t(first).t(destination);
    });
    let r = tr::can_unload_near(&mut ClsGame::new(owner), cls, transport, cargo, unload, first, destination);
    n.i(i64::from(r));
    ResultNote::State(cargo).commit(owner, n);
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
) -> bool {
    super::uu_cases::read_records_in(owner, |reader| wall_gate_fit_in(reader, [x, y], direction, unit_type, units))
}

pub(super) fn wall_gate_fit_in(
    reader: &mut super::uu_cases::View<'_>,
    tile: [i32; 2],
    direction: i32,
    unit_type: u32,
    units: &mut Vec<u64>,
) -> bool {
    let mut n = note(reader.0, CaptureTag::DoesWallGateFit);
    n.t(tile).i(i64::from(direction)).i(i64::from(unit_type));
    let fits = super::ucb_gate::wall_gate_fit(reader, tile, direction, unit_type as i32, units);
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
pub(super) fn gate_near_in(view: &mut super::uu_cases::View<'_>, class: u64, unit: u64, passers: bool) -> bool {
    let tag = if passers { CaptureTag::IsPasserNear } else { CaptureTag::AreEnemiesNear };
    let mut n = note(view.0, tag);
    if n.is_on() {
        n.c(view.0, class).u(view.0, unit);
    }
    let result = if passers {
        super::cls_building::passer_near(view, unit)
    } else {
        super::cls_building::enemies_near(view, unit)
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

/// FacesTarget owns the query record, including its nested FacesPoint.
pub fn ee_units_ucn_faces_target(owner: &dyn GameWorld, class: u64, unit: u64, target: u64, tolerance: bool) -> bool {
    use crate::units::uc_body::game::Game;
    let capture = CaptureScope::default().in_query();
    let mut host = Game::for_owner(owner);
    host.capture = capture;
    let faces = crate::units::uc_rest::faces_target(&mut host, class, unit, target, tolerance);
    capture_read_for(
        owner,
        ReadCapture {
            which: 0,
            func: crate::combat::cg_query::EE_COMBAT_HR_FACES_TARGET,
            unit,
            target,
            result: i32::from(faces),
            extra: [0, 0, u32::from(tolerance)],
        },
    );
    faces
}

/// Standalone point queries record the point and tolerance.
pub fn ee_units_ucn_faces_point(owner: &dyn GameWorld, class: u64, unit: u64, x: f32, y: f32, tolerance: bool) -> bool {
    faces_point(owner, CaptureScope::default(), class, unit, x, y, tolerance)
}

pub(crate) fn faces_point(
    owner: &dyn GameWorld,
    scope: CaptureScope,
    class: u64,
    unit: u64,
    x: f32,
    y: f32,
    tolerance: bool,
) -> bool {
    use crate::combat::cg_query as q;
    let faces = q::faces_point_for(owner, (class, unit), (x, y), tolerance);
    if !scope.query {
        capture_read_for(
            owner,
            ReadCapture {
                which: 0,
                func: q::EE_COMBAT_HR_FACES_POINT,
                unit,
                target: 0,
                result: i32::from(faces),
                extra: [x.to_bits(), y.to_bits(), u32::from(tolerance)],
            },
        );
    }
    faces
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
pub fn ee_units_ucn_fire_shot(owner: &dyn GameWorld, class: u64, unit: u64) {
    use crate::combat::cg_query as q;
    crate::combat::cg_context::with_stored_query_for(owner, unit, class, |h| crate::combat::world::fire_shot(h, unit));
    use crate::combat::capture_units::game::{capture_x_action_for, XActionCapture};
    capture_x_action_for(owner, |world| XActionCapture {
        func: q::EE_COMBAT_XA_FIRE_SHOT,
        unit,
        target: q::shot_target_in(world, unit),
        before: 0,
    });
}

/// `Attacked(unit)`: the world plan's reaction (world.rs attacked), then its CBXA record with the last attacker's id
/// from before it (0: none).
pub fn ee_units_ucn_attacked(owner: &dyn GameWorld, class: u64, unit: u64) {
    use crate::combat::capture_units::game::{capture_x_action_for, XActionCapture};
    let before = crate::combat::cg_context::with_stored_query_for(owner, unit, class, |h| {
        crate::combat::world::attacked(h, unit)
    });
    capture_x_action_for(owner, |_| XActionCapture {
        func: crate::combat::cg_query::EE_COMBAT_XA_ATTACKED,
        unit,
        target: 0,
        before,
    });
}
