//! The fixture's C ABI (TEST ONLY): EETestFixture.cpp's calls in.

use super::host;

/// The test switches (EETestFixtureConfigure, first in EERun): marks the host configured, then reads EE_TEST_UI and the
/// switches.
pub fn ee_fixture_configure(owner: &crate::sim_world::WorldCell, sim_world: &mut ee_sim::World) {
    host::mark_configured();
    super::poll::configure(owner, sim_world);
}

/// The fixture's start (EETestFixtureStart, after the engine is initialised).
pub fn ee_fixture_start(worker: &'static crate::sim_world::WorldCell, sim_world: &mut ee_sim::World) {
    super::poll::start(worker, sim_world);
}
