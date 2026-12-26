//! Unit tests (Levels 1–3) for the iced Diplomacy & Tribute dialog (form 27, `diplomacy_screen`).

use super::super::nav::Trigger;
use super::*;
use crate::menu::diplomacy::EeScreensDiplomacyPlayer;
use ee_sim::ai::seat::ComputerEngine;
use iced_core::{Settings, Theme};
use iced_test::simulator::Simulator;
use std::collections::BTreeMap;

type Cpu = iced_tiny_skia::Renderer;

const SIZE: Size = Size::new(1024.0, 768.0);

fn player(slot: u8) -> PlayerId {
    PlayerId::new(slot).unwrap()
}

#[derive(Default)]
struct FakeDiplomacyHost {
    current: Option<PlayerId>,
    teams_locked: bool,
    difficulty_locked: bool,
    players: Vec<Option<EeScreensDiplomacyPlayer>>,
    names: Vec<String>,
    civs: Vec<String>,
    checkboxes: BTreeMap<u32, bool>,
    tribute_buttons: BTreeMap<u32, u32>,
    label_numbers: BTreeMap<u32, i32>,
}

impl DiplomacyHost for FakeDiplomacyHost {
    fn shift_down(&mut self) -> bool {
        false
    }
    fn player_count(&mut self, _: &ee_sim::World) -> u32 {
        self.players.len() as u32
    }
    fn current_player(&mut self, _: &ee_sim::World) -> Option<PlayerId> {
        self.current
    }
    fn has_player(&mut self, _: &ee_sim::World) -> bool {
        false
    }
    fn teams_locked(&mut self, _: &ee_sim::World) -> bool {
        self.teams_locked
    }
    fn is_multiplayer(&mut self, _: &ee_sim::World) -> bool {
        false
    }
    fn is_server(&mut self, _: &ee_sim::World) -> bool {
        false
    }
    fn event_control(&mut self) -> Option<Control> {
        None
    }
    fn hide(&mut self, _: Control) {}
    fn checked(&mut self, control: Control) -> bool {
        let control = control.number();
        self.checkboxes.get(&control).copied().unwrap_or(false)
    }
    fn set_checked(&mut self, _: Control, _: bool) {}
    fn set_toggle_event(&mut self, _: Control, _: DiplomacyEvent) {}
    fn set_click_event(&mut self, _: Control, _: DiplomacyEvent) {}
    fn set_right_click_event(&mut self, _: Control, _: DiplomacyEvent) {}
    fn change_resource(&mut self, _: PlayerId, _: crate::hud::resource::Resource, _: u32, _: bool) {}
    fn send_stance(&mut self, _: PlayerId, _: bool) {}
    fn send_custom_chat(&mut self, _: PlayerId, _: bool) {}
    fn close_screen(&mut self) {}
    fn player(&mut self, player: PlayerId, _sim_world: &ee_sim::World) -> Option<EeScreensDiplomacyPlayer> {
        self.players.get(player.index()).copied().flatten()
    }

    fn player_name(&mut self, player: PlayerId, _: &mut ee_sim::World) -> Vec<u8> {
        self.names.get(player.index()).map_or(Vec::new(), |s| s.as_bytes().to_vec())
    }
    fn civilization_name(&mut self, player: PlayerId, _: &mut ee_sim::World) -> Vec<u8> {
        self.civs.get(player.index()).map_or(Vec::new(), |s| s.as_bytes().to_vec())
    }

    fn set_label(&mut self, _control: Control, _text: &[u8]) {}
    fn label_number(&mut self, a: Control) -> i32 {
        let a = a.number();
        self.label_numbers.get(&a).copied().unwrap_or_default()
    }
    fn tribute(&mut self, a: Control) -> i32 {
        let a = a.number();
        self.tribute_buttons.get(&a).copied().unwrap_or_default() as i32
    }
    fn set_tribute(&mut self, a: Control, amount: i32) {
        let a = a.number();
        self.tribute_buttons.insert(a, amount as u32);
    }

