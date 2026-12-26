//! Graphics-thread iced screen instances, runtime, and per-frame rendering (`draw_frame`).

mod frame;
mod screen;

use std::rc::Rc;

use ee_iced::Element;
use iced_core::{Event, Point, Size};

use super::mailbox::{mailbox, OpenedTexts, ScreenAction, ScreenMessage};
use super::ui_db::UiDb;
use super::{
    campaign, campaign_editor, campaign_scenario, chat_input, chat_log, civ_builder, civ_choice, custom_campaign,
    debug_out, debug_sound, diplomacy, editor_subscreens, editor_triggers, file_picker, game_tools, hud, lan_lobby,
    lobby_dialogs, lobby_internet, lobby_staging, main_menu, mod_form, modal_dialog, pause_menu, post_game, random_map,
    save_game, scenario_editor, scenario_intro, settings, single_player, splash, theme, ScreenId,
};

#[cfg(test)]
pub(super) use frame::MailboxClipboard;
pub use frame::{draw_frame, FrameLeftovers};
pub(super) use screen::Screen;

/// Graphics-thread runtime: the iced overlay, cached per-screen assets, and the currently active screen.
pub(super) struct Runtime {
    #[cfg(not(test))]
    crossplay: Option<Box<super::crossplay::View>>,
    pub(super) overlay: ee_iced::Overlay<ScreenMessage, ScreenId>,
    pub(super) fonts_loaded: bool,
    pub(super) host_fallback_fonts: Vec<ee_iced::HostFallbackFont>,
    pub(super) main_menu_assets: Option<main_menu::Assets>,
    pub(super) single_player_assets: Option<single_player::Assets>,
    settings_assets: Option<settings::Assets>,
    random_map_assets: Option<random_map::Assets>,
    campaign_assets: Option<campaign::Assets>,
    file_picker_assets: Option<file_picker::Assets>,
    pause_menu_assets: Option<pause_menu::Assets>,
    pub(super) chat_log_assets: Option<chat_log::Assets>,
    post_game_assets: Option<post_game::Assets>,
    civ_builder_assets: Option<civ_builder::Assets>,
    pub(super) hud_assets: Option<hud::Assets>,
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
    lobby_internet_assets: Option<lobby_internet::Assets>,
    lobby_dialogs_assets: Option<lobby_dialogs::Assets>,
    lobby_staging_assets: Option<lobby_staging::Assets>,
    /// the UI database's forms, fonts and controls (`Data/db`, read when the first screen that needs them opens)
    ui_db: Option<Rc<UiDb>>,
    modal_dialog_assets: Option<modal_dialog::Assets>,
    /// the screens up, bottom first (as the mailbox's stack)
    pub(super) layers: Vec<Screen>,
    /// the hovered control and since when (the help banners' delay)
    rest: PointerRest,
}

/// The control the game's pointer is over and since when: the help banners' delay counts from it, as the toolkit's
/// form runs its help poll from `SetMouseOverControl` (`theme::HelpDelay`). Another control (or none), or a new top
/// screen (the form under was deactivated, its mouse-over cleared), starts the wait again; moving within the control
/// or pressing it does not.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub(super) struct PointerRest {
    top: Option<ScreenId>,
    over: Option<super::theme::HelpKey>,
    since_ms: u64,
}

impl PointerRest {
    /// The frame at `now_ms` (the platform's clock), `top` the top screen and `over` the control it hovers ->
    /// how long the pointer has rested over that control.
    pub(super) fn frame(
        &mut self,
        top: Option<ScreenId>,
        over: Option<super::theme::HelpKey>,
        now_ms: u64,
    ) -> std::time::Duration {
        if self.top != top || self.over != over {
            *self = PointerRest { top, over, since_ms: now_ms };
        }
        std::time::Duration::from_millis(now_ms.saturating_sub(self.since_ms))
    }
}

