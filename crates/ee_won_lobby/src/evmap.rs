//! Historical event mappings for dialogs.

use EeWonLobbyDlgEvent as Dv;

// WONGUI's `WindowEventType` (ee/wonapi/WONEventTypes.h: the enum's places)
const BUTTON_PRESSED: i32 = 15;
const INPUT_TEXT_CHANGED: i32 = 21;
const LIST_ITEM_CLICKED: i32 = 23;
const COMBO_SEL_CHANGED: i32 = 27;
// the lobby's (ee/wonapi/WONLobbyEventTypes.h)
const GOT_HTTP_DOCUMENT: i32 = 100024;

/// The event an inward `Event` carries (the C++ shell maps the `ComponentEvent`'s type).
#[repr(u32)]
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum EeWonLobbyDlgEvent {
    Other = 0,
    InputTextChanged = 1,
    ButtonPressed = 2,
    ComboSelChanged = 3,
    /// `LobbyEvent_GotHTTPDocument` (round 3: a `GotHTTPDocumentEvent`, broadcast when a download finished)
    GotHttpDocument = 4,
    /// `ComponentEvent_ListItemClicked` (round 6: a `ListItemClickedEvent`)
    ListItemClicked = 5,
}

/// `LobbyRustDialog::HandleComponentEvent`'s choice: the dialogs' event kind.
pub fn dlg_event_of(t: i32) -> Dv {
    match t {
        INPUT_TEXT_CHANGED => Dv::InputTextChanged,
        BUTTON_PRESSED => Dv::ButtonPressed,
        COMBO_SEL_CHANGED => Dv::ComboSelChanged,
        GOT_HTTP_DOCUMENT => Dv::GotHttpDocument,
        LIST_ITEM_CLICKED => Dv::ListItemClicked,
        _ => Dv::Other,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn recognized_dialog_events_and_other_numbers_stay_distinct() {
        for (id, kind) in [
            (15, Dv::ButtonPressed),
            (21, Dv::InputTextChanged),
            (23, Dv::ListItemClicked),
            (27, Dv::ComboSelChanged),
            (100024, Dv::GotHttpDocument),
            (22, Dv::Other),
            (24, Dv::Other),
        ] {
            assert_eq!(dlg_event_of(id), kind);
        }
    }
}
