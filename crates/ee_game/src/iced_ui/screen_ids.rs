//! The screens iced draws: which lie over which, where each stands, and the numbers of their forms in the database.

#[cfg(not(target_os = "unknown"))]
use super::*;

/// Screens implemented in iced.
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Hash)]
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
    /// The number of the screen's form: its row of `dbuiforms.csv`, whose controls and fonts the screen reads. The live
    /// tests, EE-SIM and the mods' scripts name a screen by it. The screens past the database have numbers of their own,
    /// and the editor's sub-dialogs the editor's. `None` for a screen that never was a form: the scenario editor's
    /// triggers dialog and the lobbies' staging room and dialogs.
    pub const fn toolkit_form(self) -> Option<u32> {
        Some(match self {
            ScreenId::MainMenu => 12,
            ScreenId::SinglePlayer => 6,
            ScreenId::Settings => 5,
            ScreenId::RandomMap => 26,
            ScreenId::Campaign => 8,
            ScreenId::LoadSave => 13,
            ScreenId::InGameLoad => 4,
            ScreenId::ScenarioPicker => 20,
            ScreenId::PauseMenu => 28,
            ScreenId::ChatLog => 29,
            ScreenId::PostGame => 25,
            ScreenId::CivBuilder => 7,
            ScreenId::CivName => 15,
            ScreenId::CivSave => 16,
            ScreenId::CivLoad => 17,
            ScreenId::Hud => 11,
            ScreenId::SaveGame => 3,
            ScreenId::GameTools => 9,
            ScreenId::ScenarioIntro => 19,
            ScreenId::Diplomacy => 27,
            ScreenId::CustomCampaign => 34,
            ScreenId::CampaignScenario => 33,
            ScreenId::CivChoice => 35,
            ScreenId::ChatInput => 18,
            ScreenId::DebugSound => 22,
            ScreenId::ModForm => 0x7e00,
            ScreenId::Splash => 23,
            ScreenId::CampaignEditor => 24,
            ScreenId::LanLobby => 30,
            ScreenId::LobbyInternet => 31,
            ScreenId::ScenarioEditor | ScreenId::EditorSubscreens => u32::MAX,
            ScreenId::ModalDialog => u32::MAX - 1,
            ScreenId::EditorTriggers | ScreenId::LobbyDialogs | ScreenId::LobbyStaging => return None,
        })
    }

    /// The number the live tests, EE-SIM and the recordings have for the screen: its form's, or 0.
    pub fn number(self) -> u32 {
        self.toolkit_form().unwrap_or(0)
    }

    /// The screen of a form's number (the editor's is its main shell's: [`screen_for`] picks among its three screens).
    pub fn from_form(number: u32) -> Option<ScreenId> {
        ALL_SCREENS.into_iter().find(|screen| screen.toolkit_form() == Some(number))
    }

    /// The screen's layer in the overlay: the screen itself, but one for the civilization builder's four forms (one
    /// iced screen draws the builder and its dialogs).
    pub const fn layer(self) -> ScreenId {
        match self {
            ScreenId::CivName | ScreenId::CivSave | ScreenId::CivLoad => ScreenId::CivBuilder,
            other => other,
        }
    }

    /// Whether mouse events outside the screen's panels go on to the game (the HUD and the editors over the map:
    /// see their `hit_rects`).
    pub const fn passes_through(self) -> bool {
        matches!(self, ScreenId::Hud | ScreenId::ScenarioEditor | ScreenId::EditorTriggers | ScreenId::EditorSubscreens)
    }

    #[cfg(not(test))]
    pub const fn is_civ_builder(self) -> bool {
        matches!(self, ScreenId::CivBuilder | ScreenId::CivName | ScreenId::CivSave | ScreenId::CivLoad)
    }

    /// Whether the screen is model-backed: its toolkit form is never created, and it lives on the screen stack
    /// ([`nav`]). It has no off path.
    pub const fn is_model_backed(self) -> bool {
        !matches!(
            self,
            ScreenId::Hud
                | ScreenId::ScenarioEditor
                | ScreenId::EditorSubscreens
                | ScreenId::EditorTriggers
                | ScreenId::LanLobby
                | ScreenId::LobbyInternet
                | ScreenId::LobbyDialogs
                | ScreenId::LobbyStaging
        )
    }

    /// Whether the screen covers the whole frame (a menu: nothing under it shows, so it is drawn over a cleared
    /// backdrop and a screen before it cannot show through), or lies over the game's frame (the HUD and the in-game
    /// dialogs over the world, the editors over the map, the dialogs over a toolkit form).
    pub const fn covers_frame(self) -> bool {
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
    #[cfg(not(target_os = "unknown"))]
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
    #[cfg(not(target_os = "emscripten"))]
    pub fn backdrop(self) -> ee_iced::overlay::Backdrop {
        if self.covers_frame() {
            ee_iced::overlay::Backdrop::Clear(iced_core::Color::BLACK)
        } else {
            ee_iced::overlay::Backdrop::Keep
        }
    }

    pub fn name(self) -> &'static str {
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
#[cfg(not(target_os = "unknown"))]
pub(super) struct ScreenSet(u64);

const _: () = assert!(ALL_SCREENS.len() <= u64::BITS as usize, "a ScreenSet has a bit for every screen");

#[cfg(not(target_os = "unknown"))]
impl ScreenSet {
    pub const fn bit(screen: ScreenId) -> u64 {
        1 << screen.layer() as u32
    }

    pub fn insert(&mut self, screen: ScreenId) {
        self.0 |= Self::bit(screen);
    }

    #[cfg_attr(test, allow(dead_code))]
    pub const fn contains(self, screen: ScreenId) -> bool {
        self.0 & Self::bit(screen) != 0
    }
}
