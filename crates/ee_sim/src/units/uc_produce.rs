//! `EEUnitClass::ProduceUnit` over its C++ statements (the units' lane, round 6; was EEUnitClass.cpp): the
//! population check, an aircraft or projectile loaded into its producer (or the air traffic's cargo), any other
//! unit placed by the producer (a ship at its dock, by its queued goal's point), its yaw aligned, its cloak, and
//! the producer's queued goals handed on (clones, build targets, garrisons, a location moved onto standable
//! ground, a citizen's attack turned into gathering), the creation sound and effect. As uc_body.rs: each C++
//! statement one `EE_UNITS_UC_*` case of `ee_units_uc_host`, asked in the original's order; the placement searches
//! are the unit utilities' Rust ([`UcRust`], the same FFI functions the C++ called, with their notes).

// `c_long` is 32 bits on Windows and 64 elsewhere: the casts are needed there
#![allow(clippy::unnecessary_cast)]

use crate::units::uc_body::*;

// ---- the statements (from 100; `class` the producing class, `unit` the producer)
/// `unit->GetUnitClass()->GetUnitType()`
pub const EE_UNITS_UC_PRODUCER_TYPE: i32 = 105;
/// class `a`'s `CreateUnitAt(the transformation at b, unit->GetPlayer()->GetPlayerID(), false, unit)->mComplexUnit`
pub const EE_UNITS_UC_CREATE_AT: i32 = 114;
/// complex unit `a`'s `GetUnitClass()->mIsParatrooperBomber`
pub const EE_UNITS_UC_PARATROOPER_BOMBER: i32 = 116;
/// `unit->GetPlayer()->IsHuman()`
pub const EE_UNITS_UC_IS_HUMAN: i32 = 119;
/// complex unit `a`'s `mContainer`
pub const EE_UNITS_UC_CONTAINER_OF: i32 = 126;
/// unit `a`'s `GetPosition` into `f[0..3]`
pub const EE_UNITS_UC_POSITION: i32 = 127;
/// the transformation at `c` = complex unit `a`'s location turned to the yaw of the transformation at `b` (pitch
/// and roll 0), then `a`'s `SetTransformation(it, true)`
pub const EE_UNITS_UC_ALIGN_YAW: i32 = 130;
/// class `a`'s `FliesOver()`
pub const EE_UNITS_UC_CLASS_FLIES_OVER: i32 = 131;
/// `gAEManager.FindEffectAtTile(8, complex unit a's tile, its player's id)`
pub const EE_UNITS_UC_AREA_EFFECT_AT: i32 = 132;
/// area effect `a`'s `mUnit`
pub const EE_UNITS_UC_EFFECT_OWNER: i32 = 133;
/// area effect `a`'s `Covers(its owner's player id, complex unit b, its owner's location as a GE2DPoint)`
pub const EE_UNITS_UC_EFFECT_COVERS: i32 = 134;
/// complex unit `a`'s `SetCloakableChain(true)`
pub const EE_UNITS_UC_CLOAKABLE_CHAIN: i32 = 135;
/// complex unit `a`'s `ClearGoalQueue(0)`
pub const EE_UNITS_UC_CLEAR_GOAL_QUEUE: i32 = 136;
/// `unit->GetQueueGoals(b).size()`
pub const EE_UNITS_UC_QUEUE_LEN: i32 = 137;
/// `unit->GetQueueGoals(b)[c]`
pub const EE_UNITS_UC_QUEUE_GOAL: i32 = 138;
/// goal `a`'s `Suits(complex unit b)`
pub const EE_UNITS_UC_GOAL_SUITS: i32 = 139;
/// complex unit `a`'s `AddBuildTarget(EEBuildRepairGoalCast(goal b)->GetBuildTarget())`
pub const EE_UNITS_UC_ADD_BUILD_TARGET: i32 = 140;
/// complex unit `a`'s `GetUnitClass()->mCanGarrison`
pub const EE_UNITS_UC_CAN_GARRISON: i32 = 141;
/// goal `a`'s `Clone()`
pub const EE_UNITS_UC_GOAL_CLONE: i32 = 142;
/// goal `a`'s `IsLoadGoal()`
pub const EE_UNITS_UC_GOAL_IS_LOAD: i32 = 143;
/// goal `a`'s `AddCreatedUnit(complex unit b)`
pub const EE_UNITS_UC_GOAL_ADD_CREATED: i32 = 144;
/// `EELoadGarrisonGoalCast(goal a)->GetLoadContainer()`
pub const EE_UNITS_UC_LOAD_CONTAINER: i32 = 145;
/// complex unit `a`'s `mActiveGoal`
pub const EE_UNITS_UC_ACTIVE_GOAL: i32 = 146;
/// `EELoadGarrisonGoalCast(goal a)->AddLoadUnit(complex unit b)`
pub const EE_UNITS_UC_ADD_LOAD_UNIT: i32 = 147;
/// `EEUGRust::NewLocation(&f[0..3], false, true, false, 0.0f, false, 0)`
pub const EE_UNITS_UC_NEW_LOCATION: i32 = 148;
/// complex unit `a`'s `GetUnitClass()->mOuterCollisionSphere` (its bits)
pub const EE_UNITS_UC_OUTER_SPHERE: i32 = 155;
/// complex unit `a`'s `GetUnitClass()->GetCategory()`
pub const EE_UNITS_UC_UNIT_CATEGORY: i32 = 156;
/// complex unit `a`'s `CanGather(unit b, b's tile, false, true)`
pub const EE_UNITS_UC_CAN_GATHER: i32 = 157;
/// `EEUGRust::NewGather(unit a, 0, true)`
pub const EE_UNITS_UC_NEW_GATHER: i32 = 158;
/// `delete goal a`
pub const EE_UNITS_UC_DELETE_GOAL: i32 = 159;
/// complex unit `a`'s `SetBehavior(EEUnitBehavior::sTable[5])`
pub const EE_UNITS_UC_GATHER_BEHAVIOR: i32 = 160;
/// complex unit `a`'s `QueueGoal(goal b, 0)`
pub const EE_UNITS_UC_QUEUE_GOAL_ON: i32 = 161;
/// complex unit `a`'s `mGoalState`
pub const EE_UNITS_UC_GOAL_STATE: i32 = 162;
/// complex unit `a`'s `StartAction(a->mGoalState->GetStartAction())`
pub const EE_UNITS_UC_START_GOAL_ACTION: i32 = 163;
/// `unit->GetPlayer() == gWorld.mPlayers[gWorld.mCurrentPlayer]`
pub const EE_UNITS_UC_PRODUCER_IS_CURRENT: i32 = 164;
/// complex unit `a`'s `GetStats()->mCreationSound`
pub const EE_UNITS_UC_CREATION_SOUND: i32 = 165;
/// `gSoundManager->Play(sound a's sample, its volume, 0, 1, false, NULL)`
pub const EE_UNITS_UC_PLAY_SAMPLE: i32 = 166;

