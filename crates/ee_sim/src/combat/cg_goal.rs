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
        goals::{self, Actions, CombatGoal, Triggers},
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
    }

    impl Context<'_> {
        fn actor(&self) -> UnitQueries {
            UnitQueries { unit: self.unit, class: self.class }
        }

        fn target_in(&self, w: &crate::World) -> u64 {
            use crate::world::goal::GoalKind;
            match (self.kind == CombatGoal::Heal, crate::combat::goal_objects::goal_kind_in(w, self.goal)) {
                (true, Some(GoalKind::Heal(heal))) => heal.target,
                (false, Some(GoalKind::AttackUnit(attack))) => attack.target,
                _ => 0,
            }
        }

        fn target(&self) -> u64 {
            crate::combat::goal_objects::read_goal(self.owner, self.goal, |goal| {
                if self.kind == CombatGoal::Heal {
                    goal.heal().target
                } else {
                    goal.attack().target
                }
            })
        }

        fn aim_in(&self, w: &crate::World, moving: bool) -> Option<Aim> {
            let target = self.target_in(w);
            let target = if moving {
                UnitView::from_world_handle(w, target).map_or(0, |t| t.complex_unit_handle_in(w))
            } else {
                target
            };
            let class = UnitView::from_world_handle(w, self.unit)?.class_in(w)?.handle();
            Some(Aim::read(w, (class, self.unit), w.units().get_by_handle(self.unit)?, AimAt::Target(target)))
        }

        fn faces_target(&self, moving: bool, tolerance: bool) -> bool {
            self.actor()
                .inspect_target_for(self.owner, |source| self.aim_in(source.world, moving))
                .is_some_and(|aim| aim.faces(tolerance))
        }
    }

    impl Triggers for Context<'_> {
        fn line_of_sight(&mut self) -> f32 {
            self.actor()
                .inspect_target_for(self.owner, |source| {
                    let w = source.world;
                    let u = source.view()?;
                    Some(stats_in(w, &u)?.upgrade().fields.mLineOfSight + u.sight())
                })
                .unwrap_or_default()
        }
        fn in_range_to_hit(&mut self) -> bool {
            let unit = self.unit;
            let target = self.target();
            crate::combat::cg_context::with_stored_query_for(self.owner, unit, 0, |h| {
                crate::combat::leaves::in_range_to_hit(h, unit, target)
            })
        }
        fn in_reach(&mut self) -> bool {
            crate::units::u12a_small::is_in_reach(
                Default::default(),
                &mut Game::for_owner(self.owner),
                self.unit,
                self.target(),
            )
        }
        fn seen(&mut self) -> bool {
            self.actor().inspect_target_for(self.owner, |source| {
                let w = source.world;
                let player = source.view().and_then(|u| u.player_in(w)).map_or(0, |p| p.handle());
                crate::combat::leaves::seen_by_in(w, self.target_in(w), Some(player), self.kind == CombatGoal::Heal)
            })
        }
        fn faces_arch(&mut self) -> bool {
            self.faces_target(false, true)
        }
        fn faces(&mut self) -> bool {
            self.faces_target(false, false)
        }
        fn faces_moving(&mut self) -> bool {
            self.faces_target(true, true)
        }
        fn distance_squared(&mut self) -> f32 {
            use crate::units::unit_geom::{distance_squared_y_first, physical_xy, target_xy};
            self.actor().inspect_target_for(self.owner, |source| {
                let w = source.world;
                let target = self.target_in(w);
                let from = physical_xy(source.unit());
                distance_squared_y_first(from, target_xy(w, w.units().get_by_handle(target)))
            })
        }
        fn bordering(&mut self) -> bool {
            crate::units::cu_small::reach(&mut Game::for_owner(self.owner), self.unit, self.target(), true)
        }
        fn line_blocked(&mut self) -> bool {
            crate::units::uu_line::line_blocked_for(self.owner, self.unit, self.target())
        }
        fn gate_closed(&mut self) -> bool {
            crate::combat::goal_objects::read_goal(self.owner, self.goal, |goal| {
                crate::combat::reads::gate_closed(goal, self.unit)
            })
        }
        fn still_reachable(&mut self) -> bool {
            still_reachable_for(self.owner, self.unit, self.goal)
        }
        fn enemy_in_range(&mut self) -> bool {
            enemy_within_range_for(self.owner, self.unit)
        }
        fn base(&mut self) -> i32 {
            match self.kind {
                CombatGoal::Heal => i32::from(heal_location_condition(
                    self.event,
                    || {
                        self.actor().inspect_target_for(self.owner, |source| GeTransformation {
                            m: source.view().map_or([[0.; 4]; 4], |u| u.transform_in(source.world)),
                        })
                    },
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
            let p = crate::combat::goal_objects::ground_target_point_for(self.owner, self.goal);
            let (x, y) = ground_tile(p.x, p.y);
            crate::units::cu_world::can_reach_tile(&mut Game::for_owner(self.owner), self.unit, x, y)
        }
        fn faces_point(&mut self) -> bool {
            self.actor()
                .inspect_target_for(self.owner, |source| {
                    let w = source.world;
                    let class = source.view()?.class_in(w)?.handle();
                    let p = crate::combat::goal_objects::GroundGoal::read(w, self.goal).point();
                    Some(Aim::read(w, (class, self.unit), source.unit()?, AimAt::Point([p.x, p.y])))
                })
                .is_some_and(|aim| aim.faces(true))
        }
        fn heal_in_range(&mut self) -> bool {
            crate::combat::goal_heal::patient_in_range(self.owner, self.unit, self.goal)
        }
        fn repairable(&mut self) -> bool {
            crate::combat::goal_objects::read_goal(self.owner, self.goal, |goal| {
                let w = goal.world;
                let target = if self.kind == CombatGoal::Heal { goal.heal().target } else { goal.attack().target };
                let u = UnitView::from_world_handle(w, target)?;
                let hp = u.hit_points();
                Some(hp > 0 && hp < stats_in(w, &u)?.max_hit_points() && u.is_built())
            })
            .unwrap_or(false)
        }
        fn impact_unit(&mut self) -> bool {
            self.impact = crate::units::step::UnitStep::for_owner(self.owner, self.unit, |step| {
                let found = crate::combat::reads::impact_in(step.world, step.handle);
                if step.capture {
                    crate::combat::capture_units::game::capture_impact(step.world, step.key, found);
                }
                found
            });
            self.impact != 0
        }
        fn targetable(&mut self) -> bool {
            crate::units::rec::with_world_unit_in(self.owner, self.impact, |world, _, _| {
                crate::combat::reads::targetable_in(world, self.unit, self.impact)
            })
            .unwrap_or(false)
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
                (self.aim_in(step.world, false), animation)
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
        let recording = crate::combat::goal_objects::read_goal(owner, goal, |state| {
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
            w.shared.recording.active().then(|| w.shared.recording.clone())
        });
        let mut ctx = Context { owner, kind, unit, goal, class, event, impact: 0 };
        let out = goals::condition(kind, &mut record, &mut ctx);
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
        goals::step(kind, &mut record, &mut Context { owner, kind, unit, goal, class: 0, event: 0, impact: 0 });
        if let Some(recording) = recording {
            recording.commit(TAG_CBGS, &crate::combat::captured::bytes_of(&record));
        }
    }
}

#[cfg(test)]
#[path = "cg_goal_tests.rs"]
mod tests;
