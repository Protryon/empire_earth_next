//! The screens that can be open, and what each does with a frame, a click and a key.

use super::*;

/// The active iced screen instance on the graphics thread.
pub(in crate::iced_ui) enum Screen {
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
    DebugSound(Box<debug_sound::Panel>),
    Splash(Box<splash::SplashScreen>),
    EditorSubscreens(Box<editor_subscreens::EditorSubscreensScreen>),
    CampaignEditor(Box<campaign_editor::CampaignEditorScreen>),
    EditorTriggers(Box<editor_triggers::EditorTriggersScreen>),
    LanLobby(Box<lan_lobby::LanLobbyScreen>),
    LobbyInternet(Box<lobby_internet::LobbyRootScreen>),
    LobbyDialogs(Box<lobby_dialogs::LobbyDialogsScreen>),
    LobbyStartupError(lobby_dialogs::StartupError),
    LobbyStaging(Box<lobby_staging::LobbyStagingScreen>),
    ModalDialog(Box<modal_dialog::ModalDialogScreen>),
    ModForm(Box<mod_form::ModForm>),
}

impl Screen {
    pub(super) fn id(&self) -> ScreenId {
        match self {
            Screen::MainMenu(_) => ScreenId::MainMenu,
            Screen::SinglePlayer(_) => ScreenId::SinglePlayer,
            Screen::Settings(_) => ScreenId::Settings,
            Screen::RandomMap(_) => ScreenId::RandomMap,
            Screen::Campaign(_) => ScreenId::Campaign,
            Screen::FilePicker(f) => match f.kind() {
                file_picker::FilePickerKind::LoadGame => ScreenId::LoadSave,
                file_picker::FilePickerKind::InGameLoad => ScreenId::InGameLoad,
                file_picker::FilePickerKind::Scenario => ScreenId::ScenarioPicker,
            },
            Screen::PauseMenu(_) => ScreenId::PauseMenu,
            Screen::ChatLog(_) => ScreenId::ChatLog,
            Screen::PostGame(_) => ScreenId::PostGame,
            Screen::CivBuilder(c) => c.active_form().screen(),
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
            Screen::DebugSound(_) => ScreenId::DebugSound,
            Screen::Splash(_) => ScreenId::Splash,
            Screen::EditorSubscreens(_) => ScreenId::EditorSubscreens,
            Screen::CampaignEditor(_) => ScreenId::CampaignEditor,
            Screen::EditorTriggers(_) => ScreenId::EditorTriggers,
            Screen::LanLobby(_) => ScreenId::LanLobby,
            Screen::LobbyInternet(_) => ScreenId::LobbyInternet,
            Screen::LobbyDialogs(_) | Screen::LobbyStartupError(_) => ScreenId::LobbyDialogs,
            Screen::LobbyStaging(_) => ScreenId::LobbyStaging,
            Screen::ModalDialog(_) => ScreenId::ModalDialog,
            Screen::ModForm(_) => ScreenId::ModForm,
        }
    }

