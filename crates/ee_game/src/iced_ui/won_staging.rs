//! The EE multiplayer game room (staging) in iced (Phase 2.4d, `docs/progress/iced-migration-plan.md`):
//! - **The eight player slots (+ observers when the lobby has them)**: the host sets an empty slot open, to a
//!   computer player or closed (`PlayerOptionsCtrl.UserNameCombo*`), and each player's team and colour (the lobby's
//!   palette, unique per slot); ready marks; the host's kick and ban.
//! - **The game's options** (the host edits them, the others read them): the game type and its file, the map type
//!   (the game's random map generators), map size, starting and ending epoch, resources, game variant, difficulty,
//!   game speed, the unit limit, and the rule flags (reveal map, lock teams, lock speed, custom civilizations).
//! - **The game file's transfer** (a scenario or a saved game): each player's percentage.
//! - **The game room's chat, Ready (the others), Start Game and Leave / Dissolve Game.**
//!
//! Every text is the lobby's, by the old GUI's ids (`ee_won_lobby::lobbystrings`: [`Texts`]); the lists the
//! game's option values index are `GameOptionsCtrl`'s, the map types and colours come from the game. A pure-Rust
//! state machine over [`WonStagingHost`] with zero `unsafe`, wired in `iced_ui/mod.rs` behind `config.yaml`
//! `ui_iced.won_staging` (default `false`).

use ee_iced::{
    ButtonSkin, Element, FlatButton, PanelSkin, ProbeWrap, SkinnedButton, SkinnedCombo, SkinnedPanel, SkinnedToggle,
    UiRenderer,
};
use iced_core::{alignment, Border, Color, Font, Length, Size};
use iced_widget::{column, container, image, row, scrollable, text, text_input, Space, Stack};

use super::theme::{self, ControlSkins, DESIGN};

/// Synthetic form ID for the iced WON/Multiplayer Staging Room screen.
pub const FORM_WON_STAGING: u32 = 0xEE00_24D0;

/// Number of playable slots in Empire Earth multiplayer (`EELobbyGame::mSlots[8]`).
pub const MAX_PLAYER_SLOTS: usize = 8;
/// Number of dedicated observer slots shown below the player matrix (when the lobby reports any).
pub const MAX_OBSERVER_SLOTS: usize = 2;
/// Default launch countdown duration in seconds (`5..=1`).
pub const LAUNCH_COUNTDOWN_SECS: u8 = 5;

const SLOT_KIND_KEYS: [&str; MAX_PLAYER_SLOTS] = [
    "ws_slot_kind_0",
    "ws_slot_kind_1",
    "ws_slot_kind_2",
    "ws_slot_kind_3",
    "ws_slot_kind_4",
    "ws_slot_kind_5",
    "ws_slot_kind_6",
    "ws_slot_kind_7",
];

const SLOT_TEAM_KEYS: [&str; MAX_PLAYER_SLOTS] = [
    "ws_slot_team_0",
    "ws_slot_team_1",
    "ws_slot_team_2",
    "ws_slot_team_3",
    "ws_slot_team_4",
    "ws_slot_team_5",
    "ws_slot_team_6",
    "ws_slot_team_7",
];

const SLOT_COLOR_KEYS: [&str; MAX_PLAYER_SLOTS] = [
    "ws_slot_color_0",
    "ws_slot_color_1",
    "ws_slot_color_2",
    "ws_slot_color_3",
    "ws_slot_color_4",
    "ws_slot_color_5",
    "ws_slot_color_6",
    "ws_slot_color_7",
];

const SLOT_READY_KEYS: [&str; MAX_PLAYER_SLOTS] = [
    "ws_slot_ready_0",
    "ws_slot_ready_1",
    "ws_slot_ready_2",
    "ws_slot_ready_3",
    "ws_slot_ready_4",
    "ws_slot_ready_5",
    "ws_slot_ready_6",
    "ws_slot_ready_7",
];

const SLOT_KICK_KEYS: [&str; MAX_PLAYER_SLOTS] = [
    "ws_slot_kick_0",
    "ws_slot_kick_1",
    "ws_slot_kick_2",
    "ws_slot_kick_3",
    "ws_slot_kick_4",
    "ws_slot_kick_5",
    "ws_slot_kick_6",
    "ws_slot_kick_7",
];

const SLOT_BAN_KEYS: [&str; MAX_PLAYER_SLOTS] = [
    "ws_slot_ban_0",
    "ws_slot_ban_1",
    "ws_slot_ban_2",
    "ws_slot_ban_3",
    "ws_slot_ban_4",
    "ws_slot_ban_5",
    "ws_slot_ban_6",
    "ws_slot_ban_7",
];

const OBS_KIND_KEYS: [&str; MAX_OBSERVER_SLOTS] = ["ws_obs_kind_0", "ws_obs_kind_1"];
const OBS_KICK_KEYS: [&str; MAX_OBSERVER_SLOTS] = ["ws_obs_kick_0", "ws_obs_kick_1"];
const OBS_BAN_KEYS: [&str; MAX_OBSERVER_SLOTS] = ["ws_obs_ban_0", "ws_obs_ban_1"];
const OBS_READY_KEYS: [&str; MAX_OBSERVER_SLOTS] = ["ws_obs_ready_0", "ws_obs_ready_1"];

/// Palette constants matching Empire Earth's staging room visual language.
const TITLE_GOLD: Color = Color::from_rgb8(236, 201, 8);
const SUBHEADER_COLOR: Color = Color::from_rgb8(218, 202, 160);
const MUTED_TEXT: Color = Color::from_rgb8(170, 175, 182);
const SYSTEM_CHAT_COLOR: Color = Color::from_rgb8(240, 205, 90);
const STATUS_GOOD_COLOR: Color = Color::from_rgb8(110, 225, 130);
const STATUS_WARN_COLOR: Color = Color::from_rgb8(235, 180, 65);
const STATUS_BAD_COLOR: Color = Color::from_rgb8(230, 95, 95);
const PING_GOOD_COLOR: Color = Color::from_rgb8(115, 225, 130);
const PING_MED_COLOR: Color = Color::from_rgb8(240, 195, 75);
const PING_HIGH_COLOR: Color = Color::from_rgb8(235, 95, 95);
const ROW_ALT_BG: Color = Color::from_rgba(0.05, 0.07, 0.10, 0.55);
const HEADER_BG: Color = Color::from_rgba(0.08, 0.10, 0.14, 0.85);
const INPUT_BG: Color = Color::from_rgba(0.04, 0.05, 0.08, 0.88);
const READONLY_BG: Color = Color::from_rgba(0.05, 0.06, 0.09, 0.65);
const PROGRESS_TRACK_BG: Color = Color::from_rgba(0.08, 0.10, 0.14, 0.90);
const ROW_SELECTED_BG: Color = Color::from_rgba(0.14, 0.30, 0.56, 0.85);

/// Design rectangles at 1024 x 768.
const RECT_HEADER: [f32; 4] = [16.0, 10.0, 1008.0, 56.0];
const RECT_TRANSFER_BANNER: [f32; 4] = [16.0, 62.0, 668.0, 146.0];
const RECT_SLOTS_FULL: [f32; 4] = [16.0, 62.0, 668.0, 492.0];
const RECT_SLOTS_WITH_XFER: [f32; 4] = [16.0, 152.0, 668.0, 492.0];
const RECT_CHAT: [f32; 4] = [16.0, 498.0, 668.0, 700.0];
const RECT_SETTINGS: [f32; 4] = [676.0, 62.0, 1008.0, 700.0];
const RECT_BOTTOM_BAR: [f32; 4] = [16.0, 708.0, 1008.0, 756.0];

/// The lobby's texts the screen shows, from its resource files (`ee_won_lobby::lobbystrings`, the old GUI's ids:
/// `resource.name`). The numbered lists are the ones the game's option values index (`GameOptionsCtrl`: "keep these
/// numbered options in this order because they are looked up by id").
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Texts {
    /// `GameOptionsCtrl.GameType1..`: Random Map, Saved Game, Scenario (option 0's values)
    pub game_types: Vec<String>,
    /// `GameOptionsCtrl.MapSize1..`
    pub map_sizes: Vec<String>,
    /// `GameOptionsCtrl.Epoch1..`
    pub epochs: Vec<String>,
    /// `GameOptionsCtrl.Resources1..`
    pub resources: Vec<String>,
    /// `GameOptionsCtrl.GameVariant1..`
    pub variants: Vec<String>,
    /// `GameOptionsCtrl.Difficulty1..`
    pub difficulties: Vec<String>,
    /// `GameOptionsCtrl.GameSpeed1..`
    pub speeds: Vec<String>,
    /// `GameOptionsCtrl.GameType`, `.MapType`, `.MapSize`, `.StartingEpoch`, `.EndingEpoch`, `.Resources`,
    /// `.GameVariant`, `.DifficultyLevel`, `.GameSpeed`, `.GameUnitLimit`
    pub game_type: String,
    pub map_type: String,
    pub map_size: String,
    pub starting_epoch: String,
    pub ending_epoch: String,
    pub resources_label: String,
    pub game_variant: String,
    pub difficulty: String,
    pub game_speed: String,
    pub unit_limit: String,
    /// `GameOptionsCtrl.RevealMap`, `.LockTeams`, `.LockSpeed`, `.UseCustomCivs`
    pub reveal_map: String,
    pub lock_teams: String,
    pub lock_speed: String,
    pub custom_civs: String,
    /// `GameStagingCtrl.GameOptions`, `.LobbyChat`
    pub game_options: String,
    pub lobby_chat: String,
    /// `GameStagingCtrl.Ready`, `.NotReady`, `.StartGame`, `.LeaveGame`, `.DissolveGame`
    pub ready: String,
    pub not_ready: String,
    pub start_game: String,
    pub leave_game: String,
    pub dissolve_game: String,
    /// `PlayerOptionsCtrl.PlayersHeading`, `.TeamHeading`
    pub players_heading: String,
    pub team_heading: String,
    /// `PlayerOptionsCtrl.SlotOpen`, `.SlotComputer`, `.SlotClosed`, `.Observe`
    pub slot_open: String,
    pub slot_computer: String,
    pub slot_closed: String,
    pub observe: String,
    /// `PlayerOptionsCtrl.TransferPercent` ("<s1>%")
    pub transfer_percent: String,
    /// `GameUserListCtrl.Kick`, `.Ban`
    pub kick: String,
    pub ban: String,
    /// `ChatCtrl.PlayerKicked`, `.PlayerBanned` (with the chat's markup: `<l1>` the player, `<cN>` colours)
    pub player_kicked: String,
    pub player_banned: String,
    /// `ChatCtrl.Send`
    pub send: String,
    /// `EELobbyFileDialog.Load`
    pub load: String,
    /// `EELobbyGame.EveryoneOnSameTeam`
    pub everyone_on_same_team: String,
    /// `LobbyGlobal.Cancel`
    pub cancel: String,
}

