//! The Low-Level Engine's Time Manager (`src/Low-Level Engine/Time Manager` before): the polled countdown
//! [`TimePoll`], the game's timer [`Timer`], and the clocks [`current_time`], [`TimeState::micro_time`] and
//! [`time_of_day`] with their initialisation.
//!
//! `TimePoll`'s shared frequency ([`TimeState::poll_frequency`]) is ONE value that every new poll overwrites (ticks
//! per millisecond, or per microsecond for a microsecond poll, or 1 without a counter), so a microsecond poll would
//! rescale every millisecond poll made before it. Every poll the game makes is a millisecond poll on the same
//! counter, so the shared value never changes after the first poll. A delay compares with the elapsed time signed.

use std::cell::Cell;
use std::sync::atomic::{AtomicBool, AtomicI64, AtomicU32, Ordering::Relaxed};
use std::sync::{Arc, Mutex, MutexGuard, PoisonError};
use std::time::Duration;

use crate::plat_core::time::{self as plat, SystemTimer};
use crate::ts::Event;

/// The platform clocks the Time Manager reads (`plat_core::time`).
pub trait Clock {
    /// Ticks per second, 0 without a counter.
    fn counter_frequency(&self) -> i64;
    fn counter_ticks(&self) -> i64;
    fn milliseconds(&self) -> u32;
}

/// The platform's clocks.
pub struct SystemClock;

impl Clock for SystemClock {
    fn counter_frequency(&self) -> i64 {
        plat::counter_frequency()
    }
    fn counter_ticks(&self) -> i64 {
        plat::counter_ticks()
    }
    fn milliseconds(&self) -> u32 {
        plat::milliseconds()
    }
}

/// The Time Manager's shared values: the polls' frequency and [`initialize`]'s time base.
pub struct TimeState {
    poll_frequency: AtomicI64,
    has_counter: AtomicBool,
    per_millisecond: AtomicI64,
    per_microsecond: AtomicU32,
}

impl TimeState {
    pub const fn new() -> Self {
        TimeState {
            poll_frequency: AtomicI64::new(0),
            has_counter: AtomicBool::new(false),
            per_millisecond: AtomicI64::new(0),
            per_microsecond: AtomicU32::new(0),
        }
    }
    /// The counter ticks per unit of the last poll made.
    pub fn poll_frequency(&self) -> i64 {
        self.poll_frequency.load(Relaxed)
    }
    /// (counter ticks per millisecond, per microsecond as an f32, has a counter)
    pub fn base(&self) -> (i64, f32, bool) {
        (
            self.per_millisecond.load(Relaxed),
            f32::from_bits(self.per_microsecond.load(Relaxed)),
            self.has_counter.load(Relaxed),
        )
    }

    /// [`initialize`] without the timer resolution: the counter's frequencies.
    pub fn initialize(&self, clock: &impl Clock) {
        let frequency = clock.counter_frequency();
        let has = frequency != 0;
        self.has_counter.store(has, Relaxed);
        if has {
            self.per_millisecond.store(frequency / 1000, Relaxed);
            self.per_microsecond.store((frequency as f32 * 0.000001f32).to_bits(), Relaxed);
        }
    }

    /// Milliseconds on the counter (the millisecond clock without one), or `pinned` (EE-SIM's scripted editor).
    pub fn time(&self, clock: &impl Clock, pinned: Option<u32>) -> u32 {
        if let Some(pinned) = pinned {
            return pinned;
        }
        if self.has_counter.load(Relaxed) {
            // 32-bit milliseconds on every data model: the times go into 32-bit message fields
            return (clock.counter_ticks() / self.per_millisecond.load(Relaxed)) as u32;
        }
        clock.milliseconds()
    }

    /// Microseconds from the counter (an f32 division, truncated), milliseconds without one.
    pub fn micro_time(&self, clock: &impl Clock) -> i64 {
        if self.has_counter.load(Relaxed) {
            let per_us = f32::from_bits(self.per_microsecond.load(Relaxed));
            // in range for any counter value (2^62 ticks over at least 1 tick per microsecond)
            return (clock.counter_ticks() as f32 / per_us) as i64;
        }
        clock.milliseconds() as i64
    }
}

impl Default for TimeState {
    fn default() -> Self {
        Self::new()
    }
}

