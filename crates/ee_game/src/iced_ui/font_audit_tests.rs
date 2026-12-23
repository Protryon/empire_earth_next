//! Render-time font audit covering ALL 29 iced screens plus `text_input` / `text_editor` widgets.
//!
//! Every screen is rendered with real non-empty texts (resolved from `ee_base::util::strings::resource_string`
//! or populated Internet/LAN lobby strings, never `Texts::default()` empty strings) through
//! [`ee_iced::FontAuditRenderer`] over `iced_tiny_skia::Renderer` so every `fill_paragraph`, `fill_editor`,
//! and `fill_text` call is intercepted and checked against [`ee_iced::check_builtin_font`].

use ee_iced::{audit_rendered_fonts, FontAuditRenderer, Rgba};
use iced_core::{font::Weight, Element, Font, Pixels, Size, Theme};

use super::super::{
    campaign, campaign_editor, campaign_scenario, chat_input, chat_log, civ_builder, civ_choice, custom_campaign,
    diplomacy, editor_subscreens, editor_triggers, file_picker, game_tools, hud, lan_lobby, lobby_dialogs,
    lobby_internet, lobby_staging, main_menu, modal_dialog, pause_menu, post_game, random_map, save_game,
    scenario_editor, scenario_intro, settings, single_player, splash, theme,
};
use crate::editor::editor_groups::EditorPage;
use crate::menu::settings_ids::{SettingsId, SettingsTab};

type AuditR = FontAuditRenderer<iced_tiny_skia::Renderer>;

const SIZE: Size = Size::new(1024.0, 768.0);

fn make_inner() -> iced_tiny_skia::Renderer {
    iced_tiny_skia::Renderer::new(theme::sans(Weight::Normal), Pixels(14.0))
}

fn solid(w: u32, h: u32) -> Rgba {
    Rgba { width: w, height: h, pixels: [128, 128, 128, 255].repeat((w * h) as usize), scale: 1 }
}

fn english_str(id: u32) -> String {
    u16::try_from(id)
        .ok()
        .and_then(ee_base::util::strings::resource_string)
        .filter(|s| !s.is_empty())
        .map(str::to_owned)
        .unwrap_or_else(|| format!("String {id}"))
}

fn lobby_lookup(res: &str, name: &str) -> Option<String> {
    let trailing_num: Option<u32> = name
        .rfind(|c: char| !c.is_ascii_digit())
        .map(|idx| &name[idx + 1..])
        .filter(|s| !s.is_empty())
        .and_then(|s| s.parse().ok());
    if trailing_num.is_some_and(|n| n > 3) {
        return None;
    }
    Some(format!("{res} {name}"))
}

/// The screens' host: the game's (English) strings, or a translation's (`data/lang/<tag>`), falling back to
/// English where the translation lacks an id.
struct RealAuditHost {
    strings: Option<std::collections::HashMap<u32, String>>,
}

impl RealAuditHost {
    fn english() -> RealAuditHost {
        RealAuditHost { strings: None }
    }

    fn real_str(&self, id: u32) -> String {
        self.strings.as_ref().and_then(|t| t.get(&id).cloned()).unwrap_or_else(|| english_str(id))
    }
}

impl crate::menu::menus::MenuHost for RealAuditHost {
    fn push(&mut self, _form: crate::iced_ui::ScreenId, _sim_world: &mut ee_sim::World) {}
    fn pop(&mut self, _sim_world: &mut ee_sim::World) {}
    fn switch_to(&mut self, _form: crate::iced_ui::ScreenId, _sim_world: &mut ee_sim::World) {}
    fn set_open_event(
        &mut self,
        _form: crate::iced_ui::ScreenId,
        _event: crate::menu::menu_event::MenuEvent,
        _sim_world: &mut ee_sim::World,
    ) {
    }
    fn typed_name(&mut self) -> Vec<u8> {
        b"Augustus".to_vec()
    }
    fn show_name(&mut self, _name: &[u8]) {}
    fn set_close_event(
        &mut self,
        _form: crate::iced_ui::ScreenId,
        _event: crate::menu::menu_event::MenuEvent,
        _sim_world: &mut ee_sim::World,
    ) {
    }
    fn open_form(&mut self, _form: crate::iced_ui::ScreenId, _sim_world: &mut ee_sim::World) {}
    fn string(&mut self, id: u32, _sim_world: &mut ee_sim::World) -> Vec<u8> {
        self.real_str(id).into_bytes()
    }
    fn string_checked(&mut self, id: u32, _sim_world: &mut ee_sim::World) -> Option<Vec<u8>> {
        Some(self.real_str(id).into_bytes())
    }
    fn message(&mut self, _text: &[u8], _last: bool, _sim_world: &mut ee_sim::World) {}
    fn text(&mut self, _: crate::menu::menus::MenuText, _sim_world: &mut ee_sim::World) -> Vec<u8> {
        b"v2.00".to_vec()
    }
    fn set_campaign(&mut self, _: crate::menu::menus::CampaignField, _text: &[u8], _sim_world: &mut ee_sim::World) {}
    fn campaign_info(&mut self, _name: &[u8], _sim_world: &mut ee_sim::World) -> Option<(Vec<u8>, Vec<u8>)> {
        Some((b"Greek Campaign".to_vec(), b"Rise of Hellas".to_vec()))
    }
    fn set_player_name(&mut self, _name: &[u8], _sim_world: &mut ee_sim::World) {}
    fn apply(&mut self, _: crate::menu::menus::MenuEffect, _sim_world: &mut ee_sim::World) {}
    fn lobby_fill(
        &mut self,
        _slots: &[crate::menu::single_player::StartSlot; 16],
        _h: &[u8],
        _c: &[u8],
        _sim_world: &ee_sim::World,
    ) {
    }
    fn start_local_server(&mut self, _human: &[u8], _sim_world: &mut ee_sim::World) {}
}

