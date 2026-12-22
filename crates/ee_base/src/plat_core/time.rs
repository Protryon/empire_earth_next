//! `platform/PlatTime.h`: clocks, sleep, local time and system timers, on std on every platform.
//!
//! The clocks count from the first read of any of them (a process-wide [`Instant`]); the counter ticks in
//! nanoseconds. Sleeps are `std::thread::sleep` (high resolution on Windows too). A system timer
//! ([`SystemTimer`]) is a thread of its own that waits for [`Instant`] deadlines, then runs its action (a closure,
//! or an event to set). Only two Windows calls remain: `GetLocalTime` (std has no local time zone) and
//! `timeBeginPeriod`/`timeEndPeriod` ([`begin_period`]: a best effort, it makes the scheduler's waits, which the
//! timers' longer waits are, wake within a millisecond).
//!
//! The harness clock (`set_time_factor`, `sim_clock`): with a factor set, the clocks here run that many times
//! faster and the sleeps, timer intervals and wait timeouts last that much less real time. Without one, every
//! function reads and waits in real time.

use crate::plat_core::sim_clock;
use crate::ts::Event;
use std::sync::{Arc, Condvar, Mutex, MutexGuard, OnceLock, PoisonError};
use std::time::{Duration, Instant, SystemTime, UNIX_EPOCH};

/// `DateTime`: local date and time fields.
#[derive(Debug, Default, Clone, Copy, PartialEq, Eq)]
pub struct DateTime {
    pub year: u16,
    pub month: u16,
    pub day_of_week: u16,
    pub day: u16,
    pub hour: u16,
    pub minute: u16,
    pub second: u16,
    pub milliseconds: u16,
}

/// FILETIME units (100 ns since 1601-01-01) of a Unix time.
fn filetime_of_unix(seconds: u64, nanoseconds: u64) -> u64 {
    (seconds + 11_644_473_600) * 10_000_000 + nanoseconds / 100
}

// ---- the real clocks

static ORIGIN: OnceLock<Instant> = OnceLock::new();

/// Real nanoseconds since the clocks' origin.
fn real_nanoseconds() -> u64 {
    ORIGIN.get_or_init(Instant::now).elapsed().as_nanos() as u64
}

/// The counter's ticks per second: it counts nanoseconds.
const COUNTER_FREQUENCY: i64 = 1_000_000_000;

pub fn milliseconds() -> u32 {
    match sim_clock::scale() {
        Some(scale) => scale.milliseconds(real_nanoseconds() as i64),
        None => (real_nanoseconds() / 1_000_000) as u32,
    }
}

pub fn milliseconds64() -> u64 {
    match sim_clock::scale() {
        Some(scale) => scale.milliseconds64(real_nanoseconds() as i64),
        None => real_nanoseconds() / 1_000_000,
    }
}

/// Counter ticks per second (never 0).
pub fn counter_frequency() -> i64 {
    COUNTER_FREQUENCY
}

pub fn counter_ticks() -> i64 {
    match sim_clock::scale() {
        Some(scale) => scale.counter(real_nanoseconds() as i64),
        None => real_nanoseconds() as i64,
    }
}

/// Sleeps `milliseconds` (of the harness clock when a factor is set); 0 yields the processor.
pub fn sleep(milliseconds: u32) {
    match sim_clock::real_timeout_nanoseconds(milliseconds) {
        Some(nanoseconds) => std::thread::sleep(Duration::from_nanos(nanoseconds)),
        None if milliseconds == 0 => std::thread::yield_now(),
        None => std::thread::sleep(Duration::from_millis(u64::from(milliseconds))),
    }
}

/// The harness clock (platform/PlatSim.h `set_time_factor`, TEST ONLY) runs `num`/`den` times real time from
/// now on -> false for a factor outside 1/1000..4096, and nothing changes.
pub fn set_time_factor(num: u32, den: u32) -> bool {
    let real = (real_nanoseconds() as i64, COUNTER_FREQUENCY);
    let now = (counter_ticks(), milliseconds(), milliseconds64());
    sim_clock::set(num, den, real, now)
}

/// The harness clock's factor in force (1/1 when none was set).
pub fn time_factor() -> (u32, u32) {
    sim_clock::scale().map_or((1, 1), |s| (s.num, s.den))
}

/// Asks for a system timer resolution of `milliseconds` (Windows; nothing elsewhere). Pair with [`end_period`].
pub fn begin_period(milliseconds: u32) {
    #[cfg(windows)]
    // SAFETY: a plain integer; a period out of range is refused
    unsafe {
        windows_sys::Win32::Media::timeBeginPeriod(milliseconds);
    }
    #[cfg(not(windows))]
    let _ = milliseconds;
}

