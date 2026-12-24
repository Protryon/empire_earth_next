//! Owned simulation goal storage (`Goal`, `GoalKind`, `Goals` arena; Phase 3 WP-D).
//!
//! Replaces the heap-allocated `EeUnitsGoalBase` boxes, `GOAL_COUNTER`, and the 11 per-kind
//! `Mutex<BTreeMap<u64, State>>` tables (`BUILDS`, `CASTS`, `EXPLORES`, `GATHERS`, `LOADS`,
//! `LOCATIONS`, `PATROLS`, `UNLOADS`, and `combat::goal_objects::GOALS`) with a single
//! `Arena<GoalId, Goal>` where each goal carries its base fields and its [`GoalKind`] state.

#![allow(clippy::unnecessary_cast)]

use crate::arena::Arena;
use crate::combat::goal_attack::EeCombatAttackGoal;
use crate::combat::goal_heal::EeCombatHealGoal;
use crate::combat::goal_objects::GroundGoal;
use crate::ids::GoalId;
use crate::unit_ids::EEUnitActionID;
use crate::units::build::Build;
use crate::units::calamity::Cast;
use crate::units::explore::Explore;
use crate::units::gather::Gather;
use crate::units::load::Load;
use crate::units::location::EeUnitsLocationGoal;
use crate::units::patrol::Patrol;
use crate::units::unload::Unload;

/// Per-kind state owned by a [`Goal`].
#[derive(Clone, Debug, Default)]
pub enum GoalKind {
    #[default]
    Empty,
    Location(EeUnitsLocationGoal),
    AttackUnit(EeCombatAttackGoal),
    AttackGround(GroundGoal),
    Build(Build),
    Gather(Gather),
    /// Orders can retain immutable manifests across host calls. Only a
    /// concurrent snapshot requires copying the passenger vectors on edit.
    Load(std::sync::Arc<Load>),
    Unload(Unload),
    Patrol(Patrol),
    Explore(Explore),
    Calamity(Cast),
    Heal(EeCombatHealGoal),
}

/// Owned unit goal stored in [`Goals`].
#[derive(Clone, Debug)]
pub struct Goal {
    pub is_active: bool,
    pub kind: u8,
    pub action: EEUnitActionID,
    pub start_time: u32,
    pub creation_time: u32,
    pub id: u32,
    pub path_attempts: i32,
    pub b1c: bool,
    pub b1d: bool,
    pub state: GoalKind,
}

impl Default for Goal {
    fn default() -> Self {
        Self {
            is_active: false,
            kind: 0,
            action: EEUnitActionID::kActionInvalid,
            start_time: 0,
            creation_time: 0,
            id: 0,
            path_attempts: 0,
            b1c: false,
            b1d: false,
            state: GoalKind::Empty,
        }
    }
}

/// Arena of live simulation goals and the monotonic `sGoalCounter` (H7).
#[derive(Debug)]
pub struct Goals {
    // Synthetic fixtures can install bare handles without live units,
    // classes or references. Only complete fixtures run goal bodies.
    #[cfg(test)]
    execute_fixture_orders: bool,
    arena: Arena<GoalId, Goal>,
    counter: u32,
    /// Bodies stored by unit tests under [`GoalId::fixture`] keys, which have no arena record.
    #[cfg(test)]
    test_fallback: std::collections::BTreeMap<GoalId, GoalKind>,
}

impl Default for Goals {
    fn default() -> Self {
        Self::new()
    }
}

impl Goals {
    #[cfg(test)]
    pub(crate) fn enable_fixture_orders(&mut self) {
        self.execute_fixture_orders = true;
    }

    #[cfg(test)]
    pub(crate) fn executes_orders(&self) -> bool {
        self.execute_fixture_orders
    }

    /// Creates an empty goal arena with `sGoalCounter = 0`.
    pub fn new() -> Self {
        Self {
            #[cfg(test)]
            execute_fixture_orders: false,
            arena: Arena::new(),
            counter: 0,
            #[cfg(test)]
            test_fallback: std::collections::BTreeMap::new(),
        }
    }

    /// Allocates a new active, idle goal of `kind` with the next `sGoalCounter` id and `creation_time`.
    pub fn alloc(&mut self, kind: u8, arg: bool, creation_time: u32) -> GoalId {
        self.counter = self.counter.wrapping_add(1);
        let id = self.counter;
        self.arena.insert(Goal {
            is_active: true,
            kind,
            action: EEUnitActionID::kActionIdle,
            start_time: 0,
            creation_time,
            id,
            path_attempts: 0,
            b1c: arg,
            b1d: false,
            state: GoalKind::Empty,
        })
    }

    /// The live goal for `goal`, if one is linked and has not been retired.
    pub fn get(&self, goal: impl Into<Option<GoalId>>) -> Option<&Goal> {
        self.arena.get(goal.into()?)
    }

    /// The live goal for `goal`, to edit.
    pub fn get_mut(&mut self, goal: impl Into<Option<GoalId>>) -> Option<&mut Goal> {
        self.arena.get_mut(goal.into()?)
    }

    pub(crate) fn kind_id(&self, goal: impl Into<Option<GoalId>>) -> (u8, u32) {
        self.get(goal).map_or((0, 0), |g| (g.kind, g.id))
    }

