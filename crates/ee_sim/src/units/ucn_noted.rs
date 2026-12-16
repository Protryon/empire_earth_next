//! TEST ONLY notes around the unit classes' bodies (UCBD; the units' lane, round 10): each `ee_units_ucn_*` is an
//! `EEUnitClass` member's (or a building helper's) note and its body, the words in the order the C++ wrapper wrote
//! them (ee/EEUnitClassKinds.h `EEUCNote` until this round): the inputs, the body's call, the outputs. The note
//! builder is ucbd_note.rs's [`Note`]; the world it reads is the views ([`W`]).

use crate::combat::capture_units::game::{capture_read_for, ReadCapture};
use crate::combat::cg_query::CaptureScope;
use crate::units::rec::unit_view;
use crate::units::ucbd_note::{Note, NoteWorld};
use crate::world::RecordRead;

/// The views a note reads.
struct W;

impl NoteWorld for W {
    fn unit_id(&mut self, unit: u64) -> u32 {
        RecordRead::scope(|t| unit_view(t, unit).map_or(0, |u| u.id()))
    }
    fn class_type(&mut self, class: u64) -> u32 {
        crate::units::uu_host::class_read(class, |c| c.unit_type() as u32)
    }
    fn path(&mut self, unit: u64) -> Vec<[f32; 5]> {
        crate::units::waypoints::with_list(unit, |list| {
            (0..list.len())
                .filter_map(|i| list.get(i))
                .map(|w| [w.location[0], w.location[1], w.location[2], w.distance, w.start_distance])
                .collect()
        })
        .unwrap_or_default()
    }
    fn location(&mut self, unit: u64) -> [f32; 3] {
        RecordRead::scope(|t| unit_view(t, unit).map_or([0.0; 3], |u| u.location()))
    }
    fn goal(&mut self, unit: u64) -> Option<(u8, Option<[f32; 3]>)> {
        let goal = RecordRead::scope(|t| unit_view(t, unit).map_or(0, |u| u.goal_handle()));
        if goal == 0 {
            return None;
        }
        let kind = RecordRead::scope(|t| unit_view(t, unit).and_then(|u| u.goal()).map_or(0, |g| g.0));
        // EEGoalHasLocation: a location goal or a heal goal
        let point = (kind == crate::units::location::GOAL_LOCATION || kind == crate::combat::goal_heal::GOAL_HEAL_UNIT)
            .then(|| {
                let p = crate::units::goal_calls::ee_units_goal_location_point_any(goal);
                [p.x, p.y, p.z]
            });
        Some((kind, point))
    }
    fn home_base(&mut self, unit: u64) -> u64 {
        RecordRead::scope(|t| unit_view(t, unit).map_or(0, |u| u.home_base_handle()))
    }
    fn resource(&mut self, unit: u64) -> (i32, u32) {
        RecordRead::scope(|t| {
            unit_view(t, unit).map_or((0, 0), |u| (u.resource_amount() as i32, u.resource_type() as u32))
        })
    }
}

fn note(kind: u32) -> Note {
    // Geometry can run without a session. Keep just the active stream and
    // recording handles across callbacks, so a reset can replace diagnostics.
    RecordRead::scope(|read| {
        read.inspect(|world| Some(Note::for_session(kind, &world.unit_diagnostics, &world.shared.recording)))
    })
    .unwrap_or_else(|| Note::begin(None, kind))
}

fn done(n: Note) {
    n.commit();
}

use crate::units::uck_kinds as k;

// ---- EEUnitClassKinds.cpp's dispatchers

/// `CanUnloadAt` (note 2).
pub fn ee_units_ucn_can_unload_at(
    owner: &dyn crate::world::game_hooks::GameWorld,
    class: u64,
    transport: u64,
    x: i32,
    y: i32,
) -> bool {
    let mut n = note(2);
    n.c(&mut W, class).u(&mut W, transport).i(i64::from(x)).i(i64::from(y));
    let r = crate::units::cls_host::ee_units_tr_can_unload_at(owner, class, transport, x, y);
    n.i(i64::from(r));
    done(n);
    r
}