impl Texts {
    /// The texts from a lookup by resource and name (`None`: no such text; it shows its id).
    pub fn read(lookup: impl Fn(&str, &str) -> Option<String>) -> Texts {
        let get = |r: &str, n: &str| lookup(r, n).unwrap_or_else(|| format!("{r}.{n}"));
        let options_lookup =
            |prefix: &str| (1..).map_while(|n| lookup("GameOptionsCtrl", &format!("{prefix}{n}"))).collect();
        Texts {
            game_types: options_lookup("GameType"),
            map_sizes: options_lookup("MapSize"),
            epochs: options_lookup("Epoch"),
            resources: options_lookup("Resources"),
            variants: options_lookup("GameVariant"),
            difficulties: options_lookup("Difficulty"),
            speeds: options_lookup("GameSpeed"),
            game_type: get("GameOptionsCtrl", "GameType"),
            map_type: get("GameOptionsCtrl", "MapType"),
            map_size: get("GameOptionsCtrl", "MapSize"),
            starting_epoch: get("GameOptionsCtrl", "StartingEpoch"),
            ending_epoch: get("GameOptionsCtrl", "EndingEpoch"),
            resources_label: get("GameOptionsCtrl", "Resources"),
            game_variant: get("GameOptionsCtrl", "GameVariant"),
            difficulty: get("GameOptionsCtrl", "DifficultyLevel"),
            game_speed: get("GameOptionsCtrl", "GameSpeed"),
            unit_limit: get("GameOptionsCtrl", "GameUnitLimit"),
            reveal_map: get("GameOptionsCtrl", "RevealMap"),
            lock_teams: get("GameOptionsCtrl", "LockTeams"),
            lock_speed: get("GameOptionsCtrl", "LockSpeed"),
            custom_civs: get("GameOptionsCtrl", "UseCustomCivs"),
            game_options: get("GameStagingCtrl", "GameOptions"),
            lobby_chat: get("GameStagingCtrl", "LobbyChat"),
            ready: get("GameStagingCtrl", "Ready"),
            not_ready: get("GameStagingCtrl", "NotReady"),
            start_game: get("GameStagingCtrl", "StartGame"),
            leave_game: get("GameStagingCtrl", "LeaveGame"),
            dissolve_game: get("GameStagingCtrl", "DissolveGame"),
            players_heading: get("PlayerOptionsCtrl", "PlayersHeading"),
            team_heading: get("PlayerOptionsCtrl", "TeamHeading"),
            slot_open: get("PlayerOptionsCtrl", "SlotOpen"),
            slot_computer: get("PlayerOptionsCtrl", "SlotComputer"),
            slot_closed: get("PlayerOptionsCtrl", "SlotClosed"),
            observe: get("PlayerOptionsCtrl", "Observe"),
            transfer_percent: get("PlayerOptionsCtrl", "TransferPercent"),
            kick: get("GameUserListCtrl", "Kick"),
            ban: get("GameUserListCtrl", "Ban"),
            player_kicked: get("ChatCtrl", "PlayerKicked"),
            player_banned: get("ChatCtrl", "PlayerBanned"),
            send: get("ChatCtrl", "Send"),
            load: get("EELobbyFileDialog", "Load"),
            everyone_on_same_team: get("EELobbyGame", "EveryoneOnSameTeam"),
            cancel: get("LobbyGlobal", "Cancel"),
        }
    }

    /// A percentage in the lobby's words (`TransferPercent`).
    pub fn percent(&self, pct: u8) -> String {
        ee_won_lobby::lobbystrings::fill(&self.transfer_percent, &[&pct.to_string()])
    }

    /// A slot's or an observer's occupant as the slot list names it.
    fn slot_label(&self, kind: &SlotKind) -> String {
        match kind {
            SlotKind::Open => self.slot_open.clone(),
            SlotKind::Closed => self.slot_closed.clone(),
            SlotKind::Computer => self.slot_computer.clone(),
            SlotKind::Human { name, .. } => name.clone(),
        }
    }

    fn observer_label(&self, kind: &ObserverKind) -> String {
        match kind {
            ObserverKind::Open => self.observe.clone(),
            ObserverKind::Closed => self.slot_closed.clone(),
            ObserverKind::Human { name, .. } => name.clone(),
        }
    }
}

/// A chat line of the lobby's (`ChatCtrl`'s markup) as plain text: `<l1>` is `name`, the colour and font marks
/// (`<cN>`, `<fN>`) go.
pub fn chat_text(markup: &str, name: &str) -> String {
    let mut out = String::with_capacity(markup.len() + name.len());
    let mut rest = markup;
    while let Some(start) = rest.find('<') {
        out.push_str(&rest[..start]);
        let tail = &rest[start..];
        // a mark: `<`, its kind (an ASCII letter), digits, `>`
        let kind = tail.as_bytes().get(1).copied();
        let digits = tail.get(2..).map_or(0, |d| d.bytes().take_while(u8::is_ascii_digit).count());
        let closed = digits > 0 && tail.as_bytes().get(2 + digits) == Some(&b'>');
        match kind {
            Some(b'c' | b'f') if closed => rest = &tail[3 + digits..],
            Some(b'l') if closed && digits == 1 && tail.as_bytes()[2] == b'1' => {
                out.push_str(name);
                rest = &tail[3 + digits..];
            }
            _ => {
                out.push('<');
                rest = &tail[1..];
            }
        }
    }
    out.push_str(rest);
    out
}

/// Kind of occupant in a player slot (`EELobbyPlayerSlot` option 0: open, computer, closed; or a client).
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub enum SlotKind {
    #[default]
    Open,
    Closed,
    Computer,
    Human {
        player_id: u16,
        name: String,
        ping_ms: u16,
        is_host: bool,
        is_local: bool,
    },
}

impl SlotKind {
    pub fn is_human(&self) -> bool {
        matches!(self, SlotKind::Human { .. })
    }

    pub fn is_active_player(&self) -> bool {
        matches!(self, SlotKind::Human { .. } | SlotKind::Computer)
    }

    pub fn is_host(&self) -> bool {
        matches!(self, SlotKind::Human { is_host: true, .. })
    }

    pub fn is_local(&self) -> bool {
        matches!(self, SlotKind::Human { is_local: true, .. })
    }

    pub fn human_id(&self) -> Option<u16> {
        match self {
            SlotKind::Human { player_id, .. } => Some(*player_id),
            _ => None,
        }
    }

    /// Next non-human slot kind when the host cycles an empty or computer slot (`UserNameCombo`'s order).
    pub fn next_non_human(&self) -> SlotKind {
        match self {
            SlotKind::Open => SlotKind::Computer,
            SlotKind::Computer => SlotKind::Closed,
            SlotKind::Closed => SlotKind::Open,
            SlotKind::Human { .. } => self.clone(),
        }
    }
}

/// Team assignment for a player slot (`-`, `1..=8`, or `?`).
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum TeamChoice {
    #[default]
    None,
    Numbered(u8),
    Random,
}

impl TeamChoice {
    pub fn label(self) -> String {
        match self {
            TeamChoice::None => String::from("-"),
            TeamChoice::Numbered(n) => n.to_string(),
            TeamChoice::Random => String::from("?"),
        }
    }

    pub fn next(self) -> Self {
        match self {
            TeamChoice::None => TeamChoice::Numbered(1),
            TeamChoice::Numbered(n) if n < 8 => TeamChoice::Numbered(n + 1),
            TeamChoice::Numbered(_) => TeamChoice::Random,
            TeamChoice::Random => TeamChoice::None,
        }
    }
}

/// One row of the 8-player staging matrix.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct PlayerSlot {
    pub slot_index: u8,
    pub kind: SlotKind,
    pub team: TeamChoice,
    /// the lobby's player colour (an index into [`Snapshot::colors`])
    pub color_idx: u8,
    pub ready: bool,
}

impl PlayerSlot {
    pub fn open(slot_index: u8) -> Self {
        PlayerSlot { slot_index, kind: SlotKind::Open, team: TeamChoice::None, color_idx: slot_index, ready: false }
    }
}

/// Occupant of one observer slot.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub enum ObserverKind {
    #[default]
    Open,
    Closed,
    Human {
        player_id: u16,
        name: String,
        ping_ms: u16,
        is_local: bool,
        ready: bool,
    },
}

impl ObserverKind {
    pub fn next_non_human(&self) -> Self {
        match self {
            ObserverKind::Open => ObserverKind::Closed,
            ObserverKind::Closed => ObserverKind::Open,
            ObserverKind::Human { .. } => self.clone(),
        }
    }
}

/// One observer slot below the 8 player slots.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct ObserverSlot {
    pub slot_index: u8,
    pub kind: ObserverKind,
}

impl ObserverSlot {
    pub fn open(slot_index: u8) -> Self {
        ObserverSlot { slot_index, kind: ObserverKind::Open }
    }
}

/// Multiplayer game type (option 0; `GameOptionsCtrl.GameType1..3`'s order).
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum GameMode {
    #[default]
    RandomMap,
    SavedGame,
    Scenario,
}

impl GameMode {
    pub const fn index(self) -> usize {
        match self {
            GameMode::RandomMap => 0,
            GameMode::SavedGame => 1,
            GameMode::Scenario => 2,
        }
    }

    pub const fn from_index(idx: usize) -> Self {
        match idx {
            1 => GameMode::SavedGame,
            2 => GameMode::Scenario,
            _ => GameMode::RandomMap,
        }
    }
}

/// The game's options (`EELobbyGame`'s 16 options: the ones the room shows), each list option as its value.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct GameSettings {
    pub game_name: String,
    pub game_mode: GameMode,
    pub selected_file: Option<String>,
    pub map_type_idx: usize,
    pub map_size_idx: usize,
    pub starting_epoch_idx: usize,
    pub ending_epoch_idx: usize,
    pub resources_idx: usize,
    pub variant_idx: usize,
    pub difficulty_idx: usize,
    pub game_speed_idx: usize,
    /// option 9, a number
    pub unit_limit: u32,
    pub reveal_map: bool,
    pub lock_teams: bool,
    pub lock_speed: bool,
    pub custom_civs_allowed: bool,
}

