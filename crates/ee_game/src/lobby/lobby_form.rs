//! Random Map setup (form 26) and its two load screens (form 4). LobbyHost connects the
//! control model to the game’s slots, options, save headers and messages. The iced screen
//! draws from the slot state directly. Network staging belongs to the lobby.
//!
//! The state the original kept in its event objects and statics is a [`LobbyForm`] record: each slot's type menu
//! (`sPlayerTypeMenus`), each slot's colour button index (the colour events' `mSlot`: the left and right click events
//! of one button always held the same) and the load screen's previous load type (`EEUIELECancelLoad::mLoadType`). It is
//! locked only around its own reads and writes, never across a host call. (The multiplayer lobby's chat is gone: no
//! game opens this form in multiplayer; PORT_LEARNINGS, p3-2c.)

// `c_ulong` is `u32` on Windows and `u64` on LP64: the casts between it and the host's `u32` stay
#![allow(clippy::unnecessary_cast)]

use crate::gamecpp::persist_parts::Header;
use crate::lobby::setup::{Choice, Command, Flag};
use crate::lobby::setup_model::Fire;
use crate::menu::menu_event::screen_events;
use std::cell::RefCell;

use crate::lobby::options::{
    self, EeScreensLobbyOptionState, EeScreensLobbyOptionsView, EeScreensLobbyStartSlot, GameSource, OptionRow,
    StartProblem, OPTION_FLAGS,
};
use crate::lobby::players::{self, EeScreensLobbyContext, EeScreensLobbySlot, RowControl, Shown, SlotText, TypeMenu};
#[cfg(test)]
use crate::menu::menus::{
    EE_SCREENS_OP_ENTITY_INDEX, EE_SCREENS_OP_OPEN_EVENT, EE_SCREENS_OP_POP, EE_SCREENS_OP_PUSH, EE_SCREENS_OP_SHOW,
    EE_SCREENS_OP_TRIGGER, EE_SCREENS_TEXT_LABEL, EE_SCREENS_TEXT_MESSAGE,
};
#[cfg(test)]
use crate::menu::save_load::{
    EE_SCREENS_OP_CURRENT_FORM_IS, EE_SCREENS_OP_FORM_LIST_SELECTED, EE_SCREENS_TEXT_FILE_LIST,
    EE_SCREENS_TEXT_LOAD_SAVED_NAME, EE_SCREENS_TEXT_LOAD_SCENARIO_NAME, EE_SCREENS_TEXT_SAVED_EXTENSION,
    EE_SCREENS_TEXT_SCENARIO_EXTENSION,
};
#[cfg(test)]
use crate::menu::settings_form::{
    EE_SCREENS_GAME_IS_SERVER, EE_SCREENS_OP_CHECKBOX, EE_SCREENS_OP_COMBO_CLEAR, EE_SCREENS_OP_COMBO_SELECT,
    EE_SCREENS_OP_SET_CHECKBOX, EE_SCREENS_OP_TRIGGER_HERE, EE_SCREENS_TEXT_COMBO_APPEND, EE_SCREENS_TEXT_COMBO_INSERT,
    EE_SCREENS_TEXT_LIST_DATA,
};
use ee_sim::app::options_fields::{LobbyOption, PlayerKind, SlotField};

#[cfg(test)]
use crate::menu::settings_form::{EE_SCREENS_OP_RAND, EE_SCREENS_OP_SRAND_TIME};

screen_events! {
    /// The events of the lobby (form 26) and of its load screens (form 4).
    pub enum LobbyEvent {
        /// Of the load screen.
        CancelLoad = 0x1a01,
        LoadSavedGame = 0x1a02,
        OpenLoadSavedGame = 0x1a03,
        LoadScenario = 0x1a04,
        OpenLoadScenario = 0x1a05,
        Citizens = 0x1a06,
        Engine = 0x1a07,
        Cancel = 0x1a09,
        Start = 0x1a0a,
        ColourUp = 0x1a0b,
        ColourDown = 0x1a0c,
        Team = 0x1a0d,
        PlayerType = 0x1a0e,
        Ready = 0x1a0f,
        Victory = 0x1a10,
        GameType = 0x1a11,
        MapSize = 0x1a12,
        MapType = 0x1a13,
        Resources = 0x1a14,
        EpochStart = 0x1a15,
        EpochEnd = 0x1a16,
        UnitLimit = 0x1a17,
        Wonders = 0x1a18,
        Variant = 0x1a19,
        Difficulty = 0x1a1a,
        Speed = 0x1a1b,
        RecordGames = 0x1a1c,
        RevealMap = 0x1a1d,
        CustomCivs = 0x1a1e,
        LockTeams = 0x1a1f,
        LockSpeed = 0x1a20,
        CheatCodes = 0x1a21,
        /// Random Map is opened from the single-player menu. Multiplayer uses lobby staging.
        ActivateSingle = 0x1a25,
        /// The lobby has no form object, so the session posts this event to open it.
        OpenForm = 0x1a28,
    }
}

// Remaining control and game-view operations.
#[cfg(test)]
pub const EE_SCREENS_GAME_LE_IS_CLIENT: u32 = 0x1c1; // -> gCommunications->IsClient()
#[cfg(test)]
pub const EE_SCREENS_OP_LE_COMBO_DELETE_LINE: u32 = 0x1c6; // (control, line) a combo box's DeleteLine
#[cfg(test)]
pub const EE_SCREENS_OP_LE_COMBO_LINES: u32 = 0x1c7; // (control) -> a combo box's list's GetLineCount
#[cfg(test)]
pub const EE_SCREENS_OP_LE_TYPE_SELECT: u32 = 0x1c8; // (control, select, line) the line without the change event
#[cfg(test)]
pub const EE_SCREENS_OP_LE_HAS_TRIGGER: u32 = 0x1c9; // (control, trigger) -> GetTriggerEvent != NULL
#[cfg(test)]
pub const EE_SCREENS_OP_LE_FORM_VISIBLE: u32 = 0x1d0; // (form) -> the manager's IsFormVisible
#[cfg(test)]
pub const EE_SCREENS_GAME_LE_HEADER_PLAYERS: u32 = 0x1e4; // -> the loaded header's mNumPlayers

// Historical values used only by the reference traces.
#[cfg(test)]
mod recorded_calls {
    pub const EE_SCREENS_GAME_LE_LOCK: u32 = 0x1c0;
    pub const EE_SCREENS_GAME_LE_PLAYER_INFO: u32 = 0x1c2;
    pub const EE_SCREENS_GAME_LE_SEND_OPTION: u32 = 0x1c3;
    pub const EE_SCREENS_GAME_LE_SET_OPTION: u32 = 0x1c4;
    pub const EE_SCREENS_GAME_LE_DIFFICULTY_LEVELS: u32 = 0x1c5;
    pub const EE_SCREENS_GAME_LE_DISCONNECT: u32 = 0x1d5;
    pub const EE_SCREENS_GAME_LE_REMOVE_HOST: u32 = 0x1d6;
    pub const EE_SCREENS_GAME_LE_LOBBY_REJOIN: u32 = 0x1d7;
    pub const EE_SCREENS_GAME_LE_START_SERVER: u32 = 0x1d9;
    pub const EE_SCREENS_GAME_LE_START_LOADING: u32 = 0x1da;
    pub const EE_SCREENS_GAME_LE_SAVE_LAST_OPTIONS: u32 = 0x1db;
    pub const EE_SCREENS_GAME_LE_FULL_PLAYER: u32 = 0x1dd;
    pub const EE_SCREENS_GAME_LE_RULE: u32 = 0x1df;
    pub const EE_SCREENS_GAME_LE_FIND_GENERATOR: u32 = 0x1e0;
    pub const EE_SCREENS_GAME_LE_BOOT_FREE: u32 = 0x1e1;
    pub const EE_SCREENS_GAME_LE_BOOT_REFUSE: u32 = 0x1e2;
    pub const EE_SCREENS_GAME_LE_APPLY_SAVED: u32 = 0x1e5;
    pub const EE_SCREENS_GAME_LE_RANDOM_MAP_OPTIONS: u32 = 0x1e6;
}
#[cfg(test)]
pub use recorded_calls::*;

/// Texts (ee_screenscpp_text / _put_text).
#[cfg(test)]
pub const EE_SCREENS_TEXT_LE_MAP_TYPE: u32 = 0x60; // (source) the options' map_type; put: the lobby's
#[cfg(test)]
pub const EE_SCREENS_TEXT_LE_SEND_MAP_TYPE: u32 = 0x61; // put (line): EEMGameOptions(2, line, name) sent
#[cfg(test)]
pub const EE_SCREENS_TEXT_LE_GENERATOR_DISPLAY: u32 = 0x63; // (line) a generator's display name
#[cfg(test)]
pub const EE_SCREENS_TEXT_LE_MAP_DISPLAY: u32 = 0x64; // (source) its map type's generator display name
#[cfg(test)]
pub const EE_SCREENS_TEXT_LE_GENERATOR_NAME: u32 = 0x65; // (line) a generator's name
#[cfg(test)]
pub const EE_SCREENS_TEXT_LE_ENGINE: u32 = 0x66; // (choice) an engine's text (Classic, Random, an AI's name)
#[cfg(test)]
pub const EE_SCREENS_TEXT_LE_MISSING: u32 = 0x69; // the last check's missing lines, each ended by a line break
#[cfg(test)]
pub const EE_SCREENS_TEXT_LE_BOOT_QUESTION: u32 = 0x6a; // put: the boot question on the slot copy
#[cfg(test)]
pub const EE_SCREENS_TEXT_LE_CHECK_LABEL: u32 = 0x6b; // (control) a check box's text label's first line; none: missing
/// The lock on the lobby's options.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum OptionsLock {
    Read,
    Write,
}

/// Where a slot or the options are read.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum LobbySource {
    /// The lobby's options.
    Lobby,
    /// The boot question's copy of a slot.
    Boot,
    /// The loaded header.
    Header,
    /// The game type's copy of the options (random map: shown as the copy, which keeps a loaded game's map type).
    Copy,
}

/// The recording's numbers.
#[cfg(test)]
impl LobbySource {
    pub(crate) fn from_number(number: u32) -> Self {
        [Self::Lobby, Self::Boot, Self::Header, Self::Copy][number as usize]
    }
}

/// Which file is checked, and against what.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum LobbyLoad {
    /// The load screen's: against the lobby options with this load type. The lobby keeps the header.
    Lobby(u32),
    /// The start's check: against the lobby options.
    Start,
}

/// What a load check found.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum LoadOutcome {
    NotFound,
    ReadError,
    /// The file is not of the lobby's options: [`LobbyText::MissingFiles`] says why.
    Mismatch,
    Loaded,
}

/// A value of the rules that the lobby shows or chooses from: how many there are, or one of them by its index.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum LobbyRule {
    UnitLimits,
    UnitLimit(u32),
    WondersMaximum,
    MapSizes,
    MapSizeName(u32),
    Difficulties,
    DifficultyName(u32),
    Speeds,
    SpeedName(u32),
    Variants,
    VariantSelectable(u32),
    VariantName(u32),
    ResourceLevels,
    ResourceLevelName(u32),
    Generators,
    /// The colour a player's slot starts with.
    DefaultColour(u32),
    StartingCitizens,
}

/// The recording's numbers.
#[cfg(test)]
impl LobbyRule {
    fn host_fields(self) -> [u32; 2] {
        match self {
            Self::UnitLimits => [1, 0],
            Self::UnitLimit(index) => [2, index],
            Self::WondersMaximum => [4, 0],
            Self::MapSizes => [5, 0],
            Self::MapSizeName(index) => [6, index],
            Self::Difficulties => [7, 0],
            Self::DifficultyName(index) => [8, index],
            Self::Speeds => [9, 0],
            Self::SpeedName(index) => [10, index],
            Self::Variants => [11, 0],
            Self::VariantSelectable(index) => [12, index],
            Self::VariantName(index) => [13, index],
            Self::ResourceLevels => [14, 0],
            Self::ResourceLevelName(index) => [15, index],
            Self::Generators => [18, 0],
            Self::DefaultColour(slot) => [20, slot],
            Self::StartingCitizens => [21, 0],
        }
    }

    pub(crate) fn from_host(table: u32, index: u32) -> Option<Self> {
        use LobbyRule::*;
        [
            UnitLimits,
            UnitLimit(index),
            WondersMaximum,
            MapSizes,
            MapSizeName(index),
            Difficulties,
            DifficultyName(index),
            Speeds,
            SpeedName(index),
            Variants,
            VariantSelectable(index),
            VariantName(index),
            ResourceLevels,
            ResourceLevelName(index),
            Generators,
            DefaultColour(index),
            StartingCitizens,
        ]
        .into_iter()
        .find(|rule| rule.host_fields()[0] == table)
    }
}

/// One of the rules' values: gameoptions.yaml, db tables, generators, default colours, world constants.
#[cfg(not(test))]
pub(crate) fn le_rule(rule: LobbyRule) -> u32 {
    let data = crate::gamecpp::database::data();
    let rules = &data.rules.game_options;
    match rule {
        LobbyRule::UnitLimits => crate::mods::unit_limits().len() as u32,
        LobbyRule::UnitLimit(i) => crate::mods::unit_limits().get(i as usize).copied().unwrap_or(0),
        LobbyRule::WondersMaximum => crate::gamecpp::options::rule_long(&rules.wonders_maximum) as u32,
        LobbyRule::MapSizes => rules.map_sizes.len() as u32,
        LobbyRule::MapSizeName(i) => rules.map_sizes.get(i as usize).map_or(0, |r| r.name_id as u32),
        LobbyRule::Difficulties => rules.difficulties.len() as u32,
        LobbyRule::DifficultyName(i) => rules.difficulties.get(i as usize).map_or(0, |r| r.name_id as u32),
        LobbyRule::Speeds => rules.speeds.len() as u32,
        LobbyRule::SpeedName(i) => rules.speeds.get(i as usize).map_or(0, |r| r.name_id as u32),
        LobbyRule::Variants => data.variants.len() as u32,
        LobbyRule::VariantSelectable(i) => data.game_variant(i as usize).map_or(0, |row| row.mSelectable as u32),
        LobbyRule::VariantName(i) => data.game_variant(i as usize).map_or(0, |row| row.mNameID as u32),
        LobbyRule::ResourceLevels => data.starting_resources.len() as u32,
        LobbyRule::ResourceLevelName(i) => data.starting_resources(i as usize).map_or(0, |row| row.mNameID as u32),
        LobbyRule::Generators => crate::ui_runtime::ui_objects::map_generators().count(),
        LobbyRule::DefaultColour(slot) => {
            crate::app::game_options::DEFAULT_PLAYER_COLORS.get(slot as usize).map_or(0, |&colour| colour as u32)
        }
        LobbyRule::StartingCitizens => {
            data.entry(ee_data::world_constants::EEWorldConstant::kWorldStartingCitizensDefault as u32).mLongValue
                as u32
        }
    }
}

