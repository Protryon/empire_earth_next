//! Commands issued by the EE-SIM unit and active-group capture profiles.
//! Each goal receives its own position; there is no shared scratch buffer.
#![cfg(not(test))]

use crate::units::{
    ag_sweep::{ActiveGroups, GroupCapture},
    group_host::GameGroups,
    group_obj as go,
    unit_sweep::{ClassInfo, PlacementHost, UnitOrders},
};

use crate::combat::goal_dispatch::{EE_COMBAT_GOAL_NEW_ATTACK, EE_COMBAT_GOAL_NEW_GROUND, EE_COMBAT_GOAL_NEW_HEAL};
use crate::units::cls_dispatch::{
    EE_UNITS_BODY_CREATE_UNIT, EE_UNITS_BODY_IS_BUILDING, EE_UNITS_BODY_IS_LAND_BUILDING,
};
use crate::units::goal_calls::{
    ee_units_goal_new_call, ee_units_goal_new_io, ee_units_goal_new_location, ee_units_goal_new_point,
    ee_units_goal_point, ee_units_location_goal_set_group,
};
use crate::units::rust_goal::{
    EE_UNITS_GOAL_LOCATION, EE_UNITS_GOAL_NEW_EXPLORE, EE_UNITS_GOAL_NEW_GATHER, EE_UNITS_GOAL_NEW_PATROL,
    EE_UNITS_GOAL_NEW_UNLOAD,
};
pub(super) struct Game;

/// the goal kinds (`EEUnitGoal::New*`'s first argument)
const KIND_ATTACK_UNIT: u8 = 2;
const KIND_GATHER: u8 = 6;
const KIND_UNLOAD: u8 = 8;
const KIND_PATROL: u8 = 9;
const KIND_EXPLORE: u8 = 10;
const KIND_HEAL: u8 = 15;

/// `EEClassBody(class, row)` (ee/EEUnitKind.h)
fn body(class: u64, row: usize) -> u8 {
    crate::units::uu_host::class_read(class, |c| {
        let category = c.category() as u32;
        if category < 256 {
            crate::units::cls_dispatch::EE_UNIT_CLASS_BODIES[row][category as usize]
        } else {
            0
        }
    })
}

/// `EEUnit::GetPosition(out)`: a complex unit's location, else its tile's centre at the tile's height.
fn position(unit: u64) -> [f32; 3] {
    crate::units::uu_host::read(|t| {
        let Some(u) = crate::units::rec::unit_view(t, unit) else { return [0.0; 3] };
        if u.is_complex() {
            return u.location();
        }
        let (x, y) = u.tile_xy();
        [x as f32 + 0.5, y as f32 + 0.5, u.tile().map_or(0.0, |tile| tile.height())]
    })
}

impl PlacementHost for Game {
    fn create_unit(&mut self, class: u64, player: u64, (x, y): (i64, i64)) -> u64 {
        let id = crate::units::rec::with_player_ref(player, |pl| pl.rts.mPlayerID as i64).unwrap_or(0);
        let tile = i64::from(x as i32 as u32) | ((y as i32 as u32 as u64) << 32) as i64;
        crate::units::uck_dispatch::game::run_dispatch(EE_UNITS_BODY_CREATE_UNIT, (class, 0), (0, tile, id * 2), None)
            as u64
    }
    fn add_pending(&mut self, player: u64) {
        crate::units::player_units::add_pending_units(player, false, true);
    }
    fn flush_placements(&mut self) {
        crate::units::placement::flush();
    }
    fn place_on_ground(&mut self, unit: u64) {
        crate::units::cu_more::game::place_unit_on_ground(unit);
    }
}
impl UnitOrders for Game {
    fn is_building(&mut self, class: u64) -> bool {
        body(class, EE_UNITS_BODY_IS_BUILDING) == 1
    }
    fn class_info(&mut self, class: u64) -> ClassInfo {
        let building = self.is_building(class);
        let land = crate::units::cu_fwd_view::class_test(EE_UNITS_BODY_IS_LAND_BUILDING, class) != 0;
        let aircraft = crate::units::cu_fwd_view::is_aircraft(class) != 0;
        let model = crate::units::rec::with_class_ref(class, |c| c.links.mPhysicsModel.raw()).unwrap_or(0);
        ClassInfo {
            building,
            land_building: land,
            aircraft,
            model: crate::units::uc_view::physics_model_kind(model).map(|k| k as u8),
        }
    }
    fn produce(&mut self, from: u64, class: u64) -> bool {
        let producer = crate::units::rec::unit_class_handle(from);
        crate::units::uc_produce::produce_unit(
            &mut crate::units::uc_body::game::Game::default(),
            producer,
            from,
            class,
            false,
        )
    }
    fn order(&mut self, unit: u64, target: u64, attack: bool) {
        let goal = if attack {
            self.attack_unit(unit, target)
        } else {
            let [x, y, z] = position(target);
            ee_units_goal_new_location(false, x, y, z, true, false, 0.0, false, 0)
        };
        crate::units::goals::ee_units_unit_set_goal(unit, goal, false, 0);
    }
}

