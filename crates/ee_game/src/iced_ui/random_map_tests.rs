//! The iced Random Map Setup screen: its logic, snapshot reading over a fake `LobbyHost`, layout scaling,
//! interaction through iced's headless simulator on the CPU renderer, fixture probe ordering, and pixel
//! snapshots against the golden hashes in `crates/ee_game/snapshots/`.

use super::*;
use crate::iced_ui::drop_list::{LIST_BEVEL, LIST_LINE_PITCH, LIST_MAX_LINES};
use crate::lobby::lobby_form::{
    EeScreensLobbyOptionsRecord, EeScreensLobbyPlayerRecord, LobbyPlayer, EE_SCREENS_LE_RULE_UNIT_LIMIT,
    EE_SCREENS_LE_RULE_UNIT_LIMITS,
};
use iced_core::{Settings, Theme};
use iced_test::simulator::Simulator;

type Cpu = iced_tiny_skia::Renderer;

const SIZE: Size = Size::new(1024.0, 768.0);

fn sample_snapshot() -> Snapshot {
    let mut slots = Vec::with_capacity(VISIBLE_SLOTS);
    slots.push(PlayerSlot {
        slot: 0,
        kind: PlayerKind::Human,
        is_local: true,
        name: "Unknown".into(),
        type_selected: 0,
        show_team: true,
        team: 0,
        show_color: true,
        color_rgb: [0, 0, 255],
        show_citizens: true,
        citizens: 4,
        show_engine: false,
        engine: 0,
    });
    slots.push(PlayerSlot {
        slot: 1,
        kind: PlayerKind::Computer,
        is_local: false,
        name: "Computer".into(),
        type_selected: 1,
        show_team: true,
        team: 0,
        show_color: false,
        color_rgb: [255, 0, 0],
        show_citizens: true,
        citizens: 4,
        show_engine: true,
        engine: 0,
    });
    for s in 2..VISIBLE_SLOTS {
        slots.push(PlayerSlot {
            slot: s,
            kind: PlayerKind::Closed,
            is_local: false,
            name: "Closed".into(),
            type_selected: 2,
            show_team: false,
            team: 0,
            show_color: false,
            color_rgb: [128, 128, 128],
            show_citizens: false,
            citizens: 4,
            show_engine: false,
            engine: 0,
        });
    }

    let combos = vec![
        OptionCombo {
            label: "Map Size".into(),
            options: ["Tiny", "Small", "Medium", "Large"].iter().map(|s| s.to_string()).collect(),
            selected: 1,
        },
        OptionCombo {
            label: "Map Type".into(),
            options: ["Continental", "Highlands", "Plains"].iter().map(|s| s.to_string()).collect(),
            selected: 0,
        },
        OptionCombo {
            label: "Resources".into(),
            options: ["Tournament - Low", "Standard - Low", "Deathmatch"].iter().map(|s| s.to_string()).collect(),
            selected: 0,
        },
        OptionCombo {
            label: "Starting Epoch".into(),
            options: ["Prehistoric Age", "Stone Age", "Space Age", "Random Epoch"]
                .iter()
                .map(|s| s.to_string())
                .collect(),
            selected: 0,
        },
        OptionCombo {
            label: "Ending Epoch".into(),
            options: ["Prehistoric Age", "Stone Age", "Space Age"].iter().map(|s| s.to_string()).collect(),
            selected: 2,
        },
        OptionCombo {
            label: "Game Unit Limit".into(),
            options: ["100", "200", "500", "1200"].iter().map(|s| s.to_string()).collect(),
            selected: 2,
        },
        OptionCombo {
            label: "# of Wonders for Victory".into(),
            options: ["Off", "1", "2", "3"].iter().map(|s| s.to_string()).collect(),
            selected: 3,
        },
        OptionCombo {
            label: "Game Variant".into(),
            options: ["Tournament", "Standard"].iter().map(|s| s.to_string()).collect(),
            selected: 1,
        },
        OptionCombo {
            label: "Difficulty Level".into(),
            options: ["Easy", "Medium", "Hard"].iter().map(|s| s.to_string()).collect(),
            selected: 1,
        },
        OptionCombo {
            label: "Game Speed".into(),
            options: ["Slow", "Standard", "Fast", "Very Fast"].iter().map(|s| s.to_string()).collect(),
            selected: 1,
        },
    ];

    let checks = vec![
        OptionCheck { label: "Reveal Map".into(), checked: false },
        OptionCheck { label: "Use Custom Civs".into(), checked: true },
        OptionCheck { label: "Lock Teams".into(), checked: false },
        OptionCheck { label: "Lock Speed".into(), checked: false },
        OptionCheck { label: "Cheat Codes".into(), checked: true },
    ];

    Snapshot {
        title: "Game Setup".into(),
        header_players: "Players".into(),
        header_team: "Team".into(),
        header_citizens: "Citizens".into(),
        header_ai: "AI".into(),
        header_game_options: "Game Options".into(),
        start_game_label: "Start Game".into(),
        cancel_label: "Cancel".into(),
        game_type_label: "Game Type".into(),
        game_type_value: "Random Map".into(),
        player_type_options: vec!["Open".into(), "Computer".into(), "Closed".into()],
        team_options: vec!["-".into(), "1".into(), "2".into(), "3".into(), "4".into()],
        citizens_options: (1..=20).map(|n| n.to_string()).collect(),
        engine_options: vec!["Classic".into(), "Random".into(), "Age of AI".into()],
        slots,
        combos,
        checks,
    }
}

