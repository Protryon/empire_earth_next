//! Typed writes. Keep the input value in the digest even when the store
//! resolves its final value from the class or stats inside the world borrow.
use super::{ActionNote, ActionReads};
use crate::units::update_views::{PendingStore, UnitStore};
use Edit::Store;

fn physics_action(value: u32) -> Edit {
    Store(PendingStore::Ready(UnitStore::PhysicsAction(value)), ActionNote::SetPhysicsAction, i64::from(value))
}
fn physics_order(value: u32) -> Edit {
    Store(PendingStore::Ready(UnitStore::PhysicsOrder(value)), ActionNote::SetPhysicsOrder, i64::from(value))
}
const CLEAR_ARRIVED: Edit = Store(PendingStore::Ready(UnitStore::ClearArrived), ActionNote::ClearArrived, 0);
const CLEAR_F220: Edit = Store(PendingStore::Ready(UnitStore::ClearF220), ActionNote::ClearF220, 0);

fn motion_writes(action: u32) -> [Edit; 4] {
    [physics_action(action), physics_order(5), CLEAR_ARRIVED, CLEAR_F220]
}

enum Edit {
    Store(PendingStore, ActionNote, i64),
    DeathSound,
    GateSound,
    DeathEffect,
    QueueDeath,
    Advance,
    Check,
    Drop(Option<u32>),
    Circle,
}

impl Edit {
    fn apply(self, action: &mut ActionReads<'_>, #[cfg(not(test))] step: &mut crate::units::step::UnitStep<'_>) {
        match self {
            Store(edit, tag, value) => {
                #[cfg(not(test))]
                edit.commit_action(step, action.host.class, (tag as i32, value, 0));
                #[cfg(test)]
                {
                    let _ = edit;
                    action.note(tag, value, 0);
                }
            }
            Self::QueueDeath => {
                action.note(ActionNote::KillUnitAndParts, 0, 0);
                #[cfg(not(test))]
                super::compound::kill_chain(step);
            }
            Self::GateSound => {
                action.note(ActionNote::GateSound, 0, 0);
                #[cfg(not(test))]
                {
                    use crate::units::{audio, cu_records::RecordQuery};
                    let world = &mut *step.world;
                    let sound = world.shared.sounds.handle(crate::game_ids::EESoundID::kSoundGate as u32) as u64;
                    if sound != 0 {
                        let params = crate::units::uck_dispatch::SoundClass(Some(action.host.class), sound)
                            .resolve(world, step.handle);
                        audio::Cue::new(world, sound).queue_once(world, params);
                    }
                }
            }
            Self::DeathSound => {
                #[cfg(test)]
                if action.host.death_sound() {
                    action.note(ActionNote::DeathSound, 0, 0);
                }
                #[cfg(not(test))]
                {
                    use crate::units::{audio, cu_records::RecordQuery};
                    let world = &mut *step.world;
                    let cue = audio::UnitCue::Death.resolve(world, step.handle);
                    if cue.handle != 0 {
                        action.note(ActionNote::DeathSound, 0, 0);
                        let params = crate::units::uck_dispatch::SoundClass(Some(action.host.class), cue.handle)
                            .resolve(world, step.handle);
                        cue.queue(world, audio::Playback::Spatial(params));
                    }
                }
            }
            Self::DeathEffect => {
                #[cfg(test)]
                if action.host.death_effect() {
                    action.note(ActionNote::DeathEffect, 0, 0);
                }
                #[cfg(not(test))]
                {
                    use crate::world::effects::{EffectPlace, EffectRequest};
                    let unit = step.handle;
                    let w = &mut *step.world;
                    let Some(effect) = w
                        .unit_classes()
                        .by_handle(action.host.class)
                        .map(|c| c.links.mDeathEffect)
                        .filter(|effect| !effect.is_null())
                    else {
                        return;
                    };
                    // A dispatched class can outlive the unit. Retain the attempted effect note.
                    action.note(ActionNote::DeathEffect, 0, 0);
                    if crate::world::UnitView::from_world_handle(w, unit).is_some_and(|u| u.is_complex()) {
                        w.emit_effect(EffectRequest {
                            graphic_effect: effect.raw() as u64,
                            place: EffectPlace::Unit { unit, keeps_unit: false, tag_point: 0, goal_index: 0 },
                        });
                    }
                }
            }
            Self::Advance => {
                action.note(ActionNote::UnitNextWaypoint, 0, 0);
                #[cfg(not(test))]
                step.next_flight_waypoint();
            }
            Self::Check => {
                action.note(ActionNote::FlyCheckPath, 0, 0);
                #[cfg(not(test))]
                step.fly_check_path();
            }
            Self::Drop(hold) => {
                #[cfg(not(test))]
                step.finish_path(hold);
                #[cfg(test)]
                {
                    let _ = hold;
                    action.note(ActionNote::DropPath, 0, 0);
                }
            }
            Self::Circle => {
                #[cfg(not(test))]
                if step
                    .key
                    .and_then(|key| step.world.units().get(key))
                    .and_then(|u| u.waypoints.as_deref())
                    .is_some_and(|path| !path.is_empty())
                {
                    step.finish_path(None);
                }
                #[cfg(test)]
                if action.host.waypoints() > 0 {
                    action.note(ActionNote::DropPath, 0, 0);
                }
            }
        }
    }
}

