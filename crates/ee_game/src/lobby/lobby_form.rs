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

use crate::lobby::setup::{Choice, Command, Flag};
use crate::lobby::setup_model::Fire;
use std::sync::Mutex;

use crate::lobby::options::{
    self, EeScreensLobbyOptionState, EeScreensLobbyOptionsView, EeScreensLobbyStartSlot,
    EE_SCREENS_GAME_TYPE_RANDOM_MAP, EE_SCREENS_GAME_TYPE_SAVED_GAME, EE_SCREENS_GAME_TYPE_SCENARIO,
    EE_SCREENS_LOBBY_FLAGS, EE_SCREENS_LOBBY_NO_STRING, EE_SCREENS_LOBBY_ROW_EDIT, EE_SCREENS_LOBBY_ROW_HIDDEN,
    EE_SCREENS_LOBBY_ROW_KEEP, EE_SCREENS_LOBBY_ROW_LABEL, EE_SCREENS_OPTION_CHEAT_CODES, EE_SCREENS_OPTION_COUNT,
    EE_SCREENS_OPTION_CUSTOM_CIVS, EE_SCREENS_OPTION_DIFFICULTY, EE_SCREENS_OPTION_EPOCH_END,
    EE_SCREENS_OPTION_EPOCH_START, EE_SCREENS_OPTION_LOCK_SPEED, EE_SCREENS_OPTION_LOCK_TEAMS,
    EE_SCREENS_OPTION_MAP_SIZE, EE_SCREENS_OPTION_RECORD_GAMES, EE_SCREENS_OPTION_RESOURCES,
    EE_SCREENS_OPTION_REVEAL_MAP, EE_SCREENS_OPTION_SPEED, EE_SCREENS_OPTION_UNIT_LIMIT, EE_SCREENS_OPTION_VARIANT,
    EE_SCREENS_OPTION_WONDERS,
};
use crate::lobby::players::{
    self, EeScreensLobbyContext, EeScreensLobbySlot, EE_SCREENS_LOBBY_LINE_CLOSED, EE_SCREENS_LOBBY_LINE_COMPUTER,
    EE_SCREENS_LOBBY_LINE_NAME, EE_SCREENS_LOBBY_LINE_OPEN, EE_SCREENS_LOBBY_TEXT_COMPUTER, EE_SCREENS_LOBBY_TEXT_NAME,
    EE_SCREENS_LOBBY_TEXT_OPEN,
};
use crate::menu::menus::{
    EE_SCREENS_OP_ENTITY_INDEX, EE_SCREENS_OP_OPEN_EVENT, EE_SCREENS_OP_POP, EE_SCREENS_OP_PUSH, EE_SCREENS_OP_SHOW,
    EE_SCREENS_OP_TRIGGER, EE_SCREENS_TEXT_LABEL, EE_SCREENS_TEXT_MESSAGE,
};
use crate::menu::save_load::{
    EE_SCREENS_OP_CURRENT_FORM_IS, EE_SCREENS_OP_FORM_LIST_SELECTED, EE_SCREENS_TEXT_FILE_LIST,
    EE_SCREENS_TEXT_LOAD_SAVED_NAME, EE_SCREENS_TEXT_LOAD_SCENARIO_NAME, EE_SCREENS_TEXT_SAVED_EXTENSION,
    EE_SCREENS_TEXT_SCENARIO_EXTENSION,
};
use crate::menu::settings_form::{
    EE_SCREENS_GAME_IS_SERVER, EE_SCREENS_OP_CHECKBOX, EE_SCREENS_OP_COMBO_CLEAR, EE_SCREENS_OP_COMBO_SELECT,
    EE_SCREENS_OP_RAND, EE_SCREENS_OP_SET_CHECKBOX, EE_SCREENS_OP_SRAND_TIME, EE_SCREENS_OP_TRIGGER_HERE,
    EE_SCREENS_TEXT_COMBO_APPEND, EE_SCREENS_TEXT_COMBO_INSERT, EE_SCREENS_TEXT_LIST_DATA,
};

// ---- the events (EEScreenEvent::mEvent): form 26's, form 4's lobby screens, the boot question's answers

pub const EE_SCREENS_LE_CANCEL_LOAD: u32 = 0x1a01;
pub const EE_SCREENS_LE_LOAD_SAVED_GAME: u32 = 0x1a02;
pub const EE_SCREENS_LE_OPEN_LOAD_SAVED_GAME: u32 = 0x1a03;
pub const EE_SCREENS_LE_LOAD_SCENARIO: u32 = 0x1a04;
pub const EE_SCREENS_LE_OPEN_LOAD_SCENARIO: u32 = 0x1a05;
pub const EE_SCREENS_LE_CITIZENS: u32 = 0x1a06;
pub const EE_SCREENS_LE_ENGINE: u32 = 0x1a07;
pub const EE_SCREENS_LE_CANCEL: u32 = 0x1a09;
pub const EE_SCREENS_LE_START: u32 = 0x1a0a;
pub const EE_SCREENS_LE_COLOR_UP: u32 = 0x1a0b;
pub const EE_SCREENS_LE_COLOR_DOWN: u32 = 0x1a0c;
pub const EE_SCREENS_LE_TEAM: u32 = 0x1a0d;
pub const EE_SCREENS_LE_PLAYER_TYPE: u32 = 0x1a0e;
pub const EE_SCREENS_LE_READY: u32 = 0x1a0f;
pub const EE_SCREENS_LE_VICTORY: u32 = 0x1a10;
pub const EE_SCREENS_LE_GAME_TYPE: u32 = 0x1a11;
pub const EE_SCREENS_LE_MAP_SIZE: u32 = 0x1a12;
pub const EE_SCREENS_LE_MAP_TYPE: u32 = 0x1a13;
pub const EE_SCREENS_LE_RESOURCES: u32 = 0x1a14;
pub const EE_SCREENS_LE_EPOCH_START: u32 = 0x1a15;
pub const EE_SCREENS_LE_EPOCH_END: u32 = 0x1a16;
pub const EE_SCREENS_LE_UNIT_LIMIT: u32 = 0x1a17;
pub const EE_SCREENS_LE_WONDERS: u32 = 0x1a18;
pub const EE_SCREENS_LE_VARIANT: u32 = 0x1a19;
pub const EE_SCREENS_LE_DIFFICULTY: u32 = 0x1a1a;
pub const EE_SCREENS_LE_SPEED: u32 = 0x1a1b;
pub const EE_SCREENS_LE_RECORD_GAMES: u32 = 0x1a1c;
pub const EE_SCREENS_LE_REVEAL_MAP: u32 = 0x1a1d;
pub const EE_SCREENS_LE_CUSTOM_CIVS: u32 = 0x1a1e;
pub const EE_SCREENS_LE_LOCK_TEAMS: u32 = 0x1a1f;
pub const EE_SCREENS_LE_LOCK_SPEED: u32 = 0x1a20;
pub const EE_SCREENS_LE_CHEAT_CODES: u32 = 0x1a21;
/// Random Map is opened from the single-player menu. Multiplayer uses lobby staging.
pub const EE_SCREENS_LE_ACTIVATE_SINGLE: u32 = 0x1a25;
/// The boot question's answers (no event object: the host's callbacks, the slot's copy held by the host).
pub const EE_SCREENS_LE_BOOT_YES: u32 = 0x1a26;
pub const EE_SCREENS_LE_BOOT_NO: u32 = 0x1a27;

pub fn is_lobby_event(event: u32) -> bool {
    matches!(event,
        EE_SCREENS_LE_CANCEL_LOAD..=EE_SCREENS_LE_ENGINE
        | EE_SCREENS_LE_CANCEL..=EE_SCREENS_LE_CHEAT_CODES
        | EE_SCREENS_LE_ACTIVATE_SINGLE..=EE_SCREENS_LE_BOOT_NO
    )
}

// ---- the host's ops (ee_screenscpp_call on the named form; the shared ones are the earlier rounds')

