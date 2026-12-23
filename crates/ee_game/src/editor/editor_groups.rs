//! The scenario editor's seven tab groups as Rust objects (the scenario editor lane, round 1): once the C++ base
//! `EEUIFSEMainGroup` (vtable 0x442e14: eleven slots, all empty but `MouseMove`'s pure one) and its subclasses
//! `EEUIFSEMap`, `EEUIFSEElevation`, `EEUIFSETerrain`, `EESEUnit`, `EESETriggerScreen`, `EESEPlayerScreen` and
//! `EESEInstructions`, each a holder of its Rust tab (`editor_map.rs` .. `editor_instructions.rs`) whose slots
//! forwarded to it. The editor form (`editor_form.rs`) makes them by kind and calls their slots through its host
//! ([`GroupCall`]); the group (`editor_groups_ffi.rs`) holds the tab and answers.
//!
//! [`overrides`] is the classes' vtables: which slot each tab overrode (the others were the base's empty one).

use crate::editor::editor_form::*;
use crate::ui_runtime::world_form::FormKey;

/// The editor's seven pages, in the order of their buttons (`kEditorTab*`: `CreateTabGroup`'s cases).
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, PartialOrd, Ord)]
pub enum EditorPage {
    #[default]
    Map,
    Elevation,
    Terrain,
    Units,
    Triggers,
    Players,
    Instructions,
}

impl EditorPage {
    pub const ALL: [Self; 7] =
        [Self::Map, Self::Elevation, Self::Terrain, Self::Units, Self::Triggers, Self::Players, Self::Instructions];

    /// The page of the button `index`, for the numbers the UI and the scripted editor name a page by.
    pub fn from_index(index: usize) -> Option<Self> {
        Self::ALL.get(index).copied()
    }

    pub const fn index(self) -> usize {
        self as usize
    }

    /// The page's button and controls.
    pub fn tab(self) -> &'static EditorTab {
        &EDITOR_TABS[self.index()]
    }
}

/// One editor's tab: two editors never share one, so a command for a closed editor reaches nobody.
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord)]
pub(crate) struct TabKey {
    pub form: FormKey,
    pub page: EditorPage,
}

/// Whether the page `page`'s class overrode the base slot `call`.
pub(crate) fn overrides(page: EditorPage, call: GroupCall) -> bool {
    use GroupCall::*;
    match page {
        // (the map's and the player tab's MouseMove were empty overrides of the pure slot)
        EditorPage::Map => matches!(call, Enter),
        EditorPage::Elevation => matches!(call, Update | Leave | MouseMove(_)),
        EditorPage::Terrain => matches!(call, Update | Leave | Enter | MouseMove(_)),
        EditorPage::Units => matches!(call, Update | Leave | Enter | MouseMove(_) | UpdateKeys),
        EditorPage::Triggers => true,
        // (the instructions' Leave was `this->Store()`)
        EditorPage::Players | EditorPage::Instructions => matches!(call, Leave | Load | Enter | Store),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_page_is_named_by_its_button_and_no_other_number_names_one() {
        for (index, page) in EditorPage::ALL.into_iter().enumerate() {
            assert_eq!((page.index(), EditorPage::from_index(index)), (index, Some(page)));
            assert_eq!(page.tab().page, page);
        }
        assert_eq!(EditorPage::from_index(EDITOR_TABS.len()), None);
    }

    #[test]
    fn the_vtables() {
        use GroupCall::*;
        let at = MouseMove([3.0, 5.0]);
        assert!(overrides(EditorPage::Map, Enter));
        assert!(!overrides(EditorPage::Map, at));
        assert!(overrides(EditorPage::Elevation, at));
        assert!(!overrides(EditorPage::Elevation, Enter));
        assert!(overrides(EditorPage::Terrain, Leave));
        assert!(!overrides(EditorPage::Units, Store));
        for call in [Update, Leave, Disable, Load, Enter, Store, Enable, at, UpdateKeys] {
            assert!(overrides(EditorPage::Triggers, call), "{call:?}");
        }
        assert!(overrides(EditorPage::Players, Store));
        assert!(!overrides(EditorPage::Players, Update));
        assert!(overrides(EditorPage::Instructions, Leave));
        assert!(!overrides(EditorPage::Instructions, at));
    }
}
