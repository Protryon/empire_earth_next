//! `EEPhysics`' saved state as a Rust record with its Load and Save (RUST_PLAN R5b.4, the twenty-eighth round): the
//! block `mCurrentTick` (+0x080 in the original) .. `mResourceTimerPending` (+0x0e8), the clocks, tick counters,
//! timing averages and the civilization timer's flags, is [`EeUnitsPhysicsSaved`], which the C++ class derives from
//! (`class EEPhysics : public RTSPhysics, public EeUnitsPhysicsSaved`, ee/EEPhysics.h): the members keep their names,
//! C++ types and order. `EEPhysics::Load` (two era bodies, the 0.206 game-over flag and the 0.250 resource timer) and
//! `Save` are [`load`] and [`save`] over the stream and the RTS seed, speed and counters.

#![allow(non_snake_case)]

use crate::netmsg::bodies::DaylightCommand;
use crate::units::save_prim::SaveIo;
use std::sync::{
    atomic::{AtomicBool, AtomicU32, AtomicU64, Ordering},
    Arc,
};

#[path = "clock_checkpoint.rs"]
mod checkpoint;

/// `EEPhysics`' plain members (ee/EEPhysics.h), in the class's order.
#[repr(C)]
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct EeUnitsPhysicsSaved {
    pub mCurrentTick: u32,
    pub mF84: f32,
    pub mTicksPerGameSecond: f32,
    pub mTickSeconds: f32,
    pub mTimeOfDayStep: f32,
    pub mGameClock: f32,
    pub mTickTime: f32,
    pub mAreaEffectsClock: f32,
    pub mShiftModeClock: f32,
    pub mTickTimeMs: i32,
    pub mTickStartTime: i32,
    pub mPreviousTickStartTime: i32,
    pub mTickRandom: i32,
    pub mNumTicksDone: u32,
    pub mTicksToProcess: u32,
    pub mTickGapSum: u32,
    pub mTickGapCount: u32,
    pub mTickWorkSum: u32,
    pub mTickWorkCount: u32,
    /// untouched by the constructor, its init and Load/Save
    pub mAutoSaveClock: i32,
    pub mGameTime: i32,
    pub mLD4: i32,
    pub mAveragePhysicsUpdateTime: i32,
    pub mAverageTimeBetweenPhysicsTicks: i32,
    pub mTimeOfDayRuns: bool,
    pub mGameStarted: bool,
    pub mBE2: bool,
    pub mCivTimerRuns: bool,
    pub mCivTimerFirstWarning: bool,
    pub mCivTimerSecondWarning: bool,
    pub mGameOver: bool,
    pub mBE7: bool,
    pub mResourceTimerPending: bool,
}

/// Read-only completion stamp for unit capture. A note can end during a
/// callback or after its world has gone away. Keep only its last visible
/// step, never the saved state or a route back to the session.
#[derive(Default)]
pub(crate) struct CaptureStep(Arc<AtomicU32>);

impl CaptureStep {
    pub(super) fn sample(&self) -> u32 {
        self.0.load(Ordering::Acquire)
    }
}

/// A reader is scoped to the worker it was issued for. Retaining a view
/// or effect manager must not keep that worker alive or allow edits.
#[derive(Debug, Clone)]
pub struct ClockObservation(std::sync::Weak<SessionClock>);

impl ClockObservation {
    pub(crate) fn new(clock: &Arc<SessionClock>) -> Self {
        Self(Arc::downgrade(clock))
    }

    #[cfg(not(test))]
    pub(crate) fn same_source(&self, other: &Self) -> bool {
        self.0.ptr_eq(&other.0)
    }

    /// Which session this observes. The allocation stays reserved while an observation exists.
    pub(crate) fn session(&self) -> usize {
        self.0.as_ptr() as usize
    }

    pub(crate) fn observes(&self, clock: &SessionClock) -> bool {
        std::ptr::eq(self.0.as_ptr(), clock)
    }

    /// Header readers see only the published interval.
    pub(crate) fn snapshot(&self) -> Option<EeUnitsPhysicsSaved> {
        self.0.upgrade()?.snapshot()
    }

    /// Effects can be constructed during loading before the header goes
    /// live. Only the timing fields are copied, with no clock handle.
    pub fn effect_tick(&self) -> Option<crate::world::effect_store::EffectTick> {
        Some(self.0.upgrade()?.effect_tick())
    }
}

/// Native worker timer interval, saved separately from simulation time.
/// Keeping the original floating-point bits avoids rounding to whole milliseconds.
#[derive(Debug)]
struct TimerSeconds(AtomicU32);

impl Default for TimerSeconds {
    fn default() -> Self {
        Self(AtomicU32::new(1.0f32.to_bits()))
    }
}

/// Last committed timing for readers outside the simulation borrow.
/// Registration precedes worker construction. Publication lasts until the
/// worker has drained its messages, including the final shutdown tick.
#[derive(Debug, Default)]
pub struct SessionClock {
    timer_seconds: TimerSeconds,
    // Milliseconds supplied by the game for UI sound throttling and media retirement.
    // This is not physics time and does not enter the save record.
    presentation_ms: AtomicU32,
    // Input has its own sequence so submission can never wait on a frame.
    daylight: AtomicU64,
    observation: arc_swap::ArcSwap<ClockState>,
    /// A game's worker is registered and running.
    published: AtomicBool,
    capture_step: Arc<AtomicU32>,
}

// A snap starts a new generation, discarding prior toggles. Only the low
// bit changes between snaps. A consumed cursor belongs to its World and
// travels with each observation. A reader never clears another reader's input.
const TOGGLED: u64 = 1;

