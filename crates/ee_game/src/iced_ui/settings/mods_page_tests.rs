//! The Mods page: its state, what its controls send, and its pixels.

use super::super::tests::{sample_texts, screen, simulator};
use super::super::{Action, Message as Settings, SettingsScreen, Tab, CTL_OK};
use super::*;
use crate::iced_ui::actions::menus::{settings, MenuAction};
use crate::iced_ui::actions::ScreenAction;
use crate::menu::settings_model::SettingsAct;

fn option(key: &str, kind: OptionKind, value: &str) -> ModOption {
    let help = format!("What {key} does.");
    let (key, value) = (key.to_string(), value.to_string());
    let default = value.clone();
    ModOption { label: key.clone(), key, help, kind, startup: false, cosmetic: false, default, value }
}

fn made(name: &str, enabled: bool, options: Vec<ModOption>) -> Mod {
    Mod {
        folder: name.to_string(),
        directory: std::path::PathBuf::new(),
        id: format!("test.{name}"),
        name: name.to_string(),
        version: "1.2".to_string(),
        description: format!("{name} is a mod with a description that is long enough for a second line of the page."),
        requires: Vec::new(),
        replaces_aoc: false,
        cosmetic: name == "Sounds",
        default_on: false,
        window_title: String::new(),
        game_version: String::new(),
        options,
        enabled,
        problem: None,
    }
}

fn header(level: i64, open: bool) -> OptionKind {
    OptionKind::Header { level, open }
}

/// Four mods: "Ages" with settings of each kind, one that is off, one without settings, one that lacks another.
fn choice() -> Choice {
    let slider = OptionKind::Slider { min: 0.5, max: 2.0, step: 0.1 };
    let entries = OptionKind::Choice(vec!["Small".into(), "Large".into()]);
    let options = vec![
        option("Units", header(1, true), ""),
        option("Speed", slider, "1"),
        option("Ships", header(2, false), ""),
        option("Fast ships", OptionKind::Toggle, "0"),
        option("World", header(1, true), ""),
        option("Size", entries, "Small"),
        option("Animals", OptionKind::Toggle, "1"),
    ];
    let mut lacking = made("Lacking", true, Vec::new());
    lacking.requires = vec!["test.Nothing".into()];
    let mods =
        vec![made("Ages", true, options), made("Quiet", false, Vec::new()), made("Sounds", true, vec![]), lacking];
    Choice { started: mods.clone(), mods, left_out: vec![("Sounds".into(), "its script failed".into())] }
}

fn mods_screen(in_game: bool) -> SettingsScreen {
    let mut texts = sample_texts();
    texts.initial.in_game = in_game;
    texts.mods = Some(choice());
    let mut s = screen();
    s.set_texts(texts);
    s.update(Settings::SelectTab(Tab::Mods));
    s
}

fn send(s: &mut SettingsScreen, message: Message) {
    assert_eq!(s.update(Settings::Mods(message)), None);
}

fn order(page: &ModsPage) -> Vec<&str> {
    page.mods.iter().map(|m| m.name.as_str()).collect()
}

#[test]
fn the_tab_is_there_only_with_mods() {
    let keys = |s: &SettingsScreen| {
        let mut renderer = iced_tiny_skia::Renderer::new(iced_core::Font::DEFAULT, iced_core::Pixels(16.0));
        let size = Size::new(1024.0, 768.0);
        let found = ee_iced::probe::probe(s.view::<iced_tiny_skia::Renderer>(size), size, &mut renderer);
        found.iter().map(|p| p.key).collect::<Vec<_>>()
    };
    assert!(!keys(&screen()).contains(&"mods_tab"));
    let s = mods_screen(false);
    let there = keys(&s);
    for key in ["video_tab", "mods_tab", "mod_1", "mod_4", "mod_use", "mod_down", "mod_setting_1", "mod_setting_6"] {
        assert!(there.contains(&key), "{key}: {there:?}");
    }
    // the first mod does not go up, and nothing scrolls
    for key in ["mod_up", "mod_5", "mod_setting_7", "mods_scroll", "mod_settings_scroll"] {
        assert!(!there.contains(&key), "{key}");
    }
}