/// The forms a host call names (the event's: [`LE_FORM_EVENT`]).
pub const LE_FORM_LOBBY: u32 = 26;
pub const LE_FORM_LOAD: u32 = 4;
pub const LE_FORM_EVENT: u32 = u32::MAX;

// the controls (ee/EEUIManager.h), triggers (lle/UIControl.h), backgrounds and strings (ee/EEStringIDs.h)
const LE_START: u32 = 10;
const LE_CANCEL: u32 = 11;
const LE_READY: u32 = 12; // + slot (the check boxes; 233 + slot their bitmaps)
const LE_SCENARIO_INFO_LABEL: u32 = 28;
const LE_SCENARIO_INFO: u32 = 29;
const LE_TYPE: u32 = 30; // + slot
const LE_NAME: u32 = 46;
const LE_TEAM: u32 = 62;
const LE_COLOUR: u32 = 78;
const LE_TEAM_LABEL: u32 = 94;
const LE_COLOUR_LABEL: u32 = 110;
const LE_CITIZENS: u32 = 126;
const LE_CITIZENS_LABEL: u32 = 142;
const LE_READY_BITMAP: u32 = 233;
const LE_GAME_TYPE: u32 = 175;
const LE_GAME_TYPE_LABEL: u32 = 194;
const LE_MAP_SIZE_LABEL0: u32 = 176;
const LE_MAP_SIZE: u32 = 177;
const LE_MAP_SIZE_LABEL: u32 = 195;
const LE_MAP_TYPE_LABEL0: u32 = 178;
const LE_MAP_TYPE: u32 = 179;
const LE_MAP_TYPE_LABEL: u32 = 196;
const LE_RESOURCES: u32 = 181;
const LE_RESOURCES_LABEL: u32 = 197;
const LE_EPOCH_START: u32 = 183;
const LE_EPOCH_START_LABEL: u32 = 198;
const LE_EPOCH_END: u32 = 185;
const LE_EPOCH_END_LABEL: u32 = 199;
const LE_UNIT_LIMIT: u32 = 187;
const LE_UNIT_LIMIT_LABEL: u32 = 200;
const LE_WONDERS: u32 = 189;
const LE_WONDERS_LABEL: u32 = 201;
const LE_VARIANT: u32 = 205;
const LE_VARIANT_LABEL: u32 = 221;
const LE_DIFFICULTY: u32 = 207;
const LE_DIFFICULTY_LABEL: u32 = 222;
const LE_SPEED: u32 = 209;
const LE_SPEED_LABEL: u32 = 223;
const LE_CHECK_RECORD: u32 = 214;
const LE_CHECK_REVEAL: u32 = 215;
const LE_CHECK_CUSTOM: u32 = 216;
const LE_CHECK_LOCK_TEAMS: u32 = 217;
const LE_CHECK_LOCK_SPEED: u32 = 218;
const LE_CHECK_CHEATS: u32 = 219;
const LE_CHECK_VICTORY: u32 = 220;
const LE_BITMAP_RECORD: u32 = 226;
const LE_BITMAP_REVEAL: u32 = 227;
const LE_BITMAP_CUSTOM: u32 = 228;
const LE_BITMAP_LOCK_TEAMS: u32 = 229;
const LE_BITMAP_LOCK_SPEED: u32 = 230;
const LE_BITMAP_CHEATS: u32 = 231;
const LE_BITMAP_VICTORY: u32 = 232;
const LE_LABEL_RECORD: u32 = 249;
const LE_LABEL_REVEAL: u32 = 250;
const LE_LABEL_CUSTOM: u32 = 251;
const LE_LABEL_LOCK_TEAMS: u32 = 252;
const LE_LABEL_LOCK_SPEED: u32 = 253;
const LE_LABEL_CHEATS: u32 = 254;
const LE_LABEL_VICTORY: u32 = 255;
const LE_ENGINE: u32 = 275; // + slot
const LE_ENGINE_LABEL: u32 = 291;
const LE_LOAD_LOAD: u32 = 1;
const LE_LOAD_CANCEL: u32 = 2;
pub(crate) const LE_LOAD_LIST: u32 = 4;
const LE_LOAD_TITLE: u32 = 6;
const LE_IDS_PLAY_SCENARIO: u32 = 7082;
const LE_IDS_COLOR_TAKEN: u32 = 10003;
const LE_IDS_BOOT: u32 = 10006;
const LE_IDS_NOT_FOUND: u32 = 10019;
const LE_IDS_READ_ERROR: u32 = 10036;
const LE_IDS_OPEN: u32 = 30240;
const LE_IDS_COMPUTER: u32 = 30241;
const LE_IDS_CLOSED: u32 = 30242;
const LE_IDS_OBSERVE: u32 = 30250;
const LE_IDS_OFF: u32 = 30280;
/// The game type box's lines ([`GameSource`]).
const LE_IDS_GAME_TYPES: [u32; 3] = [31258, 31260, 31259];
const LE_LOAD_ERROR: i32 = 9;

/// A lobby slot (`EEGameOptionsPlayer`) but its name.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct EeScreensLobbyPlayerRecord {
    pub kind: PlayerKind,
    pub loaded_type: i32,
    pub ping: f32,
    pub slot: u32,
    pub color: u32,
    pub team: u32,
    pub citizens: u32,
    pub is_local: bool,
    pub is_ready: bool,
    pub b36: bool,
    pub engine: u32,
}

/// The lobby options' (`EEGameOptions`) values the lobby reads, but the map type.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct EeScreensLobbyOptionsRecord {
    pub load_type: u32,
    pub map_size: u32,
    pub resources: u32,
    pub epoch_start: i32,
    pub epoch_end: i32,
    pub unit_limit: u32,
    pub wonders: u32,
    pub variant: u32,
    pub difficulty: u32,
    pub speed: u32,
    pub multiplayer: bool,
    pub record_games: bool,
    pub custom_civs: bool,
    pub reveal_map: bool,
    pub lock_teams: bool,
    pub lock_speed: bool,
    pub cheat_codes: bool,
    pub victory: bool,
}

/// A slot with its name (UTF-8).
#[derive(Clone, Debug, Default, PartialEq)]
pub struct LobbyPlayer {
    pub r: EeScreensLobbyPlayerRecord,
    pub name: Vec<u8>,
}

/// The lobby's state (see the module).
pub struct LobbyForm {
    /// The menu each type box was filled with; `None`: none yet.
    pub menus: [Option<TypeMenu>; 16],
    pub colours: [u32; 16],
    pub cancel_load_type: u32,
    /// The header of the save chosen for the lobby, for its options and its slots.
    save: Option<Header>,
    /// The random map's copy of the game options, made on first use.
    pub(crate) random_map: Option<usize>,
}

impl LobbyForm {
    pub const fn new() -> Self {
        LobbyForm { menus: [None; 16], colours: [0; 16], cancel_load_type: 0, save: None, random_map: None }
    }

    /// Takes the chosen save's header, for the caller to drop the one before.
    pub(crate) fn keep_save(&mut self, header: Header) -> Option<Header> {
        self.save.replace(header)
    }

    /// The options in the chosen save.
    pub(crate) fn saved_options(&self) -> Option<usize> {
        self.save.as_ref().map(Header::options)
    }

    /// The number of players in the chosen save; 0 without one.
    pub(crate) fn saved_players(&self) -> u32 {
        self.save.as_ref().map_or(0, |header| header.read(|f| f.num_players))
    }
}

impl Default for LobbyForm {
    fn default() -> Self {
        Self::new()
    }
}

/// Requests from the lobby controller. Game operations carry their parameters
/// directly to the game host. The form adapter encodes only controls and reads.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum LobbyCall {
    Show { control: u32, shown: bool },
    ComboSelect { control: u32, line: u32 },
    TriggerHere { control: u32, trigger: Fire, event: Option<LobbyEvent> },
    Trigger { form: u32, control: u32, trigger: Fire, event: Option<LobbyEvent> },
    Lock(OptionsLock),
    Unlock(OptionsLock),
    Rule(LobbyRule),
    IsServer,
    PlayerInfo { field: SlotField, slot: u32, value: u32 },
    FormVisible(u32),
    SetCheckbox { control: u32, checked: bool },
    HasTrigger { control: u32, trigger: Fire },
    ComboClear(u32),
    TypeSelect { control: u32, line: u32 },
    ComboLines(u32),
    CurrentFormIs(u32),
    FindGenerator(LobbySource),
    Checkbox(u32),
    RemoveFirstLine(u32),
    FormListSelected { list_form: u32, control: u32 },
    SetOption { option: LobbyOption, value: u32 },
    OpenEvent { form: u32, event: Option<LobbyEvent> },
    Pop,
    ApplySaved,
    HeaderPlayers,
    FullPlayer(u32),
    DifficultyLevels(u32),
    SendOption { option: LobbyOption, value: u32 },
    BootRefuse(PlayerKind),
    BootFree,
    StartServer,
    SrandTime,
    Rand,
    StartLoading { humans: u32, seed: u32 },
    SaveLastOptions,
    LobbyRejoin,
    IsClient,
    Disconnect,
    RemoveHost,
    EntityIndex,
    Push(u32),
    RandomMapOptions,
}

#[cfg(test)]
impl LobbyCall {
    /// The control and screen operations of the recording; `None` for the game's.
    pub(crate) fn form_fields(self) -> Option<(u32, [u32; 4])> {
        Some(match self {
            Self::Show { control, shown } => (EE_SCREENS_OP_SHOW, [control, shown.into(), 0, 0]),
            Self::ComboSelect { control, line } => (EE_SCREENS_OP_COMBO_SELECT, [control, line, 0, 0]),
            Self::TriggerHere { control, trigger, event } => {
                (EE_SCREENS_OP_TRIGGER_HERE, [control, trigger.trigger(), event.map_or(0, LobbyEvent::number), 0])
            }
            Self::Trigger { form, control, trigger, event } => {
                (EE_SCREENS_OP_TRIGGER, [form, control, trigger.trigger(), event.map_or(0, LobbyEvent::number)])
            }
            Self::IsServer => (EE_SCREENS_GAME_IS_SERVER, [0, 0, 0, 0]),
            Self::FormVisible(value) => (EE_SCREENS_OP_LE_FORM_VISIBLE, [value, 0, 0, 0]),
            Self::SetCheckbox { control, checked } => (EE_SCREENS_OP_SET_CHECKBOX, [control, u32::from(checked), 0, 0]),
            Self::HasTrigger { control, trigger } => (EE_SCREENS_OP_LE_HAS_TRIGGER, [control, trigger.trigger(), 0, 0]),
            Self::ComboClear(value) => (EE_SCREENS_OP_COMBO_CLEAR, [value, 0, 0, 0]),
            Self::TypeSelect { control, line } => (EE_SCREENS_OP_LE_TYPE_SELECT, [control, 1, line, 0]),
            Self::ComboLines(value) => (EE_SCREENS_OP_LE_COMBO_LINES, [value, 0, 0, 0]),
            Self::CurrentFormIs(value) => (EE_SCREENS_OP_CURRENT_FORM_IS, [value, 0, 0, 0]),
            Self::Checkbox(value) => (EE_SCREENS_OP_CHECKBOX, [value, 0, 0, 0]),
            Self::RemoveFirstLine(value) => (EE_SCREENS_OP_LE_COMBO_DELETE_LINE, [value, 0, 0, 0]),
            Self::FormListSelected { list_form, control } => {
                (EE_SCREENS_OP_FORM_LIST_SELECTED, [list_form, control, 0, 0])
            }
            Self::OpenEvent { form, event } => {
                (EE_SCREENS_OP_OPEN_EVENT, [form, event.map_or(0, LobbyEvent::number), 0, 0])
            }
            Self::Pop => (EE_SCREENS_OP_POP, [0, 0, 0, 0]),
            Self::HeaderPlayers => (EE_SCREENS_GAME_LE_HEADER_PLAYERS, [0, 0, 0, 0]),
            Self::IsClient => (EE_SCREENS_GAME_LE_IS_CLIENT, [0, 0, 0, 0]),
            Self::EntityIndex => (EE_SCREENS_OP_ENTITY_INDEX, [0, 0, 0, 0]),
            Self::Push(value) => (EE_SCREENS_OP_PUSH, [value, 0, 0, 0]),
            _ => return None,
        })
    }

