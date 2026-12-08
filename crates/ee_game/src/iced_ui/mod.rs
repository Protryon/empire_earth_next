//! The iced screens (docs/progress/iced-migration-plan.md): which form iced shows, its events and its frame.
//!
//! - `config.yaml`'s `ui_iced:` block turns screens on (`main_menu: true`, `single_player: true`, ...); the toolkit
//!   then stops drawing those forms (`ee_ui::iced_forms`), and iced draws whichever enabled form is on top. The
//!   toolkit's form stays: its open event runs as before, and the fixture's `click` still fires its (undrawn) controls.
//! - The UI thread ([`pump_begin`], [`offer`], from `gamecpp::window_pump`): sets the active form, reads the screen's
//!   texts when it opens, takes the mouse buttons and the wheel while a screen is up (the pointer's moves still go
//!   to the game: the pointer is the game's), and runs the screen events the screen sent, under the UI's lock as
//!   the toolkit runs its own events.
//! - The graphics thread ([`draw_frame`], from `rts::graphics::render`): owns the screens and their iced runtime (the
//!   renderer is not `Send`), loads each screen's pictures and fonts once, and draws the active screen into the frame
//!   (GX's `draw_overlay`) at the game's pointer.
//! - The fixture ([`fixture_lines`], [`fixture_click`]): the active screen's probed widgets in `ui-state.txt` and a
//!   click on one of them.
//!
//! The threads meet in [`Mailbox`], one lock held only around its own reads and writes (never across a screen event
//! or a frame).

pub mod campaign;
pub mod campaign_editor;
pub mod campaign_scenario;
pub mod chat_input;
pub mod chat_log;
pub mod civ_builder;
pub mod civ_choice;
pub mod custom_campaign;
pub mod diplomacy;
pub mod editor_subscreens;
pub mod editor_triggers;
pub mod file_picker;
pub mod game_tools;
#[cfg(test)]
mod golden;
pub mod hud;
pub mod lan_lobby;
pub mod main_menu;
pub mod pause_menu;
pub mod post_game;
pub mod random_map;
pub mod save_game;
pub mod scenario_editor;
pub mod scenario_intro;
pub mod settings;
pub mod single_player;
pub mod splash;
pub mod theme;
mod won;
#[cfg(not(test))]
pub use won::install_lobby_filter;
pub use won::lobby_covered;
pub mod won_dialogs;
pub mod won_internet;
pub mod won_staging;

use std::cell::RefCell;
use std::collections::BTreeSet;
use std::sync::Mutex;

use ee_base::plat_ui::event::{PlatKeyData, PlatMouseData, PlatTextData};
use ee_iced::{Element, Probed};
#[cfg(not(test))]
use ee_ui::direct::{self, Cpp};
#[cfg(not(test))]
use ee_ui::formobj::EeUiFormCall;
#[cfg(not(test))]
use ee_ui::managerobj::EeUiManagerCall;
use iced_core::{Event, Point, Rectangle, Size};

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
/// The splash / loading screen (`dbuiforms.csv`, `splash_screen`).
pub const FORM_SPLASH: u32 = splash::FORM_SPLASH;
/// The campaign editor screen (`dbuiforms.csv`, `campaign_editor_form`).
pub const FORM_CAMPAIGN_EDITOR: u32 = campaign_editor::FORM_CAMPAIGN_EDITOR;
/// The LAN lobby screen (`EEFormID::kFormMultiplayer` / `ee_won_lobby` LAN mode).
pub const FORM_LAN_LOBBY: u32 = lan_lobby::FORM_LAN_LOBBY;
/// The WON Internet lobby & account screens (`ee_won_lobby` Internet/Login mode).
pub const FORM_WON_INTERNET: u32 = won_internet::FORM_WON_INTERNET;

/// Screens implemented in iced.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum ScreenId {
    MainMenu,
    SinglePlayer,
    Settings,
    RandomMap,
    Campaign,
    LoadSave,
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
    WonInternet,
    WonDialogs,
    WonStaging,
}

const ALL_SCREENS: [ScreenId; 32] = [
    ScreenId::MainMenu,
    ScreenId::SinglePlayer,
    ScreenId::Settings,
    ScreenId::RandomMap,
    ScreenId::Campaign,
    ScreenId::LoadSave,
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
    ScreenId::WonInternet,
    ScreenId::WonDialogs,
    ScreenId::WonStaging,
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
            ScreenId::Splash => FORM_SPLASH,
            ScreenId::CampaignEditor => FORM_CAMPAIGN_EDITOR,
            ScreenId::LanLobby => FORM_LAN_LOBBY,
            ScreenId::WonInternet => FORM_WON_INTERNET,
            ScreenId::EditorTriggers | ScreenId::WonDialogs | ScreenId::WonStaging => return None,
        })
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
            FORM_SPLASH => Some(ScreenId::Splash),
            FORM_CAMPAIGN_EDITOR => Some(ScreenId::CampaignEditor),
            FORM_LAN_LOBBY => Some(ScreenId::LanLobby),
            FORM_WON_INTERNET => Some(ScreenId::WonInternet),
            _ => None,
        }
    }

    /// The screen's layer in the overlay: the screen itself, but one for the civilization builder's four forms (one
    /// iced screen draws the builder and its dialogs).
    const fn layer(self) -> ScreenId {
        match self {
            ScreenId::CivName | ScreenId::CivSave | ScreenId::CivLoad => ScreenId::CivBuilder,
            other => other,
        }
    }

    /// Whether mouse events outside the screen's panels go on to the game (the HUD and the editors over the map:
    /// see their `hit_rects`).
    const fn passes_through(self) -> bool {
        matches!(self, ScreenId::Hud | ScreenId::ScenarioEditor | ScreenId::EditorTriggers | ScreenId::EditorSubscreens)
    }

    #[cfg(not(test))]
    const fn is_civ_builder(self) -> bool {
        matches!(self, ScreenId::CivBuilder | ScreenId::CivName | ScreenId::CivSave | ScreenId::CivLoad)
    }

    #[cfg(not(test))]
    fn is_enabled(self) -> bool {
        let s = crate::gamecpp::records::settings();
        let flag = match self {
            ScreenId::MainMenu => s.mIcedMainMenu,
            ScreenId::SinglePlayer => s.mIcedSinglePlayer,
            ScreenId::Settings => s.mIcedSettings,
            ScreenId::RandomMap => s.mIcedRandomMap && !crate::gamecpp::records::lobby_options().mIsMultiplayer,
            ScreenId::Campaign => s.mIcedCampaign,
            ScreenId::LoadSave => s.mIcedLoadSave,
            ScreenId::ScenarioPicker => s.mIcedScenarioPicker,
            ScreenId::PauseMenu => s.mIcedPauseMenu,
            ScreenId::ChatLog => s.mIcedChatLog,
            ScreenId::PostGame => s.mIcedPostGame,
            ScreenId::CivBuilder | ScreenId::CivName | ScreenId::CivSave | ScreenId::CivLoad => s.mIcedCivBuilder,
            ScreenId::Hud => s.mIcedHud,
            ScreenId::SaveGame => s.mIcedSaveGame,
            ScreenId::GameTools => s.mIcedGameTools,
            ScreenId::ScenarioIntro => s.mIcedScenarioIntro,
            ScreenId::Diplomacy => s.mIcedDiplomacy,
            ScreenId::ScenarioEditor => s.mIcedScenarioEditor,
            ScreenId::CustomCampaign => s.mIcedCustomCampaign,
            ScreenId::CampaignScenario => s.mIcedCampaignScenario,
            ScreenId::CivChoice => s.mIcedCivChoice,
            ScreenId::ChatInput => s.mIcedChatInput,
            ScreenId::Splash => s.mIcedSplash,
            ScreenId::EditorSubscreens => s.mIcedEditorSubscreens,
            ScreenId::CampaignEditor => s.mIcedCampaignEditor,
            ScreenId::EditorTriggers => s.mIcedEditorTriggers,
            ScreenId::LanLobby => s.mIcedLanLobby,
            ScreenId::WonInternet => s.mIcedWonInternet,
            ScreenId::WonDialogs => s.mIcedWonDialogs,
            ScreenId::WonStaging => s.mIcedWonStaging,
        };
        flag && !mailbox(|m| m.failed.contains(self))
    }

    /// Whether the screen covers the whole frame (a menu: nothing under it shows, so it is drawn over a cleared
    /// backdrop and a screen before it cannot show through), or lies over the game's frame (the HUD and the in-game
    /// dialogs over the world, the editors over the map, the dialogs over a toolkit form).
    const fn covers_frame(self) -> bool {
        matches!(
            self,
            ScreenId::MainMenu
                | ScreenId::SinglePlayer
                | ScreenId::Settings
                | ScreenId::RandomMap
                | ScreenId::Campaign
                | ScreenId::LoadSave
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
                | ScreenId::WonInternet
                | ScreenId::WonStaging
        )
    }

    /// What the overlay draws the screen over.
    fn backdrop(self) -> ee_iced::overlay::Backdrop {
        if self.covers_frame() {
            ee_iced::overlay::Backdrop::Clear(iced_core::Color::BLACK)
        } else {
            ee_iced::overlay::Backdrop::Keep
        }
    }

    fn name(self) -> &'static str {
        match self {
            ScreenId::MainMenu => "main menu",
            ScreenId::SinglePlayer => "single player menu",
            ScreenId::Settings => "game settings screen",
            ScreenId::RandomMap => "random map setup",
            ScreenId::Campaign => "campaign picker",
            ScreenId::LoadSave => "load game screen",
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
            ScreenId::Splash => "splash loading screen",
            ScreenId::EditorSubscreens => "scenario editor sub-dialogs",
            ScreenId::CampaignEditor => "campaign editor",
            ScreenId::EditorTriggers => "scenario editor triggers dialog",
            ScreenId::LanLobby => "LAN lobby",
            ScreenId::WonInternet => "WON Internet lobby",
            ScreenId::WonDialogs => "WON multiplayer dialogs",
            ScreenId::WonStaging => "multiplayer staging room",
        }
    }
}

/// A set of screens (by layer: the civilization builder's forms are one), one bit each.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
struct ScreenSet(u64);

const _: () = assert!(ALL_SCREENS.len() <= u64::BITS as usize, "a ScreenSet has a bit for every screen");

impl ScreenSet {
    const fn bit(screen: ScreenId) -> u64 {
        1 << screen.layer() as u32
    }

    fn insert(&mut self, screen: ScreenId) {
        self.0 |= Self::bit(screen);
    }

    #[cfg_attr(test, allow(dead_code))]
    const fn contains(self, screen: ScreenId) -> bool {
        self.0 & Self::bit(screen) != 0
    }
}

/// Texts read on the UI thread when a screen (re)opens.
#[cfg_attr(test, allow(dead_code))]
enum OpenedTexts {
    MainMenu(main_menu::Texts),
    SinglePlayer(single_player::Texts),
    Settings(Box<settings::Texts>),
    RandomMap(Box<random_map::Snapshot>),
    Campaign(campaign::Texts),
    FilePicker(file_picker::FilePickerKind, file_picker::Snapshot),
    PauseMenu(pause_menu::Texts),
    ChatLog(chat_log::Texts),
    PostGame(Box<post_game::Texts>),
    CivBuilder(Box<civ_builder::Snapshot>),
    Hud(Box<hud::Snapshot>),
    SaveGame(save_game::Snapshot),
    GameTools(game_tools::Texts),
    ScenarioIntro(scenario_intro::Snapshot),
    Diplomacy(Box<diplomacy::Snapshot>),
    ScenarioEditor(Box<scenario_editor::Snapshot>),
    CustomCampaign(custom_campaign::Snapshot),
    CampaignScenario(Box<campaign_scenario::Snapshot>),
    CivChoice(civ_choice::Snapshot),
    ChatInput(chat_input::Snapshot),
    Splash(splash::Snapshot),
    EditorSubscreens(Box<editor_subscreens::Snapshot>),
    CampaignEditor(Box<campaign_editor::Snapshot>),
    EditorTriggers(Box<editor_triggers::Snapshot>),
    LanLobby(Box<lan_lobby::Snapshot>),
    WonInternet(Box<won_internet::Snapshot>),
    WonDialogs(Box<won_dialogs::Snapshot>),
    WonStaging(Box<won_staging::Snapshot>),
}

impl OpenedTexts {
    /// The layer the texts open (see [`ScreenId::layer`]).
    fn layer(&self) -> ScreenId {
        match self {
            OpenedTexts::MainMenu(_) => ScreenId::MainMenu,
            OpenedTexts::SinglePlayer(_) => ScreenId::SinglePlayer,
            OpenedTexts::Settings(_) => ScreenId::Settings,
            OpenedTexts::RandomMap(_) => ScreenId::RandomMap,
            OpenedTexts::Campaign(_) => ScreenId::Campaign,
            OpenedTexts::FilePicker(file_picker::FilePickerKind::LoadGame, _) => ScreenId::LoadSave,
            OpenedTexts::FilePicker(file_picker::FilePickerKind::Scenario, _) => ScreenId::ScenarioPicker,
            OpenedTexts::PauseMenu(_) => ScreenId::PauseMenu,
            OpenedTexts::ChatLog(_) => ScreenId::ChatLog,
            OpenedTexts::PostGame(_) => ScreenId::PostGame,
            OpenedTexts::CivBuilder(_) => ScreenId::CivBuilder,
            OpenedTexts::Hud(_) => ScreenId::Hud,
            OpenedTexts::SaveGame(_) => ScreenId::SaveGame,
            OpenedTexts::GameTools(_) => ScreenId::GameTools,
            OpenedTexts::ScenarioIntro(_) => ScreenId::ScenarioIntro,
            OpenedTexts::Diplomacy(_) => ScreenId::Diplomacy,
            OpenedTexts::ScenarioEditor(_) => ScreenId::ScenarioEditor,
            OpenedTexts::CustomCampaign(_) => ScreenId::CustomCampaign,
            OpenedTexts::CampaignScenario(_) => ScreenId::CampaignScenario,
            OpenedTexts::CivChoice(_) => ScreenId::CivChoice,
            OpenedTexts::ChatInput(_) => ScreenId::ChatInput,
            OpenedTexts::Splash(_) => ScreenId::Splash,
            OpenedTexts::EditorSubscreens(_) => ScreenId::EditorSubscreens,
            OpenedTexts::CampaignEditor(_) => ScreenId::CampaignEditor,
            OpenedTexts::EditorTriggers(_) => ScreenId::EditorTriggers,
            OpenedTexts::LanLobby(_) => ScreenId::LanLobby,
            OpenedTexts::WonInternet(_) => ScreenId::WonInternet,
            OpenedTexts::WonDialogs(_) => ScreenId::WonDialogs,
            OpenedTexts::WonStaging(_) => ScreenId::WonStaging,
        }
    }
}

/// Unified message type for [`ee_iced::Overlay`] across all iced screens.
#[derive(Clone, Debug)]
enum ScreenMessage {
    MainMenu(main_menu::Message),
    SinglePlayer(single_player::Message),
    Settings(settings::Message),
    RandomMap(random_map::Message),
    Campaign(campaign::Message),
    FilePicker(file_picker::Message),
    PauseMenu(pause_menu::Message),
    ChatLog(chat_log::Message),
    PostGame(post_game::Message),
    CivBuilder(civ_builder::Message),
    Hud(hud::Message),
    SaveGame(save_game::Message),
    GameTools(game_tools::Message),
    ScenarioIntro(scenario_intro::Message),
    Diplomacy(diplomacy::Message),
    ScenarioEditor(scenario_editor::Message),
    CustomCampaign(custom_campaign::Message),
    CampaignScenario(campaign_scenario::Message),
    CivChoice(civ_choice::Message),
    ChatInput(chat_input::Message),
    Splash(splash::Message),
    EditorSubscreens(editor_subscreens::Message),
    CampaignEditor(campaign_editor::Message),
    EditorTriggers(editor_triggers::Message),
    LanLobby(lan_lobby::Message),
    WonInternet(won_internet::Message),
    WonDialogs(won_dialogs::Message),
    WonStaging(won_staging::Message),
}