impl Default for GameSettings {
    fn default() -> Self {
        GameSettings {
            game_name: String::new(),
            game_mode: GameMode::RandomMap,
            selected_file: None,
            map_type_idx: 0,
            map_size_idx: 2,
            starting_epoch_idx: 0,
            ending_epoch_idx: 13,
            resources_idx: 1,
            variant_idx: 0,
            difficulty_idx: 1,
            game_speed_idx: 1,
            unit_limit: 0,
            reveal_map: false,
            lock_teams: false,
            lock_speed: false,
            custom_civs_allowed: true,
        }
    }
}

/// Transfer state for one remote player (`eexfer.rs` parity).
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum TransferStatus {
    #[default]
    Waiting,
    Transferring,
    Complete,
    Failed,
}

impl TransferStatus {
    pub const fn color(self) -> Color {
        match self {
            TransferStatus::Waiting => MUTED_TEXT,
            TransferStatus::Transferring => STATUS_WARN_COLOR,
            TransferStatus::Complete => STATUS_GOOD_COLOR,
            TransferStatus::Failed => STATUS_BAD_COLOR,
        }
    }
}

/// Per-player file transfer progress record.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct PlayerTransfer {
    pub player_id: u16,
    pub player_name: String,
    pub percent: u8,
    pub status: TransferStatus,
}

/// Active scenario/map/save file transfer state (`EELobbyFileTransfer`).
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct FileTransferState {
    pub file_name: String,
    pub file_size_bytes: u64,
    pub checksum: u32,
    pub players: Vec<PlayerTransfer>,
}

impl FileTransferState {
    pub fn all_complete(&self) -> bool {
        self.players.iter().all(|p| p.status == TransferStatus::Complete && p.percent >= 100)
    }

    pub fn completed_count(&self) -> usize {
        self.players.iter().filter(|p| p.status == TransferStatus::Complete && p.percent >= 100).count()
    }

    pub fn overall_percent(&self) -> u8 {
        if self.players.is_empty() {
            return 100;
        }
        let sum: u32 = self.players.iter().map(|p| u32::from(p.percent.min(100))).sum();
        (sum / (self.players.len() as u32)) as u8
    }

    pub fn player_complete(&self, player_id: u16) -> bool {
        self.players
            .iter()
            .find(|p| p.player_id == player_id)
            .is_none_or(|p| p.status == TransferStatus::Complete && p.percent >= 100)
    }

    /// This player's percentage (100 when it has no transfer).
    pub fn player_percent(&self, player_id: u16) -> u8 {
        self.players.iter().find(|p| p.player_id == player_id).map_or(100, |p| p.percent.min(100))
    }
}

/// One entry in the staging room chat log.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct ChatEntry {
    pub sender: String,
    pub text: String,
    pub is_system: bool,
}

/// Why the Host's Launch button is currently blocked, if at all.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum LaunchBlockReason {
    NotHost,
    NotEnoughPlayers,
    PlayersNotReady,
    TransfersIncomplete,
    AllSameTeam,
}

/// Host abstraction for reading staging room state without live sockets or `ee_won_gui`.
pub trait WonStagingHost {
    /// The lobby's texts (the installed language's).
    fn texts(&mut self) -> Texts;
    /// The random map types' names (the game's generators, as the old GUI's map type combo lists them): the map
    /// type option is an index into them.
    fn map_types(&mut self) -> Vec<String>;
    /// The lobby's player colours (red, green, blue): a slot's colour is an index into them.
    fn colors(&mut self) -> Vec<[u8; 3]>;
    fn local_player_id(&mut self) -> u16;
    fn local_player_name(&mut self) -> String;
    fn is_host(&mut self) -> bool;
    fn slots(&mut self) -> Vec<PlayerSlot>;
    /// The observers (none: the lobby has no observer slots, and the room shows none).
    fn observers(&mut self) -> Vec<ObserverSlot>;
    fn settings(&mut self) -> GameSettings;
    fn file_transfer(&mut self) -> Option<FileTransferState>;
    fn chat_log(&mut self) -> Vec<ChatEntry>;
    fn status_banner(&mut self) -> String;
}

/// Immutable snapshot of the staging room read on the UI thread.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Snapshot {
    pub texts: Texts,
    pub map_types: Vec<String>,
    pub colors: Vec<[u8; 3]>,
    pub local_player_id: u16,
    pub local_player_name: String,
    pub is_host: bool,
    pub slots: Vec<PlayerSlot>,
    pub observers: Vec<ObserverSlot>,
    pub settings: GameSettings,
    pub file_transfer: Option<FileTransferState>,
    pub chat: Vec<ChatEntry>,
    pub status_banner: String,
    pub countdown_secs: Option<u8>,
}

impl Default for Snapshot {
    fn default() -> Self {
        Snapshot {
            texts: Texts::default(),
            map_types: Vec::new(),
            colors: Vec::new(),
            local_player_id: 1,
            local_player_name: String::new(),
            is_host: true,
            slots: (0..MAX_PLAYER_SLOTS as u8).map(PlayerSlot::open).collect(),
            observers: Vec::new(),
            settings: GameSettings::default(),
            file_transfer: None,
            chat: Vec::new(),
            status_banner: String::new(),
            countdown_secs: None,
        }
    }
}

/// The `idx`th entry of `list` (empty past its end).
fn entry(list: &[String], idx: usize) -> &str {
    list.get(idx).map_or("", String::as_str)
}

impl Snapshot {
    /// Builds a [`Snapshot`] by querying `host`.
    pub fn read(host: &mut impl WonStagingHost) -> Snapshot {
        let mut slots = host.slots();
        while slots.len() < MAX_PLAYER_SLOTS {
            slots.push(PlayerSlot::open(slots.len() as u8));
        }
        slots.truncate(MAX_PLAYER_SLOTS);

        let mut observers = host.observers();
        observers.truncate(MAX_OBSERVER_SLOTS);

        Snapshot {
            texts: host.texts(),
            map_types: host.map_types(),
            colors: host.colors(),
            local_player_id: host.local_player_id(),
            local_player_name: host.local_player_name(),
            is_host: host.is_host(),
            slots,
            observers,
            settings: host.settings(),
            file_transfer: host.file_transfer(),
            chat: host.chat_log(),
            status_banner: host.status_banner(),
            countdown_secs: None,
        }
    }

    /// The number of player colours (at least one).
    pub fn color_count(&self) -> u8 {
        u8::try_from(self.colors.len()).unwrap_or(u8::MAX).max(1)
    }

    /// Player colour `idx` (grey when the lobby has none).
    pub fn color(&self, idx: u8) -> Color {
        self.colors.get(idx as usize).map_or(MUTED_TEXT, |&[r, g, b]| Color::from_rgb8(r, g, b))
    }

    pub fn map_type_label(&self) -> &str {
        entry(&self.map_types, self.settings.map_type_idx)
    }

    pub fn map_size_label(&self) -> &str {
        entry(&self.texts.map_sizes, self.settings.map_size_idx)
    }

    pub fn game_type_label(&self) -> &str {
        entry(&self.texts.game_types, self.settings.game_mode.index())
    }

    /// Whether the local player is currently marked ready.
    pub fn local_is_ready(&self) -> bool {
        if self.is_host {
            return true;
        }
        for s in &self.slots {
            if s.kind.is_local() {
                return s.ready;
            }
        }
        for o in &self.observers {
            if let ObserverKind::Human { is_local: true, ready, .. } = o.kind {
                return ready;
            }
        }
        false
    }

    /// Whether the local client is allowed to toggle Ready (`EELobbyGame::CanReadyHook`).
    pub fn local_can_ready(&self) -> bool {
        if self.is_host {
            return false;
        }
        self.file_transfer.as_ref().is_none_or(|ft| ft.player_complete(self.local_player_id))
    }

    /// Counts `(ready_humans, total_humans)` across player and observer slots.
    pub fn human_ready_counts(&self) -> (usize, usize) {
        let mut ready = 0usize;
        let mut total = 0usize;
        for s in &self.slots {
            if let SlotKind::Human { is_host, .. } = s.kind {
                total += 1;
                if is_host || s.ready {
                    ready += 1;
                }
            }
        }
        for o in &self.observers {
            if let ObserverKind::Human { ready: r, .. } = o.kind {
                total += 1;
                if r {
                    ready += 1;
                }
            }
        }
        (ready, total)
    }

    /// Number of active playing slots (human players + computer AI).
    pub fn active_player_count(&self) -> usize {
        self.slots.iter().filter(|s| s.kind.is_active_player()).count()
    }

    /// Whether all file transfers (if any) have completed.
    pub fn all_transfers_complete(&self) -> bool {
        self.file_transfer.as_ref().is_none_or(FileTransferState::all_complete)
    }

    /// Whether every active player is on the same numbered team (`TryStartGameHook` check).
    pub fn all_on_same_numbered_team(&self) -> bool {
        let mut first: Option<u8> = None;
        let mut count = 0usize;
        for s in &self.slots {
            if s.kind.is_active_player() {
                count += 1;
                match s.team {
                    TeamChoice::Numbered(t) => match first {
                        None => first = Some(t),
                        Some(prev) if prev != t => return false,
                        Some(_) => {}
                    },
                    TeamChoice::None | TeamChoice::Random => return false,
                }
            }
        }
        count >= 2 && first.is_some()
    }

    /// Checks whether the host can launch the game, returning `Err(reason)` if blocked.
    pub fn launch_readiness(&self) -> Result<(), LaunchBlockReason> {
        if !self.is_host {
            return Err(LaunchBlockReason::NotHost);
        }
        if self.active_player_count() < 2 {
            return Err(LaunchBlockReason::NotEnoughPlayers);
        }
        if !self.all_transfers_complete() {
            return Err(LaunchBlockReason::TransfersIncomplete);
        }
        let (ready, total) = self.human_ready_counts();
        if total == 0 || ready < total {
            return Err(LaunchBlockReason::PlayersNotReady);
        }
        if self.all_on_same_numbered_team() {
            return Err(LaunchBlockReason::AllSameTeam);
        }
        Ok(())
    }

    /// Returns `true` if all launch preconditions are satisfied.
    pub fn can_launch(&self) -> bool {
        self.launch_readiness().is_ok()
    }
}