    /// The original recording includes game operations and boot answers too.
    pub(crate) fn host_fields(self) -> (u32, [u32; 4]) {
        match self {
            Self::Lock(OptionsLock::Read) => (EE_SCREENS_GAME_LE_LOCK, [0, 0, 0, 0]),
            Self::Unlock(OptionsLock::Read) => (EE_SCREENS_GAME_LE_LOCK, [1, 0, 0, 0]),
            Self::Lock(OptionsLock::Write) => (EE_SCREENS_GAME_LE_LOCK, [2, 0, 0, 0]),
            Self::Unlock(OptionsLock::Write) => (EE_SCREENS_GAME_LE_LOCK, [3, 0, 0, 0]),
            Self::Rule(rule) => {
                let [table, index] = rule.host_fields();
                (EE_SCREENS_GAME_LE_RULE, [table, index, 0, 0])
            }
            Self::PlayerInfo { field, slot, value } => (EE_SCREENS_GAME_LE_PLAYER_INFO, [field as u32, slot, value, 0]),
            Self::FindGenerator(source) => (EE_SCREENS_GAME_LE_FIND_GENERATOR, [source as u32, 0, 0, 0]),
            Self::SetOption { option, value } => (EE_SCREENS_GAME_LE_SET_OPTION, [option as u32, value, 0, 0]),
            Self::ApplySaved => (EE_SCREENS_GAME_LE_APPLY_SAVED, [0, 0, 0, 0]),
            Self::FullPlayer(value) => (EE_SCREENS_GAME_LE_FULL_PLAYER, [value, 0, 0, 0]),
            Self::DifficultyLevels(value) => (EE_SCREENS_GAME_LE_DIFFICULTY_LEVELS, [value, 0, 0, 0]),
            Self::SendOption { option, value } => (EE_SCREENS_GAME_LE_SEND_OPTION, [option as u32, value, 0, 0]),
            Self::BootRefuse(kind) => (EE_SCREENS_GAME_LE_BOOT_REFUSE, [kind as u32, 0, 0, 0]),
            Self::BootFree => (EE_SCREENS_GAME_LE_BOOT_FREE, [0, 0, 0, 0]),
            Self::StartServer => (EE_SCREENS_GAME_LE_START_SERVER, [0, 0, 0, 0]),
            Self::SrandTime => (EE_SCREENS_OP_SRAND_TIME, [0, 0, 0, 0]),
            Self::Rand => (EE_SCREENS_OP_RAND, [0, 0, 0, 0]),
            Self::StartLoading { humans, seed } => (EE_SCREENS_GAME_LE_START_LOADING, [humans, seed, 0, 0]),
            Self::SaveLastOptions => (EE_SCREENS_GAME_LE_SAVE_LAST_OPTIONS, [0, 0, 0, 0]),
            Self::LobbyRejoin => (EE_SCREENS_GAME_LE_LOBBY_REJOIN, [0, 0, 0, 0]),
            Self::Disconnect => (EE_SCREENS_GAME_LE_DISCONNECT, [0, 0, 0, 0]),
            Self::RemoveHost => (EE_SCREENS_GAME_LE_REMOVE_HOST, [0, 0, 0, 0]),
            Self::RandomMapOptions => (EE_SCREENS_GAME_LE_RANDOM_MAP_OPTIONS, [0, 0, 0, 0]),
            _ => self.form_fields().expect("recorded form operation"),
        }
    }
}

/// Text lookups used by random map setup and the file picker.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum LobbyText {
    Engine(u32),
    GeneratorDisplay(u32),
    GeneratorName(u32),
    MapDisplay(LobbySource),
    MapType,
    CheckLabel(u32),
    MissingFiles,
    SelectedFile(u32),
    SavedExtension,
    ScenarioExtension,
    SavedName,
    ScenarioName,
}

/// The recording's numbers.
#[cfg(test)]
impl LobbyText {
    pub(crate) fn host_fields(self) -> (u32, u32) {
        match self {
            Self::Engine(index) => (EE_SCREENS_TEXT_LE_ENGINE, index),
            Self::GeneratorDisplay(index) => (EE_SCREENS_TEXT_LE_GENERATOR_DISPLAY, index),
            Self::GeneratorName(index) => (EE_SCREENS_TEXT_LE_GENERATOR_NAME, index),
            Self::MapDisplay(source) => (EE_SCREENS_TEXT_LE_MAP_DISPLAY, source as u32),
            Self::MapType => (EE_SCREENS_TEXT_LE_MAP_TYPE, LobbySource::Lobby as u32),
            Self::CheckLabel(control) => (EE_SCREENS_TEXT_LE_CHECK_LABEL, control),
            Self::MissingFiles => (EE_SCREENS_TEXT_LE_MISSING, 0),
            Self::SelectedFile(line) => (EE_SCREENS_TEXT_LIST_DATA, LE_LOAD_LIST << 16 | line),
            Self::SavedExtension => (EE_SCREENS_TEXT_SAVED_EXTENSION, 0),
            Self::ScenarioExtension => (EE_SCREENS_TEXT_SCENARIO_EXTENSION, 0),
            Self::SavedName => (EE_SCREENS_TEXT_LOAD_SAVED_NAME, 0),
            Self::ScenarioName => (EE_SCREENS_TEXT_LOAD_SCENARIO_NAME, 0),
        }
    }
}

/// Destinations for text supplied by the lobby controller.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum TextTarget {
    Label(u32),
    Append(u32),
    Insert { control: u32, line: u32 },
    Message,
    MapType,
    SendMapType(u32),
    BootQuestion,
    SavedName,
    ScenarioName,
    FileList,
}

/// The recording's numbers.
#[cfg(test)]
impl TextTarget {
    pub(crate) fn host_fields(self) -> (u32, u32) {
        match self {
            Self::Label(control) => (EE_SCREENS_TEXT_LABEL, control),
            Self::Append(control) => (EE_SCREENS_TEXT_COMBO_APPEND, control),
            Self::Insert { control, line } => (EE_SCREENS_TEXT_COMBO_INSERT, control << 16 | line),
            Self::Message => (EE_SCREENS_TEXT_MESSAGE, 1),
            Self::MapType => (EE_SCREENS_TEXT_LE_MAP_TYPE, LobbySource::Lobby as u32),
            Self::SendMapType(line) => (EE_SCREENS_TEXT_LE_SEND_MAP_TYPE, line),
            Self::BootQuestion => (EE_SCREENS_TEXT_LE_BOOT_QUESTION, 0),
            Self::SavedName => (EE_SCREENS_TEXT_LOAD_SAVED_NAME, 0),
            Self::ScenarioName => (EE_SCREENS_TEXT_LOAD_SCENARIO_NAME, 0),
            Self::FileList => (EE_SCREENS_TEXT_FILE_LIST, LE_FORM_LOAD << 16 | LE_LOAD_LIST),
        }
    }
}

/// The toolkit's and the game's calls of the lobby. `form` names the form a call acts on ([`LE_FORM_EVENT`]: the
/// event's). Texts are the game's UTF-8 bytes.
pub trait LobbyHost {
    /// Saved AI choices in display order, including Classic and Random.
    fn engine_choices(&self) -> &'static [u32] {
        &crate::cp_engine::engine_menu().choices
    }
    fn epoch_titles(&self, sim_world: &ee_sim::World) -> ee_sim::tech::tech_ids::EpochTitles;
    /// Execute a controller request on the specified form.
    fn call(&mut self, form: u32, request: LobbyCall, sim_world: &mut ee_sim::World) -> u32;
    fn close_form(&mut self);
    fn text(&mut self, form: u32, field: LobbyText, sim_world: &mut ee_sim::World) -> Vec<u8> {
        self.text_checked(form, field, sim_world).unwrap_or_default()
    }
    /// A text of the game, `None` when the host says it is missing.
    fn text_checked(&mut self, form: u32, field: LobbyText, sim_world: &mut ee_sim::World) -> Option<Vec<u8>>;
    /// A text into the game.
    fn put_text(&mut self, form: u32, target: TextTarget, text: &[u8], sim_world: &mut ee_sim::World);
    /// A saved game or a scenario checked: its header, then its options against the lobby's.
    fn check_file(
        &mut self,
        load: LobbyLoad,
        file: &[u8],
        directory: &[u8],
        sim_world: &mut ee_sim::World,
    ) -> LoadOutcome;
    /// A resource string.
    fn string(&mut self, id: u32) -> Vec<u8>;
    /// A combo box's `GetCurrentSelection`: whether it has one, and the value it wrote either way.
    fn selection(&mut self, form: u32, control: u32) -> (bool, u32);
    fn player(&mut self, source: LobbySource, index: u32, sim_world: &ee_sim::World) -> LobbyPlayer;
    fn put_player(&mut self, source: LobbySource, index: u32, player: &LobbyPlayer, sim_world: &ee_sim::World);
    fn options(&mut self, source: LobbySource, sim_world: &ee_sim::World) -> EeScreensLobbyOptionsRecord;
}

// ---- small helpers over the host

fn show<H: LobbyHost + ?Sized>(h: &mut H, form: u32, control: u32, shown: bool, sim_world: &mut ee_sim::World) {
    h.call(form, LobbyCall::Show { control, shown }, sim_world);
}
/// The control that changes a value, and the label in its place.
fn show_either<H: LobbyHost + ?Sized>(
    h: &mut H,
    control: u32,
    label: u32,
    shown: Shown,
    sim_world: &mut ee_sim::World,
) {
    show(h, LE_FORM_LOBBY, control, shown.edit, sim_world);
    show(h, LE_FORM_LOBBY, label, shown.label, sim_world);
}
fn label<H: LobbyHost + ?Sized>(h: &mut H, form: u32, control: u32, text: &[u8], sim_world: &mut ee_sim::World) {
    h.put_text(form, TextTarget::Label(control), text, sim_world);
}
fn select<H: LobbyHost + ?Sized>(h: &mut H, form: u32, control: u32, line: u32, sim_world: &mut ee_sim::World) {
    h.call(form, LobbyCall::ComboSelect { control, line }, sim_world);
}
fn append<H: LobbyHost + ?Sized>(h: &mut H, form: u32, control: u32, text: &[u8], sim_world: &mut ee_sim::World) {
    h.put_text(form, TextTarget::Append(control), text, sim_world);
}
/// A control's trigger event (`None`: none) on a named form or on the event's.
fn trigger<H: LobbyHost + ?Sized>(
    h: &mut H,
    form: u32,
    control: u32,
    fire: Fire,
    event: impl Into<Option<LobbyEvent>>,
    sim_world: &mut ee_sim::World,
) {
    let event = event.into();
    if form == LE_FORM_EVENT {
        h.call(form, LobbyCall::TriggerHere { control, trigger: fire, event }, sim_world);
    } else {
        h.call(form, LobbyCall::Trigger { form, control, trigger: fire, event }, sim_world);
    }
}
/// Keep each lock paired with its release at the point where we enter the host.
impl OptionsLock {
    fn acquire<H: LobbyHost + ?Sized>(self, h: &mut H, world: &mut ee_sim::World) {
        h.call(LE_FORM_LOBBY, LobbyCall::Lock(self), world);
    }

    fn release<H: LobbyHost + ?Sized>(self, h: &mut H, world: &mut ee_sim::World) {
        h.call(LE_FORM_LOBBY, LobbyCall::Unlock(self), world);
    }
}
pub(crate) fn read_options<H: LobbyHost + ?Sized, R>(
    h: &mut H,
    run: impl FnOnce(&mut H, &mut ee_sim::World) -> R,
    sim_world: &mut ee_sim::World,
) -> R {
    crate::ui_host::game_calls::with_lobby_options(
        h,
        |h, sim_world| OptionsLock::Read.acquire(h, sim_world),
        |h, sim_world| OptionsLock::Read.release(h, sim_world),
        run,
        sim_world,
    )
}
fn write_options<H: LobbyHost + ?Sized>(
    h: &mut H,
    run: impl FnOnce(&mut H, &mut ee_sim::World),
    sim_world: &mut ee_sim::World,
) {
    crate::ui_host::game_calls::with_lobby_options(
        h,
        |h, sim_world| OptionsLock::Write.acquire(h, sim_world),
        |h, sim_world| OptionsLock::Write.release(h, sim_world),
        run,
        sim_world,
    );
}
fn rule<H: LobbyHost + ?Sized>(h: &mut H, rule: LobbyRule, sim_world: &mut ee_sim::World) -> u32 {
    h.call(LE_FORM_LOBBY, LobbyCall::Rule(rule), sim_world)
}
/// The unit limits there are to choose from, from the least to the most.
pub(crate) fn unit_limits<H: LobbyHost + ?Sized>(h: &mut H, sim_world: &mut ee_sim::World) -> Vec<u32> {
    let count = rule(h, LobbyRule::UnitLimits, sim_world);
    (0..count).map(|i| rule(h, LobbyRule::UnitLimit(i), sim_world)).collect()
}
fn is_server<H: LobbyHost + ?Sized>(h: &mut H, sim_world: &mut ee_sim::World) -> bool {
    h.call(LE_FORM_LOBBY, LobbyCall::IsServer, sim_world) != 0
}
fn message<H: LobbyHost + ?Sized>(h: &mut H, text: &[u8], sim_world: &mut ee_sim::World) {
    h.put_text(LE_FORM_LOBBY, TextTarget::Message, text, sim_world);
}
fn player_info<H: LobbyHost + ?Sized>(
    h: &mut H,
    field: SlotField,
    slot: u32,
    value: u32,
    sim_world: &mut ee_sim::World,
) {
    h.call(LE_FORM_LOBBY, LobbyCall::PlayerInfo { field, slot, value }, sim_world);
}
fn lobby_player<H: LobbyHost + ?Sized>(h: &mut H, index: u32, sim_world: &ee_sim::World) -> LobbyPlayer {
    h.player(LobbySource::Lobby, index as u32, sim_world)
}
fn put_lobby_player<H: LobbyHost + ?Sized>(h: &mut H, index: u32, p: &LobbyPlayer, sim_world: &ee_sim::World) {
    h.put_player(LobbySource::Lobby, index as u32, p, sim_world);
}
fn number(value: i64) -> Vec<u8> {
    value.to_string().into_bytes()
}
/// `sprintf("%ld", x)` of an `unsigned long` (a Windows `long`: 32 bits, signed).
fn number_u(value: u32) -> Vec<u8> {
    number(value as u32 as i32 as i64)
}
/// The game variants' selectable flags (the variant box's lines).
fn selectable_variants<H: LobbyHost + ?Sized>(h: &mut H, sim_world: &mut ee_sim::World) -> Vec<bool> {
    let n = rule(h, LobbyRule::Variants, sim_world);
    (0..n).map(|i| rule(h, LobbyRule::VariantSelectable(i), sim_world) != 0).collect()
}

/// A slot and the lobby's context as the row decisions read them.
fn slot_view(p: &LobbyPlayer) -> EeScreensLobbySlot {
    EeScreensLobbySlot { kind: p.r.kind, slot: p.r.slot, is_local: p.r.is_local, is_ready: p.r.is_ready, b36: p.r.b36 }
}
fn context_view<H: LobbyHost + ?Sized>(
    h: &mut H,
    host: &LobbyPlayer,
    sim_world: &mut ee_sim::World,
) -> EeScreensLobbyContext {
    let server = is_server(h, sim_world);
    let o = h.options(LobbySource::Lobby, sim_world);
    EeScreensLobbyContext { server, multiplayer: o.multiplayer, load_type: o.load_type, host_ready: host.r.is_ready }
}

// ---- the rows