/// `FilterLoadable` (note 6) over Rust lists (units round 22: the uh host's lists were C++ vectors).
pub fn filter_loadable_list(
    owner: &dyn crate::world::game_hooks::GameWorld,
    class: u64,
    units: &mut Vec<u64>,
    transport: u64,
    rejected: &mut Vec<u64>,
) {
    let mut n = note(6);
    n.c(&mut W, class).ul(&mut W, units).u(&mut W, transport).ul(&mut W, rejected);
    crate::units::cls_host::tr_filter_loadable_list(owner, class, units, transport, rejected);
    n.ul(&mut W, units).ul(&mut W, rejected);
    done(n);
}

/// `FindBoardingLocation` (note 32).
pub fn ee_units_ucn_boarding_location(
    owner: &dyn crate::world::game_hooks::GameWorld,
    class: u64,
    unit: u64,
    transport: u64,
    at: &[f32; 3],
    out: &mut [f32; 3],
) -> bool {
    let mut n = note(32);
    n.c(&mut W, class).u(&mut W, unit).u(&mut W, transport).p(*at);
    let r = crate::units::uck_kinds::game::boarding_location_at(owner, [class, unit, transport], *at, out);
    n.i(i64::from(r));
    n.p(*out);
    done(n);
    r
}

/// `FindRendezvousTiles` (note 4).
pub fn ee_units_ucn_rendezvous_tiles(
    owner: &dyn crate::world::game_hooks::GameWorld,
    class: u64,
    units: &[u64],
    transport: u64,
    out_transport: &mut [i32; 2],
    out_unit: &mut [i32; 2],
) {
    let mut n = note(4);
    n.c(&mut W, class).ul(&mut W, units).u(&mut W, transport);
    crate::units::cls_host::ee_units_tr_rendezvous_tiles(owner, class, units, transport, out_transport, out_unit);
    n.t(*out_transport).t(*out_unit);
    done(n);
}

/// `FindUnloadTiles` (note 5).
pub fn ee_units_ucn_unload_tiles(
    owner: &dyn crate::world::game_hooks::GameWorld,
    class: u64,
    transport: u64,
    destination: [i32; 2],
    out_unload: &mut [i32; 2],
    out_first: &mut [i32; 2],
    out_tile: &mut [i32; 2],
) {
    let mut n = note(5);
    n.c(&mut W, class).u(&mut W, transport).t(destination);
    crate::units::cls_host::ee_units_tr_unload_tiles(
        owner,
        class,
        transport,
        destination,
        out_unload,
        out_first,
        out_tile,
    );
    n.t(*out_unload).t(*out_first).t(*out_tile);
    done(n);
}

#[repr(u32)]
enum ClassNote {
    HeightAt = 11,
    SurroundingTiles = 31,
    NearestTargetBuilding = 35,
    HasGatherPoint = 45,
}

fn class_unit_note(owner: &dyn crate::world::game_hooks::GameWorld, kind: ClassNote, class: u64, unit: u64) -> Note {
    owner.inspect(|w| {
        let mut note = Note::for_session(kind as u32, &w.unit_diagnostics, &w.shared.recording);
        if note.is_on() {
            let ty = if class == 0 {
                -2
            } else {
                w.unit_classes().by_handle(class).map_or(0, |c| i64::from(c.fields.mUnitType))
            };
            let id = if unit == 0 { -2 } else { w.units().get_by_handle(unit).map_or(0, |u| i64::from(u.rts.mUnitID)) };
            note.i(ty).i(id);
        }
        note
    })
}
/// `GetHeightAt` (note 11).
pub fn ee_units_ucn_height_at_in(
    owner: &dyn crate::world::game_hooks::GameWorld,
    class: u64,
    unit: u64,
    x: f32,
    y: f32,
    z: f32,
) -> f32 {
    let mut n = class_unit_note(owner, ClassNote::HeightAt, class, unit);
    n.p([x, y, z]);
    let r = crate::units::cls_host::ee_units_cls_height_at(owner, class, unit, x, y, z);
    n.f(r);
    done(n);
    r
}

