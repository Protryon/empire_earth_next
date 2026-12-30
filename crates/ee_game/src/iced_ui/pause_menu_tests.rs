//! Unit tests (Levels 1–3) for the iced in-game pause/options menu (form 28, `in_game_options_form`).

use super::*;
use crate::menu::main_game_options::Button;
use iced_core::{Point, Rectangle, Settings, Theme};
use iced_test::simulator::Simulator;

type Cpu = iced_tiny_skia::Renderer;

const SIZE: Size = Size::new(1024.0, 768.0);

const LABELS: [&str; 11] = [
    "Return to Game",
    "Resign",
    "Pause",
    "Restart Game",
    "Previous Messages",
    "Play Saved Game",
    "Play Scenario",
    "Save Game",
    "Game Briefing",
    "Game Settings",
    "Exit Empire Earth",
];

/// The game as the menu's open asks it, and the screen's model its toolkit ops write, as the formless host
/// (`menu::menus_ffi::Form::op` / `put`) writes the top screen's.
#[derive(Default)]
struct FakeOptionsHost {
    paused_on_open: bool,
    resumed_on_close: bool,
    closed: bool,
    user_paused: bool,
    is_server: bool,
    multiplayer: bool,
    in_editor: bool,
    hide_resign: bool,
    model: Model,
}

impl FakeOptionsHost {
    /// The menu's open run, then its texts read from the model.
    fn opened(mut self, sim_world: &mut ee_sim::World) -> (Texts, Model) {
        let open = crate::menu::main_game_options::OptionsEvent::Open;
        crate::menu::main_game_options::dispatch(&mut self, open, sim_world);
        assert!(self.paused_on_open);
        let model = self.model.clone();
        (Texts::read(&mut self, &model, sim_world), model)
    }
}

impl OptionsHost for FakeOptionsHost {
    fn pause(&mut self) {
        self.paused_on_open = true;
    }
    fn resume_pending_pause(&mut self) {
        self.resumed_on_close = true;
    }
    fn return_to_editor(&mut self) {
        unreachable!("opening the options form cannot invoke return_to_editor");
    }
    fn toggle_user_pause(&mut self) {
        unreachable!("opening the options form cannot invoke toggle_user_pause");
    }
    fn request_pause(&mut self) {
        unreachable!("opening the options form cannot invoke request_pause");
    }
    fn open_scenario_load(&mut self, _world: &mut ee_sim::World) {
        unreachable!("opening the options form cannot invoke open_scenario_load");
    }
    fn show_briefing(&mut self, _world: &mut ee_sim::World) {
        unreachable!("opening the options form cannot invoke show_briefing");
    }
    fn exit_game(&mut self, _world: &mut ee_sim::World) {
        unreachable!("opening the options form cannot invoke exit_game");
    }
    fn replace_scenario_posted(&mut self, posted: bool) -> bool {
        self.model.replace_scenario_posted(posted)
    }
    fn post_event(&mut self, _event: crate::menu::menu_event::MenuEvent) {
        unreachable!("opening the options form cannot invoke post_event");
    }

    fn resign(&mut self) {
        unreachable!("opening the options form cannot invoke resign");
    }
    fn restart(&mut self) {
        unreachable!("opening the options form cannot invoke restart");
    }
    fn open_screen(&mut self, _id: crate::iced_ui::ScreenId, _world: &mut ee_sim::World) {
        unreachable!("opening the options form cannot invoke open_screen");
    }
    fn close_screen(&mut self, _world: &mut ee_sim::World) {
        self.closed = true;
    }
    fn open_settings(&mut self, _: &mut ee_sim::World) {
        unreachable!("opening the options form cannot open the settings");
    }
    fn ask(&mut self, _text: &[u8], _yes: OptionsEvent) {
        unreachable!("opening the options form cannot invoke ask");
    }
    fn message(&mut self, _text: &[u8]) {
        unreachable!("opening the options form cannot invoke message");
    }
    fn ticks_processed(&mut self, _world: &ee_sim::World) -> u32 {
        1
    }
    fn cannot_exit(&mut self, _world: &ee_sim::World) -> bool {
        unreachable!("opening the options form cannot invoke cannot_exit");
    }
    fn has_briefing_screen(&mut self, _world: &ee_sim::World) -> bool {
        unreachable!("opening the options form cannot invoke has_briefing_screen");
    }

