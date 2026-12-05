//! The fixture's C ABI (TEST ONLY): EETestFixture.cpp's calls in.

use super::host::{self, EeFixtureHostFn};

/// The test switches (EETestFixtureConfigure, first in EERun): registers the host, then reads EE_TEST_UI and the
/// switches.
pub fn ee_fixture_configure(host_fn: EeFixtureHostFn) {
    host::set_host(host_fn);
    super::poll::configure();
}

/// The fixture's start (EETestFixtureStart, after the engine is initialised).
pub fn ee_fixture_start() {
    super::poll::start();
}

/// The WON lobby's work on its own message loop (EETestFixture.cpp's UserEvent; lobby.rs).
pub extern "C" fn ee_fixture_lobby_work(_param: std::ffi::c_int) {
    super::lobby::work();
}