impl crate::lobby::lobby_form::LobbyHost for RealAuditHost {
    fn engine_choices(&self) -> &'static [u32] {
        &[0, 1]
    }

    fn epoch_titles(&self, _sim_world: &ee_sim::World) -> ee_sim::tech::tech_ids::EpochTitles {
        ee_sim::tech::tech_ids::EpochTitles::from_ids(vec![30145, 30145], 30145)
    }

    fn call(
        &mut self,
        _form: u32,
        request: crate::lobby::lobby_form::LobbyCall,
        _sim_world: &mut ee_sim::World,
    ) -> u32 {
        let (op, [a, ..]) = request.host_fields();

        use crate::lobby::lobby_form::*;
        if op == EE_SCREENS_GAME_LE_RULE {
            match a {
                EE_SCREENS_LE_RULE_MAP_SIZES => 2,
                EE_SCREENS_LE_RULE_MAP_SIZE_NAME => 20501,
                EE_SCREENS_LE_RULE_GENERATORS => 2,
                EE_SCREENS_LE_RULE_RESOURCE_LEVELS => 2,
                EE_SCREENS_LE_RULE_RESOURCE_LEVEL_NAME => 30116,
                EE_SCREENS_LE_RULE_UNIT_MINIMUM => 100,
                EE_SCREENS_LE_RULE_UNIT_MAXIMUM => 400,
                EE_SCREENS_LE_RULE_UNIT_STEP => 100,
                EE_SCREENS_LE_RULE_WONDERS_MAXIMUM => 3,
                EE_SCREENS_LE_RULE_VARIANTS => 1,
                EE_SCREENS_LE_RULE_VARIANT_SELECTABLE => 1,
                EE_SCREENS_LE_RULE_VARIANT_NAME => 30248,
                EE_SCREENS_LE_RULE_DIFFICULTIES => 2,
                EE_SCREENS_LE_RULE_DIFFICULTY_NAME => 30248,
                EE_SCREENS_LE_RULE_SPEEDS => 2,
                EE_SCREENS_LE_RULE_SPEED_NAME => 30248,
                _ => 0,
            }
        } else {
            0
        }
    }
    fn close_form(&mut self) {
        panic!("unexpected lobby close while reading snapshot")
    }
    fn text_checked(
        &mut self,
        _form: u32,
        field: crate::lobby::lobby_form::LobbyText,
        _sim_world: &mut ee_sim::World,
    ) -> Option<Vec<u8>> {
        Some(format!("Option {}", field.host_fields().1 + 1).into_bytes())
    }
    fn text(
        &mut self,
        _form: u32,
        field: crate::lobby::lobby_form::LobbyText,
        _sim_world: &mut ee_sim::World,
    ) -> Vec<u8> {
        format!("Continental {}", field.host_fields().1 + 1).into_bytes()
    }
    fn put_text(
        &mut self,
        _form: u32,
        _target: crate::lobby::lobby_form::TextTarget,
        _text: &[u8],
        _sim_world: &mut ee_sim::World,
    ) -> u32 {
        0
    }
    fn string(&mut self, id: u32) -> Vec<u8> {
        self.real_str(id).into_bytes()
    }
    fn selection(&mut self, _form: u32, _control: u32) -> (bool, u32) {
        (true, 0)
    }
    fn player(
        &mut self,
        _source: u32,
        index: u32,
        _sim_world: &ee_sim::World,
    ) -> crate::lobby::lobby_form::LobbyPlayer {
        let mut p = crate::lobby::lobby_form::LobbyPlayer::default();
        p.r.kind = if index == 0 { 1 } else { 0 };
        p.r.is_local = index == 0;
        p.r.citizens = 5;
        p.name = if index == 0 { b"Augustus".to_vec() } else { format!("CPU {}", index + 1).into_bytes() };
        p
    }
    fn put_player(
        &mut self,
        _source: u32,
        _index: u32,
        _player: &crate::lobby::lobby_form::LobbyPlayer,
        _sim_world: &ee_sim::World,
    ) {
    }
    fn options(
        &mut self,
        _source: u32,
        _sim_world: &ee_sim::World,
    ) -> crate::lobby::lobby_form::EeScreensLobbyOptionsRecord {
        crate::lobby::lobby_form::EeScreensLobbyOptionsRecord::default()
    }
}