/// The game's Time Manager state.
pub static TIME: TimeState = TimeState::new();

thread_local! {
    /// The time pinned on this thread (EE-SIM's scripted editor).
    static PINNED: Cell<Option<u32>> = const { Cell::new(None) };
}

/// The unit of a [`TimePoll`]'s delay.
#[repr(u32)]
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum TimeUnit {
    #[default]
    Milliseconds = 0,
    Microseconds = 1,
}

/// A polled countdown on the counter (or the millisecond clock without one): the whole periods passed since the
/// last poll. Embedded by value in game records, so it stays a plain `Copy` record.
#[repr(C)]
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub struct TimePoll {
    /// Counter ticks (or milliseconds) at the start of the current period.
    pub start_time: i64,
    /// The time already elapsed in the period when paused (0: not paused).
    pub pause_remaining: i64,
    pub time_unit: TimeUnit,
    pub time_delay: u32,
    /// The system has a high-resolution counter.
    pub use_counter: bool,
    pub running: bool,
}

impl TimePoll {
    /// A poll firing every `delay` `unit`s; sets the shared frequency.
    pub fn new(state: &TimeState, clock: &impl Clock, mut delay: u32, unit: TimeUnit, start: bool) -> Self {
        let divisor: i64 = match unit {
            TimeUnit::Milliseconds => 1000,
            TimeUnit::Microseconds => 1_000_000,
        };
        let frequency = clock.counter_frequency();
        let mut poll = TimePoll::default();
        if frequency != 0 {
            poll.use_counter = true;
            state.poll_frequency.store(frequency / divisor, Relaxed);
            poll.start_time = clock.counter_ticks();
        } else {
            // the millisecond clock counts milliseconds: only a microsecond delay is converted (at least 1)
            if unit == TimeUnit::Microseconds {
                delay /= 1000;
            }
            if delay == 0 {
                delay = 1;
            }
            state.poll_frequency.store(1, Relaxed);
            poll.start_time = clock.milliseconds() as i64;
            poll.use_counter = false;
        }
        poll.pause_remaining = 0;
        poll.time_unit = unit;
        poll.running = false;
        poll.time_delay = delay;
        if start {
            poll.start(clock);
        }
        poll
    }

    pub fn is_paused(&self) -> bool {
        self.running && self.pause_remaining > 0
    }

    pub fn set_time_delay(&mut self, delay: u32) {
        self.time_delay = if delay > 0 { delay } else { 1 };
    }

    /// (now, the result's scale): the millisecond clock reads a microsecond poll's time in thousands.
    fn now(&self, clock: &impl Clock) -> (i64, u32) {
        if self.use_counter {
            (clock.counter_ticks(), 1)
        } else {
            (clock.milliseconds() as i64, if self.time_unit == TimeUnit::Microseconds { 1000 } else { 1 })
        }
    }

    /// The time left in the current period (0 when stopped).
    pub fn time_left(&self, state: &TimeState, clock: &impl Clock) -> u32 {
        let mut left: u32 = 0;
        let mut scale: u32 = 1;
        if self.running {
            let (now, s) = self.now(clock);
            scale = s;
            let elapsed = now.wrapping_sub(self.start_time) / state.poll_frequency();
            if elapsed < self.time_delay as i64 {
                left = self.time_delay.wrapping_sub(elapsed as u32);
            }
        }
        scale.wrapping_mul(left)
    }

    /// Remembers the time already elapsed in the current period.
    pub fn pause(&mut self, state: &TimeState, clock: &impl Clock) {
        self.pause_remaining = self.time_delay.wrapping_sub(self.time_left(state, clock)) as i64;
    }

    /// The whole periods passed since the last poll; the start advances by them (0 when stopped or paused).
    pub fn poll(&mut self, state: &TimeState, clock: &impl Clock) -> u32 {
        let mut count: u32 = 0;
        let mut scale: u32 = 1;
        if self.running && self.pause_remaining == 0 {
            let (now, s) = self.now(clock);
            scale = s;
            let frequency = state.poll_frequency();
            let start = self.start_time;
            let elapsed = now.wrapping_sub(start) / frequency;
            count = (elapsed / self.time_delay as i64) as u32;
            if count != 0 {
                let remainder = (elapsed as u32).wrapping_sub(self.time_delay.wrapping_mul(count));
                self.start_time = start.wrapping_add(elapsed.wrapping_sub(remainder as i64).wrapping_mul(frequency));
            }
        }
        scale.wrapping_mul(count)
    }