/// `GetSurroundingTiles` (note 31) records the caller’s tiles before and after the body.
pub fn ee_units_ucn_surrounding_tiles(
    owner: &dyn crate::world::game_hooks::GameWorld,
    class: u64,
    unit: u64,
    tiles: &mut Vec<[i32; 2]>,
    corners: i32,
    append: bool,
) {
    let mut n = class_unit_note(owner, ClassNote::SurroundingTiles, class, unit);
    n.i(i64::from(corners)).i(i64::from(append)).ts(tiles);
    k::game::collect_surrounding(owner, (class, unit), i64::from(corners), append, tiles);
    n.ts(tiles);
    done(n);
}

/// `HasArrived` (note 7).
pub fn ee_units_ucn_has_arrived(owner: &dyn crate::world::game_hooks::GameWorld, unit: u64, value: f32) -> bool {
    let mut n = owner.inspect(|w| Note::for_session(7, &w.unit_diagnostics, &w.shared.recording));
    let r = k::game::has_arrived(owner, unit, value, &mut n);
    n.i(i64::from(r));
    done(n);
    r
}

/// `HasRoom` (note 10).
pub fn ee_units_ucn_has_room(
    owner: &dyn crate::world::game_hooks::GameWorld,
    class: u64,
    unit: u64,
    cargo: u64,
) -> bool {
    let mut n = note(10);
    n.c(&mut W, class).u(&mut W, unit).u(&mut W, cargo);
    let r = k::game::has_room(owner, class, unit, cargo);
    n.i(i64::from(r));
    done(n);
    r
}

/// `SelectUnitToRelease` (note 30).
pub fn ee_units_ucn_select_to_release(class: u64, unit: u64) -> bool {
    let mut n = note(30);
    n.c(&mut W, class).u(&mut W, unit);
    let r = k::game::select_to_release(class, unit);
    n.i(i64::from(r));
    done(n);
    r
}

// ---- EEUnitClassAir.cpp: the landable's flight

/// `LandableReturnToAirport` (note 19).
pub fn ee_units_ucn_return_to_airport(owner: &dyn crate::world::game_hooks::GameWorld, class: u64, unit: u64) -> bool {
    let mut n = note(19);
    n.c(&mut W, class).s(&mut W, unit);
    let r = crate::units::cls_carrier_host::ee_units_cr_return_to_airport(owner, class, unit) != 0;
    n.i(i64::from(r));
    n.s(&mut W, unit);
    done(n);
    r
}

/// `RouteDockWaypoint` (note 20).
pub fn ee_units_ucn_route_dock_waypoint(owner: &dyn crate::world::game_hooks::GameWorld, class: u64, unit: u64) {
    let mut n = note(20);
    n.c(&mut W, class).s(&mut W, unit).home(&mut W, unit);
    crate::units::cls_carrier_host::ee_units_cr_route_dock_waypoint(owner, unit);
    n.s(&mut W, unit);
    done(n);
}

/// `IsBombOnTarget` (note 17).
pub fn ee_units_ucn_bomb_on_target(owner: &dyn crate::world::game_hooks::GameWorld, class: u64, unit: u64) -> bool {
    let mut n = note(17);
    n.c(&mut W, class).s(&mut W, unit);
    let r =
        crate::units::uca_air::bomb_on_target(&mut crate::units::uc_body::game::Game::for_owner(owner), class, unit);
    n.i(i64::from(r));
    done(n);
    r
}

/// `ApproachCarrier` (note 13).
pub fn ee_units_ucn_approach_carrier(
    owner: &dyn crate::world::game_hooks::GameWorld,
    class: u64,
    unit: u64,
    steep: bool,
) {
    let mut n = note(13);
    n.c(&mut W, class).s(&mut W, unit).home(&mut W, unit).i(i64::from(steep));
    crate::units::cls_carrier_host::ee_units_cr_approach_carrier(owner, class, unit, u8::from(steep));
    n.s(&mut W, unit);
    done(n);
}

