//! Trigger editor operations over the shared form and world.
#![allow(clippy::unnecessary_cast)] // c_long and c_ulong are 32 bits on Windows, 64 on LP64

use crate::editor::editor_calls as calls;

use crate::editor::editor_form::*;
use crate::editor::editor_ids::*;
use crate::editor::editor_object::*;
use crate::editor::editor_trigx::*;

/// cbindgen:ignore
mod sys {}

/// The editor's tab group `group`'s tab (`GetTab`).
fn tab(group: i32) -> usize {
    calls::segr_tab(crate::editor::editor_form_ffi::active_handle(EE_SCREENS_SEFM_GROUP + group as u32))
}

/// The editor's trigger tab (`GetTriggerTab`).
fn trigger_tab() -> usize {
    tab(EE_SCREENS_SE_EDITOR_TAB_TRIGGERS)
}

// ---------------------------------------------------------------------------------------- the trigger screen

/// Resolve the tab when jumping to a condition or effect from a row.
pub(crate) fn setrx(op: u32, call: &mut crate::editor::editor_trigx::Statement<'_>) -> i32 {
    if op == EE_SCREENS_SETRX_TRIGGER_TAB {
        call.found(trigger_tab());
    }
    0
}

// ---------------------------------------------------------------------------------------- the object screen

/// The object screen's statements (`EE_SCREENS_SEOB_OP_*` from 100, `EE_SCREENS_SEOBX_*` from 200).
pub(crate) fn seobx(op: u32, p: [usize; 3], i: &mut [i32; 4], f: &mut [f32; 4], sim_world: &mut ee_sim::World) -> i32 {
    match op {
        EE_SCREENS_SEOB_OP_CLEAR_SELECTION => {
            calls::run_form_command(FormCommand::ClearSelection, sim_world);
        }
        EE_SCREENS_SEOB_OP_PLAYER_COUNT => {
            let players = tab(EE_SCREENS_SE_EDITOR_TAB_PLAYERS);
            return calls::with_players(players, |tab, _| tab.player_count()) as i32;
        }
        EE_SCREENS_SEOB_OP_SELECTED_UNIT_ID => {
            return crate::editor::editor_form_ffi::selected_unit_id(i[0] as u32) as i32
        }
        EE_SCREENS_SEOB_OP_SELECTED_COUNT => return calls::sefm_selected_count() as i32,
        _ => return crate::editor::editor_seunx_direct::seobx(op, p, i, f, sim_world).unwrap_or(0),
    }
    0
}

pub(crate) fn player_count() -> i32 {
    let players = tab(EE_SCREENS_SE_EDITOR_TAB_PLAYERS);
    calls::with_players(players, |tab, _| tab.player_count()) as i32
}

/// Send the editor's trigger tab a command.
pub(crate) fn trigger_command(command: crate::editor::editor_tscreen::TriggerCommand, world: &mut ee_sim::World) {
    calls::send_trigger(trigger_tab(), command, world);
}

pub(crate) fn trigger_call(action: u32, world: &mut ee_sim::World) {
    calls::sets_call(trigger_tab(), action, 0, world);
}