impl GroupCapture for Game {
    fn move_goal(&mut self, [x, y, z]: [f32; 3], yaw: f32) -> u64 {
        ee_units_goal_new_location(true, x, y, z, true, yaw != 0.0, yaw, false, 0)
    }
    fn move_together(&mut self, goal: u64, together: bool) {
        ee_units_location_goal_set_group(goal, 0, u8::from(together));
    }
    fn goal_location(&mut self, goal: u64) -> [f32; 3] {
        let mut point = [0.; 3];
        ee_units_goal_point(EE_UNITS_GOAL_LOCATION, goal, 0, &mut point, true);
        point
    }
    fn pending_count(&mut self, player: u64) -> u32 {
        crate::units::group_host::with_lists(player, |groups| groups.pending.len() as u32)
    }
    fn random(&mut self) -> i32 {
        crate::units::uc_view::physics_random_range(0, 0x3fff_ffff) as i32
    }
}
impl ActiveGroups for Game {
    fn create_group(&mut self, player: u64) -> u64 {
        go::new(&mut GameGroups, go::EE_UNITS_GROUP_KIND_ACTIVE, player, 0) as u64
    }
    fn add_member(&mut self, group: u64, unit: u64) {
        go::add_member(&mut GameGroups, group as go::G, unit, true);
    }
    fn set_formation(&mut self, group: u64, formation: u64) {
        go::set_formation(&mut GameGroups, group as go::G, formation);
    }
    fn set_goal(&mut self, group: u64, goal: u64, queued: bool) {
        go::set_goal(&mut GameGroups, group as go::G, goal, queued);
    }
    fn enqueue_and_plan(&mut self, group: u64) {
        let player = go::player_of(group);
        crate::units::group_host::with_lists(player, |groups| groups.pending.push(group));
        crate::units::ag_host::ee_units_ag_plan(group);
    }
    fn tell(&mut self, group: u64, unit: u64) {
        let at = position(unit);
        go::tell_group(&mut GameGroups, group as go::G, unit, at);
    }
    fn attack_unit(&mut self, unit: u64, target: u64) -> u64 {
        ee_units_goal_new_call(KIND_ATTACK_UNIT, true, EE_COMBAT_GOAL_NEW_ATTACK, unit, target, 0, 0, 0)
    }
    fn attack_ground(&mut self, [x, y, z]: [f32; 3]) -> u64 {
        ee_units_goal_new_point(
            crate::unit_ids::EEUnitGoalKind::kGoalAttackGround as u8,
            true,
            EE_COMBAT_GOAL_NEW_GROUND,
            x,
            y,
            z,
        )
    }
    fn gather(&mut self, resource: u64, storage: u64) -> u64 {
        ee_units_goal_new_io(KIND_GATHER, true, EE_UNITS_GOAL_NEW_GATHER, resource, storage, None)
    }
    fn heal(&mut self, target: u64) -> u64 {
        ee_units_goal_new_io(KIND_HEAL, true, EE_COMBAT_GOAL_NEW_HEAL, target, 0, None)
    }
    fn explore(&mut self) -> u64 {
        ee_units_goal_new_io(KIND_EXPLORE, true, EE_UNITS_GOAL_NEW_EXPLORE, 0, 0, None)
    }
    fn unload(&mut self, unit: u64, (x, y): (i64, i64)) -> u64 {
        // Retain the original point buffer's float conversion before encoding the tile.
        ee_units_goal_new_call(
            KIND_UNLOAD,
            true,
            EE_UNITS_GOAL_NEW_UNLOAD,
            unit,
            0,
            x as f32 as i32 as i64,
            y as f32 as i32 as i64,
            0,
        )
    }
    fn patrol(&mut self, patrol: u64) -> u64 {
        let last = crate::units::patrol_group::game_last(patrol);
        ee_units_goal_new_io(KIND_PATROL, true, EE_UNITS_GOAL_NEW_PATROL, patrol, last, None)
    }
}
