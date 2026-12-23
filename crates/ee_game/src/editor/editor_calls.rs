//! Editor tab and action adapters for the statement hosts. Unit tests use
//! inert adapters while checking the surrounding sequence of statements.

#![allow(clippy::too_many_arguments)]

pub(crate) use real::*;

use crate::editor::editor_groups::TabKey;
use crate::editor::editor_players::{Players, PlayersHost};

/// Take a shared reference to the Players tab before invoking the host. A page
/// change may immediately read this tab again while populating a tech list.
pub(crate) fn with_players<T: Default>(
    tab: Option<TabKey>,
    run: impl FnOnce(&Players, &mut dyn PlayersHost) -> T,
) -> T {
    #[cfg(not(test))]
    if let Some(tab) = tab.and_then(crate::editor::editor_groups_ffi::players_tab) {
        let mut host = tab.host;
        return run(&tab.players, &mut host);
    }
    #[cfg(test)]
    let _ = (tab, run);
    T::default()
}

#[cfg(not(test))]
mod real {
    use super::TabKey;
    use crate::editor::{
        editor_form_ffi, editor_groups_ffi, editor_tscreen::TriggerCommand, editor_tscreen_ffi::TriggerPages,
    };

    pub(crate) use editor_form_ffi::{exit_after_save, run_form_command};
    pub fn sefm_selected_count() -> u32 {
        editor_form_ffi::selected_unit_count()
    }
    pub(crate) fn send_trigger(tab: Option<TabKey>, command: TriggerCommand, sim_world: &mut ee_sim::World) {
        if let Some(tab) = tab.and_then(editor_groups_ffi::trigger_tab) {
            tab.handle(command, sim_world);
        }
    }
    /// The trigger tab `tab`'s pages, when it is a trigger tab.
    pub(crate) fn with_trigger_pages<R>(tab: Option<TabKey>, call: impl FnOnce(&TriggerPages) -> R) -> Option<R> {
        tab.and_then(editor_groups_ffi::trigger_tab).map(|pages| call(&pages))
    }
    pub fn area_center() -> Option<[f32; 2]> {
        editor_form_ffi::editor_snapshot().trigger_area.center()
    }
}

#[cfg(test)]
mod real {
    pub(crate) fn exit_after_save() {}
    pub(crate) fn run_form_command(_: crate::editor::editor_form::FormCommand, _sim_world: &mut ee_sim::World) {}
    pub(crate) fn sefm_selected_count() -> u32 {
        0
    }
    pub(crate) fn send_trigger(
        _: Option<super::TabKey>,
        _: crate::editor::editor_tscreen::TriggerCommand,
        _sim_world: &mut ee_sim::World,
    ) {
    }
    pub(crate) fn area_center() -> Option<[f32; 2]> {
        None
    }
}