/// Actions sent from the graphics thread back to the UI thread.
#[cfg_attr(test, allow(dead_code))]
#[derive(Debug, PartialEq)]
enum ScreenAction {
    Event(u32),
    SetEditText {
        control: u32,
        text: String,
    },
    Settings(settings::Action),
    LobbyEvent {
        control: u32,
        event: u32,
    },
    LobbyCombo {
        control: u32,
        selection: u32,
        event: u32,
    },
    LobbyCheckbox {
        control: u32,
        checked: bool,
        event: u32,
    },
    SaveLoadEvent(u32),
    ListSelect {
        form: u32,
        control: u32,
        line: u32,
    },
    PauseMenuEvent(u32),
    ChatEvent(u32),
    PostGameEvent(u32),
    CivBuilder(civ_builder::Action),
    Hud(hud::Action),
    ScenarioIntroEvent(u32),
    Diplomacy(diplomacy::Action),
    ScenarioEditor(scenario_editor::Action),
    CustomCampaign(custom_campaign::Action),
    CampaignScenario(campaign_scenario::Action),
    CivChoice(civ_choice::Action),
    ChatInput(chat_input::Action),
    EditorSubscreens(editor_subscreens::Action),
    CampaignEditor(campaign_editor::Action),
    EditorTriggers(editor_triggers::Action),
    LanLobby(lan_lobby::Action),
    WonInternet(won_internet::Action),
    WonDialogs(won_dialogs::Action),
    WonStaging(won_staging::Action),
    /// Plays an explicit UI sound effect on the UI thread (non-blocking for the graphics thread).
    #[allow(dead_code)]
    PlaySound(&'static str),
}

impl ScreenAction {
    /// Whether this dispatched action represents a UI button click that should play `mButtonDownSound`
    /// (`sounds\button3.wav`).
    fn plays_click_sound(&self) -> bool {
        matches!(
            self,
            ScreenAction::Event(_)
                | ScreenAction::Hud(
                    hud::Action::MainGameEvent(_) | hud::Action::OptionsEvent(_) | hud::Action::TriggerControl { .. },
                )
                | ScreenAction::Settings(settings::Action::Event(_))
                | ScreenAction::LobbyEvent { .. }
                | ScreenAction::SaveLoadEvent(_)
                | ScreenAction::PauseMenuEvent(_)
                | ScreenAction::ChatEvent(_)
                | ScreenAction::PostGameEvent(_)
                | ScreenAction::ScenarioIntroEvent(_)
                | ScreenAction::Diplomacy(diplomacy::Action::Event(_) | diplomacy::Action::TributeClick { .. })
                | ScreenAction::CustomCampaign(custom_campaign::Action::Event(_))
                | ScreenAction::CampaignScenario(campaign_scenario::Action::Event(_))
                | ScreenAction::CivChoice(civ_choice::Action::Event(_))
                | ScreenAction::ChatInput(chat_input::Action::Event(_))
                | ScreenAction::WonInternet(
                    won_internet::Action::SelectRootTab(_)
                        | won_internet::Action::OpenOptions
                        | won_internet::Action::BackToMainMenu
                        | won_internet::Action::Login { .. }
                        | won_internet::Action::CreateAccount { .. }
                        | won_internet::Action::AcceptTou
                        | won_internet::Action::DeclineTou
                        | won_internet::Action::CreateRoom { .. }
                        | won_internet::Action::JoinGame { .. }
                        | won_internet::Action::HostGame
                        | won_internet::Action::RefreshGames
                        | won_internet::Action::Logout
                )
                | ScreenAction::WonDialogs(won_dialogs::Action::DirectConnect { .. })
                | ScreenAction::WonDialogs(won_dialogs::Action::SetLanName(_))
                | ScreenAction::WonDialogs(won_dialogs::Action::SetLanPort(_))
                | ScreenAction::WonDialogs(won_dialogs::Action::SubmitPassword(_))
                | ScreenAction::WonDialogs(won_dialogs::Action::AddFriend(_))
                | ScreenAction::WonDialogs(won_dialogs::Action::SelectNetworkAdapter(_))
                | ScreenAction::WonDialogs(won_dialogs::Action::SaveLobbyOptions(_))
                | ScreenAction::WonDialogs(won_dialogs::Action::AbortLaunch)
                | ScreenAction::WonDialogs(won_dialogs::Action::LeaveGame)
                | ScreenAction::WonDialogs(won_dialogs::Action::LoadSavedGame { .. })
                | ScreenAction::WonDialogs(won_dialogs::Action::DeleteSavedGame { .. })
                | ScreenAction::WonDialogs(won_dialogs::Action::CancelStatus)
                | ScreenAction::WonDialogs(won_dialogs::Action::ConfirmAccepted)
                | ScreenAction::WonDialogs(won_dialogs::Action::RetryLobby)
                | ScreenAction::WonDialogs(won_dialogs::Action::DismissDialog)
                | ScreenAction::WonStaging(
                    won_staging::Action::LaunchGame
                        | won_staging::Action::LeaveGame
                        | won_staging::Action::SetReady(_)
                        | won_staging::Action::KickPlayer { .. }
                        | won_staging::Action::BrowseGameFile(_)
                )
        )
    }
}

/// Live visual metadata recorded by `EEUIFMGStatusBox` for the iced HUD (stored on [`Mailbox`],
/// cleared on selection change and map unload).
#[derive(Default)]
struct HudBoxVisuals {
    /// Form 11 control index (`30, 31, 50, 51`) -> unit-improvement icon index (`0..50`).
    bar_icons: std::collections::BTreeMap<u32, usize>,
    /// Form 11 control index (`30, 31, 50, 51`) -> bar color code (`1` blue, `2` yellow, `3` green).
    bar_colors: std::collections::BTreeMap<u32, u8>,
    /// Form 11 control index (`69..=77`) -> `(normal_icon_idx, pressed_icon_idx)`.
    attr_icons: std::collections::BTreeMap<u32, (Option<usize>, Option<usize>)>,
}

/// Records a status bar icon index (`0..50`) from `EEUIFMGStatusBox` into the iced runtime mailbox.
pub(crate) fn record_hud_bar_icon(control_index: u32, icon_index: usize) {
    mailbox(|m| {
        m.hud_box_visuals.bar_icons.insert(control_index, icon_index);
    });
}

/// Records a status bar color code (`1` blue, `2` yellow, `3` green) from `EEUIFMGStatusBox`.
pub(crate) fn record_hud_bar_color(control_index: u32, color_code: u8) {
    mailbox(|m| {
        m.hud_box_visuals.bar_colors.insert(control_index, color_code);
    });
}

/// Records an attribute/upgrade button icon index (`69..=77`) from `EEUIFMGStatusBox`.
pub(crate) fn record_hud_attr_icon(control_index: u32, pressed: bool, icon_index: usize) {
    mailbox(|m| {
        let entry = m.hud_box_visuals.attr_icons.entry(control_index).or_insert((None, None));
        if pressed {
            entry.1 = Some(icon_index);
        } else {
            entry.0 = Some(icon_index);
        }
    });
}

/// Clears cached `EEUIFMGStatusBox` visual metadata across selections and maps.
pub(crate) fn clear_hud_box_visuals() {
    mailbox(|m| {
        m.hud_box_visuals = HudBoxVisuals::default();
    });
}

/// Stores the latest selected-units icon bar snapshot from `EEUICUnitIconBar`.
#[cfg_attr(test, allow(dead_code))]
pub(crate) fn set_hud_icon_bar_snapshot(snapshot: hud::UnitIconBarSnapshot) {
    mailbox(|m| {
        m.hud_icon_bar = snapshot;
    });
}

/// Clears the selected-units icon bar snapshot when `EEUICUnitIconBar` is freed.
#[cfg_attr(test, allow(dead_code))]
pub(crate) fn clear_hud_icon_bar_snapshot() {
    mailbox(|m| {
        m.hud_icon_bar = hud::UnitIconBarSnapshot::default();
    });
}

/// What the threads hand each other.
#[derive(Default)]
struct Mailbox {
    /// the iced screens up, bottom first (the UI thread's last pump): the top one gets the input
    stack: Vec<ScreenId>,
    /// the toolkit form under the top screen (its id; 0 for none): the fixture's `iclick` names it, as its `click`
    /// does, also for a screen that is no toolkit form of its own (the editor's sub-dialogs over the editor's form)
    top_form: u32,
    /// to the top screen: input events, each at the pointer (`None`) or at a point of its own (the fixture's clicks)
    events: Vec<(Event, Option<Point>)>,
    /// to the screens: their texts, as each (re)opened (it starts over)
    opened: Vec<OpenedTexts>,
    /// to the random map screen: live lobby state refreshes without resetting dropdowns
    updated_random_map: Option<Box<random_map::Snapshot>>,
    /// last snapshot sent from the UI thread (for change detection)
    #[cfg_attr(test, allow(dead_code))]
    last_random_map: Option<random_map::Snapshot>,
    /// to the file picker screen: live file-list refreshes after async fill or delete
    updated_file_picker: Option<file_picker::Snapshot>,
    /// last file-picker snapshot sent from the UI thread (for change detection)
    #[cfg_attr(test, allow(dead_code))]
    last_file_picker: Option<file_picker::Snapshot>,
    /// to the civ builder screen: live upgrade/dialog refreshes without resetting scroll
    updated_civ_builder: Option<Box<civ_builder::Snapshot>>,
    /// last civ builder snapshot sent from the UI thread (for change detection)
    #[cfg_attr(test, allow(dead_code))]
    last_civ_builder: Option<civ_builder::Snapshot>,
    /// to the HUD screen: live HUD refreshes (resources, selection, command card, clock)
    updated_hud: Option<Box<hud::Snapshot>>,
    /// last HUD snapshot sent from the UI thread (for change detection)
    #[cfg_attr(test, allow(dead_code))]
    last_hud: Option<hud::Snapshot>,
    /// logical rectangles occupied by visible HUD panels (for center-viewport pass-through hit testing)
    hud_hit_rects: Vec<Rectangle>,
    /// whether a mouse press started over a HUD panel (so the matching release goes to iced, not the 3D world)
    hud_mouse_captured: bool,
    /// to the save game dialog: live file-list refreshes after fill or delete
    updated_save_game: Option<save_game::Snapshot>,
    /// last save game snapshot sent from the UI thread (for change detection)
    #[cfg_attr(test, allow(dead_code))]
    last_save_game: Option<save_game::Snapshot>,
    /// to the diplomacy dialog: live resource/tribute refreshes after clicks or clear
    updated_diplomacy: Option<Box<diplomacy::Snapshot>>,
    /// last diplomacy snapshot sent from the UI thread (for change detection)
    #[cfg_attr(test, allow(dead_code))]
    last_diplomacy: Option<diplomacy::Snapshot>,
    /// to the scenario editor screen: live refreshes
    updated_scenario_editor: Option<Box<scenario_editor::Snapshot>>,
    /// last scenario editor snapshot sent from the UI thread (for change detection)
    #[cfg_attr(test, allow(dead_code))]
    last_scenario_editor: Option<scenario_editor::Snapshot>,
    /// to the custom campaign picker: live description refreshes after selection change
    updated_custom_campaign: Option<custom_campaign::Snapshot>,
    #[cfg_attr(test, allow(dead_code))]
    last_custom_campaign: Option<custom_campaign::Snapshot>,
    /// to the campaign scenario select screen: live description/list refreshes
    updated_campaign_scenario: Option<Box<campaign_scenario::Snapshot>>,
    #[cfg_attr(test, allow(dead_code))]
    last_campaign_scenario: Option<campaign_scenario::Snapshot>,
    /// to the civ choice screen: live stats refreshes after async civ load
    updated_civ_choice: Option<civ_choice::Snapshot>,
    #[cfg_attr(test, allow(dead_code))]
    last_civ_choice: Option<civ_choice::Snapshot>,
    /// to the splash screen: live progress bar and multiplayer row updates
    updated_splash: Option<splash::Snapshot>,
    #[cfg_attr(test, allow(dead_code))]
    last_splash: Option<splash::Snapshot>,
    /// to the scenario editor sub-dialogs: live refreshes
    updated_editor_subscreens: Option<Box<editor_subscreens::Snapshot>>,
    #[cfg_attr(test, allow(dead_code))]
    last_editor_subscreens: Option<editor_subscreens::Snapshot>,
    /// to the campaign editor screen: live refreshes
    updated_campaign_editor: Option<Box<campaign_editor::Snapshot>>,
    #[cfg_attr(test, allow(dead_code))]
    last_campaign_editor: Option<campaign_editor::Snapshot>,
    /// to the scenario editor triggers sub-dialog: live refreshes
    updated_editor_triggers: Option<Box<editor_triggers::Snapshot>>,
    #[cfg_attr(test, allow(dead_code))]
    last_editor_triggers: Option<editor_triggers::Snapshot>,
    /// to the LAN lobby screen: live games/players/chat refreshes
    updated_lan_lobby: Option<Box<lan_lobby::Snapshot>>,
    #[cfg_attr(test, allow(dead_code))]
    last_lan_lobby: Option<lan_lobby::Snapshot>,
    /// to the WON Internet lobby screen: live rooms/games/players/chat refreshes
    updated_won_internet: Option<Box<won_internet::Snapshot>>,
    #[cfg_attr(test, allow(dead_code))]
    last_won_internet: Option<won_internet::Snapshot>,
    /// to the WON dialogs overlay: live dialog refreshes
    updated_won_dialogs: Option<Box<won_dialogs::Snapshot>>,
    #[cfg_attr(test, allow(dead_code))]
    last_won_dialogs: Option<won_dialogs::Snapshot>,
    /// to the multiplayer staging room: live slots/settings/transfer/chat refreshes
    updated_won_staging: Option<Box<won_staging::Snapshot>>,
    #[cfg_attr(test, allow(dead_code))]
    last_won_staging: Option<won_staging::Snapshot>,
    /// from the graphics thread: the screens whose pictures did not load (the toolkit draws them again)
    failed: ScreenSet,
    /// from the screen: actions for the UI thread
    outbox: Vec<ScreenAction>,
    /// from the screen: its probed widgets, as of its last frame
    probed: Vec<Probed>,
    /// from the top screen: a widget (a text input) held the keyboard focus after its last frame, so the keys are
    /// its, not the game's
    text_focused: bool,
    /// logical bounds of focusable widgets (text inputs) on the top screen from the last frame, used to update
    /// `text_focused` synchronously on left mouse clicks before subsequent keystrokes arrive
    focusable_bounds: Vec<Rectangle>,
    /// to the top screen: the platform's clipboard, read on the UI thread when a paste was pressed
    clipboard_in: Option<String>,
    /// from the top screen: text it copied, for the UI thread to put on the platform's clipboard
    clipboard_out: Option<String>,
    /// UI-thread sound sample cache (invalidated cleanly on manager lifecycle, never keyed by raw pointer).
    #[cfg_attr(test, allow(dead_code))]
    sound_cache: theme::SoundCache,
    /// Cached form 11 database loaded from `Data/db/{dbuiback.csv, dbuicontrols.csv}` on first HUD poll.
    #[cfg_attr(test, allow(dead_code))]
    hud_db: Option<hud::Form11Db>,
    /// Live `EEUIFMGStatusBox` visual metadata (bar icons/colors, attribute icons), cleared on selection/map change.
    hud_box_visuals: HudBoxVisuals,
    /// Live `EEUICUnitIconBar` snapshot.
    hud_icon_bar: hud::UnitIconBarSnapshot,
}

impl Mailbox {
    /// A screen (re)opened with `texts`: its snapshot is the one later polls compare against, and no older refresh
    /// is pending for it.
    #[cfg_attr(test, allow(dead_code))]
    fn remember_opened(&mut self, texts: &OpenedTexts) {
        match texts {
            OpenedTexts::RandomMap(s) => {
                self.last_random_map = Some(random_map::Snapshot::clone(s));
                self.updated_random_map = None;
            }
            OpenedTexts::FilePicker(_, s) => {
                self.last_file_picker = Some(s.clone());
                self.updated_file_picker = None;
            }
            OpenedTexts::CivBuilder(s) => {
                self.last_civ_builder = Some(civ_builder::Snapshot::clone(s));
                self.updated_civ_builder = None;
            }
            OpenedTexts::Hud(s) => {
                self.last_hud = Some(hud::Snapshot::clone(s));
                self.updated_hud = None;
                self.hud_hit_rects.clear();
                self.hud_mouse_captured = false;
            }
            OpenedTexts::SaveGame(s) => {
                self.last_save_game = Some(s.clone());
                self.updated_save_game = None;
            }
            OpenedTexts::Diplomacy(s) => {
                self.last_diplomacy = Some(diplomacy::Snapshot::clone(s));
                self.updated_diplomacy = None;
            }
            OpenedTexts::ScenarioEditor(s) => {
                self.last_scenario_editor = Some(scenario_editor::Snapshot::clone(s));
                self.updated_scenario_editor = None;
            }
            OpenedTexts::CustomCampaign(s) => {
                self.last_custom_campaign = Some(s.clone());
                self.updated_custom_campaign = None;
            }
            OpenedTexts::CampaignScenario(s) => {
                self.last_campaign_scenario = Some(campaign_scenario::Snapshot::clone(s));
                self.updated_campaign_scenario = None;
            }
            OpenedTexts::CivChoice(s) => {
                self.last_civ_choice = Some(s.clone());
                self.updated_civ_choice = None;
            }
            OpenedTexts::Splash(s) => {
                self.last_splash = Some(s.clone());
                self.updated_splash = None;
            }
            OpenedTexts::EditorSubscreens(s) => {
                self.last_editor_subscreens = Some(editor_subscreens::Snapshot::clone(s));
                self.updated_editor_subscreens = None;
            }
            OpenedTexts::CampaignEditor(s) => {
                self.last_campaign_editor = Some(campaign_editor::Snapshot::clone(s));
                self.updated_campaign_editor = None;
            }
            OpenedTexts::EditorTriggers(s) => {
                self.last_editor_triggers = Some(editor_triggers::Snapshot::clone(s));
                self.updated_editor_triggers = None;
            }
            OpenedTexts::LanLobby(s) => {
                self.last_lan_lobby = Some(lan_lobby::Snapshot::clone(s));
                self.updated_lan_lobby = None;
            }
            OpenedTexts::WonInternet(s) => {
                self.last_won_internet = Some(won_internet::Snapshot::clone(s));
                self.updated_won_internet = None;
            }
            OpenedTexts::WonDialogs(s) => {
                self.last_won_dialogs = Some(won_dialogs::Snapshot::clone(s));
                self.updated_won_dialogs = None;
            }
            OpenedTexts::WonStaging(s) => {
                self.last_won_staging = Some(won_staging::Snapshot::clone(s));
                self.updated_won_staging = None;
            }
            OpenedTexts::MainMenu(_)
            | OpenedTexts::SinglePlayer(_)
            | OpenedTexts::Settings(_)
            | OpenedTexts::Campaign(_)
            | OpenedTexts::PauseMenu(_)
            | OpenedTexts::ChatLog(_)
            | OpenedTexts::PostGame(_)
            | OpenedTexts::GameTools(_)
            | OpenedTexts::ScenarioIntro(_)
            | OpenedTexts::ChatInput(_) => {}
        }
    }
}

static MAILBOX: Mutex<Option<Mailbox>> = Mutex::new(None);

fn mailbox<R>(f: impl FnOnce(&mut Mailbox) -> R) -> R {
    let mut guard = MAILBOX.lock().unwrap_or_else(|e| e.into_inner());
    f(guard.get_or_insert_with(Mailbox::default))
}

/// The active iced screen instance on the graphics thread.
enum Screen {
    MainMenu(main_menu::MainMenu),
    SinglePlayer(single_player::SinglePlayer),
    Settings(Box<settings::SettingsScreen>),
    RandomMap(random_map::RandomMap),
    Campaign(Box<campaign::CampaignPicker>),
    FilePicker(Box<file_picker::FilePicker>),
    PauseMenu(pause_menu::PauseMenu),
    ChatLog(chat_log::ChatLogDialog),
    PostGame(Box<post_game::PostGameScreen>),
    CivBuilder(Box<civ_builder::CivBuilderScreen>),
    Hud(Box<hud::HudScreen>),
    SaveGame(Box<save_game::SaveGameDialog>),
    GameTools(game_tools::GameTools),
    ScenarioIntro(Box<scenario_intro::ScenarioIntroDialog>),
    Diplomacy(Box<diplomacy::DiplomacyDialog>),
    ScenarioEditor(Box<scenario_editor::ScenarioEditorScreen>),
    CustomCampaign(Box<custom_campaign::CustomCampaignDialog>),
    CampaignScenario(Box<campaign_scenario::CampaignScenarioScreen>),
    CivChoice(Box<civ_choice::CivChoiceScreen>),
    ChatInput(Box<chat_input::ChatInputDialog>),
    Splash(Box<splash::SplashScreen>),
    EditorSubscreens(Box<editor_subscreens::EditorSubscreensScreen>),
    CampaignEditor(Box<campaign_editor::CampaignEditorScreen>),
    EditorTriggers(Box<editor_triggers::EditorTriggersScreen>),
    LanLobby(Box<lan_lobby::LanLobbyScreen>),
    WonInternet(Box<won_internet::WonRootScreen>),
    WonDialogs(Box<won_dialogs::WonDialogsScreen>),
    WonStaging(Box<won_staging::WonStagingScreen>),
}

impl Screen {
    fn id(&self) -> ScreenId {
        match self {
            Screen::MainMenu(_) => ScreenId::MainMenu,
            Screen::SinglePlayer(_) => ScreenId::SinglePlayer,
            Screen::Settings(_) => ScreenId::Settings,
            Screen::RandomMap(_) => ScreenId::RandomMap,
            Screen::Campaign(_) => ScreenId::Campaign,
            Screen::FilePicker(f) => match f.kind() {
                file_picker::FilePickerKind::LoadGame => ScreenId::LoadSave,
                file_picker::FilePickerKind::Scenario => ScreenId::ScenarioPicker,
            },
            Screen::PauseMenu(_) => ScreenId::PauseMenu,
            Screen::ChatLog(_) => ScreenId::ChatLog,
            Screen::PostGame(_) => ScreenId::PostGame,
            Screen::CivBuilder(c) => ScreenId::from_form(c.active_form()).unwrap_or(ScreenId::CivBuilder),
            Screen::Hud(_) => ScreenId::Hud,
            Screen::SaveGame(_) => ScreenId::SaveGame,
            Screen::GameTools(_) => ScreenId::GameTools,
            Screen::ScenarioIntro(_) => ScreenId::ScenarioIntro,
            Screen::Diplomacy(_) => ScreenId::Diplomacy,
            Screen::ScenarioEditor(_) => ScreenId::ScenarioEditor,
            Screen::CustomCampaign(_) => ScreenId::CustomCampaign,
            Screen::CampaignScenario(_) => ScreenId::CampaignScenario,
            Screen::CivChoice(_) => ScreenId::CivChoice,
            Screen::ChatInput(_) => ScreenId::ChatInput,
            Screen::Splash(_) => ScreenId::Splash,
            Screen::EditorSubscreens(_) => ScreenId::EditorSubscreens,
            Screen::CampaignEditor(_) => ScreenId::CampaignEditor,
            Screen::EditorTriggers(_) => ScreenId::EditorTriggers,
            Screen::LanLobby(_) => ScreenId::LanLobby,
            Screen::WonInternet(_) => ScreenId::WonInternet,
            Screen::WonDialogs(_) => ScreenId::WonDialogs,
            Screen::WonStaging(_) => ScreenId::WonStaging,
        }
    }

    /// The pictures the overlay uploads before the screen's first frame (see `ee_iced::overlay`).
    fn preload_images(&self) -> Vec<iced_core::image::Handle> {
        match self {
            Screen::MainMenu(s) => s.preload_images(),
            Screen::SinglePlayer(s) => s.preload_images(),
            Screen::Settings(s) => s.preload_images(),
            Screen::RandomMap(s) => s.preload_images(),
            Screen::Campaign(s) => s.preload_images(),
            Screen::FilePicker(s) => s.preload_images(),
            Screen::PostGame(s) => s.preload_images(),
            Screen::CivBuilder(s) => s.preload_images(),
            Screen::SaveGame(s) => s.preload_images(),
            Screen::GameTools(s) => s.preload_images(),
            Screen::ScenarioIntro(s) => s.preload_images(),
            Screen::CampaignScenario(s) => s.preload_images(),
            Screen::Splash(s) => s.preload_images(),
            // no full-screen picture (dialogs, the HUD, the editors), or another lane's screens (LAN / WON: their
            // backgrounds upload late, over the cleared backdrop)
            Screen::PauseMenu(_)
            | Screen::ChatLog(_)
            | Screen::Hud(_)
            | Screen::Diplomacy(_)
            | Screen::ScenarioEditor(_)
            | Screen::CustomCampaign(_)
            | Screen::CivChoice(_)
            | Screen::ChatInput(_)
            | Screen::EditorSubscreens(_)
            | Screen::CampaignEditor(_)
            | Screen::EditorTriggers(_)
            | Screen::LanLobby(_)
            | Screen::WonInternet(_)
            | Screen::WonDialogs(_)
            | Screen::WonStaging(_) => Vec::new(),
        }
    }

    fn view(&self, size: Size) -> Element<'_, ScreenMessage> {
        match self {
            Screen::MainMenu(m) => m.view::<ee_iced::Renderer>(size).map(ScreenMessage::MainMenu),
            Screen::SinglePlayer(s) => s.view::<ee_iced::Renderer>(size).map(ScreenMessage::SinglePlayer),
            Screen::Settings(s) => s.view::<ee_iced::Renderer>(size).map(ScreenMessage::Settings),
            Screen::RandomMap(r) => r.view::<ee_iced::Renderer>(size).map(ScreenMessage::RandomMap),
            Screen::Campaign(c) => c.view::<ee_iced::Renderer>(size).map(ScreenMessage::Campaign),
            Screen::FilePicker(f) => f.view::<ee_iced::Renderer>(size).map(ScreenMessage::FilePicker),
            Screen::PauseMenu(p) => p.view::<ee_iced::Renderer>(size).map(ScreenMessage::PauseMenu),
            Screen::ChatLog(c) => c.view::<ee_iced::Renderer>(size).map(ScreenMessage::ChatLog),
            Screen::PostGame(g) => g.view::<ee_iced::Renderer>(size).map(ScreenMessage::PostGame),
            Screen::CivBuilder(c) => c.view::<ee_iced::Renderer>(size).map(ScreenMessage::CivBuilder),
            Screen::Hud(h) => h.view::<ee_iced::Renderer>(size).map(ScreenMessage::Hud),
            Screen::SaveGame(s) => s.view::<ee_iced::Renderer>(size).map(ScreenMessage::SaveGame),
            Screen::GameTools(g) => g.view::<ee_iced::Renderer>(size).map(ScreenMessage::GameTools),
            Screen::ScenarioIntro(s) => s.view::<ee_iced::Renderer>(size).map(ScreenMessage::ScenarioIntro),
            Screen::Diplomacy(d) => d.view::<ee_iced::Renderer>(size).map(ScreenMessage::Diplomacy),
            Screen::ScenarioEditor(se) => se.view::<ee_iced::Renderer>(size).map(ScreenMessage::ScenarioEditor),
            Screen::CustomCampaign(c) => c.view::<ee_iced::Renderer>(size).map(ScreenMessage::CustomCampaign),
            Screen::CampaignScenario(c) => c.view::<ee_iced::Renderer>(size).map(ScreenMessage::CampaignScenario),
            Screen::CivChoice(c) => c.view::<ee_iced::Renderer>(size).map(ScreenMessage::CivChoice),
            Screen::ChatInput(c) => c.view::<ee_iced::Renderer>(size).map(ScreenMessage::ChatInput),
            Screen::Splash(s) => s.view::<ee_iced::Renderer>(size).map(ScreenMessage::Splash),
            Screen::EditorSubscreens(e) => e.view::<ee_iced::Renderer>(size).map(ScreenMessage::EditorSubscreens),
            Screen::CampaignEditor(c) => c.view::<ee_iced::Renderer>(size).map(ScreenMessage::CampaignEditor),
            Screen::EditorTriggers(et) => et.view::<ee_iced::Renderer>(size).map(ScreenMessage::EditorTriggers),
            Screen::LanLobby(l) => l.view::<ee_iced::Renderer>(size).map(ScreenMessage::LanLobby),
            Screen::WonInternet(w) => w.view::<ee_iced::Renderer>(size).map(ScreenMessage::WonInternet),
            Screen::WonDialogs(w) => w.view::<ee_iced::Renderer>(size).map(ScreenMessage::WonDialogs),
            Screen::WonStaging(w) => w.view::<ee_iced::Renderer>(size).map(ScreenMessage::WonStaging),
        }
    }