/// Ends a [`begin_period`].
pub fn end_period(milliseconds: u32) {
    #[cfg(windows)]
    // SAFETY: a plain integer; a period out of range is refused
    unsafe {
        windows_sys::Win32::Media::timeEndPeriod(milliseconds);
    }
    #[cfg(not(windows))]
    let _ = milliseconds;
}

/// The local date and time (never scaled).
#[cfg(windows)]
pub fn local_time() -> DateTime {
    use windows_sys::Win32::Foundation::SYSTEMTIME;
    let mut time = std::mem::MaybeUninit::<SYSTEMTIME>::uninit();
    // SAFETY: `GetLocalTime` always writes the whole `SYSTEMTIME` it is given
    let time = unsafe {
        windows_sys::Win32::System::SystemInformation::GetLocalTime(time.as_mut_ptr());
        time.assume_init()
    };
    DateTime {
        year: time.wYear,
        month: time.wMonth,
        day_of_week: time.wDayOfWeek,
        day: time.wDay,
        hour: time.wHour,
        minute: time.wMinute,
        second: time.wSecond,
        milliseconds: time.wMilliseconds,
    }
}

/// The local date and time (never scaled).
#[cfg(unix)]
pub fn local_time() -> DateTime {
    let now = SystemTime::now().duration_since(UNIX_EPOCH).unwrap_or_default();
    let seconds = now.as_secs() as libc::time_t;
    // SAFETY: `tm` is plain data (zero is valid, and stays when the call fails); both pointers are to locals
    let local = unsafe {
        let mut local: libc::tm = std::mem::zeroed();
        libc::localtime_r(&seconds, &mut local);
        local
    };
    DateTime {
        year: (local.tm_year + 1900) as u16,
        month: (local.tm_mon + 1) as u16,
        day_of_week: local.tm_wday as u16,
        day: local.tm_mday as u16,
        hour: local.tm_hour as u16,
        minute: local.tm_min as u16,
        second: local.tm_sec.min(59) as u16, // no leap second
        milliseconds: now.subsec_millis() as u16,
    }
}

/// The wall clock in FILETIME units (100 ns since 1601-01-01, UTC; never scaled).
pub fn wall_clock_100ns() -> u64 {
    SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map_or(0, |d| filetime_of_unix(d.as_secs(), u64::from(d.subsec_nanos())))
}

// ---- system timers

/// What a [`SystemTimer`] does each time it fires, on the timer's own thread.
pub enum TimerAction {
    Callback(Box<dyn FnMut() + Send>),
    Event(Arc<Event>),
}

impl TimerAction {
    fn run(&mut self) {
        match self {
            TimerAction::Callback(callback) => callback(),
            TimerAction::Event(event) => event.set(),
        }
    }
}

impl std::fmt::Debug for TimerAction {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            TimerAction::Callback(_) => f.write_str("Callback"),
            TimerAction::Event(_) => f.write_str("Event"),
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum TimerState {
    Running,
    /// A one-shot timer that fired.
    Fired,
    Stopped,
}

#[derive(Debug)]
struct TimerShared {
    state: Mutex<TimerState>,
    wake: Condvar,
}

impl TimerShared {
    fn lock(&self) -> MutexGuard<'_, TimerState> {
        self.state.lock().unwrap_or_else(PoisonError::into_inner)
    }
}

/// The waits of a timer longer than this are made on a condition variable (woken by a stop) up to this much before
/// the deadline, the rest by a precise sleep: a condition variable's timeout on Windows is in whole milliseconds at
/// the scheduler's resolution (15.6 ms without [`begin_period`]), and a scaled timer's period may be well under a
/// millisecond.
const PRECISE_SLEEP: Duration = Duration::from_millis(16);

/// A periodic timer's next due time: the last due time plus the interval (it keeps its phase), or from now when it
/// fell far behind (a suspended process: no burst of catch-ups).
fn next_due(due: Instant, interval: Duration, now: Instant) -> Instant {
    let next = due + interval;
    if next < now {
        now + interval
    } else {
        next
    }
}

/// The real duration of a timer's interval: at least a millisecond, of the harness clock when a factor is set.
fn real_interval(interval: Duration) -> Duration {
    let interval = interval.max(Duration::from_millis(1));
    sim_clock::scale().map_or(interval, |scale| scale.real_duration(interval))
}

