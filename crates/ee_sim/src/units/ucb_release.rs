//! The buildings' unit bodies over their C++ statements (the units' lane, round 7; were EEUnitClassBuildings.cpp):
//! `BuildingSelectUnitToRelease`, `NavalBuildingSelectUnitToRelease`, `ReleaseUnit` (an air base's, dock's or
//! carrier's exiting unit placed, given its goals and sent off), `BuildingUnitCreated`, `UpdateArmed`,
//! `PriestVirtualB8` (the temple's tick), `BuildingCreateUnit`/`BuildingCreateUnitAt`, the mining and space
//! buildings' creations, `BuildingGetSurroundingTiles`, `EEGetWallPiecePart`. Building-specific operations act on typed snapshots. Queue
//! entries are read again after callbacks, which can change the queues.

// `c_long` is 32 bits on Windows and 64 elsewhere: the casts are needed there
#![allow(clippy::unnecessary_cast)]

use crate::units::uc_anim::*;
use crate::units::uc_body::*;
use crate::units::uc_create::*;
use crate::units::uc_produce::*;
use ee_base::math::transform::RotationOrder;
use ee_base::math::types::GeTransformation;
use ee_base::math::um::{floor, floor_unsigned, um_cos};
use std::f32::consts::{FRAC_PI_2, PI};

const FAMILY_AIRCRAFT: i64 = 5;
const FAMILY_SPACE_FIGHTER: i64 = 0x39;
const FAMILY_BOMBER: i64 = 0x14;
const ACTION_FIND_UNEXPLORED_AREA: i64 = 11002;
const ACTION_TAKEOFF: i64 = 1000;
const ACTION_ATTACK_ENEMY_UNIT: i64 = 2001;
const ACTION_ATTACK_LOCATION: i64 = 2002;
const ACTION_TRACK_ENEMY_UNIT: i64 = 2011;
const ACTION_WAIT_FOR_RELOAD: i64 = 2021;
const ACTION_UNIT_ROTTING: i64 = 6002;
const ACTION_RESOURCES_ROTTING: i64 = 6001;
const ACTION_CONVERT_ENEMY_UNIT: i64 = 2004;
const UNIT_TYPE_PARATROOPER_PLANE: i64 = 0x2e1;
const UNIT_TYPE_NAVY_YARD: i64 = 0x41;
const UNIT_TYPE_DOCK: i64 = 0x24;
const UNIT_TYPE_AIRPORT: i64 = 0x42;
const UNIT_TYPE_SPACE_DOCK: i64 = 0x2d8;
const UNIT_TYPE_CAMERA_OBJECT: i64 = 0x167;
const CATEGORY_NAVAL_BUILDING: i64 = 0x15;
const CATEGORY_SPACE_BUILDING: i64 = 0x20;
const CATEGORY_AIRPLANE: i64 = 3;
const CATEGORY_PLANET_SPACESHIP: i64 = 0x22;
const GOAL_HEAL_UNIT: u8 = crate::unit_ids::EEUnitGoalKind::kGoalHealUnit as u8;
/// `kBuildingLift` (a building sits just above the ground)
const BUILDING_LIFT: f32 = 0.001;
/// the yaws of the four map quarters (kQuarterYaws; the exiting unit's by its base's facing)
const FACING_YAWS: [f32; 4] = [0.0, PI, -FRAC_PI_2, FRAC_PI_2];
const HALF_PI: f32 = FRAC_PI_2;

/// Snapshot taken before selecting a passenger or assigning its rally goals.
#[derive(Default, Clone, Copy)]
pub struct Passenger {
    id: i32,
    healed: bool,
    human: bool,
    detached: bool,
    goal: u64,
    family: i64,
    category: i64,
    paratrooper: bool,
    unit_type: i64,
}
#[derive(Default, Clone, Copy)]
pub struct Exit {
    id: u32,
    traffic: i32,
    facing: u32,
    category: i64,
    unit_type: i64,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Default)]
pub enum Rally {
    Attack,
    Explore,
    Location,
    #[default]
    Other,
}

pub trait UcbRust {
    fn passenger_at(&self, unit: u64, index: usize) -> u64;
    fn passenger(&self, cargo: u64) -> Passenger;
    fn computer_player(&self, unit: u64) -> bool;
    fn shift_mode(&self, unit: u64, queue: usize) -> bool;
    fn clear_orders(&mut self, cargo: u64, refresh: bool);
    fn queue_length(&self, unit: u64, queue: usize) -> usize;
    fn queued(&self, unit: u64, queue: usize, index: usize) -> u64;
    fn rally(&self, goal: u64) -> Rally;
    fn alive(&self, target: u64) -> bool;
    fn unload_goal(&mut self, cargo: u64, at: [i32; 2]) -> u64;
    fn exit(&self, unit: u64) -> Exit;
    fn find_passenger(&mut self, unit: u64, id: u32) -> u64;
    fn project_exit(&self, unit: u64, cargo: u64, matrix: &mut GeTransformation) -> Option<[f32; 3]>;
    fn scale_passenger(&mut self, cargo: u64, height: f32);
    fn unload(&mut self, unit: u64, id: u32, location: &GeTransformation) -> u64;
    fn return_to_base(&mut self, unit: u64, cargo: u64);
    fn set_home(&mut self, cargo: u64, base: u64);
    fn clear_built(&mut self, unit: u64);
    fn airport_quarter(&mut self, unit: u64) -> i32;
    fn navy_yard_facing(&mut self, unit: u64) -> i32;
    fn space_dock_yaw(&mut self, unit: u64) -> f32;
    fn quarter(&mut self, at: [i32; 2]) -> i32;
    fn runway(&mut self, unit: u64) -> ([i32; 2], i32);
    fn base_surrounding(&mut self, objects: (u64, u64), tiles: &mut Vec<[i32; 2]>, corners: i64, append: bool);
    fn try_mine(&mut self, mine: u64, other: u64) -> bool;
    fn disabled(&mut self, unit: u64) -> bool;
    fn moving(&mut self, unit: u64) -> bool;
    fn turn_turrets(&mut self, unit: u64);
    fn is_medic(&mut self, class: u64) -> bool;
    fn heal_search(&mut self, unit: u64);
    fn work(&mut self, unit: u64, goal: u64);
    fn regenerates(&mut self, unit: u64) -> bool;
    fn regenerate_power(&mut self, class: u64, unit: u64);
    fn converting(&mut self, unit: u64) -> bool;
    fn end_conversion(&mut self, class: u64, unit: u64);