/// Messages produced by staging room widgets and timers.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Message {
    // Player & observer slot controls
    CycleSlotKind(usize),
    SetSlotKind(usize, SlotKind),
    CycleSlotTeam(usize),
    SetSlotTeam(usize, TeamChoice),
    CycleSlotColor(usize),
    SetSlotColor(usize, u8),
    KickPlayer(u16),
    BanPlayer(u16),
    CycleObserverKind(usize),
    // Game settings (Host-only)
    GameModeSelected(usize),
    RequestLoadFile,
    MapTypeSelected(usize),
    MapSizeSelected(usize),
    StartEpochSelected(usize),
    EndEpochSelected(usize),
    ResourcesSelected(usize),
    VariantSelected(usize),
    DifficultySelected(usize),
    GameSpeedSelected(usize),
    ToggleRevealMap,
    ToggleLockTeams,
    ToggleLockSpeed,
    ToggleCustomCivs,
    // File transfer progress update
    UpdateTransferProgress { player_id: u16, percent: u8, status: TransferStatus },
    // Chat
    ChatInputChanged(String),
    SendChat,
    // Ready, countdown & launch
    ToggleReady,
    LaunchGame,
    CancelCountdown,
    TickCountdown,
    LeaveGame,
}

/// Actions dispatched from the graphics thread back to the UI thread / `ee_won_lobby`.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Action {
    SetSlotKind { slot: usize, kind: SlotKind },
    SetSlotTeam { slot: usize, team: TeamChoice },
    SetSlotColor { slot: usize, color_idx: u8 },
    KickPlayer { player_id: u16, ban: bool },
    SetObserverKind { slot: usize, kind: ObserverKind },
    SetGameMode(GameMode),
    BrowseGameFile(GameMode),
    SetMapType(usize),
    SetMapSize(usize),
    SetEpochRange { start: usize, end: usize },
    SetResources(usize),
    SetVariant(usize),
    SetDifficulty(usize),
    SetGameSpeed(usize),
    SetFlag { name: &'static str, value: bool },
    SendChat(String),
    SetReady(bool),
    StartCountdown(u8),
    CancelCountdown,
    LaunchGame,
    LeaveGame,
}

/// Graphics assets for the Multiplayer Staging Room screen.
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
            background: theme::synthetic_background(64),
            panel: theme::synthetic_panel_skin(),
            gold_panel: theme::synthetic_gold_panel_skin(),
            button: theme::synthetic_gold_button_skin(),
            controls: theme::synthetic_control_skins(),
        }
    }

    pub fn load() -> Result<Assets, String> {
        let background = theme::tiled_background("bkg_caesar_battle", 4, 3)?;
        let panel = theme::load_panel_skin()?;
        let gold_panel = theme::load_gold_panel_skin()?;
        let button = theme::load_gold_button_skin()?;
        let controls = theme::load_control_skins()?;
        Ok(Assets { background, panel, gold_panel, button, controls })
    }
}

/// Interactive state of the Multiplayer Staging Room screen on the graphics thread.
pub struct WonStagingScreen {
    assets: Assets,
    snapshot: Snapshot,
    chat_input: String,
}

impl WonStagingScreen {
    pub fn new(assets: Assets, snapshot: Snapshot) -> Self {
        WonStagingScreen { assets, snapshot, chat_input: String::new() }
    }

    /// Replaces the snapshot on (re)open.
    pub fn set_snapshot(&mut self, snapshot: Snapshot) {
        self.snapshot = snapshot;
        self.chat_input.clear();
    }

    /// Live refresh from the UI thread: preserves local chat draft and active countdown if still valid.
    pub fn refresh_snapshot(&mut self, mut snapshot: Snapshot) {
        if let Some(secs) = self.snapshot.countdown_secs {
            if snapshot.can_launch() {
                snapshot.countdown_secs = Some(secs);
            }
        }
        self.snapshot = snapshot;
    }

    pub fn snapshot(&self) -> &Snapshot {
        &self.snapshot
    }

    pub fn chat_input(&self) -> &str {
        &self.chat_input
    }

    fn push_system_chat(&mut self, msg: impl Into<String>) {
        self.snapshot.chat.push(ChatEntry { sender: String::new(), text: msg.into(), is_system: true });
    }

    fn cancel_countdown_if_active(&mut self, actions: &mut Vec<Action>) {
        if self.snapshot.countdown_secs.take().is_some() {
            actions.push(Action::CancelCountdown);
        }
    }

    fn can_edit_slot(&self, slot_idx: usize) -> bool {
        let Some(slot) = self.snapshot.slots.get(slot_idx) else { return false };
        if self.snapshot.is_host {
            slot.kind.is_active_player()
        } else {
            slot.kind.is_local()
        }
    }

    /// Assigns `target_color` to `slot_idx`, swapping with any other active slot holding that color
    /// so all active slots maintain distinct colors.
    fn assign_unique_color(&mut self, slot_idx: usize, target_color: u8) -> Vec<Action> {
        let color = target_color % self.snapshot.color_count();
        let old_color = self.snapshot.slots[slot_idx].color_idx;
        if old_color == color {
            return Vec::new();
        }
        let conflict = self
            .snapshot
            .slots
            .iter()
            .enumerate()
            .find(|(i, s)| *i != slot_idx && s.kind.is_active_player() && s.color_idx == color)
            .map(|(i, _)| i);

        self.snapshot.slots[slot_idx].color_idx = color;
        let mut actions = vec![Action::SetSlotColor { slot: slot_idx, color_idx: color }];
        if let Some(other) = conflict {
            self.snapshot.slots[other].color_idx = old_color;
            actions.push(Action::SetSlotColor { slot: other, color_idx: old_color });
        }
        actions
    }

    /// Picks the next color for `slot_idx`, preferring an unused color and swapping if all are taken.
    fn next_unique_color(&self, slot_idx: usize) -> u8 {
        let n = self.snapshot.color_count();
        let current = self.snapshot.slots[slot_idx].color_idx % n;
        for step in 1..=n {
            let candidate = ((u16::from(current) + u16::from(step)) % u16::from(n)) as u8;
            let taken = self
                .snapshot
                .slots
                .iter()
                .enumerate()
                .any(|(i, s)| i != slot_idx && s.kind.is_active_player() && s.color_idx == candidate);
            if !taken {
                return candidate;
            }
        }
        ((u16::from(current) + 1) % u16::from(n)) as u8
    }

    /// Ensures a newly activated AI slot has a distinct color from existing active slots.
    fn ensure_distinct_color_for(&mut self, slot_idx: usize) {
        let color = self.snapshot.slots[slot_idx].color_idx;
        let taken = self
            .snapshot
            .slots
            .iter()
            .enumerate()
            .any(|(i, s)| i != slot_idx && s.kind.is_active_player() && s.color_idx == color);
        if taken {
            self.snapshot.slots[slot_idx].color_idx = self.next_unique_color(slot_idx);
        }
    }

    /// A host-only setting changed to `idx` of a list of `len` entries: the countdown cancelled and `apply` run;
    /// nothing for a client or an index past the list.
    fn set_option(&mut self, idx: usize, len: usize, apply: impl FnOnce(&mut GameSettings) -> Action) -> Vec<Action> {
        if !self.snapshot.is_host || idx >= len {
            return Vec::new();
        }
        let mut actions = Vec::new();
        self.cancel_countdown_if_active(&mut actions);
        actions.push(apply(&mut self.snapshot.settings));
        actions
    }

