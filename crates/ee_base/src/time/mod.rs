//! The game's time: the polled countdown [`TimePoll`], the game's timer [`Timer`], and the clocks [`current_time`]
//! and [`time_of_day`]. All read the platform's counter (`plat_core::time`), which counts nanoseconds.

use std::cell::Cell;
use std::sync::atomic::{AtomicU32, Ordering::Relaxed};
use std::sync::{Arc, Mutex, MutexGuard, PoisonError};
use std::time::Duration;

use crate::plat_core::time::{self as plat, SystemTimer};
use crate::ts::Event;

/// The counter's ticks in a millisecond.
const TICKS_PER_MILLISECOND: i64 = plat::COUNTER_FREQUENCY / 1000;

thread_local! {
    /// The time pinned on this thread (EE-SIM's scripted editor).
    static PINNED: Cell<Option<u32>> = const { Cell::new(None) };
}

/// A countdown that repeats: polling it counts the whole periods passed since the last poll that counted one.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub struct TimePoll {
    /// The counter's ticks at the start of the current period (None: stopped).
    period_start: Option<i64>,
    period_ms: u32,
}

impl TimePoll {
    /// A stopped countdown of `period_ms` milliseconds (at least 1).
    pub fn new(period_ms: u32) -> Self {
        TimePoll { period_start: None, period_ms: period_ms.max(1) }
    }

    pub fn is_running(&self) -> bool {
        self.period_start.is_some()
    }

    /// Starts it if it is stopped, its period beginning now.
    pub fn start(&mut self) {
        self.start_at(plat::counter_ticks());
    }

    /// [`TimePoll::start`] at a counter value.
    pub fn start_at(&mut self, now: i64) {
        self.period_start.get_or_insert(now);
    }

    pub fn stop(&mut self) {
        self.period_start = None;
    }

    /// The whole periods passed since the last poll; the start advances by them (0 when stopped).
    pub fn poll(&mut self) -> u32 {
        self.poll_at(plat::counter_ticks())
    }

    /// [`TimePoll::poll`] at a counter value.
    pub fn poll_at(&mut self, now: i64) -> u32 {
        let Some(start) = &mut self.period_start else { return 0 };
        let period = i64::from(self.period_ms.max(1)) * TICKS_PER_MILLISECOND;
        let count = (now - *start) / period;
        *start += count * period;
        count as u32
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

/// Asks for the 1 ms timer resolution until the engine's shutdown.
pub fn system_initialize() {
    plat::begin_period(1);
    crate::util::system::register_shutdown(|_forced| plat::end_period(1));
}

/// The game's clock in milliseconds (it wraps after 49 days), or the time pinned on this thread.
pub fn current_time() -> u32 {
    PINNED.get().unwrap_or_else(|| (plat::counter_ticks() / TICKS_PER_MILLISECOND) as u32)
}

/// Pins [`current_time`] on the calling thread to `time` (None: the clock again). TEST ONLY: EE-SIM's scripted
/// editor.
pub fn pin_time(time: Option<u32>) {
    PINNED.set(time)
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

    /// The counter at `ms` milliseconds.
    fn at(ms: i64) -> i64 {
        ms * TICKS_PER_MILLISECOND
    }

    #[test]
    fn a_poll_counts_whole_periods() {
        let mut p = TimePoll::new(100);
        p.start_at(at(5));
        assert_eq!(p.poll_at(at(104)), 0);
        assert_eq!(p.poll_at(at(255)), 2);
        assert_eq!(p.period_start, Some(at(205)));
        assert_eq!(p.poll_at(at(305) - 1), 0);
        assert_eq!(p.poll_at(at(305)), 1);
    }

    #[test]
    fn a_stopped_poll_counts_nothing_until_started() {
        let mut p = TimePoll::new(10);
        assert_eq!((p.poll_at(at(100)), p.is_running()), (0, false));
        p.start_at(at(100));
        assert!(p.is_running());
        p.start_at(at(105)); // running: the period goes on
        assert_eq!(p.poll_at(at(125)), 2);
        p.stop();
        assert_eq!((p.poll_at(at(500)), p.is_running()), (0, false));
        // a period is at least a millisecond
        let mut p = TimePoll::new(0);
        p.start_at(at(1));
        assert_eq!(p.poll_at(at(4)), 3);
    }

    #[test]
    fn the_pin_is_the_calling_threads() {
        pin_time(Some(1234));
        assert_eq!(current_time(), 1234);
        std::thread::spawn(|| assert_eq!(PINNED.get(), None)).join().unwrap();
        pin_time(None);
        assert_eq!(PINNED.get(), None);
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
        // the platform clock's tests set the harness factor and reset it, which moves `plat::milliseconds` under a
        // running timer (an elapsed of -9.5 s wrapped to 4294957 s): hold the guard they hold
        let _clock = crate::plat_core::test_globals();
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