/// `LobbyShowPlayer`: a slot's row, or the part of it that shows one value (the kind: the type box, the name and the
/// engine; the ping has no control).
pub fn show_player<H: LobbyHost + ?Sized>(
    h: &mut H,
    s: &RefCell<LobbyForm>,
    p: &LobbyPlayer,
    host: &LobbyPlayer,
    part: Option<SlotField>,
    sim_world: &mut ee_sim::World,
) {
    const F: u32 = LE_FORM_LOBBY;
    if h.call(F, LobbyCall::FormVisible(F), sim_world) == 0 {
        return;
    }
    let c = context_view(h, host, sim_world);
    let plan = players::player_plan(&slot_view(p), &c);
    let slot = p.r.slot;
    let shows = |field: SlotField| part.is_none_or(|part| part == field);
    if shows(SlotField::Kind) {
        if is_server(h, sim_world) {
            show_row(h, s, true, p, host, sim_world);
        } else {
            show_row(h, s, false, p, host, sim_world);
        }
        show_name(h, p, host, sim_world);
    }
    if shows(SlotField::Ready) {
        show_either(h, slot.wrapping_add(LE_READY), slot.wrapping_add(LE_READY_BITMAP), plan.ready, sim_world);
        h.call(F, LobbyCall::SetCheckbox { control: slot.wrapping_add(LE_READY), checked: p.r.is_ready }, sim_world);
    }
    if shows(SlotField::Colour) {
        show_either(h, slot.wrapping_add(LE_COLOUR), slot.wrapping_add(LE_COLOUR_LABEL), plan.colour, sim_world);
        if h.call(F, LobbyCall::HasTrigger { control: slot.wrapping_add(LE_COLOUR), trigger: Fire::RightUp }, sim_world)
            != 0
        {
            if let Some(c) = s.borrow_mut().colours.get_mut(slot as usize) {
                *c = p.r.color;
            }
        }
    }
    if shows(SlotField::Team) {
        show_either(h, slot.wrapping_add(LE_TEAM), slot.wrapping_add(LE_TEAM_LABEL), plan.team, sim_world);
        let text = if p.r.team == 0 { b"-".to_vec() } else { number_u(p.r.team) };
        let team = lobby_player(h, p.r.slot, sim_world).r.team;
        let (ok, selection) = h.selection(F, slot.wrapping_add(LE_TEAM));
        if !ok || selection != team {
            select(h, F, slot.wrapping_add(LE_TEAM), team, sim_world);
        }
        label(h, F, slot.wrapping_add(LE_TEAM_LABEL), &text, sim_world);
    }
    if shows(SlotField::Citizens) {
        show_either(h, slot.wrapping_add(LE_CITIZENS), slot.wrapping_add(LE_CITIZENS_LABEL), plan.citizens, sim_world);
        select(h, F, slot.wrapping_add(LE_CITIZENS), p.r.citizens.wrapping_sub(1), sim_world);
        label(h, F, slot.wrapping_add(LE_CITIZENS_LABEL), &number_u(p.r.citizens), sim_world);
    }
    if shows(SlotField::Engine) || part == Some(SlotField::Kind) {
        show_engine(h, p, host, sim_world);
    }
}

/// `LobbyShowHostRow` (`host_view`) or `LobbyShowClientRow`: the type box (refilled when its menu changes), the name
/// label's text, which controls are editable.
fn show_row<H: LobbyHost + ?Sized>(
    h: &mut H,
    s: &RefCell<LobbyForm>,
    host_view: bool,
    p: &LobbyPlayer,
    host: &LobbyPlayer,
    sim_world: &mut ee_sim::World,
) {
    const F: u32 = LE_FORM_LOBBY;
    let c = context_view(h, host, sim_world);
    let v = slot_view(p);
    let row = if host_view { players::host_row(&v, &c) } else { players::client_row(&v, &c) };
    let slot = p.r.slot as usize;
    let menu = s.borrow_mut().menus[slot];
    if menu != Some(row.menu) {
        fill_player_types(h, row.menu, p, (slot as u32).wrapping_add(LE_TYPE), sim_world);
        s.borrow_mut().menus[slot] = Some(row.menu);
    }
    let name = (slot as u32).wrapping_add(LE_NAME);
    let text = slot_text(h, row.text, p);
    label(h, F, name, &text, sim_world);
    show_row_controls(h, p.r.slot as u32, row.controls, sim_world);
}

fn slot_text<H: LobbyHost + ?Sized>(h: &mut H, text: SlotText, p: &LobbyPlayer) -> Vec<u8> {
    let id = match text {
        SlotText::Name => return p.name.clone(),
        SlotText::Open => LE_IDS_OPEN,
        SlotText::Computer => LE_IDS_COMPUTER,
        SlotText::Closed => LE_IDS_CLOSED,
        SlotText::Observe => LE_IDS_OBSERVE,
    };
    h.string(id)
}

/// `LobbyFillPlayerTypes`: the type box's lines of a menu, then the slot's type selected.
fn fill_player_types<H: LobbyHost + ?Sized>(
    h: &mut H,
    menu: TypeMenu,
    p: &LobbyPlayer,
    control: u32,
    sim_world: &mut ee_sim::World,
) {
    const F: u32 = LE_FORM_LOBBY;
    h.call(F, LobbyCall::ComboClear(control), sim_world);
    for &(line, _) in menu.lines() {
        let text = slot_text(h, line, p);
        append(h, F, control, &text, sim_world);
    }
    // LobbySelectPlayerType: the line without firing the box's change event
    h.call(F, LobbyCall::TypeSelect { control, line: menu.line_of(p.r.kind) }, sim_world);
}

/// `LobbyShowRowControls`: the ready, team, colour and bonus pairs (label, control); an editable team box gets its
/// change event.
fn show_row_controls<H: LobbyHost + ?Sized>(
    h: &mut H,
    slot: u32,
    controls: [RowControl; 4],
    sim_world: &mut ee_sim::World,
) {
    const F: u32 = LE_FORM_LOBBY;
    let pairs = [
        (LE_READY_BITMAP, LE_READY),
        (LE_TEAM_LABEL, LE_TEAM),
        (LE_COLOUR_LABEL, LE_COLOUR),
        (LE_CITIZENS_LABEL, LE_CITIZENS),
    ];
    for (k, (first, second)) in pairs.into_iter().enumerate() {
        show(h, F, slot.wrapping_add(first), controls[k] == RowControl::Label, sim_world);
        show(h, F, slot.wrapping_add(second), controls[k] == RowControl::Edit, sim_world);
        if k == 1 {
            let event = if controls[1] == RowControl::Edit { Some(LobbyEvent::Team) } else { None };
            trigger(h, F, slot.wrapping_add(LE_TEAM), Fire::Selection, event, sim_world);
        }
    }
}

/// `LobbyShowName`: select the type box or the name label.
fn show_name<H: LobbyHost + ?Sized>(h: &mut H, p: &LobbyPlayer, host: &LobbyPlayer, sim_world: &mut ee_sim::World) {
    const F: u32 = LE_FORM_LOBBY;
    let c = context_view(h, host, sim_world);
    let plan = players::name_plan(&slot_view(p), &c);
    let slot = p.r.slot as u32;
    show(h, F, slot.wrapping_add(LE_TYPE), plan.box_shown, sim_world);
    show(h, F, slot.wrapping_add(LE_NAME), plan.label_shown, sim_world);
}

/// `LobbyFillEngineBox`: the engines past the box's lines appended.
fn fill_engine_box<H: LobbyHost + ?Sized>(h: &mut H, control: u32, sim_world: &mut ee_sim::World) {
    let lines = h.call(LE_FORM_LOBBY, LobbyCall::ComboLines(control), sim_world);
    for &choice in h.engine_choices().iter().skip(lines as usize) {
        let text = h.text(LE_FORM_LOBBY, LobbyText::Engine(choice), sim_world);
        append(h, LE_FORM_LOBBY, control, &text, sim_world);
    }
}

/// `LobbyShowEngine`: a computer row's engine, the host's box or the label.
fn show_engine<H: LobbyHost + ?Sized>(h: &mut H, p: &LobbyPlayer, host: &LobbyPlayer, sim_world: &mut ee_sim::World) {
    const F: u32 = LE_FORM_LOBBY;
    if p.r.slot >= 16 {
        return;
    }
    let slot = p.r.slot as u32;
    let choices = h.engine_choices();
    let line = players::engine_line(p.r.engine, choices);
    fill_engine_box(h, slot + LE_ENGINE, sim_world);
    let c = context_view(h, host, sim_world);
    let plan = players::player_plan(&slot_view(p), &c);
    show_either(h, slot + LE_ENGINE, slot + LE_ENGINE_LABEL, plan.engine, sim_world);
    let (ok, selection) = h.selection(F, slot + LE_ENGINE);
    if !ok || selection != line {
        select(h, F, slot + LE_ENGINE, line, sim_world);
    }
    let text = h.text(F, LobbyText::Engine(choices[line as usize]), sim_world);
    label(h, F, slot + LE_ENGINE_LABEL, &text, sim_world);
}

/// `LobbyUpdatePlayer`: one slot's row, or the part of it that shows one value, from the lobby options.
pub fn update_player<H: LobbyHost + ?Sized>(
    h: &mut H,
    s: &RefCell<LobbyForm>,
    slot: i32,
    part: Option<SlotField>,
    sim_world: &mut ee_sim::World,
) {
    read_options(
        h,
        |h, sim_world| {
            let p = lobby_player(h, slot as u32, sim_world);
            let host = lobby_player(h, 0, sim_world);
            show_player(h, s, &p, &host, part, sim_world);
        },
        sim_world,
    );
}

// ---- the game options

/// A box shown and its label hidden, or the other way round.
fn show_option_row<H: LobbyHost + ?Sized>(
    h: &mut H,
    edit: bool,
    control: u32,
    text: u32,
    sim_world: &mut ee_sim::World,
) {
    show_either(h, control, text, if edit { Shown::EDIT } else { Shown::LABEL }, sim_world);
}
/// A map row (the leading label too) hidden, editable or a label.
fn show_map_row<H: LobbyHost + ?Sized>(
    h: &mut H,
    row: OptionRow,
    label0: u32,
    control: u32,
    text: u32,
    sim_world: &mut ee_sim::World,
) {
    let hidden = row == OptionRow::Hidden;
    show(h, LE_FORM_LOBBY, label0, !hidden, sim_world);
    if hidden {
        show_either(h, control, text, Shown::NEITHER, sim_world);
    } else {
        show_option_row(h, row == OptionRow::Edit, control, text, sim_world);
    }
}