    /// `ee_units_uu_block_ring(corners, x, y, width, height, tiles, append, 0)`
    fn block_ring(&mut self, corners: i32, ring: [i32; 4], tiles: &mut Vec<[i32; 2]>, append: bool);
}

/// The building's statements on its class and unit.
fn st<H: UcHost + ?Sized>(h: &mut H, class: u64, unit: u64) -> S<'_, H> {
    S { h, class, unit }
}

/// The queue a released aircraft's rally goal waits in (by its family): 1 fighters, 2 bombers, 4 paratroopers, 3
/// else
fn family_queue(family: i64, paratrooper: bool) -> usize {
    if family == FAMILY_AIRCRAFT || family == FAMILY_SPACE_FIGHTER {
        1
    } else if family == FAMILY_BOMBER {
        if paratrooper {
            4
        } else {
            2
        }
    } else {
        3
    }
}

/// `BuildingSelectUnitToRelease(unit)`: the first fully healed garrisoned unit that should leave picked as the
/// exiting unit; whether one was.
pub fn select_to_release<H: UcHost + UcbRust + ?Sized>(h: &mut H, class: u64, unit: u64) -> bool {
    let mut s = st(h, class, unit);
    let count = s.s(EE_UNITS_UC_CARGO_COUNT) as u32;
    for i in 0..count {
        let cargo = s.h.passenger_at(unit, i as usize);
        let p = s.h.passenger(cargo);
        if !p.healed {
            continue;
        }
        let queue = family_queue(p.family, p.paratrooper);
        let leave = p.human && !s.h.shift_mode(unit, queue) && s.b(EE_UNITS_UC_QUEUED_GOAL, queue as i64) != 0;
        let selected = leave || p.goal != 0;
        if selected {
            s.h.edit_unit(unit, UnitEdit::ExitingUnit(p.id));
            if p.goal != 0 && p.human && !p.detached {
                s.h.clear_orders(cargo, true);
            }
        }
        let goal = s.h.queued(cargo, 1, 0);
        if goal != 0 {
            let explore = s.h.rally(goal) == Rally::Explore;
            s.h.clear_orders(cargo, false);
            let id = s.h.passenger(cargo).id;
            s.h.edit_unit(unit, UnitEdit::ExitingUnit(id));
            if explore {
                s.ab(EE_UNITS_UC_START_ACTION, cargo, ACTION_FIND_UNEXPLORED_AREA);
                s.a(EE_UNITS_UC_ACTION_CHANGED, cargo);
            }
            return true;
        }
        if selected {
            return true;
        }
    }
    false
}

fn rally_goal(h: &(impl UcbRust + ?Sized), unit: u64) -> bool {
    let goal = h.queued(unit, 1, 0);
    goal != 0 && h.rally(goal) != Rally::Other
}

/// The first healed ship with a rally order or a computer-controlled goal can leave.
pub fn naval_select_to_release<H: UcHost + UcbRust + ?Sized>(h: &mut H, class: u64, unit: u64) -> bool {
    let count = st(h, class, unit).s(EE_UNITS_UC_CARGO_COUNT) as u32;
    for i in 0..count {
        let cargo = h.passenger_at(unit, i as usize);
        let p = h.passenger(cargo);
        if !p.healed {
            continue;
        }
        let ready = p.human && (rally_goal(h, cargo) || rally_goal(h, unit));
        if ready || (h.computer_player(unit) && p.goal != 0) {
            h.edit_unit(unit, UnitEdit::ExitingUnit(p.id));
            return true;
        }
    }
    false
}

/// A copy of a rally goal for `cargo`: an attack it suits on a living target cloned, else a move to the target's
/// tile; another goal it suits cloned, else a move to its location (`position` keeps it)
fn copy_goal<H: UcHost + UcbRust + ?Sized>(s: &mut S<'_, H>, goal: u64, cargo: u64, position: &mut [f32; 3]) -> u64 {
    if goal != 0 && s.h.rally(goal) == Rally::Attack {
        let attack = goal;
        if s.ab(EE_UNITS_UC_GOAL_SUITS, attack, cargo as i64) != 0 && s.a(EE_UNITS_UC_ATTACK_TARGET, attack) != 0 && {
            let target = s.a(EE_UNITS_UC_ATTACK_TARGET, attack) as u64;
            s.h.alive(target)
        } {
            s.a(EE_UNITS_UC_GOAL_CLONE, attack) as u64
        } else {
            let target = s.a(EE_UNITS_UC_ATTACK_TARGET, attack) as u64;
            let x = s.a(EE_UNITS_UC_UNIT_TILE_X, target) as i32 as f32;
            let target = s.a(EE_UNITS_UC_ATTACK_TARGET, attack) as u64;
            let y = s.a(EE_UNITS_UC_UNIT_TILE_Y, target) as i32 as f32;
            let mut f = [x, y, 0.0, 0.0];
            s.f(EE_UNITS_UC_NEW_LOCATION_2D, 0, 0, 0, &mut f) as u64
        }
    } else if s.ab(EE_UNITS_UC_GOAL_SUITS, goal, cargo as i64) != 0 {
        s.a(EE_UNITS_UC_GOAL_CLONE, goal) as u64
    } else {
        s.point(EE_UNITS_UC_GOAL_LOCATION, goal, 0, 0, position);
        let mut p = *position;
        s.point(EE_UNITS_UC_NEW_LOCATION, 0, 0, 0, &mut p) as u64
    }
}