    fn string(&mut self, id: u32, _sim_world: &mut ee_sim::World) -> Vec<u8> {
        format!("S{id}").into_bytes()
    }

    fn pay_tribute(&mut self, _to: PlayerId, _amounts: [u32; 5]) {}

    fn difficulty_locked(&mut self, _sim_world: &ee_sim::World) -> bool {
        self.difficulty_locked
    }
}

fn sample_snapshot(teams_locked: bool) -> Snapshot {
    Snapshot {
        title: "Diplomacy".into(),
        chat_header: "Chat".into(),
        player_header: "Player".into(),
        civ_header: "Civilization".into(),
        stance_header: "Stance".into(),
        ally_header: "Ally".into(),
        ok_label: "OK".into(),
        clear_label: "Clear Tributes".into(),
        cancel_label: "Cancel".into(),
        friendly_label: "Friendly".into(),
        hostile_label: "Hostile".into(),
        local_name: "Caesar".into(),
        local_civ: "Roman Empire".into(),
        local_color: None,
        local_resources: [1200, 850, 400, 600, 300],
        teams_locked,
        rows: vec![
            OpponentRow {
                row_index: 0,
                player_id: player(2),
                name: "Alexander".into(),
                civilization: "Ancient Greece".into(),
                human: true,
                their_stance_friendly: true,
                allied: true,
                custom_chat: true,
                tributes: [100, 0, 0, 200, 0],
                computer: None,
                chosen: None,
                default_name: false,
                color: None,
            },
            OpponentRow {
                row_index: 1,
                player_id: player(3),
                name: "Napoleon".into(),
                civilization: "France".into(),
                human: false,
                their_stance_friendly: false,
                allied: false,
                custom_chat: false,
                tributes: [0, 0, 0, 0, 0],
                computer: None,
                chosen: None,
                default_name: false,
                color: None,
            },
        ],
        difficulties: Vec::new(),
        computer_ais: Vec::new(),
        computer_changes: false,
    }
}

fn simulator(d: &DiplomacyDialog) -> Simulator<'_, Message, Theme, Cpu> {
    Simulator::with_size(Settings::default(), SIZE, d.view::<Cpu>(SIZE))
}

// ---- Level 1: Logic

#[test]
fn snapshot_read_skips_local_and_defeated_players() {
    let sim_world = &mut ee_sim::World::new();
    let mut local = EeScreensDiplomacyPlayer {
        human: true,
        resources: [500, 400, 300, 200, 100],
        ..EeScreensDiplomacyPlayer::empty(player(1))
    };
    local.enemies[2] = 0; // allied with player 2
    let mut opp2 = EeScreensDiplomacyPlayer { human: false, ..EeScreensDiplomacyPlayer::empty(player(2)) };
    opp2.enemies[1] = 0; // friendly to local
    let defeated =
        EeScreensDiplomacyPlayer { game_result: 2, human: false, ..EeScreensDiplomacyPlayer::empty(player(3)) };

    let mut host = FakeDiplomacyHost {
        current: Some(player(1)),
        teams_locked: false,
        players: vec![None, Some(local), Some(opp2), Some(defeated)],
        names: vec!["".into(), "Caesar".into(), "Alexander".into(), "Hannibal".into()],
        civs: vec!["".into(), "Rome".into(), "Greece".into(), "Carthage".into()],
        checkboxes: BTreeMap::from([(20, true), (24, true)]),
        tribute_buttons: BTreeMap::from([(25, 100), (28, 300)]),
        label_numbers: BTreeMap::from([(14, 400), (15, 400), (16, 300), (17, 200), (18, 100)]),
        ..Default::default()
    };

    let snap = Snapshot::read(&mut host, sim_world);
    assert_eq!(snap.title, "S11003");
    assert_eq!(snap.local_name, "Caesar");
    assert_eq!(snap.local_civ, "Rome");
    assert_eq!(snap.local_resources, [400, 400, 300, 200, 100]);
    assert_eq!(snap.rows.len(), 1);
    let r = &snap.rows[0];
    assert_eq!(r.player_id, player(2));
    assert!(r.their_stance_friendly);
    assert!(r.allied);
    assert!(r.custom_chat);
    assert_eq!(r.tributes, [100, 0, 0, 300, 0]);
}

