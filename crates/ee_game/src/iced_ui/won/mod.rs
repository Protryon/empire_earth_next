//! The WON lobby's iced screens (`lan_lobby`, `won_internet`, `won_dialogs`, `won_staging`) in the game: which
//! one stands in for the lobby's windows, the lobby bridge (the lobby's message loops pump the screens), and the
//! live hosts over `ee_won_lobby` (`live.rs`).

use super::ScreenId;

#[cfg(not(test))]
mod lan;
#[cfg(not(test))]
mod live;
#[cfg(not(test))]
mod staging;
#[cfg(not(test))]
pub(super) use lan::{dispatch_lan_lobby_action, read_lan_lobby_snapshot};
#[cfg(not(test))]
pub use live::install_lobby_filter;
#[cfg(not(test))]
pub(super) use live::*;
#[cfg(not(test))]
pub(super) use staging::{dispatch_won_staging_action, read_won_staging_snapshot};

/// The iced screens that stand in for the lobby's windows (the dialogs and staging are no toolkit form).
pub(super) fn is_lobby_screen(screen: ScreenId) -> bool {
    matches!(screen, ScreenId::LanLobby | ScreenId::WonInternet | ScreenId::WonDialogs | ScreenId::WonStaging)
}

/// An iced screen covers the WON lobby (the top of the screen stack is one of its screens): the graphics thread
/// draws it in place of the lobby's frame (any thread).
pub fn lobby_covered() -> bool {
    super::mailbox(|m| m.stack.last().is_some_and(|&s| is_lobby_screen(s)))
}

/// What the lobby shows (read on the UI thread).
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub(super) struct LobbyState {
    /// a modal dialog of the lobby's own is up
    pub modal: bool,
    /// this player is in a game (hosting or joined): the staging room
    pub in_game: bool,
    /// the Internet screens (the login or the rooms)
    pub internet: bool,
    /// the LAN screen
    pub lan: bool,
}

/// The screen iced shows: `None` when the lobby is not shown (`state` None: the toolkit's forms are chosen as
/// usual); `Some(None)` when the lobby's own windows show (no iced screen is enabled for what it shows, or a modal
/// dialog of its own is up); else the screen.
pub(super) fn choose(state: Option<LobbyState>, enabled: impl Fn(ScreenId) -> bool) -> Option<Option<ScreenId>> {
    let state = state?;
    if state.modal {
        return Some(None);
    }
    let screen = if state.in_game && enabled(ScreenId::WonStaging) {
        Some(ScreenId::WonStaging)
    } else if state.internet {
        Some(ScreenId::WonInternet)
    } else if state.lan {
        Some(ScreenId::LanLobby)
    } else {
        None
    };
    Some(screen.filter(|&s| enabled(s)))
}

#[cfg(test)]
mod tests {
    use super::*;

    fn all(_: ScreenId) -> bool {
        true
    }

    fn only(on: ScreenId) -> impl Fn(ScreenId) -> bool {
        move |s| s == on
    }

    #[test]
    fn the_lobby_not_shown_leaves_the_choice_to_the_toolkit_forms() {
        assert_eq!(choose(None, all), None);
    }

    #[test]
    fn a_modal_dialog_of_the_lobby_uncovers_it() {
        let s = LobbyState { modal: true, lan: true, ..Default::default() };
        assert_eq!(choose(Some(s), all), Some(None));
    }

    #[test]
    fn each_lobby_state_has_its_screen() {
        let lan = LobbyState { lan: true, ..Default::default() };
        assert_eq!(choose(Some(lan), all), Some(Some(ScreenId::LanLobby)));
        let internet = LobbyState { internet: true, ..Default::default() };
        assert_eq!(choose(Some(internet), all), Some(Some(ScreenId::WonInternet)));
        let staging = LobbyState { lan: true, in_game: true, ..Default::default() };
        assert_eq!(choose(Some(staging), all), Some(Some(ScreenId::WonStaging)));
        assert_eq!(choose(Some(LobbyState::default()), all), Some(None));
    }

    #[test]
    fn a_disabled_screen_leaves_the_lobby_its_windows() {
        let lan = LobbyState { lan: true, ..Default::default() };
        assert_eq!(choose(Some(lan), only(ScreenId::WonStaging)), Some(None));
        // in a game without the staging screen: the LAN screen keeps its own staging view
        let staging = LobbyState { lan: true, in_game: true, ..Default::default() };
        assert_eq!(choose(Some(staging), only(ScreenId::LanLobby)), Some(Some(ScreenId::LanLobby)));
        assert_eq!(choose(Some(staging), only(ScreenId::WonInternet)), Some(None));
    }

    #[test]
    fn the_lobby_screens_are_the_four_won_screens() {
        for screen in [ScreenId::LanLobby, ScreenId::WonDialogs, ScreenId::WonInternet, ScreenId::WonStaging] {
            assert!(is_lobby_screen(screen));
        }
        assert!(!is_lobby_screen(ScreenId::MainMenu));
        assert!(!is_lobby_screen(ScreenId::Hud));
    }
}