const UNIT_TYPE_CP_MISSILE_BASE: i64 = 0x2ed;
const UNIT_TYPE_AIRPORT: i64 = 0x42;
const UNIT_TYPE_NAVY_YARD: i64 = 0x41;
const CATEGORY_MISSILE: i64 = 0xc;
const CATEGORY_PROJECTILE: i64 = 9;
const CATEGORY_LAND_CITIZEN: i64 = 6;
const CATEGORY_NAVAL_CITIZEN: i64 = 0x16;
const FAMILY_HELICOPTER: i64 = 0x10;
const MOVEMENT_SEA: i64 = 4;
const MOVEMENT_SPACE: i64 = 8;
const GOAL_LOCATION: u8 = crate::unit_ids::EEUnitGoalKind::kGoalLocation as u8;
const GOAL_ATTACK_UNIT: u8 = crate::unit_ids::EEUnitGoalKind::kGoalAttackUnit as u8;
const GOAL_BUILD_REPAIR: u8 = crate::unit_ids::EEUnitGoalKind::kGoalBuildRepair as u8;
const GOAL_LOAD_GARRISON: u8 = crate::unit_ids::EEUnitGoalKind::kGoalLoadGarrison as u8;
/// `k447AFC` (the location's rings per outer sphere)
const RINGS_PER_SPHERE: f32 = 10.0;

/// `ee_units_uu_find_placement`'s arguments.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct FindPlacement {
    pub point: [f32; 3],
    pub unit: u64,
    pub class: u64,
    pub x: u32,
    pub y: u32,
    pub size: i32,
    pub rings: i32,
    pub flags: [bool; 4],
    pub target: u64,
}