    /// Processes a widget [`Message`], mutating local UI state and returning any [`Action`]s.
    pub fn update(&mut self, msg: Message) -> Vec<Action> {
        let texts = &self.snapshot.texts;
        let (sizes, epochs, resources, variants, difficulties, speeds, map_types) = (
            texts.map_sizes.len(),
            texts.epochs.len(),
            texts.resources.len(),
            texts.variants.len(),
            texts.difficulties.len(),
            texts.speeds.len(),
            self.snapshot.map_types.len(),
        );
        match msg {
            Message::CycleSlotKind(idx) => {
                if !self.snapshot.is_host {
                    return Vec::new();
                }
                let Some(slot) = self.snapshot.slots.get(idx) else { return Vec::new() };
                if slot.kind.is_human() {
                    return Vec::new();
                }
                let next = slot.kind.next_non_human();
                self.update(Message::SetSlotKind(idx, next))
            }
            Message::SetSlotKind(idx, kind) => {
                if !self.snapshot.is_host {
                    return Vec::new();
                }
                let Some(slot) = self.snapshot.slots.get(idx) else { return Vec::new() };
                if slot.kind.is_host() || slot.kind == kind {
                    return Vec::new();
                }
                let mut actions = Vec::new();
                self.cancel_countdown_if_active(&mut actions);
                let activating = kind == SlotKind::Computer;
                self.snapshot.slots[idx].kind = kind.clone();
                if activating {
                    self.ensure_distinct_color_for(idx);
                }
                if !kind.is_human() {
                    self.snapshot.slots[idx].ready = false;
                }
                actions.push(Action::SetSlotKind { slot: idx, kind });
                actions
            }
            Message::CycleSlotTeam(idx) => {
                if !self.can_edit_slot(idx) {
                    return Vec::new();
                }
                if self.snapshot.settings.lock_teams && !self.snapshot.is_host {
                    return Vec::new();
                }
                let next = self.snapshot.slots[idx].team.next();
                self.update(Message::SetSlotTeam(idx, next))
            }
            Message::SetSlotTeam(idx, team) => {
                if !self.can_edit_slot(idx) {
                    return Vec::new();
                }
                if self.snapshot.settings.lock_teams && !self.snapshot.is_host {
                    return Vec::new();
                }
                let mut actions = Vec::new();
                self.cancel_countdown_if_active(&mut actions);
                self.snapshot.slots[idx].team = team;
                actions.push(Action::SetSlotTeam { slot: idx, team });
                actions
            }
            Message::CycleSlotColor(idx) => {
                if !self.can_edit_slot(idx) {
                    return Vec::new();
                }
                let next = self.next_unique_color(idx);
                self.assign_unique_color(idx, next)
            }
            Message::SetSlotColor(idx, color_idx) => {
                if !self.can_edit_slot(idx) {
                    return Vec::new();
                }
                self.assign_unique_color(idx, color_idx)
            }
            Message::KickPlayer(player_id) => self.remove_human_player(player_id, false),
            Message::BanPlayer(player_id) => self.remove_human_player(player_id, true),
            Message::CycleObserverKind(idx) => {
                if !self.snapshot.is_host {
                    return Vec::new();
                }
                let Some(obs) = self.snapshot.observers.get_mut(idx) else { return Vec::new() };
                if matches!(obs.kind, ObserverKind::Human { .. }) {
                    return Vec::new();
                }
                let next = obs.kind.next_non_human();
                obs.kind = next.clone();
                vec![Action::SetObserverKind { slot: idx, kind: next }]
            }
            Message::GameModeSelected(idx) => {
                if !self.snapshot.is_host || idx >= self.snapshot.texts.game_types.len() {
                    return Vec::new();
                }
                let mode = GameMode::from_index(idx);
                if self.snapshot.settings.game_mode == mode {
                    return Vec::new();
                }
                let mut actions = Vec::new();
                self.cancel_countdown_if_active(&mut actions);
                self.snapshot.settings.game_mode = mode;
                if mode == GameMode::RandomMap {
                    self.snapshot.settings.selected_file = None;
                    self.snapshot.file_transfer = None;
                }
                actions.push(Action::SetGameMode(mode));
                actions
            }
            Message::RequestLoadFile => {
                if !self.snapshot.is_host || self.snapshot.settings.game_mode == GameMode::RandomMap {
                    return Vec::new();
                }
                vec![Action::BrowseGameFile(self.snapshot.settings.game_mode)]
            }
            Message::MapTypeSelected(idx) => self.set_option(idx, map_types, |s| {
                s.map_type_idx = idx;
                Action::SetMapType(idx)
            }),
            Message::MapSizeSelected(idx) => self.set_option(idx, sizes, |s| {
                s.map_size_idx = idx;
                Action::SetMapSize(idx)
            }),
            Message::StartEpochSelected(idx) => self.set_option(idx, epochs, |s| {
                s.starting_epoch_idx = idx;
                s.ending_epoch_idx = s.ending_epoch_idx.max(idx);
                Action::SetEpochRange { start: idx, end: s.ending_epoch_idx }
            }),
            Message::EndEpochSelected(idx) => self.set_option(idx, epochs, |s| {
                s.ending_epoch_idx = idx;
                s.starting_epoch_idx = s.starting_epoch_idx.min(idx);
                Action::SetEpochRange { start: s.starting_epoch_idx, end: idx }
            }),
            Message::ResourcesSelected(idx) => self.set_option(idx, resources, |s| {
                s.resources_idx = idx;
                Action::SetResources(idx)
            }),
            Message::VariantSelected(idx) => self.set_option(idx, variants, |s| {
                s.variant_idx = idx;
                Action::SetVariant(idx)
            }),
            Message::DifficultySelected(idx) => self.set_option(idx, difficulties, |s| {
                s.difficulty_idx = idx;
                Action::SetDifficulty(idx)
            }),
            Message::GameSpeedSelected(idx) => self.set_option(idx, speeds, |s| {
                s.game_speed_idx = idx;
                Action::SetGameSpeed(idx)
            }),
            Message::ToggleRevealMap => self.toggle_flag("reveal_map", |s| &mut s.reveal_map),
            Message::ToggleLockTeams => self.toggle_flag("lock_teams", |s| &mut s.lock_teams),
            Message::ToggleLockSpeed => self.toggle_flag("lock_speed", |s| &mut s.lock_speed),
            Message::ToggleCustomCivs => self.toggle_flag("custom_civs_allowed", |s| &mut s.custom_civs_allowed),
            Message::UpdateTransferProgress { player_id, percent, status } => {
                if let Some(ft) = self.snapshot.file_transfer.as_mut() {
                    if let Some(p) = ft.players.iter_mut().find(|p| p.player_id == player_id) {
                        p.percent = percent.min(100);
                        p.status = status;
                    }
                }
                Vec::new()
            }
            Message::ChatInputChanged(text) => {
                self.chat_input = text;
                Vec::new()
            }
            Message::SendChat => {
                let trimmed = self.chat_input.trim().to_owned();
                if trimmed.is_empty() {
                    return Vec::new();
                }
                self.chat_input.clear();
                let sender = self.snapshot.local_player_name.clone();
                self.snapshot.chat.push(ChatEntry { sender, text: trimmed.clone(), is_system: false });
                vec![Action::SendChat(trimmed)]
            }
            Message::ToggleReady => {
                if !self.snapshot.local_can_ready() {
                    return Vec::new();
                }
                let next = !self.snapshot.local_is_ready();
                let mut changed = false;
                for slot in &mut self.snapshot.slots {
                    if slot.kind.is_local() {
                        slot.ready = next;
                        changed = true;
                        break;
                    }
                }
                if !changed {
                    for obs in &mut self.snapshot.observers {
                        if let ObserverKind::Human { is_local: true, ready, .. } = &mut obs.kind {
                            *ready = next;
                            changed = true;
                            break;
                        }
                    }
                }
                if !changed {
                    return Vec::new();
                }
                vec![Action::SetReady(next)]
            }
            Message::LaunchGame => {
                if !self.snapshot.can_launch() || self.snapshot.countdown_secs.is_some() {
                    return Vec::new();
                }
                self.snapshot.countdown_secs = Some(LAUNCH_COUNTDOWN_SECS);
                vec![Action::StartCountdown(LAUNCH_COUNTDOWN_SECS)]
            }
            Message::CancelCountdown => {
                if !self.snapshot.is_host {
                    return Vec::new();
                }
                let mut actions = Vec::new();
                self.cancel_countdown_if_active(&mut actions);
                actions
            }
            Message::TickCountdown => {
                let Some(secs) = self.snapshot.countdown_secs else { return Vec::new() };
                if !self.snapshot.can_launch() {
                    let mut actions = Vec::new();
                    self.cancel_countdown_if_active(&mut actions);
                    return actions;
                }
                if secs <= 1 {
                    self.snapshot.countdown_secs = None;
                    vec![Action::LaunchGame]
                } else {
                    self.snapshot.countdown_secs = Some(secs - 1);
                    Vec::new()
                }
            }
            Message::LeaveGame => {
                self.snapshot.countdown_secs = None;
                vec![Action::LeaveGame]
            }
        }
    }

    fn toggle_flag(&mut self, name: &'static str, field: impl FnOnce(&mut GameSettings) -> &mut bool) -> Vec<Action> {
        if !self.snapshot.is_host {
            return Vec::new();
        }
        let mut actions = Vec::new();
        self.cancel_countdown_if_active(&mut actions);
        let flag = field(&mut self.snapshot.settings);
        *flag = !*flag;
        actions.push(Action::SetFlag { name, value: *flag });
        actions
    }

    /// The host removes player `player_id` (a kick, or a ban): its slot opens, its transfer goes, and the chat says
    /// so in the lobby's words (`ChatCtrl.PlayerKicked` / `.PlayerBanned`).
    fn remove_human_player(&mut self, player_id: u16, ban: bool) -> Vec<Action> {
        if !self.snapshot.is_host {
            return Vec::new();
        }
        let mut removed = None;
        for slot in &mut self.snapshot.slots {
            if let SlotKind::Human { player_id: pid, name, is_host: false, .. } = &slot.kind {
                if *pid == player_id {
                    removed = Some(name.clone());
                    slot.kind = SlotKind::Open;
                    slot.ready = false;
                    break;
                }
            }
        }
        if removed.is_none() {
            for obs in &mut self.snapshot.observers {
                if let ObserverKind::Human { player_id: pid, name, .. } = &obs.kind {
                    if *pid == player_id {
                        removed = Some(name.clone());
                        obs.kind = ObserverKind::Open;
                        break;
                    }
                }
            }
        }
        let Some(name) = removed else { return Vec::new() };
        let mut actions = Vec::new();
        self.cancel_countdown_if_active(&mut actions);
        if let Some(ft) = self.snapshot.file_transfer.as_mut() {
            ft.players.retain(|p| p.player_id != player_id);
        }
        let markup = if ban { &self.snapshot.texts.player_banned } else { &self.snapshot.texts.player_kicked };
        let line = chat_text(markup, &name);
        self.push_system_chat(line);
        actions.push(Action::KickPlayer { player_id, ban });
        actions
    }