/// A paratrooper plane's drop at `target`: an unload where the tile is free, else a move there
fn drop_goal<H: UcHost + UcbRust + ?Sized>(s: &mut S<'_, H>, cargo: u64, target: [f32; 3], last: bool) -> u64 {
    if last && crate::units::uc_rest::tile_free(s.h, floor_unsigned(target[0]), floor_unsigned(target[1])) {
        s.h.unload_goal(cargo, [target[0] as i32, target[1] as i32])
    } else {
        let mut p = target;
        s.point(EE_UNITS_UC_NEW_LOCATION, 0, 0, 0, &mut p) as u64
    }
}

/// `ReleaseUnit(unit)`: the exiting unit placed at the exit (runway, water or tag point), given the building's
/// rally goals or its own (else loaded back) and sent off from this home base.
pub fn release_unit<H: UcHost + UcbRust + ?Sized>(h: &mut H, class: u64, unit: u64) {
    let mut s = st(h, class, unit);
    let mut position = [0.0f32; 3];
    let mut t = GeTransformation::IDENTITY;
    s.location_matrix(EE_UNITS_UC_LOCATION_MATRIX, unit, &mut t.m);
    let mut queue = 0usize;
    let exit = s.h.exit(unit);
    let cargo_id = exit.id;
    if cargo_id == u32::MAX {
        return;
    }
    let water = exit.traffic == 3;
    let size = s.h.class_profile(class).tile_size as f32;
    position[0] = s.s(EE_UNITS_UC_PRODUCER_TILE_X) as i32 as f32 + size * 0.5;
    position[1] = s.s(EE_UNITS_UC_PRODUCER_TILE_Y) as i32 as f32 + size * 0.5;
    position[2] = if water { 0.0 } else { s.float(EE_UNITS_UC_TILE_HEIGHT, 0, 0) };
    let yaw;
    if exit.traffic == 1 || water {
        yaw = FACING_YAWS[exit.facing.min(3) as usize];
        if water {
            position[0] -= 2.0 * um_cos(HALF_PI - yaw);
            position[1] += 2.0 * um_cos(yaw);
        }
    } else {
        yaw = t.orientation().yaw;
        let points = s.s(EE_UNITS_UC_TAG_LIST);
        let cargo = s.h.find_passenger(unit, cargo_id);
        if cargo != 0 {
            if points != 0 {
                if let Some(at) = s.h.project_exit(unit, cargo, &mut t) {
                    position = at;
                }
            }
            s.h.scale_passenger(cargo, position[2]);
        }
    }
    t.m[0][3] = position[0];
    t.m[1][3] = position[1];
    t.m[2][3] = position[2];
    t.set_orientation(RotationOrder::Ypr, yaw, 0.0, 0.0);
    let cargo = s.h.unload(unit, cargo_id, &t);
    s.h.edit_unit(cargo, UnitEdit::Orientation(ee_base::math::types::GeOrientation { yaw, pitch: 0.0, roll: 0.0 }));
    s.a(EE_UNITS_UC_SET_PLANET, cargo);
    // Unloading can invoke unit callbacks. Re-read the building before choosing a rally queue.
    let exit = s.h.exit(unit);
    let category = exit.category;
    let carrier = (category == CATEGORY_NAVAL_BUILDING || category == CATEGORY_SPACE_BUILDING) && exit.traffic != 0;
    let mut goal = 0u64;
    if s.h.queue_length(cargo, 1) != 0 {
        let mut i = 0usize;
        while i < s.h.queue_length(cargo, 1) {
            let queued = s.h.queued(cargo, 1, i);
            let copy = copy_goal(&mut s, queued, cargo, &mut position);
            s.ab(EE_UNITS_UC_QUEUE_GOAL_ON, cargo, copy as i64);
            i += 1;
        }
    } else {
        let p = s.h.passenger(cargo);
        if carrier {
            queue = 1;
        } else if exit.unit_type == UNIT_TYPE_NAVY_YARD {
            queue = 2;
        } else if matches!(p.category, CATEGORY_AIRPLANE | CATEGORY_PLANET_SPACESHIP) {
            queue = family_queue(p.family, p.paratrooper);
        }
        if queue != 0 {
            goal = s.b(EE_UNITS_UC_QUEUED_GOAL, queue as i64) as u64;
        }
        if !p.human || goal == 0 {
            if p.goal != 0 {
                goal = p.goal;
            }
            if goal == 0 {
                s.h.return_to_base(unit, cargo);
                s.h.edit_unit(s.unit, UnitEdit::ExitingUnit(-1));
                return;
            }
        }
        if !p.detached && (p.human || p.goal == 0) {
            s.a(EE_UNITS_UC_CLEAR_GOAL_QUEUE, cargo);
            let mut i = 0usize;
            while i < s.h.queue_length(unit, queue) {
                let rally = s.h.queued(unit, queue, i);
                if queue == 4 {
                    if rally != 0 {
                        let mut target = [0.0f32; 3];
                        let last = i + 1 == s.h.queue_length(unit, 4);
                        s.point(EE_UNITS_UC_GOAL_LOCATION, rally, 0, 0, &mut target);
                        goal = drop_goal(&mut s, cargo, target, last);
                    }
                } else {
                    goal = copy_goal(&mut s, rally, cargo, &mut position);
                }
                s.ab(EE_UNITS_UC_QUEUE_GOAL_ON, cargo, goal as i64);
                i += 1;
            }
        } else if !p.human && p.unit_type == UNIT_TYPE_PARATROOPER_PLANE && p.goal != 0 {
            let mut target = [0.0f32; 3];
            let own = p.goal;
            s.point(EE_UNITS_UC_GOAL_LOCATION, own, 0, 0, &mut target);
            let copy = drop_goal(&mut s, cargo, target, true);
            s.ab(EE_UNITS_UC_QUEUE_GOAL_ON, cargo, copy as i64);
        }
    }
    s.h.set_home(cargo, unit);
    s.ab(EE_UNITS_UC_START_ACTION, cargo, ACTION_TAKEOFF);
    s.a(EE_UNITS_UC_ACTION_CHANGED, cargo);
    s.h.edit_unit(s.unit, UnitEdit::ExitingUnit(-1));
}