fn screen() -> RandomMap {
    theme::load_test_fonts();
    RandomMap::new(Assets::synthetic(), sample_snapshot())
}

fn simulator(s: &RandomMap) -> Simulator<'_, Message, Theme, Cpu> {
    Simulator::with_size(Settings::default(), SIZE, s.view::<Cpu>(SIZE))
}

// ---- fake LobbyHost for Snapshot::read

#[derive(Default)]
struct FakeLobbyHost {
    mutations: usize,
    random_start: bool,
    engine: u32,
}

impl LobbyHost for FakeLobbyHost {
    fn engine_choices(&self) -> &'static [u32] {
        &[0, 1, 3]
    }

    fn epoch_titles(&self, _sim_world: &ee_sim::World) -> ee_sim::tech::tech_ids::EpochTitles {
        ee_sim::tech::tech_ids::EpochTitles::sequential(3, 300)
    }

    fn call(
        &mut self,
        _form: u32,
        request: crate::lobby::lobby_form::LobbyCall,
        _sim_world: &mut ee_sim::World,
    ) -> u32 {
        let (a, b) = match request {
            LobbyCall::FindGenerator(_) => return 1,
            LobbyCall::Rule { table, index } => (table, index),
            _ => return 0,
        };
        let rules: &[(u32, u32)] = &[
            (EE_SCREENS_LE_RULE_MAP_SIZES, 3),
            (EE_SCREENS_LE_RULE_MAP_SIZE_NAME, 100 + b),
            (EE_SCREENS_LE_RULE_GENERATORS, 2),
            (EE_SCREENS_LE_RULE_RESOURCE_LEVELS, 2),
            (EE_SCREENS_LE_RULE_RESOURCE_LEVEL_NAME, 200 + b),
            (EE_SCREENS_LE_RULE_UNIT_LIMITS, 4),
            (EE_SCREENS_LE_RULE_UNIT_LIMIT, 50 + 50 * b),
            (EE_SCREENS_LE_RULE_WONDERS_MAXIMUM, 3),
            (EE_SCREENS_LE_RULE_VARIANTS, 3),
            (EE_SCREENS_LE_RULE_VARIANT_SELECTABLE, u32::from(b != 1)),
            (EE_SCREENS_LE_RULE_VARIANT_NAME, 400 + b),
            (EE_SCREENS_LE_RULE_DIFFICULTIES, 3),
            (EE_SCREENS_LE_RULE_DIFFICULTY_NAME, 500 + b),
            (EE_SCREENS_LE_RULE_SPEEDS, 2),
            (EE_SCREENS_LE_RULE_SPEED_NAME, 600 + b),
        ];
        rules.iter().find(|&&(k, _)| k == a).map_or(0, |&(_, v)| v)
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
        Some(match field {
            LobbyText::Engine(arg) => format!("Eng{arg}").into_bytes(),
            LobbyText::GeneratorDisplay(arg) => format!("Map{arg}").into_bytes(),
            _ => Vec::new(),
        })
    }
    fn put_text(
        &mut self,
        _form: u32,
        _target: crate::lobby::lobby_form::TextTarget,
        _text: &[u8],
        _sim_world: &mut ee_sim::World,
    ) -> u32 {
        self.mutations += 1;
        0
    }

    fn string(&mut self, id: u32) -> Vec<u8> {
        format!("S{id}").into_bytes()
    }

    fn selection(&mut self, _form: u32, _control: u32) -> (bool, u32) {
        (false, 0)
    }

    fn player(&mut self, _source: u32, index: u32, _sim_world: &ee_sim::World) -> LobbyPlayer {
        if index == 0 {
            LobbyPlayer {
                r: EeScreensLobbyPlayerRecord {
                    kind: PlayerKind::Human,
                    slot: 0,
                    color: 0,
                    team: 1,
                    citizens: 5,
                    is_local: true,
                    ..Default::default()
                },
                name: b"Caesar".to_vec(),
            }
        } else if index == 1 {
            LobbyPlayer {
                r: EeScreensLobbyPlayerRecord {
                    kind: PlayerKind::Computer,
                    slot: 1,
                    color: 1,
                    team: 2,
                    citizens: 7,
                    engine: self.engine,
                    ..Default::default()
                },
                name: b"Computer".to_vec(),
            }
        } else {
            LobbyPlayer {
                r: EeScreensLobbyPlayerRecord {
                    kind: PlayerKind::Closed,
                    slot: index,
                    citizens: 5,
                    ..Default::default()
                },
                name: Vec::new(),
            }
        }
    }

    fn put_player(&mut self, _source: u32, _index: u32, _player: &LobbyPlayer, _sim_world: &ee_sim::World) {
        self.mutations += 1;
    }

    fn options(&mut self, _source: u32, _sim_world: &ee_sim::World) -> EeScreensLobbyOptionsRecord {
        EeScreensLobbyOptionsRecord {
            map_size: 2,
            resources: 1,
            epoch_start: if self.random_start { 3 } else { 1 },
            epoch_end: 2,
            unit_limit: 150,
            wonders: 2,
            variant: 2,
            difficulty: 2,
            speed: 1,
            reveal_map: true,
            custom_civs: false,
            lock_teams: true,
            lock_speed: false,
            cheat_codes: true,
            ..Default::default()
        }
    }
}

