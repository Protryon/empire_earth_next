//! Live aircraft interactions. Each goal, path, animation or traffic call runs
//! after any unit and class reads that supply its arguments have finished.
use super::*;
use crate::ids::{AtcId, GoalId, UnitClassHandle, UnitHandle};
use crate::units::eu_more::UnitRecords;

use crate::units::rust_goal::*;
use crate::units::{atc, goal_calls, goal_obj, host_fwd, rec, ucn_noted};

pub(super) fn explore_center_in(
    owner: &dyn crate::world::game_hooks::GameWorld,
    goal: Option<GoalId>,
    sim_world: &mut crate::World,
) -> [f32; 3] {
    let mut target = [0.; 3];
    goal_calls::goal_explore_center_in(
        owner,
        crate::units::rust_goal::GoalAction::ExploreTile,
        goal,
        &mut target,
        sim_world,
    );
    [target[0], target[1], 0.]
}

pub(super) fn step_goal_in(
    owner: &dyn crate::world::game_hooks::GameWorld,
    goal: Option<GoalId>,
    unit: Option<UnitHandle>,
    sim_world: &mut crate::World,
) {
    goal_obj::invoke_in(
        owner,
        goal,
        crate::units::rust_goal::GoalAction::Step,
        crate::units::rust_goal::GoalArgs::Unit(unit),
        sim_world,
    );
}

pub(super) fn goal_location_in(
    owner: &dyn crate::world::game_hooks::GameWorld,
    goal: Option<GoalId>,
    sim_world: &mut crate::World,
) -> [f32; 3] {
    let mut io = EeUnitsGoalIo::default();
    goal_obj::invoke_io_in(
        owner,
        goal,
        crate::units::rust_goal::GoalAction::Location,
        crate::units::rust_goal::GoalArgs::None,
        &mut io,
        sim_world,
    );
    [io.f[0], io.f[1], io.f[2]]
}

pub(super) fn destination_in(
    owner: &dyn crate::world::game_hooks::GameWorld,
    unit: Option<UnitHandle>,
    goal: Option<GoalId>,
    target: &mut [f32; 3],
    sim_world: &mut crate::World,
) {
    let mut io = EeUnitsGoalIo::default();
    io.f[..3].copy_from_slice(target);
    goal_obj::invoke_io_in(
        owner,
        goal,
        crate::units::rust_goal::GoalAction::Destination,
        crate::units::rust_goal::GoalArgs::Unit(unit),
        &mut io,
        sim_world,
    );
    target.copy_from_slice(&io.f[..3]);
}

pub(super) fn set_attack_target_in(
    owner: &dyn crate::world::game_hooks::GameWorld,
    goal: Option<GoalId>,
    enemy: Option<UnitHandle>,
    sim_world: &mut crate::World,
) {
    goal_obj::invoke_in(
        owner,
        goal,
        crate::units::rust_goal::GoalAction::SetTarget,
        crate::units::rust_goal::GoalArgs::Unit(enemy),
        sim_world,
    );
}

pub(super) fn new_location_in(
    owner: &dyn crate::world::game_hooks::GameWorld,
    target: [f32; 3],
    flag: bool,
    sim_world: &mut crate::World,
) -> GoalId {
    goal_calls::goal_new_location_in(
        owner,
        flag,
        crate::units::location::EeUnitsLocationGoal { location: target, forced_move: true, ..Default::default() },
        sim_world,
    )
}

pub(super) fn set_goal_in(
    owner: &dyn crate::world::game_hooks::GameWorld,
    unit: Option<UnitHandle>,
    goal: GoalId,
    sim_world: &mut crate::World,
) {
    crate::units::goals::unit_set_goal_in(
        owner,
        unit,
        crate::units::goals::QueueEntry { index: 0, goal: Some(goal) },
        false,
        sim_world,
    );
}

pub(super) fn goal_action_in(
    owner: &dyn crate::world::game_hooks::GameWorld,
    goal: GoalId,
    sim_world: &mut crate::World,
) -> i32 {
    goal_obj::invoke_in(
        owner,
        goal,
        crate::units::rust_goal::GoalAction::StartAction,
        crate::units::rust_goal::GoalArgs::None,
        sim_world,
    ) as i32
}

pub(super) fn attack_ground_goal_in(
    owner: &dyn crate::world::game_hooks::GameWorld,
    target: [f32; 3],
    flag: bool,
    sim_world: &mut crate::World,
) -> GoalId {
    goal_calls::attack_ground_in(owner, flag, target, sim_world)
}

