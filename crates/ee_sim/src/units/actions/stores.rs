//! Typed writes. Keep the input value in the digest even when the store
//! resolves its final value from the class or stats inside the world borrow.
use super::{ActionNote, ActionReads};
use crate::units::update_views::{PendingStore, UnitStore};
type Write = (PendingStore, ActionNote, i64);

fn physics_action(value: u32) -> Write {
    (PendingStore::Ready(UnitStore::PhysicsAction(value)), ActionNote::SetPhysicsAction, i64::from(value))
}
fn physics_order(value: u32) -> Write {
    (PendingStore::Ready(UnitStore::PhysicsOrder(value)), ActionNote::SetPhysicsOrder, i64::from(value))
}
const CLEAR_ARRIVED: Write = (PendingStore::Ready(UnitStore::ClearArrived), ActionNote::ClearArrived, 0);
const CLEAR_F220: Write = (PendingStore::Ready(UnitStore::ClearF220), ActionNote::ClearF220, 0);

impl ActionReads<'_> {
    fn stores<const N: usize>(&mut self, writes: [Write; N]) {
        #[cfg(not(test))]
        crate::units::step::UnitStep::for_owner(self.owner, self.host.unit, |mut step| {
            for (edit, tag, value) in writes {
                edit.commit_action(&mut step, self.host.class, (tag as i32, value, 0));
            }
        });
        #[cfg(test)]
        for (_, tag, value) in writes {
            self.note(tag, value, 0);
        }
    }
    fn store(&mut self, edit: PendingStore, tag: ActionNote, value: i64) {
        self.stores([(edit, tag, value)]);
    }
    pub(super) fn moving(&mut self, action: u32) {
        self.stores([physics_action(action), physics_order(5), CLEAR_ARRIVED, CLEAR_F220]);
    }
    pub(super) fn arrived_cleared(&mut self) {
        self.stores([CLEAR_ARRIVED, CLEAR_F220]);
    }
    pub(super) fn reset_flight_motion(&mut self) {
        self.stores([physics_action(0), physics_order(5)]);
    }
    pub(super) fn set_physics_order(&mut self, value: u32) {
        self.stores([physics_order(value)]);
    }
    pub(super) fn set_work_timer(&mut self, value: i32) {
        self.store(PendingStore::Ready(UnitStore::WorkTimer(value)), ActionNote::SetWorkTimer, i64::from(value));
    }
    pub(super) fn set_physics_action(&mut self, value: u32) {
        self.stores([physics_action(value)]);
    }
    pub(super) fn set_target_search_timer(&mut self, value: i32) {
        self.store(
            PendingStore::Ready(UnitStore::SearchTimer(value)),
            ActionNote::SetTargetSearchTimer,
            i64::from(value),
        );
    }
    pub(super) fn begin_idle(&mut self) {
        self.stores([
            physics_action(3),
            (PendingStore::Ready(UnitStore::NextTrigger(u32::MAX)), ActionNote::SetNextTriggerTime, -1),
        ]);
    }
    pub(super) fn clear_heading(&mut self) {
        self.store(PendingStore::Ready(UnitStore::ClearHeading), ActionNote::ClearHeading, 0);
    }
    pub(super) fn set_rotting(&mut self, value: i32) {
        self.store(PendingStore::Ready(UnitStore::Rotting(value)), ActionNote::SetRotting, i64::from(value));
    }
    pub(super) fn begin_advance(&mut self) {
        self.stores([physics_action(0), CLEAR_ARRIVED]);
    }
    pub(super) fn set_resource_amount(&mut self, value: i32) {
        self.store(
            PendingStore::Ready(UnitStore::ResourceAmount(value)),
            ActionNote::SetResourceAmount,
            i64::from(value),
        );
    }
    pub(super) fn set_production_time(&mut self, value: i32) {
        self.store(
            PendingStore::Ready(UnitStore::ProductionTime(value)),
            ActionNote::SetProductionTime,
            i64::from(value),
        );
    }
    pub(super) fn clear_shift_queued(&mut self) {
        self.store(PendingStore::Ready(UnitStore::ClearShiftQueued), ActionNote::ClearShiftQueued, 0);
    }
    pub(super) fn set_exiting_unit(&mut self, value: i32) {
        self.store(PendingStore::Ready(UnitStore::ExitingUnit(value)), ActionNote::SetExitingUnit, i64::from(value));
    }
    pub(super) fn set_commandable(&mut self, value: bool) {
        self.store(PendingStore::Ready(UnitStore::Commandable(value)), ActionNote::SetCommandable, i64::from(value));
    }
    pub(super) fn make_commandable(&mut self) {
        self.store(PendingStore::Ready(UnitStore::Commandable(true)), ActionNote::MakeCommandable, 0);
    }
    pub(super) fn reset_heal_search(&mut self) {
        self.store(PendingStore::HealDelay, ActionNote::ResetHealSearch, 0);
    }
    pub(super) fn set_conversion_start(&mut self, value: i32) {
        self.store(PendingStore::ConversionStart, ActionNote::SetConversionStart, i64::from(value));
    }
    pub(super) fn replenish_flight(&mut self) {
        self.stores([
            (PendingStore::FlightTime, ActionNote::SetFlightTimeStats, 0),
            (PendingStore::Ammunition, ActionNote::SetAmmunition, 0),
        ]);
    }
    pub(super) fn stop_motion(&mut self) {
        self.stores([physics_action(2), (PendingStore::Halt, ActionNote::Stop, 0)]);
    }
    pub(super) fn herd_attack_back(&mut self) {
        self.note(ActionNote::HerdAttackBack, 0, 0);
        #[cfg(not(test))]
        crate::cp::herd_game::unit_herd_act_in(self.owner, self.host.unit, true);
    }
    pub(super) fn herd_unit_hit(&mut self) {
        self.note(ActionNote::HerdUnitHit, 0, 0);
        #[cfg(not(test))]
        crate::cp::herd_game::unit_herd_act_in(self.owner, self.host.unit, false);
    }
    pub(super) fn cancel_paths(&mut self) {
        self.note(ActionNote::CancelPaths, 0, 0);
        #[cfg(not(test))]
        crate::units::waypoints::cancel_paths(self.owner, self.host.unit);
    }
    pub(super) fn fly_check_path(&mut self) {
        self.note(ActionNote::FlyCheckPath, 0, 0);
        #[cfg(not(test))]
        crate::units::waypoints::fly_check_path(self.owner, self.host.unit);
    }
    pub(super) fn unit_next_waypoint(&mut self) {
        self.note(ActionNote::UnitNextWaypoint, 0, 0);
        #[cfg(not(test))]
        self.host.step(|step| {
            if let Some(u) = step.key.and_then(|id| step.world.units_mut().get_mut(id)) {
                u.complex.mCollisionResolutionCount = 0.;
                if let Some(list) = u.waypoints.as_deref_mut() {
                    list.pop_front();
                }
            }
        });
    }
    pub(super) fn death_effect(&mut self) {
        #[cfg(test)]
        if self.host.death_effect() {
            self.note(ActionNote::DeathEffect, 0, 0);
        }
        #[cfg(not(test))]
        {
            use crate::world::effects::{EffectPlace, EffectRequest};
            let unit = self.host.unit;
            let host = self.host;
            host.step(|step| {
                let w = step.world;
                let effect = w.unit_classes().by_handle(host.class)?.links.mDeathEffect;
                if effect.is_null() {
                    return None;
                }
                // A dispatched class can outlive the unit. Retain the attempted effect note.
                self.note(ActionNote::DeathEffect, 0, 0);
                let u = crate::world::UnitView::from_world_handle(w, unit)?;
                if !u.is_complex() {
                    return None;
                }
                let graphic_effect = effect.raw() as u64;
                w.emit_effect(EffectRequest {
                    graphic_effect,
                    place: EffectPlace::Unit { unit, keeps_unit: false, tag_point: 0, goal_index: 0 },
                });
                Some(())
            });
        }
    }
}