/// `BuildingUnitCreated(unit)`: a new building set up (built, its resource stock, regeneration); an airport turned
/// to its map quarter, a navy yard's facing, a space dock's yaw.
pub fn unit_created<H: UcHost + UcbRust + ?Sized>(h: &mut H, class: u64, unit: u64) {
    let mut s = st(h, class, unit);
    s.h.clear_built(unit);
    crate::units::uc_create::base_unit_created(s.h, class, unit);
    s.h.edit_unit(unit, UnitEdit::ResourceFrom(class));
    s.h.edit_unit(s.unit, UnitEdit::RegenerationTimer(1000));
    let unit_type = s.h.class_profile(s.class).unit_type;
    if unit_type == UNIT_TYPE_AIRPORT {
        let mut t = GeTransformation::IDENTITY;
        s.location_matrix(EE_UNITS_UC_LOCATION_MATRIX, unit, &mut t.m);
        let quarter = s.h.airport_quarter(unit);
        s.h.edit_unit(s.unit, UnitEdit::Facing(quarter as u32));
        let yaw = FACING_YAWS[quarter as usize];
        t.set_orientation(RotationOrder::Ypr, yaw, 0.0, 0.0);
        s.h.uc_typed(crate::units::uc_body::UcTypedOp::SetPhysical {
            class: s.class,
            unit: s.unit,
            target: unit,
            matrix: &t.m,
        });
    } else if unit_type == UNIT_TYPE_NAVY_YARD {
        let facing = s.h.navy_yard_facing(unit);
        s.h.edit_unit(s.unit, UnitEdit::Facing(facing as u32));
    } else if unit_type == UNIT_TYPE_SPACE_DOCK {
        let mut t = GeTransformation::IDENTITY;
        s.location_matrix(EE_UNITS_UC_LOCATION_MATRIX, unit, &mut t.m);
        let yaw = s.h.space_dock_yaw(unit);
        t.set_orientation(RotationOrder::Ypr, yaw, 0.0, 0.0);
        s.h.uc_typed(crate::units::uc_body::UcTypedOp::SetPhysical {
            class: s.class,
            unit: s.unit,
            target: unit,
            matrix: &t.m,
        });
    }
}

/// The attack frame's fire for the attacking commands (`track`: the tracking one too)
fn is_firing_command(command: i64, track: bool) -> bool {
    command == ACTION_ATTACK_ENEMY_UNIT
        || command == ACTION_ATTACK_LOCATION
        || command == ACTION_WAIT_FOR_RELOAD
        || (track && command == ACTION_TRACK_ENEMY_UNIT)
}

/// `UpdateArmed(unit)`: an armed building's tick (physics, turrets, timers, animation, sound), its fire on the
/// attack frame; disabled ones and standing foundations skipped.
pub fn update_armed<H: UcHost + UcbRust + ?Sized>(h: &mut H, class: u64, unit: u64) {
    let mut s = st(h, class, unit);
    let start = UnitTick::snapshot(s.h, unit);
    let frame = if let Some(t) = start {
        if t.skip_armed() {
            return;
        }
        t.frame
    } else {
        let frame = s.s(EE_UNITS_UC_FRAME);
        if s.h.disabled(unit) && s.s(EE_UNITS_UC_HIT_POINTS) > 0 {
            return;
        }
        if s.s(EE_UNITS_UC_IS_FOUNDATION) != 0 && s.s(EE_UNITS_UC_HIT_POINTS) > 0 && !s.h.moving(unit) {
            return;
        }
        frame
    };
    if s.h.class_profile(s.class).physics
        && start.map_or_else(|| s.s(EE_UNITS_UC_TILE_X) as i32 != -10000, |t| t.on_map)
    {
        s.s(EE_UNITS_UC_PHYSICS_STEP);
        s.h.turn_turrets(unit);
    }
    s.s(EE_UNITS_UC_UPDATE_ORBITALS);
    s.s(EE_UNITS_UC_UPDATE_CAMOUFLAGE_TIMER);
    s.h.uc_typed(UcTypedOp::CombatTimers { class, unit });
    let attack = crate::units::uc_anim::animate(s.h, class, unit);
    crate::units::uc_body::refresh_sound(s.h, class, unit);
    let command = s.s(EE_UNITS_UC_COMMAND_KIND);
    if is_firing_command(command, true) {
        crate::units::uc_anim::fire_on_attack_frame(s.h, class, unit, attack, frame);
    } else if command == ACTION_UNIT_ROTTING {
        s.s(EE_UNITS_UC_UPDATE_ROTTING);
    }
}

