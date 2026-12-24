//! The screens iced draws: their forms' numbers, which lie over which, and where each stands.

use super::*;

/// The main menu's form (`dbuiforms.csv`, `main_menu_screen`).
pub const FORM_MAIN_MENU: u32 = 12;

/// The single player menu's form (`dbuiforms.csv`, `single_player_menu`).
pub const FORM_SINGLE_PLAYER: u32 = 6;

/// The game settings screen's form (`dbuiforms.csv`, `game_settings_screen`).
pub const FORM_SETTINGS: u32 = 5;

/// The random map setup / lobby form (`dbuiforms.csv`, `multi_single_setup_screen_lobby`, single-player mode only).
pub const FORM_RANDOM_MAP: u32 = 26;

/// The campaign picker form (`dbuiforms.csv`, `play_campaign_form`).
pub const FORM_CAMPAIGN: u32 = 8;

/// The single player load game form (`dbuiforms.csv`, `single_player_load_game_screen`).
pub const FORM_SP_LOAD: u32 = 13;

/// The in-game load game form (`dbuiforms.csv`, `in_game_scenario_load_game_screen`).
pub const FORM_IN_GAME_LOAD: u32 = 4;

/// The scenario picker form (`dbuiforms.csv`, `scenario_load_screen`).
pub const FORM_SCENARIO_LOAD: u32 = 20;

/// The in-game pause/options menu (`dbuiforms.csv`, `in_game_options_form`).
pub const FORM_PAUSE_MENU: u32 = 28;

/// The in-game chat log / previous messages dialog (`dbuiforms.csv`, `chat_log_form`).
pub const FORM_CHAT_LOG: u32 = 29;

/// The post-game summary screen (`dbuiforms.csv`, `post_game_summary_screen`).
pub const FORM_POST_GAME: u32 = 25;

/// The civilization builder main form (`dbuiforms.csv`, `civbuilder_main_form`).
pub const FORM_CIV_BUILDER: u32 = civ_builder::FORM_CIV_BUILDER;

/// The civilization builder rename dialog (`dbuiforms.csv`, `civbuilder_new_civilization_form`).
pub const FORM_CIV_NAME: u32 = civ_builder::FORM_CIV_NAME;

/// The civilization builder save dialog (`dbuiforms.csv`, `civbuilder_save_civilization_form`).
pub const FORM_CIV_SAVE: u32 = civ_builder::FORM_CIV_SAVE;

/// The civilization builder load dialog (`dbuiforms.csv`, `civbuilder_load_civilization_form`).
pub const FORM_CIV_LOAD: u32 = civ_builder::FORM_CIV_LOAD;

/// The in-game HUD form (`dbuiforms.csv`, `scott_main_game_form`).
pub const FORM_MAIN_GAME: u32 = hud::FORM_MAIN_GAME;

/// The in-game save game dialog (`dbuiforms.csv`, `in_game_scenario_save_game_screen`).
pub const FORM_SAVE_GAME: u32 = save_game::FORM_SAVE_GAME;

/// The game tools menu (`dbuiforms.csv`, `game_tools_menu`).
pub const FORM_GAME_TOOLS: u32 = 9;

/// The scenario intro / briefing / hints dialog (`dbuiforms.csv`, `scenario_intro_screen_briefing_screen`).
pub const FORM_SCENARIO_INTRO: u32 = scenario_intro::FORM_SCENARIO_INTRO;

/// The in-game diplomacy & tribute dialog (`dbuiforms.csv`, `diplomacy_screen`).
pub const FORM_DIPLOMACY: u32 = diplomacy::FORM_DIPLOMACY;

/// The scenario editor main shell (`EEUIFScenarioEditor`, `ui_make.rs`).
pub const FORM_SCENARIO_EDITOR: u32 = scenario_editor::FORM_SCENARIO_EDITOR;

/// The custom campaign picker dialog (`dbuiforms.csv`, `choose_custom_campaign_form`).
pub const FORM_CUSTOM_CAMPAIGN: u32 = custom_campaign::FORM_CUSTOM_CAMPAIGN;

/// The campaign scenario select screen (`dbuiforms.csv`, `campaign_scenario_select_form`).
pub const FORM_CAMPAIGN_SCENARIO: u32 = campaign_scenario::FORM_CAMPAIGN_SCENARIO;