/// `TakeOffFromCarrier` (note 14): the unit's state and its model's scale after.
pub fn ee_units_ucn_take_off_from_carrier(owner: &dyn crate::world::game_hooks::GameWorld, class: u64, unit: u64) {
    let mut n = note(14);
    n.c(&mut W, class).s(&mut W, unit).home(&mut W, unit);
    crate::units::cls_carrier_host::ee_units_cr_take_off_from_carrier(owner, class, unit);
    // SAFETY: the live complex unit
    let scale = RecordRead::scope(|t| unit_view(t, unit).map_or(0.0, |u| u.model_scale()));
    n.s(&mut W, unit).f(scale);
    done(n);
}

/// `GetNextFlightState` (note 12).
pub fn ee_units_ucn_next_flight_state(owner: &dyn crate::world::game_hooks::GameWorld, class: u64, unit: u64) -> u32 {
    let mut n = note(12);
    n.c(&mut W, class).s(&mut W, unit);
    let r = crate::units::cls_host::ee_units_cls_next_flight_state(owner, unit);
    n.i(i64::from(r));
    done(n);
    r
}

/// `ApproachRunway` (note 15).
pub fn ee_units_ucn_approach_runway(
    owner: &dyn crate::world::game_hooks::GameWorld,
    class: u64,
    unit: u64,
    dx: i32,
    dy: i32,
) {
    let mut n = note(15);
    n.c(&mut W, class).s(&mut W, unit).home(&mut W, unit).i(i64::from(dx)).i(i64::from(dy));
    crate::units::cls_host::ee_units_cls_approach_runway(owner, class, unit, dx, dy);
    n.s(&mut W, unit);
    done(n);
}

/// `TakeOffFromRunway` (note 16).
pub fn ee_units_ucn_take_off_from_runway(
    owner: &dyn crate::world::game_hooks::GameWorld,
    class: u64,
    unit: u64,
    dx: i32,
    dy: i32,
) {
    let mut n = note(16);
    n.c(&mut W, class).s(&mut W, unit).i(i64::from(dx)).i(i64::from(dy));
    crate::units::cls_host::ee_units_cls_take_off_from_runway(owner, class, unit, dx, dy);
    n.s(&mut W, unit);
    done(n);
}

/// `IsAwayFromGoal` (note 18).
pub fn ee_units_ucn_away_from_goal(owner: &dyn crate::world::game_hooks::GameWorld, class: u64, unit: u64) -> bool {
    let mut n = note(18);
    n.c(&mut W, class).s(&mut W, unit).home(&mut W, unit);
    let r = crate::units::cls_carrier_host::ee_units_cr_is_away_from_goal(owner, unit) != 0;
    n.i(i64::from(r));
    done(n);
    r
}

// ---- EEUnitClassPeople.cpp: the citizens' searches

/// `FindResourceOfKind` (note 41), excluding units already taken by this goal.
#[allow(clippy::too_many_arguments)]
pub fn ee_units_ucn_resource_of_kind(
    owner: &dyn crate::world::game_hooks::GameWorld,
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
    let mut n = note(41);
    n.c(&mut W, class).u(&mut W, unit).u(&mut W, center).u(&mut W, wanted).i(i64::from(range)).i(i64::from(kind));
    n.ul(&mut W, units).i(i64::from(farms));
    let r = crate::units::citizen_host::find_resource_of_kind_in(
        owner, category, unit, center, wanted, range, kind, units, farms,
    );
    n.u(&mut W, r);
    done(n);
    r
}

/// `FindStorage` (note 43).
pub fn ee_units_ucn_find_storage(
    owner: &dyn crate::world::game_hooks::GameWorld,
    class: u64,
    unit: u64,
    any_storage: bool,
) -> u64 {
    let mut n = note(43);
    n.c(&mut W, class).u(&mut W, unit).i(i64::from(any_storage)).resource(&mut W, unit);
    let r = crate::units::citizen_host::find_storage_in(owner, unit, any_storage);
    n.u(&mut W, r).resource(&mut W, unit);
    done(n);
    r
}

