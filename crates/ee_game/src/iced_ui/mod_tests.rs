//! Unit tests for `iced_ui` routing, stacking, batching, and focus management.

use super::bridge::run_batch;
use super::mailbox::{OpenedTexts, ScreenAction};
use super::runtime::{MailboxClipboard, Runtime, Screen};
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

fn font_test_lock() -> std::sync::MutexGuard<'static, ()> {
    static LOCK: std::sync::OnceLock<std::sync::Mutex<()>> = std::sync::OnceLock::new();
    LOCK.get_or_init(|| std::sync::Mutex::new(())).lock().unwrap_or_else(|e| e.into_inner())
}

#[test]
fn the_tests_text_uses_only_the_built_in_faces() {
    use iced_core::{font::Weight, Font};

    let _guard = font_test_lock();
    theme::load_test_fonts();
    assert!(ee_iced::host_fallback_fonts().is_empty());
    let faces = ee_iced::font_faces();
    assert!(faces.iter().all(|(_, from_bytes)| *from_bytes), "no face from the machine: {faces:?}");
    for family in ["Liberation Sans", "Liberation Serif"] {
        assert!(faces.iter().any(|(f, _)| f == family), "{family} is built in (theme::sans / theme::serif)");
    }

    // Font::DEFAULT and every theme font helper must resolve cleanly to a loaded built-in face.
    assert_eq!(ee_iced::check_builtin_font(Font::DEFAULT).as_deref(), Ok("Liberation Sans"));
    assert_eq!(ee_iced::check_builtin_font(theme::sans(Weight::Normal)).as_deref(), Ok("Liberation Sans"));
    assert_eq!(ee_iced::check_builtin_font(theme::sans(Weight::Bold)).as_deref(), Ok("Liberation Sans"));
    assert_eq!(ee_iced::check_builtin_font(theme::serif(Weight::Normal)).as_deref(), Ok("Liberation Serif"));
    assert_eq!(ee_iced::check_builtin_font(theme::serif(Weight::Bold)).as_deref(), Ok("Liberation Serif"));

    // Unknown / host-only font families must fail the check rather than silently falling back.
    for unknown in ["NoSuchFontFamily", "Arial", "Segoe UI", "Tahoma", "Times New Roman"] {
        assert!(
            ee_iced::check_builtin_font(Font::with_name(unknown)).is_err(),
            "unknown family {unknown:?} must fail check_builtin_font"
        );
    }
}

#[test]
fn runtime_font_init_forgets_system_fonts_unconditionally() {
    use iced_core::{font::Weight, Font};

    let _guard = font_test_lock();
    theme::load_runtime_fonts_for_locale(None);
    assert!(ee_iced::host_fallback_fonts().is_empty(), "non-CJK runtime init must load zero host fallback faces");
    let faces = ee_iced::font_faces();
    assert!(faces.iter().all(|(_, from_bytes)| *from_bytes), "runtime init must not keep host fonts: {faces:?}");
    assert_eq!(ee_iced::check_builtin_font(Font::DEFAULT).as_deref(), Ok("Liberation Sans"));
    assert_eq!(ee_iced::check_builtin_font(theme::sans(Weight::Normal)).as_deref(), Ok("Liberation Sans"));
    assert_eq!(ee_iced::check_builtin_font(theme::serif(Weight::Normal)).as_deref(), Ok("Liberation Serif"));
    assert!(ee_iced::check_builtin_font(Font::with_name("UnknownHostFont")).is_err());
}