/// A system timer: runs its [`TimerAction`] once or periodically on a thread of its own until stopped or dropped.
/// A periodic timer keeps its phase. An action in progress when the timer is stopped runs to its end; none starts
/// after [`SystemTimer::stop`] returns.
#[derive(Debug)]
pub struct SystemTimer {
    shared: Arc<TimerShared>,
}

impl SystemTimer {
    /// Starts a timer that first fires `interval` from now (at least 1 ms; of the harness clock when a factor is
    /// set) -> the error of the thread's creation.
    pub fn start(interval: Duration, periodic: bool, action: TimerAction) -> std::io::Result<SystemTimer> {
        let shared = Arc::new(TimerShared { state: Mutex::new(TimerState::Running), wake: Condvar::new() });
        let period = real_interval(interval);
        let deadline = Instant::now() + period;
        let theirs = Arc::clone(&shared);
        std::thread::Builder::new()
            .name("timer".into())
            .spawn(move || run(&theirs, deadline, period, periodic, action))?;
        Ok(SystemTimer { shared })
    }

    /// A timer that calls `callback`.
    pub fn callback(
        interval: Duration,
        periodic: bool,
        callback: impl FnMut() + Send + 'static,
    ) -> std::io::Result<SystemTimer> {
        Self::start(interval, periodic, TimerAction::Callback(Box::new(callback)))
    }

    /// A timer that sets `event`.
    pub fn event(interval: Duration, periodic: bool, event: Arc<Event>) -> std::io::Result<SystemTimer> {
        Self::start(interval, periodic, TimerAction::Event(event))
    }

    /// Stops the timer -> false when it was not running (stopped before, or a one-shot timer that fired).
    pub fn stop(&self) -> bool {
        let mut state = self.shared.lock();
        let was = *state == TimerState::Running;
        if was {
            *state = TimerState::Stopped;
            self.shared.wake.notify_all();
        }
        was
    }

    /// The timer will fire again.
    pub fn is_running(&self) -> bool {
        *self.shared.lock() == TimerState::Running
    }
}

impl Drop for SystemTimer {
    fn drop(&mut self) {
        self.stop();
    }
}

/// Waits until `deadline` -> false when the timer stopped meanwhile. A one-shot timer is marked fired as it is
/// due, so a stop from then on reports it not running.
fn wait_until(shared: &TimerShared, deadline: Instant, periodic: bool) -> bool {
    let mut state = shared.lock();
    loop {
        if *state != TimerState::Running {
            return false;
        }
        let now = Instant::now();
        if now >= deadline {
            if !periodic {
                *state = TimerState::Fired;
            }
            return true;
        }
        let left = deadline - now;
        if left > PRECISE_SLEEP {
            state = shared.wake.wait_timeout(state, left - PRECISE_SLEEP).unwrap_or_else(PoisonError::into_inner).0;
        } else {
            drop(state);
            std::thread::sleep(left);
            state = shared.lock();
        }
    }
}

