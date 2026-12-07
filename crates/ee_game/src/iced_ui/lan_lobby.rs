//! The LAN lobby in iced (phase 2 item 4, `docs/progress/iced-migration-plan.md`), on the lobby's own LAN logic
//! (`ee_won_lobby::lanview`, read and driven by `won/live.rs`):
//! - **the browser**: this player's LAN name, the games LAN discovery found (name, players, password, status),
//!   Refresh / Join Game / Host Game / Back;
//! - **the host form**: the game's name and an optional password (the create-game dialog's fields on the LAN);
//! - **the password prompt**: a game with a password asks for it before the join;
//! - **the game room** (when the staging screen `ui_iced.won_staging` is off): the players (team, colour, ready,
//!   kick for the host), the game's options, the room's chat, Ready / Start Game, Leave / Dissolve Game.
//!
//! Every text comes from the lobby's resource files ([`Texts`], by the old GUI's ids). The screen changes nothing
//! itself: its [`Action`]s are the lobby's actions, and the next snapshot shows their outcome. Behind
//! `config.yaml` `ui_iced.lan_lobby` (default off).

use ee_iced::{
    ButtonSkin, Element, FlatButton, PanelSkin, ProbeWrap, SkinnedButton, SkinnedPanel, SkinnedToggle, UiRenderer,
};
use ee_won_lobby::lanview::{ClientId, GameKey};
use iced_core::{alignment, Border, Color, Font, Length, Size};
use iced_widget::{button, column, container, image, row, scrollable, text, text_input, Space, Stack};

use super::theme::{self, ControlSkins, DESIGN};

/// The form id iced claims for the LAN lobby.
pub const FORM_LAN_LOBBY: u32 = 30;

/// Game rows with a probe key.
pub const MAX_PROBED_GAMES: usize = 16;
/// The game's player slots.
pub const MAX_STAGING_SLOTS: usize = 8;
/// The longest LAN name (the lobby's name dialog's).
pub const MAX_NAME: usize = 24;
/// The longest game name and password the create form takes.
pub const MAX_GAME_NAME: usize = 32;
pub const MAX_PASSWORD: usize = 24;

const GAME_ROW_KEYS: [&str; MAX_PROBED_GAMES] = [
    "lan_game_row_0",
    "lan_game_row_1",
    "lan_game_row_2",
    "lan_game_row_3",
    "lan_game_row_4",
    "lan_game_row_5",
    "lan_game_row_6",
    "lan_game_row_7",
    "lan_game_row_8",
    "lan_game_row_9",
    "lan_game_row_10",
    "lan_game_row_11",
    "lan_game_row_12",
    "lan_game_row_13",
    "lan_game_row_14",
    "lan_game_row_15",
];
const SLOT_TEAM_KEYS: [&str; MAX_STAGING_SLOTS] = [
    "lan_slot_team_0",
    "lan_slot_team_1",
    "lan_slot_team_2",
    "lan_slot_team_3",
    "lan_slot_team_4",
    "lan_slot_team_5",
    "lan_slot_team_6",
    "lan_slot_team_7",
];
const SLOT_COLOR_KEYS: [&str; MAX_STAGING_SLOTS] = [
    "lan_slot_color_0",
    "lan_slot_color_1",
    "lan_slot_color_2",
    "lan_slot_color_3",
    "lan_slot_color_4",
    "lan_slot_color_5",
    "lan_slot_color_6",
    "lan_slot_color_7",
];
const SLOT_READY_KEYS: [&str; MAX_STAGING_SLOTS] = [
    "lan_slot_ready_0",
    "lan_slot_ready_1",
    "lan_slot_ready_2",
    "lan_slot_ready_3",
    "lan_slot_ready_4",
    "lan_slot_ready_5",
    "lan_slot_ready_6",
    "lan_slot_ready_7",
];
const SLOT_KICK_KEYS: [&str; MAX_STAGING_SLOTS] = [
    "lan_slot_kick_0",
    "lan_slot_kick_1",
    "lan_slot_kick_2",
    "lan_slot_kick_3",
    "lan_slot_kick_4",
    "lan_slot_kick_5",
    "lan_slot_kick_6",
    "lan_slot_kick_7",
];

const TITLE_GOLD: Color = Color::from_rgb8(236, 201, 8);
const SUBHEADER_COLOR: Color = Color::from_rgb8(218, 202, 160);
const MUTED_TEXT: Color = Color::from_rgb8(170, 175, 182);
const TEAM_CHAT_COLOR: Color = Color::from_rgb8(120, 200, 240);
const WHISPER_COLOR: Color = Color::from_rgb8(220, 150, 230);
const STATUS_OPEN_COLOR: Color = Color::from_rgb8(110, 225, 130);
const STATUS_PROGRESS_COLOR: Color = Color::from_rgb8(235, 175, 70);
const STATUS_FULL_COLOR: Color = Color::from_rgb8(220, 95, 95);
const ROW_SELECTED_BG: Color = Color::from_rgba(0.14, 0.30, 0.56, 0.85);
const ROW_HOVER_BG: Color = Color::from_rgba(0.18, 0.24, 0.36, 0.65);
const ROW_ALT_BG: Color = Color::from_rgba(0.05, 0.07, 0.10, 0.55);
const HEADER_BG: Color = Color::from_rgba(0.08, 0.10, 0.14, 0.85);
const INPUT_BG: Color = Color::from_rgba(0.04, 0.05, 0.08, 0.88);
const MODAL_BACKDROP: Color = Color::from_rgba(0.0, 0.0, 0.0, 0.68);

/// Design rectangles at 1024 x 768.
const RECT_HEADER: [f32; 4] = [24.0, 16.0, 1000.0, 72.0];
const RECT_PLAYER_BAR: [f32; 4] = [24.0, 82.0, 1000.0, 128.0];
const RECT_GAMES_PANEL: [f32; 4] = [24.0, 138.0, 1000.0, 686.0];
const RECT_BOTTOM_BAR: [f32; 4] = [24.0, 698.0, 1000.0, 752.0];
const RECT_MODAL: [f32; 4] = [252.0, 214.0, 772.0, 526.0];
const RECT_STAGING_ROSTER: [f32; 4] = [24.0, 82.0, 700.0, 460.0];
const RECT_STAGING_SETTINGS: [f32; 4] = [712.0, 82.0, 1000.0, 460.0];
const RECT_STAGING_CHAT: [f32; 4] = [24.0, 470.0, 1000.0, 686.0];

