//! Screen open readers, per-frame pollers, and Splash host adapter.

#[cfg(not(test))]
use ee_ui::direct::{self, Cpp};

#[cfg(not(test))]
use super::super::mailbox::{mailbox, OpenedTexts};
#[cfg(not(test))]
use super::super::{
    campaign, campaign_scenario, chat_input, chat_log, custom_campaign, diplomacy, file_picker, form_id_of, game_tools,
    main_menu, pause_menu, post_game, save_game, scenario_intro, settings, single_player, splash, won, ScreenId,
};
#[cfg(not(test))]
use super::editor::{read_editor_subscreens_snapshot, read_editor_triggers_snapshot, read_scenario_editor_snapshot};
#[cfg(not(test))]
use super::hud::read_hud_snapshot;
#[cfg(not(test))]
use super::setup::{
    read_campaign_editor_snapshot, read_civ_builder_snapshot, read_civ_choice_snapshot, read_random_map_snapshot,
};

/// The texts (or snapshot) of `screen` as it opens, read from its toolkit form `form`.
#[cfg(not(test))]
pub(crate) fn read_opened(screen: ScreenId, form: Cpp) -> OpenedTexts {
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
        ScreenId::ScenarioIntro => {
            let mut snap = scenario_intro::Snapshot::read(&mut host);
            snap.backdrop = read_form_backdrop(form, None);
            OpenedTexts::ScenarioIntro(snap)
        }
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
            let mut snap = campaign_scenario::Snapshot::read(&mut host);
            let campaign = crate::screens::scenario_screens::ScenarioHost::text(
                &mut host,
                campaign_scenario::FORM_CAMPAIGN_SCENARIO,
                crate::screens::scenario_screens::EE_SCREENS_TEXT_CS_CAMPAIGN_NAME,
                0,
            );
            let campaign_name = String::from_utf8_lossy(&campaign);
            snap.backdrop = read_form_backdrop(form, Some(campaign_name.as_ref()));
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
            let snap = read_won_internet_snapshot_live();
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
pub(crate) fn poll_screen(screen: ScreenId, form: Cpp) {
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
        let mut snap = campaign_scenario::Snapshot::read(&mut host);
        let campaign = crate::screens::scenario_screens::ScenarioHost::text(
            &mut host,
            campaign_scenario::FORM_CAMPAIGN_SCENARIO,
            crate::screens::scenario_screens::EE_SCREENS_TEXT_CS_CAMPAIGN_NAME,
            0,
        );
        let campaign_name = String::from_utf8_lossy(&campaign);
        snap.backdrop = read_form_backdrop(form, Some(campaign_name.as_ref()));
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
        let snap = read_won_internet_snapshot_live();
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
fn read_splash_snapshot(form: Cpp) -> splash::Snapshot {
    splash::Snapshot::read(&mut LiveSplashHost(form))
}

/// Reads the live dynamic map/campaign backdrop (`id = -2`, `EEUIBMapBackground`) from `form`, when loaded by the
/// toolkit (`mVisible && mBitmapCount > 0`), caching the decoded image by filename so per-frame polls stay cheap.
#[cfg(not(test))]
fn read_form_backdrop(form: Cpp, campaign_hint: Option<&str>) -> Option<iced_core::image::Handle> {
    use std::sync::Mutex;
    const BACKDROP_ID: u32 = 0xffff_fffe;
    let bg = crate::screens::scr_direct::form_background(form as usize, BACKDROP_ID);
    if bg == 0 {
        return None;
    }
    let loaded = direct::with_background(bg as Cpp, |r| r.mIsVisible && r.mBitmapCount > 0).unwrap_or(false);
    if !loaded {
        return None;
    }
    let mut name_bytes = Vec::new();
    crate::screens::scr_direct::background_texture_file(
        bg,
        crate::screens::game_cpp::EeScreensShimOut::of(&mut name_bytes),
    );
    let name = String::from_utf8_lossy(&name_bytes).into_owned();
    if name.is_empty() {
        return None;
    }
    static CACHE: Mutex<Option<(String, Option<iced_core::image::Handle>)>> = Mutex::new(None);
    if let Ok(guard) = CACHE.lock() {
        if let Some((cached_name, cached_handle)) = guard.as_ref() {
            if cached_name == &name {
                return cached_handle.clone();
            }
        }
    }
    let handle = scenario_intro::load_backdrop_image(&name, campaign_hint);
    if let Ok(mut guard) = CACHE.lock() {
        *guard = Some((name, handle.clone()));
    }
    handle
}

/// Reads the live WON Internet snapshot and reflects `InitFailedCtrl` visibility when `LoginCtrl` is hidden
/// (master server lookup / init failure on `LoginScreen`).
#[cfg(not(test))]
fn read_won_internet_snapshot_live() -> super::super::won_internet::Snapshot {
    const ID_SHOW_CREATE_ACCOUNT: i32 = 200_001;
    let mut snap = won::read_won_internet_snapshot();
    if ee_won_lobby::lanview::on_login_screen() {
        let win = ee_won_lobby::gameprv::ee_won_lobby_root_window() as isize;
        if let Some(parts) = ee_won_gui::gamewin::parts(win) {
            let ct_id = ee_won_gui::compmem::get(parts.root).ct;
            if let Some(ct) = ee_won_gui::ctobj::by_id(ct_id) {
                let create_btn = ct.find_child_by_id(ID_SHOW_CREATE_ACCOUNT);
                if create_btn != 0 {
                    let login_ctrl = ee_won_gui::compmem::parent(create_btn);
                    if login_ctrl != 0 && !ee_won_gui::compmem::is_visible(login_ctrl) {
                        snap.connection_status = super::super::won_internet::ConnectionStatus::Disconnected;
                    }
                }
            }
        }
    }
    snap
}