/// The unit utilities' Rust the body calls (their FFI functions, as the C++ called them).
pub trait UcRust: UcHost {
    fn find_placement(&mut self, p: &FindPlacement, m: &mut [[f32; 4]; 4]) -> bool;
    fn dock_ship_placement(
        &mut self,
        point: [f32; 3],
        class: u64,
        unit: u64,
        face: bool,
        facing_only: bool,
        m: &mut [[f32; 4]; 4],
    ) -> bool;
    fn can_stand_on(&mut self, x: i32, y: i32, unit: u64) -> bool;
}

fn identity() -> [[f32; 4]; 4] {
    let mut m = [[0.0; 4]; 4];
    for (i, row) in m.iter_mut().enumerate() {
        row[i] = 1.0;
    }
    m
}

/// `UMFloor` (cu_body.rs's)
fn floor(value: f32) -> i32 {
    let rounded = ee_base::math::um::lrintf(value);
    if rounded as f32 > value {
        rounded.wrapping_sub(1)
    } else {
        rounded
    }
}

struct P<'h, H: UcRust + ?Sized> {
    h: &'h mut H,
    class: u64,
    unit: u64,
}

impl<H: UcRust + ?Sized> P<'_, H> {
    fn s(&mut self, op: i32) -> i64 {
        self.h.uc(op, self.class, self.unit, 0, 0, 0, &mut [0.0; 4])
    }
    fn a(&mut self, op: i32, a: u64) -> i64 {
        self.h.uc(op, self.class, self.unit, a, 0, 0, &mut [0.0; 4])
    }
    fn b(&mut self, op: i32, b: i64) -> i64 {
        self.h.uc(op, self.class, self.unit, 0, b, 0, &mut [0.0; 4])
    }
    fn ab(&mut self, op: i32, a: u64, b: i64) -> i64 {
        self.h.uc(op, self.class, self.unit, a, b, 0, &mut [0.0; 4])
    }
    fn abc(&mut self, op: i32, a: u64, b: i64, c: i64) -> i64 {
        self.h.uc(op, self.class, self.unit, a, b, c, &mut [0.0; 4])
    }
}

