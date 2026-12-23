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
    fn apply(self, action: &mut ActionReads<'_>, step: &mut crate::units::step::UnitStep<'_>) {
        match self {
            Store(edit, tag, value) => {
                #[cfg(not(test))]
                edit.commit_action(step, action.host.class, (tag as i32, value, 0));
                #[cfg(test)]
                {
                    let _ = edit;
                    action.note(tag, value, 0, step.world);
                }
            }
            Self::QueueDeath => {
                action.note(ActionNote::KillUnitAndParts, 0, 0, step.world);
                #[cfg(not(test))]
                super::compound::kill_chain(step);
            }
            Self::GateSound => {
                action.note(ActionNote::GateSound, 0, 0, step.world);
                #[cfg(not(test))]
                {
                    use crate::units::{audio, cu_records::RecordQuery, unit_queries::DispatchClass};
                    let world = &mut *step.world;
                    let sound = world.shared.sounds.handle(crate::game_ids::EESoundID::kSoundGate as u32) as u64;
                    if sound != 0 {
                        let params =
                            crate::units::uck_dispatch::SoundClass(DispatchClass::Given(action.host.class), sound)
                                .resolve(world, step.handle);
                        audio::Cue::new(world, sound).queue_once(world, params);
                    }
                }
            }
            Self::DeathSound => {
                #[cfg(test)]
                if action.host.death_sound() {
                    action.note(ActionNote::DeathSound, 0, 0, step.world);
                }
                #[cfg(not(test))]
                {
                    use crate::units::{audio, cu_records::RecordQuery, unit_queries::DispatchClass};
                    let world = &mut *step.world;
                    let cue = audio::UnitCue::Death.resolve(world, step.handle);
                    if cue.handle != 0 {
                        action.note(ActionNote::DeathSound, 0, 0, world);
                        let params =
                            crate::units::uck_dispatch::SoundClass(DispatchClass::Given(action.host.class), cue.handle)
                                .resolve(world, step.handle);
                        cue.queue(world, audio::Playback::Spatial(params));
                    }
                }
            }
            Self::DeathEffect => {
                #[cfg(test)]
                if action.host.death_effect() {
                    action.note(ActionNote::DeathEffect, 0, 0, step.world);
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
                    action.note(ActionNote::DeathEffect, 0, 0, w);
                    if crate::world::UnitView::from_world_handle(w, unit).is_some_and(|u| u.is_complex()) {
                        w.emit_effect(EffectRequest {
                            graphic_effect: effect.raw() as u64,
                            place: EffectPlace::Unit {
                                unit: crate::ids::UnitHandle::opt_u64(unit),
                                keeps_unit: false,
                                tag_point: 0,
                                goal_index: 0,
                            },
                        });
                    }
                }
            }
            Self::Advance => {
                action.note(ActionNote::UnitNextWaypoint, 0, 0, step.world);
                #[cfg(not(test))]
                step.next_flight_waypoint();
            }
            Self::Check => {
                action.note(ActionNote::FlyCheckPath, 0, 0, step.world);
                #[cfg(not(test))]
                step.fly_check_path();
            }
            Self::Drop(hold) => {
                #[cfg(not(test))]
                step.finish_path(hold);
                #[cfg(test)]
                {
                    let _ = hold;
                    action.note(ActionNote::DropPath, 0, 0, step.world);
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
                if action.host.waypoints(step.world) > 0 {
                    action.note(ActionNote::DropPath, 0, 0, step.world);
                }
            }
        }
    }
}