impl crate::menu::settings_form::SettingsHost for RealAuditHost {
    fn group(&mut self, _group: SettingsTab, _enable: bool) {}
    fn video_background(&mut self, _visible: bool) {}
    fn checkbox(&mut self, _control: SettingsId) -> bool {
        true
    }
    fn set_checkbox(&mut self, _control: SettingsId, _checked: bool) {}
    fn radio(&mut self, _control: SettingsId) -> bool {
        false
    }
    fn check_radio(&mut self, _control: SettingsId) {}
    fn range(&mut self, _control: SettingsId) -> i32 {
        50
    }
    fn set_range(&mut self, _control: SettingsId, _value: i32) {}
    fn entity_range(&mut self) -> i32 {
        50
    }
    fn combo_selection(&mut self, _control: SettingsId) -> (i32, u32) {
        (0, 0)
    }
    fn list_selection(&mut self, _control: SettingsId) -> (i32, u32) {
        (0, 0)
    }
    fn combo_select(&mut self, _control: SettingsId, _line: u32) {}
    fn list_select(&mut self, _control: SettingsId, _line: u32) {}
    fn combo_clear(&mut self, _control: SettingsId) {}
    fn list_clear(&mut self, _control: SettingsId) {}
    fn combo_append(&mut self, _control: SettingsId, _text: &[u8]) {}
    fn combo_insert(&mut self, _control: SettingsId, _line: u32, _text: &[u8]) {}
    fn list_append(&mut self, _control: SettingsId, _text: &[u8]) {}
    fn combo_data(&mut self, _control: SettingsId, _line: u32) -> Vec<u8> {
        Vec::new()
    }
    fn list_data(&mut self, _control: SettingsId, _line: u32) -> Vec<u8> {
        Vec::new()
    }
    fn release_mouse(&mut self, _control: SettingsId) {}
    fn show(&mut self, _control: SettingsId, _shown: bool) {}
    fn label_number(&mut self, _control: SettingsId, _value: i32) {}
    fn entity_id(&mut self) -> Option<SettingsId> {
        None
    }
    fn trigger(
        &mut self,
        _: SettingsId,
        _: crate::menu::settings_model::Trigger,
        _: crate::menu::settings_form::SettingsEvent,
    ) {
    }
    fn slider_label(
        &mut self,
        _slider: SettingsId,
        _label: SettingsId,
        _off: Option<u32>,
        _sim_world: &mut ee_sim::World,
    ) {
    }
    fn music_file(&mut self) -> Vec<u8> {
        Vec::new()
    }
    fn set_music_file(&mut self, _text: &[u8]) {}
    fn string(&mut self, id: u32, _sim_world: &mut ee_sim::World) -> Vec<u8> {
        self.real_str(id).into_bytes()
    }
    fn question(&mut self, _text: &[u8], _sim_world: &mut ee_sim::World) {}
    fn pop(&mut self, _sim_world: &mut ee_sim::World) {}
    fn show_blood_allowed(&mut self, _world: &mut ee_sim::World) -> bool {
        true
    }
    fn settings(&mut self, _defaults: bool) -> crate::menu::settings_form::EeScreensSettingsRecord {
        crate::menu::settings_form::EeScreensSettingsRecord::default()
    }
    fn put_settings(&mut self, _settings: &crate::menu::settings_form::EeScreensSettingsRecord) {}
    fn system_output_devices(&mut self) -> Vec<Vec<u8>> {
        vec![b"Default Audio".to_vec()]
    }
    fn audio_device(&mut self, _: bool) -> Vec<u8> {
        Vec::new()
    }
    fn set_audio_device(&mut self, _: &[u8]) {}
    fn rasterizer_setting(&mut self, _: bool) -> Vec<u8> {
        Vec::new()
    }
    fn set_rasterizer_setting(&mut self, _: &[u8]) {}
    fn modes(&mut self, _rasterizer: u32, _screen: u32) -> Vec<crate::menu::settings::EeScreensVideoMode> {
        Vec::new()
    }
    fn current_mode(&mut self, _screen: u32) -> crate::menu::settings::EeScreensVideoMode {
        crate::menu::settings::EeScreensVideoMode::default()
    }
    fn game_size(&mut self, _percent: u32, _windowed: bool) -> (u32, u32) {
        (1024, 768)
    }
}

impl crate::menu::main_game_options::OptionsHost for RealAuditHost {
    fn pause(&mut self) {}
    fn return_to_editor(&mut self) {}
    fn toggle_user_pause(&mut self) {}
    fn request_pause(&mut self) {}
    fn open_scenario_load(&mut self, _: &mut ee_sim::World) {}
    fn show_briefing(&mut self, _: &mut ee_sim::World) {}
    fn exit_game(&mut self, _: &mut ee_sim::World) {}
    fn post_event(&mut self, _: crate::menu::menu_event::MenuEvent) {}

    fn resign(&mut self) {}
    fn restart(&mut self) {}
    fn open_screen(&mut self, _: crate::iced_ui::ScreenId, _: &mut ee_sim::World) -> i32 {
        0
    }
    fn close_screen(&mut self, _: &mut ee_sim::World) -> i32 {
        0
    }
    fn open_settings(&mut self, _: &mut ee_sim::World) -> i32 {
        0
    }
    fn is_server(&mut self, _: &ee_sim::World) -> bool {
        false
    }
    fn is_multiplayer(&mut self, _: &ee_sim::World) -> bool {
        false
    }
    fn ticks_processed(&mut self, _: &ee_sim::World) -> u32 {
        0
    }
    fn in_editor(&mut self) -> bool {
        false
    }
    fn user_paused(&mut self, _: &ee_sim::World) -> bool {
        false
    }
    fn resign_hidden(&mut self, _: &ee_sim::World) -> bool {
        false
    }
    fn cannot_exit(&mut self, _: &ee_sim::World) -> bool {
        false
    }
    fn has_briefing_screen(&mut self, _: &ee_sim::World) -> bool {
        false
    }
    fn stop_options_blinking(&mut self) {}
    fn clear_hot_keys(&mut self) {}
    fn add_hot_key(&mut self, _: u32, _: crate::menu::main_game_options::OptionsEvent) {}
    fn set_button_event(
        &mut self,
        _: crate::menu::main_game_options::Button,
        _: crate::menu::main_game_options::OptionsEvent,
    ) {
    }
    fn show_button(&mut self, _: crate::menu::main_game_options::Button, _: bool) {}
    fn set_button_text(&mut self, _: crate::menu::main_game_options::Button, _: &[u8]) {}
    fn set_button_help(&mut self, _: crate::menu::main_game_options::Button, _: u32) {}
    fn ask(&mut self, _: &[u8], _: crate::menu::main_game_options::OptionsEvent) {}
    fn message(&mut self, _: &[u8]) {}
    fn string(&mut self, id: u32, _sim_world: &mut ee_sim::World) -> Vec<u8> {
        self.real_str(id).into_bytes()
    }
}

impl crate::menu::chat::ChatInputView for RealAuditHost {
    fn string(&mut self, id: u32, _: &mut ee_sim::World) -> Vec<u8> {
        self.real_str(id).into_bytes()
    }
    fn typed(&mut self) -> Vec<u8> {
        b"Attack at dawn (1)!".to_vec()
    }
    fn observer(&mut self, _: &ee_sim::World) -> bool {
        false
    }
    fn checked(&mut self, _: chat_input::Recipient) -> bool {
        false
    }
}