#[derive(Clone, Copy, Debug, Default)]
pub(crate) struct ClockState {
    live: bool,
    daylight_cursor: u64,
    saved: EeUnitsPhysicsSaved,
    // The save stores the resulting tick length, which cannot reproduce
    // the original multiplier exactly. Standalone restores supply it again.
    standalone_speed: Option<f32>,
}

impl ClockState {
    fn apply_pending_daylight(&mut self, incoming: u64) {
        let changed = incoming ^ self.daylight_cursor;
        if changed & !TOGGLED != 0 {
            self.saved.mTimeOfDayRuns = incoming & TOGGLED != 0;
        } else if changed != 0 {
            self.saved.mTimeOfDayRuns = !self.saved.mTimeOfDayRuns;
        }
        self.daylight_cursor = incoming;
    }

    fn configure_rate(&mut self, ticks_per_second: u32, speed: f32, standalone: bool) {
        if standalone || self.standalone_speed.is_some() {
            self.standalone_speed = Some(speed);
        }
        self.saved.configure_rate(ticks_per_second, speed);
    }

    fn change_cinematic_speed(&mut self, admitted: Option<u32>, previous: f32, next: f32) -> Result<(), ()> {
        let rate = admitted.unwrap_or_else(|| self.saved.restored_tick_rate(previous));
        if rate == 0 {
            return Err(());
        }
        self.configure_rate(rate, next, false);
        Ok(())
    }

    fn simulation_snapshot(&self) -> Option<&EeUnitsPhysicsSaved> {
        (self.live || self.standalone_speed.is_some()).then_some(&self.saved)
    }
}

impl crate::world::view::ArenaView<'_> {
    /// [`WorldView::physics`](crate::world::WorldView::physics) with the World at hand, which answers for its own
    /// clock without the publication.
    pub fn physics(&self) -> Option<EeUnitsPhysicsSaved> {
        let world = self.world();
        if self.observes_clock(&world.shared.clock) {
            world.live_timing().map(|_| world.saved_physics())
        } else {
            self.header().physics()
        }
    }

    /// One timing field, 0 without a live clock. The waiting daylight input changes none of them.
    fn timing_field(&self, field: impl Fn(&EeUnitsPhysicsSaved) -> i32) -> i64 {
        let world = self.world();
        if self.observes_clock(&world.shared.clock) {
            world.live_timing().map_or(0, |p| field(p).into())
        } else {
            self.header().physics().map_or(0, |p| field(&p).into())
        }
    }

    pub fn game_time(&self) -> i64 {
        self.timing_field(|p| p.mGameTime)
    }

    pub fn tick_ms(&self) -> i64 {
        self.timing_field(|p| p.mTickTimeMs)
    }
}

impl SessionClock {
    /// Wall-clock seconds between timer callbacks. The simulation can
    /// change its multiplier independently of the host timer.
    pub fn timer_seconds(&self) -> f32 {
        f32::from_bits(self.timer_seconds.0.load(Ordering::Relaxed))
    }

    pub fn set_timer_seconds(&self, seconds: f32) {
        self.timer_seconds.0.store(seconds.to_bits(), Ordering::Relaxed);
    }

    /// Both effect creation and admitted updates sample their original
    /// session, even if another worker has since started a game.
    pub(super) fn effect_tick(&self) -> crate::world::effect_store::EffectTick {
        crate::world::effect_store::EffectTick { speed: self.timer_seconds(), ..self.saved().into() }
    }

    pub(crate) fn with_step_observer(step: &CaptureStep) -> Self {
        Self { capture_step: step.0.clone(), ..Self::default() }
    }

    fn publish_step(&self, state: &ClockState) {
        let step = state.simulation_snapshot().map_or(0, |saved| saved.mNumTicksDone);
        self.capture_step.store(step, Ordering::Release);
    }

    /// Publish the timestamp carried by a new host input or physics tick.
    /// Replays can supply recorded timestamps or keep the offline default of zero.
    pub fn set_presentation_ms(&self, now: u32) {
        self.presentation_ms.store(now, Ordering::Relaxed);
    }

    pub fn presentation_ms(&self) -> u32 {
        self.presentation_ms.load(Ordering::Relaxed)
    }

    /// Shutdown after the game has replaced the entire World and joined
    /// this worker. Only observers remain. The replacement owns its own clock.
    pub fn retire_detached(&self) {
        self.published.store(false, Ordering::Release);
        let mut last = **self.observation.load();
        last.live = false;
        self.publish_step(&last);
    }

    /// The worker can be ahead of a network start acknowledgement. Accept
    /// its ordered input without waiting on the frame gate or clock. Each
    /// snap projects its hour immediately, even when its flag is superseded.
    #[must_use]
    pub fn deliver_daylight(&self, command: DaylightCommand) -> Option<f32> {
        match command {
            DaylightCommand::Toggle => {
                self.daylight.fetch_xor(TOGGLED, Ordering::AcqRel);
                None
            }
            DaylightCommand::Snap => {
                self.daylight.update(Ordering::AcqRel, Ordering::Acquire, |value| (value & !TOGGLED).wrapping_add(2));
                Some(DaylightCommand::SNAP_HOUR)
            }
        }
    }

    /// Initialization and save/load also access the record before publication.
    pub fn saved(&self) -> EeUnitsPhysicsSaved {
        self.read_state(|state| state.saved)
    }

    pub fn snapshot(&self) -> Option<EeUnitsPhysicsSaved> {
        self.read_state(|state| (state.live && self.published.load(Ordering::Acquire)).then_some(state.saved))
    }

    #[cfg(test)]
    pub(crate) fn standalone_speed(&self) -> Option<f32> {
        self.standalone_daylight().0
    }

    /// A retained scenario capture may outlive its installed World. Take
    /// speed and daylight from one observation of that original session.
    pub(crate) fn standalone_daylight(&self) -> (Option<f32>, bool) {
        self.read_state(|state| (state.standalone_speed, state.saved.mTimeOfDayRuns))
    }