#[test]
fn cjk_host_fallback_fonts_are_explicitly_recorded_and_distinguishable_from_builtins() {
    let _guard = font_test_lock();
    theme::load_runtime_fonts_for_locale(None);
    assert!(ee_iced::host_fallback_fonts().is_empty());

    let tmp_dir = std::env::temp_dir().join(format!("ee_cjk_host_font_test_{}", std::process::id()));
    let _ = std::fs::create_dir_all(&tmp_dir);
    let font_path = tmp_dir.join("host_cjk_sample.ttf");
    std::fs::write(&font_path, ee_base::plat_ui::font::builtin_sans()[0]).expect("write temp font");

    let cfg = theme::ThemeConfig { cjk_fallback_fonts: vec!["host_cjk_sample.ttf".to_string()], ..Default::default() };
    let loaded = theme::load_cjk_fallback_fonts(&tmp_dir, &cfg, Some(theme::CjkLocale::SimplifiedChinese), 1);
    assert_eq!(loaded, 1);

    let tracked = ee_iced::host_fallback_fonts();
    assert_eq!(tracked.len(), 1);
    assert!(tracked[0].path.ends_with("host_cjk_sample.ttf"), "unexpected path: {:?}", tracked[0].path);
    assert!(!tracked[0].families.is_empty());
    assert!(
        ee_iced::font_faces().iter().any(|(_, is_builtin)| !is_builtin),
        "host fallback face must be distinguished from built-in faces"
    );

    // Restore clean non-CJK built-in state for any subsequent tests and remove temp file.
    theme::load_runtime_fonts_for_locale(None);
    assert!(ee_iced::host_fallback_fonts().is_empty());
    let _ = std::fs::remove_file(&font_path);
    let _ = std::fs::remove_dir(&tmp_dir);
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

#[test]
fn probed_editor_state_reports_rendered_tab_and_trigger_sub_independently_of_toolkit() {
    use ee_iced::probe::probe;
    use iced_core::{Pixels, Size};

    struct StubEditorHost;
    impl scenario_editor::ScenarioEditorHost for StubEditorHost {
        fn string(&mut self, id: u32) -> String {
            format!("s{id}")
        }
        fn label_text(&mut self, _control: u32) -> String {
            String::new()
        }
        fn list_lines(&mut self, _control: u32) -> Vec<String> {
            Vec::new()
        }
        fn active_tab_index(&mut self) -> usize {
            0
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
            String::new()
        }
        fn list_lines(&mut self, _control: u32) -> Vec<String> {
            Vec::new()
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
            String::new()
        }
        fn list_lines(&mut self, _control: u32) -> Vec<String> {
            Vec::new()
        }
        fn list_selection(&mut self, _control: u32) -> Option<usize> {
            None
        }
        fn is_visible(&mut self, _control: u32) -> bool {
            false
        }
        fn is_checked(&mut self, _control: u32) -> bool {
            false
        }
    }

    let solid = |w: u32, h: u32| ee_iced::Rgba { width: w, height: h, pixels: vec![128; (w * h * 4) as usize] };
    let chrome = scenario_editor::EditorChromeAssets::from_textures(&solid(16, 16), &solid(256, 256), &solid(256, 256));
    let size = Size::new(1024.0, 768.0);
    let mut renderer = iced_tiny_skia::Renderer::new(theme::sans(iced_core::font::Weight::Normal), Pixels(14.0));
    let mut host = StubEditorHost;

    // ScenarioEditor Map (tab 0) and Terrain (tab 2) — probed directly from rendered widget tree.
    let mut se_snap = scenario_editor::Snapshot::read(&mut host);
    se_snap.active_tab = scenario_editor::EditorTab::Map;
    let se_map =
        scenario_editor::ScenarioEditorScreen::new(scenario_editor::Assets { chrome: chrome.clone() }, se_snap.clone());
    let probed_map = probe(se_map.view::<iced_tiny_skia::Renderer>(size), size, &mut renderer);
    assert_eq!(probed_editor_state(&probed_map), Some((0, -1)));

    se_snap.active_tab = scenario_editor::EditorTab::Terrain;
    let se_terrain =
        scenario_editor::ScenarioEditorScreen::new(scenario_editor::Assets { chrome: chrome.clone() }, se_snap);
    let probed_terrain = probe(se_terrain.view::<iced_tiny_skia::Renderer>(size), size, &mut renderer);
    assert_eq!(probed_editor_state(&probed_terrain), Some((2, -1)));

    // EditorSubscreens Players (tab 5).
    let mut esub_snap = editor_subscreens::Snapshot::read(&mut host);
    esub_snap.active_subscreen = editor_subscreens::SubscreenKind::Players;
    let esub = editor_subscreens::EditorSubscreensScreen::new(
        editor_subscreens::Assets { full_bg: chrome.panel_bg.clone(), chrome: chrome.clone() },
        esub_snap,
    );
    let probed_players = probe(esub.view::<iced_tiny_skia::Renderer>(size), size, &mut renderer);
    assert_eq!(probed_editor_state(&probed_players), Some((5, -1)));

    // EditorTriggers: empty Triggers (4, 0), Conditions with entry (4, 1), Effects (4, 2), Objects (4, 3), Areas (4, 4).
    let mut et_snap = editor_triggers::Snapshot::read(&mut host);
    et_snap.active_sub = editor_triggers::TriggerSubScreen::Triggers;
    et_snap.has_live_entries = false;
    et_snap.selected_entry = None;
    let et_trig =
        editor_triggers::EditorTriggersScreen::new(editor_triggers::Assets { chrome: chrome.clone() }, et_snap.clone());
    let probed_et_trig = probe(et_trig.view::<iced_tiny_skia::Renderer>(size), size, &mut renderer);
    assert_eq!(probed_editor_state(&probed_et_trig), Some((4, 0)));

    et_snap.has_live_entries = true;
    et_snap.selected_entry = Some(1);
    for (sub, expected_sub) in [
        (editor_triggers::TriggerSubScreen::Conditions, 1),
        (editor_triggers::TriggerSubScreen::Effects, 2),
        (editor_triggers::TriggerSubScreen::Objects, 3),
        (editor_triggers::TriggerSubScreen::Areas, 4),
    ] {
        let mut s = et_snap.clone();
        s.active_sub = sub;
        s.condition_type = editor_triggers::ConditionType::PlayerAttribute;
        let et = editor_triggers::EditorTriggersScreen::new(editor_triggers::Assets { chrome: chrome.clone() }, s);
        let probed = probe(et.view::<iced_tiny_skia::Renderer>(size), size, &mut renderer);
        assert_eq!(
            probed_editor_state(&probed),
            Some((4, expected_sub)),
            "expected iced probe to report (4, {expected_sub}) for {sub:?}"
        );
    }

    // Non-editor screen (MainMenu) reports None.
    let menu = main_menu::MainMenu::new(main_menu::Assets::synthetic(), main_menu::Texts::default());
    let probed_menu = probe(menu.view::<iced_tiny_skia::Renderer>(size), size, &mut renderer);
    assert_eq!(probed_editor_state(&probed_menu), None);
}

#[test]
fn render_time_font_audit_rejects_unknown_families_and_passes_real_screens() {
    use ee_iced::{audit_rendered_fonts, FontAuditRenderer};
    use iced_core::{Font, Pixels, Size, Theme};

    type AuditR = FontAuditRenderer<iced_tiny_skia::Renderer>;

    let _guard = font_test_lock();
    theme::load_runtime_fonts_for_locale(None);

    let size = Size::new(1024.0, 768.0);
    let make_inner = || iced_tiny_skia::Renderer::new(theme::sans(iced_core::font::Weight::Normal), Pixels(14.0));

    // 1. Rendering a widget with an unknown / host-only family MUST fail the render-time audit.
    for bad in ["NoSuchFontFamily", "Arial"] {
        let bad_el: iced_core::Element<'_, (), Theme, AuditR> =
            iced_widget::text("Bad font").font(Font::with_name(bad)).size(14.0).into();
        let err = audit_rendered_fonts(bad_el, size, make_inner())
            .expect_err(&format!("rendering with {bad:?} must fail render-time font audit"));
        assert!(err.iter().any(|e| e.contains(bad)), "expected {bad:?} in {err:?}");
    }

    // 2. Real iced screens must pass with 100% compiled-in families.
    let menu = main_menu::MainMenu::new(main_menu::Assets::synthetic(), main_menu::Texts::default());
    let menu_fonts = audit_rendered_fonts(menu.view::<AuditR>(size), size, make_inner())
        .expect("MainMenu must use only built-in font families");
    assert!(!menu_fonts.is_empty(), "MainMenu must render at least one text widget");

    let sp = single_player::SinglePlayer::new(single_player::Assets::synthetic(), single_player::Texts::default());
    let sp_fonts = audit_rendered_fonts(sp.view::<AuditR>(size), size, make_inner())
        .expect("SinglePlayer must use only built-in font families");
    assert!(!sp_fonts.is_empty(), "SinglePlayer must render at least one text widget");

    let solid = |w: u32, h: u32| ee_iced::Rgba { width: w, height: h, pixels: vec![128; (w * h * 4) as usize] };
    let chrome = scenario_editor::EditorChromeAssets::from_textures(&solid(16, 16), &solid(256, 256), &solid(256, 256));

    struct StubHost;
    impl scenario_editor::ScenarioEditorHost for StubHost {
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
    impl editor_subscreens::EditorSubscreensHost for StubHost {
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
    impl editor_triggers::EditorTriggersHost for StubHost {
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

    let mut host = StubHost;
    let se_snap = scenario_editor::Snapshot::read(&mut host);
    let se = scenario_editor::ScenarioEditorScreen::new(scenario_editor::Assets { chrome: chrome.clone() }, se_snap);
    let se_fonts = audit_rendered_fonts(se.view::<AuditR>(size), size, make_inner())
        .expect("ScenarioEditorScreen must use only built-in font families");
    assert!(!se_fonts.is_empty());

    let mut esub_snap = editor_subscreens::Snapshot::read(&mut host);
    esub_snap.active_subscreen = editor_subscreens::SubscreenKind::Players;
    let esub = editor_subscreens::EditorSubscreensScreen::new(
        editor_subscreens::Assets { full_bg: chrome.panel_bg.clone(), chrome: chrome.clone() },
        esub_snap,
    );
    let esub_fonts = audit_rendered_fonts(esub.view::<AuditR>(size), size, make_inner())
        .expect("EditorSubscreensScreen must use only built-in font families");
    assert!(!esub_fonts.is_empty());

    let mut et_snap = editor_triggers::Snapshot::read(&mut host);
    et_snap.active_sub = editor_triggers::TriggerSubScreen::Conditions;
    et_snap.has_live_entries = true;
    et_snap.selected_entry = Some(1);
    et_snap.condition_type = editor_triggers::ConditionType::PlayerAttribute;
    let et = editor_triggers::EditorTriggersScreen::new(editor_triggers::Assets { chrome }, et_snap);
    let et_fonts = audit_rendered_fonts(et.view::<AuditR>(size), size, make_inner())
        .expect("EditorTriggersScreen must use only built-in font families");
    assert!(!et_fonts.is_empty());
}

#[test]
fn every_iced_screen_string_id_resolves_in_real_string_table() {
    struct RealStringHost {
        seen: BTreeSet<u32>,
        missing: Vec<u32>,
        active_tab: usize,
    }

    impl RealStringHost {
        fn new() -> Self {
            Self { seen: BTreeSet::new(), missing: Vec::new(), active_tab: 0 }
        }

        fn resolve(&mut self, id: u32) -> String {
            self.seen.insert(id);
            let text = u16::try_from(id).ok().and_then(ee_base::util::strings::resource_string);
            match text {
                Some(s) if !s.is_empty() => s.to_string(),
                _ => {
                    self.missing.push(id);
                    String::new()
                }
            }
        }
    }

    impl scenario_editor::ScenarioEditorHost for RealStringHost {
        fn string(&mut self, id: u32) -> String {
            self.resolve(id)
        }
        fn label_text(&mut self, _control: u32) -> String {
            String::new()
        }
        fn list_lines(&mut self, _control: u32) -> Vec<String> {
            Vec::new()
        }
        fn list_selection(&mut self, _control: u32) -> Option<usize> {
            None
        }
        fn is_checked(&mut self, _control: u32) -> bool {
            false
        }
        fn active_tab_index(&mut self) -> usize {
            self.active_tab
        }
        fn ui_hidden(&mut self) -> bool {
            false
        }
    }

    impl editor_subscreens::EditorSubscreensHost for RealStringHost {
        fn string(&mut self, id: u32) -> String {
            self.resolve(id)
        }
        fn label_text(&mut self, _control: u32) -> String {
            String::new()
        }
        fn list_lines(&mut self, _control: u32) -> Vec<String> {
            Vec::new()
        }
        fn active_tab_index(&mut self) -> usize {
            self.active_tab
        }
    }

    impl editor_triggers::EditorTriggersHost for RealStringHost {
        fn string(&mut self, id: u32) -> String {
            self.resolve(id)
        }
        fn label_text(&mut self, _control: u32) -> String {
            String::new()
        }
        fn list_lines(&mut self, _control: u32) -> Vec<String> {
            Vec::new()
        }
        fn list_selection(&mut self, _control: u32) -> Option<usize> {
            None
        }
        fn is_visible(&mut self, _control: u32) -> bool {
            false
        }
        fn is_checked(&mut self, _control: u32) -> bool {
            false
        }
    }

    impl campaign_editor::CampaignEditorUiHost for RealStringHost {
        fn string(&mut self, id: u32) -> String {
            self.resolve(id)
        }
        fn edit_text(&mut self, _control: u32) -> String {
            String::new()
        }
        fn list_lines(&mut self, _control: u32) -> Vec<String> {
            Vec::new()
        }
        fn list_selected(&mut self, _control: u32) -> Option<usize> {
            None
        }
        fn combo_lines(&mut self, _control: u32) -> Vec<String> {
            Vec::new()
        }
        fn combo_selected(&mut self, _control: u32) -> Option<usize> {
            None
        }
        fn is_unlocked(&mut self) -> bool {
            false
        }
    }

    impl civ_choice::CivChoiceUiHost for RealStringHost {
        fn string(&mut self, id: u32) -> String {
            self.resolve(id)
        }
        fn civ_list(&mut self) -> (Vec<Vec<u8>>, Option<usize>) {
            (Vec::new(), None)
        }
        fn stats_list(&mut self) -> Vec<Vec<u8>> {
            Vec::new()
        }
        fn is_power_level(&mut self, _level: u32) -> bool {
            false
        }
        fn is_visible(&mut self, _control: u32) -> bool {
            false
        }
        fn label_text(&mut self, _control: u32) -> String {
            String::new()
        }
    }

    let mut host = RealStringHost::new();

    // 1. Scenario Editor main shell (all 7 form tabs + EDITOR_TABS & TOOLBAR_BUTTONS help strings)
    for tab in 0..7 {
        host.active_tab = tab;
        let _ = scenario_editor::Snapshot::read(&mut host);
    }
    for spec in crate::screens::editor_form::EDITOR_TABS {
        host.resolve(spec.help);
    }
    for spec in crate::screens::editor_form::TOOLBAR_BUTTONS {
        host.resolve(spec.help);
    }

    // 2. Scenario Editor sub-screens (Map, Players, Areas, Instructions, Groups, Tech)
    for tab in 0..7 {
        host.active_tab = tab;
        let _ = editor_subscreens::Snapshot::read(&mut host);
    }

    // 3. Trigger Editor (Triggers, Conditions, Effects, Objects, Areas)
    let _ = editor_triggers::Snapshot::read(&mut host);

    // 4. Campaign Editor
    let _ = campaign_editor::Snapshot::read(&mut host);

    // 5. Civ Choice
    let _ = civ_choice::Snapshot::read(&mut host);

    assert!(host.seen.len() >= 80, "expected >= 80 resolved string IDs, got {}", host.seen.len());
    assert!(
        host.missing.is_empty(),
        "iced screens reference string table IDs missing from the real English string table: {:?}",
        host.missing
    );

    // Also verify on-disk retail / open-data tree if present (`EE_DATA_ROOT`, `build/data-root`, `build/open_data/tree`).
    let candidates = [
        std::env::var_os("EE_DATA_ROOT").map(std::path::PathBuf::from),
        Some(std::path::PathBuf::from("build/data-root")),
        Some(std::path::PathBuf::from("build/open_data/tree")),
    ];
    let data_root = candidates.into_iter().flatten().find(|p| p.join("Data/db/dbuicontrols.csv").is_file());
    let Some(root) = data_root else {
        eprintln!(
            "SKIP: no EE_DATA_ROOT / build/data-root / build/open_data/tree found for on-disk dbuicontrols.csv check ({} in-process string IDs verified)",
            host.seen.len()
        );
        return;
    };
    let csv = std::fs::read_to_string(root.join("Data/db/dbuicontrols.csv")).expect("read dbuicontrols.csv");
    assert!(
        csv.contains("campaign_editor_form") && csv.contains(",30202,") && csv.contains(",7063,"),
        "dbuicontrols.csv under {} did not contain expected campaign_editor_form string IDs",
        root.display()
    );
    eprintln!(
        "OK: resolved {} unique iced screen string IDs against real English string table + verified {}",
        host.seen.len(),
        root.join("Data/db/dbuicontrols.csv").display()
    );
}
