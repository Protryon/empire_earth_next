//! The smallest leaves of a unit's per-tick step (RUST_PLAN R5b.4 leaf 6, "the next three rounds" 1): the
//! countdowns a class's `Update` runs every tick (`EEComplexUnit::UpdateReloadTimer`, `UpdateTargetSearchTimer`,
//! `UpdateHealSearchTimer`, the rotting countdowns `UpdateRottingAwayTime` and `UpdateResourcesRotting`),
//! `EEUnitClass::RegeneratePower` and `UpdateCamouflageTimer`'s arithmetic (the timers as a decision whose events the
//! C++ applies: the mini map moves, the cloak chain's setters, the writes; the cloak fade).
//!
//! Each leaf takes the unit's members and returns what its caller writes back.
//!
//! Determinism (RUST_PLAN 2.1): the C++ `long` arithmetic as wrapping `i64` (the values are game milliseconds, far
//! from either width's limit, so 32 and 64-bit `long` agree); the heal timer's one `f32` subtraction and division in
//! the C++ order; no random draw.

pub(crate) use super::cu_records::FinalRelease;
use super::rec::UnitRef;
use crate::ids::{UnitHandle, UnitHandleKey};

/// `UpdateReloadTimer` / `UpdateTargetSearchTimer`: a timer above 0 counted down by the tick, not below 0; `None`
/// when it is not above 0 (the C++ returns without a write).
pub fn countdown(timer: i64, tick_ms: i64) -> Option<i64> {
    if timer <= 0 {
        return None;
    }
    Some(timer.wrapping_sub(tick_ms).max(0))
}

/// `UpdateHealSearchTimer`: seconds, counted down by `tick_time / 1000` (the tick in milliseconds as a float), not
/// below 0; `None` when it is not above 0 (NaN included, as the C++'s `!(v > 0)`).
pub fn heal_countdown(timer: f32, tick_time: f32) -> Option<f32> {
    // the C++'s `!(theValue > 0.0f)`: a NaN returns too
    if timer.partial_cmp(&0.0) != Some(std::cmp::Ordering::Greater) {
        return None;
    }
    let value = timer - tick_time / 1000.0f32;
    Some(if value < 0.0 { 0.0 } else { value })
}

/// The rotting countdown of a class's `Update` (`kActionUnitRotting`): the time left minus the tick, not below 0
/// (always written).
pub fn rot_countdown(time: i64, tick_ms: i64) -> i64 {
    time.wrapping_sub(tick_ms).max(0)
}

/// What `RegeneratePower` reads besides the unit's members: the unit's stats (`mStats->mPowerRegeneration`,
/// `->mPower`), the world's cinematic flag, the rules' interval and the tick.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct EeUnitsPowerIn {
    pub regeneration: i64,
    pub max_power: i64,
    pub in_cinematic: u8,
    pub interval: i64,
    pub tick_ms: i64,
}

/// What `RegeneratePower` writes: `write` 0 when it returns early (nothing written); else the power regeneration
/// timer, and the power when `set_power` is 1 (the timer ran out).
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct EeUnitsPowerOut {
    pub write: u8,
    pub set_power: u8,
    pub power: i64,
    pub regen_timer: i64,
}

/// The members `RegeneratePower` reads: the unit's power and regeneration timer, and whether it is a land building
/// still to be built.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct EeUnitsPowerUnit {
    pub power: i64,
    pub regen_timer: i64,
    pub unbuilt: bool,
}

/// `EEUnitClass::RegeneratePower`.
pub fn regenerate_power(r: &EeUnitsPowerUnit, inp: &EeUnitsPowerIn) -> EeUnitsPowerOut {
    let mut out = EeUnitsPowerOut::default();
    if inp.regeneration <= 0 || inp.in_cinematic != 0 || r.unbuilt {
        return out;
    }
    out.write = 1;
    let mut remaining = r.regen_timer.wrapping_sub(inp.tick_ms);
    if remaining <= 0 {
        let mut value = inp.regeneration.wrapping_add(r.power);
        if value > inp.max_power {
            value = inp.max_power;
        }
        out.set_power = 1;
        out.power = value;
        remaining = inp.interval;
    }
    out.regen_timer = remaining;
    out
}

