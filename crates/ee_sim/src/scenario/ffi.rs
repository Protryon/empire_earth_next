//! The C ABI of the scenario manager's timed-effects queue (`ee_scenario_timed_*`), called by `ee_game`.

use std::os::raw::{c_long, c_ulong};

use crate::scenario::manager::{EeScenarioTimedEntry, EeScenarioTimedQueue};

/// The most players a choice can list (`EEScenarioManager::ChoosePlayer`'s out buffer; the world has at most 17).
pub const EE_SCENARIO_MAX_PLAYERS: usize = 64;

/// A new, empty timed effects' queue.
#[no_mangle]
pub extern "C" fn ee_scenario_timed_new() -> *mut EeScenarioTimedQueue {
    Box::into_raw(Box::default())
}

/// Frees a queue of `ee_scenario_timed_new` (null: nothing).
///
/// # Safety
/// `queue` must be null or a queue of `ee_scenario_timed_new` not freed before.
#[no_mangle]
pub unsafe extern "C" fn ee_scenario_timed_free(queue: *mut EeScenarioTimedQueue) {
    if !queue.is_null() {
        // SAFETY: the caller's contract
        drop(unsafe { Box::from_raw(queue) });
    }
}

/// The number of timed effects.
///
/// # Safety
/// `queue` must be a live queue.
#[no_mangle]
pub unsafe extern "C" fn ee_scenario_timed_count(queue: *mut EeScenarioTimedQueue) -> usize {
    // SAFETY: the caller's contract
    unsafe { &*queue }.entries.len()
}

/// Timed effect `index` (a copy; `index` must be below the count).
///
/// # Safety
/// `queue` must be a live queue.
#[no_mangle]
pub unsafe extern "C" fn ee_scenario_timed_at(queue: *mut EeScenarioTimedQueue, index: usize) -> EeScenarioTimedEntry {
    // SAFETY: the caller's contract
    unsafe { &*queue }.entries[index]
}

/// `EEScenarioManager::AddTimedEffect`.
///
/// # Safety
/// `queue` must be a live queue.
#[no_mangle]
pub unsafe extern "C" fn ee_scenario_timed_add(
    queue: *mut EeScenarioTimedQueue,
    effect: c_long,
    time: c_ulong,
    cinematic: bool,
) {
    // SAFETY: the caller's contract
    unsafe { &mut *queue }.add(effect, time, cinematic);
}