    fn update(&mut self, message: ScreenMessage) -> Vec<ScreenAction> {
        match (self, message) {
            (Screen::MainMenu(m), ScreenMessage::MainMenu(msg)) => {
                m.update(msg).map(ScreenAction::Event).into_iter().collect()
            }
            (Screen::SinglePlayer(s), ScreenMessage::SinglePlayer(msg)) => s
                .update(msg)
                .map(|a| match a {
                    single_player::Action::Event(ev) => ScreenAction::Event(ev),
                    single_player::Action::SetEditText { control, text } => ScreenAction::SetEditText { control, text },
                })
                .into_iter()
                .collect(),
            (Screen::Settings(s), ScreenMessage::Settings(msg)) => {
                s.update(msg).into_iter().map(ScreenAction::Settings).collect()
            }
            (Screen::RandomMap(r), ScreenMessage::RandomMap(msg)) => r
                .update(msg)
                .map(|a| match a {
                    random_map::Action::LobbyEvent { control, event } => ScreenAction::LobbyEvent { control, event },
                    random_map::Action::LobbyCombo { control, selection, event } => {
                        ScreenAction::LobbyCombo { control, selection, event }
                    }
                    random_map::Action::LobbyCheckbox { control, checked, event } => {
                        ScreenAction::LobbyCheckbox { control, checked, event }
                    }
                })
                .into_iter()
                .collect(),
            (Screen::Campaign(c), ScreenMessage::Campaign(msg)) => {
                c.update(msg).map(ScreenAction::Event).into_iter().collect()
            }
            (Screen::FilePicker(f), ScreenMessage::FilePicker(msg)) => f
                .update(msg)
                .into_iter()
                .map(|a| match a {
                    file_picker::Action::Event(ev) => ScreenAction::SaveLoadEvent(ev),
                    file_picker::Action::SelectLine { form, control, line } => {
                        ScreenAction::ListSelect { form, control, line }
                    }
                })
                .collect(),
            (Screen::PauseMenu(p), ScreenMessage::PauseMenu(msg)) => {
                p.update(msg).map(ScreenAction::PauseMenuEvent).into_iter().collect()
            }
            (Screen::ChatLog(c), ScreenMessage::ChatLog(msg)) => {
                c.update(msg).map(ScreenAction::ChatEvent).into_iter().collect()
            }
            (Screen::PostGame(g), ScreenMessage::PostGame(msg)) => {
                g.update(msg).map(ScreenAction::PostGameEvent).into_iter().collect()
            }
            (Screen::CivBuilder(c), ScreenMessage::CivBuilder(msg)) => {
                c.update(msg).into_iter().map(ScreenAction::CivBuilder).collect()
            }
            (Screen::Hud(h), ScreenMessage::Hud(msg)) => h.update(msg).map(ScreenAction::Hud).into_iter().collect(),
            (Screen::SaveGame(s), ScreenMessage::SaveGame(msg)) => s
                .update(msg)
                .into_iter()
                .map(|a| match a {
                    save_game::Action::SetEditText { control, text } => ScreenAction::SetEditText { control, text },
                    save_game::Action::SelectLine { form, control, line } => {
                        ScreenAction::ListSelect { form, control, line }
                    }
                    save_game::Action::Event(ev) => ScreenAction::SaveLoadEvent(ev),
                })
                .collect(),
            (Screen::GameTools(g), ScreenMessage::GameTools(msg)) => {
                g.update(msg).map(ScreenAction::Event).into_iter().collect()
            }
            (Screen::ScenarioIntro(s), ScreenMessage::ScenarioIntro(msg)) => {
                s.update(msg).map(ScreenAction::ScenarioIntroEvent).into_iter().collect()
            }
            (Screen::Diplomacy(d), ScreenMessage::Diplomacy(msg)) => {
                d.update(msg).map(ScreenAction::Diplomacy).into_iter().collect()
            }
            (Screen::ScenarioEditor(se), ScreenMessage::ScenarioEditor(msg)) => {
                se.update(msg).into_iter().map(ScreenAction::ScenarioEditor).collect()
            }
            (Screen::CustomCampaign(c), ScreenMessage::CustomCampaign(msg)) => {
                c.update(msg).map(ScreenAction::CustomCampaign).into_iter().collect()
            }
            (Screen::CampaignScenario(c), ScreenMessage::CampaignScenario(msg)) => {
                c.update(msg).map(ScreenAction::CampaignScenario).into_iter().collect()
            }
            (Screen::CivChoice(c), ScreenMessage::CivChoice(msg)) => {
                c.update(msg).map(ScreenAction::CivChoice).into_iter().collect()
            }
            (Screen::ChatInput(c), ScreenMessage::ChatInput(msg)) => {
                c.update(msg).into_iter().map(ScreenAction::ChatInput).collect()
            }
            (Screen::Splash(s), ScreenMessage::Splash(msg)) => {
                s.update(msg);
                Vec::new()
            }
            (Screen::EditorSubscreens(e), ScreenMessage::EditorSubscreens(msg)) => {
                e.update(msg).into_iter().map(ScreenAction::EditorSubscreens).collect()
            }
            (Screen::CampaignEditor(c), ScreenMessage::CampaignEditor(msg)) => {
                c.update(msg).into_iter().map(ScreenAction::CampaignEditor).collect()
            }
            (Screen::EditorTriggers(et), ScreenMessage::EditorTriggers(msg)) => {
                et.update(msg).into_iter().map(ScreenAction::EditorTriggers).collect()
            }
            (Screen::LanLobby(l), ScreenMessage::LanLobby(msg)) => {
                l.update(msg).into_iter().map(ScreenAction::LanLobby).collect()
            }
            (Screen::WonInternet(w), ScreenMessage::WonInternet(msg)) => {
                w.update(msg).into_iter().map(ScreenAction::WonInternet).collect()
            }
            (Screen::WonDialogs(w), ScreenMessage::WonDialogs(msg)) => {
                w.update(msg).into_iter().map(ScreenAction::WonDialogs).collect()
            }
            (Screen::WonStaging(w), ScreenMessage::WonStaging(msg)) => {
                w.update(msg).into_iter().map(ScreenAction::WonStaging).collect()
            }
            _ => Vec::new(),
        }
    }
}

/// Graphics-thread runtime: the iced overlay, cached per-screen assets, and the currently active screen.
struct Runtime {
    overlay: ee_iced::Overlay<ScreenMessage, ScreenId>,
    fonts_loaded: bool,
    main_menu_assets: Option<main_menu::Assets>,
    single_player_assets: Option<single_player::Assets>,
    settings_assets: Option<settings::Assets>,
    random_map_assets: Option<random_map::Assets>,
    campaign_assets: Option<campaign::Assets>,
    file_picker_assets: Option<file_picker::Assets>,
    pause_menu_assets: Option<pause_menu::Assets>,
    chat_log_assets: Option<chat_log::Assets>,
    post_game_assets: Option<post_game::Assets>,
    civ_builder_assets: Option<civ_builder::Assets>,
    hud_assets: Option<hud::Assets>,
    save_game_assets: Option<save_game::Assets>,
    game_tools_assets: Option<game_tools::Assets>,
    scenario_intro_assets: Option<scenario_intro::Assets>,
    diplomacy_assets: Option<diplomacy::Assets>,
    scenario_editor_assets: Option<scenario_editor::Assets>,
    custom_campaign_assets: Option<custom_campaign::Assets>,
    campaign_scenario_assets: Option<campaign_scenario::Assets>,
    civ_choice_assets: Option<civ_choice::Assets>,
    chat_input_assets: Option<chat_input::Assets>,
    splash_assets: Option<splash::Assets>,
    editor_subscreens_assets: Option<editor_subscreens::Assets>,
    campaign_editor_assets: Option<campaign_editor::Assets>,
    editor_triggers_assets: Option<editor_triggers::Assets>,
    lan_lobby_assets: Option<lan_lobby::Assets>,
    won_internet_assets: Option<won_internet::Assets>,
    won_dialogs_assets: Option<won_dialogs::Assets>,
    won_staging_assets: Option<won_staging::Assets>,
    /// the screens up, bottom first (as the mailbox's stack)
    layers: Vec<Screen>,
}

impl Runtime {
    fn new() -> Self {
        Runtime {
            overlay: ee_iced::Overlay::new(iced_core::Font::DEFAULT, 16.0),
            fonts_loaded: false,
            main_menu_assets: None,
            single_player_assets: None,
            settings_assets: None,
            random_map_assets: None,
            campaign_assets: None,
            file_picker_assets: None,
            pause_menu_assets: None,
            chat_log_assets: None,
            post_game_assets: None,
            civ_builder_assets: None,
            hud_assets: None,
            save_game_assets: None,
            game_tools_assets: None,
            scenario_intro_assets: None,
            diplomacy_assets: None,
            scenario_editor_assets: None,
            custom_campaign_assets: None,
            campaign_scenario_assets: None,
            civ_choice_assets: None,
            chat_input_assets: None,
            splash_assets: None,
            editor_subscreens_assets: None,
            campaign_editor_assets: None,
            editor_triggers_assets: None,
            lan_lobby_assets: None,
            won_internet_assets: None,
            won_dialogs_assets: None,
            won_staging_assets: None,
            layers: Vec::new(),
        }
    }

    fn ensure_fonts(&mut self) {
        if !self.fonts_loaded {
            theme::load_runtime_fonts();
            self.fonts_loaded = true;
        }
    }

    /// A screen (re)opened: its widget state starts over, and its big pictures are uploaded before its first frame.
    fn open(&mut self, texts: OpenedTexts) -> Result<(), (ScreenId, String)> {
        self.ensure_fonts();
        let key = texts.layer();
        self.overlay.reset_layer(key);
        self.open_screen(texts)?;
        if let Some(screen) = self.layers.iter().find(|s| s.id().layer() == key) {
            self.overlay.preload(key, screen.preload_images());
        }
        Ok(())
    }

    /// The screen on layer `id`'s.
    fn layer_mut(&mut self, id: ScreenId) -> Option<&mut Screen> {
        self.layers.iter_mut().find(|s| s.id().layer() == id.layer())
    }

    /// `screen` up: in its layer's place, or on top.
    fn install(&mut self, screen: Screen) {
        let key = screen.id().layer();
        match self.layers.iter_mut().find(|s| s.id().layer() == key) {
            Some(slot) => *slot = screen,
            None => self.layers.push(screen),
        }
    }

    /// The layers as `stack` has them (bottom first): the screens not in it close.
    fn arrange(&mut self, stack: &[ScreenId]) {
        let place = |s: &Screen| stack.iter().position(|id| id.layer() == s.id().layer());
        self.layers.retain(|s| place(s).is_some());
        self.layers.sort_by_key(|s| place(s));
    }

    /// The first screen (from the bottom) that `pick` takes.
    fn find_layer<T>(&mut self, pick: impl FnMut(&mut Screen) -> Option<&mut T>) -> Option<&mut T> {
        self.layers.iter_mut().find_map(pick)
    }

    fn open_screen(&mut self, texts: OpenedTexts) -> Result<(), (ScreenId, String)> {
        match texts {
            OpenedTexts::MainMenu(t) => {
                if let Some(Screen::MainMenu(m)) = self.layer_mut(ScreenId::MainMenu) {
                    m.set_texts(t);
                    return Ok(());
                }
                let assets = match self.main_menu_assets.clone() {
                    Some(a) => a,
                    None => {
                        let loaded = main_menu::Assets::load().map_err(|e| (ScreenId::MainMenu, e))?;
                        self.main_menu_assets = Some(loaded.clone());
                        loaded
                    }
                };
                self.install(Screen::MainMenu(main_menu::MainMenu::new(assets, t)));
                Ok(())
            }
            OpenedTexts::SinglePlayer(t) => {
                if let Some(Screen::SinglePlayer(s)) = self.layer_mut(ScreenId::SinglePlayer) {
                    s.set_texts(t);
                    return Ok(());
                }
                let assets = match self.single_player_assets.clone() {
                    Some(a) => a,
                    None => {
                        let loaded = single_player::Assets::load().map_err(|e| (ScreenId::SinglePlayer, e))?;
                        self.single_player_assets = Some(loaded.clone());
                        loaded
                    }
                };
                self.install(Screen::SinglePlayer(single_player::SinglePlayer::new(assets, t)));
                Ok(())
            }
            OpenedTexts::Settings(t) => {
                if let Some(Screen::Settings(s)) = self.layer_mut(ScreenId::Settings) {
                    s.set_texts(*t);
                    return Ok(());
                }
                let assets = match self.settings_assets.clone() {
                    Some(a) => a,
                    None => {
                        let loaded = settings::Assets::load().map_err(|e| (ScreenId::Settings, e))?;
                        self.settings_assets = Some(loaded.clone());
                        loaded
                    }
                };
                self.install(Screen::Settings(Box::new(settings::SettingsScreen::new(assets, *t))));
                Ok(())
            }
            OpenedTexts::RandomMap(snap) => {
                if let Some(Screen::RandomMap(r)) = self.layer_mut(ScreenId::RandomMap) {
                    r.set_snapshot(*snap);
                    return Ok(());
                }
                let assets = match self.random_map_assets.clone() {
                    Some(a) => a,
                    None => {
                        let loaded = random_map::Assets::load().map_err(|e| (ScreenId::RandomMap, e))?;
                        self.random_map_assets = Some(loaded.clone());
                        loaded
                    }
                };
                self.install(Screen::RandomMap(random_map::RandomMap::new(assets, *snap)));
                Ok(())
            }
            OpenedTexts::Campaign(t) => {
                if let Some(Screen::Campaign(c)) = self.layer_mut(ScreenId::Campaign) {
                    c.set_texts(t);
                    return Ok(());
                }
                let assets = match self.campaign_assets.clone() {
                    Some(a) => a,
                    None => {
                        let loaded = campaign::Assets::load().map_err(|e| (ScreenId::Campaign, e))?;
                        self.campaign_assets = Some(loaded.clone());
                        loaded
                    }
                };
                self.install(Screen::Campaign(Box::new(campaign::CampaignPicker::new(assets, t))));
                Ok(())
            }
            OpenedTexts::FilePicker(kind, snap) => {
                let id = match kind {
                    file_picker::FilePickerKind::LoadGame => ScreenId::LoadSave,
                    file_picker::FilePickerKind::Scenario => ScreenId::ScenarioPicker,
                };
                if let Some(Screen::FilePicker(f)) = self.layer_mut(id) {
                    f.set_snapshot(snap);
                    return Ok(());
                }
                let assets = match self.file_picker_assets.clone() {
                    Some(a) => a,
                    None => {
                        let loaded = file_picker::Assets::load().map_err(|e| (id, e))?;
                        self.file_picker_assets = Some(loaded.clone());
                        loaded
                    }
                };
                self.install(Screen::FilePicker(Box::new(file_picker::FilePicker::new(kind, assets, snap))));
                Ok(())
            }
            OpenedTexts::PauseMenu(t) => {
                if let Some(Screen::PauseMenu(p)) = self.layer_mut(ScreenId::PauseMenu) {
                    p.set_texts(t);
                    return Ok(());
                }
                let assets = match self.pause_menu_assets.clone() {
                    Some(a) => a,
                    None => {
                        let loaded = pause_menu::Assets::load().map_err(|e| (ScreenId::PauseMenu, e))?;
                        self.pause_menu_assets = Some(loaded.clone());
                        loaded
                    }
                };
                self.install(Screen::PauseMenu(pause_menu::PauseMenu::new(assets, t)));
                Ok(())
            }
            OpenedTexts::ChatLog(t) => {
                if let Some(Screen::ChatLog(c)) = self.layer_mut(ScreenId::ChatLog) {
                    c.set_texts(t);
                    return Ok(());
                }
                let assets = match self.chat_log_assets.clone() {
                    Some(a) => a,
                    None => {
                        let loaded = chat_log::Assets::load().map_err(|e| (ScreenId::ChatLog, e))?;
                        self.chat_log_assets = Some(loaded.clone());
                        loaded
                    }
                };
                self.install(Screen::ChatLog(chat_log::ChatLogDialog::new(assets, t)));
                Ok(())
            }
            OpenedTexts::PostGame(t) => {
                if let Some(Screen::PostGame(g)) = self.layer_mut(ScreenId::PostGame) {
                    g.set_texts(*t);
                    return Ok(());
                }
                let assets = match self.post_game_assets.clone() {
                    Some(a) => a,
                    None => {
                        let loaded = post_game::Assets::load().map_err(|e| (ScreenId::PostGame, e))?;
                        self.post_game_assets = Some(loaded.clone());
                        loaded
                    }
                };
                self.install(Screen::PostGame(Box::new(post_game::PostGameScreen::new(assets, *t))));
                Ok(())
            }
            OpenedTexts::CivBuilder(snap) => {
                if let Some(Screen::CivBuilder(c)) = self.layer_mut(ScreenId::CivBuilder) {
                    c.set_snapshot(*snap);
                    return Ok(());
                }
                let assets = match self.civ_builder_assets.clone() {
                    Some(a) => a,
                    None => {
                        let loaded = civ_builder::Assets::load().map_err(|e| (ScreenId::CivBuilder, e))?;
                        self.civ_builder_assets = Some(loaded.clone());
                        loaded
                    }
                };
                self.install(Screen::CivBuilder(Box::new(civ_builder::CivBuilderScreen::new(assets, *snap))));
                Ok(())
            }
            OpenedTexts::Hud(snap) => {
                if let Some(Screen::Hud(h)) = self.layer_mut(ScreenId::Hud) {
                    h.set_snapshot(*snap);
                    return Ok(());
                }
                let assets = match self.hud_assets.clone() {
                    Some(a) => a,
                    None => {
                        let loaded = hud::Assets::load().map_err(|e| (ScreenId::Hud, e))?;
                        self.hud_assets = Some(loaded.clone());
                        loaded
                    }
                };
                self.install(Screen::Hud(Box::new(hud::HudScreen::new(assets, *snap))));
                Ok(())
            }
            OpenedTexts::SaveGame(snap) => {
                if let Some(Screen::SaveGame(s)) = self.layer_mut(ScreenId::SaveGame) {
                    s.set_snapshot(snap);
                    return Ok(());
                }
                let assets = match self.save_game_assets.clone() {
                    Some(a) => a,
                    None => {
                        let loaded = save_game::Assets::load().map_err(|e| (ScreenId::SaveGame, e))?;
                        self.save_game_assets = Some(loaded.clone());
                        loaded
                    }
                };
                self.install(Screen::SaveGame(Box::new(save_game::SaveGameDialog::new(assets, snap))));
                Ok(())
            }
            OpenedTexts::GameTools(t) => {
                if let Some(Screen::GameTools(g)) = self.layer_mut(ScreenId::GameTools) {
                    g.set_texts(t);
                    return Ok(());
                }
                let assets = match self.game_tools_assets.clone() {
                    Some(a) => a,
                    None => {
                        let loaded = game_tools::Assets::load().map_err(|e| (ScreenId::GameTools, e))?;
                        self.game_tools_assets = Some(loaded.clone());
                        loaded
                    }
                };
                self.install(Screen::GameTools(game_tools::GameTools::new(assets, t)));
                Ok(())
            }
            OpenedTexts::ScenarioIntro(snap) => {
                if let Some(Screen::ScenarioIntro(s)) = self.layer_mut(ScreenId::ScenarioIntro) {
                    s.set_snapshot(snap);
                    return Ok(());
                }
                let assets = match self.scenario_intro_assets.clone() {
                    Some(a) => a,
                    None => {
                        let loaded = scenario_intro::Assets::load().map_err(|e| (ScreenId::ScenarioIntro, e))?;
                        self.scenario_intro_assets = Some(loaded.clone());
                        loaded
                    }
                };
                self.install(Screen::ScenarioIntro(Box::new(scenario_intro::ScenarioIntroDialog::new(assets, snap))));
                Ok(())
            }
            OpenedTexts::Diplomacy(snap) => {
                if let Some(Screen::Diplomacy(d)) = self.layer_mut(ScreenId::Diplomacy) {
                    d.set_snapshot(*snap);
                    return Ok(());
                }
                let assets = match self.diplomacy_assets.clone() {
                    Some(a) => a,
                    None => {
                        let loaded = diplomacy::Assets::load().map_err(|e| (ScreenId::Diplomacy, e))?;
                        self.diplomacy_assets = Some(loaded.clone());
                        loaded
                    }
                };
                self.install(Screen::Diplomacy(Box::new(diplomacy::DiplomacyDialog::new(assets, *snap))));
                Ok(())
            }
            OpenedTexts::ScenarioEditor(snap) => {
                if let Some(Screen::ScenarioEditor(se)) = self.layer_mut(ScreenId::ScenarioEditor) {
                    se.set_snapshot(*snap);
                    return Ok(());
                }
                let assets = match self.scenario_editor_assets.clone() {
                    Some(a) => a,
                    None => {
                        let loaded = scenario_editor::Assets::load().map_err(|e| (ScreenId::ScenarioEditor, e))?;
                        self.scenario_editor_assets = Some(loaded.clone());
                        loaded
                    }
                };
                self.install(Screen::ScenarioEditor(Box::new(scenario_editor::ScenarioEditorScreen::new(
                    assets, *snap,
                ))));
                Ok(())
            }
            OpenedTexts::CustomCampaign(snap) => {
                if let Some(Screen::CustomCampaign(c)) = self.layer_mut(ScreenId::CustomCampaign) {
                    c.set_snapshot(snap);
                    return Ok(());
                }
                let assets = match self.custom_campaign_assets.clone() {
                    Some(a) => a,
                    None => {
                        let loaded = custom_campaign::Assets::load().map_err(|e| (ScreenId::CustomCampaign, e))?;
                        self.custom_campaign_assets = Some(loaded.clone());
                        loaded
                    }
                };
                self.install(Screen::CustomCampaign(Box::new(custom_campaign::CustomCampaignDialog::new(
                    assets, snap,
                ))));
                Ok(())
            }
            OpenedTexts::CampaignScenario(snap) => {
                if let Some(Screen::CampaignScenario(c)) = self.layer_mut(ScreenId::CampaignScenario) {
                    c.set_snapshot(*snap);
                    return Ok(());
                }
                let assets = match self.campaign_scenario_assets.clone() {
                    Some(a) => a,
                    None => {
                        let loaded = campaign_scenario::Assets::load().map_err(|e| (ScreenId::CampaignScenario, e))?;
                        self.campaign_scenario_assets = Some(loaded.clone());
                        loaded
                    }
                };
                self.install(Screen::CampaignScenario(Box::new(campaign_scenario::CampaignScenarioScreen::new(
                    assets, *snap,
                ))));
                Ok(())
            }
            OpenedTexts::CivChoice(snap) => {
                if let Some(Screen::CivChoice(c)) = self.layer_mut(ScreenId::CivChoice) {
                    c.set_snapshot(snap);
                    return Ok(());
                }
                let assets = match self.civ_choice_assets.clone() {
                    Some(a) => a,
                    None => {
                        let loaded = civ_choice::Assets::load().map_err(|e| (ScreenId::CivChoice, e))?;
                        self.civ_choice_assets = Some(loaded.clone());
                        loaded
                    }
                };
                self.install(Screen::CivChoice(Box::new(civ_choice::CivChoiceScreen::new(assets, snap))));
                Ok(())
            }
            OpenedTexts::ChatInput(snap) => {
                if let Some(Screen::ChatInput(c)) = self.layer_mut(ScreenId::ChatInput) {
                    c.set_snapshot(snap);
                    return Ok(());
                }
                let assets = match self.chat_input_assets.clone() {
                    Some(a) => a,
                    None => {
                        let loaded = chat_input::Assets::load().map_err(|e| (ScreenId::ChatInput, e))?;
                        self.chat_input_assets = Some(loaded.clone());
                        loaded
                    }
                };
                self.install(Screen::ChatInput(Box::new(chat_input::ChatInputDialog::new(assets, snap))));
                Ok(())
            }
            OpenedTexts::Splash(snap) => {
                if let Some(Screen::Splash(s)) = self.layer_mut(ScreenId::Splash) {
                    s.set_snapshot(snap);
                    return Ok(());
                }
                let assets = match self.splash_assets.clone() {
                    Some(a) => a,
                    None => {
                        let loaded = splash::Assets::load().map_err(|e| (ScreenId::Splash, e))?;
                        self.splash_assets = Some(loaded.clone());
                        loaded
                    }
                };
                self.install(Screen::Splash(Box::new(splash::SplashScreen::new(assets, snap))));
                Ok(())
            }
            OpenedTexts::EditorSubscreens(snap) => {
                if let Some(Screen::EditorSubscreens(e)) = self.layer_mut(ScreenId::EditorSubscreens) {
                    e.set_snapshot(*snap);
                    return Ok(());
                }
                let assets = match self.editor_subscreens_assets.clone() {
                    Some(a) => a,
                    None => {
                        let loaded = editor_subscreens::Assets::load().map_err(|e| (ScreenId::EditorSubscreens, e))?;
                        self.editor_subscreens_assets = Some(loaded.clone());
                        loaded
                    }
                };
                self.install(Screen::EditorSubscreens(Box::new(editor_subscreens::EditorSubscreensScreen::new(
                    assets, *snap,
                ))));
                Ok(())
            }
            OpenedTexts::CampaignEditor(snap) => {
                if let Some(Screen::CampaignEditor(c)) = self.layer_mut(ScreenId::CampaignEditor) {
                    c.set_snapshot(*snap);
                    return Ok(());
                }
                let assets = match self.campaign_editor_assets.clone() {
                    Some(a) => a,
                    None => {
                        let loaded = campaign_editor::Assets::load().map_err(|e| (ScreenId::CampaignEditor, e))?;
                        self.campaign_editor_assets = Some(loaded.clone());
                        loaded
                    }
                };
                self.install(Screen::CampaignEditor(Box::new(campaign_editor::CampaignEditorScreen::new(
                    assets, *snap,
                ))));
                Ok(())
            }
            OpenedTexts::EditorTriggers(snap) => {
                if let Some(Screen::EditorTriggers(et)) = self.layer_mut(ScreenId::EditorTriggers) {
                    et.set_snapshot(*snap);
                    return Ok(());
                }
                let assets = match self.editor_triggers_assets.clone() {
                    Some(a) => a,
                    None => {
                        let loaded = editor_triggers::Assets::load().map_err(|e| (ScreenId::EditorTriggers, e))?;
                        self.editor_triggers_assets = Some(loaded.clone());
                        loaded
                    }
                };
                self.install(Screen::EditorTriggers(Box::new(editor_triggers::EditorTriggersScreen::new(
                    assets, *snap,
                ))));
                Ok(())
            }
            OpenedTexts::LanLobby(snap) => {
                if let Some(Screen::LanLobby(l)) = self.layer_mut(ScreenId::LanLobby) {
                    l.set_snapshot(*snap);
                    return Ok(());
                }
                let assets = match self.lan_lobby_assets.clone() {
                    Some(a) => a,
                    None => {
                        let loaded = lan_lobby::Assets::load().map_err(|e| (ScreenId::LanLobby, e))?;
                        self.lan_lobby_assets = Some(loaded.clone());
                        loaded
                    }
                };
                self.install(Screen::LanLobby(Box::new(lan_lobby::LanLobbyScreen::new(assets, *snap))));
                Ok(())
            }
            OpenedTexts::WonInternet(snap) => {
                if let Some(Screen::WonInternet(w)) = self.layer_mut(ScreenId::WonInternet) {
                    w.set_snapshot(*snap);
                    return Ok(());
                }
                let assets = match self.won_internet_assets.clone() {
                    Some(a) => a,
                    None => {
                        let loaded = won_internet::Assets::load().map_err(|e| (ScreenId::WonInternet, e))?;
                        self.won_internet_assets = Some(loaded.clone());
                        loaded
                    }
                };
                self.install(Screen::WonInternet(Box::new(won_internet::WonRootScreen::new(assets, *snap))));
                Ok(())
            }
            OpenedTexts::WonDialogs(snap) => {
                if let Some(Screen::WonDialogs(w)) = self.layer_mut(ScreenId::WonDialogs) {
                    w.set_snapshot(*snap);
                    return Ok(());
                }
                let assets = match self.won_dialogs_assets.clone() {
                    Some(a) => a,
                    None => {
                        let loaded = won_dialogs::Assets::load().map_err(|e| (ScreenId::WonDialogs, e))?;
                        self.won_dialogs_assets = Some(loaded.clone());
                        loaded
                    }
                };
                self.install(Screen::WonDialogs(Box::new(won_dialogs::WonDialogsScreen::from_snapshot(assets, *snap))));
                Ok(())
            }
            OpenedTexts::WonStaging(snap) => {
                if let Some(Screen::WonStaging(w)) = self.layer_mut(ScreenId::WonStaging) {
                    w.set_snapshot(*snap);
                    return Ok(());
                }
                let assets = match self.won_staging_assets.clone() {
                    Some(a) => a,
                    None => {
                        let loaded = won_staging::Assets::load().map_err(|e| (ScreenId::WonStaging, e))?;
                        self.won_staging_assets = Some(loaded.clone());
                        loaded
                    }
                };
                self.install(Screen::WonStaging(Box::new(won_staging::WonStagingScreen::new(assets, *snap))));
                Ok(())
            }
        }
    }
}