/// `HasGatherPoint` (note 45).
pub fn ee_units_ucn_has_gather_point(
    owner: &dyn crate::world::game_hooks::GameWorld,
    class: u64,
    unit: u64,
    resource: u64,
) -> bool {
    let mut n = class_unit_note(owner, ClassNote::HasGatherPoint, class, unit);
    if n.is_on() {
        let id = if resource == 0 {
            -2
        } else {
            owner.inspect(|w| w.units().get_by_handle(resource).map_or(0, |u| i64::from(u.rts.mUnitID)))
        };
        n.i(id);
    }
    let r = crate::units::citizen_host::has_gather_point_in(owner, unit, resource);
    n.i(i64::from(r));
    done(n);
    r
}

// ---- EEUnitClassTransports.cpp

/// `CanLoad` (note 8).
pub fn ee_units_ucn_can_load(
    owner: &dyn crate::world::game_hooks::GameWorld,
    class: u64,
    transport: u64,
    unit: u64,
) -> bool {
    let mut n = note(8);
    n.c(&mut W, class).u(&mut W, transport).u(&mut W, unit);
    let r = crate::units::cls_host::ee_units_tr_can_load(owner, class, transport, unit);
    n.i(i64::from(r));
    done(n);
    r
}

/// `CanUnloadNear` (note 9).
pub fn ee_units_ucn_can_unload_near(
    owner: &dyn crate::world::game_hooks::GameWorld,
    class: u64,
    transport: u64,
    cargo: u64,
    unload: [i32; 2],
    first: [i32; 2],
    destination: [i32; 2],
) -> bool {
    let mut n = note(9);
    n.c(&mut W, class).u(&mut W, transport).u(&mut W, cargo).t(unload).t(first).t(destination);
    let r =
        crate::units::cls_host::ee_units_tr_can_unload_near(owner, class, transport, cargo, unload, first, destination);
    n.i(i64::from(r));
    n.s(&mut W, cargo);
    done(n);
    r
}

// ---- EEUnitClassBuildings.cpp: the docks', gates' and walls' helpers

fn record_facing(tag: u32, x: i32, y: i32, compute: impl FnOnce() -> i32) -> i32 {
    let mut n = note(tag);
    n.i(i64::from(x)).i(i64::from(y));
    let facing = compute();
    n.i(i64::from(facing));
    done(n);
    facing
}

pub fn dock_facing(owner: &dyn crate::world::game_hooks::GameWorld, x: i32, y: i32) -> i32 {
    record_facing(23, x, y, || crate::units::cls_host::ee_units_cls_dock_facing(owner, x as u32, y as u32))
}

pub fn navy_yard_facing(owner: &dyn crate::world::game_hooks::GameWorld, x: i32, y: i32) -> i32 {
    record_facing(22, x, y, || crate::units::cls_host::ee_units_cls_navy_yard_facing(owner, x as u32, y as u32))
}

pub fn facing_quarter(owner: Option<&dyn crate::world::game_hooks::GameWorld>, x: i32, y: i32) -> i32 {
    record_facing(21, x, y, || crate::units::cls_host::ee_units_cls_facing_quarter(owner, x, y))
}

/// `FindNearestTargetBuilding` (note 35).
pub fn ee_units_ucn_nearest_target_building(
    owner: &dyn crate::world::game_hooks::GameWorld,
    class: u64,
    unit: u64,
) -> u64 {
    let mut n = class_unit_note(owner, ClassNote::NearestTargetBuilding, class, unit);
    let r = super::ucb_gate::nearest_target_building(&mut super::ucb_gate::game::OwnedGate(owner), class, unit);
    n.u(&mut W, r);
    done(n);
    r
}

