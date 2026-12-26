//! `EEPhysics`' saved state as a record with its Load and Save (RUST_PLAN R5b.4, the twenty-eighth round): the block
//! `current_tick` (+0x080 in the original) .. `resource_timer_pending` (+0x0e8), the clocks, tick counters, timing
//! averages and the civilization timer's flags, is [`EeUnitsPhysicsSaved`]. `EEPhysics::Load` (two era bodies, the
//! 0.206 game-over flag and the 0.250 resource timer) and `Save` are [`load`] and [`save`] over the stream and the RTS
//! seed, speed and counters.

use crate::netmsg::bodies::DaylightCommand;
use crate::save_versions::SaveVersion;
use crate::units::save_prim::SaveIo;
use ee_base::fs;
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
    pub current_tick: u32,
    pub f84: f32,
    pub ticks_per_game_second: f32,
    pub tick_seconds: f32,
    pub time_of_day_step: f32,
    pub game_clock: f32,
    pub tick_time: f32,
    pub area_effects_clock: f32,
    pub shift_mode_clock: f32,
    pub tick_time_ms: i32,
    pub tick_start_time: i32,
    pub previous_tick_start_time: i32,
    pub tick_random: i32,
    pub num_ticks_done: u32,
    pub ticks_to_process: u32,
    pub tick_gap_sum: u32,
    pub tick_gap_count: u32,
    pub tick_work_sum: u32,
    pub tick_work_count: u32,
    /// untouched by the constructor, its init and Load/Save
    pub auto_save_clock: i32,
    pub game_time: i32,
    pub ld4: i32,
    pub average_physics_update_time: i32,
    pub average_time_between_physics_ticks: i32,
    pub time_of_day_runs: bool,
    pub game_started: bool,
    pub be2: bool,
    pub civ_timer_runs: bool,
    pub civ_timer_first_warning: bool,
    pub civ_timer_second_warning: bool,
    pub game_over: bool,
    pub be7: bool,
    pub resource_timer_pending: bool,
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

/// Native worker timer interval, saved separately from simulation time.
/// Keeping the original floating-point bits avoids rounding to whole milliseconds.
#[derive(Debug)]
struct TimerSeconds(AtomicU32);

impl Default for TimerSeconds {
    fn default() -> Self {
        Self(AtomicU32::new(1.0f32.to_bits()))
    }
}

/// What a session's clock takes from other threads: the host's timer and the daylight input. The time itself is the
/// World's (`timing`), and a thread without the World reads the copy its host published.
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
    /// A game's worker is registered and running.
    published: AtomicBool,
    capture_step: Arc<AtomicU32>,
}