#[test]
fn lock_difficulty_offers_no_computer_change() {
    let sim_world = &mut ee_sim::World::new();
    // a single player (no multiplayer session) may change the computers, unless the game's Lock Difficulty holds
    let mut host = FakeDiplomacyHost::default();
    assert!(Snapshot::read(&mut host, sim_world).computer_changes);
    host.difficulty_locked = true;
    assert!(!Snapshot::read(&mut host, sim_world).computer_changes);
}

#[test]
fn update_actions_dispatch_valid_diplomacy_events() {
    theme::load_test_fonts();
    let mut d = DiplomacyDialog::new(Assets::synthetic(), sample_snapshot(false));

    let chat_act = d.update(Message::ToggleChat(1, true)).unwrap();
    assert_eq!(chat_act, Action::ToggleCheckbox { control: Control::in_rows(31).unwrap(), checked: true });

    let ally_act = d.update(Message::ToggleAlly(1, true)).unwrap();
    assert_eq!(ally_act, Action::ToggleCheckbox { control: Control::in_rows(35).unwrap(), checked: true });

    let raise_act = d.update(Message::RaiseTribute { row: 0, resource: 3 }).unwrap();
    assert_eq!(
        raise_act,
        Action::TributeClick { control: Control::in_rows(28).unwrap(), event: DiplomacyEvent::TributeRaise }
    );

    let lower_act = d.update(Message::LowerTribute { row: 0, resource: 3 }).unwrap();
    assert_eq!(
        lower_act,
        Action::TributeClick { control: Control::in_rows(28).unwrap(), event: DiplomacyEvent::TributeLower }
    );

    assert_eq!(d.update(Message::ClearTributes), Some(Action::Event(DiplomacyEvent::Clear)));
    assert_eq!(d.snapshot().rows[0].tributes, [0; 5]);
    assert_eq!(d.update(Message::Ok), Some(Action::Ok { computers: Vec::new() }));
    assert_eq!(d.update(Message::Cancel), Some(Action::Event(DiplomacyEvent::Cancel)));
}

/// A computer that the game named goes by its AI, also after another one is chosen in its menu. One with a name of its
/// own keeps it, even if that is "Computer".
#[test]
fn only_a_computer_that_the_game_named_goes_by_its_ai() {
    let snap = computer_snapshot(true);
    let choice = |engine| Some(ComputerChoice { engine, difficulty: Some(2) });
    let label = |name: &str, default_name, chosen| {
        snap.name_label(&OpponentRow { name: name.into(), default_name, chosen, ..snap.rows[1].clone() })
    };
    let (classic, age_of_ai) = (choice(ComputerEngine::Classic), choice(ComputerEngine::Listed(1)));
    assert_eq!(label("Počítač", true, classic), "Classic (Hard)");
    assert_eq!(label("Počítač", true, age_of_ai), "Age of AI (Hard)");
    assert_eq!(label("Computer", false, classic), "Computer (Hard)");
    assert_eq!(label("Napoleon", false, classic), "Napoleon (Hard)");
}