/// The predefined civilization choice screen (`dbuiforms.csv`, `predefined_civ_form`).
pub const FORM_CIV_CHOICE: u32 = civ_choice::FORM_CIV_CHOICE;

/// The in-game chat input popup dialog (`dbuiforms.csv`, `chat_in_game_pop_up_dialog`).
pub const FORM_CHAT_INPUT: u32 = chat_input::FORM_CHAT_INPUT;

/// The selected unit’s debug sound panel.
pub const FORM_DEBUG_SOUND: u32 = 22;

/// The screen of all the mods' own forms: no row of `dbuiforms`.
pub const FORM_MOD_FORM: u32 = mod_form::FORM_MOD_FORM;

/// The splash / loading screen (`dbuiforms.csv`, `splash_screen`).
pub const FORM_SPLASH: u32 = splash::FORM_SPLASH;

/// The campaign editor screen (`dbuiforms.csv`, `campaign_editor_form`).
pub const FORM_CAMPAIGN_EDITOR: u32 = campaign_editor::FORM_CAMPAIGN_EDITOR;

/// The LAN lobby screen (`EEFormID::kFormMultiplayer`, the lobby shell's LAN page).
pub const FORM_LAN_LOBBY: u32 = lan_lobby::FORM_LAN_LOBBY;

/// The Internet lobby & account screens (the lobby shell's Internet page).
pub const FORM_LOBBY_INTERNET: u32 = lobby_internet::FORM_LOBBY_INTERNET;

/// The generic modal dialog (`EEUIFError`, `menu/dialog.rs`).
pub const FORM_MODAL_DIALOG: u32 = modal_dialog::FORM_MODAL_DIALOG;

/// Screens implemented in iced.
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord)]
pub enum ScreenId {
    MainMenu,
    SinglePlayer,
    Settings,
    RandomMap,
    Campaign,
    LoadSave,
    InGameLoad,
    ScenarioPicker,
    PauseMenu,
    ChatLog,
    PostGame,
    CivBuilder,
    CivName,
    CivSave,
    CivLoad,
    Hud,
    SaveGame,
    GameTools,
    ScenarioIntro,
    Diplomacy,
    ScenarioEditor,
    CustomCampaign,
    CampaignScenario,
    CivChoice,
    ChatInput,
    Splash,
    EditorSubscreens,
    CampaignEditor,
    EditorTriggers,
    LanLobby,
    LobbyInternet,
    LobbyDialogs,
    LobbyStaging,
    ModalDialog,
    DebugSound,
    /// The mods' own forms ([`mod_form`]): one screen for all that are open.
    ModForm,
}

pub(super) const ALL_SCREENS: [ScreenId; 36] = [
    ScreenId::MainMenu,
    ScreenId::SinglePlayer,
    ScreenId::Settings,
    ScreenId::RandomMap,
    ScreenId::Campaign,
    ScreenId::LoadSave,
    ScreenId::InGameLoad,
    ScreenId::ScenarioPicker,
    ScreenId::PauseMenu,
    ScreenId::ChatLog,
    ScreenId::PostGame,
    ScreenId::CivBuilder,
    ScreenId::CivName,
    ScreenId::CivSave,
    ScreenId::CivLoad,
    ScreenId::Hud,
    ScreenId::SaveGame,
    ScreenId::GameTools,
    ScreenId::ScenarioIntro,
    ScreenId::Diplomacy,
    ScreenId::ScenarioEditor,
    ScreenId::CustomCampaign,
    ScreenId::CampaignScenario,
    ScreenId::CivChoice,
    ScreenId::ChatInput,
    ScreenId::Splash,
    ScreenId::EditorSubscreens,
    ScreenId::CampaignEditor,
    ScreenId::EditorTriggers,
    ScreenId::LanLobby,
    ScreenId::LobbyInternet,
    ScreenId::LobbyDialogs,
    ScreenId::LobbyStaging,
    ScreenId::ModalDialog,
    ScreenId::DebugSound,
    ScreenId::ModForm,
];

