//! Live trigger editor actions, scenario records, sorting and navigation.
#![allow(clippy::unnecessary_cast)] // c_long and c_ulong are 32 bits on Windows, 64 on LP64

use crate::editor::editor_records::{Edit, RecordText};
use crate::editor::editor_world::current_manager;

use crate::editor::editor_trigx::{self as trgx, *};
use crate::hud::hud_direct::resource_string;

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

/// `gWorld.mScenarioManager->GetEntry(list, index)` (0 past the end).
pub(crate) fn scenario_entry(
    owner: &crate::sim_world::WorldCell,
    list: ee_sim::scenario::lists::ScenarioElementKind,
    index: u32,
    sim_world: &ee_sim::World,
) -> usize {
    scenario_element(owner, list, index, sim_world).map_or(0, |id| id.to_raw() as usize)
}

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

/// Resolve scenario elements by id and borrow the caller's text and object lists.
fn scenario(
    owner: &'static crate::sim_world::WorldCell,
    op: u32,
    call: &mut Statement<'_>,
    i: &mut [i32; 4],
    sim_world: &mut ee_sim::World,
) -> Option<i32> {
    use ee_sim::ids::ScenarioElementId;
    use ee_sim::scenario::entry::object_set_parent_for;
    use ee_sim::scenario::lists::*;
    let p = call.args;
    let eid = || ScenarioElementId::from_raw(p[0] as u64).expect("live scenario element id");
    let input = call.input;
    let index = |v: i32| v as u32;
    let commit = |edit: Edit<'_>, sim_world: &mut ee_sim::World| {
        edit.commit(owner, eid(), sim_world);
        0
    };
    let text =
        |field: RecordText, sim_world: &mut ee_sim::World| field.read(owner, eid(), sim_world).unwrap_or_default();
    fn edit_lists<R>(
        _owner: &crate::sim_world::WorldCell,
        edit: impl FnOnce(&mut LiveLists<'_>) -> R,
        sim_world: &mut ee_sim::World,
    ) -> R {
        let manager = current_manager(sim_world).expect("live manager");
        {
            let world = &mut *sim_world;
            edit(&mut LiveLists::in_world(world, manager))
        }
    }
    Some(match op {
        // ee_screenscpp_seetx: the elements and their texts
        EE_SCREENS_SEETX_OBJECT => {
            call.found(scenario_entry(owner, ScenarioElementKind::Objects, index(i[0]), sim_world))
        }
        EE_SCREENS_SEETX_OBJECT_NAME => call.write(&text(RecordText::ObjectName, sim_world)),
        // the manager's lists
        EE_SCREENS_SEETX_SM_SORT => {
            edit_lists(owner, |lists| sort(lists, ScenarioElementKind::from_slot(i[0] as u32)), sim_world);
            0
        }
        EE_SCREENS_SEETX_SM_MOVE => {
            edit_lists(
                owner,
                |lists| move_entry(lists, ScenarioElementKind::from_slot(i[0] as u32), index(i[1]), i[2] != 0),
                sim_world,
            );
            0
        }
        EE_SCREENS_SEETX_SM_DELETE => {
            edit_lists(
                owner,
                |lists| {
                    delete(lists, ScenarioElementKind::from_slot(i[0] as u32), index(i[1]));
                },
                sim_world,
            );
            0
        }
        EE_SCREENS_SEETX_SM_DUPLICATE => {
            edit_lists(
                owner,
                |lists| {
                    duplicate(lists, ScenarioElementKind::from_slot(i[0] as u32), index(i[1]));
                },
                sim_world,
            );
            0
        }
        EE_SCREENS_SEETX_SM_NEW => {
            edit_lists(
                owner,
                |lists| {
                    new(lists, ScenarioElementKind::from_slot(i[0] as u32));
                },
                sim_world,
            );
            0
        }
        // ee_screenscpp_seobx: the object
        EE_SCREENS_SEOBX_SET_PARENT => {
            ({
                let world = &mut *sim_world;
                object_set_parent_for(world, eid(), i[1])
            });
            0
        }
        EE_SCREENS_SEOBX_SET_NAME => commit(Edit::Text(RecordText::ObjectName, input), sim_world),
        _ => return None,
    })
}

/// One statement of the family: a toolkit call answered here, else its file's C++ statement host.
fn statement(
    owner: &'static crate::sim_world::WorldCell,
    op: u32,
    call: &mut Statement<'_>,
    i: &mut [i32; 4],
    f: &mut [f32; 4],
    sim_world: &mut ee_sim::World,
) -> i32 {
    let p = call.args;
    match op {
        EE_SCREENS_TRGX_R_SET_TRIGGER_TEXT => {
            crate::editor::editor_form_ffi::set_trigger_text(i[1] != 0, call.input);
            0
        }
        EE_SCREENS_TRGX_R_TRIGGER_NAME => {
            call.write(&crate::editor::editor_form_ffi::editor_snapshot().trigger_draft.name)
        }
        EE_SCREENS_TRGX_R_STRING => match resource_string(i[0] as u32 as i64) {
            Some(t) => call.write(t),
            None => -1,
        },
        _ => {
            if let Some(r) = scenario(owner, op, call, i, sim_world) {
                return r;
            }
            use crate::editor::editor_hosts as hosts;
            match op {
                EE_SCREENS_SEETX_TRIGGER_CALL => {
                    hosts::trigger_call(i[0] as u32, sim_world);
                    0
                }
                200..=299 => hosts::seobx(op, p, i, f, sim_world),
                _ => 0,
            }
        }
    }
}

// ---- the hosts' entries (after editor_direct's toolkit answers; `None`: the C++ host's)

/// The object screen's host.
pub(crate) fn seob(
    owner: &'static crate::sim_world::WorldCell,
    op: u32,
    p: &mut Statement<'_>,
    i: &mut [i32; 4],
    f: &mut [f32; 4],
    sim_world: &mut ee_sim::World,
) -> Option<i32> {
    trgx::seob(owner, &mut |op, p, i, f, world| statement(owner, op, p, i, f, world), op, p, i, f, sim_world)
}