/// port: the sample with Napoleon the classic computer at Medium, the menu's AIs (the classic at each difficulty, Age
/// of AI at Hard), the changes allowed or not.
fn computer_snapshot(computer_changes: bool) -> Snapshot {
    let mut snap = sample_snapshot(false);
    snap.difficulties = ["Easy", "Medium", "Hard"].map(String::from).to_vec();
    snap.computer_ais = vec![
        ComputerAi { engine: ComputerEngine::Classic, name: "Classic".into(), difficulties: vec![0, 1, 2] },
        ComputerAi { engine: ComputerEngine::Listed(1), name: "Age of AI".into(), difficulties: vec![2] },
    ];
    snap.computer_changes = computer_changes;
    snap.rows[1].computer = Some(ComputerChoice { engine: ComputerEngine::Classic, difficulty: Some(1) });
    snap.rows[1].chosen = snap.rows[1].computer;
    snap
}

#[test]
fn a_computer_s_menu_offers_the_lobby_s_computers_and_ok_sends_the_changed_one() {
    theme::load_test_fonts();
    let mut d = DiplomacyDialog::new(Assets::synthetic(), computer_snapshot(true));
    assert_eq!(d.update(Message::ToggleComputerMenu(1)), None);
    assert_eq!(d.open_menu, Some(1));
    assert_eq!(d.update(Message::ChooseComputer(1, 3)), None);
    assert_eq!(d.open_menu, None, "a choice closes the menu");
    let age_of_ai = ComputerChoice { engine: ComputerEngine::Listed(1), difficulty: Some(2) };
    assert_eq!(d.snapshot().rows[1].chosen, Some(age_of_ai));
    assert_eq!(d.update(Message::ToggleComputerMenu(0)), None);
    assert_eq!(d.open_menu, None, "a human has none");
    d.update(Message::ToggleComputerMenu(1));
    d.update(Message::ToggleComputerMenu(1));
    assert_eq!(d.open_menu, None, "the box closes its open menu");
    assert_eq!(d.update(Message::Ok), Some(Action::Ok { computers: vec![(player(3), age_of_ai)] }));
    // the classic at Medium again: nothing to send
    d.update(Message::ChooseComputer(1, 1));
    assert_eq!(d.update(Message::Ok), Some(Action::Ok { computers: Vec::new() }));
}

#[test]
fn a_computer_s_name_cell_opens_its_menu_for_a_player_who_may_change_it() {
    theme::load_test_fonts();
    let mut d = DiplomacyDialog::new(Assets::synthetic(), computer_snapshot(true));
    {
        let mut ui = simulator(&d);
        ui.click("Napoleon (Medium)").expect("the computer's name cell");
        assert_eq!(ui.into_messages().collect::<Vec<_>>(), vec![Message::ToggleComputerMenu(1)]);
    }
    d.update(Message::ToggleComputerMenu(1));
    {
        let mut ui = simulator(&d);
        for line in ["Napoleon (Easy)", "Napoleon (Hard)"] {
            ui.find(line).expect(line);
        }
        assert!(ui.find("Boom (Easy)").is_err());
        ui.click("Age of AI (Hard)").expect("the menu's line");
        assert_eq!(ui.into_messages().collect::<Vec<_>>(), vec![Message::ChooseComputer(1, 3)]);
    }
    d.update(Message::ChooseComputer(1, 3));
    simulator(&d).find("Age of AI (Hard)").expect("the name cell shows the choice");

    let mut d = DiplomacyDialog::new(Assets::synthetic(), computer_snapshot(false));
    {
        let mut ui = simulator(&d);
        ui.find("Napoleon (Medium)").expect("the computer's AI and difficulty, read only");
        let _ = ui.click("Napoleon (Medium)");
        assert_eq!(ui.into_messages().count(), 0);
    }
    assert_eq!(d.update(Message::ToggleComputerMenu(1)), None);
    assert_eq!(d.open_menu, None);
}

#[test]
fn locked_teams_blocks_ally_toggle() {
    theme::load_test_fonts();
    let mut d = DiplomacyDialog::new(Assets::synthetic(), sample_snapshot(true));
    assert_eq!(d.update(Message::ToggleAlly(0, false)), None);
    assert!(d.snapshot().rows[0].allied);
}