impl Runtime {
    pub(super) fn new() -> Self {
        Runtime {
            #[cfg(not(test))]
            crossplay: None,
            overlay: ee_iced::Overlay::new(theme::sans(iced_core::font::Weight::Normal), 16.0),
            fonts_loaded: false,
            host_fallback_fonts: Vec::new(),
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
            lobby_internet_assets: None,
            lobby_dialogs_assets: None,
            lobby_staging_assets: None,
            ui_db: None,
            modal_dialog_assets: None,
            layers: Vec::new(),
            rest: PointerRest::default(),
        }
    }

    /// The UI database (`Data/db`'s `dbuiforms`, `dbuifonts`, `dbuicontrols`, compiled once for this runtime).
    fn ui_db(&mut self) -> Result<Rc<UiDb>, String> {
        if let Some(db) = &self.ui_db {
            return Ok(db.clone());
        }
        let db = Rc::new(UiDb::load_game()?);
        self.ui_db = Some(db.clone());
        Ok(db)
    }

    fn ensure_fonts(&mut self) {
        if !self.fonts_loaded {
            self.host_fallback_fonts = theme::load_runtime_fonts().unwrap_or_else(|problem| {
                // the translation's text draws as boxes without its font: say so where it shows (the game's log)
                debug_out(&format!("iced: ERROR: {problem}\n"));
                Vec::new()
            });
            // Always drop host/system fonts (in both normal runs and blank-glyph runs) so text shapes identically
            // on every machine and normal/blank captures share the exact same built-in font set.
            ee_iced::forget_system_fonts();
            self.fonts_loaded = true;
        }
    }

    /// All large pictures that should be synchronously uploaded before `screen` draws its next frame.
    fn preload_images_for(&self, screen: &Screen) -> Vec<iced_core::image::Handle> {
        let mut handles = screen.preload_images();
        match screen {
            Screen::CampaignEditor(_) => {
                if let Some(a) = &self.campaign_editor_assets {
                    handles.push(a.background.clone());
                }
            }
            Screen::EditorSubscreens(_) => {
                if let Some(a) = &self.editor_subscreens_assets {
                    handles.push(a.full_bg.clone());
                }
            }
            Screen::ScenarioEditor(_) => {
                if let Some(a) = &self.scenario_editor_assets {
                    handles.push(a.chrome.panel_bg.clone());
                }
            }
            Screen::LanLobby(_) => {
                if let Some(a) = &self.lan_lobby_assets {
                    handles.extend(a.skin.preload_handles());
                }
            }
            Screen::LobbyInternet(_) => {
                if let Some(a) = &self.lobby_internet_assets {
                    handles.extend(a.skin.preload_handles());
                }
            }
            Screen::LobbyDialogs(_) => {
                if let Some(a) = &self.lobby_dialogs_assets {
                    handles.extend(a.skin.preload_handles());
                }
            }
            Screen::LobbyStaging(_) => {
                if let Some(a) = &self.lobby_staging_assets {
                    handles.extend(a.skin.preload_handles());
                }
            }
            _ => {}
        }
        handles
    }

