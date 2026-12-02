//! TEST ONLY: the game's answers to the capture sweeps' host operations (unit_sweep.rs `EE_UNITS_SWEEP_OP_*`: the
//! units sweep of EE-SIM --unit-sweep and the active groups' sweep, ag_sweep.rs). Game core round 26: was
//! EEPhysicsSweep.cpp's `ee_units_sweep_host`, whose cases each made one C++ call; every one of those calls is Rust
//! now (the class bodies, the goals' constructors, the groups, the units' bodies), called here by path, and the few
//! ee_game exports through their C names.
#![cfg(not(test))]

use std::os::raw::{c_long, c_ulong, c_void};
use std::ptr::null_mut;

use crate::combat::goal_dispatch::{EE_COMBAT_GOAL_NEW_ATTACK, EE_COMBAT_GOAL_NEW_GROUND, EE_COMBAT_GOAL_NEW_HEAL};
use crate::units::cls_dispatch::{
    EE_UNITS_BODY_CREATE_UNIT, EE_UNITS_BODY_IS_BUILDING, EE_UNITS_BODY_IS_LAND_BUILDING,
};
use crate::units::goal_calls::{
    ee_units_goal_new_call, ee_units_goal_new_io, ee_units_goal_new_location, ee_units_goal_new_point,
    ee_units_goal_point, ee_units_location_goal_set_group,
};
use crate::units::group_obj::{ee_units_player_groups_len, ee_units_player_groups_push, EeUnitsGroup};
use crate::units::rust_goal::{
    EE_UNITS_GOAL_LOCATION, EE_UNITS_GOAL_NEW_EXPLORE, EE_UNITS_GOAL_NEW_GATHER, EE_UNITS_GOAL_NEW_PATROL,
    EE_UNITS_GOAL_NEW_UNLOAD,
};
use crate::units::unit_sweep::*;
use crate::world::layout::layout;
use crate::world::{UnitView, WorldRead};

/// ee_game's exports the sweeps call (declared in rust/game/rts.h, rust/game/gamecpp.h)
/// cbindgen:ignore
mod sys {
    use std::os::raw::c_void;
    extern "C" {
        pub(super) fn ee_rts_world_flush_queued_placements(world: *mut c_void);
        pub(super) fn ee_rts_eeplayer_add_pending_units(
            player: *mut c_void,
            groups: *mut c_void,
            keep_id: bool,
            release: bool,
        );
        pub(super) fn ee_gamecpp_map_place_on_ground(unit: *mut c_void);
    }
}

/// `PLAYER_GROUPS_PENDING` (rust/sim/units.h `EE_UNITS_PLAYER_GROUPS_PENDING`)
use crate::units::group_obj::EE_UNITS_PLAYER_GROUPS_PENDING as PENDING;
/// `true ? 13 : 14`: the group's `AddMember(unit, true)`
const GROUP_ADD_MEMBER: i32 = 13;
/// the goal kinds (`EEUnitGoal::New*`'s first argument)
const KIND_ATTACK_UNIT: u8 = 2;
const KIND_GATHER: u8 = 6;
const KIND_UNLOAD: u8 = 8;
const KIND_PATROL: u8 = 9;
const KIND_EXPLORE: u8 = 10;
const KIND_HEAL: u8 = 15;

fn p(h: u64) -> *mut c_void {
    h as usize as *mut c_void
}

/// The class `class`'s plain fields.
///
/// # Safety
/// A live unit class.
unsafe fn class_fields<'a>(class: u64) -> &'a crate::world::unit_class_fields::EeUnitsUnitClassFields {
    // SAFETY: the caller's contract (the fields at the layout's offset)
    unsafe { &*((class as usize + layout().unit_class_fields as usize) as *const _) }
}

/// `EEClassBody(class, row)` (ee/EEUnitKind.h)
///
/// # Safety
/// A live unit class.
unsafe fn body(class: u64, row: usize) -> u8 {
    // SAFETY: the caller's contract
    let category = unsafe { class_fields(class) }.mCategory as c_ulong;
    if category < 256 {
        crate::units::cls_dispatch::EE_UNIT_CLASS_BODIES[row][category as usize]
    } else {
        0
    }
}

/// `EEUnit::GetPosition(out)`: a complex unit's location, else its tile's centre at the tile's height.
///
/// # Safety
/// A live unit.
unsafe fn position(unit: u64) -> [f32; 3] {
    // SAFETY: the sweep's live unit
    let t = unsafe { WorldRead::begin() };
    // SAFETY: as above
    let Some(u) = (unsafe { UnitView::of(&t, unit) }) else { return [0.0; 3] };
    if u.is_complex() {
        return u.location();
    }
    let (x, y) = u.tile_xy();
    [x as f32 + 0.5, y as f32 + 0.5, u.tile().map_or(0.0, |tile| tile.height())]
}