/// Commands name live units by registry ID. Resolve them under the same
/// borrow as the step so an action cannot race replacement of the mapping.
pub(crate) enum StepUnit {
    Handle(Option<UnitHandle>),
    /// A simple unit or building may hold a separate complex record.
    ComplexOf(Option<UnitHandle>),
    Live(u32),
    /// Saved effects reference the player's hash bucket, not the live registry.
    Saved(u32),
    SavedComplex(u32),
    /// After an effect, resolve only the original generation. A stale key yields no unit.
    Retained(crate::ids::UnitId),
}

impl<H: UnitHandleKey> From<H> for StepUnit {
    fn from(handle: H) -> Self {
        Self::Handle(handle.key())
    }
}

/// Unit identity and the world it is in belong to one transaction.
/// A step must finish before any gameplay callbacks can run.
pub(crate) struct UnitStep<'w> {
    pub world: &'w mut crate::World,
    pub handle: Option<UnitHandle>,
    pub key: Option<crate::ids::UnitId>,
    pub id: u32,
    pub capture: bool,
}

impl<'w> UnitStep<'w> {
    pub(super) fn new(world: &'w mut crate::World, unit: impl Into<UnitRef>, capture: bool) -> Self {
        let unit = unit.into();
        let row = unit.id_in(world.units()).and_then(|id| Some((id, world.units().get(id)?)));
        let id = row.map_or(0, |(_, u)| u.rts.mUnitID);
        let key = row.map(|(key, _)| key);
        Self { world, handle: UnitHandle::from_u64(unit.handle), key, id, capture }
    }

    /// The step of a unit named by its handle, or resolved earlier in its update. A resolved unit that has gone
    /// since keeps its handle and has no key.
    pub(crate) fn for_tick(world: &'w mut crate::World, unit: impl Into<UnitRef>) -> Self {
        let capture = world.shared.recording.active();
        Self::new(world, unit, capture)
    }

    /// This step's unit for a later phase, or for a query under the same borrow.
    pub(crate) fn unit(&self) -> UnitRef {
        UnitRef { handle: UnitHandle::opt_u64(self.handle), id: self.key }
    }

    pub(crate) fn retained(world: &'w mut crate::World, key: crate::ids::UnitId) -> Self {
        let capture = world.shared.recording.active();
        let row = world.units().get(key);
        let (handle, id) = row.map_or((None, 0), |u| (u.key(), u.rts.mUnitID));
        let key = row.map(|_| key);
        Self { world, handle, key, id, capture }
    }

    /// Resolve a live, saved or retained identity in the caller's current edit.
    pub(crate) fn resolve(world: &'w mut crate::World, unit: impl Into<StepUnit>) -> Self {
        let handle = match unit.into() {
            StepUnit::Retained(key) => return Self::retained(world, key),
            StepUnit::Handle(handle) => handle,
            StepUnit::ComplexOf(handle) => super::rec::complex_of(world, handle),
            StepUnit::Saved(id) => UnitHandle::from_u64(super::uu_cases::saved_order_unit(world, id)),
            StepUnit::SavedComplex(id) => {
                use super::unit_queries::{SavedComplex, UnitAddress};
                UnitHandle::from_u64(SavedComplex(id).handle(world))
            }
            StepUnit::Live(id) => UnitHandle::from_raw(super::ffi::UnitLookup::Live.resolve_in(world, id)),
        };
        Self::for_tick(world, handle)
    }

