//! Render-time font audit covering ALL 29 iced screens plus `text_input` / `text_editor` widgets.
//!
//! Every screen is rendered through [`ee_iced::FontAuditRenderer`] over `iced_tiny_skia::Renderer` so every
//! `fill_paragraph`, `fill_editor`, and `fill_text` call is intercepted and checked against
//! [`ee_iced::check_builtin_font`].

use ee_iced::{audit_rendered_fonts, FontAuditRenderer, Rgba};
use iced_core::{font::Weight, Element, Font, Pixels, Size, Theme};

use super::super::{
    campaign, campaign_editor, campaign_scenario, chat_input, chat_log, civ_builder, civ_choice, custom_campaign,
    diplomacy, editor_subscreens, editor_triggers, file_picker, game_tools, hud, lan_lobby, main_menu, pause_menu,
    post_game, random_map, save_game, scenario_editor, scenario_intro, settings, single_player, splash, theme,
    won_dialogs, won_internet, won_staging,
};

type AuditR = FontAuditRenderer<iced_tiny_skia::Renderer>;

const SIZE: Size = Size::new(1024.0, 768.0);

fn make_inner() -> iced_tiny_skia::Renderer {
    iced_tiny_skia::Renderer::new(theme::sans(Weight::Normal), Pixels(14.0))
}

fn audit_screen<M>(name: &str, element: Element<'_, M, Theme, AuditR>) {
    let fonts = audit_rendered_fonts(element, SIZE, make_inner())
        .unwrap_or_else(|errs| panic!("screen {name} failed render-time font audit: {errs:?}"));
    assert!(!fonts.is_empty(), "screen {name} rendered zero text widgets — check test fixture");
}

fn solid(w: u32, h: u32) -> Rgba {
    Rgba { width: w, height: h, pixels: [128, 128, 128, 255].repeat((w * h) as usize) }
}

struct StubEditorHost;

impl scenario_editor::ScenarioEditorHost for StubEditorHost {
    fn string(&mut self, id: u32) -> String {
        format!("s{id}")
    }
    fn label_text(&mut self, _control: u32) -> String {
        "Sample".into()
    }
    fn list_lines(&mut self, _control: u32) -> Vec<String> {
        vec!["Item 1".into()]
    }
    fn active_tab_index(&mut self) -> usize {
        2
    }
    fn ui_hidden(&mut self) -> bool {
        false
    }
}

impl editor_subscreens::EditorSubscreensHost for StubEditorHost {
    fn string(&mut self, id: u32) -> String {
        format!("s{id}")
    }
    fn label_text(&mut self, _control: u32) -> String {
        "Sample".into()
    }
    fn list_lines(&mut self, _control: u32) -> Vec<String> {
        vec!["Item 1".into()]
    }
    fn active_tab_index(&mut self) -> usize {
        5
    }
}

impl editor_triggers::EditorTriggersHost for StubEditorHost {
    fn string(&mut self, id: u32) -> String {
        format!("s{id}")
    }
    fn label_text(&mut self, _control: u32) -> String {
        "Sample".into()
    }
    fn list_lines(&mut self, _control: u32) -> Vec<String> {
        vec!["Trigger 1".into()]
    }
    fn list_selection(&mut self, _control: u32) -> Option<usize> {
        Some(0)
    }
    fn is_visible(&mut self, _control: u32) -> bool {
        true
    }
    fn is_checked(&mut self, _control: u32) -> bool {
        false
    }
}

impl campaign_editor::CampaignEditorUiHost for StubEditorHost {
    fn string(&mut self, id: u32) -> String {
        format!("s{id}")
    }
    fn edit_text(&mut self, _control: u32) -> String {
        "Greek Odyssey".into()
    }
    fn list_lines(&mut self, _control: u32) -> Vec<String> {
        vec!["Troy.scn".into()]
    }
    fn list_selected(&mut self, _control: u32) -> Option<usize> {
        Some(0)
    }
    fn combo_lines(&mut self, _control: u32) -> Vec<String> {
        vec!["(None)".into()]
    }
    fn combo_selected(&mut self, _control: u32) -> Option<usize> {
        Some(0)
    }
    fn is_unlocked(&mut self) -> bool {
        true
    }
}

