//! The room as the lobby holds it: the slots, the game's settings, the files being sent and the chat.

use super::*;

/// Kind of occupant in a player slot (`EELobbyPlayerSlot` option 0: open, computer, closed; or a client).
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub enum SlotKind {
    #[default]
    Open,
    Closed,
    Computer(ComputerChoice),
    Human {
        player_id: u16,
        name: String,
        ping_ms: u16,
        is_host: bool,
        is_local: bool,
    },
    /// A seat a saved game keeps for its player of this name (the original's reserved slot): only they join it.
    Reserved {
        name: String,
    },
}

impl SlotKind {
    pub fn is_human(&self) -> bool {
        matches!(self, SlotKind::Human { .. })
    }

    pub fn is_active_player(&self) -> bool {
        matches!(self, SlotKind::Human { .. } | SlotKind::Computer(_))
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

    pub fn all() -> [Self; 10] {
        [
            TeamChoice::None,
            TeamChoice::Numbered(1),
            TeamChoice::Numbered(2),
            TeamChoice::Numbered(3),
            TeamChoice::Numbered(4),
            TeamChoice::Numbered(5),
            TeamChoice::Numbered(6),
            TeamChoice::Numbered(7),
            TeamChoice::Numbered(8),
            TeamChoice::Random,
        ]
    }
}

/// One player slot, independent of the visible page.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct PlayerSlot {
    pub slot_index: u8,
    pub kind: SlotKind,
    pub team: TeamChoice,
    /// the lobby's player colour (an index into [`Snapshot::colors`])
    pub color_idx: u8,
    /// starting citizen count (`1..=20`, slot option 3; `PlayerOptionsCtrl.cfg` `CitizenCombo`)
    pub citizens: u8,
    /// Slot option 4. Observers still occupy a human slot and must ready up.
    pub observing: bool,
    pub ready: bool,
}

impl PlayerSlot {
    pub(super) fn is_playing(&self) -> bool {
        self.kind.is_active_player() && !self.observing
    }

    pub fn open(slot_index: u8) -> Self {
        PlayerSlot {
            slot_index,
            kind: SlotKind::Open,
            team: TeamChoice::None,
            color_idx: slot_index,
            citizens: 5,
            observing: false,
            ready: false,
        }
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

/// One observer slot below the visible players.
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
    /// Option 9, the total population shared by active players.
    pub unit_limit: u32,
    /// option 10 (`0` = Off, `1..=6` = number of wonders)
    pub wonders_idx: usize,
    pub reveal_map: bool,
    pub lock_teams: bool,
    pub lock_speed: bool,
    pub custom_civs_allowed: bool,
    /// option 15 (`VictoryCheck`, `GameOptionsCtrl.VictoryAllowed`)
    pub victory_allowed: bool,
    /// port: option 16 (Lock Difficulty: no computer's AI or difficulty changes in the game)
    pub lock_difficulty: bool,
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
            unit_limit: ee_data::player::DEFAULT_UNIT_LIMIT,
            wonders_idx: 0,
            reveal_map: false,
            lock_teams: false,
            lock_speed: false,
            custom_civs_allowed: true,
            victory_allowed: false,
            lock_difficulty: false,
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
    pub emote: bool,
    pub is_team: bool,
    pub whisper: Option<GameWhisper>,
}

impl ChatEntry {
    pub(super) fn display(&self, t: &Texts) -> (String, Color) {
        if self.is_system {
            return (format!("* {}", self.text), SYSTEM_CHAT_COLOR);
        }
        let private = super::super::lobby_internet::ChatChannel::Whisper.color();
        let (template, recipient, color) = match &self.whisper {
            Some(GameWhisper::Incoming(_)) => (&t.whispers_to_you, "", private),
            Some(GameWhisper::Outgoing(name)) => (&t.you_whisper, name.as_str(), private),
            None if self.emote => (&t.emote, "", Color::WHITE),
            None if self.is_team => {
                return (chat_text_with(&t.normal_chat_line, &self.sender, Some(&self.text)), Color::WHITE)
            }
            None => return (format!("{}: {}", self.sender, self.text), Color::WHITE),
        };
        (crate::lobby::strings::chat_line(template, [&self.sender, recipient, ""], [&self.text, ""]), color)
    }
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