/// `PriestVirtualB8(unit)`: the temple's tick (its physics, effects, timers, animation, healing, regeneration,
/// power), its fire on the attack frame or its conversion; the conversion's effects hidden otherwise.
/// Return true when the final operation is a conversion. No cleanup follows it.
pub fn priest_update<H: UcHost + UcbRust + ?Sized>(h: &mut H, class: u64, unit: u64) -> bool {
    let mut s = st(h, class, unit);
    let (frame, start) = UnitTick::remember(s.h, class, unit);
    if s.h.class_profile(s.class).physics
        && start.map_or_else(|| s.s(EE_UNITS_UC_TILE_X) as i32 != -10000, |t| t.on_map)
    {
        s.s(EE_UNITS_UC_PHYSICS_STEP);
        s.h.turn_turrets(unit);
        s.s(EE_UNITS_UC_UPDATE_ORBITALS);
    }
    s.s(EE_UNITS_UC_UPDATE_EFFECTS);
    s.h.uc_typed(UcTypedOp::CombatTimers { class, unit });
    s.s(EE_UNITS_UC_UPDATE_CAMOUFLAGE_TIMER);
    let attack = crate::units::uc_anim::animate(s.h, class, unit);
    crate::units::uc_body::refresh_sound(s.h, class, unit);
    if s.h.is_medic(class) {
        s.h.heal_search(unit);
        let goal = s.h.current_goal(s.unit);
        if goal != 0 && s.h.goal_type(goal) == GOAL_HEAL_UNIT {
            s.h.work(unit, goal);
        }
    }
    if s.h.regenerates(unit) {
        crate::units::uc_anim::regenerate(s.h, class, unit);
    }
    s.s(EE_UNITS_UC_UPDATE_DONE);
    s.h.regenerate_power(class, unit);
    let command = s.s(EE_UNITS_UC_COMMAND_KIND);
    if is_firing_command(command, false) {
        crate::units::uc_anim::fire_on_attack_frame(s.h, class, unit, attack, frame);
    } else if command == ACTION_CONVERT_ENEMY_UNIT {
        return true;
    } else if command == ACTION_RESOURCES_ROTTING {
        return false;
    } else if command == ACTION_UNIT_ROTTING {
        s.s(EE_UNITS_UC_UPDATE_ROTTING);
    }
    if s.h.converting(unit) {
        s.h.edit_unit(unit, UnitEdit::ClearConversionStart);
    }
    s.h.end_conversion(class, unit);
    false
}

/// `BaseCreateUnitAt(t, player, foundation, creator)` through the host
fn base_create_at<H: UcHost + ?Sized>(
    s: &mut S<'_, H>,
    t: &mut GeTransformation,
    player: i64,
    foundation: bool,
    creator: u64,
) -> u64 {
    crate::units::uc_create::base_create_unit_at(s.h, s.class, t.m, player, foundation, creator)
}

/// `BuildingCreateUnitAt(t, ...)`: docks and navy yards on the water plane, others (not the camera object) lifted
/// just above it.
pub fn create_unit_at<H: UcHost + ?Sized>(
    h: &mut H,
    class: u64,
    m: [[f32; 4]; 4],
    player: i64,
    foundation: bool,
    creator: u64,
) -> u64 {
    let mut s = st(h, class, 0);
    let mut t = GeTransformation { m };
    let unit_type = s.h.class_profile(s.class).unit_type;
    if unit_type == UNIT_TYPE_DOCK || unit_type == UNIT_TYPE_NAVY_YARD {
        t.m[2][3] = 0.0;
    } else if unit_type != UNIT_TYPE_CAMERA_OBJECT {
        t.m[2][3] += BUILDING_LIFT;
    }
    base_create_at(&mut s, &mut t, player, foundation, creator)
}

/// `BuildingCreateUnit(x, y, ...)`: a building on a tile's centre (docks and navy yards at water level, off-map
/// tiles at the -10000 sentinel).
pub fn create_unit<H: UcHost + ?Sized>(
    h: &mut H,
    class: u64,
    x: i64,
    y: i64,
    player: i64,
    foundation: bool,
    creator: u64,
) -> u64 {
    let mut s = st(h, class, 0);
    let mut t = GeTransformation::IDENTITY;
    let unit_type = s.h.class_profile(s.class).unit_type;
    let cx = x as i32 as f32 + 0.5;
    let cy = y as i32 as f32 + 0.5;
    if unit_type == UNIT_TYPE_DOCK || unit_type == UNIT_TYPE_NAVY_YARD {
        t.m[0][3] = cx;
        t.m[1][3] = cy;
        t.m[2][3] = 0.0;
    } else if s.abc(EE_UNITS_UC_GET_TILE, 0, x, y) != 0 {
        let mut ground = [cx, cy, 0.0f32];
        let map = s.s(EE_UNITS_UC_WORLD_MAP) as u64;
        s.point(EE_UNITS_UC_GROUND_POINT, map, 0, 0, &mut ground);
        ground[2] += BUILDING_LIFT;
        t.m[0][3] = ground[0];
        t.m[1][3] = ground[1];
        t.m[2][3] = ground[2];
    } else {
        t.m[0][3] = -10000.0;
        t.m[1][3] = -10000.0;
    }
    base_create_at(&mut s, &mut t, player, foundation, creator)
}