    /// Continues a paused poll's period from the part that had elapsed when it was paused.
    pub fn resume(&mut self, state: &TimeState, clock: &impl Clock) {
        if self.pause_remaining <= 0 || !self.running {
            return;
        }
        if self.use_counter {
            self.start_time =
                clock.counter_ticks().wrapping_sub(self.pause_remaining.wrapping_mul(state.poll_frequency()));
        } else {
            self.start_time = (clock.milliseconds() as i64).wrapping_sub(self.pause_remaining);
        }
        self.pause_remaining = 0;
    }

    /// Starts the poll if it is not running, its period beginning now.
    pub fn start(&mut self, clock: &impl Clock) {
        if self.running {
            return;
        }
        self.pause_remaining = 0;
        self.running = true;
        self.start_time = if self.use_counter { clock.counter_ticks() } else { clock.milliseconds() as i64 };
    }
}

/// Why a [`Timer`] call did nothing.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum TimerError {
    /// The timer runs: stop it first.
    Busy,
    /// The timer does not run.
    NotRunning,
    /// The timer has no callback or event to fire.
    NoTarget,
    /// The system timer could not be started.
    Refused,
}

impl std::fmt::Display for TimerError {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.write_str(match self {
            TimerError::Busy => "the timer runs",
            TimerError::NotRunning => "the timer does not run",
            TimerError::NoTarget => "the timer has no callback or event",
            TimerError::Refused => "the system timer could not be started",
        })
    }
}

impl std::error::Error for TimerError {}

/// What a [`Timer`] fires.
#[derive(Clone)]
pub enum TimerTarget {
    /// A callback, called on the timer's thread.
    Callback(Arc<dyn Fn() + Send + Sync>),
    /// An event to set.
    Event(Arc<Event>),
}

impl std::fmt::Debug for TimerTarget {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            TimerTarget::Callback(_) => f.write_str("Callback"),
            TimerTarget::Event(_) => f.write_str("Event"),
        }
    }
}

#[derive(Debug)]
struct TimerInner {
    target: Option<TimerTarget>,
    interval: Duration,
    repeating: bool,
    /// The running system timer.
    system: Option<SystemTimer>,
}

/// `TMTimer`: a system timer that calls a callback or sets an event, once or periodically, and measures the time
/// since it last started. Its settings change only while it is stopped. Dropping it stops it.
#[derive(Debug)]
pub struct Timer {
    inner: Mutex<TimerInner>,
    /// [`plat::milliseconds`] when the timer started, or last fired a repeating callback.
    start_time: Arc<AtomicU32>,
}

impl Timer {
    /// A stopped timer with no callback or event.
    pub fn new(interval: Duration, repeating: bool) -> Self {
        Timer {
            inner: Mutex::new(TimerInner { target: None, interval, repeating, system: None }),
            start_time: Arc::new(AtomicU32::new(0)),
        }
    }

