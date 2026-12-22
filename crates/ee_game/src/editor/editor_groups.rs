//! The scenario editor's seven tab groups as Rust objects (the scenario editor lane, round 1): once the C++ base
//! `EEUIFSEMainGroup` (vtable 0x442e14: eleven slots, all empty but `MouseMove`'s pure one) and its subclasses
//! `EEUIFSEMap`, `EEUIFSEElevation`, `EEUIFSETerrain`, `EESEUnit`, `EESETriggerScreen`, `EESEPlayerScreen` and
//! `EESEInstructions`, each a holder of its Rust tab (`editor_map.rs` .. `editor_instructions.rs`) whose slots
//! forwarded to it. The editor form (`editor_form.rs`) makes them by kind and calls their slots through its host
//! ([`GroupCall`]); the group (`editor_groups_ffi.rs`) holds the tab and answers.
//!
//! [`overrides`] is the classes' vtables: which slot each tab overrode (the others were the base's empty one).

use crate::editor::editor_form::*;

/// The tabs (`kEditorTab*`, editor_ids.rs: `CreateTabGroup`'s cases).
pub const TAB_MAP: u32 = 0;
pub const TAB_ELEVATION: u32 = 1;
pub const TAB_TERRAIN: u32 = 2;
pub const TAB_UNITS: u32 = 3;
pub const TAB_TRIGGERS: u32 = 4;
pub const TAB_PLAYERS: u32 = 5;
pub const TAB_INSTRUCTIONS: u32 = 6;

/// Whether the tab `tab`'s class overrode the base slot `call`.
pub(crate) fn overrides(tab: u32, call: GroupCall) -> bool {
    use GroupCall::*;
    match tab {
        // (the map's and the player tab's MouseMove were empty overrides of the pure slot)
        TAB_MAP => matches!(call, Enter),
        TAB_ELEVATION => matches!(call, Update | Leave | MouseMove(_)),
        TAB_TERRAIN => matches!(call, Update | Leave | Enter | MouseMove(_)),
        TAB_UNITS => matches!(call, Update | Leave | Enter | MouseMove(_) | UpdateKeys),
        TAB_TRIGGERS => true,
        // (the instructions' Leave was `this->Store()`)
        TAB_PLAYERS | TAB_INSTRUCTIONS => matches!(call, Leave | Load | Enter | Store),
        _ => false,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_vtables() {
        use GroupCall::*;
        let at = MouseMove([3.0, 5.0]);
        assert!(overrides(TAB_MAP, Enter));
        assert!(!overrides(TAB_MAP, at));
        assert!(overrides(TAB_ELEVATION, at));
        assert!(!overrides(TAB_ELEVATION, Enter));
        assert!(overrides(TAB_TERRAIN, Leave));
        assert!(!overrides(TAB_UNITS, Store));
        for call in [Update, Leave, Disable, Load, Enter, Store, Enable, at, UpdateKeys] {
            assert!(overrides(TAB_TRIGGERS, call), "{call:?}");
        }
        assert!(overrides(TAB_PLAYERS, Store));
        assert!(!overrides(TAB_PLAYERS, Update));
        assert!(overrides(TAB_INSTRUCTIONS, Leave));
        assert!(!overrides(TAB_INSTRUCTIONS, at));
        assert!(!overrides(7, Enter));
    }
}