/// `MiningBuildingCreateUnitAt(t, ...)`: a mine (a building) tied to the first resource under its footprint it can
/// gather.
pub fn mining_create_unit_at<H: UcHost + UcbRust + ?Sized>(
    h: &mut H,
    class: u64,
    m: [[f32; 4]; 4],
    player: i64,
    foundation: bool,
    creator: u64,
) -> u64 {
    let x = i64::from(floor(m[0][3]));
    let y = i64::from(floor(m[1][3]));
    let size = i64::from(h.class_profile(class).tile_size);
    let mine = create_unit_at(h, class, m, player, foundation, creator);
    let mut s = st(h, class, 0);
    let mut found = false;
    let mut i = x;
    while i < x + size && !found {
        let mut j = y;
        while j < y + size && !found {
            let tile = s.abc(EE_UNITS_UC_GET_TILE, 0, i, j) as u64;
            j += 1;
            if tile == 0 {
                continue;
            }
            for other in s.h.snapshot_units(tile) {
                if other != 0 && s.h.try_mine(mine, other) {
                    found = true;
                    break;
                }
            }
        }
        i += 1;
    }
    mine
}

/// `MiningBuildingCreateUnit(x, y, ...)`: a mine on a tile, at the tile's height (0 off the map).
pub fn mining_create_unit<H: UcHost + UcbRust + ?Sized>(
    h: &mut H,
    class: u64,
    x: i64,
    y: i64,
    player: i64,
    foundation: bool,
    creator: u64,
) -> u64 {
    let mut t = GeTransformation::IDENTITY;
    let tile = h.uc(EE_UNITS_UC_GET_TILE, class, 0, 0, x, y, &mut [0.0; 4]) as u64;
    t.m[0][3] = x as i32 as f32;
    t.m[1][3] = y as i32 as f32;
    t.m[2][3] = if tile != 0 {
        let mut f = [0.0f32; 4];
        h.uc(EE_UNITS_UC_TILE_HEIGHT_OF, class, 0, tile, 0, 0, &mut f);
        f[0]
    } else {
        0.0
    };
    mining_create_unit_at(h, class, t.m, player, foundation, creator)
}

/// `SpaceBuildingCreateUnitAt(t, ...)` / `SpaceBuildingCreateUnit(x, y, ...)`: a space building at the cruise
/// altitude.
pub fn space_create_unit<H: UcHost + ?Sized>(
    h: &mut H,
    class: u64,
    t: &mut GeTransformation,
    player: i64,
    foundation: bool,
    creator: u64,
) -> u64 {
    let mut s = st(h, class, 0);
    t.m[2][3] = s.h.class_profile(class).cruise;
    base_create_at(&mut s, t, player, foundation, creator)
}

/// `BuildingGetSurroundingTiles(unit, tiles, corners, append)`: the tiles around a building; an airport's include
/// its runway (four times its size toward its facing).
pub fn surrounding_tiles<H: UcHost + UcbRust + ?Sized>(
    h: &mut H,
    class: u64,
    unit: u64,
    tiles: &mut Vec<[i32; 2]>,
    corners: i64,
    append: bool,
) {
    let (mut top, mut left, mut bottom, mut right) = (0.0f32, 0.0f32, 0.0f32, 0.0f32);
    if !append {
        tiles.clear();
    }
    if h.class_profile(class).unit_type != UNIT_TYPE_AIRPORT {
        h.base_surrounding((class, unit), tiles, corners, append);
        return;
    }
    let ([x, y], size) = h.runway(unit);
    match h.quarter([x, y]) {
        0 => {
            left = x as f32;
            right = x.wrapping_add(size) as f32;
            bottom = y as f32;
            top = y.wrapping_add(size.wrapping_mul(4)) as f32;
        }
        1 => {
            left = x as f32;
            right = x.wrapping_add(size) as f32;
            bottom = y.wrapping_add(size.wrapping_mul(-3)) as f32;
            top = y.wrapping_add(size) as f32;
        }
        2 => {
            left = x as f32;
            right = x.wrapping_add(size.wrapping_mul(4)) as f32;
            bottom = y as f32;
            top = y.wrapping_add(size) as f32;
        }
        3 => {
            left = x.wrapping_add(size.wrapping_mul(-3)) as f32;
            right = x.wrapping_add(size) as f32;
            bottom = y as f32;
            top = y.wrapping_add(size) as f32;
        }
        _ => {}
    }
    let ring = [floor(left), floor(bottom), floor(right - left), floor(bottom - top).wrapping_neg()];
    h.block_ring(corners as i32, ring, tiles, append);
}

/// `EEGetWallPiecePart(index, flag)`: the model part of a wall piece kind (0..8) and whether it is a corner (0, 2,
/// 6, 8).
pub fn wall_piece_part(index: i64) -> (i64, bool) {
    let corner = index == 0 || index == 2 || index == 6 || index == 8;
    let part = match index {
        0 | 3 => 3,
        1 | 2 => 0,
        5 | 8 => 2,
        _ => 1,
    };
    (part, corner)
}

#[cfg(not(test))]
pub(crate) mod game {
    use super::*;