    fn is_server(&mut self, _world: &ee_sim::World) -> bool {
        self.is_server
    }
    fn is_multiplayer(&mut self, _world: &ee_sim::World) -> bool {
        self.multiplayer
    }
    fn in_editor(&mut self) -> bool {
        self.in_editor
    }
    fn user_paused(&mut self, _world: &ee_sim::World) -> bool {
        self.user_paused
    }
    fn resign_hidden(&mut self, _world: &ee_sim::World) -> bool {
        self.hide_resign
    }

    fn stop_options_blinking(&mut self) {}
    fn set_escape_event(&mut self, event: OptionsEvent) {
        self.model.clear_hot_keys();
        self.model.add_hot_key(crate::iced_ui::nav::HotKey::Escape, event);
    }
    fn set_button_event(&mut self, button: Button, event: OptionsEvent) {
        self.model.set_trigger(button.control(), crate::iced_ui::nav::Trigger::ButtonUp, event);
    }
    fn show_button(&mut self, button: Button, shown: bool) {
        self.model.set_display_mode(button.control(), shown.into());
    }
    fn set_button_text(&mut self, button: Button, text: &[u8]) {
        self.model.set_label(button.control(), text);
    }
    fn set_button_help(&mut self, button: Button, id: u32) {
        self.model.set_string_id(button.control(), id);
    }

    fn string(&mut self, id: u32, _sim_world: &mut ee_sim::World) -> Vec<u8> {
        format!("S{id}").into_bytes()
    }
}

fn texts_sp() -> Texts {
    let mut visible = BUTTONS.map(|b| b.default_visible);
    visible[7] = true; // host/server in SP
    Texts {
        labels: LABELS.iter().map(|s| (*s).to_string()).collect(),
        helps: (0..11).map(|n| format!("Pause Help {n}")).collect(),
        visible,
        in_editor: false,
        user_paused: false,
    }
}

fn screen_sp() -> PauseMenu {
    theme::load_test_fonts();
    PauseMenu::new(Assets::synthetic(), texts_sp())
}

fn simulator(s: &PauseMenu) -> Simulator<'_, Message, Theme, Cpu> {
    Simulator::with_size(Settings::default(), SIZE, s.view::<Cpu>(SIZE))
}

// ---- Level 1: Logic

#[test]
fn press_emits_screen_event_and_hover_tracks_help() {
    let mut s = screen_sp();
    for b in &BUTTONS {
        assert_eq!(s.update(Message::Press(b.event)), Some(b.event));
    }
    assert_eq!(s.help, None);
    assert_eq!(s.update(Message::Hover(0, true)), None);
    assert_eq!(s.help, Some(0));
    s.update(Message::Hover(1, false));
    assert_eq!(s.help, Some(0));
    s.update(Message::Hover(0, false));
    assert_eq!(s.help, None);
}

#[test]
fn set_texts_clears_hover_and_updates_mode() {
    let mut s = screen_sp();
    s.update(Message::Hover(2, true));
    let mut t = texts_sp();
    t.in_editor = true;
    t.labels[10] = "Return to Editor".into();
    s.set_texts(t);
    assert_eq!(s.help, None);
    assert_eq!(s.event_for_button(10), OptionsEvent::ReturnToEditor);
}

#[test]
fn escape_returns_from_the_menu_without_releasing_a_manual_or_multiplayer_pause() {
    use crate::menu::main_game_options::dispatch;
    for (is_server, multiplayer, user_paused, should_resume) in [
        (true, false, false, true),
        (true, false, true, false),
        (true, true, false, false),
        (false, true, false, false),
    ] {
        let mut world = ee_sim::World::new();
        let mut host = FakeOptionsHost { is_server, multiplayer, user_paused, ..Default::default() };
        dispatch(&mut host, OptionsEvent::Open, &mut world);
        assert!(host.paused_on_open && !host.closed);
        assert_eq!(host.model.hot_key(crate::iced_ui::nav::HotKey::Escape), Some(OptionsEvent::ReturnToGame.into()));
        dispatch(&mut host, OptionsEvent::ReturnToGame, &mut world);
        assert!(host.closed);
        assert_eq!(host.resumed_on_close, should_resume);
    }
}