#[test]
fn a_change_asks_for_a_restart_and_its_undoing_does_not() {
    let mut s = mods_screen(false);
    assert!(!s.restarts());
    send(&mut s, Message::Slide(1, 10));
    assert_eq!(s.mods.mods[0].options[1].value, "1.5");
    assert!(s.restarts());
    send(&mut s, Message::Slide(1, 5));
    assert!(!s.restarts());
    // Ages after Quiet, which is off: the same mods run in the same order
    send(&mut s, Message::MoveDown);
    assert_eq!((order(&s.mods), s.mods.chosen), (vec!["Quiet", "Ages", "Sounds", "Lacking"], 1));
    assert!(!s.restarts());
    send(&mut s, Message::MoveDown);
    assert!(s.restarts());
    send(&mut s, Message::Choose(0));
    send(&mut s, Message::Enable(true));
    assert!(s.mods.mods[0].enabled);
    s.update(Settings::Cancel);
    assert_eq!(order(&s.mods), ["Ages", "Quiet", "Sounds", "Lacking"]);
    assert!(!s.restarts());
    // while a game is in play the change waits for the next start
    let mut s = mods_screen(true);
    send(&mut s, Message::Enable(false));
    assert!(!s.restarts() && s.mods.needs_restart());
}

#[test]
fn a_shut_heading_hides_its_rows() {
    let mut page = ModsPage::new(choice());
    assert_eq!(page.shown_options(), [0, 1, 2, 4, 5, 6]);
    page.update(Message::Fold(2));
    assert_eq!(page.shown_options(), [0, 1, 2, 3, 4, 5, 6]);
    page.update(Message::Fold(0));
    assert_eq!(page.shown_options(), [0, 4, 5, 6]);
    page.update(Message::Fold(0));
    page.update(Message::Fold(2));
    assert_eq!(page.shown_options(), [0, 1, 2, 4, 5, 6]);
}

#[test]
fn values_change_and_the_defaults_come_back() {
    let mut s = mods_screen(false);
    send(&mut s, Message::Pick(5, 1));
    send(&mut s, Message::Toggle(6, false));
    // what a setting is not, and a setting that is not there
    send(&mut s, Message::Pick(5, 7));
    send(&mut s, Message::Slide(5, 1));
    send(&mut s, Message::Toggle(70, true));
    let values = |s: &SettingsScreen| s.mods.mods[0].options.iter().map(|o| o.value.clone()).collect::<Vec<_>>();
    assert_eq!(values(&s), ["", "1", "", "0", "", "Large", "0"]);
    assert_eq!(s.update(Settings::RestoreDefaults), None);
    assert_eq!(values(&s), ["", "1", "", "0", "", "Small", "1"]);
}

#[test]
fn long_lists_scroll_and_keep_the_moved_mod_in_sight() {
    let mods: Vec<_> = (0..40).map(|i| made(&format!("Mod {i}"), false, Vec::new())).collect();
    let mut page = ModsPage::new(Choice { started: mods.clone(), mods, left_out: Vec::new() });
    page.update(Message::ScrollList(99));
    assert_eq!(page.list_top, 12);
    page.update(Message::ScrollList(0));
    page.update(Message::Choose(27));
    page.update(Message::MoveDown);
    assert_eq!((page.chosen, page.list_top), (28, 1));
    let options = (0..20).map(|i| option(&format!("o{i}"), OptionKind::Toggle, "0")).collect();
    let mods = vec![made("Many", true, options)];
    let mut page = ModsPage::new(Choice { started: mods.clone(), mods, left_out: Vec::new() });
    page.update(Message::ScrollOptions(99));
    assert_eq!(page.option_top, 8);
}

#[test]
fn a_mod_that_does_not_run_says_why() {
    let mut page = ModsPage::new(choice());
    let why = |page: &ModsPage, at: usize| page.problems()[at].clone();
    assert_eq!(why(&page, 0), None);
    assert_eq!(why(&page, 2).as_deref(), Some("its script failed"));
    assert_eq!(why(&page, 3).as_deref(), Some("it requires test.Nothing, which is not on"));
    // with other mods the script may run
    page.update(Message::Enable(false));
    assert_eq!(why(&page, 2), None);
    page.update(Message::Choose(3));
    page.update(Message::Enable(false));
    assert_eq!(why(&page, 3), None);
}

