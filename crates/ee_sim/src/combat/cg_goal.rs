//! Live combat goal triggers and actions. Target resolution is lazy because a
//! reach test, animation, or impact can run another goal before returning.
use ee_base::math::types::GeTransformation;

pub(crate) const TAG_CBGS: u32 = u32::from_le_bytes(*b"CBGS");

fn heal_location_condition(
    event: u32,
    location: impl FnOnce() -> GeTransformation,
    set: impl FnOnce(&GeTransformation),
) -> bool {
    match event {
        9014 => true, // facing not required
        9015 => crate::units::location::face_yaw_with(0., location(), set),
        _ => false,
    }
}

fn ground_tile(x: f32, y: f32) -> (i64, i64) {
    use ee_base::math::um::floor;
    (i64::from(floor(x) as i32), i64::from(floor(y) as i32))
}

#[cfg(not(test))]
pub(crate) mod game {
    use super::*;
    use crate::combat::{
        cg_query::*,
        cg_view,
        goal_objects::GoalRecord,
        goals::{self, Actions, CombatGoal, FacingCheck, LocalConditions, Triggers},
        reads::WeaponReach,
        store,
        world_views::stats_in,
    };
    use crate::ids::{GoalId, UnitHandle};
    use crate::units::{cu_body::game::Game, step::UnitStep};
    use crate::world::game_hooks::GameWorld;
    use crate::world::view::UnitView;

    #[derive(Clone, Copy)]
    pub(crate) struct GoalConditionCall {
        pub kind: CombatGoal,
        pub unit: Option<UnitHandle>,
        pub event: u32,
        pub goal: Option<GoalId>,
        pub class: Option<crate::ids::UnitClassHandle>,
    }

    #[derive(Clone, Copy)]
    pub(crate) struct GoalStepCall {
        pub kind: CombatGoal,
        pub unit: Option<UnitHandle>,
        pub goal: Option<GoalId>,
    }