#[test]
fn texts_read_single_player_host() {
    let sim_world = &mut ee_sim::World::new();
    let (t, model) = FakeOptionsHost { is_server: true, ..Default::default() }.opened(sim_world);
    assert_eq!(
        model.hot_key(crate::iced_ui::nav::HotKey::Escape),
        Some(OptionsEvent::ReturnToGame.into()),
        "Escape returns to the game"
    );
    assert_eq!(model.trigger(10, crate::iced_ui::nav::Trigger::ButtonUp), Some(OptionsEvent::Exit.into()));
    assert_eq!(
        model.trigger(7, crate::iced_ui::nav::Trigger::ButtonUp),
        Some(OptionsEvent::SaveGame.into()),
        "the host saves"
    );
    assert_eq!(t.labels[0], "S7129");
    assert_eq!(t.labels[2], "S7131");
    assert_eq!(t.labels[10], "S7134");
    assert_eq!(t.helps[10], "S8549");
    assert!(t.visible[0] && t.visible[1] && t.visible[2] && t.visible[3]);
    assert!(!t.visible[4] && !t.visible[8]);
    assert!(t.visible[5] && t.visible[6] && t.visible[7] && t.visible[9] && t.visible[10]);
}

#[test]
fn texts_read_paused_multiplayer_client_and_editor() {
    let sim_world = &mut ee_sim::World::new();
    let (t, _) = FakeOptionsHost { user_paused: true, multiplayer: true, ..Default::default() }.opened(sim_world);
    assert!(t.user_paused);
    assert_eq!(t.labels[2], "S30666"); // Unpause
    assert!(!t.visible[3] && !t.visible[5] && !t.visible[6]); // SP-only buttons hidden
    assert!(!t.visible[7]); // Save hidden for non-server

    let editor = FakeOptionsHost { is_server: true, in_editor: true, hide_resign: true, ..Default::default() };
    let (te, model) = editor.opened(sim_world);
    assert_eq!(model.trigger(10, crate::iced_ui::nav::Trigger::ButtonUp), Some(OptionsEvent::ReturnToEditor.into()));
    assert!(te.in_editor);
    assert!(!te.visible[1]); // Resign hidden
    assert_eq!(te.labels[10], "S31257"); // Return to Editor
    assert_eq!(te.helps[10], "S10046");
}

#[test]
fn button_rects_scale_proportionally() {
    let r1 = button_rect(&BUTTONS[0], Size::new(800.0, 600.0));
    let r2 = button_rect(&BUTTONS[0], Size::new(1600.0, 1200.0));
    assert!((r2.x - r1.x * 2.0).abs() <= 2.0);
    assert!((r2.y - r1.y * 2.0).abs() <= 2.0);
    assert!((r2.width - r1.width * 2.0).abs() <= 2.0);
    assert!((r2.height - r1.height * 2.0).abs() <= 2.0);
    assert_eq!(button_rect(&BUTTONS[10], SIZE), Rectangle { x: 384.0, y: 78.0, width: 256.0, height: 36.0 });
}

// ---- Level 2: Interaction

#[test]
fn every_visible_button_clicks_to_its_event() {
    let s = screen_sp();
    for (n, b) in BUTTONS.iter().enumerate() {
        if !s.texts.visible[n] {
            continue;
        }
        let label = LABELS[n];
        let mut ui = simulator(&s);
        ui.click(label).unwrap_or_else(|e| panic!("{label}: {e:?}"));
        let presses: Vec<OptionsEvent> =
            ui.into_messages().filter_map(|m| if let Message::Press(e) = m { Some(e) } else { None }).collect();
        assert_eq!(presses, vec![b.event], "{label}");
    }
}

#[test]
fn editor_mode_exit_button_clicks_return_to_editor() {
    let mut t = texts_sp();
    t.in_editor = true;
    t.labels[10] = "Return to Editor".into();
    theme::load_test_fonts();
    let s = PauseMenu::new(Assets::synthetic(), t);
    let mut ui = simulator(&s);
    ui.click("Return to Editor").expect("Return to Editor button");
    let presses: Vec<OptionsEvent> =
        ui.into_messages().filter_map(|m| if let Message::Press(e) = m { Some(e) } else { None }).collect();
    assert_eq!(presses, vec![OptionsEvent::ReturnToEditor]);
}