    /// Builds the iced view tree for the staging room at logical `size`.
    pub fn view<R: UiRenderer + 'static>(&self, size: Size) -> Element<'_, Message, R> {
        let (sx, sy) = (size.width / DESIGN.width, size.height / DESIGN.height);
        let font_bold = theme::sans(iced_core::font::Weight::Bold);
        let font_norm = theme::sans(iced_core::font::Weight::Normal);

        let bg: Element<'_, Message, R> = image(self.assets.background.clone())
            .width(Length::Fill)
            .height(Length::Fill)
            .content_fit(iced_core::ContentFit::Fill)
            .into();

        let mut layers: Vec<Element<'_, Message, R>> = vec![bg];

        // 1. Header bar
        let hdr_rect = theme::scale_rect(RECT_HEADER, size);
        layers.push(place_rect(SkinnedPanel::new(self.assets.gold_panel.clone(), 0.80, false, sx, sy), hdr_rect));
        let t = &self.snapshot.texts;
        let status_text = if let Some(secs) = self.snapshot.countdown_secs {
            secs.to_string()
        } else {
            self.snapshot.status_banner.clone()
        };
        let status_color = if self.snapshot.countdown_secs.is_some() { STATUS_WARN_COLOR } else { SUBHEADER_COLOR };
        let header_row = row![
            text(self.snapshot.settings.game_name.clone())
                .size((20.0 * sy).max(11.0))
                .font(font_bold)
                .color(TITLE_GOLD),
            Space::new().width(Length::Fill),
            text(status_text).size((13.0 * sy).max(9.0)).font(font_bold).color(status_color),
        ]
        .align_y(alignment::Vertical::Center)
        .padding([0.0, 16.0 * sx]);
        layers.push(place_rect(
            container(header_row).width(Length::Fill).height(Length::Fill).align_y(alignment::Vertical::Center),
            hdr_rect,
        ));

        // 2. Optional Scenario / Map File Transfer Banner
        if let Some(ft) = &self.snapshot.file_transfer {
            let xfer_rect = theme::scale_rect(RECT_TRANSFER_BANNER, size);
            layers.push(place_rect(SkinnedPanel::new(self.assets.panel.clone(), 0.82, false, sx, sy), xfer_rect));
            let xfer_content = self.view_transfer_panel(ft, sx, sy, font_bold, font_norm);
            layers.push(place_rect(
                container(xfer_content).padding([6.0 * sy, 12.0 * sx]).width(Length::Fill).height(Length::Fill),
                xfer_rect,
            ));
        }

        // 3. 8-Player + Observer Slot Matrix
        let slots_rect = theme::scale_rect(
            if self.snapshot.file_transfer.is_some() { RECT_SLOTS_WITH_XFER } else { RECT_SLOTS_FULL },
            size,
        );
        layers.push(place_rect(SkinnedPanel::new(self.assets.panel.clone(), 0.80, true, sx, sy), slots_rect));
        let slots_content = self.view_slot_matrix(sx, sy, font_bold, font_norm);
        layers.push(place_rect(
            container(slots_content).padding([8.0 * sy, 12.0 * sx]).width(Length::Fill).height(Length::Fill),
            slots_rect,
        ));

        // 4. Staging Chat Panel
        let chat_rect = theme::scale_rect(RECT_CHAT, size);
        layers.push(place_rect(SkinnedPanel::new(self.assets.panel.clone(), 0.78, false, sx, sy), chat_rect));
        let chat_content = self.view_chat_panel(sx, sy, font_bold, font_norm);
        layers.push(place_rect(
            container(chat_content).padding([8.0 * sy, 12.0 * sx]).width(Length::Fill).height(Length::Fill),
            chat_rect,
        ));

        // 5. Full EE Multiplayer Game Settings Panel
        let settings_rect = theme::scale_rect(RECT_SETTINGS, size);
        layers.push(place_rect(SkinnedPanel::new(self.assets.panel.clone(), 0.82, false, sx, sy), settings_rect));
        let settings_content = self.view_settings_panel(sx, sy, font_bold, font_norm);
        layers.push(place_rect(
            container(settings_content).padding([10.0 * sy, 12.0 * sx]).width(Length::Fill).height(Length::Fill),
            settings_rect,
        ));

        // 6. Bottom Action Bar
        let bar_rect = theme::scale_rect(RECT_BOTTOM_BAR, size);
        let btn_skin = scaled_button_skin(&self.assets.button, sy);
        let btn_w = 230.0 * sx;
        let btn_h = bar_rect.height;

        let primary_btn: Element<'_, Message, R> = if self.snapshot.is_host {
            if let Some(secs) = self.snapshot.countdown_secs {
                SkinnedButton::new(btn_skin.clone(), "ws_cancel_launch", format!("{} ({secs})", t.cancel))
                    .on_press(Message::CancelCountdown)
                    .into()
            } else {
                let mut b = SkinnedButton::new(btn_skin.clone(), "ws_launch", t.start_game.clone());
                if self.snapshot.can_launch() {
                    b = b.on_press(Message::LaunchGame);
                }
                b.into()
            }
        } else {
            let label = if self.snapshot.local_is_ready() { &t.not_ready } else { &t.ready };
            let mut b = SkinnedButton::new(btn_skin.clone(), "ws_ready", label.clone());
            if self.snapshot.local_can_ready() {
                b = b.on_press(Message::ToggleReady);
            }
            b.into()
        };

        // the host's leaving ends the game for all (`GameStagingCtrl.DissolveGame`)
        let leave_label = if self.snapshot.is_host { &t.dissolve_game } else { &t.leave_game };
        let leave_btn: Element<'_, Message, R> =
            SkinnedButton::new(btn_skin, "ws_leave", leave_label.clone()).on_press(Message::LeaveGame).into();

        let btn_row = row![
            Space::new().width(Length::Fill),
            container(primary_btn).width(Length::Fixed(btn_w)).height(Length::Fixed(btn_h)),
            Space::new().width(32.0 * sx),
            container(leave_btn).width(Length::Fixed(btn_w)).height(Length::Fixed(btn_h)),
            Space::new().width(Length::Fill),
        ]
        .width(Length::Fill)
        .height(Length::Fill);
        layers.push(place_rect(btn_row, bar_rect));

