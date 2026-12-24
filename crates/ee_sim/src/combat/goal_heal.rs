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
//! Units are handles (the healee's names a complex unit). Between `Load` and
//! `RepairPointers` the goal has no target but the saved id. Determinism: plain copies; the work's arithmetic is shots.rs's
//! `heal_work` (the original's `Work` already called it).

use crate::combat::goal_objects::{GoalCapture, GoalHost};
use crate::ids::{GoalId, UnitHandle};
use crate::unit_ids::EEUnitGoalKind;
use crate::units::goal_obj::{read_goal, GoalFile, GoalMutation, GoalRecord};
use crate::units::step::UnitStep;
use crate::world::goal::GoalKind;
use std::num::NonZeroU32;

// ---- the host's operations (goal_dispatch.rs's numbering goes on)

/// The heal goal's kind, as a goal holds it.
pub const GOAL_HEAL_UNIT: u8 = EEUnitGoalKind::kGoalHealUnit as u8;

/// No unit, in a save.
const NO_ID: u32 = 0xffff_ffff;

/// A heal goal's own state (the original's members and the location goal's location).
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct EeCombatHealGoal {
    /// `EEUGLocation::mLocation` (float bits): where the healee was when the goal was made
    pub location: [u32; 3],
    /// `mTarget`, the healee (a handle, referenced)
    pub target: Option<UnitHandle>,
    /// The healee's loaded id, until RepairPointers finds the unit
    pub saved: Option<NonZeroU32>,
    /// `mElapsedTime` (milliseconds since the last heal)
    pub elapsed: u32,
}

/// Both fresh and copied orders retain the patient and sample its current position.
pub(crate) fn create_in(world: &mut crate::World, goal: GoalId, target: Option<UnitHandle>) {
    let result = (Some(goal), Patient::New(target)).prepare_in(world);
    debug_assert_eq!(result, 0);
}

#[cfg(test)]
pub fn heal_of_for(
    owner: &dyn crate::world::game_hooks::GameWorld,
    goal: Option<GoalId>,
    sim_world: &crate::World,
) -> EeCombatHealGoal {
    super::goal_objects::read_goal(owner, goal, |r| r.heal(), sim_world)
}

#[cfg(test)]
pub(crate) fn has_heal_state(
    owner: &dyn crate::world::game_hooks::GameWorld,
    goal: Option<GoalId>,
    sim_world: &crate::World,
) -> bool {
    super::goal_objects::read_goal(owner, goal, |r| matches!(r.kind, Some(GoalKind::Heal(_))), sim_world)
}

#[cfg(test)]
fn put(
    owner: &dyn crate::world::game_hooks::GameWorld,
    goal: Option<GoalId>,
    x: EeCombatHealGoal,
    sim_world: &mut crate::World,
) {
    crate::combat::goal_objects::set_goal_kind_for(owner, goal, GoalKind::Heal(x), sim_world);
}

fn position(w: &crate::World, unit: Option<UnitHandle>) -> [u32; 3] {
    w.units().get_by_handle(unit).map_or([0; 3], |u| {
        let p = &u.physical_model.location;
        [p.x(), p.y(), p.z()].map(f32::to_bits)
    })
}

enum Patient {
    New(Option<UnitHandle>),
    Saved,
}

/// Creating a goal remembers its initial location. Repair preserves both
/// that location and the elapsed time while resolving the saved target.
impl GoalMutation for (Option<GoalId>, Patient) {
    type Pending = i32;
    fn prepare_in(self, w: &mut crate::World) -> Self::Pending {
        let (goal, patient) = self;
        let mut state = GoalRecord::in_world(w, goal).heal();
        let mut status = 0;
        match patient {
            Patient::New(target) => {
                state = EeCombatHealGoal { target, saved: None, location: position(w, target), elapsed: 0 };
            }
            Patient::Saved => {
                let Some(id) = state.saved.take() else { return 0 };
                let target = crate::units::ffi::UnitLookup::Held.resolve_in(w, id.get());
                state.target = crate::units::rec::complex_of(w, target);
                if state.target.is_none() {
                    status = 3;
                }
            }
        }
        if let Some(key) = w.units().id_of_handle(state.target) {
            UnitStep::retained(w, key).retain();
        }
        w.goals_mut().set_kind_state(goal, GoalKind::Heal(state));
        status
    }
}

pub(crate) fn restore_in(world: &mut crate::World, goal: GoalId) -> i32 {
    (Some(goal), Patient::Saved).prepare_in(world)
}

impl Patient {
    fn bind(self, h: &mut impl GoalHost, goal: Option<GoalId>, sim_world: &mut crate::World) -> i32 {
        (goal, self).commit_for(h.session(), sim_world)
    }
}

pub fn create<H: GoalHost>(h: &mut H, goal: Option<GoalId>, target: Option<UnitHandle>, sim_world: &mut crate::World) {
    Patient::New(target).bind(h, goal, sim_world);
}

/// `EEUGHealUnit(inArg)`: the load's empty goal (no target, the location 0, 0, 0).
#[cfg(test)]
pub fn create_empty(
    owner: &dyn crate::world::game_hooks::GameWorld,
    goal: Option<GoalId>,
    sim_world: &mut crate::World,
) {
    put(owner, goal, EeCombatHealGoal::default(), sim_world);
}

/// `~EEUGHealUnit`: the target's heal effect ended and its reference released.
pub(super) fn destroy_patient<H: GoalHost>(
    h: &mut H,
    goal: Option<GoalId>,
    x: EeCombatHealGoal,
    sim_world: &mut crate::World,
) {
    if x.target.is_some() {
        h.release_heal_effect(x.target, sim_world);
        h.dereference(x.target, sim_world);
    }
    super::goal_objects::goal_drop(h.session(), goal, sim_world);
}

