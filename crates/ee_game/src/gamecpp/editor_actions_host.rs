//! Make the editor's whole actions, and the world calls they share.
#![allow(clippy::unnecessary_cast)]
#![cfg_attr(test, allow(unused_imports, dead_code, unused_variables))]

use crate::gamecpp::P;

use crate::editor::editor_whole::{SewActionRef, SewKind};

/// A new editor action. Some kinds post themselves at once; the others wait for a gesture or [`post`].
pub(crate) fn sea_new(kind: SewKind, sim_world: &mut ee_sim::World) -> SewActionRef {
    let action = SewActionRef::new(kind);
    #[cfg(not(test))]
    action.begin(sim_world);
    action
}

/// Post one run of the action.
pub(crate) fn post(action: &SewActionRef) {
    #[cfg(not(test))]
    crate::commands::runtime::post(super::game_actions_cpp_host::GameAction::whole(action));
}

/// The unit under the mouse, referenced.
pub(crate) fn pick_at_mouse(
    owner: &crate::sim_world::WorldCell,
    sim_world: &mut ee_sim::World,
) -> Option<ee_sim::ids::UnitId> {
    let mouse = crate::gamecpp::msg_direct::mouse_position();
    let unit = crate::gamecpp::picker::pick_default_at(owner, [mouse.x, mouse.y], 0, true, sim_world);
    sim_world.units().id_of_handle(unit as u64)
}

/// Give the world a new scenario manager and a new environment manager.
#[cfg(not(test))]
pub(crate) fn renew_managers(owner: &crate::sim_world::WorldCell, sim_world: &mut ee_sim::World) {
    let old = sim_world.world_record.mScenarioManager as P;
    let manager = crate::gamecpp::new_scenario_manager(owner, sim_world);
    sim_world.world_record.mScenarioManager = manager;
    if old != 0 {
        crate::gamecpp::app_direct_ops::st_delete_scenario(old, sim_world);
    }
    let Some(effects) = super::fx_world::current(sim_world) else { return };
    let environment = effects.environment();
    let manager = super::weather::new_manager(environment, sim_world);
    let old = sim_world.world_record.mEnvironmentManager.replace(manager);
    super::weather::install_manager(owner, manager, sim_world);
    if let Some(old) = old {
        crate::gamecpp::delete_environment(owner, old, sim_world);
    }
}
