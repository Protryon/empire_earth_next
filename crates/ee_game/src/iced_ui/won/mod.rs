//! The LAN and WON lobby screens' live hosts: what the iced screens (`lan_lobby`, `won_internet`, `won_dialogs`,
//! `won_staging`) read from the lobby (`ee_won_lobby`) and the actions they send back to it.

use super::{lan_lobby, won_dialogs, won_internet, won_staging};

struct LiveLanLobbyHost;

impl lan_lobby::LanLobbyHost for LiveLanLobbyHost {
    fn player_name(&mut self) -> String {
        ee_won_lobby::gameprv::lan_player_name()
    }

    fn games(&mut self) -> Vec<lan_lobby::LanGameRow> {
        Vec::new()
    }

    fn chat_log(&mut self) -> Vec<lan_lobby::ChatEntry> {
        Vec::new()
    }

    fn in_staging(&mut self) -> bool {
        ee_won_lobby::gameprv::ee_won_lobby_game_screen_type() != 0
    }

    fn is_host(&mut self) -> bool {
        ee_won_lobby::gameprv::lan_is_captain()
    }

    fn is_ready(&mut self) -> bool {
        ee_won_lobby::gameprv::lan_is_ready()
    }

    fn staging_players(&mut self) -> Vec<lan_lobby::StagingPlayer> {
        Vec::new()
    }

    fn game_settings(&mut self) -> lan_lobby::GameSettingsSummary {
        lan_lobby::GameSettingsSummary::default()
    }

    fn status_banner(&mut self) -> String {
        if ee_won_lobby::gameprv::lan_is_active() {
            String::from("LAN Discovery Active")
        } else {
            String::from("Disconnected")
        }
    }
}

pub(super) fn read_lan_lobby_snapshot() -> lan_lobby::Snapshot {
    lan_lobby::Snapshot::read(&mut LiveLanLobbyHost)
}

pub(super) fn dispatch_lan_lobby_action(action: lan_lobby::Action) {
    match action {
        lan_lobby::Action::SetPlayerName(name) => ee_won_lobby::gameprv::lan_set_player_name(&name),
        lan_lobby::Action::RefreshGames => ee_won_lobby::gameprv::lan_refresh_games(),
        lan_lobby::Action::HostGame { .. } => ee_won_lobby::gameprv::lan_host_game(),
        lan_lobby::Action::SetReady(_) | lan_lobby::Action::LaunchGame => {
            ee_won_lobby::gameprv::lan_toggle_ready_or_start()
        }
        lan_lobby::Action::LeaveGame => ee_won_lobby::gameprv::lan_leave_game(),
        lan_lobby::Action::ExitLobby => ee_won_lobby::gameprv::lan_exit_lobby(),
        lan_lobby::Action::JoinGame { .. }
        | lan_lobby::Action::SendChat(_)
        | lan_lobby::Action::KickPlayer(_)
        | lan_lobby::Action::SetPlayerTeam { .. }
        | lan_lobby::Action::SetPlayerCiv { .. }
        | lan_lobby::Action::SetPlayerColor { .. } => {}
    }
}

struct LiveWonInternetHost;

impl won_internet::WonInternetHost for LiveWonInternetHost {
    fn connection_status(&mut self) -> won_internet::ConnectionStatus {
        if ee_won_lobby::gameprv::ee_won_lobby_game_screen_type() == 2 {
            won_internet::ConnectionStatus::Authenticated
        } else if ee_won_lobby::gameprv::ee_won_lobby_on_login_screen() {
            won_internet::ConnectionStatus::Connected
        } else {
            won_internet::ConnectionStatus::Disconnected
        }
    }

    fn motd(&mut self) -> String {
        String::from("Welcome to Empire Earth Online (WON.net).")
    }

    fn server_news(&mut self) -> String {
        String::from("All regions online.")
    }

    fn username(&mut self) -> String {
        ee_won_lobby::gameprv::lan_player_name()
    }

    fn is_logged_in(&mut self) -> bool {
        ee_won_lobby::gameprv::ee_won_lobby_game_screen_type() == 2
    }

    fn is_moderator(&mut self) -> bool {
        false
    }

    fn tou_text(&mut self) -> String {
        won_internet::DEFAULT_TOU_TEXT.to_owned()
    }

    fn credits_text(&mut self) -> String {
        won_internet::DEFAULT_CREDITS_TEXT.to_owned()
    }

    fn rooms(&mut self) -> Vec<won_internet::WonRoomRow> {
        Vec::new()
    }

    fn games(&mut self) -> Vec<won_internet::WonGameRow> {
        Vec::new()
    }

    fn players(&mut self) -> Vec<won_internet::WonPlayerRow> {
        Vec::new()
    }

    fn bad_users(&mut self) -> Vec<won_internet::BadUserEntry> {
        Vec::new()
    }

    fn chat_log(&mut self) -> Vec<won_internet::WonChatEntry> {
        Vec::new()
    }
}

struct LiveWonDialogsHost;

impl won_dialogs::WonDialogsHost for LiveWonDialogsHost {
    fn active_dialog(&mut self) -> Option<won_dialogs::WonDialog> {
        None
    }
}

pub(super) fn read_won_internet_snapshot() -> won_internet::Snapshot {
    won_internet::Snapshot::read(&mut LiveWonInternetHost)
}

