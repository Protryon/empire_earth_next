//! Trigger editor operations over the shared form and world.
#![allow(clippy::unnecessary_cast)] // c_long and c_ulong are 32 bits on Windows, 64 on LP64

use crate::editor::editor_calls as calls;

use crate::editor::editor_form_ffi::current_tab;
use crate::editor::editor_groups::EditorPage;

pub(crate) fn player_count() -> i32 {
    calls::with_players(current_tab(EditorPage::Players), |tab, _| tab.player_count()) as i32
}

/// Send the editor's trigger tab a command.
pub(crate) fn trigger_command(command: crate::editor::editor_tscreen::TriggerCommand, world: &mut ee_sim::World) {
    calls::send_trigger(current_tab(EditorPage::Triggers), command, world);
}