impl crate::menu::post_game::PostGameHost for RealAuditHost {
    fn page(&mut self) -> u32 {
        0
    }
    fn set_page(&mut self, _: crate::menu::post_game::Tab) {}
    fn save_preferences(&mut self) {}
    fn rejoin(&mut self) {}
    fn stats_server(&mut self) -> Option<crate::menu::post_game::StatsServer> {
        None
    }
    fn send_report(&mut self, _: &crate::menu::post_game::StatsServer, _: &[u8]) {}
    fn clear_scenario(&mut self) {}
    fn campaign_name(&mut self) -> Vec<u8> {
        Vec::new()
    }
    fn load_campaign(&mut self, _: &[u8], _: &mut ee_sim::World) -> bool {
        false
    }
    fn set_campaign_name(&mut self, _: &[u8]) {}
    fn prepare_campaign(&mut self) {}
    fn clear_campaign(&mut self) {}
    fn open_screen(&mut self, _: crate::iced_ui::ScreenId, _: &mut ee_sim::World) {}
    fn close_screen(&mut self) {}
    fn string(&mut self, id: u32) -> Vec<u8> {
        self.real_str(id).into_bytes()
    }
    fn player_name(&mut self, _: u32) -> Vec<u8> {
        Vec::new()
    }
    fn history(&mut self, _sim_world: &ee_sim::World) -> crate::menu::post_game::EeScreensPgsHistory {
        crate::menu::post_game::EeScreensPgsHistory {
            records: 0,
            start_time: 0,
            end_time: 600,
            current_record: -1,
            tile_count: 1000,
            victory_enabled: true,
            is_scenario: false,
            is_campaign: false,
            current_slot: 0,
            levels: [0; 5],
        }
    }
    fn series(&mut self, _: u32, _: u32) -> &[ee_sim::units::player_stats::EeUnitsStatPoint] {
        unreachable!("records == 0")
    }
    fn record(&mut self, _index: u32) -> crate::menu::post_game::EeScreensPgsRecord {
        unreachable!("records == 0")
    }
}

impl scenario_editor::ScenarioEditorHost for RealAuditHost {
    fn string(&mut self, id: u32) -> String {
        self.real_str(id)
    }
    fn load_text(&mut self) -> String {
        "Grassland".into()
    }
    fn list_lines(&mut self, _list: scenario_editor::EditorList) -> Vec<String> {
        vec!["Grass".into(), "Desert Sand".into()]
    }
    fn active_page(&mut self) -> EditorPage {
        EditorPage::Terrain
    }
}

impl editor_subscreens::EditorSubscreensHost for RealAuditHost {
    fn string(&mut self, id: u32) -> String {
        self.real_str(id)
    }
    fn combo(&mut self, _combo: editor_subscreens::Combo) -> Option<editor_subscreens::ComboSnapshot> {
        Some(editor_subscreens::ComboSnapshot { lines: vec!["Rome".into(), "Greece".into()], selected: None })
    }
    fn cell(&mut self, _cell: editor_subscreens::Cell) -> String {
        "500".into()
    }
    fn active_page(&mut self) -> EditorPage {
        EditorPage::Players
    }
}

impl editor_triggers::EditorTriggersHost for RealAuditHost {
    fn string(&mut self, id: u32) -> String {
        self.real_str(id)
    }
    fn load_status(&mut self) -> String {
        "Victory Trigger".into()
    }
    fn ui_hidden(&mut self) -> bool {
        true
    }
}

impl campaign_editor::CampaignEditorUiHost for RealAuditHost {
    fn string(&mut self, id: u32) -> String {
        self.real_str(id)
    }
    fn edit_text(&mut self, _control: crate::menu::campaign_editor::Control) -> String {
        "Greek Odyssey".into()
    }
    fn list_lines(&mut self, _control: crate::menu::campaign_editor::Control) -> Vec<String> {
        vec!["Troy.scn".into(), "Marathon.scn".into()]
    }
    fn list_selected(&mut self, _control: crate::menu::campaign_editor::Control) -> Option<usize> {
        Some(0)
    }
    fn combo_lines(&mut self, _control: crate::menu::campaign_editor::Control) -> Vec<String> {
        vec!["(None)".into()]
    }
    fn combo_selected(&mut self, _control: crate::menu::campaign_editor::Control) -> Option<usize> {
        Some(0)
    }
    fn is_unlocked(&mut self, _sim_world: &mut ee_sim::World) -> bool {
        true
    }
}

#[test]
fn font_audit_catches_unknown_family_in_text_and_text_input() {
    let _guard = super::super::mod_tests::font_test_lock();
    assert!(theme::load_runtime_fonts_for_locale(None).expect("no CJK locale").is_empty());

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

/// Audits the texts of a screen run: the fonts requested (the built-in faces, plus the caller's CJK faces), and the
/// texts drawn with `fill_text` (each screen's placed glyphs).
struct Auditor<'h> {
    host_fonts: &'h [ee_iced::HostFallbackFont],
    audited: usize,
    calls: usize,
    drawn: Vec<(String, String)>,
}

impl<'h> Auditor<'h> {
    fn new(host_fonts: &'h [ee_iced::HostFallbackFont]) -> Self {
        Auditor { host_fonts, audited: 0, calls: 0, drawn: Vec::new() }
    }

    fn screen<M>(&mut self, name: &str, element: Element<'_, M, Theme, AuditR>, min_calls: usize) {
        let (fonts, draw_calls, drawn) =
            ee_iced::audit_rendered_fonts_with_host_fonts(element, SIZE, make_inner(), self.host_fonts)
                .unwrap_or_else(|errs| panic!("screen {name} failed render-time font audit: {errs:?}"));
        assert!(!fonts.is_empty(), "screen {name} rendered zero font families");
        assert!(
            draw_calls >= min_calls,
            "screen {name} rendered only {draw_calls} audited text call(s); expected at least {min_calls}"
        );
        self.calls += draw_calls;
        self.drawn.extend(drawn.into_iter().map(|t| (name.to_owned(), t)));
    }
}