pub(super) fn dispatch_won_internet_action(action: won_internet::Action) {
    match action {
        won_internet::Action::BackToMainMenu => ee_won_lobby::gameprv::lan_exit_lobby(),
        won_internet::Action::RefreshGames => ee_won_lobby::gameprv::lan_refresh_games(),
        won_internet::Action::HostGame => ee_won_lobby::gameprv::lan_host_game(),
        won_internet::Action::SelectRootTab(_)
        | won_internet::Action::OpenOptions
        | won_internet::Action::Login { .. }
        | won_internet::Action::CreateAccount { .. }
        | won_internet::Action::AcceptTou
        | won_internet::Action::DeclineTou
        | won_internet::Action::JoinRoom { .. }
        | won_internet::Action::CreateRoom { .. }
        | won_internet::Action::JoinGame { .. }
        | won_internet::Action::SendRoomChat(_)
        | won_internet::Action::SendWhisper { .. }
        | won_internet::Action::AddFriend(_)
        | won_internet::Action::ToggleIgnore { .. }
        | won_internet::Action::AdminAction { .. }
        | won_internet::Action::RemoveBadUser(_)
        | won_internet::Action::Logout => {}
    }
}

pub(super) fn read_won_dialogs_snapshot() -> Option<won_dialogs::Snapshot> {
    won_dialogs::Snapshot::read(&mut LiveWonDialogsHost)
}

pub(super) fn dispatch_won_dialogs_action(action: won_dialogs::Action) {
    match action {
        won_dialogs::Action::SetLanName(name) => ee_won_lobby::gameprv::lan_set_player_name(&name),
        won_dialogs::Action::LeaveGame => ee_won_lobby::gameprv::lan_leave_game(),
        won_dialogs::Action::DirectConnect { .. }
        | won_dialogs::Action::DirectConnectSaveHistory(_)
        | won_dialogs::Action::SetLanPort(_)
        | won_dialogs::Action::SubmitPassword(_)
        | won_dialogs::Action::AddFriend(_)
        | won_dialogs::Action::SelectNetworkAdapter(_)
        | won_dialogs::Action::SaveLobbyOptions(_)
        | won_dialogs::Action::AbortLaunch
        | won_dialogs::Action::LoadSavedGame { .. }
        | won_dialogs::Action::DeleteSavedGame { .. }
        | won_dialogs::Action::CancelStatus
        | won_dialogs::Action::ConfirmAccepted
        | won_dialogs::Action::RetryLobby
        | won_dialogs::Action::DismissDialog => {}
    }
}

struct LiveWonStagingHost;

impl won_staging::WonStagingHost for LiveWonStagingHost {
    fn local_player_id(&mut self) -> u16 {
        1
    }

    fn local_player_name(&mut self) -> String {
        ee_won_lobby::gameprv::lan_player_name()
    }

    fn is_host(&mut self) -> bool {
        ee_won_lobby::gameprv::lan_is_captain()
    }

    fn slots(&mut self) -> Vec<won_staging::PlayerSlot> {
        let mut slots: Vec<won_staging::PlayerSlot> =
            (0..won_staging::MAX_PLAYER_SLOTS as u8).map(won_staging::PlayerSlot::open).collect();
        let is_host = ee_won_lobby::gameprv::lan_is_captain();
        let name = ee_won_lobby::gameprv::lan_player_name();
        slots[0].kind = won_staging::SlotKind::Human {
            player_id: 1,
            name: if name.is_empty() { String::from("Player") } else { name },
            ping_ms: 0,
            is_host,
            is_local: true,
        };
        slots[0].ready = is_host || ee_won_lobby::gameprv::lan_is_ready();
        slots
    }

    fn observers(&mut self) -> Vec<won_staging::ObserverSlot> {
        (0..won_staging::MAX_OBSERVER_SLOTS as u8).map(won_staging::ObserverSlot::open).collect()
    }

    fn settings(&mut self) -> won_staging::GameSettings {
        won_staging::GameSettings::default()
    }

    fn file_transfer(&mut self) -> Option<won_staging::FileTransferState> {
        None
    }

    fn chat_log(&mut self) -> Vec<won_staging::ChatEntry> {
        Vec::new()
    }

    fn status_banner(&mut self) -> String {
        if ee_won_lobby::gameprv::lan_is_captain() {
            String::from("Hosting Game")
        } else {
            String::from("In Staging Room")
        }
    }
}

pub(super) fn read_won_staging_snapshot() -> won_staging::Snapshot {
    won_staging::Snapshot::read(&mut LiveWonStagingHost)
}

pub(super) fn dispatch_won_staging_action(action: won_staging::Action) {
    match action {
        won_staging::Action::SetReady(_) | won_staging::Action::LaunchGame => {
            ee_won_lobby::gameprv::lan_toggle_ready_or_start()
        }
        won_staging::Action::LeaveGame => ee_won_lobby::gameprv::lan_leave_game(),
        won_staging::Action::SetSlotKind { .. }
        | won_staging::Action::SetSlotCiv { .. }
        | won_staging::Action::SetSlotTeam { .. }
        | won_staging::Action::SetSlotColor { .. }
        | won_staging::Action::KickPlayer { .. }
        | won_staging::Action::SetObserverKind { .. }
        | won_staging::Action::SetGameMode(_)
        | won_staging::Action::BrowseGameFile(_)
        | won_staging::Action::SetMapType(_)
        | won_staging::Action::SetMapSize(_)
        | won_staging::Action::SetEpochRange { .. }
        | won_staging::Action::SetResources(_)
        | won_staging::Action::SetPopLimit(_)
        | won_staging::Action::SetGameSpeed(_)
        | won_staging::Action::SetVictory(_)
        | won_staging::Action::SetDifficulty(_)
        | won_staging::Action::SetFlag { .. }
        | won_staging::Action::SendChat(_)
        | won_staging::Action::StartCountdown(_)
        | won_staging::Action::CancelCountdown => {}
    }
}