/// The lobby's texts the screen shows, from its resource files (`ee_won_lobby::lobbystrings`, the old GUI's ids:
/// `resource.name`).
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Texts {
    /// `LobbyGlobal.Lan`
    pub title: String,
    /// `LobbyGlobal.Name`
    pub name: String,
    /// `ServerListCtrl.ListSummary` ("Games: <s1> (<s2>)")
    pub list_summary: String,
    /// `ServerListCtrl.GameName`, `.Players`
    pub game_name: String,
    pub players: String,
    /// `GameBrowserCtrl.StatusTitle`
    pub status: String,
    /// `CreateGameDialog.Open`, `LobbyGameStatus.GameFull`, `.GameInProgress`
    pub status_open: String,
    pub status_full: String,
    pub status_in_progress: String,
    /// `LobbyGlobal.PasswordProtect`
    pub password_protect: String,
    /// `LobbyGlobal.Refresh`, `ServerListCtrl.JoinGame`, `.HostGame`, `LobbyGlobal.Back`
    pub refresh: String,
    pub join_game: String,
    pub host_game: String,
    pub back: String,
    /// `CreateGameDialog.Title`, `.GameName`, `.CreateGame`
    pub create_title: String,
    pub create_game_name: String,
    pub create_game: String,
    /// `LobbyGlobal.Password`, `.OK`, `.Cancel`
    pub password: String,
    pub ok: String,
    pub cancel: String,
    /// `PasswordDialog.Title`
    pub password_title: String,
    /// `GameStagingCtrl.PlayerOptions`, `.GameOptions`, `.LobbyChat`, `.TeamChat`
    pub player_options: String,
    pub game_options: String,
    pub lobby_chat: String,
    pub team_chat: String,
    /// `PlayerOptionsCtrl.PlayersHeading`, `.TeamHeading`
    pub players_heading: String,
    pub team_heading: String,
    /// `PlayerOptionsCtrl.TeamCombo1..`: the teams' names (the first is "no team")
    pub teams: Vec<String>,
    /// `GameStagingCtrl.Ready`, `.NotReady`, `.StartGame`, `.LeaveGame`, `.DissolveGame`
    pub ready: String,
    pub not_ready: String,
    pub start_game: String,
    pub leave_game: String,
    pub dissolve_game: String,
    /// `GameUserListCtrl.Kick`
    pub kick: String,
    /// `ChatCtrl.Send`
    pub send: String,
}

impl Texts {
    /// The texts from a lookup by resource and name (`None`: no such text; it shows its id).
    pub fn read(lookup: impl Fn(&str, &str) -> Option<String>) -> Texts {
        let get = |r: &str, n: &str| lookup(r, n).unwrap_or_else(|| format!("{r}.{n}"));
        let teams = (1..=8).map_while(|n| lookup("PlayerOptionsCtrl", &format!("TeamCombo{n}"))).collect();
        Texts {
            title: get("LobbyGlobal", "Lan"),
            name: get("LobbyGlobal", "Name"),
            list_summary: get("ServerListCtrl", "ListSummary"),
            game_name: get("ServerListCtrl", "GameName"),
            players: get("ServerListCtrl", "Players"),
            status: get("GameBrowserCtrl", "StatusTitle"),
            status_open: get("CreateGameDialog", "Open"),
            status_full: get("LobbyGameStatus", "GameFull"),
            status_in_progress: get("LobbyGameStatus", "GameInProgress"),
            password_protect: get("LobbyGlobal", "PasswordProtect"),
            refresh: get("LobbyGlobal", "Refresh"),
            join_game: get("ServerListCtrl", "JoinGame"),
            host_game: get("ServerListCtrl", "HostGame"),
            back: get("LobbyGlobal", "Back"),
            create_title: get("CreateGameDialog", "Title"),
            create_game_name: get("CreateGameDialog", "GameName"),
            create_game: get("CreateGameDialog", "CreateGame"),
            password: get("LobbyGlobal", "Password"),
            ok: get("LobbyGlobal", "OK"),
            cancel: get("LobbyGlobal", "Cancel"),
            password_title: get("PasswordDialog", "Title"),
            player_options: get("GameStagingCtrl", "PlayerOptions"),
            game_options: get("GameStagingCtrl", "GameOptions"),
            lobby_chat: get("GameStagingCtrl", "LobbyChat"),
            team_chat: get("GameStagingCtrl", "TeamChat"),
            players_heading: get("PlayerOptionsCtrl", "PlayersHeading"),
            team_heading: get("PlayerOptionsCtrl", "TeamHeading"),
            teams,
            ready: get("GameStagingCtrl", "Ready"),
            not_ready: get("GameStagingCtrl", "NotReady"),
            start_game: get("GameStagingCtrl", "StartGame"),
            leave_game: get("GameStagingCtrl", "LeaveGame"),
            dissolve_game: get("GameStagingCtrl", "DissolveGame"),
            kick: get("GameUserListCtrl", "Kick"),
            send: get("ChatCtrl", "Send"),
        }
    }

    /// Team `team`'s name (its number when the texts have none).
    pub fn team(&self, team: u8) -> String {
        self.teams.get(team as usize).cloned().unwrap_or_else(|| team.to_string())
    }

    /// The number of teams a slot cycles through (at least two: none and one).
    pub fn team_count(&self) -> u8 {
        (self.teams.len() as u8).max(2)
    }
}

/// The screen's view.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum ViewMode {
    #[default]
    Browser,
    CreateModal,
    PasswordPrompt,
    Staging,
}

/// A listed game's status.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum GameStatus {
    #[default]
    Open,
    InProgress,
    Full,
}

impl GameStatus {
    pub fn label(self, t: &Texts) -> &str {
        match self {
            GameStatus::Open => &t.status_open,
            GameStatus::InProgress => &t.status_in_progress,
            GameStatus::Full => &t.status_full,
        }
    }

    pub const fn color(self) -> Color {
        match self {
            GameStatus::Open => STATUS_OPEN_COLOR,
            GameStatus::InProgress => STATUS_PROGRESS_COLOR,
            GameStatus::Full => STATUS_FULL_COLOR,
        }
    }
}

/// One game LAN discovery found.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct LanGameRow {
    pub key: GameKey,
    pub name: String,
    pub players: u16,
    pub max_players: u16,
    pub has_password: bool,
    pub in_progress: bool,
    /// the lobby lets this player join it
    pub joinable: bool,
}

impl LanGameRow {
    pub fn status(&self) -> GameStatus {
        if self.in_progress {
            GameStatus::InProgress
        } else if !self.joinable {
            GameStatus::Full
        } else {
            GameStatus::Open
        }
    }
}