    use crate::units::uc_body::game::Game;
    use crate::units::{cu_body, cu_world, rec, uc_rest, ucn_noted, ucp_people, unit_geom::with_unit, uu_cloak};
    use crate::units::{goals, player_kind::EeUnitsPlayerKindTag};
    fn tile(unit: u64) -> [i32; 2] {
        with_unit(unit, |u| {
            let (x, y) = u.tile_xy();
            [x as i32, y as i32]
        })
        .unwrap_or_default()
    }
    impl UcbRust for Game {
        fn passenger_at(&self, unit: u64, index: usize) -> u64 {
            with_unit(unit, |u| u.cargo_handle(index)).unwrap_or_default()
        }
        fn passenger(&self, cargo: u64) -> Passenger {
            rec::with_unit_and_class(cargo, |w, u, class| {
                let stats = crate::ids::StatsHandle::opt_u64(u.unit.mStats);
                let hp = w.upgrade(stats).map_or(0, |stats| stats.fields.mMaxHitPoints as i64);
                let player = u.rts.mPlayer.and_then(|id| w.player(id));
                Passenger {
                    id: u.rts.mUnitID as i32,
                    healed: u.unit.mHitPoints as i64 == hp,
                    human: player.is_some_and(|p| p.kind.mKind == EeUnitsPlayerKindTag::Human),
                    detached: u.complex.mIsDetachedFromAI,
                    goal: u.complex.mGoalState.map_or(0, crate::ids::GoalId::to_raw),
                    family: class.map_or(0, |c| i64::from(c.fields.mFamily)),
                    category: class.map_or(0, |c| i64::from(c.fields.mCategory)),
                    paratrooper: class.is_some_and(|c| c.fields.mIsParatrooperBomber),
                    unit_type: class.map_or(0, |c| i64::from(c.fields.mUnitType)),
                }
            })
            .unwrap_or_default()
        }
        fn computer_player(&self, unit: u64) -> bool {
            with_unit(unit, |u| u.player().is_some_and(|p| p.computer_player_handle() != 0)).unwrap_or_default()
        }
        fn shift_mode(&self, unit: u64, queue: usize) -> bool {
            let owner = goals::with_queue(unit, queue, |q| q.unit).unwrap_or(0);
            with_unit(owner, |u| u.player().is_some_and(|p| p.player().fields.mShiftMode)).unwrap_or_default()
        }
        fn clear_orders(&mut self, cargo: u64, refresh: bool) {
            goals::clear_queue(cargo, 0);
            if refresh {
                goals::ee_units_unit_refresh_goals(cargo);
                goals::ee_units_unit_refresh_active_goal(cargo);
            }
        }
        fn queue_length(&self, unit: u64, queue: usize) -> usize {
            goals::queue_len(unit, queue).unwrap_or_default()
        }
        fn queued(&self, unit: u64, queue: usize, index: usize) -> u64 {
            goals::with_queue(unit, queue, |q| q.goal(index).unwrap_or_default()).unwrap_or_default()
        }
        fn rally(&self, goal: u64) -> Rally {
            use crate::unit_ids::EEUnitGoalKind as K;
            let k = crate::units::goal_obj::goal_kind_at(goal as usize);
            if k == K::kGoalAttackUnit as u8 {
                Rally::Attack
            } else if k == K::kGoalExplore as u8 {
                Rally::Explore
            } else if k == K::kGoalLocation as u8 || k == K::kGoalHealUnit as u8 {
                Rally::Location
            } else {
                Rally::Other
            }
        }
        fn alive(&self, target: u64) -> bool {
            rec::with_unit(target, |u| u.unit.mHitPoints > 0).unwrap_or_default()
        }
        fn unload_goal(&mut self, cargo: u64, at: [i32; 2]) -> u64 {
            crate::units::uc_host_fwd::new_unload(cargo, at)
        }
        fn exit(&self, unit: u64) -> Exit {
            rec::with_unit_and_class(unit, |_, u, class| Exit {
                id: u.complex.mExitingUnitID as u32,
                traffic: class.map_or(0, |c| c.fields.mAirTrafficType),
                facing: u.complex.mFacing as u32,
                category: class.map_or(0, |c| i64::from(c.fields.mCategory)),
                unit_type: class.map_or(0, |c| i64::from(c.fields.mUnitType)),
            })
            .unwrap_or_default()
        }
        fn find_passenger(&mut self, unit: u64, id: u32) -> u64 {
            cu_world::find_passenger(&mut cu_body::game::Game::default(), unit, i64::from(id))
        }
        fn project_exit(&self, unit: u64, cargo: u64, matrix: &mut GeTransformation) -> Option<[f32; 3]> {
            let tag = *self.scratch.tags.first()?;
            if let Some(scale) = rec::with_unit_stats(unit, |s| s.mScale) {
                crate::geom::graphic::scale(matrix, scale);
            }
            let frame = crate::units::host_fwd::unit_frame(cargo);
            let point = matrix.apply_point(crate::world::game_hooks::shared().models.tag_chain(tag, frame).offset());
            Some([point.x, point.y, point.z])
        }
        fn scale_passenger(&mut self, cargo: u64, height: f32) {
            if let Some((scale, cruise)) = rec::with_unit_and_class(cargo, |w, u, class| {
                let stats = crate::ids::StatsHandle::opt_u64(u.unit.mStats);
                Some((w.upgrade(stats)?.fields.mScale, class?.fields.mCruiseAltitude))
            })
            .flatten()
            {
                self.edit_unit(cargo, UnitEdit::ModelScale(scale * ((height * 0.5) / cruise + 0.5)));
            }
        }
        fn unload(&mut self, unit: u64, id: u32, location: &GeTransformation) -> u64 {
            cu_body::game::unload_cargo_by_id_matrix(unit, i64::from(id), &location.m)
        }
        fn return_to_base(&mut self, unit: u64, cargo: u64) {
            crate::units::cu_cargo::load_cargo(&mut cu_body::game::Game::default(), unit, cargo, false, false);
            if let Some(atc) = with_unit(cargo, crate::units::uc_view::air_traffic).flatten() {
                crate::units::atc::host_remove_from_takeoff_queues(
                    atc,
                    std::ptr::with_exposed_provenance_mut(cargo as usize),
                );
            }
        }
        fn set_home(&mut self, cargo: u64, base: u64) {
            cu_world::set_home_base(&mut cu_body::game::Game::default(), cargo, base)
        }
        fn clear_built(&mut self, unit: u64) {
            cu_body::game::clear_built(unit);
        }
        fn airport_quarter(&mut self, unit: u64) -> i32 {
            let at = tile(unit);
            self.quarter(at)
        }
        fn navy_yard_facing(&mut self, unit: u64) -> i32 {
            let [x, y] = tile(unit);
            ucn_noted::ee_units_ucn_facing(1, x, y)
        }
        fn space_dock_yaw(&mut self, unit: u64) -> f32 {
            let [x, y] = tile(unit);
            uu_cloak::space_dock_yaw(&mut uu_cloak::game::Game::default(), x.wrapping_add(1), y.wrapping_add(1))
        }
        fn quarter(&mut self, at: [i32; 2]) -> i32 {
            ucn_noted::ee_units_ucn_facing(2, at[0], at[1])
        }
        fn runway(&mut self, unit: u64) -> ([i32; 2], i32) {
            let mut first = rec::complex_handle(unit);
            while let Some(previous) = with_unit(first, |u| u.previous_part_handle()).filter(|&p| p != 0) {
                first = previous
            }
            with_unit(first, |u| {
                let (x, y) = u.tile_xy();
                ([x as i32, y as i32], u.class().map_or(0, |k| k.tile_size() as i32))
            })
            .unwrap_or_default()
        }
        fn base_surrounding(&mut self, objects: (u64, u64), tiles: &mut Vec<[i32; 2]>, corners: i64, append: bool) {
            uc_rest::game::collect_surrounding(objects, corners, append, tiles);
        }
        fn try_mine(&mut self, mine: u64, other: u64) -> bool {
            let Some(at) = with_unit(other, |u| u.tile_xy()) else { return false };
            if !crate::units::eu_body::game::run_can_gather((mine, other), at, (false, false)) {
                return false;
            }
            cu_world::set_mine(&mut cu_body::game::Game::default(), rec::complex_handle(mine), other);
            true
        }
        fn disabled(&mut self, unit: u64) -> bool {
            with_unit(unit, |u| u.complex_fields().mIsDisabled).unwrap_or(false)
        }
        fn moving(&mut self, unit: u64) -> bool {
            with_unit(unit, |u| u.complex_fields().mCurrentPhysicsAction == 2).unwrap_or(false)
        }
        fn turn_turrets(&mut self, unit: u64) {
            let model = crate::units::host_fwd::unit_model(unit);
            if crate::world::game_hooks::shared().graphics.turret_count(model) != 0 {
                crate::units::uc_anim::turn_turrets(
                    &mut crate::units::uc_body::game::Game::default(),
                    rec::unit_class_handle(unit),
                    unit,
                )
            }
        }
        fn is_medic(&mut self, class: u64) -> bool {
            rec::with_class(class, |k| k.unit_class().fields.mIsMedic).unwrap_or(false)
        }
        fn heal_search(&mut self, unit: u64) {
            ucp_people::game::heal_search(unit);
        }
        fn work(&mut self, unit: u64, goal: u64) {
            crate::units::goal_obj::invoke(goal, crate::units::rust_goal::EE_UNITS_GOAL_WORK, (unit, 0));
        }
        fn regenerates(&mut self, unit: u64) -> bool {
            rec::with_unit_stats(unit, |s| s.mRegeneration as i32 > 0).unwrap_or(false)
        }
        fn regenerate_power(&mut self, class: u64, unit: u64) {
            crate::units::cls_status_host::ee_units_st_power(class, unit);
        }
        fn converting(&mut self, unit: u64) -> bool {
            with_unit(unit, |u| u.complex_fields().mConversionStartTime != 0).unwrap_or(false)
        }
        fn end_conversion(&mut self, class: u64, unit: u64) {
            cu_world::release_conversion_effect(&mut cu_body::game::Game::default(), unit);
            ucp_people::game::hide_effects(class, unit);
        }

        fn block_ring(&mut self, corners: i32, ring: [i32; 4], tiles: &mut Vec<[i32; 2]>, append: bool) {
            crate::units::uu_ffi::block_ring(corners, ring[0], ring[1], ring[2], ring[3], tiles, append, false);
        }
    }

    /// Give the body the caller's tile buffer, preserving append order across nested calls.
    pub(crate) fn collect_surrounding(objects: (u64, u64), corners: i64, append: bool, tiles: &mut Vec<[i32; 2]>) {
        surrounding_tiles(&mut Game::default(), objects.0, objects.1, tiles, corners, append);
    }

    /// `EEGetWallPiecePart(index, flag)`.
    pub fn ee_units_ucb_wall_piece_part(index: i32, flag: &mut bool) -> i32 {
        let (part, corner) = wall_piece_part(i64::from(index));
        *flag = corner;
        part as i32
    }
}

#[cfg(test)]
#[path = "ucb_release_tests.rs"]
pub(crate) mod tests;
