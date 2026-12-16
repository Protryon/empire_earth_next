//! The heal goal whole in Rust (R5b.2, the fourteenth round; was `EEUGHealUnit` 0x22528d..0x22585a, derived from
//! `EEUGLocation`): an `EEUGRust` of kind `kGoalHealUnit`, its state a record by goal object (goal_objects.rs's table),
//! its bodies over the goals' host (goal_objects.rs's `GoalHost`).
//!
//! The original derived from the location goal: the parts of `EEUGLocation` it used are the record's `location` (the
//! healee's position when the goal was made; 0, 0, 0 for the load's empty goal, whose `Load` reads no location) and
//! constants: its yaw 0, its forced-move, facing and auto-waypoint flags false (no caller set them on a heal goal; the
//! group path state and group movement flag it could be given are read only for `kGoalLocation`). Its inherited
//! bodies are restated here: the debug line (`EEUGLocation::GetDebugLine`), the destination (`EEUnitGoal`'s: the goal
//! location told to the unit's group), the trigger test's fallback (`EEUGLocation::EvaluateCondition`: the C++ host's
//! base read, EECombatGoals.cpp). Its `Save` and `Load` write and read no base goal data (EEUGRust.cpp skips the base
//! goal's for this kind), its `Start` does nothing, its `DumpOutOfSynch` and checksum add the base goal's only.
//!
//! Units are handles (the `EEUnit*`'s address; the healee an `EEComplexUnit*`, the same address). Between `Load` and
//! `RepairPointers` the target holds the saved id. Determinism: plain copies; the work's arithmetic is shots.rs's
//! `heal_work` (the original's `Work` already called it).

use crate::combat::goal_objects::{set_goal_kind_for, GoalCapture, GoalHost};
use crate::units::goal_obj::{GoalFile, GoalMutation};
use crate::world::goal::GoalKind;

// ---- the host's operations (goal_dispatch.rs's numbering goes on)

/// `kGoalHealUnit`.
pub const GOAL_HEAL_UNIT: u8 = 15;
/// `kActionTurnToFaceHealee`: the heal goal's first action.
pub const ACTION_TURN_TO_FACE_HEALEE: i64 = 16002;

const NO_ID: u32 = 0xffff_ffff;

/// A heal goal's own state (the original's members and the location goal's location).
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct EeCombatHealGoal {
    /// `EEUGLocation::mLocation` (float bits): where the healee was when the goal was made
    pub location: [u32; 3],
    /// `mTarget`, the healee (a handle, referenced; the saved id between Load and RepairPointers)
    pub target: u64,
    /// `mElapsedTime` (milliseconds since the last heal)
    pub elapsed: u32,
}

pub(crate) fn heal_target_for(owner: &dyn crate::world::game_hooks::GameWorld, goal: u64) -> u64 {
    heal_of_for(owner, goal).target
}

#[cfg(not(test))]
pub(crate) fn patient_in_range(owner: &dyn crate::world::game_hooks::GameWorld, unit: u64, goal: u64) -> bool {
    super::goal_objects::read_goal(owner, goal, |r| super::reads::heal_in_range(r.world, unit, r.heal().target))
}

pub fn heal_of_for(owner: &dyn crate::world::game_hooks::GameWorld, goal: u64) -> EeCombatHealGoal {
    super::goal_objects::read_goal(owner, goal, |r| r.heal())
}

#[cfg(test)]
pub(crate) fn has_heal_state(owner: &dyn crate::world::game_hooks::GameWorld, goal: u64) -> bool {
    super::goal_objects::read_goal(owner, goal, |r| matches!(r.kind, Some(GoalKind::Heal(_))))
}

fn put(owner: &dyn crate::world::game_hooks::GameWorld, goal: u64, x: EeCombatHealGoal) {
    set_goal_kind_for(owner, goal, GoalKind::Heal(x));
}

/// `EEUGHealUnit(inTarget, inArg)`'s body after the base goal: the location goal at the target's position, the target
/// referenced, no time elapsed. A NULL target (the original faulted) leaves the location 0, 0, 0.
pub fn create<H: GoalHost>(h: &mut H, goal: u64, target: u64) {
    let mut x = EeCombatHealGoal { target, ..Default::default() };
    if target != 0 {
        x.location = h.location(target);
        h.reference(target);
    }
    crate::combat::goal_objects::set_goal_kind_for(h.session(), goal, GoalKind::Heal(x));
}

/// `EEUGHealUnit(inArg)`: the load's empty goal (no target, the location 0, 0, 0).
pub fn create_empty(owner: &dyn crate::world::game_hooks::GameWorld, goal: u64) {
    put(owner, goal, EeCombatHealGoal::default());
}

/// `~EEUGHealUnit`: the target's heal effect ended and its reference released.
pub fn destroy<H: GoalHost>(h: &mut H, goal: u64) {
    let x = heal_of_for(h.session(), goal);
    if x.target != 0 {
        h.release_heal_effect(x.target);
        h.dereference(x.target);
        crate::combat::goal_objects::set_goal_kind_for(
            h.session(),
            goal,
            GoalKind::Heal(EeCombatHealGoal { target: 0, elapsed: 0, ..x }),
        );
    }
}

/// `SetTarget(inTarget)`: the reference moved, the heal timer restarted.
pub fn set_target<H: GoalHost>(h: &mut H, goal: u64, target: u64) {
    let x = heal_of_for(h.session(), goal);
    if x.target != 0 {
        h.dereference(x.target);
    }
    // Dereferencing the previous unit can run its destructor and change the goal.
    super::goal_objects::GoalPatch::Healee { goal, target }.commit_for(h.session());
    if target != 0 {
        h.reference(target);
    }
}

