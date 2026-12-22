//! The live scenario's lists: their names, their elements and the changes the editor's list buttons make.

use crate::editor::editor_world::current_manager;

/// Keep raw name bytes for the selector models.
pub(crate) fn scenario_names(
    _owner: &crate::sim_world::WorldCell,
    kind: ee_sim::scenario::lists::NameList,
    sim_world: &mut ee_sim::World,
) -> Vec<Vec<u8>> {
    use ee_sim::scenario::lists::names_in;
    let manager = current_manager(sim_world).expect("live manager");
    {
        let world = &mut *sim_world;
        names_in(world.scenario_mut(), manager, kind)
    }
}

pub(crate) fn display_names(
    owner: &crate::sim_world::WorldCell,
    kind: ee_sim::scenario::lists::NameList,
    sim_world: &mut ee_sim::World,
) -> Vec<String> {
    scenario_names(owner, kind, sim_world).into_iter().map(|name| String::from_utf8_lossy(&name).into_owned()).collect()
}

/// The element at `index` of the scenario's list `list`.
pub(crate) fn scenario_element(
    _owner: &crate::sim_world::WorldCell,
    list: ee_sim::scenario::lists::ScenarioElementKind,
    index: u32,
    sim_world: &ee_sim::World,
) -> Option<ee_sim::ids::ScenarioElementId> {
    {
        let world = sim_world;
        ee_sim::scenario::store::ScenarioLists::current(world).list(list).get(index as usize).copied()
    }
}

/// Change the scenario's list of `kind`.
pub(crate) fn edit_scenario_list(
    kind: ee_sim::scenario::lists::ScenarioElementKind,
    edit: crate::editor::editor_effects::ListEdit,
    sim_world: &mut ee_sim::World,
) {
    use crate::editor::editor_effects::ListEdit;
    use ee_sim::scenario::lists::{delete, duplicate, move_entry, new, sort, LiveLists};
    let manager = current_manager(sim_world).expect("live manager");
    let lists = &mut LiveLists::in_world(sim_world, manager);
    match edit {
        ListEdit::Sort => {
            sort(lists, kind);
        }
        ListEdit::MoveDown(index) => {
            move_entry(lists, kind, index, false);
        }
        ListEdit::MoveUp(index) => {
            move_entry(lists, kind, index, true);
        }
        ListEdit::Delete(index) => {
            delete(lists, kind, index);
        }
        ListEdit::Duplicate(index) => {
            duplicate(lists, kind, index);
        }
        ListEdit::New => {
            new(lists, kind);
        }
    }
}