/// One player of the game room (a client with its slot).
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct StagingPlayer {
    pub id: ClientId,
    /// its slot (None: none yet)
    pub slot: Option<u8>,
    pub name: String,
    pub team: u8,
    pub color: u8,
    /// the colour's red, green and blue
    pub color_rgb: [u8; 3],
    pub ready: bool,
    pub is_host: bool,
    pub is_local: bool,
}

/// One line of the room's chat.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct ChatEntry {
    pub sender: String,
    pub text: String,
    pub team: bool,
    pub whisper: bool,
}

/// The room's options as label and value, in the lobby's words (the host reads them).
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct GameSettingsSummary {
    pub game_name: String,
    pub lines: Vec<(String, String)>,
}

/// What the screen reads from the lobby (UI thread).
pub trait LanLobbyHost {
    fn texts(&mut self) -> Texts;
    fn player_name(&mut self) -> String;
    fn games(&mut self) -> Vec<LanGameRow>;
    fn in_staging(&mut self) -> bool;
    fn is_host(&mut self) -> bool;
    fn is_ready(&mut self) -> bool;
    fn staging_players(&mut self) -> Vec<StagingPlayer>;
    fn chat_log(&mut self) -> Vec<ChatEntry>;
    fn game_settings(&mut self) -> GameSettingsSummary;
}

/// The lobby's state as the screen shows it.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Snapshot {
    pub mode: ViewMode,
    pub texts: Texts,
    pub player_name: String,
    pub games: Vec<LanGameRow>,
    pub selected_game: Option<GameKey>,
    pub chat: Vec<ChatEntry>,
    pub staging_players: Vec<StagingPlayer>,
    pub game_settings: GameSettingsSummary,
    pub is_host: bool,
    pub is_ready: bool,
}

impl Snapshot {
    pub fn read(host: &mut impl LanLobbyHost) -> Snapshot {
        let in_staging = host.in_staging();
        let games = host.games();
        Snapshot {
            mode: if in_staging { ViewMode::Staging } else { ViewMode::Browser },
            texts: host.texts(),
            player_name: host.player_name(),
            selected_game: games.first().map(|g| g.key),
            games,
            chat: host.chat_log(),
            staging_players: host.staging_players(),
            game_settings: host.game_settings(),
            is_host: host.is_host(),
            is_ready: host.is_ready(),
        }
    }

    /// The selected game's row.
    pub fn selected(&self) -> Option<&LanGameRow> {
        let key = self.selected_game?;
        self.games.iter().find(|g| g.key == key)
    }

    /// Every player but the host is ready (and there is one).
    pub fn all_players_ready(&self) -> bool {
        !self.staging_players.is_empty() && self.staging_players.iter().all(|p| p.is_host || p.ready)
    }

    /// `(ready, players)`.
    pub fn ready_counts(&self) -> (usize, usize) {
        let ready = self.staging_players.iter().filter(|p| p.is_host || p.ready).count();
        (ready, self.staging_players.len())
    }
}

/// The widgets' messages.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Message {
    PlayerNameChanged(String),
    SelectGame(GameKey),
    RefreshGames,
    JoinSelectedGame,
    OpenCreateModal,
    Back,
    JoinPasswordChanged(String),
    ConfirmJoin,
    CancelJoin,
    CreateGameNameChanged(String),
    CreatePasswordChanged(String),
    ConfirmCreateGame,
    CancelCreateGame,
    ChatInputChanged(String),
    ToggleTeamChat,
    SendChat,
    ToggleReady,
    LaunchGame,
    LeaveGame,
    KickPlayer(ClientId),
    CyclePlayerTeam(u8),
    CyclePlayerColor(u8),
}

/// The lobby's actions the screen asks for (run on the UI thread, `won/live.rs`).
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Action {
    SetPlayerName(String),
    RefreshGames,
    JoinGame {
        key: GameKey,
        password: String,
    },
    HostGame {
        name: String,
        password: String,
    },
    SendChat {
        text: String,
        team: bool,
    },
    /// a player's Ready (it toggles)
    ToggleReady,
    /// the host's Start Game
    LaunchGame,
    LeaveGame,
    KickPlayer(ClientId),
    SetSlotTeam {
        slot: u8,
        team: u8,
    },
    SetSlotColor {
        slot: u8,
        color: u8,
    },
    ExitLobby,
}

/// The screen's pictures.
#[derive(Clone)]
pub struct Assets {
    background: iced_core::image::Handle,
    panel: PanelSkin,
    gold_panel: PanelSkin,
    button: ButtonSkin,
    controls: ControlSkins,
}

impl Assets {
    #[cfg(test)]
    pub(crate) fn synthetic() -> Assets {
        Assets {
            background: theme::synthetic_background(72),
            panel: theme::synthetic_panel_skin(),
            gold_panel: theme::synthetic_gold_panel_skin(),
            button: theme::synthetic_gold_button_skin(),
            controls: theme::synthetic_control_skins(),
        }
    }

    pub fn load() -> Result<Assets, String> {
        Ok(Assets {
            background: theme::tiled_background("bkg_caesar_battle", 4, 3)?,
            panel: theme::load_panel_skin()?,
            gold_panel: theme::load_gold_panel_skin()?,
            button: theme::load_gold_button_skin()?,
            controls: theme::load_control_skins()?,
        })
    }
}

/// The create form's fields.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct CreateGameForm {
    pub game_name: String,
    pub password: String,
}

/// The LAN lobby screen (graphics thread).
pub struct LanLobbyScreen {
    assets: Assets,
    snapshot: Snapshot,
    chat_input: String,
    team_chat: bool,
    create_form: CreateGameForm,
    join_password: String,
}

impl LanLobbyScreen {
    pub fn new(assets: Assets, snapshot: Snapshot) -> Self {
        let create_form = CreateGameForm { game_name: snapshot.player_name.clone(), password: String::new() };
        LanLobbyScreen {
            assets,
            snapshot,
            chat_input: String::new(),
            team_chat: false,
            create_form,
            join_password: String::new(),
        }
    }

    /// A new snapshot on (re)open.
    pub fn set_snapshot(&mut self, snapshot: Snapshot) {
        self.snapshot = snapshot;
        self.chat_input.clear();
    }

    /// A changed snapshot: the open form and the selection stay while the lobby is still on its browser, and the
    /// name field keeps what is typed.
    pub fn refresh_snapshot(&mut self, mut snapshot: Snapshot) {
        let local_modal = matches!(self.snapshot.mode, ViewMode::CreateModal | ViewMode::PasswordPrompt);
        if local_modal && snapshot.mode == ViewMode::Browser {
            snapshot.mode = self.snapshot.mode;
        }
        if let Some(key) = self.snapshot.selected_game {
            if snapshot.games.iter().any(|g| g.key == key) {
                snapshot.selected_game = Some(key);
            }
        }
        // the name field is this screen's while it is open (the lobby keeps no empty name, so a field being
        // retyped would come back with its last letter)
        snapshot.player_name = std::mem::take(&mut self.snapshot.player_name);
        self.snapshot = snapshot;
    }

