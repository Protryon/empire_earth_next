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
    use crate::units::{cu_body::game::Game, step::UnitStep, ucn_noted, unit_queries::UnitQueries};
    use crate::world::game_hooks::GameWorld;
    use crate::world::view::UnitView;

    #[derive(Clone, Copy)]
    pub(crate) struct GoalConditionCall {
        pub kind: CombatGoal,
        pub unit: u64,
        pub event: u32,
        pub goal: u64,
        pub class: u64,
    }

    #[derive(Clone, Copy)]
    pub(crate) struct GoalStepCall {
        pub kind: CombatGoal,
        pub unit: u64,
        pub goal: u64,
    }

    struct Context<'a> {
        owner: &'a dyn GameWorld,
        kind: CombatGoal,
        unit: u64,
        goal: u64,
        class: u64,
        event: u32,
        impact: u64,
        targetable: bool,
        target: u64,
        ground: Option<[f32; 2]>,
        location: Option<GeTransformation>,
    }

    impl Context<'_> {
        fn actor(&self) -> UnitQueries {
            UnitQueries { unit: self.unit, class: self.class }
        }
    }

    enum PendingReach {
        Path(ReachCheck),
        Weapon(WeaponReach),
    }

    struct Borrowed<'w> {
        goal: u64,
        state: GoalRecord<'w>,
        unit: u64,
        target: u64,
        kind: CombatGoal,
    }

    impl LocalConditions for Borrowed<'_> {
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
                FacingCheck::Moving => AimAt::Target(
                    UnitView::from_world_handle(w, self.target).map_or(0, |u| u.complex_unit_handle_in(w)),
                ),
                _ => AimAt::Target(self.target),
            };
            let class = UnitView::from_world_handle(w, self.unit)?.class_in(w)?.handle();
            Some(Aim::read(w, (class, self.unit), w.units().get_by_handle(self.unit)?, at))
        }
        fn line_of_sight(&mut self) -> f32 {
            let w = self.state.world;
            UnitView::from_world_handle(w, self.unit).map_or(0., |u| crate::combat::query_views::sight_range(w, &u))
        }
        fn seen(&mut self) -> bool {
            let w = self.state.world;
            let player =
                UnitView::from_world_handle(w, self.unit).and_then(|u| u.player_in(w)).map_or(0, |p| p.handle());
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
        fn resolve_reach(&mut self, pending: PendingReach) -> bool {
            match pending {
                PendingReach::Path(check) => check.resolve(self.owner),
                PendingReach::Weapon(weapon) => {
                    crate::combat::cg_context::with_stored_query_for(self.owner, self.unit, 0, |h| {
                        weapon.resolve(h, self.unit, self.target, Default::default())
                    })
                }
            }
        }
        fn line_blocked(&mut self) -> bool {
            crate::units::uu_line::line_blocked_for(self.owner, self.unit, self.target)
        }
        fn base(&mut self) -> i32 {
            match self.kind {
                CombatGoal::Heal => i32::from(heal_location_condition(
                    self.event,
                    || self.location.expect("facing completion has a sampled transform"),
                    |m| cg_view::cg_set_transformation(self.owner, self.unit, m),
                )),
                CombatGoal::Torpedo => condition_for_owner(
                    self.owner,
                    GoalConditionCall {
                        kind: CombatGoal::Missile,
                        unit: self.unit,
                        event: self.event,
                        goal: 0,
                        class: self.class,
                    },
                ),
                CombatGoal::Missile | CombatGoal::Projectile => {
                    crate::units::cls_host::ee_units_cls_base_condition(self.owner, self.class, self.unit, self.event)
                }
                CombatGoal::AttackGround | CombatGoal::AttackUnit => {
                    unreachable!("attack goals have no class condition")
                }
            }
        }
        fn can_reach_tile(&mut self) -> bool {
            let [x, y] = self.ground.expect("attack ground has a point");
            let (x, y) = ground_tile(x, y);
            crate::units::cu_world::can_reach_tile(&mut Game::for_owner(self.owner), self.unit, x, y)
        }
        fn impact_unit(&mut self) -> bool {
            (self.impact, self.targetable) = UnitStep::for_owner(self.owner, self.unit, |step| {
                let found = crate::combat::reads::impact_in(step.world, step.handle);
                if step.capture {
                    crate::combat::capture_units::game::capture_impact(step.world, step.key, found);
                }
                let allowed = found != 0
                    && self.kind == CombatGoal::Projectile
                    && step.world.units().get_by_handle(found).is_some()
                    && crate::combat::reads::targetable_in(step.world, step.handle, found);
                (found, allowed)
            });
            self.impact != 0
        }
        fn targetable(&mut self) -> bool {
            self.targetable
        }
        fn ground_impact(&mut self) -> bool {
            crate::units::uck_dispatch::game::check_impact(self.owner, self.class, self.unit, false)
        }
        fn water_impact(&mut self) -> bool {
            crate::units::uck_dispatch::game::check_impact(self.owner, self.class, self.unit, true)
        }
    }
    impl Actions for Context<'_> {
        fn physics_action(&mut self, action: i32) {
            UnitStep::for_owner(self.owner, self.unit, |step| {
                if let Some(u) = step.combat_unit() {
                    u.complex.mCurrentPhysicsAction = action as u32;
                }
            });
        }
        fn stop_for_turn(&mut self) -> Option<i32> {
            let (aim, animation) = UnitStep::for_owner(self.owner, self.unit, |step| {
                let animation = step.key.and_then(|id| step.world.units_mut().get_mut(id)).map_or(0, |u| {
                    u.complex.mCurrentPhysicsAction = 1;
                    u.complex.mAnimation as i32
                });
                let state = GoalRecord::in_world(step.world, self.goal);
                let target = state.target(self.kind, self.unit);
                let aim = Borrowed { goal: self.goal, state, unit: self.unit, target, kind: self.kind }
                    .aim(FacingCheck::Target);
                (aim, animation)
            });
            (!aim.is_some_and(|a| a.faces(false))).then_some(animation)
        }
        fn set_animation(&mut self, index: i32) {
            crate::units::cu_body::set_animation(
                &mut Game::for_owner(self.owner),
                self.unit,
                i64::from(index),
                -1,
                false,
            );
        }
        fn drop_path(&mut self) {
            crate::units::waypoints::drop_path(self.owner, self.unit);
        }
        fn retarget_gate(&mut self) {
            crate::units::goal_obj::invoke_in(
                self.owner,
                self.goal,
                crate::units::rust_goal::GoalAction::RetargetGate,
                (0, 0),
            );
        }
        fn stop_for_shot(&mut self, source: goals::ShotSource) -> (i32, i32) {
            let (set, model) = UnitStep::for_owner(self.owner, self.unit, |step| {
                let w = step.world;
                if let Some(u) = step.key.and_then(|id| w.units_mut().get_mut(id)) {
                    u.complex.mCurrentPhysicsAction = 1;
                }
                let u = w.units().get_by_handle(step.handle);
                let set = match source {
                    goals::ShotSource::Unit => crate::units::uc_anim::UnitGraphic::attack_set(w, u) as i32,
                    goals::ShotSource::Ground { over_walls: true } if u.is_some_and(|u| u.complex.mIsFiringHigh) => {
                        goals::HIGH_FIRING_ANIMATION
                    }
                    goals::ShotSource::Ground { .. } => 0,
                };
                (set, crate::units::host_fwd::UnitModel::linked(w, u))
            });
            let sound = model.assets.graphics.fields(model.handle).map_or(0, |g| g.mSound1Frames[set as usize] as i32);
            (set, sound)
        }
        fn fire_on_frame(&mut self, sound: i32) -> i32 {
            // Animation callbacks may replace the class or reset the frame.
            let (frame, class) = self.actor().inspect_target_for(self.owner, |source| {
                let view = source.view();
                let frame = view.as_ref().map_or(0, |u| u.model_frame_in(source.world) as i32);
                let class =
                    if frame == sound { view.and_then(|u| u.class_in(source.world)).map(|c| c.handle()) } else { None };
                (frame, class)
            });
            if let Some(class) = class {
                ucn_noted::ee_units_ucn_fire_shot(self.owner, class, self.unit);
            }
            frame
        }
        fn reload_timer(&mut self, time: i32) {
            crate::units::cu_world::refresh_reload_timer(
                self.owner,
                self.unit,
                crate::combat::world::ReloadSource::Goal(time),
            );
        }
        fn search_timer(&mut self, time: i32) {
            UnitStep::for_owner(self.owner, self.unit, |step| {
                let Some(u) = step.combat_unit() else { return };
                if u.complex.mTargetSearchTimer != time {
                    u.complex.mTargetSearchTimer = time;
                }
            });
        }
        fn path_attempts(&mut self, count: i32) {
            crate::units::goal_calls::set_path_attempts_for(self.owner, self.goal, count);
        }
    }

    pub(crate) fn condition_for_owner(owner: &dyn GameWorld, call: GoalConditionCall) -> i32 {
        let GoalConditionCall { kind, unit, event, goal, class } = call;
        let mut record = goals::EeCombatConditionIn::default();
        let (recording, ctx_input, pending) = crate::combat::goal_objects::read_goal(owner, goal, |state| {
            let w = state.world;
            let target = state.target(kind, unit);
            let complex = if target == 0 {
                0
            } else {
                UnitView::from_world_handle(w, target).map_or(0, |u| u.complex_unit_handle_in(w))
            };
            store::fill_condition(w, &mut record, kind as i32, unit, event, target, complex);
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
            let recording = w.shared.recording.active().then(|| w.shared.recording.clone());
            let ground = (kind == CombatGoal::AttackGround).then(|| {
                let p = state.ground().point();
                [p.x, p.y]
            });
            let location = (kind == CombatGoal::Heal && event == 9015).then(|| GeTransformation {
                m: UnitView::from_world_handle(w, unit).map_or([[0.; 4]; 4], |u| u.transform_in(w)),
            });
            let pending = goals::prepare(kind, &mut record, &mut Borrowed { goal, state, unit, target, kind });
            (recording, (target, ground, location), pending)
        });
        let (target, ground, location) = ctx_input;
        let mut ctx =
            Context { owner, kind, unit, goal, class, event, impact: 0, targetable: false, target, ground, location };
        let out = goals::condition(kind, &mut record, &mut ctx, pending);
        if out.action == goals::EE_COMBAT_CONDITION_ATTACK_IMPACT_UNIT {
            let new = crate::units::goal_calls::attack_in(owner, false, unit, ctx.impact, false);
            crate::units::goals::unit_set_goal_in(
                owner,
                unit,
                crate::units::goals::QueueEntry { index: 0, goal: new },
                false,
            );
        }
        if let Some(recording) = recording {
            crate::combat::capture_fold::capture_condition(&recording, &record, &out);
        }
        out.result
    }

    pub(crate) fn step_for_owner(owner: &dyn GameWorld, call: GoalStepCall) {
        let GoalStepCall { kind, unit, goal } = call;
        let mut record = goals::EeCombatStepIn::default();
        let recording = crate::combat::goal_objects::read_goal(owner, goal, |state| {
            let w = state.world;
            let target = state.target(kind, unit);
            store::fill_step(w, &mut record, kind as i32, unit, target);
            w.shared.recording.active().then(|| w.shared.recording.clone())
        });
        goals::step(
            kind,
            &mut record,
            &mut Context {
                owner,
                kind,
                unit,
                goal,
                class: 0,
                event: 0,
                impact: 0,
                targetable: false,
                target: 0,
                ground: None,
                location: None,
            },
        );
        if let Some(recording) = recording {
            recording.commit(TAG_CBGS, &crate::combat::captured::bytes_of(&record));
        }
    }
}

#[cfg(test)]
#[path = "cg_goal_tests.rs"]
mod tests;
