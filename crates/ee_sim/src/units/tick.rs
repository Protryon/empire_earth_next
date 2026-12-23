//! Collision scheduling and ordered physics updates. The player sweep runs
//! before unit steps. The count freezes at the first step and each slot is
//! resolved in reverse order after the preceding step returns.

use super::rec::UnitRef;
#[cfg(test)]
use crate::ids::UnitHandle;
use crate::unit_ids::EEUnitCategory;
use crate::World;

/// The collision budget is sampled once before the player sweep. Movement
/// reads the flags at each unit step, including changes since that sweep.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct CollisionSettings {
    unit: u32,
    flags: u32,
}

impl Default for CollisionSettings {
    fn default() -> Self {
        Self { unit: 2000, flags: 15 }
    }
}

/// The signed arguments of a Toggle Collision Detection message, in wire order.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct CollisionCommand {
    pub unit: i32,
    pub mode: i32,
}

impl CollisionSettings {
    /// A nonnegative mode has no effect. The message still counts as an input.
    pub fn apply(&mut self, command: CollisionCommand) {
        if command.mode < 0 {
            if command.unit > 0 {
                self.set_unit(command.unit as u32);
            } else {
                self.cycle_flags();
            }
        }
    }

    /// A saved budget need not be positive, but detection has only four bits.
    pub fn from_saved(unit: u32, flags: u32) -> Option<Self> {
        (flags < 16).then_some(Self { unit, flags })
    }

    pub fn unit(&self) -> u32 {
        self.unit
    }

    pub fn flags(&self) -> u32 {
        self.flags
    }

    pub fn set_unit(&mut self, unit: u32) {
        self.unit = unit;
    }

    pub(crate) fn cycle_flags(&mut self) {
        self.flags = (self.flags + 1) % 16;
    }

    pub(crate) fn reset_unit(&mut self) {
        self.unit = Self::default().unit;
    }
}

/// `lrintf` as the x86-64 build computes it: round half to even, the conversion's "indefinite" value for NaN or out
/// of range.
fn lrintf(value: f32) -> i32 {
    let rounded = ee_base::math::um::rint(value);
    if (-2_147_483_648.0..2_147_483_648.0).contains(&rounded) {
        rounded as i32
    } else {
        i32::MIN
    }
}

/// `UMCeilUnsigned((float)count / unit)`, at least 1: the collision period. The Windows build's 32-bit unsigned longs.
pub fn collision_period(count: u32, unit: u32) -> u32 {
    let value = count as f32 / unit as f32;
    let mut period = lrintf(value) as u32;
    if (period as f32) < value {
        period = period.wrapping_add(1);
    }
    if period == 0 {
        1
    } else {
        period
    }
}

impl World {
    /// Last sampled period. The active list may have changed since admission.
    pub fn collision_period(&self) -> u32 {
        self.collision_period
    }

    /// Restore the sampled period independently of the current budget.
    /// The next player sweep recomputes it from that tick's active list.
    pub fn restore_collision(&mut self, settings: CollisionSettings, period: std::num::NonZeroU32) {
        self.collision_settings = settings;
        self.collision_period = period.get();
    }
}

/// Start the tick and capture the count used for collision scheduling before player updates.
pub(super) fn begin_unit_tick(world: &mut World) {
    world.note_tick();
    world.collision_period = collision_period(world.update_order.len() as u32, world.collision_settings.unit());
}

pub(super) enum UnitTurn {
    Ai,
    Class(Option<super::uck_kinds::ClassUpdate>),
}

#[test]
fn disabled_units_skip_ai_but_still_receive_their_class_update() {
    let mut world = World::new();
    let class = crate::ids::ClassId::new(1);
    world.unit_classes_mut().insert(class, crate::world::UnitClass::new());
    let mut record = Box::new(crate::world::Unit::new(true));
    record.unit.mUnitClass = Some(class);
    let (key, unit) = world.units_mut().insert(record, false);
    let id = 0xf1000001;
    world.unit_ids.register(id, UnitHandle::from_u64(unit));
    world.update_order.reset(&[id]);
    assert!(matches!(step_target(&mut world, 0).2, UnitTurn::Ai));
    world.units_mut().get_mut(key).unwrap().complex.mIsDisabled = true;
    assert!(matches!(step_target(&mut world, 0).2, UnitTurn::Class(Some(_))));
}

/// Resolve one slot and its current registration together. Callbacks can replace the
/// registration of a later unit, so only the current step may use this unit.
fn step_target(world: &mut World, index: usize) -> (u32, UnitRef, UnitTurn) {
    let id = world.update_order.ids().get(index).copied().unwrap_or(u32::MAX);
    let handle = world.unit_ids.resolve(id, crate::units::ffi::UnitLookup::Live);
    let unit = UnitRef { handle, id: world.units().id_of_handle(handle) };
    let turn = match unit.id.and_then(|id| world.units().get(id)) {
        Some(row) if !row.complex.mIsDisabled => UnitTurn::Ai,
        Some(_) => UnitTurn::Class(super::uck_kinds::ClassUpdate::for_unit(world, unit)),
        None => UnitTurn::Class(None),
    };
    (id, unit, turn)
}