    fn read_state<R>(&self, read: impl FnOnce(&ClockState) -> R) -> R {
        // Commands may arrive during an edit. Recheck the observation
        // after sampling input, so both values existed at one instant.
        // The guard keeps its buffer immutable until we release it.
        loop {
            let observed = self.observation.load();
            let incoming = self.daylight.load(Ordering::Acquire);
            if Arc::ptr_eq(&observed, &self.observation.load()) {
                let mut sample = **observed;
                sample.apply_pending_daylight(incoming);
                return read(&sample);
            }
        }
    }
}

impl crate::World {
    fn sampled_timing(&self) -> ClockState {
        let mut state = self.timing;
        state.apply_pending_daylight(self.shared.clock.daylight.load(Ordering::Acquire));
        state
    }

    /// Include live inputs at this boundary without consuming them.
    pub fn saved_physics(&self) -> EeUnitsPhysicsSaved {
        self.sampled_timing().saved
    }

    /// What this World's own [`SessionClock::snapshot`] holds, read without the publication: every edit of the
    /// timing publishes it before the borrow ends. The daylight input that still waits is not applied.
    fn live_timing(&self) -> Option<&EeUnitsPhysicsSaved> {
        (self.timing.live && self.shared.clock.published.load(Ordering::Acquire)).then_some(&self.timing.saved)
    }

    pub(crate) fn standalone_speed(&self) -> Option<f32> {
        self.timing.standalone_speed
    }

    pub(crate) fn standalone_time_and_speed(&self) -> Option<(u32, f32)> {
        Some((self.timing.saved.mGameTime as u32, self.timing.standalone_speed?))
    }

    pub(crate) fn standalone_physics(&self) -> Option<EeUnitsPhysicsSaved> {
        self.standalone_speed().map(|_| self.saved_physics())
    }

    /// The running clock in place, without the daylight input that still waits: only [`Self::saved_physics`] needs it.
    pub(crate) fn simulation_clock(&self) -> Option<&EeUnitsPhysicsSaved> {
        self.timing.simulation_snapshot()
    }

    pub(crate) fn update_physics<R>(&mut self, edit: impl FnOnce(&mut EeUnitsPhysicsSaved) -> R) -> R {
        self.update_timing(|state| edit(&mut state.saved))
    }

    pub(super) fn configure_rate(&mut self, ticks_per_second: u32, speed: f32, standalone: bool) {
        self.update_timing(|state| state.configure_rate(ticks_per_second, speed, standalone));
    }

    fn update_timing<R>(&mut self, edit: impl FnOnce(&mut ClockState) -> R) -> R {
        self.try_update_timing(|state| Ok::<_, std::convert::Infallible>(edit(state)))
            .unwrap_or_else(|never| match never {})
    }

    /// Validate the edit before consuming the input prefix. A rejected
    /// restore leaves the timing record and every publication untouched.
    fn try_update_timing<R, E>(&mut self, edit: impl FnOnce(&mut ClockState) -> Result<R, E>) -> Result<R, E> {
        let mut next = self.sampled_timing();
        let result = edit(&mut next)?;
        self.timing = next;
        self.commit_timing();
        Ok(result)
    }

    /// Publish only completed edits. Reuse the previous buffer once all
    /// readers have released it. A slow reader keeps its own immutable Arc
    /// and cannot delay a frame or force a partial snapshot.
    fn commit_timing(&mut self) {
        let clock = &self.shared.clock;
        let mut next = self.clock_spare.take().unwrap_or_default();
        *Arc::make_mut(&mut next) = self.timing;
        if self.timing.live {
            clock.published.store(true, Ordering::Release);
        }
        clock.publish_step(&self.timing);
        self.clock_spare = Some(clock.observation.swap(next));
    }

    /// Make the installed worker visible only after registration.
    pub fn publish_clock(&mut self) {
        self.timing.live = true;
        self.commit_timing();
    }

    pub(crate) fn clock_is_live(&self) -> bool {
        self.timing.live
    }

    /// The host finishes creating players and their resource centers
    /// before arming the first completed tick's game-start notification.
    pub fn mark_game_started(&mut self, session: &crate::world::game_hooks::SharedWorld) {
        if std::ptr::eq(session, self.shared.as_ref()) {
            self.update_physics(|saved| {
                saved.mGameStarted = true;
                saved.mAutoSaveClock = 0;
            });
        }
    }

    /// Live input takes the debt and publishes the previous averages
    /// before the host runs timer callbacks and returns its actual rate.
    pub fn admit_live_batch(&mut self, ticks: u8) -> crate::netmsg::batch::TickAdvance {
        self.update_physics(|saved| crate::netmsg::batch::TickAdvance::admit(saved, ticks))
    }

    /// A validated replay header already contains the complete batch.
    /// No host timer callbacks separate its debt and rate changes.
    pub(crate) fn admit_replay_batch(
        &mut self,
        header: crate::netmsg::batch::TickHeader,
        ticks_per_second: u32,
        game_speed: Option<f32>,
    ) {
        self.update_timing(|state| {
            let batch = header.admit(&mut state.saved);
            // A native timer interval determines the base frequency. Its
            // independent multiplier is carried by the running scenario.
            state.configure_rate(ticks_per_second, game_speed.unwrap_or(batch.speed), true);
        })
    }

    /// A rejected proposal still resets the vote timer. The vote and
    /// timer belong to the same world, even during staged loading.
    pub(crate) fn propose_edict(&mut self, edict: u16) {
        crate::app::voting::propose(&mut self.voting, edict, 15);
        self.update_physics(|saved| saved.mF84 = 0.);
    }

    /// Apply a deferred tick after replaying the multiplayer seed.
    pub(crate) fn restore_physics_tick(&mut self, tick: u32, seed: u32) {
        self.restore_gameplay_seed(seed);
        self.update_physics(|saved| saved.mCurrentTick = tick);
    }

