//! The fixture's C ABI (TEST ONLY): EETestFixture.cpp's calls in.

use super::host;

/// The test switches (EETestFixtureConfigure, first in EERun): marks the host configured, then reads EE_TEST_UI and the
/// switches.
pub fn ee_fixture_configure(defeat_guard: &ee_sim::units::player_rest::DefeatGuard) {
    host::mark_configured();
    super::poll::configure(defeat_guard);
}

/// The fixture's start (EETestFixtureStart, after the engine is initialised).
pub fn ee_fixture_start() {
    super::poll::start();
}
