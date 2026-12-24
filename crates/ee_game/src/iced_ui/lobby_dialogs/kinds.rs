//! The dialogs: what each asks for or shows, and what it accepts.

use super::*;
use iced_widget::column;

/// `NameInput`'s and `AddressInput`'s `MaxChars` (DirectConnectDialog.cfg).
pub const DC_NAME_MAX_CHARS: usize = 80;

pub const DC_ADDRESS_MAX_CHARS: usize = 256;

/// The lobby's `DirectConnectDialog` (Direct Connect -> Add): a name for the game and its address (a host name or
/// address, with `:port` or without). Its Reset empties both; Add is always enabled (the dialog checks nothing: an
/// address the lobby cannot resolve is refused by the lobby).
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct DirectConnectDialog {
    pub name_input: String,
    pub address_input: String,
}

impl DirectConnectDialog {
    /// The dialog as its Reset leaves it: both inputs empty.
    pub fn new() -> Self {
        Self::default()
    }
}

// =====================================================================================================================
// 2. LAN Name & LAN Port Dialogs
// =====================================================================================================================

/// Player LAN name entry modal (`LanNameDialog`).
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct LanNameDialog {
    pub name_input: String,
}

impl LanNameDialog {
    pub fn new(initial_name: impl Into<String>) -> Self {
        LanNameDialog { name_input: initial_name.into() }
    }

    pub fn is_valid(&self) -> bool {
        !self.name_input.trim().is_empty()
    }
}

/// Validation result for [`LanPortDialog`].
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum LanPortError {
    Empty,
    NotANumber,
    OutOfRange,
    ClashesWithGamePort(u16),
}

/// The LAN broadcast port must be in `5000..=65535` and must not clash with `game_port`.
pub fn validate_lan_port(port_input: &str, game_port: u16) -> Result<u16, LanPortError> {
    let trimmed = port_input.trim();
    if trimmed.is_empty() {
        return Err(LanPortError::Empty);
    }
    let parsed: i32 = trimmed.parse().map_err(|_| LanPortError::NotANumber)?;
    if !(i32::from(MIN_LAN_PORT)..=i32::from(MAX_LAN_PORT)).contains(&parsed) {
        return Err(LanPortError::OutOfRange);
    }
    if parsed == i32::from(game_port) {
        return Err(LanPortError::ClashesWithGamePort(game_port));
    }
    Ok(parsed as u16)
}

/// LAN broadcast port entry modal (`LanPortDialog`).
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct LanPortDialog {
    pub port_input: String,
    pub game_port: u16,
}

impl Default for LanPortDialog {
    fn default() -> Self {
        Self::new(DEFAULT_LAN_PORT, DEFAULT_GAME_PORT)
    }
}

impl LanPortDialog {
    pub fn new(lan_port: u16, game_port: u16) -> Self {
        LanPortDialog { port_input: lan_port.to_string(), game_port }
    }

    pub fn validate(&self) -> Result<u16, LanPortError> {
        validate_lan_port(&self.port_input, self.game_port)
    }

    pub fn is_valid(&self) -> bool {
        self.validate().is_ok()
    }
}

// =====================================================================================================================
// 3. Password & Add Friend Dialogs
// =====================================================================================================================

/// Masked password entry modal (`PasswordDialog`).
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct PasswordDialog {
    pub prompt: String,
    pub password_input: String,
}

impl PasswordDialog {
    pub fn new(prompt: impl Into<String>) -> Self {
        PasswordDialog { prompt: prompt.into(), password_input: String::new() }
    }

    /// `PasswordDialog::CheckInput`: OK disabled when empty.
    pub fn is_valid(&self) -> bool {
        !self.password_input.is_empty()
    }
}

/// Add Friend username prompt modal (`AddFriendDialog`).
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct AddFriendDialog {
    pub username_input: String,
}

impl AddFriendDialog {
    pub fn new() -> Self {
        AddFriendDialog { username_input: String::new() }
    }

    /// `AddFriendDialog::CheckInput`: username must be non-empty.
    pub fn is_valid(&self) -> bool {
        !self.username_input.trim().is_empty()
    }
}

