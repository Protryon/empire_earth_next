//! The iced Random Map Setup screen: its logic, snapshot reading over fake values, layout scaling,
//! interaction through iced's headless simulator on the CPU renderer, fixture probe ordering, and pixel
//! snapshots against the golden hashes in `crates/ee_game/snapshots/`.

use super::*;
use crate::iced_ui::drop_list::{LIST_BEVEL, LIST_LINE_PITCH, LIST_MAX_LINES};
use crate::lobby::lobby_form::{EeScreensLobbyOptionsRecord, EeScreensLobbyPlayerRecord, LobbyPlayer};
use ee_sim::ai::seat::ComputerEngine;
use ee_sim::ids::LobbySeat;
use iced_core::{Settings, Theme};
use iced_test::simulator::Simulator;

type Cpu = iced_tiny_skia::Renderer;

const SIZE: Size = Size::new(1024.0, 768.0);

fn seat(index: usize) -> Seat {
    Seat::new(index).unwrap()
}

fn sample_snapshot() -> Snapshot {
    let mut slots = Vec::with_capacity(Seat::COUNT);
    slots.push(PlayerSlot {
        seat: seat(0),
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
        seat: seat(1),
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
    for seat in Seat::all().skip(2) {
        slots.push(PlayerSlot {
            seat,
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

fn small_snapshot() -> Snapshot {
    let mut snapshot = sample_snapshot();
    snapshot.slots.truncate(VISIBLE_SLOTS);
    snapshot
}

fn screen() -> RandomMap {
    theme::load_test_fonts();
    RandomMap::new(Assets::synthetic(), sample_snapshot())
}

fn simulator(s: &RandomMap) -> Simulator<'_, Message, Theme, Cpu> {
    Simulator::with_size(Settings::default(), SIZE, s.view::<Cpu>(SIZE))
}

// ---- fake values for Snapshot::read

#[derive(Default)]
struct FakeValues {
    random_start: bool,
    engine: ComputerEngine,
}

impl SetupValues for FakeValues {
    fn engine_choices(&self) -> &'static [ComputerEngine] {
        &[ComputerEngine::Classic, ComputerEngine::Random, ComputerEngine::Listed(1)]
    }

    fn epoch_titles(&self, _sim_world: &ee_sim::World) -> ee_sim::tech::tech_ids::EpochTitles {
        ee_sim::tech::tech_ids::EpochTitles::sequential(3, 300)
    }

    fn rule(&mut self, rule: LobbyRule) -> u32 {
        use LobbyRule::*;
        match rule {
            MapSizes | WondersMaximum | Variants | Difficulties => 3,
            MapSizeName(i) => 100 + i,
            Generators | ResourceLevels | Speeds => 2,
            ResourceLevelName(i) => 200 + i,
            UnitLimits => 4,
            UnitLimit(i) => 50 + 50 * i,
            VariantSelectable(i) => u32::from(i != 1),
            VariantName(i) => 400 + i,
            DifficultyName(i) => 500 + i,
            SpeedName(i) => 600 + i,
            DefaultColour(_) | StartingCitizens => 0,
        }
    }

    fn engine_name(&mut self, choice: ComputerEngine) -> Vec<u8> {
        format!("Eng{}", choice.number()).into_bytes()
    }
    fn generator_display(&mut self, line: u32) -> Vec<u8> {
        format!("Map{line}").into_bytes()
    }
    fn find_generator(&mut self, _source: LobbySource, _sim_world: &ee_sim::World) -> Option<u32> {
        Some(1)
    }

    fn string(&mut self, id: u32) -> Vec<u8> {
        format!("S{id}").into_bytes()
    }

    fn player(&mut self, _source: LobbySource, seat: LobbySeat, _sim_world: &ee_sim::World) -> LobbyPlayer {
        let index = u32::from(seat.raw());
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

    fn options(&mut self, _source: LobbySource, _sim_world: &ee_sim::World) -> EeScreensLobbyOptionsRecord {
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
        s.update(Message::CycleColor { seat: seat(0), back: false }),
        Some(Action::CycleColor { seat: seat(0), back: false })
    );
}

#[test]
fn combo_toggle_and_select_updates_state_and_emits_lobby_combo() {
    let mut s = screen();
    assert_eq!(s.open_combo(), None);
    assert_eq!(s.update(Message::ToggleCombo(Choice::MapSize)), None);
    assert_eq!(s.open_combo(), Some(Choice::MapSize));
    assert_eq!(s.update(Message::ToggleCombo(Choice::MapSize)), None);
    assert_eq!(s.open_combo(), None);

    s.update(Message::ToggleCombo(Choice::MapSize));
    assert_eq!(
        s.update(Message::SelectCombo(Choice::MapSize, 2)),
        Some(Action::Select { choice: Choice::MapSize, line: 2 })
    );
    assert_eq!(s.open_combo(), None);
    assert_eq!(s.snapshot.combos[0].selected, 2);

    assert_eq!(
        s.update(Message::SelectCombo(Choice::Engine(seat(1)), 2)),
        Some(Action::Select { choice: Choice::Engine(seat(1)), line: 2 })
    );
    assert_eq!(s.snapshot.slots[1].engine, 2);
}

#[test]
fn checkbox_toggle_flips_state_and_emits_lobby_checkbox() {
    let mut s = screen();
    assert!(!s.snapshot.checks[0].checked);
    assert_eq!(
        s.update(Message::ToggleCheck(Flag::RevealMap)),
        Some(Action::Set { flag: Flag::RevealMap, checked: true })
    );
    assert!(s.snapshot.checks[0].checked);
    assert_eq!(
        s.update(Message::ToggleCheck(Flag::RevealMap)),
        Some(Action::Set { flag: Flag::RevealMap, checked: false })
    );
    assert!(!s.snapshot.checks[0].checked);
}

#[test]
fn set_snapshot_closes_open_combo_while_refresh_preserves_it() {
    let mut s = screen();
    s.update(Message::ToggleCombo(Choice::Resources));
    assert_eq!(s.open_combo(), Some(Choice::Resources));
    s.refresh_snapshot(sample_snapshot());
    assert_eq!(s.open_combo(), Some(Choice::Resources));
    s.set_snapshot(sample_snapshot());
    assert_eq!(s.open_combo(), None);
}

#[test]
fn snapshot_reads_strings_options_and_slots() {
    let sim_world = &mut ee_sim::World::new();
    let mut host = FakeValues { engine: ComputerEngine::Random, ..Default::default() };
    let snap = Snapshot::read(&mut host, sim_world);
    assert_eq!(snap.title, "S30239");
    assert_eq!(snap.start_game_label, "S30238");
    assert_eq!(snap.cancel_label, "S7004");
    assert_eq!(snap.slots.len(), LobbySeat::COUNT);
    assert_eq!(snap.slots[15].seat, seat(15));
    assert!(Seat::new(16).is_none());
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
    let mut host = FakeValues { engine: ComputerEngine::Listed(0), ..Default::default() };
    let snap = Snapshot::read(&mut host, sim_world);
    assert_eq!(snap.engine_options, ["Eng0", "Eng1", "Eng3"]);
    assert_eq!(snap.slots[1].engine, 0);
    host.engine = ComputerEngine::Listed(1);
    assert_eq!(Snapshot::read(&mut host, sim_world).slots[1].engine, 2);
    host.engine = ComputerEngine::Listed(2);
    assert_eq!(Snapshot::read(&mut host, sim_world).slots[1].engine, 0);
}

#[test]
fn end_epoch_lines_are_relative_to_the_start_unless_it_is_random() {
    let sim_world = &mut ee_sim::World::new();
    let mut host = FakeValues::default();
    let mut s = screen();
    s.set_snapshot(Snapshot::read(&mut host, sim_world));
    assert_eq!(s.snapshot.combos[3].options, ["S300", "S301", "S302", "S303"]);
    assert_eq!(s.snapshot.combos[4].options, ["S301", "S302"]);
    assert_eq!(s.snapshot.combos[4].selected, 1);

    let id = Choice::EpochEnd;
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
    let slot0 = player_type_rect(seat(0), SIZE);
    let slot1 = player_type_rect(seat(1), SIZE);
    assert!(slot1.y > slot0.y + slot0.height);
}

// ---- Level 2: interaction

#[test]
fn page_two_edits_the_sixteenth_player_and_survives_live_updates() {
    fn click(s: &mut RandomMap, at: iced_core::Point, expected: Message) -> Option<Action> {
        let mut ui = simulator(s);
        ui.point_at(at);
        ui.simulate(ee_iced::events::click_at(at));
        let messages: Vec<_> = ui.into_messages().collect();
        assert_eq!(messages, [expected]);
        s.update(messages.into_iter().next().unwrap())
    }

    let mut s = screen();
    let mut ui = simulator(&s);
    ui.click("Players 9–16").expect("second page");
    let messages: Vec<_> = ui.into_messages().collect();
    assert_eq!(messages, [Message::PlayerPage(1)]);
    assert_eq!(s.update(messages.into_iter().next().unwrap()), None);
    assert_eq!(s.player_page, 1);

    let last = seat(15);
    // The last dropdown covers the page selector. A selection must stay on the current page.
    for (choice, rect, line) in [
        (Choice::PlayerType(last), player_type_rect(last, SIZE), 1),
        (Choice::Engine(last), engine_rect(last, SIZE), 2),
        (Choice::Team(last), team_rect(last, SIZE), 3),
        (Choice::Citizens(last), citizens_rect(last, SIZE), 7),
    ] {
        assert_eq!(click(&mut s, rect.center(), Message::ToggleCombo(choice)), None);
        let y = rect.y + rect.height + LIST_BEVEL + (line as f32 + 0.5) * LIST_LINE_PITCH;
        let at = iced_core::Point::new(rect.center().x, y);
        let command = click(&mut s, at, Message::SelectCombo(choice, line));
        assert_eq!(command, Some(Action::Select { choice, line: line as u32 }));
        s.refresh_snapshot(s.snapshot.clone());
        assert_eq!(s.player_page, 1);
        assert_eq!(s.snapshot.selected(choice), Some(line));
    }
    assert_eq!(s.snapshot.slots[15].kind, PlayerKind::Computer);
    assert_eq!(s.snapshot.slots[7].kind, PlayerKind::Closed);
    let mut renderer = Cpu::new(iced_core::Font::DEFAULT, iced_core::Pixels(16.0));
    let found = ee_iced::probe::probe(s.view::<Cpu>(SIZE), SIZE, &mut renderer);
    let keys: Vec<_> = found.iter().map(|p| p.key).collect();
    for key in ["player_type_8", "player_type_15", "team_15", "citizens_15", "engine_15"] {
        assert!(keys.contains(&key), "{key}");
    }
    assert!(!keys.contains(&"player_type_7"));
    s.update(Message::ToggleCombo(Choice::Team(last)));
    let mut ui = simulator(&s);
    ui.click("Players 1–8").expect("first page");
    let messages: Vec<_> = ui.into_messages().collect();
    assert_eq!(messages, [Message::PlayerPage(0)]);
    assert_eq!(s.update(messages.into_iter().next().unwrap()), None);
    assert_eq!(s.open_combo(), None);
    assert_eq!(s.player_page, 0);
    assert_eq!(s.snapshot.slots[15].engine, 2);
    s.update(Message::PlayerPage(1));
    s.set_snapshot(sample_snapshot());
    assert_eq!(s.player_page, 0);
}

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
    assert_eq!(msgs, vec![Message::ToggleCheck(Flag::RevealMap)]);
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
    assert_eq!(msgs, vec![Message::ToggleCombo(Choice::MapSize)]);
    for m in msgs {
        s.update(m);
    }
    assert_eq!(s.open_combo(), Some(Choice::MapSize));

    // Click "Large" in the open popup
    let mut ui = simulator(&s);
    ui.click("Large").expect("Large option in open Map Size dropdown");
    let msgs: Vec<Message> = ui.into_messages().collect();
    assert_eq!(msgs, vec![Message::SelectCombo(Choice::MapSize, 3)]);
}

#[test]
fn scrolling_citizens_reaches_twenty_and_preserves_the_lobby_index() {
    use iced_core::{mouse, Event, Point};

    let mut s = screen();
    let id = Choice::Citizens(seat(1));
    s.update(Message::ToggleCombo(id));
    let rect = citizens_rect(seat(1), SIZE);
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
        Some(Action::Select { choice: Choice::Citizens(seat(1)), line: 19 })
    );
    assert_eq!(s.snapshot.slots[1].citizens, 19);
    assert_eq!(s.open_combo(), None);
}

#[test]
fn automatic_colors_follow_the_active_players_and_are_read_only() {
    let mut s = screen();
    let last = seat(15);
    s.snapshot.slots[0].color_rgb = player_rgb(9);
    for seat in Seat::all().skip(1) {
        s.update(Message::SelectCombo(Choice::PlayerType(seat), 1));
    }
    let colors: std::collections::BTreeSet<_> = s.snapshot.slots.iter().map(|slot| slot.color_rgb).collect();
    assert_eq!(colors.len(), 16);
    assert_eq!(s.snapshot.slots[0].color_rgb, player_rgb(9));
    assert_eq!(s.snapshot.slots[9].color_rgb, player_rgb(8));
    assert_eq!(s.snapshot.slots[10].color_rgb, player_rgb(10));
    assert_eq!(s.snapshot.slots[15].color_rgb, player_rgb(15));
    s.update(Message::SelectCombo(Choice::PlayerType(seat(2)), 2));
    assert_eq!(s.snapshot.slots[15].color_rgb, player_rgb(14));
    s.update(Message::PlayerPage(1));
    let at = color_rect(last, SIZE).center();
    let mut ui = simulator(&s);
    ui.point_at(at);
    ui.simulate(ee_iced::events::click_at(at));
    assert!(ui.into_messages().next().is_none());

    assert_eq!(s.snapshot.team_options, ["-", "1", "2", "3", "4"]);
    let team = Choice::Team(last);
    assert_eq!(s.update(Message::SelectCombo(team, 4)), Some(Action::Select { choice: team, line: 4 }));
    assert_eq!(s.update(Message::SelectCombo(team, 5)), None);
    assert_eq!(s.snapshot.slots[15].team, 4);
}

#[test]
fn clicking_color_swatch_emits_cycle_color() {
    let s = screen();
    let centre = color_rect(seat(0), SIZE).center();
    let mut ui = simulator(&s);
    ui.point_at(centre);
    ui.simulate(ee_iced::events::click_at(centre));
    let msgs: Vec<Message> = ui.into_messages().collect();
    assert_eq!(msgs, vec![Message::CycleColor { seat: seat(0), back: false }]);
}

#[test]
fn right_clicking_color_swatch_steps_back_on_release() {
    use iced_core::{mouse, Event};

    let mut s = screen();
    let mut ui = simulator(&s);
    ui.point_at(color_rect(seat(0), SIZE).center());
    ui.simulate([
        Event::Mouse(mouse::Event::ButtonPressed(mouse::Button::Right)),
        Event::Mouse(mouse::Event::ButtonReleased(mouse::Button::Right)),
    ]);
    let messages: Vec<_> = ui.into_messages().collect();
    assert_eq!(messages, [Message::CycleColor { seat: seat(0), back: true }]);
    assert_eq!(s.update(messages.into_iter().next().unwrap()), Some(Action::CycleColor { seat: seat(0), back: true }));
}

#[test]
fn long_localized_player_tabs_fit_at_800_by_600() {
    let mut s = screen();
    let size = Size::new(800.0, 600.0);
    let mut renderer = Cpu::new(iced_core::Font::DEFAULT, iced_core::Pixels(16.0));
    // The Spanish and Brazilian Portuguese catalogs have the longest player headings.
    // Check the unshrunk button font, before the browser's narrow-window fallback.
    for heading in ["Jugadores", "Jogadores"] {
        s.snapshot.header_players = heading.into();
        let controls = ee_iced::probe::probe(s.view::<Cpu>(size), size, &mut renderer);
        for (key, range) in [("players_1_8", "1–8"), ("players_9_16", "9–16")] {
            let tab = controls.iter().find(|p| p.key == key).unwrap();
            assert_eq!(tab.label, format!("{heading} {range}"));
            let font = s.text_layout(size).font(s.font(Control::StartGame), tab.bounds, 2.).unwrap();
            assert!(font.measure(&tab.label) as f32 + 9. <= tab.bounds.width, "{}", tab.label);
            assert!(font.line_height() as f32 + 4. <= tab.bounds.height);
        }
    }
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
            "players_1_8",
            "players_9_16",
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
    // A single page uses the original eight-row layout.
    s.set_snapshot(small_snapshot());
    s.update(Message::PlayerPage(1));
    assert_eq!(s.player_page, 0);
    let plain = {
        let mut ui = simulator(&s);
        check_snapshot(&mut ui, "random_map_plain")
    };
    s.update(Message::ToggleCombo(Choice::MapSize));
    let combo_open = {
        let mut ui = simulator(&s);
        check_snapshot(&mut ui, "random_map_combo_open")
    };
    assert_ne!(plain, combo_open);
}

#[test]
fn pixels_desktop_pages() {
    let mut s = screen();
    check_snapshot(&mut simulator(&s), "random_map_first_page");
    s.update(Message::PlayerPage(1));
    for seat in Seat::all().skip(1) {
        s.update(Message::SelectCombo(Choice::PlayerType(seat), 1));
    }
    check_snapshot(&mut simulator(&s), "random_map_second_page");
}

#[test]
fn named_setup_actions_match_their_layout_and_sound() {
    let mut s = screen();
    for spec in &OPTION_COMBOS {
        let command = s.update(Message::SelectCombo(spec.choice, 0)).unwrap();
        assert_eq!(command, Action::Select { choice: spec.choice, line: 0 });
        assert!(!command.plays_click_sound());
    }
    for (index, spec) in OPTION_CHECKS.iter().enumerate() {
        let checked = !s.snapshot.checks[index].checked;
        let command = s.update(Message::ToggleCheck(spec.flag)).unwrap();
        assert_eq!(command, Action::Set { flag: spec.flag, checked });
        assert!(!command.plays_click_sound());
    }
    for msg in [Message::StartGame, Message::Cancel, Message::CycleColor { seat: seat(1), back: true }] {
        assert!(s.update(msg).unwrap().plays_click_sound());
    }
}

#[test]
fn layout_fits_viewport_at_800x600_and_1920x1080() {
    let mut s = screen();
    for seat in Seat::all().skip(1) {
        s.update(Message::SelectCombo(Choice::PlayerType(seat), 1));
    }
    for page in [0, 1] {
        s.update(Message::PlayerPage(page));
        crate::iced_ui::golden::assert_layout_at_800x600_and_1920x1080("random_map", |size| s.view::<Cpu>(size));
    }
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

#[test]
fn a_worker_receives_the_same_form_and_rechecks_its_choices() {
    use super::selection::Defaults;
    use crate::lobby::start::StartProblem;
    let defaults = Defaults {
        snapshot: sample_snapshot(),
        engines: vec![Some("classic_lua".into()), None, Some("ageofai".into())],
        network_ais: Vec::new(),
        speeds: vec![1., 1.5, 2., 2.5],
        colors: std::array::from_fn(|i| player_rgb(i as u32)),
    };
    let json = serde_json::to_vec(&defaults).unwrap();
    let read: Defaults = serde_json::from_slice(&json).unwrap();
    assert_eq!(read.snapshot, defaults.snapshot);
    assert!(read.validate());
    let mut chosen = read.snapshot.selection(read.color());
    assert_eq!(chosen.players.len(), 16);
    let mut old = serde_json::to_value(&chosen).unwrap();
    old["players"].as_array_mut().unwrap().truncate(8);
    let old: selection::Selection = serde_json::from_value(old).unwrap();
    assert!(old.players[8..].iter().all(|p| p.line == 2));
    let mut network = chosen.clone();
    network.players[15].line = 1;
    network.players[15].team = 8;
    assert!(read.apply(&network).is_none());
    let view = read.apply_network(&network).expect("network team eight");
    assert_eq!(view.slots[15].team, 8);
    assert_eq!(view.slots[15].kind, PlayerKind::Computer);
    network.players[15].team = 9;
    assert!(read.apply_network(&network).is_none());
    assert!(read.apply(&chosen).unwrap().check_start().is_ok());
    chosen.players[1].line = 2;
    assert_eq!(read.apply(&chosen).unwrap().check_start(), Err(StartProblem::OnePlayer));
    chosen.players[5].line = 1;
    chosen.players[5].engine = 2;
    chosen.players[5].citizens = 20;
    chosen.players[5].team = 1;
    chosen.players[0].team = 1;
    let view = read.apply(&chosen).unwrap();
    assert_eq!(view.check_start(), Err(StartProblem::SameTeam));
    assert_eq!(view.slots[5].kind, PlayerKind::Computer);
    assert_eq!(view.slots[5].citizens, 19);
    assert_eq!(view.slots[5].engine, 2);
    chosen.players[5].citizens = 0;
    assert!(read.apply(&chosen).is_none());
    chosen.players[5].citizens = 1;
    chosen.choices[option_place(Choice::MapType).unwrap()] = u32::MAX;
    assert!(read.apply(&chosen).is_none());
}

#[test]
fn changing_the_start_rebuilds_the_end_list_and_keeps_an_absolute_epoch() {
    let mut view = sample_snapshot();
    let end = Choice::EpochEnd;
    let start = Choice::EpochStart;
    view.select_line(start, 1).unwrap();
    assert_eq!(view.option(end).unwrap().options, ["Stone Age", "Space Age"]);
    assert_eq!(view.selected(end), Some(1));
    view.select_line(end, 0).unwrap();
    view.select_line(start, 2).unwrap();
    assert_eq!(view.option_text(end), Some("Space Age"));
    assert!(view.select_line(end, 1).is_none());
    view.select_line(start, 3).unwrap();
    assert_eq!(view.option(end).unwrap().options.len(), 3);
    assert_eq!(view.selected(end), Some(2));
}
