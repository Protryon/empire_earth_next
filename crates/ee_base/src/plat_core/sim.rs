//! The headless simulation's switches: switches the game reads and writes, and
//! `debug_output`'s handler. TEST ONLY; all off in EE-AOC.exe.

use std::sync::atomic::{AtomicI32, AtomicU32, Ordering};
use std::sync::{Mutex, PoisonError};

/// `DebugHandler`: `None` is the default.
pub type DebugHandler = Option<fn(&std::ffi::CStr)>;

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

/// An atomic u32 simulation switch (`get` / `set`).
pub struct SwitchU32(AtomicU32);

impl SwitchU32 {
    pub(crate) const fn new(value: u32) -> Self {
        Self(AtomicU32::new(value))
    }

    pub fn get(&self) -> u32 {
        self.0.load(Ordering::Relaxed)
    }

    pub fn set(&self, value: u32) {
        self.0.store(value, Ordering::Relaxed);
    }
}

pub static SIM_MODE: Switch = Switch::new(0);
pub static SIM_RUN: Switch = Switch::new(0);
pub static SIM_SEED_SET: Switch = Switch::new(0);
pub static SIM_SEED: SwitchU32 = SwitchU32::new(0);
pub static SIM_PORT_OFFSET: Switch = Switch::new(0);

/// The display EE-SIM's game sees (logical size and pixels): the one the simulation goldens were made with (the
/// harness machine's desktop until 2026-11-27, 1728x1084 at 96 DPI: a windowed game of 1382x866 in a 1382x867
/// window). The game's sizes all follow the display (`GXGameSize`, the window, the menus' width, the editor's view
/// and edge scroll, the camera's viewport), so a headless run never asks the real one: its output is the same on any
/// desktop, a remote session's or none.
pub const SIM_DISPLAY_SIZE: (i32, i32) = (1728, 1084);

/// `SIM_DISPLAY_SIZE` in EE-SIM (`SIM_MODE`); None in the game, which asks the real display.
pub fn sim_display_size() -> Option<(i32, i32)> {
    (SIM_MODE.get() != 0).then_some(SIM_DISPLAY_SIZE)
}

static DEBUG_HANDLER: Mutex<DebugHandler> = Mutex::new(None);

pub fn set_debug_handler(handler: DebugHandler) {
    *DEBUG_HANDLER.lock().unwrap_or_else(PoisonError::into_inner) = handler;
}

pub fn debug_handler() -> DebugHandler {
    *DEBUG_HANDLER.lock().unwrap_or_else(PoisonError::into_inner)
}

/// Process-local paths supplied by the headless driver. All other clients
/// retain their environment and executable-directory fallbacks.
static DRIVER_PATHS: std::sync::OnceLock<(String, String)> = std::sync::OnceLock::new();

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
    use std::sync::atomic::AtomicU32;

    #[test]
    fn switches_start_off() {
        // under the lock: message.rs's simulation_mode_writes_no_message_box sets SIM_MODE for a moment
        let _guard = test_globals();
        assert_eq!(SIM_MODE.get(), 0);
        assert_eq!(SIM_RUN.get(), 0);
        assert_eq!(SIM_SEED.get(), 0);
    }

    #[test]
    fn the_simulation_has_a_fixed_display() {
        let _guard = test_globals();
        assert_eq!(sim_display_size(), None);
        SIM_MODE.set(1);
        assert_eq!(sim_display_size(), Some((1728, 1084)));
        SIM_MODE.set(0);
    }

    #[test]
    fn set_is_seen_by_get() {
        let _guard = test_globals();
        SIM_SEED_SET.set(1);
        assert_eq!(SIM_SEED_SET.get(), 1);
        SIM_SEED_SET.set(0);
    }

    #[test]
    fn debug_handler_set_get_and_clear() {
        static CALLS: AtomicU32 = AtomicU32::new(0);
        fn handler(_text: &std::ffi::CStr) {
            CALLS.fetch_add(1, Ordering::SeqCst);
        }
        let _guard = test_globals();
        assert!(debug_handler().is_none());
        set_debug_handler(Some(handler));
        debug_handler().unwrap()(c"x");
        assert_eq!(CALLS.load(Ordering::SeqCst), 1);
        set_debug_handler(None);
        assert!(debug_handler().is_none());
    }
}
