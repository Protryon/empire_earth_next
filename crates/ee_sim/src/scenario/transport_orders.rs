//! Unit orders issued during scenario tasks. Each effect run owns its pending
//! load and rejected lists. Unit IDs are resolved again after callbacks.
use crate::ids::GoalId;
use crate::scenario::effect_types::LoadKind;
use crate::unit_ids::EEUnitActionID::kActionPrepareToMove;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum LoadPreparation {
    NotTransport,
    Empty,
    Reused,
    Created,
}

pub trait TransportOrders {
    fn can_heal(&mut self, healer: u32, target: u32, sim_world: &crate::World) -> bool;
    fn order_heal(&mut self, healer: u32, target: u32, sim_world: &mut crate::World);
    fn load_count(&mut self) -> usize;
    fn load_unit_id(&mut self, index: usize, sim_world: &crate::World) -> u32;
    fn prepare_load_goal(&mut self, kind: LoadKind, target: u32, sim_world: &mut crate::World) -> LoadPreparation;
    fn load_goal_valid(&mut self, sim_world: &crate::World) -> bool;
    fn assign_load_goal(&mut self, target: u32, sim_world: &mut crate::World);
    fn assign_load_clone(&mut self, unit: u32, sim_world: &mut crate::World);
    fn delete_load_goal(&mut self, sim_world: &mut crate::World);
    fn has_rejected_units(&mut self) -> bool;
    fn move_rejected(&mut self, tile: [i32; 2], sim_world: &mut crate::World);
    fn queue_aircraft(&mut self, unit: u32, point: [f32; 2], forced: bool, sim_world: &mut crate::World);
    fn takeoff_to(
        &mut self,
        unit: u32,
        point: [f32; 2],
        forced: bool,
        skip_carried: bool,
        sim_world: &mut crate::World,
    );
    fn order_unload(&mut self, unit: u32, point: [f32; 2], sim_world: &mut crate::World);
}

#[cfg(test)]
use super::effect_trace::Trace;
#[cfg(test)]
impl<T: crate::scenario::host::Host> TransportOrders for T {
    fn can_heal(&mut self, healer: u32, target: u32, _sim_world: &crate::World) -> bool {
        self.record(Trace::CanHeal, &[i64::from(healer), i64::from(target)]) != 0
    }
    fn order_heal(&mut self, healer: u32, target: u32, _sim_world: &mut crate::World) {
        self.record(Trace::Heal, &[i64::from(healer), i64::from(target)]);
    }
    fn load_count(&mut self) -> usize {
        self.record(Trace::LoadCount, &[]).max(0) as usize
    }
    fn load_unit_id(&mut self, index: usize, _sim_world: &crate::World) -> u32 {
        self.record(Trace::LoadAt, &[index as i64]) as u32
    }
    fn prepare_load_goal(&mut self, kind: LoadKind, target: u32, sim_world: &mut crate::World) -> LoadPreparation {
        if kind == LoadKind::Garrison {
            use super::group_orders::GroupOrders;
            self.record(Trace::LoadClear, &[]);
            let mut index = 0;
            loop {
                let slot = self.group_slot(index, sim_world);
                if index >= slot.count {
                    break;
                }
                self.record(Trace::LoadPush, &[i64::from(slot.id.unwrap_or(u32::MAX))]);
                index += 1;
            }
        } else {
            if !self.effect_unit(target, sim_world).unwrap_or_default().transport {
                return LoadPreparation::NotTransport;
            }
            self.record(Trace::LoadFilter, &[i64::from(target)]);
        }
        if self.load_count() == 0 {
            return LoadPreparation::Empty;
        }
        if self.record(Trace::LoadGoal, &[kind as i64, i64::from(target)]) != 0 {
            LoadPreparation::Created
        } else {
            LoadPreparation::Reused
        }
    }
    fn load_goal_valid(&mut self, _sim_world: &crate::World) -> bool {
        self.record(Trace::GoalValid, &[]) != 0
    }
    fn assign_load_goal(&mut self, target: u32, _sim_world: &mut crate::World) {
        self.record(Trace::SetGoal, &[i64::from(target), i64::from(kActionPrepareToMove as i32)]);
    }
    fn assign_load_clone(&mut self, unit: u32, _sim_world: &mut crate::World) {
        self.record(Trace::SetGoalClone, &[i64::from(unit), i64::from(kActionPrepareToMove as i32)]);
    }
    fn delete_load_goal(&mut self, _sim_world: &mut crate::World) {
        self.record(Trace::GoalDelete, &[]);
    }
    fn has_rejected_units(&mut self) -> bool {
        self.record(Trace::RejectedCount, &[]) > 0
    }
    fn move_rejected(&mut self, [x, y]: [i32; 2], _sim_world: &mut crate::World) {
        self.record(Trace::RejectedMove, &[i64::from(x), i64::from(y)]);
    }
    fn queue_aircraft(&mut self, unit: u32, [x, y]: [f32; 2], forced: bool, _sim_world: &mut crate::World) {
        self.record(
            Trace::AirQueue,
            &[i64::from(unit), i64::from(x.to_bits()), i64::from(y.to_bits()), i64::from(forced)],
        );
    }
    fn takeoff_to(
        &mut self,
        unit: u32,
        [x, y]: [f32; 2],
        forced: bool,
        skip_carried: bool,
        _sim_world: &mut crate::World,
    ) {
        self.record(
            Trace::LocationGoal,
            &[
                i64::from(unit),
                i64::from(x.to_bits()),
                i64::from(y.to_bits()),
                i64::from(forced),
                i64::from(skip_carried),
            ],
        );
    }
    fn order_unload(&mut self, unit: u32, [x, y]: [f32; 2], _sim_world: &mut crate::World) {
        self.record(Trace::Unload, &[i64::from(unit), i64::from(x.to_bits()), i64::from(y.to_bits())]);
    }
}