thread_local! {
    static RUNTIME: RefCell<Option<Runtime>> = const { RefCell::new(None) };
}

#[cfg(not(test))]
fn ui_manager() -> Cpp {
    crate::gamecpp::globals::get!(gUIManager) as Cpp
}

#[cfg(not(test))]
/// The top form and its id (0 when there is none).
fn top_form() -> (Cpp, u32) {
    let manager = ui_manager();
    if manager.is_null() {
        return (std::ptr::null_mut(), 0);
    }
    let form = direct::manager_call(manager, EeUiManagerCall::CurrentForm, 0, 0, 0) as Cpp;
    if form.is_null() {
        return (form, 0);
    }
    (form, direct::form_call(form, EeUiFormCall::FormId, 0, 0) as u32)
}

/// The UI thread, before each window event: the iced screens up (and the forms the toolkit draws), each new one's
/// texts, each other one's refreshes, and the screen actions the top screen sent.
#[cfg(not(test))]
pub fn pump_begin() {
    if let Some(copied) = mailbox(|m| m.clipboard_out.take()) {
        ee_base::plat_sdl::exports::set_clipboard_text(&copied);
    }
    let (stack, toolkit_drawn) = iced_stack();
    // all forms at once, to their final state (the graphics thread reads them while the toolkit draws)
    let ids: Vec<ScreenId> = stack.iter().map(|&(screen, _)| screen).collect();
    // (the editor's sub-dialogs only while up: on the editing tabs the editor's form is the main shell's or the
    // toolkit's)
    let drawn =
        ALL_SCREENS.into_iter().filter(|s| s.is_enabled() && (*s != ScreenId::EditorSubscreens || ids.contains(s)));
    ee_ui::iced_forms::replace(iced_drawn_forms(drawn, &toolkit_drawn));
    // the fixture's iclick / itype name the screen's form: a lobby screen stands in for the lobby's own window (its
    // stack entry carries the toolkit's form under the lobby), so it names its own
    let top_form = stack.last().map_or(0, |&(screen, form)| {
        if won::is_lobby_screen(screen) {
            screen.toolkit_form().unwrap_or(lan_lobby::FORM_LAN_LOBBY)
        } else {
            form_id_of(form)
        }
    });
    let was = mailbox(|m| m.stack.clone());
    let mut opened = Vec::new();
    for &(screen, form) in &stack {
        if was.contains(&screen) {
            poll_screen(screen, form);
        } else {
            opened.push(read_opened(screen, form));
        }
    }
    let top_changed = was.last() != ids.last();
    let redraw = !opened.is_empty() || ids.len() < was.len();
    mailbox(|m| {
        if top_changed {
            // the input and the actions were the old top screen's
            m.events.clear();
            m.outbox.clear();
            m.probed.clear();
            m.hud_hit_rects.clear();
            m.hud_mouse_captured = false;
            m.text_focused = false;
            m.focusable_bounds.clear();
        }
        if !ids.contains(&ScreenId::Hud) && was.contains(&ScreenId::Hud) {
            m.hud_box_visuals = HudBoxVisuals::default();
            m.hud_icon_bar = hud::UnitIconBarSnapshot::default();
        }
        if ids.is_empty() {
            m.sound_cache.clear();
        }
        for texts in &opened {
            m.remember_opened(texts);
        }
        m.opened.extend(opened);
        m.stack = ids;
        m.top_form = top_form;
    });
    if redraw {
        // the menus' frames are drawn when the toolkit has something to redraw: one frame drawn before this pump
        // published the new screens would be the last for a while, without them
        let manager = ui_manager();
        if !manager.is_null() {
            direct::manager_call(manager, EeUiManagerCall::RedrawAll, 0, 0, 0);
        }
    }
    let Some(&sender) = stack.last() else { return };
    dispatch_actions(sender);
}

/// The toolkit forms iced draws: those of the `enabled` screens (see [`ScreenId::toolkit_form`]), but not the ones the
/// toolkit must draw (`toolkit_drawn`: under a toolkit form).
fn iced_drawn_forms(enabled: impl IntoIterator<Item = ScreenId>, toolkit_drawn: &[u32]) -> BTreeSet<u32> {
    enabled.into_iter().filter_map(ScreenId::toolkit_form).filter(|id| !toolkit_drawn.contains(id)).collect()
}

/// The toolkit id of `form` (0 for none).
#[cfg(not(test))]
fn form_id_of(form: Cpp) -> u32 {
    if form.is_null() {
        return 0;
    }
    direct::form_call(form, EeUiFormCall::FormId, 0, 0) as u32
}

/// The iced screens up, bottom first, each with its toolkit form: the lobbies (not toolkit forms) alone, else the
/// run of visible forms at the top of the toolkit's stack whose screens iced draws. An iced form under a toolkit
/// form is drawn by the toolkit (iced draws after the toolkit, so it cannot draw under it): their ids come second.
#[cfg(not(test))]
fn iced_stack() -> (Vec<(ScreenId, Cpp)>, Vec<u32>) {
    if let Some(lobby) = won::lobby_screens() {
        // the WON lobby is up: its iced screens (base + optional WonDialogs), or none (its own windows)
        let (top, _) = top_form();
        return (lobby.into_iter().map(|screen| (screen, top)).collect(), Vec::new());
    }
    let manager = ui_manager();
    if manager.is_null() {
        return (Vec::new(), Vec::new());
    }
    let count = direct::manager_call(manager, EeUiManagerCall::FormCount, 0, 0, 0).max(0);
    let visible: Vec<(u32, Cpp)> = (0..count)
        .filter_map(|i| {
            let form = direct::manager_call(manager, EeUiManagerCall::StackedForm, i, 0, 0) as Cpp;
            let shown = !form.is_null()
                && direct::manager_call(manager, EeUiManagerCall::IsFormVisible, form as isize, 0, 0) != 0;
            shown.then(|| (direct::form_call(form, EeUiFormCall::FormId, 0, 0) as u32, form))
        })
        .collect();
    let split = split_stack(&visible, |&(id, form)| screen_for(id, form));
    (
        split.iced.into_iter().map(|(screen, (_, form))| (screen, form)).collect(),
        split.toolkit_drawn.into_iter().map(|(id, _)| id).collect(),
    )
}

/// The iced screen of the visible toolkit form `id` (`form`), if iced draws it: the scenario editor's form is one
/// of three screens (its triggers tab, its sub-dialogs, its main shell).
#[cfg(not(test))]
fn screen_for(id: u32, form: Cpp) -> Option<ScreenId> {
    if id == FORM_SCENARIO_EDITOR {
        let triggers_tab = ScreenId::EditorTriggers.is_enabled() && is_editor_triggers_tab_active(form);
        let tab = scenario_editor::ScenarioEditorHost::active_tab_index(&mut LiveScenarioEditorHost(form));
        return editor_screen(
            triggers_tab,
            ScreenId::EditorSubscreens.is_enabled() && editor_subscreens::is_subscreen_tab(tab),
            ScreenId::ScenarioEditor.is_enabled(),
        );
    }
    ScreenId::from_form(id).filter(|s| s.is_enabled())
}

/// The scenario editor's screen: the triggers dialog on the triggers tab, the sub-dialogs on a tab that covers the
/// game view (map, players, instructions: `sub_dialog_tab`), else the main shell, if each is on (`None`: the
/// toolkit draws the editor). The sub-dialogs never cover a tab that edits the map (terrain, units: they took its
/// clicks).
const fn editor_screen(triggers_tab: bool, sub_dialog_tab: bool, main_shell: bool) -> Option<ScreenId> {
    if triggers_tab {
        Some(ScreenId::EditorTriggers)
    } else if sub_dialog_tab {
        Some(ScreenId::EditorSubscreens)
    } else if main_shell {
        Some(ScreenId::ScenarioEditor)
    } else {
        None
    }
}

/// The visible toolkit forms split: the iced layers and the forms the toolkit draws although their screens are iced.
struct StackSplit<T> {
    /// the iced screens, bottom first, with their forms
    iced: Vec<(ScreenId, T)>,
    /// forms under a toolkit form
    toolkit_drawn: Vec<T>,
}

/// Splits `visible` (the toolkit's visible forms, bottom first) by `screen_of` (a form's iced screen, if any): the
/// iced layers are the run of forms at the top that have one (a screen whose layer is already up, the civilization
/// builder's dialogs over its main form, is one layer: the top-most form names it); the forms with an iced screen
/// under a form without one are the toolkit's to draw.
fn split_stack<T: Copy>(visible: &[T], screen_of: impl Fn(&T) -> Option<ScreenId>) -> StackSplit<T> {
    let mut iced: Vec<(ScreenId, T)> = Vec::new();
    let mut toolkit_drawn = Vec::new();
    let mut under_toolkit = false;
    for form in visible.iter().rev() {
        match screen_of(form) {
            None => under_toolkit = true,
            Some(_) if under_toolkit => toolkit_drawn.push(*form),
            Some(screen) => {
                if !iced.iter().any(|(s, _)| s.layer() == screen.layer()) {
                    iced.push((screen, *form));
                }
            }
        }
    }
    iced.reverse();
    toolkit_drawn.reverse();
    StackSplit { iced, toolkit_drawn }
}

/// The texts (or snapshot) of `screen` as it opens, read from its toolkit form `form`.
#[cfg(not(test))]
fn read_opened(screen: ScreenId, form: Cpp) -> OpenedTexts {
    let mut host = crate::screens::menus_ffi::Form(form, std::ptr::null_mut());
    match screen {
        ScreenId::MainMenu => OpenedTexts::MainMenu(main_menu::Texts::read(&mut host)),
        ScreenId::SinglePlayer => OpenedTexts::SinglePlayer(single_player::Texts::read(&mut host)),
        ScreenId::Settings => OpenedTexts::Settings(Box::new(settings::Texts::read(
            &mut host,
            crate::screens::settings_form_ffi::is_in_game(),
        ))),
        ScreenId::RandomMap => {
            let snap = read_random_map_snapshot(&mut host);
            OpenedTexts::RandomMap(Box::new(snap))
        }
        ScreenId::Campaign => OpenedTexts::Campaign(campaign::Texts::read(&mut host)),
        ScreenId::LoadSave => {
            let snap = file_picker::Snapshot::read(&mut host, file_picker::FilePickerKind::LoadGame);
            OpenedTexts::FilePicker(file_picker::FilePickerKind::LoadGame, snap)
        }
        ScreenId::ScenarioPicker => {
            let snap = file_picker::Snapshot::read(&mut host, file_picker::FilePickerKind::Scenario);
            OpenedTexts::FilePicker(file_picker::FilePickerKind::Scenario, snap)
        }
        ScreenId::PauseMenu => OpenedTexts::PauseMenu(pause_menu::Texts::read(&mut host)),
        ScreenId::ChatLog => OpenedTexts::ChatLog(chat_log::Texts::read(&mut host)),
        ScreenId::PostGame => OpenedTexts::PostGame(Box::new(post_game::Texts::read(&mut host))),
        ScreenId::CivBuilder | ScreenId::CivName | ScreenId::CivSave | ScreenId::CivLoad => {
            let snap = read_civ_builder_snapshot(form_id_of(form));
            OpenedTexts::CivBuilder(Box::new(snap))
        }
        ScreenId::Hud => {
            let snap = read_hud_snapshot(form);
            OpenedTexts::Hud(Box::new(snap))
        }
        ScreenId::SaveGame => {
            let snap = save_game::Snapshot::read(&mut host);
            OpenedTexts::SaveGame(snap)
        }
        ScreenId::GameTools => OpenedTexts::GameTools(game_tools::Texts::read(&mut host)),
        ScreenId::ScenarioIntro => OpenedTexts::ScenarioIntro(scenario_intro::Snapshot::read(&mut host)),
        ScreenId::Diplomacy => {
            let snap = diplomacy::Snapshot::read(&mut host);
            OpenedTexts::Diplomacy(Box::new(snap))
        }
        ScreenId::ScenarioEditor => {
            let snap = read_scenario_editor_snapshot(form);
            OpenedTexts::ScenarioEditor(Box::new(snap))
        }
        ScreenId::CustomCampaign => {
            let snap = custom_campaign::Snapshot::read(&mut host);
            OpenedTexts::CustomCampaign(snap)
        }
        ScreenId::CampaignScenario => {
            let snap = campaign_scenario::Snapshot::read(&mut host);
            OpenedTexts::CampaignScenario(Box::new(snap))
        }
        ScreenId::CivChoice => {
            let snap = read_civ_choice_snapshot(form);
            OpenedTexts::CivChoice(snap)
        }
        ScreenId::ChatInput => OpenedTexts::ChatInput(chat_input::Snapshot::read(&mut host)),
        ScreenId::Splash => {
            let snap = read_splash_snapshot(form);
            OpenedTexts::Splash(snap)
        }
        ScreenId::EditorSubscreens => {
            let snap = read_editor_subscreens_snapshot(form);
            OpenedTexts::EditorSubscreens(Box::new(snap))
        }
        ScreenId::CampaignEditor => {
            let snap = read_campaign_editor_snapshot(form);
            OpenedTexts::CampaignEditor(Box::new(snap))
        }
        ScreenId::EditorTriggers => {
            let snap = read_editor_triggers_snapshot(form);
            OpenedTexts::EditorTriggers(Box::new(snap))
        }
        ScreenId::LanLobby => {
            let snap = won::read_lan_lobby_snapshot();
            OpenedTexts::LanLobby(Box::new(snap))
        }
        ScreenId::WonInternet => {
            let snap = won::read_won_internet_snapshot();
            OpenedTexts::WonInternet(Box::new(snap))
        }
        ScreenId::WonDialogs => {
            let snap = won::read_won_dialogs_snapshot().unwrap_or_default();
            OpenedTexts::WonDialogs(Box::new(snap))
        }
        ScreenId::WonStaging => {
            let snap = won::read_won_staging_snapshot();
            OpenedTexts::WonStaging(Box::new(snap))
        }
    }
}

/// A screen that stays up: its live state read again, handed to the graphics thread when it changed.
#[cfg(not(test))]
fn poll_screen(screen: ScreenId, form: Cpp) {
    if screen == ScreenId::RandomMap {
        let mut host = crate::screens::menus_ffi::Form(form, std::ptr::null_mut());
        let snap = read_random_map_snapshot(&mut host);
        mailbox(|m| {
            if m.last_random_map.as_ref() != Some(&snap) {
                m.last_random_map = Some(snap.clone());
                m.updated_random_map = Some(Box::new(snap));
            }
        });
    } else if matches!(screen, ScreenId::LoadSave | ScreenId::ScenarioPicker) {
        let kind = match screen {
            ScreenId::LoadSave => file_picker::FilePickerKind::LoadGame,
            _ => file_picker::FilePickerKind::Scenario,
        };
        let mut host = crate::screens::menus_ffi::Form(form, std::ptr::null_mut());
        let snap = file_picker::Snapshot::read(&mut host, kind);
        mailbox(|m| {
            if m.last_file_picker.as_ref() != Some(&snap) {
                m.last_file_picker = Some(snap.clone());
                m.updated_file_picker = Some(snap);
            }
        });
    } else if screen.is_civ_builder() {
        let snap = read_civ_builder_snapshot(form_id_of(form));
        mailbox(|m| {
            if m.last_civ_builder.as_ref() != Some(&snap) {
                m.last_civ_builder = Some(snap.clone());
                m.updated_civ_builder = Some(Box::new(snap));
            }
        });
    } else if screen == ScreenId::Hud {
        let snap = read_hud_snapshot(form);
        mailbox(|m| {
            if m.last_hud.as_ref() != Some(&snap) {
                m.last_hud = Some(snap.clone());
                m.updated_hud = Some(Box::new(snap));
            }
        });
    } else if screen == ScreenId::SaveGame {
        let mut host = crate::screens::menus_ffi::Form(form, std::ptr::null_mut());
        let snap = save_game::Snapshot::read(&mut host);
        mailbox(|m| {
            if m.last_save_game.as_ref() != Some(&snap) {
                m.last_save_game = Some(snap.clone());
                m.updated_save_game = Some(snap);
            }
        });
    } else if screen == ScreenId::Diplomacy {
        let mut host = crate::screens::menus_ffi::Form(form, std::ptr::null_mut());
        let snap = diplomacy::Snapshot::read(&mut host);
        mailbox(|m| {
            if m.last_diplomacy.as_ref() != Some(&snap) {
                m.last_diplomacy = Some(snap.clone());
                m.updated_diplomacy = Some(Box::new(snap));
            }
        });
    } else if screen == ScreenId::ScenarioEditor {
        let snap = read_scenario_editor_snapshot(form);
        mailbox(|m| {
            if m.last_scenario_editor.as_ref() != Some(&snap) {
                m.last_scenario_editor = Some(snap.clone());
                m.updated_scenario_editor = Some(Box::new(snap));
            }
        });
    } else if screen == ScreenId::CustomCampaign {
        let mut host = crate::screens::menus_ffi::Form(form, std::ptr::null_mut());
        let snap = custom_campaign::Snapshot::read(&mut host);
        mailbox(|m| {
            if m.last_custom_campaign.as_ref() != Some(&snap) {
                m.last_custom_campaign = Some(snap.clone());
                m.updated_custom_campaign = Some(snap);
            }
        });
    } else if screen == ScreenId::CampaignScenario {
        let mut host = crate::screens::menus_ffi::Form(form, std::ptr::null_mut());
        let snap = campaign_scenario::Snapshot::read(&mut host);
        mailbox(|m| {
            if m.last_campaign_scenario.as_ref() != Some(&snap) {
                m.last_campaign_scenario = Some(snap.clone());
                m.updated_campaign_scenario = Some(Box::new(snap));
            }
        });
    } else if screen == ScreenId::CivChoice {
        let snap = read_civ_choice_snapshot(form);
        mailbox(|m| {
            if m.last_civ_choice.as_ref() != Some(&snap) {
                m.last_civ_choice = Some(snap.clone());
                m.updated_civ_choice = Some(snap);
            }
        });
    } else if screen == ScreenId::Splash {
        let snap = read_splash_snapshot(form);
        mailbox(|m| {
            if m.last_splash.as_ref() != Some(&snap) {
                m.last_splash = Some(snap.clone());
                m.updated_splash = Some(snap);
            }
        });
    } else if screen == ScreenId::EditorSubscreens {
        let snap = read_editor_subscreens_snapshot(form);
        mailbox(|m| {
            if m.last_editor_subscreens.as_ref() != Some(&snap) {
                m.last_editor_subscreens = Some(snap.clone());
                m.updated_editor_subscreens = Some(Box::new(snap));
            }
        });
    } else if screen == ScreenId::CampaignEditor {
        let snap = read_campaign_editor_snapshot(form);
        mailbox(|m| {
            if m.last_campaign_editor.as_ref() != Some(&snap) {
                m.last_campaign_editor = Some(snap.clone());
                m.updated_campaign_editor = Some(Box::new(snap));
            }
        });
    } else if screen == ScreenId::EditorTriggers {
        let snap = read_editor_triggers_snapshot(form);
        mailbox(|m| {
            if m.last_editor_triggers.as_ref() != Some(&snap) {
                m.last_editor_triggers = Some(snap.clone());
                m.updated_editor_triggers = Some(Box::new(snap));
            }
        });
    } else if screen == ScreenId::LanLobby {
        let snap = won::read_lan_lobby_snapshot();
        mailbox(|m| {
            if m.last_lan_lobby.as_ref() != Some(&snap) {
                m.last_lan_lobby = Some(snap.clone());
                m.updated_lan_lobby = Some(Box::new(snap));
            }
        });
    } else if screen == ScreenId::WonInternet {
        let snap = won::read_won_internet_snapshot();
        mailbox(|m| {
            if m.last_won_internet.as_ref() != Some(&snap) {
                m.last_won_internet = Some(snap.clone());
                m.updated_won_internet = Some(Box::new(snap));
            }
        });
    } else if screen == ScreenId::WonDialogs {
        if let Some(snap) = won::read_won_dialogs_snapshot() {
            mailbox(|m| {
                if m.last_won_dialogs.as_ref() != Some(&snap) {
                    m.last_won_dialogs = Some(snap.clone());
                    m.updated_won_dialogs = Some(Box::new(snap));
                }
            });
        }
    } else if screen == ScreenId::WonStaging {
        let snap = won::read_won_staging_snapshot();
        mailbox(|m| {
            if m.last_won_staging.as_ref() != Some(&snap) {
                m.last_won_staging = Some(snap.clone());
                m.updated_won_staging = Some(Box::new(snap));
            }
        });
    }
}

