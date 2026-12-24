//! The fixture's entry points (TEST ONLY).

use super::host;

/// The test switches (EETestFixtureConfigure, first in EERun): marks the host configured, then reads EE_TEST_UI and the
/// switches.
pub fn fixture_configure(owner: &crate::sim_world::WorldCell, sim_world: &mut ee_sim::World) {
    host::mark_configured();
    super::poll::configure(owner, sim_world);
}