// ---- Level 1: logic

#[test]
fn start_game_and_cancel_emit_setup_commands() {
    let mut s = screen();
    assert_eq!(s.update(Message::StartGame), Some(Action::Start));
    assert_eq!(s.update(Message::Cancel), Some(Action::Cancel));
}

#[test]
fn cycle_color_dispatches_color_up_for_slot() {
    let mut s = screen();
    assert_eq!(
        s.update(Message::CycleColor { slot: 0, back: false }),
        Some(Action::CycleColor { seat: Seat::new(0).unwrap(), back: false })
    );
}

#[test]
fn combo_toggle_and_select_updates_state_and_emits_lobby_combo() {
    let mut s = screen();
    assert_eq!(s.open_combo(), None);
    assert_eq!(s.update(Message::ToggleCombo(ComboId::Option(0))), None);
    assert_eq!(s.open_combo(), Some(ComboId::Option(0)));
    assert_eq!(s.update(Message::ToggleCombo(ComboId::Option(0))), None);
    assert_eq!(s.open_combo(), None);

    s.update(Message::ToggleCombo(ComboId::Option(0)));
    assert_eq!(
        s.update(Message::SelectCombo(ComboId::Option(0), 2)),
        Some(Action::Select { choice: Choice::MapSize, line: 2 })
    );
    assert_eq!(s.open_combo(), None);
    assert_eq!(s.snapshot.combos[0].selected, 2);

    assert_eq!(
        s.update(Message::SelectCombo(ComboId::Engine(1), 2)),
        Some(Action::Select { choice: Choice::Engine(Seat::new(1).unwrap()), line: 2 })
    );
    assert_eq!(s.snapshot.slots[1].engine, 2);
}