/// The top screen's actions (`sender`: the screen and its form as the pump found them), each run as the toolkit runs
/// its own events: under the UI's lock, on the sender's form. An action that changes the top screen (it closed the
/// form, opened another) ends the batch: the actions after it were meant for a form that may be gone.
#[cfg(not(test))]
fn dispatch_actions(sender: (ScreenId, Cpp)) {
    let actions = mailbox(|m| std::mem::take(&mut m.outbox));
    let manager = ui_manager();
    let (_, form) = sender;
    let dropped = run_batch(
        actions,
        sender,
        || iced_stack().0.last().copied(),
        |action| {
            if let ScreenAction::PlaySound(path) = action {
                mailbox(|m| {
                    m.sound_cache.play_ui_sound(path);
                });
                return;
            }
            if action.plays_click_sound() {
                mailbox(|m| {
                    m.sound_cache.play_button_click_sound();
                });
            }
            // the lobby's actions may run its modal loops (a confirmation, the join's wait): not under the UI's lock
            let action = match action {
                ScreenAction::LanLobby(act) => return won::dispatch_lan_lobby_action(act),
                ScreenAction::WonInternet(act) => return won::dispatch_won_internet_action(act),
                ScreenAction::WonDialogs(act) => return won::dispatch_won_dialogs_action(act),
                ScreenAction::WonStaging(act) => return won::dispatch_won_staging_action(act),
                other => other,
            };
            let _lock = UiLock::take(manager);
            run_action(form, action);
        },
    );
    if dropped > 0 {
        debug_out(&format!(
            "iced: {dropped} action(s) of the {} dropped: an action before them changed the screen\n",
            sender.0.name()
        ));
    }
}

/// Runs `actions` in order while the top screen is still `sender` (`top`: the top screen now, read again before every
/// action but the first); returns how many were dropped when one changed it.
fn run_batch<A, K: PartialEq>(
    actions: Vec<A>,
    sender: K,
    mut top: impl FnMut() -> Option<K>,
    mut run: impl FnMut(A),
) -> usize {
    let total = actions.len();
    for (done, action) in actions.into_iter().enumerate() {
        if done > 0 && top().as_ref() != Some(&sender) {
            return total - done;
        }
        run(action);
    }
    0
}

/// The UI's lock (the manager's `LockForCopy`), held while a screen action runs as the toolkit holds it around its
/// own events (`UpdateUI`); released when dropped, also when the action unwinds.
#[cfg(not(test))]
struct UiLock(Cpp);

#[cfg(not(test))]
impl UiLock {
    fn take(manager: Cpp) -> Self {
        direct::manager_call(manager, EeUiManagerCall::LockForCopy, 0, 0, 0);
        UiLock(manager)
    }
}

#[cfg(not(test))]
impl Drop for UiLock {
    fn drop(&mut self) {
        direct::manager_call(self.0, EeUiManagerCall::LockForCopy, 1, 0, 0);
    }
}

/// One screen action on `form` (the UI's lock held).
#[cfg(not(test))]
fn run_action(form: Cpp, action: ScreenAction) {
    match action {
        ScreenAction::Event(event) => {
            let mut host = crate::screens::menus_ffi::Form(form, std::ptr::null_mut());
            crate::screens::menus::dispatch(&mut host, &crate::screens::menus_ffi::MENUS, event);
        }
        ScreenAction::SetEditText { control, text } => {
            use crate::screens::menus::MenuHost;
            let mut host = crate::screens::menus_ffi::Form(form, std::ptr::null_mut());
            host.set_edit_text(control, text.as_bytes());
        }
        ScreenAction::Settings(act) => {
            use crate::screens::settings_form::{SettingsHost, EE_SCREENS_GAME_MASTER_VOLUME};
            let mut host = crate::screens::menus_ffi::Form(form, std::ptr::null_mut());
            match act {
                settings::Action::Event(event) => {
                    crate::screens::settings_form_ffi::dispatch(&mut host, event);
                }
                settings::Action::SetCheckbox { control, checked } => host.set_checkbox(control, checked),
                settings::Action::CheckRadio { control } => host.check_radio(control),
                settings::Action::SetRange { control, value } => host.set_range(control, value),
                settings::Action::ComboSelect { control, line } => host.combo_select(control, line),
                settings::Action::SetSoundVolume(v) => {
                    let vol = v as u32 as f32 * 0.01f32;
                    host.call_with(EE_SCREENS_GAME_MASTER_VOLUME, vol.to_bits(), 0);
                }
            }
        }
        ScreenAction::LobbyEvent { control, event } => {
            let entity = direct::form_call(form, EeUiFormCall::ControlById, control as isize, 0) as Cpp;
            let mut host = crate::screens::menus_ffi::Form(form, entity);
            crate::screens::lobby_form_ffi::dispatch(&mut host, event);
        }
        ScreenAction::LobbyCombo { control, selection, event } => {
            let entity = direct::form_call(form, EeUiFormCall::ControlById, control as isize, 0) as Cpp;
            let mut host = crate::screens::menus_ffi::Form(form, entity);
            host.op(crate::screens::lobby_form::EE_SCREENS_OP_LE_TYPE_SELECT, control, 1, selection, 0);
            crate::screens::lobby_form_ffi::dispatch(&mut host, event);
        }
        ScreenAction::LobbyCheckbox { control, checked, event } => {
            let entity = direct::form_call(form, EeUiFormCall::ControlById, control as isize, 0) as Cpp;
            let mut host = crate::screens::menus_ffi::Form(form, entity);
            host.op(crate::screens::settings_form::EE_SCREENS_OP_SET_CHECKBOX, control, checked as u32, 0, 0);
            crate::screens::lobby_form_ffi::dispatch(&mut host, event);
        }
        ScreenAction::SaveLoadEvent(event) => {
            let mut host = crate::screens::menus_ffi::Form(form, std::ptr::null_mut());
            crate::screens::save_load_ffi::dispatch(&mut host, event);
        }
        ScreenAction::ListSelect { form: form_id, control, line } => {
            let mut host = crate::screens::menus_ffi::Form(form, std::ptr::null_mut());
            host.op(file_picker::OP_FORM_LIST_SELECT, form_id, control, line, 0);
        }
        ScreenAction::PauseMenuEvent(event) => {
            let mut host = crate::screens::menus_ffi::Form(form, std::ptr::null_mut());
            crate::screens::main_game_options_ffi::dispatch(&mut host, event);
        }
        ScreenAction::ChatEvent(event) => {
            let mut host = crate::screens::menus_ffi::Form(form, std::ptr::null_mut());
            crate::screens::chat_ffi::dispatch(&mut host, event);
        }
        ScreenAction::PostGameEvent(event) => {
            let mut host = crate::screens::menus_ffi::Form(form, std::ptr::null_mut());
            crate::screens::post_game_ffi::dispatch(&mut host, event);
        }
        ScreenAction::CivBuilder(act) => dispatch_civ_builder_action(form, act),
        ScreenAction::Hud(act) => dispatch_hud_action(form, act),
        ScreenAction::ScenarioIntroEvent(event) => {
            let mut host = crate::screens::menus_ffi::Form(form, std::ptr::null_mut());
            crate::screens::scenario_screens_ffi::dispatch(&mut host, event);
        }
        ScreenAction::Diplomacy(act) => match act {
            diplomacy::Action::ToggleCheckbox { control, checked, event } => {
                let entity = direct::form_call(form, EeUiFormCall::ControlById, control as isize, 0) as Cpp;
                let mut host = crate::screens::menus_ffi::Form(form, entity);
                host.op(crate::screens::settings_form::EE_SCREENS_OP_SET_CHECKBOX, control, checked as u32, 0, 0);
                crate::screens::diplomacy_ffi::dispatch(&mut host, event);
            }
            diplomacy::Action::TributeClick { control, event } => {
                let entity = direct::form_call(form, EeUiFormCall::ControlById, control as isize, 0) as Cpp;
                let mut host = crate::screens::menus_ffi::Form(form, entity);
                crate::screens::diplomacy_ffi::dispatch(&mut host, event);
            }
            diplomacy::Action::Event(event) => {
                let mut host = crate::screens::menus_ffi::Form(form, std::ptr::null_mut());
                crate::screens::diplomacy_ffi::dispatch(&mut host, event);
            }
        },
        ScreenAction::ScenarioEditor(act) => dispatch_scenario_editor_action(form, act),
        ScreenAction::CustomCampaign(act) => match act {
            custom_campaign::Action::SelectCampaign(line) => {
                let mut host = crate::screens::menus_ffi::Form(form, std::ptr::null_mut());
                host.op(
                    file_picker::OP_FORM_LIST_SELECT,
                    FORM_CUSTOM_CAMPAIGN,
                    custom_campaign::CTL_CAMPAIGN_LIST,
                    line,
                    0,
                );
                crate::screens::custom_campaign::dispatch(&mut host, custom_campaign::EVENT_SELECT);
            }
            custom_campaign::Action::Event(event) => {
                let mut host = crate::screens::menus_ffi::Form(form, std::ptr::null_mut());
                crate::screens::custom_campaign::dispatch(&mut host, event);
            }
        },
        ScreenAction::CampaignScenario(act) => match act {
            campaign_scenario::Action::SelectScenario(line) => {
                let mut host = crate::screens::menus_ffi::Form(form, std::ptr::null_mut());
                host.op(
                    file_picker::OP_FORM_LIST_SELECT,
                    FORM_CAMPAIGN_SCENARIO,
                    campaign_scenario::CTL_SCENARIO_LIST,
                    line,
                    0,
                );
                crate::screens::scenario_screens_ffi::dispatch(&mut host, campaign_scenario::EVENT_SELECT_SCENARIO);
            }
            campaign_scenario::Action::SelectDifficulty(level) => {
                use crate::screens::settings_form::SettingsHost;
                let mut host = crate::screens::menus_ffi::Form(form, std::ptr::null_mut());
                host.combo_select(campaign_scenario::CTL_DIFFICULTY_COMBO, level);
                crate::screens::scenario_screens_ffi::dispatch(&mut host, campaign_scenario::EVENT_DIFFICULTY);
            }
            campaign_scenario::Action::Event(event) => {
                let mut host = crate::screens::menus_ffi::Form(form, std::ptr::null_mut());
                crate::screens::scenario_screens_ffi::dispatch(&mut host, event);
            }
        },
        ScreenAction::CivChoice(act) => match act {
            civ_choice::Action::SelectCiv(line) => {
                use crate::screens::civ_whole::{Cb, EE_SCREENS_CBW_L_SELECT};
                let h = &mut crate::screens::civ_whole_ffi::Host;
                let list =
                    crate::screens::civ_whole::upgrade_list(h, FORM_CIV_CHOICE as i64, civ_choice::CTL_CIV_LIST as i64);
                if list != 0 {
                    h.v(EE_SCREENS_CBW_L_SELECT, list, line as i64, 0, 0);
                }
                let mut host = crate::screens::menus_ffi::Form(form, std::ptr::null_mut());
                crate::screens::civ_choice_ffi::dispatch(&mut host, civ_choice::EVENT_SELECT);
            }
            civ_choice::Action::Event(event) => {
                let mut host = crate::screens::menus_ffi::Form(form, std::ptr::null_mut());
                crate::screens::civ_choice_ffi::dispatch(&mut host, event);
            }
        },
        ScreenAction::ChatInput(act) => match act {
            chat_input::Action::SetEditText(text) => {
                use crate::screens::menus::MenuHost;
                let mut host = crate::screens::menus_ffi::Form(form, std::ptr::null_mut());
                host.set_edit_text(chat_input::CTL_EDIT, text.as_bytes());
            }
            chat_input::Action::SelectRecipient { control, event } => {
                let mut host = crate::screens::menus_ffi::Form(form, std::ptr::null_mut());
                host.op(crate::screens::settings_form::EE_SCREENS_OP_CHECK_RADIO, control, 0, 0, 0);
                crate::screens::chat_ffi::dispatch(&mut host, event);
            }
            chat_input::Action::Event(event) => {
                let mut host = crate::screens::menus_ffi::Form(form, std::ptr::null_mut());
                crate::screens::chat_ffi::dispatch(&mut host, event);
            }
        },
        ScreenAction::PlaySound(path) => {
            mailbox(|m| {
                m.sound_cache.play_ui_sound(path);
            });
        }
        ScreenAction::EditorSubscreens(act) => dispatch_editor_subscreens_action(form, act),
        ScreenAction::CampaignEditor(act) => dispatch_campaign_editor_action(form, act),
        ScreenAction::EditorTriggers(act) => dispatch_editor_triggers_action(form, act),
        // dispatched before the UI's lock (dispatch_actions): the lobby's actions may run its modal loops
        ScreenAction::LanLobby(_)
        | ScreenAction::WonInternet(_)
        | ScreenAction::WonDialogs(_)
        | ScreenAction::WonStaging(_) => unreachable!("the lobby's actions are dispatched outside the UI lock"),
    }
}

#[cfg(not(test))]
fn read_random_map_snapshot(host: &mut crate::screens::menus_ffi::Form) -> random_map::Snapshot {
    use crate::screens::lobby_form::{
        LobbyHost, EE_SCREENS_GAME_LE_LOCK, EE_SCREENS_LE_READ_LOCK, EE_SCREENS_LE_READ_UNLOCK, LE_FORM_LOBBY,
    };
    host.call(LE_FORM_LOBBY, EE_SCREENS_GAME_LE_LOCK, EE_SCREENS_LE_READ_LOCK, 0, 0, 0);
    let snap = random_map::Snapshot::read(host);
    host.call(LE_FORM_LOBBY, EE_SCREENS_GAME_LE_LOCK, EE_SCREENS_LE_READ_UNLOCK, 0, 0, 0);
    snap
}

#[cfg(not(test))]
struct LiveCivHost;

#[cfg(not(test))]
impl civ_builder::CivUiHost for LiveCivHost {
    fn string(&mut self, id: u32) -> String {
        use crate::screens::civ_whole::Cb;
        let (_, bytes) = crate::screens::civ_whole_ffi::Host.string(id as i64);
        String::from_utf8_lossy(&bytes).into_owned()
    }

    fn label_text(&mut self, form: u32, control: u32) -> String {
        use crate::screens::civ_whole::{Cb, EE_SCREENS_CBW_LABEL_TEXT};
        let (r, bytes) =
            crate::screens::civ_whole_ffi::Host.t(EE_SCREENS_CBW_LABEL_TEXT, 0, form as i64, control as i64, 0);
        if r == 0 {
            String::from_utf8_lossy(&bytes).into_owned()
        } else {
            String::new()
        }
    }

    fn edit_text(&mut self, form: u32, control: u32) -> String {
        use crate::screens::civ_whole::{Cb, EE_SCREENS_CBW_EDIT_TEXT};
        let (r, bytes) =
            crate::screens::civ_whole_ffi::Host.t(EE_SCREENS_CBW_EDIT_TEXT, 0, form as i64, control as i64, 0);
        if r == 0 {
            String::from_utf8_lossy(&bytes).into_owned()
        } else {
            String::new()
        }
    }

    fn is_visible(&mut self, form_id: u32, control_id: u32) -> bool {
        let mgr = ui_manager();
        if mgr.is_null() {
            return false;
        }
        let form = direct::form_by_id(mgr, form_id);
        if form.is_null() {
            return false;
        }
        let ctl = direct::form_call(form, EeUiFormCall::ControlById, control_id as isize, 0) as Cpp;
        if ctl.is_null() {
            return false;
        }
        direct::with_fields(ctl, |f| f.mDisplayMode != 0).unwrap_or(false)
    }

    fn upgrade_list_lines(&mut self, form: u32, control: u32) -> (Vec<Vec<u8>>, Option<u32>, bool) {
        use crate::screens::civ_whole::{Cb, EE_SCREENS_CBW_FLAG_SHOW_POINTS, EE_SCREENS_CBW_L_FLAG};
        let h = &mut crate::screens::civ_whole_ffi::Host;
        let list = crate::screens::civ_whole::upgrade_list(h, form as i64, control as i64);
        if list == 0 {
            return (Vec::new(), None, false);
        }
        let lines = crate::screens::civ_list::lines(h, list);
        let selected = crate::screens::civ_list::current_selection(h, list);
        let show_points = h.v(EE_SCREENS_CBW_L_FLAG, list, EE_SCREENS_CBW_FLAG_SHOW_POINTS, 0, 0) != 0;
        (lines, selected, show_points)
    }

    fn is_power_level(&mut self, level: u32) -> bool {
        use crate::screens::civ_whole::{Cb, EE_SCREENS_CBW_IS_POWER_LEVEL};
        crate::screens::civ_whole_ffi::Host.v(EE_SCREENS_CBW_IS_POWER_LEVEL, 0, level as i64, 0, 0) != 0
    }

    fn file_list(&mut self, form_id: u32, control_id: u32) -> (Vec<String>, Option<usize>) {
        use crate::screens::civ_whole::{Cb, EE_SCREENS_CBW_FILE_SELECTION};
        let mgr = ui_manager();
        let mut files = Vec::new();
        if !mgr.is_null() {
            let form = direct::form_by_id(mgr, form_id);
            if !form.is_null() {
                let ctl = direct::form_call(form, EeUiFormCall::ControlById, control_id as isize, 0) as Cpp;
                if !ctl.is_null() {
                    let mut i = 0isize;
                    while let Some(line) = direct::list_line(ctl, i) {
                        files.push(String::from_utf8_lossy(&line).into_owned());
                        i += 1;
                    }
                }
            }
        }
        let (r, vals) =
            crate::screens::civ_whole_ffi::Host.vs(EE_SCREENS_CBW_FILE_SELECTION, 0, form_id as i64, control_id as i64);
        let selected = if r == 0 { vals.first().copied().map(|v| v as usize) } else { None };
        (files, selected)
    }

    fn is_locked(&mut self) -> bool {
        crate::screens::civ_whole::state().locked
    }
}

#[cfg(not(test))]
fn read_civ_builder_snapshot(active_form: u32) -> civ_builder::Snapshot {
    civ_builder::Snapshot::read(&mut LiveCivHost, active_form)
}

#[cfg(not(test))]
fn dispatch_civ_builder_action(form: Cpp, action: civ_builder::Action) {
    use crate::screens::civ_builder::{
        EE_SCREENS_CB_POTENTIAL_SELECTED, EE_SCREENS_CB_PURCHASE, EE_SCREENS_CB_PURCHASED_SELECTED,
        EE_SCREENS_CB_RETURNED,
    };
    use crate::screens::civ_whole::{
        Cb, EE_SCREENS_CBW_L_SELECT, EE_SCREENS_CBW_SET_EDIT_TEXT, FORM_BUILDER, LIST_AVAILABLE, LIST_BOUGHT,
    };
    match action {
        civ_builder::Action::Event(event) => {
            let mut host = crate::screens::menus_ffi::Form(form, std::ptr::null_mut());
            crate::screens::civ_builder_ffi::dispatch(&mut host, event);
        }
        civ_builder::Action::BuyUpgrade { line } => {
            let h = &mut crate::screens::civ_whole_ffi::Host;
            let list = crate::screens::civ_whole::upgrade_list(h, FORM_BUILDER, LIST_AVAILABLE);
            if list != 0 {
                h.v(EE_SCREENS_CBW_L_SELECT, list, line as i64, 0, 0);
            }
            let mut host = crate::screens::menus_ffi::Form(form, std::ptr::null_mut());
            crate::screens::civ_builder_ffi::dispatch(&mut host, EE_SCREENS_CB_POTENTIAL_SELECTED);
            crate::screens::civ_builder_ffi::dispatch(&mut host, EE_SCREENS_CB_PURCHASE);
        }
        civ_builder::Action::ReturnUpgrade { line } => {
            let h = &mut crate::screens::civ_whole_ffi::Host;
            let list = crate::screens::civ_whole::upgrade_list(h, FORM_BUILDER, LIST_BOUGHT);
            if list != 0 {
                h.v(EE_SCREENS_CBW_L_SELECT, list, line as i64, 0, 0);
            }
            let mut host = crate::screens::menus_ffi::Form(form, std::ptr::null_mut());
            crate::screens::civ_builder_ffi::dispatch(&mut host, EE_SCREENS_CB_PURCHASED_SELECTED);
            crate::screens::civ_builder_ffi::dispatch(&mut host, EE_SCREENS_CB_RETURNED);
        }
        civ_builder::Action::SetEditText { form: form_id, control, text } => {
            crate::screens::civ_whole_ffi::Host.vt(
                EE_SCREENS_CBW_SET_EDIT_TEXT,
                0,
                form_id as i64,
                control as i64,
                text.as_bytes(),
            );
        }
        civ_builder::Action::SelectFile { form: form_id, control, line, event } => {
            let mgr = ui_manager();
            if !mgr.is_null() {
                let target_form = direct::form_by_id(mgr, form_id);
                if !target_form.is_null() {
                    let ctl = direct::form_call(target_form, EeUiFormCall::ControlById, control as isize, 0) as Cpp;
                    if !ctl.is_null() {
                        direct::list_call(ctl, ee_ui::listobj::EeUiListCall::ChangeSelectionIndex, line as isize, 0);
                    }
                }
            }
            if let Some(ev) = event {
                let mut host = crate::screens::menus_ffi::Form(form, std::ptr::null_mut());
                crate::screens::civ_builder_ffi::dispatch(&mut host, ev);
            }
        }
    }
}

#[cfg(not(test))]
struct LiveHudHost(Cpp);

#[cfg(not(test))]
impl hud::HudHost for LiveHudHost {
    fn form_size(&mut self) -> (f32, f32) {
        direct::form_rect(self.0).map(|r| (r.width(), r.height())).unwrap_or((1024.0, 768.0))
    }

    fn background_state(&mut self, bg_id: u32) -> Option<(bool, [f32; 4])> {
        let bg = direct::form_call(self.0, ee_ui::formobj::EeUiFormCall::BackgroundById, bg_id as isize, 0) as Cpp;
        if bg.is_null() {
            return None;
        }
        direct::with_background(bg, |b| {
            (b.mIsVisible, [b.mRectangle.left, b.mRectangle.top, b.mRectangle.right, b.mRectangle.bottom])
        })
    }

    fn string(&mut self, id: u32) -> String {
        crate::screens::hud_direct::resource_string(id as i64)
            .map(|b| String::from_utf8_lossy(b).into_owned())
            .unwrap_or_default()
    }

    fn label_text(&mut self, control: u32) -> String {
        let ctl = direct::control(self.0, control);
        if ctl.is_null() {
            return String::new();
        }
        String::from_utf8_lossy(&crate::screens::hud_direct::label_text(ctl)).into_owned()
    }

