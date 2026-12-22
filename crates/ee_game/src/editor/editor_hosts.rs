//! Trigger editor operations over the shared form and world.
#![allow(clippy::unnecessary_cast)] // c_long and c_ulong are 32 bits on Windows, 64 on LP64

use crate::editor::editor_calls as calls;

use crate::editor::editor_form::*;
use crate::editor::editor_ids::*;

/// cbindgen:ignore
mod sys {}

/// The editor's tab group `group`'s tab (`GetTab`).
fn tab(group: i32) -> usize {
    calls::segr_tab(crate::editor::editor_form_ffi::active_handle(EE_SCREENS_SEFM_GROUP + group as u32))
}

/// The editor's trigger tab (`GetTriggerTab`).
pub(crate) fn trigger_tab() -> usize {
    tab(EE_SCREENS_SE_EDITOR_TAB_TRIGGERS)
}

pub(crate) fn player_count() -> i32 {
    let players = tab(EE_SCREENS_SE_EDITOR_TAB_PLAYERS);
    calls::with_players(players, |tab, _| tab.player_count()) as i32
}

/// Send the editor's trigger tab a command.
pub(crate) fn trigger_command(command: crate::editor::editor_tscreen::TriggerCommand, world: &mut ee_sim::World) {
    calls::send_trigger(trigger_tab(), command, world);
}