/// `LobbyShowGameOptions`: the options of `source` (the lobby's, or the game type's copy) as editable boxes for the
/// host before ready (random maps only) or labels; record games and victory stay hidden.
pub fn show_game_options<H: LobbyHost + ?Sized>(
    h: &mut H,
    source: LobbySource,
    host: &LobbyPlayer,
    sim_world: &mut ee_sim::World,
) {
    const F: u32 = LE_FORM_LOBBY;
    let o = &h.options(source, sim_world);
    let g = h.options(LobbySource::Lobby, sim_world);
    let ready = host.r.is_ready;
    let server = is_server(h, sim_world);
    if h.call(F, LobbyCall::CurrentFormIs(F), sim_world) == 0 {
        return;
    }
    const FLAGS: [(u32, u32, u32); OPTION_FLAGS] = [
        (LE_CHECK_RECORD, LE_BITMAP_RECORD, LE_LABEL_RECORD),
        (LE_CHECK_CUSTOM, LE_BITMAP_CUSTOM, LE_LABEL_CUSTOM),
        (LE_CHECK_REVEAL, LE_BITMAP_REVEAL, LE_LABEL_REVEAL),
        (LE_CHECK_LOCK_TEAMS, LE_BITMAP_LOCK_TEAMS, LE_LABEL_LOCK_TEAMS),
        (LE_CHECK_LOCK_SPEED, LE_BITMAP_LOCK_SPEED, LE_LABEL_LOCK_SPEED),
        (LE_CHECK_CHEATS, LE_BITMAP_CHEATS, LE_LABEL_CHEATS),
    ];
    let flags = [o.record_games, o.custom_civs, o.reveal_map, o.lock_teams, o.lock_speed, o.cheat_codes];
    let (type_selected, type_selection) = h.selection(F, LE_GAME_TYPE);
    let found = h.call(F, LobbyCall::FindGenerator(source), sim_world);
    let (epoch_selected, _) = h.selection(F, LE_EPOCH_START);
    let mut v = EeScreensLobbyOptionsView {
        load_type: o.load_type,
        lobby_load_type: g.load_type,
        server,
        host_ready: ready,
        lobby_multiplayer: g.multiplayer,
        options_multiplayer: o.multiplayer,
        type_selected,
        type_selection: type_selection as u32,
        map_found: found & 0x8000_0000 == 0,
        map_line: (found & 0x7fff_ffff) as u32,
        epoch_selected,
        unit_line: options::unit_limit_line(o.unit_limit, &unit_limits(h, sim_world)),
        wonders: o.wonders,
        flags,
        checked: [false; OPTION_FLAGS],
    };
    for (i, f) in FLAGS.iter().enumerate() {
        v.checked[i] = h.call(F, LobbyCall::Checkbox(f.0), sim_world) != 0;
    }
    let plan = options::show_options(&v);
    if plan.set_type_line {
        select(h, F, LE_GAME_TYPE, plan.type_line as u32, sim_world);
    }
    let text = plan.type_label.map_or_else(Vec::new, |source| h.string(LE_IDS_GAME_TYPES[source as usize]));
    label(h, F, LE_GAME_TYPE_LABEL, &text, sim_world);
    show_option_row(h, plan.type_editable, LE_GAME_TYPE, LE_GAME_TYPE_LABEL, sim_world);
    select(h, F, LE_MAP_SIZE, o.map_size as u32, sim_world);
    let (_, size) = h.selection(F, LE_MAP_SIZE);
    let sizes = rule(h, LobbyRule::MapSizes, sim_world);
    let id = rule(h, LobbyRule::MapSizeName(if size < sizes { size } else { 0 }), sim_world);
    let text = h.string(id);
    label(h, F, LE_MAP_SIZE_LABEL, &text, sim_world);
    show_map_row(h, plan.map_rows, LE_MAP_SIZE_LABEL0, LE_MAP_SIZE, LE_MAP_SIZE_LABEL, sim_world);
    if plan.set_map_line {
        select(h, F, LE_MAP_TYPE, plan.map_line as u32, sim_world);
    }
    let text = h.text(F, LobbyText::MapDisplay(source), sim_world);
    label(h, F, LE_MAP_TYPE_LABEL, &text, sim_world);
    show_map_row(h, plan.map_rows, LE_MAP_TYPE_LABEL0, LE_MAP_TYPE, LE_MAP_TYPE_LABEL, sim_world);
    if plan.scenario_info {
        let text = h.text(F, LobbyText::MapType, sim_world);
        label(h, F, LE_SCENARIO_INFO, &text, sim_world);
    }
    show(h, F, LE_SCENARIO_INFO, plan.scenario_info, sim_world);
    show(h, F, LE_SCENARIO_INFO_LABEL, plan.scenario_info, sim_world);
    let edit = plan.editable;
    select(h, F, LE_RESOURCES, o.resources as u32, sim_world);
    let id = rule(h, LobbyRule::ResourceLevelName(o.resources as u32), sim_world);
    let text = h.string(id);
    label(h, F, LE_RESOURCES_LABEL, &text, sim_world);
    show_option_row(h, edit, LE_RESOURCES, LE_RESOURCES_LABEL, sim_world);
    let titles = h.epoch_titles(sim_world);
    let text = h.string(titles.title_id(o.epoch_start) as u32);
    label(h, F, LE_EPOCH_START_LABEL, &text, sim_world);
    if plan.set_epoch_start {
        select(h, F, LE_EPOCH_START, o.epoch_start as u32, sim_world);
    }
    show_option_row(h, edit, LE_EPOCH_START, LE_EPOCH_START_LABEL, sim_world);
    let text = h.string(titles.title_id(o.epoch_end) as u32);
    label(h, F, LE_EPOCH_END_LABEL, &text, sim_world);
    show_option_row(h, edit, LE_EPOCH_END, LE_EPOCH_END_LABEL, sim_world);
    select(h, F, LE_UNIT_LIMIT, plan.unit_line as u32, sim_world);
    label(h, F, LE_UNIT_LIMIT_LABEL, &number_u(o.unit_limit), sim_world);
    show_option_row(h, edit, LE_UNIT_LIMIT, LE_UNIT_LIMIT_LABEL, sim_world);
    select(h, F, LE_WONDERS, o.wonders as u32, sim_world);
    let text = if plan.wonders_number { number_u(o.wonders) } else { h.string(LE_IDS_OFF) };
    label(h, F, LE_WONDERS_LABEL, &text, sim_world);
    show_option_row(h, edit, LE_WONDERS, LE_WONDERS_LABEL, sim_world);
    let selectable = selectable_variants(h, sim_world);
    select(h, F, LE_VARIANT, options::variant_line(&selectable, o.variant) as u32, sim_world);
    let id = rule(h, LobbyRule::VariantName(o.variant as u32), sim_world);
    let text = h.string(id);
    label(h, F, LE_VARIANT_LABEL, &text, sim_world);
    show_option_row(h, edit, LE_VARIANT, LE_VARIANT_LABEL, sim_world);
    select(h, F, LE_DIFFICULTY, o.difficulty as u32, sim_world);
    let n = rule(h, LobbyRule::Difficulties, sim_world);
    let id =
        rule(h, LobbyRule::DifficultyName(if (o.difficulty as u32) < n { o.difficulty as u32 } else { 0 }), sim_world);
    let text = h.string(id);
    label(h, F, LE_DIFFICULTY_LABEL, &text, sim_world);
    show_option_row(h, edit, LE_DIFFICULTY, LE_DIFFICULTY_LABEL, sim_world);
    select(h, F, LE_SPEED, o.speed as u32, sim_world);
    let n = rule(h, LobbyRule::Speeds, sim_world);
    let id = rule(h, LobbyRule::SpeedName(if (o.speed as u32) < n { o.speed as u32 } else { 0 }), sim_world);
    let text = h.string(id);
    label(h, F, LE_SPEED_LABEL, &text, sim_world);
    show_option_row(h, edit, LE_SPEED, LE_SPEED_LABEL, sim_world);
    // the check boxes: the box set when it differs, the label text; record games stay hidden, the cheat
    // codes row follows the plan (a multiplayer game keeps it as it is)
    for (i, f) in FLAGS.iter().enumerate() {
        if plan.set_checked[i] {
            h.call(F, LobbyCall::SetCheckbox { control: f.0, checked: flags[i] }, sim_world);
        }
        let text = h.text_checked(F, LobbyText::CheckLabel(f.0), sim_world).unwrap_or_default();
        label(h, F, f.2, &text, sim_world);
        let row = if i == 0 {
            OptionRow::Hidden
        } else if i == OPTION_FLAGS - 1 {
            plan.cheats_row
        } else if edit {
            OptionRow::Edit
        } else {
            OptionRow::Label
        };
        let (shown, labelled) = match row {
            OptionRow::Hidden => (false, false),
            OptionRow::Edit => (true, false),
            OptionRow::Label => (false, true),
            OptionRow::Keep => continue,
        };
        show(h, F, f.0, shown, sim_world);
        show(h, F, f.1, labelled, sim_world);
        show(h, F, f.2, labelled, sim_world);
    }
    h.call(F, LobbyCall::SetCheckbox { control: LE_CHECK_VICTORY, checked: true }, sim_world);
    show(h, F, LE_CHECK_VICTORY, false, sim_world);
    show(h, F, LE_BITMAP_VICTORY, false, sim_world);
    show(h, F, LE_LABEL_VICTORY, false, sim_world);
}

/// `LobbyUpdateGameOptions`: the options shown from the lobby options.
pub fn update_game_options<H: LobbyHost + ?Sized>(h: &mut H, sim_world: &mut ee_sim::World) {
    read_options(
        h,
        |h, sim_world| {
            let host = lobby_player(h, 0, sim_world);
            show_game_options(h, LobbySource::Lobby, &host, sim_world);
        },
        sim_world,
    );
}

/// `LobbyRefresh`: every slot and the options, then the form.
fn refresh<H: LobbyHost + ?Sized>(h: &mut H, s: &RefCell<LobbyForm>, sim_world: &mut ee_sim::World) {
    read_options(
        h,
        |h, sim_world| {
            let host = lobby_player(h, 0, sim_world);
            for i in 0..16 {
                let p = lobby_player(h, i, sim_world);
                show_player(h, s, &p, &host, None, sim_world);
            }
            show_game_options(h, LobbySource::Lobby, &host, sim_world);
        },
        sim_world,
    );
    update_form(h, s, sim_world);
}

/// `LobbyUpdateEpochEnd`: the end epoch box trimmed or refilled to the epochs from the chosen start on.
fn update_epoch_end<H: LobbyHost + ?Sized>(
    h: &mut H,
    titles: &ee_sim::tech::tech_ids::EpochTitles,
    sim_world: &mut ee_sim::World,
) {
    const F: u32 = LE_FORM_LOBBY;
    let (ok, selection) = h.selection(F, LE_EPOCH_START);
    if !ok {
        return;
    }
    let epochs = titles.count;
    let first = if selection == epochs as u32 { 0 } else { selection as i32 }; // random: every epoch
    let limit = epochs.wrapping_sub(h.call(F, LobbyCall::ComboLines(LE_EPOCH_END), sim_world) as i32);
    if first > limit {
        for _ in limit..first {
            h.call(F, LobbyCall::RemoveFirstLine(LE_EPOCH_END), sim_world);
        }
    } else if first < limit {
        let mut i = limit - 1;
        while i >= first {
            let text = h.string(titles.title_id(i) as u32);
            h.put_text(F, TextTarget::Insert { control: LE_EPOCH_END, line: 0 }, &text, sim_world);
            i -= 1;
        }
    }
}

/// `LobbyUpdateForm`: the end epoch, the local slots' (and the host's option) events, the form enabled.
pub fn update_form<H: LobbyHost + ?Sized>(h: &mut H, s: &RefCell<LobbyForm>, sim_world: &mut ee_sim::World) {
    const F: u32 = LE_FORM_LOBBY;
    if h.call(F, LobbyCall::FormVisible(F), sim_world) == 0 {
        return;
    }
    read_options(
        h,
        |h, sim_world| {
            let titles = h.epoch_titles(sim_world);
            update_epoch_end(h, &titles, sim_world);
            let o = h.options(LobbySource::Lobby, sim_world);
            let mut end = o.epoch_end;
            if o.epoch_start != titles.count {
                end = end.wrapping_sub(o.epoch_start);
            }
            select(h, F, LE_EPOCH_END, end as u32, sim_world);
            for i in 0..16 {
                if lobby_player(h, i, sim_world).r.is_local {
                    set_player_events(h, s, i as u32, sim_world);
                }
            }
            if is_server(h, sim_world) {
                set_game_option_events(h, sim_world);
                set_host_events(h, sim_world);
            }
        },
        sim_world,
    );
}

/// `LobbySetPlayerEvents`: a slot's type, colour (both clicks: the slot's default colour), team and ready events.
fn set_player_events<H: LobbyHost + ?Sized>(
    h: &mut H,
    s: &RefCell<LobbyForm>,
    slot: u32,
    sim_world: &mut ee_sim::World,
) {
    const F: u32 = LE_FORM_LOBBY;
    trigger(h, F, slot + LE_TYPE, Fire::Selection, LobbyEvent::PlayerType, sim_world);
    let colour = rule(h, LobbyRule::DefaultColour(slot), sim_world);
    s.borrow_mut().colours[slot as usize] = colour as u32;
    trigger(h, F, slot + LE_COLOUR, Fire::ButtonUp, LobbyEvent::ColourUp, sim_world);
    trigger(h, F, slot + LE_COLOUR, Fire::RightUp, LobbyEvent::ColourDown, sim_world);
    trigger(h, F, slot + LE_TEAM, Fire::Selection, LobbyEvent::Team, sim_world);
    trigger(h, F, slot + LE_READY, Fire::ButtonUp, LobbyEvent::Ready, sim_world);
}

/// `LobbySetHostEvents`: the type boxes of slots 1 to 15, every slot's citizens box and engine box (filled).
fn set_host_events<H: LobbyHost + ?Sized>(h: &mut H, sim_world: &mut ee_sim::World) {
    const F: u32 = LE_FORM_LOBBY;
    for i in 31..46 {
        trigger(h, F, i, Fire::Selection, LobbyEvent::PlayerType, sim_world);
    }
    for i in LE_CITIZENS..LE_CITIZENS + 16 {
        trigger(h, F, i, Fire::Selection, LobbyEvent::Citizens, sim_world);
    }
    for i in LE_ENGINE..LE_ENGINE + 16 {
        fill_engine_box(h, i, sim_world);
        trigger(h, F, i, Fire::Selection, LobbyEvent::Engine, sim_world);
    }
}

/// `LobbySetGameOptionEvents`: the host's option boxes and check boxes.
fn set_game_option_events<H: LobbyHost + ?Sized>(h: &mut H, sim_world: &mut ee_sim::World) {
    const F: u32 = LE_FORM_LOBBY;
    let boxes = [
        (LE_GAME_TYPE, LobbyEvent::GameType),
        (LE_MAP_SIZE, LobbyEvent::MapSize),
        (LE_MAP_TYPE, LobbyEvent::MapType),
        (LE_RESOURCES, LobbyEvent::Resources),
        (LE_EPOCH_START, LobbyEvent::EpochStart),
        (LE_EPOCH_END, LobbyEvent::EpochEnd),
        (LE_UNIT_LIMIT, LobbyEvent::UnitLimit),
        (LE_WONDERS, LobbyEvent::Wonders),
        (LE_VARIANT, LobbyEvent::Variant),
        (LE_DIFFICULTY, LobbyEvent::Difficulty),
        (LE_SPEED, LobbyEvent::Speed),
    ];
    for (control, event) in boxes {
        trigger(h, F, control, Fire::Selection, event, sim_world);
    }
    let checks = [
        (LE_CHECK_RECORD, LobbyEvent::RecordGames),
        (LE_CHECK_REVEAL, LobbyEvent::RevealMap),
        (LE_CHECK_CUSTOM, LobbyEvent::CustomCivs),
        (LE_CHECK_LOCK_TEAMS, LobbyEvent::LockTeams),
        (LE_CHECK_LOCK_SPEED, LobbyEvent::LockSpeed),
        (LE_CHECK_CHEATS, LobbyEvent::CheatCodes),
        (LE_CHECK_VICTORY, LobbyEvent::Victory),
    ];
    for (control, event) in checks {
        trigger(h, F, control, Fire::Checked, event, sim_world);
        trigger(h, F, control, Fire::Unchecked, event, sim_world);
    }
}