#[test]
fn hovering_button_shows_tooltip() {
    let mut s = screen_sp();
    let centre = button_rect(&BUTTONS[0], SIZE).center();
    let messages: Vec<Message> = {
        let mut ui = simulator(&s);
        ui.point_at(centre);
        ui.simulate([iced_core::Event::Mouse(iced_core::mouse::Event::CursorMoved { position: centre })]);
        ui.into_messages().collect()
    };
    for msg in messages {
        s.update(msg);
    }
    // not before the pointer has rested the form's help delay (1 s)
    s.set_pointer_rest(std::time::Duration::from_millis(999), centre);
    assert!(simulator(&s).find("Pause Help 0").is_err(), "no help before the delay");
    s.set_pointer_rest(std::time::Duration::from_millis(1000), centre);
    let mut ui = simulator(&s);
    let text = ui.find("Pause Help 0").expect("tooltip for Return to Game").bounds();
    assert!(ui.find("Pause Help 1").is_err());
    // at the pointer (the form's mUseToolTips), the text inside the tip's padding (6 x 2); Return to Game is the
    // panel's lowest button, too near the form's bottom for 32 px below: the tip ends at the pointer
    assert_eq!(text.x, (centre.x + 0.5).floor() + 6.0, "{text:?}");
    let bottom = text.y + text.height + 2.0;
    assert!((bottom - centre.y.floor()).abs() <= 1.0, "{text:?} ends at {}", centre.y);
}

#[test]
fn the_tooltip_stays_inside_the_panel_form() {
    // the form is the panel (in_game_options_form's offsets): near its right edge the tip ends a pixel inside it,
    // near its bottom the tip goes above the pointer
    let mut s = screen_sp();
    let panel = theme::scale_frac_rect(PANEL_RECT, SIZE);
    let at = Point::new(panel.x + panel.width - 5.0, panel.y + panel.height - 10.0);
    s.update(Message::Hover(0, true));
    s.set_pointer_rest(std::time::Duration::from_secs(2), at);
    let text = simulator(&s).find("Pause Help 0").expect("the tool tip").bounds();
    assert!(text.x + text.width <= panel.x + panel.width - 1.0 - 6.0 + 0.5, "{text:?} in {panel:?}");
    assert!(text.y + text.height <= at.y, "{text:?} above {at:?}");
}

#[test]
fn fixture_probe_lists_visible_buttons_in_control_order() {
    let s = screen_sp();
    let mut renderer = Cpu::new(iced_core::Font::DEFAULT, iced_core::Pixels(16.0));
    let found = ee_iced::probe::probe(s.view::<Cpu>(SIZE), SIZE, &mut renderer);
    let keys: Vec<&str> = found.iter().map(|p| p.key).collect();
    assert_eq!(
        keys,
        [
            "return_to_game",
            "resign",
            "pause_unpause",
            "restart_game",
            "play_saved_game",
            "play_scenario",
            "save_game",
            "game_settings",
            "exit_game",
        ]
    );
    let visible_defs: Vec<&ButtonDef> =
        BUTTONS.iter().enumerate().filter(|(n, _)| s.texts.visible[*n]).map(|(_, b)| b).collect();
    for (p, b) in found.iter().zip(visible_defs) {
        assert_eq!(p.bounds, button_rect(b, SIZE), "{}", p.key);
    }
}

// ---- Level 3: Pixels

fn check(ui: &mut Simulator<'_, Message, Theme, Cpu>, name: &str) -> String {
    crate::iced_ui::golden::check(ui, name)
}

#[test]
fn pixels_plain_hovered_and_multiplayer() {
    let mut s = screen_sp();
    let plain = {
        let mut ui = simulator(&s);
        check(&mut ui, "pause_menu_plain")
    };

    let centre: Point = button_rect(&BUTTONS[0], SIZE).center();
    s.update(Message::Hover(0, true));
    s.set_pointer_rest(std::time::Duration::from_secs(5), centre);
    let hovered = {
        let mut ui = simulator(&s);
        ui.point_at(centre);
        ui.simulate([iced_core::Event::Mouse(iced_core::mouse::Event::CursorMoved { position: centre })]);
        check(&mut ui, "pause_menu_hovered")
    };
    assert_ne!(plain, hovered);

    let mut t_mp = texts_sp();
    t_mp.visible[3] = false;
    t_mp.visible[5] = false;
    t_mp.visible[6] = false;
    t_mp.visible[7] = false;
    let s_mp = PauseMenu::new(Assets::synthetic(), t_mp);
    let mp = {
        let mut ui = simulator(&s_mp);
        check(&mut ui, "pause_menu_multiplayer")
    };
    assert_ne!(plain, mp);
}

#[test]
fn layout_fits_viewport_at_800x600_and_1920x1080() {
    let s = screen_sp();
    crate::iced_ui::golden::assert_layout_at_800x600_and_1920x1080("pause_menu", |size| s.view::<Cpu>(size));
}
