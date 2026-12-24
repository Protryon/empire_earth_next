//! The forms' control numbers and their texts' string ids.

/// The forms a host call names (the event's: [`LE_FORM_EVENT`]).
pub const LE_FORM_LOBBY: u32 = 26;

pub const LE_FORM_LOAD: u32 = 4;

pub const LE_FORM_EVENT: u32 = u32::MAX;

// the controls (ee/EEUIManager.h), triggers (lle/UIControl.h), backgrounds and strings (ee/EEStringIDs.h)
pub(super) const LE_START: u32 = 10;

pub(super) const LE_CANCEL: u32 = 11;

pub(super) const LE_READY: u32 = 12;

// + slot (the check boxes; 233 + slot their bitmaps)
pub(super) const LE_SCENARIO_INFO_LABEL: u32 = 28;

pub(super) const LE_SCENARIO_INFO: u32 = 29;

pub(super) const LE_TYPE: u32 = 30;

// + slot
pub(super) const LE_NAME: u32 = 46;

pub(super) const LE_TEAM: u32 = 62;

pub(super) const LE_COLOUR: u32 = 78;

pub(super) const LE_TEAM_LABEL: u32 = 94;

pub(super) const LE_COLOUR_LABEL: u32 = 110;

pub(super) const LE_CITIZENS: u32 = 126;

pub(super) const LE_CITIZENS_LABEL: u32 = 142;

pub(super) const LE_READY_BITMAP: u32 = 233;

pub(super) const LE_GAME_TYPE: u32 = 175;

pub(super) const LE_GAME_TYPE_LABEL: u32 = 194;

pub(super) const LE_MAP_SIZE_LABEL0: u32 = 176;

pub(super) const LE_MAP_SIZE: u32 = 177;

pub(super) const LE_MAP_SIZE_LABEL: u32 = 195;

pub(super) const LE_MAP_TYPE_LABEL0: u32 = 178;

pub(super) const LE_MAP_TYPE: u32 = 179;

pub(super) const LE_MAP_TYPE_LABEL: u32 = 196;

pub(super) const LE_RESOURCES: u32 = 181;

pub(super) const LE_RESOURCES_LABEL: u32 = 197;

pub(super) const LE_EPOCH_START: u32 = 183;

pub(super) const LE_EPOCH_START_LABEL: u32 = 198;

pub(super) const LE_EPOCH_END: u32 = 185;

pub(super) const LE_EPOCH_END_LABEL: u32 = 199;

pub(super) const LE_UNIT_LIMIT: u32 = 187;

pub(super) const LE_UNIT_LIMIT_LABEL: u32 = 200;

pub(super) const LE_WONDERS: u32 = 189;

pub(super) const LE_WONDERS_LABEL: u32 = 201;

pub(super) const LE_VARIANT: u32 = 205;

pub(super) const LE_VARIANT_LABEL: u32 = 221;

pub(super) const LE_DIFFICULTY: u32 = 207;

pub(super) const LE_DIFFICULTY_LABEL: u32 = 222;

pub(super) const LE_SPEED: u32 = 209;

pub(super) const LE_SPEED_LABEL: u32 = 223;

pub(super) const LE_CHECK_RECORD: u32 = 214;

pub(super) const LE_CHECK_REVEAL: u32 = 215;

pub(super) const LE_CHECK_CUSTOM: u32 = 216;

pub(super) const LE_CHECK_LOCK_TEAMS: u32 = 217;

pub(super) const LE_CHECK_LOCK_SPEED: u32 = 218;

pub(super) const LE_CHECK_CHEATS: u32 = 219;

pub(super) const LE_CHECK_VICTORY: u32 = 220;

pub(super) const LE_BITMAP_RECORD: u32 = 226;

pub(super) const LE_BITMAP_REVEAL: u32 = 227;

pub(super) const LE_BITMAP_CUSTOM: u32 = 228;

pub(super) const LE_BITMAP_LOCK_TEAMS: u32 = 229;

pub(super) const LE_BITMAP_LOCK_SPEED: u32 = 230;

pub(super) const LE_BITMAP_CHEATS: u32 = 231;

pub(super) const LE_BITMAP_VICTORY: u32 = 232;

pub(super) const LE_LABEL_RECORD: u32 = 249;

pub(super) const LE_LABEL_REVEAL: u32 = 250;

pub(super) const LE_LABEL_CUSTOM: u32 = 251;

pub(super) const LE_LABEL_LOCK_TEAMS: u32 = 252;

pub(super) const LE_LABEL_LOCK_SPEED: u32 = 253;

pub(super) const LE_LABEL_CHEATS: u32 = 254;

pub(super) const LE_LABEL_VICTORY: u32 = 255;

pub(super) const LE_ENGINE: u32 = 275;

// + slot
pub(super) const LE_ENGINE_LABEL: u32 = 291;

pub(super) const LE_LOAD_LOAD: u32 = 1;

pub(super) const LE_LOAD_CANCEL: u32 = 2;

pub(crate) const LE_LOAD_LIST: u32 = 4;

pub(super) const LE_LOAD_TITLE: u32 = 6;

pub(super) const LE_IDS_PLAY_SCENARIO: u32 = 7082;

pub(super) const LE_IDS_COLOR_TAKEN: u32 = 10003;

pub(super) const LE_IDS_BOOT: u32 = 10006;

pub(super) const LE_IDS_NOT_FOUND: u32 = 10019;

pub(super) const LE_IDS_READ_ERROR: u32 = 10036;

pub(super) const LE_IDS_OPEN: u32 = 30240;

pub(super) const LE_IDS_COMPUTER: u32 = 30241;

pub(super) const LE_IDS_CLOSED: u32 = 30242;

pub(super) const LE_IDS_OBSERVE: u32 = 30250;

pub(super) const LE_IDS_OFF: u32 = 30280;

/// The game type box's lines ([`GameSource`]).
pub(super) const LE_IDS_GAME_TYPES: [u32; 3] = [31258, 31260, 31259];

pub(super) const LE_LOAD_ERROR: i32 = 9;
