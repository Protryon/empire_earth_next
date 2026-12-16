//! Live aircraft interactions. Each goal, path, animation or traffic call runs
//! after any unit and class reads that supply its arguments have finished.
use super::*;
use crate::ids::AtcId;
use crate::units::cu_records::{FloatField, RecordQuery};

use crate::units::host_fwd::p;
use crate::units::rust_goal::*;
use crate::units::uu::UuHost;
use crate::units::uu_host::Session as WorldUnits;
use crate::units::{atc, goal_calls, goal_obj, host_fwd, rec, ucn_noted};

pub(super) fn patrol_target_in(owner: &dyn crate::world::game_hooks::GameWorld, goal: u64) -> u64 {
    goal_obj::invoke_in(owner, goal, crate::units::rust_goal::GoalAction::PatrolTarget, (0, 0)) as u64
}

pub(super) fn explore_center_in(owner: &dyn crate::world::game_hooks::GameWorld, goal: u64) -> [f32; 3] {
    let mut target = [0.; 3];
    goal_calls::goal_explore_center_in(owner, crate::units::rust_goal::GoalAction::ExploreTile, goal, &mut target);
    [target[0], target[1], 0.]
}

pub(super) fn step_goal_in(owner: &dyn crate::world::game_hooks::GameWorld, goal: u64, unit: u64) {
    goal_obj::invoke_in(owner, goal, crate::units::rust_goal::GoalAction::Step, (unit, 0));
}

pub(super) fn goal_location_in(owner: &dyn crate::world::game_hooks::GameWorld, goal: u64) -> [f32; 3] {
    let mut io = EeUnitsGoalIo::default();
    goal_obj::invoke_io_in(owner, goal, crate::units::rust_goal::GoalAction::Location, (0, 0), &mut io);
    [io.f[0], io.f[1], io.f[2]]
}

pub(super) fn destination_in(
    owner: &dyn crate::world::game_hooks::GameWorld,
    unit: u64,
    goal: u64,
    target: &mut [f32; 3],
) {
    let mut io = EeUnitsGoalIo::default();
    io.f[..3].copy_from_slice(target);
    goal_obj::invoke_io_in(owner, goal, crate::units::rust_goal::GoalAction::Destination, (unit, 0), &mut io);
    target.copy_from_slice(&io.f[..3]);
}

pub(super) fn set_attack_target_in(owner: &dyn crate::world::game_hooks::GameWorld, goal: u64, enemy: u64) {
    goal_obj::invoke_in(owner, goal, crate::units::rust_goal::GoalAction::SetTarget, (enemy, 0));
}

pub(super) fn new_location_in(owner: &dyn crate::world::game_hooks::GameWorld, target: [f32; 3], flag: bool) -> u64 {
    goal_calls::goal_new_location_in(
        owner,
        flag,
        crate::units::location::EeUnitsLocationGoal { location: target, forced_move: true, ..Default::default() },
    )
}

pub(super) fn set_goal_in(owner: &dyn crate::world::game_hooks::GameWorld, unit: u64, goal: u64) {
    crate::units::goals::unit_set_goal_in(owner, unit, crate::units::goals::QueueEntry { index: 0, goal }, false);
}

pub(super) fn goal_action_in(owner: &dyn crate::world::game_hooks::GameWorld, goal: u64) -> i32 {
    goal_obj::invoke_in(owner, goal, crate::units::rust_goal::GoalAction::StartAction, (0, 0)) as i32
}

pub(super) fn attack_ground_goal_in(
    owner: &dyn crate::world::game_hooks::GameWorld,
    target: [f32; 3],
    flag: bool,
) -> u64 {
    goal_calls::attack_ground_in(owner, flag, target)
}

