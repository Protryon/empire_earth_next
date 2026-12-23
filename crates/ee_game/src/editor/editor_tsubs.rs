//! The trigger tab's five pages: their order, what the tab asks of the open one and each page's selection.
//! The pages are owned and called by `editor_tscreen_ffi.rs`.

use std::sync::Mutex;

use crate::editor::editor_effects::ListEdit;

/// The trigger editor's pages, in the order of their tabs.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum TriggerSubScreen {
    #[default]
    Triggers,
    Conditions,
    Effects,
    Objects,
    Areas,
}

impl TriggerSubScreen {
    pub const ALL: [Self; 5] = [Self::Triggers, Self::Conditions, Self::Effects, Self::Objects, Self::Areas];

    /// The page of a former tab button's id, as the scripts and the fixture name it.
    pub fn from_tab_control(id: u32) -> Option<Self> {
        Self::ALL.get(id.checked_sub(0x7d0)? as usize).copied()
    }

    /// The page's group of controls in the editor's form.
    pub const fn group(self) -> u32 {
        match self {
            Self::Triggers => 9,
            Self::Objects => 10,
            Self::Areas => 11,
            Self::Conditions => 12,
            Self::Effects => 13,
        }
    }
}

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
pub struct Subs([Sub; TriggerSubScreen::ALL.len()]);

impl Subs {
    pub fn get(&self, page: TriggerSubScreen) -> &Sub {
        &self.0[page as usize]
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
        let area = subs.get(TriggerSubScreen::Areas);
        assert_eq!(area.current(), (0, false));
        area.set(Some(4), None);
        assert_eq!(area.current(), (4, false));
        area.set(None, Some(true));
        assert_eq!(area.current(), (4, true));
        area.set(None, Some(false));
        assert_eq!(area.current(), (4, false));
        // another page is untouched
        assert_eq!(subs.get(TriggerSubScreen::Triggers).current(), (0, false));
    }

    #[test]
    fn a_page_keeps_its_old_tab_button_and_group() {
        let pages = TriggerSubScreen::ALL;
        assert_eq!([0x7d0, 0x7d1, 0x7d2, 0x7d3, 0x7d4].map(TriggerSubScreen::from_tab_control), pages.map(Some));
        assert_eq!([0x7cf, 0x7d5].map(TriggerSubScreen::from_tab_control), [None, None]);
        assert_eq!(pages.map(TriggerSubScreen::group), [9, 12, 13, 10, 11]);
        assert_eq!(pages.map(|page| page as i32), [0, 1, 2, 3, 4]);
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
