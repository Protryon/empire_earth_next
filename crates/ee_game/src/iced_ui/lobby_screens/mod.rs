//! The lobby's iced screens (`lan_lobby`, `lobby_internet`, `lobby_dialogs`, `lobby_staging`) in the game: which
//! one stands in for the lobby's windows, the game pump, and the
//! live hosts over the lobby shell (`live.rs`, `crate::lobby::shell`).

use super::ScreenId;

// the seam's service side (lane J's `LobbyService`) builds the states and notices nothing here makes yet
#[allow(dead_code)]
pub(crate) mod backend;
pub(crate) mod browser;
pub(super) mod chat;
pub(crate) mod duel;
pub(crate) mod fonts;
// the LAN lobby on the lobby protocol (`lan.protocol: lobby`): its backend, browser and launch hand-off
#[cfg(not(target_arch = "wasm32"))]
pub(crate) mod lan_backend;
#[cfg(not(target_arch = "wasm32"))]
pub mod lan_launch;
#[cfg(not(target_arch = "wasm32"))]
pub(crate) mod lan_protocol;
#[cfg(not(target_arch = "wasm32"))]
mod launch_state;
pub(super) mod layout;
pub(crate) mod problem;
pub(crate) mod protocol;
pub(super) mod server_details;
pub(super) mod server_list;
#[cfg(not(target_arch = "wasm32"))]
pub(crate) mod service_backend;
#[cfg(not(target_arch = "wasm32"))]
mod services;
pub(super) mod skin;

#[cfg(all(not(test), not(target_arch = "wasm32")))]
mod lan;
#[cfg(all(not(test), not(target_arch = "wasm32")))]
pub(super) mod lan_protocol_live;
#[cfg(all(not(test), not(target_arch = "wasm32")))]
mod live;
#[cfg(all(not(test), not(target_arch = "wasm32")))]
pub(super) mod lobby_launch;
#[cfg(all(not(test), not(target_arch = "wasm32")))]
pub mod protocol_live;
#[cfg(all(not(test), not(target_arch = "wasm32")))]
mod staging;
#[cfg(all(not(test), not(target_arch = "wasm32")))]
pub(super) use lan::{dispatch_lan_lobby_action, read_lan_lobby_snapshot};
#[cfg(all(not(test), not(target_arch = "wasm32")))]
pub use live::drive_lobby;
#[cfg(all(not(test), not(target_arch = "wasm32")))]
pub(super) use live::*;
#[cfg(all(not(test), not(target_arch = "wasm32")))]
pub(super) use staging::{dispatch_lobby_staging_action, read_lobby_staging_snapshot};

/// The iced screens that stand in for the lobby's windows (the dialogs and staging are no toolkit form).
pub(super) fn is_lobby_screen(screen: ScreenId) -> bool {
    matches!(screen, ScreenId::LanLobby | ScreenId::LobbyInternet | ScreenId::LobbyDialogs | ScreenId::LobbyStaging)
}

/// An iced screen covers the lobby (the top of the screen stack is one of its screens): the graphics thread
/// draws it in place of the lobby's frame (any thread).
pub fn lobby_covered() -> bool {
    super::mailbox(|m| m.stack.last().is_some_and(|&s| is_lobby_screen(s)))
}

/// What the lobby shows (read on the UI thread).
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub(super) struct LobbyState {
    /// The top prompt belongs to the dedicated dialog screen.
    pub iced_dialog: bool,
    /// an active `AccountLogic` modal dialog (`TOUDialog`, `CreditsDialog`) rendered inside `LobbyInternet`
    pub internet_dialog: bool,
    /// this player is in a game (hosting or joined) and its Game tab is open: the staging room
    pub in_game: bool,
    /// the Internet screens (the login or the rooms)
    pub internet: bool,
    /// the LAN screen
    pub lan: bool,
}

/// The lobby owns the stack while open. A prompt can appear before a base screen is ready.
pub(super) fn choose_stack(state: Option<LobbyState>) -> Option<Vec<ScreenId>> {
    let state = state?;
    let base = if state.in_game {
        Some(ScreenId::LobbyStaging)
    } else if state.internet {
        Some(ScreenId::LobbyInternet)
    } else if state.lan {
        Some(ScreenId::LanLobby)
    } else {
        None
    };
    if state.internet_dialog {
        return Some(vec![ScreenId::LobbyInternet]);
    }
    if state.iced_dialog {
        let mut stack: Vec<ScreenId> = base.into_iter().collect();
        stack.push(ScreenId::LobbyDialogs);
        return Some(stack);
    }
    Some(base.into_iter().collect())
}

