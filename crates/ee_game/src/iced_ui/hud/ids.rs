//! Form 11's controls, backgrounds and texts by number, and the controls' names for probes and mods.

use super::*;

// Toolkit control indices (`dbuicontrols.csv` `mFormIndex` on form 11 ).
pub const CTL_DIPLOMACY: u32 = 0;

pub const CTL_CHAT: u32 = 2;

pub const CTL_OPTIONS: u32 = 3;

pub const CTL_CIV_BUILDER: u32 = 5;

pub const CTL_FOOD: u32 = 6;

pub const CTL_WOOD: u32 = 7;

pub const CTL_STONE: u32 = 8;

pub const CTL_GOLD: u32 = 9;

pub const CTL_IRON: u32 = 10;

pub const CTL_HELP_INFO: u32 = 12;

pub const CTL_WIN_LOSE: u32 = 13;

/// The five wonder countdowns.
pub const CTL_WONDER_FIRST: u32 = 14;

pub const CTL_POPULATION: u32 = 24;

pub const CTL_TITLE: u32 = 25;

pub const CTL_MINIMAP: u32 = 26;

pub const CTL_ERROR_LOG: u32 = 27;

pub const CTL_SELECT_UNITS: u32 = 28;

pub const CTL_COMMAND_UNITS: u32 = 29;

pub const CTL_HP_BAR: u32 = 30;

pub const CTL_MIDDLE_STATUS: u32 = 31;

pub const CTL_STAT_FIRST: u32 = 32;

pub const CTL_STAT_COUNT: usize = 9;

pub const CTL_ARMOR_TITLE: u32 = 41;

pub const CTL_PORTRAIT: u32 = 42;

pub const CTL_UNIT_NAME: u32 = 43;

pub const CTL_SMALL_STATUS_BAR: u32 = 50;

pub const CTL_SECONDARY_BAR: u32 = 51;

pub const CTL_UPGRADE_FIRST: u32 = 69;

pub const CTL_UPGRADE_COUNT: usize = 9;

pub const CTL_ACTION_FIRST: u32 = 78;

/// The first of the research buttons.
pub(crate) const CTL_RESEARCH_FIRST: u32 = 110;

pub const CTL_ACTION_COUNT: usize = 9;

pub const CTL_CIV_NAME: u32 = 100;

pub const CTL_CHAT_LINE_FIRST: u32 = 101;

pub const CTL_CHAT_LINE_COUNT: usize = crate::hud::main_form::CHAT_LINES;

pub const CTL_GAME_CLOCK: u32 = 108;

pub const CTL_BRIEFING: u32 = 109;

pub const CTL_IDLE_CITIZEN: u32 = 206;

pub const CTL_IDLE_MILITARY: u32 = 207;

pub const CTL_RALLY_FIGHTER: u32 = 208;

pub const CTL_RALLY_BOMBER: u32 = 209;

pub const CTL_RALLY_ATOMIC: u32 = 210;

pub const CTL_CONTROL_GROUP_FIRST: u32 = 212;

pub const CTL_CONTROL_GROUP_COUNT: usize = 10;

pub const CTL_UNIT_ICON_BAR: u32 = 222;

pub const CTL_DIALOG_MESSAGE: u32 = 211;

pub const CTL_DIALOG_PORTRAIT: u32 = 223;

pub const CTL_HIDDEN_UNITS: u32 = 225;

pub const CTL_MINIMAP_FLARE: u32 = 227;

pub(crate) const CTL_BEHAVIOR_STAND_GROUND: u32 = 228;

pub(crate) const CTL_BEHAVIOR_AGGRESSIVE: u32 = 229;

pub(crate) const CTL_BEHAVIOR_SCOUT: u32 = 232;

pub(crate) const CTL_BEHAVIOR_GUARD: u32 = 233;

pub(crate) const CTL_FORMATION_FIRST: u32 = 236;

pub(super) const CTL_FORMATION_LAST: u32 = 243;

pub const CTL_LARGE_CIV_BUILDER_ALERT: u32 = 234;

pub const CTL_LARGE_SCEN_BRIEFING_ALERT: u32 = 235;

pub const CTL_CANCEL_UI_MODE: u32 = 244;

/// The eight lag icons, player 8 first.
pub const CTL_LAG_ICON_FIRST: u32 = 245;

pub const CTL_PREV_MESSAGES: u32 = 253;

// Background IDs (`dbuiback.csv` `mBackgroundID` on form 11).
pub const BG_UNIT_INFO_TRANSLUCENT: u32 = 100;

pub const BG_MINIMAP_LEFT: u32 = 101;

pub const BG_EPOCH_TRANSLUCENT: u32 = 102;

pub const BG_UNIT_ICONS_LEFT: u32 = 103;

pub const BG_UNIT_ICONS_MIDDLE: u32 = 104;

pub const BG_UNIT_ICONS_RIGHT: u32 = 105;