pub fn replace_unit<H: GoalHost>(
    h: &mut H,
    goal: Option<GoalId>,
    old: Option<UnitHandle>,
    new: Option<UnitHandle>,
    sim_world: &mut crate::World,
) {
    super::goal_objects::GoalPatch::ReplacePatient { goal, old, new }.run(h.session(), sim_world);
}

pub(crate) fn current_location(record: GoalRecord<'_>, inout: [u32; 3]) -> [u32; 3] {
    match record.heal().target {
        None => inout,
        target => position(record.world, target),
    }
}

/// `GetGoalLocation`: the target's position (`GetPosition`); a goal without a target leaves the point as it was (the
/// original faulted).
#[cfg(test)]
pub fn location<H: GoalHost>(h: &mut H, goal: Option<GoalId>, inout: [u32; 3], sim_world: &crate::World) -> [u32; 3] {
    read_goal(h.session(), goal, |record| current_location(record, inout), sim_world)
}

struct PatientReservation {
    goal: Option<GoalId>,
    unit: Option<UnitHandle>,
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
pub fn destination<H: GoalHost>(
    h: &mut H,
    goal: Option<GoalId>,
    unit: Option<UnitHandle>,
    inout: [u32; 3],
    sim_world: &mut crate::World,
) -> [u32; 3] {
    let out = PatientReservation { goal, unit, fallback: inout }.commit_for(h.session(), sim_world);
    #[cfg(test)]
    h.tell_group(unit, out);
    out
}

pub(super) fn patient_in(record: GoalRecord<'_>) -> (EeCombatHealGoal, u32) {
    let state = record.heal();
    let id = record.world.units().get_by_handle(state.target).map_or(0, |u| u.rts.mUnitID);
    (state, id)
}

/// The patient's ID plus elapsed milliseconds, wrapping as a signed long.
#[cfg(test)]
pub fn checksum<H: GoalHost>(h: &mut H, goal: Option<GoalId>, sim_world: &crate::World) -> i32 {
    read_goal(h.session(), goal, checksum_in, sim_world)
}

pub(super) fn checksum_in(record: GoalRecord<'_>) -> i32 {
    let (x, id) = patient_in(record);
    (id as i32).wrapping_add(x.elapsed as i32)
}

struct HealTick {
    goal: Option<GoalId>,
    unit: Option<UnitHandle>,
}

enum HealResult {
    Capture(super::goal_objects::GoalObservation),
    SetHealth { target: Option<UnitHandle>, hp: i32 },
}

fn observation(
    record: super::goal_objects::GoalRecord<'_>,
    unit: Option<UnitHandle>,
) -> super::goal_objects::GoalObservation {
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
pub fn work<H: GoalHost>(h: &mut H, goal: Option<GoalId>, unit: Option<UnitHandle>, sim_world: &mut crate::World) {
    let tick = HealTick { goal, unit };
    let capture = match tick.commit_for(h.session(), sim_world) {
        HealResult::Capture(capture) => capture,
        HealResult::SetHealth { target, hp } => {
            h.set_hit_points(target, hp, sim_world);
            read_goal(h.session(), goal, |record| observation(record, unit), sim_world)
        }
    };
    capture.commit(h);
}

/// `Save`'s part after the base goal's: a has-target flag, then the target's id and the elapsed time, and from 0.297
/// the location; the first error.
pub(super) fn save_patient<H: GoalHost>(
    h: &mut H,
    (x, id): (EeCombatHealGoal, u32),
    (major, minor): (u32, u32),
) -> i32 {
    let has = x.target.is_some();
    let mut file = h.file();
    let mut r = file.write_bool(has);
    if r == 0 && has {
        r = file.write_u32(id);
        if r == 0 {
            r = file.write_u32(x.elapsed);
        }
    }
    if r == 0 && crate::save_versions::EESaveHasHealGoals(major, minor) {
        r = super::goal_objects::save_point(&mut file, x.location);
    }
    r
}

/// `Load`'s part after the base goal's: the has-target flag, then the target's saved id and the elapsed time, and from
/// 0.297 the location; a failed read keeps what was read before it; the first error.
pub(super) fn load_patient<H: GoalHost>(
    h: &mut H,
    goal: Option<GoalId>,
    mut x: EeCombatHealGoal,
    (major, minor): (u32, u32),
    sim_world: &mut crate::World,
) -> i32 {
    let r = {
        let mut file = h.file();
        let has_location = crate::save_versions::EESaveHasHealGoals(major, minor);
        let mut has = false;
        let mut r = file.read_bool(&mut has);
        if r != 0 || !(has || has_location) {
            return r;
        }
        if has {
            let mut id = NO_ID;
            r = file.read_u32(&mut id);
            if r == 0 {
                (x.target, x.saved) = (None, NonZeroU32::new(id));
                r = file.read_u32(&mut x.elapsed);
            }
        }
        if r == 0 && has_location {
            r = super::goal_objects::load_point(&mut file, &mut x.location);
        }
        r
    };
    crate::combat::goal_objects::set_goal_kind_for(h.session(), goal, GoalKind::Heal(x), sim_world);
    r
}

/// `RepairPointers`: the saved id back to the unit's complex unit, referenced; 3 and no target when it is gone (a
/// unit without a complex unit leaves 3 and no target too).
pub fn repair<H: GoalHost>(h: &mut H, goal: Option<GoalId>, sim_world: &mut crate::World) -> i32 {
    Patient::Saved.bind(h, goal, sim_world)
}

#[cfg(test)]
#[path = "goal_heal_tests.rs"]
mod tests;