#[test]
fn checkbox_toggle_flips_state_and_emits_lobby_checkbox() {
    let mut s = screen();
    assert!(!s.snapshot.checks[0].checked);
    assert_eq!(s.update(Message::ToggleCheck(0)), Some(Action::Set { flag: Flag::RevealMap, checked: true }));
    assert!(s.snapshot.checks[0].checked);
    assert_eq!(s.update(Message::ToggleCheck(0)), Some(Action::Set { flag: Flag::RevealMap, checked: false }));
    assert!(!s.snapshot.checks[0].checked);
}

#[test]
fn set_snapshot_closes_open_combo_while_refresh_preserves_it() {
    let mut s = screen();
    s.update(Message::ToggleCombo(ComboId::Option(2)));
    assert_eq!(s.open_combo(), Some(ComboId::Option(2)));
    s.refresh_snapshot(sample_snapshot());
    assert_eq!(s.open_combo(), Some(ComboId::Option(2)));
    s.set_snapshot(sample_snapshot());
    assert_eq!(s.open_combo(), None);
}

#[test]
fn snapshot_reads_strings_options_and_slots_from_lobby_host() {
    let sim_world = &mut ee_sim::World::new();
    let mut host = FakeLobbyHost { engine: 1, ..Default::default() };
    let snap = Snapshot::read(&mut host, sim_world);
    assert_eq!(host.mutations, 0, "reading snapshot must not mutate host");
    assert_eq!(snap.title, "S30239");
    assert_eq!(snap.start_game_label, "S30238");
    assert_eq!(snap.cancel_label, "S7004");
    assert_eq!(snap.slots.len(), VISIBLE_SLOTS);
    assert_eq!(snap.slots[0].name, "Caesar");
    assert!(snap.slots[0].is_local && snap.slots[0].show_color && !snap.slots[0].show_engine);
    assert_eq!(snap.slots[1].kind, PlayerKind::Computer);
    assert!(!snap.slots[1].show_color && snap.slots[1].show_engine && snap.slots[1].engine == 1);
    assert!(!snap.slots[2].show_team && !snap.slots[2].show_citizens);

    // 10 option combos
    assert_eq!(snap.combos.len(), 10);
    assert_eq!(snap.combos[0].options, ["S100", "S101", "S102"]);
    assert_eq!(snap.combos[0].selected, 2);
    assert_eq!(snap.combos[1].options, ["Map0", "Map1"]);
    assert_eq!(snap.combos[1].selected, 1);
    assert_eq!(snap.combos[5].options, ["50", "100", "150", "200"]);
    assert_eq!(snap.combos[5].selected, 2);
    assert_eq!(snap.combos[6].options, ["S30280", "1", "2", "3"]);
    assert_eq!(snap.combos[6].selected, 2);
    // variant 1 skipped as non-selectable -> variant 2 is at index 1
    assert_eq!(snap.combos[7].options, ["S400", "S402"]);
    assert_eq!(snap.combos[7].selected, 1);

    // 5 checkboxes
    assert_eq!(snap.checks.iter().map(|c| c.checked).collect::<Vec<_>>(), [true, false, true, false, true]);
}

