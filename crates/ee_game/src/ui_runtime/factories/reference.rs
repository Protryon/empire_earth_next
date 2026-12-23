//! The original lookup order used by the C++ golden and model parity tests.

use super::main_game_event_for;
use crate::civilization::civ_builder::CivBuilderEvent;
use crate::menu::campaign_editor::CampaignEditorEvent;
use crate::menu::chat::{ChatEvent, ChatLogEvent};
use crate::menu::debug_sound;
use crate::menu::diplomacy::DiplomacyEvent;
use crate::menu::menus::MenuCommand;
use crate::menu::post_game::PostGameEvent;
use crate::menu::save_load::{PickerEvent, SaveLoadEvent};
use crate::menu::scenario_screens::IntroEvent;
use crate::menu::settings_form::SettingsEvent;

/// WON's server select form's open event (`EEUIEWNSOpen`).
pub const EE_SCREENS_CPP_WNS_OPEN: u32 = 0x0001_0003;

/// The chat log form's (`EECreateChatLogEvent`): its Close.
fn chat_log_event_for(id: u32) -> u32 {
    match id {
        213 => ChatLogEvent::Close.number(),
        _ => 0,
    }
}

/// The civilization builder's (`EECreateCivilizationBuilderEvent`).
fn civ_builder_event_for(id: u32) -> u32 {
    let event = match id {
        52 => CivBuilderEvent::SaveNameSelected,
        62 => CivBuilderEvent::CancelName,
        65 => CivBuilderEvent::ShowLoad,
        66 => CivBuilderEvent::CancelLoad,
        63 => CivBuilderEvent::ShowSave,
        64 => CivBuilderEvent::CancelSave,
        55 => CivBuilderEvent::PurchasedSelected,
        56 => CivBuilderEvent::PotentialSelected,
        57 => CivBuilderEvent::Purchase,
        58 => CivBuilderEvent::Returned,
        59 => CivBuilderEvent::UpdateControls,
        61 => CivBuilderEvent::CancelChanges,
        60 => CivBuilderEvent::AcceptChanges,
        123 => CivBuilderEvent::ShowChangeName,
        54 | 121 => CivBuilderEvent::AcceptSave,
        53 | 120 => CivBuilderEvent::AcceptLoad,
        51 | 119 => CivBuilderEvent::AcceptChangeName,
        105 | 118 => CivBuilderEvent::Delete,
        _ => return 0,
    };
    event.number()
}

/// The control-event factories in `EEUIManager`'s registration order (the campaign editor's, the chat log's, the
/// civilization builder's, the game settings', the save and load forms', the main game form's, the menus', the
/// post-game summary's, the scenario intro's, the scenario load form's, the single player load form's, the game
/// settings' again, then, after WON's server select (C++), the debug sound panel's): the first answer that is not 0.
pub fn control_event_for(id: u32, screen_active: bool, in_editor: bool) -> u32 {
    // (the database's ids are small; the tables of the original's 32-bit ids take them as u32)
    #[allow(clippy::unnecessary_cast)] // (c_ulong is u64 on LP64)
    let small = id as u32;
    let tables: [&dyn Fn() -> u32; 12] = [
        &|| CampaignEditorEvent::of_control(id).map_or(0, CampaignEditorEvent::number),
        &|| chat_log_event_for(small),
        &|| civ_builder_event_for(small),
        &|| SettingsEvent::of_control(id).map_or(0, SettingsEvent::number),
        &|| SaveLoadEvent::of_control(small, screen_active, in_editor).map_or(0, SaveLoadEvent::number),
        &|| main_game_event_for(small),
        &|| MenuCommand::of_control(id).map_or(0, MenuCommand::number),
        &|| PostGameEvent::of_control(id).map_or(0, PostGameEvent::number),
        &|| IntroEvent::of_control(small).map_or(0, IntroEvent::number),
        &|| SaveLoadEvent::of_scenarios_control(small).map_or(0, SaveLoadEvent::number),
        &|| SaveLoadEvent::of_saved_games_control(small).map_or(0, SaveLoadEvent::number),
        &|| debug_sound::Command::of_control(id, None).map_or(0, debug_sound::Command::number),
    ];
    tables.iter().map(|table| table()).find(|&code| code != 0).unwrap_or(0)
}

/// The form-event factory (`EECreateFormEvent`).
pub fn form_event_for(id: u32) -> u32 {
    match id {
        1 => MenuCommand::MainOpened.number(),
        3 => ChatEvent::Open.number(),
        4 => ChatEvent::Close.number(),
        5 | 6 => ChatEvent::Cancel.number(),
        // the original statistics form's
        8 => EE_SCREENS_CPP_WNS_OPEN,
        7 => IntroEvent::Open.number(),
        10 => IntroEvent::Close.number(),
        12 => SaveLoadEvent::Scenarios(PickerEvent::Open).number(),
        11 => SaveLoadEvent::SavedGames(PickerEvent::Open).number(),
        // the loading screen's
        9 => 0x1701,
        13 => PostGameEvent::Open.number(),
        14 => PostGameEvent::Close.number(),
        15 => DiplomacyEvent::Open.number(),
        16 => CampaignEditorEvent::Open.number(),
        17 => CampaignEditorEvent::Close.number(),
        18 => ChatLogEvent::Open.number(),
        19 | 20 => ChatLogEvent::MousePressed.number(),
        _ => 0,
    }
}