impl ScreenId {
    /// The toolkit form iced draws in the screen's place (the toolkit then draws nothing of it), or `None` for a
    /// screen that is no toolkit form of its own: the scenario editor's triggers dialog (drawn over the editor's form,
    /// which the toolkit keeps drawing) and the lobbies' staging room and dialogs (no toolkit form). The editor's
    /// sub-dialogs replace the editor's form, as its main shell does.
    pub const fn toolkit_form(self) -> Option<u32> {
        Some(match self {
            ScreenId::MainMenu => FORM_MAIN_MENU,
            ScreenId::SinglePlayer => FORM_SINGLE_PLAYER,
            ScreenId::Settings => FORM_SETTINGS,
            ScreenId::RandomMap => FORM_RANDOM_MAP,
            ScreenId::Campaign => FORM_CAMPAIGN,
            ScreenId::LoadSave => FORM_SP_LOAD,
            ScreenId::InGameLoad => FORM_IN_GAME_LOAD,
            ScreenId::ScenarioPicker => FORM_SCENARIO_LOAD,
            ScreenId::PauseMenu => FORM_PAUSE_MENU,
            ScreenId::ChatLog => FORM_CHAT_LOG,
            ScreenId::PostGame => FORM_POST_GAME,
            ScreenId::CivBuilder => FORM_CIV_BUILDER,
            ScreenId::CivName => FORM_CIV_NAME,
            ScreenId::CivSave => FORM_CIV_SAVE,
            ScreenId::CivLoad => FORM_CIV_LOAD,
            ScreenId::Hud => FORM_MAIN_GAME,
            ScreenId::SaveGame => FORM_SAVE_GAME,
            ScreenId::GameTools => FORM_GAME_TOOLS,
            ScreenId::ScenarioIntro => FORM_SCENARIO_INTRO,
            ScreenId::Diplomacy => FORM_DIPLOMACY,
            ScreenId::ScenarioEditor | ScreenId::EditorSubscreens => FORM_SCENARIO_EDITOR,
            ScreenId::CustomCampaign => FORM_CUSTOM_CAMPAIGN,
            ScreenId::CampaignScenario => FORM_CAMPAIGN_SCENARIO,
            ScreenId::CivChoice => FORM_CIV_CHOICE,
            ScreenId::ChatInput => FORM_CHAT_INPUT,
            ScreenId::DebugSound => FORM_DEBUG_SOUND,
            ScreenId::ModForm => FORM_MOD_FORM,
            ScreenId::Splash => FORM_SPLASH,
            ScreenId::CampaignEditor => FORM_CAMPAIGN_EDITOR,
            ScreenId::LanLobby => FORM_LAN_LOBBY,
            ScreenId::LobbyInternet => FORM_LOBBY_INTERNET,
            ScreenId::ModalDialog => FORM_MODAL_DIALOG,
            ScreenId::EditorTriggers | ScreenId::LobbyDialogs | ScreenId::LobbyStaging => return None,
        })
    }

    /// The number the recordings have for the screen.
    #[cfg(test)]
    pub(crate) fn number(self) -> u32 {
        self.toolkit_form().expect("a screen with a form")
    }

    /// The screen of toolkit form `id` (the scenario editor's form names its main shell: [`screen_for`] picks among
    /// the editor's three screens).
    pub const fn from_form(id: u32) -> Option<ScreenId> {
        match id {
            FORM_MAIN_MENU => Some(ScreenId::MainMenu),
            FORM_SINGLE_PLAYER => Some(ScreenId::SinglePlayer),
            FORM_SETTINGS => Some(ScreenId::Settings),
            FORM_RANDOM_MAP => Some(ScreenId::RandomMap),
            FORM_CAMPAIGN => Some(ScreenId::Campaign),
            FORM_SP_LOAD => Some(ScreenId::LoadSave),
            FORM_IN_GAME_LOAD => Some(ScreenId::InGameLoad),
            FORM_SCENARIO_LOAD => Some(ScreenId::ScenarioPicker),
            FORM_PAUSE_MENU => Some(ScreenId::PauseMenu),
            FORM_CHAT_LOG => Some(ScreenId::ChatLog),
            FORM_POST_GAME => Some(ScreenId::PostGame),
            FORM_CIV_BUILDER => Some(ScreenId::CivBuilder),
            FORM_CIV_NAME => Some(ScreenId::CivName),
            FORM_CIV_SAVE => Some(ScreenId::CivSave),
            FORM_CIV_LOAD => Some(ScreenId::CivLoad),
            FORM_MAIN_GAME => Some(ScreenId::Hud),
            FORM_SAVE_GAME => Some(ScreenId::SaveGame),
            FORM_GAME_TOOLS => Some(ScreenId::GameTools),
            FORM_SCENARIO_INTRO => Some(ScreenId::ScenarioIntro),
            FORM_DIPLOMACY => Some(ScreenId::Diplomacy),
            FORM_SCENARIO_EDITOR => Some(ScreenId::ScenarioEditor),
            FORM_CUSTOM_CAMPAIGN => Some(ScreenId::CustomCampaign),
            FORM_CAMPAIGN_SCENARIO => Some(ScreenId::CampaignScenario),
            FORM_CIV_CHOICE => Some(ScreenId::CivChoice),
            FORM_CHAT_INPUT => Some(ScreenId::ChatInput),
            FORM_DEBUG_SOUND => Some(ScreenId::DebugSound),
            FORM_MOD_FORM => Some(ScreenId::ModForm),
            FORM_SPLASH => Some(ScreenId::Splash),
            FORM_CAMPAIGN_EDITOR => Some(ScreenId::CampaignEditor),
            FORM_LAN_LOBBY => Some(ScreenId::LanLobby),
            FORM_LOBBY_INTERNET => Some(ScreenId::LobbyInternet),
            FORM_MODAL_DIALOG => Some(ScreenId::ModalDialog),
            _ => None,
        }
    }