impl ActionReads<'_> {
    /// Edits in a batch can enqueue output but cannot call back into gameplay.
    /// A callback such as an animation starts a new batch.
    fn stores<const N: usize>(&mut self, edits: [Edit; N], sim_world: &mut crate::World) {
        #[cfg(not(test))]
        let actor = self.host;
        #[cfg(not(test))]
        actor.step(
            |mut step| {
                for edit in edits {
                    edit.apply(self, &mut step);
                }
            },
            sim_world,
        );
        #[cfg(test)]
        for edit in edits {
            edit.apply(self, &mut crate::units::step::UnitStep::new(sim_world, 0, false));
        }
    }
    fn store(&mut self, edit: PendingStore, tag: ActionNote, value: i64, sim_world: &mut crate::World) {
        self.stores([Store(edit, tag, value)], sim_world);
    }
    pub(super) fn gate_sound(&mut self, sim_world: &mut crate::World) {
        self.stores([Edit::GateSound], sim_world);
    }
    pub(super) fn moving(&mut self, action: u32, sim_world: &mut crate::World) {
        self.stores(motion_writes(action), sim_world);
    }
    pub(super) fn arrived_cleared(&mut self, sim_world: &mut crate::World) {
        self.stores([CLEAR_ARRIVED, CLEAR_F220], sim_world);
    }
    pub(super) fn reset_flight_motion(&mut self, sim_world: &mut crate::World) {
        self.stores([physics_action(0), physics_order(5)], sim_world);
    }
    pub(super) fn set_physics_order(&mut self, value: u32, sim_world: &mut crate::World) {
        self.stores([physics_order(value)], sim_world);
    }
    pub(super) fn set_work_timer(&mut self, value: i32, sim_world: &mut crate::World) {
        self.store(
            PendingStore::Ready(UnitStore::WorkTimer(value)),
            ActionNote::SetWorkTimer,
            i64::from(value),
            sim_world,
        );
    }
    pub(super) fn set_physics_action(&mut self, value: u32, sim_world: &mut crate::World) {
        self.stores([physics_action(value)], sim_world);
    }
    pub(super) fn set_target_search_timer(&mut self, value: i32, sim_world: &mut crate::World) {
        self.store(
            PendingStore::Ready(UnitStore::SearchTimer(value)),
            ActionNote::SetTargetSearchTimer,
            i64::from(value),
            sim_world,
        );
    }
    pub(super) fn begin_idle(&mut self, sim_world: &mut crate::World) {
        self.stores(
            [
                physics_action(3),
                Store(PendingStore::Ready(UnitStore::NextTrigger(u32::MAX)), ActionNote::SetNextTriggerTime, -1),
            ],
            sim_world,
        );
    }
    pub(super) fn clear_heading(&mut self, sim_world: &mut crate::World) {
        self.store(PendingStore::Ready(UnitStore::ClearHeading), ActionNote::ClearHeading, 0, sim_world);
    }
    pub(super) fn set_rotting(&mut self, value: i32, sim_world: &mut crate::World) {
        self.store(PendingStore::Ready(UnitStore::Rotting(value)), ActionNote::SetRotting, i64::from(value), sim_world);
    }
    pub(super) fn begin_advance(&mut self, sim_world: &mut crate::World) {
        self.stores([physics_action(0), CLEAR_ARRIVED], sim_world);
    }
    pub(super) fn set_resource_amount(&mut self, value: i32, sim_world: &mut crate::World) {
        self.store(
            PendingStore::Ready(UnitStore::ResourceAmount(value)),
            ActionNote::SetResourceAmount,
            i64::from(value),
            sim_world,
        );
    }
    pub(super) fn set_production_time(&mut self, value: i32, sim_world: &mut crate::World) {
        self.store(
            PendingStore::Ready(UnitStore::ProductionTime(value)),
            ActionNote::SetProductionTime,
            i64::from(value),
            sim_world,
        );
    }
    pub(super) fn clear_shift_queued(&mut self, sim_world: &mut crate::World) {
        self.store(PendingStore::Ready(UnitStore::ClearShiftQueued), ActionNote::ClearShiftQueued, 0, sim_world);
    }
    pub(super) fn set_exiting_unit(&mut self, value: i32, sim_world: &mut crate::World) {
        self.store(
            PendingStore::Ready(UnitStore::ExitingUnit(value)),
            ActionNote::SetExitingUnit,
            i64::from(value),
            sim_world,
        );
    }
    pub(super) fn set_commandable(&mut self, value: bool, sim_world: &mut crate::World) {
        self.store(
            PendingStore::Ready(UnitStore::Commandable(value)),
            ActionNote::SetCommandable,
            i64::from(value),
            sim_world,
        );
    }
    pub(super) fn make_commandable(&mut self, sim_world: &mut crate::World) {
        self.store(PendingStore::Ready(UnitStore::Commandable(true)), ActionNote::MakeCommandable, 0, sim_world);
    }
    pub(super) fn reset_heal_search(&mut self, sim_world: &mut crate::World) {
        self.store(PendingStore::HealDelay, ActionNote::ResetHealSearch, 0, sim_world);
    }
    pub(super) fn set_conversion_start(&mut self, value: i32, sim_world: &mut crate::World) {
        self.store(PendingStore::ConversionStart, ActionNote::SetConversionStart, i64::from(value), sim_world);
    }
    pub(super) fn replenish_flight(&mut self, sim_world: &mut crate::World) {
        self.stores(
            [
                Store(PendingStore::FlightTime, ActionNote::SetFlightTimeStats, 0),
                Store(PendingStore::Ammunition, ActionNote::SetAmmunition, 0),
            ],
            sim_world,
        );
    }
    pub(super) fn sink(&mut self, sim_world: &mut crate::World) {
        self.stores(
            [Edit::DeathEffect, Edit::DeathSound, physics_action(2), Store(PendingStore::Halt, ActionNote::Stop, 0)],
            sim_world,
        );
    }
    pub(super) fn dying_spaceship(&mut self, sim_world: &mut crate::World) {
        self.stores([Edit::DeathSound, Edit::DeathEffect, physics_action(2)], sim_world);
    }
    pub(super) fn dying_aircraft(&mut self, sim_world: &mut crate::World) {
        self.stores([Edit::DeathSound, physics_action(2)], sim_world);
    }
    pub(super) fn mark_dead(&mut self, sim_world: &mut crate::World) {
        self.stores([physics_action(6), Edit::QueueDeath], sim_world);
    }
    pub(super) fn herd_attack_back(&mut self, sim_world: &mut crate::World) {
        self.note(ActionNote::HerdAttackBack, 0, 0, sim_world);
        #[cfg(not(test))]
        crate::cp::herd_game::unit_herd_act_in(
            self.owner,
            crate::ids::UnitHandle::opt_u64(self.host.unit),
            true,
            sim_world,
        );
    }
    pub(super) fn herd_unit_hit(&mut self, sim_world: &mut crate::World) {
        self.note(ActionNote::HerdUnitHit, 0, 0, sim_world);
        #[cfg(not(test))]
        crate::cp::herd_game::unit_herd_act_in(
            self.owner,
            crate::ids::UnitHandle::opt_u64(self.host.unit),
            false,
            sim_world,
        );
    }
    pub(super) fn cancel_paths(&mut self, sim_world: &mut crate::World) {
        self.note(ActionNote::CancelPaths, 0, 0, sim_world);
        #[cfg(not(test))]
        if let Some(unit) = self.host.unit {
            crate::units::waypoints::cancel_paths(self.owner, unit, sim_world);
        }
    }
    pub(super) fn drop_path_after(&mut self, hold: Option<u32>, sim_world: &mut crate::World) {
        self.stores([Edit::Drop(hold)], sim_world);
    }

    pub(super) fn drop_path(&mut self, sim_world: &mut crate::World) {
        self.drop_path_after(None, sim_world);
    }

    pub(super) fn start_circle(&mut self, sim_world: &mut crate::World) {
        self.stores([physics_action(0), CLEAR_ARRIVED, CLEAR_F220, Edit::Circle], sim_world);
    }

    pub(super) fn prepare_air_route(&mut self, sim_world: &mut crate::World) {
        self.stores([physics_action(0), physics_order(5), Edit::Drop(None)], sim_world);
    }

    pub(super) fn prepare_helicopter_route(&mut self, sim_world: &mut crate::World) {
        self.stores([physics_action(6), Edit::Drop(None)], sim_world);
    }

    pub(super) fn continue_flying(&mut self, sim_world: &mut crate::World) {
        self.stores([physics_order(5), Edit::Advance], sim_world);
    }

    pub(super) fn begin_flight_path(&mut self, sim_world: &mut crate::World) {
        let [action, order, arrived, flag] = motion_writes(0);
        self.stores([action, order, arrived, flag, Edit::Check], sim_world);
    }

    pub(super) fn continue_flight_path(&mut self, sim_world: &mut crate::World) {
        self.stores([physics_order(5), Edit::Advance, Edit::Check], sim_world);
    }

    pub(super) fn drop_path_and_death_effect(&mut self, sim_world: &mut crate::World) {
        self.stores([Edit::Drop(None), Edit::DeathEffect], sim_world);
    }
}