/// (kind: [`LE_READ_LOCK`] ..) the lobby options' lock.
pub const EE_SCREENS_GAME_LE_LOCK: u32 = 0x1c0;
pub const EE_SCREENS_GAME_LE_IS_CLIENT: u32 = 0x1c1; // -> gCommunications->IsClient()
pub const EE_SCREENS_GAME_LE_PLAYER_INFO: u32 = 0x1c2; // (field, slot, value) EEMPlayerInformation sent
pub const EE_SCREENS_GAME_LE_SEND_OPTION: u32 = 0x1c3; // (option, value) EEMGameOptions(option, value, "") sent
pub const EE_SCREENS_GAME_LE_SET_OPTION: u32 = 0x1c4; // (option, value) the lobby options' field (0: the load type)
pub const EE_SCREENS_GAME_LE_DIFFICULTY_LEVELS: u32 = 0x1c5; // (level) gDifficultyLevel and gDifficultyLevel2
pub const EE_SCREENS_OP_LE_COMBO_DELETE_LINE: u32 = 0x1c6; // (control, line) a combo box's DeleteLine
pub const EE_SCREENS_OP_LE_COMBO_LINES: u32 = 0x1c7; // (control) -> a combo box's list's GetLineCount
pub const EE_SCREENS_OP_LE_TYPE_SELECT: u32 = 0x1c8; // (control, select, line) the line without the change event
pub const EE_SCREENS_OP_LE_HAS_TRIGGER: u32 = 0x1c9; // (control, trigger) -> GetTriggerEvent != NULL
pub const EE_SCREENS_OP_LE_FORM_VISIBLE: u32 = 0x1d0; // (form) -> the manager's IsFormVisible
pub const EE_SCREENS_GAME_LE_DISCONNECT: u32 = 0x1d5; // NEMClientDisconnectionNotification(false) sent
pub const EE_SCREENS_GAME_LE_REMOVE_HOST: u32 = 0x1d6; // EEARemovePlayer(0xfe) posted
pub const EE_SCREENS_GAME_LE_LOBBY_REJOIN: u32 = 0x1d7; // -> the lobby's room rejoined (true without a lobby)
pub const EE_SCREENS_GAME_LE_START_SERVER: u32 = 0x1d9; // (humans, players) the server closed for the start
pub const EE_SCREENS_GAME_LE_START_LOADING: u32 = 0x1da; // (humans, seed) EEMStartLoading sent
pub const EE_SCREENS_GAME_LE_SAVE_LAST_OPTIONS: u32 = 0x1db; // the preferences' SetLastGameOptions(gGameOptions)
pub const EE_SCREENS_GAME_LE_FULL_PLAYER: u32 = 0x1dd; // (slot) EEMFullPlayerInformation of the slot sent
pub const EE_SCREENS_GAME_LE_RULE: u32 = 0x1df; // (which: LE_RULE_*, argument) -> a value of the rules' tables
pub const EE_SCREENS_GAME_LE_FIND_GENERATOR: u32 = 0x1e0; // (source) -> its map type's generator's line, bit 31: none
pub const EE_SCREENS_GAME_LE_BOOT_FREE: u32 = 0x1e1; // the boot question's slot copy freed
pub const EE_SCREENS_GAME_LE_BOOT_REFUSE: u32 = 0x1e2; // (type) the lobby game's counts and the server's RefuseClient(copy)
pub const EE_SCREENS_GAME_LE_XFER: u32 = 0x1e3; // (slot, old id) the old transfer aborted, the header's file sent -> id
pub const EE_SCREENS_GAME_LE_HEADER_PLAYERS: u32 = 0x1e4; // -> the loaded header's mNumPlayers
pub const EE_SCREENS_GAME_LE_APPLY_SAVED: u32 = 0x1e5; // the loaded header's options applied, EEMFullGameOptions sent
/// The lobby options copied (their assignment checks each value) with load type 0, and back.
pub const EE_SCREENS_GAME_LE_RANDOM_MAP_OPTIONS: u32 = 0x1e6;
/// Texts (ee_screenscpp_text / _put_text).
pub const EE_SCREENS_TEXT_LE_MAP_TYPE: u32 = 0x60; // (source) the options' mMapType; put: the lobby's
pub const EE_SCREENS_TEXT_LE_SEND_MAP_TYPE: u32 = 0x61; // put (line): EEMGameOptions(2, line, name) sent
pub const EE_SCREENS_TEXT_LE_GENERATOR_DISPLAY: u32 = 0x63; // (line) a generator's display name
pub const EE_SCREENS_TEXT_LE_MAP_DISPLAY: u32 = 0x64; // (source) its map type's generator display name
pub const EE_SCREENS_TEXT_LE_GENERATOR_NAME: u32 = 0x65; // (line) a generator's name
pub const EE_SCREENS_TEXT_LE_ENGINE: u32 = 0x66; // (choice) an engine's text (Classic, Random, an AI's name)
pub const EE_SCREENS_TEXT_LE_CHECK_LOAD: u32 = 0x67; // put (file, directory): the start's load check -> LE_LOAD_*
pub const EE_SCREENS_TEXT_LE_OPEN_HEADER: u32 = 0x68; // put (file, directory; load type): the load's -> LE_LOAD_*
pub const EE_SCREENS_TEXT_LE_MISSING: u32 = 0x69; // the last check's missing lines, each ended by a line break
pub const EE_SCREENS_TEXT_LE_BOOT_QUESTION: u32 = 0x6a; // put: the boot question on the slot copy
pub const EE_SCREENS_TEXT_LE_CHECK_LABEL: u32 = 0x6b; // (control) a check box's text label's first line; none: missing
/// The lock's kinds.
pub const EE_SCREENS_LE_READ_LOCK: u32 = 0;
pub const EE_SCREENS_LE_READ_UNLOCK: u32 = 1;
pub const EE_SCREENS_LE_WRITE_LOCK: u32 = 2;
pub const EE_SCREENS_LE_WRITE_UNLOCK: u32 = 3;
/// A load check's or header's outcome.
pub const EE_SCREENS_LE_LOAD_NOT_FOUND: u32 = 0;
pub const EE_SCREENS_LE_LOAD_READ_ERROR: u32 = 1;
pub const EE_SCREENS_LE_LOAD_MISMATCH: u32 = 2;
pub const EE_SCREENS_LE_LOAD_OK: u32 = 3;
/// The slots a record comes from: the lobby options', the boot question's copy, the loaded header's.
pub const EE_SCREENS_LE_SOURCE_LOBBY: u32 = 0;
pub const EE_SCREENS_LE_SOURCE_BOOT: u32 = 1;
pub const EE_SCREENS_LE_SOURCE_HEADER: u32 = 2;
/// The game type's copy of the options (random map: shown as the copy, which keeps a loaded game's map type).
pub const EE_SCREENS_LE_SOURCE_COPY: u32 = 3;
/// [`EE_SCREENS_GAME_LE_RULE`]'s tables.
pub const EE_SCREENS_LE_RULE_UNIT_MINIMUM: u32 = 1;
pub const EE_SCREENS_LE_RULE_UNIT_MAXIMUM: u32 = 2;
pub const EE_SCREENS_LE_RULE_UNIT_STEP: u32 = 3;
pub const EE_SCREENS_LE_RULE_WONDERS_MAXIMUM: u32 = 4;
pub const EE_SCREENS_LE_RULE_MAP_SIZES: u32 = 5;
pub const EE_SCREENS_LE_RULE_MAP_SIZE_NAME: u32 = 6;
pub const EE_SCREENS_LE_RULE_DIFFICULTIES: u32 = 7;
pub const EE_SCREENS_LE_RULE_DIFFICULTY_NAME: u32 = 8;
pub const EE_SCREENS_LE_RULE_SPEEDS: u32 = 9;
pub const EE_SCREENS_LE_RULE_SPEED_NAME: u32 = 10;
pub const EE_SCREENS_LE_RULE_VARIANTS: u32 = 11;
pub const EE_SCREENS_LE_RULE_VARIANT_SELECTABLE: u32 = 12;
pub const EE_SCREENS_LE_RULE_VARIANT_NAME: u32 = 13;
pub const EE_SCREENS_LE_RULE_RESOURCE_LEVELS: u32 = 14;
pub const EE_SCREENS_LE_RULE_RESOURCE_LEVEL_NAME: u32 = 15;
pub const EE_SCREENS_LE_RULE_STARTING_RESOURCES_NAME: u32 = 16;
pub const EE_SCREENS_LE_RULE_GENERATORS: u32 = 18;
pub const EE_SCREENS_LE_RULE_ENGINES: u32 = 19;
pub const EE_SCREENS_LE_RULE_DEFAULT_COLOUR: u32 = 20;
pub const EE_SCREENS_LE_RULE_STARTING_CITIZENS: u32 = 21;