    pub fn mode(&self) -> ViewMode {
        self.snapshot.mode
    }

    pub fn snapshot(&self) -> &Snapshot {
        &self.snapshot
    }

    pub fn chat_input(&self) -> &str {
        &self.chat_input
    }

    pub fn create_form(&self) -> &CreateGameForm {
        &self.create_form
    }

    pub fn join_password(&self) -> &str {
        &self.join_password
    }

    pub fn team_chat(&self) -> bool {
        self.team_chat
    }

    /// One widget message: the screen's own state changes, and the lobby's actions it asks for.
    pub fn update(&mut self, msg: Message) -> Vec<Action> {
        match msg {
            Message::PlayerNameChanged(name) => {
                let name: String = name.chars().take(MAX_NAME).collect();
                self.snapshot.player_name = name.clone();
                vec![Action::SetPlayerName(name)]
            }
            Message::SelectGame(key) => {
                if self.snapshot.games.iter().any(|g| g.key == key) {
                    self.snapshot.selected_game = Some(key);
                }
                Vec::new()
            }
            Message::RefreshGames => vec![Action::RefreshGames],
            Message::JoinSelectedGame => {
                let Some(game) = self.snapshot.selected().filter(|g| g.joinable) else { return Vec::new() };
                if game.has_password {
                    self.join_password.clear();
                    self.snapshot.mode = ViewMode::PasswordPrompt;
                    return Vec::new();
                }
                vec![Action::JoinGame { key: game.key, password: String::new() }]
            }
            Message::JoinPasswordChanged(p) => {
                self.join_password = p.chars().take(MAX_PASSWORD).collect();
                Vec::new()
            }
            Message::ConfirmJoin => {
                self.snapshot.mode = ViewMode::Browser;
                let Some(game) = self.snapshot.selected() else { return Vec::new() };
                vec![Action::JoinGame { key: game.key, password: std::mem::take(&mut self.join_password) }]
            }
            Message::CancelJoin => {
                self.join_password.clear();
                self.snapshot.mode = ViewMode::Browser;
                Vec::new()
            }
            Message::OpenCreateModal => {
                if self.create_form.game_name.trim().is_empty() {
                    self.create_form.game_name = self.snapshot.player_name.clone();
                }
                self.snapshot.mode = ViewMode::CreateModal;
                Vec::new()
            }
            Message::Back => vec![Action::ExitLobby],
            Message::CreateGameNameChanged(name) => {
                self.create_form.game_name = name.chars().take(MAX_GAME_NAME).collect();
                Vec::new()
            }
            Message::CreatePasswordChanged(p) => {
                self.create_form.password = p.chars().take(MAX_PASSWORD).collect();
                Vec::new()
            }
            Message::ConfirmCreateGame => {
                let name = self.create_form.game_name.trim().to_owned();
                if name.is_empty() {
                    return Vec::new();
                }
                self.snapshot.mode = ViewMode::Browser;
                vec![Action::HostGame { name, password: self.create_form.password.clone() }]
            }
            Message::CancelCreateGame => {
                self.snapshot.mode = ViewMode::Browser;
                Vec::new()
            }
            Message::ChatInputChanged(t) => {
                self.chat_input = t;
                Vec::new()
            }
            Message::ToggleTeamChat => {
                self.team_chat = !self.team_chat;
                Vec::new()
            }
            Message::SendChat => {
                let line = self.chat_input.trim().to_owned();
                if line.is_empty() {
                    return Vec::new();
                }
                self.chat_input.clear();
                vec![Action::SendChat { text: line, team: self.team_chat }]
            }
            Message::ToggleReady => {
                if self.snapshot.is_host {
                    return Vec::new();
                }
                vec![Action::ToggleReady]
            }
            Message::LaunchGame => {
                if !self.snapshot.is_host || !self.snapshot.all_players_ready() {
                    return Vec::new();
                }
                vec![Action::LaunchGame]
            }
            Message::LeaveGame => vec![Action::LeaveGame],
            Message::KickPlayer(id) => {
                let kickable =
                    self.snapshot.is_host && self.snapshot.staging_players.iter().any(|p| p.id == id && !p.is_host);
                if kickable {
                    vec![Action::KickPlayer(id)]
                } else {
                    Vec::new()
                }
            }
            Message::CyclePlayerTeam(slot) => {
                let Some(p) = self.editable(slot) else { return Vec::new() };
                let team = (p.team + 1) % self.snapshot.texts.team_count();
                vec![Action::SetSlotTeam { slot, team }]
            }
            Message::CyclePlayerColor(slot) => {
                let Some(p) = self.editable(slot) else { return Vec::new() };
                let taken: Vec<u8> =
                    self.snapshot.staging_players.iter().filter(|o| o.slot != Some(slot)).map(|o| o.color).collect();
                let colors = ee_won_lobby::lanview::PLAYER_COLORS;
                let next = (1..colors).map(|k| (p.color + k) % colors).find(|c| !taken.contains(c));
                match next {
                    Some(color) => vec![Action::SetSlotColor { slot, color }],
                    None => Vec::new(),
                }
            }
        }
    }

    /// The player in `slot` when this player may change it (the host any, a player its own).
    fn editable(&self, slot: u8) -> Option<&StagingPlayer> {
        self.snapshot
            .staging_players
            .iter()
            .find(|p| p.slot == Some(slot))
            .filter(|p| self.snapshot.is_host || p.is_local)
    }