fn load_kind(kind: LoadKind) -> u8 {
    use crate::unit_ids::EEUnitGoalKind::{kGoalLoadGarrison, kGoalLoadTransport};
    match kind {
        LoadKind::Garrison => kGoalLoadGarrison as u8,
        LoadKind::Transport => kGoalLoadTransport as u8,
    }
}

/// Keep the original goal handle, including its arena generation, only when
/// the live goal is the requested kind.
fn matching_goal(kind: LoadKind, current: Option<(u8, GoalId)>) -> Option<GoalId> {
    current.filter(|&(existing, _)| existing == load_kind(kind)).map(|(_, goal)| goal)
}

enum LoadStep {
    Empty,
    Goal {
        container: u64,
        reuse: Option<GoalId>,
    },
    #[cfg(not(test))]
    NotTransport,
    #[cfg(not(test))]
    Capture(crate::units::ucbd_note::Note),
}

impl LoadStep {
    /// The current goal can change while the filter note is being delivered.
    /// Never retain a goal or a target handle across that callback.
    fn goal(
        records: &super::world_views::ScenarioRecords<'_>,
        state: &mut super::run_state::EeScenarioRunState,
        kind: LoadKind,
        target: u32,
    ) -> Self {
        if state.lists().load.is_empty() {
            return Self::Empty;
        }
        let (container, current) = records.load_target(super::world_views::ScenarioUnit::PlayerBucket(target));
        Self::Goal { container, reuse: matching_goal(kind, current) }
    }

    #[cfg(not(test))]
    fn prepare(
        records: &super::world_views::ScenarioRecords<'_>,
        state: &mut super::run_state::EeScenarioRunState,
        kind: LoadKind,
        target: u32,
    ) -> Self {
        match kind {
            LoadKind::Garrison => records.garrison_members(state.mGroup, &mut state.lists().load),
            LoadKind::Transport => {
                let carrier = records.saved(target);
                if !carrier.effect().is_some_and(|u| u.transport) {
                    return Self::NotTransport;
                }
                let note = carrier.filter_transport(state.task_group().to_raw(), state.lists());
                if note.is_on() {
                    return Self::Capture(note);
                }
            }
        }
        Self::goal(records, state, kind, target)
    }
}

fn aircraft_queues(
    sim_world: &mut crate::World,
    point: [f32; 2],
    forced: bool,
    mut clear: impl FnMut(&mut crate::World, u32),
    mut enqueue: impl FnMut(&mut crate::World, u32, [f32; 2], bool),
    delay: impl FnOnce(&mut crate::World, usize, i32),
) {
    clear(sim_world, 0);
    clear(sim_world, 1);
    enqueue(sim_world, 0, point, forced);
    enqueue(sim_world, 1, point, forced);
    delay(sim_world, 1, 1);
}

/// Discard an unusable unload goal before clearing the unit's old goals.
/// The fallback keeps the original point, not the integer unload tile.
fn unload_destination(
    sim_world: &mut crate::World,
    target: &crate::scenario::effect::EffectUnit,
    goal: GoalId,
    can_unload: impl FnOnce(&mut crate::World, GoalId) -> bool,
    delete: impl FnOnce(&mut crate::World, GoalId),
    clear: impl FnOnce(&mut crate::World),
    move_goal: impl FnOnce(&mut crate::World) -> GoalId,
) -> GoalId {
    let unload = target.transport && target.cargo > 0 && can_unload(sim_world, goal);
    if !unload {
        delete(sim_world, goal);
    }
    clear(sim_world);
    if unload {
        goal
    } else {
        move_goal(sim_world)
    }
}