    /// A screen (re)opened: its widget state starts over, and its big pictures are uploaded before its first frame.
    pub(super) fn open(&mut self, texts: OpenedTexts) -> Result<(), (ScreenId, String)> {
        self.ensure_fonts();
        let key = texts.layer();
        self.overlay.reset_layer(key);
        self.open_screen(texts)?;
        if let Some(handles) =
            self.layers.iter().find(|s| s.id().layer() == key).map(|screen| self.preload_images_for(screen))
        {
            self.overlay.sync_preload(key, handles);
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
    pub(super) fn arrange(&mut self, stack: &[ScreenId]) {
        let place = |s: &Screen| stack.iter().position(|id| id.layer() == s.id().layer());
        let closed: Vec<ScreenId> = self.layers.iter().filter(|s| place(s).is_none()).map(|s| s.id().layer()).collect();
        self.layers.retain(|s| place(s).is_some());
        self.layers.sort_by_key(|s| place(s));
        for id in closed {
            self.forget_background(id);
        }
    }

    /// Gives up the pictures of a closed screen that has a full-screen one (48 MB each with the 4x textures): the
    /// next opening reads them again. The other screens' are small, and kept.
    fn forget_background(&mut self, closed: ScreenId) {
        match closed {
            ScreenId::MainMenu => self.main_menu_assets = None,
            ScreenId::SinglePlayer => self.single_player_assets = None,
            ScreenId::Settings => self.settings_assets = None,
            ScreenId::RandomMap => self.random_map_assets = None,
            ScreenId::Campaign => self.campaign_assets = None,
            ScreenId::LoadSave | ScreenId::InGameLoad | ScreenId::ScenarioPicker => self.file_picker_assets = None,
            ScreenId::PauseMenu => self.pause_menu_assets = None,
            ScreenId::PostGame => self.post_game_assets = None,
            ScreenId::CivBuilder | ScreenId::CivName | ScreenId::CivSave | ScreenId::CivLoad => {
                self.civ_builder_assets = None
            }
            ScreenId::SaveGame => self.save_game_assets = None,
            ScreenId::GameTools => self.game_tools_assets = None,
            ScreenId::ScenarioIntro => self.scenario_intro_assets = None,
            ScreenId::CustomCampaign => self.custom_campaign_assets = None,
            ScreenId::CampaignScenario => self.campaign_scenario_assets = None,
            ScreenId::CivChoice => self.civ_choice_assets = None,
            ScreenId::Splash => self.splash_assets = None,
            ScreenId::EditorSubscreens => self.editor_subscreens_assets = None,
            ScreenId::CampaignEditor => self.campaign_editor_assets = None,
            ScreenId::LanLobby => self.lan_lobby_assets = None,
            ScreenId::LobbyInternet => self.lobby_internet_assets = None,
            ScreenId::LobbyDialogs => self.lobby_dialogs_assets = None,
            ScreenId::LobbyStaging => self.lobby_staging_assets = None,
            ScreenId::ChatLog
            | ScreenId::Hud
            | ScreenId::Diplomacy
            | ScreenId::ScenarioEditor
            | ScreenId::ChatInput
            | ScreenId::EditorTriggers
            | ScreenId::ModalDialog
            | ScreenId::DebugSound
            | ScreenId::ModForm => {}
        }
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
                        let db = self.ui_db().map_err(|e| (ScreenId::Settings, e))?;
                        let loaded = settings::Assets::load(&db).map_err(|e| (ScreenId::Settings, e))?;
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
                        let db = self.ui_db().map_err(|e| (ScreenId::RandomMap, e))?;
                        let loaded = random_map::Assets::load(&db).map_err(|e| (ScreenId::RandomMap, e))?;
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
                    file_picker::FilePickerKind::InGameLoad => ScreenId::InGameLoad,
                    file_picker::FilePickerKind::Scenario => ScreenId::ScenarioPicker,
                };
                if let Some(Screen::FilePicker(f)) = self.layer_mut(id) {
                    f.set_snapshot(snap);
                    return Ok(());
                }
                let assets = match self.file_picker_assets.clone() {
                    Some(a) => a,
                    None => {
                        let db = self.ui_db().map_err(|e| (id, e))?;
                        let loaded = file_picker::Assets::load(&db).map_err(|e| (id, e))?;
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
                        let db = self.ui_db().map_err(|e| (ScreenId::PauseMenu, e))?;
                        let loaded = pause_menu::Assets::load(&db).map_err(|e| (ScreenId::PauseMenu, e))?;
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
                        let db = self.ui_db().map_err(|e| (ScreenId::ChatLog, e))?;
                        let loaded = chat_log::Assets::load(&db).map_err(|e| (ScreenId::ChatLog, e))?;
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
                        let db = self.ui_db().map_err(|e| (ScreenId::PostGame, e))?;
                        let loaded = post_game::Assets::load(&db).map_err(|e| (ScreenId::PostGame, e))?;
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
                        let db = self.ui_db().map_err(|e| (ScreenId::CivBuilder, e))?;
                        let loaded = civ_builder::Assets::load(&db).map_err(|e| (ScreenId::CivBuilder, e))?;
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
                        let db = self.ui_db().map_err(|e| (ScreenId::Hud, e))?;
                        let loaded = hud::Assets::load(&db).map_err(|e| (ScreenId::Hud, e))?;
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
                        let db = self.ui_db().map_err(|e| (ScreenId::ScenarioIntro, e))?;
                        let loaded = scenario_intro::Assets::load(&db).map_err(|e| (ScreenId::ScenarioIntro, e))?;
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
                        let db = self.ui_db().map_err(|e| (ScreenId::Diplomacy, e))?;
                        let loaded = diplomacy::Assets::load(&db).map_err(|e| (ScreenId::Diplomacy, e))?;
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
                        let db = self.ui_db().map_err(|e| (ScreenId::CustomCampaign, e))?;
                        let loaded = custom_campaign::Assets::load(&db).map_err(|e| (ScreenId::CustomCampaign, e))?;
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
                        let db = self.ui_db().map_err(|e| (ScreenId::CampaignScenario, e))?;
                        let loaded =
                            campaign_scenario::Assets::load(&db).map_err(|e| (ScreenId::CampaignScenario, e))?;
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
                        let db = self.ui_db().map_err(|e| (ScreenId::CivChoice, e))?;
                        let loaded = civ_choice::Assets::load(&db).map_err(|e| (ScreenId::CivChoice, e))?;
                        self.civ_choice_assets = Some(loaded.clone());
                        loaded
                    }
                };
                self.install(Screen::CivChoice(Box::new(civ_choice::CivChoiceScreen::new(assets, snap))));
                Ok(())
            }
            OpenedTexts::DebugSound(texts) => {
                let db = self.ui_db().map_err(|e| (ScreenId::DebugSound, e))?;
                let panel = debug_sound::Panel::load(&db, *texts).map_err(|e| (ScreenId::DebugSound, e))?;
                self.install(Screen::DebugSound(Box::new(panel)));
                Ok(())
            }
            OpenedTexts::ModForm(shown) => {
                let skins = mod_form::Skins::load().map_err(|e| (ScreenId::ModForm, e))?;
                self.install(Screen::ModForm(Box::new(mod_form::ModForm::new(
                    &crate::mods::active().screens,
                    skins,
                    shown,
                ))));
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
                        let db = self.ui_db().map_err(|e| (ScreenId::ChatInput, e))?;
                        let loaded = chat_input::Assets::load(&db).map_err(|e| (ScreenId::ChatInput, e))?;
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
                        let db = self.ui_db().map_err(|e| (ScreenId::Splash, e))?;
                        let loaded = splash::Assets::load(&db).map_err(|e| (ScreenId::Splash, e))?;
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
                        let db = self.ui_db().map_err(|e| (ScreenId::CampaignEditor, e))?;
                        let loaded = campaign_editor::Assets::load(&db).map_err(|e| (ScreenId::CampaignEditor, e))?;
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
            OpenedTexts::LobbyInternet(snap) => {
                if let Some(Screen::LobbyInternet(w)) = self.layer_mut(ScreenId::LobbyInternet) {
                    w.set_snapshot(*snap);
                    return Ok(());
                }
                let assets = match self.lobby_internet_assets.clone() {
                    Some(a) => a,
                    None => {
                        let loaded = lobby_internet::Assets::load().map_err(|e| (ScreenId::LobbyInternet, e))?;
                        self.lobby_internet_assets = Some(loaded.clone());
                        loaded
                    }
                };
                self.install(Screen::LobbyInternet(Box::new(lobby_internet::LobbyRootScreen::new(assets, *snap))));
                Ok(())
            }
            OpenedTexts::LobbyDialogs(snap) => {
                if let lobby_dialogs::LobbyDialog::StartupError(error) = snap.dialog {
                    self.install(Screen::LobbyStartupError(error));
                    return Ok(());
                }
                if let Some(Screen::LobbyDialogs(w)) = self.layer_mut(ScreenId::LobbyDialogs) {
                    w.set_snapshot(*snap);
                    return Ok(());
                }
                let assets = match self.lobby_dialogs_assets.clone() {
                    Some(a) => a,
                    None => {
                        let loaded = lobby_dialogs::Assets::load().map_err(|e| (ScreenId::LobbyDialogs, e))?;
                        self.lobby_dialogs_assets = Some(loaded.clone());
                        loaded
                    }
                };
                self.install(Screen::LobbyDialogs(Box::new(lobby_dialogs::LobbyDialogsScreen::from_snapshot(
                    assets, *snap,
                ))));
                Ok(())
            }
            OpenedTexts::LobbyStaging(snap) => {
                if let Some(Screen::LobbyStaging(w)) = self.layer_mut(ScreenId::LobbyStaging) {
                    w.set_snapshot(*snap);
                    return Ok(());
                }
                let assets = match self.lobby_staging_assets.clone() {
                    Some(a) => a,
                    None => {
                        let loaded = lobby_staging::Assets::load().map_err(|e| (ScreenId::LobbyStaging, e))?;
                        self.lobby_staging_assets = Some(loaded.clone());
                        loaded
                    }
                };
                self.install(Screen::LobbyStaging(Box::new(lobby_staging::LobbyStagingScreen::new(assets, *snap))));
                Ok(())
            }
            OpenedTexts::ModalDialog(snap) => {
                if let Some(Screen::ModalDialog(m)) = self.layer_mut(ScreenId::ModalDialog) {
                    m.set_snapshot(snap);
                    return Ok(());
                }
                let assets = match self.modal_dialog_assets.clone() {
                    Some(a) => a,
                    None => {
                        let db = self.ui_db().map_err(|e| (ScreenId::ModalDialog, e))?;
                        let loaded = modal_dialog::Assets::load(&db).map_err(|e| (ScreenId::ModalDialog, e))?;
                        self.modal_dialog_assets = Some(loaded.clone());
                        loaded
                    }
                };
                self.install(Screen::ModalDialog(Box::new(modal_dialog::ModalDialogScreen::new(assets, snap))));
                Ok(())
            }
        }
    }
}

