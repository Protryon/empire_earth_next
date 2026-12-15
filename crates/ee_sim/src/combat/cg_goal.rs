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
        world_views::{read_world, stats_in, write_unit},
    };
    use crate::units::{cu_body::game::Game, ucn_noted};
    use crate::world::view::UnitView;

    struct Context {
        kind: CombatGoal,
        unit: u64,
        goal: u64,
        class: u64,
        event: u32,
        impact: u64,
    }

    fn class_of(unit: u64) -> Option<u64> {
        read_world(|w| UnitView::from_world_handle(w, unit)?.class_in(w).map(|k| k.handle()))
    }
    fn complex_of(target: u64) -> u64 {
        read_world(|w| UnitView::from_world_handle(w, target).map_or(0, |t| t.complex_unit_handle_in(w)))
    }

    impl Context {
        fn target(&self) -> u64 {
            if self.kind == CombatGoal::Heal {
                crate::combat::goal_heal::ee_combat_heal_target(self.goal)
            } else {
                crate::combat::goal_attack::ee_combat_attack_of(self.goal).target
            }
        }
        fn faces_target(&self, target: u64, tolerance: bool) -> bool {
            class_of(self.unit)
                .is_some_and(|class| ucn_noted::ee_units_ucn_faces_target(class, self.unit, target, tolerance))
        }
    }

    impl Triggers for Context {
        fn line_of_sight(&mut self) -> f32 {
            read_world(|w| {
                let u = UnitView::from_world_handle(w, self.unit)?;
                Some(stats_in(w, &u)?.upgrade().fields.mLineOfSight + u.sight())
            })
            .unwrap_or_default()
        }
        fn in_range_to_hit(&mut self) -> bool {
            let unit = self.unit;
            let target = self.target();
            crate::combat::cg_context::with_stored_query(unit, 0, |h| {
                crate::combat::leaves::in_range_to_hit(h, unit, target)
            })
        }
        fn in_reach(&mut self) -> bool {
            crate::units::u12a_small::is_in_reach(Default::default(), &mut Game::default(), self.unit, self.target())
        }
        fn seen(&mut self) -> bool {
            ee_units_cgq_is_seen_by(
                self.target(),
                crate::units::rec::unit_player_handle(self.unit),
                self.kind == CombatGoal::Heal,
            )
        }
        fn faces_arch(&mut self) -> bool {
            self.faces_target(self.target(), true)
        }
        fn faces(&mut self) -> bool {
            self.faces_target(self.target(), false)
        }
        fn faces_moving(&mut self) -> bool {
            self.faces_target(complex_of(self.target()), true)
        }
        fn distance_squared(&mut self) -> f32 {
            use crate::units::unit_geom::{distance_squared_y_first, physical_xy, target_xy};
            use crate::world::goal::GoalKind;
            read_world(|w| {
                let target =
                    match (self.kind == CombatGoal::Heal, crate::combat::goal_objects::goal_kind_in(w, self.goal)) {
                        (true, Some(GoalKind::Heal(heal))) => heal.target,
                        (false, Some(GoalKind::AttackUnit(attack))) => attack.target,
                        _ => 0,
                    };
                let from = physical_xy(w.units().get_by_handle(self.unit));
                distance_squared_y_first(from, target_xy(w, w.units().get_by_handle(target)))
            })
        }
        fn bordering(&mut self) -> bool {
            crate::units::cu_small::reach(&mut Game::default(), self.unit, self.target(), true)
        }
        fn line_blocked(&mut self) -> bool {
            crate::units::uu_line::line_blocked_in_game(self.unit, self.target())
        }
        fn gate_closed(&mut self) -> bool {
            cgq_gate_closed(self.unit, self.goal)
        }
        fn still_reachable(&mut self) -> bool {
            cgq_still_reachable(self.unit, self.goal)
        }
        fn enemy_in_range(&mut self) -> bool {
            cgq_is_enemy_within_range(self.unit)
        }
        fn base(&mut self) -> i32 {
            match self.kind {
                CombatGoal::Heal => i32::from(heal_location_condition(
                    self.event,
                    || GeTransformation { m: cg_view::cg_location(self.unit) },
                    |m| cg_view::cg_set_transformation(self.unit, m),
                )),
                CombatGoal::Torpedo => {
                    condition(CombatGoal::Missile, self.unit, self.event, cgq_shot_target(self.unit), 0, self.class)
                }
                _ => crate::units::cls_host::ee_units_cls_base_condition(self.class, self.unit, self.event),
            }
        }
        fn can_reach_tile(&mut self) -> bool {
            let p = crate::combat::goal_objects::ee_combat_ground_target_point(self.goal);
            let (x, y) = ground_tile(p.x, p.y);
            crate::units::cu_world::can_reach_tile(&mut Game::default(), self.unit, x, y)
        }
        fn faces_point(&mut self) -> bool {
            class_of(self.unit).is_some_and(|class| {
                let p = crate::combat::goal_objects::ee_combat_ground_target_point(self.goal);
                ucn_noted::ee_units_ucn_faces_point(class, self.unit, p.x, p.y, true)
            })
        }
        fn heal_in_range(&mut self) -> bool {
            cgq_heal_in_range(self.unit, self.target())
        }
        fn repairable(&mut self) -> bool {
            let target = self.target();
            read_world(|w| {
                let u = UnitView::from_world_handle(w, target)?;
                let hp = u.hit_points();
                Some(hp > 0 && hp < stats_in(w, &u)?.max_hit_points() && u.is_built())
            })
            .unwrap_or(false)
        }
        fn impact_unit(&mut self) -> bool {
            self.impact = ucn_noted::ee_units_ucn_impact_unit(self.unit);
            self.impact != 0
        }
        fn targetable(&mut self) -> bool {
            crate::units::uu_ffi::ee_units_uu_targetable(self.unit, class_of(self.impact).unwrap_or_default(), 0) != 0
        }
        fn ground_impact(&mut self) -> bool {
            crate::units::uck_dispatch::game::check_impact(self.class, self.unit, false)
        }
        fn water_impact(&mut self) -> bool {
            crate::units::uck_dispatch::game::check_impact(self.class, self.unit, true)
        }
    }
    impl Actions for Context {
        fn physics_action(&mut self, action: i32) {
            write_unit(self.unit, |u| u.complex.mCurrentPhysicsAction = action as u32);
        }
        fn faces(&mut self) -> bool {
            self.faces_target(self.target(), false)
        }
        fn animation(&mut self) -> i32 {
            read_world(|w| {
                UnitView::from_world_handle(w, self.unit).map_or(0, |u| u.complex_fields().mAnimation as i32)
            })
        }
        fn set_animation(&mut self, index: i32) {
            crate::units::cu_body::set_animation(&mut Game::default(), self.unit, i64::from(index), -1, false);
        }
        fn drop_path(&mut self) {
            crate::units::waypoints::ee_units_waypoints_drop(self.unit);
        }
        fn retarget_gate(&mut self) {
            crate::units::goal_obj::invoke(self.goal, crate::units::rust_goal::GoalAction::RetargetGate, (0, 0));
        }
        fn shot_frames(&mut self, source: goals::ShotSource) -> (i32, i32) {
            let (set, model) = read_world(|w| {
                let u = w.units().get_by_handle(self.unit);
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
        fn frame(&mut self) -> i32 {
            read_world(|w| UnitView::from_world_handle(w, self.unit).map_or(0, |u| u.model_frame_in(w) as i32))
        }
        fn fire_shot(&mut self) {
            if let Some(class) = class_of(self.unit) {
                ucn_noted::ee_units_ucn_fire_shot(class, self.unit);
            }
        }
        fn reload_timer(&mut self, time: i32) {
            crate::units::cu_world::refresh_reload_timer(self.unit, crate::combat::world::ReloadSource::Goal(time));
        }
        fn search_timer(&mut self, time: i32) {
            write_unit(self.unit, |u| {
                if u.complex.mTargetSearchTimer != time {
                    u.complex.mTargetSearchTimer = time;
                }
            });
        }
        fn path_attempts(&mut self, count: i32) {
            crate::units::goal_calls::ee_units_goal_set_path_attempts(self.goal, count);
        }
    }

    pub(crate) fn condition(kind: CombatGoal, unit: u64, event: u32, target: u64, goal: u64, class: u64) -> i32 {
        let mut record = goals::EeCombatConditionIn::default();
        let owner = read_world(|w| {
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
            w.shared.recording.active().then(|| w.shared.recording.clone())
        });
        if kind == CombatGoal::AttackUnit {
            let attack = crate::combat::goal_attack::ee_combat_attack_of(goal);
            record.goal_tile = attack.tile;
            record.convert = i32::from(attack.convert != 0);
        }
        let mut ctx = Context { kind, unit, goal, class, event, impact: 0 };
        let out = goals::condition(kind, &mut record, &mut ctx);
        if out.action == goals::EE_COMBAT_CONDITION_ATTACK_IMPACT_UNIT {
            let new = crate::units::goal_calls::attack(false, unit, ctx.impact, false);
            crate::units::goals::ee_units_unit_set_goal(unit, new, false, 0);
        }
        if let Some(owner) = owner {
            crate::combat::capture_fold::capture_condition(&owner, &record, &out);
        }
        out.result
    }

    pub(crate) fn step(kind: CombatGoal, unit: u64, goal: u64, target: u64) {
        let mut record = goals::EeCombatStepIn::default();
        let owner = read_world(|w| {
            store::fill_step(w, &mut record, kind as i32, unit, target);
            w.shared.recording.active().then(|| w.shared.recording.clone())
        });
        goals::step(kind, &mut record, &mut Context { kind, unit, goal, class: 0, event: 0, impact: 0 });
        if let Some(owner) = owner {
            owner.commit(TAG_CBGS, &crate::combat::captured::bytes_of(&record));
        }
    }
}

#[cfg(test)]
#[path = "cg_goal_tests.rs"]
mod tests;