    struct Context<'a> {
        owner: &'a dyn GameWorld,
        kind: CombatGoal,
        unit: Option<UnitHandle>,
        class: Option<crate::ids::UnitClassHandle>,
        event: u32,
        target: Option<UnitHandle>,
        ground: Option<[f32; 2]>,
        location: Option<GeTransformation>,
    }

    enum PendingReach {
        Path(ReachCheck),
        Weapon(WeaponReach),
    }

    struct Borrowed<'w> {
        goal: Option<GoalId>,
        state: GoalRecord<'w>,
        class: Option<crate::ids::UnitClassHandle>,
        unit: Option<UnitHandle>,
        target: Option<UnitHandle>,
        kind: CombatGoal,
    }

    impl LocalConditions for Borrowed<'_> {
        type Surface = crate::units::ucs_impact::PreparedImpact;
        fn surface(&mut self, water: bool) -> Self::Surface {
            Self::Surface::read(self.state.world, self.class, UnitHandle::opt_u64(self.unit), water)
        }
        type Aim = Option<Aim>;
        type Reach = PendingReach;
        fn reach(&mut self, test: goals::ReachTest) -> PendingReach {
            let w = self.state.world;
            match test {
                goals::ReachTest::Path => PendingReach::Path(ReachCheck::read(self.state, self.unit, self.goal)),
                goals::ReachTest::Range => PendingReach::Weapon(WeaponReach::conversion(w, self.unit, self.target)),
                goals::ReachTest::Weapon => PendingReach::Weapon(WeaponReach::read(w, self.unit, self.target)),
            }
        }
        fn aim(&mut self, check: FacingCheck) -> Option<Aim> {
            let w = self.state.world;
            let at = match check {
                FacingCheck::Point => {
                    let point = self.state.ground().point();
                    AimAt::Point([point.x, point.y])
                }
                FacingCheck::Moving => {
                    AimAt::Target(UnitView::from_world_handle(w, self.target).and_then(|u| u.complex_key_in(w)))
                }
                _ => AimAt::Target(self.target),
            };
            let class = UnitView::from_world_handle(w, self.unit)?.class_in(w)?.handle();
            Some(Aim::read(w, (Some(class), self.unit), w.units().get_by_handle(self.unit)?, at))
        }
        fn line_of_sight(&mut self) -> f32 {
            let w = self.state.world;
            UnitView::from_world_handle(w, self.unit).map_or(0., |u| crate::combat::query_views::sight_range(w, &u))
        }
        fn seen(&mut self) -> bool {
            let w = self.state.world;
            let player = UnitView::from_world_handle(w, self.unit).and_then(|u| u.player_in(w)).map(|p| p.key());
            crate::combat::leaves::seen_by_in(w, self.target, Some(player), self.kind == CombatGoal::Heal)
        }
        fn distance_squared(&mut self) -> f32 {
            use crate::units::unit_geom::{distance_squared_y_first, physical_xy, target_xy};
            let w = self.state.world;
            let from = physical_xy(w.units().get_by_handle(self.unit));
            distance_squared_y_first(from, target_xy(w, w.units().get_by_handle(self.target)))
        }
        fn gate_closed(&mut self) -> bool {
            crate::combat::reads::gate_closed(self.state, self.unit)
        }
        fn heal_in_range(&mut self) -> bool {
            crate::combat::reads::heal_in_range(self.state.world, self.unit, self.target)
        }
        fn bordering(&mut self) -> bool {
            crate::combat::world::on_tile_bordering(self.state.world, self.unit, self.target)
        }
        fn enemy_in_range(&mut self) -> bool {
            let world = self.state.world;
            crate::combat::reads::search_enemies(world, world.units().get_by_handle(self.unit).expect("a live unit"))
        }
        fn repairable(&mut self) -> bool {
            let w = self.state.world;
            let Some(u) = UnitView::from_world_handle(w, self.target) else { return false };
            let hp = u.hit_points();
            hp > 0 && stats_in(w, &u).is_some_and(|s| hp < s.max_hit_points()) && u.is_built()
        }
    }

    impl Triggers for Context<'_> {
        type Aim = Option<Aim>;
        fn faces(&mut self, check: FacingCheck, aim: Option<Aim>) -> bool {
            aim.is_some_and(|a| a.faces(!matches!(check, FacingCheck::Target)))
        }
        type Reach = PendingReach;
        fn resolve_reach(&mut self, pending: PendingReach, sim_world: &mut crate::World) -> bool {
            match pending {
                PendingReach::Path(check) => check.resolve(self.owner, sim_world),
                PendingReach::Weapon(weapon) => {
                    crate::combat::cg_context::with_stored_query_for(self.owner, self.unit, None, |h| {
                        weapon.resolve(h, self.unit, self.target, Default::default(), sim_world)
                    })
                }
            }
        }
        fn line_blocked(&mut self, sim_world: &crate::World) -> bool {
            crate::units::uu_line::line_blocked_for(
                self.owner,
                UnitHandle::opt_u64(self.unit),
                UnitHandle::opt_u64(self.target),
                sim_world,
            )
        }
        fn base(&mut self, sim_world: &mut crate::World) -> i32 {
            match self.kind {
                CombatGoal::Heal => i32::from(heal_location_condition(
                    self.event,
                    || self.location.expect("facing completion has a sampled transform"),
                    |m| cg_view::cg_set_transformation(self.owner, self.unit, m, sim_world),
                )),
                CombatGoal::Torpedo => condition_for_owner(
                    self.owner,
                    GoalConditionCall {
                        kind: CombatGoal::Missile,
                        unit: self.unit,
                        event: self.event,
                        goal: None,
                        class: self.class,
                    },
                    sim_world,
                ),
                CombatGoal::Missile | CombatGoal::Projectile => crate::units::cls_host::ee_units_cls_base_condition(
                    self.owner,
                    self.class,
                    UnitHandle::opt_u64(self.unit),
                    self.event,
                    sim_world,
                ),
                CombatGoal::AttackGround | CombatGoal::AttackUnit => {
                    unreachable!("attack goals have no class condition")
                }
            }
        }
        fn can_reach_tile(&mut self, sim_world: &mut crate::World) -> bool {
            let [x, y] = self.ground.expect("attack ground has a point");
            let (x, y) = ground_tile(x, y);
            crate::units::cu_world::can_reach_tile(
                &mut Game::for_owner(self.owner),
                UnitHandle::opt_u64(self.unit),
                x,
                y,
                sim_world,
            )
        }
        type Surface = crate::units::ucs_impact::PreparedImpact;
        fn finish_impact(&mut self, surface: Self::Surface, sim_world: &mut crate::World) -> bool {
            surface.finish(self.owner, sim_world)
        }
    }

    struct ActionContext<'a> {
        owner: &'a dyn GameWorld,
        unit: Option<UnitHandle>,
        goal: Option<GoalId>,
        turn: Option<i32>,
        frames: (i32, i32),
        path: Option<goals::PathEnd>,
    }

    impl Actions for ActionContext<'_> {
        fn turn_animation(&mut self) -> Option<i32> {
            self.turn
        }
        fn set_animation(&mut self, index: i32, sim_world: &mut crate::World) {
            crate::units::cu_body::set_animation(
                &mut Game::for_owner(self.owner),
                UnitHandle::opt_u64(self.unit),
                i64::from(index),
                -1,
                false,
                sim_world,
            );
        }
        fn drop_path(&mut self, end: goals::PathEnd) {
            self.path = Some(end);
        }
        fn retarget_gate(&mut self, sim_world: &mut crate::World) {
            crate::units::goal_obj::invoke_in(
                self.owner,
                self.goal,
                crate::units::rust_goal::GoalAction::RetargetGate,
                (0, 0),
                sim_world,
            );
        }
        fn shot_frames(&mut self, _: goals::ShotSource) -> (i32, i32) {
            self.frames
        }
        fn fire_or_reload(&mut self, sound: i32, reload: i32, sim_world: &mut crate::World) -> i32 {
            crate::combat::world::ShotTrigger::Animation { sound, reload }.run(self.owner, self.unit, sim_world)
        }
    }

    impl GoalConditionCall {
        fn sample(self, state: GoalRecord<'_>, record: &mut goals::EeCombatConditionIn) -> Option<UnitHandle> {
            let Self { kind, unit, event, .. } = self;
            let w = state.world;
            let target = state.target(kind, unit);
            let complex = UnitView::from_world_handle(w, target).and_then(|u| u.complex_key_in(w));
            store::fill_condition(w, record, kind as i32, unit, event, target, complex);
            record.human = i32::from(
                w.units()
                    .get_by_handle(unit)
                    .and_then(|u| u.rts.mPlayer)
                    .and_then(|id| crate::world::PlayerView::from_slot_in(w, id))
                    .is_some_and(|p| p.player().is_human()),
            );
            if kind == CombatGoal::AttackUnit {
                let attack = state.attack();
                record.goal_tile = attack.tile;
                record.convert = i32::from(attack.convert != 0);
            }
            target
        }
    }

    struct Impact {
        out: goals::EeCombatConditionOut,
        order: Option<crate::units::goals::PendingCombatOrder>,
        recording: Option<std::sync::Arc<crate::app::capture::Recording>>,
    }

    impl GoalConditionCall {
        fn impact(
            self,
            w: &mut crate::World,
            test: goals::ImpactTest,
            record: &mut goals::EeCombatConditionIn,
        ) -> Impact {
            let unit = self.unit;

            self.sample(GoalRecord::in_world(w, self.goal), record);
            let recording = w.shared.recording.active().then(|| w.shared.recording.clone());
            let found = crate::combat::reads::impact_in(w, unit);
            if recording.is_some() {
                crate::combat::capture_units::game::capture_impact(w, w.units().id_of_handle(unit), found);
            }
            let out = test.resolve(record, found.is_some(), || {
                w.units().get_by_handle(found).is_some() && crate::combat::reads::targetable_in(w, unit, found)
            });
            let order = (out.action == goals::EE_COMBAT_CONDITION_ATTACK_IMPACT_UNIT).then(|| {
                crate::units::goals::CombatOrder::Attack { target: UnitHandle::opt_u64(found), flag: false }
                    .begin(w, UnitHandle::opt_u64(unit))
            });
            Impact { out, order, recording }
        }
    }

    pub(crate) fn condition_for_owner(
        owner: &dyn GameWorld,
        call: GoalConditionCall,
        sim_world: &mut crate::World,
    ) -> i32 {
        let GoalConditionCall { kind, unit, event, goal, class } = call;
        let mut record = goals::EeCombatConditionIn::default();
        let (recording, out) = if let Some(test) = goals::ImpactTest::select(kind, event) {
            // Capture the pre-impact order before the collision walk. Only
            // destruction or binding callbacks can interrupt replacement.
            let Impact { out, order, recording } =
                owner.update_in(sim_world, |world| call.impact(world, test, &mut record));
            if let Some(order) = order {
                order.finish(owner, sim_world);
            }
            (recording, out)
        } else {
            let (recording, ctx_input, pending) = crate::combat::goal_objects::read_goal(
                owner,
                goal,
                |state| {
                    let w = state.world;
                    let target = call.sample(state, &mut record);
                    let recording = w.shared.recording.active().then(|| w.shared.recording.clone());
                    let ground = (kind == CombatGoal::AttackGround).then(|| {
                        let p = state.ground().point();
                        [p.x, p.y]
                    });
                    let location = (kind == CombatGoal::Heal && event == 9015).then(|| GeTransformation {
                        m: UnitView::from_world_handle(w, unit).map_or([[0.; 4]; 4], |u| u.transform_in(w)),
                    });
                    let pending =
                        goals::prepare(kind, &mut record, &mut Borrowed { goal, state, unit, target, kind, class });
                    (recording, (target, ground, location), pending)
                },
                sim_world,
            );
            let (target, ground, location) = ctx_input;
            let mut ctx = Context { owner, kind, unit, class, event, target, ground, location };
            (recording, goals::condition(kind, &mut record, &mut ctx, pending, sim_world))
        };
        if let Some(recording) = recording {
            crate::combat::capture_fold::capture_condition(&recording, &record, &out);
        }
        out.result
    }

    struct ActionSample {
        recording: Option<std::sync::Arc<crate::app::capture::Recording>>,
        action: goals::StepAction,
        turn: Option<(Option<Aim>, i32)>,
        frames: Option<(i32, crate::units::host_fwd::UnitModel)>,
        released: bool,
    }

    impl GoalStepCall {
        fn advance(
            self,
            world: &mut crate::World,
            record: &mut goals::EeCombatStepIn,
            path: Option<goals::PathEnd>,
        ) -> Option<ActionSample> {
            let Self { kind, unit, goal } = self;
            let mut step = UnitStep::for_tick(world, unit);
            if let Some(end) = path {
                end.apply(step, goal);
                return None;
            }
            use goals::StepAction;
            let target = GoalRecord::in_world(step.world, goal).target(kind, unit);
            store::fill_step(step.world, record, kind as i32, unit, target);
            let recording = step.capture.then(|| step.world.shared.recording.clone());
            let action = StepAction::select(kind, record);
            if matches!(action, StepAction::FaceGround) {
                goals::PathEnd::FaceGround.apply(step, goal);
                return Some(ActionSample { recording, action, turn: None, frames: None, released: true });
            }
            let animation = action.stop(&mut step);
            let w = step.world;
            let turn = matches!(action, StepAction::Face).then(|| {
                let state = GoalRecord::in_world(w, goal);
                let aim = Borrowed { goal, state, unit, target, kind, class: None }.aim(FacingCheck::Target);
                (aim, animation)
            });
            let frames = if let StepAction::Fire(source) = action {
                let u = step.key.and_then(|id| w.units().get(id));
                let set = match source {
                    goals::ShotSource::Unit => crate::units::uc_anim::UnitGraphic::attack_set(w, u) as i32,
                    goals::ShotSource::Ground { over_walls: true } if u.is_some_and(|u| u.complex.mIsFiringHigh) => {
                        goals::HIGH_FIRING_ANIMATION
                    }
                    goals::ShotSource::Ground { .. } => 0,
                };
                Some((set, crate::units::host_fwd::UnitModel::linked(w, u)))
            } else {
                None
            };
            // With no aim or animation there is no callback before the
            // turn releases its path. Pending outputs still run first.
            let released = matches!(turn, Some((None, goals::TURNING_ANIMATION))) && !w.has_outputs();
            if released {
                goals::PathEnd::Turn.apply(UnitStep::for_tick(w, unit), goal);
            }
            Some(ActionSample { recording, action, turn, frames, released })
        }
    }

    pub(crate) fn step_for_owner(owner: &dyn GameWorld, call: GoalStepCall, sim_world: &mut crate::World) {
        let GoalStepCall { unit, goal, .. } = call;
        let mut record = goals::EeCombatStepIn::default();
        let mut path = None;
        let mut capture = None;
        while let Some(ActionSample { recording, action, turn, frames, released }) =
            owner.update_in(sim_world, |world| call.advance(world, &mut record, path.take()))
        {
            capture = recording;
            // Turret geometry, sound frames and capture observers run after
            // releasing the unit. Animations may replace it before path release.
            let turn = turn.and_then(|(aim, animation)| (!aim.is_some_and(|a| a.faces(false))).then_some(animation));
            let frames = frames.map_or((0, 0), |(set, model)| {
                let sound = model.graphics.fields(model.handle).map_or(0, |g| g.mSound1Frames[set as usize] as i32);
                (set, sound)
            });
            let mut context = ActionContext { owner, unit, goal, turn, frames, path: None };
            goals::step(action, &mut record, &mut context, sim_world);
            if released || context.path.is_none() {
                break;
            }
            path = context.path;
        }
        if let Some(recording) = capture {
            recording.commit(TAG_CBGS, &crate::combat::captured::bytes_of(&record));
        }
    }
}

#[cfg(test)]
#[path = "cg_goal_tests.rs"]
mod tests;