/// `ReplaceUnit(inOld, inNew, ...)`: the goal follows its target's replacement.
pub fn replace_unit<H: GoalHost>(h: &mut H, goal: u64, old: u64, new: u64) {
    if old == heal_of_for(h.session(), goal).target {
        set_target(h, goal, new);
    }
}

/// `GetGoalLocation`: the target's position (`GetPosition`); a goal without a target leaves the point as it was (the
/// original faulted).
pub fn location<H: GoalHost>(h: &mut H, goal: u64, inout: [u32; 3]) -> [u32; 3] {
    let target = heal_of_for(h.session(), goal).target;
    if target == 0 {
        return inout;
    }
    h.location(target)
}

/// `EEUnitGoal::GetDestination` (the heal goal kept the base goal's): the goal location, told to the unit's group.
pub fn destination<H: GoalHost>(h: &mut H, goal: u64, unit: u64, inout: [u32; 3]) -> [u32; 3] {
    let out = location(h, goal, inout);
    h.tell_group(unit, out);
    out
}

/// `GetOutOfSynchChecksum`'s own part: the target's id (0 without one) plus the elapsed time (`long`s).
pub fn checksum<H: GoalHost>(h: &mut H, goal: u64) -> i32 {
    let x = heal_of_for(h.session(), goal);
    let id = if x.target != 0 { h.unit_id(x.target) as i32 } else { 0 };
    id.wrapping_add(x.elapsed as i32)
}

/// `Suits(inUnit)`: whether the unit can heal the target (`EECanHeal`); CBGO records it.
pub fn suits<H: GoalHost>(h: &mut H, goal: u64, unit: u64) -> bool {
    let target = heal_of_for(h.session(), goal).target;
    h.can_heal(unit, target)
}

struct HealTick {
    goal: u64,
    unit: u64,
}

enum HealResult {
    Capture(super::goal_objects::GoalObservation),
    SetHealth { target: u64, hp: i32 },
}

fn observation(record: super::goal_objects::GoalRecord<'_>, unit: u64) -> super::goal_objects::GoalObservation {
    let state = record.heal();
    record.observe(unit, state.target, GoalCapture::HealWork { elapsed: state.elapsed })
}

impl GoalMutation for HealTick {
    type Pending = HealResult;

    fn prepare_in(self, w: &mut crate::World) -> HealResult {
        let Self { goal, unit } = self;
        let mut state = super::goal_objects::GoalRecord::in_world(w, goal).heal();
        let mut input = crate::combat::shots::EeCombatHealWorkIn::default();
        crate::combat::store::fill_heal_work(w, &mut input, unit, state.target);
        if let Some(view) = crate::world::WorldView::from_world(w) {
            input.cinematic = i32::from(view.in_cinematic());
            input.tick_ms = view.tick_ms() as i32;
        }
        input.elapsed = state.elapsed;
        let out = crate::combat::shots::heal_work(&input);
        if out.work != 0 {
            state.elapsed = out.elapsed;
            w.goals_mut().set_kind_state(goal, GoalKind::Heal(state));
        }
        if out.heal != 0 {
            HealResult::SetHealth { target: state.target, hp: out.hit_points }
        } else {
            HealResult::Capture(observation(super::goal_objects::GoalRecord::in_world(w, goal), unit))
        }
    }
}

/// Only a health change can reenter the goal. On clock-only ticks capture
/// the target and elapsed time in the same borrow as the timer update.
pub fn work<H: GoalHost>(h: &mut H, goal: u64, unit: u64) {
    let tick = HealTick { goal, unit };
    let capture = match tick.commit_for(h.session()) {
        HealResult::Capture(capture) => capture,
        HealResult::SetHealth { target, hp } => {
            h.set_hit_points(target, hp);
            super::goal_objects::read_goal(h.session(), goal, |record| observation(record, unit))
        }
    };
    capture.commit(h);
}

/// `Save` (no base goal data): a has-target flag, then the target's id and the elapsed time; the first error.
pub fn save<H: GoalHost>(h: &mut H, goal: u64) -> i32 {
    let x = heal_of_for(h.session(), goal);
    let has = x.target != 0;
    let r = h.file().write_bool(has);
    if r != 0 || !has {
        return r;
    }
    let id = h.unit_id(x.target);
    let r = h.file().write_u32(id);
    if r != 0 {
        return r;
    }
    h.file().write_u32(x.elapsed)
}

/// `Load` (no base goal data): the has-target flag, then the target's saved id and the elapsed time; a failed read
/// keeps what was read before it; the first error.
pub fn load<H: GoalHost>(h: &mut H, goal: u64) -> i32 {
    let mut x = heal_of_for(h.session(), goal);
    let r = {
        let mut file = h.file();
        let mut has = false;
        let r = file.read_bool(&mut has);
        if r != 0 || !has {
            return r;
        }
        let mut id = NO_ID;
        let mut r = file.read_u32(&mut id);
        if r == 0 {
            x.target = u64::from(id);
            r = file.read_u32(&mut x.elapsed);
        }
        r
    };
    crate::combat::goal_objects::set_goal_kind_for(h.session(), goal, GoalKind::Heal(x));
    r
}

/// `RepairPointers`: the saved id back to the unit's complex unit, referenced; 3 and no target when it is gone (a
/// unit without a complex unit leaves 3 and no target too).
pub fn repair<H: GoalHost>(h: &mut H, goal: u64) -> i32 {
    let mut x = heal_of_for(h.session(), goal);
    if x.target == 0 {
        return 0;
    }
    x.target = h.restore_heal_target(x.target as u32);
    let result = if x.target == 0 { 3 } else { 0 };
    crate::combat::goal_objects::set_goal_kind_for(h.session(), goal, GoalKind::Heal(x));
    result
}

#[cfg(test)]
#[path = "goal_heal_tests.rs"]
mod tests;
