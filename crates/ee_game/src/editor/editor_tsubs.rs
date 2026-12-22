//! The trigger tab's five pages: their order, what the tab asks of the open one and each page's selection.
//! The pages are owned and called by `editor_tscreen_ffi.rs`.

use std::sync::Mutex;

use crate::editor::editor_effects::ListEdit;

/// The pages by index, in the order they are made.
pub const SUB_TRIGGER: usize = 0;
pub const SUB_CONDITION: usize = 1;
pub const SUB_EFFECT: usize = 2;
pub const SUB_OBJECT: usize = 3;
pub const SUB_AREA: usize = 4;
pub const SUB_COUNT: usize = 5;

/// What the trigger tab asks of a page, with the page's selection. A page ignores what it has no use for: only the
/// area page updates with the frame, only the object and area pages follow the mouse or are deactivated, only the
/// condition and effect pages refresh, and only the trigger and area pages hide and show with the editor's UI.
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum PageEvent {
    Sort,
    MoveDown,
    MoveUp,
    Delete,
    Duplicate,
    New,
    Activate,
    Deactivate,
    Store,
    Load,
    Hide,
    Show,
    Update,
    UpdateKeys,
    MouseMove([f32; 2]),
    Refresh,
}

impl PageEvent {
    /// The change to the scenario's list, `entry` being the selected entry's place in it.
    pub fn list_edit(self, entry: u32) -> Option<ListEdit> {
        Some(match self {
            Self::Sort => ListEdit::Sort,
            Self::MoveDown => ListEdit::MoveDown(entry),
            Self::MoveUp => ListEdit::MoveUp(entry),
            Self::Delete => ListEdit::Delete(entry),
            Self::Duplicate => ListEdit::Duplicate(entry),
            Self::New => ListEdit::New,
            _ => return None,
        })
    }
}

/// The index and its validity change together. Keep the last index when
/// deselecting a row so returning to a page can restore its position.
#[derive(Default)]
pub struct Sub {
    current: Mutex<(u32, bool)>,
}

impl Sub {
    pub fn current(&self) -> (u32, bool) {
        *self.current.lock().unwrap_or_else(|e| e.into_inner())
    }

    pub fn set(&self, selection: Option<u32>, has: Option<bool>) {
        let mut state = self.current.lock().unwrap_or_else(|e| e.into_inner());
        if let Some(selection) = selection {
            state.0 = selection;
        }
        if let Some(has) = has {
            state.1 = has;
        }
    }
}

/// The five pages' selections.
#[derive(Default)]
pub struct Subs([Sub; SUB_COUNT]);

impl Subs {
    /// The page `page`'s selection (`None` out of range).
    pub fn get(&self, page: usize) -> Option<&Sub> {
        self.0.get(page)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_page_starts_with_no_selection_and_keeps_its_index_when_deselected() {
        fn shared<T: Send + Sync>() {}
        shared::<Subs>();
        let subs = Subs::default();
        let area = subs.get(SUB_AREA).unwrap();
        assert_eq!(area.current(), (0, false));
        area.set(Some(4), None);
        assert_eq!(area.current(), (4, false));
        area.set(None, Some(true));
        assert_eq!(area.current(), (4, true));
        area.set(None, Some(false));
        assert_eq!(area.current(), (4, false));
        // another page is untouched; there is no sixth
        assert_eq!(subs.get(SUB_TRIGGER).unwrap().current(), (0, false));
        assert!(subs.get(SUB_COUNT).is_none());
    }

    #[test]
    fn only_the_list_buttons_change_the_scenarios_list() {
        assert_eq!(PageEvent::MoveUp.list_edit(5), Some(ListEdit::MoveUp(5)));
        assert_eq!(PageEvent::MoveDown.list_edit(5), Some(ListEdit::MoveDown(5)));
        assert_eq!(PageEvent::Delete.list_edit(5), Some(ListEdit::Delete(5)));
        assert_eq!(PageEvent::Duplicate.list_edit(5), Some(ListEdit::Duplicate(5)));
        assert_eq!(PageEvent::Sort.list_edit(5), Some(ListEdit::Sort));
        assert_eq!(PageEvent::New.list_edit(5), Some(ListEdit::New));
        for event in [PageEvent::Load, PageEvent::Store, PageEvent::Activate, PageEvent::MouseMove([1.0, 2.0])] {
            assert_eq!(event.list_edit(5), None);
        }
    }
}
