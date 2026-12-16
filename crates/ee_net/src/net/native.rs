//! The engine's clock, events and threads, called directly by the game's server and client.

use crate::net::qhost::{Wait, WaitAny};
use ee_base::ts::{self, MessageThread, SCHEDULER};
use std::sync::{Arc, OnceLock};
use std::time::{Duration, Instant};

/// The engine's event (`TSEvent`): shared by the queues, the threads that wait on it and the sockets that signal it.
pub type Event = ee_net_tcp::host::Event;
/// The engine's thread (`TSThread`), registered with the scheduler.
pub type Thread = Arc<MessageThread>;

/// Monotonic real-time epoch for unscaled transport timeouts and RTT measurement.
static REAL_EPOCH: OnceLock<Instant> = OnceLock::new();

/// The engine's safe APIs, imported.
#[cfg(not(test))]
mod sys {
    pub fn current_time() -> u32 {
        ee_base::time::current_time()
    }
    pub fn sleep_ms(milliseconds: u32) {
        ee_base::plat_core::time::sleep(milliseconds)
    }
    pub fn sim_clock_scale() -> Option<(u32, u32)> {
        ee_base::plat_core::sim_clock::scale().map(|s| (s.num, s.den))
    }
    pub fn error_verify(file: &str, line: u32, expression: &str) {
        ee_base::error::verify(file, line, expression)
    }
    pub fn fp_set_precision(precision: u32) {
        ee_base::util::fp::set_precision(precision)
    }
    pub fn fp_check() {
        ee_base::util::fp::check()
    }
}

/// Under `cargo test` the hosts are the goldens' worlds (never native): nothing calls these.
#[cfg(test)]
mod sys {
    pub fn current_time() -> u32 {
        unreachable!()
    }
    pub fn sleep_ms(_: u32) {
        unreachable!()
    }
    pub fn sim_clock_scale() -> Option<(u32, u32)> {
        unreachable!()
    }
    pub fn error_verify(_: &str, _: u32, _: &str) {
        unreachable!()
    }
    pub fn fp_set_precision(_: u32) {
        unreachable!()
    }
    pub fn fp_check() {
        unreachable!()
    }
}

/// `PLAT_PRIORITY_TIME_CRITICAL` (platform/PlatThread.h)
const PRIORITY_TIME_CRITICAL: i32 = 15;

/// `TMGetTime()` (scaled sim clock — game pacing only).
pub fn time() -> u32 {
    sys::current_time()
}

/// Real-time monotonic milliseconds (wrapping at 32 bits), never scaled by the harness time factor.
pub fn real_time() -> u32 {
    let epoch = *REAL_EPOCH.get_or_init(Instant::now);
    epoch.elapsed().as_millis() as u32
}

/// `TSScheduler::CreateEvent` (manually reset).
pub fn event_new() -> Event {
    Arc::new(ts::Event::new(true))
}

/// `Set()`
pub fn event_set(e: &Event) {
    e.set();
}

/// `Clear()`
pub fn event_clear(e: &Event) {
    e.reset();
}

/// `Wait(timeout)` (scaled sim clock).
pub fn event_wait(e: &Event, timeout: u32) -> Wait {
    if e.wait_timeout(timeout) {
        Wait::Set
    } else {
        Wait::TimedOut
    }
}

fn wait_any_now(events: &[&Event], timeout: u32) -> WaitAny {
    let refs: Vec<&ts::Event> = events.iter().map(|e| &***e).collect();
    ts::Event::wait_any(&refs, timeout).map_or(WaitAny::TimedOut, WaitAny::Set)
}

/// `TSEvent::WaitAny(events, count, timeout)` (scaled sim clock — game pacing only).
pub fn wait_any(events: &[&Event], timeout: u32) -> WaitAny {
    wait_any_now(events, timeout)
}