        Stack::with_children(layers).width(Length::Fill).height(Length::Fill).into()
    }

    fn view_transfer_panel<'a, R: UiRenderer + 'static>(
        &'a self,
        ft: &'a FileTransferState,
        sx: f32,
        sy: f32,
        font_bold: Font,
        font_norm: Font,
    ) -> Element<'a, Message, R> {
        let t = &self.snapshot.texts;
        let done = ft.completed_count();
        let total = ft.players.len();
        let banner_color = if ft.all_complete() { STATUS_GOOD_COLOR } else { STATUS_WARN_COLOR };
        let header = row![
            text(ft.file_name.clone()).size((12.0 * sy).max(9.0)).font(font_bold).color(TITLE_GOLD),
            Space::new().width(Length::Fill),
            text(format!("{done}/{total}  {}", t.percent(ft.overall_percent())))
                .size((11.0 * sy).max(9.0))
                .font(font_bold)
                .color(banner_color),
        ]
        .align_y(alignment::Vertical::Center);

        let mut rows = column![].spacing(3.0 * sy).width(Length::Fill);
        for p in &ft.players {
            let pct = p.percent.min(100);
            let fill_portion = u16::from(pct).max(1);
            let rem_portion = u16::from(100u8.saturating_sub(pct));
            let bar_color = p.status.color();
            let bar_inner: Element<'_, Message, R> = if pct == 0 {
                Space::new().width(Length::Fill).height(Length::Fill).into()
            } else if rem_portion == 0 {
                container(Space::new().width(Length::Fill).height(Length::Fill))
                    .width(Length::Fill)
                    .height(Length::Fill)
                    .style(move |_| container::Style { background: Some(bar_color.into()), ..Default::default() })
                    .into()
            } else {
                row![
                    container(Space::new().width(Length::Fill).height(Length::Fill))
                        .width(Length::FillPortion(fill_portion))
                        .height(Length::Fill)
                        .style(move |_| container::Style { background: Some(bar_color.into()), ..Default::default() }),
                    Space::new().width(Length::FillPortion(rem_portion)).height(Length::Fill),
                ]
                .width(Length::Fill)
                .height(Length::Fill)
                .into()
            };

            let progress_bar = container(bar_inner)
                .width(Length::FillPortion(4))
                .height(Length::Fixed(12.0 * sy))
                .style(|_| container::Style {
                    background: Some(PROGRESS_TRACK_BG.into()),
                    border: Border { color: theme::CONTROL_BORDER_COLOR, width: 1.0, radius: 0.0.into() },
                    ..Default::default()
                });

            rows = rows.push(
                row![
                    text(p.player_name.clone())
                        .size((11.0 * sy).max(9.0))
                        .font(font_norm)
                        .color(Color::WHITE)
                        .width(Length::Fixed(110.0 * sx)),
                    progress_bar,
                    Space::new().width(8.0 * sx),
                    text(t.percent(pct))
                        .size((11.0 * sy).max(9.0))
                        .font(font_bold)
                        .color(p.status.color())
                        .width(Length::Fixed(44.0 * sx)),
                ]
                .align_y(alignment::Vertical::Center),
            );
        }

        column![header, Space::new().height(4.0 * sy), scrollable(rows).width(Length::Fill).height(Length::Fill)]
            .width(Length::Fill)
            .height(Length::Fill)
            .into()
    }

    fn view_slot_matrix<'a, R: UiRenderer + 'static>(
        &'a self,
        sx: f32,
        sy: f32,
        font_bold: Font,
        font_norm: Font,
    ) -> Element<'a, Message, R> {
        let t = &self.snapshot.texts;
        let hdr_sz = (11.0 * sy).max(9.0);
        let header = container(
            row![
                text("#").size(hdr_sz).font(font_bold).color(TITLE_GOLD).width(Length::Fixed(18.0 * sx)),
                text(t.players_heading.clone())
                    .size(hdr_sz)
                    .font(font_bold)
                    .color(TITLE_GOLD)
                    .width(Length::FillPortion(4)),
                text(t.team_heading.clone())
                    .size(hdr_sz)
                    .font(font_bold)
                    .color(TITLE_GOLD)
                    .width(Length::Fixed(38.0 * sx)),
                Space::new().width(Length::Fixed(52.0 * sx)),
                Space::new().width(Length::Fixed(42.0 * sx)),
                // the ready marks' column (the old list's is an icon, `GameUserListCtrl.Ready`)
                Space::new().width(Length::Fixed(36.0 * sx)),
                Space::new().width(Length::Fixed(78.0 * sx)),
            ]
            .spacing(4.0 * sx)
            .padding([4.0 * sy, 6.0 * sx]),
        )
        .style(|_| container::Style {
            background: Some(HEADER_BG.into()),
            border: Border { color: theme::CONTROL_BORDER_COLOR, width: 1.0, radius: 0.0.into() },
            ..Default::default()
        })
        .width(Length::Fill);

        let small_flat = theme::flat_button_skin(0.55, (11.0 * sy).max(8.0));
        let mut check_skin = self.assets.controls.checkbox.clone();
        check_skin.text_size = (10.0 * sy).max(8.0);
        check_skin.icon_size = (14.0 * sy).max(10.0);

        let mut rows_col = column![].spacing(3.0 * sy).width(Length::Fill);
        let row_h = (25.0 * sy).max(18.0);
        let cell_sz = (11.0 * sy).max(9.0);

        for (idx, slot) in self.snapshot.slots.iter().take(MAX_PLAYER_SLOTS).enumerate() {
            let can_edit = self.can_edit_slot(idx);
            let active = slot.kind.is_active_player();
            let is_local = slot.kind.is_local();

            // Slot / Player cell
            let kind_cell: Element<'_, Message, R> = if self.snapshot.is_host && !slot.kind.is_human() {
                FlatButton::new(small_flat.clone(), SLOT_KIND_KEYS[idx], t.slot_label(&slot.kind))
                    .on_press(Message::CycleSlotKind(idx))
                    .into()
            } else {
                let text_color = if is_local {
                    TITLE_GOLD
                } else if slot.kind.is_human() {
                    Color::WHITE
                } else {
                    MUTED_TEXT
                };
                container(
                    text(t.slot_label(&slot.kind))
                        .size(cell_sz)
                        .font(if is_local || slot.kind.is_host() { font_bold } else { font_norm })
                        .color(text_color),
                )
                .width(Length::Fill)
                .height(Length::Fill)
                .align_y(alignment::Vertical::Center)
                .padding([0.0, 4.0 * sx])
                .into()
            };

            // Team cell
            let team_cell: Element<'_, Message, R> = if active {
                let mut b = FlatButton::new(small_flat.clone(), SLOT_TEAM_KEYS[idx], slot.team.label());
                if can_edit && (self.snapshot.is_host || !self.snapshot.settings.lock_teams) {
                    b = b.on_press(Message::CycleSlotTeam(idx));
                }
                b.into()
            } else {
                Space::new().width(Length::Fill).height(Length::Fill).into()
            };

            // Color cell
            let color_cell: Element<'_, Message, R> = if active {
                // a swatch of the lobby's colour (the lobby names none)
                let crgb = self.snapshot.color(slot.color_idx);
                let mut cskin = small_flat.clone();
                cskin.background = Color::from_rgba(crgb.r, crgb.g, crgb.b, 0.78);
                cskin.pressed_background = crgb;
                let mut b = FlatButton::new(cskin, SLOT_COLOR_KEYS[idx], String::new());
                if can_edit {
                    b = b.on_press(Message::CycleSlotColor(idx));
                }
                b.into()
            } else {
                Space::new().width(Length::Fill).height(Length::Fill).into()
            };

            // Ping cell
            let ping_cell: Element<'_, Message, R> = match &slot.kind {
                SlotKind::Human { ping_ms, is_host, .. } => {
                    let (label, color) = if *is_host {
                        (String::new(), PING_GOOD_COLOR)
                    } else {
                        (ping_ms.to_string(), ping_color(*ping_ms))
                    };
                    container(text(label).size((10.0 * sy).max(8.0)).font(font_bold).color(color))
                        .width(Length::Fill)
                        .height(Length::Fill)
                        .align_y(alignment::Vertical::Center)
                        .into()
                }
                _ => Space::new().width(Length::Fill).height(Length::Fill).into(),
            };

            // Ready cell
            let ready_cell: Element<'_, Message, R> = match &slot.kind {
                SlotKind::Human { is_host, is_local, .. } => {
                    let mut toggle =
                        SkinnedToggle::new(check_skin.clone(), SLOT_READY_KEYS[idx], "", *is_host || slot.ready);
                    if *is_local && !*is_host && self.snapshot.local_can_ready() {
                        toggle = toggle.on_press(Message::ToggleReady);
                    }
                    container(toggle)
                        .width(Length::Fill)
                        .height(Length::Fill)
                        .align_x(alignment::Horizontal::Center)
                        .align_y(alignment::Vertical::Center)
                        .into()
                }
                _ => Space::new().width(Length::Fill).height(Length::Fill).into(),
            };

            // Kick / Ban actions (Host only, non-host human)
            let act_cell: Element<'_, Message, R> = if self.snapshot.is_host {
                if let SlotKind::Human { player_id, is_host: false, .. } = slot.kind {
                    row![
                        container(
                            FlatButton::new(small_flat.clone(), SLOT_KICK_KEYS[idx], t.kick.clone())
                                .on_press(Message::KickPlayer(player_id)),
                        )
                        .width(Length::FillPortion(1))
                        .height(Length::Fill),
                        container(
                            FlatButton::new(small_flat.clone(), SLOT_BAN_KEYS[idx], t.ban.clone())
                                .on_press(Message::BanPlayer(player_id)),
                        )
                        .width(Length::FillPortion(1))
                        .height(Length::Fill),
                    ]
                    .spacing(2.0 * sx)
                    .width(Length::Fill)
                    .height(Length::Fill)
                    .into()
                } else {
                    Space::new().width(Length::Fill).height(Length::Fill).into()
                }
            } else {
                Space::new().width(Length::Fill).height(Length::Fill).into()
            };

            let player_row = container(
                row![
                    text(format!("{}", idx + 1))
                        .size(cell_sz)
                        .font(font_bold)
                        .color(MUTED_TEXT)
                        .width(Length::Fixed(18.0 * sx)),
                    container(kind_cell).width(Length::FillPortion(4)).height(Length::Fixed(row_h)),
                    container(team_cell).width(Length::Fixed(38.0 * sx)).height(Length::Fixed(row_h)),
                    container(color_cell).width(Length::Fixed(52.0 * sx)).height(Length::Fixed(row_h)),
                    container(ping_cell).width(Length::Fixed(42.0 * sx)).height(Length::Fixed(row_h)),
                    container(ready_cell).width(Length::Fixed(36.0 * sx)).height(Length::Fixed(row_h)),
                    container(act_cell).width(Length::Fixed(78.0 * sx)).height(Length::Fixed(row_h)),
                ]
                .spacing(4.0 * sx)
                .align_y(alignment::Vertical::Center)
                .padding([2.0 * sy, 6.0 * sx]),
            )
            .style(move |_| container::Style {
                background: Some((if idx % 2 == 1 { ROW_ALT_BG } else { Color::TRANSPARENT }).into()),
                ..Default::default()
            })
            .width(Length::Fill);

            rows_col = rows_col.push(player_row);
        }

        // Observer slots (only when the lobby has them)
        if !self.snapshot.observers.is_empty() {
            rows_col = rows_col.push(
                container(text(t.observe.clone()).size((11.0 * sy).max(9.0)).font(font_bold).color(SUBHEADER_COLOR))
                    .padding([4.0 * sy, 6.0 * sx]),
            );
        }

        for (idx, obs) in self.snapshot.observers.iter().take(MAX_OBSERVER_SLOTS).enumerate() {
            let obs_kind_cell: Element<'_, Message, R> =
                if self.snapshot.is_host && !matches!(obs.kind, ObserverKind::Human { .. }) {
                    FlatButton::new(small_flat.clone(), OBS_KIND_KEYS[idx], t.observer_label(&obs.kind))
                        .on_press(Message::CycleObserverKind(idx))
                        .into()
                } else {
                    let is_local = matches!(obs.kind, ObserverKind::Human { is_local: true, .. });
                    container(
                        text(t.observer_label(&obs.kind))
                            .size(cell_sz)
                            .font(if is_local { font_bold } else { font_norm })
                            .color(if is_local { TITLE_GOLD } else { MUTED_TEXT }),
                    )
                    .width(Length::Fill)
                    .height(Length::Fill)
                    .align_y(alignment::Vertical::Center)
                    .padding([0.0, 4.0 * sx])
                    .into()
                };

            let (ping_txt, obs_ready, obs_actions): (String, Option<bool>, Element<'_, Message, R>) = match &obs.kind {
                ObserverKind::Human { player_id, ping_ms, ready, .. } => {
                    let act: Element<'_, Message, R> = if self.snapshot.is_host {
                        row![
                            container(
                                FlatButton::new(small_flat.clone(), OBS_KICK_KEYS[idx], t.kick.clone())
                                    .on_press(Message::KickPlayer(*player_id)),
                            )
                            .width(Length::FillPortion(1))
                            .height(Length::Fill),
                            container(
                                FlatButton::new(small_flat.clone(), OBS_BAN_KEYS[idx], t.ban.clone())
                                    .on_press(Message::BanPlayer(*player_id)),
                            )
                            .width(Length::FillPortion(1))
                            .height(Length::Fill),
                        ]
                        .spacing(2.0 * sx)
                        .width(Length::Fill)
                        .height(Length::Fill)
                        .into()
                    } else {
                        Space::new().width(Length::Fill).height(Length::Fill).into()
                    };
                    (ping_ms.to_string(), Some(*ready), act)
                }
                _ => (String::new(), None, Space::new().width(Length::Fill).height(Length::Fill).into()),
            };
            // the ready mark as the players' (a box, no words)
            let obs_ready_cell: Element<'_, Message, R> = match obs_ready {
                Some(ready) => container(SkinnedToggle::new(check_skin.clone(), OBS_READY_KEYS[idx], "", ready))
                    .width(Length::Fill)
                    .height(Length::Fill)
                    .align_x(alignment::Horizontal::Center)
                    .align_y(alignment::Vertical::Center)
                    .into(),
                None => Space::new().width(Length::Fill).height(Length::Fill).into(),
            };

            let obs_row = container(
                row![
                    text(format!("{}", MAX_PLAYER_SLOTS + idx + 1))
                        .size(cell_sz)
                        .font(font_bold)
                        .color(MUTED_TEXT)
                        .width(Length::Fixed(18.0 * sx)),
                    container(obs_kind_cell).width(Length::FillPortion(7)).height(Length::Fixed(row_h)),
                    container(text(ping_txt).size((10.0 * sy).max(8.0)).font(font_bold).color(PING_GOOD_COLOR))
                        .width(Length::Fixed(42.0 * sx))
                        .height(Length::Fixed(row_h))
                        .align_y(alignment::Vertical::Center),
                    container(obs_ready_cell).width(Length::Fixed(36.0 * sx)).height(Length::Fixed(row_h)),
                    container(obs_actions).width(Length::Fixed(78.0 * sx)).height(Length::Fixed(row_h)),
                ]
                .spacing(4.0 * sx)
                .align_y(alignment::Vertical::Center)
                .padding([2.0 * sy, 6.0 * sx]),
            )
            .style(move |_| container::Style {
                background: Some((if idx % 2 == 1 { ROW_ALT_BG } else { Color::TRANSPARENT }).into()),
                ..Default::default()
            })
            .width(Length::Fill);

            rows_col = rows_col.push(obs_row);
        }

        column![header, Space::new().height(3.0 * sy), scrollable(rows_col).width(Length::Fill).height(Length::Fill)]
            .width(Length::Fill)
            .height(Length::Fill)
            .into()
    }

    fn view_settings_panel<'a, R: UiRenderer + 'static>(
        &'a self,
        sx: f32,
        sy: f32,
        font_bold: Font,
        font_norm: Font,
    ) -> Element<'a, Message, R> {
        let t = &self.snapshot.texts;
        let g = &self.snapshot.settings;
        let is_host = self.snapshot.is_host;
        let label_sz = (11.0 * sy).max(9.0);
        let row_h = (22.0 * sy).max(17.0);
        let label_w = 104.0 * sx;

        let mut combo_skin = self.assets.controls.combo.clone();
        combo_skin.text_size = (11.0 * sy).max(9.0);

        let read_only = |value: String| -> Element<'a, Message, R> {
            container(text(value).size(label_sz).font(font_norm).color(Color::WHITE))
                .width(Length::Fill)
                .height(Length::Fill)
                .padding([2.0 * sy, 6.0 * sx])
                .align_y(alignment::Vertical::Center)
                .style(|_| container::Style {
                    background: Some(READONLY_BG.into()),
                    border: Border { color: theme::CONTROL_BORDER_COLOR, width: 1.0, radius: 0.0.into() },
                    ..Default::default()
                })
                .into()
        };
        let labelled = |label: &str, control: Element<'a, Message, R>| -> Element<'a, Message, R> {
            row![
                text(format!("{label}:"))
                    .size(label_sz)
                    .font(font_bold)
                    .color(SUBHEADER_COLOR)
                    .width(Length::Fixed(label_w)),
                container(control).width(Length::Fill).height(Length::Fixed(row_h)),
            ]
            .align_y(alignment::Vertical::Center)
            .spacing(4.0 * sx)
            .into()
        };
        let make_picker = |label: &str,
                           key: &'static str,
                           options: &[String],
                           selected: usize,
                           on_select: fn(usize) -> Message|
         -> Element<'a, Message, R> {
            let control = if is_host {
                SkinnedCombo::new(combo_skin.clone(), key, options.to_vec(), selected, on_select).into()
            } else {
                read_only(entry(options, selected).to_owned())
            };
            labelled(label, control)
        };

        let mut col = column![
            text(t.game_options.clone()).size((14.0 * sy).max(10.0)).font(font_bold).color(TITLE_GOLD),
            Space::new().height(4.0 * sy),
            make_picker(&t.game_type, "ws_game_mode", &t.game_types, g.game_mode.index(), Message::GameModeSelected),
        ]
        .spacing(5.0 * sy)
        .width(Length::Fill);

        // the scenario's or saved game's file
        if g.game_mode != GameMode::RandomMap {
            let file_label = g.selected_file.clone().unwrap_or_default();
            let file_row: Element<'_, Message, R> = if is_host {
                let load_btn = FlatButton::new(
                    theme::flat_button_skin(0.65, (11.0 * sy).max(9.0)),
                    "ws_load_file",
                    t.load.clone(),
                )
                .on_press(Message::RequestLoadFile);
                row![
                    text(file_label)
                        .size((10.0 * sy).max(8.0))
                        .font(font_norm)
                        .color(STATUS_WARN_COLOR)
                        .width(Length::Fill),
                    container(load_btn).width(Length::Fixed(104.0 * sx)).height(Length::Fixed(row_h)),
                ]
                .align_y(alignment::Vertical::Center)
                .spacing(4.0 * sx)
                .into()
            } else {
                text(file_label).size((10.0 * sy).max(8.0)).font(font_norm).color(STATUS_WARN_COLOR).into()
            };
            col = col.push(file_row);
        }

        col = col
            .push(make_picker(
                &t.map_type,
                "ws_map_type",
                &self.snapshot.map_types,
                g.map_type_idx,
                Message::MapTypeSelected,
            ))
            .push(make_picker(&t.map_size, "ws_map_size", &t.map_sizes, g.map_size_idx, Message::MapSizeSelected))
            .push(make_picker(
                &t.starting_epoch,
                "ws_epoch_start",
                &t.epochs,
                g.starting_epoch_idx,
                Message::StartEpochSelected,
            ))
            .push(make_picker(
                &t.ending_epoch,
                "ws_epoch_end",
                &t.epochs,
                g.ending_epoch_idx,
                Message::EndEpochSelected,
            ))
            .push(make_picker(
                &t.resources_label,
                "ws_resources",
                &t.resources,
                g.resources_idx,
                Message::ResourcesSelected,
            ))
            .push(make_picker(&t.game_variant, "ws_variant", &t.variants, g.variant_idx, Message::VariantSelected))
            .push(make_picker(
                &t.difficulty,
                "ws_difficulty",
                &t.difficulties,
                g.difficulty_idx,
                Message::DifficultySelected,
            ))
            .push(make_picker(&t.game_speed, "ws_game_speed", &t.speeds, g.game_speed_idx, Message::GameSpeedSelected))
            .push(labelled(&t.unit_limit, read_only(g.unit_limit.to_string())));

        // the rule flags (2 columns x 2 rows)
        let mut check_skin = self.assets.controls.checkbox.clone();
        check_skin.text_size = (11.0 * sy).max(9.0);
        check_skin.icon_size = (15.0 * sy).max(11.0);

        let make_check = |key: &'static str, label: &str, checked: bool, msg: Message| -> Element<'a, Message, R> {
            let mut toggle = SkinnedToggle::new(check_skin.clone(), key, label.to_owned(), checked);
            if is_host {
                toggle = toggle.on_press(msg);
            }
            container(toggle).width(Length::FillPortion(1)).height(Length::Fixed((20.0 * sy).max(16.0))).into()
        };

        col = col
            .push(Space::new().height(4.0 * sy))
            .push(row![
                make_check("ws_reveal_map", &t.reveal_map, g.reveal_map, Message::ToggleRevealMap),
                make_check("ws_lock_teams", &t.lock_teams, g.lock_teams, Message::ToggleLockTeams),
            ])
            .push(row![
                make_check("ws_lock_speed", &t.lock_speed, g.lock_speed, Message::ToggleLockSpeed),
                make_check("ws_custom_civs", &t.custom_civs, g.custom_civs_allowed, Message::ToggleCustomCivs),
            ]);

        // the launch's state: the ready count, the local download, or why the host cannot start
        let (ready_h, total_h) = self.snapshot.human_ready_counts();
        let ready_line = format!("{} {ready_h}/{total_h}", t.ready);
        let (summary_text, summary_color) = match self.snapshot.launch_readiness() {
            Ok(()) => (ready_line, STATUS_GOOD_COLOR),
            Err(LaunchBlockReason::NotHost) => match &self.snapshot.file_transfer {
                Some(ft) if !self.snapshot.local_can_ready() => {
                    (t.percent(ft.player_percent(self.snapshot.local_player_id)), STATUS_WARN_COLOR)
                }
                _ => (ready_line, SUBHEADER_COLOR),
            },
            Err(LaunchBlockReason::TransfersIncomplete) => match &self.snapshot.file_transfer {
                Some(ft) => (t.percent(ft.overall_percent()), STATUS_WARN_COLOR),
                None => (ready_line, STATUS_WARN_COLOR),
            },
            Err(LaunchBlockReason::AllSameTeam) => (t.everyone_on_same_team.clone(), STATUS_WARN_COLOR),
            Err(LaunchBlockReason::NotEnoughPlayers | LaunchBlockReason::PlayersNotReady) => {
                (ready_line, STATUS_WARN_COLOR)
            }
        };

        col = col.push(Space::new().height(Length::Fill)).push(
            container(text(summary_text).size((11.0 * sy).max(9.0)).font(font_bold).color(summary_color))
                .padding([5.0 * sy, 8.0 * sx])
                .width(Length::Fill)
                .style(|_| container::Style {
                    background: Some(HEADER_BG.into()),
                    border: Border { color: theme::CONTROL_BORDER_COLOR, width: 1.0, radius: 0.0.into() },
                    ..Default::default()
                }),
        );

        col.height(Length::Fill).into()
    }

    fn view_chat_panel<'a, R: UiRenderer + 'static>(
        &'a self,
        sx: f32,
        sy: f32,
        font_bold: Font,
        font_norm: Font,
    ) -> Element<'a, Message, R> {
        let mut lines = column![].spacing(2.0 * sy).width(Length::Fill);
        for entry in &self.snapshot.chat {
            let line = if entry.is_system {
                text(format!("* {}", entry.text)).size((12.0 * sy).max(9.0)).font(font_norm).color(SYSTEM_CHAT_COLOR)
            } else {
                text(format!("{}: {}", entry.sender, entry.text))
                    .size((12.0 * sy).max(9.0))
                    .font(font_norm)
                    .color(Color::WHITE)
            };
            lines = lines.push(line);
        }

        let log_box = container(scrollable(lines).width(Length::Fill).height(Length::Fill))
            .padding([5.0 * sy, 8.0 * sx])
            .width(Length::Fill)
            .height(Length::Fill)
            .style(|_| container::Style {
                background: Some(INPUT_BG.into()),
                border: Border { color: theme::CONTROL_BORDER_COLOR, width: 1.0, radius: 0.0.into() },
                ..Default::default()
            });

        let t = &self.snapshot.texts;
        let chat_edit = text_input("", &self.chat_input)
            .on_input(Message::ChatInputChanged)
            .on_submit(Message::SendChat)
            .size((12.0 * sy).max(9.0))
            .font(font_norm)
            .padding([4.0 * sy, 8.0 * sx])
            .style(input_style);
        let chat_edit_probed: Element<'_, Message, R> =
            ProbeWrap::new("ws_chat_input", self.chat_input.clone(), chat_edit).into();

        let send_btn: Element<'_, Message, R> =
            FlatButton::new(theme::flat_button_skin(0.65, (12.0 * sy).max(9.0)), "ws_chat_send", t.send.clone())
                .on_press(Message::SendChat)
                .into();

        let input_row = row![
            container(chat_edit_probed).width(Length::Fill).height(Length::Fixed(28.0 * sy)),
            Space::new().width(6.0 * sx),
            container(send_btn).width(Length::Fixed(84.0 * sx)).height(Length::Fixed(28.0 * sy)),
        ]
        .align_y(alignment::Vertical::Center);

        column![
            text(t.lobby_chat.clone()).size((13.0 * sy).max(10.0)).font(font_bold).color(SUBHEADER_COLOR),
            Space::new().height(3.0 * sy),
            log_box,
            Space::new().height(5.0 * sy),
            input_row,
        ]
        .width(Length::Fill)
        .height(Length::Fill)
        .into()
    }
}