/// `LobbyOpen`: the boxes filled (citizens, teams, map sizes and types, resources, epochs, unit limits, wonders,
/// variants, difficulties, speeds, game types), the type menus forgotten, the engine column's header.
fn lobby_open<H: LobbyHost + ?Sized>(h: &mut H, s: &RefCell<LobbyForm>, sim_world: &mut ee_sim::World) {
    const F: u32 = LE_FORM_EVENT;
    for i in LE_CITIZENS..LE_CITIZENS + 16 {
        for j in 1..=20 {
            append(h, F, i, &number(j), sim_world);
        }
    }
    for i in LE_TEAM..LE_TEAM + 16 {
        append(h, F, i, b"-", sim_world);
        for j in 1..=4 {
            append(h, F, i, &number(j), sim_world);
        }
    }
    let sizes = rule(h, LobbyRule::MapSizes, sim_world);
    for k in 0..sizes {
        let id = rule(h, LobbyRule::MapSizeName(k), sim_world);
        let text = h.string(id);
        append(h, F, LE_MAP_SIZE, &text, sim_world);
    }
    let generators = rule(h, LobbyRule::Generators, sim_world);
    for j in 0..generators {
        let text = h.text(F, LobbyText::GeneratorDisplay(j), sim_world);
        append(h, F, LE_MAP_TYPE, &text, sim_world);
    }
    let levels = rule(h, LobbyRule::ResourceLevels, sim_world);
    for j in 0..levels {
        let id = rule(h, LobbyRule::ResourceLevelName(j), sim_world);
        let text = h.string(id);
        append(h, F, LE_RESOURCES, &text, sim_world);
    }
    let titles = h.epoch_titles(sim_world);
    let epochs = titles.count;
    for j in 0..=epochs {
        let text = h.string(titles.title_id(j) as u32); // every epoch, then "Random Epoch"
        append(h, F, LE_EPOCH_START, &text, sim_world);
    }
    for j in 0..epochs {
        let text = h.string(titles.title_id(j) as u32);
        append(h, F, LE_EPOCH_END, &text, sim_world);
    }
    for limit in unit_limits(h, sim_world) {
        append(h, F, LE_UNIT_LIMIT, &number(limit.into()), sim_world);
    }
    let text = h.string(LE_IDS_OFF);
    append(h, F, LE_WONDERS, &text, sim_world);
    let wonders = rule(h, LobbyRule::WondersMaximum, sim_world);
    for j in 1..=wonders {
        append(h, F, LE_WONDERS, &number(j as i64), sim_world);
    }
    let variants = rule(h, LobbyRule::Variants, sim_world);
    for j in 0..variants {
        if rule(h, LobbyRule::VariantSelectable(j), sim_world) != 0 {
            let id = rule(h, LobbyRule::VariantName(j), sim_world);
            let text = h.string(id);
            append(h, F, LE_VARIANT, &text, sim_world);
        }
    }
    let n = rule(h, LobbyRule::Difficulties, sim_world);
    for k in 0..n {
        let id = rule(h, LobbyRule::DifficultyName(k), sim_world);
        let text = h.string(id);
        append(h, F, LE_DIFFICULTY, &text, sim_world);
    }
    let n = rule(h, LobbyRule::Speeds, sim_world);
    for k in 0..n {
        let id = rule(h, LobbyRule::SpeedName(k), sim_world);
        let text = h.string(id);
        append(h, F, LE_SPEED, &text, sim_world);
    }
    for id in LE_IDS_GAME_TYPES {
        let text = h.string(id);
        append(h, F, LE_GAME_TYPE, &text, sim_world);
    }
    s.borrow_mut().menus = [None; 16];
    for i in 0..16 {
        show(h, F, LE_ENGINE + i, false, sim_world);
        show(h, F, LE_ENGINE_LABEL + i, false, sim_world);
    }
}

/// The single-player Random Map screen opened.
fn activate<H: LobbyHost + ?Sized>(h: &mut H, s: &RefCell<LobbyForm>, sim_world: &mut ee_sim::World) {
    const F: u32 = LE_FORM_EVENT;
    lobby_open(h, s, sim_world);
    trigger(h, F, LE_CANCEL, Fire::ButtonUp, LobbyEvent::Cancel, sim_world);
    trigger(h, F, LE_START, Fire::ButtonUp, LobbyEvent::Start, sim_world);
    show(h, F, LE_START, true, sim_world);
}

// ---- the start check, the loads

/// `LobbyCheckStart`: whether the game may start (a loaded game's file opens and matches; the players, colours,
/// teams and ready boxes), each reason shown.
fn check_start<H: LobbyHost + ?Sized>(h: &mut H, sim_world: &mut ee_sim::World) -> bool {
    let o = h.options(LobbySource::Lobby, sim_world);
    let mut load_ok = true;
    if o.load_type != 0 {
        let directory: &[u8] = if o.load_type == 2 { b"Saved Games\\" } else { b"Scenarios\\" };
        let file = h.text(LE_FORM_LOBBY, LobbyText::MapType, sim_world);
        let outcome = h.check_file(LobbyLoad::Start, &file, directory, sim_world);
        load_problem(h, outcome, sim_world);
        load_ok = outcome == LoadOutcome::Loaded;
    }
    let mut slots = [EeScreensLobbyStartSlot::default(); 16];
    for (i, slot) in slots.iter_mut().enumerate() {
        let p = lobby_player(h, i as u32, sim_world);
        *slot = EeScreensLobbyStartSlot { kind: p.r.kind, color: p.r.color, team: p.r.team, ready: p.r.is_ready };
    }
    let start = options::start_check(o.load_type, load_ok, o.multiplayer, &slots);
    for problem in start.problems {
        let text = h.string(match problem {
            StartProblem::NeedHuman => 10058,
            StartProblem::OnePlayerMultiplayer => 10009,
            StartProblem::OnePlayer => 10063,
            StartProblem::SameColour => 10016,
            StartProblem::SameTeam => 30411,
            StartProblem::NotReady => 10041,
        });
        message(h, &text, sim_world);
    }
    start.result
}

/// A load check's or header's problem shown: the file not found, a read error, the options' missing lines.
fn load_problem<H: LobbyHost + ?Sized>(h: &mut H, outcome: LoadOutcome, sim_world: &mut ee_sim::World) {
    let text = match outcome {
        LoadOutcome::NotFound => h.string(LE_IDS_NOT_FOUND),
        LoadOutcome::ReadError => h.string(LE_IDS_READ_ERROR),
        LoadOutcome::Mismatch => h.text(LE_FORM_LOBBY, LobbyText::MissingFiles, sim_world),
        LoadOutcome::Loaded => return,
    };
    message(h, &text, sim_world);
}

/// `LobbyFindFile`: the load screen's Load: the picked file's header checked against the lobby's options, its
/// options and players applied; the load screen closed. `kErrorOK` (0) with its name.
fn find_file<H: LobbyHost + ?Sized>(
    h: &mut H,
    s: &RefCell<LobbyForm>,
    directory: &[u8],
    extension: &[u8],
    load_type: u32,
    sim_world: &mut ee_sim::World,
) -> Option<Vec<u8>> {
    let mut done = false;
    let mut result: i32 = 1;
    let mut name = Vec::new();
    write_options(
        h,
        |h, sim_world| {
            let selection = h.call(
                LE_FORM_LOAD,
                LobbyCall::FormListSelected { list_form: LE_FORM_LOAD + 1, control: LE_LOAD_LIST },
                sim_world,
            );
            if selection != u32::MAX {
                let picked = h.text(LE_FORM_LOAD, LobbyText::SelectedFile(selection), sim_world);
                let file = [&picked[..], extension].concat();
                let outcome = h.check_file(LobbyLoad::Lobby(load_type), &file, directory, sim_world);
                match outcome {
                    LoadOutcome::Loaded => {
                        name = picked;
                        h.call(
                            LE_FORM_LOBBY,
                            LobbyCall::SetOption { option: LobbyOption::LoadType, value: load_type },
                            sim_world,
                        );
                        h.put_text(LE_FORM_LOBBY, TextTarget::MapType, &file, sim_world);
                        apply_saved_game_options(h, sim_world);
                        result = rebuild_players(h, s, sim_world);
                        done = true;
                    }
                    LoadOutcome::Mismatch => {
                        load_problem(h, outcome, sim_world);
                        result = LE_LOAD_ERROR;
                    }
                    LoadOutcome::NotFound | LoadOutcome::ReadError => load_problem(h, outcome, sim_world),
                }
            }
        },
        sim_world,
    );
    if done {
        h.call(LE_FORM_LOAD, LobbyCall::OpenEvent { form: LE_FORM_LOAD, event: None }, sim_world);
        h.call(LE_FORM_LOAD, LobbyCall::Pop, sim_world);
        refresh(h, s, sim_world);
    }
    (result == 0).then_some(name)
}

/// `LobbyApplySavedGameOptions`: the loaded header's options (a copy: `EEGameOptions`' assignment checks each value)
/// into the lobby options, sent.
fn apply_saved_game_options<H: LobbyHost + ?Sized>(h: &mut H, sim_world: &mut ee_sim::World) {
    h.call(LE_FORM_LOBBY, LobbyCall::ApplySaved, sim_world);
}

/// One saved slot's fields into a slot taking it.
fn take_saved(p: &mut LobbyPlayer, saved: &LobbyPlayer, kind: PlayerKind, with_engine: bool) {
    p.r.kind = kind;
    p.name = saved.name.clone();
    p.r.citizens = saved.r.citizens;
    p.r.loaded_type = saved.r.kind as i32;
    p.r.color = saved.r.color;
    p.r.team = saved.r.team;
    p.r.b36 = saved.r.b36;
    if with_engine {
        p.r.engine = saved.r.engine; // port: the engine the saved game played (shown)
    }
}
/// A joined human taking a saved slot's citizens, colour, team and flag.
fn keep_human(p: &mut LobbyPlayer, saved: &LobbyPlayer) {
    p.r.citizens = saved.r.citizens;
    p.r.color = saved.r.color;
    p.r.team = saved.r.team;
    p.r.b36 = saved.r.b36;
}

/// `LobbyRebuildPlayers`: the slots rebuilt from the loaded header and sent: joined humans keep their slots (matched
/// by name in saved games), the others become computer, open or closed; 9 when the humans don't fit. (The fix of
/// the original's: running out of free slots stops the rebuild, which then fails.)
fn rebuild_players<H: LobbyHost + ?Sized>(h: &mut H, s: &RefCell<LobbyForm>, sim_world: &mut ee_sim::World) -> i32 {
    let mut others: Vec<LobbyPlayer> = Vec::new();
    let mut humans: Vec<LobbyPlayer> = Vec::new();
    for i in 0..16 {
        let mut p = lobby_player(h, 15 - i, sim_world);
        if p.r.kind.is_person() {
            humans.push(p);
        } else {
            p.r.kind = PlayerKind::Closed;
            others.push(p);
        }
    }
    let mut out_of_slots = false;
    let saved_game = h.options(LobbySource::Lobby, sim_world).load_type == 2;
    if !humans.is_empty() {
        if saved_game {
            for j in 0..16 {
                let saved = h.player(LobbySource::Header, j, sim_world);
                let human = saved.r.kind.is_person();
                if human {
                    if let Some(k) = humans.iter().position(|p| name_eq(&p.name, &saved.name)) {
                        let p = &mut humans[k];
                        p.r.kind = saved.r.kind;
                        p.r.loaded_type = saved.r.loaded_type;
                        keep_human(p, &saved);
                        let p = humans.remove(k);
                        put_lobby_player(h, p.r.slot, &p, sim_world);
                        continue;
                    }
                }
                let Some(mut p) = others.pop() else {
                    out_of_slots = true;
                    break;
                };
                let kind = if human {
                    PlayerKind::Open
                } else if saved.r.kind != PlayerKind::Computer {
                    PlayerKind::Closed
                } else {
                    PlayerKind::Computer
                };
                take_saved(&mut p, &saved, kind, true);
                put_lobby_player(h, p.r.slot, &p, sim_world);
            }
        } else {
            let saved = h.player(LobbySource::Header, 0, sim_world);
            let mut p = humans.pop().unwrap();
            keep_human(&mut p, &saved);
            put_lobby_player(h, p.r.slot, &p, sim_world);
            let count = h.call(LE_FORM_LOBBY, LobbyCall::HeaderPlayers, sim_world) as i32;
            for j in 1..16i32 {
                if j < count.wrapping_sub(1) {
                    let saved = h.player(LobbySource::Header, j as u32, sim_world);
                    if saved.r.b36 {
                        let Some(mut p) = others.pop() else {
                            out_of_slots = true;
                            break;
                        };
                        take_saved(&mut p, &saved, PlayerKind::Computer, true);
                        put_lobby_player(h, p.r.slot, &p, sim_world);
                    } else if let Some(mut p) = humans.pop() {
                        keep_human(&mut p, &saved);
                        put_lobby_player(h, p.r.slot, &p, sim_world);
                    } else {
                        let Some(mut p) = others.pop() else {
                            out_of_slots = true;
                            break;
                        };
                        take_saved(&mut p, &saved, PlayerKind::Open, false);
                        put_lobby_player(h, p.r.slot, &p, sim_world);
                    }
                } else {
                    let Some(mut p) = others.pop() else {
                        out_of_slots = true;
                        break;
                    };
                    p.r.kind = PlayerKind::Closed;
                    p.r.loaded_type = PlayerKind::Closed as i32;
                    p.r.b36 = false;
                    put_lobby_player(h, p.r.slot, &p, sim_world);
                }
            }
        }
    }
    let result = if !humans.is_empty() || out_of_slots { LE_LOAD_ERROR } else { 0 };
    if result == 0 {
        for j in 0..16 {
            h.call(LE_FORM_LOBBY, LobbyCall::FullPlayer(j), sim_world);
            let p = lobby_player(h, j as u32, sim_world);
            let host = lobby_player(h, 0, sim_world);
            show_player(h, s, &p, &host, None, sim_world);
        }
    }
    result
}

/// `operator==` of two `UWideString`s (a multibyte compare of two C strings: their bytes up to a 0).
fn name_eq(a: &[u8], b: &[u8]) -> bool {
    let end = |s: &[u8]| s.iter().position(|&c| c == 0).unwrap_or(s.len());
    a[..end(a)] == b[..end(b)]
}

/// `LobbyIsColorUnique`: at most one human uses the colour (always for a loaded game).
fn is_color_unique<H: LobbyHost + ?Sized>(h: &mut H, colour: u32, sim_world: &ee_sim::World) -> bool {
    let mut count = 0;
    if h.options(LobbySource::Lobby, sim_world).load_type == 0 {
        for i in 0..16 {
            let p = lobby_player(h, i, sim_world);
            if p.r.color == colour && p.r.kind == PlayerKind::Human {
                count += 1;
            }
        }
    }
    count <= 1
}

// ---- the option events

