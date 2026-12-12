//! Historical event mappings for dialogs and popups.

#[cfg(test)]
use crate::lobbypopup::EeWonLobbyPopupEvent as Pv;
use EeWonLobbyDlgEvent as Dv;

// WONGUI's `WindowEventType` (ee/wonapi/WONEventTypes.h: the enum's places)
const BUTTON_PRESSED: i32 = 15;
const INPUT_TEXT_CHANGED: i32 = 21;
const LIST_ITEM_CLICKED: i32 = 23;
#[cfg(test)]
const LIST_ITEM_UP_CLICKED: i32 = 24;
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

/// `LobbyRustPopup::HandleComponentEvent`'s choice: the popups' event kind.
#[cfg(test)]
pub fn popup_event_of(t: i32) -> Pv {
    if t == LIST_ITEM_UP_CLICKED {
        Pv::ItemUpClicked
    } else {
        Pv::Other
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_maps_name_their_types() {
        assert_eq!(dlg_event_of(23), Dv::ListItemClicked);
        assert_eq!(dlg_event_of(22), Dv::Other);
        assert_eq!(popup_event_of(24), Pv::ItemUpClicked);
        assert_eq!(popup_event_of(23), Pv::Other);
    }
}