#[test]
fn unavailable_computer_engine_falls_back_to_classic_like_the_lobby() {
    let sim_world = &mut ee_sim::World::new();
    let mut host = FakeLobbyHost { engine: 2, ..Default::default() };
    let snap = Snapshot::read(&mut host, sim_world);
    assert_eq!(snap.engine_options, ["Eng0", "Eng1", "Eng3"]);
    assert_eq!(snap.slots[1].engine, 0);
    host.engine = 3;
    assert_eq!(Snapshot::read(&mut host, sim_world).slots[1].engine, 2);
    host.engine = 4;
    assert_eq!(Snapshot::read(&mut host, sim_world).slots[1].engine, 0);
}

#[test]
fn end_epoch_lines_are_relative_to_the_start_unless_it_is_random() {
    let sim_world = &mut ee_sim::World::new();
    let mut host = FakeLobbyHost::default();
    let mut s = screen();
    s.set_snapshot(Snapshot::read(&mut host, sim_world));
    assert_eq!(s.snapshot.combos[3].options, ["S300", "S301", "S302", "S303"]);
    assert_eq!(s.snapshot.combos[4].options, ["S301", "S302"]);
    assert_eq!(s.snapshot.combos[4].selected, 1);

    let id = ComboId::Option(4);
    s.update(Message::ToggleCombo(id));
    let mut ui = simulator(&s);
    let rect = theme::scale_rect(OPTION_COMBOS[4].box_rect, SIZE);
    let first = iced_core::Point::new(rect.center().x, rect.y + rect.height + LIST_BEVEL + LIST_LINE_PITCH / 2.0);
    ui.point_at(first);
    ui.simulate(ee_iced::events::click_at(first));
    let messages: Vec<_> = ui.into_messages().collect();
    assert_eq!(messages, [Message::SelectCombo(id, 0)]);
    assert_eq!(
        s.update(messages.into_iter().next().unwrap()),
        Some(Action::Select { choice: Choice::EpochEnd, line: 0 })
    );

    host.random_start = true;
    s.refresh_snapshot(Snapshot::read(&mut host, sim_world));
    assert_eq!(s.snapshot.combos[4].options, ["S300", "S301", "S302"]);
    assert_eq!(s.snapshot.combos[4].selected, 2);
}

#[test]
fn layout_rects_scale_with_viewport() {
    let r = theme::scale_rect(START_GAME_RECT, SIZE);
    assert_eq!(r, Rectangle { x: 545.0, y: 710.0, width: 200.0, height: 40.0 });
    let wide = theme::scale_rect(START_GAME_RECT, Size::new(1366.0, 768.0));
    assert!((wide.x - 545.0 * 1366.0 / 1024.0).abs() < 1e-2);
    assert_eq!(wide.y, 710.0);
    let slot0 = player_type_rect(0, SIZE);
    let slot1 = player_type_rect(1, SIZE);
    assert!(slot1.y > slot0.y + slot0.height);
}

// ---- Level 2: interaction

#[test]
fn clicking_start_game_and_cancel_emits_messages() {
    let s = screen();
    let mut ui = simulator(&s);
    ui.click("Start Game").expect("Start Game button");
    let msgs: Vec<Message> = ui.into_messages().collect();
    assert_eq!(msgs, vec![Message::StartGame]);

    let mut ui = simulator(&s);
    ui.click("Cancel").expect("Cancel button");
    let msgs: Vec<Message> = ui.into_messages().collect();
    assert_eq!(msgs, vec![Message::Cancel]);
}

#[test]
fn clicking_checkbox_emits_toggle_check() {
    let s = screen();
    let mut ui = simulator(&s);
    ui.click("Reveal Map").expect("Reveal Map checkbox");
    let msgs: Vec<Message> = ui.into_messages().collect();
    assert_eq!(msgs, vec![Message::ToggleCheck(0)]);
}