    fn is_visible(&mut self, control: u32) -> bool {
        let ctl = direct::control(self.0, control);
        if ctl.is_null() {
            return false;
        }
        let (shown, id) = direct::with_fields(ctl, |f| (f.mDisplayMode == 1, f.mId)).unwrap_or((false, 0));
        if !shown {
            return false;
        }
        let group = direct::form_call(self.0, ee_ui::formobj::EeUiFormCall::EntityGroupById, id as isize, 0) as Cpp;
        if !group.is_null() && direct::group_call(group, ee_ui::groupobj::EeUiEntityGroupCall::IsEnabled, 0) == 0 {
            return false;
        }
        true
    }

    fn control_rect(&mut self, control: u32) -> Option<[f32; 4]> {
        let ctl = direct::control(self.0, control);
        if ctl.is_null() {
            return None;
        }
        direct::with_fields(ctl, |f| [f.mRectangle.left, f.mRectangle.top, f.mRectangle.right, f.mRectangle.bottom])
    }

    fn is_pressed(&mut self, control: u32) -> bool {
        let ctl = direct::control(self.0, control);
        if ctl.is_null() {
            return false;
        }
        direct::with_fields(ctl, |f| f.mLeftButtonDown).unwrap_or(false)
    }

    fn status_bar(&mut self, control: u32) -> Option<(i32, i32)> {
        let ctl = direct::control(self.0, control);
        if ctl.is_null() || !direct::with_fields(ctl, |f| f.mDisplayMode != 0).unwrap_or(false) {
            return None;
        }
        let bar = crate::screens::uit_direct::sba_bar_ptr(ctl as usize) as Cpp;
        let target = if !bar.is_null() { bar } else { ctl };
        let mut f = [0.0f32; 4];
        let cur = direct::status_call(target, ee_ui::statusobj::EeUiStatusBarCall::CurrentRangeValue, 0, 0, &mut f)?;
        let max = direct::status_call(target, ee_ui::statusobj::EeUiStatusBarCall::MaxRange, 0, 0, &mut f)?;
        Some((cur as i32, max as i32))
    }

    fn status_bar_detail(&mut self, control: u32) -> Option<hud::StatusBarDetail> {
        let ctl = direct::control(self.0, control);
        if ctl.is_null() || !direct::with_fields(ctl, |f| f.mDisplayMode != 0).unwrap_or(false) {
            return None;
        }
        let bar = crate::screens::uit_direct::sba_bar_ptr(ctl as usize) as Cpp;
        let (cur, max) = if !bar.is_null() {
            let mut f = [0.0f32; 4];
            let c = direct::status_call(bar, ee_ui::statusobj::EeUiStatusBarCall::CurrentRangeValue, 0, 0, &mut f)
                .unwrap_or(0) as i32;
            let m = direct::status_call(bar, ee_ui::statusobj::EeUiStatusBarCall::MaxRange, 0, 0, &mut f).unwrap_or(0)
                as i32;
            (c, m)
        } else {
            (0, 0)
        };
        let v1 = crate::screens::uit_direct::sba_value_ptr(ctl as usize) as Cpp;
        let v2 = crate::screens::uit_direct::sba_value2_ptr(ctl as usize) as Cpp;
        let value_bottom = if !v1.is_null() {
            String::from_utf8_lossy(&crate::screens::hud_direct::label_text(v1)).into_owned()
        } else {
            String::new()
        };
        let value_top = if !v2.is_null() {
            String::from_utf8_lossy(&crate::screens::hud_direct::label_text(v2)).into_owned()
        } else {
            String::new()
        };
        let (icon_index, color_code) = mailbox(|m| {
            (
                m.hud_box_visuals.bar_icons.get(&control).copied(),
                m.hud_box_visuals.bar_colors.get(&control).copied().unwrap_or(3),
            )
        });
        let enabled = crate::screens::uit_direct::sba_enabled(ctl as usize);
        Some(hud::StatusBarDetail { cur, max, value_top, value_bottom, icon_index, color_code, enabled })
    }

    fn button_icon_id(&mut self, control: u32) -> Option<i32> {
        let ctl = direct::control(self.0, control);
        if ctl.is_null() {
            return None;
        }
        if control == hud::CTL_PORTRAIT {
            let btn = crate::screens::uit_direct::pt_button_object(ctl as usize);
            return (btn != 0).then(|| crate::screens::uit_direct::mg_object_id(btn) as i32);
        }
        let is_cmd = (hud::CTL_ACTION_FIRST..hud::CTL_ACTION_FIRST + hud::CTL_ACTION_COUNT as u32).contains(&control)
            || (110..=205).contains(&control);
        if is_cmd && crate::screens::uit_direct::sbt_draw_icon(ctl as usize) {
            let btn = crate::screens::uit_direct::sbt_object(ctl as usize);
            return (btn != 0).then(|| crate::screens::uit_direct::mg_object_id(btn) as i32);
        }
        None
    }

    fn button_disabled(&mut self, control: u32) -> bool {
        let ctl = direct::control(self.0, control);
        if ctl.is_null() {
            return false;
        }
        let is_cmd = (hud::CTL_ACTION_FIRST..hud::CTL_ACTION_FIRST + hud::CTL_ACTION_COUNT as u32).contains(&control)
            || (110..=205).contains(&control);
        if is_cmd {
            return crate::screens::uit_direct::sbt_draw_icon(ctl as usize)
                && !crate::screens::uit_direct::sbt_available(ctl as usize);
        }
        false
    }

    fn button_queue_count(&mut self, control: u32) -> i32 {
        let ctl = direct::control(self.0, control);
        if ctl.is_null() {
            return 0;
        }
        let is_cmd = (hud::CTL_ACTION_FIRST..hud::CTL_ACTION_FIRST + hud::CTL_ACTION_COUNT as u32).contains(&control)
            || (110..=205).contains(&control);
        if is_cmd && crate::screens::uit_direct::sbt_show_count(ctl as usize) {
            crate::screens::uit_direct::sbt_count(ctl as usize)
        } else {
            0
        }
    }

    fn attr_icon_indices(&mut self, control: u32) -> (Option<usize>, Option<usize>) {
        mailbox(|m| m.hud_box_visuals.attr_icons.get(&control).copied().unwrap_or((None, None)))
    }

    fn unit_icon_bar(&mut self) -> hud::UnitIconBarSnapshot {
        mailbox(|m| m.hud_icon_bar.clone())
    }

    fn control_help_id(&mut self, control: u32) -> u32 {
        let ctl = direct::control(self.0, control);
        if ctl.is_null() {
            return 0;
        }
        direct::with_fields(ctl, |f| f.mStringTableID).unwrap_or(0)
    }

    fn minimap(&mut self, rect_w: f32, rect_h: f32) -> hud::MinimapSnapshot {
        // Under `render.engine == wgpu`, the graphics thread feeds the zero-readback GPU minimap view once per frame
        // (`rts::frame::poll_gpu_minimap`), so skip redundant CPU compositing on the UI thread.
        if crate::rts::frame::is_wgpu_engine() {
            return hud::MinimapSnapshot::default();
        }
        let (fw, fh) = self.form_size();
        match crate::screens::mm_direct::minimap_snapshot(
            fw.round().max(1.0) as u32,
            fh.round().max(1.0) as u32,
            rect_w,
            rect_h,
        ) {
            Some((width, height, pixels, camera_lines)) => hud::MinimapSnapshot {
                source: hud::MinimapSource::CpuPixels { width, height, pixels },
                camera_lines,
                show_camera_lines: true,
            },
            None => hud::MinimapSnapshot::default(),
        }
    }
}

#[cfg(not(test))]
fn read_hud_snapshot(form: Cpp) -> hud::Snapshot {
    let db = mailbox(|m| {
        if m.hud_db.is_none() {
            let loaded = hud::Form11Db::load_from_root(std::path::Path::new("."))
                .unwrap_or_else(|e| panic!("failed to load form 11 UI tables: {e}"));
            m.hud_db = Some(loaded);
        }
        m.hud_db.clone().expect("hud_db initialized")
    });
    hud::Snapshot::read_with_db(&mut LiveHudHost(form), &db)
}

#[cfg(not(test))]
fn dispatch_hud_action(form: Cpp, action: hud::Action) {
    use ee_ui::controlobj::EeUiControlSlot as S;
    use ee_ui::ctlslots::{slot_of, NO_F};
    use ee_ui::formobj::EeUiFormCall;

    let set_form_mouse = |x: f32, y: f32| {
        let mut pts = [x, y, 0.0, 0.0];
        direct::form_call_f(form, EeUiFormCall::UpdateMouseLocation, 0, 0, &mut pts);
    };

    match action {
        hud::Action::MainGameEvent(event) => {
            let mut host = crate::screens::menus_ffi::Form(form, std::ptr::null_mut());
            crate::screens::main_game_ffi::dispatch(&mut host, event);
        }
        hud::Action::OptionsEvent(event) => {
            let mut host = crate::screens::menus_ffi::Form(form, std::ptr::null_mut());
            crate::screens::main_game_options_ffi::dispatch(&mut host, event);
        }
        hud::Action::TriggerControl { control, right_button, shift: _ } => {
            let ctl = direct::control(form, control);
            if !ctl.is_null() {
                if let Some(r) = direct::with_fields(ctl, |f| {
                    [f.mRectangle.left, f.mRectangle.top, f.mRectangle.right, f.mRectangle.bottom]
                }) {
                    set_form_mouse((r[0] + r[2]) * 0.5, (r[1] + r[3]) * 0.5);
                }
                if right_button {
                    slot_of(ctl, S::MouseRButtonUp, 0, 0, &NO_F);
                } else {
                    slot_of(ctl, S::ButtonUp, 0, 0, &NO_F);
                }
            }
        }
        hud::Action::Minimap(ev) => {
            let ctl = direct::control(form, hud::CTL_MINIMAP);
            if !ctl.is_null() {
                if let Some(r) = direct::with_fields(ctl, |f| {
                    [f.mRectangle.left, f.mRectangle.top, f.mRectangle.right, f.mRectangle.bottom]
                }) {
                    let mx = r[0] + ev.u.clamp(0.0, 1.0) * (r[2] - r[0]);
                    let my = r[1] + ev.v.clamp(0.0, 1.0) * (r[3] - r[1]);
                    set_form_mouse(mx, my);
                }
                match ev.button {
                    ee_iced::MinimapButton::Right => {
                        slot_of(ctl, S::MouseRButtonDown, 0, 0, &NO_F);
                        slot_of(ctl, S::MouseRButtonUp, 0, 0, &NO_F);
                    }
                    ee_iced::MinimapButton::Left => {
                        slot_of(ctl, S::MouseLButtonDown, 0, 0, &NO_F);
                        slot_of(ctl, S::MouseLButtonUp, 0, 0, &NO_F);
                    }
                }
            }
        }
        hud::Action::UnitIconClick(click) => {
            let ctl = direct::control(form, hud::CTL_UNIT_ICON_BAR);
            if !ctl.is_null() {
                let (icon_w, spacing) = mailbox(|m| (m.hud_icon_bar.icon_w, m.hud_icon_bar.spacing));
                if let Some(r) = direct::with_fields(ctl, |f| {
                    [f.mRectangle.left, f.mRectangle.top, f.mRectangle.right, f.mRectangle.bottom]
                }) {
                    let w = if icon_w > 1.0 { icon_w } else { (r[3] - r[1]).max(1.0) };
                    let step = w * spacing.clamp(0.05, 1.0) + 1.0;
                    let mx = (r[0] + (click.slot as f32 + 0.5) * step).clamp(r[0], r[2]);
                    let my = (r[1] + r[3]) * 0.5;
                    set_form_mouse(mx, my);
                }
                if click.right_button {
                    slot_of(ctl, S::MouseRButtonUp, 0, 0, &NO_F);
                } else {
                    slot_of(ctl, S::MouseLButtonUp, 0, 0, &NO_F);
                }
            }
        }
    }
}

#[cfg(not(test))]
struct LiveScenarioEditorHost(Cpp);

#[cfg(not(test))]
impl scenario_editor::ScenarioEditorHost for LiveScenarioEditorHost {
    fn string(&mut self, id: u32) -> String {
        crate::screens::hud_direct::resource_string(id as i64)
            .map(|b| String::from_utf8_lossy(b).into_owned())
            .unwrap_or_default()
    }

    fn label_text(&mut self, control: u32) -> String {
        let ctl = direct::control(self.0, control);
        if ctl.is_null() {
            return String::new();
        }
        String::from_utf8_lossy(&crate::screens::hud_direct::label_text(ctl)).into_owned()
    }

    fn list_lines(&mut self, control: u32) -> Vec<String> {
        let ctl = direct::control(self.0, control);
        if ctl.is_null() {
            return Vec::new();
        }
        let mut lines = Vec::new();
        let mut i = 0isize;
        while let Some(line) = direct::list_line(ctl, i) {
            lines.push(String::from_utf8_lossy(&line).into_owned());
            i += 1;
        }
        lines
    }

    fn active_tab_index(&mut self) -> usize {
        crate::sim_driver::sed_host::slot(crate::screens::editor_form::EE_SCREENS_SEFM_CURRENT_TAB)
    }

    fn ui_hidden(&mut self) -> bool {
        false
    }

    fn minimap(&mut self, rect_w: f32, rect_h: f32) -> hud::MinimapSnapshot {
        <LiveHudHost as hud::HudHost>::minimap(&mut LiveHudHost(self.0), rect_w, rect_h)
    }
}

#[cfg(not(test))]
struct LiveCivChoiceHost(Cpp);

#[cfg(not(test))]
impl civ_choice::CivChoiceUiHost for LiveCivChoiceHost {
    fn string(&mut self, id: u32) -> String {
        use crate::screens::civ_whole::Cb;
        let (_, bytes) = crate::screens::civ_whole_ffi::Host.string(id as i64);
        String::from_utf8_lossy(&bytes).into_owned()
    }

    fn civ_list(&mut self) -> (Vec<String>, Option<usize>) {
        let h = &mut crate::screens::civ_whole_ffi::Host;
        let list = crate::screens::civ_whole::upgrade_list(h, FORM_CIV_CHOICE as i64, civ_choice::CTL_CIV_LIST as i64);
        if list == 0 {
            return (Vec::new(), None);
        }
        let lines = crate::screens::civ_list::lines(h, list)
            .into_iter()
            .map(|b| String::from_utf8_lossy(&b).into_owned())
            .collect();
        let selected = crate::screens::civ_list::current_selection(h, list).map(|s| s as usize);
        (lines, selected)
    }

    fn stats_list(&mut self) -> Vec<String> {
        let h = &mut crate::screens::civ_whole_ffi::Host;
        let list =
            crate::screens::civ_whole::upgrade_list(h, FORM_CIV_CHOICE as i64, civ_choice::CTL_STATS_LIST as i64);
        if list == 0 {
            return Vec::new();
        }
        crate::screens::civ_list::lines(h, list).into_iter().map(|b| String::from_utf8_lossy(&b).into_owned()).collect()
    }

    fn is_visible(&mut self, control: u32) -> bool {
        let ctl = direct::control(self.0, control);
        if ctl.is_null() {
            return false;
        }
        direct::with_fields(ctl, |f| f.mDisplayMode == 1).unwrap_or(false)
    }

    fn label_text(&mut self, control: u32) -> String {
        let ctl = direct::control(self.0, control);
        if ctl.is_null() {
            return String::new();
        }
        String::from_utf8_lossy(&crate::screens::hud_direct::label_text(ctl)).into_owned()
    }
}

#[cfg(not(test))]
fn read_civ_choice_snapshot(form: Cpp) -> civ_choice::Snapshot {
    civ_choice::Snapshot::read(&mut LiveCivChoiceHost(form))
}

#[cfg(not(test))]
struct LiveSplashHost(Cpp);

#[cfg(not(test))]
impl splash::SplashUiHost for LiveSplashHost {
    fn label_text(&mut self, control: u32) -> String {
        let ctl = direct::control(self.0, control);
        if ctl.is_null() {
            return String::new();
        }
        String::from_utf8_lossy(&crate::screens::hud_direct::label_text(ctl)).into_owned()
    }

    fn is_visible(&mut self, control: u32) -> bool {
        let ctl = direct::control(self.0, control);
        if ctl.is_null() {
            return false;
        }
        direct::with_fields(ctl, |f| f.mDisplayMode == 1).unwrap_or(false)
    }

    fn status_bar(&mut self, control: u32) -> (i32, i32) {
        let ctl = direct::control(self.0, control);
        if ctl.is_null() {
            return (0, 100);
        }
        let mut f = [0.0f32; 4];
        let cur = direct::status_call(ctl, ee_ui::statusobj::EeUiStatusBarCall::CurrentRangeValue, 0, 0, &mut f)
            .unwrap_or(0) as i32;
        let max =
            direct::status_call(ctl, ee_ui::statusobj::EeUiStatusBarCall::MaxRange, 0, 0, &mut f).unwrap_or(100) as i32;
        (cur, max)
    }
}

#[cfg(not(test))]
fn read_scenario_editor_snapshot(form: Cpp) -> scenario_editor::Snapshot {
    scenario_editor::Snapshot::read(&mut LiveScenarioEditorHost(form))
}

#[cfg(not(test))]
fn dispatch_scenario_editor_action(form: Cpp, action: scenario_editor::Action) {
    match action {
        scenario_editor::Action::ScenarioEvent(event) => {
            let mut host = crate::screens::menus_ffi::Form(form, std::ptr::null_mut());
            crate::screens::scenario_editor_ffi::dispatch(&mut host, event);
        }
        scenario_editor::Action::TriggerControl(control) => {
            if (scenario_editor::CTL_TAB_BASE..scenario_editor::CTL_TAB_BASE + 7).contains(&control) {
                let tab_idx = control - scenario_editor::CTL_TAB_BASE;
                let btn = crate::sim_driver::sed_host::slot(
                    crate::screens::editor_form::EE_SCREENS_SEFM_TAB_BUTTON + tab_idx,
                );
                crate::sim_driver::sed_host::shell_op(
                    btn,
                    crate::screens::shells_editor::EE_SCREENS_SKOP_CHECK_DIRECT,
                    0,
                    0,
                );
            } else {
                let ctl = direct::control(form, control);
                if !ctl.is_null() {
                    let mut f = [0.0f32; 4];
                    direct::control_virtual(ctl, ee_ui::obj::EeUiOp::ButtonUp, 0, 0, &mut f);
                }
            }
        }
        scenario_editor::Action::SelectListLine { control, line } => {
            let ctl = direct::control(form, control);
            if !ctl.is_null() {
                direct::list_call(ctl, ee_ui::listobj::EeUiListCall::ChangeSelectionIndex, line as isize, 0);
            }
        }
        scenario_editor::Action::SelectPlayer(idx) => {
            let ctl = direct::control(form, scenario_editor::CTL_PLAYER_COMBO);
            if !ctl.is_null() {
                direct::list_call(ctl, ee_ui::listobj::EeUiListCall::ChangeSelectionIndex, idx as isize, 0);
            }
        }
    }
}

#[cfg(not(test))]
fn read_splash_snapshot(form: Cpp) -> splash::Snapshot {
    splash::Snapshot::read(&mut LiveSplashHost(form))
}

#[cfg(not(test))]
impl editor_subscreens::EditorSubscreensHost for LiveScenarioEditorHost {
    fn string(&mut self, id: u32) -> String {
        <Self as scenario_editor::ScenarioEditorHost>::string(self, id)
    }

    fn label_text(&mut self, control: u32) -> String {
        <Self as scenario_editor::ScenarioEditorHost>::label_text(self, control)
    }

    fn list_lines(&mut self, control: u32) -> Vec<String> {
        <Self as scenario_editor::ScenarioEditorHost>::list_lines(self, control)
    }

    fn active_tab_index(&mut self) -> usize {
        <Self as scenario_editor::ScenarioEditorHost>::active_tab_index(self)
    }
}

#[cfg(not(test))]
fn read_editor_subscreens_snapshot(form: Cpp) -> editor_subscreens::Snapshot {
    editor_subscreens::Snapshot::read(&mut LiveScenarioEditorHost(form))
}

#[cfg(not(test))]
fn dispatch_editor_subscreens_action(form: Cpp, action: editor_subscreens::Action) {
    match action {
        editor_subscreens::Action::ScenarioEvent(event) => {
            let mut host = crate::screens::menus_ffi::Form(form, std::ptr::null_mut());
            crate::screens::scenario_editor_ffi::dispatch(&mut host, event);
        }
        editor_subscreens::Action::TriggerControl(control) => {
            if (editor_subscreens::CTL_TAB_BASE..editor_subscreens::CTL_TAB_BASE + 7).contains(&control) {
                let tab_idx = control - editor_subscreens::CTL_TAB_BASE;
                let btn = crate::sim_driver::sed_host::slot(
                    crate::screens::editor_form::EE_SCREENS_SEFM_TAB_BUTTON + tab_idx,
                );
                crate::sim_driver::sed_host::shell_op(
                    btn,
                    crate::screens::shells_editor::EE_SCREENS_SKOP_CHECK_DIRECT,
                    0,
                    0,
                );
            } else {
                let ctl = direct::control(form, control);
                if !ctl.is_null() {
                    let mut f = [0.0f32; 4];
                    direct::control_virtual(ctl, ee_ui::obj::EeUiOp::ButtonUp, 0, 0, &mut f);
                }
            }
        }
        editor_subscreens::Action::SelectPlayer(idx) => {
            let ctl = direct::control(form, editor_subscreens::CTL_PLAYER_COMBO);
            if !ctl.is_null() {
                direct::list_call(ctl, ee_ui::listobj::EeUiListCall::ChangeSelectionIndex, idx as isize, 0);
            }
        }
    }
}

#[cfg(not(test))]
struct LiveCampaignEditorHost(Cpp);

#[cfg(not(test))]
impl campaign_editor::CampaignEditorUiHost for LiveCampaignEditorHost {
    fn string(&mut self, id: u32) -> String {
        crate::screens::hud_direct::resource_string(id as i64)
            .map(|b| String::from_utf8_lossy(b).into_owned())
            .unwrap_or_default()
    }

    fn edit_text(&mut self, control: u32) -> String {
        use crate::screens::campaign_editor::CampaignEditorHost;
        let mut host = crate::screens::menus_ffi::Form(self.0, std::ptr::null_mut());
        let bytes = host.text(crate::screens::menus::EE_SCREENS_TEXT_EDIT, control);
        String::from_utf8_lossy(&bytes).into_owned()
    }

    fn list_lines(&mut self, control: u32) -> Vec<String> {
        let ctl = direct::control(self.0, control);
        if ctl.is_null() {
            return Vec::new();
        }
        let mut lines = Vec::new();
        let mut i = 0isize;
        while let Some(line) = direct::list_line(ctl, i) {
            lines.push(String::from_utf8_lossy(&line).into_owned());
            i += 1;
        }
        lines
    }

    fn list_selected(&mut self, control: u32) -> Option<usize> {
        use crate::screens::campaign_editor::CampaignEditorHost;
        let mut host = crate::screens::menus_ffi::Form(self.0, std::ptr::null_mut());
        let sel = host.call(crate::screens::save_load::EE_SCREENS_OP_FORM_LIST_SELECTED, 0, control, 0);
        (sel != u32::MAX).then_some(sel as usize)
    }