    /// The view at `size`.
    pub fn view<R: UiRenderer + 'static>(&self, size: Size) -> Element<'_, Message, R> {
        let (sx, sy) = (size.width / DESIGN.width, size.height / DESIGN.height);
        let mut layers: Vec<Element<'_, Message, R>> = vec![image(self.assets.background.clone())
            .width(Length::Fill)
            .height(Length::Fill)
            .content_fit(iced_core::ContentFit::Fill)
            .into()];
        match self.snapshot.mode {
            ViewMode::Browser => self.push_browser_layers(&mut layers, size, sx, sy),
            ViewMode::CreateModal => {
                self.push_browser_layers(&mut layers, size, sx, sy);
                self.push_create_modal_layers(&mut layers, size, sx, sy);
            }
            ViewMode::PasswordPrompt => {
                self.push_browser_layers(&mut layers, size, sx, sy);
                self.push_password_layers(&mut layers, size, sx, sy);
            }
            ViewMode::Staging => self.push_staging_layers(&mut layers, size, sx, sy),
        }
        Stack::with_children(layers).width(Length::Fill).height(Length::Fill).into()
    }

    fn push_header<'a, R: UiRenderer + 'static>(
        &'a self,
        layers: &mut Vec<Element<'a, Message, R>>,
        size: Size,
        (sx, sy): (f32, f32),
        title: String,
        right: String,
    ) {
        let rect = theme::scale_rect(RECT_HEADER, size);
        layers.push(place_rect(SkinnedPanel::new(self.assets.gold_panel.clone(), 0.78, false, sx, sy), rect));
        let header_row = row![
            text(title).size((24.0 * sy).max(12.0)).font(bold()).color(TITLE_GOLD),
            Space::new().width(Length::Fill),
            text(right).size((13.0 * sy).max(10.0)).font(normal()).color(SUBHEADER_COLOR),
        ]
        .align_y(alignment::Vertical::Center)
        .padding([0.0, 18.0 * sx]);
        layers.push(place_rect(
            container(header_row).width(Length::Fill).height(Length::Fill).align_y(alignment::Vertical::Center),
            rect,
        ));
    }

    fn push_browser_layers<'a, R: UiRenderer + 'static>(
        &'a self,
        layers: &mut Vec<Element<'a, Message, R>>,
        size: Size,
        sx: f32,
        sy: f32,
    ) {
        let t = &self.snapshot.texts;
        let count = self.snapshot.games.len().to_string();
        let summary = ee_won_lobby::lobbystrings::fill(&t.list_summary, &[&count, &t.title]);
        self.push_header(layers, size, (sx, sy), t.title.clone(), summary);

        let player_rect = theme::scale_rect(RECT_PLAYER_BAR, size);
        layers.push(place_rect(SkinnedPanel::new(self.assets.panel.clone(), 0.72, false, sx, sy), player_rect));
        let name_input = text_input("", &self.snapshot.player_name)
            .on_input(Message::PlayerNameChanged)
            .size((14.0 * sy).max(10.0))
            .font(normal())
            .padding([5.0 * sy, 8.0 * sx])
            .style(input_style);
        let name_probed: Element<'_, Message, R> =
            ProbeWrap::new("lan_player_name", self.snapshot.player_name.clone(), name_input).into();
        let player_bar = row![
            text(t.name.clone()).size((14.0 * sy).max(10.0)).font(bold()).color(Color::WHITE),
            Space::new().width(10.0 * sx),
            container(name_probed).width(Length::Fixed(260.0 * sx)),
        ]
        .align_y(alignment::Vertical::Center)
        .padding([0.0, 18.0 * sx]);
        layers.push(place_rect(
            container(player_bar).width(Length::Fill).height(Length::Fill).align_y(alignment::Vertical::Center),
            player_rect,
        ));

        let games_rect = theme::scale_rect(RECT_GAMES_PANEL, size);
        layers.push(place_rect(SkinnedPanel::new(self.assets.panel.clone(), 0.76, true, sx, sy), games_rect));
        layers.push(place_rect(
            container(self.view_games_table(sx, sy))
                .padding([12.0 * sy, 16.0 * sx])
                .width(Length::Fill)
                .height(Length::Fill),
            games_rect,
        ));

        let skin = scaled_button_skin(&self.assets.button, sy);
        let bar_rect = theme::scale_rect(RECT_BOTTOM_BAR, size);
        let (w, h) = (216.0 * sx, bar_rect.height);
        let joinable = self.snapshot.selected().is_some_and(|g| g.joinable);
        let refresh: Element<'_, Message, R> =
            SkinnedButton::new(skin.clone(), "lan_refresh", t.refresh.clone()).on_press(Message::RefreshGames).into();
        let mut join = SkinnedButton::new(skin.clone(), "lan_join", t.join_game.clone());
        if joinable {
            join = join.on_press(Message::JoinSelectedGame);
        }
        let join: Element<'_, Message, R> = join.into();
        let host: Element<'_, Message, R> =
            SkinnedButton::new(skin.clone(), "lan_host", t.host_game.clone()).on_press(Message::OpenCreateModal).into();
        let back: Element<'_, Message, R> =
            SkinnedButton::new(skin, "lan_back", t.back.clone()).on_press(Message::Back).into();
        let buttons = row![
            container(refresh).width(Length::Fixed(w)).height(Length::Fixed(h)),
            Space::new().width(Length::Fill),
            container(join).width(Length::Fixed(w)).height(Length::Fixed(h)),
            Space::new().width(Length::Fill),
            container(host).width(Length::Fixed(w)).height(Length::Fixed(h)),
            Space::new().width(Length::Fill),
            container(back).width(Length::Fixed(w)).height(Length::Fixed(h)),
        ]
        .width(Length::Fill)
        .height(Length::Fill);
        layers.push(place_rect(buttons, bar_rect));
    }

    fn view_games_table<'a, R: UiRenderer + 'static>(&'a self, sx: f32, sy: f32) -> Element<'a, Message, R> {
        let t = &self.snapshot.texts;
        let head = |s: &str, portion: u16| {
            text(s.to_owned())
                .size((13.0 * sy).max(10.0))
                .font(bold())
                .color(TITLE_GOLD)
                .width(Length::FillPortion(portion))
        };
        let header = container(
            row![head(&t.game_name, 5), head(&t.players, 2), head(&t.password_protect, 2), head(&t.status, 4)]
                .padding([6.0 * sy, 10.0 * sx]),
        )
        .style(|_| container::Style {
            background: Some(HEADER_BG.into()),
            border: Border { color: theme::CONTROL_BORDER_COLOR, width: 1.0, radius: 0.0.into() },
            ..Default::default()
        })
        .width(Length::Fill);

        let mut rows = column![].spacing(3.0 * sy).width(Length::Fill);
        for (idx, game) in self.snapshot.games.iter().enumerate() {
            let selected = self.snapshot.selected_game == Some(game.key);
            let status = game.status();
            let cell = |s: String, portion: u16, color: Color| {
                text(s)
                    .size((13.0 * sy).max(10.0))
                    .font(if selected { bold() } else { normal() })
                    .color(color)
                    .width(Length::FillPortion(portion))
            };
            let content = row![
                cell(game.name.clone(), 5, Color::WHITE),
                cell(format!("{}/{}", game.players, game.max_players), 2, Color::WHITE),
                cell(if game.has_password { String::from("*") } else { String::new() }, 2, SUBHEADER_COLOR),
                cell(status.label(t).to_owned(), 4, status.color()),
            ]
            .align_y(alignment::Vertical::Center)
            .padding([5.0 * sy, 10.0 * sx]);
            let alt = idx % 2 == 1;
            let row_button: Element<'_, Message, R> = button(content)
                .on_press(Message::SelectGame(game.key))
                .width(Length::Fill)
                .padding(0)
                .style(move |_, s| {
                    let background = if selected {
                        ROW_SELECTED_BG
                    } else if matches!(s, button::Status::Hovered | button::Status::Pressed) {
                        ROW_HOVER_BG
                    } else if alt {
                        ROW_ALT_BG
                    } else {
                        Color::TRANSPARENT
                    };
                    button::Style {
                        background: Some(background.into()),
                        text_color: Color::WHITE,
                        border: Border {
                            color: if selected { TITLE_GOLD } else { Color::TRANSPARENT },
                            width: if selected { 1.0 } else { 0.0 },
                            radius: 0.0.into(),
                        },
                        ..Default::default()
                    }
                })
                .into();
            rows = rows.push(match GAME_ROW_KEYS.get(idx) {
                Some(&key) => ProbeWrap::new(key, game.name.clone(), row_button).into(),
                None => row_button,
            });
        }
        column![header, Space::new().height(4.0 * sy), scrollable(rows).width(Length::Fill).height(Length::Fill)]
            .width(Length::Fill)
            .height(Length::Fill)
            .into()
    }

    /// A modal form over the browser: the backdrop, the panel, the title, the fields and OK / Cancel.
    #[allow(clippy::too_many_arguments)]
    fn push_modal<'a, R: UiRenderer + 'static>(
        &'a self,
        layers: &mut Vec<Element<'a, Message, R>>,
        size: Size,
        (sx, sy): (f32, f32),
        title: &str,
        fields: Vec<(String, Element<'a, Message, R>)>,
        ok: FlatButton<'a, Message>,
        cancel: FlatButton<'a, Message>,
    ) {
        layers.push(
            container(Space::new().width(Length::Fill).height(Length::Fill))
                .width(Length::Fill)
                .height(Length::Fill)
                .style(|_| container::Style { background: Some(MODAL_BACKDROP.into()), ..Default::default() })
                .into(),
        );
        let rect = theme::scale_rect(RECT_MODAL, size);
        layers.push(place_rect(SkinnedPanel::new(self.assets.gold_panel.clone(), 0.92, true, sx, sy), rect));
        let mut body = column![
            container(text(title.to_owned()).size((22.0 * sy).max(12.0)).font(bold()).color(TITLE_GOLD))
                .width(Length::Fill)
                .align_x(alignment::Horizontal::Center),
            Space::new().height(18.0 * sy),
        ]
        .padding([24.0 * sy, 28.0 * sx])
        .width(Length::Fill)
        .height(Length::Fill);
        for (label, field) in fields {
            body = body.push(
                row![
                    text(label)
                        .size((14.0 * sy).max(10.0))
                        .font(bold())
                        .color(Color::WHITE)
                        .width(Length::Fixed(150.0 * sx)),
                    container(field).width(Length::Fill).height(Length::Fixed(32.0 * sy)),
                ]
                .align_y(alignment::Vertical::Center),
            );
            body = body.push(Space::new().height(12.0 * sy));
        }
        body = body.push(Space::new().height(Length::Fill));
        body = body.push(
            row![
                Space::new().width(Length::Fill),
                container(ok).width(Length::Fixed(140.0 * sx)).height(Length::Fixed(36.0 * sy)),
                Space::new().width(20.0 * sx),
                container(cancel).width(Length::Fixed(140.0 * sx)).height(Length::Fixed(36.0 * sy)),
                Space::new().width(Length::Fill),
            ]
            .align_y(alignment::Vertical::Center),
        );
        layers.push(place_rect(body, rect));
    }

    fn input<'a, R: UiRenderer + 'static>(
        key: &'static str,
        value: &'a str,
        on_input: fn(String) -> Message,
        on_submit: Message,
        secure: bool,
        sx: f32,
        sy: f32,
    ) -> Element<'a, Message, R> {
        let field = text_input("", value)
            .on_input(on_input)
            .on_submit(on_submit)
            .secure(secure)
            .size((14.0 * sy).max(10.0))
            .font(normal())
            .padding([6.0 * sy, 8.0 * sx])
            .style(input_style);
        ProbeWrap::new(key, value.to_owned(), field).into()
    }

    fn push_create_modal_layers<'a, R: UiRenderer + 'static>(
        &'a self,
        layers: &mut Vec<Element<'a, Message, R>>,
        size: Size,
        sx: f32,
        sy: f32,
    ) {
        let t = &self.snapshot.texts;
        let f = &self.create_form;
        let name = Self::input(
            "lan_create_name",
            &f.game_name,
            Message::CreateGameNameChanged,
            Message::ConfirmCreateGame,
            false,
            sx,
            sy,
        );
        let password = Self::input(
            "lan_create_password",
            &f.password,
            Message::CreatePasswordChanged,
            Message::ConfirmCreateGame,
            false,
            sx,
            sy,
        );
        let skin = theme::flat_button_skin(0.70, (15.0 * sy).max(11.0));
        let mut create = FlatButton::new(skin.clone(), "lan_create_confirm", t.create_game.clone());
        if !f.game_name.trim().is_empty() {
            create = create.on_press(Message::ConfirmCreateGame);
        }
        let cancel = FlatButton::new(skin, "lan_create_cancel", t.cancel.clone()).on_press(Message::CancelCreateGame);
        let fields = vec![(t.create_game_name.clone(), name), (t.password.clone(), password)];
        self.push_modal(layers, size, (sx, sy), &t.create_title, fields, create, cancel);
    }

    fn push_password_layers<'a, R: UiRenderer + 'static>(
        &'a self,
        layers: &mut Vec<Element<'a, Message, R>>,
        size: Size,
        sx: f32,
        sy: f32,
    ) {
        let t = &self.snapshot.texts;
        let password = Self::input(
            "lan_join_password",
            &self.join_password,
            Message::JoinPasswordChanged,
            Message::ConfirmJoin,
            true,
            sx,
            sy,
        );
        let skin = theme::flat_button_skin(0.70, (15.0 * sy).max(11.0));
        let ok = FlatButton::new(skin.clone(), "lan_join_confirm", t.ok.clone()).on_press(Message::ConfirmJoin);
        let cancel = FlatButton::new(skin, "lan_join_cancel", t.cancel.clone()).on_press(Message::CancelJoin);
        self.push_modal(layers, size, (sx, sy), &t.password_title, vec![(t.password.clone(), password)], ok, cancel);
    }

    fn push_staging_layers<'a, R: UiRenderer + 'static>(
        &'a self,
        layers: &mut Vec<Element<'a, Message, R>>,
        size: Size,
        sx: f32,
        sy: f32,
    ) {
        let t = &self.snapshot.texts;
        let (ready, total) = self.snapshot.ready_counts();
        self.push_header(
            layers,
            size,
            (sx, sy),
            self.snapshot.game_settings.game_name.clone(),
            format!("{} {ready}/{total}", t.ready),
        );

        let roster = theme::scale_rect(RECT_STAGING_ROSTER, size);
        layers.push(place_rect(SkinnedPanel::new(self.assets.panel.clone(), 0.78, true, sx, sy), roster));
        layers.push(place_rect(
            container(self.view_roster(sx, sy))
                .padding([12.0 * sy, 14.0 * sx])
                .width(Length::Fill)
                .height(Length::Fill),
            roster,
        ));

        let settings = theme::scale_rect(RECT_STAGING_SETTINGS, size);
        layers.push(place_rect(SkinnedPanel::new(self.assets.panel.clone(), 0.78, false, sx, sy), settings));
        layers.push(place_rect(
            container(self.view_settings(sx, sy))
                .padding([12.0 * sy, 14.0 * sx])
                .width(Length::Fill)
                .height(Length::Fill),
            settings,
        ));

        let chat = theme::scale_rect(RECT_STAGING_CHAT, size);
        layers.push(place_rect(SkinnedPanel::new(self.assets.panel.clone(), 0.76, false, sx, sy), chat));
        layers.push(place_rect(
            container(self.view_chat(sx, sy)).padding([10.0 * sy, 16.0 * sx]).width(Length::Fill).height(Length::Fill),
            chat,
        ));

        let bar = theme::scale_rect(RECT_BOTTOM_BAR, size);
        let skin = scaled_button_skin(&self.assets.button, sy);
        let (w, h) = (240.0 * sx, bar.height);
        let primary: Element<'_, Message, R> = if self.snapshot.is_host {
            let mut b = SkinnedButton::new(skin.clone(), "lan_launch", t.start_game.clone());
            if self.snapshot.all_players_ready() {
                b = b.on_press(Message::LaunchGame);
            }
            b.into()
        } else {
            let label = if self.snapshot.is_ready { t.not_ready.clone() } else { t.ready.clone() };
            SkinnedButton::new(skin.clone(), "lan_ready", label).on_press(Message::ToggleReady).into()
        };
        let leave_label = if self.snapshot.is_host { t.dissolve_game.clone() } else { t.leave_game.clone() };
        let leave: Element<'_, Message, R> =
            SkinnedButton::new(skin, "lan_leave", leave_label).on_press(Message::LeaveGame).into();
        layers.push(place_rect(
            row![
                Space::new().width(Length::Fill),
                container(primary).width(Length::Fixed(w)).height(Length::Fixed(h)),
                Space::new().width(36.0 * sx),
                container(leave).width(Length::Fixed(w)).height(Length::Fixed(h)),
                Space::new().width(Length::Fill),
            ]
            .width(Length::Fill)
            .height(Length::Fill),
            bar,
        ));
    }

    fn view_roster<'a, R: UiRenderer + 'static>(&'a self, sx: f32, sy: f32) -> Element<'a, Message, R> {
        let t = &self.snapshot.texts;
        let head =
            |s: String, width: Length| text(s).size((12.0 * sy).max(10.0)).font(bold()).color(TITLE_GOLD).width(width);
        let header = container(
            row![
                head(String::from("#"), Length::Fixed(24.0 * sx)),
                head(t.players_heading.clone(), Length::FillPortion(3)),
                head(t.team_heading.clone(), Length::Fixed(66.0 * sx)),
                head(String::new(), Length::Fixed(64.0 * sx)),
                head(String::new(), Length::Fixed(62.0 * sx)),
                head(String::new(), Length::Fixed(56.0 * sx)),
            ]
            .spacing(6.0 * sx)
            .padding([5.0 * sy, 8.0 * sx]),
        )
        .style(|_| container::Style {
            background: Some(HEADER_BG.into()),
            border: Border { color: theme::CONTROL_BORDER_COLOR, width: 1.0, radius: 0.0.into() },
            ..Default::default()
        })
        .width(Length::Fill);

        let small = theme::flat_button_skin(0.55, (12.0 * sy).max(9.0));
        let mut check = self.assets.controls.checkbox.clone();
        check.text_size = (12.0 * sy).max(9.0);
        check.icon_size = (16.0 * sy).max(12.0);
        let mut rows = column![].spacing(5.0 * sy).width(Length::Fill);
        for (idx, p) in self.snapshot.staging_players.iter().take(MAX_STAGING_SLOTS).enumerate() {
            let editable = (self.snapshot.is_host || p.is_local) && p.slot.is_some();
            let row_h = 28.0 * sy;
            let mut team = FlatButton::new(small.clone(), SLOT_TEAM_KEYS[idx], t.team(p.team));
            let mut swatch_skin = small.clone();
            let [r, g, b] = p.color_rgb;
            swatch_skin.background = Color::from_rgba8(r, g, b, 0.85);
            swatch_skin.pressed_background = Color::from_rgb8(r, g, b);
            let mut color = FlatButton::new(swatch_skin, SLOT_COLOR_KEYS[idx], String::new());
            if let (true, Some(slot)) = (editable, p.slot) {
                team = team.on_press(Message::CyclePlayerTeam(slot));
                color = color.on_press(Message::CyclePlayerColor(slot));
            }
            let mut ready = SkinnedToggle::new(check.clone(), SLOT_READY_KEYS[idx], "", p.is_host || p.ready);
            if p.is_local && !p.is_host {
                ready = ready.on_press(Message::ToggleReady);
            }
            let kick: Element<'_, Message, R> = if self.snapshot.is_host && !p.is_host {
                FlatButton::new(small.clone(), SLOT_KICK_KEYS[idx], t.kick.clone())
                    .on_press(Message::KickPlayer(p.id))
                    .into()
            } else {
                Space::new().width(Length::Fill).height(Length::Fill).into()
            };
            let number = p.slot.map_or_else(String::new, |s| (s + 1).to_string());
            let line = container(
                row![
                    text(number)
                        .size((13.0 * sy).max(10.0))
                        .font(bold())
                        .color(MUTED_TEXT)
                        .width(Length::Fixed(24.0 * sx)),
                    text(p.name.clone())
                        .size((13.0 * sy).max(10.0))
                        .font(if p.is_local { bold() } else { normal() })
                        .color(if p.is_host { TITLE_GOLD } else { Color::WHITE })
                        .width(Length::FillPortion(3)),
                    container(team).width(Length::Fixed(66.0 * sx)).height(Length::Fixed(row_h)),
                    container(color).width(Length::Fixed(64.0 * sx)).height(Length::Fixed(row_h)),
                    container(ready).width(Length::Fixed(62.0 * sx)).height(Length::Fixed(row_h)),
                    container(kick).width(Length::Fixed(56.0 * sx)).height(Length::Fixed(row_h)),
                ]
                .spacing(6.0 * sx)
                .align_y(alignment::Vertical::Center)
                .padding([3.0 * sy, 8.0 * sx]),
            )
            .style(move |_| container::Style {
                background: Some((if idx % 2 == 1 { ROW_ALT_BG } else { Color::TRANSPARENT }).into()),
                ..Default::default()
            })
            .width(Length::Fill);
            rows = rows.push(line);
        }
        column![
            text(t.player_options.clone()).size((15.0 * sy).max(11.0)).font(bold()).color(SUBHEADER_COLOR),
            Space::new().height(6.0 * sy),
            header,
            Space::new().height(4.0 * sy),
            scrollable(rows).width(Length::Fill).height(Length::Fill),
        ]
        .width(Length::Fill)
        .height(Length::Fill)
        .into()
    }

    fn view_settings<'a, R: UiRenderer + 'static>(&'a self, sx: f32, sy: f32) -> Element<'a, Message, R> {
        let mut col = column![
            text(self.snapshot.texts.game_options.clone()).size((15.0 * sy).max(11.0)).font(bold()).color(TITLE_GOLD),
            Space::new().height(10.0 * sy),
        ]
        .spacing(8.0 * sy)
        .width(Length::Fill);
        for (label, value) in &self.snapshot.game_settings.lines {
            col = col.push(
                row![
                    text(label.clone())
                        .size((13.0 * sy).max(10.0))
                        .font(bold())
                        .color(SUBHEADER_COLOR)
                        .width(Length::Fixed(124.0 * sx)),
                    text(value.clone()).size((13.0 * sy).max(10.0)).font(normal()).color(Color::WHITE),
                ]
                .align_y(alignment::Vertical::Center),
            );
        }
        col.into()
    }

    fn view_chat<'a, R: UiRenderer + 'static>(&'a self, sx: f32, sy: f32) -> Element<'a, Message, R> {
        let t = &self.snapshot.texts;
        let mut lines = column![].spacing(3.0 * sy).width(Length::Fill);
        for entry in &self.snapshot.chat {
            let color = if entry.whisper {
                WHISPER_COLOR
            } else if entry.team {
                TEAM_CHAT_COLOR
            } else {
                Color::WHITE
            };
            lines = lines.push(
                text(format!("{}: {}", entry.sender, entry.text))
                    .size((13.0 * sy).max(10.0))
                    .font(normal())
                    .color(color),
            );
        }
        let log = container(scrollable(lines).width(Length::Fill).height(Length::Fill))
            .padding([6.0 * sy, 8.0 * sx])
            .width(Length::Fill)
            .height(Length::Fill)
            .style(|_| container::Style {
                background: Some(INPUT_BG.into()),
                border: Border { color: theme::CONTROL_BORDER_COLOR, width: 1.0, radius: 0.0.into() },
                ..Default::default()
            });
        let edit = Self::input(
            "lan_chat_input",
            &self.chat_input,
            Message::ChatInputChanged,
            Message::SendChat,
            false,
            sx,
            sy,
        );
        let send: Element<'_, Message, R> =
            FlatButton::new(theme::flat_button_skin(0.65, (13.0 * sy).max(10.0)), "lan_chat_send", t.send.clone())
                .on_press(Message::SendChat)
                .into();
        let mut check = self.assets.controls.checkbox.clone();
        check.text_size = (12.0 * sy).max(9.0);
        check.icon_size = (16.0 * sy).max(12.0);
        let team: Element<'_, Message, R> =
            SkinnedToggle::new(check, "lan_chat_team", t.team_chat.clone(), self.team_chat)
                .on_press(Message::ToggleTeamChat)
                .into();
        let title = if self.team_chat { t.team_chat.clone() } else { t.lobby_chat.clone() };
        column![
            text(title).size((14.0 * sy).max(10.0)).font(bold()).color(SUBHEADER_COLOR),
            Space::new().height(4.0 * sy),
            log,
            Space::new().height(6.0 * sy),
            row![
                container(edit).width(Length::Fill).height(Length::Fixed(30.0 * sy)),
                Space::new().width(8.0 * sx),
                container(team).width(Length::Fixed(130.0 * sx)).height(Length::Fixed(30.0 * sy)),
                Space::new().width(8.0 * sx),
                container(send).width(Length::Fixed(96.0 * sx)).height(Length::Fixed(30.0 * sy)),
            ]
            .align_y(alignment::Vertical::Center),
        ]
        .width(Length::Fill)
        .height(Length::Fill)
        .into()
    }
}

fn bold() -> Font {
    theme::sans(iced_core::font::Weight::Bold)
}

fn normal() -> Font {
    theme::sans(iced_core::font::Weight::Normal)
}

fn scaled_button_skin(skin: &ButtonSkin, sy: f32) -> ButtonSkin {
    let mut s = skin.clone();
    s.text_size = (18.0 * sy).max(11.0);
    s
}

fn place_rect<'a, M: 'a, R: UiRenderer + 'a>(
    content: impl Into<Element<'a, M, R>>,
    rect: iced_core::Rectangle,
) -> Element<'a, M, R> {
    theme::place(content, rect.x, rect.y, Length::Fixed(rect.width), Length::Fixed(rect.height))
}

fn input_style(_theme: &iced_core::Theme, status: text_input::Status) -> text_input::Style {
    let border = match status {
        text_input::Status::Focused { .. } => TITLE_GOLD,
        text_input::Status::Hovered => Color::WHITE,
        _ => theme::CONTROL_BORDER_COLOR,
    };
    text_input::Style {
        background: INPUT_BG.into(),
        border: Border { color: border, width: 1.0, radius: 0.0.into() },
        icon: Color::WHITE,
        placeholder: MUTED_TEXT,
        value: Color::WHITE,
        selection: ROW_SELECTED_BG,
    }
}

#[cfg(test)]
#[path = "lan_lobby_tests.rs"]
mod tests;