fn run(shared: &TimerShared, mut deadline: Instant, period: Duration, periodic: bool, mut action: TimerAction) {
    while wait_until(shared, deadline, periodic) {
        action.run();
        if !periodic {
            return;
        }
        deadline = next_due(deadline, period, Instant::now());
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::sync::atomic::{AtomicU32, Ordering};

    #[test]
    fn filetime_epoch_conversion() {
        // 1970-01-01 is 116444736000000000 in FILETIME units
        assert_eq!(filetime_of_unix(0, 0), 116_444_736_000_000_000);
        assert_eq!(filetime_of_unix(1, 500), 116_444_736_010_000_005);
        assert_eq!(filetime_of_unix(0, 99), 116_444_736_000_000_000);
    }

    #[test]
    fn periodic_due_times_keep_their_phase_without_catch_ups() {
        let t0 = Instant::now();
        let at = |ms: u64| t0 + Duration::from_millis(ms);
        let ten = Duration::from_millis(10);
        assert_eq!(next_due(at(100), ten, at(105)), at(110));
        assert_eq!(next_due(at(100), ten, at(110)), at(110));
        assert_eq!(next_due(at(100), ten, at(111)), at(121)); // behind: from now
    }

    /// Runs `body` with the harness clock at `num`/`den`, then back to real time.
    fn with_factor(num: u32, den: u32, body: impl FnOnce()) {
        let _guard = crate::plat_core::test_globals();
        assert!(set_time_factor(num, den));
        let result = std::panic::catch_unwind(std::panic::AssertUnwindSafe(body));
        sim_clock::reset();
        if let Err(panic) = result {
            std::panic::resume_unwind(panic);
        }
    }

    fn real_ms(start: Instant) -> u128 {
        start.elapsed().as_millis()
    }

    /// Polls `done` every real millisecond until it holds or `deadline_ms` real ms passed -> the real ms waited. The
    /// timer tests wait on what they check instead of a fixed sleep: a loaded machine (a build beside the gate)
    /// can keep the timer thread off the CPU for a long time, so a fixed 200 ms window saw no tick at all.
    fn wait_until_true(deadline_ms: u64, done: impl Fn() -> bool) -> u128 {
        let start = Instant::now();
        while !done() && start.elapsed() < Duration::from_millis(deadline_ms) {
            std::thread::sleep(Duration::from_millis(1));
        }
        real_ms(start)
    }

    /// A callback counting into a shared counter.
    fn counter() -> (Arc<AtomicU32>, impl FnMut() + Send + 'static) {
        let ticks = Arc::new(AtomicU32::new(0));
        let theirs = Arc::clone(&ticks);
        (ticks, move || {
            theirs.fetch_add(1, Ordering::SeqCst);
        })
    }

    #[test]
    fn the_harness_clock_runs_factor_times_faster_and_sleeps_shorter() {
        with_factor(20, 1, || {
            assert_eq!(time_factor(), (20, 1));
            let (ms, ms64, ticks) = (milliseconds(), milliseconds64(), counter_ticks());
            let start = Instant::now();
            sleep(1000); // 50 real ms
            let real = real_ms(start);
            // scaled: under the unscaled 1,000 ms even when a loaded machine oversleeps
            assert!((40..900).contains(&real), "{real} real ms");
            let virtual_ms = milliseconds().wrapping_sub(ms);
            assert!(virtual_ms >= 950 && u128::from(virtual_ms) <= (real + 20) * 20, "{virtual_ms} virtual ms");
            assert!(milliseconds64() - ms64 >= 950);
            assert!((counter_ticks() - ticks) * 1000 / counter_frequency() >= 950);
        });
    }

    #[test]
    fn a_new_factor_continues_the_clocks_without_a_jump() {
        with_factor(1000, 1, || {
            sleep(2000); // 2 real ms
            let real = Instant::now();
            let before = milliseconds64();
            assert!(set_time_factor(1, 1));
            let after = milliseconds64();
            // No jump: the clock went on by no more than the real time between the two reads at the old factor (a
            // real microsecond is a virtual ms at 1000) and 50 ms. A fixed 50 ms failed when this thread lost the CPU
            // for 0.144 real ms between the reads ("568680133 -> 568680277").
            let most = real.elapsed().as_micros() as u64 + 50;
            assert!(after >= before && after - before < most, "{before} -> {after}, at most {most}");
            assert!(!set_time_factor(0, 1), "refused");
            assert!(!set_time_factor(5000, 1), "refused");
        });
    }

    #[test]
    fn timers_under_a_factor_fire_at_the_scaled_rate_until_stopped() {
        with_factor(50, 1, || {
            let (ticks, tick) = counter();
            // 25 virtual ms = 0.5 real ms: at most 2 periods a real ms (+ slack for the timer's start), and 40 ticks
            // reached however long a loaded machine takes (a 1 ms timer would need 40 real ms)
            let start = Instant::now(); // before the timer's start, as the periodic callback test's
            let timer = SystemTimer::callback(Duration::from_millis(25), true, tick).unwrap();
            wait_until_true(20_000, || ticks.load(Ordering::SeqCst) >= 40);
            assert!(timer.stop());
            let real = real_ms(start);
            let count = ticks.load(Ordering::SeqCst);
            assert!(count >= 40, "{count} ticks in {real} real ms");
            assert!(u128::from(count) <= real * 2 + 20, "{count} ticks in {real} real ms: faster than the factor");
            std::thread::sleep(Duration::from_millis(30));
            assert!(ticks.load(Ordering::SeqCst) - count <= 1, "stopped");
            assert!(!timer.stop());
            // a one-shot timer fires once and is not running any more
            let (ticks, tick) = counter();
            let timer = SystemTimer::callback(Duration::from_millis(100), false, tick).unwrap();
            wait_until_true(20_000, || ticks.load(Ordering::SeqCst) >= 1);
            std::thread::sleep(Duration::from_millis(100)); // 50 periods: a second firing would show
            assert_eq!(ticks.load(Ordering::SeqCst), 1);
            assert!(!timer.is_running());
            assert!(!timer.stop());
        });
    }

    #[test]
    fn an_event_timer_under_a_factor_sets_its_event() {
        with_factor(100, 1, || {
            let event = Arc::new(Event::new(false));
            let _timer = SystemTimer::event(Duration::from_secs(1), false, Arc::clone(&event)).unwrap();
            // set after 10 real ms; the wait allows 20 real s (a loaded machine keeps the timer thread off the CPU)
            assert!(event.wait_timeout(2_000_000), "set after 10 real ms");
        });
    }

    #[test]
    fn clocks_advance_with_a_sleep() {
        let _guard = crate::plat_core::test_globals();
        assert!(counter_frequency() > 0);
        let (ms, ms64, ticks) = (milliseconds(), milliseconds64(), counter_ticks());
        sleep(60);
        let elapsed = milliseconds().wrapping_sub(ms);
        assert!((40..2000).contains(&elapsed), "{elapsed} ms");
        assert!((40..2000).contains(&(milliseconds64() - ms64)));
        assert!((counter_ticks() - ticks) * 1000 / counter_frequency() >= 40);
        sleep(0);
        begin_period(1);
        end_period(1);
    }

    #[test]
    fn local_and_wall_clock() {
        let now = local_time();
        assert!(now.year >= 2024 && (1..=12).contains(&now.month) && (1..=31).contains(&now.day));
        assert!(
            now.day_of_week <= 6 && now.hour <= 23 && now.minute <= 59 && now.second <= 59 && now.milliseconds <= 999
        );
        // a FILETIME after 2020-01-01
        let wall = wall_clock_100ns();
        assert!(wall > 132_223_104_000_000_000);
    }

    #[test]
    fn periodic_callback_timers_tick_until_stopped() {
        let _guard = crate::plat_core::test_globals();
        let (ticks, tick) = counter();
        // the real time from before the timer's start: this thread may lose the CPU for many periods between the
        // start's return and its next statement, and those ticks counted against a later start ("45 ticks in 120 ms")
        let start = Instant::now();
        let timer = SystemTimer::callback(Duration::from_millis(10), true, tick).unwrap();
        assert!(timer.is_running());
        wait_until_true(20_000, || ticks.load(Ordering::SeqCst) >= 5);
        sleep(100); // keeps ticking (about 10 more periods)
        assert!(timer.stop());
        let real = real_ms(start);
        let count = ticks.load(Ordering::SeqCst);
        // at least the 5 waited for, at most one a period of 10 ms (the start's tick and slack: 2x + 5)
        assert!(count >= 5 && u128::from(count) <= real / 5 + 5, "{count} ticks in {real} ms");
        sleep(60);
        assert!(ticks.load(Ordering::SeqCst) - count <= 1, "stopped (one may have been in flight)");
        assert!(!timer.stop(), "not a running timer any more");
    }

    #[test]
    fn a_one_shot_callback_fires_once_and_is_done() {
        let _guard = crate::plat_core::test_globals();
        let (ticks, tick) = counter();
        let timer = SystemTimer::callback(Duration::from_millis(5), false, tick).unwrap();
        wait_until_true(20_000, || ticks.load(Ordering::SeqCst) >= 1);
        sleep(200); // 40 periods: a second firing would show
        assert_eq!(ticks.load(Ordering::SeqCst), 1);
        assert!(!timer.stop());
    }

    #[test]
    fn a_dropped_timer_never_fires() {
        let (ticks, tick) = counter();
        drop(SystemTimer::callback(Duration::from_millis(5), true, tick).unwrap());
        std::thread::sleep(Duration::from_millis(50));
        assert_eq!(ticks.load(Ordering::SeqCst), 0);
    }

    #[test]
    fn a_long_timer_stops_at_once() {
        // the timer's thread waits on the condition variable and ends with the stop, long before its deadline
        let (ticks, tick) = counter();
        let timer = SystemTimer::callback(Duration::from_secs(3600), false, tick).unwrap();
        assert!(timer.stop());
        assert!(!timer.is_running());
        assert_eq!(ticks.load(Ordering::SeqCst), 0);
    }

    #[test]
    fn event_timers_set_the_event() {
        let _guard = crate::plat_core::test_globals();
        let event = Arc::new(Event::new(false));
        let _timer = SystemTimer::event(Duration::from_millis(5), false, Arc::clone(&event)).unwrap();
        assert!(event.wait_timeout(5000), "the timer set the event");
    }
}
