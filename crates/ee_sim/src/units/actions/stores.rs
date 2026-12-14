//! Typed writes. Keep the input value in the digest even when the store
//! resolves its final value from the class or stats inside the world borrow.
use super::{ActionNote, ActionReads};
use crate::units::update_views::{PendingStore, UnitStore};
impl ActionReads<'_> {
    fn store(&mut self, edit: PendingStore, tag: ActionNote, value: i64) {
        #[cfg(not(test))]
        {
            let note = crate::units::notes::noting().then_some((tag as i32, value, 0));
            if edit.commit(self.host.unit, self.host.host.class, note) {
                return;
            }
        }
        #[cfg(test)]
        let _ = edit;
        self.note(tag, value, 0);
    }
    pub(super) fn set_physics_order(&mut self, value: i64) {
        self.store(PendingStore::Ready(UnitStore::PhysicsOrder(value as u32)), ActionNote::SetPhysicsOrder, value);
    }
    pub(super) fn set_work_timer(&mut self, value: i64) {
        self.store(PendingStore::Ready(UnitStore::WorkTimer(value as i32)), ActionNote::SetWorkTimer, value);
    }
    pub(super) fn set_physics_action(&mut self, value: i64) {
        self.store(PendingStore::Ready(UnitStore::PhysicsAction(value as u32)), ActionNote::SetPhysicsAction, value);
    }
    pub(super) fn set_target_search_timer(&mut self, value: i64) {
        self.store(PendingStore::Ready(UnitStore::SearchTimer(value as i32)), ActionNote::SetTargetSearchTimer, value);
    }
    pub(super) fn set_next_trigger_time(&mut self, value: i64) {
        self.store(
            PendingStore::Ready(UnitStore::NextTrigger(value as i32 as u32)),
            ActionNote::SetNextTriggerTime,
            value,
        );
    }
    pub(super) fn pause_animation(&mut self) {
        self.store(PendingStore::Ready(UnitStore::Pause), ActionNote::PauseAnimation, 0);
    }
    pub(super) fn clear_heading(&mut self) {
        self.store(PendingStore::Ready(UnitStore::ClearHeading), ActionNote::ClearHeading, 0);
    }
    pub(super) fn set_rotting(&mut self, value: i64) {
        self.store(PendingStore::Ready(UnitStore::Rotting(value as i32)), ActionNote::SetRotting, value);
    }
    pub(super) fn clear_arrived(&mut self) {
        self.store(PendingStore::Ready(UnitStore::ClearArrived), ActionNote::ClearArrived, 0);
    }
    pub(super) fn set_resource_amount(&mut self, value: i64) {
        self.store(PendingStore::Ready(UnitStore::ResourceAmount(value as i32)), ActionNote::SetResourceAmount, value);
    }
    pub(super) fn set_production_time(&mut self, value: i64) {
        self.store(PendingStore::Ready(UnitStore::ProductionTime(value as i32)), ActionNote::SetProductionTime, value);
    }
    pub(super) fn clear_shift_queued(&mut self) {
        self.store(PendingStore::Ready(UnitStore::ClearShiftQueued), ActionNote::ClearShiftQueued, 0);
    }
    pub(super) fn set_exiting_unit(&mut self, value: i64) {
        self.store(PendingStore::Ready(UnitStore::ExitingUnit(value as i32)), ActionNote::SetExitingUnit, value);
    }
    pub(super) fn clear_f220(&mut self) {
        self.store(PendingStore::Ready(UnitStore::ClearF220), ActionNote::ClearF220, 0);
    }
    pub(super) fn set_commandable(&mut self, value: i64) {
        self.store(PendingStore::Ready(UnitStore::Commandable(value != 0)), ActionNote::SetCommandable, value);
    }
    pub(super) fn make_commandable(&mut self) {
        self.store(PendingStore::Ready(UnitStore::Commandable(true)), ActionNote::MakeCommandable, 0);
    }
    pub(super) fn reset_heal_search(&mut self) {
        self.store(PendingStore::HealDelay, ActionNote::ResetHealSearch, 0);
    }
    pub(super) fn set_conversion_start(&mut self, value: i64) {
        self.store(PendingStore::ConversionStart, ActionNote::SetConversionStart, value);
    }
    pub(super) fn set_flight_time_stats(&mut self) {
        self.store(PendingStore::FlightTime, ActionNote::SetFlightTimeStats, 0);
    }
    pub(super) fn set_ammunition(&mut self) {
        self.store(PendingStore::Ammunition, ActionNote::SetAmmunition, 0);
    }
    pub(super) fn stop(&mut self) {
        self.store(PendingStore::Halt, ActionNote::Stop, 0);
    }
    pub(super) fn herd_attack_back(&mut self) {
        self.note(ActionNote::HerdAttackBack, 0, 0);
        #[cfg(not(test))]
        crate::cp::herd_game::unit_herd_act(self.host.unit, true);
    }
    pub(super) fn herd_unit_hit(&mut self) {
        self.note(ActionNote::HerdUnitHit, 0, 0);
        #[cfg(not(test))]
        crate::cp::herd_game::unit_herd_act(self.host.unit, false);
    }
    pub(super) fn cancel_paths(&mut self) {
        self.note(ActionNote::CancelPaths, 0, 0);
        #[cfg(not(test))]
        crate::units::waypoints::cancel_paths(self.host.unit);
    }
    pub(super) fn fly_check_path(&mut self) {
        self.note(ActionNote::FlyCheckPath, 0, 0);
        #[cfg(not(test))]
        crate::units::waypoints::fly_check_path(self.host.unit);
    }
    pub(super) fn unit_next_waypoint(&mut self) {
        self.note(ActionNote::UnitNextWaypoint, 0, 0);
        #[cfg(not(test))]
        crate::units::waypoints::next_safe(self.host.unit);
    }
    pub(super) fn death_effect(&mut self) {
        self.note(ActionNote::DeathEffect, 0, 0);
        #[cfg(not(test))]
        {
            use crate::world::effects::{effects, EffectPlace, EffectRequest};
            let unit = self.host.unit;
            let graphic_effect = self.host.inspect_link(|w, _| {
                let u = crate::world::UnitView::from_world_handle(w, unit)?;
                if !u.is_complex() {
                    return None;
                }
                Some(crate::world::ClassView::from_world_handle(w, self.host.host.class)?.effect_handle(1))
            });
            if let Some(graphic_effect) = graphic_effect {
                effects().create(&EffectRequest {
                    graphic_effect,
                    place: EffectPlace::Unit { unit, keeps_unit: false, tag_point: 0, goal_index: 0 },
                });
            }
        }
    }
}