// ---- Level 2: Interaction

#[test]
fn footer_and_tribute_buttons_click_and_probe_lists_controls() {
    theme::load_test_fonts();
    let d = DiplomacyDialog::new(Assets::synthetic(), sample_snapshot(false));

    let mut ui = simulator(&d);
    ui.find("Diplomacy").expect("title");
    ui.find("Caesar").expect("local player");
    ui.find("Alexander").expect("opponent 1");
    ui.find("Napoleon").expect("opponent 2");
    ui.click("OK").expect("OK button");
    let msgs: Vec<Message> = ui.into_messages().collect();
    assert_eq!(msgs, vec![Message::Ok]);

    let mut ui = simulator(&d);
    ui.click("Clear Tributes").expect("Clear Tributes button");
    assert_eq!(ui.into_messages().collect::<Vec<_>>(), vec![Message::ClearTributes]);

    let mut ui = simulator(&d);
    ui.click("Cancel").expect("Cancel button");
    assert_eq!(ui.into_messages().collect::<Vec<_>>(), vec![Message::Cancel]);

    let mut renderer = Cpu::new(iced_core::Font::DEFAULT, iced_core::Pixels(16.0));
    let found = ee_iced::probe::probe(d.view::<Cpu>(SIZE), SIZE, &mut renderer);
    let keys: Vec<&str> = found.iter().map(|p| p.key).collect();
    assert_eq!(
        keys,
        vec![
            "chat_0",
            "ally_0",
            "tribute_0_0",
            "tribute_0_1",
            "tribute_0_2",
            "tribute_0_3",
            "tribute_0_4",
            "chat_1",
            "ally_1",
            "tribute_1_0",
            "tribute_1_1",
            "tribute_1_2",
            "tribute_1_3",
            "tribute_1_4",
            "ok",
            "clear_tributes",
            "cancel",
        ]
    );
    let n = found.len();
    assert_eq!(found[n - 3].bounds, ok_button_rect(SIZE));
    assert_eq!(found[n - 2].bounds, clear_button_rect(SIZE));
    assert_eq!(found[n - 1].bounds, cancel_button_rect(SIZE));
}

// ---- Level 3: Pixels

fn check(ui: &mut Simulator<'_, Message, Theme, Cpu>, name: &str) -> String {
    crate::iced_ui::golden::check(ui, name)
}

#[test]
fn pixels_active_and_cleared_tributes() {
    theme::load_test_fonts();
    let active = {
        let d = DiplomacyDialog::new(Assets::synthetic(), sample_snapshot(false));
        let mut ui = simulator(&d);
        check(&mut ui, "diplomacy_active")
    };
    let cleared = {
        let mut d = DiplomacyDialog::new(Assets::synthetic(), sample_snapshot(false));
        d.update(Message::ClearTributes);
        let mut ui = simulator(&d);
        check(&mut ui, "diplomacy_cleared")
    };
    assert_ne!(active, cleared);
}

#[test]
fn layout_fits_viewport_at_800x600_and_1920x1080() {
    let d = DiplomacyDialog::new(Assets::synthetic(), sample_snapshot(false));
    crate::iced_ui::golden::assert_layout_at_800x600_and_1920x1080("diplomacy", |size| d.view::<Cpu>(size));
}

#[test]
fn covered_diplomacy_keeps_its_own_ledger_and_checks() {
    use crate::iced_ui::{nav::Nav, ScreenId};
    let mut nav = Nav::default();
    nav.push(ScreenId::Diplomacy, &[]);
    let dialog = nav.model_mut().unwrap();
    dialog.set_tribute(25, 100);
    dialog.set_checked(20, true);
    nav.push(ScreenId::PauseMenu, &[]);
    nav.model_mut().unwrap().set_tribute(25, 300);
    let dialog = model(&mut nav).unwrap();
    assert_eq!(dialog.tribute(25), 100);
    assert!(dialog.checked(20));
    dialog.set_tribute(25, 0);
    assert_eq!(nav.model_mut().unwrap().tribute(25), 300);
}