fn ping_color(ping_ms: u16) -> Color {
    if ping_ms <= 80 {
        PING_GOOD_COLOR
    } else if ping_ms <= 180 {
        PING_MED_COLOR
    } else {
        PING_HIGH_COLOR
    }
}

fn scaled_button_skin(skin: &ButtonSkin, sy: f32) -> ButtonSkin {
    let mut s = skin.clone();
    s.text_size = (17.0 * sy).max(11.0);
    s
}

fn place_rect<'a, M: 'a, R: UiRenderer + 'a>(
    content: impl Into<Element<'a, M, R>>,
    rect: iced_core::Rectangle,
) -> Element<'a, M, R> {
    theme::place(content, rect.x, rect.y, Length::Fixed(rect.width), Length::Fixed(rect.height))
}

fn input_style(_theme: &iced_core::Theme, status: text_input::Status) -> text_input::Style {
    let border_color = match status {
        text_input::Status::Focused { .. } => TITLE_GOLD,
        text_input::Status::Hovered => Color::WHITE,
        _ => theme::CONTROL_BORDER_COLOR,
    };
    text_input::Style {
        background: INPUT_BG.into(),
        border: Border { color: border_color, width: 1.0, radius: 0.0.into() },
        icon: Color::WHITE,
        placeholder: MUTED_TEXT,
        value: Color::WHITE,
        selection: ROW_SELECTED_BG,
    }
}

#[cfg(test)]
#[path = "won_staging_tests.rs"]
mod tests;