// A snap starts a new generation, discarding prior toggles. Only the low
// bit changes between snaps. A consumed cursor belongs to its World and
// travels with its timing. A reader never clears another reader's input.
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
            self.saved.time_of_day_runs = incoming & TOGGLED != 0;
        } else if changed != 0 {
            self.saved.time_of_day_runs = !self.saved.time_of_day_runs;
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
    pub fn physics(&self) -> Option<EeUnitsPhysicsSaved> {
        self.world().published_physics()
    }

    /// One timing field, 0 without a live clock. The waiting daylight input changes none of them.
    fn timing_field(&self, field: impl Fn(&EeUnitsPhysicsSaved) -> i32) -> i64 {
        self.world().live_timing().map_or(0, |p| field(p).into())
    }

    pub fn game_time(&self) -> i64 {
        self.timing_field(|p| p.game_time)
    }

    pub fn tick_ms(&self) -> i64 {
        self.timing_field(|p| p.tick_time_ms)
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

    pub(crate) fn with_step_observer(step: &CaptureStep) -> Self {
        Self { capture_step: step.0.clone(), ..Self::default() }
    }

    fn publish_step(&self, state: &ClockState) {
        let step = state.simulation_snapshot().map_or(0, |saved| saved.num_ticks_done);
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
        self.capture_step.store(0, Ordering::Release);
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

    /// The timing while a worker is registered. The daylight input that still waits is not applied.
    fn live_timing(&self) -> Option<&EeUnitsPhysicsSaved> {
        (self.timing.live && self.shared.clock.published.load(Ordering::Acquire)).then_some(&self.timing.saved)
    }

    pub(crate) fn standalone_speed(&self) -> Option<f32> {
        self.timing.standalone_speed
    }

    /// The standalone speed, and whether the daylight runs.
    pub(crate) fn standalone_daylight(&self) -> (Option<f32>, bool) {
        (self.timing.standalone_speed, self.saved_physics().time_of_day_runs)
    }

    /// Effect creation and admitted updates sample the World they run in.
    pub fn effect_tick(&self) -> crate::world::effect_store::EffectTick {
        let speed = self.shared.clock.timer_seconds();
        crate::world::effect_store::EffectTick { speed, ..self.saved_physics().into() }
    }

    pub(crate) fn standalone_time_and_speed(&self) -> Option<(u32, f32)> {
        Some((self.timing.saved.game_time as u32, self.timing.standalone_speed?))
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
    /// restore leaves the timing record untouched.
    fn try_update_timing<R, E>(&mut self, edit: impl FnOnce(&mut ClockState) -> Result<R, E>) -> Result<R, E> {
        let mut next = self.sampled_timing();
        let result = edit(&mut next)?;
        self.timing = next;
        self.commit_timing();
        Ok(result)
    }

    /// Tell the observers of a completed edit.
    fn commit_timing(&mut self) {
        let clock = &self.shared.clock;
        if self.timing.live {
            clock.published.store(true, Ordering::Release);
        }
        clock.publish_step(&self.timing);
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
                saved.game_started = true;
                saved.auto_save_clock = 0;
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

    /// Apply a deferred tick after replaying the multiplayer seed.
    pub(crate) fn restore_physics_tick(&mut self, tick: u32, seed: u32) {
        self.restore_gameplay_seed(seed);
        self.update_physics(|saved| saved.current_tick = tick);
    }

    /// All references have been validated and rebound. Publish the list
    /// and its timer before delivering any template loads.
    pub(crate) fn restore_area_pass(&mut self, active: Vec<crate::ids::AreaEffectHandle>, elapsed_ms: f32) {
        self.active_area_effects.items = active;
        self.update_physics(|saved| saved.area_effects_clock = elapsed_ms);
    }

    /// Only after the server pause has been delivered. This leaves any
    /// owed terminal tick for the ordinary admission and draw sequence.
    pub(crate) fn finish_match(&mut self) {
        self.update_physics(|saved| saved.game_over = true);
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
            self.update_physics(|saved| saved.time_of_day_runs = enabled);
        }
    }

    /// A cycle change preserves any fractional daylight already accrued.
    pub(crate) fn set_scenario_cycle(&mut self, cycle_time: u32) {
        self.update_physics(|saved| saved.time_of_day_runs = cycle_time > 0);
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

    /// The clock a published header shows, while a worker is registered.
    pub fn published_physics(&self) -> Option<EeUnitsPhysicsSaved> {
        self.live_timing().map(|_| self.saved_physics())
    }

    /// The time a random trace reports, while a worker is registered.
    pub(crate) fn published_game_ms(&self) -> Option<i32> {
        self.timing.live.then_some(self.timing.saved.game_time)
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
        self.mods.abandon_load();
    }
}

impl EeUnitsPhysicsSaved {
    /// Whether a game can go on from here: its ticks take time, and each clock is a number.
    pub(super) fn goes_on(&self) -> bool {
        [self.ticks_per_game_second, self.tick_seconds, self.tick_time].into_iter().all(|x| x.is_finite() && x > 0.)
            && [self.game_clock, self.time_of_day_step, self.area_effects_clock, self.shift_mode_clock]
                .into_iter()
                .all(f32::is_finite)
    }
}

/// `RTSPhysics::Load` (the base's part, first) and `RTSPhysics::Save`.
pub trait PhysicsSave: SaveIo {
    fn load_rts(&mut self) -> fs::Result<()>;
    fn save_rts(&mut self) -> fs::Result<()>;
}

/// `(long)` of a float as the x86 conversion does it (truncation; out of range or NaN: the integer indefinite).
fn truncate_long(value: f32) -> i32 {
    if value.is_nan() || value >= -(i32::MIN as f32) || value < i32::MIN as f32 {
        i32::MIN
    } else {
        value as i32
    }
}

/// `EEPhysics::Load`: the base's part, then the members in order while every read succeeds; up to 0.206 (minor
/// 0xce of major 0) the game-over flag is not saved and is cleared, later it is read, and from minor 0xfa the resource
/// timer follows. After the tick time its milliseconds are rounded (`UMFloatToLong`, as `UpdateTiming` does), after
/// the game clock the game time is its truncation; the two averages go through one carried `unsigned long`. A record that
/// no game can go on from is an error and leaves the members as they were.
pub fn load(h: &mut impl PhysicsSave, r: &mut EeUnitsPhysicsSaved, version: SaveVersion) -> fs::Result<()> {
    let before = *r;
    h.load_rts()?;
    let old = version <= SaveVersion::minor(206);
    // Old records clear the flag even when one of the following fields
    // fails to load. A failed base load, above, leaves it alone.
    if old {
        r.game_over = false;
    }
    h.read_ulong(&mut r.current_tick)?;
    h.read_float(&mut r.f84)?;
    h.read_float(&mut r.ticks_per_game_second)?;
    h.read_float(&mut r.tick_seconds)?;
    h.read_float(&mut r.time_of_day_step)?;
    let tick = h.read_float(&mut r.tick_time);
    r.tick_time_ms = ee_base::math::um::lrintf(r.tick_time) as i32;
    tick?;
    h.read_long(&mut r.tick_start_time)?;
    h.read_long(&mut r.previous_tick_start_time)?;
    h.read_ulong(&mut r.num_ticks_done)?;
    h.read_ulong(&mut r.ticks_to_process)?;
    h.read_ulong(&mut r.tick_gap_sum)?;
    h.read_ulong(&mut r.tick_gap_count)?;
    h.read_ulong(&mut r.tick_work_sum)?;
    h.read_ulong(&mut r.tick_work_count)?;
    let clock = h.read_float(&mut r.game_clock);
    r.game_time = truncate_long(r.game_clock);
    clock?;
    let mut value = 0;
    let update = h.read_ulong(&mut value);
    r.average_physics_update_time = value as i32;
    update?;
    let gap = h.read_ulong(&mut value);
    r.average_time_between_physics_ticks = value as i32;
    gap?;
    h.read_bool(&mut r.time_of_day_runs)?;
    h.read_float(&mut r.area_effects_clock)?;
    h.read_bool(&mut r.civ_timer_runs)?;
    h.read_bool(&mut r.civ_timer_first_warning)?;
    h.read_bool(&mut r.civ_timer_second_warning)?;
    if !old {
        h.read_bool(&mut r.game_over)?;
        // Unlike the game-over flag, this test used only the minor word.
        if version.minor >= 250 {
            h.read_bool(&mut r.resource_timer_pending)?;
        }
    }
    if !r.goes_on() {
        *r = before;
        return Err(fs::Error::Failed);
    }
    Ok(())
}

/// `EEPhysics::Save`: the base's part, then the members in the load's order while every write succeeds (the two
/// averages as `unsigned long`s, the game-over flag and the resource timer always).
pub fn save(h: &mut impl PhysicsSave, r: &EeUnitsPhysicsSaved) -> fs::Result<()> {
    h.save_rts()?;
    h.write_ulong(r.current_tick)?;
    h.write_float(r.f84)?;
    h.write_float(r.ticks_per_game_second)?;
    h.write_float(r.tick_seconds)?;
    h.write_float(r.time_of_day_step)?;
    h.write_float(r.tick_time)?;
    h.write_long(r.tick_start_time)?;
    h.write_long(r.previous_tick_start_time)?;
    h.write_ulong(r.num_ticks_done)?;
    h.write_ulong(r.ticks_to_process)?;
    h.write_ulong(r.tick_gap_sum)?;
    h.write_ulong(r.tick_gap_count)?;
    h.write_ulong(r.tick_work_sum)?;
    h.write_ulong(r.tick_work_count)?;
    h.write_float(r.game_clock)?;
    h.write_ulong(r.average_physics_update_time as u32)?;
    h.write_ulong(r.average_time_between_physics_ticks as u32)?;
    h.write_bool(r.time_of_day_runs)?;
    h.write_float(r.area_effects_clock)?;
    h.write_bool(r.civ_timer_runs)?;
    h.write_bool(r.civ_timer_first_warning)?;
    h.write_bool(r.civ_timer_second_warning)?;
    h.write_bool(r.game_over)?;
    h.write_bool(r.resource_timer_pending)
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
                let seed = EeUnitsPhysicsSaved { time_of_day_runs: initial, ..sample() };
                source.install_legacy_physics(seed);
                replay.install_legacy_physics(seed);
                for bit in 0..5 {
                    let command = if sequence & (1 << bit) == 0 { Toggle } else { Snap };
                    assert_eq!(live.deliver_daylight(command), replay.apply_daylight(&[command]));
                    let expected = replay.physics_snapshot(None);
                    assert_eq!(source.published_physics(), Some(expected));
                    assert_eq!(source.saved_physics(), expected);
                }
                assert_eq!(source.update_physics(|saved| *saved), replay.physics_snapshot(None));
                assert_eq!(source.saved_physics(), replay.physics_snapshot(None));
            }
        }
    }

    #[test]
    fn an_edit_commits_whole_and_input_during_it_follows_that_commit() {
        use DaylightCommand::{Snap, Toggle};
        let mut world = crate::World::new();
        world.publish_clock();
        let clock = world.shared.clock.clone();
        let retained = world.published_physics();
        assert_eq!(clock.deliver_daylight(Toggle), None);
        std::thread::scope(|scope| {
            let (tx, rx) = std::sync::mpsc::channel();
            let input = &clock;
            let during = world.update_physics(|saved| {
                assert!(saved.time_of_day_runs);
                saved.current_tick = 99;
                scope.spawn(move || tx.send(input.deliver_daylight(Snap)).unwrap());
                let result = rx.recv_timeout(std::time::Duration::from_secs(5));
                saved.game_time = 700;
                result
            });
            assert_eq!(during.expect("input does not need the editing thread"), Some(DaylightCommand::SNAP_HOUR));
        });
        let after = world.published_physics().unwrap();
        assert_eq!((after.current_tick, after.game_time, after.time_of_day_runs), (99, 700, false));
        assert_eq!(world.saved_physics(), after);
        world.update_physics(|saved| assert!(!saved.time_of_day_runs));
        assert_eq!(world.saved_physics(), after);
        assert_eq!(retained, Some(EeUnitsPhysicsSaved::default()));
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
                saved.time_of_day_runs = true;
                ack
            });
            assert_eq!(ack.expect("delivery must not wait for clock access"), None);
        });
        assert!(!world.saved_physics().time_of_day_runs);
    }

    #[test]
    fn pending_daylight_survives_checkpoint_and_partial_legacy_transfer_in_order() {
        use DaylightCommand::{Snap, Toggle};
        let mut world = crate::World::new();
        world.set_standalone_rate(4, 1.);
        let clock = world.shared.clock.clone();
        assert_eq!(clock.deliver_daylight(Toggle), None);
        assert_eq!(world.published_physics(), None);
        assert!(world.standalone_physics().unwrap().time_of_day_runs);
        let image = world.checkpoint_clock().unwrap();
        let mut restored = crate::World::new();
        restored.restore_clock(&image).unwrap();
        assert!(restored.physics_snapshot(None).time_of_day_runs);
        assert_eq!(restored.checkpoint_clock().unwrap(), image);

        let mut partial = world.physics_snapshot(None);
        let mut file = File::default();
        assert_eq!(save(&mut file, &sample()), Ok(()));
        file.primitives = 0;
        file.fail_at = Some(3);
        assert_eq!(clock.deliver_daylight(Snap), Some(0.35));
        assert_eq!(load(&mut file, &mut partial, SaveVersion::minor(0x110)), Err(fs::Error::NoMoreFiles));
        assert!(!world.saved_physics().time_of_day_runs);
        // The short read keeps the flag sampled before I/O. Its install
        // supersedes a snap during transfer, but not a subsequent toggle.
        world.install_legacy_physics(partial);
        assert!(world.saved_physics().time_of_day_runs);
        assert_eq!(clock.deliver_daylight(Toggle), None);
        assert!(!world.physics_snapshot(Some(17)).time_of_day_runs);
        assert!(restored.physics_snapshot(None).time_of_day_runs);
    }

    #[test]
    fn restart_and_legacy_install_preserve_staging_and_publish_only_the_committed_copy() {
        let mut world = crate::World::new();
        let staged = world.physics_snapshot(Some(-1));
        assert_eq!((staged.tick_start_time, staged.previous_tick_start_time), (-1, -1));
        assert_eq!(world.published_physics(), None);
        world.publish_clock();
        let mut prefix = staged;
        prefix.game_time = 271;
        prefix.num_ticks_done = 9;
        prefix.tick_start_time = 37;
        assert_eq!(world.published_physics(), Some(staged));
        world.install_legacy_physics(prefix);
        assert_eq!(world.published_physics(), Some(prefix));
        assert_eq!(world.physics_snapshot(None), prefix);
        let restarted = world.physics_snapshot(Some(0));
        assert_eq!(restarted, EeUnitsPhysicsSaved { tick_start_time: 0, previous_tick_start_time: 0, ..prefix });
        assert_eq!(world.published_physics(), Some(restarted));
    }

    #[test]
    fn start_notice_and_live_debt_belong_to_the_receiving_world() {
        let mut world = crate::World::new();
        let other = crate::World::new();
        let session = world.shared.clone();
        world.update_physics(|saved| {
            saved.current_tick = u32::MAX;
            saved.auto_save_clock = 100;
            saved.average_physics_update_time = 21;
        });
        world.mark_game_started(&other.shared);
        let before = world.saved_physics();
        assert!(!before.game_started);
        assert_eq!(before.auto_save_clock, 100);
        world.mark_game_started(&session);
        let advance = world.admit_live_batch(3);
        assert_eq!(advance.average_update_ms, 21);
        let saved = world.saved_physics();
        assert_eq!((saved.current_tick, saved.ticks_to_process), (2, 3));
        assert_eq!(saved.auto_save_clock, 0);
        assert!(world.finish_physics_tick(10));
        assert!(!world.finish_physics_tick(11));
        assert_eq!(other.saved_physics(), Default::default());
    }

    #[test]
    fn effect_timer_follows_only_its_session() {
        let world = crate::World::new();
        let replacement = crate::World::new();
        let clock = &world.shared.clock;
        assert_eq!(clock.timer_seconds(), 1.0);
        clock.set_timer_seconds(1.0 / 60.0);
        let admitted = world.effect_tick();
        clock.set_timer_seconds(0.25);
        replacement.shared.clock.set_timer_seconds(0.125);
        assert_eq!(admitted.speed, 1.0 / 60.0);
        assert_eq!(world.effect_tick().speed, 0.25);
        assert_eq!(replacement.effect_tick().speed, 0.125);
    }

    #[test]
    fn native_timer_interval_and_game_speed_are_independent() {
        let mut world = crate::World::new();
        let header = crate::netmsg::batch::TickHeader { inputs: 0, ticks: 14, speed_divisor: 40 };
        world.admit_replay_batch(header, 40, Some(2.5));
        let saved = world.standalone_physics().unwrap();
        assert_eq!((saved.ticks_to_process, saved.tick_time), (14, 62.5));
        assert_eq!(world.standalone_speed(), Some(2.5));
    }

    #[test]
    fn empty_replay_batch_installs_wrapping_debt_and_speed_together() {
        let mut world = crate::World::new();
        world.update_physics(|saved| saved.current_tick = u32::MAX);
        let header = crate::netmsg::batch::TickHeader { inputs: 0, ticks: 3, speed_divisor: 2 };
        world.admit_replay_batch(header, 16, None);
        let saved = world.standalone_physics().unwrap();
        assert_eq!((saved.current_tick, saved.ticks_to_process), (2, 3));
        assert_eq!(saved.tick_time, 31.25);
        assert_eq!(world.standalone_speed(), Some(0.5));
    }

    #[test]
    fn publication_gates_live_reads_and_daylight_edits_without_hiding_an_installed_session() {
        let mut world = crate::World::new();
        let clock = world.shared.clock.clone();
        world.set_physics_rate(16, 1.0);
        assert!(world.simulation_clock().is_none());
        world.set_time_of_day_running(true);
        assert!(!world.saved_physics().time_of_day_runs);
        world.publish_clock();
        world.set_time_of_day_running(true);
        assert!(world.published_physics().unwrap().time_of_day_runs);
        world.retire_clock();
        world.set_time_of_day_running(false);
        assert!(world.saved_physics().time_of_day_runs);
        assert!(world.published_physics().is_none());
        assert!(world.simulation_clock().is_none());
        world.set_standalone_rate(2, 1.0);
        assert_eq!(world.simulation_clock().unwrap().tick_time_ms, 500);
        assert!(world.published_physics().is_none());
        world.set_time_of_day_running(false);
        assert!(world.standalone_physics().unwrap().time_of_day_runs);
    }

    #[test]
    fn a_cinematic_rate_change_preserves_clock_mode_and_daylight_debt() {
        let mut world = crate::World::new();
        world.change_cinematic_speed(1., 0.5);
        assert_eq!(world.saved_physics(), EeUnitsPhysicsSaved::default());
        world.set_physics_rate(16, 1.5);
        world.change_cinematic_speed(1.5, 0.5);
        assert_eq!(world.saved_physics().ticks_per_game_second, 32.);
        assert!(world.standalone_speed().is_none());

        world.set_standalone_rate(16, 1.5);
        world.update_physics(|clock| clock.time_of_day_step = -0.125);
        world.set_scenario_cycle(1);
        world.change_cinematic_speed(1.5, 0.5);
        let saved = world.standalone_physics().unwrap();
        assert_eq!(world.standalone_speed(), Some(0.5));
        assert_eq!(saved.ticks_per_game_second, 32.);
        assert!(saved.time_of_day_runs);
        world.set_scenario_cycle(0);
        let saved = world.standalone_physics().unwrap();
        assert!(!saved.time_of_day_runs);
        assert_eq!(saved.time_of_day_step, -0.125);
    }

    #[test]
    fn abandoning_a_later_chunk_drops_only_that_sessions_seed_and_repairs() {
        use crate::world::restore::Restorable;
        let mut failed = crate::World::new();
        let mut valid = crate::World::new();
        for world in [&mut failed, &mut valid] {
            world.fixups.restore_tick(7, 11);
            world.restorables.push(Restorable::Effects(crate::ids::EffectManagerHandle::fixture(12)));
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
        assert_eq!(valid.restorables.at(0), Some(Restorable::Effects(crate::ids::EffectManagerHandle::fixture(12))));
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
        fn load_rts(&mut self) -> fs::Result<()> {
            assert_eq!(self.at, 0);
            Ok(())
        }
        fn save_rts(&mut self) -> fs::Result<()> {
            assert_eq!(self.primitives, 0);
            self.base_saved = true;
            Ok(())
        }
    }
    impl SaveIo for File {
        fn transfer(&mut self, field: Primitive<'_>) -> fs::Result<()> {
            self.primitives += 1;
            if self.fail_at == Some(self.primitives) {
                return fs::Error::check(7);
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
            Ok(())
        }
    }
    fn sample() -> EeUnitsPhysicsSaved {
        EeUnitsPhysicsSaved {
            current_tick: 1234,
            f84: 0.25,
            ticks_per_game_second: 5.0,
            tick_seconds: 0.2,
            time_of_day_step: 0.01,
            game_clock: 1999.75,
            tick_time: 200.5,
            area_effects_clock: 3.5,
            tick_start_time: -5,
            previous_tick_start_time: 77,
            num_ticks_done: 9,
            ticks_to_process: 2,
            tick_gap_sum: 1,
            tick_gap_count: 2,
            tick_work_sum: 3,
            tick_work_count: 4,
            average_physics_update_time: -1,
            average_time_between_physics_ticks: 40,
            time_of_day_runs: true,
            civ_timer_first_warning: true,
            game_over: true,
            resource_timer_pending: true,
            ..Default::default()
        }
    }

    #[test]
    fn save_then_load_gives_the_saved_members() {
        let saved = sample();
        let mut f = File::default();
        assert_eq!(save(&mut f, &saved), Ok(()));
        assert!(f.base_saved);
        assert_eq!(f.values.len(), 24);
        let mut back = EeUnitsPhysicsSaved { shift_mode_clock: 8.0, auto_save_clock: 3, ..Default::default() };
        assert_eq!(load(&mut f, &mut back, SaveVersion::minor(0x110)), Ok(()));
        assert_eq!(f.at, 24);
        let mut want = saved;
        // the derived members; the unsaved ones keep their values
        want.tick_time_ms = 200; // lrintf(200.5): to even
        want.game_time = 1999;
        want.shift_mode_clock = 8.0;
        want.auto_save_clock = 3;
        assert_eq!(back, want);
    }

    #[test]
    fn a_saved_clock_that_stands_still_or_is_no_number_is_an_error() {
        let edits: [fn(&mut EeUnitsPhysicsSaved); 6] = [
            |s| s.tick_seconds = 0.0,
            |s| s.ticks_per_game_second = -5.0,
            |s| s.tick_time = f32::INFINITY,
            |s| s.game_clock = f32::NAN,
            |s| s.time_of_day_step = f32::NAN,
            |s| s.area_effects_clock = f32::NEG_INFINITY,
        ];
        for (n, edit) in edits.into_iter().enumerate() {
            let mut saved = sample();
            edit(&mut saved);
            let mut f = File::default();
            assert_eq!(save(&mut f, &saved), Ok(()));
            let before = EeUnitsPhysicsSaved { current_tick: 7, ..Default::default() };
            let mut back = before;
            assert_eq!(load(&mut f, &mut back, SaveVersion::minor(0x110)), Err(fs::Error::Failed), "edit {n}");
            assert_eq!(back, before);
        }
    }

    #[test]
    fn game_over_and_resource_timer_have_different_version_rules() {
        let mut file = File::default();
        save(&mut file, &sample()).unwrap();
        assert_eq!(file.values.len(), 24);
        for (version, size) in [
            (SaveVersion::minor(206), 22),
            (SaveVersion::minor(207), 23),
            (SaveVersion::minor(249), 23),
            (SaveVersion::minor(250), 24),
            (SaveVersion::CURRENT, 24),
            (SaveVersion::new(1, 0), 23),
            (SaveVersion::new(1, 249), 23),
            (SaveVersion::new(1, 250), 24),
        ] {
            let mut input = File { values: file.values.clone(), ..Default::default() };
            let mut saved = EeUnitsPhysicsSaved::default();
            load(&mut input, &mut saved, version).unwrap();
            assert_eq!(input.at, size, "{version:?}");
            assert_eq!(saved.game_over, size >= 23);
            assert_eq!(saved.resource_timer_pending, size == 24);
        }
    }

    #[test]
    fn the_eras_and_failures() {
        let saved = sample();
        let mut f = File::default();
        save(&mut f, &saved).unwrap();
        // before 0.250 (minor 0xfa) no resource timer: one value left
        let mut back = EeUnitsPhysicsSaved::default();
        assert_eq!(load(&mut f, &mut back, SaveVersion::minor(0xf9)), Ok(()));
        assert_eq!(f.at, 23);
        assert!(back.game_over && !back.resource_timer_pending);
        // up to 0.206 the game-over flag is not read and is cleared (here the next value is read as a bool anyway)
        let mut f2 = File { values: f.values[..22].to_vec(), ..Default::default() };
        let mut back = EeUnitsPhysicsSaved { game_over: true, ..Default::default() };
        assert_eq!(load(&mut f2, &mut back, SaveVersion::minor(0xce)), Ok(()));
        assert_eq!(f2.at, 22);
        assert!(!back.game_over);
        // a failed read stops the chain and is the result; the game-over flag still cleared in the old era
        let mut f3 = File { values: f.values.clone(), fail_at: Some(3), ..Default::default() };
        let mut back = EeUnitsPhysicsSaved { game_over: true, tick_seconds: 9.0, ..Default::default() };
        assert_eq!(load(&mut f3, &mut back, SaveVersion::minor(0xce)), Err(fs::Error::NoMoreFiles));
        assert_eq!((f3.primitives, back.f84, back.ticks_per_game_second, back.tick_seconds), (3, 0.25, 0.0, 9.0));
        assert!(!back.game_over);
        // a failed base load returns before anything
        struct Fails;
        impl SaveIo for Fails {
            fn transfer(&mut self, _: Primitive<'_>) -> fs::Result<()> {
                fs::Error::check(5)
            }
        }
        impl PhysicsSave for Fails {
            fn load_rts(&mut self) -> fs::Result<()> {
                Err(fs::Error::AlreadyOpen)
            }
            fn save_rts(&mut self) -> fs::Result<()> {
                Err(fs::Error::AlreadyOpen)
            }
        }
        let mut back = EeUnitsPhysicsSaved { game_over: true, ..Default::default() };
        assert_eq!(load(&mut Fails, &mut back, SaveVersion::minor(0xce)), Err(fs::Error::AlreadyOpen));
        assert!(back.game_over);
        // a failed write: the rest are not written
        let mut f4 = File { fail_at: Some(2), ..Default::default() };
        assert_eq!(save(&mut f4, &saved), Err(fs::Error::NoMoreFiles));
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