/// The sweeps' host: operation `op` on the objects `a`, `b` and the values `c`, `d`; `point` the four floats a call
/// reads or writes (unit_sweep.rs).
///
/// # Safety
/// `a` and `b` are the live objects the operation names; `point` four floats.
pub unsafe fn sweep(op: i32, a: u64, b: u64, c: i64, d: i64, point: *mut f32) -> i64 {
    // SAFETY: the caller's contract
    let pt = unsafe { &mut *(point as *mut [f32; 4]) };
    let goal = |g: *mut crate::units::goal_obj::EeUnitsGoalBase| g as usize as i64;
    // SAFETY: the operations' live objects (the caller's contract)
    unsafe {
        match op {
            EE_UNITS_SWEEP_OP_IS_BUILDING => i64::from(body(a, EE_UNITS_BODY_IS_BUILDING) == 1),
            EE_UNITS_SWEEP_OP_IS_LAND_BUILDING => {
                crate::units::cu_fwd_view::class_test(EE_UNITS_BODY_IS_LAND_BUILDING, a)
            }
            EE_UNITS_SWEEP_OP_IS_AIRCRAFT => crate::units::cu_fwd_view::is_aircraft(a),
            EE_UNITS_SWEEP_OP_MODEL_KIND => {
                // `mPhysicsModel->mKind` (EEPhysicsModel: its kind, the gPhysicsModels index, is its one member)
                let links = (a as usize + layout().class_links as usize)
                    as *const crate::world::unit_class_fields::EeUnitsUnitClassLinks;
                let model = (*links).mPhysicsModel as usize;
                if model != 0 {
                    *(model as *const c_long) as i64
                } else {
                    0xff
                }
            }
            EE_UNITS_SWEEP_OP_CREATE_UNIT => {
                let id = (*crate::world::player_fields::rts_of(b)).mPlayerID as i64;
                crate::units::uck_dispatch::game::ee_units_uck_dispatch(
                    EE_UNITS_BODY_CREATE_UNIT,
                    p(a),
                    null_mut(),
                    0,
                    i64::from(c as c_long as u32) | ((d as c_long as u32 as u64) << 32) as i64,
                    id * 2,
                    null_mut(),
                )
            }
            EE_UNITS_SWEEP_OP_ADD_PENDING => {
                let groups = (*crate::world::player_fields::objects_of(a)).mGroupLists;
                sys::ee_rts_eeplayer_add_pending_units(p(a), groups.cast(), false, true);
                0
            }
            EE_UNITS_SWEEP_OP_FLUSH_PLACEMENTS => {
                sys::ee_rts_world_flush_queued_placements(p(layout().world_address));
                0
            }
            EE_UNITS_SWEEP_OP_SET_BUILT => {
                let cx = crate::units::rec::complex_unit(a);
                crate::units::cu_body::game::ee_units_cu_body(
                    crate::units::cu_body::EE_UNITS_CU_DO_SET_BUILT,
                    p(cx),
                    1,
                    0,
                    1,
                );
                0
            }
            EE_UNITS_SWEEP_OP_PLACE_ON_GROUND => {
                sys::ee_gamecpp_map_place_on_ground(p(a));
                0
            }
            EE_UNITS_SWEEP_OP_PRODUCE_UNIT => {
                let class = (*crate::units::rec::unit(a)).mUnitClass as usize as u64;
                i64::from(crate::units::uc_produce::game::ee_units_uc_produce(p(class), p(a), p(b), false))
            }
            EE_UNITS_SWEEP_OP_NEW_ATTACK_ORDER | EE_UNITS_SWEEP_OP_GOAL_ATTACK_UNIT => {
                goal(ee_units_goal_new_call(KIND_ATTACK_UNIT, true, EE_COMBAT_GOAL_NEW_ATTACK, a, b, 0, 0, 0))
            }
            EE_UNITS_SWEEP_OP_POSITION => {
                let [x, y, z] = position(a);
                pt[..3].copy_from_slice(&[x, y, z]);
                0
            }
            EE_UNITS_SWEEP_OP_NEW_LOCATION_ORDER => {
                goal(ee_units_goal_new_location(false, pt[0], pt[1], pt[2], true, false, 0.0, false, 0))
            }
            EE_UNITS_SWEEP_OP_SET_GOAL => {
                crate::units::goals::ee_units_unit_set_goal(a, b, false, 0);
                0
            }
            EE_UNITS_SWEEP_OP_GROUP_NEW => crate::units::group_host::ee_units_group_new(2, p(a), 0) as usize as i64,
            EE_UNITS_SWEEP_OP_ADD_MEMBER => {
                crate::units::group_host::ee_units_group_do(a as usize as *mut EeUnitsGroup, GROUP_ADD_MEMBER, p(b));
                0
            }
            EE_UNITS_SWEEP_OP_FORMATION_CREATE => crate::units::group_host::formation_new(a as i64) as i64,
            EE_UNITS_SWEEP_OP_SET_FORMATION => {
                crate::units::group_host::ee_units_group_set_formation(a as usize as *mut EeUnitsGroup, p(b));
                0
            }
            EE_UNITS_SWEEP_OP_FORMATION_DEREFERENCE => {
                crate::units::group_host::formation_dereference(a);
                0
            }
            EE_UNITS_SWEEP_OP_GROUP_SET_GOAL => {
                crate::units::group_host::ee_units_group_set_goal(a as usize as *mut EeUnitsGroup, p(b), c != 0);
                0
            }
            EE_UNITS_SWEEP_OP_ADD_PENDING_GROUP => {
                let player = (*(a as usize as *mut EeUnitsGroup)).mPlayer as usize as u64;
                let groups = (*crate::world::player_fields::objects_of(player)).mGroupLists;
                ee_units_player_groups_push(groups, PENDING, a as usize as *mut EeUnitsGroup);
                0
            }
            EE_UNITS_SWEEP_OP_PLAN => {
                crate::units::ag_host::ee_units_ag_plan(a);
                0
            }
            EE_UNITS_SWEEP_OP_TOWN_PATROL => {
                let town = &*((a as usize + layout().town_fields as usize) as *const crate::cp::town::EeTownFields);
                town.mPatrolGroup as usize as i64
            }
            EE_UNITS_SWEEP_OP_RANDOM => crate::units::uc_view::physics_random_range(0, 0x3fff_ffff) as i64,
            EE_UNITS_SWEEP_OP_GOAL_LOCATION => {
                let mut out = [pt[0], pt[1], pt[2]];
                ee_units_goal_point(EE_UNITS_GOAL_LOCATION, a as usize as *const _, 0, &mut out, true);
                pt[..3].copy_from_slice(&out);
                0
            }
            EE_UNITS_SWEEP_OP_GROUP_MOVEMENT => {
                ee_units_location_goal_set_group(a, 0, u8::from(b != 0));
                0
            }
            EE_UNITS_SWEEP_OP_PENDING_GROUPS => {
                let groups = (*crate::world::player_fields::objects_of(a)).mGroupLists;
                ee_units_player_groups_len(groups, PENDING) as i64
            }
            EE_UNITS_SWEEP_OP_TELL => {
                let at = [pt[0], pt[1], pt[2]];
                crate::units::group_host::ee_units_group_tell(a as usize as *mut EeUnitsGroup, p(b), &at);
                0
            }
            // the goals (ag_sweep.rs): unit a, target b (a unit or a patrol group), the point
            EE_UNITS_SWEEP_OP_GOAL_MOVE => {
                goal(ee_units_goal_new_location(true, pt[0], pt[1], pt[2], true, pt[3] != 0.0, pt[3], false, 0))
            }
            EE_UNITS_SWEEP_OP_GOAL_ATTACK_GROUND => goal(ee_units_goal_new_point(
                crate::unit_ids::EEUnitGoalKind::kGoalAttackGround as u8,
                true,
                EE_COMBAT_GOAL_NEW_GROUND,
                pt[0],
                pt[1],
                pt[2],
            )),
            EE_UNITS_SWEEP_OP_GOAL_GATHER => {
                goal(ee_units_goal_new_io(KIND_GATHER, true, EE_UNITS_GOAL_NEW_GATHER, a, b, null_mut()))
            }
            EE_UNITS_SWEEP_OP_GOAL_HEAL => {
                goal(ee_units_goal_new_io(KIND_HEAL, true, EE_COMBAT_GOAL_NEW_HEAL, a, 0, null_mut()))
            }
            EE_UNITS_SWEEP_OP_GOAL_EXPLORE => {
                goal(ee_units_goal_new_io(KIND_EXPLORE, true, EE_UNITS_GOAL_NEW_EXPLORE, 0, 0, null_mut()))
            }
            EE_UNITS_SWEEP_OP_GOAL_UNLOAD => goal(ee_units_goal_new_call(
                KIND_UNLOAD,
                true,
                EE_UNITS_GOAL_NEW_UNLOAD,
                a,
                0,
                pt[0] as c_long as i64,
                pt[1] as c_long as i64,
                0,
            )),
            EE_UNITS_SWEEP_OP_GOAL_PATROL => {
                let last = crate::units::patrol_group::ee_units_pg_last(b as usize as *mut _) as usize as u64;
                goal(ee_units_goal_new_io(KIND_PATROL, true, EE_UNITS_GOAL_NEW_PATROL, b, last, null_mut()))
            }
            _ => 0,
        }
    }
}