#[test]
fn font_audit_catches_unknown_family_in_text_and_text_input() {
    assert!(theme::load_runtime_fonts_for_locale(None).is_empty());

    for bad in ["NoSuchFontFamily", "Arial"] {
        let bad_text: Element<'_, (), Theme, AuditR> =
            iced_widget::text("Bad text").font(Font::with_name(bad)).size(14.0).into();
        let err = audit_rendered_fonts(bad_text, SIZE, make_inner())
            .expect_err(&format!("text with {bad:?} must fail font audit"));
        assert!(err.iter().any(|e| e.contains(bad)), "expected {bad:?} in {err:?}");

        let bad_input: Element<'_, String, Theme, AuditR> = iced_widget::text_input("Placeholder", "Typed")
            .font(Font::with_name(bad))
            .size(14.0)
            .on_input(|s| s)
            .into();
        let err = audit_rendered_fonts(bad_input, SIZE, make_inner())
            .expect_err(&format!("text_input with {bad:?} must fail font audit"));
        assert!(err.iter().any(|e| e.contains(bad)), "expected {bad:?} in {err:?}");
    }
}

#[test]
fn all_29_iced_screens_pass_render_time_font_audit() {
    theme::load_test_fonts();
    assert!(theme::load_runtime_fonts_for_locale(None).is_empty());
    let mut audited = 0usize;

    // 1. main_menu
    let s = main_menu::MainMenu::new(main_menu::Assets::synthetic(), main_menu::Texts::default());
    audit_screen("main_menu", s.view::<AuditR>(SIZE));
    audited += 1;

    // 2. single_player
    let s = single_player::SinglePlayer::new(single_player::Assets::synthetic(), single_player::Texts::default());
    audit_screen("single_player", s.view::<AuditR>(SIZE));
    audited += 1;

    // 3. settings
    let s = settings::SettingsScreen::new(settings::Assets::synthetic(), settings::Texts::default());
    audit_screen("settings", s.view::<AuditR>(SIZE));
    audited += 1;

    // 4. random_map
    let s = random_map::RandomMap::new(random_map::Assets::synthetic(), random_map::Snapshot::default());
    audit_screen("random_map", s.view::<AuditR>(SIZE));
    audited += 1;

    // 5. campaign
    let s = campaign::CampaignPicker::new(campaign::Assets::synthetic(), campaign::Texts::default());
    audit_screen("campaign", s.view::<AuditR>(SIZE));
    audited += 1;

    // 6. load_save (file_picker LoadGame)
    let s = file_picker::FilePicker::new(
        file_picker::FilePickerKind::LoadGame,
        file_picker::Assets::synthetic(),
        file_picker::Snapshot::default(),
    );
    audit_screen("load_save", s.view::<AuditR>(SIZE));
    audited += 1;

    // 7. scenario_picker (file_picker Scenario)
    let s = file_picker::FilePicker::new(
        file_picker::FilePickerKind::Scenario,
        file_picker::Assets::synthetic(),
        file_picker::Snapshot::default(),
    );
    audit_screen("scenario_picker", s.view::<AuditR>(SIZE));
    audited += 1;

    // 8. pause_menu
    let s = pause_menu::PauseMenu::new(pause_menu::Assets::synthetic(), pause_menu::Texts::default());
    audit_screen("pause_menu", s.view::<AuditR>(SIZE));
    audited += 1;

    // 9. chat_log
    let s = chat_log::ChatLogDialog::new(chat_log::Assets::synthetic(), chat_log::Texts::default());
    audit_screen("chat_log", s.view::<AuditR>(SIZE));
    audited += 1;

    // 10. post_game
    let s = post_game::PostGameScreen::new(post_game::Assets::synthetic(), post_game::Texts::default());
    audit_screen("post_game", s.view::<AuditR>(SIZE));
    audited += 1;

    // 11. civ_builder (main screen + Save dialog text_input + Name dialog text_input)
    let mut cb_snap = civ_builder::Snapshot::default();
    cb_snap.main.civ_name = "Rome".into();
    cb_snap.main.purchased_label = "Purchased Bonuses".into();
    cb_snap.main.available_label = "Available Bonuses".into();
    cb_snap.main.cost_label = "Cost".into();
    cb_snap.main.new_civ_label = "Rename".into();
    cb_snap.main.show_new_civ = true;
    cb_snap.main.available = vec![civ_builder::UpgradeRow::Upgrade {
        line: 0,
        upgrade_id: 1,
        label: "20% Attack".into(),
        points: "15".into(),
        selected: true,
    }];
    let s = civ_builder::CivBuilderScreen::new(civ_builder::Assets::synthetic(), cb_snap.clone());
    audit_screen("civ_builder", s.view::<AuditR>(SIZE));
    cb_snap.dialog = civ_builder::DialogSnapshot::Save {
        title: "Save Civilization".into(),
        name_label: "Name".into(),
        name: "MyCiv".into(),
        files: vec!["Rome.civ".into()],
        selected: Some(0),
        delete_label: "Delete".into(),
        save_label: "Save".into(),
        cancel_label: "Cancel".into(),
    };
    let s_save = civ_builder::CivBuilderScreen::new(civ_builder::Assets::synthetic(), cb_snap.clone());
    audit_screen("civ_builder (save dialog)", s_save.view::<AuditR>(SIZE));
    cb_snap.dialog = civ_builder::DialogSnapshot::Name {
        title: "Name Civilization".into(),
        name: "MyCiv".into(),
        ok_label: "OK".into(),
        cancel_label: "Cancel".into(),
    };
    let s_name = civ_builder::CivBuilderScreen::new(civ_builder::Assets::synthetic(), cb_snap);
    audit_screen("civ_builder (name dialog)", s_name.view::<AuditR>(SIZE));
    audited += 1;

    // 12. hud (with a live text control so HUD text rendering is exercised)
    let hud_snap = hud::Snapshot {
        controls: vec![hud::LiveControl {
            index: 0,
            rect_frac: [0.02, 0.01, 0.12, 0.04],
            text: "Food: 500".into(),
            pressed: false,
            disabled: false,
            queue_count: 0,
            button_icon_id: None,
            attr_icons: (None, None),
            status: None,
            status_detail: None,
            help: String::new(),
        }],
        ..hud::Snapshot::default()
    };
    let s = hud::HudScreen::new(hud::Assets::synthetic(), hud_snap);
    audit_screen("hud", s.view::<AuditR>(SIZE));
    audited += 1;

    // 13. save_game (includes text_input)
    let sg_snap = save_game::Snapshot { file_name: "Autosave 1".into(), ..Default::default() };
    let s = save_game::SaveGameDialog::new(save_game::Assets::synthetic(), sg_snap);
    audit_screen("save_game", s.view::<AuditR>(SIZE));
    audited += 1;

    // 14. game_tools
    let s = game_tools::GameTools::new(game_tools::Assets::synthetic(), game_tools::Texts::default());
    audit_screen("game_tools", s.view::<AuditR>(SIZE));
    audited += 1;

    // 15. scenario_intro
    let si_snap = scenario_intro::Snapshot {
        button_labels: vec![
            "Map".into(),
            "Briefing".into(),
            "History".into(),
            "Hints".into(),
            "Audio".into(),
            "Start".into(),
            "Back".into(),
        ],
        no_description: "No description.".into(),
        briefing: "Defend the pass at Thermopylae.".into(),
        history: "480 BC.".into(),
        hints: "Hold the narrow pass.".into(),
        has_map: false,
        has_sound: false,
        in_game: false,
        backdrop: None,
    };
    let s = scenario_intro::ScenarioIntroDialog::new(scenario_intro::Assets::synthetic(), si_snap);
    audit_screen("scenario_intro", s.view::<AuditR>(SIZE));
    audited += 1;

    // 16. diplomacy
    let dip_snap = diplomacy::Snapshot {
        title: "Diplomacy".into(),
        ok_label: "OK".into(),
        cancel_label: "Cancel".into(),
        ..Default::default()
    };
    let s = diplomacy::DiplomacyDialog::new(diplomacy::Assets::synthetic(), dip_snap);
    audit_screen("diplomacy", s.view::<AuditR>(SIZE));
    audited += 1;

    // 17. scenario_editor
    let chrome = scenario_editor::EditorChromeAssets::from_textures(&solid(16, 16), &solid(256, 256), &solid(256, 256));
    let mut host = StubEditorHost;
    let se_snap = scenario_editor::Snapshot::read(&mut host);
    let s = scenario_editor::ScenarioEditorScreen::new(scenario_editor::Assets { chrome: chrome.clone() }, se_snap);
    audit_screen("scenario_editor", s.view::<AuditR>(SIZE));
    audited += 1;

    // 18. custom_campaign
    let cc_snap = custom_campaign::Snapshot {
        title: "Custom Campaigns".into(),
        ok_label: "OK".into(),
        campaigns: vec!["Greek Odyssey".into()],
        selected: Some(0),
        ..Default::default()
    };
    let s = custom_campaign::CustomCampaignDialog::new(custom_campaign::Assets::synthetic(), cc_snap);
    audit_screen("custom_campaign", s.view::<AuditR>(SIZE));
    audited += 1;

    // 19. campaign_scenario
    let cs_snap = campaign_scenario::Snapshot {
        title: "Greek Campaign".into(),
        start_label: "Start".into(),
        back_label: "Back".into(),
        scenarios: vec!["Troy".into()],
        selected_scenario: Some(0),
        ..Default::default()
    };
    let s = campaign_scenario::CampaignScenarioScreen::new(campaign_scenario::Assets::synthetic(), cs_snap);
    audit_screen("campaign_scenario", s.view::<AuditR>(SIZE));
    audited += 1;

    // 20. civ_choice
    let civ_snap = civ_choice::Snapshot {
        title: "Choose Civilization".into(),
        ok_label: "OK".into(),
        cancel_label: "Cancel".into(),
        ..Default::default()
    };
    let s = civ_choice::CivChoiceScreen::new(civ_choice::Assets::synthetic(), civ_snap);
    audit_screen("civ_choice", s.view::<AuditR>(SIZE));
    audited += 1;

    // 21. chat_input (includes text_input)
    let ci_snap = chat_input::Snapshot { text: "gl hf".into(), ..Default::default() };
    let s = chat_input::ChatInputDialog::new(chat_input::Assets::synthetic(), ci_snap);
    audit_screen("chat_input", s.view::<AuditR>(SIZE));
    audited += 1;

    // 22. splash
    let sp_snap = splash::Snapshot { load_label: "Loading Empire Earth...".into(), ..Default::default() };
    let s = splash::SplashScreen::new(splash::Assets::synthetic(), sp_snap);
    audit_screen("splash", s.view::<AuditR>(SIZE));
    audited += 1;

    // 23. editor_subscreens
    let mut esub_snap = editor_subscreens::Snapshot::read(&mut host);
    esub_snap.active_subscreen = editor_subscreens::SubscreenKind::Players;
    let s = editor_subscreens::EditorSubscreensScreen::new(
        editor_subscreens::Assets { full_bg: chrome.panel_bg.clone(), chrome: chrome.clone() },
        esub_snap,
    );
    audit_screen("editor_subscreens", s.view::<AuditR>(SIZE));
    audited += 1;

    // 24. campaign_editor (includes multiple text_inputs)
    let ce_assets = campaign_editor::Assets {
        background: solid(16, 16).handle(),
        button: theme::gold_button_skin(&solid(256, 256)),
        controls: theme::control_skins(&solid(128, 128)),
    };
    let ce_snap = campaign_editor::Snapshot::read(&mut host);
    let s = campaign_editor::CampaignEditorScreen::new(ce_assets, ce_snap);
    audit_screen("campaign_editor", s.view::<AuditR>(SIZE));
    audited += 1;

    // 25. editor_triggers (includes text_inputs in Conditions workbench)
    let mut et_snap = editor_triggers::Snapshot::read(&mut host);
    et_snap.ui_hidden = false;
    et_snap.active_sub = editor_triggers::TriggerSubScreen::Conditions;
    et_snap.has_live_entries = true;
    et_snap.selected_entry = Some(1);
    et_snap.condition_type = editor_triggers::ConditionType::PlayerAttribute;
    let s = editor_triggers::EditorTriggersScreen::new(editor_triggers::Assets { chrome }, et_snap);
    audit_screen("editor_triggers", s.view::<AuditR>(SIZE));
    audited += 1;

    // 26. lan_lobby (includes text_input for chat/player name)
    let lan_snap = lan_lobby::Snapshot {
        mode: lan_lobby::ViewMode::Browser,
        texts: lan_lobby::Texts::default(),
        player_name: "Augustus".into(),
        games: Vec::new(),
        selected_game: None,
        chat: Vec::new(),
        staging_players: Vec::new(),
        game_settings: lan_lobby::GameSettingsSummary::default(),
        is_host: false,
        is_ready: false,
    };
    let s = lan_lobby::LanLobbyScreen::new(lan_lobby::Assets::synthetic(), lan_snap);
    audit_screen("lan_lobby", s.view::<AuditR>(SIZE));
    audited += 1;

    // 27. won_internet (includes text_input)
    let s = won_internet::WonRootScreen::new(
        won_internet::Assets::synthetic(),
        won_internet::WonInternetSnapshot::default(),
    );
    audit_screen("won_internet", s.view::<AuditR>(SIZE));
    audited += 1;

    // 28. won_dialogs (DirectConnect has text_inputs)
    let dlg = won_dialogs::WonDialog::DirectConnect(won_dialogs::DirectConnectDialog::new(33334, Vec::new()));
    let s = won_dialogs::WonDialogsScreen::new(won_dialogs::Assets::synthetic(), won_dialogs::Texts::default(), dlg);
    audit_screen("won_dialogs", s.view::<AuditR>(SIZE));
    audited += 1;

    // 29. won_staging (includes chat text_input)
    let s = won_staging::WonStagingScreen::new(won_staging::Assets::synthetic(), won_staging::Snapshot::default());
    audit_screen("won_staging", s.view::<AuditR>(SIZE));
    audited += 1;

    assert_eq!(audited, 29, "every one of the 29 iced screens must be audited");
}