    fn combo_lines(&mut self, control: u32) -> Vec<String> {
        use crate::screens::campaign_editor::CampaignEditorHost;
        let mut host = crate::screens::menus_ffi::Form(self.0, std::ptr::null_mut());
        let count = host.call(crate::screens::campaign_editor::EE_SCREENS_OP_CE_COMBO_COUNT, control, 0, 0);
        let mut out = Vec::with_capacity(count.min(256) as usize);
        for i in 0..count.min(256) {
            let bytes =
                host.text(crate::screens::settings_form::EE_SCREENS_TEXT_COMBO_DATA, control << 16 | (i & 0xffff));
            out.push(String::from_utf8_lossy(&bytes).into_owned());
        }
        out
    }

    fn combo_selected(&mut self, control: u32) -> Option<usize> {
        use crate::screens::campaign_editor::CampaignEditorHost;
        let mut host = crate::screens::menus_ffi::Form(self.0, std::ptr::null_mut());
        let sel = host.call(crate::screens::campaign_editor::EE_SCREENS_OP_CE_COMBO_SELECTION, control, 0, 0);
        (sel != u32::MAX).then_some(sel as usize)
    }

    fn is_unlocked(&mut self) -> bool {
        use crate::screens::campaign_editor::CampaignEditorHost;
        let mut host = crate::screens::menus_ffi::Form(self.0, std::ptr::null_mut());
        host.call(crate::screens::campaign_editor::EE_SCREENS_GAME_CE_UNLOCKED, 0, 0, 0) != 0
    }
}

#[cfg(not(test))]
fn is_editor_triggers_tab_active(form: Cpp) -> bool {
    scenario_editor::ScenarioEditorHost::active_tab_index(&mut LiveScenarioEditorHost(form)) == 4
}

#[cfg(not(test))]
struct LiveEditorTriggersHost(Cpp);

#[cfg(not(test))]
impl editor_triggers::EditorTriggersHost for LiveEditorTriggersHost {
    fn string(&mut self, id: u32) -> String {
        crate::screens::hud_direct::resource_string(id as i64)
            .map(|b| String::from_utf8_lossy(b).into_owned())
            .unwrap_or_default()
    }

    fn label_text(&mut self, control: u32) -> String {
        let ctl = direct::control(self.0, control);
        if ctl.is_null() {
            return String::new();
        }
        String::from_utf8_lossy(&crate::screens::hud_direct::label_text(ctl)).into_owned()
    }

    fn list_lines(&mut self, control: u32) -> Vec<String> {
        let ctl = direct::control(self.0, control);
        if ctl.is_null() {
            return Vec::new();
        }
        let mut lines = Vec::new();
        let mut i = 0isize;
        while let Some(line) = direct::list_line(ctl, i) {
            lines.push(String::from_utf8_lossy(&line).into_owned());
            i += 1;
        }
        lines
    }

    fn list_selection(&mut self, control: u32) -> Option<usize> {
        use crate::screens::settings_form::SettingsHost;
        let mut host = crate::screens::menus_ffi::Form(self.0, std::ptr::null_mut());
        let (rc, sel) = host.list_selection(control);
        (rc == 0).then_some(sel as usize)
    }

    fn is_visible(&mut self, control: u32) -> bool {
        let ctl = direct::control(self.0, control);
        if ctl.is_null() {
            return false;
        }
        direct::with_fields(ctl, |f| f.mDisplayMode == 1).unwrap_or(false)
    }

    fn is_checked(&mut self, control: u32) -> bool {
        use crate::screens::settings_form::SettingsHost;
        let mut host = crate::screens::menus_ffi::Form(self.0, std::ptr::null_mut());
        host.checkbox(control)
    }

    fn minimap(&mut self, rect_w: f32, rect_h: f32) -> hud::MinimapSnapshot {
        <LiveHudHost as hud::HudHost>::minimap(&mut LiveHudHost(self.0), rect_w, rect_h)
    }
}

#[cfg(not(test))]
fn read_campaign_editor_snapshot(form: Cpp) -> campaign_editor::Snapshot {
    campaign_editor::Snapshot::read(&mut LiveCampaignEditorHost(form))
}

#[cfg(not(test))]
fn dispatch_campaign_editor_action(form: Cpp, action: campaign_editor::Action) {
    match action {
        campaign_editor::Action::SetEditText { control, text } => {
            use crate::screens::menus::MenuHost;
            let mut host = crate::screens::menus_ffi::Form(form, std::ptr::null_mut());
            host.set_edit_text(control, text.as_bytes());
        }
        campaign_editor::Action::SelectListLine { control, line } => {
            use crate::screens::campaign_editor::CampaignEditorHost;
            let mut host = crate::screens::menus_ffi::Form(form, std::ptr::null_mut());
            host.call(crate::screens::campaign_editor::EE_SCREENS_OP_CE_LIST_SELECT, control, line, 1);
        }
        campaign_editor::Action::SelectComboLine { control, line } => {
            use crate::screens::settings_form::SettingsHost;
            let mut host = crate::screens::menus_ffi::Form(form, std::ptr::null_mut());
            host.combo_select(control, line);
        }
        campaign_editor::Action::Event(event) => {
            let mut host = crate::screens::menus_ffi::Form(form, std::ptr::null_mut());
            crate::screens::campaign_editor_ffi::dispatch(&mut host, event);
        }
    }
}

#[cfg(not(test))]
fn read_editor_triggers_snapshot(form: Cpp) -> editor_triggers::Snapshot {
    editor_triggers::Snapshot::read(&mut LiveEditorTriggersHost(form))
}

#[cfg(not(test))]
fn dispatch_editor_triggers_action(form: Cpp, action: editor_triggers::Action) {
    match action {
        editor_triggers::Action::ScenarioEvent(event) => {
            let mut host = crate::screens::menus_ffi::Form(form, std::ptr::null_mut());
            crate::screens::scenario_editor_ffi::dispatch(&mut host, event);
        }
        editor_triggers::Action::ScenarioControlEvent { control, event } => {
            let entity = direct::control(form, control);
            let mut host = crate::screens::menus_ffi::Form(form, entity);
            crate::screens::scenario_editor_ffi::dispatch(&mut host, event);
        }
        editor_triggers::Action::SelectListLine { control, line, event } => {
            let ctl = direct::control(form, control);
            if !ctl.is_null() {
                direct::list_call(ctl, ee_ui::listobj::EeUiListCall::ChangeSelectionIndex, line as isize, 0);
            }
            if let Some(ev) = event {
                let mut host = crate::screens::menus_ffi::Form(form, ctl);
                crate::screens::scenario_editor_ffi::dispatch(&mut host, ev);
            }
        }
        editor_triggers::Action::TriggerControl(control) => {
            if (scenario_editor::CTL_TAB_BASE..scenario_editor::CTL_TAB_BASE + 7).contains(&control) {
                let tab_idx = control - scenario_editor::CTL_TAB_BASE;
                let btn = crate::sim_driver::sed_host::slot(
                    crate::screens::editor_form::EE_SCREENS_SEFM_TAB_BUTTON + tab_idx,
                );
                crate::sim_driver::sed_host::shell_op(
                    btn,
                    crate::screens::shells_editor::EE_SCREENS_SKOP_CHECK_DIRECT,
                    0,
                    0,
                );
            } else {
                let ctl = direct::control(form, control);
                if !ctl.is_null() {
                    let mut f = [0.0f32; 4];
                    direct::control_virtual(ctl, ee_ui::obj::EeUiOp::ButtonUp, 0, 0, &mut f);
                }
            }
        }
        editor_triggers::Action::SetEditText { control, text, commit_event } => {
            use crate::screens::menus::MenuHost;
            let mut host = crate::screens::menus_ffi::Form(form, std::ptr::null_mut());
            host.set_edit_text(control, text.as_bytes());
            if let Some(ev) = commit_event {
                let ctl = direct::control(form, control);
                let mut ev_host = crate::screens::menus_ffi::Form(form, ctl);
                crate::screens::scenario_editor_ffi::dispatch(&mut ev_host, ev);
            }
        }
    }
}

/// Whether the top screen takes a mouse `event` (the game then does not see it). A screen over the whole of the
/// game takes them all; one that passes through (the HUD, the editors) takes those over its panels (`over_panel`),
/// and the release of a press it took (`captured`, kept across events).
fn takes_mouse(passes_through: bool, event: &Event, over_panel: bool, captured: &mut bool) -> bool {
    if !passes_through {
        return true;
    }
    match event {
        Event::Mouse(iced_core::mouse::Event::ButtonPressed(_)) => {
            *captured = over_panel;
            over_panel
        }
        Event::Mouse(iced_core::mouse::Event::ButtonReleased(_)) => {
            let took = *captured || over_panel;
            *captured = false;
            took
        }
        _ => over_panel,
    }
}

/// Where a keyboard, text or window event goes while an iced screen is up: the top screen gets it (`deliver`), and
/// the game does not (`consume`) only while a text input of the screen holds the focus. Escape always goes on as
/// well: the toolkit's form under the screen closes the dialog as its cancel button would, as it did when the
/// toolkit drew it (Enter in a text input is the input's: its submit sends the form's default event).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
struct KeyRoute {
    deliver: bool,
    consume: bool,
}

fn key_route(screen_up: bool, text_focused: bool, event: &Event) -> KeyRoute {
    let keyboard = matches!(event, Event::Keyboard(_) | Event::InputMethod(_));
    KeyRoute {
        deliver: screen_up,
        consume: screen_up && text_focused && keyboard && !ee_iced::events::is_escape(event),
    }
}

/// The UI thread: a window event for the top screen; true when the screen took it (the game does not see it).
/// Mouse buttons and the wheel by [`takes_mouse`]; keys, text (and the IME's composition) and the window's focus by
/// [`key_route`]. The pointer's moves stay the game's (the pointer is the game's).
pub fn offer(event_type: u32, key: &PlatKeyData, mouse: &PlatMouseData, text: &PlatTextData) -> bool {
    use ee_iced::events::{self, KeyInput, TextInput};
    if let Some(event) = events::mouse_event(event_type, mouse.button, mouse.wheel) {
        return offer_mouse(event);
    }
    let input = events::key_event(KeyInput {
        event_type,
        virtual_key: key.virtual_key,
        modifiers: key.modifiers,
        repeat: key.repeat != 0,
    })
    .or_else(|| {
        events::text_event(TextInput { event_type, bytes: &text.text, cursor: text.cursor, length: text.length })
    })
    .or_else(|| events::window_event(event_type));
    let Some(event) = input else { return false };
    let (screen_up, focused) = mailbox(|m| (!m.stack.is_empty(), m.text_focused));
    let route = key_route(screen_up, focused, &event);
    if !route.deliver {
        return false;
    }
    deliver_key(event, focused);
    route.consume
}

/// A keyboard, text or window event to the top screen; for a paste into its focused input (`focused`), the
/// platform's clipboard is read here, on the window's thread.
fn deliver_key(event: Event, focused: bool) {
    let pasted =
        (focused && ee_iced::events::is_paste(&event)).then(ee_base::plat_sdl::exports::clipboard_text).flatten();
    mailbox(|m| {
        if pasted.is_some() {
            m.clipboard_in = pasted;
        }
        m.events.push((event, None));
    });
}

/// Updates `text_focused` synchronously when a left mouse press is delivered to the top iced screen,
/// so the very first keystroke after clicking into a text input in the same frame is consumed by iced
/// instead of leaking to a game hotkey.
fn update_focus_on_mouse(event: &Event, point: Point, focusable_bounds: &[Rectangle], text_focused: &mut bool) {
    if matches!(event, Event::Mouse(iced_core::mouse::Event::ButtonPressed(iced_core::mouse::Button::Left))) {
        *text_focused = focusable_bounds.iter().any(|r| r.contains(point));
    }
}

fn offer_mouse(event: Event) -> bool {
    let pointer = crate::gamecpp::msg_direct::mouse_position();
    let point = Point::new(pointer.x, pointer.y);
    mailbox(|m| {
        let Some(top) = m.stack.last().copied() else { return false };
        let over_panel = hud::is_point_in_rects(point, &m.hud_hit_rects);
        let took = takes_mouse(top.passes_through(), &event, over_panel, &mut m.hud_mouse_captured);
        if took {
            update_focus_on_mouse(&event, point, &m.focusable_bounds, &mut m.text_focused);
            m.events.push((event, None));
        }
        took
    })
}

/// The top screen's clipboard on the graphics thread: what the UI thread read for a paste, and what the screen
/// copied (handed back to the UI thread, which owns the platform's clipboard).
#[derive(Default)]
struct MailboxClipboard {
    pasted: Option<String>,
    copied: Option<String>,
}

impl iced_core::Clipboard for MailboxClipboard {
    fn read(&self, kind: iced_core::clipboard::Kind) -> Option<String> {
        (kind == iced_core::clipboard::Kind::Standard).then(|| self.pasted.clone()).flatten()
    }

    fn write(&mut self, kind: iced_core::clipboard::Kind, contents: String) {
        if kind == iced_core::clipboard::Kind::Standard {
            self.copied = Some(contents);
        }
    }
}

/// A line to the debugger (`!`: past the debug filters).
fn debug_out(text: &str) {
    ee_base::error::debug_out_str(&format!("!{text}"));
}

/// The graphics thread, after the game's frame and before its pointer: the screens up drawn into the frame, the
/// top one given the input.
pub fn draw_frame() {
    let pointer = crate::gamecpp::msg_direct::mouse_position();
    let (
        stack,
        mut clipboard,
        events,
        opened,
        updated_rmap,
        updated_fp,
        updated_civ,
        updated_hud,
        updated_save,
        updated_dip,
        updated_se,
        updated_cc,
        updated_cs,
        updated_civ_choice,
        updated_splash,
        updated_editor_sub,
        updated_camp_ed,
        updated_editor_triggers,
        updated_lan_lobby,
        updated_won_internet,
        updated_won_dialogs,
        updated_won_staging,
    ) = mailbox(|m| {
        (
            m.stack.clone(),
            MailboxClipboard { pasted: m.clipboard_in.take(), copied: None },
            std::mem::take(&mut m.events),
            std::mem::take(&mut m.opened),
            m.updated_random_map.take(),
            m.updated_file_picker.take(),
            m.updated_civ_builder.take(),
            m.updated_hud.take(),
            m.updated_save_game.take(),
            m.updated_diplomacy.take(),
            m.updated_scenario_editor.take(),
            m.updated_custom_campaign.take(),
            m.updated_campaign_scenario.take(),
            m.updated_civ_choice.take(),
            m.updated_splash.take(),
            m.updated_editor_subscreens.take(),
            m.updated_campaign_editor.take(),
            m.updated_editor_triggers.take(),
            m.updated_lan_lobby.take(),
            m.updated_won_internet.take(),
            m.updated_won_dialogs.take(),
            m.updated_won_staging.take(),
        )
    });
    if stack.is_empty() {
        // close what was up, so that a screen opening again starts fresh
        RUNTIME.with_borrow_mut(|slot| {
            if let Some(rt) = slot.as_mut() {
                rt.arrange(&[]);
            }
        });
        return;
    }
    RUNTIME.with_borrow_mut(|slot| {
        let rt = slot.get_or_insert_with(Runtime::new);
        for texts in opened {
            if let Err((id, problem)) = rt.open(texts) {
                debug_out(&format!(
                    "iced: the {}'s pictures did not load ({problem}); the toolkit draws it\n",
                    id.name()
                ));
                mailbox(|m| m.failed.insert(id));
            }
        }
        if let Some(snap) = updated_rmap {
            if let Some(r) = rt.find_layer(|s| match s {
                Screen::RandomMap(x) => Some(x),
                _ => None,
            }) {
                r.refresh_snapshot(*snap);
            }
        }
        if let Some(snap) = updated_fp {
            if let Some(f) = rt.find_layer(|s| match s {
                Screen::FilePicker(x) => Some(x),
                _ => None,
            }) {
                f.set_snapshot(snap);
            }
        }
        if let Some(snap) = updated_civ {
            if let Some(c) = rt.find_layer(|s| match s {
                Screen::CivBuilder(x) => Some(x),
                _ => None,
            }) {
                c.refresh_snapshot(*snap);
            }
        }
        if let Some(snap) = updated_hud {
            if let Some(h) = rt.find_layer(|s| match s {
                Screen::Hud(x) => Some(x),
                _ => None,
            }) {
                h.set_snapshot(*snap);
            }
        }
        if let Some(snap) = updated_save {
            if let Some(s) = rt.find_layer(|s| match s {
                Screen::SaveGame(x) => Some(x),
                _ => None,
            }) {
                s.refresh_list(snap);
            }
        }
        if let Some(snap) = updated_dip {
            if let Some(d) = rt.find_layer(|s| match s {
                Screen::Diplomacy(x) => Some(x),
                _ => None,
            }) {
                d.set_snapshot(*snap);
            }
        }
        if let Some(snap) = updated_se {
            if let Some(se) = rt.find_layer(|s| match s {
                Screen::ScenarioEditor(x) => Some(x),
                _ => None,
            }) {
                se.refresh_snapshot(*snap);
            }
        }
        if let Some(snap) = updated_cc {
            if let Some(c) = rt.find_layer(|s| match s {
                Screen::CustomCampaign(x) => Some(x),
                _ => None,
            }) {
                c.set_snapshot(snap);
            }
        }
        if let Some(snap) = updated_cs {
            if let Some(c) = rt.find_layer(|s| match s {
                Screen::CampaignScenario(x) => Some(x),
                _ => None,
            }) {
                c.refresh_snapshot(*snap);
            }
        }
        if let Some(snap) = updated_civ_choice {
            if let Some(c) = rt.find_layer(|s| match s {
                Screen::CivChoice(x) => Some(x),
                _ => None,
            }) {
                c.set_snapshot(snap);
            }
        }
        if let Some(snap) = updated_splash {
            if let Some(s) = rt.find_layer(|s| match s {
                Screen::Splash(x) => Some(x),
                _ => None,
            }) {
                s.set_snapshot(snap);
            }
        }
        if let Some(snap) = updated_editor_sub {
            if let Some(e) = rt.find_layer(|s| match s {
                Screen::EditorSubscreens(x) => Some(x),
                _ => None,
            }) {
                e.set_snapshot(*snap);
            }
        }
        if let Some(snap) = updated_camp_ed {
            if let Some(c) = rt.find_layer(|s| match s {
                Screen::CampaignEditor(x) => Some(x),
                _ => None,
            }) {
                c.set_snapshot(*snap);
            }
        }
        if let Some(snap) = updated_editor_triggers {
            if let Some(et) = rt.find_layer(|s| match s {
                Screen::EditorTriggers(x) => Some(x),
                _ => None,
            }) {
                et.refresh_snapshot(*snap);
            }
        }
        if let Some(snap) = updated_lan_lobby {
            if let Some(l) = rt.find_layer(|s| match s {
                Screen::LanLobby(x) => Some(x),
                _ => None,
            }) {
                l.refresh_snapshot(*snap);
            }
        }
        if let Some(snap) = updated_won_internet {
            if let Some(w) = rt.find_layer(|s| match s {
                Screen::WonInternet(x) => Some(x),
                _ => None,
            }) {
                w.refresh_snapshot(*snap);
            }
        }
        if let Some(snap) = updated_won_dialogs {
            if let Some(w) = rt.find_layer(|s| match s {
                Screen::WonDialogs(x) => Some(x),
                _ => None,
            }) {
                w.set_snapshot(*snap);
            }
        }
        if let Some(snap) = updated_won_staging {
            if let Some(w) = rt.find_layer(|s| match s {
                Screen::WonStaging(x) => Some(x),
                _ => None,
            }) {
                w.refresh_snapshot(*snap);
            }
        }
        let before: Vec<ScreenId> = rt.layers.iter().map(Screen::id).collect();
        rt.arrange(&stack);
        let now: Vec<ScreenId> = rt.layers.iter().map(Screen::id).collect();
        if now != before {
            debug_out(&format!(
                "iced: layers {now:?} (stack {stack:?})
"
            ));
        }
        let Some(bottom) = rt.layers.first().map(Screen::id) else { return };
        for (event, at) in events {
            match at {
                Some(point) => rt.overlay.push_at([event], point),
                None => rt.overlay.push(event),
            }
        }
        let mut messages = Vec::new();
        let mut logical_size = Size::ZERO;
        // Poll Renderer R3.8's persistent GPU minimap (`Renderer::minimap()`) before acquiring `draw_overlay`'s lock.
        let editor_mm_frac = (
            scenario_editor::RECT_MINIMAP[2] - scenario_editor::RECT_MINIMAP[0],
            scenario_editor::RECT_MINIMAP[3] - scenario_editor::RECT_MINIMAP[1],
        );
        for layer in &mut rt.layers {
            match layer {
                Screen::Hud(h) => {
                    let (rw, rh) = h.minimap_rect_frac();
                    match crate::rts::frame::poll_gpu_minimap(h.gpu_minimap_revision(), rw, rh) {
                        crate::rts::frame::GpuMinimapView::Inactive => h.clear_gpu_minimap(),
                        crate::rts::frame::GpuMinimapView::Unchanged => {}
                        crate::rts::frame::GpuMinimapView::Updated {
                            revision,
                            view,
                            camera_lines,
                            show_camera_lines,
                        } => {
                            h.set_gpu_minimap(
                                revision,
                                hud::MinimapSnapshot::from_gpu_view(view, revision, camera_lines, show_camera_lines),
                            );
                        }
                    }
                }
                Screen::ScenarioEditor(se) => match crate::rts::frame::poll_gpu_minimap(
                    se.gpu_minimap_revision(),
                    editor_mm_frac.0,
                    editor_mm_frac.1,
                ) {
                    crate::rts::frame::GpuMinimapView::Inactive => se.clear_gpu_minimap(),
                    crate::rts::frame::GpuMinimapView::Unchanged => {}
                    crate::rts::frame::GpuMinimapView::Updated { revision, view, camera_lines, show_camera_lines } => {
                        se.set_gpu_minimap(
                            revision,
                            hud::MinimapSnapshot::from_gpu_view(view, revision, camera_lines, show_camera_lines),
                        );
                    }
                },
                Screen::EditorTriggers(et) => match crate::rts::frame::poll_gpu_minimap(
                    et.gpu_minimap_revision(),
                    editor_mm_frac.0,
                    editor_mm_frac.1,
                ) {
                    crate::rts::frame::GpuMinimapView::Inactive => et.clear_gpu_minimap(),
                    crate::rts::frame::GpuMinimapView::Unchanged => {}
                    crate::rts::frame::GpuMinimapView::Updated { revision, view, camera_lines, show_camera_lines } => {
                        et.set_gpu_minimap(
                            revision,
                            hud::MinimapSnapshot::from_gpu_view(view, revision, camera_lines, show_camera_lines),
                        );
                    }
                },
                _ => {}
            }
        }
        let (layers, overlay) = (&rt.layers, &mut rt.overlay);
        crate::rts::frame::overlay(&mut |t| {
            let target = ee_iced::Target {
                adapter: t.adapter,
                device: t.device,
                queue: t.queue,
                view: t.view,
                format: t.format,
                physical: t.physical,
                logical: t.logical,
            };
            logical_size = Size::new(t.logical.0 as f32, t.logical.1 as f32);
            messages =
                overlay.frame(&target, Point::new(pointer.x, pointer.y), bottom.backdrop(), &mut clipboard, |size| {
                    layers
                        .iter()
                        .map(|s| ee_iced::overlay::Layer { key: s.id().layer(), element: s.view(size) })
                        .collect()
                });
        });
        let probed = rt.overlay.probed().to_vec();
        let text_focused = rt.overlay.text_focused();
        let focusable_bounds = rt.overlay.focusable_bounds().to_vec();
        let Some(screen) = rt.layers.last_mut() else { return };
        let sent: Vec<ScreenAction> = messages.into_iter().flat_map(|m| screen.update(m)).collect();
        let hud_hit_rects = match screen {
            Screen::Hud(h) => h.hit_rects(logical_size),
            Screen::ScenarioEditor(se) => se.hit_rects(logical_size),
            Screen::EditorTriggers(et) => et.hit_rects(logical_size),
            Screen::EditorSubscreens(e) => e.hit_rects(logical_size),
            _ => Vec::new(),
        };
        let drawn_top = stack.last().copied();
        mailbox(|m| {
            if m.stack.last().copied() == drawn_top {
                m.outbox.extend(sent);
                // Preserve synchronous focus update if a newer left-click arrived while this frame was drawing.
                let pending_click = m.events.iter().any(|(e, _)| {
                    matches!(e, Event::Mouse(iced_core::mouse::Event::ButtonPressed(iced_core::mouse::Button::Left)))
                });
                if !pending_click {
                    m.text_focused = text_focused;
                }
                m.focusable_bounds = focusable_bounds;
                if clipboard.copied.is_some() {
                    m.clipboard_out = clipboard.copied.take();
                }
                m.probed = probed;
                m.hud_hit_rects = hud_hit_rects;
            }
        });
    });
}

