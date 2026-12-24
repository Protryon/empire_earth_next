//! TEST ONLY: the legacy debugger harness's communications mirror (was EETestFixture.cpp's `gEETestComms` and
//! `EETestCommsRefresh`). tools/harness/game_state_probe.py reads the numbers from the mirror by its map name: their
//! state is Rust's (ee_net comms.rs), at no offset of the C++ object. The presentation bridge
//! (tools/harness/presentation_bridge.c) refreshes it before each present through [`EETestCommsRefresh`].
#![allow(non_snake_case, non_upper_case_globals)]

use core::sync::atomic::{AtomicI32, AtomicU32, AtomicU8, Ordering};

/// Snapshot of the communications mirror (for unit tests).
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct EETestComms {
    pub last_tick_received: i32,
    pub cts_processed: u32,
    pub paused: u8,
    pub multiplayer: u8,
    /// 0: no communications object
    pub valid: u8,
}

/// Atomic-backed mirror with the exact ABI layout of [`EETestComms`] so `game_state_probe.py` reads the same bytes.
#[repr(C)]
pub struct EETestCommsMirror {
    pub last_tick_received: AtomicI32,
    pub cts_processed: AtomicU32,
    pub paused: AtomicU8,
    pub multiplayer: AtomicU8,
    pub valid: AtomicU8,
}

impl EETestCommsMirror {
    pub const fn new() -> Self {
        Self {
            last_tick_received: AtomicI32::new(0),
            cts_processed: AtomicU32::new(0),
            paused: AtomicU8::new(0),
            multiplayer: AtomicU8::new(0),
            valid: AtomicU8::new(0),
        }
    }

    pub fn store(&self, fields: Option<[u32; 4]>) {
        match fields {
            None => self.valid.store(0, Ordering::Relaxed),
            Some([last_tick, cts, paused, multiplayer]) => {
                self.last_tick_received.store(last_tick as i32, Ordering::Relaxed);
                self.cts_processed.store(cts, Ordering::Relaxed);
                self.paused.store(u8::from(paused != 0), Ordering::Relaxed);
                self.multiplayer.store(u8::from(multiplayer != 0), Ordering::Relaxed);
                self.valid.store(1, Ordering::Relaxed);
            }
        }
    }
}

impl Default for EETestCommsMirror {
    fn default() -> Self {
        Self::new()
    }
}

/// The mirror the probe reads (exported unmangled only under `test_profile`).
#[cfg_attr(feature = "test_profile", expect(unsafe_code, reason = "legacy harness symbol"))]
#[cfg_attr(feature = "test_profile", no_mangle)]
pub static gEETestComms: EETestCommsMirror = EETestCommsMirror::new();

/// The communications' numbers into the mirror: `None` (no communications object) leaves only `valid` 0.
pub fn fill(m: &mut EETestComms, fields: Option<[u32; 4]>) {
    match fields {
        None => m.valid = 0,
        Some([last_tick, cts, paused, multiplayer]) => {
            m.last_tick_received = last_tick as i32;
            m.cts_processed = cts;
            m.paused = u8::from(paused != 0);
            m.multiplayer = u8::from(multiplayer != 0);
            m.valid = 1;
        }
    }
}

/// The render thread calls it. It reads a hold of its own on the session's objects, which the UI thread may replace
/// meanwhile.
#[cfg_attr(feature = "test_profile", expect(unsafe_code, reason = "legacy harness symbol"))]
#[cfg_attr(feature = "test_profile", no_mangle)]
pub extern "C" fn EETestCommsRefresh() {
    #[cfg(not(test))]
    {
        use ee_net::net::ffi_comms::EeNetCommsField as F;
        if crate::ui_runtime::ui_objects::manager().is_none() {
            return;
        }
        let net = crate::gamecpp::net::global();
        let fields = net.comms.is_some().then(|| {
            let get = |f| net.get(f);
            [get(F::LastTickReceived), get(F::CtsProcessed), get(F::IsGamePaused), get(F::IsMultiplayerSession)]
        });
        gEETestComms.store(fields);
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_mirror_takes_the_fields_or_only_drops_its_valid_flag() {
        let mut m = EETestComms::default();
        fill(&mut m, Some([0xffff_fffe, 7, 1, 0]));
        assert_eq!(m, EETestComms { last_tick_received: -2, cts_processed: 7, paused: 1, multiplayer: 0, valid: 1 });
        fill(&mut m, None);
        assert_eq!((m.valid, m.cts_processed), (0, 7));
    }

    #[test]
    fn mirror_matches_c_layout() {
        assert_eq!(core::mem::size_of::<EETestCommsMirror>(), 12);
        assert_eq!(core::mem::align_of::<EETestCommsMirror>(), 4);
        assert_eq!(core::mem::offset_of!(EETestCommsMirror, last_tick_received), 0);
        assert_eq!(core::mem::offset_of!(EETestCommsMirror, cts_processed), 4);
        assert_eq!(core::mem::offset_of!(EETestCommsMirror, paused), 8);
        assert_eq!(core::mem::offset_of!(EETestCommsMirror, multiplayer), 9);
        assert_eq!(core::mem::offset_of!(EETestCommsMirror, valid), 10);
    }
}