impl ActionReads<'_> {
    /// Edits in a batch can enqueue output but cannot call back into gameplay.
    /// A callback such as an animation starts a new batch.
    fn stores<const N: usize>(&mut self, edits: [Edit; N]) {
        #[cfg(not(test))]
        let actor = self.host;
        #[cfg(not(test))]
        actor.step(|mut step| {
            for edit in edits {
                edit.apply(self, &mut step);
            }
        });
        #[cfg(test)]
        for edit in edits {
            edit.apply(self);
        }
    }
    fn store(&mut self, edit: PendingStore, tag: ActionNote, value: i64) {
        self.stores([Store(edit, tag, value)]);
    }
    pub(super) fn gate_sound(&mut self) {
        self.stores([Edit::GateSound]);
    }
    pub(super) fn moving(&mut self, action: u32) {
        self.stores(motion_writes(action));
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
            Store(PendingStore::Ready(UnitStore::NextTrigger(u32::MAX)), ActionNote::SetNextTriggerTime, -1),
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
            Store(PendingStore::FlightTime, ActionNote::SetFlightTimeStats, 0),
            Store(PendingStore::Ammunition, ActionNote::SetAmmunition, 0),
        ]);
    }
    pub(super) fn sink(&mut self) {
        self.stores([
            Edit::DeathEffect,
            Edit::DeathSound,
            physics_action(2),
            Store(PendingStore::Halt, ActionNote::Stop, 0),
        ]);
    }
    pub(super) fn dying_spaceship(&mut self) {
        self.stores([Edit::DeathSound, Edit::DeathEffect, physics_action(2)]);
    }
    pub(super) fn dying_aircraft(&mut self) {
        self.stores([Edit::DeathSound, physics_action(2)]);
    }
    pub(super) fn mark_dead(&mut self) {
        self.stores([physics_action(6), Edit::QueueDeath]);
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
    pub(super) fn drop_path_after(&mut self, hold: Option<u32>) {
        self.stores([Edit::Drop(hold)]);
    }

    pub(super) fn drop_path(&mut self) {
        self.drop_path_after(None);
    }

    pub(super) fn start_circle(&mut self) {
        self.stores([physics_action(0), CLEAR_ARRIVED, CLEAR_F220, Edit::Circle]);
    }

    pub(super) fn prepare_air_route(&mut self) {
        self.stores([physics_action(0), physics_order(5), Edit::Drop(None)]);
    }

    pub(super) fn prepare_helicopter_route(&mut self) {
        self.stores([physics_action(6), Edit::Drop(None)]);
    }

    pub(super) fn continue_flying(&mut self) {
        self.stores([physics_order(5), Edit::Advance]);
    }

    pub(super) fn begin_flight_path(&mut self) {
        let [action, order, arrived, flag] = motion_writes(0);
        self.stores([action, order, arrived, flag, Edit::Check]);
    }

    pub(super) fn continue_flight_path(&mut self) {
        self.stores([physics_order(5), Edit::Advance, Edit::Check]);
    }

    pub(super) fn drop_path_and_death_effect(&mut self) {
        self.stores([Edit::Drop(None), Edit::DeathEffect]);
    }
}