pub const BG_SAVED_GROUPS_END: u32 = 106;

pub const BG_SAVED_GROUPS: u32 = 107;

pub const BG_TOP_BAR_TILEABLE: u32 = 108;

pub const BG_EPOCH_LEFT_BOOKEND: u32 = 109;

pub const BG_EPOCH_RIGHT_BOOKEND: u32 = 110;

pub const BG_UNIT_INFO_TOP_EDGE: u32 = 111;

pub const BG_UNIT_INFO_TOP_RIGHT: u32 = 112;

pub const BG_UNIT_INFO_BOTTOM_RIGHT: u32 = 113;

pub const BG_MINIMAP_BOTTOM_LEFT: u32 = 114;

pub const BG_MINIMAP_TOP_LEFT: u32 = 115;

pub const BG_MINIMAP_TOP_EDGE: u32 = 116;

pub const BG_RESOURCE_BAR: u32 = 117;

pub const BG_ICON_STONE: u32 = 118;

pub const BG_ICON_GOLD: u32 = 119;

pub const BG_ICON_WOOD: u32 = 120;

pub const BG_ICON_FOOD: u32 = 121;

pub const BG_ICON_IRON: u32 = 122;

pub const BG_ICON_POPULATION: u32 = 123;

pub const BG_NO_UNIT_INFO: u32 = 124;

pub const BG_MINIMAP_TOP: u32 = 143;

pub const BG_MINIMAP_RIGHT: u32 = 144;

pub const BG_MINIMAP_BOTTOM: u32 = 145;

pub const BG_UNIT_BEHAVIOR: u32 = 151;

pub const BG_FORMATION: u32 = 152;

// String IDs for hover help (`dbuicontrols.csv` `mStringTableID`).
pub const IDS_HELP_DIPLOMACY: u32 = 11003;

pub const IDS_HELP_CHAT: u32 = 30616;

pub const IDS_HELP_OPTIONS: u32 = 30257;

pub const IDS_HELP_CIV_BUILDER: u32 = 7196;

pub const IDS_HELP_BRIEFING: u32 = 30615;

pub const IDS_HELP_PREV_MESSAGES: u32 = 8621;

pub const IDS_HELP_CANCEL_MODE: u32 = 19509;

/// Probe keys for the 9 command card slots in control order (`78..=86`).
pub const COMMAND_SLOT_KEYS: [&str; CTL_ACTION_COUNT] = [
    "hud_cmd_1",
    "hud_cmd_2",
    "hud_cmd_3",
    "hud_cmd_4",
    "hud_cmd_5",
    "hud_cmd_6",
    "hud_cmd_7",
    "hud_cmd_8",
    "hud_cmd_9",
];

/// Probe keys for the 10 control group buttons (`212..=221`).
pub const CONTROL_GROUP_KEYS: [&str; CTL_CONTROL_GROUP_COUNT] = [
    "hud_grp_1",
    "hud_grp_2",
    "hud_grp_3",
    "hud_grp_4",
    "hud_grp_5",
    "hud_grp_6",
    "hud_grp_7",
    "hud_grp_8",
    "hud_grp_9",
    "hud_grp_10",
];

/// Probe key for a known form 11 control index (used by `iclick` and `iced_test::Simulator`).
pub fn probe_key_for_control(index: u32) -> &'static str {
    match index {
        CTL_OPTIONS => "hud_options",
        CTL_DIPLOMACY => "hud_diplomacy",
        CTL_CIV_BUILDER => "hud_civ_builder",
        CTL_GAME_CLOCK => "hud_clock",
        CTL_BRIEFING => "hud_briefing",
        CTL_PREV_MESSAGES => "hud_prev_messages",
        CTL_CHAT => "hud_chat",
        CTL_IDLE_CITIZEN => "hud_idle_citizen",
        CTL_HIDDEN_UNITS => "hud_hidden_units",
        CTL_MINIMAP_FLARE => "hud_flare",
        CTL_CANCEL_UI_MODE => "hud_cancel_mode",
        CTL_MINIMAP => "hud_minimap",
        CTL_HP_BAR => "hud_hp_bar",
        CTL_MIDDLE_STATUS => "hud_middle_status",
        CTL_SMALL_STATUS_BAR => "hud_small_status",
        CTL_SECONDARY_BAR => "hud_secondary_bar",
        i if (CTL_ACTION_FIRST..CTL_ACTION_FIRST + CTL_ACTION_COUNT as u32).contains(&i) => {
            COMMAND_SLOT_KEYS[(i - CTL_ACTION_FIRST) as usize]
        }
        i if (CTL_CONTROL_GROUP_FIRST..CTL_CONTROL_GROUP_FIRST + CTL_CONTROL_GROUP_COUNT as u32).contains(&i) => {
            CONTROL_GROUP_KEYS[(i - CTL_CONTROL_GROUP_FIRST) as usize]
        }
        i => button_name(i),
    }
}