    /// The screen's layer in the overlay: the screen itself, but one for the civilization builder's four forms (one
    /// iced screen draws the builder and its dialogs).
    pub(super) const fn layer(self) -> ScreenId {
        match self {
            ScreenId::CivName | ScreenId::CivSave | ScreenId::CivLoad => ScreenId::CivBuilder,
            other => other,
        }
    }

    /// Whether mouse events outside the screen's panels go on to the game (the HUD and the editors over the map:
    /// see their `hit_rects`).
    pub(super) const fn passes_through(self) -> bool {
        matches!(self, ScreenId::Hud | ScreenId::ScenarioEditor | ScreenId::EditorTriggers | ScreenId::EditorSubscreens)
    }

    #[cfg(not(test))]
    pub(super) const fn is_civ_builder(self) -> bool {
        matches!(self, ScreenId::CivBuilder | ScreenId::CivName | ScreenId::CivSave | ScreenId::CivLoad)
    }

    /// Whether the screen is model-backed: its toolkit form is never created, and it lives on the screen stack
    /// ([`nav`]). It has no off path.
    pub(crate) const fn is_model_backed(self) -> bool {
        match self.toolkit_form() {
            Some(form) => matches!(nav::model_backed(form), Some(s) if s as u32 == self as u32),
            None => false,
        }
    }

    /// Whether the screen covers the whole frame (a menu: nothing under it shows, so it is drawn over a cleared
    /// backdrop and a screen before it cannot show through), or lies over the game's frame (the HUD and the in-game
    /// dialogs over the world, the editors over the map, the dialogs over a toolkit form).
    pub(super) const fn covers_frame(self) -> bool {
        matches!(
            self,
            ScreenId::MainMenu
                | ScreenId::SinglePlayer
                | ScreenId::Settings
                | ScreenId::RandomMap
                | ScreenId::Campaign
                | ScreenId::LoadSave
                | ScreenId::InGameLoad
                | ScreenId::ScenarioPicker
                | ScreenId::PostGame
                | ScreenId::CivBuilder
                | ScreenId::CivName
                | ScreenId::CivSave
                | ScreenId::CivLoad
                | ScreenId::SaveGame
                | ScreenId::GameTools
                | ScreenId::ScenarioIntro
                | ScreenId::CampaignScenario
                | ScreenId::Splash
                | ScreenId::CampaignEditor
                | ScreenId::LanLobby
                | ScreenId::LobbyInternet
                | ScreenId::LobbyStaging
        )
    }