    fn lock(&self) -> MutexGuard<'_, TimerInner> {
        self.inner.lock().unwrap_or_else(PoisonError::into_inner)
    }

    /// The timer runs: started and not stopped, and not a one-shot timer that fired.
    pub fn is_running(&self) -> bool {
        Self::running(&self.lock())
    }

    fn running(inner: &TimerInner) -> bool {
        inner.system.as_ref().is_some_and(SystemTimer::is_running)
    }

    /// Runs `set` unless the timer runs.
    fn when_stopped(&self, set: impl FnOnce(&mut TimerInner)) -> Result<(), TimerError> {
        let mut inner = self.lock();
        if Self::running(&inner) {
            return Err(TimerError::Busy);
        }
        set(&mut inner);
        Ok(())
    }

    /// What the timer fires (none: it cannot start).
    pub fn set_target(&self, target: Option<TimerTarget>) -> Result<(), TimerError> {
        self.when_stopped(|inner| inner.target = target)
    }
    pub fn set_callback(&self, callback: impl Fn() + Send + Sync + 'static) -> Result<(), TimerError> {
        self.set_target(Some(TimerTarget::Callback(Arc::new(callback))))
    }
    pub fn set_event(&self, event: Arc<Event>) -> Result<(), TimerError> {
        self.set_target(Some(TimerTarget::Event(event)))
    }
    /// The interval (a system timer's is at least 1 ms).
    pub fn set_interval(&self, interval: Duration) -> Result<(), TimerError> {
        self.when_stopped(|inner| inner.interval = interval)
    }
    pub fn set_repeating(&self, repeating: bool) -> Result<(), TimerError> {
        self.when_stopped(|inner| inner.repeating = repeating)
    }

    /// Starts the system timer.
    pub fn start(&self) -> Result<(), TimerError> {
        let mut inner = self.lock();
        if Self::running(&inner) {
            return Err(TimerError::Busy);
        }
        let target = inner.target.clone().ok_or(TimerError::NoTarget)?;
        self.start_time.store(plat::milliseconds(), Relaxed);
        let (interval, repeating) = (inner.interval, inner.repeating);
        let system = match target {
            TimerTarget::Event(event) => SystemTimer::event(interval, repeating, event),
            TimerTarget::Callback(callback) => {
                let start_time = Arc::clone(&self.start_time);
                SystemTimer::callback(interval, repeating, move || {
                    if repeating {
                        start_time.store(plat::milliseconds(), Relaxed); // the elapsed time from this firing
                    }
                    callback();
                })
            }
        };
        inner.system = Some(system.map_err(|_| TimerError::Refused)?);
        Ok(())
    }

    /// Stops the timer.
    pub fn stop(&self) -> Result<(), TimerError> {
        self.stop_elapsed().map(drop)
    }

    /// Stops the timer -> the time since it started (or last fired, repeating with a callback).
    pub fn stop_elapsed(&self) -> Result<Duration, TimerError> {
        let now = plat::milliseconds();
        let system = self.lock().system.take().ok_or(TimerError::NotRunning)?;
        if !system.stop() {
            return Err(TimerError::NotRunning);
        }
        Ok(Duration::from_millis(u64::from(now.wrapping_sub(self.start_time.load(Relaxed)))))
    }
}

/// `TMInitialize`: the 1 ms timer resolution and the counter's frequencies.
pub fn initialize() {
    plat::begin_period(1);
    TIME.initialize(&SystemClock);
}

/// [`initialize`], then [`shutdown`] registered with the engine's shutdown list.
pub fn system_initialize() {
    initialize();
    crate::util::system::register_shutdown(shutdown);
}

/// The Time Manager's shutdown: the timer resolution restored.
pub fn shutdown(_forced: bool) {
    plat::end_period(1);
}

/// `TMGetTime`: milliseconds (32 bits on every data model), or the time pinned on this thread.
pub fn current_time() -> u32 {
    TIME.time(&SystemClock, PINNED.with(Cell::get))
}

/// Pins [`current_time`] on the calling thread to `time` (None: the clock again). TEST ONLY: EE-SIM's scripted
/// editor.
pub fn pin_time(time: Option<u32>) {
    PINNED.with(|p| p.set(time))
}

/// The local time of day, the month counted from 0.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub struct TimeOfDay {
    /// 0 to 11.
    pub month: u32,
    pub day: u32,
    pub year: u32,
    pub hour: u32,
    pub minute: u32,
    pub second: u32,
}

impl TimeOfDay {
    pub fn from_local(t: &plat::DateTime) -> Self {
        TimeOfDay {
            month: u32::from(t.month).wrapping_sub(1),
            day: t.day.into(),
            year: t.year.into(),
            hour: t.hour.into(),
            minute: t.minute.into(),
            second: t.second.into(),
        }
    }
}