// =====================================================================================================================
// 4. Launch / Connection Wait Dialog (EELobbyConnectDialog)
// =====================================================================================================================

/// Per-player peer connection state during game launch.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum ConnectPlayerState {
    #[default]
    Connecting,
    Connected,
    TimedOut,
    Failed,
}

impl ConnectPlayerState {
    /// The state in the lobby's words.
    pub fn label(self, t: &Texts) -> &str {
        match self {
            ConnectPlayerState::Connecting => &t.state_connecting,
            ConnectPlayerState::Connected => &t.state_connected,
            ConnectPlayerState::TimedOut => &t.state_timed_out,
            ConnectPlayerState::Failed => &t.state_failed,
        }
    }

    pub const fn color(self) -> Color {
        match self {
            ConnectPlayerState::Connecting => STATUS_CONNECTING_COLOR,
            ConnectPlayerState::Connected => STATUS_CONNECTED_COLOR,
            ConnectPlayerState::TimedOut => STATUS_TIMEOUT_COLOR,
            ConnectPlayerState::Failed => STATUS_FAILED_COLOR,
        }
    }
}

/// One player row in [`ConnectWaitDialog`].
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct ConnectPlayerRow {
    pub slot: u8,
    pub name: String,
    pub ping_ms: Option<u16>,
    pub state: ConnectPlayerState,
}

/// Launch / Connection Wait modal (`EELobbyConnectDialog`).
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct ConnectWaitDialog {
    pub game_name: String,
    pub is_host: bool,
    pub players: Vec<ConnectPlayerRow>,
    pub status_text: String,
}

impl ConnectWaitDialog {
    pub fn new(game_name: impl Into<String>, is_host: bool, players: Vec<ConnectPlayerRow>) -> Self {
        ConnectWaitDialog { game_name: game_name.into(), is_host, players, status_text: String::new() }
    }

    /// Updates a player's connection state and optional ping by slot.
    pub fn set_player_state(&mut self, slot: u8, state: ConnectPlayerState, ping_ms: Option<u16>) -> bool {
        if let Some(p) = self.players.iter_mut().find(|p| p.slot == slot) {
            p.state = state;
            if ping_ms.is_some() {
                p.ping_ms = ping_ms;
            }
            true
        } else {
            false
        }
    }

    pub fn connected_counts(&self) -> (usize, usize) {
        let connected = self.players.iter().filter(|p| p.state == ConnectPlayerState::Connected).count();
        (connected, self.players.len())
    }

    pub fn all_connected(&self) -> bool {
        !self.players.is_empty() && self.players.iter().all(|p| p.state == ConnectPlayerState::Connected)
    }

    pub fn has_failure(&self) -> bool {
        self.players.iter().any(|p| matches!(p.state, ConnectPlayerState::TimedOut | ConnectPlayerState::Failed))
    }

    pub fn progress_fraction(&self) -> f32 {
        let (done, total) = self.connected_counts();
        if total == 0 {
            0.0
        } else {
            (done as f32 / total as f32).clamp(0.0, 1.0)
        }
    }
}

// =====================================================================================================================
// 5. Lobby Saved-Game File Dialog (EELobbyFileDialog)
// =====================================================================================================================

/// Lobby Saved-Game File modal (`EELobbyFileDialog`): the saved games' names (the lobby lists each `.ees` file of
/// its directory without the extension), Delete (the lobby asks first), Load and Cancel.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct LobbyFileDialog {
    pub files: Vec<String>,
    pub selected: Option<usize>,
}

impl LobbyFileDialog {
    pub fn new(files: Vec<String>) -> Self {
        LobbyFileDialog { files, selected: None }
    }

    /// The lobby's dialog as it lists its entries.
    pub fn from_lobby(files: Vec<String>, selected: Option<usize>) -> Self {
        let selected = selected.filter(|&i| i < files.len());
        LobbyFileDialog { files, selected }
    }

    pub fn selected_file(&self) -> Option<&str> {
        self.selected.and_then(|i| self.files.get(i)).map(String::as_str)
    }
}

// =====================================================================================================================
// 6. Status, OK/Cancel, Yes/No & Error Modals
// =====================================================================================================================