    /// The part of the frame the screen lies over: `[left, top, right, bottom]` as fractions of it. A new screen has
    /// to name its own, since the HUD hides its texts there.
    pub(super) const fn area(self) -> [f32; 4] {
        match self {
            ScreenId::PauseMenu => pause_menu::PANEL_RECT,
            ScreenId::ChatLog => chat_log::PANEL_RECT,
            ScreenId::Diplomacy => diplomacy::RECT_FORM,
            ScreenId::CustomCampaign => custom_campaign::RECT_PANEL,
            ScreenId::ChatInput => chat_input::RECT_PANEL,
            ScreenId::ModalDialog => modal_dialog::RECT_PANEL,
            ScreenId::DebugSound => debug_sound::RECT_FORM,
            ScreenId::MainMenu
            | ScreenId::SinglePlayer
            | ScreenId::Settings
            | ScreenId::RandomMap
            | ScreenId::Campaign
            | ScreenId::LoadSave
            | ScreenId::InGameLoad
            | ScreenId::ScenarioPicker
            | ScreenId::PostGame
            | ScreenId::CivBuilder
            | ScreenId::CivName
            | ScreenId::CivSave
            | ScreenId::CivLoad
            | ScreenId::Hud
            | ScreenId::SaveGame
            | ScreenId::GameTools
            | ScreenId::ScenarioIntro
            | ScreenId::ScenarioEditor
            | ScreenId::CampaignScenario
            | ScreenId::CivChoice
            | ScreenId::Splash
            | ScreenId::EditorSubscreens
            | ScreenId::CampaignEditor
            | ScreenId::EditorTriggers
            | ScreenId::LanLobby
            | ScreenId::LobbyInternet
            | ScreenId::LobbyDialogs
            | ScreenId::LobbyStaging
            | ScreenId::ModForm => [0.0, 0.0, 1.0, 1.0],
        }
    }

    /// What the overlay draws the screen over.
    pub(super) fn backdrop(self) -> ee_iced::overlay::Backdrop {
        if self.covers_frame() {
            ee_iced::overlay::Backdrop::Clear(iced_core::Color::BLACK)
        } else {
            ee_iced::overlay::Backdrop::Keep
        }
    }

    pub(super) fn name(self) -> &'static str {
        match self {
            ScreenId::MainMenu => "main menu",
            ScreenId::SinglePlayer => "single player menu",
            ScreenId::Settings => "game settings screen",
            ScreenId::RandomMap => "random map setup",
            ScreenId::Campaign => "campaign picker",
            ScreenId::LoadSave => "load game screen",
            ScreenId::InGameLoad => "in-game load game screen",
            ScreenId::ScenarioPicker => "scenario picker",
            ScreenId::PauseMenu => "pause menu",
            ScreenId::ChatLog => "chat log dialog",
            ScreenId::PostGame => "post-game summary screen",
            ScreenId::CivBuilder => "civilization builder",
            ScreenId::CivName => "civilization builder name dialog",
            ScreenId::CivSave => "civilization builder save dialog",
            ScreenId::CivLoad => "civilization builder load dialog",
            ScreenId::Hud => "in-game HUD",
            ScreenId::SaveGame => "save game dialog",
            ScreenId::GameTools => "game tools menu",
            ScreenId::ScenarioIntro => "scenario intro dialog",
            ScreenId::Diplomacy => "diplomacy dialog",
            ScreenId::ScenarioEditor => "scenario editor",
            ScreenId::CustomCampaign => "custom campaign picker",
            ScreenId::CampaignScenario => "campaign scenario select",
            ScreenId::CivChoice => "civilization choice screen",
            ScreenId::ChatInput => "in-game chat input dialog",
            ScreenId::DebugSound => "debug sound panel",
            ScreenId::ModForm => "mods' screen",
            ScreenId::Splash => "splash loading screen",
            ScreenId::EditorSubscreens => "scenario editor sub-dialogs",
            ScreenId::CampaignEditor => "campaign editor",
            ScreenId::EditorTriggers => "scenario editor triggers dialog",
            ScreenId::LanLobby => "LAN lobby",
            ScreenId::LobbyInternet => "Internet lobby",
            ScreenId::LobbyDialogs => "multiplayer lobby dialogs",
            ScreenId::LobbyStaging => "multiplayer staging room",
            ScreenId::ModalDialog => "modal dialog",
        }
    }
}

/// A set of screens (by layer: the civilization builder's forms are one), one bit each.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub(super) struct ScreenSet(u64);

const _: () = assert!(ALL_SCREENS.len() <= u64::BITS as usize, "a ScreenSet has a bit for every screen");

impl ScreenSet {
    pub(super) const fn bit(screen: ScreenId) -> u64 {
        1 << screen.layer() as u32
    }

    pub(super) fn insert(&mut self, screen: ScreenId) {
        self.0 |= Self::bit(screen);
    }

    #[cfg_attr(test, allow(dead_code))]
    pub(super) const fn contains(self, screen: ScreenId) -> bool {
        self.0 & Self::bit(screen) != 0
    }
}