pub trait Production: UcRust {
    fn production_population(&mut self, unit: u64) -> i32;
    fn is_aircraft(&mut self, class: u64) -> bool;
    fn traffic_load(&mut self, unit: u64, traffic: i32) -> (i32, i32);
    fn free_weight(&mut self, unit: u64, traffic: i32) -> i32;
    fn transport_capacity(&mut self, unit: u64) -> i32;
    fn load_aircraft(&mut self, unit: u64, created: u64);
    fn create_carrier_aircraft(&mut self, carrier: u64);
    /// The recorded line goes from the created unit to the goal, including both ends.
    fn production_line(&mut self, created: u64, to: [i32; 2]) -> Vec<(i32, i32)>;
    fn set_goal_location(&mut self, goal: u64, [x, y, z]: [f32; 3]) {
        crate::units::goal_calls::ee_units_location_goal_set_point(goal, x, y, z);
    }
}
/// `ProduceUnit(unit, made, arg)` of class `class`: whether `made` was produced (see the module).
pub fn produce_unit<H: Production + ?Sized>(h: &mut H, class: u64, unit: u64, made: u64, arg: bool) -> bool {
    let mut p = P { h, class, unit };
    let mut placement = identity();
    let mut adjusted = identity();
    let mut goal_point = [0.0f32; 3];
    let mut goal_position = [0.0f32; 3];
    let mut created: u64 = 0;
    let mut queue: i64 = 1;
    let mut loaded = false;
    let mut success = true;
    let mut have_goal_point = false;
    // GetExtraPopulation grants one slot for every type.
    let limit = p.h.population_limit(unit).wrapping_add(1);
    let needed = p.h.production_population(unit).wrapping_add(p.h.class_profile(made).weight);
    if needed > limit {
        return false;
    }
    let category = p.h.class_profile(made).category;
    let aircraft = (p.s(EE_UNITS_UC_PRODUCER_TYPE) == UNIT_TYPE_CP_MISSILE_BASE && category == CATEGORY_MISSILE)
        || p.h.is_aircraft(made)
        || category == CATEGORY_PROJECTILE;
    if aircraft {
        let aircraft = p.h.class_profile(made);
        let traffic = aircraft.traffic;
        let can_load = if traffic != 0 {
            let (used, capacity) = p.h.traffic_load(unit, traffic);
            used.wrapping_add(aircraft.weight) <= capacity && p.h.free_weight(unit, traffic) >= aircraft.weight
        } else {
            let capacity = p.h.transport_capacity(unit);
            let weight = aircraft.weight;
            weight.wrapping_sub(p.h.cargo_room(unit)).wrapping_add(capacity) <= capacity
        };
        if can_load {
            placement[0][3] = -10000.0;
            placement[1][3] = -10000.0;
            created = p.h.uc_typed(UcTypedOp::CreateUnitAt {
                op: EE_UNITS_UC_CREATE_AT,
                class: p.class,
                unit: p.unit,
                target_class: made,
                m: placement,
                player: 0,
            }) as u64;
            p.h.load_aircraft(unit, created);
            loaded = true;
            if p.a(EE_UNITS_UC_PARATROOPER_BOMBER, created) != 0 {
                p.h.create_carrier_aircraft(created);
            }
        } else {
            success = false;
        }
    } else {
        queue = if p.h.class_profile(made).family == FAMILY_HELICOPTER
            && p.s(EE_UNITS_UC_PRODUCER_TYPE) != UNIT_TYPE_NAVY_YARD
        {
            2
        } else {
            1
        };
        let rings = if p.s(EE_UNITS_UC_IS_HUMAN) == 0 { 5 } else { 1 };
        let queued = p.h.first_queued_goal(p.unit, queue as usize);
        if queued != 0 {
            if p.h.class_profile(p.class).unit_type != UNIT_TYPE_AIRPORT {
                let goal = p.h.first_queued_goal(p.unit, queue as usize);
                p.h.read_goal_location(goal, &mut goal_point);
                have_goal_point = true;
            } else {
                let goal = p.h.first_queued_goal(p.unit, queue as usize);
                if p.h.goal_type(goal) != GOAL_ATTACK_UNIT {
                    // the original does not set the flag on this branch
                    p.h.read_goal_location(goal, &mut goal_point);
                } else {
                    let target = p.h.attack_unit_target(goal);
                    if target == 0 {
                        have_goal_point = false;
                    } else {
                        let complex = p.h.complex_handle(target);
                        let container = if complex != 0 { p.a(EE_UNITS_UC_CONTAINER_OF, complex) as u64 } else { 0 };
                        goal_point = p.h.world_position(if container != 0 { container } else { target });
                        have_goal_point = true;
                    }
                }
            }
        }
        let domains = i64::from(p.h.class_profile(made).domains);
        let placed = if domains & MOVEMENT_SEA != 0 {
            p.h.dock_ship_placement(goal_point, made, unit, have_goal_point, true, &mut placement)
        } else if domains & MOVEMENT_SPACE != 0 {
            p.h.dock_ship_placement(goal_point, made, unit, have_goal_point, false, &mut placement)
        } else {
            let [x, y] = p.h.tile_coords(p.unit).map(|v| v as u32);
            let find = FindPlacement {
                point: goal_point,
                unit: 0,
                class: made,
                x,
                y,
                size: p.h.class_profile(p.class).tile_size,
                rings,
                flags: [p.s(EE_UNITS_UC_IS_HUMAN) == 0, false, have_goal_point, false],
                target: unit,
            };
            p.h.find_placement(&find, &mut placement)
        };
        if !placed {
            success = false;
        } else {
            created = p.h.uc_typed(UcTypedOp::CreateUnitAt {
                op: EE_UNITS_UC_CREATE_AT,
                class: p.class,
                unit: p.unit,
                target_class: made,
                m: placement,
                player: 0,
            }) as u64;
            if i64::from(p.h.class_profile(made).domains) & MOVEMENT_SEA != 0 {
                p.h.uc_typed(UcTypedOp::AlignYaw {
                    class: p.class,
                    unit: p.unit,
                    target: created,
                    placement: &placement,
                    adjusted: &mut adjusted,
                });
            }
            if p.a(EE_UNITS_UC_CLASS_FLIES_OVER, made) != 0 {
                p.h.uc_typed(UcTypedOp::AlignYaw {
                    class: p.class,
                    unit: p.unit,
                    target: created,
                    placement: &placement,
                    adjusted: &mut adjusted,
                });
            }
            let effect = p.a(EE_UNITS_UC_AREA_EFFECT_AT, created) as u64;
            if effect != 0
                && p.a(EE_UNITS_UC_EFFECT_OWNER, effect) != 0
                && p.ab(EE_UNITS_UC_EFFECT_COVERS, effect, created as i64) != 0
            {
                p.a(EE_UNITS_UC_CLOAKABLE_CHAIN, created);
            }
        }
    }
    if created == 0 {
        return false;
    }
    if !loaded && p.h.first_queued_goal(p.unit, queue as usize) != 0 {
        p.a(EE_UNITS_UC_CLEAR_GOAL_QUEUE, created);
        let mut i: i64 = 0;
        while i < p.b(EE_UNITS_UC_QUEUE_LEN, queue) {
            let queued = p.abc(EE_UNITS_UC_QUEUE_GOAL, 0, queue, i) as u64;
            i += 1;
            let mut goal: u64;
            if p.ab(EE_UNITS_UC_GOAL_SUITS, queued, created as i64) != 0 {
                let kind = p.h.goal_type(queued);
                if kind == GOAL_BUILD_REPAIR {
                    p.ab(EE_UNITS_UC_ADD_BUILD_TARGET, created, queued as i64);
                    continue;
                } else if kind == GOAL_LOAD_GARRISON {
                    if p.a(EE_UNITS_UC_CAN_GARRISON, created) != 0 {
                        goal = p.a(EE_UNITS_UC_GOAL_CLONE, queued) as u64;
                        if p.a(EE_UNITS_UC_GOAL_IS_LOAD, goal) != 0 {
                            p.ab(EE_UNITS_UC_GOAL_ADD_CREATED, goal, created as i64);
                        }
                        let container = p.a(EE_UNITS_UC_LOAD_CONTAINER, queued) as u64;
                        let active = p.a(EE_UNITS_UC_ACTIVE_GOAL, container) as u64;
                        if active != 0 {
                            p.ab(EE_UNITS_UC_ADD_LOAD_UNIT, active, created as i64);
                        }
                    } else {
                        let container = p.a(EE_UNITS_UC_LOAD_CONTAINER, queued) as u64;
                        if container == 0 {
                            continue;
                        }
                        goal_position = p.h.world_position(container);
                        goal = p.h.new_location(goal_position);
                    }
                } else {
                    goal = p.a(EE_UNITS_UC_GOAL_CLONE, queued) as u64;
                    if p.a(EE_UNITS_UC_GOAL_IS_LOAD, goal) != 0 {
                        p.ab(EE_UNITS_UC_GOAL_ADD_CREATED, goal, created as i64);
                    }
                }
            } else {
                p.h.read_goal_location(queued, &mut goal_position);
                goal = p.h.new_location(goal_position);
            }
            if goal == 0 {
                continue;
            }
            if p.h.goal_type(goal) == GOAL_LOCATION {
                p.h.read_goal_location(goal, &mut goal_position);
                let line = p.h.production_line(created, [floor(goal_position[0]), floor(goal_position[1])]);
                if let Some((x, y)) = line.into_iter().rev().find(|&(x, y)| p.h.can_stand_on(x, y, created)) {
                    let sphere = f32::from_bits(p.a(EE_UNITS_UC_OUTER_SPHERE, created) as u32);
                    let rings = ee_base::math::um::lrintf(sphere * RINGS_PER_SPHERE);
                    let find = FindPlacement {
                        point: p.h.physical_position(unit),
                        unit: created,
                        class: 0,
                        x: x as u32,
                        y: y as u32,
                        size: 1,
                        rings,
                        flags: [true, true, true, false],
                        target: 0,
                    };
                    if p.h.find_placement(&find, &mut adjusted) {
                        let at = [adjusted[0][3], adjusted[1][3], adjusted[2][3]];
                        p.h.set_goal_location(goal, at);
                    }
                }
            }
            let created_category = p.a(EE_UNITS_UC_UNIT_CATEGORY, created);
            if p.h.goal_type(goal) == GOAL_ATTACK_UNIT
                && (created_category == CATEGORY_LAND_CITIZEN
                    || p.a(EE_UNITS_UC_UNIT_CATEGORY, created) == CATEGORY_NAVAL_CITIZEN)
            {
                let target = p.h.attack_unit_target(goal);
                if p.ab(EE_UNITS_UC_CAN_GATHER, created, target as i64) != 0 {
                    let gather = p.a(EE_UNITS_UC_NEW_GATHER, target) as u64;
                    p.a(EE_UNITS_UC_DELETE_GOAL, goal);
                    goal = gather;
                    p.a(EE_UNITS_UC_GATHER_BEHAVIOR, created);
                }
            }
            p.ab(EE_UNITS_UC_QUEUE_GOAL_ON, created, goal as i64);
        }
        if p.a(EE_UNITS_UC_GOAL_STATE, created) != 0 {
            p.a(EE_UNITS_UC_START_GOAL_ACTION, created);
            p.a(EE_UNITS_UC_ACTION_CHANGED, created);
        }
    }
    if p.s(EE_UNITS_UC_PRODUCER_IS_CURRENT) != 0 {
        let sound = p.a(EE_UNITS_UC_CREATION_SOUND, created) as u64;
        if sound != 0 {
            p.a(EE_UNITS_UC_PLAY_SAMPLE, sound);
        }
    }
    if arg {
        p.s(EE_UNITS_UC_PLAY_NO_EFFECT);
    }
    success
}