/// One of the rules' values (EE_SCREENS_LE_RULE_*): gameoptions.yaml, db tables, generators, default colours, world constants.
#[cfg(not(test))]
pub(crate) fn le_rule(which: u32, arg: u32) -> u32 {
    use ee_data::tables::{game_variant, starting_resources, world_entry_or_default, EeDataList};
    let rules = crate::gamecpp::options::option_rules();
    match which {
        EE_SCREENS_LE_RULE_ENGINES => crate::cp_engine::ee_cp_engine_choice_count() as u32,
        EE_SCREENS_LE_RULE_UNIT_MINIMUM => crate::gamecpp::options::rule_long(&rules.unit_limit_minimum) as u32,
        EE_SCREENS_LE_RULE_UNIT_MAXIMUM => crate::gamecpp::options::rule_long(&rules.unit_limit_maximum) as u32,
        EE_SCREENS_LE_RULE_UNIT_STEP => rules.unit_limit_step as u32,
        EE_SCREENS_LE_RULE_WONDERS_MAXIMUM => crate::gamecpp::options::rule_long(&rules.wonders_maximum) as u32,
        EE_SCREENS_LE_RULE_MAP_SIZES => rules.map_sizes.len() as u32,
        EE_SCREENS_LE_RULE_MAP_SIZE_NAME => rules.map_sizes.get(arg as usize).map_or(0, |r| r.name_id as u32),
        EE_SCREENS_LE_RULE_DIFFICULTIES => rules.difficulties.len() as u32,
        EE_SCREENS_LE_RULE_DIFFICULTY_NAME => rules.difficulties.get(arg as usize).map_or(0, |r| r.name_id as u32),
        EE_SCREENS_LE_RULE_SPEEDS => rules.speeds.len() as u32,
        EE_SCREENS_LE_RULE_SPEED_NAME => rules.speeds.get(arg as usize).map_or(0, |r| r.name_id as u32),
        EE_SCREENS_LE_RULE_VARIANTS => EeDataList::GameVariants.count() as u32,
        EE_SCREENS_LE_RULE_VARIANT_SELECTABLE => game_variant(arg as usize).map_or(0, |row| row.mSelectable as u32),
        EE_SCREENS_LE_RULE_VARIANT_NAME => game_variant(arg as usize).map_or(0, |row| row.mNameID as u32),
        EE_SCREENS_LE_RULE_RESOURCE_LEVELS => EeDataList::StartingResources.count() as u32,
        EE_SCREENS_LE_RULE_RESOURCE_LEVEL_NAME | EE_SCREENS_LE_RULE_STARTING_RESOURCES_NAME => {
            starting_resources(arg as usize).map_or(0, |row| row.mNameID as u32)
        }
        EE_SCREENS_LE_RULE_GENERATORS => crate::ui_runtime::ui_objects::map_generators().count(),
        EE_SCREENS_LE_RULE_DEFAULT_COLOUR => {
            if arg < 16 {
                crate::gamecpp::globals::get!(gDefaultPlayerColors)[arg as usize] as u32
            } else {
                0
            }
        }
        EE_SCREENS_LE_RULE_STARTING_CITIZENS => {
            world_entry_or_default(ee_data::world_constants::EEWorldConstant::kWorldStartingCitizensDefault as u32)
                .mLongValue as u32
        }
        _ => 0,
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
const LE_TRANSFER: u32 = 256;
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
const LE_LOAD_LIST: u32 = 4;
const LE_LOAD_TITLE: u32 = 6;
const LE_SHOWN: u32 = 1;
const LE_HIDDEN: u32 = 0;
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
/// The game type box's lines (random map, saved game, scenario) and the start check's messages in
/// `EE_SCREENS_START_*`'s order.
const LE_IDS_GAME_TYPES: [u32; 3] = [31258, 31260, 31259];
const LE_IDS_START: [u32; 7] = [10058, 10009, 10063, 10016, 30411, 10041, 10052];
/// `EEMPlayerInformation`'s fields; `LobbyShowPlayer`'s flags.
const LE_INFO_TYPE: u32 = 0;
const LE_INFO_COLOUR: u32 = 2;
const LE_INFO_TEAM: u32 = 3;
const LE_INFO_CITIZENS: u32 = 4;
const LE_INFO_READY: u32 = 5;
const LE_INFO_ENGINE: u32 = 6;
const LE_SHOW_ALL: u32 = 8;
const LE_OPTION_LOAD_TYPE: u32 = 0;
const LE_OPTION_VICTORY: u32 = 17;
const LE_COMPUTER: u32 = 0;
const LE_HUMAN: u32 = 1;
const LE_OBSERVER: u32 = 2;
const LE_OPEN: u32 = 3;
const LE_CLOSED: u32 = 4;
const LE_LOAD_ERROR: i32 = 9;

/// A lobby slot (`EEGameOptionsPlayer`) but its name.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct EeScreensLobbyPlayerRecord {
    pub kind: u32,
    pub loaded_type: i32,
    pub ping: f32,
    pub slot: u32,
    pub color: u32,
    pub team: u32,
    pub citizens: u32,
    pub transfer: u32,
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
#[derive(Debug)]
pub struct LobbyForm {
    pub menus: [i32; 16],
    pub colours: [u32; 16],
    pub cancel_load_type: u32,
}

impl LobbyForm {
    pub const fn new() -> Self {
        LobbyForm { menus: [0; 16], colours: [0; 16], cancel_load_type: 0 }
    }
}

impl Default for LobbyForm {
    fn default() -> Self {
        Self::new()
    }
}

/// Requests from the lobby controller. The shared menu host and the
/// original trace adapter encode these as their existing four-word calls.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum LobbyCall {
    Show { control: u32, mode: u32 },
    ComboSelect { control: u32, line: u32 },
    TriggerHere { control: u32, trigger: Fire, event: u32 },
    Trigger { form: u32, control: u32, trigger: Fire, event: u32 },
    Lock(u32),
    Rule { table: u32, index: u32 },
    IsServer,
    PlayerInfo { field: u32, slot: u32, value: u32 },
    FormVisible(u32),
    SetCheckbox { control: u32, checked: bool },
    HasTrigger { control: u32, trigger: Fire },
    ComboClear(u32),
    TypeSelect { control: u32, line: Option<u32> },
    ComboLines(u32),
    CurrentFormIs(u32),
    FindGenerator(u32),
    Checkbox(u32),
    RemoveFirstLine(u32),
    FormListSelected { list_form: u32, control: u32 },
    Xfer { slot: u32, transfer: u32 },
    SetOption { option: u32, value: u32 },
    OpenEvent { form: u32, event: u32 },
    Pop,
    ApplySaved,
    HeaderPlayers,
    FullPlayer(u32),
    DifficultyLevels(u32),
    SendOption { option: u32, value: u32 },
    BootRefuse(u32),
    BootFree,
    StartServer { humans: u32, players: u32 },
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

impl LobbyCall {
    pub(crate) fn host_fields(self) -> (u32, [u32; 4]) {
        match self {
            Self::Show { control, mode } => (EE_SCREENS_OP_SHOW, [control, mode, 0, 0]),
            Self::ComboSelect { control, line } => (EE_SCREENS_OP_COMBO_SELECT, [control, line, 0, 0]),
            Self::TriggerHere { control, trigger, event } => {
                (EE_SCREENS_OP_TRIGGER_HERE, [control, trigger.trigger(), event, 0])
            }
            Self::Trigger { form, control, trigger, event } => {
                (EE_SCREENS_OP_TRIGGER, [form, control, trigger.trigger(), event])
            }
            Self::Lock(value) => (EE_SCREENS_GAME_LE_LOCK, [value, 0, 0, 0]),
            Self::Rule { table, index } => (EE_SCREENS_GAME_LE_RULE, [table, index, 0, 0]),
            Self::IsServer => (EE_SCREENS_GAME_IS_SERVER, [0, 0, 0, 0]),
            Self::PlayerInfo { field, slot, value } => (EE_SCREENS_GAME_LE_PLAYER_INFO, [field, slot, value, 0]),
            Self::FormVisible(value) => (EE_SCREENS_OP_LE_FORM_VISIBLE, [value, 0, 0, 0]),
            Self::SetCheckbox { control, checked } => (EE_SCREENS_OP_SET_CHECKBOX, [control, u32::from(checked), 0, 0]),
            Self::HasTrigger { control, trigger } => (EE_SCREENS_OP_LE_HAS_TRIGGER, [control, trigger.trigger(), 0, 0]),
            Self::ComboClear(value) => (EE_SCREENS_OP_COMBO_CLEAR, [value, 0, 0, 0]),
            Self::TypeSelect { control, line } => {
                (EE_SCREENS_OP_LE_TYPE_SELECT, [control, u32::from(line.is_some()), line.unwrap_or(0), 0])
            }
            Self::ComboLines(value) => (EE_SCREENS_OP_LE_COMBO_LINES, [value, 0, 0, 0]),
            Self::CurrentFormIs(value) => (EE_SCREENS_OP_CURRENT_FORM_IS, [value, 0, 0, 0]),
            Self::FindGenerator(value) => (EE_SCREENS_GAME_LE_FIND_GENERATOR, [value, 0, 0, 0]),
            Self::Checkbox(value) => (EE_SCREENS_OP_CHECKBOX, [value, 0, 0, 0]),
            Self::RemoveFirstLine(value) => (EE_SCREENS_OP_LE_COMBO_DELETE_LINE, [value, 0, 0, 0]),
            Self::FormListSelected { list_form, control } => {
                (EE_SCREENS_OP_FORM_LIST_SELECTED, [list_form, control, 0, 0])
            }
            Self::Xfer { slot, transfer } => (EE_SCREENS_GAME_LE_XFER, [slot, transfer, 0, 0]),
            Self::SetOption { option, value } => (EE_SCREENS_GAME_LE_SET_OPTION, [option, value, 0, 0]),
            Self::OpenEvent { form, event } => (EE_SCREENS_OP_OPEN_EVENT, [form, event, 0, 0]),
            Self::Pop => (EE_SCREENS_OP_POP, [0, 0, 0, 0]),
            Self::ApplySaved => (EE_SCREENS_GAME_LE_APPLY_SAVED, [0, 0, 0, 0]),
            Self::HeaderPlayers => (EE_SCREENS_GAME_LE_HEADER_PLAYERS, [0, 0, 0, 0]),
            Self::FullPlayer(value) => (EE_SCREENS_GAME_LE_FULL_PLAYER, [value, 0, 0, 0]),
            Self::DifficultyLevels(value) => (EE_SCREENS_GAME_LE_DIFFICULTY_LEVELS, [value, 0, 0, 0]),
            Self::SendOption { option, value } => (EE_SCREENS_GAME_LE_SEND_OPTION, [option, value, 0, 0]),
            Self::BootRefuse(value) => (EE_SCREENS_GAME_LE_BOOT_REFUSE, [value, 0, 0, 0]),
            Self::BootFree => (EE_SCREENS_GAME_LE_BOOT_FREE, [0, 0, 0, 0]),
            Self::StartServer { humans, players } => (EE_SCREENS_GAME_LE_START_SERVER, [humans, players, 0, 0]),
            Self::SrandTime => (EE_SCREENS_OP_SRAND_TIME, [0, 0, 0, 0]),
            Self::Rand => (EE_SCREENS_OP_RAND, [0, 0, 0, 0]),
            Self::StartLoading { humans, seed } => (EE_SCREENS_GAME_LE_START_LOADING, [humans, seed, 0, 0]),
            Self::SaveLastOptions => (EE_SCREENS_GAME_LE_SAVE_LAST_OPTIONS, [0, 0, 0, 0]),
            Self::LobbyRejoin => (EE_SCREENS_GAME_LE_LOBBY_REJOIN, [0, 0, 0, 0]),
            Self::IsClient => (EE_SCREENS_GAME_LE_IS_CLIENT, [0, 0, 0, 0]),
            Self::Disconnect => (EE_SCREENS_GAME_LE_DISCONNECT, [0, 0, 0, 0]),
            Self::RemoveHost => (EE_SCREENS_GAME_LE_REMOVE_HOST, [0, 0, 0, 0]),
            Self::EntityIndex => (EE_SCREENS_OP_ENTITY_INDEX, [0, 0, 0, 0]),
            Self::Push(value) => (EE_SCREENS_OP_PUSH, [value, 0, 0, 0]),
            Self::RandomMapOptions => (EE_SCREENS_GAME_LE_RANDOM_MAP_OPTIONS, [0, 0, 0, 0]),
        }
    }
}

/// Text lookups used by random map setup and the file picker. Only the
/// adapter to the shared menu host needs to encode control and line numbers.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum LobbyText {
    Engine(u32),
    GeneratorDisplay(u32),
    GeneratorName(u32),
    MapDisplay(u32),
    MapType,
    CheckLabel(u32),
    MissingFiles,
    SelectedFile(u32),
    SavedExtension,
    ScenarioExtension,
    SavedName,
    ScenarioName,
}

impl LobbyText {
    pub(crate) fn host_fields(self) -> (u32, u32) {
        match self {
            Self::Engine(index) => (EE_SCREENS_TEXT_LE_ENGINE, index),
            Self::GeneratorDisplay(index) => (EE_SCREENS_TEXT_LE_GENERATOR_DISPLAY, index),
            Self::GeneratorName(index) => (EE_SCREENS_TEXT_LE_GENERATOR_NAME, index),
            Self::MapDisplay(source) => (EE_SCREENS_TEXT_LE_MAP_DISPLAY, source),
            Self::MapType => (EE_SCREENS_TEXT_LE_MAP_TYPE, EE_SCREENS_LE_SOURCE_LOBBY),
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
    CheckLoad,
    OpenHeader(u32),
    BootQuestion,
    SavedName,
    ScenarioName,
    FileList,
}

impl TextTarget {
    pub(crate) fn host_fields(self) -> (u32, u32) {
        match self {
            Self::Label(control) => (EE_SCREENS_TEXT_LABEL, control),
            Self::Append(control) => (EE_SCREENS_TEXT_COMBO_APPEND, control),
            Self::Insert { control, line } => (EE_SCREENS_TEXT_COMBO_INSERT, control << 16 | line),
            Self::Message => (EE_SCREENS_TEXT_MESSAGE, 1),
            Self::MapType => (EE_SCREENS_TEXT_LE_MAP_TYPE, EE_SCREENS_LE_SOURCE_LOBBY),
            Self::SendMapType(line) => (EE_SCREENS_TEXT_LE_SEND_MAP_TYPE, line),
            Self::CheckLoad => (EE_SCREENS_TEXT_LE_CHECK_LOAD, 0),
            Self::OpenHeader(load_type) => (EE_SCREENS_TEXT_LE_OPEN_HEADER, load_type),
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
    fn epoch_titles(&self, sim_world: &ee_sim::World) -> ee_sim::tech::tech_ids::EpochTitles;
    /// Execute a controller request on the specified form.
    fn call(&mut self, form: u32, request: LobbyCall, sim_world: &mut ee_sim::World) -> u32;
    fn close_form(&mut self);
    fn text(&mut self, form: u32, field: LobbyText, sim_world: &mut ee_sim::World) -> Vec<u8> {
        self.text_checked(form, field, sim_world).unwrap_or_default()
    }
    /// A text of the game, `None` when the host says it is missing.
    fn text_checked(&mut self, form: u32, field: LobbyText, sim_world: &mut ee_sim::World) -> Option<Vec<u8>>;
    /// A text into the game; the host's answer.
    fn put_text(&mut self, form: u32, target: TextTarget, text: &[u8], sim_world: &mut ee_sim::World) -> u32;
    /// A resource string.
    fn string(&mut self, id: u32) -> Vec<u8>;
    /// A combo box's `GetCurrentSelection`: whether it has one, and the value it wrote either way.
    fn selection(&mut self, form: u32, control: u32) -> (bool, u32);
    fn player(&mut self, source: u32, index: u32, sim_world: &ee_sim::World) -> LobbyPlayer;
    fn put_player(&mut self, source: u32, index: u32, player: &LobbyPlayer, sim_world: &ee_sim::World);
    fn options(&mut self, source: u32, sim_world: &ee_sim::World) -> EeScreensLobbyOptionsRecord;
}

// ---- small helpers over the host

fn show<H: LobbyHost + ?Sized>(h: &mut H, form: u32, control: u32, mode: u32, sim_world: &mut ee_sim::World) {
    h.call(form, LobbyCall::Show { control, mode }, sim_world);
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
/// A control's trigger event (0: none) on a named form or on the event's.
fn trigger<H: LobbyHost + ?Sized>(
    h: &mut H,
    form: u32,
    control: u32,
    fire: Fire,
    event: u32,
    sim_world: &mut ee_sim::World,
) {
    if form == LE_FORM_EVENT {
        h.call(form, LobbyCall::TriggerHere { control, trigger: fire, event }, sim_world);
    } else {
        h.call(form, LobbyCall::Trigger { form, control, trigger: fire, event }, sim_world);
    }
}
/// Keep each lock paired with its release at the point where we enter
/// the host. The numeric operation is local to this protocol boundary.
enum OptionsLock {
    Read,
    Write,
}

impl OptionsLock {
    fn acquire<H: LobbyHost + ?Sized>(self, h: &mut H, world: &mut ee_sim::World) {
        let request = match self {
            Self::Read => EE_SCREENS_LE_READ_LOCK,
            Self::Write => EE_SCREENS_LE_WRITE_LOCK,
        };
        h.call(LE_FORM_LOBBY, LobbyCall::Lock(request), world);
    }

    fn release<H: LobbyHost + ?Sized>(self, h: &mut H, world: &mut ee_sim::World) {
        let request = match self {
            Self::Read => EE_SCREENS_LE_READ_UNLOCK,
            Self::Write => EE_SCREENS_LE_WRITE_UNLOCK,
        };
        h.call(LE_FORM_LOBBY, LobbyCall::Lock(request), world);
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
fn rule<H: LobbyHost + ?Sized>(h: &mut H, which: u32, arg: u32, sim_world: &mut ee_sim::World) -> u32 {
    h.call(LE_FORM_LOBBY, LobbyCall::Rule { table: which, index: arg }, sim_world)
}
fn is_server<H: LobbyHost + ?Sized>(h: &mut H, sim_world: &mut ee_sim::World) -> bool {
    h.call(LE_FORM_LOBBY, LobbyCall::IsServer, sim_world) != 0
}
fn message<H: LobbyHost + ?Sized>(h: &mut H, text: &[u8], sim_world: &mut ee_sim::World) {
    h.put_text(LE_FORM_LOBBY, TextTarget::Message, text, sim_world);
}
fn player_info<H: LobbyHost + ?Sized>(h: &mut H, field: u32, slot: u32, value: u32, sim_world: &mut ee_sim::World) {
    h.call(LE_FORM_LOBBY, LobbyCall::PlayerInfo { field, slot: slot as u32, value }, sim_world);
}
fn lobby_player<H: LobbyHost + ?Sized>(h: &mut H, index: u32, sim_world: &ee_sim::World) -> LobbyPlayer {
    h.player(EE_SCREENS_LE_SOURCE_LOBBY, index as u32, sim_world)
}
fn put_lobby_player<H: LobbyHost + ?Sized>(h: &mut H, index: u32, p: &LobbyPlayer, sim_world: &ee_sim::World) {
    h.put_player(EE_SCREENS_LE_SOURCE_LOBBY, index as u32, p, sim_world);
}
fn number(value: i64) -> Vec<u8> {
    value.to_string().into_bytes()
}
/// `sprintf("%ld", x)` of an `unsigned long` (a Windows `long`: 32 bits, signed).
fn number_u(value: u32) -> Vec<u8> {
    number(value as u32 as i32 as i64)
}
/// The options' value for each EEMGameOptions option number.
fn current_options(o: &EeScreensLobbyOptionsRecord) -> [i32; EE_SCREENS_OPTION_COUNT] {
    let mut c = [0 as i32; EE_SCREENS_OPTION_COUNT];
    c[EE_SCREENS_OPTION_MAP_SIZE as usize] = o.map_size as i32;
    c[EE_SCREENS_OPTION_RESOURCES as usize] = o.resources as i32;
    c[EE_SCREENS_OPTION_EPOCH_START as usize] = o.epoch_start;
    c[EE_SCREENS_OPTION_EPOCH_END as usize] = o.epoch_end;
    c[EE_SCREENS_OPTION_UNIT_LIMIT as usize] = o.unit_limit as i32;
    c[EE_SCREENS_OPTION_WONDERS as usize] = o.wonders as i32;
    c[EE_SCREENS_OPTION_VARIANT as usize] = o.variant as i32;
    c[EE_SCREENS_OPTION_DIFFICULTY as usize] = o.difficulty as i32;
    c[EE_SCREENS_OPTION_SPEED as usize] = o.speed as i32;
    c[EE_SCREENS_OPTION_RECORD_GAMES as usize] = o.record_games as i32;
    c[EE_SCREENS_OPTION_CUSTOM_CIVS as usize] = o.custom_civs as i32;
    c[EE_SCREENS_OPTION_REVEAL_MAP as usize] = o.reveal_map as i32;
    c[EE_SCREENS_OPTION_LOCK_TEAMS as usize] = o.lock_teams as i32;
    c[EE_SCREENS_OPTION_LOCK_SPEED as usize] = o.lock_speed as i32;
    c[EE_SCREENS_OPTION_CHEAT_CODES as usize] = o.cheat_codes as i32;
    c
}
/// The game variants' selectable flags (the variant box's lines).
fn selectable_variants<H: LobbyHost + ?Sized>(h: &mut H, sim_world: &mut ee_sim::World) -> Vec<bool> {
    let n = rule(h, EE_SCREENS_LE_RULE_VARIANTS, 0, sim_world);
    (0..n).map(|i| rule(h, EE_SCREENS_LE_RULE_VARIANT_SELECTABLE, i, sim_world) != 0).collect()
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
    let o = h.options(EE_SCREENS_LE_SOURCE_LOBBY, sim_world);
    EeScreensLobbyContext { server, multiplayer: o.multiplayer, load_type: o.load_type, host_ready: host.r.is_ready }
}

// ---- the rows

/// `LobbyShowPlayer`: part of a slot's row (`flags`: 0 type and name, 1 ping, 2 colour, 3 team, 4 citizens, 5 ready,
/// 6 the engine, 8 all).
pub fn show_player<H: LobbyHost + ?Sized>(
    h: &mut H,
    s: &Mutex<LobbyForm>,
    p: &LobbyPlayer,
    host: &LobbyPlayer,
    flags: u32,
    sim_world: &mut ee_sim::World,
) {
    const F: u32 = LE_FORM_LOBBY;
    if h.call(F, LobbyCall::FormVisible(F), sim_world) == 0 {
        return;
    }
    let c = context_view(h, host, sim_world);
    let plan = players::player_plan(&slot_view(p), &c);
    let slot = p.r.slot as u32;
    if flags == 0 || flags == LE_SHOW_ALL {
        if is_server(h, sim_world) {
            show_row(h, s, true, p, host, sim_world);
        } else {
            show_row(h, s, false, p, host, sim_world);
        }
        show_name(h, p, host, sim_world);
    }
    if flags == LE_INFO_READY || flags == LE_SHOW_ALL {
        show(h, F, slot.wrapping_add(LE_READY), plan.ready[0] as u32, sim_world);
        show(h, F, slot.wrapping_add(LE_READY_BITMAP), plan.ready[1] as u32, sim_world);
        h.call(F, LobbyCall::SetCheckbox { control: slot.wrapping_add(LE_READY), checked: p.r.is_ready }, sim_world);
    }
    if flags == LE_INFO_COLOUR || flags == LE_SHOW_ALL {
        show(h, F, slot.wrapping_add(LE_COLOUR), plan.colour[0] as u32, sim_world);
        show(h, F, slot.wrapping_add(LE_COLOUR_LABEL), plan.colour[1] as u32, sim_world);
        if h.call(F, LobbyCall::HasTrigger { control: slot.wrapping_add(LE_COLOUR), trigger: Fire::RightUp }, sim_world)
            != 0
        {
            if let Some(c) = s.lock().unwrap().colours.get_mut(slot as usize) {
                *c = p.r.color;
            }
        }
    }
    if flags == LE_INFO_TEAM || flags == LE_SHOW_ALL {
        show(h, F, slot.wrapping_add(LE_TEAM), plan.team[0] as u32, sim_world);
        show(h, F, slot.wrapping_add(LE_TEAM_LABEL), plan.team[1] as u32, sim_world);
        let text = if p.r.team == 0 { b"-".to_vec() } else { number_u(p.r.team) };
        let team = lobby_player(h, p.r.slot, sim_world).r.team as u32;
        let (ok, selection) = h.selection(F, slot.wrapping_add(LE_TEAM));
        if !ok || selection != team {
            select(h, F, slot.wrapping_add(LE_TEAM), team, sim_world);
        }
        label(h, F, slot.wrapping_add(LE_TEAM_LABEL), &text, sim_world);
    }
    if flags == LE_INFO_CITIZENS || flags == LE_SHOW_ALL {
        show(h, F, slot.wrapping_add(LE_CITIZENS), plan.citizens[0] as u32, sim_world);
        show(h, F, slot.wrapping_add(LE_CITIZENS_LABEL), plan.citizens[1] as u32, sim_world);
        select(h, F, slot.wrapping_add(LE_CITIZENS), (p.r.citizens as u32).wrapping_sub(1), sim_world);
        label(h, F, slot.wrapping_add(LE_CITIZENS_LABEL), &number_u(p.r.citizens), sim_world);
    }
    if flags == 0 || flags == LE_INFO_ENGINE || flags == LE_SHOW_ALL {
        show_engine(h, p, host, sim_world);
    }
}

/// `LobbyShowHostRow` (`host_view`) or `LobbyShowClientRow`: the type box (refilled when its menu changes), the name
/// label's text, which controls are editable.
fn show_row<H: LobbyHost + ?Sized>(
    h: &mut H,
    s: &Mutex<LobbyForm>,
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
    let menu = s.lock().unwrap().menus[slot];
    if menu != row.menu {
        fill_player_types(h, row.menu, p, (slot as u32).wrapping_add(LE_TYPE), sim_world);
        s.lock().unwrap().menus[slot] = row.menu;
    }
    let name = (slot as u32).wrapping_add(LE_NAME);
    let text = match row.text {
        EE_SCREENS_LOBBY_TEXT_COMPUTER => h.string(LE_IDS_COMPUTER),
        EE_SCREENS_LOBBY_TEXT_NAME => p.name.clone(),
        EE_SCREENS_LOBBY_TEXT_OPEN => h.string(LE_IDS_OPEN),
        _ => h.string(LE_IDS_CLOSED),
    };
    label(h, F, name, &text, sim_world);
    show_row_controls(h, p.r.slot as u32, row.controls, sim_world);
}

/// `LobbyFillPlayerTypes`: the type box's lines of a menu, then the slot's type selected.
fn fill_player_types<H: LobbyHost + ?Sized>(
    h: &mut H,
    menu: i32,
    p: &LobbyPlayer,
    control: u32,
    sim_world: &mut ee_sim::World,
) {
    const F: u32 = LE_FORM_LOBBY;
    h.call(F, LobbyCall::ComboClear(control), sim_world);
    for &line in players::player_type_lines(menu) {
        let text = match line {
            EE_SCREENS_LOBBY_LINE_NAME => p.name.clone(),
            EE_SCREENS_LOBBY_LINE_OPEN => h.string(LE_IDS_OPEN),
            EE_SCREENS_LOBBY_LINE_COMPUTER => h.string(LE_IDS_COMPUTER),
            EE_SCREENS_LOBBY_LINE_CLOSED => h.string(LE_IDS_CLOSED),
            _ => h.string(LE_IDS_OBSERVE),
        };
        append(h, F, control, &text, sim_world);
    }
    // LobbySelectPlayerType: the line without firing the box's change event
    let line = players::player_type_line(menu, p.r.kind);
    h.call(F, LobbyCall::TypeSelect { control, line }, sim_world);
}

/// `LobbyShowRowControls`: the ready, team, colour and bonus pairs (label, control); an editable team box gets its
/// change event.
fn show_row_controls<H: LobbyHost + ?Sized>(h: &mut H, slot: u32, controls: [u32; 4], sim_world: &mut ee_sim::World) {
    const F: u32 = LE_FORM_LOBBY;
    let pairs = [
        (LE_READY_BITMAP, LE_READY),
        (LE_TEAM_LABEL, LE_TEAM),
        (LE_COLOUR_LABEL, LE_COLOUR),
        (LE_CITIZENS_LABEL, LE_CITIZENS),
    ];
    for (k, (first, second)) in pairs.into_iter().enumerate() {
        let pair = players::row_pair(controls[k]);
        show(h, F, slot.wrapping_add(first), pair[0] as u32, sim_world);
        show(h, F, slot.wrapping_add(second), pair[1] as u32, sim_world);
        if k == 1 {
            let event = if controls[1] == 1 { EE_SCREENS_LE_TEAM } else { 0 };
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
    show(h, F, slot.wrapping_add(LE_TYPE), plan.box_mode as u32, sim_world);
    show(h, F, slot.wrapping_add(LE_NAME), plan.label_mode as u32, sim_world);
}

/// `LobbyFillEngineBox`: the engines past the box's lines appended.
fn fill_engine_box<H: LobbyHost + ?Sized>(h: &mut H, control: u32, sim_world: &mut ee_sim::World) {
    let count = rule(h, EE_SCREENS_LE_RULE_ENGINES, 0, sim_world);
    let mut k = h.call(LE_FORM_LOBBY, LobbyCall::ComboLines(control), sim_world);
    while k < count {
        let text = h.text(LE_FORM_LOBBY, LobbyText::Engine(k), sim_world);
        append(h, LE_FORM_LOBBY, control, &text, sim_world);
        k += 1;
    }
}

/// `LobbyShowEngine`: a computer row's engine, the host's box or the label.
fn show_engine<H: LobbyHost + ?Sized>(h: &mut H, p: &LobbyPlayer, host: &LobbyPlayer, sim_world: &mut ee_sim::World) {
    const F: u32 = LE_FORM_LOBBY;
    if p.r.slot >= 16 {
        return;
    }
    let slot = p.r.slot as u32;
    let count = rule(h, EE_SCREENS_LE_RULE_ENGINES, 0, sim_world);
    let engine = players::engine_choice(p.r.engine, count as u32) as u32;
    fill_engine_box(h, slot + LE_ENGINE, sim_world);
    let c = context_view(h, host, sim_world);
    let plan = players::player_plan(&slot_view(p), &c);
    show(h, F, slot + LE_ENGINE, plan.engine[0] as u32, sim_world);
    show(h, F, slot + LE_ENGINE_LABEL, plan.engine[1] as u32, sim_world);
    let (ok, selection) = h.selection(F, slot + LE_ENGINE);
    if !ok || selection != engine {
        select(h, F, slot + LE_ENGINE, engine, sim_world);
    }
    let text = h.text(F, LobbyText::Engine(engine), sim_world);
    label(h, F, slot + LE_ENGINE_LABEL, &text, sim_world);
}

/// `LobbyUpdatePlayer`: the given parts of one slot's row from the lobby options.
pub fn update_player<H: LobbyHost + ?Sized>(
    h: &mut H,
    s: &Mutex<LobbyForm>,
    slot: i32,
    flags: i32,
    sim_world: &mut ee_sim::World,
) {
    read_options(
        h,
        |h, sim_world| {
            let p = lobby_player(h, slot as u32, sim_world);
            let host = lobby_player(h, 0, sim_world);
            show_player(h, s, &p, &host, flags as u32, sim_world);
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
    show(h, LE_FORM_LOBBY, control, if edit { LE_SHOWN } else { LE_HIDDEN }, sim_world);
    show(h, LE_FORM_LOBBY, text, if edit { LE_HIDDEN } else { LE_SHOWN }, sim_world);
}
/// A map row (the leading label too) hidden, editable or a label.
fn show_map_row<H: LobbyHost + ?Sized>(
    h: &mut H,
    row: u32,
    label0: u32,
    control: u32,
    text: u32,
    sim_world: &mut ee_sim::World,
) {
    if row == EE_SCREENS_LOBBY_ROW_HIDDEN {
        show(h, LE_FORM_LOBBY, label0, LE_HIDDEN, sim_world);
        show(h, LE_FORM_LOBBY, control, LE_HIDDEN, sim_world);
        show(h, LE_FORM_LOBBY, text, LE_HIDDEN, sim_world);
    } else {
        show(h, LE_FORM_LOBBY, label0, LE_SHOWN, sim_world);
        show_option_row(h, row == EE_SCREENS_LOBBY_ROW_EDIT, control, text, sim_world);
    }
}

/// `LobbyShowGameOptions`: the options of `source` (the lobby's, or the game type's copy) as editable boxes for the
/// host before ready (random maps only) or labels; record games and victory stay hidden.
pub fn show_game_options<H: LobbyHost + ?Sized>(
    h: &mut H,
    source: u32,
    host: &LobbyPlayer,
    sim_world: &mut ee_sim::World,
) {
    const F: u32 = LE_FORM_LOBBY;
    let o = &h.options(source, sim_world);
    let g = h.options(EE_SCREENS_LE_SOURCE_LOBBY, sim_world);
    let ready = host.r.is_ready;
    let server = is_server(h, sim_world);
    if h.call(F, LobbyCall::CurrentFormIs(F), sim_world) == 0 {
        return;
    }
    const FLAGS: [(u32, u32, u32); EE_SCREENS_LOBBY_FLAGS] = [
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
        load_type: o.load_type as i32,
        lobby_load_type: g.load_type as i32,
        server,
        host_ready: ready,
        lobby_multiplayer: g.multiplayer,
        options_multiplayer: o.multiplayer,
        type_selected,
        type_selection: type_selection as u32,
        map_found: found & 0x8000_0000 == 0,
        map_line: (found & 0x7fff_ffff) as u32,
        epoch_selected,
        unit_limit: o.unit_limit as i32,
        unit_minimum: rule(h, EE_SCREENS_LE_RULE_UNIT_MINIMUM, 0, sim_world) as u32,
        unit_step: rule(h, EE_SCREENS_LE_RULE_UNIT_STEP, 0, sim_world) as i32 as i32,
        wonders: o.wonders,
        flags,
        checked: [false; EE_SCREENS_LOBBY_FLAGS],
    };
    for (i, f) in FLAGS.iter().enumerate() {
        v.checked[i] = h.call(F, LobbyCall::Checkbox(f.0), sim_world) != 0;
    }
    let plan = options::show_options(&v);
    if plan.set_type_line {
        select(h, F, LE_GAME_TYPE, plan.type_line as u32, sim_world);
    }
    let text = if plan.type_string != EE_SCREENS_LOBBY_NO_STRING {
        h.string(LE_IDS_GAME_TYPES[plan.type_string as usize])
    } else {
        Vec::new()
    };
    label(h, F, LE_GAME_TYPE_LABEL, &text, sim_world);
    show_option_row(h, plan.type_editable, LE_GAME_TYPE, LE_GAME_TYPE_LABEL, sim_world);
    select(h, F, LE_MAP_SIZE, o.map_size as u32, sim_world);
    let (_, size) = h.selection(F, LE_MAP_SIZE);
    let sizes = rule(h, EE_SCREENS_LE_RULE_MAP_SIZES, 0, sim_world);
    let id = rule(h, EE_SCREENS_LE_RULE_MAP_SIZE_NAME, if size < sizes { size } else { 0 }, sim_world);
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
        show(h, F, LE_SCENARIO_INFO, LE_SHOWN, sim_world);
        show(h, F, LE_SCENARIO_INFO_LABEL, LE_SHOWN, sim_world);
    } else {
        show(h, F, LE_SCENARIO_INFO, LE_HIDDEN, sim_world);
        show(h, F, LE_SCENARIO_INFO_LABEL, LE_HIDDEN, sim_world);
    }
    let edit = plan.editable;
    select(h, F, LE_RESOURCES, o.resources as u32, sim_world);
    let id = rule(h, EE_SCREENS_LE_RULE_STARTING_RESOURCES_NAME, o.resources as u32, sim_world);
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
    let id = rule(h, EE_SCREENS_LE_RULE_VARIANT_NAME, o.variant as u32, sim_world);
    let text = h.string(id);
    label(h, F, LE_VARIANT_LABEL, &text, sim_world);
    show_option_row(h, edit, LE_VARIANT, LE_VARIANT_LABEL, sim_world);
    select(h, F, LE_DIFFICULTY, o.difficulty as u32, sim_world);
    let n = rule(h, EE_SCREENS_LE_RULE_DIFFICULTIES, 0, sim_world);
    let id = rule(
        h,
        EE_SCREENS_LE_RULE_DIFFICULTY_NAME,
        if (o.difficulty as u32) < n { o.difficulty as u32 } else { 0 },
        sim_world,
    );
    let text = h.string(id);
    label(h, F, LE_DIFFICULTY_LABEL, &text, sim_world);
    show_option_row(h, edit, LE_DIFFICULTY, LE_DIFFICULTY_LABEL, sim_world);
    select(h, F, LE_SPEED, o.speed as u32, sim_world);
    let n = rule(h, EE_SCREENS_LE_RULE_SPEEDS, 0, sim_world);
    let id = rule(h, EE_SCREENS_LE_RULE_SPEED_NAME, if (o.speed as u32) < n { o.speed as u32 } else { 0 }, sim_world);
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
            EE_SCREENS_LOBBY_ROW_HIDDEN
        } else if i == EE_SCREENS_LOBBY_FLAGS - 1 {
            plan.cheats_row
        } else if edit {
            EE_SCREENS_LOBBY_ROW_EDIT
        } else {
            EE_SCREENS_LOBBY_ROW_LABEL
        };
        if row == EE_SCREENS_LOBBY_ROW_HIDDEN {
            show(h, F, f.0, LE_HIDDEN, sim_world);
            show(h, F, f.1, LE_HIDDEN, sim_world);
            show(h, F, f.2, LE_HIDDEN, sim_world);
        } else if row != EE_SCREENS_LOBBY_ROW_KEEP {
            let edit_row = row == EE_SCREENS_LOBBY_ROW_EDIT;
            show(h, F, f.0, if edit_row { LE_SHOWN } else { LE_HIDDEN }, sim_world);
            show(h, F, f.1, if edit_row { LE_HIDDEN } else { LE_SHOWN }, sim_world);
            show(h, F, f.2, if edit_row { LE_HIDDEN } else { LE_SHOWN }, sim_world);
        }
    }
    h.call(F, LobbyCall::SetCheckbox { control: LE_CHECK_VICTORY, checked: true }, sim_world);
    show(h, F, LE_CHECK_VICTORY, LE_HIDDEN, sim_world);
    show(h, F, LE_BITMAP_VICTORY, LE_HIDDEN, sim_world);
    show(h, F, LE_LABEL_VICTORY, LE_HIDDEN, sim_world);
}

/// `LobbyUpdateGameOptions`: the options shown from the lobby options.
pub fn update_game_options<H: LobbyHost + ?Sized>(h: &mut H, sim_world: &mut ee_sim::World) {
    read_options(
        h,
        |h, sim_world| {
            let host = lobby_player(h, 0, sim_world);
            show_game_options(h, EE_SCREENS_LE_SOURCE_LOBBY, &host, sim_world);
        },
        sim_world,
    );
}

/// `LobbyRefresh`: every slot and the options, then the form.
fn refresh<H: LobbyHost + ?Sized>(h: &mut H, s: &Mutex<LobbyForm>, sim_world: &mut ee_sim::World) {
    read_options(
        h,
        |h, sim_world| {
            let host = lobby_player(h, 0, sim_world);
            for i in 0..16 {
                let p = lobby_player(h, i, sim_world);
                show_player(h, s, &p, &host, LE_SHOW_ALL, sim_world);
            }
            show_game_options(h, EE_SCREENS_LE_SOURCE_LOBBY, &host, sim_world);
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
pub fn update_form<H: LobbyHost + ?Sized>(h: &mut H, s: &Mutex<LobbyForm>, sim_world: &mut ee_sim::World) {
    const F: u32 = LE_FORM_LOBBY;
    if h.call(F, LobbyCall::FormVisible(F), sim_world) == 0 {
        return;
    }
    read_options(
        h,
        |h, sim_world| {
            let titles = h.epoch_titles(sim_world);
            update_epoch_end(h, &titles, sim_world);
            let o = h.options(EE_SCREENS_LE_SOURCE_LOBBY, sim_world);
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
fn set_player_events<H: LobbyHost + ?Sized>(h: &mut H, s: &Mutex<LobbyForm>, slot: u32, sim_world: &mut ee_sim::World) {
    const F: u32 = LE_FORM_LOBBY;
    trigger(h, F, slot + LE_TYPE, Fire::Selection, EE_SCREENS_LE_PLAYER_TYPE, sim_world);
    let colour = rule(h, EE_SCREENS_LE_RULE_DEFAULT_COLOUR, slot, sim_world);
    s.lock().unwrap().colours[slot as usize] = colour as u32;
    trigger(h, F, slot + LE_COLOUR, Fire::ButtonUp, EE_SCREENS_LE_COLOR_UP, sim_world);
    trigger(h, F, slot + LE_COLOUR, Fire::RightUp, EE_SCREENS_LE_COLOR_DOWN, sim_world);
    trigger(h, F, slot + LE_TEAM, Fire::Selection, EE_SCREENS_LE_TEAM, sim_world);
    trigger(h, F, slot + LE_READY, Fire::ButtonUp, EE_SCREENS_LE_READY, sim_world);
}

/// `LobbySetHostEvents`: the type boxes of slots 1 to 15, every slot's citizens box and engine box (filled).
fn set_host_events<H: LobbyHost + ?Sized>(h: &mut H, sim_world: &mut ee_sim::World) {
    const F: u32 = LE_FORM_LOBBY;
    for i in 31..46 {
        trigger(h, F, i, Fire::Selection, EE_SCREENS_LE_PLAYER_TYPE, sim_world);
    }
    for i in LE_CITIZENS..LE_CITIZENS + 16 {
        trigger(h, F, i, Fire::Selection, EE_SCREENS_LE_CITIZENS, sim_world);
    }
    for i in LE_ENGINE..LE_ENGINE + 16 {
        fill_engine_box(h, i, sim_world);
        trigger(h, F, i, Fire::Selection, EE_SCREENS_LE_ENGINE, sim_world);
    }
}

/// `LobbySetGameOptionEvents`: the host's option boxes and check boxes.
fn set_game_option_events<H: LobbyHost + ?Sized>(h: &mut H, sim_world: &mut ee_sim::World) {
    const F: u32 = LE_FORM_LOBBY;
    let boxes = [
        (LE_GAME_TYPE, EE_SCREENS_LE_GAME_TYPE),
        (LE_MAP_SIZE, EE_SCREENS_LE_MAP_SIZE),
        (LE_MAP_TYPE, EE_SCREENS_LE_MAP_TYPE),
        (LE_RESOURCES, EE_SCREENS_LE_RESOURCES),
        (LE_EPOCH_START, EE_SCREENS_LE_EPOCH_START),
        (LE_EPOCH_END, EE_SCREENS_LE_EPOCH_END),
        (LE_UNIT_LIMIT, EE_SCREENS_LE_UNIT_LIMIT),
        (LE_WONDERS, EE_SCREENS_LE_WONDERS),
        (LE_VARIANT, EE_SCREENS_LE_VARIANT),
        (LE_DIFFICULTY, EE_SCREENS_LE_DIFFICULTY),
        (LE_SPEED, EE_SCREENS_LE_SPEED),
    ];
    for (control, event) in boxes {
        trigger(h, F, control, Fire::Selection, event, sim_world);
    }
    let checks = [
        (LE_CHECK_RECORD, EE_SCREENS_LE_RECORD_GAMES),
        (LE_CHECK_REVEAL, EE_SCREENS_LE_REVEAL_MAP),
        (LE_CHECK_CUSTOM, EE_SCREENS_LE_CUSTOM_CIVS),
        (LE_CHECK_LOCK_TEAMS, EE_SCREENS_LE_LOCK_TEAMS),
        (LE_CHECK_LOCK_SPEED, EE_SCREENS_LE_LOCK_SPEED),
        (LE_CHECK_CHEATS, EE_SCREENS_LE_CHEAT_CODES),
        (LE_CHECK_VICTORY, EE_SCREENS_LE_VICTORY),
    ];
    for (control, event) in checks {
        trigger(h, F, control, Fire::Checked, event, sim_world);
        trigger(h, F, control, Fire::Unchecked, event, sim_world);
    }
}

/// `LobbyShowTransferProgress`: a client's file transfer percentage on its row; 0 or 100 hide it, and at 100 the
/// host clears the slot's transfer.
pub fn show_transfer_progress<H: LobbyHost + ?Sized>(h: &mut H, slot: u8, progress: u8, sim_world: &mut ee_sim::World) {
    const F: u32 = LE_FORM_LOBBY;
    if h.call(F, LobbyCall::FormVisible(F), sim_world) == 0 || slot == 0 || slot >= 16 {
        return;
    }
    let control = slot as u32 + LE_TRANSFER;
    if progress != 100 && progress != 0 {
        if h.call(F, LobbyCall::CurrentFormIs(F), sim_world) != 0 {
            label(h, F, control, &number(progress as i64), sim_world);
            show(h, F, control, LE_SHOWN, sim_world);
        }
    } else {
        show(h, F, control, LE_HIDDEN, sim_world);
        if progress == 100 && is_server(h, sim_world) {
            write_options(
                h,
                |h, sim_world| {
                    let mut p = lobby_player(h, slot as u32, sim_world);
                    p.r.transfer = 0;
                    put_lobby_player(h, slot as u32, &p, sim_world);
                },
                sim_world,
            );
        }
    }
}

/// `LobbyOpen`: the boxes filled (citizens, teams, map sizes and types, resources, epochs, unit limits, wonders,
/// variants, difficulties, speeds, game types), the type menus forgotten, the engine column's header.
fn lobby_open<H: LobbyHost + ?Sized>(h: &mut H, s: &Mutex<LobbyForm>, sim_world: &mut ee_sim::World) {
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
    let sizes = rule(h, EE_SCREENS_LE_RULE_MAP_SIZES, 0, sim_world);
    for k in 0..sizes {
        let id = rule(h, EE_SCREENS_LE_RULE_MAP_SIZE_NAME, k, sim_world);
        let text = h.string(id);
        append(h, F, LE_MAP_SIZE, &text, sim_world);
    }
    let generators = rule(h, EE_SCREENS_LE_RULE_GENERATORS, 0, sim_world);
    for j in 0..generators {
        let text = h.text(F, LobbyText::GeneratorDisplay(j), sim_world);
        append(h, F, LE_MAP_TYPE, &text, sim_world);
    }
    let levels = rule(h, EE_SCREENS_LE_RULE_RESOURCE_LEVELS, 0, sim_world);
    for j in 0..levels {
        let id = rule(h, EE_SCREENS_LE_RULE_RESOURCE_LEVEL_NAME, j, sim_world);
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
    let minimum = rule(h, EE_SCREENS_LE_RULE_UNIT_MINIMUM, 0, sim_world);
    let maximum = rule(h, EE_SCREENS_LE_RULE_UNIT_MAXIMUM, 0, sim_world);
    let step = rule(h, EE_SCREENS_LE_RULE_UNIT_STEP, 0, sim_world);
    let mut j = minimum;
    while j <= maximum {
        append(h, F, LE_UNIT_LIMIT, &number(j as i32 as i64), sim_world);
        j = j.wrapping_add(step);
    }
    let text = h.string(LE_IDS_OFF);
    append(h, F, LE_WONDERS, &text, sim_world);
    let wonders = rule(h, EE_SCREENS_LE_RULE_WONDERS_MAXIMUM, 0, sim_world);
    for j in 1..=wonders {
        append(h, F, LE_WONDERS, &number(j as i64), sim_world);
    }
    let variants = rule(h, EE_SCREENS_LE_RULE_VARIANTS, 0, sim_world);
    for j in 0..variants {
        if rule(h, EE_SCREENS_LE_RULE_VARIANT_SELECTABLE, j, sim_world) != 0 {
            let id = rule(h, EE_SCREENS_LE_RULE_VARIANT_NAME, j, sim_world);
            let text = h.string(id);
            append(h, F, LE_VARIANT, &text, sim_world);
        }
    }
    let n = rule(h, EE_SCREENS_LE_RULE_DIFFICULTIES, 0, sim_world);
    for k in 0..n {
        let id = rule(h, EE_SCREENS_LE_RULE_DIFFICULTY_NAME, k, sim_world);
        let text = h.string(id);
        append(h, F, LE_DIFFICULTY, &text, sim_world);
    }
    let n = rule(h, EE_SCREENS_LE_RULE_SPEEDS, 0, sim_world);
    for k in 0..n {
        let id = rule(h, EE_SCREENS_LE_RULE_SPEED_NAME, k, sim_world);
        let text = h.string(id);
        append(h, F, LE_SPEED, &text, sim_world);
    }
    for id in LE_IDS_GAME_TYPES {
        let text = h.string(id);
        append(h, F, LE_GAME_TYPE, &text, sim_world);
    }
    s.lock().unwrap().menus = [0; 16];
    for i in 0..16 {
        show(h, F, LE_ENGINE + i, LE_HIDDEN, sim_world);
        show(h, F, LE_ENGINE_LABEL + i, LE_HIDDEN, sim_world);
    }
}

/// The single-player Random Map screen opened.
fn activate<H: LobbyHost + ?Sized>(h: &mut H, s: &Mutex<LobbyForm>, sim_world: &mut ee_sim::World) {
    const F: u32 = LE_FORM_EVENT;
    lobby_open(h, s, sim_world);
    trigger(h, F, LE_CANCEL, Fire::ButtonUp, EE_SCREENS_LE_CANCEL, sim_world);
    trigger(h, F, LE_START, Fire::ButtonUp, EE_SCREENS_LE_START, sim_world);
    show(h, F, LE_START, LE_SHOWN, sim_world);
}

// ---- the start check, the loads

/// `LobbyCheckStart`: whether the game may start (a loaded game's file opens and matches; the players, colours,
/// teams, ready boxes and transfers), each reason shown.
fn check_start<H: LobbyHost + ?Sized>(h: &mut H, sim_world: &mut ee_sim::World) -> bool {
    let o = h.options(EE_SCREENS_LE_SOURCE_LOBBY, sim_world);
    let mut load_ok = true;
    if o.load_type != 0 {
        let directory: &[u8] = if o.load_type == 2 { b"Saved Games\\" } else { b"Scenarios\\" };
        let file = h.text(LE_FORM_LOBBY, LobbyText::MapType, sim_world);
        let outcome =
            h.put_text(LE_FORM_LOBBY, TextTarget::CheckLoad, &[&file[..], b"\0", directory].concat(), sim_world);
        load_problem(h, outcome, sim_world);
        load_ok = outcome == EE_SCREENS_LE_LOAD_OK;
    }
    let mut slots = [EeScreensLobbyStartSlot::default(); 16];
    for (i, slot) in slots.iter_mut().enumerate() {
        let p = lobby_player(h, i as u32, sim_world);
        *slot = EeScreensLobbyStartSlot {
            kind: p.r.kind,
            color: p.r.color,
            team: p.r.team,
            ready: p.r.is_ready,
            transfer: p.r.transfer,
        };
    }
    let start = options::start_check(o.load_type, load_ok, o.multiplayer, &slots);
    for &m in &start.messages[..start.count as usize] {
        let text = h.string(LE_IDS_START[m as usize]);
        message(h, &text, sim_world);
    }
    if start.hide_rows {
        for i in 257..272 {
            show(h, LE_FORM_LOBBY, i, LE_HIDDEN, sim_world);
        }
    }
    start.result
}

/// A load check's or header's problem shown: the file not found, a read error, the options' missing lines.
fn load_problem<H: LobbyHost + ?Sized>(h: &mut H, outcome: u32, sim_world: &mut ee_sim::World) {
    let text = match outcome {
        EE_SCREENS_LE_LOAD_NOT_FOUND => h.string(LE_IDS_NOT_FOUND),
        EE_SCREENS_LE_LOAD_READ_ERROR => h.string(LE_IDS_READ_ERROR),
        EE_SCREENS_LE_LOAD_MISMATCH => h.text(LE_FORM_LOBBY, LobbyText::MissingFiles, sim_world),
        _ => return,
    };
    message(h, &text, sim_world);
}

/// `LobbyFindFile`: the load screen's Load: the picked file's header checked against the lobby's options, the file
/// sent to the joined humans, its options and players applied; the load screen closed. `kErrorOK` (0) with its name.
fn find_file<H: LobbyHost + ?Sized>(
    h: &mut H,
    s: &Mutex<LobbyForm>,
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
                let outcome = h.put_text(
                    LE_FORM_LOBBY,
                    TextTarget::OpenHeader(load_type),
                    &[&file[..], b"\0", directory].concat(),
                    sim_world,
                );
                match outcome {
                    EE_SCREENS_LE_LOAD_OK => {
                        name = picked;
                        for i in 1..16 {
                            let mut p = lobby_player(h, i, sim_world);
                            if p.r.kind != LE_HUMAN && p.r.kind != LE_OBSERVER {
                                continue;
                            }
                            p.r.transfer = h.call(
                                LE_FORM_LOBBY,
                                LobbyCall::Xfer { slot: i as u32, transfer: p.r.transfer as u32 },
                                sim_world,
                            ) as u32;
                            put_lobby_player(h, i, &p, sim_world);
                        }
                        h.call(
                            LE_FORM_LOBBY,
                            LobbyCall::SetOption { option: LE_OPTION_LOAD_TYPE, value: load_type },
                            sim_world,
                        );
                        h.put_text(LE_FORM_LOBBY, TextTarget::MapType, &file, sim_world);
                        apply_saved_game_options(h, sim_world);
                        result = rebuild_players(h, s, sim_world);
                        done = true;
                    }
                    EE_SCREENS_LE_LOAD_MISMATCH => {
                        load_problem(h, outcome, sim_world);
                        result = LE_LOAD_ERROR;
                    }
                    _ => load_problem(h, outcome, sim_world),
                }
            }
        },
        sim_world,
    );
    if done {
        h.call(LE_FORM_LOAD, LobbyCall::OpenEvent { form: LE_FORM_LOAD, event: 0 }, sim_world);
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
fn take_saved(p: &mut LobbyPlayer, saved: &LobbyPlayer, kind: u32, with_engine: bool) {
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
fn rebuild_players<H: LobbyHost + ?Sized>(h: &mut H, s: &Mutex<LobbyForm>, sim_world: &mut ee_sim::World) -> i32 {
    let mut others: Vec<LobbyPlayer> = Vec::new();
    let mut humans: Vec<LobbyPlayer> = Vec::new();
    for i in 0..16 {
        let mut p = lobby_player(h, 15 - i, sim_world);
        if p.r.kind == LE_HUMAN || p.r.kind == LE_OBSERVER {
            humans.push(p);
        } else {
            p.r.kind = LE_CLOSED;
            others.push(p);
        }
    }
    let mut out_of_slots = false;
    let saved_game = h.options(EE_SCREENS_LE_SOURCE_LOBBY, sim_world).load_type == 2;
    if !humans.is_empty() {
        if saved_game {
            for j in 0..16 {
                let saved = h.player(EE_SCREENS_LE_SOURCE_HEADER, j, sim_world);
                let human = saved.r.kind == LE_HUMAN || saved.r.kind == LE_OBSERVER;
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
                    LE_OPEN
                } else if saved.r.kind != LE_COMPUTER {
                    LE_CLOSED
                } else {
                    LE_COMPUTER
                };
                take_saved(&mut p, &saved, kind, true);
                put_lobby_player(h, p.r.slot, &p, sim_world);
            }
        } else {
            let saved = h.player(EE_SCREENS_LE_SOURCE_HEADER, 0, sim_world);
            let mut p = humans.pop().unwrap();
            keep_human(&mut p, &saved);
            put_lobby_player(h, p.r.slot, &p, sim_world);
            let count = h.call(LE_FORM_LOBBY, LobbyCall::HeaderPlayers, sim_world) as i32;
            for j in 1..16i32 {
                if j < count.wrapping_sub(1) {
                    let saved = h.player(EE_SCREENS_LE_SOURCE_HEADER, j as u32, sim_world);
                    if saved.r.b36 {
                        let Some(mut p) = others.pop() else {
                            out_of_slots = true;
                            break;
                        };
                        take_saved(&mut p, &saved, LE_COMPUTER, true);
                        put_lobby_player(h, p.r.slot, &p, sim_world);
                    } else if let Some(mut p) = humans.pop() {
                        keep_human(&mut p, &saved);
                        put_lobby_player(h, p.r.slot, &p, sim_world);
                    } else {
                        let Some(mut p) = others.pop() else {
                            out_of_slots = true;
                            break;
                        };
                        take_saved(&mut p, &saved, LE_OPEN, false);
                        put_lobby_player(h, p.r.slot, &p, sim_world);
                    }
                } else {
                    let Some(mut p) = others.pop() else {
                        out_of_slots = true;
                        break;
                    };
                    p.r.kind = LE_CLOSED;
                    p.r.loaded_type = LE_CLOSED as i32;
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
            show_player(h, s, &p, &host, LE_SHOW_ALL, sim_world);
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
    if h.options(EE_SCREENS_LE_SOURCE_LOBBY, sim_world).load_type == 0 {
        for i in 0..16 {
            let p = lobby_player(h, i, sim_world);
            if p.r.color == colour && p.r.kind == LE_HUMAN {
                count += 1;
            }
        }
    }
    count <= 1
}

// ---- the option events

/// An option event's change (ee_screens lobby_options.rs option_change): each message sent and its value stored,
/// under the options' write lock (the caller's).
fn change_option<H: LobbyHost + ?Sized>(h: &mut H, option: i32, selection: u32, sim_world: &mut ee_sim::World) {
    let o = h.options(EE_SCREENS_LE_SOURCE_LOBBY, sim_world);
    let titles = h.epoch_titles(sim_world);
    let state = EeScreensLobbyOptionState {
        current: current_options(&o),
        epoch_count: titles.count,
        unit_minimum: rule(h, EE_SCREENS_LE_RULE_UNIT_MINIMUM, 0, sim_world) as u32,
        unit_step: rule(h, EE_SCREENS_LE_RULE_UNIT_STEP, 0, sim_world) as i32 as i32,
    };
    let selectable = if option == EE_SCREENS_OPTION_VARIANT { selectable_variants(h, sim_world) } else { Vec::new() };
    let change = options::option_change(option, selection as u32, &state, &selectable);
    for (i, m) in change.messages[..change.count as usize].iter().enumerate() {
        if i == 0 && change.update_epoch_end {
            update_epoch_end(h, &titles, sim_world);
        }
        if change.set_difficulty {
            h.call(LE_FORM_LOBBY, LobbyCall::DifficultyLevels(m.value as u32), sim_world);
        }
        h.call(LE_FORM_LOBBY, LobbyCall::SendOption { option: m.option as u32, value: m.value as u32 }, sim_world);
        h.call(LE_FORM_LOBBY, LobbyCall::SetOption { option: m.option as u32, value: m.value as u32 }, sim_world);
    }
}
/// A check box option's event: its state, under the write lock.
fn change_flag<H: LobbyHost + ?Sized>(h: &mut H, option: i32, control: u32, sim_world: &mut ee_sim::World) {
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
fn change_selection<H: LobbyHost + ?Sized>(h: &mut H, option: i32, control: u32, sim_world: &mut ee_sim::World) {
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
    s: &Mutex<LobbyForm>,
    control: u32,
    up: bool,
    sim_world: &mut ee_sim::World,
) {
    write_options(
        h,
        |h, sim_world| {
            let mut p = lobby_player(h, control.wrapping_sub(LE_COLOUR) as u32, sim_world);
            let colour = {
                let mut st = s.lock().unwrap();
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
            player_info(h, LE_INFO_COLOUR, p.r.slot, p.r.color as u32, sim_world);
            put_lobby_player(h, p.r.slot, &p, sim_world);
        },
        sim_world,
    );
}

/// `EEUIELEChangePlayerType`: the host asks before booting a human from a slot, other changes apply and are sent at
/// once; a client can only switch its own slot between player and observer.
fn change_player_type<H: LobbyHost + ?Sized>(
    h: &mut H,
    s: &Mutex<LobbyForm>,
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
                    let mut menu = s.lock().unwrap().menus[p.r.slot as usize];
                    changed = p.r.kind != players::player_type_from_menu(selection, menu) as u32;
                    if changed {
                        if p.r.kind == LE_HUMAN || p.r.kind == LE_OBSERVER {
                            ask = true;
                            // a joined human's box lists its name first (menu 2, or 5 in scenarios): skip that entry and map
                            // the rest through the same menu without the name (1 or 4); picking the name changes nothing
                            if menu == 2 || menu == 5 {
                                if selection == 0 {
                                    changed = false;
                                }
                                selection = selection.wrapping_sub(1);
                                menu = if menu == 2 { 1 } else { 4 };
                            }
                        }
                        if changed {
                            p.r.kind = players::player_type_from_menu(selection, menu) as u32;
                        }
                    }
                } else {
                    match p.r.kind {
                        1 => changed = selection != 0,
                        2 => changed = selection != 1,
                        _ => {}
                    }
                    if changed {
                        match selection {
                            0 => p.r.kind = LE_HUMAN,
                            1 => p.r.kind = LE_OBSERVER,
                            _ => {}
                        }
                    }
                }
                if changed {
                    if ask {
                        h.put_player(EE_SCREENS_LE_SOURCE_BOOT, 0, &p, sim_world);
                        let text = h.string(LE_IDS_BOOT);
                        h.put_text(LE_FORM_LOBBY, TextTarget::BootQuestion, &text, sim_world);
                    } else {
                        put_lobby_player(h, p.r.slot, &p, sim_world);
                        let host = lobby_player(h, 0, sim_world);
                        show_player(h, s, &p, &host, 0, sim_world);
                        player_info(h, LE_INFO_TYPE, p.r.slot, p.r.kind as u32, sim_world);
                    }
                }
            }
        },
        sim_world,
    );
}

/// `EEUIELEChangeReady`: the local player ready or not (the host also its computer slots), refused on a taken colour;
/// sent, the rows redrawn, Cancel hidden while ready.
fn change_ready<H: LobbyHost + ?Sized>(h: &mut H, control: u32, s: &Mutex<LobbyForm>, sim_world: &mut ee_sim::World) {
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
                        if !p.r.is_local && p.r.kind != LE_COMPUTER {
                            continue;
                        }
                        p.r.is_ready = checked(h, sim_world);
                        put_lobby_player(h, p.r.slot, &p, sim_world);
                        player_info(h, LE_INFO_READY, p.r.slot, p.r.is_ready as u32, sim_world);
                    }
                } else {
                    p.r.is_ready = checked(h, sim_world);
                    put_lobby_player(h, p.r.slot, &p, sim_world);
                    player_info(h, LE_INFO_READY, p.r.slot, p.r.is_ready as u32, sim_world);
                }
                if is_server(h, sim_world) {
                    p = lobby_player(h, 0, sim_world);
                    p.r.is_ready = checked(h, sim_world);
                    for i in 1..16 {
                        let mut other = lobby_player(h, i, sim_world);
                        if other.r.kind == LE_COMPUTER {
                            other.r.is_ready = p.r.is_ready;
                        }
                        show_player(h, s, &other, &p, LE_SHOW_ALL, sim_world);
                    }
                    show_player(h, s, &p, &p, LE_SHOW_ALL, sim_world);
                    show_game_options(h, EE_SCREENS_LE_SOURCE_LOBBY, &p, sim_world);
                } else {
                    let other = lobby_player(h, 0, sim_world);
                    show_player(h, s, &p, &other, LE_SHOW_ALL, sim_world);
                }
                let mode = if checked(h, sim_world) { LE_HIDDEN } else { LE_SHOWN };
                show(h, LE_FORM_EVENT, LE_CANCEL, mode, sim_world);
            }
        },
        sim_world,
    );
}

/// The boot question answered yes: the slot's client booted, the slot reset (not ready, default citizens, no name or
/// team, the classic engine) to the chosen type.
fn boot_yes<H: LobbyHost + ?Sized>(h: &mut H, sim_world: &mut ee_sim::World) {
    let mut p = h.player(EE_SCREENS_LE_SOURCE_BOOT, 0, sim_world);
    write_options(
        h,
        |h, sim_world| {
            p.r.is_ready = false;
            p.r.citizens = rule(h, EE_SCREENS_LE_RULE_STARTING_CITIZENS, 0, sim_world) as u32;
            p.name.clear();
            p.r.ping = 0.0;
            p.r.team = 0;
            p.r.engine = 0; // port: kEECPChoiceClassic
            h.put_player(EE_SCREENS_LE_SOURCE_BOOT, 0, &p, sim_world);
            h.call(LE_FORM_LOBBY, LobbyCall::BootRefuse(p.r.kind as u32), sim_world);
            put_lobby_player(h, p.r.slot, &p, sim_world);
            h.call(LE_FORM_LOBBY, LobbyCall::BootFree, sim_world);
        },
        sim_world,
    );
}

/// The boot question answered no: the slot's type box back on its first line.
fn boot_no<H: LobbyHost + ?Sized>(h: &mut H, sim_world: &mut ee_sim::World) {
    let p = h.player(EE_SCREENS_LE_SOURCE_BOOT, 0, sim_world);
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
                let (mut humans, mut players) = (0u8, 0u8);
                for i in 0..16 {
                    let k = lobby_player(h, i, sim_world).r.kind;
                    if k == LE_HUMAN || k == LE_OBSERVER {
                        humans = humans.wrapping_add(1);
                    }
                    if k == LE_OPEN || k == LE_HUMAN || k == LE_OBSERVER {
                        players = players.wrapping_add(1);
                    }
                }
                h.call(
                    LE_FORM_LOBBY,
                    LobbyCall::StartServer { humans: humans as u32, players: players as u32 },
                    sim_world,
                );
                h.call(LE_FORM_LOBBY, LobbyCall::SrandTime, sim_world);
                let seed = h.call(LE_FORM_LOBBY, LobbyCall::Rand, sim_world);
                h.call(LE_FORM_LOBBY, LobbyCall::StartLoading { humans: humans as u32, seed }, sim_world);
                h.call(LE_FORM_LOBBY, LobbyCall::SaveLastOptions, sim_world);
                show(h, LE_FORM_EVENT, LE_START, LE_HIDDEN, sim_world);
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
            EE_SCREENS_LE_LOAD_SCENARIO,
        )
    } else {
        (
            h.text(F, LobbyText::SavedExtension, sim_world),
            &b"data\\Saved Games\\"[..],
            h.text(F, LobbyText::SavedName, sim_world),
            EE_SCREENS_LE_LOAD_SAVED_GAME,
        )
    };
    let parts = [&extension[..], b"\0", directory, b"\0", &name[..]].concat();
    h.put_text(F, TextTarget::FileList, &parts, sim_world);
    trigger(h, F, LE_LOAD_CANCEL, Fire::ButtonUp, EE_SCREENS_LE_CANCEL_LOAD, sim_world);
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

    fn option(self) -> i32 {
        match self {
            Self::RevealMap => EE_SCREENS_OPTION_REVEAL_MAP,
            Self::CustomCivs => EE_SCREENS_OPTION_CUSTOM_CIVS,
            Self::LockTeams => EE_SCREENS_OPTION_LOCK_TEAMS,
            Self::LockSpeed => EE_SCREENS_OPTION_LOCK_SPEED,
            Self::CheatCodes => EE_SCREENS_OPTION_CHEAT_CODES,
        }
    }
}

/// Apply an iced command once the model has accepted its value. Host calls
/// can refresh other controls, so no mailbox lock may span this call.
pub(crate) fn apply_setup<H: LobbyHost + ?Sized>(
    h: &mut H,
    s: &Mutex<LobbyForm>,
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
                Choice::MapSize => EE_SCREENS_OPTION_MAP_SIZE,
                Choice::Resources => EE_SCREENS_OPTION_RESOURCES,
                Choice::EpochStart => EE_SCREENS_OPTION_EPOCH_START,
                Choice::EpochEnd => EE_SCREENS_OPTION_EPOCH_END,
                Choice::UnitLimit => EE_SCREENS_OPTION_UNIT_LIMIT,
                Choice::Wonders => EE_SCREENS_OPTION_WONDERS,
                Choice::Variant => EE_SCREENS_OPTION_VARIANT,
                Choice::Difficulty => EE_SCREENS_OPTION_DIFFICULTY,
                Choice::Speed => EE_SCREENS_OPTION_SPEED,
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
                    player_info(h, LE_INFO_CITIZENS, p.r.slot, p.r.citizens as u32, sim_world);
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
                if ok && selection < rule(h, EE_SCREENS_LE_RULE_ENGINES, 0, sim_world) {
                    let mut p = lobby_player(h, control.wrapping_sub(LE_ENGINE) as u32, sim_world);
                    if p.r.kind == LE_COMPUTER && p.r.engine != selection as u32 {
                        p.r.engine = selection as u32;
                        player_info(h, LE_INFO_ENGINE, p.r.slot, p.r.engine as u32, sim_world);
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
                player_info(h, LE_INFO_TEAM, p.r.slot, p.r.team as u32, sim_world);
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

/// The lobby's events (form 26's, form 4's lobby screens, the boot question's answers); false for another form's.
/// The entity of a control event is the event form's control (its index is the host's `EE_SCREENS_OP_ENTITY_INDEX`).
pub fn dispatch<H: LobbyHost + ?Sized>(
    h: &mut H,
    s: &Mutex<LobbyForm>,
    event: u32,
    sim_world: &mut ee_sim::World,
) -> bool {
    if !is_lobby_event(event) {
        return false;
    }
    let entity = |h: &mut H, sim_world: &mut ee_sim::World| h.call(LE_FORM_EVENT, LobbyCall::EntityIndex, sim_world);
    match event {
        EE_SCREENS_LE_CANCEL_LOAD => {
            h.call(LE_FORM_EVENT, LobbyCall::OpenEvent { form: LE_FORM_LOAD, event: 0 }, sim_world);
            h.call(LE_FORM_EVENT, LobbyCall::Pop, sim_world);
            write_options(
                h,
                |h, sim_world| {
                    let load_type = s.lock().unwrap().cancel_load_type;
                    h.call(
                        LE_FORM_LOBBY,
                        LobbyCall::SetOption { option: LE_OPTION_LOAD_TYPE, value: load_type as u32 },
                        sim_world,
                    );
                },
                sim_world,
            );
            refresh(h, s, sim_world);
        }
        EE_SCREENS_LE_LOAD_SAVED_GAME | EE_SCREENS_LE_LOAD_SCENARIO => {
            let saved = event == EE_SCREENS_LE_LOAD_SAVED_GAME;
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
        EE_SCREENS_LE_OPEN_LOAD_SAVED_GAME => open_load(h, false, sim_world),
        EE_SCREENS_LE_OPEN_LOAD_SCENARIO => open_load(h, true, sim_world),
        EE_SCREENS_LE_CITIZENS => change_citizens(h, entity, sim_world),
        EE_SCREENS_LE_ENGINE => change_engine(h, entity, sim_world),
        EE_SCREENS_LE_CANCEL => cancel(h, sim_world),
        EE_SCREENS_LE_START => start(h, sim_world),
        EE_SCREENS_LE_COLOR_UP | EE_SCREENS_LE_COLOR_DOWN => {
            let control = entity(h, sim_world);
            change_colour(h, s, control, event == EE_SCREENS_LE_COLOR_UP, sim_world);
        }
        EE_SCREENS_LE_TEAM => change_team(h, entity, sim_world),
        EE_SCREENS_LE_PLAYER_TYPE => {
            let control = entity(h, sim_world);
            change_player_type(h, s, control, sim_world);
        }
        EE_SCREENS_LE_READY => {
            let control = entity(h, sim_world);
            change_ready(h, control, s, sim_world);
        }
        EE_SCREENS_LE_VICTORY => {
            write_options(
                h,
                |h, sim_world| {
                    let control = entity(h, sim_world);
                    let checked = h.call(LE_FORM_EVENT, LobbyCall::Checkbox(control), sim_world) != 0;
                    if checked != h.options(EE_SCREENS_LE_SOURCE_LOBBY, sim_world).victory {
                        h.call(
                            LE_FORM_LOBBY,
                            LobbyCall::SendOption { option: LE_OPTION_VICTORY, value: checked as u32 },
                            sim_world,
                        );
                        h.call(
                            LE_FORM_LOBBY,
                            LobbyCall::SetOption { option: LE_OPTION_VICTORY, value: checked as u32 },
                            sim_world,
                        );
                    }
                },
                sim_world,
            );
        }
        EE_SCREENS_LE_GAME_TYPE => {
            let control = entity(h, sim_world);
            let (ok, selection) = h.selection(LE_FORM_EVENT, control);
            if ok {
                write_options(
                    h,
                    |h, sim_world| {
                        let load_type = h.options(EE_SCREENS_LE_SOURCE_LOBBY, sim_world).load_type;
                        match options::game_type_action(selection as u32, load_type) {
                            a @ (EE_SCREENS_GAME_TYPE_SCENARIO | EE_SCREENS_GAME_TYPE_SAVED_GAME) => {
                                let open = if a == EE_SCREENS_GAME_TYPE_SCENARIO {
                                    EE_SCREENS_LE_OPEN_LOAD_SCENARIO
                                } else {
                                    EE_SCREENS_LE_OPEN_LOAD_SAVED_GAME
                                };
                                h.call(
                                    LE_FORM_EVENT,
                                    LobbyCall::OpenEvent { form: LE_FORM_LOAD, event: open },
                                    sim_world,
                                );
                                h.call(LE_FORM_EVENT, LobbyCall::Push(LE_FORM_LOAD), sim_world);
                                let load_type = h.options(EE_SCREENS_LE_SOURCE_LOBBY, sim_world).load_type;
                                s.lock().unwrap().cancel_load_type = load_type;
                            }
                            EE_SCREENS_GAME_TYPE_RANDOM_MAP => {
                                h.call(LE_FORM_LOBBY, LobbyCall::SendOption { option: 0, value: 0 }, sim_world);
                                h.call(LE_FORM_LOBBY, LobbyCall::RandomMapOptions, sim_world);
                                let host = lobby_player(h, 0, sim_world);
                                show_game_options(h, EE_SCREENS_LE_SOURCE_COPY, &host, sim_world);
                                for i in 0..16 {
                                    let p = lobby_player(h, i, sim_world);
                                    show_player(h, s, &p, &host, LE_SHOW_ALL, sim_world);
                                }
                            }
                            _ => {}
                        }
                    },
                    sim_world,
                );
            }
        }
        EE_SCREENS_LE_MAP_TYPE => {
            let control = entity(h, sim_world);
            let (ok, selection) = h.selection(LE_FORM_EVENT, control);
            if ok {
                change_map_type(h, selection, sim_world);
            }
        }
        EE_SCREENS_LE_MAP_SIZE..=EE_SCREENS_LE_SPEED => {
            let option = match event {
                EE_SCREENS_LE_MAP_SIZE => EE_SCREENS_OPTION_MAP_SIZE,
                EE_SCREENS_LE_RESOURCES => EE_SCREENS_OPTION_RESOURCES,
                EE_SCREENS_LE_EPOCH_START => EE_SCREENS_OPTION_EPOCH_START,
                EE_SCREENS_LE_EPOCH_END => EE_SCREENS_OPTION_EPOCH_END,
                EE_SCREENS_LE_UNIT_LIMIT => EE_SCREENS_OPTION_UNIT_LIMIT,
                EE_SCREENS_LE_WONDERS => EE_SCREENS_OPTION_WONDERS,
                EE_SCREENS_LE_VARIANT => EE_SCREENS_OPTION_VARIANT,
                EE_SCREENS_LE_DIFFICULTY => EE_SCREENS_OPTION_DIFFICULTY,
                _ => EE_SCREENS_OPTION_SPEED,
            };
            let control = entity(h, sim_world);
            change_selection(h, option, control, sim_world);
        }
        EE_SCREENS_LE_RECORD_GAMES..=EE_SCREENS_LE_CHEAT_CODES => {
            let option = match event {
                EE_SCREENS_LE_RECORD_GAMES => EE_SCREENS_OPTION_RECORD_GAMES,
                EE_SCREENS_LE_REVEAL_MAP => EE_SCREENS_OPTION_REVEAL_MAP,
                EE_SCREENS_LE_CUSTOM_CIVS => EE_SCREENS_OPTION_CUSTOM_CIVS,
                EE_SCREENS_LE_LOCK_TEAMS => EE_SCREENS_OPTION_LOCK_TEAMS,
                EE_SCREENS_LE_LOCK_SPEED => EE_SCREENS_OPTION_LOCK_SPEED,
                _ => EE_SCREENS_OPTION_CHEAT_CODES,
            };
            let control = entity(h, sim_world);
            change_flag(h, option, control, sim_world);
        }
        EE_SCREENS_LE_ACTIVATE_SINGLE => activate(h, s, sim_world),
        EE_SCREENS_LE_BOOT_YES => boot_yes(h, sim_world),
        EE_SCREENS_LE_BOOT_NO => boot_no(h, sim_world),
        _ => return false,
    }
    true
}

#[cfg(test)]
mod golden;

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn events() {
        assert!(is_lobby_event(EE_SCREENS_LE_CANCEL_LOAD) && is_lobby_event(EE_SCREENS_LE_BOOT_NO));
        assert!(is_lobby_event(EE_SCREENS_LE_ACTIVATE_SINGLE));
        for retired in [0x1a08, 0x1a22, 0x1a23, 0x1a24] {
            assert!(!is_lobby_event(retired));
        }
        assert!(!is_lobby_event(0x1a00) && !is_lobby_event(0x1a28));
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