#[test]
fn opening_combo_and_selecting_option_emits_select_combo() {
    let mut s = screen();
    // Click Map Size ("Small") at its coordinates to open dropdown
    let map_size_centre = theme::scale_rect(OPTION_COMBOS[0].box_rect, SIZE).center();
    let msgs: Vec<Message> = {
        let mut ui = simulator(&s);
        ui.point_at(map_size_centre);
        ui.simulate(ee_iced::events::click_at(map_size_centre));
        ui.into_messages().collect()
    };
    assert_eq!(msgs, vec![Message::ToggleCombo(ComboId::Option(0))]);
    for m in msgs {
        s.update(m);
    }
    assert_eq!(s.open_combo(), Some(ComboId::Option(0)));

    // Click "Large" in the open popup
    let mut ui = simulator(&s);
    ui.click("Large").expect("Large option in open Map Size dropdown");
    let msgs: Vec<Message> = ui.into_messages().collect();
    assert_eq!(msgs, vec![Message::SelectCombo(ComboId::Option(0), 3)]);
}

#[test]
fn scrolling_citizens_reaches_twenty_and_preserves_the_lobby_index() {
    use iced_core::{mouse, Event, Point};

    let mut s = screen();
    let id = ComboId::Citizens(1);
    s.update(Message::ToggleCombo(id));
    let rect = citizens_rect(1, SIZE);
    let last = Point::new(
        rect.center().x,
        rect.y + rect.height + LIST_BEVEL + (LIST_MAX_LINES as f32 - 0.5) * LIST_LINE_PITCH,
    );
    let mut ui = simulator(&s);
    ui.point_at(last);
    ui.simulate([Event::Mouse(mouse::Event::WheelScrolled { delta: mouse::ScrollDelta::Lines { x: 0.0, y: -20.0 } })]);
    ui.simulate(ee_iced::events::click_at(last));
    let messages: Vec<_> = ui.into_messages().collect();
    assert_eq!(messages, [Message::SelectCombo(id, 19)]);
    assert_eq!(
        s.update(messages.into_iter().next().unwrap()),
        Some(Action::Select { choice: Choice::Citizens(Seat::new(1).unwrap()), line: 19 })
    );
    assert_eq!(s.snapshot.slots[1].citizens, 19);
    assert_eq!(s.open_combo(), None);
}

#[test]
fn clicking_color_swatch_emits_cycle_color() {
    let s = screen();
    let centre = color_rect(0, SIZE).center();
    let mut ui = simulator(&s);
    ui.point_at(centre);
    ui.simulate(ee_iced::events::click_at(centre));
    let msgs: Vec<Message> = ui.into_messages().collect();
    assert_eq!(msgs, vec![Message::CycleColor { slot: 0, back: false }]);
}

#[test]
fn right_clicking_color_swatch_steps_back_on_release() {
    use iced_core::{mouse, Event};

    let mut s = screen();
    let mut ui = simulator(&s);
    ui.point_at(color_rect(0, SIZE).center());
    ui.simulate([
        Event::Mouse(mouse::Event::ButtonPressed(mouse::Button::Right)),
        Event::Mouse(mouse::Event::ButtonReleased(mouse::Button::Right)),
    ]);
    let messages: Vec<_> = ui.into_messages().collect();
    assert_eq!(messages, [Message::CycleColor { slot: 0, back: true }]);
    assert_eq!(
        s.update(messages.into_iter().next().unwrap()),
        Some(Action::CycleColor { seat: Seat::new(0).unwrap(), back: true })
    );
}

#[test]
fn fixture_probe_lists_controls_in_toolkit_order() {
    let s = screen();
    let mut renderer = Cpu::new(iced_core::Font::DEFAULT, iced_core::Pixels(16.0));
    let found = ee_iced::probe::probe(s.view::<Cpu>(SIZE), SIZE, &mut renderer);
    let keys: Vec<&str> = found.iter().map(|p| p.key).collect();
    assert_eq!(
        keys,
        [
            "start_game",
            "cancel",
            "player_type_1",
            "player_type_2",
            "player_type_3",
            "player_type_4",
            "player_type_5",
            "player_type_6",
            "player_type_7",
            "team_0",
            "team_1",
            "color_0",
            "citizens_0",
            "citizens_1",
            "map_size",
            "map_type",
            "resources",
            "epoch_start",
            "epoch_end",
            "unit_limit",
            "wonders",
            "game_variant",
            "difficulty",
            "game_speed",
            "reveal_map",
            "custom_civs",
            "lock_teams",
            "lock_speed",
            "cheat_codes",
            "engine_1",
        ]
    );
    assert_eq!(found[0].bounds, theme::scale_rect(START_GAME_RECT, SIZE));
    assert_eq!(found[1].bounds, theme::scale_rect(CANCEL_RECT, SIZE));
}

