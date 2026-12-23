//! The headless simulation's switches: switches the game reads and writes, and
//! `debug_output`'s handler. TEST ONLY; all off in EE-AOC.exe.

use std::sync::atomic::{AtomicBool, AtomicI32, Ordering};
use std::sync::{Mutex, OnceLock, PoisonError};

/// Takes a line for a developer.
pub type DebugHandler = fn(&std::ffi::CStr);

/// An atomic integer simulation switch (`get` / `set`).
pub struct Switch(AtomicI32);

impl Switch {
    pub(crate) const fn new(value: i32) -> Self {
        Self(AtomicI32::new(value))
    }

    pub fn get(&self) -> i32 {
        self.0.load(Ordering::Relaxed)
    }

    pub fn set(&self, value: i32) {
        self.0.store(value, Ordering::Relaxed);
    }
}

/// An on/off simulation switch.
pub struct Flag(AtomicBool);

impl Flag {
    pub fn get(&self) -> bool {
        self.0.load(Ordering::Relaxed)
    }

    pub fn set(&self, on: bool) {
        self.0.store(on, Ordering::Relaxed);
    }
}

/// This process is the headless simulation.
pub static SIM_MODE: Flag = Flag(AtomicBool::new(false));
/// The headless simulation's game may tick.
pub static SIM_RUN: Flag = Flag(AtomicBool::new(false));
/// The seed every game starts with, in place of its own.
static SIM_SEED: Mutex<Option<u32>> = Mutex::new(None);

pub fn sim_seed() -> Option<u32> {
    *SIM_SEED.lock().unwrap_or_else(PoisonError::into_inner)
}

pub fn set_sim_seed(seed: Option<u32>) {
    *SIM_SEED.lock().unwrap_or_else(PoisonError::into_inner) = seed;
}

pub static SIM_PORT_OFFSET: Switch = Switch::new(0);

/// The display EE-SIM's game sees (logical size and pixels): the one the simulation goldens were made with (the
/// harness machine's desktop until 2026-11-27, 1728x1084 at 96 DPI: a windowed game of 1382x866 in a 1382x867
/// window). The game's sizes all follow the display (`GXGameSize`, the window, the menus' width, the editor's view
/// and edge scroll, the camera's viewport), so a headless run never asks the real one: its output is the same on any
/// desktop, a remote session's or none.
pub const SIM_DISPLAY_SIZE: (i32, i32) = (1728, 1084);

/// `SIM_DISPLAY_SIZE` in EE-SIM (`SIM_MODE`); None in the game, which asks the real display.
pub fn sim_display_size() -> Option<(i32, i32)> {
    SIM_MODE.get().then_some(SIM_DISPLAY_SIZE)
}

/// Every thread writes developer lines, the tick too, so reading the handler takes no lock.
static DEBUG_HANDLER: OnceLock<DebugHandler> = OnceLock::new();

/// Gives the developer's lines to `handler` for the rest of the process (a second handler is ignored).
pub fn set_debug_handler(handler: DebugHandler) {
    let _ = DEBUG_HANDLER.set(handler);
}

/// `None` is the default: the debugger's or stderr.
pub fn debug_handler() -> Option<DebugHandler> {
    DEBUG_HANDLER.get().copied()
}

/// Process-local paths supplied by the headless driver. All other clients
/// retain their environment and executable-directory fallbacks.
static DRIVER_PATHS: OnceLock<(String, String)> = OnceLock::new();

pub fn set_driver_paths(data: &str, config: &str) {
    DRIVER_PATHS.set((data.to_owned(), config.to_owned())).expect("single driver installation");
}

pub(super) fn data_root_override() -> Option<std::ffi::OsString> {
    DRIVER_PATHS
        .get()
        .map(|p| &p.0)
        .filter(|s| !s.is_empty())
        .map(Into::into)
        .or_else(|| std::env::var_os("EE_DATA_ROOT"))
}

pub(super) fn config_override() -> Option<Vec<u8>> {
    DRIVER_PATHS.get().map(|p| &p.1).filter(|s| !s.is_empty()).map(|s| s.as_bytes().to_vec())
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::plat_core::test_globals;

    #[test]
    fn switches_start_off() {
        // under the lock: message.rs's simulation_mode_writes_no_message_box sets SIM_MODE for a moment
        let _guard = test_globals();
        assert!(!SIM_MODE.get());
        assert!(!SIM_RUN.get());
        assert_eq!(sim_seed(), None);
    }

    #[test]
    fn the_simulation_has_a_fixed_display() {
        let _guard = test_globals();
        assert_eq!(sim_display_size(), None);
        SIM_MODE.set(true);
        assert_eq!(sim_display_size(), Some((1728, 1084)));
        SIM_MODE.set(false);
    }

    #[test]
    fn set_is_seen_by_get() {
        let _guard = test_globals();
        set_sim_seed(Some(7));
        assert_eq!(sim_seed(), Some(7));
        set_sim_seed(None);
    }
}