/// Every one of the 31 iced screens drawn with `host`'s strings and the lobby's texts `lobby`, through `a`.
fn audit_every_screen(
    host: &mut RealAuditHost,
    lobby: &dyn Fn(&str, &str) -> Option<String>,
    a: &mut Auditor<'_>,
    sim_world: &mut ee_sim::World,
) {
    // 1. main_menu (real English string-table texts)
    let s = main_menu::MainMenu::new(main_menu::Assets::synthetic(), main_menu::Texts::read(&mut *host, sim_world));
    a.screen("main_menu", s.view::<AuditR>(SIZE), 5);
    a.audited += 1;

    // 2. single_player (real English string-table texts + player name input)
    let s = single_player::SinglePlayer::new(
        single_player::Assets::synthetic(),
        single_player::Texts::read(&mut *host, sim_world),
    );
    a.screen("single_player", s.view::<AuditR>(SIZE), 5);
    a.audited += 1;

    // 3. settings (real English string-table texts across video/audio/interface labels & combos)
    let s = settings::SettingsScreen::new(
        settings::Assets::synthetic(),
        settings::Texts::read(&mut *host, false, sim_world),
    );
    a.screen("settings", s.view::<AuditR>(SIZE), 10);
    a.audited += 1;

    // 4. random_map (real English string-table texts + 8 player slots + 10 combos + 5 checkboxes)
    let s =
        random_map::RandomMap::new(random_map::Assets::synthetic(), random_map::Snapshot::read(&mut *host, sim_world));
    a.screen("random_map", s.view::<AuditR>(SIZE), 15);
    a.audited += 1;

    // 5. campaign (real English string-table texts)
    let s = campaign::CampaignPicker::new(
        campaign::Assets::synthetic(),
        campaign::Texts::read(&mut *host, &Default::default(), sim_world),
    );
    a.screen("campaign", s.view::<AuditR>(SIZE), 5);
    a.audited += 1;

    let mut files = crate::iced_ui::nav::Model::default();
    for control in [3, 4] {
        files.list_append(control, b"Empire Save 1");
        files.list_append(control, b"Empire Save 2");
        files.list_select(control, 0, false);
    }
    let picker = |kind| {
        let mut snap = file_picker::Snapshot::localized(kind, |id| host.real_str(id));
        snap.read_model(kind, &files);
        snap
    };

    // 6. load_save (file_picker LoadGame with real English texts + 2 save files)
    let s = file_picker::FilePicker::new(
        file_picker::FilePickerKind::LoadGame,
        file_picker::Assets::synthetic(),
        picker(file_picker::FilePickerKind::LoadGame),
    );
    a.screen("load_save", s.view::<AuditR>(SIZE), 5);
    a.audited += 1;

    // 6b. in_game_load (file_picker InGameLoad form 4 with real English texts + 2 save files)
    let s = file_picker::FilePicker::new(
        file_picker::FilePickerKind::InGameLoad,
        file_picker::Assets::synthetic(),
        picker(file_picker::FilePickerKind::InGameLoad),
    );
    a.screen("in_game_load", s.view::<AuditR>(SIZE), 5);
    a.audited += 1;

    // 7. scenario_picker (file_picker Scenario with real English texts + 2 scenario files)
    let s = file_picker::FilePicker::new(
        file_picker::FilePickerKind::Scenario,
        file_picker::Assets::synthetic(),
        picker(file_picker::FilePickerKind::Scenario),
    );
    a.screen("scenario_picker", s.view::<AuditR>(SIZE), 5);
    a.audited += 1;

    // 8. pause_menu (real English string-table texts)
    let s = pause_menu::PauseMenu::new(
        pause_menu::Assets::synthetic(),
        pause_menu::Texts::read(&mut *host, &Default::default(), sim_world),
    );
    a.screen("pause_menu", s.view::<AuditR>(SIZE), 5);
    a.audited += 1;

    // 9. chat_log (real English string-table texts + 2 chat lines)
    let s = chat_log::ChatLogDialog::new(
        chat_log::Assets::synthetic(),
        chat_log::Texts::localized(
            |id| host.real_str(id),
            b"  [Player 1] Attack at dawn (1)!\n  [Player 2] Attack at dawn (2)!\n",
            false,
        ),
    );
    a.screen("chat_log", s.view::<AuditR>(SIZE), 4);
    a.audited += 1;

    // 10. post_game (real English string-table texts)
    let s =
        post_game::PostGameScreen::new(post_game::Assets::synthetic(), post_game::Texts::read(&mut *host, sim_world));
    a.screen("post_game", s.view::<AuditR>(SIZE), 5);
    a.audited += 1;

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
    a.screen("civ_builder", s.view::<AuditR>(SIZE), 5);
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
    a.screen("civ_builder (save dialog)", s_save.view::<AuditR>(SIZE), 5);
    cb_snap.dialog = civ_builder::DialogSnapshot::Name {
        title: "Name Civilization".into(),
        name: "MyCiv".into(),
        ok_label: "OK".into(),
        cancel_label: "Cancel".into(),
    };
    let s_name = civ_builder::CivBuilderScreen::new(civ_builder::Assets::synthetic(), cb_snap);
    a.screen("civ_builder (name dialog)", s_name.view::<AuditR>(SIZE), 4);
    a.audited += 1;

    // 12. hud (multiple live text controls: resources + population + epoch)
    let hud_snap = hud::Snapshot {
        controls: vec![
            hud::LiveControl {
                player_color: None,
                index: 0,
                rect_frac: [0.02, 0.01, 0.12, 0.04],
                text: "Food: 500".into(),
                disabled: false,
                queue_count: 0,
                number: None,
                button_icon_id: None,
                sprite_source: None,
                blink_start: None,
                attr_icons: (None, None),
                upgrade_available: false,
                status: None,
                status_detail: None,
                help: String::new(),
            },
            hud::LiveControl {
                player_color: None,
                index: 1,
                rect_frac: [0.15, 0.01, 0.25, 0.04],
                text: "Wood: 350".into(),
                disabled: false,
                queue_count: 0,
                number: None,
                button_icon_id: None,
                sprite_source: None,
                blink_start: None,
                attr_icons: (None, None),
                upgrade_available: false,
                status: None,
                status_detail: None,
                help: String::new(),
            },
            hud::LiveControl {
                player_color: None,
                index: 3,
                rect_frac: [0.28, 0.01, 0.38, 0.04],
                text: "Gold: 200".into(),
                disabled: false,
                queue_count: 0,
                number: None,
                button_icon_id: None,
                sprite_source: None,
                blink_start: None,
                attr_icons: (None, None),
                upgrade_available: false,
                status: None,
                status_detail: None,
                help: String::new(),
            },
            hud::LiveControl {
                player_color: None,
                index: 4,
                rect_frac: [0.41, 0.01, 0.51, 0.04],
                text: "Pop: 12/25".into(),
                disabled: false,
                queue_count: 0,
                number: None,
                button_icon_id: None,
                sprite_source: None,
                blink_start: None,
                attr_icons: (None, None),
                upgrade_available: false,
                status: None,
                status_detail: None,
                help: String::new(),
            },
        ],
        ..hud::Snapshot::default()
    };
    let s = hud::HudScreen::new(hud::Assets::synthetic(), hud_snap);
    a.screen("hud", s.view::<AuditR>(SIZE), 2);
    a.audited += 1;

    // 13. save_game (real English texts + file list + text_input)
    files.set_edit_text(save_game::CONTROL_SAVE_NAME, b"Empire Save 1");
    let mut save = save_game::Snapshot::localized(false, |id| host.real_str(id));
    save.read_model(&files);
    let s = save_game::SaveGameDialog::new(save_game::Assets::synthetic(), save);
    a.screen("save_game", s.view::<AuditR>(SIZE), 6);
    a.audited += 1;

    // 14. game_tools (real English string-table texts)
    let s = game_tools::GameTools::new(game_tools::Assets::synthetic(), game_tools::Texts::read(&mut *host, sim_world));
    a.screen("game_tools", s.view::<AuditR>(SIZE), 4);
    a.audited += 1;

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
    a.screen("scenario_intro", s.view::<AuditR>(SIZE), 6);
    a.audited += 1;

    // 16. diplomacy
    let dip_snap = diplomacy::Snapshot {
        title: "Diplomacy".into(),
        ok_label: "OK".into(),
        cancel_label: "Cancel".into(),
        chat_header: "Chat".into(),
        player_header: "Player".into(),
        civ_header: "Civilization".into(),
        stance_header: "Relationship".into(),
        ally_header: "Ally".into(),
        ..Default::default()
    };
    let s = diplomacy::DiplomacyDialog::new(diplomacy::Assets::synthetic(), dip_snap);
    a.screen("diplomacy", s.view::<AuditR>(SIZE), 5);
    a.audited += 1;

    // 17. scenario_editor (real English string-table texts)
    let chrome = scenario_editor::EditorChromeAssets::from_textures(&solid(16, 16), &solid(256, 256), &solid(256, 256));
    let se_snap = scenario_editor::Snapshot::read(&mut *host);
    let s = scenario_editor::ScenarioEditorScreen::new(scenario_editor::Assets { chrome: chrome.clone() }, se_snap);
    a.screen("scenario_editor", s.view::<AuditR>(SIZE), 6);
    a.audited += 1;

    // 18. custom_campaign
    let cc_snap = custom_campaign::Snapshot {
        title: "Custom Campaigns".into(),
        list_label: "Campaigns".into(),
        description_label: "Description".into(),
        ok_label: "OK".into(),
        cancel_label: "Cancel".into(),
        campaigns: vec!["Greek Odyssey".into(), "Roman Empire".into()],
        selected: Some(0),
        description: "Conquer the ancient world.".into(),
    };
    let s = custom_campaign::CustomCampaignDialog::new(custom_campaign::Assets::synthetic(), cc_snap);
    a.screen("custom_campaign", s.view::<AuditR>(SIZE), 6);
    a.audited += 1;

    // 19. campaign_scenario
    let cs_snap = campaign_scenario::Snapshot {
        title: "Greek Campaign".into(),
        select_label: "Select Scenario".into(),
        intro_label: "Scenario Intro".into(),
        difficulty_label: "Difficulty".into(),
        difficulties: vec!["Easy".into(), "Normal".into(), "Hard".into()],
        start_label: "Start".into(),
        back_label: "Back".into(),
        scenarios: vec!["Troy".into(), "Marathon".into()],
        selected_scenario: Some(0),
        description: "Siege of Troy.".into(),
        ..Default::default()
    };
    let s = campaign_scenario::CampaignScenarioScreen::new(campaign_scenario::Assets::synthetic(), cs_snap);
    a.screen("campaign_scenario", s.view::<AuditR>(SIZE), 6);
    a.audited += 1;

    // 20. civ_choice
    let civ_snap = civ_choice::Snapshot {
        title: "Choose Civilization".into(),
        ok_label: "OK".into(),
        cancel_label: "Cancel".into(),
        civs: vec![
            civ_choice::ListRow::Header { text: "Ancient".into(), bold: true },
            civ_choice::ListRow::Item { line: 1, text: "Greece".into() },
            civ_choice::ListRow::Item { line: 2, text: "Rome".into() },
        ],
        selected: Some(1),
        ..Default::default()
    };
    let s = civ_choice::CivChoiceScreen::new(civ_choice::Assets::synthetic(), civ_snap);
    a.screen("civ_choice", s.view::<AuditR>(SIZE), 4);
    a.audited += 1;

    // 21. chat_input (real English string-table texts + typed chat text_input)
    let mut ci_snap = chat_input::Snapshot::read(&mut *host, sim_world);
    ci_snap.text = "gl hf".into();
    let s = chat_input::ChatInputDialog::new(chat_input::Assets::synthetic(), ci_snap);
    a.screen("chat_input", s.view::<AuditR>(SIZE), 4);
    a.audited += 1;

    // 22. splash (registration + copyright + loading label + 2 player progress rows)
    let sp_snap = splash::Snapshot {
        registered_to: "Registered to: Augustus".into(),
        copyright: "Copyright Stainless Steel Studios".into(),
        load_current: 60,
        load_max: 100,
        load_label: "Loading Empire Earth...".into(),
        players: vec![
            splash::PlayerProgress { name: "Augustus".into(), color: [0, 0, 255], current: 100, max: 100 },
            splash::PlayerProgress { name: "Pericles".into(), color: [255, 0, 0], current: 60, max: 100 },
        ],
    };
    let s = splash::SplashScreen::new(splash::Assets::synthetic(), sp_snap);
    a.screen("splash", s.view::<AuditR>(SIZE), 4);
    a.audited += 1;

    // 23. editor_subscreens (real English string-table texts)
    let mut esub_snap = editor_subscreens::Snapshot::read(&mut *host, sim_world);
    esub_snap.page = editor_subscreens::Subscreen::Players(Default::default());
    let s = editor_subscreens::EditorSubscreensScreen::new(
        editor_subscreens::Assets { full_bg: chrome.panel_bg.clone(), chrome: chrome.clone() },
        esub_snap,
    );
    a.screen("editor_subscreens", s.view::<AuditR>(SIZE), 8);
    a.audited += 1;

    // 24. campaign_editor (real English string-table texts + multiple text_inputs)
    let ce_assets = campaign_editor::Assets {
        background: solid(16, 16).handle(),
        button: theme::gold_button_skin(&solid(256, 256)),
        controls: theme::control_skins(&solid(128, 128)),
        fonts: campaign_editor::fonts(&super::super::ui_db::UiDb::repo()).expect("form 24's fonts"),
    };
    let ce_snap = campaign_editor::Snapshot::read(&mut *host, sim_world);
    let s = campaign_editor::CampaignEditorScreen::new(ce_assets, ce_snap);
    a.screen("campaign_editor", s.view::<AuditR>(SIZE), 10);
    a.audited += 1;

    // 25. editor_triggers (real English string-table texts + Conditions workbench)
    let mut et_snap = editor_triggers::Snapshot::read(&mut *host);
    et_snap.ui_hidden = false;
    et_snap.active_sub = crate::editor::editor_tsubs::TriggerSubScreen::Conditions;
    et_snap.has_live_entries = true;
    et_snap.selected_entry = Some(1);
    et_snap.condition_type = ee_sim::scenario::kinds::ConditionKind::PlayerAttribute;
    let s = editor_triggers::EditorTriggersScreen::new(editor_triggers::Assets { chrome }, et_snap);
    a.screen("editor_triggers", s.view::<AuditR>(SIZE), 6);
    a.audited += 1;

    // 26. lan_lobby (populated lobby Texts + player name + game row)
    let lan_snap = lan_lobby::Snapshot {
        mode: lan_lobby::ViewMode::Browser,
        texts: lan_lobby::Texts::read(lobby),
        player_name: "Augustus".into(),
        games: vec![lan_lobby::LanGameRow {
            key: Default::default(),
            name: "Roman Conquest".into(),
            players: 2,
            max_players: 8,
            in_progress: false,
            has_password: false,
            joinable: true,
            ..Default::default()
        }],
        selected_game: Some(Default::default()),
        ..Default::default()
    };
    // the lobby's text is a mono picture where the lobby is drawn 1:1 (lobby_screens::fonts::lobby_text); the audit reads the
    // text iced draws, as on a scaled frame (the lobby smooths its fonts there too)
    let mut s = lan_lobby::LanLobbyScreen::new(lan_lobby::Assets::synthetic(), lan_snap);
    s.set_render_scale(2.0);
    a.screen("lan_lobby", s.view::<AuditR>(SIZE), 8);
    a.audited += 1;

    // 27. lobby_internet (populated lobby Texts + MOTD + username text_input)
    let lobby_snap = lobby_internet::LobbyInternetSnapshot {
        texts: lobby_internet::Texts::read(lobby),
        motd: "Welcome to Empire Earth Online.".into(),
        server_news: "Tournament begins Saturday.".into(),
        username: "Augustus".into(),
        ..Default::default()
    };
    // the lobby's text is a mono picture where the lobby is drawn 1:1 (lobby_screens::fonts::lobby_text); the audit reads the
    // text iced draws, as on a scaled frame (the lobby smooths its fonts there too)
    let mut s = lobby_internet::LobbyRootScreen::new(lobby_internet::Assets::synthetic(), lobby_snap);
    s.set_render_scale(2.0);
    a.screen("lobby_internet", s.view::<AuditR>(SIZE), 8);
    a.audited += 1;

    // 28. lobby_dialogs (populated lobby Texts + the Direct Connect dialog's inputs)
    let dlg = lobby_dialogs::LobbyDialog::DirectConnect(lobby_dialogs::DirectConnectDialog {
        name_input: "LAN Host".into(),
        address_input: "192.168.1.10".into(),
    });
    // the lobby's text is a mono picture where the lobby is drawn 1:1 (lobby_screens::fonts::lobby_text); the audit reads the
    // text iced draws, as on a scaled frame (the lobby smooths its fonts there too)
    let mut s = lobby_dialogs::LobbyDialogsScreen::new(
        lobby_dialogs::Assets::synthetic(),
        lobby_dialogs::Texts::read(lobby),
        dlg,
    );
    s.set_render_scale(2.0);
    a.screen("lobby_dialogs", s.view::<AuditR>(SIZE), 6);
    a.audited += 1;

    // 29. lobby_staging (populated lobby staging Texts + host slot + chat + map types)
    let mut ws_snap = lobby_staging::Snapshot {
        texts: lobby_staging::Texts::read(lobby),
        map_types: vec!["Continental".into(), "Highlands".into()],
        colors: vec![[0, 0, 255], [255, 0, 0], [0, 180, 0]],
        local_player_name: "Augustus".into(),
        status_banner: "Waiting for players...".into(),
        chat: vec![lobby_staging::ChatEntry {
            sender: "Augustus".into(),
            text: "Pick your civ!".into(),
            is_system: false,
            is_team: false,
            whisper: None,
            emote: false,
        }],
        ..Default::default()
    };
    ws_snap.slots[0].kind = lobby_staging::SlotKind::Human {
        player_id: 1,
        name: "Augustus".into(),
        is_host: true,
        is_local: true,
        ping_ms: 15,
    };
    // the lobby's text is a mono picture where the lobby is drawn 1:1 (lobby_screens::fonts::lobby_text); the audit reads the
    // text iced draws, as on a scaled frame (the lobby smooths its fonts there too)
    let mut s = lobby_staging::LobbyStagingScreen::new(lobby_staging::Assets::synthetic(), ws_snap);
    s.set_render_scale(2.0);
    a.screen("lobby_staging", s.view::<AuditR>(SIZE), 10);
    a.audited += 1;

    // 31. modal_dialog (EEUIFError Question mode with real localized strings: Yes=30288, No=30289)
    let md_snap = modal_dialog::Snapshot {
        mode: modal_dialog::DialogMode::Question,
        message: host.real_str(10013),
        align: modal_dialog::TextAlign::Center,
        ok_label: host.real_str(30288),
        no_label: host.real_str(30289),
        cancel_label: String::new(),
        edit_text: String::new(),
        is_password: false,
    };
    let s = modal_dialog::ModalDialogScreen::new(modal_dialog::Assets::synthetic(), md_snap);
    a.screen("modal_dialog", s.view::<AuditR>(SIZE), 3);
    a.audited += 1;
}

