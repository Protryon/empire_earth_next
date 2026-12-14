//! Live aircraft interactions. Each goal, path, animation or traffic call runs
//! after any unit and class reads that supply its arguments have finished.
use super::*;
use crate::ids::AtcId;
use crate::unit_ids::EEUnitGoalKind as K;
use crate::units::host_fwd::p;
use crate::units::rust_goal::*;
use crate::units::uu::UuHost;
use crate::units::uu_host::Game as WorldUnits;
use crate::units::{atc, goal_calls, goal_obj, host_fwd, rec, uc_view, ucn_noted};

impl UcaRust for crate::units::uc_body::game::Game {
    fn goal(&mut self, unit: u64) -> u64 {
        rec::with_unit(unit, |u| u.complex.mGoalState.map_or(0, crate::ids::GoalId::to_raw)).unwrap_or_default()
    }
    fn goal_kind(&mut self, goal: u64) -> u8 {
        if goal == 0 {
            0
        } else {
            goal_obj::goal_kind_at(goal as usize)
        }
    }
    fn patrol_tile(&mut self, goal: u64) -> [i32; 2] {
        let target = goal_obj::invoke(goal, EE_UNITS_GOAL_PATROL_TARGET, (0, 0)) as u64;
        self.tile_xy(target)
    }
    fn location_point(&mut self, goal: u64) -> [f32; 3] {
        let pt = goal_calls::ee_units_goal_location_point_any(goal);
        [pt.x, pt.y, pt.z]
    }
    fn explore_center(&mut self, goal: u64) -> [f32; 3] {
        let mut target = [0.; 3];
        goal_calls::ee_units_goal_explore_center(EE_UNITS_GOAL_EXPLORE_TILE, goal, &mut target);
        [target[0], target[1], 0.]
    }
    fn start_action(&mut self, unit: u64, action: i32) {
        crate::units::cu_body::start_action(&mut crate::units::cu_body::game::Game::default(), unit, i64::from(action));
    }
    fn step_goal(&mut self, goal: u64, unit: u64) {
        goal_obj::invoke(goal, EE_UNITS_GOAL_STEP, (unit, 0));
    }
    fn traffic_type(&mut self, unit: u64) -> i32 {
        rec::with_unit_class(unit, |_, c| c.fields.mAirTrafficType).unwrap_or_default()
    }
    fn ground_target(&mut self, goal: u64) -> [f32; 3] {
        let pt = crate::combat::goal_objects::ee_combat_ground_target_point(goal);
        [pt.x, pt.y, pt.z]
    }
    fn goal_location(&mut self, goal: u64) -> [f32; 3] {
        let mut io = EeUnitsGoalIo::default();
        goal_obj::invoke_io(goal, EE_UNITS_GOAL_LOCATION, (0, 0), &mut io);
        [io.f[0], io.f[1], io.f[2]]
    }
    fn destination(&mut self, unit: u64, goal: u64, target: &mut [f32; 3]) {
        let mut io = EeUnitsGoalIo::default();
        io.f[..3].copy_from_slice(target);
        goal_obj::invoke_io(goal, EE_UNITS_GOAL_DESTINATION, (unit, 0), &mut io);
        target.copy_from_slice(&io.f[..3]);
    }
    fn attack_target(&mut self, goal: u64) -> u64 {
        crate::combat::goal_attack::attack_of(goal).target
    }
    fn complex(&mut self, unit: u64) -> u64 {
        rec::complex_handle(unit)
    }
    fn has_projectile(&mut self, unit: u64) -> bool {
        rec::with_unit_class(unit, |_, c| c.links.mProjectileClass.is_some()).unwrap_or(false)
    }
    fn drop_location(&mut self, unit: u64, target: &mut [f32; 3]) -> u64 {
        crate::combat::cg_query::ee_units_cgq_find_drop_location(unit, 0, target)
    }
    fn location(&mut self, unit: u64) -> [f32; 3] {
        host_fwd::unit_location(unit)
    }
    fn footprint(&mut self, unit: u64) -> ([i32; 2], i32) {
        rec::with_unit_and_class(unit, |_, u, c| {
            ([u.rts.mTileX as i32, u.rts.mTileY as i32], c.map_or(0, |c| c.fields.mTileSize as i32))
        })
        .unwrap_or_default()
    }
    fn tile_xy(&mut self, unit: u64) -> [i32; 2] {
        rec::with_unit(unit, |u| [u.rts.mTileX as i32, u.rts.mTileY as i32]).unwrap_or_default()
    }
    fn cruise(&mut self, class: u64) -> f32 {
        rec::with_class(class, |c| c.unit_class().fields.mCruiseAltitude).unwrap_or_default()
    }
    fn landing_point(&mut self, unit: u64, target: &mut [f32; 3]) {
        crate::units::landing::ee_units_find_landing_point(unit, target);
    }
    fn map_tile(&mut self, xy: [i32; 2]) -> u64 {
        let map = WorldUnits.map();
        WorldUnits.map_tile(map, xy[0], xy[1])
    }
    fn closest_tile(&mut self, at: [f32; 3]) -> u64 {
        crate::terrain::ground::closest_tile(at).0 as u64
    }
    fn tile_height(&mut self, tile: u64) -> f32 {
        WorldUnits.tile_height(tile)
    }
    fn approach_carrier(&mut self, class: u64, unit: u64, steep: bool) {
        ucn_noted::ee_units_ucn_approach_carrier(class, unit, steep);
    }
    fn traffic(&mut self, unit: u64) -> Option<AtcId> {
        rec::with_read(|t| uc_view::air_traffic(&rec::unit_view(t, unit)?))
    }
    fn remove_plane(&mut self, control: Option<AtcId>, unit: u64) {
        if let Some(id) = control {
            let base = self.home(unit);
            atc::host_remove_plane(id, p(base), p(unit));
        }
    }
    fn load_at_home(&mut self, unit: u64) {
        let base = self.home(unit);
        crate::units::cu_cargo::load_cargo(
            &mut crate::units::cu_body::game::Game::default(),
            base,
            unit as u64,
            true,
            false,
        );
    }
    fn set_home(&mut self, unit: u64, airport: u64) {
        crate::units::cu_world::set_home_base(&mut crate::units::cu_body::game::Game::default(), unit, airport as u64);
    }
    fn take_off_carrier(&mut self, class: u64, unit: u64) {
        ucn_noted::ee_units_ucn_take_off_from_carrier(class, unit);
    }
    fn nearest_airport(&mut self, control: Option<AtcId>, unit: u64) -> u64 {
        control.map_or(0, |id| atc::host_find_nearest_airport(id, p(unit)) as u64)
    }
    fn home(&mut self, unit: u64) -> u64 {
        rec::with_read(|t| rec::unit_view(t, unit).map_or(0, |u| u.home_base_handle()))
    }
    fn home_facing(&mut self, unit: u64) -> u32 {
        let base = self.home(unit);
        rec::with_unit(base, |b| b.complex.mFacing).unwrap_or_default()
    }
    fn approach_runway(&mut self, class: u64, unit: u64, dir: (i32, i32)) {
        ucn_noted::ee_units_ucn_approach_runway(class, unit, dir.0, dir.1);
    }
    fn targets_enemies(&mut self, unit: u64) -> bool {
        let behavior = rec::with_unit(unit, |u| u.complex.mBehavior).flatten();
        crate::world::unit_fields::behavior_fields(behavior).is_some_and(|b| b.mCanTargetEnemies)
    }
    fn nearby_target(&mut self, unit: u64, tile: [i32; 2], radius: f32) -> u64 {
        use crate::units::uu_body;
        uu_body::game::call(
            uu_body::EE_UNITS_UB_DO_FIND_TARGET_NEAR,
            [unit, 0],
            [i64::from(tile[0]), i64::from(tile[1]), i64::from(radius.to_bits())],
        ) as u64
    }
    fn set_attack_target(&mut self, goal: u64, enemy: u64) {
        goal_obj::invoke(goal, crate::combat::goal_dispatch::EE_COMBAT_GOAL_SET_TARGET, (enemy, 0));
    }
    fn clear_goals(&mut self, unit: u64) {
        crate::units::cu_life::clear_goals(&mut crate::units::cu_body::game::Game::default(), unit, 0);
    }
    fn goal_flag(&mut self, goal: u64) -> bool {
        goal_obj::goal_b1c(goal)
    }
    fn new_location(&mut self, target: [f32; 3], flag: bool) -> u64 {
        goal_calls::ee_units_goal_new_location(flag, target[0], target[1], target[2], true, false, 0., false, 0)
    }
    fn set_goal(&mut self, unit: u64, goal: u64) {
        crate::units::goals::ee_units_unit_set_goal(unit, goal, false, 0);
    }
    fn goal_action(&mut self, goal: u64) -> i32 {
        goal_obj::invoke(goal, EE_UNITS_GOAL_START_ACTION, (0, 0)) as i32
    }
    fn action_changed(&mut self, class: u64, unit: u64) {
        use crate::units::uck_kinds;
        uck_kinds::game::ee_units_uck_call(uck_kinds::EE_UNITS_UCK_DO_ACTION_CHANGED, p(class), p(unit), 0, 0, 0, 0.);
    }
    fn airport_slot(&mut self, control: Option<AtcId>, index: u32) -> Option<u64> {
        let id = control?;
        atc::with_atc(id, |atc| (index < atc.slot_count()).then(|| atc.slot_airport(index) as u64))?
    }
    fn kill(&mut self, unit: u64) {
        crate::units::cu_body::kill(&mut crate::units::cu_body::game::Game::default(), unit, true, false, false);
    }
    fn container(&mut self, unit: u64) -> u64 {
        rec::with_read(|t| rec::unit_view(t, unit).map_or(0, |u| u.container_handle()))
    }
    fn return_to_airport(&mut self, class: u64, unit: u64) {
        ucn_noted::ee_units_ucn_return_to_airport(class, unit);
    }
    fn take_off_runway(&mut self, class: u64, unit: u64, dir: (i32, i32)) {
        ucn_noted::ee_units_ucn_take_off_from_runway(class, unit, dir.0, dir.1);
    }
    fn refuel(&mut self, unit: u64, class: u64) {
        if let Some(time) = rec::with_unit_stats(unit, |s| s.mFlightTime) {
            self.edit_unit(unit, UnitEdit::FlightTime(time));
        }
        if let Some(ammo) = rec::with_class(class, |c| {
            let fields = &c.unit_class().fields;
            (!fields.mIsParatrooperBomber).then_some(fields.mAmmunition as u32)
        })
        .flatten()
        {
            self.edit_unit(unit, UnitEdit::Ammunition(ammo));
        }
    }
    fn takeoff_animation(&mut self, unit: u64) {
        crate::units::cu_body::set_animation(&mut crate::units::cu_body::game::Game::default(), unit, 0xd, -1, false);
    }
    fn waypoint(&mut self, unit: u64) -> Option<[f32; 3]> {
        crate::units::waypoints::with_list(unit, |l| l.path_start()).flatten().map(|(p, _)| p)
    }
    fn height_at(&mut self, class: u64, unit: u64, point: [f32; 3]) -> f32 {
        ucn_noted::ee_units_ucn_height_at(class, unit, point[0], point[1], point[2])
    }
    fn queue_landing(&mut self, control: Option<AtcId>, unit: u64) -> i32 {
        control.map_or(0, |id| atc::host_queue_request(id, p(self.home(unit)), p(unit), 1))
    }
    fn attack_ground(&mut self, unit: u64, target: [f32; 3], flag: bool) {
        let goal = goal_calls::ee_units_goal_new_point(
            K::kGoalAttackGround as u8,
            flag,
            crate::combat::goal_dispatch::EE_COMBAT_GOAL_NEW_GROUND,
            target[0],
            target[1],
            target[2],
        );
        self.set_goal(unit, goal);
    }
    fn velocity(&mut self, unit: u64) -> f32 {
        rec::with_unit(unit, |u| u.complex.mVelocity).unwrap_or_default()
    }
    fn range(&mut self, unit: u64) -> f32 {
        rec::with_unit_stats(unit, |s| s.mRange).unwrap_or_default()
    }
    fn hit_distance_squared(&mut self, unit: u64, enemy: u64) -> f32 {
        crate::combat::cg_query::cgq_hit_distance_squared(unit, enemy, -10000., -10000.)
    }
    fn add_weight(&mut self, unit: u64) {
        if let Some(id) = self.traffic(unit) {
            atc::host_add_cargo_weight(id, p(unit));
        }
    }
    fn transform(&mut self, unit: u64) -> GeTransformation {
        rec::with_unit(unit, |u| u.physical_model.location).unwrap_or(GeTransformation::IDENTITY)
    }
    fn bomb_offset(&mut self, unit: u64) -> [f32; 3] {
        let model = host_fwd::unit_model_state(unit);
        let resources = crate::world::game_hooks::shared();
        let part = resources.graphics.part(model.handle, model.animation, crate::geom::graphic::Tags::Weapon);
        if part.tag_count.is_none() || part.points.is_empty() {
            return [0., 0., 0.5];
        }
        let (index, frame) =
            rec::with_unit(unit, |u| (u.complex.mWeaponTagPoint as usize, u.physical_model.frame)).unwrap_or_default();
        let pt = part.points.get(index).map(|&tag| resources.models.tag_chain(tag, frame).offset()).unwrap_or_default();
        [pt.x, pt.y, pt.z]
    }
    fn gravity(&mut self, class: u64) -> f32 {
        let projectile = rec::with_class(class, |c| c.projectile_class_handle()).unwrap_or_default();
        rec::with_class(projectile, |c| c.unit_class().fields.mAcceleration).unwrap_or_default()
    }
    fn launch_speed(&mut self, unit: u64) -> f32 {
        rec::with_unit_stats(unit, |s| s.mLaunchSpeed).unwrap_or_default()
    }
    fn stats_scale(&mut self, unit: u64) -> f32 {
        rec::with_unit_stats(unit, |s| s.mScale).unwrap_or_default()
    }
    fn area_effect(&mut self, unit: u64) -> f32 {
        rec::with_unit_stats(unit, |s| s.mAreaEffect).unwrap_or_default()
    }
    fn ammunition(&mut self, unit: u64) -> u32 {
        rec::with_unit(unit, |u| u.complex.mAmmunition).unwrap_or_default()
    }
    fn drop_path(&mut self, unit: u64) {
        crate::units::waypoints::ee_units_waypoints_drop(unit);
    }
    fn ground_under(&mut self, unit: u64) -> f32 {
        WorldUnits.tile_height(rec::unit_tile_handle(unit))
    }
    fn physics_model(&self, class: u64) -> Option<i32> {
        let model = crate::units::uc_host_fwd::class_links(class)?.mPhysicsModel;
        crate::units::uc_view::physics_model_kind(model.raw())
    }
    fn angular_velocity(&self, unit: u64) -> GeOrientation {
        crate::units::rec::with_unit(unit, |u| u.complex.mAngularVelocity).unwrap_or_default()
    }
    fn compute_roll(&mut self, model: i32, unit: u64, yaw: f32) -> f32 {
        crate::units::pm::ee_units_pm_compute_roll(model, crate::units::host_fwd::p(unit), yaw)
    }
    fn path_toward(&mut self, unit: u64, from: [f32; 3], to: [f32; 3], snap: bool) {
        crate::units::cls_move_host::ee_units_mv_path_toward(
            unit,
            from[0],
            from[1],
            from[2],
            to[0],
            to[1],
            to[2],
            u8::from(snap),
        );
    }
    fn add_waypoint_at(&mut self, unit: u64, p: [f32; 3], snap: bool) {
        crate::units::cls_move_host::ee_units_mv_add_waypoint_at(unit, p[0], p[1], p[2], u8::from(snap));
    }
    fn aim_point(&mut self, unit: u64, target: [f32; 3]) -> [f32; 3] {
        crate::units::uu_ffi::aim_point(unit, target)
    }
}