/// `EEDoesWallGateFit` (note 25): `units` a gate body's unit list (the units in the way, out).
pub fn ee_units_ucn_wall_gate_fit(
    owner: &dyn crate::world::game_hooks::GameWorld,
    x: i32,
    y: i32,
    direction: i32,
    unit_type: u32,
    units: &mut Vec<u64>,
) -> bool {
    let mut n = owner.inspect(|w| Note::for_session(25, &w.unit_diagnostics, &w.shared.recording));
    n.t([x, y]).i(i64::from(direction)).i(i64::from(unit_type));
    let r = crate::units::ucb_gate::game::fit(owner, [x, y], direction, unit_type, units);
    n.i(i64::from(r));
    n.i(units.len() as i64);
    if n.is_on() {
        owner.inspect(|world| {
            for &unit in units.iter() {
                let id = if unit == 0 {
                    -2
                } else {
                    crate::world::UnitView::from_world_handle(world, unit).map_or(0, |u| i64::from(u.id()))
                };
                n.i(id);
            }
        });
    }
    done(n);
    r
}

/// `EEGetWallGateTiles` (note 33) appended to a Rust-owned list (the ghost preview's: units round 16, was
/// EEGhostUnit.cpp's `sGhostPoints`).
pub(crate) fn wall_gate_tiles_into(x: i32, y: i32, direction: i32, tiles: &mut Vec<[i32; 2]>) {
    fn list(n: &mut Note, tiles: &[[i32; 2]]) {
        n.i(tiles.len() as i64);
        for t in tiles {
            n.t(*t);
        }
    }
    let mut n = note(33);
    n.t([x, y]).i(i64::from(direction));
    list(&mut n, tiles);
    tiles.extend(crate::units::cls_building::wall_gate_tiles([x, y], direction));
    list(&mut n, tiles);
    done(n);
}

/// `AreEnemiesNear` (note 27) and `IsPasserNear` (note 28).
pub fn ee_units_ucn_gate_near(
    owner: &dyn crate::world::game_hooks::GameWorld,
    class: u64,
    unit: u64,
    passers: bool,
) -> bool {
    let mut n = note(if passers { 28 } else { 27 });
    n.c(&mut W, class).u(&mut W, unit);
    let r = crate::units::cls_host::ee_units_cls_gate_near(owner, unit, passers);
    n.i(i64::from(r));
    done(n);
    r
}

/// `EEAreTilesLevel` (note 26) over a tile list.
pub(crate) fn tiles_level(owner: &dyn crate::world::game_hooks::GameWorld, tiles: &[[i32; 2]]) -> bool {
    let mut n = owner.inspect(|w| Note::for_session(26, &w.unit_diagnostics, &w.shared.recording));
    n.i(tiles.len() as i64);
    for t in tiles {
        n.t(*t);
    }
    let r = crate::units::cls_host::tiles_level(owner, tiles);
    n.i(i64::from(r));
    done(n);
    r
}

// ---- EEUnitClass.cpp: the facing test's host-read record