    #[cfg(test)]
    pub(super) fn live<R>(handle: impl Into<UnitRef>, apply: impl FnOnce(UnitStep<'_>) -> R) -> R {
        crate::world::game_hooks::with_world_mut(|world| apply(UnitStep::for_tick(world, handle)))
    }
}

// ---- the eleventh round: the rotting countdowns, the camouflage timers, the cloak fade

/// The resources' rotting (`kActionResourcesRotting`): the time plus the tick; past 4 s the resource amount loses one
/// per whole 4 s (not below 0) and the time keeps the rest. Returns the time and, past 4 s, the amount.
pub fn resources_rot(time: i64, amount: i64, tick_ms: i64) -> (i64, Option<i64>) {
    let mut t = time.wrapping_add(tick_ms);
    let mut a = None;
    if t > 4000 {
        let mut v = amount.wrapping_sub(t / 4000);
        if v < 0 {
            v = 0;
        }
        a = Some(v);
        t %= 4000;
    }
    (t, a)
}

/// Changes applied in sequence. The minimap visibility check happens when
/// the event runs, so it sees any earlier changes to the cloak chains.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum CamouflageEvent {
    MapVisible(bool),
    Cloakable(bool),
    Cloaked(bool),
    Camouflaged(bool),
    Timer(u32),
    SecondTimer(u32),
}

impl CamouflageEvent {
    /// Original USTM capture words. Only a timer writes a second word.
    pub(crate) fn note_words(self) -> (u32, Option<u32>) {
        match self {
            Self::MapVisible(show) => (if show { 1 } else { 2 }, None),
            Self::Cloakable(on) => (3 + u32::from(on), None),
            Self::Cloaked(on) => (5 + u32::from(on), None),
            Self::Camouflaged(on) => (7 + u32::from(on), None),
            Self::Timer(value) => (9, Some(value)),
            Self::SecondTimer(value) => (10, Some(value)),
        }
    }
}

/// The original's `long theTime = <unsigned long> - gPhysics->mTickTimeMs` in the Windows build's 32-bit `long`s
/// (the unsigned difference, read signed).
fn left(timer: u32, tick_ms: i64) -> i32 {
    timer.wrapping_sub(tick_ms as u32) as i32
}

/// The losing of the camouflage without vital buildings (both blocks' first branch).
fn drop_camouflage(out: &mut Vec<CamouflageEvent>) {
    out.push(CamouflageEvent::MapVisible(true));
    out.push(CamouflageEvent::Cloakable(false));
    out.push(CamouflageEvent::Cloaked(false));
    out.push(CamouflageEvent::Timer(0));
    out.push(CamouflageEvent::SecondTimer(0));
}

/// `EEUnitClass::UpdateCamouflageTimer`'s timers (0x63978b's first part): the camouflage timer (its top bit the
/// camouflaged flag) counts down to the unit's camouflage, the second timer (`mU32C`) to its end; a player without
/// vital buildings loses both. `no_vital`: `mNumVitalBuildings < 1` (no event changes it). Returns the events in the
/// C++'s statement order.
pub fn camouflage(timer: u32, second: u32, no_vital: bool, tick_ms: i64) -> Vec<CamouflageEvent> {
    let mut out = Vec::new();
    let mut second = second;
    let remaining = timer & 0x7fff_ffff;
    if remaining > 0 {
        if no_vital {
            drop_camouflage(&mut out);
            second = 0;
        } else {
            let t = left(remaining, tick_ms);
            if t > 0 {
                out.push(CamouflageEvent::Timer(t as u32));
                out.push(CamouflageEvent::Camouflaged(false));
            } else {
                out.push(CamouflageEvent::Timer(0));
                out.push(CamouflageEvent::Camouflaged(true));
                out.push(CamouflageEvent::Cloakable(true));
                out.push(CamouflageEvent::Cloaked(true));
                out.push(CamouflageEvent::SecondTimer(0));
                out.push(CamouflageEvent::MapVisible(false));
                second = 0;
            }
        }
    }
    if second > 0 {
        if no_vital {
            drop_camouflage(&mut out);
        } else {
            let t = left(second, tick_ms);
            if t > 0 {
                out.push(CamouflageEvent::SecondTimer(t as u32));
            } else {
                out.push(CamouflageEvent::MapVisible(true));
                out.push(CamouflageEvent::SecondTimer(0));
                out.push(CamouflageEvent::Cloakable(false));
                out.push(CamouflageEvent::Cloaked(false));
            }
        }
    }
    out
}

