//! Make the editor's whole actions, and the world calls they share.
#![allow(clippy::unnecessary_cast)]
#![cfg_attr(test, allow(unused_imports, dead_code, unused_variables))]

use crate::gamecpp::P;

use crate::editor::editor_whole::SewKind;
use crate::gamecpp::game_actions_cpp_host::GameAction;

/// A new action, which has done what its kind does at once (a deletion posts itself).
pub(crate) fn sea_new(kind: SewKind, sim_world: &mut ee_sim::World) -> GameAction {
    #[cfg(not(test))]
    {
        sea_new_with_payload(kind, sim_world).0
    }
    #[cfg(test)]
    {
        GameAction::default()
    }
}

#[cfg(not(test))]
pub(crate) fn sea_new_with_payload(
    kind: SewKind,
    sim_world: &mut ee_sim::World,
) -> (GameAction, crate::editor::editor_whole::SewActionRef) {
    let mut payload = None;
    let action = GameAction::new_with(crate::commands::game_actions::ActionKind::EditorWhole, |owner| {
        let value = crate::editor::editor_whole::SewActionRef::new(owner.data.owner, kind);
        owner.mAction = Some(value.clone());
        payload = Some(value);
    });
    let payload = payload.expect("game action initialized its payload");
    payload.begin(sim_world);
    (action, payload)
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
    let old = sim_world.world_record.mEnvironmentManager as P;
    let manager = super::weather::new_manager(environment, sim_world);
    sim_world.world_record.mEnvironmentManager = manager;
    super::weather::install_manager(owner, manager as P, sim_world);
    if old != 0 {
        crate::gamecpp::delete_environment(owner, old, sim_world);
    }
}