/// The game's players and diplomacy model, including its typed tribute ledger.
struct ModelDiplomacyHost {
    players: Vec<Option<EeScreensDiplomacyPlayer>>,
    model: crate::iced_ui::nav::Model,
    fired: Vec<crate::menu::menu_event::MenuEvent>,
    resources_posted: Vec<(PlayerId, u32, u32, bool)>,
}

impl DiplomacyHost for ModelDiplomacyHost {
    fn shift_down(&mut self) -> bool {
        false
    }
    fn player_count(&mut self, _: &ee_sim::World) -> u32 {
        self.players.len() as u32
    }
    fn current_player(&mut self, _: &ee_sim::World) -> Option<PlayerId> {
        Some(player(1))
    }
    fn has_player(&mut self, _: &ee_sim::World) -> bool {
        true
    }
    fn teams_locked(&mut self, _: &ee_sim::World) -> bool {
        false
    }
    fn is_multiplayer(&mut self, _: &ee_sim::World) -> bool {
        false
    }
    fn is_server(&mut self, _: &ee_sim::World) -> bool {
        false
    }
    fn event_control(&mut self) -> Option<Control> {
        Control::in_rows(self.model.entity())
    }
    fn hide(&mut self, _: Control) {}
    fn checked(&mut self, control: Control) -> bool {
        let control = control.number();
        self.model.checked(control)
    }
    fn set_checked(&mut self, control: Control, checked: bool) {
        let control = control.number();
        self.fired.extend(self.model.set_checked(control, checked));
    }
    fn set_toggle_event(&mut self, control: Control, event: DiplomacyEvent) {
        let control = control.number();
        self.model.set_trigger(control, Trigger::Checked, event);
        self.model.set_trigger(control, Trigger::Unchecked, event);
    }
    fn set_click_event(&mut self, control: Control, event: DiplomacyEvent) {
        let control = control.number();
        self.model.set_trigger(control, Trigger::ButtonUp, event);
    }
    fn set_right_click_event(&mut self, control: Control, event: DiplomacyEvent) {
        let control = control.number();
        self.model.set_trigger(control, Trigger::RightButtonUp, event);
    }
    fn change_resource(&mut self, player: PlayerId, resource: crate::hud::resource::Resource, amount: u32, add: bool) {
        self.resources_posted.push((player, resource as u32, amount, add));
    }
    fn send_stance(&mut self, _: PlayerId, _: bool) {}
    fn send_custom_chat(&mut self, _: PlayerId, _: bool) {}
    fn close_screen(&mut self) {}

    fn player(&mut self, player: PlayerId, _sim_world: &ee_sim::World) -> Option<EeScreensDiplomacyPlayer> {
        self.players.get(player.index()).copied().flatten()
    }

    fn player_name(&mut self, player: PlayerId, _: &mut ee_sim::World) -> Vec<u8> {
        format!("P{}", player.raw()).into_bytes()
    }
    fn civilization_name(&mut self, player: PlayerId, _: &mut ee_sim::World) -> Vec<u8> {
        format!("P{}", player.raw()).into_bytes()
    }

    fn set_label(&mut self, control: Control, text: &[u8]) {
        let control = control.number();
        self.model.set_label(control, text);
    }
    fn label_number(&mut self, control: Control) -> i32 {
        let control = control.number();
        crate::campaign::atoi(&self.model.label(control))
    }
    fn tribute(&mut self, control: Control) -> i32 {
        let control = control.number();
        self.model.tribute(control)
    }
    fn set_tribute(&mut self, control: Control, amount: i32) {
        let control = control.number();
        self.model.set_tribute(control, amount);
    }
    fn string(&mut self, id: u32, _sim_world: &mut ee_sim::World) -> Vec<u8> {
        format!("S{id}").into_bytes()
    }