/// Blocking status modal (`StatusDialog`), optionally cancellable.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct StatusDialog {
    pub title: String,
    pub message: String,
    pub cancellable: bool,
}

impl StatusDialog {
    pub fn new(title: impl Into<String>, message: impl Into<String>, cancellable: bool) -> Self {
        StatusDialog { title: title.into(), message: message.into(), cancellable }
    }
}

/// Button style for [`ConfirmDialog`].
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum ConfirmStyle {
    #[default]
    OkCancel,
    YesNo,
}

impl ConfirmStyle {
    pub fn confirm_label(self, t: &Texts) -> &str {
        match self {
            ConfirmStyle::OkCancel => &t.ok,
            ConfirmStyle::YesNo => &t.yes,
        }
    }

    pub fn cancel_label(self, t: &Texts) -> &str {
        match self {
            ConfirmStyle::OkCancel => &t.cancel,
            ConfirmStyle::YesNo => &t.no,
        }
    }
}

/// Reusable OK/Cancel or Yes/No confirmation modal (`OkCancelDialog`).
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct ConfirmDialog {
    pub title: String,
    pub body: String,
    pub style: ConfirmStyle,
}

impl ConfirmDialog {
    pub fn ok_cancel(title: impl Into<String>, body: impl Into<String>) -> Self {
        ConfirmDialog { title: title.into(), body: body.into(), style: ConfirmStyle::OkCancel }
    }

    pub fn yes_no(title: impl Into<String>, body: impl Into<String>) -> Self {
        ConfirmDialog { title: title.into(), body: body.into(), style: ConfirmStyle::YesNo }
    }
}

/// Lobby error screen (`errscreen.rs`) with error title, details, Retry & Back; without a title or details of
/// its own, the lobby's init failure (`InitFailedCtrl.Title`, `LobbyContainer.InitFailed`).
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct ErrorScreen {
    pub title: String,
    pub details: String,
    pub can_retry: bool,
}

impl Default for ErrorScreen {
    fn default() -> Self {
        Self::new(String::new(), String::new(), true)
    }
}

impl ErrorScreen {
    pub fn new(title: impl Into<String>, details: impl Into<String>, can_retry: bool) -> Self {
        ErrorScreen { title: title.into(), details: details.into(), can_retry }
    }
}

// =====================================================================================================================
// Unified LobbyDialog, Snapshot, Host Trait, Messages & Actions
// =====================================================================================================================

/// A failed resource load can leave the lobby without any artwork or font resources.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct StartupError {
    pub title: String,
    pub details: String,
    pub ok: String,
}

impl StartupError {
    pub(in crate::iced_ui) fn view<R: UiRenderer + 'static>(&self, size: Size) -> Element<'_, Message, R> {
        let ok = ProbeWrap::new(
            "lobby_error_back",
            self.ok.clone(),
            button(text(&self.ok).center().width(Length::Fill)).width(112).on_press(Message::ErrorBack),
        );
        let body = column![
            text(&self.title).size(24),
            iced_widget::scrollable(text(&self.details).width(Length::Fill).center()).height(Length::Fill),
            ok,
        ]
        .align_x(alignment::Horizontal::Center)
        .spacing(16)
        .padding(24)
        .width((size.width * 0.8).min(540.0))
        .height((size.height * 0.7).min(280.0));
        container(container(body).style(container::rounded_box))
            .center(Length::Fill)
            .style(|_| container::Style { background: Some(Color::BLACK.into()), ..Default::default() })
            .into()
    }
}

/// Every multiplayer lobby dialog/modal variant.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum LobbyDialog {
    CreateGame { internet: bool, form: CreateGame },
    DirectConnect(DirectConnectDialog),
    LanName(LanNameDialog),
    LanPort(LanPortDialog),
    Password(PasswordDialog),
    AddFriend(AddFriendDialog),
    ConnectWait(ConnectWaitDialog),
    LobbyFile(LobbyFileDialog),
    Status(StatusDialog),
    Confirm(ConfirmDialog),
    Error(ErrorScreen),
    StartupError(StartupError),
}

impl Default for LobbyDialog {
    fn default() -> Self {
        LobbyDialog::Status(StatusDialog::default())
    }
}