/// An option event's change (ee_screens lobby_options.rs option_change): each message sent and its value stored,
/// under the options' write lock (the caller's).
fn change_option<H: LobbyHost + ?Sized>(h: &mut H, option: LobbyOption, selection: u32, sim_world: &mut ee_sim::World) {
    let o = h.options(LobbySource::Lobby, sim_world);
    let titles = h.epoch_titles(sim_world);
    let state =
        EeScreensLobbyOptionState { current: o, epoch_count: titles.count, unit_limits: unit_limits(h, sim_world) };
    let selectable = if option == LobbyOption::Variant { selectable_variants(h, sim_world) } else { Vec::new() };
    let change = options::option_change(option, selection as u32, &state, &selectable);
    for (i, m) in change.messages.iter().enumerate() {
        if i == 0 && change.update_epoch_end {
            update_epoch_end(h, &titles, sim_world);
        }
        if change.set_difficulty {
            h.call(LE_FORM_LOBBY, LobbyCall::DifficultyLevels(m.value as u32), sim_world);
        }
        h.call(LE_FORM_LOBBY, LobbyCall::SendOption { option: m.option, value: m.value as u32 }, sim_world);
        h.call(LE_FORM_LOBBY, LobbyCall::SetOption { option: m.option, value: m.value as u32 }, sim_world);
    }
}
/// A check box option's event: its state, under the write lock.
fn change_flag<H: LobbyHost + ?Sized>(h: &mut H, option: LobbyOption, control: u32, sim_world: &mut ee_sim::World) {
    write_options(
        h,
        |h, sim_world| {
            let checked = h.call(LE_FORM_EVENT, LobbyCall::Checkbox(control), sim_world);
            change_option(h, option, checked, sim_world);
        },
        sim_world,
    );
}
/// A combo box option's event: its selection (none: nothing, not even the lock), under the write lock.
fn change_selection<H: LobbyHost + ?Sized>(
    h: &mut H,
    option: LobbyOption,
    control: u32,
    sim_world: &mut ee_sim::World,
) {
    let (ok, selection) = h.selection(LE_FORM_EVENT, control);
    if !ok {
        return;
    }
    write_options(
        h,
        |h, sim_world| {
            change_option(h, option, selection, sim_world);
        },
        sim_world,
    );
}

/// Step the player colour up or down, wrapping in 16, and send it.
fn change_colour<H: LobbyHost + ?Sized>(
    h: &mut H,
    s: &RefCell<LobbyForm>,
    control: u32,
    up: bool,
    sim_world: &mut ee_sim::World,
) {
    write_options(
        h,
        |h, sim_world| {
            let mut p = lobby_player(h, control.wrapping_sub(LE_COLOUR) as u32, sim_world);
            let colour = {
                let mut st = s.borrow_mut();
                let c = &mut st.colours[control.wrapping_sub(LE_COLOUR) as usize];
                *c = if up {
                    if c.wrapping_add(1) >= 16 {
                        0
                    } else {
                        *c + 1
                    }
                } else if *c == 0 {
                    15
                } else {
                    *c - 1
                };
                *c
            };
            p.r.color = colour;
            player_info(h, SlotField::Colour, p.r.slot, p.r.color as u32, sim_world);
            put_lobby_player(h, p.r.slot, &p, sim_world);
        },
        sim_world,
    );
}

/// `EEUIELEChangePlayerType`: the host asks before booting a human from a slot, other changes apply and are sent at
/// once; a client can only switch its own slot between player and observer.
fn change_player_type<H: LobbyHost + ?Sized>(
    h: &mut H,
    s: &RefCell<LobbyForm>,
    control: u32,
    sim_world: &mut ee_sim::World,
) {
    write_options(
        h,
        |h, sim_world| {
            let mut p = lobby_player(h, control.wrapping_sub(LE_TYPE) as u32, sim_world);
            let (ok, selection) = h.selection(LE_FORM_EVENT, control);
            if ok {
                let mut selection = selection as u32;
                let mut ask = false;
                let mut changed = false;
                if is_server(h, sim_world) && !p.r.is_local {
                    let mut menu = s.borrow().menus[p.r.slot as usize];
                    // (a line past the menu's: no known kind)
                    let kind_of = |menu: Option<TypeMenu>, line| {
                        menu.and_then(|menu| menu.kind_of(line)).unwrap_or(PlayerKind::Unknown)
                    };
                    changed = kind_of(menu, selection) != p.r.kind;
                    if changed {
                        if p.r.kind.is_person() {
                            ask = true;
                            // a joined human's box lists its name first: skip that entry and map the rest through
                            // the same menu without the name; picking the name changes nothing
                            if let Some(without) = menu.and_then(TypeMenu::without_name) {
                                if selection == 0 {
                                    changed = false;
                                }
                                selection = selection.wrapping_sub(1);
                                menu = Some(without);
                            }
                        }
                        if changed {
                            p.r.kind = kind_of(menu, selection);
                        }
                    }
                } else {
                    match p.r.kind {
                        PlayerKind::Human => changed = selection != 0,
                        PlayerKind::Observer => changed = selection != 1,
                        _ => {}
                    }
                    if changed {
                        match selection {
                            0 => p.r.kind = PlayerKind::Human,
                            1 => p.r.kind = PlayerKind::Observer,
                            _ => {}
                        }
                    }
                }
                if changed {
                    if ask {
                        h.put_player(LobbySource::Boot, 0, &p, sim_world);
                        let text = h.string(LE_IDS_BOOT);
                        h.put_text(LE_FORM_LOBBY, TextTarget::BootQuestion, &text, sim_world);
                    } else {
                        put_lobby_player(h, p.r.slot, &p, sim_world);
                        let host = lobby_player(h, 0, sim_world);
                        show_player(h, s, &p, &host, Some(SlotField::Kind), sim_world);
                        player_info(h, SlotField::Kind, p.r.slot, p.r.kind as u32, sim_world);
                    }
                }
            }
        },
        sim_world,
    );
}

/// `EEUIELEChangeReady`: the local player ready or not (the host also its computer slots), refused on a taken colour;
/// sent, the rows redrawn, Cancel hidden while ready.
fn change_ready<H: LobbyHost + ?Sized>(h: &mut H, control: u32, s: &RefCell<LobbyForm>, sim_world: &mut ee_sim::World) {
    write_options(
        h,
        |h, sim_world| {
            let mut p = lobby_player(h, control.wrapping_sub(LE_READY) as u32, sim_world);
            let checked = |h: &mut H, sim_world: &mut ee_sim::World| {
                h.call(LE_FORM_EVENT, LobbyCall::Checkbox(control), sim_world) != 0
            };
            if checked(h, sim_world) != p.r.is_ready {
                if checked(h, sim_world) && !is_color_unique(h, p.r.color, sim_world) {
                    let text = h.string(LE_IDS_COLOR_TAKEN);
                    message(h, &text, sim_world);
                    let now = checked(h, sim_world);
                    h.call(LE_FORM_EVENT, LobbyCall::SetCheckbox { control, checked: !now }, sim_world);
                } else if is_server(h, sim_world) {
                    for i in 0..16 {
                        p = lobby_player(h, i, sim_world);
                        if !p.r.is_local && p.r.kind != PlayerKind::Computer {
                            continue;
                        }
                        p.r.is_ready = checked(h, sim_world);
                        put_lobby_player(h, p.r.slot, &p, sim_world);
                        player_info(h, SlotField::Ready, p.r.slot, p.r.is_ready as u32, sim_world);
                    }
                } else {
                    p.r.is_ready = checked(h, sim_world);
                    put_lobby_player(h, p.r.slot, &p, sim_world);
                    player_info(h, SlotField::Ready, p.r.slot, p.r.is_ready as u32, sim_world);
                }
                if is_server(h, sim_world) {
                    p = lobby_player(h, 0, sim_world);
                    p.r.is_ready = checked(h, sim_world);
                    for i in 1..16 {
                        let mut other = lobby_player(h, i, sim_world);
                        if other.r.kind == PlayerKind::Computer {
                            other.r.is_ready = p.r.is_ready;
                        }
                        show_player(h, s, &other, &p, None, sim_world);
                    }
                    show_player(h, s, &p, &p, None, sim_world);
                    show_game_options(h, LobbySource::Lobby, &p, sim_world);
                } else {
                    let other = lobby_player(h, 0, sim_world);
                    show_player(h, s, &p, &other, None, sim_world);
                }
                let ready = checked(h, sim_world);
                show(h, LE_FORM_EVENT, LE_CANCEL, !ready, sim_world);
            }
        },
        sim_world,
    );
}

/// The boot question answered yes: the slot's client booted, the slot reset (not ready, default citizens, no name or
/// team, the classic engine) to the chosen type.
fn boot_yes<H: LobbyHost + ?Sized>(h: &mut H, sim_world: &mut ee_sim::World) {
    let mut p = h.player(LobbySource::Boot, 0, sim_world);
    write_options(
        h,
        |h, sim_world| {
            p.r.is_ready = false;
            p.r.citizens = rule(h, LobbyRule::StartingCitizens, sim_world) as u32;
            p.name.clear();
            p.r.ping = 0.0;
            p.r.team = 0;
            p.r.engine = 0; // port: kEECPChoiceClassic
            h.put_player(LobbySource::Boot, 0, &p, sim_world);
            h.call(LE_FORM_LOBBY, LobbyCall::BootRefuse(p.r.kind), sim_world);
            put_lobby_player(h, p.r.slot, &p, sim_world);
            h.call(LE_FORM_LOBBY, LobbyCall::BootFree, sim_world);
        },
        sim_world,
    );
}

/// The boot question answered no: the slot's type box back on its first line.
fn boot_no<H: LobbyHost + ?Sized>(h: &mut H, sim_world: &mut ee_sim::World) {
    let p = h.player(LobbySource::Boot, 0, sim_world);
    select(h, LE_FORM_LOBBY, (p.r.slot as u32).wrapping_add(LE_TYPE), 0, sim_world);
    h.call(LE_FORM_LOBBY, LobbyCall::BootFree, sim_world);
}

/// `EEUIELEStart`: the game started when the checks pass: the server closed to new players, start loading sent with
/// a random seed, the options saved as the last game's, Start hidden.
fn start<H: LobbyHost + ?Sized>(h: &mut H, sim_world: &mut ee_sim::World) {
    read_options(
        h,
        |h, sim_world| {
            if check_start(h, sim_world) {
                let mut humans = 0u8;
                for i in 0..16 {
                    if lobby_player(h, i, sim_world).r.kind.is_person() {
                        humans = humans.wrapping_add(1);
                    }
                }
                h.call(LE_FORM_LOBBY, LobbyCall::StartServer, sim_world);
                h.call(LE_FORM_LOBBY, LobbyCall::SrandTime, sim_world);
                let seed = h.call(LE_FORM_LOBBY, LobbyCall::Rand, sim_world);
                h.call(LE_FORM_LOBBY, LobbyCall::StartLoading { humans: humans as u32, seed }, sim_world);
                h.call(LE_FORM_LOBBY, LobbyCall::SaveLastOptions, sim_world);
                show(h, LE_FORM_EVENT, LE_START, false, sim_world);
            }
        },
        sim_world,
    );
}

/// A load screen's open event: the file list on the folder (the last name preselected), Cancel and Load hooked up
/// (and the scenario's title).
fn open_load<H: LobbyHost + ?Sized>(h: &mut H, scenario: bool, sim_world: &mut ee_sim::World) {
    const F: u32 = LE_FORM_EVENT;
    let (extension, directory, name, load) = if scenario {
        (
            h.text(F, LobbyText::ScenarioExtension, sim_world),
            &b"data\\Scenarios\\"[..],
            h.text(F, LobbyText::ScenarioName, sim_world),
            LobbyEvent::LoadScenario,
        )
    } else {
        (
            h.text(F, LobbyText::SavedExtension, sim_world),
            &b"data\\Saved Games\\"[..],
            h.text(F, LobbyText::SavedName, sim_world),
            LobbyEvent::LoadSavedGame,
        )
    };
    let parts = [&extension[..], b"\0", directory, b"\0", &name[..]].concat();
    h.put_text(F, TextTarget::FileList, &parts, sim_world);
    trigger(h, F, LE_LOAD_CANCEL, Fire::ButtonUp, LobbyEvent::CancelLoad, sim_world);
    trigger(h, F, LE_LOAD_LOAD, Fire::ButtonUp, load, sim_world);
    trigger(h, F, LE_LOAD_LIST, Fire::DoubleClick, load, sim_world);
    if scenario {
        let text = h.string(LE_IDS_PLAY_SCENARIO);
        label(h, F, LE_LOAD_TITLE, &text, sim_world);
    }
}

/// Resolve the controls only in the host model. Iced sends a seat or a named
/// setting and never supplies the event that should run for a selection.
impl Choice {
    pub(crate) fn control(self) -> u32 {
        match self {
            Self::PlayerType(seat) => LE_TYPE + seat.index(),
            Self::Team(seat) => LE_TEAM + seat.index(),
            Self::Citizens(seat) => LE_CITIZENS + seat.index(),
            Self::Engine(seat) => LE_ENGINE + seat.index(),
            Self::MapSize => LE_MAP_SIZE,
            Self::MapType => LE_MAP_TYPE,
            Self::Resources => LE_RESOURCES,
            Self::EpochStart => LE_EPOCH_START,
            Self::EpochEnd => LE_EPOCH_END,
            Self::UnitLimit => LE_UNIT_LIMIT,
            Self::Wonders => LE_WONDERS,
            Self::Variant => LE_VARIANT,
            Self::Difficulty => LE_DIFFICULTY,
            Self::Speed => LE_SPEED,
        }
    }
}

impl Flag {
    pub(crate) fn control(self) -> u32 {
        match self {
            Self::RevealMap => LE_CHECK_REVEAL,
            Self::CustomCivs => LE_CHECK_CUSTOM,
            Self::LockTeams => LE_CHECK_LOCK_TEAMS,
            Self::LockSpeed => LE_CHECK_LOCK_SPEED,
            Self::CheatCodes => LE_CHECK_CHEATS,
        }
    }

    fn option(self) -> LobbyOption {
        match self {
            Self::RevealMap => LobbyOption::RevealMap,
            Self::CustomCivs => LobbyOption::CustomCivs,
            Self::LockTeams => LobbyOption::LockTeams,
            Self::LockSpeed => LobbyOption::LockSpeed,
            Self::CheatCodes => LobbyOption::CheatCodes,
        }
    }
}