#[cfg(not(test))]
mod live {
    use super::*;
    use crate::scenario::{
        group_orders::{GroupOrders, GroupTask},
        host::{EeScenarioHost, Host},
        unit_effects::UnitEffects,
    };
    use crate::unit_ids::EEUnitActionID::{kActionTakeoff, kActionTurnToFaceHealee};
    use crate::units::{
        goal_calls, goal_obj, goals, group_host, group_obj, rust_goal::GoalAction, unit_queries::SavedComplex,
    };

    fn location(
        owner: &dyn crate::world::game_hooks::GameWorld,
        [x, y]: [f32; 2],
        forced: bool,
        sim_world: &mut crate::World,
    ) -> GoalId {
        goal_calls::goal_new_location_in(
            owner,
            true,
            crate::units::location::EeUnitsLocationGoal {
                location: [x, y, 0.],
                forced_move: forced,
                ..Default::default()
            },
            sim_world,
        )
    }

    impl TransportOrders for EeScenarioHost<'_> {
        fn can_heal(&mut self, healer: u32, target: u32, sim_world: &crate::World) -> bool {
            crate::units::uu_fill::game::ee_units_lf_can_heal(
                self.scene.owner(),
                SavedComplex(healer),
                SavedComplex(target),
                sim_world,
            ) != 0
        }
        fn order_heal(&mut self, healer: u32, target: u32, sim_world: &mut crate::World) {
            let goal = goal_calls::heal_in(self.scene.owner(), true, SavedComplex(target), sim_world);
            self.ctx.run_state_mut().expect("effect run").mUnitGoal = Some(goal);
            self.clear_queue(healer, 0, sim_world);
            self.apply_unit_goal(healer, sim_world);
            self.unit_action(healer, kActionTurnToFaceHealee as i32, sim_world);
        }
        fn load_count(&mut self) -> usize {
            self.ctx.run_state_mut().expect("effect run").lists().load.len()
        }
        fn load_unit_id(&mut self, index: usize, sim_world: &crate::World) -> u32 {
            let handle = self.ctx.run_state_mut().expect("effect run").lists().load[index];
            self.scene.records(|records| records.member_id(handle), sim_world)
        }
        fn prepare_load_goal(&mut self, kind: LoadKind, target: u32, sim_world: &mut crate::World) -> LoadPreparation {
            let owner = self.scene.owner();
            let mut filtered = false;
            let (container, reuse) = loop {
                let state = self.ctx.run_state_mut().expect("effect run");
                let step = self.scene.records(
                    |records| {
                        if filtered {
                            LoadStep::goal(&records, state, kind, target)
                        } else {
                            LoadStep::prepare(&records, state, kind, target)
                        }
                    },
                    sim_world,
                );
                match step {
                    LoadStep::Empty => return LoadPreparation::Empty,
                    LoadStep::NotTransport => return LoadPreparation::NotTransport,
                    LoadStep::Goal { container, reuse } => break (container, reuse),
                    LoadStep::Capture(note) => {
                        // Keep both lists detached while the capture sink can re-enter.
                        let lists = state.lists();
                        let load = std::mem::take(&mut lists.load);
                        let rejected = std::mem::take(&mut lists.rejected);
                        note.commit(sim_world);
                        let lists = self.ctx.run_state_mut().expect("effect run").lists();
                        lists.load = load;
                        lists.rejected = rejected;
                        filtered = true;
                    }
                }
            };
            let state = self.ctx.run_state_mut().expect("effect run");
            if let Some(key) = reuse {
                state.mGoal = Some(key);
                let units: Vec<_> =
                    state.lists().load.iter().copied().filter_map(crate::ids::UnitHandle::from_u64).collect();
                goal_calls::append_load_order(
                    owner,
                    crate::units::load::AddPassengers::Handles(key, &units),
                    sim_world,
                );
                return LoadPreparation::Reused;
            }
            let load = std::mem::take(&mut state.lists().load);
            let mut load: Vec<_> = load.into_iter().filter_map(crate::ids::UnitHandle::from_u64).collect();
            let container = crate::ids::UnitHandle::from_u64(container);
            let goal = goal_calls::new_load_in(owner, load_kind(kind), true, container, &mut load, sim_world);
            let state = self.ctx.run_state_mut().expect("effect run");
            state.lists().load = load.into_iter().map(crate::ids::UnitHandle::raw_u64).collect();
            state.mGoal = Some(goal);
            LoadPreparation::Created
        }
        fn load_goal_valid(&mut self, sim_world: &crate::World) -> bool {
            crate::units::load::is_valid(
                self.scene.owner(),
                self.ctx.run_state_mut().expect("effect run").mGoal,
                sim_world,
            )
        }
        fn assign_load_goal(&mut self, target: u32, sim_world: &mut crate::World) {
            self.clear_goals(target, 0, sim_world);
            let goal = self.ctx.run_state_mut().expect("effect run").mGoal;
            goals::unit_set_goal_in(
                self.scene.owner(),
                SavedComplex(target),
                goals::QueueEntry { index: 0, goal },
                false,
                sim_world,
            );
            self.unit_action(target, kActionPrepareToMove as i32, sim_world);
        }
        fn assign_load_clone(&mut self, unit: u32, sim_world: &mut crate::World) {
            self.clear_goals(unit, 0, sim_world);
            let src = self.ctx.run_state_mut().expect("effect run").mGoal;
            let goal = goal_obj::clone_goal_in(self.scene.owner(), src, sim_world);
            goals::unit_set_goal_in(
                self.scene.owner(),
                SavedComplex(unit),
                goals::QueueEntry { index: 0, goal },
                false,
                sim_world,
            );
            self.unit_action(unit, kActionPrepareToMove as i32, sim_world);
        }
        fn delete_load_goal(&mut self, sim_world: &mut crate::World) {
            let goal = self.ctx.run_state_mut().expect("effect run").mGoal;
            goal_obj::delete_goal_in(self.scene.owner(), goal, sim_world);
        }
        fn has_rejected_units(&mut self) -> bool {
            !self.ctx.run_state_mut().expect("effect run").lists().rejected.is_empty()
        }
        fn move_rejected(&mut self, tile: [i32; 2], sim_world: &mut crate::World) {
            let state = self.ctx.run_state_mut().expect("effect run");
            group_obj::finish(
                &mut group_host::GameGroups::for_owner(self.scene.owner()),
                state.task_group(),
                sim_world,
            );
            for i in 0..state.lists().rejected.len() {
                let Some(unit) = crate::ids::UnitHandle::from_u64(state.lists().rejected[i]) else { continue };
                group_obj::add_member(
                    &mut group_host::GameGroups::for_owner(self.scene.owner()),
                    state.task_group(),
                    unit,
                    true,
                    sim_world,
                );
            }
            self.group_keep_mobile(sim_world);
            self.plan_group(GroupTask::Rejected(tile), sim_world);
        }
        fn queue_aircraft(&mut self, unit: u32, point: [f32; 2], forced: bool, sim_world: &mut crate::World) {
            let scene = self.scene;
            let owner = scene.owner();
            aircraft_queues(
                sim_world,
                point,
                forced,
                |sim_world, queue| self.clear_queue(unit, queue, sim_world),
                |sim_world, queue, p, forced| {
                    let goal = location(owner, p, forced, sim_world);
                    goals::unit_queue_goal_in(
                        owner,
                        SavedComplex(unit),
                        goals::QueueEntry { index: queue as usize, goal: Some(goal) },
                        sim_world,
                    );
                },
                |sim_world, queue, delay| {
                    goals::change_timer_in(
                        owner,
                        SavedComplex(unit),
                        queue,
                        goals::TimerUpdate::Extend { delay },
                        sim_world,
                    );
                },
            );
        }
        fn takeoff_to(
            &mut self,
            unit: u32,
            point: [f32; 2],
            forced: bool,
            skip_carried: bool,
            sim_world: &mut crate::World,
        ) {
            let goal = location(self.scene.owner(), point, forced, sim_world);
            self.ctx.run_state_mut().expect("effect run").mUnitGoal = Some(goal);
            self.clear_goals(unit, 0, sim_world);
            self.apply_unit_goal(unit, sim_world);
            if !skip_carried || self.effect_unit(unit, sim_world).unwrap_or_default().container.is_none() {
                self.unit_action(unit, kActionTakeoff as i32, sim_world);
            }
        }
        fn order_unload(&mut self, unit: u32, point: [f32; 2], sim_world: &mut crate::World) {
            let owner = self.scene.owner();
            let goal = goal_calls::unload_in(owner, true, SavedComplex(unit), point.map(|v| v as i32), sim_world);
            self.ctx.run_state_mut().expect("effect run").mUnitGoal = Some(goal);
            let target = self.effect_unit(unit, sim_world).unwrap_or_default();
            let destination = unload_destination(
                sim_world,
                &target,
                goal,
                |sim_world, goal| {
                    goal_obj::invoke_in(
                        owner,
                        goal,
                        GoalAction::UnloadCanUnload,
                        crate::units::rust_goal::GoalArgs::None,
                        sim_world,
                    ) != 0
                },
                |sim_world, goal| goal_obj::delete_goal_in(owner, goal, sim_world),
                |sim_world| self.clear_goals(unit, 0, sim_world),
                |sim_world| location(owner, point, true, sim_world),
            );
            self.ctx.run_state_mut().expect("effect run").mUnitGoal = Some(destination);
            self.apply_unit_goal(unit, sim_world);
            self.unit_action(unit, kActionPrepareToMove as i32, sim_world);
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::scenario::effect::EffectUnit;
    use std::cell::RefCell;

    #[test]
    fn empty_load_does_not_prepare_a_goal_and_a_missing_target_cannot_reuse_one() {
        let owner = super::super::world_views::TestOwner::new();
        let mut state = super::super::run_state::EeScenarioRunState::default();
        state.lists().rejected.push(9);
        let prepare = |state: &mut super::super::run_state::EeScenarioRunState| {
            owner
                .scene()
                .records(|records| LoadStep::goal(&records, state, LoadKind::Transport, 17), &crate::World::new())
        };
        assert!(matches!(prepare(&mut state), LoadStep::Empty));
        state.lists().load.push(7);
        assert!(matches!(prepare(&mut state), LoadStep::Goal { container: 0, reuse: None }));
        assert_eq!(state.lists().load, [7]);
        assert_eq!(state.lists().rejected, [9]);
    }

    #[test]
    fn only_a_matching_load_goal_is_reused_with_its_generation() {
        let key = GoalId::from_parts(9, 0x1234_5678);
        let existing = Some((7, key));
        assert_eq!(matching_goal(LoadKind::Transport, existing), Some(key));
        assert_eq!(matching_goal(LoadKind::Garrison, existing), None);
        assert_eq!(matching_goal(LoadKind::Garrison, None), None);
        assert_eq!(load_kind(LoadKind::Garrison), 12);
    }

    #[test]
    fn aircraft_clear_both_queues_before_rebuilding_and_delaying_the_second() {
        let events = RefCell::new(Vec::new());
        aircraft_queues(
            &mut crate::World::new(),
            [-0., 4.75],
            true,
            |_, queue| events.borrow_mut().push(("clear", queue)),
            |_, queue, point, forced| {
                assert_eq!(point.map(f32::to_bits), [(-0.0f32).to_bits(), 4.75f32.to_bits()]);
                assert!(forced);
                events.borrow_mut().push(("queue", queue));
            },
            |_, queue, delay| {
                assert_eq!((queue, delay), (1, 1));
                events.borrow_mut().push(("delay", queue as u32));
            },
        );
        assert_eq!(events.into_inner(), [("clear", 0), ("clear", 1), ("queue", 0), ("queue", 1), ("delay", 1)]);
    }

    #[test]
    fn unload_checks_cargo_before_probing_and_deletes_before_the_move_fallback() {
        for (transport, cargo, allowed) in [(false, 1, true), (true, 0, true), (true, 1, false), (true, 1, true)] {
            let target = EffectUnit { transport, cargo, ..Default::default() };
            let events = RefCell::new(Vec::new());
            let goal = unload_destination(
                &mut crate::World::new(),
                &target,
                GoalId::fixture(42),
                |_, id| {
                    assert_eq!(id, GoalId::fixture(42));
                    events.borrow_mut().push("probe");
                    allowed
                },
                |_, id| {
                    assert_eq!(id, GoalId::fixture(42));
                    events.borrow_mut().push("delete");
                },
                |_| events.borrow_mut().push("clear"),
                |_| {
                    events.borrow_mut().push("move");
                    GoalId::fixture(43)
                },
            );
            let log = events.into_inner();
            if !transport || cargo == 0 {
                assert_eq!(log, ["delete", "clear", "move"]);
                assert_eq!(goal, GoalId::fixture(43));
            } else if allowed {
                assert_eq!(log, ["probe", "clear"]);
                assert_eq!(goal, GoalId::fixture(42));
            } else {
                assert_eq!(log, ["probe", "delete", "clear", "move"]);
                assert_eq!(goal, GoalId::fixture(43));
            }
        }
    }
}