/// Unscaled `TSEvent::WaitAny`: waits up to `timeout` real milliseconds, ignoring the harness time factor.
pub fn wait_any_real(events: &[&Event], timeout: u32) -> WaitAny {
    if timeout == 0 || timeout == u32::MAX {
        return wait_any_now(events, timeout);
    }
    let deadline = Instant::now() + Duration::from_millis(u64::from(timeout));
    loop {
        let now = Instant::now();
        let Some(rem) = deadline.checked_duration_since(now) else {
            return WaitAny::TimedOut;
        };
        if rem.is_zero() {
            return WaitAny::TimedOut;
        }
        let rem_ms = rem.as_nanos().div_ceil(1_000_000).max(1);
        let virtual_ms = match sys::sim_clock_scale() {
            Some((num, den)) => {
                let scaled = (rem_ms * u128::from(num)).div_ceil(u128::from(den));
                scaled.clamp(1, u128::from(u32::MAX - 1)) as u32
            }
            None => rem_ms.min(u128::from(u32::MAX - 1)) as u32,
        };
        let r = wait_any_now(events, virtual_ms);
        if r != WaitAny::TimedOut {
            return r;
        }
    }
}

/// `SetPriority(PLAT_PRIORITY_TIME_CRITICAL)`
pub fn thread_priority(t: &Thread) {
    t.set_priority(PRIORITY_TIME_CRITICAL);
}

/// `PlatSleep(ms)` (scaled sim clock).
pub fn sleep(ms: u32) {
    sys::sleep_ms(ms)
}

/// Real-time sleep (`std::thread::sleep`), never scaled by the harness time factor.
pub fn sleep_real(ms: u32) {
    std::thread::sleep(Duration::from_millis(u64::from(ms)));
}

/// `SetName(name)`
pub fn thread_name(t: &Thread, name: &str) {
    t.set_name(name)
}

/// `TSScheduler::DestroyThread`: unregistered (the thread runs on).
pub fn thread_free(t: Thread) {
    let _ = SCHEDULER.unregister(Arc::as_ptr(&t));
}

/// The original units a queue's verification names (`QHost::verify`'s unit), the first out of range
const UNITS: [&str; 5] = [
    "NELagLossSimulator.cpp",
    "NERecordPlayback.cpp",
    "NETimestampedMessage.cpp",
    "NESynchronousClient.cpp",
    "NESynchronousServer.cpp",
];

/// `ESVerify(unit, line, "(ee_net)")`: a failed verification of a queue
pub fn verify(unit: u32, line: u32) {
    let file = UNITS[if (unit as usize) < UNITS.len() { unit as usize } else { 0 }];
    sys::error_verify(file, line, "(ee_net)")
}

/// `UMSetFloatingPointPrecision(kFPPrecision53)`: a queue thread's start
pub fn fpu_start() {
    sys::fp_set_precision(0x10000)
}

/// `fp::check()`
pub fn fpu_check() {
    sys::fp_check()
}

fn run_thread(kind: u32, obj: usize) {
    match kind {
        2 => {
            if let Some(id) = crate::net::ffi_client::ClientId::from_raw(obj) {
                id.lag_thread();
            }
        }
        3 => {
            if let Some(id) = crate::net::ffi_client::ClientId::from_raw(obj) {
                id.playback_thread();
            }
        }
        4 => {
            if let Some(id) = crate::net::ffi_client::ClientId::from_raw(obj) {
                id.main_thread();
            }
        }
        5 => {
            if let Some(id) = crate::net::ffi_client::ClientId::from_raw(obj) {
                id.receive_thread();
            }
        }
        6 => {
            if let Some(id) = crate::net::ffi_server::ServerId::from_raw(obj) {
                id.playback_thread();
            }
        }
        7 => {
            if let Some(id) = crate::net::ffi_server::ServerId::from_raw(obj) {
                id.main_thread();
            }
        }
        8 => {
            if let Some(id) = crate::net::ffi_server::ServerId::from_raw(obj) {
                id.send_thread();
            }
        }
        9 => {
            if let Some(id) = crate::net::ffi_server::ServerId::from_raw(obj) {
                id.xfer_thread();
            }
        }
        _ => {}
    }
}

/// `TSScheduler::CreateThread(out, the kind's entry, obj, 0, false)`
pub fn thread_new(kind: u32, obj: usize) -> Option<Thread> {
    SCHEDULER.spawn(0, move || run_thread(kind, obj)).ok()
}

#[cfg(test)]
mod tests {
    #[test]
    fn every_thread_kind_has_its_entry() {
        assert_eq!(crate::net::server::THREAD_SV_XFER, 9);
        assert_eq!(crate::net::server::THREAD_SV_PLAYBACK, 6);
    }
}