    /// All references have been validated and rebound. Publish the list
    /// and its timer before delivering any template loads.
    pub(crate) fn restore_area_pass(&mut self, active: Vec<crate::ids::AreaEffectHandle>, elapsed_ms: f32) {
        self.active_area_effects.items = active;
        self.update_physics(|saved| saved.mAreaEffectsClock = elapsed_ms);
    }

    /// Only after the server pause has been delivered. This leaves any
    /// owed terminal tick for the ordinary admission and draw sequence.
    pub(crate) fn finish_match(&mut self) {
        self.update_physics(|saved| saved.mGameOver = true);
    }

    /// The host already published the multiplier. A missing base rate
    /// leaves saved timing untouched.
    pub(crate) fn set_scenario_speed(&mut self, previous: f32, admitted: Option<u32>, speed: f32) {
        if admitted != Some(0) {
            let _ = self.try_update_timing(|state| state.change_cinematic_speed(admitted, previous, speed));
        }
    }

    pub(crate) fn set_time_of_day_running(&mut self, enabled: bool) {
        if self.clock_is_live() {
            self.update_physics(|saved| saved.mTimeOfDayRuns = enabled);
        }
    }

    /// A cycle change preserves any fractional daylight already accrued.
    pub(crate) fn set_scenario_cycle(&mut self, cycle_time: u32) {
        self.update_physics(|saved| saved.mTimeOfDayRuns = cycle_time > 0);
    }

    /// Derive the base frequency and change the multiplier on the same
    /// clock state. An incomplete load can have no usable frequency yet.
    pub(crate) fn change_cinematic_speed(&mut self, previous: f32, next: f32) {
        let _ = self.update_timing(|state| state.change_cinematic_speed(None, previous, next));
    }

    /// A worker start supplies a wall-time sample for diagnostics. Take the
    /// record and apply the last sample together before tick or transfer.
    pub fn physics_snapshot(&mut self, restart: Option<i32>) -> EeUnitsPhysicsSaved {
        let Some(now) = restart else { return self.saved_physics() };
        self.update_physics(|saved| {
            saved.restart_timer(now);
            *saved
        })
    }

    /// Legacy multiplayer loading commits the decoded prefix even on a
    /// short read. The caller still has to validate all eight network
    /// counters before arming the seed. EECL restoration is transactional.
    pub fn install_legacy_physics(&mut self, loaded: EeUnitsPhysicsSaved) {
        self.update_physics(|saved| *saved = loaded);
    }

    /// Arm only after a complete multiplayer record. Starting a replacement
    /// record or reinitializing physics cancels the previous seed.
    pub fn set_loaded_seed(&mut self, seed: Option<u32>) {
        self.loaded_seed = seed;
    }

    /// The time a random trace reports, while a worker is registered.
    pub(crate) fn published_game_ms(&self) -> Option<i32> {
        self.timing.live.then_some(self.timing.saved.mGameTime)
    }

    pub fn retire_clock(&mut self) {
        self.loaded_seed = None;
        self.timing.live = false;
        self.shared.clock.published.store(false, Ordering::Release);
        self.commit_timing();
    }

    /// Consume the receiving session's seed before the first deferred edit.
    pub fn restore_loaded_seed(&mut self) {
        if let Some(seed) = self.loaded_seed.take() {
            self.restore_gameplay_seed(seed);
        }
    }

    /// A later chunk can fail after a successful physics load. Cancel the
    /// seed along with both repair phases when that staged game is abandoned.
    pub fn abandon_load(&mut self) {
        self.set_loaded_seed(None);
        self.restorables.clear();
        self.fixups.discard();
    }
}

/// `RTSPhysics::Load` (the base's part, first) and `RTSPhysics::Save`.
pub trait PhysicsSave: SaveIo {
    fn load_rts(&mut self) -> i32;
    fn save_rts(&mut self) -> i32;
}
const OK: i32 = 0;

/// `(long)` of a float as the x86 conversion does it (truncation; out of range or NaN: the integer indefinite).
fn truncate_long(value: f32) -> i32 {
    if value.is_nan() || value >= -(i32::MIN as f32) || value < i32::MIN as f32 {
        i32::MIN
    } else {
        value as i32
    }
}

/// A primitive read into a field (the field's value in, the read value out).
macro_rules! read {
    ($h:expr, $r:expr, $f:ident, $read:ident) => {{
        let mut v = $r.$f;
        let result = $h.$read(&mut v);
        $r.$f = v;
        result
    }};
}