#[test]
fn all_29_iced_screens_pass_render_time_font_audit() {
    let sim_world = &mut ee_sim::World::new();
    let _guard = super::super::mod_tests::font_test_lock();
    theme::load_test_fonts();
    assert!(theme::load_runtime_fonts_for_locale(None).expect("no CJK locale").is_empty());
    let mut host = RealAuditHost::english();
    let mut a = Auditor::new(&[]);
    audit_every_screen(&mut host, &lobby_lookup, &mut a, sim_world);
    assert_eq!(a.audited, 31, "every one of the 31 iced screens must be audited");
    eprintln!("OK: audited {} iced screens with {} total non-empty text draw calls", a.audited, a.calls);
}

/// `toolchain/fonts-cjk` (tools/fetch_posix.py fonts-cjk): this checkout's toolchain, else the main checkout's (a
/// worktree shares it, as the Rust build's Liberation fonts do).
fn cjk_font_dir() -> std::path::PathBuf {
    let root = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("../..");
    let own = root.join("toolchain/fonts-cjk");
    if own.is_dir() {
        return own;
    }
    let out = std::process::Command::new("git")
        .arg("-C")
        .arg(&root)
        .args(["worktree", "list", "--porcelain"])
        .output()
        .expect("git worktree list");
    let text = String::from_utf8_lossy(&out.stdout);
    let main = text.lines().next().and_then(|l| l.strip_prefix("worktree ")).expect("the main checkout");
    std::path::Path::new(main).join("toolchain/fonts-cjk")
}