#[test]
fn ok_sends_the_restart_before_it_closes_the_screen() {
    let ok = || ScreenAction::Menu(MenuAction::Settings(Action::new(CTL_OK, SettingsAct::Click)));
    assert_eq!(settings(&mut mods_screen(false), Settings::Ok), [ok()]);
    let mut s = mods_screen(false);
    // (as if the files had been changed since the start: OK has nothing to write)
    s.mods.choice.started[0].enabled = false;
    assert_eq!(settings(&mut s, Settings::Ok), [ScreenAction::Menu(MenuAction::Restart), ok()]);
    let click = [ScreenAction::Menu(MenuAction::Click)];
    assert_eq!(settings(&mut s, Settings::Mods(Message::MoveDown)), click);
    assert_eq!(settings(&mut s, Settings::SelectTab(Tab::Mods)), click);
    assert!(settings(&mut s, Settings::Mods(Message::Slide(1, 3))).is_empty());
}

#[test]
fn the_page_s_controls_send_its_messages() {
    let s = mods_screen(false);
    let press = |at: [f32; 4]| {
        let mut ui = simulator(&s);
        ui.point_at(iced_core::Point::new(at[0] + 9.0, (at[1] + at[3]) / 2.0));
        ui.simulate(iced_test::simulator::click());
        ui.into_messages().filter(|m| !matches!(m, Settings::Mods(Message::Hover(..)))).collect::<Vec<_>>()
    };
    let row = |n: f32| [LIST[0], LIST[1] + LIST_ROW * n, LIST[2], LIST[1] + LIST_ROW * (n + 1.0)];
    let setting =
        |n: f32, left: f32| [left, OPTIONS[1] + OPTION_ROW * n, OPTION_RIGHT, OPTIONS[1] + OPTION_ROW * n + 28.0];
    assert_eq!(press(row(1.0)), [Settings::Mods(Message::Choose(1))]);
    assert_eq!(press(MOVE_DOWN), [Settings::Mods(Message::MoveDown)]);
    assert_eq!(press(USE), [Settings::Mods(Message::Enable(false))]);
    assert_eq!(press(setting(0.0, OPTIONS[0] + 24.0)), [Settings::Mods(Message::Fold(0))]);
    assert_eq!(press(setting(5.0, OPTIONS[0])), [Settings::Mods(Message::Toggle(6, false))]);
}

/// Moving over a setting shows its help, over its name and its control alike.
#[test]
fn the_row_under_the_pointer_is_the_hovered_one() {
    let mut s = mods_screen(false);
    for (row, x) in [(1, 440.0), (1, 700.0), (4, 700.0), (1, 800.0), (0, 500.0)] {
        let messages = {
            let mut ui = simulator(&s);
            for at in
                [iced_core::Point::new(5.0, 5.0), iced_core::Point::new(x, OPTIONS[1] + OPTION_ROW * row as f32 + 14.0)]
            {
                ui.point_at(at);
                ui.simulate([iced_core::Event::Mouse(mouse::Event::CursorMoved { position: at })]);
            }
            ui.into_messages().collect::<Vec<_>>()
        };
        assert!(messages.contains(&Settings::Mods(Message::Hover(row, true))), "{row} {x}: {messages:?}");
        messages.into_iter().for_each(|m| assert_eq!(s.update(m), None));
        assert_eq!(s.mods.hovered, Some(row));
    }
    send(&mut s, Message::Hover(3, false));
    assert_eq!(s.mods.hovered, Some(0));
    send(&mut s, Message::Hover(0, false));
    assert_eq!(s.mods.hovered, None);
}

#[test]
fn pixels_of_the_page() {
    let mut s = mods_screen(false);
    let first = crate::iced_ui::golden::check(&mut simulator(&s), "settings_mods");
    send(&mut s, Message::Choose(3));
    let problem = crate::iced_ui::golden::check(&mut simulator(&s), "settings_mods_problem");
    assert_ne!(first, problem);
    crate::iced_ui::golden::assert_layout_at_800x600_and_1920x1080("settings mods", |size| {
        s.view::<iced_tiny_skia::Renderer>(size)
    });
}