impl UcaRust for crate::units::uc_body::game::SessionGame<'_> {
    fn flight_order(
        &mut self,
        actor: (Option<UnitClassHandle>, Option<UnitHandle>),
        retained: Option<Option<GoalId>>,
        sim_world: &crate::World,
    ) -> FlightOrder {
        self.map_records(|world| FlightOrder::read(world, actor, retained), sim_world)
    }
    fn explore_center(&mut self, goal: Option<GoalId>, sim_world: &mut crate::World) -> [f32; 3] {
        explore_center_in(self.records.owner, goal, sim_world)
    }
    fn start_action(&mut self, unit: Option<UnitHandle>, action: i32, sim_world: &mut crate::World) {
        crate::units::cu_body::start_action(
            &mut crate::units::cu_body::game::Game::for_owner(self.records.owner),
            unit,
            i64::from(action),
            sim_world,
        );
    }
    fn step_goal(&mut self, goal: Option<GoalId>, unit: Option<UnitHandle>, sim_world: &mut crate::World) {
        step_goal_in(self.records.owner, goal, unit, sim_world);
    }
    fn goal_location(&mut self, goal: Option<GoalId>, sim_world: &mut crate::World) -> [f32; 3] {
        goal_location_in(self.records.owner, goal, sim_world)
    }
    fn destination(
        &mut self,
        unit: Option<UnitHandle>,
        goal: Option<GoalId>,
        target: &mut [f32; 3],
        sim_world: &mut crate::World,
    ) {
        destination_in(self.records.owner, unit, goal, target, sim_world);
    }
    fn drop_location(
        &mut self,
        unit: Option<UnitHandle>,
        target: &mut [f32; 3],
        sim_world: &mut crate::World,
    ) -> Option<UnitHandle> {
        crate::combat::cg_query::find_drop_location_for(self.records.owner, unit, None, target, sim_world)
    }
    fn airfield(&mut self, unit: Option<UnitHandle>, sim_world: &crate::World) -> Airfield {
        rec::with_unit_and_class_in(self.records.owner, unit, Airfield::read, sim_world).unwrap_or_default()
    }
    fn remove_plane(&mut self, field: Airfield, unit: Option<UnitHandle>, sim_world: &mut crate::World) {
        let units = sim_world.units();
        let listed = (units.id_of_handle(field.home), units.id_of_handle(unit));
        if let (Some(id), (Some(home), Some(plane))) = (field.control, listed) {
            atc::host_remove_plane(self.records.owner, id, home, plane, sim_world);
        }
    }
    fn load_at_home(&mut self, unit: Option<UnitHandle>, sim_world: &mut crate::World) {
        let base = self.home(unit, sim_world);
        crate::units::cu_cargo::load_cargo(
            &mut crate::units::cu_body::game::Game::for_owner(self.records.owner),
            base,
            unit,
            true,
            false,
            sim_world,
        );
    }
    fn set_home(&mut self, unit: Option<UnitHandle>, airport: Option<UnitHandle>, sim_world: &mut crate::World) {
        crate::units::cu_world::set_home_base(
            &mut crate::units::cu_body::game::Game::for_owner(self.records.owner),
            unit,
            airport,
            sim_world,
        );
    }
    fn nearest_airport(&mut self, unit: Option<UnitHandle>, sim_world: &crate::World) -> Option<UnitHandle> {
        rec::with_unit_and_class_in(
            self.records.owner,
            unit,
            |world, aircraft, class| {
                let units = world.units();
                let control = Airfield::read(world, aircraft, class).control;
                let airport = control.zip(units.id_of_handle(unit));
                units.key_of(airport.and_then(|(id, plane)| atc::nearest_airport(world, id, plane))?)
            },
            sim_world,
        )
        .flatten()
    }
    fn secondary_target(
        &mut self,
        actor: (Option<UnitClassHandle>, Option<UnitHandle>),
        sim_world: &mut crate::World,
    ) -> Option<(Option<GoalId>, Option<Option<UnitHandle>>)> {
        let unit = actor.1;
        let (goal, search) = self.records.records(
            |world| {
                let order = FlightOrder::read(world, actor, None);
                let tile = order.secondary_tile()?;
                let search = tile.map(|tile| {
                    crate::units::uu_body::game::Search::Near(tile, 3.)
                        .prepare(crate::units::step::UnitStep::for_tick(world, unit))
                });
                Some((order.goal, search))
            },
            sim_world,
        )?;
        Some((goal, search.map(|prepared| prepared.and_then(|s| s.run(self.records.owner, unit, sim_world)))))
    }
    fn set_attack_target(&mut self, goal: Option<GoalId>, enemy: Option<UnitHandle>, sim_world: &mut crate::World) {
        set_attack_target_in(self.records.owner, goal, enemy, sim_world);
    }
    fn clear_goals(&mut self, unit: Option<UnitHandle>, sim_world: &mut crate::World) {
        crate::units::cu_life::clear_goals(
            &mut crate::units::cu_body::game::Game::for_owner(self.records.owner),
            unit,
            0,
            sim_world,
        );
    }
    fn new_location(&mut self, target: [f32; 3], flag: bool, sim_world: &mut crate::World) -> GoalId {
        new_location_in(self.records.owner, target, flag, sim_world)
    }
    fn set_goal(&mut self, unit: Option<UnitHandle>, goal: GoalId, sim_world: &mut crate::World) {
        set_goal_in(self.records.owner, unit, goal, sim_world);
    }
    fn goal_action(&mut self, goal: GoalId, sim_world: &mut crate::World) -> i32 {
        goal_action_in(self.records.owner, goal, sim_world)
    }
    fn action_changed(
        &mut self,
        class: Option<UnitClassHandle>,
        unit: Option<UnitHandle>,
        sim_world: &mut crate::World,
    ) {
        crate::units::uck_kinds::game::action_changed_in(self.records.owner, class, unit, sim_world);
    }
    fn assign_airport(
        &mut self,
        control: Option<AtcId>,
        unit: Option<UnitHandle>,
        choice: AirportChoice,
        sim_world: &mut crate::World,
    ) -> bool {
        use crate::units::{
            cu_records::{Link, LinkedUnit},
            cu_world,
        };
        let Some(control) = control else { return false };
        let mut scan = AirportScan::new(choice);
        while !scan.done {
            cu_world::replace_link(
                self.records.owner,
                unit,
                |world, aircraft| {
                    let next = scan.select(|index| atc::airport_slot(world, control, index, aircraft?))?;
                    Some(cu_world::LinkChange {
                        previous: LinkedUnit::HomeBase.get(world, aircraft),
                        next,
                        link: Link::HomeBase,
                    })
                },
                sim_world,
            );
        }
        scan.index != 0
    }
    fn kill(&mut self, unit: Option<UnitHandle>, sim_world: &mut crate::World) {
        crate::units::cu_body::kill(
            &mut crate::units::cu_body::game::Game::for_owner(self.records.owner),
            unit,
            true,
            false,
            false,
            sim_world,
        );
    }
    fn return_to_airport(
        &mut self,
        class: Option<UnitClassHandle>,
        unit: Option<UnitHandle>,
        sim_world: &mut crate::World,
    ) {
        ucn_noted::return_to_airport(
            self.records.owner,
            crate::units::unit_queries::UnitQueries { class, unit },
            sim_world,
        );
    }
    fn refuel(&mut self, unit: Option<UnitHandle>, class: Option<UnitClassHandle>, sim_world: &mut crate::World) {
        self.edit_unit(unit, UnitEdit::Refuel(class), sim_world);
    }
    fn takeoff_animation(&mut self, unit: Option<UnitHandle>, sim_world: &mut crate::World) {
        crate::units::cu_body::set_animation(
            &mut crate::units::cu_body::game::Game::for_owner(self.records.owner),
            unit,
            0xd,
            -1,
            false,
            sim_world,
        );
    }
    fn update_flight_height(
        &mut self,
        class: Option<UnitClassHandle>,
        unit: Option<UnitHandle>,
        sim_world: &mut crate::World,
    ) {
        use crate::units::{cls_carrier::RouteHeight, cls_move_host::RoutePlan};
        RoutePlan::Height(class, RouteHeight::Flight).apply(self.records.owner, unit, sim_world);
    }
    fn install_holding(
        &mut self,
        class: Option<UnitClassHandle>,
        unit: Option<UnitHandle>,
        [x, y, z]: [f32; 3],
        sim_world: &mut crate::World,
    ) {
        use crate::units::cls_move_host::RoutePlan;
        RoutePlan::SpaceshipHolding(class, ee_base::math::types::Ge3DPoint::new(x, y, z)).apply(
            self.records.owner,
            unit,
            sim_world,
        );
    }
    fn queue_landing(&mut self, field: Airfield, unit: Option<UnitHandle>, sim_world: &mut crate::World) -> i32 {
        let Some(id) = field.control else { return 0 };
        let units = sim_world.units();
        let listed = units.id_of_handle(field.home).zip(units.id_of_handle(unit));
        // A plane without a home is refused like one naming an unlisted airport.
        let Some((home, plane)) = listed else { return atc::REFUSED };
        atc::host_queue_request(self.records.owner, id, home, plane, 1, sim_world)
    }
    fn attack_ground(&mut self, unit: Option<UnitHandle>, target: [f32; 3], flag: bool, sim_world: &mut crate::World) {
        let goal = attack_ground_goal_in(self.records.owner, target, flag, sim_world);
        self.set_goal(unit, goal, sim_world);
    }
    fn attack_profile(
        &mut self,
        unit: Option<UnitHandle>,
        enemy: Option<UnitHandle>,
        sim_world: &crate::World,
    ) -> AttackProfile {
        self.map_records(
            |world| {
                let actor = rec::unit_in(world, unit);
                let stats = actor.and_then(|u| world.upgrade(crate::ids::StatsHandle::opt_u64(u.unit.mStats)));
                AttackProfile {
                    range: stats.map_or(0., |s| s.fields.mRange),
                    area: stats.map_or(0., |s| s.fields.mAreaEffect),
                    moving: rec::unit_and_class_in(world, enemy)
                        .is_some_and(|(u, c)| FlightTarget::read(world, u, c).moving()),
                    ammunition: actor.map_or(0, |u| u.complex.mAmmunition),
                }
            },
            sim_world,
        )
    }
    fn hit_distance_squared(
        &mut self,
        unit: Option<UnitHandle>,
        enemy: Option<UnitHandle>,
        sim_world: &mut crate::World,
    ) -> f32 {
        crate::combat::cg_query::hit_distance_squared_for(
            self.records.owner,
            unit,
            enemy,
            (-10000., -10000.),
            sim_world,
        )
    }
    fn install_return(
        &mut self,
        class: Option<UnitClassHandle>,
        unit: Option<UnitHandle>,
        sim_world: &mut crate::World,
    ) -> Option<([f32; 3], FlightOrder)> {
        use crate::units::{cls_move::RouteEdit, step::UnitStep};
        self.records.records(
            |world| {
                let (aircraft, model) = rec::unit_and_class_in(world, unit)?;
                let field = Airfield::read(world, aircraft, model);
                field.control?;
                let t = field.transform;
                UnitStep::for_tick(world, unit).drop_path();
                let ground =
                    rec::TileSource::Unit(UnitHandle::opt_u64(unit)).in_world(world).map_or(0., |tile| tile.height());
                let cruise = ClassProfile::in_world(world, class).unwrap_or_default().cruise;
                let points = return_points(t, ground, cruise);
                for [x, y, z] in points {
                    RouteEdit::Flight { from: None, to: Ge3DPoint::new(x, y, z), snap: true }
                        .install(&mut UnitStep::for_tick(world, unit));
                }
                UnitEdit::Orientation(t.orientation()).apply_in(world, unit);
                Some((points[1], FlightOrder::read(world, (class, unit), None)))
            },
            sim_world,
        )
    }
    fn spin_on_death(
        &mut self,
        class: Option<UnitClassHandle>,
        unit: Option<UnitHandle>,
        animal: bool,
        sim_world: &mut crate::World,
    ) {
        use crate::units::pm;
        self.records.records(
            |world| {
                let model = world.unit_classes().by_handle(class).and_then(|c| c.links.mPhysicsModel);
                let Some((u, c)) = rec::unit_and_class_in(world, unit) else { return };
                let max = world
                    .upgrade(crate::ids::StatsHandle::opt_u64(u.unit.mStats))
                    .map_or(0., |s| s.fields.mMaxAngularVelocity);
                let edit =
                    death_spin(u.complex.mAngularVelocity, model, animal, max, pm::MotionSample::read(world, u, c));
                edit.apply_in(world, unit);
            },
            sim_world,
        )
    }
    fn path_toward(
        &mut self,
        unit: Option<UnitHandle>,
        from: [f32; 3],
        to: [f32; 3],
        snap: bool,
        sim_world: &mut crate::World,
    ) {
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
            sim_world,
        );
    }
}

impl BombLaunch {
    pub(in crate::units) fn with_weapon_tag(self, model: host_fwd::UnitModel) -> Self {
        let mut launch = self;
        // Resolve graphic tags after releasing the arena borrow.
        let mounts = model.graphics.weapons(model.handle, model.animation);
        if !mounts.is_empty() {
            let pt = mounts.chain(model.weapon_tag, model.frame).map(|chain| chain.offset()).unwrap_or_default();
            launch.offset = [pt.x, pt.y, pt.z];
        }
        launch
    }
}