impl Drop for Runtime {
    fn drop(&mut self) {
        if !self.host_fallback_fonts.is_empty() {
            ee_iced::forget_host_fallback_fonts(&self.host_fallback_fonts);
        }
    }
}

/// The screens as the graphics thread draws them, made with the first one. They go before the thread ends: wgpu's own
/// thread-local state must outlive the overlay's buffers.
#[derive(Default)]
pub struct Screens(Option<Box<Runtime>>);

#[cfg(test)]
impl Screens {
    /// As after the first screen's first frame.
    pub(crate) fn begun() -> Self {
        Self(Some(Box::new(Runtime::new())))
    }

    pub(crate) fn are_gone(&self) -> bool {
        self.0.is_none()
    }
}

#[test]
fn lobby_dialogs_startup_error_needs_no_skin_and_dismisses_through_the_lobby() {
    use super::actions::LobbyAction;
    let mut rt = Runtime::new();
    let error = lobby_dialogs::StartupError {
        title: "Lobby Error".into(),
        details: "Invalid resources".into(),
        ok: "Ok".into(),
    };
    let snap =
        lobby_dialogs::Snapshot { dialog: lobby_dialogs::LobbyDialog::StartupError(error), ..Default::default() };
    rt.open_screen(OpenedTexts::LobbyDialogs(Box::new(snap))).unwrap();
    assert!(rt.lobby_dialogs_assets.is_none());
    let screen = rt.layer_mut(ScreenId::LobbyDialogs).unwrap();
    assert_eq!(
        screen.update(ScreenMessage::LobbyDialogs(lobby_dialogs::Message::ErrorBack)),
        vec![ScreenAction::Lobby(LobbyAction::LobbyDialogs(lobby_dialogs::Action::DismissDialog))]
    );
}