/// While a model prompt opens, its stack entry may still be pending until the next pump.
/// Shield the old surface from input, including keys that iced does not map. Window events
/// and pointer movement still reach the platform manager.
fn dialog_input(event: &ee_base::plat_ui::event::Event) -> bool {
    use ee_base::plat_ui::event::Event;
    matches!(
        event,
        Event::MouseDown(_)
            | Event::MouseUp(_)
            | Event::MouseWheel { .. }
            | Event::KeyDown(_)
            | Event::KeyUp(_)
            | Event::Text(_)
            | Event::TextEditing { .. }
    )
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_lobby_not_shown_leaves_the_choice_to_the_toolkit_forms() {
        assert_eq!(choose_stack(None), None);
    }

    #[test]
    fn an_iced_dialog_stacks_over_the_base_lobby_screen() {
        let s = LobbyState { iced_dialog: true, lan: true, ..Default::default() };
        assert_eq!(choose_stack(Some(s)), Some(vec![ScreenId::LanLobby, ScreenId::LobbyDialogs]));
        // Works over LobbyStaging too
        let staging = LobbyState { iced_dialog: true, lan: true, in_game: true, ..Default::default() };
        assert_eq!(choose_stack(Some(staging)), Some(vec![ScreenId::LobbyStaging, ScreenId::LobbyDialogs]));
        // TOU / Credits dialogs stay covered by LobbyInternet directly
        let internet_dlg = LobbyState { internet_dialog: true, internet: true, ..Default::default() };
        assert_eq!(choose_stack(Some(internet_dlg)), Some(vec![ScreenId::LobbyInternet]));
    }

    #[test]
    fn a_model_prompt_always_covers_the_lobby_and_owns_input() {
        use ee_base::plat_ui::event::{Event, KeyEvent, Modifiers, MouseButton, MouseButtonEvent};
        let s = LobbyState { iced_dialog: true, ..Default::default() };
        assert_eq!(choose_stack(Some(s)), Some(vec![ScreenId::LobbyDialogs]));
        let terms = LobbyState { iced_dialog: true, internet_dialog: true, ..Default::default() };
        assert_eq!(choose_stack(Some(terms)), Some(vec![ScreenId::LobbyInternet]));
        let covered = LobbyState { lan: true, ..s };
        assert_eq!(choose_stack(Some(covered)), Some(vec![ScreenId::LanLobby, ScreenId::LobbyDialogs]));
        let modifiers = Modifiers::empty();
        let key = KeyEvent { scan_code: 0x1c, virtual_key: 0x0d, modifiers, repeat: false };
        let click = MouseButtonEvent { x: 0, y: 0, button: MouseButton::Left, clicks: 1, modifiers };
        for input in [
            Event::MouseDown(click),
            Event::MouseUp(click),
            Event::MouseWheel { x: 0, y: 0, notches: 1.0, modifiers },
            Event::KeyDown(key),
            Event::KeyUp(key),
            Event::Text("a".into()),
            Event::TextEditing { text: "a".into(), selection: None },
        ] {
            assert!(dialog_input(&input), "{input:?}");
        }
        assert!(!dialog_input(&Event::FocusLost));
        assert!(!dialog_input(&Event::MouseMove { x: 0, y: 0, dx: 1, dy: 0, modifiers }));
    }

    #[test]
    fn each_lobby_state_has_its_screen() {
        let lan = LobbyState { lan: true, ..Default::default() };
        assert_eq!(choose_stack(Some(lan)), Some(vec![ScreenId::LanLobby]));
        let internet = LobbyState { internet: true, ..Default::default() };
        assert_eq!(choose_stack(Some(internet)), Some(vec![ScreenId::LobbyInternet]));
        let staging = LobbyState { lan: true, in_game: true, ..Default::default() };
        assert_eq!(choose_stack(Some(staging)), Some(vec![ScreenId::LobbyStaging]));
        assert_eq!(choose_stack(Some(LobbyState::default())), Some(Vec::new()));
    }

    #[test]
    fn the_lobby_screens_are_the_four_lobby_screens() {
        for screen in [ScreenId::LanLobby, ScreenId::LobbyDialogs, ScreenId::LobbyInternet, ScreenId::LobbyStaging] {
            assert!(is_lobby_screen(screen));
        }
        assert!(!is_lobby_screen(ScreenId::MainMenu));
        assert!(!is_lobby_screen(ScreenId::Hud));
    }

    #[test]
    fn open_create_account_and_tou_emit_live_actions_and_survive_refresh() {
        use super::super::lobby_internet;

        let snap = |sv| lobby_internet::LobbyInternetSnapshot {
            sub_view: sv,
            host_sub_view: Some(sv),
            ..lobby_internet::LobbyInternetSnapshot::default()
        };

        let mut screen = lobby_internet::LobbyRootScreen::new(
            lobby_internet::Assets::synthetic(),
            snap(lobby_internet::LobbySubView::Login),
        );

        assert_eq!(
            screen.update(lobby_internet::Message::OpenCreateAccount),
            vec![lobby_internet::Action::OpenCreateAccount]
        );
        screen.refresh_snapshot(snap(lobby_internet::LobbySubView::CreateAccount));
        assert_eq!(screen.snapshot().sub_view, lobby_internet::LobbySubView::CreateAccount);

        // AccountLogic opens the terms dialog after a valid form is submitted.
        screen.refresh_snapshot(snap(lobby_internet::LobbySubView::TermsOfUse));
        assert_eq!(screen.snapshot().sub_view, lobby_internet::LobbySubView::TermsOfUse);
    }
}