impl UcaRust for crate::units::uc_body::game::SessionGame<'_> {
    fn flight_order(&mut self, actor: (u64, u64), retained: Option<u64>) -> FlightOrder {
        self.map_records(|world| FlightOrder::read(world, actor, retained))
    }
    fn flight_target(&mut self, target: u64) -> FlightTarget {
        rec::with_unit_and_class_in(self.records.owner, target, FlightTarget::read).unwrap_or_default()
    }
    fn patrol_tile(&mut self, goal: u64) -> [i32; 2] {
        let target = patrol_target_in(self.records.owner, goal);
        self.tile_xy(target)
    }
    fn explore_center(&mut self, goal: u64) -> [f32; 3] {
        explore_center_in(self.records.owner, goal)
    }
    fn start_action(&mut self, unit: u64, action: i32) {
        crate::units::cu_body::start_action(
            &mut crate::units::cu_body::game::Game::for_owner(self.records.owner),
            unit,
            i64::from(action),
        );
    }
    fn step_goal(&mut self, goal: u64, unit: u64) {
        step_goal_in(self.records.owner, goal, unit);
    }
    fn ground_target(&mut self, goal: u64) -> [f32; 3] {
        let pt = crate::combat::goal_objects::ground_target_point_for(self.records.owner, goal);
        [pt.x, pt.y, pt.z]
    }
    fn goal_location(&mut self, goal: u64) -> [f32; 3] {
        goal_location_in(self.records.owner, goal)
    }
    fn destination(&mut self, unit: u64, goal: u64, target: &mut [f32; 3]) {
        destination_in(self.records.owner, unit, goal, target);
    }
    fn drop_location(&mut self, unit: u64, target: &mut [f32; 3]) -> u64 {
        crate::combat::cg_query::find_drop_location_for(self.records.owner, unit, 0, target)
    }
    fn location(&mut self, unit: u64) -> [f32; 3] {
        rec::with_unit_in(self.records.owner, unit, |u| {
            let m = &u.physical_model.location.m;
            [m[0][3], m[1][3], m[2][3]]
        })
        .unwrap_or_default()
    }
    fn tile_xy(&mut self, unit: u64) -> [i32; 2] {
        rec::with_unit_in(self.records.owner, unit, |u| [u.rts.mTileX, u.rts.mTileY]).unwrap_or_default()
    }
    fn landing_point(&mut self, unit: u64, target: &mut [f32; 3]) {
        crate::units::landing::find_landing_point_in(self.records.owner, unit, target);
    }
    fn map_tile(&mut self, xy: [i32; 2]) -> u64 {
        crate::units::uc_body::UcHost::tile_at(self, xy)
    }
    fn closest_tile(&mut self, at: [f32; 3]) -> u64 {
        crate::terrain::ground::closest_tile(self.records.owner, at).0
    }
    fn tile_height(&mut self, tile: u64) -> f32 {
        WorldUnits(self.records.owner).tile_height(tile)
    }
    fn approach_carrier(&mut self, class: u64, unit: u64, steep: bool) {
        ucn_noted::ee_units_ucn_approach_carrier(self.records.owner, class, unit, steep);
    }
    fn airfield(&mut self, unit: u64) -> Airfield {
        rec::with_unit_and_class_in(self.records.owner, unit, Airfield::read).unwrap_or_default()
    }
    fn remove_plane(&mut self, field: Airfield, unit: u64) {
        if let Some(id) = field.control {
            atc::host_remove_plane(self.records.owner, id, p(field.home), p(unit));
        }
    }
    fn load_at_home(&mut self, unit: u64) {
        let base = self.home(unit);
        crate::units::cu_cargo::load_cargo(
            &mut crate::units::cu_body::game::Game::for_owner(self.records.owner),
            base,
            unit,
            true,
            false,
        );
    }
    fn set_home(&mut self, unit: u64, airport: u64) {
        crate::units::cu_world::set_home_base(
            &mut crate::units::cu_body::game::Game::for_owner(self.records.owner),
            unit,
            airport,
        );
    }
    fn take_off_carrier(&mut self, class: u64, unit: u64) {
        ucn_noted::ee_units_ucn_take_off_from_carrier(self.records.owner, class, unit);
    }
    fn nearest_airport(&mut self, unit: u64) -> u64 {
        rec::with_unit_and_class_in(self.records.owner, unit, |world, aircraft, class| {
            Airfield::read(world, aircraft, class)
                .control
                .map_or(0, |id| atc::nearest_airport(world, id, p(unit)) as u64)
        })
        .unwrap_or(0)
    }
    fn approach_runway(&mut self, class: u64, unit: u64, dir: (i32, i32)) {
        ucn_noted::ee_units_ucn_approach_runway(self.records.owner, class, unit, dir.0, dir.1);
    }
    fn targets_enemies(&mut self, unit: u64) -> bool {
        rec::with_world_unit_in(self.records.owner, unit, |w, _, u| {
            crate::world::unit_fields::behavior_fields(w, u.complex.mBehavior)
        })
        .flatten()
        .is_some_and(|b| b.mCanTargetEnemies)
    }
    fn nearby_target(&mut self, unit: u64, tile: [i32; 2], radius: f32) -> u64 {
        crate::units::uu_body::find_target_near(
            &mut crate::units::uu_body::game::Search(self.records.owner),
            unit,
            tile,
            radius,
        )
    }
    fn set_attack_target(&mut self, goal: u64, enemy: u64) {
        set_attack_target_in(self.records.owner, goal, enemy);
    }
    fn clear_goals(&mut self, unit: u64) {
        crate::units::cu_life::clear_goals(
            &mut crate::units::cu_body::game::Game::for_owner(self.records.owner),
            unit,
            0,
        );
    }
    fn new_location(&mut self, target: [f32; 3], flag: bool) -> u64 {
        new_location_in(self.records.owner, target, flag)
    }
    fn set_goal(&mut self, unit: u64, goal: u64) {
        set_goal_in(self.records.owner, unit, goal);
    }
    fn goal_action(&mut self, goal: u64) -> i32 {
        goal_action_in(self.records.owner, goal)
    }
    fn action_changed(&mut self, class: u64, unit: u64) {
        crate::units::uck_kinds::game::action_changed_in(self.records.owner, class, unit);
    }
    fn next_airport(&mut self, control: Option<AtcId>, index: u32, unit: u64) -> Option<(u32, u64, u64)> {
        let control = control?;
        self.map_records(|world| super::next_airport(world, control, index, unit))
    }
    fn kill(&mut self, unit: u64) {
        crate::units::cu_body::kill(
            &mut crate::units::cu_body::game::Game::for_owner(self.records.owner),
            unit,
            true,
            false,
            false,
        );
    }
    fn return_to_airport(&mut self, class: u64, unit: u64) {
        ucn_noted::ee_units_ucn_return_to_airport(self.records.owner, class, unit);
    }
    fn take_off_runway(&mut self, class: u64, unit: u64, dir: (i32, i32)) {
        ucn_noted::ee_units_ucn_take_off_from_runway(self.records.owner, class, unit, dir.0, dir.1);
    }
    fn refuel(&mut self, unit: u64, class: u64) {
        self.edit_unit(unit, UnitEdit::Refuel(class));
    }
    fn takeoff_animation(&mut self, unit: u64) {
        crate::units::cu_body::set_animation(
            &mut crate::units::cu_body::game::Game::for_owner(self.records.owner),
            unit,
            0xd,
            -1,
            false,
        );
    }
    fn update_flight_height(&mut self, class: u64, unit: u64) {
        crate::units::step::UnitStep::for_owner(self.records.owner, unit, |step| {
            let Some((point, _)) =
                crate::units::waypoints::list_in(step.world, unit).and_then(|path| path.path_start())
            else {
                return;
            };
            let height = ucn_noted::height_at_in(step.world, class, unit, point);
            UnitEdit::FlightHeight(height).apply_in(step.world, unit);
        });
    }
    fn queue_landing(&mut self, field: Airfield, unit: u64) -> i32 {
        field.control.map_or(0, |id| atc::host_queue_request(self.records.owner, id, p(field.home), p(unit), 1))
    }
    fn attack_ground(&mut self, unit: u64, target: [f32; 3], flag: bool) {
        let goal = attack_ground_goal_in(self.records.owner, target, flag);
        self.set_goal(unit, goal);
    }
    fn range(&mut self, unit: u64) -> f32 {
        FloatField::Range.live_in(self.records.owner, unit)
    }
    fn hit_distance_squared(&mut self, unit: u64, enemy: u64) -> f32 {
        crate::combat::cg_query::hit_distance_squared_for(self.records.owner, unit, enemy, (-10000., -10000.))
    }
    fn transform(&mut self, unit: u64) -> GeTransformation {
        rec::with_unit_in(self.records.owner, unit, |u| u.physical_model.location).unwrap_or(GeTransformation::IDENTITY)
    }
    fn bomb_launch(&mut self, class: u64, unit: u64) -> BombLaunch {
        let (mut launch, model) = self.map_records(|world| {
            let model = host_fwd::UnitModel::linked(world, rec::unit_in(world, unit));
            (BombLaunch::read(world, class, unit), model)
        });
        // Resolve graphic tags after releasing the arena borrow.
        let resources = &model.assets;
        let part = resources.graphics.part(model.handle, model.animation, crate::geom::graphic::Tags::Weapon);
        if part.tag_count.is_some() && !part.points.is_empty() {
            let pt = part
                .points
                .get(model.weapon_tag)
                .map(|&tag| resources.models.tag_chain(tag, model.frame).offset())
                .unwrap_or_default();
            launch.offset = [pt.x, pt.y, pt.z];
        }
        launch
    }
    fn bomb_range(&mut self, unit: u64, enemy: u64) -> (f32, bool, u32) {
        self.map_records(|world| {
            let reach = FloatField::AreaEffect.resolve(world, unit);
            let moving =
                rec::unit_and_class_in(world, enemy).is_some_and(|(u, c)| FlightTarget::read(world, u, c).moving());
            let ammunition = rec::unit_in(world, unit).map_or(0, |u| u.complex.mAmmunition);
            (reach, moving, ammunition)
        })
    }
    fn drop_path(&mut self, unit: u64) {
        crate::units::waypoints::drop_path(self.records.owner, unit);
    }
    fn ground_under(&mut self, unit: u64) -> f32 {
        rec::TileSource::Unit(unit).read(self.records.owner, |tile| tile.height()).unwrap_or_default()
    }
    fn spin_input(&mut self, class: u64, unit: u64) -> (Option<i32>, GeOrientation) {
        self.map_records(|world| {
            let model = world
                .unit_classes()
                .by_handle(class)
                .and_then(|c| crate::units::uc_view::physics_model_kind(c.links.mPhysicsModel.raw()));
            let spin = rec::unit_in(world, unit).map(|u| u.complex.mAngularVelocity).unwrap_or_default();
            (model, spin)
        })
    }
    fn compute_roll(&mut self, model: i32, unit: u64, yaw: f32) -> f32 {
        crate::units::pm::ee_units_pm_compute_roll(self.records.owner, model, crate::units::host_fwd::p(unit), yaw)
    }
    fn path_toward(&mut self, unit: u64, from: [f32; 3], to: [f32; 3], snap: bool) {
        crate::units::cls_move_host::ee_units_mv_path_toward_in(
            self.records.owner,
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
        crate::units::cls_move_host::ee_units_mv_add_waypoint_at_in(
            self.records.owner,
            unit,
            p[0],
            p[1],
            p[2],
            u8::from(snap),
        );
    }
    fn aim_point(&mut self, unit: u64, target: [f32; 3]) -> [f32; 3] {
        crate::units::uu_ffi::aim_point_in(self.records.owner, unit, target)
    }
}