/// `kCloakFadeMaxOpacity`, `kCloakFadeMinOpacity`, `kCloakFadeTime` (EEUnitClass.cpp 0x447ad4, 0x447ad8, 0x447ad0).
const CLOAK_FADE_MAX: f32 = 1.0;
const CLOAK_FADE_MIN: f32 = 0.6;
const CLOAK_FADE_TIME: f32 = 750.0;

/// `EEUnitClass::UpdateCamouflageTimer`'s cloak opacity (after `UpdateCloakDetection`): toward the maximum when not
/// cloaked, toward the minimum when cloaked, by `tick * range * rate` in the C++'s order; a powered capitol of the
/// local player's side with the cloaking calamity (`pulse`, the C++'s test) pulses with the game time instead.
#[allow(clippy::assign_op_pattern)] // the C++'s statements as written (`o = x + o`)
pub fn cloak_fade(opacity: f32, cloaked: bool, tick_time: f32, pulse: bool, game_time: i64) -> f32 {
    // the statics sCloakFadeRate (1 / kCloakFadeTime) and sCloakFadeOpacityRange (max - min), f32 as in the C++
    let rate = 1.0f32 / CLOAK_FADE_TIME;
    let range = CLOAK_FADE_MAX - CLOAK_FADE_MIN;
    let mut o = opacity;
    if !cloaked {
        if o < CLOAK_FADE_MAX {
            o = tick_time * range * rate + o;
        }
        if o > CLOAK_FADE_MAX {
            o = CLOAK_FADE_MAX;
        }
    } else {
        if o > CLOAK_FADE_MIN {
            o = o - tick_time * range * rate;
        }
        if o < CLOAK_FADE_MIN {
            o = CLOAK_FADE_MIN;
        }
    }
    if pulse {
        let mut t = game_time % 2000;
        if t >= 1000 {
            t = 1999 - t;
        }
        o = t as f32 * 0.000_333_333_33f32 + 0.2f32;
    }
    o
}

#[cfg(test)]
mod round11_tests {
    use super::*;

    #[test]
    fn resources_rot_by_whole_four_seconds() {
        assert_eq!(resources_rot(0, 50, 125), (125, None));
        assert_eq!(resources_rot(3875, 50, 125), (4000, None));
        assert_eq!(resources_rot(3900, 50, 125), (25, Some(49)));
        assert_eq!(resources_rot(8000, 50, 125), (125, Some(48)));
        assert_eq!(resources_rot(3900, 0, 125), (25, Some(0)));
    }

    fn codes(v: &[CamouflageEvent]) -> Vec<(u32, u32)> {
        v.iter()
            .map(|e| {
                let (code, value) = e.note_words();
                (code, value.unwrap_or_default())
            })
            .collect()
    }

    #[test]
    fn camouflage_counts_down_then_cloaks() {
        assert!(camouflage(0, 0, false, 125).is_empty());
        // the camouflaged bit alone is no time
        assert!(camouflage(0x8000_0000, 0, true, 125).is_empty());
        assert_eq!(codes(&camouflage(1000, 0, false, 125)), vec![(9, 875), (7, 0)]);
        assert_eq!(codes(&camouflage(0x8000_0000 | 1000, 0, false, 125)), vec![(9, 875), (7, 0)]);
        // ran out: camouflaged, cloaked, the second timer cleared, hidden from the mini map
        assert_eq!(codes(&camouflage(125, 500, false, 125)), vec![(9, 0), (8, 0), (4, 0), (6, 0), (10, 0), (2, 0)]);
    }

