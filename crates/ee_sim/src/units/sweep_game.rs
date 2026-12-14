//! Commands issued by the EE-SIM unit and active-group capture profiles.
//! Each goal receives its own position; there is no shared scratch buffer.
#![cfg(not(test))]

use crate::units::{
    ag_sweep::{ActiveGroups, GroupCapture},
    group_host::GameGroups,
    group_obj as go,
    unit_sweep::{ClassInfo, PlacementHost, UnitOrders},
};

use crate::units::{
    cls_dispatch::{self, EE_UNITS_BODY_CREATE_UNIT},
    goal_calls as goals,
    rust_goal::GoalAction,
};
pub(super) struct Game;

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
        crate::units::uu_host::class_read(class, |c| cls_dispatch::is_building(c.category() as usize))
    }
    fn class_info(&mut self, class: u64) -> ClassInfo {
        let building = self.is_building(class);
        let land = cls_dispatch::class_is_land_building(class);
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
            goals::ee_units_goal_new_location(false, x, y, z, true, false, 0.0, false, 0)
        };
        crate::units::goals::ee_units_unit_set_goal(unit, goal, false, 0);
    }
}

impl GroupCapture for Game {
    fn move_goal(&mut self, [x, y, z]: [f32; 3], yaw: f32) -> u64 {
        goals::ee_units_goal_new_location(true, x, y, z, true, yaw != 0.0, yaw, false, 0)
    }
    fn move_together(&mut self, goal: u64, together: bool) {
        goals::ee_units_location_goal_set_group(goal, 0, u8::from(together));
    }
    fn goal_location(&mut self, goal: u64) -> [f32; 3] {
        let mut point = [0.; 3];
        goals::ee_units_goal_point(GoalAction::Location, goal, 0, &mut point, true);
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
        goals::attack(true, unit, target, false)
    }
    fn attack_ground(&mut self, point: [f32; 3]) -> u64 {
        goals::attack_ground(true, point)
    }
    fn gather(&mut self, resource: u64, storage: u64) -> u64 {
        goals::gather(true, resource, storage)
    }
    fn heal(&mut self, target: u64) -> u64 {
        goals::heal(true, target)
    }
    fn explore(&mut self) -> u64 {
        goals::explore(true)
    }
    fn unload(&mut self, unit: u64, (x, y): (i64, i64)) -> u64 {
        // Retain the original point buffer's float conversion before encoding the tile.
        goals::unload(true, unit, [x as f32 as i32, y as f32 as i32])
    }
    fn patrol(&mut self, patrol: u64) -> u64 {
        let last = crate::units::patrol_group::game_last(patrol);
        goals::patrol(true, patrol, last)
    }
}