/// `EEPhysics::Load`: the base's part, then the members in order while every read succeeds; up to 0.206 (minor
/// 0xce of major 0) the game-over flag is not saved and is cleared, later it is read, and from minor 0xfa the resource
/// timer follows. After the tick time its milliseconds are rounded (`UMFloatToLong`, as `UpdateTiming` does), after
/// the game clock the game time is its truncation; the two averages go through one carried `unsigned long`.
pub fn load(h: &mut impl PhysicsSave, r: &mut EeUnitsPhysicsSaved, major: u32, minor: u32) -> i32 {
    let old = major == 0 && minor <= 0xce;
    let mut value: u32 = 0;
    let mut result = h.load_rts();
    if result != OK {
        return result;
    }
    // the chain: each read only after the one before succeeded
    macro_rules! next {
        ($e:expr) => {
            if result == OK {
                result = $e;
            }
        };
    }
    next!(read!(h, r, mCurrentTick, read_ulong));
    next!(read!(h, r, mF84, read_float));
    next!(read!(h, r, mTicksPerGameSecond, read_float));
    next!(read!(h, r, mTickSeconds, read_float));
    next!(read!(h, r, mTimeOfDayStep, read_float));
    if result == OK {
        result = read!(h, r, mTickTime, read_float);
        r.mTickTimeMs = ee_base::math::um::lrintf(r.mTickTime) as i32;
    }
    next!(read!(h, r, mTickStartTime, read_long));
    next!(read!(h, r, mPreviousTickStartTime, read_long));
    next!(read!(h, r, mNumTicksDone, read_ulong));
    next!(read!(h, r, mTicksToProcess, read_ulong));
    next!(read!(h, r, mTickGapSum, read_ulong));
    next!(read!(h, r, mTickGapCount, read_ulong));
    next!(read!(h, r, mTickWorkSum, read_ulong));
    next!(read!(h, r, mTickWorkCount, read_ulong));
    if result == OK {
        result = read!(h, r, mGameClock, read_float);
        r.mGameTime = truncate_long(r.mGameClock);
    }
    if result == OK {
        result = h.read_ulong(&mut value);
        r.mAveragePhysicsUpdateTime = value as i32;
    }
    if result == OK {
        result = h.read_ulong(&mut value);
        r.mAverageTimeBetweenPhysicsTicks = value as i32;
    }
    next!(read!(h, r, mTimeOfDayRuns, read_bool));
    next!(read!(h, r, mAreaEffectsClock, read_float));
    next!(read!(h, r, mCivTimerRuns, read_bool));
    next!(read!(h, r, mCivTimerFirstWarning, read_bool));
    next!(read!(h, r, mCivTimerSecondWarning, read_bool));
    if old {
        r.mGameOver = false;
    } else {
        next!(read!(h, r, mGameOver, read_bool));
        if minor >= 0xfa {
            next!(read!(h, r, mResourceTimerPending, read_bool));
        }
    }
    result
}