    /// Loading a goal should not consume a new ID. Its saved record supplies
    /// the real ID after the empty goal has been initialized.
    pub(crate) fn return_load_id(&mut self, goal: impl Into<Option<GoalId>>) {
        let goal = goal.into();
        let previous = self.counter_back();
        if let Some(goal) = self.get_mut(goal) {
            goal.id = previous;
        }
    }

    /// Removes and returns the live goal for `goal`, if present.
    pub fn remove(&mut self, goal: impl Into<Option<GoalId>>) -> Option<Goal> {
        self.arena.remove(goal.into()?)
    }

    /// Every live goal, in arena order.
    pub(crate) fn iter(&self) -> impl Iterator<Item = (GoalId, &Goal)> {
        self.arena.iter()
    }

    /// Returns the number of live goals in the arena.
    pub fn len(&self) -> usize {
        self.arena.len()
    }

    /// Returns `true` if no goals are currently live.
    pub fn is_empty(&self) -> bool {
        self.arena.is_empty()
    }

    /// Clears all goals and resets the goal counter to 0.
    pub fn clear(&mut self) {
        self.arena.clear();
        self.counter = 0;
        #[cfg(test)]
        self.test_fallback.clear();
    }

    /// Current value of `sGoalCounter`.
    pub fn counter(&self) -> u32 {
        self.counter
    }

    /// Sets `sGoalCounter` (player load).
    pub fn set_counter(&mut self, value: u32) {
        self.counter = value;
    }

    /// Decrements `sGoalCounter` by 1 and returns the new value (`CreateGoal` hand-back).
    pub fn counter_back(&mut self) -> u32 {
        self.counter = self.counter.wrapping_sub(1);
        self.counter
    }

    /// Reads a goal's [`GoalKind`] state.
    pub fn kind_state(&self, goal: impl Into<Option<GoalId>>) -> Option<&GoalKind> {
        let id = goal.into()?;
        if let Some(g) = self.arena.get(id) {
            return Some(&g.state);
        }
        #[cfg(test)]
        if let Some(s) = self.test_fallback.get(&id) {
            return Some(s);
        }
        None
    }

    /// Borrow kind state for an in-place edit. A stale id never addresses its replacement.
    pub(crate) fn kind_state_mut(&mut self, goal: impl Into<Option<GoalId>>) -> Option<&mut GoalKind> {
        let id = goal.into()?;
        if let Some(g) = self.arena.get_mut(id) {
            return Some(&mut g.state);
        }
        #[cfg(test)]
        if let Some(s) = self.test_fallback.get_mut(&id) {
            return Some(s);
        }
        None
    }

    /// Stores a goal's [`GoalKind`] state. An absent or stale goal is left alone.
    pub fn set_kind_state(&mut self, goal: impl Into<Option<GoalId>>, state: GoalKind) {
        let _ = self.replace_kind_state(goal, Some(state));
    }

    /// Resets a goal's [`GoalKind`] state to [`GoalKind::Empty`] and returns the previous state if any.
    pub fn take_kind_state(&mut self, goal: impl Into<Option<GoalId>>) -> Option<GoalKind> {
        self.replace_kind_state(goal, None)
    }

    /// Install or clear a goal's state before returning the old references to the caller for release.
    pub(crate) fn replace_kind_state(
        &mut self,
        goal: impl Into<Option<GoalId>>,
        state: Option<GoalKind>,
    ) -> Option<GoalKind> {
        let id = goal.into()?;
        if let Some(g) = self.arena.get_mut(id) {
            return Some(std::mem::replace(&mut g.state, state.unwrap_or_default()));
        }
        #[cfg(test)]
        {
            match state {
                Some(state) => self.test_fallback.insert(id, state),
                None => self.test_fallback.remove(&id),
            }
        }
        #[cfg(not(test))]
        None
    }

    /// Resets a goal's [`GoalKind`] state to [`GoalKind::Empty`].
    pub fn clear_kind_state(&mut self, goal: impl Into<Option<GoalId>>) {
        let _ = self.take_kind_state(goal);
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn goals_arena_alloc_counter_and_stale_key() {
        let mut goals = Goals::new();
        assert!(goals.is_empty());
        let id1 = goals.alloc(1, true, 100);
        let id2 = goals.alloc(4, false, 200);
        assert_eq!(goals.len(), 2);
        assert_eq!(goals.counter(), 2);

        let g1 = goals.get(id1).unwrap();
        assert!(g1.is_active && g1.b1c && !g1.b1d && g1.kind == 1 && g1.id == 1 && g1.creation_time == 100);
        let g2 = goals.get(id2).unwrap();
        assert_eq!(g2.id, 2);

        goals.set_kind_state(id1, GoalKind::Location(EeUnitsLocationGoal { yaw: 1.25, ..Default::default() }));
        assert!(matches!(goals.kind_state(id1), Some(GoalKind::Location(l)) if l.yaw == 1.25));

        assert!(goals.remove(id1).is_some());
        assert!(goals.get(id1).is_none());
        assert!(goals.get(id1).is_none());

        assert_eq!(goals.counter_back(), 1);
        goals.set_counter(42);
        assert_eq!(goals.counter(), 42);
    }
}
