//! The game's time: the polled countdown [`TimePoll`] and the clocks [`current_time`] and [`time_of_day`]. All
//! read the platform's counter (`plat_core::time`), which counts nanoseconds.

use std::cell::Cell;

use crate::plat_core::time as plat;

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

/// Asks for the 1 ms timer resolution until [`system_shutdown`].
pub fn system_initialize() {
    plat::begin_period(1);
}

/// Gives the 1 ms timer resolution back.
pub fn system_shutdown() {
    plat::end_period(1);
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
}