    /// The pictures the overlay uploads before the screen's first frame (see `ee_iced::overlay`).
    pub(super) fn preload_images(&self) -> Vec<iced_core::image::Handle> {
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
            Screen::LanLobby(s) => s.preload_images(),
            Screen::LobbyInternet(s) => s.preload_images(),
            Screen::LobbyStaging(s) => s.preload_images(),
            Screen::PauseMenu(s) => s.preload_images(),
            // no full-screen picture (dialogs, the HUD, the editors), or screens whose large pictures are
            // preloaded via `Runtime::preload_images_for` from cached shared assets (editors, lobby dialogs)
            Screen::ChatLog(_)
            | Screen::Hud(_)
            | Screen::Diplomacy(_)
            | Screen::ScenarioEditor(_)
            | Screen::CustomCampaign(_)
            | Screen::CivChoice(_)
            | Screen::DebugSound(_)
            | Screen::ChatInput(_)
            | Screen::EditorSubscreens(_)
            | Screen::CampaignEditor(_)
            | Screen::EditorTriggers(_)
            | Screen::LobbyStartupError(_)
            | Screen::LobbyDialogs(_)
            | Screen::ModForm(_)
            | Screen::ModalDialog(_) => Vec::new(),
        }
    }

    pub(super) fn view(&self, size: Size) -> Element<'_, ScreenMessage> {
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
            Screen::DebugSound(c) => c.view::<ee_iced::Renderer>(size).map(ScreenMessage::DebugSound),
            Screen::ChatInput(c) => c.view::<ee_iced::Renderer>(size).map(ScreenMessage::ChatInput),
            Screen::Splash(s) => s.view::<ee_iced::Renderer>(size).map(ScreenMessage::Splash),
            Screen::EditorSubscreens(e) => e.view::<ee_iced::Renderer>(size).map(ScreenMessage::EditorSubscreens),
            Screen::CampaignEditor(c) => c.view::<ee_iced::Renderer>(size).map(ScreenMessage::CampaignEditor),
            Screen::EditorTriggers(et) => et.view::<ee_iced::Renderer>(size).map(ScreenMessage::EditorTriggers),
            Screen::LanLobby(l) => l.view::<ee_iced::Renderer>(size).map(ScreenMessage::LanLobby),
            Screen::LobbyInternet(w) => w.view::<ee_iced::Renderer>(size).map(ScreenMessage::LobbyInternet),
            Screen::LobbyStartupError(w) => w.view::<ee_iced::Renderer>(size).map(ScreenMessage::LobbyDialogs),
            Screen::LobbyDialogs(w) => w.view::<ee_iced::Renderer>(size).map(ScreenMessage::LobbyDialogs),
            Screen::LobbyStaging(w) => w.view::<ee_iced::Renderer>(size).map(ScreenMessage::LobbyStaging),
            Screen::ModalDialog(m) => m.view::<ee_iced::Renderer>(size).map(ScreenMessage::ModalDialog),
            Screen::ModForm(m) => m.view::<ee_iced::Renderer>(size).map(ScreenMessage::ModForm),
        }
    }

    /// The scale the frame is drawn at, for the screens whose text depends on it (the drop shadow's offset).
    pub(super) fn set_render_scale(&mut self, scale: f32) {
        match self {
            Screen::CampaignEditor(s) => s.set_render_scale(scale),
            Screen::FilePicker(s) => s.set_render_scale(scale),
            Screen::ModalDialog(s) => s.set_render_scale(scale),
            Screen::CampaignScenario(s) => s.set_render_scale(scale),
            Screen::ChatInput(s) => s.set_render_scale(scale),
            Screen::DebugSound(s) => s.set_render_scale(scale),
            Screen::ModForm(s) => s.set_render_scale(scale),
            Screen::ChatLog(s) => s.set_render_scale(scale),
            Screen::CivBuilder(s) => s.set_render_scale(scale),
            Screen::CivChoice(s) => s.set_render_scale(scale),
            Screen::CustomCampaign(s) => s.set_render_scale(scale),
            Screen::Diplomacy(s) => s.set_render_scale(scale),
            Screen::EditorSubscreens(s) => s.set_render_scale(scale),
            Screen::PauseMenu(s) => s.set_render_scale(scale),
            Screen::PostGame(s) => s.set_render_scale(scale),
            Screen::RandomMap(s) => s.set_render_scale(scale),
            Screen::ScenarioEditor(s) => s.set_render_scale(scale),
            Screen::Settings(s) => s.set_render_scale(scale),
            Screen::LobbyStaging(s) => s.set_render_scale(scale),
            Screen::LanLobby(s) => s.set_render_scale(scale),
            Screen::LobbyDialogs(s) => s.set_render_scale(scale),
            Screen::LobbyInternet(s) => s.set_render_scale(scale),
            Screen::Hud(s) => s.set_render_scale(scale),
            Screen::ScenarioIntro(s) => s.set_render_scale(scale),
            Screen::Splash(s) => s.set_render_scale(scale),
            _ => {}
        }
    }

    /// How long the game's pointer has rested and where it is, for the screens whose tool tips wait for it and
    /// show at it.
    pub(super) fn set_pointer_rest(&mut self, rested: std::time::Duration, pointer: Point) {
        match self {
            Screen::MainMenu(s) => s.set_pointer_rest(rested, pointer),
            Screen::SinglePlayer(s) => s.set_pointer_rest(rested, pointer),
            Screen::GameTools(s) => s.set_pointer_rest(rested, pointer),
            Screen::PostGame(s) => s.set_pointer_rest(rested, pointer),
            Screen::CivBuilder(s) => s.set_pointer_rest(rested, pointer),
            Screen::PauseMenu(s) => s.set_pointer_rest(rested, pointer),
            Screen::ModForm(s) => s.set_pointer_rest(rested, pointer),
            _ => {}
        }
    }

    /// The help delay of the screens with a help banner (their forms' `mHelpTextTimeDelay`).
    fn help_delay(&self) -> Option<super::super::theme::HelpDelay> {
        match self {
            Screen::MainMenu(_) => Some(main_menu::HELP_DELAY),
            Screen::SinglePlayer(_) => Some(single_player::HELP_DELAY),
            Screen::GameTools(_) => Some(game_tools::HELP_DELAY),
            Screen::PostGame(_) => Some(post_game::HELP_DELAY),
            Screen::CivBuilder(_) => Some(civ_builder::HELP_DELAY),
            Screen::PauseMenu(_) => Some(pause_menu::HELP_DELAY),
            Screen::ModForm(s) => Some(s.help_delay()),
            _ => None,
        }
    }

    /// Whether the screen shows its hovered control's help banner, the pointer at rest over it for `rested`.
    pub(in crate::iced_ui) fn help_shown(&self, rested: std::time::Duration) -> bool {
        self.help_delay().and_then(|d| d.shown(self.help_key(), rested)).is_some()
    }

    /// The hovered control whose help banner waits, for the screens with one.
    pub(super) fn help_key(&self) -> Option<super::super::theme::HelpKey> {
        match self {
            Screen::MainMenu(s) => s.help_key(),
            Screen::SinglePlayer(s) => s.help_key(),
            Screen::GameTools(s) => s.help_key(),
            Screen::PostGame(s) => s.help_key(),
            Screen::CivBuilder(s) => s.help_key(),
            Screen::PauseMenu(s) => s.help_key(),
            Screen::ModForm(s) => s.help_key(),
            _ => None,
        }
    }

    /// A message to the screen: its actions (each domain's glue, `actions/`).
    pub(super) fn update(&mut self, message: ScreenMessage) -> Vec<ScreenAction> {
        use super::super::actions::{editor, in_game, lobby, menus, post_game, setup};
        match (self, message) {
            (Screen::MainMenu(s), ScreenMessage::MainMenu(m)) => menus::main_menu(s, m),
            (Screen::SinglePlayer(s), ScreenMessage::SinglePlayer(m)) => menus::single_player(s, m),
            (Screen::Settings(s), ScreenMessage::Settings(m)) => menus::settings(s, m),
            (Screen::Campaign(s), ScreenMessage::Campaign(m)) => menus::campaign(s, m),
            (Screen::FilePicker(s), ScreenMessage::FilePicker(m)) => menus::file_picker(s, m),
            (Screen::SaveGame(s), ScreenMessage::SaveGame(m)) => menus::save_game(s, m),
            (Screen::ScenarioIntro(s), ScreenMessage::ScenarioIntro(m)) => menus::scenario_intro(s, m),
            (Screen::CustomCampaign(s), ScreenMessage::CustomCampaign(m)) => menus::custom_campaign(s, m),
            (Screen::CampaignScenario(s), ScreenMessage::CampaignScenario(m)) => menus::campaign_scenario(s, m),
            (Screen::Splash(s), ScreenMessage::Splash(m)) => menus::splash(s, m),
            (Screen::ModalDialog(s), ScreenMessage::ModalDialog(m)) => menus::modal_dialog(s, m),
            (Screen::GameTools(s), ScreenMessage::GameTools(m)) => s.actions(m),
            (Screen::RandomMap(s), ScreenMessage::RandomMap(m)) => setup::random_map(s, m),
            (Screen::CivBuilder(s), ScreenMessage::CivBuilder(m)) => setup::civ_builder(s, m),
            (Screen::CivChoice(s), ScreenMessage::CivChoice(m)) => setup::civ_choice(s, m),
            (Screen::PauseMenu(s), ScreenMessage::PauseMenu(m)) => in_game::pause_menu(s, m),
            (Screen::ChatLog(s), ScreenMessage::ChatLog(m)) => in_game::chat_log(s, m),
            (Screen::Hud(s), ScreenMessage::Hud(m)) => in_game::hud(s, m),
            (Screen::Diplomacy(s), ScreenMessage::Diplomacy(m)) => in_game::diplomacy(s, m),
            (Screen::DebugSound(s), ScreenMessage::DebugSound(m)) => in_game::debug_sound(s, m),
            (Screen::ModForm(s), ScreenMessage::ModForm(m)) => in_game::mod_form(s, m),
            (Screen::ChatInput(s), ScreenMessage::ChatInput(m)) => in_game::chat_input(s, m),
            (Screen::PostGame(s), ScreenMessage::PostGame(m)) => post_game::post_game(s, m),
            (Screen::ScenarioEditor(s), ScreenMessage::ScenarioEditor(m)) => editor::scenario_editor(s, m),
            (Screen::EditorSubscreens(s), ScreenMessage::EditorSubscreens(m)) => editor::editor_subscreens(s, m),
            (Screen::EditorTriggers(s), ScreenMessage::EditorTriggers(m)) => editor::editor_triggers(s, m),
            (Screen::CampaignEditor(s), ScreenMessage::CampaignEditor(m)) => editor::campaign_editor(s, m),
            (Screen::LanLobby(s), ScreenMessage::LanLobby(m)) => lobby::lan_lobby(s, m),
            (Screen::LobbyInternet(s), ScreenMessage::LobbyInternet(m)) => lobby::lobby_internet(s, m),
            (Screen::LobbyStartupError(_), ScreenMessage::LobbyDialogs(lobby_dialogs::Message::ErrorBack)) => {
                vec![lobby::LobbyAction::LobbyDialogs(lobby_dialogs::Action::DismissDialog).into()]
            }
            (Screen::LobbyDialogs(s), ScreenMessage::LobbyDialogs(m)) => lobby::lobby_dialogs(s, m),
            (Screen::LobbyStaging(s), ScreenMessage::LobbyStaging(m)) => lobby::lobby_staging(s, m),
            _ => Vec::new(),
        }
    }
}