// ---- Level 3: pixels

fn check_snapshot(ui: &mut Simulator<'_, Message, Theme, Cpu>, name: &str) -> String {
    crate::iced_ui::golden::check(ui, name)
}

#[test]
fn pixels_plain_and_combo_open() {
    let mut s = screen();
    let plain = {
        let mut ui = simulator(&s);
        check_snapshot(&mut ui, "random_map_plain")
    };
    s.update(Message::ToggleCombo(ComboId::Option(0)));
    let combo_open = {
        let mut ui = simulator(&s);
        check_snapshot(&mut ui, "random_map_combo_open")
    };
    assert_ne!(plain, combo_open);
}

#[test]
fn named_setup_actions_match_their_layout_and_sound() {
    let mut s = screen();
    for (index, spec) in OPTION_COMBOS.iter().enumerate() {
        let command = s.update(Message::SelectCombo(ComboId::Option(index), 0)).unwrap();
        assert_eq!(command, Action::Select { choice: spec.choice, line: 0 });
        assert_eq!(spec.choice.control(), spec.control);
        assert!(!command.plays_click_sound());
    }
    for (index, spec) in OPTION_CHECKS.iter().enumerate() {
        let checked = !s.snapshot.checks[index].checked;
        let command = s.update(Message::ToggleCheck(index)).unwrap();
        assert_eq!(command, Action::Set { flag: spec.flag, checked });
        assert_eq!(spec.flag.control(), spec.control);
        assert!(!command.plays_click_sound());
    }
    for msg in [Message::StartGame, Message::Cancel, Message::CycleColor { slot: 1, back: true }] {
        assert!(s.update(msg).unwrap().plays_click_sound());
    }
}

#[test]
fn invalid_rows_cannot_address_another_setup_control() {
    let mut s = screen();
    for msg in [
        Message::CycleColor { slot: VISIBLE_SLOTS, back: false },
        Message::SelectCombo(ComboId::PlayerType(VISIBLE_SLOTS), 0),
        Message::SelectCombo(ComboId::Option(OPTION_COMBOS.len()), 0),
        Message::ToggleCheck(OPTION_CHECKS.len()),
    ] {
        assert_eq!(s.update(msg), None);
    }
}

#[test]
fn layout_fits_viewport_at_800x600_and_1920x1080() {
    let s = screen();
    crate::iced_ui::golden::assert_layout_at_800x600_and_1920x1080("random_map", |size| s.view::<Cpu>(size));
}

#[test]
fn check_box_labels_start_past_the_box_at_every_window_width() {
    // the playtest: in a window wider than 1024 the box grew with it while its label stayed 20 px in, over the box
    let s = screen();
    for size in [SIZE, Size::new(1512.0, 982.0), Size::new(1920.0, 1080.0), Size::new(2560.0, 1440.0)] {
        let tk = s.text_layout(size);
        let box_right = (CHECK_BOX_PX * size.width / DESIGN.width).round();
        for (i, check) in s.snapshot.checks.iter().enumerate() {
            let label = s.check_label(&tk, i, size).unwrap_or_else(|| panic!("{} has a label", check.label));
            let first = label.glyphs().first().expect("a glyph").x;
            assert!(first >= box_right, "{} at {size:?}: the text at {first}, the box to {box_right}", check.label);
            assert!(first <= box_right + 1.0, "{} at {size:?}: the text at {first} leaves the box", check.label);
        }
    }
}
