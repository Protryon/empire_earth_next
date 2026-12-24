//! Random Map setup (form 26) and its two load screens (form 4). LobbyHost connects the
//! control model to the game’s slots, options, save headers and messages. The iced screen
//! draws from the slot state directly. Network staging belongs to the lobby.
//!
//! The state the original kept in its event objects and statics is a [`LobbyForm`] record: each slot's type menu
//! (`sPlayerTypeMenus`), each slot's colour button index (the colour events' `slot`: the left and right click events
//! of one button always held the same) and the load screen's previous load type (`EEUIELECancelLoad::mLoadType`). It is
//! locked only around its own reads and writes, never across a host call. (The multiplayer lobby's chat is gone: no
//! game opens this form in multiplayer; PORT_LEARNINGS, p3-2c.)

// `c_ulong` is `u32` on Windows and `u64` on LP64: the casts between it and the host's `u32` stay
#![allow(clippy::unnecessary_cast)]

mod changes;
mod controls;
mod loads;
mod opening;
mod option_rows;
mod rows;

use crate::gamecpp::persist_parts::Header;
use crate::lobby::setup::{Choice, Command, Flag};
use crate::lobby::setup_model::Fire;
use crate::menu::menu_event::screen_events;
use ee_sim::app::options::GameOptions;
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

pub(crate) use changes::apply_setup;
use changes::{
    boot_no, boot_yes, cancel, change_citizens, change_colour, change_engine, change_flag, change_map_type,
    change_player_type, change_ready, change_selection, change_team, open_load, start,
};
pub use controls::*;
use loads::{check_start, find_file, is_color_unique};
#[cfg(test)]
use opening::lobby_open;
pub use opening::update_form;
use opening::{activate, refresh, update_epoch_end};
pub use option_rows::{show_game_options, update_game_options};
use rows::fill_engine_box;
pub use rows::{show_player, update_player};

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
pub const EE_SCREENS_GAME_LE_HEADER_PLAYERS: u32 = 0x1e4; // -> the loaded header's num_players

// Historical values used only by the reference traces.
#[cfg(test)]
mod recorded_calls {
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

/// The recorded texts' numbers.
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
        LobbyRule::VariantSelectable(i) => data.game_variant(i as usize).map_or(0, |row| row.selectable as u32),
        LobbyRule::VariantName(i) => data.game_variant(i as usize).map_or(0, |row| row.name_id as u32),
        LobbyRule::ResourceLevels => data.starting_resources.len() as u32,
        LobbyRule::ResourceLevelName(i) => data.starting_resources(i as usize).map_or(0, |row| row.name_id as u32),
        LobbyRule::Generators => crate::ui_runtime::ui_objects::map_generators().count(),
        LobbyRule::DefaultColour(slot) => {
            crate::app::game_options::DEFAULT_PLAYER_COLORS.get(slot as usize).map_or(0, |&colour| colour as u32)
        }
        LobbyRule::StartingCitizens => {
            data.entry(ee_data::world_constants::EEWorldConstant::kWorldStartingCitizensDefault as u32).long_value
                as u32
        }
    }
}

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
    random_map: Option<Box<GameOptions>>,
    /// What the last save or scenario checked against the lobby's options lacks, a line each.
    pub(crate) missing: Vec<u8>,
}

impl LobbyForm {
    pub const fn new() -> Self {
        LobbyForm {
            menus: [None; 16],
            colours: [0; 16],
            cancel_load_type: 0,
            save: None,
            random_map: None,
            missing: Vec::new(),
        }
    }

    /// Takes the chosen save's header, for the caller to drop the one before.
    pub(crate) fn keep_save(&mut self, header: Header) -> Option<Header> {
        self.save.replace(header)
    }

    /// Whether a save is chosen.
    pub(crate) fn has_save(&self) -> bool {
        self.save.is_some()
    }