#[cfg(not(test))]
pub(crate) mod game {
    use super::*;
    use crate::units::uc_body::game::Game;
    use std::os::raw::c_void;

    use crate::units::{atc, rec, uc_view};
    impl Production for Game {
        fn production_population(&mut self, unit: u64) -> i32 {
            crate::cp::player_world::total_population(rec::unit_player_handle(unit), true, false) as i32
        }
        fn is_aircraft(&mut self, class: u64) -> bool {
            crate::units::cu_fwd_view::is_aircraft(class) != 0
        }
        fn traffic_load(&mut self, unit: u64, traffic: i32) -> (i32, i32) {
            uc_view::player_atc(rec::unit_player_handle(unit), i64::from(traffic))
                .and_then(|id| atc::with_atc(id, |atc| (atc.cargo(1), atc.cargo(0))))
                .unwrap_or_default()
        }
        fn free_weight(&mut self, unit: u64, traffic: i32) -> i32 {
            uc_view::player_atc(rec::unit_player_handle(unit), i64::from(traffic))
                .map_or(0, |id| atc::host_free_cargo_weight(id, std::ptr::with_exposed_provenance_mut(unit as usize)))
        }
        fn transport_capacity(&mut self, unit: u64) -> i32 {
            rec::with_unit_class(unit, |_, c| c.fields.mTransportCapacity).unwrap_or_default()
        }
        fn load_aircraft(&mut self, unit: u64, created: u64) {
            crate::units::cu_cargo::load_cargo(
                &mut crate::units::cu_body::game::Game::default(),
                unit,
                created,
                true,
                false,
            );
        }
        fn create_carrier_aircraft(&mut self, carrier: u64) {
            crate::units::uca_air::carrier_aircraft(self, carrier, -1);
        }
        fn production_line(&mut self, created: u64, [x, y]: [i32; 2]) -> Vec<(i32, i32)> {
            let [tx, ty] = self.tile_coords(created);
            crate::units::uu_line::tile_line_recorded(&mut crate::units::uu_line::game_host(), tx, ty, x, y, true, true)
        }
    }
    impl UcRust for Game {
        fn find_placement(&mut self, p: &FindPlacement, m: &mut [[f32; 4]; 4]) -> bool {
            crate::units::uu_ffi::find_placement_of(p, m)
        }
        fn dock_ship_placement(
            &mut self,
            point: [f32; 3],
            class: u64,
            unit: u64,
            face: bool,
            facing_only: bool,
            m: &mut [[f32; 4]; 4],
        ) -> bool {
            crate::units::uu_ffi::dock_ship_placement(point, class, unit, face, facing_only, m)
        }
        fn can_stand_on(&mut self, x: i32, y: i32, unit: u64) -> bool {
            crate::units::uu_ffi::ee_units_uu_can_stand_on(x, y, unit) != 0
        }
    }

    /// `EEUnitClass::ProduceUnit(unit, made, arg)` of `class`.
    ///
    /// # Safety
    /// `class` and `made` are live `EEUnitClass`es, `unit` a live `EEComplexUnit`, on the simulation thread.
    pub fn ee_units_uc_produce(class: *mut c_void, unit: *mut c_void, made: *mut c_void, arg: bool) -> bool {
        produce_unit(&mut Game::default(), class as usize as u64, unit as usize as u64, made as usize as u64, arg)
    }
}

#[cfg(test)]
#[path = "uc_produce_tests.rs"]
mod tests;