    #[test]
    fn camouflage_is_lost_without_vital_buildings() {
        assert_eq!(codes(&camouflage(1000, 0, true, 125)), vec![(1, 0), (3, 0), (5, 0), (9, 0), (10, 0)]);
        // both timers: the first block clears the second, so the second block does nothing
        assert_eq!(codes(&camouflage(1000, 700, true, 125)), vec![(1, 0), (3, 0), (5, 0), (9, 0), (10, 0)]);
        assert_eq!(codes(&camouflage(0, 700, true, 125)), vec![(1, 0), (3, 0), (5, 0), (9, 0), (10, 0)]);
    }

    #[test]
    fn the_second_timer_ends_the_cloak() {
        assert_eq!(codes(&camouflage(0, 700, false, 125)), vec![(10, 575)]);
        assert_eq!(codes(&camouflage(0, 100, false, 125)), vec![(1, 0), (10, 0), (3, 0), (5, 0)]);
        // a second timer past 2^31 reads negative in the 32-bit long: it ends
        assert_eq!(codes(&camouflage(0, 0x9000_0000, false, 125)), vec![(1, 0), (10, 0), (3, 0), (5, 0)]);
    }

    #[test]
    fn the_cloak_fades_in_the_cs_float_order() {
        let rate = 1.0f32 / 750.0f32;
        let range = 1.0f32 - 0.6f32;
        let want = 125.0f32 * range * rate + 0.7f32;
        assert_eq!(cloak_fade(0.7, false, 125.0, false, 0).to_bits(), want.to_bits());
        assert_eq!(cloak_fade(0.99, false, 125.0, false, 0), 1.0);
        let want = 0.9f32 - 125.0f32 * range * rate;
        assert_eq!(cloak_fade(0.9, true, 125.0, false, 0).to_bits(), want.to_bits());
        assert_eq!(cloak_fade(0.61, true, 125.0, false, 0), 0.6);
        // the capitol's pulse: a triangle over 2 s
        assert_eq!(
            cloak_fade(0.7, true, 125.0, true, 4500).to_bits(),
            (500.0f32 * 0.000_333_333_33f32 + 0.2).to_bits()
        );
        assert_eq!(
            cloak_fade(0.7, true, 125.0, true, 5500).to_bits(),
            (499.0f32 * 0.000_333_333_33f32 + 0.2).to_bits()
        );
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn countdowns_stop_at_zero_and_skip_idle_timers() {
        assert_eq!(countdown(0, 125), None);
        assert_eq!(countdown(-5, 125), None);
        assert_eq!(countdown(1000, 125), Some(875));
        assert_eq!(countdown(100, 125), Some(0));
        assert_eq!(countdown(125, 125), Some(0));
        assert_eq!(rot_countdown(0, 125), 0);
        assert_eq!(rot_countdown(300, 125), 175);
        assert_eq!(rot_countdown(-7, 125), 0);
    }

    #[test]
    fn the_heal_timer_counts_seconds_in_the_cs_float_order() {
        assert_eq!(heal_countdown(0.0, 125.0), None);
        assert_eq!(heal_countdown(-0.0, 125.0), None);
        assert_eq!(heal_countdown(f32::NAN, 125.0), None);
        // 2.0 - 125/1000 in f32: the division first, then the subtraction
        let want = 2.0f32 - 125.0f32 / 1000.0f32;
        assert_eq!(heal_countdown(2.0, 125.0).unwrap().to_bits(), want.to_bits());
        assert_eq!(heal_countdown(0.1, 125.0), Some(0.0));
        // a tick that is not a whole millisecond (mTickTime is a float)
        let want = 0.7f32 - 124.99f32 / 1000.0f32;
        assert_eq!(heal_countdown(0.7, 124.99).unwrap().to_bits(), want.to_bits());
    }

    fn unit(power: i64, regen_timer: i64) -> EeUnitsPowerUnit {
        EeUnitsPowerUnit { power, regen_timer, unbuilt: false }
    }

    #[test]
    fn regenerate_power_follows_the_originals_branches() {
        let inp = EeUnitsPowerIn { regeneration: 5, max_power: 100, in_cinematic: 0, interval: 5000, tick_ms: 125 };
        // the timer runs
        let o = regenerate_power(&unit(40, 1000), &inp);
        assert_eq!((o.write, o.set_power, o.regen_timer), (1, 0, 875));
        // it runs out: the power up by the rate, the timer back to the interval
        let o = regenerate_power(&unit(40, 125), &inp);
        assert_eq!((o.write, o.set_power, o.power, o.regen_timer), (1, 1, 45, 5000));
        // capped at the maximum (even from above it)
        let o = regenerate_power(&unit(98, 0), &inp);
        assert_eq!((o.set_power, o.power), (1, 100));
        let o = regenerate_power(&unit(130, -50), &inp);
        assert_eq!((o.set_power, o.power), (1, 100));
        // no regeneration, a cinematic, an unbuilt land building: nothing written
        let none = EeUnitsPowerOut::default();
        assert_eq!(regenerate_power(&unit(40, 1000), &EeUnitsPowerIn { regeneration: 0, ..inp }), none);
        assert_eq!(regenerate_power(&unit(40, 1000), &EeUnitsPowerIn { in_cinematic: 1, ..inp }), none);
        let site = EeUnitsPowerUnit { unbuilt: true, ..unit(40, 1000) };
        assert_eq!(regenerate_power(&site, &inp), none);
    }

    #[test]
    fn a_saved_walker_requires_standalone_admission_and_the_current_player_bucket() {
        use crate::ids::{PlayerId, SavedUnitId};
        let mut world = crate::World::new();
        let player = PlayerId::new(1).unwrap();
        let saved = SavedUnitId::from_parts(player, 17).raw();
        let mut unit = Box::new(crate::world::Unit::new(true));
        unit.rts.mUnitID = saved;
        unit.rts.mPlayer = Some(player);
        let (key, handle) = world.units_mut().insert(unit, false);
        let mut seat = Box::new(crate::world::Player::new());
        let slot = saved as usize & 127;
        seat.buckets[slot].first = handle as usize;
        seat.buckets[slot].count = 1;
        world.set_player(player, seat);
        let walker = || StepUnit::Saved(saved);
        {
            let step = UnitStep::resolve(&mut world, walker());

            assert!(step.key.is_none());
            step.world.set_standalone_rate(16, 1.);
        }
        {
            let step = UnitStep::resolve(&mut world, walker());

            assert!(step.key.is_none());
            step.world.install_map(Box::new(crate::world::Map::new(1.)));
        }
        {
            let step = UnitStep::resolve(&mut world, walker());

            assert_eq!(step.key, Some(key));
            step.world.player_mut(player).unwrap().buckets[slot].count = 0;
        }
        assert!(UnitStep::resolve(&mut world, walker()).key.is_none());
    }

    #[test]
    fn saved_effect_cannot_retain_a_live_id_outside_the_player_bucket() {
        let mut world = crate::World::new();
        let (key, handle) = world.units_mut().insert(Box::new(crate::world::Unit::new(false)), false);
        world.unit_ids.register(10, handle as usize);
        let holders = world.units().holders(key);
        {
            let mut step = UnitStep::resolve(&mut world, StepUnit::Saved(10));

            assert_eq!(step.handle, None);
            assert_eq!(step.retain(), None);
            assert_eq!(step.world.units().holders(key), holders);
        }
        assert_eq!(UnitStep::resolve(&mut world, StepUnit::SavedComplex(10)).handle, None);
        assert_eq!(UnitStep::resolve(&mut world, StepUnit::Live(10)).key, Some(key));
    }

    #[test]
    fn a_mine_step_follows_the_complex_link_and_rejects_a_retired_target() {
        let mut world = crate::World::new();
        let (key, handle) = world.units_mut().insert(Box::new(crate::world::Unit::new(true)), true);
        let mut site = Box::new(crate::world::Unit::new(false));
        site.unit.mComplexUnit = Some(key);
        let (_, mine) = world.units_mut().insert(site, false);
        {
            let step = UnitStep::resolve(&mut world, StepUnit::ComplexOf(UnitHandle::from_u64(mine)));

            assert_eq!((step.key, step.handle), (Some(key), crate::ids::UnitHandle::from_u64(handle)));
            step.world.units_mut().remove(key).unwrap();
        }
        assert_eq!(UnitStep::resolve(&mut world, StepUnit::ComplexOf(UnitHandle::from_u64(mine))).handle, None);
    }

    #[test]
    fn a_retained_generation_never_rebinds_to_a_reused_slot() {
        let mut world = crate::World::new();
        let mut unit = Box::new(crate::world::Unit::new(true));
        unit.rts.mUnitID = 71;
        let key = world.units_mut().insert(unit, false).0;
        {
            let step = UnitStep::resolve(&mut world, StepUnit::Retained(key));

            assert_eq!((step.key, step.id), (Some(key), 71));
            step.world.units_mut().remove(key).unwrap();
            step.world.units_mut().insert(Box::new(crate::world::Unit::new(true)), false);
        }
        {
            let step = UnitStep::resolve(&mut world, StepUnit::Retained(key));

            assert_eq!((step.key, step.handle, step.id), (None, None, 0));
        }
    }

    #[test]
    fn borrowed_unit_step_isolates_two_worlds_with_identical_unit_slots() {
        let make_world = |unit_id: u32, initial_power: i32| {
            let mut world = crate::World::new();
            let mut u = Box::new(crate::world::Unit::new(true));
            u.rts.mObjectKind.mValue = crate::units::kinds::EE_OBJECT_COMPLEX_UNIT;
            u.rts.mUnitID = unit_id;
            u.complex.mPower = initial_power;
            let (uid, handle) = world.units_mut().insert(u, true);
            (world, uid, handle)
        };

        let global_units_before = crate::world::game_hooks::with_world(|w| w.units().len());
        let (mut world_a, uid_a, handle_a) = make_world(0x1001, 10);
        let (mut world_b, uid_b, handle_b) = make_world(0x2002, 20);
        assert_eq!(uid_a, uid_b);

        let seen_a = {
            let step = UnitStep::resolve(&mut world_a, handle_a);

            assert_eq!(step.key, Some(uid_a));
            assert_eq!(step.id, 0x1001);
            step.world.units_mut().get_mut(uid_a).unwrap().complex.mPower = 111;
            step.id
        };
        let seen_b = {
            let step = UnitStep::resolve(&mut world_b, handle_b);

            assert_eq!(step.key, Some(uid_b));
            assert_eq!(step.id, 0x2002);
            step.world.units_mut().get_mut(uid_b).unwrap().complex.mPower = 222;
            step.id
        };
        assert_eq!((seen_a, seen_b), (0x1001, 0x2002));

        let power_a = world_a.units().get(uid_a).unwrap().complex.mPower;
        let power_b = world_b.units().get(uid_b).unwrap().complex.mPower;
        assert_eq!(power_a, 111);
        assert_eq!(power_b, 222);

        let global_units_after = crate::world::game_hooks::with_world(|w| {
            assert!(w.units().get_by_handle(handle_a).is_none());
            assert!(w.units().get_by_handle(handle_b).is_none());
            w.units().len()
        });
        assert_eq!(global_units_before, global_units_after);
    }
}
