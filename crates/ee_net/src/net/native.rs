//! The engine's clock, events and threads, called directly by the game's server and client.

use crate::net::qhost::{ThreadBody, Wait, WaitAny};
use ee_base::plat_core::sim_clock::Scale;
use ee_base::ts::{self, MessageThread};
use std::sync::{Arc, OnceLock};
use std::time::{Duration, Instant};

/// The engine's event (`TSEvent`): shared by the queues, the threads that wait on it and the sockets that signal it.
pub type Event = ee_net_tcp::host::Event;
/// The engine's thread (`TSThread`).
pub type Thread = Arc<MessageThread>;

/// Monotonic real-time epoch for unscaled transport timeouts and RTT measurement.
static REAL_EPOCH: OnceLock<Instant> = OnceLock::new();

/// `TMGetTime()` (scaled sim clock — game pacing only).
pub fn time() -> u32 {
    ee_base::time::current_time()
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

/// A timeout as the engine's events take it.
fn milliseconds(timeout: Option<Duration>) -> u32 {
    timeout.map_or(ts::INFINITE, |timeout| timeout.as_millis().min(u128::from(ts::INFINITE - 1)) as u32)
}

/// `Wait(timeout)` (scaled sim clock).
pub fn event_wait(e: &Event, timeout: Option<Duration>) -> Wait {
    if e.wait_timeout(milliseconds(timeout)) {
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
pub fn wait_any(events: &[&Event], timeout: Option<Duration>) -> WaitAny {
    wait_any_now(events, milliseconds(timeout))
}

/// Unscaled `TSEvent::WaitAny`: waits up to `timeout` of real time, ignoring the harness time factor.
pub fn wait_any_real(events: &[&Event], timeout: Option<Duration>) -> WaitAny {
    let Some(timeout) = timeout.filter(|timeout| !timeout.is_zero()) else { return wait_any(events, timeout) };
    let deadline = Instant::now() + timeout;
    loop {
        let now = Instant::now();
        let Some(rem) = deadline.checked_duration_since(now) else {
            return WaitAny::TimedOut;
        };
        if rem.is_zero() {
            return WaitAny::TimedOut;
        }
        let rem_ms = rem.as_nanos().div_ceil(1_000_000).max(1);
        let virtual_ms = match ee_base::plat_core::sim_clock::scale() {
            Some(Scale { num, den, .. }) => {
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

/// `SetPriority(TimeCritical)`
pub fn thread_priority(t: &Thread) {
    t.set_priority(ts::ThreadPriority::TimeCritical);
}

/// `PlatSleep(ms)` (scaled sim clock).
pub fn sleep(ms: u32) {
    ee_base::plat_core::time::sleep(ms)
}

/// Real-time sleep (`std::thread::sleep`), never scaled by the harness time factor.
pub fn sleep_real(ms: u32) {
    std::thread::sleep(Duration::from_millis(u64::from(ms)));
}

/// `SetName(name)`: a thread has its name from its start ([`thread_new`]); this is the original's step, checked.
pub fn thread_name(t: &Thread, name: &str) {
    debug_assert_eq!(t.name(), name);
}

/// `TSScheduler::DestroyThread`: the thread itself runs on.
pub fn thread_free(t: Thread) {
    drop(t);
}

/// The original units a verification names (`QHost::verify`'s unit), the first out of range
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
    ee_base::error::verify(file, line, "(ee_net)")
}

/// The calling thread rounds to nearest
pub fn round_to_nearest() {
    ee_base::util::fp::round_to_nearest()
}

/// `TSScheduler::CreateThread(out, the thread's body, 0, false)`, the thread called `name`.
pub fn thread_new(name: &str, body: ThreadBody) -> Option<Thread> {
    MessageThread::spawn(name, 0, body).ok()
}
