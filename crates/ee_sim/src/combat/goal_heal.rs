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
use crate::units::goal_obj::{read_goal, GoalFile, GoalMutation, GoalRecord};
use crate::units::step::{FinalRelease, UnitStep};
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

/// Both fresh and copied orders retain the patient and sample its current position.
pub(crate) fn create_in(world: &mut crate::World, goal: u64, target: u64) {
    let result = (goal, Patient::New(target)).prepare_in(world);
    debug_assert!(matches!(result, Ok(0)));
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

fn position(w: &crate::World, unit: u64) -> [u32; 3] {
    w.units().get_by_handle(unit).map_or([0; 3], |u| {
        let p = &u.physical_model.location;
        [p.x(), p.y(), p.z()].map(f32::to_bits)
    })
}

enum Patient {
    New(u64),
    Replacement { old: u64, new: u64 },
    Saved,
}

/// Creating a goal remembers its initial location. A replacement resets
/// the timer but preserves that location. Repair preserves both fields.
impl GoalMutation for (u64, Patient) {
    type Pending = Result<i32, (FinalRelease, super::goal_objects::GoalPatch)>;
    fn prepare_in(self, w: &mut crate::World) -> Self::Pending {
        let (goal, patient) = self;
        let mut state = GoalRecord::in_world(w, goal).heal();
        let mut status = 0;
        match patient {
            Patient::New(target) => {
                state = EeCombatHealGoal { target, location: position(w, target), elapsed: 0 };
            }
            Patient::Replacement { old, new } => {
                if state.target != old {
                    return Ok(0);
                }
                let patch = super::goal_objects::GoalPatch::Healee { goal, target: new };
                if let Some(release) = FinalRelease::take(w, old) {
                    return Err((release, patch));
                }
                patch.prepare_in(w);
                return Ok(0);
            }
            Patient::Saved => {
                if state.target == 0 {
                    return Ok(0);
                }
                let handle = crate::units::ffi::UnitLookup::Held.resolve_in(w, state.target as u32) as u64;
                state.target = crate::units::rec::complex_handle_in(w, handle);
                if state.target == 0 {
                    status = 3;
                }
            }
        }
        if let Some(key) = w.units().id_of_handle(state.target) {
            UnitStep::retained(w, key).retain();
        }
        w.goals_mut().set_kind_state(goal, GoalKind::Heal(state));
        Ok(status)
    }
}

impl Patient {
    fn bind(self, h: &mut impl GoalHost, goal: u64) -> i32 {
        match (goal, self).commit_for(h.session()) {
            Ok(status) => status,
            Err((release, patch)) => {
                #[cfg(not(test))]
                release.finish(h.session());
                #[cfg(test)]
                let _ = release;
                // Final destruction can edit the goal. Read its location again.
                patch.commit_for(h.session());
                0
            }
        }
    }
}

pub fn create<H: GoalHost>(h: &mut H, goal: u64, target: u64) {
    Patient::New(target).bind(h, goal);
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
    }
    super::goal_objects::goal_drop(h.session(), goal);
}

pub fn replace_unit<H: GoalHost>(h: &mut H, goal: u64, old: u64, new: u64) {
    Patient::Replacement { old, new }.bind(h, goal);
}

pub(crate) fn current_location(record: GoalRecord<'_>, inout: [u32; 3]) -> [u32; 3] {
    let target = record.heal().target;
    if target == 0 {
        inout
    } else {
        position(record.world, target)
    }
}

/// `GetGoalLocation`: the target's position (`GetPosition`); a goal without a target leaves the point as it was (the
/// original faulted).
#[cfg(test)]
pub fn location<H: GoalHost>(h: &mut H, goal: u64, inout: [u32; 3]) -> [u32; 3] {
    read_goal(h.session(), goal, |record| current_location(record, inout))
}

struct PatientReservation {
    goal: u64,
    unit: u64,
    fallback: [u32; 3],
}

impl GoalMutation for PatientReservation {
    type Pending = [u32; 3];
    fn prepare_in(self, world: &mut crate::World) -> Self::Pending {
        let step = UnitStep::for_tick(world, self.unit);
        let out = current_location(GoalRecord::in_world(step.world, self.goal), self.fallback);
        #[cfg(not(test))]
        step.reserve_destination(out.map(f32::from_bits));
        out
    }
}

/// Tell the group the position resolved from this generation of the target.
pub fn destination<H: GoalHost>(h: &mut H, goal: u64, unit: u64, inout: [u32; 3]) -> [u32; 3] {
    let out = PatientReservation { goal, unit, fallback: inout }.commit_for(h.session());
    #[cfg(test)]
    h.tell_group(unit, out);
    out
}

fn saved_patient(h: &impl GoalHost, goal: u64) -> (EeCombatHealGoal, u32) {
    read_goal(h.session(), goal, patient_in)
}

fn patient_in(record: GoalRecord<'_>) -> (EeCombatHealGoal, u32) {
    let state = record.heal();
    let id = record.world.units().get_by_handle(state.target).map_or(0, |u| u.rts.mUnitID);
    (state, id)
}

/// The patient's ID plus elapsed milliseconds, wrapping as a signed long.
#[cfg(test)]
pub fn checksum<H: GoalHost>(h: &mut H, goal: u64) -> i32 {
    read_goal(h.session(), goal, checksum_in)
}

pub(super) fn checksum_in(record: GoalRecord<'_>) -> i32 {
    let (x, id) = patient_in(record);
    (id as i32).wrapping_add(x.elapsed as i32)
}

/// `Suits(inUnit)`: whether the unit can heal the target (`EECanHeal`); CBGO records it.
pub fn suits<H: GoalHost>(h: &mut H, goal: u64, unit: u64) -> bool {
    let (result, check, capture) = read_goal(h.session(), goal, |record| {
        let target = record.heal().target;
        let recording = crate::units::uu_line::CombatCapture::new(&record.world.shared.recording);
        let (result, check) = crate::units::uu_fill::can_heal_in(record.world, unit, target, recording);
        let capture = record.observe(unit, target, GoalCapture::Suits { kind: GOAL_HEAL_UNIT, result, point: [0; 3] });
        (result, check, capture)
    });
    if let Some(check) = check {
        check.commit();
    }
    capture.commit(h);
    result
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
        input.cinematic = i32::from(w.in_cinematic());
        input.tick_ms = w.unit_clock().map_or(0, |p| p.mTickTimeMs);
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
    let (x, id) = saved_patient(h, goal);
    let has = x.target != 0;
    let r = h.file().write_bool(has);
    if r != 0 || !has {
        return r;
    }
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
    Patient::Saved.bind(h, goal)
}

#[cfg(test)]
#[path = "goal_heal_tests.rs"]
mod tests;