    fn pay_tribute(&mut self, _to: PlayerId, _amounts: [u32; 5]) {}
}

#[test]
fn the_pending_tributes_are_the_models_numbers() {
    let sim_world = &mut ee_sim::World::new();
    use crate::menu::diplomacy::*;
    let mut local = EeScreensDiplomacyPlayer { human: true, ..EeScreensDiplomacyPlayer::empty(player(1)) };
    local.resources = [1000, 1000, 1000, 1000, 1000];
    local.enemies[2] = 1;
    let other = EeScreensDiplomacyPlayer { human: false, ..EeScreensDiplomacyPlayer::empty(player(2)) };
    let mut host = ModelDiplomacyHost {
        players: vec![None, Some(local), Some(other)],
        model: Default::default(),
        fired: Vec::new(),
        resources_posted: Vec::new(),
    };
    dispatch(&mut host, DiplomacyEvent::Open, sim_world);
    // the row's tribute buttons at 0, its events hung; the player's food on label 14
    assert_eq!(host.model.tribute(25), 0);
    assert_eq!(host.model.label(14), b"1000");
    assert_eq!(
        host.model.trigger(25, crate::iced_ui::nav::Trigger::ButtonUp),
        Some(DiplomacyEvent::TributeRaise.into())
    );
    // a raise of the row's food: the button the event's entity, its tribute 100 on the model, the food shown less
    host.model.set_entity(25);
    dispatch(&mut host, DiplomacyEvent::TributeRaise, sim_world);
    assert_eq!(host.model.tribute(25), 100);
    assert!(crate::campaign::atoi(&host.model.label(14)) < 1000);
    let snap = Snapshot::read(&mut host, sim_world);
    assert_eq!(snap.rows[0].tributes, [100, 0, 0, 0, 0]);
    // Clear: the tributes given back, every button at 0
    dispatch(&mut host, DiplomacyEvent::Clear, sim_world);
    assert_eq!(host.model.tribute(25), 0);
    assert_eq!(Snapshot::read(&mut host, sim_world).rows[0].tributes, [0; 5]);
    // the allied box set by a click fires the event its open hung on the check
    host.set_checked(Control::Row(0, Cell::Allied), true);
    assert!(host.model.checked(24));
    assert_eq!(host.fired, vec![DiplomacyEvent::Allied.into()]);
}

/// Eight player colours of a LAN game: blue, red, yellow, purple, orange, green, cyan, dark red.
const PLAYER_COLORS: [[u8; 3]; 8] =
    [[0, 0, 255], [255, 0, 0], [255, 255, 0], [225, 0, 225], [255, 153, 18], [0, 171, 0], [0, 255, 255], [156, 0, 0]];

#[test]
fn a_name_is_drawn_in_its_player_s_colour_lifted_until_it_is_readable() {
    let brightness = |c: Color| 0.2126 * c.r + 0.7152 * c.g + 0.0722 * c.b;
    for rgb in PLAYER_COLORS {
        let c = readable_name_color(Some(rgb));
        assert!(brightness(c) >= NAME_BRIGHTNESS - 0.0001, "{rgb:?}: {c:?}");
        // the hue stays: the strongest channel is still the strongest
        let strongest = (0..3).max_by_key(|&k| rgb[k]).unwrap();
        assert!([c.r, c.g, c.b].iter().all(|&v| v <= [c.r, c.g, c.b][strongest]), "{rgb:?}: {c:?}");
    }
    // dark blue was the hardest to read on the near-black cells; yellow is light enough already
    assert!(readable_name_color(Some([0, 0, 255])).r > 0.5);
    assert_eq!(readable_name_color(Some([255, 255, 0])), Color::from_rgb(1.0, 1.0, 0.0));
    assert_eq!(readable_name_color(None), Color::WHITE, "a colour not known");
}