/// FacesTarget owns the query record, including its nested FacesPoint.
pub fn ee_units_ucn_faces_target(
    owner: Option<&dyn crate::world::game_hooks::GameWorld>,
    class: u64,
    unit: u64,
    target: u64,
    tolerance: bool,
) -> bool {
    use crate::units::uc_body::game::Game;
    let capture = CaptureScope::default().in_query();
    let faces = match owner {
        Some(owner) => {
            let mut host = Game::for_owner(owner);
            host.capture = capture;
            crate::units::uc_rest::faces_target(&mut host, class, unit, target, tolerance)
        }
        None => crate::units::uc_rest::faces_target(
            &mut Game { capture, ..Default::default() },
            class,
            unit,
            target,
            tolerance,
        ),
    };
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
pub fn ee_units_ucn_faces_point(
    owner: Option<&dyn crate::world::game_hooks::GameWorld>,
    class: u64,
    unit: u64,
    x: f32,
    y: f32,
    tolerance: bool,
) -> bool {
    faces_point(owner, CaptureScope::default(), class, unit, x, y, tolerance)
}

pub(crate) fn faces_point(
    owner: Option<&dyn crate::world::game_hooks::GameWorld>,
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

/// FindImpactUnit records the result after the query has completed.
pub fn ee_units_ucn_impact_unit(owner: &dyn crate::world::game_hooks::GameWorld, unit: u64) -> u64 {
    let found = crate::combat::cg_query::cgq_impact_unit(owner, unit);
    crate::combat::capture_units::game::capture_impact(owner, unit, found);
    found
}

// ---- EEUnitClassBuildings.cpp: the gate pieces (units round 11; the C++ EEUCNote's last two users)

/// `EETurnGatePart(transformation, direction, index)` (note 24): the piece's animation; a turning piece faces its
/// yaw (`SetOrientationYPR(yaw, 0, 0)`).
pub fn turn_gate_part(t: &mut ee_base::math::types::GeTransformation, direction: i32, index: i32) -> i32 {
    let mut n = note(24);
    n.i(i64::from(direction)).i(i64::from(index));
    let (action, turn) = crate::units::cls_building::gate_part_turn(direction, index);
    if let Some(yaw) = turn {
        t.set_orientation(ee_base::math::transform::RotationOrder::Ypr, yaw, 0.0, 0.0);
    }
    n.i(i64::from(action)).f(t.yaw());
    done(n);
    action
}

/// `EEUnitClass::GetPart(gate, index)` (note 29): piece 0..4 of a gate along its linked chain (2 the gate itself, 4
/// the last linked, 0 the one before it, 3 and 1 the fourth and second parts; 0 for another index).
pub fn ee_units_ucn_gate_part(class: u64, gate: u64, index: i32) -> u64 {
    use crate::units::uc_rest as r;
    let mut n = note(29);
    n.c(&mut W, class).u(&mut W, gate).i(i64::from(index));
    let part = match index {
        4 => r::game::last_linked(gate),
        3 => r::game::fourth_part(gate),
        2 => gate,
        1 => r::game::second_part(gate),
        // GetLastLinkedCarrier: the last linked part's previous part
        0 => {
            let last = r::game::last_linked(gate);
            RecordRead::scope(|t| unit_view(t, last).map_or(0, |u| u.previous_part_handle()))
        }
        _ => 0,
    };
    n.u(&mut W, part);
    done(n);
    part
}

// ---- EEUnitClass.cpp: the shot and the attacked reaction with their CBXA records (units round 11)

/// `FireShot(unit)`: the world plan's shot (ee_combat world.rs fire_shot over the world host), then its CBXA record
/// with the shot's target.
pub fn ee_units_ucn_fire_shot(owner: &dyn crate::world::game_hooks::GameWorld, class: u64, unit: u64) {
    use crate::combat::cg_query as q;
    crate::combat::cg_context::with_stored_query_for(Some(owner), unit, class, |h| {
        crate::combat::world::fire_shot(h, unit)
    });
    let target = q::shot_target_for(Some(owner), unit);
    use crate::combat::capture_units::game::{capture_x_action_for, XActionCapture};
    capture_x_action_for(owner, XActionCapture { func: q::EE_COMBAT_XA_FIRE_SHOT, unit, target, before: 0 });
}

/// `Attacked(unit)`: the world plan's reaction (world.rs attacked), then its CBXA record with the last attacker's id
/// from before it (0: none).
pub fn ee_units_ucn_attacked(owner: &dyn crate::world::game_hooks::GameWorld, class: u64, unit: u64) {
    use crate::combat::capture_units::game::{capture_x_action_for, XActionCapture};
    let before = owner.inspect(|world| {
        let units = world.units();
        units
            .get_by_handle(unit)
            .and_then(|u| u.complex.mLastAttacker)
            .and_then(|id| units.get(id))
            .map_or(0, |u| u.rts.mUnitID)
    });
    crate::combat::cg_context::with_stored_query_for(Some(owner), unit, class, |h| {
        crate::combat::world::attacked(h, unit)
    });
    capture_x_action_for(
        owner,
        XActionCapture { func: crate::combat::cg_query::EE_COMBAT_XA_ATTACKED, unit, target: 0, before },
    );
}