#[test]
fn cjk_translations_draw_real_cjk_text_with_the_cjk_font_on_every_screen() {
    let sim_world = &mut ee_sim::World::new();
    use super::super::toolkit_text::is_cjk_wide;
    use theme::CjkLocale;
    let _guard = super::super::mod_tests::font_test_lock();
    theme::load_test_fonts();
    let dir = cjk_font_dir();
    let language = ee_base::util::strings::language_root();
    for (locale, tag) in
        [(CjkLocale::Korean, "ko"), (CjkLocale::SimplifiedChinese, "zh-CN"), (CjkLocale::TraditionalChinese, "zh-TW")]
    {
        let config = theme::ThemeConfig {
            cjk_fallback_fonts: theme::CJK_FONT_FILES.iter().map(|f| dir.join(f).display().to_string()).collect(),
            ..theme::ThemeConfig::default()
        };
        let host_fonts = theme::load_cjk_fallback_fonts(std::path::Path::new("."), &config, locale)
            .unwrap_or_else(|e| panic!("{e} (python -I tools/fetch_posix.py fonts-cjk)"));
        let cjk_families: Vec<String> = host_fonts.iter().flat_map(|f| f.families.clone()).collect();

        // the translation's game strings and lobby texts
        let rows = ee_base::util::strings::read_language_strings(&language.join(tag)).unwrap();
        let mut host = RealAuditHost { strings: Some(rows.into_iter().map(|(id, text)| (id as u32, text)).collect()) };
        let lobby_texts = crate::lobby::strings::load_lobby(language, tag);
        let lobby = |r: &str, n: &str| lobby_texts.get(r, n).map(str::to_owned).or_else(|| lobby_lookup(r, n));
        let mut a = Auditor::new(&host_fonts);
        audit_every_screen(&mut host, &lobby, &mut a, sim_world);
        assert_eq!(a.audited, 31, "{locale:?}: every screen audited");

        // real CJK text reached the screens, and the CJK font (not a box) draws every character of it
        let mut screens = std::collections::BTreeSet::new();
        let mut chars = std::collections::BTreeSet::new();
        for (screen, text) in &a.drawn {
            for ch in text.chars().filter(|&c| is_cjk_wide(c)) {
                screens.insert(screen.clone());
                chars.insert(ch);
            }
        }
        // Check lobby coverage independently of the game strings.
        let lobby_screens = ["lan_lobby", "lobby_dialogs", "lobby_internet", "lobby_staging"];
        for screen in lobby_screens {
            assert!(screens.contains(screen), "{locale:?}: {screen}");
        }
        let game_count = screens.iter().filter(|s| !lobby_screens.contains(&s.as_str())).count();
        assert!(game_count >= 19, "{locale:?}: CJK text on only {game_count} game screens: {screens:?}");
        for ch in &chars {
            let face = ee_iced::face_covering(*ch);
            assert!(
                face.as_ref().is_some_and(|f| cjk_families.contains(f)),
                "{locale:?}: {ch:?} is drawn by {face:?}, not the CJK font {cjk_families:?}"
            );
        }
        eprintln!("{locale:?}: {} CJK characters on {} screens: {screens:?}", chars.len(), screens.len());
        ee_iced::forget_host_fallback_fonts(&host_fonts);
    }
}