/// The fixture's `ui-state.txt` lines for the screen: `iced <n> <key> <x> <y> <width> <height>` (the game's pixels).
pub fn fixture_lines() -> String {
    #[cfg(not(test))]
    let live_form = top_form().1;
    mailbox(|m| {
        if m.stack.is_empty() {
            return String::new();
        }
        #[cfg(not(test))]
        if m.top_form != live_form && !m.stack.last().is_some_and(|&s| won::is_lobby_screen(s)) {
            return String::new();
        }
        m.probed
            .iter()
            .enumerate()
            .map(|(n, p)| {
                let b = p.bounds;
                format!("iced {n} {} {} {} {} {}\n", p.key, b.x.round(), b.y.round(), b.width.round(), b.height.round())
            })
            .collect()
    })
}

/// The fixture's `iclick <form> <n>`: a left click at the centre of the top screen's probed widget `n`.
pub fn fixture_click(form: u32, n: usize) -> bool {
    mailbox(|m| {
        if form == 0 || m.stack.is_empty() || m.top_form != form {
            return false;
        }
        let Some(centre) = m.probed.get(n).map(|p| p.bounds.center()) else { return false };
        m.events.extend(ee_iced::events::click_at(centre).into_iter().map(|e| (e, Some(centre))));
        true
    })
}

/// The characters the fixture's `itype` clear deletes (more than any input takes).
const MAX_FIXTURE_CLEAR: usize = 64;

/// The fixture's `itype`: a character typed into the focused input of the top screen `form` (a key press with its
/// text), or, for `None`, the input's text deleted (End, then Backspace); false when `form` is not on top.
pub fn fixture_type(form: u32, ch: Option<char>) -> bool {
    use iced_core::keyboard::{self, key, Key, Location, Modifiers};
    let press = |key: Key, text: Option<&str>| {
        Event::Keyboard(keyboard::Event::KeyPressed {
            key: key.clone(),
            modified_key: key,
            physical_key: key::Physical::Unidentified(key::NativeCode::Unidentified),
            location: Location::Standard,
            modifiers: Modifiers::empty(),
            text: text.map(Into::into),
            repeat: false,
        })
    };
    let events: Vec<Event> = match ch {
        Some(c) => {
            let s = c.to_string();
            vec![press(Key::Character(s.as_str().into()), Some(&s))]
        }
        // the cursor to the end, then the text deleted back to its start (a select-all's Ctrl+A needs the key's
        // physical code, which a typed event has not)
        None => std::iter::once(press(Key::Named(key::Named::End), None))
            .chain((0..MAX_FIXTURE_CLEAR).map(|_| press(Key::Named(key::Named::Backspace), None)))
            .collect(),
    };
    mailbox(|m| {
        if form == 0 || m.stack.is_empty() || m.top_form != form {
            return false;
        }
        m.events.extend(events.into_iter().map(|e| (e, None)));
        true
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn every_toolkit_form_names_its_screen_and_the_pseudo_screens_have_none() {
        // the screens that are toolkit forms of their own: the form names the screen again
        for screen in ALL_SCREENS {
            let Some(form) = screen.toolkit_form() else { continue };
            match screen {
                // the editor's sub-dialogs replace the editor's form: the form names the main shell (screen_for picks)
                ScreenId::EditorSubscreens => assert_eq!(ScreenId::from_form(form), Some(ScreenId::ScenarioEditor)),
                _ => assert_eq!(ScreenId::from_form(form), Some(screen), "{screen:?}"),
            }
        }
        // no toolkit form of their own: drawn over the editor's form, or the lobbies' (no form)
        for screen in [ScreenId::EditorTriggers, ScreenId::WonDialogs, ScreenId::WonStaging] {
            assert_eq!(screen.toolkit_form(), None, "{screen:?}");
        }
        // the scenario editor's form is u32::MAX (past the old 64-bit mask, which dropped it: drawn twice)
        assert_eq!(ScreenId::ScenarioEditor.toolkit_form(), Some(u32::MAX));
        assert_eq!(ScreenId::from_form(0), None);
        assert_eq!(ScreenId::from_form(999), None);
    }

    #[test]
    fn iced_draws_the_forms_of_the_enabled_screens_unless_the_toolkit_must() {
        let forms = |enabled: &[ScreenId], toolkit_drawn: &[u32]| {
            iced_drawn_forms(enabled.iter().copied(), toolkit_drawn).into_iter().collect::<Vec<_>>()
        };
        // the scenario editor's form (u32::MAX) with its main shell or with its sub-dialogs on
        assert_eq!(forms(&[ScreenId::ScenarioEditor], &[]), [FORM_SCENARIO_EDITOR]);
        assert_eq!(forms(&[ScreenId::EditorSubscreens], &[]), [FORM_SCENARIO_EDITOR]);
        // the triggers dialog alone: drawn over the toolkit's editor, which stays the toolkit's
        assert!(forms(&[ScreenId::EditorTriggers], &[]).is_empty());
        // a form under a toolkit form is the toolkit's
        assert_eq!(forms(&[ScreenId::Hud, ScreenId::PauseMenu], &[FORM_MAIN_GAME]), [FORM_PAUSE_MENU]);
        assert_eq!(
            forms(&ALL_SCREENS, &[]).len(),
            ALL_SCREENS.iter().filter_map(|s| s.toolkit_form()).collect::<BTreeSet<_>>().len()
        );
    }

    /// A runtime whose main menu and single player pictures are the tests' (no files, no fonts from disk).
    fn runtime_with_menus() -> (Runtime, main_menu::Assets, single_player::Assets) {
        let mut rt = Runtime::new();
        rt.fonts_loaded = true;
        let (menu, single) = (main_menu::Assets::synthetic(), single_player::Assets::synthetic());
        rt.main_menu_assets = Some(menu.clone());
        rt.single_player_assets = Some(single.clone());
        (rt, menu, single)
    }

    #[test]
    fn a_screen_change_replaces_the_screen_and_preloads_only_the_new_pictures() {
        let (mut rt, menu, single) = runtime_with_menus();
        rt.open(OpenedTexts::MainMenu(main_menu::Texts::default())).expect("opens");
        assert!(matches!(rt.layers.as_slice(), [Screen::MainMenu(_)]));
        assert_eq!(pictures(&rt), menu.preload_images());

        rt.open(OpenedTexts::SinglePlayer(single_player::Texts::default())).expect("opens");
        rt.arrange(&[ScreenId::SinglePlayer]);
        assert!(matches!(rt.layers.as_slice(), [Screen::SinglePlayer(_)]), "the main menu is gone");
        rt.overlay.reset_layer(ScreenId::MainMenu);
        assert_eq!(
            pictures(&rt),
            single.preload_images(),
            "the main menu's background is not uploaded for the single player menu"
        );

        // the same screen again (new texts): its picture is held again, once
        rt.open(OpenedTexts::SinglePlayer(single_player::Texts::default())).expect("opens");
        assert_eq!(pictures(&rt), single.preload_images());
    }

    /// The pictures waiting for the next frame's upload.
    fn pictures(rt: &Runtime) -> Vec<iced_core::image::Handle> {
        rt.overlay.pending_preloads().iter().map(|(_, h)| h.clone()).collect()
    }

    #[test]
    fn the_hud_stays_under_a_dialog_and_comes_back_alone() {
        let mut rt = Runtime::new();
        rt.fonts_loaded = true;
        rt.hud_assets = Some(hud::Assets::synthetic());
        rt.chat_log_assets = Some(chat_log::Assets::synthetic());
        rt.open(OpenedTexts::Hud(Box::default())).expect("opens");
        rt.open(OpenedTexts::ChatLog(chat_log::Texts::default())).expect("opens");
        rt.arrange(&[ScreenId::Hud, ScreenId::ChatLog]);
        assert!(matches!(rt.layers.as_slice(), [Screen::Hud(_), Screen::ChatLog(_)]), "HUD, then the chat log");
        rt.arrange(&[ScreenId::Hud]);
        assert!(matches!(rt.layers.as_slice(), [Screen::Hud(_)]), "the chat log closed, the HUD stays");
        rt.arrange(&[]);
        assert!(rt.layers.is_empty());
    }

    /// A visible toolkit form of the tests: its id, and whether its iced screen is on.
    fn screen_of(&(id, on): &(u32, bool)) -> Option<ScreenId> {
        ScreenId::from_form(id).filter(|_| on)
    }

    #[test]
    fn the_iced_layers_are_the_run_of_iced_forms_at_the_top() {
        // the HUD with the pause menu over it, both iced: both layers, bottom first
        let split = split_stack(&[(FORM_MAIN_GAME, true), (FORM_PAUSE_MENU, true)], screen_of);
        assert_eq!(split.iced.iter().map(|l| l.0).collect::<Vec<_>>(), [ScreenId::Hud, ScreenId::PauseMenu]);
        assert!(split.toolkit_drawn.is_empty());

        // the iced HUD under the toolkit's pause menu: iced draws nothing, the toolkit draws the HUD as well
        let split = split_stack(&[(FORM_MAIN_GAME, true), (FORM_PAUSE_MENU, false)], screen_of);
        assert!(split.iced.is_empty());
        assert_eq!(split.toolkit_drawn, [(FORM_MAIN_GAME, true)]);

        // the toolkit's HUD under the iced pause menu: the pause menu alone
        let split = split_stack(&[(FORM_MAIN_GAME, false), (FORM_PAUSE_MENU, true)], screen_of);
        assert_eq!(split.iced.iter().map(|l| l.0).collect::<Vec<_>>(), [ScreenId::PauseMenu]);
        assert!(split.toolkit_drawn.is_empty());

        // the civilization builder and its name dialog: one layer, named by the top form
        let split = split_stack(&[(FORM_CIV_BUILDER, true), (FORM_CIV_NAME, true)], screen_of);
        assert_eq!(split.iced.iter().map(|l| l.0).collect::<Vec<_>>(), [ScreenId::CivName]);

        // nothing up
        assert!(split_stack(&[], screen_of).iced.is_empty());
    }

    #[test]
    fn a_covering_screen_takes_every_click_and_the_hud_only_those_on_its_panels() {
        use iced_core::mouse::{Button, Event as M};
        let (press, release, wheel) = (
            Event::Mouse(M::ButtonPressed(Button::Left)),
            Event::Mouse(M::ButtonReleased(Button::Left)),
            Event::Mouse(M::WheelScrolled { delta: iced_core::mouse::ScrollDelta::Lines { x: 0.0, y: 1.0 } }),
        );
        let mut captured = false;
        assert!(takes_mouse(false, &press, false, &mut captured), "a dialog takes clicks anywhere");
        assert!(takes_mouse(false, &wheel, false, &mut captured));

        assert!(!takes_mouse(true, &press, false, &mut captured), "the world gets a click off the HUD's panels");
        assert!(!takes_mouse(true, &release, false, &mut captured));
        assert!(takes_mouse(true, &press, true, &mut captured), "a press on a panel is the HUD's");
        assert!(takes_mouse(true, &release, false, &mut captured), "and so is its release, wherever it is");
        assert!(!captured);
        assert!(takes_mouse(true, &wheel, true, &mut captured));
        assert!(!takes_mouse(true, &wheel, false, &mut captured));
    }

    #[test]
    fn the_editor_sub_dialogs_cover_only_the_tabs_that_cover_the_game_view() {
        // (triggers tab, a sub-dialog tab, the main shell on)
        assert_eq!(editor_screen(true, true, true), Some(ScreenId::EditorTriggers));
        assert_eq!(editor_screen(false, true, false), Some(ScreenId::EditorSubscreens));
        assert_eq!(editor_screen(false, true, true), Some(ScreenId::EditorSubscreens));
        // a map-editing tab (terrain, units): the main shell, or the toolkit's editor, never the sub-dialogs
        assert_eq!(editor_screen(false, false, true), Some(ScreenId::ScenarioEditor));
        assert_eq!(editor_screen(false, false, false), None);
        // the tabs that cover the game view (`editor_form.rs`: only Players and Instructions have `full_view: true`)
        use crate::screens::editor_groups::{TAB_INSTRUCTIONS, TAB_MAP, TAB_PLAYERS, TAB_TERRAIN, TAB_UNITS};
        for tab in [TAB_PLAYERS, TAB_INSTRUCTIONS] {
            assert!(editor_subscreens::is_subscreen_tab(tab as usize));
        }
        for tab in [TAB_MAP, TAB_TERRAIN, TAB_UNITS] {
            assert!(!editor_subscreens::is_subscreen_tab(tab as usize));
        }
    }

    #[test]
    fn a_batch_of_actions_stops_when_one_changes_the_screen() {
        // the screen stays: every action runs
        let mut ran = Vec::new();
        assert_eq!(run_batch(vec![1, 2, 3], ScreenId::SaveGame, || Some(ScreenId::SaveGame), |a| ran.push(a)), 0);
        assert_eq!(ran, [1, 2, 3]);

        // the first action closes the dialog (the HUD is on top again): the rest are not run on the closed form
        let mut ran = Vec::new();
        let top = std::cell::Cell::new(ScreenId::SaveGame);
        let dropped = run_batch(
            vec![1, 2, 3],
            ScreenId::SaveGame,
            || Some(top.get()),
            |a| {
                ran.push(a);
                top.set(ScreenId::Hud);
            },
        );
        assert_eq!((ran.as_slice(), dropped), (&[1][..], 2));

        // nothing up any more
        let mut ran = Vec::new();
        assert_eq!(run_batch(vec![1, 2], ScreenId::PauseMenu, || None, |a| ran.push(a)), 1);
        assert_eq!(ran, [1]);
    }

    #[test]
    fn a_screen_set_holds_each_screen_once_and_the_civ_builder_as_one() {
        let mut set = ScreenSet::default();
        assert!(ALL_SCREENS.iter().all(|&s| !set.contains(s)));
        set.insert(ScreenId::WonStaging);
        set.insert(ScreenId::CivSave);
        assert!(set.contains(ScreenId::WonStaging));
        // the builder's forms fail together (one screen draws them)
        for civ in [ScreenId::CivBuilder, ScreenId::CivName, ScreenId::CivSave, ScreenId::CivLoad] {
            assert!(set.contains(civ), "{civ:?}");
        }
        let others = ALL_SCREENS.iter().filter(|&&s| set.contains(s)).count();
        assert_eq!(others, 5);
        // every layer its own bit: 32 screens, the builder's four forms one layer
        let bits: BTreeSet<u64> = ALL_SCREENS.iter().map(|&s| ScreenSet::bit(s)).collect();
        assert_eq!(bits.len(), 29);
    }

    #[test]
    fn the_tests_text_uses_only_the_built_in_faces() {
        theme::load_test_fonts();
        let faces = ee_iced::font_faces();
        assert!(faces.iter().all(|(_, from_bytes)| *from_bytes), "no face from the machine: {faces:?}");
        for family in ["Liberation Sans", "Liberation Serif"] {
            assert!(faces.iter().any(|(f, _)| f == family), "{family} is built in (theme::sans / theme::serif)");
        }
    }

    #[test]
    fn keys_go_to_the_game_unless_a_text_input_has_the_focus() {
        use iced_core::keyboard::{key::Named, Event as K, Key, Location, Modifiers};
        let key = |named| {
            Event::Keyboard(K::KeyPressed {
                key: Key::Named(named),
                modified_key: Key::Named(named),
                physical_key: iced_core::keyboard::key::Physical::Unidentified(
                    iced_core::keyboard::key::NativeCode::Unidentified,
                ),
                location: Location::Standard,
                modifiers: Modifiers::empty(),
                text: None,
                repeat: false,
            })
        };
        let typed = Event::InputMethod(iced_core::input_method::Event::Commit("a".into()));
        let focus = Event::Window(iced_core::window::Event::Unfocused);
        let deliver_only = KeyRoute { deliver: true, consume: false };
        let both = KeyRoute { deliver: true, consume: true };

        // no iced screen: the game's
        assert_eq!(key_route(false, false, &key(Named::Enter)), KeyRoute { deliver: false, consume: false });
        // a screen up, nothing focused (the HUD in play): the screen sees it, the game's hot keys still work
        assert_eq!(key_route(true, false, &key(Named::F3)), deliver_only);
        assert_eq!(key_route(true, false, &typed), deliver_only);
        // a focused text input: typing and Enter are the input's
        assert_eq!(key_route(true, true, &typed), both);
        assert_eq!(key_route(true, true, &key(Named::Enter)), both);
        assert_eq!(key_route(true, true, &key(Named::Backspace)), both);
        // Escape still reaches the toolkit's form (its cancel), and the window's focus is everyone's
        assert_eq!(key_route(true, true, &key(Named::Escape)), deliver_only);
        assert_eq!(key_route(true, true, &focus), deliver_only);
    }

    #[test]
    fn the_screens_clipboard_reads_the_paste_and_keeps_the_copy() {
        use iced_core::clipboard::{Clipboard, Kind};
        let mut clipboard = MailboxClipboard { pasted: Some("pasted".into()), copied: None };
        assert_eq!(clipboard.read(Kind::Standard).as_deref(), Some("pasted"));
        assert_eq!(clipboard.read(Kind::Primary), None);
        clipboard.write(Kind::Standard, "copied".into());
        clipboard.write(Kind::Primary, "ignored".into());
        assert_eq!(clipboard.copied.as_deref(), Some("copied"));
    }

    #[test]
    fn the_hud_and_the_editors_pass_clicks_through() {
        for screen in [ScreenId::Hud, ScreenId::ScenarioEditor, ScreenId::EditorTriggers, ScreenId::EditorSubscreens] {
            assert!(screen.passes_through(), "{screen:?}");
        }
        for screen in [ScreenId::PauseMenu, ScreenId::MainMenu, ScreenId::Diplomacy] {
            assert!(!screen.passes_through(), "{screen:?}");
        }
        assert_eq!(ScreenId::CivSave.layer(), ScreenId::CivBuilder.layer());
        assert_ne!(ScreenId::LoadSave.layer(), ScreenId::ScenarioPicker.layer());
    }

    #[test]
    fn menus_draw_over_a_cleared_backdrop_and_in_game_screens_over_the_frame() {
        use ee_iced::overlay::Backdrop;
        let clear = Backdrop::Clear(iced_core::Color::BLACK);
        for menu in [ScreenId::MainMenu, ScreenId::SinglePlayer, ScreenId::RandomMap, ScreenId::Settings] {
            assert_eq!(menu.backdrop(), clear, "{menu:?}");
        }
        for over_the_game in [
            ScreenId::Hud,
            ScreenId::PauseMenu,
            ScreenId::ChatInput,
            ScreenId::ChatLog,
            ScreenId::Diplomacy,
            ScreenId::ScenarioEditor,
            ScreenId::EditorSubscreens,
            ScreenId::EditorTriggers,
        ] {
            assert_eq!(over_the_game.backdrop(), Backdrop::Keep, "{over_the_game:?}");
        }
    }

    #[test]
    fn every_screen_with_a_full_screen_background_preloads_it() {
        assert_eq!(main_menu::Assets::synthetic().preload_images().len(), 1);
        assert_eq!(single_player::Assets::synthetic().preload_images().len(), 1);
        assert_eq!(random_map::Assets::synthetic().preload_images().len(), 1);
        assert_eq!(post_game::Assets::synthetic().preload_images().len(), 2);
    }

    #[test]
    fn screen_action_click_sound_classification() {
        assert!(ScreenAction::Event(1).plays_click_sound());
        assert!(ScreenAction::Settings(settings::Action::Event(1)).plays_click_sound());
        assert!(ScreenAction::PauseMenuEvent(1).plays_click_sound());
        assert!(ScreenAction::SaveLoadEvent(1).plays_click_sound());
        assert!(!ScreenAction::SetEditText { control: 1, text: "hi".into() }.plays_click_sound());
        assert!(!ScreenAction::Settings(settings::Action::SetRange { control: 1, value: 50 }).plays_click_sound());
        assert!(!ScreenAction::ListSelect { form: 1, control: 1, line: 0 }.plays_click_sound());
        assert!(!ScreenAction::PlaySound(theme::BUTTON_DOWN_SOUND).plays_click_sound());
        assert!(ScreenAction::WonInternet(won_internet::Action::RefreshGames).plays_click_sound());
        assert!(ScreenAction::WonDialogs(won_dialogs::Action::DismissDialog).plays_click_sound());
        assert!(ScreenAction::WonStaging(won_staging::Action::LaunchGame).plays_click_sound());
        assert!(!ScreenAction::WonStaging(won_staging::Action::SendChat("hi".into())).plays_click_sound());
    }

    #[test]
    fn first_keystroke_after_clicking_text_input_does_not_fire_game_hotkey() {
        use iced_core::keyboard::{self, key, Key, Location, Modifiers};
        use iced_core::mouse;

        let input_bounds = vec![Rectangle { x: 100.0, y: 200.0, width: 240.0, height: 28.0 }];
        let mut text_focused = false;

        let hotkey_a = Event::Keyboard(keyboard::Event::KeyPressed {
            key: Key::Character("a".into()),
            modified_key: Key::Character("a".into()),
            physical_key: key::Physical::Unidentified(key::NativeCode::Unidentified),
            location: Location::Standard,
            modifiers: Modifiers::empty(),
            text: Some("a".into()),
            repeat: false,
        });

        // Before clicking the text input, pressing 'a' is NOT consumed (game hotkey fires).
        let before = key_route(true, text_focused, &hotkey_a);
        assert!(!before.consume);

        // Clicking inside the text input updates `text_focused` synchronously before the next frame draws.
        let click = Event::Mouse(mouse::Event::ButtonPressed(mouse::Button::Left));
        update_focus_on_mouse(&click, Point::new(150.0, 214.0), &input_bounds, &mut text_focused);
        assert!(text_focused, "clicking inside text input must focus synchronously");

        // The very first keystroke in the same frame MUST be consumed so it does not fire a game hotkey!
        let first_key = key_route(true, text_focused, &hotkey_a);
        assert!(first_key.deliver && first_key.consume, "first keystroke must be consumed by text input");

        // Clicking outside the text input clears `text_focused` synchronously so hotkeys resume.
        update_focus_on_mouse(&click, Point::new(10.0, 10.0), &input_bounds, &mut text_focused);
        assert!(!text_focused);
        assert!(!key_route(true, text_focused, &hotkey_a).consume);
    }
}
