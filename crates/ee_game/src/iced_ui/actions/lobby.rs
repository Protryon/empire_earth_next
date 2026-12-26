//! The Internet / LAN lobby's actions (lane P3-6), run outside the UI's lock by `lobby_screens::dispatch_*` (they may enter the
//! lobby's modal loops: a confirmation, the join's wait).

use super::ScreenAction;
use crate::iced_ui::{lan_lobby, lobby_dialogs, lobby_internet, lobby_staging};

/// A lobby screen's action.
#[derive(Debug, PartialEq)]
pub(crate) enum LobbyAction {
    LanLobby(lan_lobby::Action),
    LobbyInternet(lobby_internet::Action),
    LobbyDialogs(lobby_dialogs::Action),
    LobbyStaging(lobby_staging::Action),
}

impl LobbyAction {
    pub(super) fn plays_click_sound(&self) -> bool {
        matches!(
            self,
            LobbyAction::LobbyInternet(
                lobby_internet::Action::SelectRootTab(_)
                    | lobby_internet::Action::OpenOptions
                    | lobby_internet::Action::BackToMainMenu
                    | lobby_internet::Action::Login { .. }
                    | lobby_internet::Action::Guest { .. }
                    | lobby_internet::Action::CreateAccount { .. }
                    | lobby_internet::Action::AcceptTou
                    | lobby_internet::Action::DeclineTou
                    | lobby_internet::Action::CreateRoom { .. }
                    | lobby_internet::Action::JoinGame { .. }
                    | lobby_internet::Action::HostGame
                    | lobby_internet::Action::RefreshGames
                    | lobby_internet::Action::Logout
            ) | LobbyAction::LobbyDialogs(
                lobby_dialogs::Action::CreateGame(_)
                    | lobby_dialogs::Action::DirectConnect { .. }
                    | lobby_dialogs::Action::SetLanName(_)
                    | lobby_dialogs::Action::SetLanPort(_)
                    | lobby_dialogs::Action::SubmitPassword(_)
                    | lobby_dialogs::Action::AddFriend(_)
                    | lobby_dialogs::Action::AbortLaunch
                    | lobby_dialogs::Action::LeaveGame
                    | lobby_dialogs::Action::LoadSavedGame { .. }
                    | lobby_dialogs::Action::DeleteSavedGame { .. }
                    | lobby_dialogs::Action::CancelStatus
                    | lobby_dialogs::Action::ConfirmAccepted
                    | lobby_dialogs::Action::RetryLobby
                    | lobby_dialogs::Action::DismissDialog
            ) | LobbyAction::LobbyStaging(
                lobby_staging::Action::LaunchGame
                    | lobby_staging::Action::LeaveGame
                    | lobby_staging::Action::Logout
                    | lobby_staging::Action::SetReady(_)
                    | lobby_staging::Action::KickPlayer { .. }
            )
        )
    }
}

pub(crate) fn lan_lobby(screen: &mut lan_lobby::LanLobbyScreen, message: lan_lobby::Message) -> Vec<ScreenAction> {
    super::sent(screen.update(message).into_iter().map(LobbyAction::LanLobby))
}

pub(crate) fn lobby_internet(
    screen: &mut lobby_internet::LobbyRootScreen,
    message: lobby_internet::Message,
) -> Vec<ScreenAction> {
    super::sent(screen.update(message).into_iter().map(LobbyAction::LobbyInternet))
}

pub(crate) fn lobby_dialogs(
    screen: &mut lobby_dialogs::LobbyDialogsScreen,
    message: lobby_dialogs::Message,
) -> Vec<ScreenAction> {
    super::sent(screen.update(message).into_iter().map(LobbyAction::LobbyDialogs))
}

pub(crate) fn lobby_staging(
    screen: &mut lobby_staging::LobbyStagingScreen,
    message: lobby_staging::Message,
) -> Vec<ScreenAction> {
    super::sent(screen.update(message).into_iter().map(LobbyAction::LobbyStaging))
}
