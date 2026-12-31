//! What a message does to the open dialog, and the actions it asks for.

use super::*;

impl LobbyDialogsScreen {
    /// Processes a widget [`Message`], mutating dialog state and returning any [`Action`]s.
    pub fn update(&mut self, msg: Message) -> Vec<Action> {
        if !matches!(msg, Message::ToggleGameSkills) {
            self.skills_open = false;
        }
        match (&mut self.dialog, msg) {
            (LobbyDialog::CreateGame { form, .. }, Message::GameNameChanged(text)) => {
                form.name = text.chars().take(CreateGame::NAME_LIMIT).collect();
                Vec::new()
            }
            (LobbyDialog::CreateGame { form, .. }, Message::GamePasswordChanged(text)) => {
                if form.access == GameAccess::Password {
                    form.password = text.chars().take(CreateGame::PASSWORD_LIMIT).collect();
                }
                Vec::new()
            }
            (LobbyDialog::CreateGame { internet, form }, Message::GameAccessChanged(mode)) => {
                if form.access != mode && (*internet || matches!(mode, GameAccess::Public | GameAccess::Password)) {
                    form.access = mode;
                    form.password.clear();
                }
                Vec::new()
            }
            (LobbyDialog::CreateGame { form, internet: true }, Message::ToggleCrossplay) => {
                if let Some(enabled) = &mut form.crossplay {
                    *enabled = !*enabled;
                }
                Vec::new()
            }
            (LobbyDialog::CreateGame { form, .. }, Message::SetCapacity(capacity)) => {
                if form.capacity.is_some() && form.crossplay != Some(true) {
                    form.capacity = Some(capacity);
                }
                Vec::new()
            }
            (LobbyDialog::CreateGame { .. }, Message::ToggleGameSkills) => {
                self.skills_open = !self.skills_open;
                Vec::new()
            }
            (LobbyDialog::CreateGame { form, .. }, Message::SelectGameSkill(skill)) if skill < 5 => {
                form.skill = skill;
                Vec::new()
            }
            (LobbyDialog::CreateGame { form, internet }, Message::ConfirmGame) if form.valid(*internet) => {
                vec![Action::CreateGame(form.clone())]
            }
            (LobbyDialog::CreateGame { .. }, Message::CancelGame) => vec![Action::DismissDialog],
            // ---- Direct Connect
            (LobbyDialog::DirectConnect(d), Message::DirectConnectNameChanged(v)) => {
                d.name_input = v.chars().take(DC_NAME_MAX_CHARS).collect();
                Vec::new()
            }
            (LobbyDialog::DirectConnect(d), Message::DirectConnectAddressChanged(v)) => {
                d.address_input = v.chars().take(DC_ADDRESS_MAX_CHARS).collect();
                Vec::new()
            }
            (LobbyDialog::DirectConnect(d), Message::DirectConnectAdd) => {
                vec![Action::DirectConnect { name: d.name_input.clone(), address: d.address_input.clone() }]
            }
            (LobbyDialog::DirectConnect(_), Message::DirectConnectCancel) => vec![Action::DismissDialog],

            // ---- LAN Name
            (LobbyDialog::LanName(d), Message::LanNameChanged(v)) => {
                d.name_input = v.chars().take(24).collect();
                Vec::new()
            }
            (LobbyDialog::LanName(d), Message::LanNameOk) => {
                let trimmed = d.name_input.trim();
                if trimmed.is_empty() {
                    return Vec::new();
                }
                vec![Action::SetLanName(trimmed.to_owned())]
            }
            (LobbyDialog::LanName(_), Message::LanNameCancel) => vec![Action::DismissDialog],

            // ---- LAN Port
            (LobbyDialog::LanPort(d), Message::LanPortChanged(v)) => {
                d.port_input = v.chars().take(8).collect();
                Vec::new()
            }
            (LobbyDialog::LanPort(d), Message::LanPortOk) => match d.validate() {
                Ok(port) => vec![Action::SetLanPort(port)],
                Err(_) => Vec::new(),
            },
            (LobbyDialog::LanPort(_), Message::LanPortCancel) => vec![Action::DismissDialog],

            // ---- Password
            (LobbyDialog::Password(d), Message::PasswordChanged(v)) => {
                d.password_input = v.chars().take(32).collect();
                Vec::new()
            }
            (LobbyDialog::Password(d), Message::PasswordOk) => {
                if !d.is_valid() {
                    return Vec::new();
                }
                vec![Action::SubmitPassword(d.password_input.clone())]
            }
            (LobbyDialog::Password(_), Message::PasswordCancel) => vec![Action::DismissDialog],

            // ---- Add Friend
            (LobbyDialog::AddFriend(d), Message::AddFriendChanged(v)) => {
                d.username_input = v.chars().take(32).collect();
                Vec::new()
            }
            (LobbyDialog::AddFriend(d), Message::AddFriendOk) => {
                let trimmed = d.username_input.trim();
                if trimmed.is_empty() {
                    return Vec::new();
                }
                vec![Action::AddFriend(trimmed.to_owned())]
            }
            (LobbyDialog::AddFriend(_), Message::AddFriendCancel) => vec![Action::DismissDialog],

            // ---- Connect Wait
            (LobbyDialog::ConnectWait(d), Message::ConnectAbortLaunch) => {
                if d.is_host {
                    vec![Action::AbortLaunch]
                } else {
                    Vec::new()
                }
            }
            (LobbyDialog::ConnectWait(d), Message::ConnectLeaveGame) => {
                if d.is_host {
                    Vec::new()
                } else {
                    vec![Action::AbortLaunch]
                }
            }

            // ---- Lobby File
            (LobbyDialog::LobbyFile(d), Message::FileSelect(idx)) => {
                if idx < d.files.len() {
                    d.selected = Some(idx);
                }
                Vec::new()
            }
            // the lobby's Load and Delete are never disabled: they act on the selection, if any
            (LobbyDialog::LobbyFile(d), Message::FileLoad) => {
                vec![Action::LoadSavedGame { index: d.selected.filter(|&i| i < d.files.len()) }]
            }
            (LobbyDialog::LobbyFile(d), Message::FileRequestDelete) => {
                vec![Action::DeleteSavedGame { index: d.selected.filter(|&i| i < d.files.len()) }]
            }
            (LobbyDialog::LobbyFile(_), Message::FileCancel) => vec![Action::DismissDialog],

            // ---- Status / Confirm / Error
            (LobbyDialog::Status(d), Message::StatusCancel) => {
                if d.cancellable {
                    vec![Action::CancelStatus]
                } else {
                    Vec::new()
                }
            }
            (LobbyDialog::Confirm(_), Message::ConfirmAccept) => vec![Action::ConfirmAccepted],
            (LobbyDialog::Confirm(_), Message::ConfirmCancel) => vec![Action::DismissDialog],
            (LobbyDialog::Error(d), Message::ErrorRetry) => {
                if d.can_retry {
                    vec![Action::RetryLobby]
                } else {
                    Vec::new()
                }
            }
            (LobbyDialog::Error(_) | LobbyDialog::StartupError(_), Message::ErrorBack) => vec![Action::DismissDialog],

            _ => Vec::new(),
        }
    }
}