/// `EEPhysics::Save`: the base's part, then the members in the load's order while every write succeeds (the two
/// averages as `unsigned long`s, the game-over flag and the resource timer always).
pub fn save(h: &mut impl PhysicsSave, r: &EeUnitsPhysicsSaved) -> i32 {
    let mut result = h.save_rts();
    macro_rules! next {
        ($e:expr) => {
            if result == OK {
                result = $e;
            }
        };
    }
    next!(h.write_ulong(r.mCurrentTick));
    next!(h.write_float(r.mF84));
    next!(h.write_float(r.mTicksPerGameSecond));
    next!(h.write_float(r.mTickSeconds));
    next!(h.write_float(r.mTimeOfDayStep));
    next!(h.write_float(r.mTickTime));
    next!(h.write_long(r.mTickStartTime));
    next!(h.write_long(r.mPreviousTickStartTime));
    next!(h.write_ulong(r.mNumTicksDone));
    next!(h.write_ulong(r.mTicksToProcess));
    next!(h.write_ulong(r.mTickGapSum));
    next!(h.write_ulong(r.mTickGapCount));
    next!(h.write_ulong(r.mTickWorkSum));
    next!(h.write_ulong(r.mTickWorkCount));
    next!(h.write_float(r.mGameClock));
    next!(h.write_ulong(r.mAveragePhysicsUpdateTime as u32));
    next!(h.write_ulong(r.mAverageTimeBetweenPhysicsTicks as u32));
    next!(h.write_bool(r.mTimeOfDayRuns));
    next!(h.write_float(r.mAreaEffectsClock));
    next!(h.write_bool(r.mCivTimerRuns));
    next!(h.write_bool(r.mCivTimerFirstWarning));
    next!(h.write_bool(r.mCivTimerSecondWarning));
    next!(h.write_bool(r.mGameOver));
    next!(h.write_bool(r.mResourceTimerPending));
    result
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::units::save_prim::Primitive;
    #[test]
    fn live_daylight_prefixes_match_replay_without_consuming_the_input_on_read() {
        use DaylightCommand::{Snap, Toggle};
        let mut replay = crate::World::new();
        let mut source = crate::World::new();
        let live = source.shared.clock.clone();
        source.publish_clock();
        for initial in [true, false] {
            for sequence in 0u32..32 {
                let seed = EeUnitsPhysicsSaved { mTimeOfDayRuns: initial, ..sample() };
                source.install_legacy_physics(seed);
                replay.install_legacy_physics(seed);
                for bit in 0..5 {
                    let command = if sequence & (1 << bit) == 0 { Toggle } else { Snap };
                    assert_eq!(live.deliver_daylight(command), replay.apply_daylight(&[command]));
                    let expected = replay.physics_snapshot(None);
                    assert_eq!(live.snapshot(), Some(expected));
                    assert_eq!(source.saved_physics(), expected);
                    assert_eq!(live.saved(), expected);
                }
                assert_eq!(source.update_physics(|saved| *saved), replay.physics_snapshot(None));
                assert_eq!(live.saved(), replay.physics_snapshot(None));
            }
        }
    }

    #[test]
    fn retained_readers_see_a_complete_commit_and_the_right_daylight_suffix() {
        use DaylightCommand::{Snap, Toggle};
        let mut world = crate::World::new();
        world.publish_clock();
        let clock = world.shared.clock.clone();
        let retained = clock.observation.load_full();
        assert_eq!(clock.deliver_daylight(Toggle), None);
        std::thread::scope(|scope| {
            let (tx, rx) = std::sync::mpsc::channel();
            let reader = &clock;
            let during = world.update_physics(|saved| {
                assert!(saved.mTimeOfDayRuns);
                saved.mCurrentTick = 99;
                scope.spawn(move || {
                    let before = reader.snapshot().unwrap();
                    assert_eq!(reader.deliver_daylight(Snap), Some(DaylightCommand::SNAP_HOUR));
                    let snapped = reader.snapshot().unwrap();
                    tx.send((before, snapped)).unwrap();
                });
                let result = rx.recv_timeout(std::time::Duration::from_secs(5));
                saved.mGameTime = 700;
                result
            });
            let (before, snapped) = during.expect("readers do not need the editing thread");
            assert_eq!((before.mCurrentTick, before.mGameTime, before.mTimeOfDayRuns), (0, 0, true));
            assert_eq!((snapped.mCurrentTick, snapped.mGameTime, snapped.mTimeOfDayRuns), (0, 0, false));
        });
        let after = clock.snapshot().unwrap();
        assert_eq!((after.mCurrentTick, after.mGameTime, after.mTimeOfDayRuns), (99, 700, false));
        assert_eq!(world.saved_physics(), after);
        world.update_physics(|saved| assert!(!saved.mTimeOfDayRuns));
        assert_eq!(clock.saved(), after);
        assert_eq!(retained.saved, EeUnitsPhysicsSaved::default());
    }

    #[test]
    fn uncontended_ticks_reuse_both_observation_buffers() {
        let mut world = crate::World::new();
        let clock = world.shared.clock.clone();
        let address = || Arc::as_ptr(&clock.observation.load());
        let first = address();
        world.publish_clock();
        let second = address();
        assert_ne!(first, second);
        for tick in 0..64 {
            world.update_physics(|saved| saved.mCurrentTick = tick);
            assert_eq!(address(), if tick % 2 == 0 { first } else { second });
            assert_eq!(clock.saved().mCurrentTick, tick);
        }
    }

    #[test]
    fn daylight_delivery_during_a_clock_edit_follows_that_commit_without_waiting() {
        let mut world = crate::World::new();
        let clock = world.shared.clock.clone();
        std::thread::scope(|scope| {
            let (tx, rx) = std::sync::mpsc::channel();
            let receiver = &clock;
            let ack = world.update_physics(|saved| {
                scope.spawn(move || tx.send(receiver.deliver_daylight(DaylightCommand::Toggle)).unwrap());
                let ack = rx.recv_timeout(std::time::Duration::from_secs(5));
                saved.mTimeOfDayRuns = true;
                ack
            });
            assert_eq!(ack.expect("delivery must not wait for clock access"), None);
        });
        assert!(!clock.saved().mTimeOfDayRuns);
    }

    #[test]
    fn pending_daylight_survives_checkpoint_and_partial_legacy_transfer_in_order() {
        use DaylightCommand::{Snap, Toggle};
        let mut world = crate::World::new();
        world.set_standalone_rate(4, 1.);
        let clock = world.shared.clock.clone();
        assert_eq!(clock.deliver_daylight(Toggle), None);
        assert_eq!(clock.snapshot(), None);
        assert!(world.standalone_physics().unwrap().mTimeOfDayRuns);
        let image = world.checkpoint_clock().unwrap();
        let mut restored = crate::World::new();
        restored.restore_clock(&image).unwrap();
        assert!(restored.physics_snapshot(None).mTimeOfDayRuns);
        assert_eq!(restored.checkpoint_clock().unwrap(), image);

        let mut partial = world.physics_snapshot(None);
        let mut file = File::default();
        assert_eq!(save(&mut file, &sample()), 0);
        file.primitives = 0;
        file.fail_at = Some(3);
        assert_eq!(clock.deliver_daylight(Snap), Some(0.35));
        assert_eq!(load(&mut file, &mut partial, 0, 0x110), 7);
        assert!(!clock.saved().mTimeOfDayRuns);
        // The short read keeps the flag sampled before I/O. Its install
        // supersedes a snap during transfer, but not a subsequent toggle.
        world.install_legacy_physics(partial);
        assert!(clock.saved().mTimeOfDayRuns);
        assert_eq!(clock.deliver_daylight(Toggle), None);
        assert!(!world.physics_snapshot(Some(17)).mTimeOfDayRuns);
        assert!(restored.physics_snapshot(None).mTimeOfDayRuns);
    }

    #[test]
    fn restart_and_legacy_install_preserve_staging_and_publish_only_the_committed_copy() {
        let mut world = crate::World::new();
        let staged = world.physics_snapshot(Some(-1));
        assert_eq!((staged.mTickStartTime, staged.mPreviousTickStartTime), (-1, -1));
        assert_eq!(world.shared.clock.snapshot(), None);
        world.publish_clock();
        let mut prefix = staged;
        prefix.mGameTime = 271;
        prefix.mNumTicksDone = 9;
        prefix.mTickStartTime = 37;
        assert_eq!(world.shared.clock.snapshot(), Some(staged));
        world.install_legacy_physics(prefix);
        assert_eq!(world.shared.clock.snapshot(), Some(prefix));
        assert_eq!(world.physics_snapshot(None), prefix);
        let restarted = world.physics_snapshot(Some(0));
        assert_eq!(restarted, EeUnitsPhysicsSaved { mTickStartTime: 0, mPreviousTickStartTime: 0, ..prefix });
        assert_eq!(world.shared.clock.snapshot(), Some(restarted));
    }

    #[test]
    fn start_notice_and_live_debt_belong_to_the_receiving_world() {
        let mut world = crate::World::new();
        let other = crate::World::new();
        let session = world.shared.clone();
        world.update_physics(|saved| {
            saved.mCurrentTick = u32::MAX;
            saved.mAutoSaveClock = 100;
            saved.mAveragePhysicsUpdateTime = 21;
            saved.mAverageTimeBetweenPhysicsTicks = 31;
        });
        world.mark_game_started(&other.shared);
        let before = session.clock.saved();
        assert!(!before.mGameStarted);
        assert_eq!(before.mAutoSaveClock, 100);
        world.mark_game_started(&session);
        let advance = world.admit_live_batch(3);
        assert_eq!((advance.average_update_ms, advance.average_gap_ms), (21, 31));
        let saved = session.clock.saved();
        assert_eq!((saved.mCurrentTick, saved.mTicksToProcess), (2, 3));
        assert_eq!(saved.mAutoSaveClock, 0);
        assert!(world.finish_physics_tick(10));
        assert!(!world.finish_physics_tick(11));
        assert_eq!(other.shared.clock.saved(), Default::default());
    }

    #[test]
    fn effect_timer_follows_only_its_session_and_does_not_retain_it() {
        let original = Arc::new(SessionClock::default());
        let observation = ClockObservation::new(&original);
        let replacement = SessionClock::default();
        assert_eq!(original.timer_seconds(), 1.0);
        original.set_timer_seconds(1.0 / 60.0);
        let admitted = original.effect_tick();
        original.set_timer_seconds(0.25);
        replacement.set_timer_seconds(0.125);
        assert_eq!(admitted.speed, 1.0 / 60.0);
        assert_eq!(observation.effect_tick().unwrap().speed, 0.25);
        assert_eq!(replacement.effect_tick().speed, 0.125);
        drop(original);
        assert!(observation.effect_tick().is_none());
    }

    #[test]
    fn native_timer_interval_and_game_speed_are_independent() {
        let mut world = crate::World::new();
        let header = crate::netmsg::batch::TickHeader { inputs: 0, ticks: 14, speed_divisor: 40 };
        world.admit_replay_batch(header, 40, Some(2.5));
        let saved = world.standalone_physics().unwrap();
        assert_eq!((saved.mTicksToProcess, saved.mTickTime), (14, 62.5));
        assert_eq!(world.standalone_speed(), Some(2.5));
    }

    #[test]
    fn empty_replay_batch_installs_wrapping_debt_and_speed_together() {
        let mut world = crate::World::new();
        world.update_physics(|saved| saved.mCurrentTick = u32::MAX);
        let header = crate::netmsg::batch::TickHeader { inputs: 0, ticks: 3, speed_divisor: 2 };
        world.admit_replay_batch(header, 16, None);
        let saved = world.standalone_physics().unwrap();
        assert_eq!((saved.mCurrentTick, saved.mTicksToProcess), (2, 3));
        assert_eq!(saved.mTickTime, 31.25);
        assert_eq!(world.shared.clock.standalone_speed(), Some(0.5));
    }

    #[test]
    fn publication_gates_live_reads_and_daylight_edits_without_hiding_an_installed_session() {
        let mut world = crate::World::new();
        let clock = world.shared.clock.clone();
        world.set_physics_rate(16, 1.0);
        assert!(world.simulation_clock().is_none());
        world.set_time_of_day_running(true);
        assert!(!clock.saved().mTimeOfDayRuns);
        world.publish_clock();
        world.set_time_of_day_running(true);
        assert!(clock.snapshot().unwrap().mTimeOfDayRuns);
        world.retire_clock();
        world.set_time_of_day_running(false);
        assert!(clock.saved().mTimeOfDayRuns);
        assert!(clock.snapshot().is_none());
        assert!(world.simulation_clock().is_none());
        world.set_standalone_rate(2, 1.0);
        assert_eq!(world.simulation_clock().unwrap().mTickTimeMs, 500);
        assert!(clock.snapshot().is_none());
        world.set_time_of_day_running(false);
        assert!(world.standalone_physics().unwrap().mTimeOfDayRuns);
    }

    #[test]
    fn a_cinematic_rate_change_preserves_clock_mode_and_daylight_debt() {
        let mut world = crate::World::new();
        world.change_cinematic_speed(1., 0.5);
        assert_eq!(world.shared.clock.saved(), EeUnitsPhysicsSaved::default());
        world.set_physics_rate(16, 1.5);
        world.change_cinematic_speed(1.5, 0.5);
        assert_eq!(world.shared.clock.saved().mTicksPerGameSecond, 32.);
        assert!(world.shared.clock.standalone_speed().is_none());

        world.set_standalone_rate(16, 1.5);
        world.update_physics(|clock| clock.mTimeOfDayStep = -0.125);
        world.set_scenario_cycle(1);
        world.change_cinematic_speed(1.5, 0.5);
        let saved = world.standalone_physics().unwrap();
        assert_eq!(world.shared.clock.standalone_speed(), Some(0.5));
        assert_eq!(saved.mTicksPerGameSecond, 32.);
        assert!(saved.mTimeOfDayRuns);
        world.set_scenario_cycle(0);
        let saved = world.standalone_physics().unwrap();
        assert!(!saved.mTimeOfDayRuns);
        assert_eq!(saved.mTimeOfDayStep, -0.125);
    }

    #[test]
    fn abandoning_a_later_chunk_drops_only_that_sessions_seed_and_repairs() {
        use crate::world::restore::Restorable;
        let mut failed = crate::World::new();
        let mut valid = crate::World::new();
        for world in [&mut failed, &mut valid] {
            world.fixups.restore_tick(7, 11);
            world.restorables.push(Restorable::Effects(12));
            world.set_loaded_seed(Some(77));
            world.restore_gameplay_seed(42);
        }
        failed.abandon_load();
        failed.restore_loaded_seed();
        valid.restore_loaded_seed();
        assert_eq!(failed.gameplay_seed(), 42);
        assert!(failed.fixups.is_empty());
        assert!(failed.restorables.is_empty());
        assert_eq!(valid.gameplay_seed(), 77);
        assert!(!valid.fixups.is_empty());
        assert_eq!(valid.restorables.at(0), Some(Restorable::Effects(12)));
        valid.clear();
        assert!(valid.restorables.is_empty());
        assert!(valid.fixups.is_empty());
    }

    #[derive(Clone, Copy)]
    enum Value {
        U32(u32),
        I32(i32),
        F32(f32),
        Bool(bool),
    }
    #[derive(Default)]
    struct File {
        values: Vec<Value>,
        at: usize,
        fail_at: Option<usize>,
        primitives: usize,
        base_saved: bool,
    }
    impl PhysicsSave for File {
        fn load_rts(&mut self) -> i32 {
            assert_eq!(self.at, 0);
            0
        }
        fn save_rts(&mut self) -> i32 {
            assert_eq!(self.primitives, 0);
            self.base_saved = true;
            0
        }
    }
    impl SaveIo for File {
        fn transfer(&mut self, field: Primitive<'_>) -> i32 {
            self.primitives += 1;
            if self.fail_at == Some(self.primitives) {
                return 7;
            }
            match field {
                Primitive::WriteU32(v) => self.values.push(Value::U32(v)),
                Primitive::WriteI32(v) => self.values.push(Value::I32(v)),
                Primitive::WriteF32(v) => self.values.push(Value::F32(v)),
                Primitive::WriteBool(v) => self.values.push(Value::Bool(v)),
                _ => {
                    match (field, self.values[self.at]) {
                        (Primitive::ReadU32(v), Value::U32(w)) => *v = w,
                        (Primitive::ReadI32(v), Value::I32(w)) => *v = w,
                        (Primitive::ReadF32(v), Value::F32(w)) => *v = w,
                        (Primitive::ReadBool(v), Value::Bool(w)) => *v = w,
                        _ => panic!("wrong field type at {}", self.at),
                    }
                    self.at += 1;
                }
            }
            0
        }
    }
    fn sample() -> EeUnitsPhysicsSaved {
        EeUnitsPhysicsSaved {
            mCurrentTick: 1234,
            mF84: 0.25,
            mTicksPerGameSecond: 5.0,
            mTickSeconds: 0.2,
            mTimeOfDayStep: 0.01,
            mGameClock: 1999.75,
            mTickTime: 200.5,
            mAreaEffectsClock: 3.5,
            mTickStartTime: -5,
            mPreviousTickStartTime: 77,
            mNumTicksDone: 9,
            mTicksToProcess: 2,
            mTickGapSum: 1,
            mTickGapCount: 2,
            mTickWorkSum: 3,
            mTickWorkCount: 4,
            mAveragePhysicsUpdateTime: -1,
            mAverageTimeBetweenPhysicsTicks: 40,
            mTimeOfDayRuns: true,
            mCivTimerFirstWarning: true,
            mGameOver: true,
            mResourceTimerPending: true,
            ..Default::default()
        }
    }

    #[test]
    fn save_then_load_gives_the_saved_members() {
        let saved = sample();
        let mut f = File::default();
        assert_eq!(save(&mut f, &saved), 0);
        assert!(f.base_saved);
        assert_eq!(f.values.len(), 24);
        let mut back = EeUnitsPhysicsSaved { mShiftModeClock: 8.0, mAutoSaveClock: 3, ..Default::default() };
        assert_eq!(load(&mut f, &mut back, 0, 0x110), 0);
        assert_eq!(f.at, 24);
        let mut want = saved;
        // the derived members; the unsaved ones keep their values
        want.mTickTimeMs = 200; // lrintf(200.5): to even
        want.mGameTime = 1999;
        want.mShiftModeClock = 8.0;
        want.mAutoSaveClock = 3;
        assert_eq!(back, want);
    }

    #[test]
    fn the_eras_and_failures() {
        let saved = sample();
        let mut f = File::default();
        save(&mut f, &saved);
        // before 0.250 (minor 0xfa) no resource timer: one value left
        let mut back = EeUnitsPhysicsSaved::default();
        assert_eq!(load(&mut f, &mut back, 0, 0xf9), 0);
        assert_eq!(f.at, 23);
        assert!(back.mGameOver && !back.mResourceTimerPending);
        // up to 0.206 the game-over flag is not read and is cleared (here the next value is read as a bool anyway)
        let mut f2 = File { values: f.values[..22].to_vec(), ..Default::default() };
        let mut back = EeUnitsPhysicsSaved { mGameOver: true, ..Default::default() };
        assert_eq!(load(&mut f2, &mut back, 0, 0xce), 0);
        assert_eq!(f2.at, 22);
        assert!(!back.mGameOver);
        // a failed read stops the chain and is the result; the game-over flag still cleared in the old era
        let mut f3 = File { values: f.values.clone(), fail_at: Some(3), ..Default::default() };
        let mut back = EeUnitsPhysicsSaved { mGameOver: true, mTickSeconds: 9.0, ..Default::default() };
        assert_eq!(load(&mut f3, &mut back, 0, 0xce), 7);
        assert_eq!((f3.primitives, back.mF84, back.mTicksPerGameSecond, back.mTickSeconds), (3, 0.25, 0.0, 9.0));
        assert!(!back.mGameOver);
        // a failed base load returns before anything
        struct Fails;
        impl SaveIo for Fails {
            fn transfer(&mut self, _: Primitive<'_>) -> i32 {
                5
            }
        }
        impl PhysicsSave for Fails {
            fn load_rts(&mut self) -> i32 {
                5
            }
            fn save_rts(&mut self) -> i32 {
                5
            }
        }
        let mut back = EeUnitsPhysicsSaved { mGameOver: true, ..Default::default() };
        assert_eq!(load(&mut Fails, &mut back, 0, 0xce), 5);
        assert!(back.mGameOver);
        // a failed write: the rest are not written
        let mut f4 = File { fail_at: Some(2), ..Default::default() };
        assert_eq!(save(&mut f4, &saved), 7);
        assert_eq!(f4.primitives, 2);
    }

    #[test]
    fn the_game_time_truncates_as_x86() {
        assert_eq!(truncate_long(1999.75), 1999);
        assert_eq!(truncate_long(-2.5), -2);
        assert_eq!(truncate_long(f32::NAN), i32::MIN);
        assert_eq!(truncate_long(1e20), i32::MIN);
    }
}