    /// The options of `source`: the chosen save's, the random map's copy, or, without them, the lobby's.
    pub(crate) fn options<'a>(&'a self, source: LobbySource, lobby: &'a GameOptions) -> &'a GameOptions {
        match source {
            LobbySource::Header => self.save.as_ref().map_or(lobby, Header::options),
            LobbySource::Copy => self.random_map.as_deref().unwrap_or(lobby),
            LobbySource::Lobby | LobbySource::Boot => lobby,
        }
    }

    /// The lobby's options kept as the random map's copy, a new game's, and taken over from it.
    pub(crate) fn random_map_options(&mut self, lobby: &mut GameOptions, epochs: i32) {
        use crate::gamecpp::options;
        let copy = self.random_map.get_or_insert_with(|| Box::new(options::constructed(epochs)));
        options::assign(copy, lobby, epochs);
        copy.fields.load_type = 0;
        options::assign(lobby, copy, epochs);
    }

    /// The number of players in the chosen save; 0 without one.
    pub(crate) fn saved_players(&self) -> u32 {
        self.save.as_ref().map_or(0, |header| header.fields.num_players)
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
    fn put_player(&mut self, source: LobbySource, index: u32, player: &LobbyPlayer, sim_world: &mut ee_sim::World);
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
fn put_lobby_player<H: LobbyHost + ?Sized>(h: &mut H, index: u32, p: &LobbyPlayer, sim_world: &mut ee_sim::World) {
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
            let load_type = s.borrow_mut().cancel_load_type;
            h.call(
                LE_FORM_LOBBY,
                LobbyCall::SetOption { option: LobbyOption::LoadType, value: load_type as u32 },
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
        }
        LobbyEvent::GameType => {
            let control = entity(h, sim_world);
            let (ok, selection) = h.selection(LE_FORM_EVENT, control);
            if ok {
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
    use super::loads::name_eq;
    use super::*;

    #[test]
    fn the_lobby_keeps_its_last_save() {
        let mut lobby = LobbyForm::new();
        assert_eq!((lobby.has_save(), lobby.saved_players()), (false, 0));
        let world = &ee_sim::World::new();
        for (kept, players) in [(false, 5), (true, 3)] {
            let mut header = Header::new(world);
            header.options_mut().fields.unit_limit = 100 + players;
            header.fields.num_players = players;
            assert_eq!(lobby.keep_save(header).is_some(), kept);
            assert_eq!((lobby.has_save(), lobby.saved_players()), (true, players));
            let saved = lobby.options(LobbySource::Header, &world.lobby_options);
            assert_eq!(saved.fields.unit_limit, 100 + players);
        }
    }

    #[test]
    fn a_source_falls_back_to_the_lobbys_options() {
        let (form, mut lobby) = (LobbyForm::new(), GameOptions::default());
        lobby.fields.unit_limit = 7;
        for source in [LobbySource::Header, LobbySource::Copy, LobbySource::Lobby] {
            assert_eq!(form.options(source, &lobby).fields.unit_limit, 7, "{source:?}");
        }
    }

    #[test]
    fn the_random_map_keeps_a_copy_of_the_lobbys_options_as_a_new_game() {
        // (values that are copied as they are: without the rules every limit is 0, and no map type is known)
        let (mut form, mut lobby) = (LobbyForm::new(), GameOptions::default());
        lobby.fields.load_type = 2;
        lobby.fields.campaign_checksum = 7;
        lobby.map_name.assign_bytes(b"Islands");
        form.random_map_options(&mut lobby, 15);
        let kept = (lobby.fields.load_type, lobby.fields.campaign_checksum, lobby.map_name.bytes());
        assert_eq!(kept, (0, 7, &b"Islands"[..]));
        // the copy stays as the lobby goes on
        lobby.fields.campaign_checksum = 9;
        assert_eq!(form.options(LobbySource::Copy, &lobby).fields.campaign_checksum, 7);
        form.random_map_options(&mut lobby, 15);
        assert_eq!(form.options(LobbySource::Copy, &lobby).fields.campaign_checksum, 9);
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