/// Apply an iced command once the model has accepted its value. Host calls
/// can refresh other controls, so no mailbox lock may span this call.
pub(crate) fn apply_setup<H: LobbyHost + ?Sized>(
    h: &mut H,
    s: &RefCell<LobbyForm>,
    command: Command,
    sim_world: &mut ee_sim::World,
) {
    match command {
        Command::Start => start(h, sim_world),
        Command::Cancel => cancel(h, sim_world),
        Command::CycleColor { seat, back } => change_colour(h, s, LE_COLOUR + seat.index(), !back, sim_world),
        Command::Set { flag, checked } => {
            write_options(h, |h, world| change_option(h, flag.option(), u32::from(checked), world), sim_world);
        }
        Command::Select { choice, line } => {
            let control = choice.control();
            let option = match choice {
                Choice::PlayerType(_) => return change_player_type(h, s, control, sim_world),
                Choice::Citizens(_) => return change_citizens(h, |_, _| control, sim_world),
                Choice::Engine(_) => return change_engine(h, |_, _| control, sim_world),
                Choice::Team(_) => return change_team(h, |_, _| control, sim_world),
                Choice::MapType => return change_map_type(h, line, sim_world),
                Choice::MapSize => LobbyOption::MapSize,
                Choice::Resources => LobbyOption::Resources,
                Choice::EpochStart => LobbyOption::EpochStart,
                Choice::EpochEnd => LobbyOption::EpochEnd,
                Choice::UnitLimit => LobbyOption::UnitLimit,
                Choice::Wonders => LobbyOption::Wonders,
                Choice::Variant => LobbyOption::Variant,
                Choice::Difficulty => LobbyOption::Difficulty,
                Choice::Speed => LobbyOption::Speed,
            };
            write_options(h, |h, world| change_option(h, option, line, world), sim_world);
        }
    }
}

fn change_citizens<H: LobbyHost + ?Sized>(
    h: &mut H,
    entity: impl FnOnce(&mut H, &mut ee_sim::World) -> u32,
    sim_world: &mut ee_sim::World,
) {
    write_options(
        h,
        |h, sim_world| {
            let control = entity(h, sim_world);
            let (ok, selection) = h.selection(LE_FORM_EVENT, control);
            if ok {
                let mut p = lobby_player(h, control.wrapping_sub(LE_CITIZENS) as u32, sim_world);
                if (p.r.citizens as u32).wrapping_sub(1) != selection {
                    p.r.citizens = selection.wrapping_add(1) as u32;
                    player_info(h, SlotField::Citizens, p.r.slot, p.r.citizens as u32, sim_world);
                    put_lobby_player(h, p.r.slot, &p, sim_world);
                }
            }
        },
        sim_world,
    );
}

fn change_engine<H: LobbyHost + ?Sized>(
    h: &mut H,
    entity: impl FnOnce(&mut H, &mut ee_sim::World) -> u32,
    sim_world: &mut ee_sim::World,
) {
    write_options(
        h,
        |h, sim_world| {
            let control = entity(h, sim_world);
            if is_server(h, sim_world) {
                let (ok, selection) = h.selection(LE_FORM_EVENT, control);
                if let Some(&choice) = h.engine_choices().get(selection as usize).filter(|_| ok) {
                    let mut p = lobby_player(h, control.wrapping_sub(LE_ENGINE) as u32, sim_world);
                    if p.r.kind == PlayerKind::Computer && p.r.engine != choice {
                        p.r.engine = choice;
                        player_info(h, SlotField::Engine, p.r.slot, p.r.engine as u32, sim_world);
                        put_lobby_player(h, p.r.slot, &p, sim_world);
                    }
                }
            }
        },
        sim_world,
    );
}

fn change_team<H: LobbyHost + ?Sized>(
    h: &mut H,
    entity: impl FnOnce(&mut H, &mut ee_sim::World) -> u32,
    sim_world: &mut ee_sim::World,
) {
    write_options(
        h,
        |h, sim_world| {
            let control = entity(h, sim_world);
            let mut p = lobby_player(h, control.wrapping_sub(LE_TEAM) as u32, sim_world);
            let (ok, selection) = h.selection(LE_FORM_EVENT, control);
            if ok {
                p.r.team = selection as u32;
                player_info(h, SlotField::Team, p.r.slot, p.r.team as u32, sim_world);
                put_lobby_player(h, p.r.slot, &p, sim_world);
            }
        },
        sim_world,
    );
}

fn cancel<H: LobbyHost + ?Sized>(h: &mut H, sim_world: &mut ee_sim::World) {
    let close = h.call(LE_FORM_LOBBY, LobbyCall::LobbyRejoin, sim_world) != 0;
    if h.call(LE_FORM_LOBBY, LobbyCall::IsClient, sim_world) != 0 {
        h.call(LE_FORM_LOBBY, LobbyCall::Disconnect, sim_world);
    } else {
        h.call(LE_FORM_LOBBY, LobbyCall::RemoveHost, sim_world);
    }
    if close {
        h.close_form();
    }
}

fn change_map_type<H: LobbyHost + ?Sized>(h: &mut H, selection: u32, sim_world: &mut ee_sim::World) {
    write_options(
        h,
        |h, sim_world| {
            let name = h.text(LE_FORM_LOBBY, LobbyText::GeneratorName(selection), sim_world);
            let current = h.text(LE_FORM_LOBBY, LobbyText::MapType, sim_world);
            if options::map_type_changed(&name, &current) {
                h.put_text(LE_FORM_LOBBY, TextTarget::SendMapType(selection), &name, sim_world);
                h.put_text(LE_FORM_LOBBY, TextTarget::MapType, &name, sim_world);
            }
        },
        sim_world,
    );
}

/// The lobby's events (form 26's, form 4's lobby screens).
/// The entity of a control event is the event form's control (its index is the host's `EE_SCREENS_OP_ENTITY_INDEX`).
pub fn dispatch<H: LobbyHost + ?Sized>(
    h: &mut H,
    s: &RefCell<LobbyForm>,
    event: LobbyEvent,
    sim_world: &mut ee_sim::World,
) {
    let entity = |h: &mut H, sim_world: &mut ee_sim::World| h.call(LE_FORM_EVENT, LobbyCall::EntityIndex, sim_world);
    // an option's box or check box
    let selected = |h: &mut H, option, sim_world: &mut ee_sim::World| {
        let control = entity(h, sim_world);
        change_selection(h, option, control, sim_world);
    };
    let checked = |h: &mut H, option, sim_world: &mut ee_sim::World| {
        let control = entity(h, sim_world);
        change_flag(h, option, control, sim_world);
    };
    match event {
        LobbyEvent::CancelLoad => {
            h.call(LE_FORM_EVENT, LobbyCall::OpenEvent { form: LE_FORM_LOAD, event: None }, sim_world);
            h.call(LE_FORM_EVENT, LobbyCall::Pop, sim_world);
            write_options(
                h,
                |h, sim_world| {
                    let load_type = s.borrow_mut().cancel_load_type;
                    h.call(
                        LE_FORM_LOBBY,
                        LobbyCall::SetOption { option: LobbyOption::LoadType, value: load_type as u32 },
                        sim_world,
                    );
                },
                sim_world,
            );
            refresh(h, s, sim_world);
        }
        LobbyEvent::LoadSavedGame | LobbyEvent::LoadScenario => {
            let saved = event == LobbyEvent::LoadSavedGame;
            let extension = h.text(
                LE_FORM_EVENT,
                if saved { LobbyText::SavedExtension } else { LobbyText::ScenarioExtension },
                sim_world,
            );
            let directory: &[u8] = if saved { b"Saved Games\\" } else { b"Scenarios\\" };
            if let Some(name) = find_file(h, s, directory, &extension, if saved { 2 } else { 1 }, sim_world) {
                let target = if saved { TextTarget::SavedName } else { TextTarget::ScenarioName };
                h.put_text(LE_FORM_EVENT, target, &name, sim_world);
            }
        }
        LobbyEvent::OpenLoadSavedGame => open_load(h, false, sim_world),
        LobbyEvent::OpenLoadScenario => open_load(h, true, sim_world),
        LobbyEvent::Citizens => change_citizens(h, entity, sim_world),
        LobbyEvent::Engine => change_engine(h, entity, sim_world),
        LobbyEvent::Cancel => cancel(h, sim_world),
        LobbyEvent::Start => start(h, sim_world),
        LobbyEvent::ColourUp | LobbyEvent::ColourDown => {
            let control = entity(h, sim_world);
            change_colour(h, s, control, event == LobbyEvent::ColourUp, sim_world);
        }
        LobbyEvent::Team => change_team(h, entity, sim_world),
        LobbyEvent::PlayerType => {
            let control = entity(h, sim_world);
            change_player_type(h, s, control, sim_world);
        }
        LobbyEvent::Ready => {
            let control = entity(h, sim_world);
            change_ready(h, control, s, sim_world);
        }
        LobbyEvent::Victory => {
            write_options(
                h,
                |h, sim_world| {
                    let control = entity(h, sim_world);
                    let checked = h.call(LE_FORM_EVENT, LobbyCall::Checkbox(control), sim_world) != 0;
                    if checked != h.options(LobbySource::Lobby, sim_world).victory {
                        h.call(
                            LE_FORM_LOBBY,
                            LobbyCall::SendOption { option: LobbyOption::Victory, value: checked as u32 },
                            sim_world,
                        );
                        h.call(
                            LE_FORM_LOBBY,
                            LobbyCall::SetOption { option: LobbyOption::Victory, value: checked as u32 },
                            sim_world,
                        );
                    }
                },
                sim_world,
            );
        }
        LobbyEvent::GameType => {
            let control = entity(h, sim_world);
            let (ok, selection) = h.selection(LE_FORM_EVENT, control);
            if ok {
                write_options(
                    h,
                    |h, sim_world| {
                        let load_type = h.options(LobbySource::Lobby, sim_world).load_type;
                        match options::game_type_action(selection as u32, load_type) {
                            Some(source @ (GameSource::Scenario | GameSource::SavedGame)) => {
                                let open = if source == GameSource::Scenario {
                                    LobbyEvent::OpenLoadScenario
                                } else {
                                    LobbyEvent::OpenLoadSavedGame
                                };
                                h.call(
                                    LE_FORM_EVENT,
                                    LobbyCall::OpenEvent { form: LE_FORM_LOAD, event: Some(open) },
                                    sim_world,
                                );
                                h.call(LE_FORM_EVENT, LobbyCall::Push(LE_FORM_LOAD), sim_world);
                                let load_type = h.options(LobbySource::Lobby, sim_world).load_type;
                                s.borrow_mut().cancel_load_type = load_type;
                            }
                            Some(GameSource::RandomMap) => {
                                h.call(
                                    LE_FORM_LOBBY,
                                    LobbyCall::SendOption { option: LobbyOption::LoadType, value: 0 },
                                    sim_world,
                                );
                                h.call(LE_FORM_LOBBY, LobbyCall::RandomMapOptions, sim_world);
                                let host = lobby_player(h, 0, sim_world);
                                show_game_options(h, LobbySource::Copy, &host, sim_world);
                                for i in 0..16 {
                                    let p = lobby_player(h, i, sim_world);
                                    show_player(h, s, &p, &host, None, sim_world);
                                }
                            }
                            None => {}
                        }
                    },
                    sim_world,
                );
            }
        }
        LobbyEvent::MapType => {
            let control = entity(h, sim_world);
            let (ok, selection) = h.selection(LE_FORM_EVENT, control);
            if ok {
                change_map_type(h, selection, sim_world);
            }
        }
        LobbyEvent::MapSize => selected(h, LobbyOption::MapSize, sim_world),
        LobbyEvent::Resources => selected(h, LobbyOption::Resources, sim_world),
        LobbyEvent::EpochStart => selected(h, LobbyOption::EpochStart, sim_world),
        LobbyEvent::EpochEnd => selected(h, LobbyOption::EpochEnd, sim_world),
        LobbyEvent::UnitLimit => selected(h, LobbyOption::UnitLimit, sim_world),
        LobbyEvent::Wonders => selected(h, LobbyOption::Wonders, sim_world),
        LobbyEvent::Variant => selected(h, LobbyOption::Variant, sim_world),
        LobbyEvent::Difficulty => selected(h, LobbyOption::Difficulty, sim_world),
        LobbyEvent::Speed => selected(h, LobbyOption::Speed, sim_world),
        LobbyEvent::RecordGames => checked(h, LobbyOption::RecordGames, sim_world),
        LobbyEvent::RevealMap => checked(h, LobbyOption::RevealMap, sim_world),
        LobbyEvent::CustomCivs => checked(h, LobbyOption::CustomCivs, sim_world),
        LobbyEvent::LockTeams => checked(h, LobbyOption::LockTeams, sim_world),
        LobbyEvent::LockSpeed => checked(h, LobbyOption::LockSpeed, sim_world),
        LobbyEvent::CheatCodes => checked(h, LobbyOption::CheatCodes, sim_world),
        LobbyEvent::ActivateSingle => activate(h, s, sim_world),
        // the host's, which has the screens
        LobbyEvent::OpenForm => {}
    }
}

/// The boot question answered, about the host's copy of the slot.
pub(crate) fn boot_answer<H: LobbyHost + ?Sized>(h: &mut H, accepted: bool, sim_world: &mut ee_sim::World) {
    if accepted {
        boot_yes(h, sim_world);
    } else {
        boot_no(h, sim_world);
    }
}

#[cfg(test)]
mod golden;

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_lobby_keeps_its_last_save() {
        let mut lobby = LobbyForm::new();
        assert_eq!((lobby.saved_options(), lobby.saved_players()), (None, 0));
        let world = &ee_sim::World::new();
        for (kept, players) in [(false, 5), (true, 3)] {
            let header = Header::new(world);
            let options = header.options();
            header.edit(|f| f.num_players = players);
            assert_eq!(lobby.keep_save(header).is_some(), kept);
            assert_eq!((lobby.saved_options(), lobby.saved_players()), (Some(options), players));
        }
    }

    #[test]
    fn the_events_keep_their_numbers() {
        for (number, event) in [
            (0x1a01, LobbyEvent::CancelLoad),
            (0x1a07, LobbyEvent::Engine),
            (0x1a09, LobbyEvent::Cancel),
            (0x1a21, LobbyEvent::CheatCodes),
            (0x1a25, LobbyEvent::ActivateSingle),
            (0x1a28, LobbyEvent::OpenForm),
        ] {
            assert_eq!((event.number(), LobbyEvent::from_number(number)), (number, Some(event)));
        }
        for retired in [0x1a00, 0x1a08, 0x1a22, 0x1a23, 0x1a24, 0x1a26, 0x1a27] {
            assert_eq!(LobbyEvent::from_number(retired), None);
        }
    }

    #[test]
    fn names() {
        assert!(name_eq(b"Max", b"Max"));
        assert!(name_eq(b"Max\0x", b"Max"));
        assert!(!name_eq(b"Max", b"max"));
        assert!(name_eq(b"", b""));
    }

    #[test]
    fn numbers() {
        assert_eq!(number_u(20), b"20");
        assert_eq!(number_u(u32::MAX as u32), b"-1");
    }
}