/// The local time of day.
pub fn time_of_day() -> TimeOfDay {
    TimeOfDay::from_local(&plat::local_time())
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::sync::atomic::AtomicUsize;

    #[derive(Default)]
    pub(crate) struct FakeClock {
        pub frequency: Cell<i64>,
        pub ticks: Cell<i64>,
        pub ms: Cell<u32>,
    }
    impl Clock for FakeClock {
        fn counter_frequency(&self) -> i64 {
            self.frequency.get()
        }
        fn counter_ticks(&self) -> i64 {
            self.ticks.get()
        }
        fn milliseconds(&self) -> u32 {
            self.ms.get()
        }
    }

    #[test]
    fn poll_layout_is_a_plain_record() {
        assert_eq!(std::mem::size_of::<TimePoll>(), 0x20);
        assert_eq!(std::mem::align_of::<TimePoll>(), 8);
        assert_eq!(std::mem::offset_of!(TimePoll, time_unit), 0x10);
        assert_eq!(std::mem::offset_of!(TimePoll, running), 0x19);
    }

    #[test]
    fn a_millisecond_poll_counts_whole_periods() {
        let state = TimeState::new();
        let clock = FakeClock::default();
        clock.frequency.set(10_000_000);
        clock.ticks.set(5_000);
        let mut p = TimePoll::new(&state, &clock, 100, TimeUnit::Milliseconds, true);
        assert_eq!(state.poll_frequency(), 10_000);
        clock.ticks.set(5_000 + 250 * 10_000);
        assert_eq!(p.time_left(&state, &clock), 0);
        assert_eq!(p.poll(&state, &clock), 2);
        assert_eq!(p.start_time, 5_000 + 200 * 10_000);
        assert_eq!(p.time_left(&state, &clock), 50);
        p.pause(&state, &clock);
        assert!(p.is_paused());
        assert_eq!(p.poll(&state, &clock), 0);
        clock.ticks.set(clock.ticks.get() + 1_000 * 10_000);
        p.resume(&state, &clock);
        assert_eq!(p.time_left(&state, &clock), 50);
    }

    #[test]
    fn a_stopped_poll_counts_nothing_until_started() {
        let state = TimeState::new();
        let clock = FakeClock::default();
        clock.frequency.set(1_000_000);
        let mut p = TimePoll::new(&state, &clock, 10, TimeUnit::Milliseconds, false);
        clock.ticks.set(100_000);
        assert_eq!((p.poll(&state, &clock), p.time_left(&state, &clock)), (0, 0));
        assert!(!p.is_paused());
        p.start(&clock);
        clock.ticks.set(105_000);
        assert_eq!(p.time_left(&state, &clock), 5);
        p.start(&clock); // running: the period goes on
        clock.ticks.set(125_000);
        assert_eq!(p.poll(&state, &clock), 2);
        p.set_time_delay(0);
        assert_eq!(p.time_delay, 1);
    }

    #[test]
    fn a_microsecond_poll_rescales_the_shared_frequency() {
        let state = TimeState::new();
        let clock = FakeClock::default();
        clock.frequency.set(10_000_000);
        let _ms = TimePoll::new(&state, &clock, 100, TimeUnit::Milliseconds, false);
        assert_eq!(state.poll_frequency(), 10_000);
        let _us = TimePoll::new(&state, &clock, 100, TimeUnit::Microseconds, false);
        assert_eq!(state.poll_frequency(), 10);
    }

    #[test]
    fn without_a_counter_a_microsecond_delay_becomes_milliseconds() {
        let state = TimeState::new();
        let clock = FakeClock::default();
        clock.ms.set(1000);
        let mut p = TimePoll::new(&state, &clock, 2500, TimeUnit::Microseconds, true);
        assert_eq!(p.time_delay, 2);
        clock.ms.set(1001);
        assert_eq!(p.time_left(&state, &clock), 1000);
        clock.ms.set(1004);
        assert_eq!(p.poll(&state, &clock), 2000);
        let p0 = TimePoll::new(&state, &clock, 999, TimeUnit::Microseconds, false);
        assert_eq!(p0.time_delay, 1);
    }

    #[test]
    fn time_follows_the_pin_and_the_counter() {
        let state = TimeState::new();
        let clock = FakeClock::default();
        clock.ms.set(77);
        assert_eq!(state.time(&clock, None), 77);
        assert_eq!(state.micro_time(&clock), 77, "milliseconds without a counter");
        clock.frequency.set(3_579_545);
        clock.ticks.set(3_579_545 * 10);
        state.initialize(&clock);
        assert_eq!(state.base().0, 3_579);
        assert!(state.base().2);
        assert_eq!(state.time(&clock, None), 10_001); // 3,579 ticks per millisecond
        assert_eq!(state.time(&clock, Some(42)), 42);
        assert!((state.micro_time(&clock) - 10_000_000).abs() <= 1);
    }

    #[test]
    fn the_pin_is_the_calling_threads() {
        pin_time(Some(1234));
        assert_eq!(current_time(), 1234);
        std::thread::spawn(|| assert_eq!(PINNED.with(Cell::get), None)).join().unwrap();
        pin_time(None);
        assert_eq!(PINNED.with(Cell::get), None);
    }

    #[test]
    fn the_time_of_day_counts_months_from_0() {
        let t = plat::DateTime { year: 2026, month: 1, day: 5, hour: 9, minute: 3, second: 7, ..Default::default() };
        assert_eq!(
            TimeOfDay::from_local(&t),
            TimeOfDay { month: 0, day: 5, year: 2026, hour: 9, minute: 3, second: 7 }
        );
    }

    /// Polls `done` every millisecond for up to 20 s (a loaded machine keeps timer threads off the CPU).
    fn eventually(done: impl Fn() -> bool) -> bool {
        let start = std::time::Instant::now();
        while !done() {
            if start.elapsed() > Duration::from_secs(20) {
                return false;
            }
            std::thread::sleep(Duration::from_millis(1));
        }
        true
    }

    #[test]
    fn a_timer_is_busy_while_running_and_reports_its_elapsed_time() {
        let t = Timer::new(Duration::from_secs(3600), true);
        assert_eq!(t.start(), Err(TimerError::NoTarget));
        assert_eq!(t.stop(), Err(TimerError::NotRunning));
        let event = Arc::new(Event::new(false));
        t.set_event(Arc::clone(&event)).unwrap();
        t.start().unwrap();
        assert!(t.is_running());
        assert_eq!(t.set_interval(Duration::from_millis(5)), Err(TimerError::Busy));
        assert_eq!(t.set_repeating(false), Err(TimerError::Busy));
        assert_eq!(t.set_target(None), Err(TimerError::Busy));
        assert_eq!(t.start(), Err(TimerError::Busy));
        std::thread::sleep(Duration::from_millis(20));
        let elapsed = t.stop_elapsed().unwrap();
        assert!(elapsed >= Duration::from_millis(15) && elapsed < Duration::from_secs(60), "{elapsed:?}");
        assert!(!t.is_running());
        assert_eq!(t.stop(), Err(TimerError::NotRunning));
        assert!(!event.wait_timeout(0), "an hour's timer did not fire");
    }

    #[test]
    fn a_repeating_callback_timer_fires_until_stopped() {
        let ticks = Arc::new(AtomicUsize::new(0));
        let t = Timer::new(Duration::from_millis(2), true);
        let theirs = Arc::clone(&ticks);
        t.set_callback(move || {
            theirs.fetch_add(1, Relaxed);
        })
        .unwrap();
        t.start().unwrap();
        assert!(eventually(|| ticks.load(Relaxed) >= 3));
        t.stop().unwrap();
        let count = ticks.load(Relaxed);
        std::thread::sleep(Duration::from_millis(30));
        assert!(ticks.load(Relaxed) - count <= 1, "stopped (one may have been in flight)");
        // and starts again, with a new interval
        t.set_interval(Duration::from_millis(1)).unwrap();
        t.start().unwrap();
        assert!(eventually(|| ticks.load(Relaxed) >= count + 3));
    }

    #[test]
    fn a_one_shot_timer_is_stopped_once_it_fired() {
        let event = Arc::new(Event::new(false));
        let t = Timer::new(Duration::from_millis(1), false);
        t.set_event(Arc::clone(&event)).unwrap();
        t.start().unwrap();
        assert!(event.wait_timeout(20_000));
        assert!(eventually(|| !t.is_running()));
        assert_eq!(t.stop(), Err(TimerError::NotRunning));
        t.start().unwrap(); // and can start again
        assert!(event.wait_timeout(20_000));
    }

    #[test]
    fn a_dropped_timer_stops() {
        let ticks = Arc::new(AtomicUsize::new(0));
        let t = Timer::new(Duration::from_millis(1), true);
        let theirs = Arc::clone(&ticks);
        t.set_callback(move || {
            theirs.fetch_add(1, Relaxed);
        })
        .unwrap();
        t.start().unwrap();
        assert!(eventually(|| ticks.load(Relaxed) >= 1));
        drop(t);
        let count = ticks.load(Relaxed);
        std::thread::sleep(Duration::from_millis(30));
        assert!(ticks.load(Relaxed) - count <= 1);
    }
}