/// The whole turn of a fish that only swims in its circle: the turn of its orbitals and the time its idle command
/// waits for. Its command checks nothing, so no other unit, draw or output is involved. Fish take a fifth of all unit turns.
///
/// Any other unit is left alone and takes the full turn, and the answer is false. That includes a fish that is
/// attacked, dead or off the map, has a goal, or has given some of its food. `physics_replay.rs` compares both turns.
pub(super) fn swim(world: &mut World, unit: UnitRef) -> bool {
    let Some(row) = unit.get_in(world.units()) else { return false };
    let Some(class) = row.unit.mUnitClass.and_then(|class| world.class(class)) else { return false };
    let fish = class.fields.mCategory == EEUnitCategory::kUnitCategoryNaval as u32
        && class.fields.mUnitType == ee_data::known::unit::RES_FISH as u32;
    if !fish {
        return false;
    }
    let state = &row.complex;
    let undisturbed = row.unit.mHitPoints > 0
        && row.unit.mResourceAmount == class.fields.mResourceAmount
        && row.rts.mTileX != super::update::OFF_MAP
        && !row.rts.mIsQueuedForDelete
        && !state.mIsDisabled
        && state.mNumAttackers == 0
        && state.mGoalState.is_none();
    if !undisturbed || !super::script::idles_without_checks(world, state.mCommand) {
        return false;
    }
    let time = world.game_time_ms();
    if state.mNextTriggerTime >= time {
        let next = time.wrapping_add(super::ai::IDLE_TRIGGER_DELAY);
        super::eu_more::record::UnitEdit::NextTriggerTime(next).apply_in(world, unit);
    }
    super::uc_body::UnitEdit::AdvanceOrbitals.apply_in(world, unit);
    true
}

/// The player sweep supplies the first borrow after its last callback. Only
/// the remaining count crosses a unit callback, never a cached handle.
#[derive(Default)]
pub(super) struct UnitSweep {
    remaining: Option<usize>,
}

impl UnitSweep {
    pub(super) fn finished(&self) -> bool {
        self.remaining == Some(0)
    }

    pub(super) fn next(&mut self, world: &mut World) -> Option<(u32, UnitRef, UnitTurn)> {
        let remaining = self.remaining.get_or_insert_with(|| world.update_order.len());
        *remaining = remaining.checked_sub(1)?;
        Some(step_target(world, *remaining))
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn scheduled_units_resolve_after_player_updates_and_each_step() {
        let owner = crate::world::game_hooks::TestOwner(std::sync::Mutex::new(World::new()));
        let [a, b, replacement] = [1, 2, 3].map(UnitHandle::fixture);
        let first = 0xf1000001;
        let second = 0xf1000002;
        {
            let mut world = owner.0.lock().unwrap();
            world.unit_ids.register(first, a);
            world.unit_ids.register(second, b);
            world.update_order.reset(&[first]);
            world.collision_settings.set_unit(1);
            begin_unit_tick(&mut world);
        }
        let mut seen = Vec::new();
        owner.0.try_lock().unwrap().update_order.reset(&[first, second]);
        let mut sweep = UnitSweep::default();
        while !sweep.finished() {
            let (id, unit, _) = sweep.next(&mut owner.0.try_lock().unwrap()).unwrap();
            seen.push((id, unit.handle));
            if id == second {
                let mut world = owner.0.try_lock().unwrap();
                world.unit_ids.register(first, replacement);
                world.update_order.reset(&[first, second, 0xf1000003]);
            }
        }
        let mut world = owner.0.into_inner().unwrap();
        assert_eq!(world.collision_period, 1);
        begin_unit_tick(&mut world);
        // Growth is deferred for this sweep, then counted at the start of the next tick.
        assert_eq!(world.collision_period, 3);
        assert_eq!(seen, [(second, Some(b)), (first, Some(replacement))]);
    }

    #[test]
    fn the_period_is_the_ceiling_at_least_one() {
        assert_eq!(collision_period(0, 2000), 1);
        assert_eq!(collision_period(1, 2000), 1);
        assert_eq!(collision_period(2000, 2000), 1);
        assert_eq!(collision_period(2001, 2000), 2);
        assert_eq!(collision_period(3000, 2000), 2);
        assert_eq!(collision_period(5000, 2000), 3);
        assert_eq!(collision_period(10, 4), 3);
        // a unit of 0 (the toggle's off): an infinite quotient, the conversion's indefinite value, then 0 + 1
        assert_eq!(collision_period(10, 0), 0x8000_0001);
    }

    #[test]
    fn units_last_first() {
        let mut w = World::new();
        w.update_order.reset(&[11, 12, 13]);
        begin_unit_tick(&mut w);
        assert_eq!(w.tick_count(), 1);
        let mut sweep = UnitSweep::default();
        let mut seen = Vec::new();
        while let Some((id, _, _)) = sweep.next(&mut w) {
            seen.push(id);
        }
        assert!(sweep.finished());
        assert_eq!(seen, [13, 12, 11]);
    }
}
