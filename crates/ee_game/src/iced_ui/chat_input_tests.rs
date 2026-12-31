//! Unit tests (Levels 1–3) for the iced In-Game Chat Input dialog (form 18, `chat_in_game_pop_up_dialog`).

use super::*;
use crate::iced_ui::nav::HotKey;
use crate::menu::chat::{input_event, ChatInputHost};
use crate::menu::menu_event::MenuEvent;
use iced_core::{Settings, Theme};
use iced_test::simulator::Simulator;

type Cpu = iced_tiny_skia::Renderer;

const SIZE: Size = Size::new(1024.0, 768.0);

struct FakeChatInputHost {
    text: String,
    active: Recipient,
    is_observer: bool,
}

impl ChatInputView for FakeChatInputHost {
    fn string(&mut self, id: u32, _: &mut ee_sim::World) -> Vec<u8> {
        format!("S{id}").into_bytes()
    }
    fn typed(&mut self) -> Vec<u8> {
        self.text.as_bytes().to_vec()
    }
    fn observer(&mut self, _: &ee_sim::World) -> bool {
        self.is_observer
    }
    fn checked(&mut self, recipient: Recipient) -> bool {
        recipient == self.active
    }
}

fn sample_snapshot(text: &str, recipient: Recipient, is_observer: bool) -> Snapshot {
    Snapshot {
        title: "Chat:".into(),
        radio_labels: ["Allies".into(), "All".into(), "Enemies".into(), "Custom".into()],
        text: text.into(),
        recipient,
        is_observer,
    }
}

fn simulator(s: &ChatInputDialog) -> Simulator<'_, Message, Theme, Cpu> {
    Simulator::with_size(Settings::default(), SIZE, s.view::<Cpu>(SIZE))
}

// ---- Level 1: Logic

#[test]
fn duel_chat_only_uses_the_room_when_the_live_recipient_is_included() {
    use ee_match_api::{Frame, Seat};
    theme::load_test_fonts();
    let mut form = ChatInputDialog::new(Assets::synthetic(), sample_snapshot("  hello  ", Recipient::All, false));
    let mut frame = Frame {
        local: 1,
        players: vec![
            Seat { id: 1, human: true, ..Default::default() },
            Seat { id: 2, human: true, chat_channels: [true, false, true, false], ..Default::default() },
        ],
        ..Default::default()
    };
    for (channels, expected) in [
        ([true, false, true, false], [false, true, true, false]),
        ([true, true, false, true], [true, true, false, true]),
    ] {
        frame.players[1].chat_channels = channels;
        for (recipient, room) in Recipient::ALL.into_iter().zip(expected) {
            form.update(Message::SelectRecipient(recipient));
            match form.match_line(Audience::duel(&frame)).unwrap() {
                MatchLine::Room(text) => assert_eq!((room, text.as_str()), (true, "hello")),
                MatchLine::Local(text) => assert_eq!((room, text.as_str()), (false, "hello")),
                MatchLine::Selected { .. } => panic!("one remote player cannot form a subgroup"),
            }
        }
    }
    form.update(Message::SelectRecipient(Recipient::All));
    frame.players.push(Seat { id: 3, human: true, ..Default::default() });
    assert!(matches!(form.match_line(Audience::duel(&frame)), Some(MatchLine::Selected { peers: 2, .. })));
    frame.players[2].chat_channels[0] = true;
    for id in 4..=16 {
        frame.players.push(Seat {
            id,
            human: true,
            chat_channels: [true, id == 16, false, false],
            ..Default::default()
        });
    }
    assert!(matches!(form.match_line(Audience::duel(&frame)), Some(MatchLine::Room(_))));
    form.update(Message::SelectRecipient(Recipient::Allies));
    assert!(matches!(
        form.match_line(Audience::duel(&frame)),
        Some(MatchLine::Selected { peers: 0x8002, local: 1, humans: 16, .. })
    ));
    frame.players.clear();
    assert!(matches!(form.match_line(Audience::duel(&frame)), Some(MatchLine::Local(_))));
    form.update(Message::EditText(" ".into()));
    assert!(form.match_line(Audience::default()).is_none());
}

#[test]
fn update_handles_edit_send_cancel_and_recipient() {
    theme::load_test_fonts();
    let mut s = ChatInputDialog::new(Assets::synthetic(), sample_snapshot("", Recipient::All, false));
    assert_eq!(s.update(Message::EditText("Attack now!".into())), vec![Action::SetEditText("Attack now!".into())]);
    assert_eq!(s.text(), "Attack now!");

    assert_eq!(s.update(Message::SelectRecipient(Recipient::Allies)), vec![Action::SelectRecipient(Recipient::Allies)]);
    assert_eq!(s.recipient(), Recipient::Allies);

    assert_eq!(
        s.update(Message::Send),
        vec![Action::SetEditText("Attack now!".into()), Action::Event(ChatEvent::Send)]
    );
    assert_eq!(s.update(Message::Cancel), vec![Action::Event(ChatEvent::Escape)]);
}

#[test]
fn snapshot_read_reads_labels_text_and_active_radio() {
    let sim_world = &mut ee_sim::World::new();
    let mut host = FakeChatInputHost { text: "Hello".into(), active: Recipient::Enemies, is_observer: false };
    let snap = Snapshot::read(&mut host, sim_world);
    assert_eq!(snap.title, "S7066");
    assert_eq!(snap.radio_labels, ["S7067", "S7068", "S7069", "S7070"]);
    assert_eq!(snap.text, "Hello");
    assert_eq!(snap.recipient, Recipient::Enemies);
    assert!(!snap.is_observer);
}

// ---- Level 2: Interaction

#[test]
fn recipient_radios_click_and_probe_order_matches_toolkit() {
    theme::load_test_fonts();
    let s = ChatInputDialog::new(Assets::synthetic(), sample_snapshot("gl hf", Recipient::All, false));
    let mut ui = simulator(&s);
    ui.find("Chat:").expect("title");
    ui.click("Allies").expect("Allies radio");
    ui.click("Enemies").expect("Enemies radio");
    ui.click("Custom").expect("Custom radio");
    let msgs: Vec<Message> = ui.into_messages().collect();
    assert_eq!(
        msgs,
        vec![
            Message::SelectRecipient(Recipient::Allies),
            Message::SelectRecipient(Recipient::Enemies),
            Message::SelectRecipient(Recipient::Custom),
        ]
    );

    let mut renderer = Cpu::new(iced_core::Font::DEFAULT, iced_core::Pixels(16.0));
    let found = ee_iced::probe::probe(s.view::<Cpu>(SIZE), SIZE, &mut renderer);
    let keys: Vec<&str> = found.iter().map(|p| p.key).collect();
    assert_eq!(keys, vec!["chat_input", "ally", "all", "enemy", "custom"]);
    assert_eq!(found[0].bounds, edit_rect(SIZE));
    assert_eq!(found[1].bounds, radio_rect(Recipient::Allies, SIZE));
    assert_eq!(found[2].bounds, radio_rect(Recipient::All, SIZE));
    assert_eq!(found[3].bounds, radio_rect(Recipient::Enemies, SIZE));
    assert_eq!(found[4].bounds, radio_rect(Recipient::Custom, SIZE));
}

#[test]
fn observer_hides_recipient_radios_from_probe() {
    theme::load_test_fonts();
    let s = ChatInputDialog::new(Assets::synthetic(), sample_snapshot("", Recipient::All, true));
    let mut renderer = Cpu::new(iced_core::Font::DEFAULT, iced_core::Pixels(16.0));
    let found = ee_iced::probe::probe(s.view::<Cpu>(SIZE), SIZE, &mut renderer);
    let keys: Vec<&str> = found.iter().map(|p| p.key).collect();
    assert_eq!(keys, vec!["chat_input"]);
}

// ---- Level 3: Pixels

fn check(ui: &mut Simulator<'_, Message, Theme, Cpu>, name: &str) -> String {
    crate::iced_ui::golden::check(ui, name)
}

#[test]
fn pixels_player_and_observer_modes() {
    theme::load_test_fonts();
    let player = {
        let s = ChatInputDialog::new(Assets::synthetic(), sample_snapshot("Build a dock!", Recipient::Allies, false));
        let mut ui = simulator(&s);
        check(&mut ui, "chat_input_player")
    };
    let observer = {
        let s = ChatInputDialog::new(Assets::synthetic(), sample_snapshot("", Recipient::All, true));
        let mut ui = simulator(&s);
        check(&mut ui, "chat_input_observer")
    };
    assert_ne!(player, observer, "player and observer chat dialogs should render differently");
}

#[test]
fn the_dialog_sends_escapes_and_picks_every_recipient() {
    let mut s = ChatInputDialog::new(Assets::synthetic(), sample_snapshot("hello", Recipient::All, false));
    assert!(s.update(Message::Send).contains(&Action::Event(ChatEvent::Send)));
    assert!(s.update(Message::Cancel).contains(&Action::Event(ChatEvent::Escape)));
    for r in [Recipient::Allies, Recipient::All, Recipient::Enemies, Recipient::Custom] {
        assert!(s.update(Message::SelectRecipient(r)).contains(&Action::SelectRecipient(r)));
    }
}

#[test]
fn layout_fits_viewport_at_800x600_and_1920x1080() {
    let s = ChatInputDialog::new(Assets::synthetic(), sample_snapshot("hello", Recipient::All, false));
    crate::iced_ui::golden::assert_layout_at_800x600_and_1920x1080("chat_input", |size| s.view::<Cpu>(size));
}

/// The game as the chat's events ask it, and the screen's model its controls' calls write, as the live host
/// (`menu::chat_ffi`) writes the top screen's: the events a radio's check fires are collected.
#[derive(Default)]
struct ModelChatHost {
    observer: bool,
    player_type: u32,
    model: crate::iced_ui::nav::Model,
    fired: Vec<MenuEvent>,
    chat_types: Vec<u32>,
}

impl ChatInputView for ModelChatHost {
    fn string(&mut self, id: u32, _: &mut ee_sim::World) -> Vec<u8> {
        format!("S{id}").into_bytes()
    }
    fn typed(&mut self) -> Vec<u8> {
        self.model.edit_text(Control::Edit.number())
    }
    fn observer(&mut self, _: &ee_sim::World) -> bool {
        self.observer
    }
    fn checked(&mut self, recipient: Recipient) -> bool {
        self.model.radio_checked(recipient.control())
    }
}

impl ChatInputHost for ModelChatHost {
    fn send_on_enter(&mut self, event: ChatEvent) {
        self.add_hot_key(HotKey::Enter, event);
    }
    fn add_hot_key(&mut self, key: HotKey, event: ChatEvent) {
        self.model.add_hot_key(key, event);
    }
    fn clear_hot_keys(&mut self) {}
    fn check(&mut self, recipient: Recipient) {
        self.fired.extend(self.model.check_radio(recipient.control()));
    }
    fn on_check(&mut self, recipient: Recipient, event: ChatEvent) {
        self.model.set_trigger(recipient.control(), crate::iced_ui::nav::Trigger::Checked, event);
    }
    fn hide(&mut self, recipient: Recipient) {
        self.model.set_display_mode(recipient.control(), 0);
    }
    fn focus_edit_box(&mut self) {}
    fn on_keyboard(&mut self, _: ChatEvent) {}
    fn keyboard_captured(&mut self) -> bool {
        false
    }
    fn set_tab_stop(&mut self, _: u32) {}
    fn mouse_inside(&mut self) -> bool {
        false
    }
    fn close(&mut self) {}
    fn has_player(&mut self, _: &ee_sim::World) -> bool {
        true
    }
    fn chat_type(&mut self, _: &ee_sim::World) -> u32 {
        self.player_type
    }
    fn send_recipient(&mut self, recipient: Recipient) {
        self.chat_types.push(recipient.chat_type());
    }
    fn cheats_enabled(&mut self, _: &ee_sim::World) -> bool {
        false
    }
    fn send_cheat(&mut self, _: &[u8], _: &mut ee_sim::World) {}
    fn send_chat(&mut self, _: &[u8]) {}
}

#[test]
fn the_open_writes_the_model_and_tab_cycles_its_radios() {
    let sim_world = &mut ee_sim::World::new();
    use crate::menu::chat::ChatEvent;
    let mut host = ModelChatHost { player_type: 1, ..Default::default() };
    input_event(&mut host, ChatEvent::Open, sim_world);
    // the player's chat type (allies) checked before the radios' events were hung: nothing fired
    assert!(host.model.radio_checked(Recipient::Allies.control()) && host.fired.is_empty());
    assert_eq!(host.model.hot_key(HotKey::Enter), Some(ChatEvent::Send.into()));
    assert_eq!(host.model.hot_key(HotKey::Escape), Some(ChatEvent::Escape.into()));
    assert_eq!(host.model.hot_key(HotKey::Tab), Some(ChatEvent::NextType.into()));
    assert_eq!(host.model.hot_key(HotKey::ShiftTab), Some(ChatEvent::PreviousType.into()));
    // the snapshot reads the model
    host.model.set_edit_text(Control::Edit.number(), b"gg");
    let snap = Snapshot::read(&mut host, sim_world);
    assert_eq!((snap.text.as_str(), snap.recipient, snap.is_observer), ("gg", Recipient::Allies, false));
    // Tab: allies -> all, its check's event fired (the chat type), once
    input_event(&mut host, ChatEvent::NextType, sim_world);
    assert!(host.model.radio_checked(Recipient::All.control()));
    assert_eq!(host.fired, vec![ChatEvent::ToAll.into()]);
    // Shift+Tab: back to allies
    input_event(&mut host, ChatEvent::PreviousType, sim_world);
    assert!(host.model.radio_checked(Recipient::Allies.control()));
    assert_eq!(host.fired, [ChatEvent::ToAll, ChatEvent::ToAllies].map(MenuEvent::from));
    // a radio checked again fires nothing
    host.check(Recipient::Allies);
    assert_eq!(host.fired.len(), 2);
}

#[test]
fn an_observers_open_hides_the_radios_on_the_model() {
    let sim_world = &mut ee_sim::World::new();
    let mut host = ModelChatHost { observer: true, ..Default::default() };
    input_event(&mut host, crate::menu::chat::ChatEvent::Open, sim_world);
    for recipient in Recipient::ALL {
        assert_eq!(host.model.shown(recipient.control()), Some(false), "{recipient:?}");
    }
    assert!(host.model.radio_checked(Recipient::All.control()));
    assert!(Snapshot::read(&mut host, sim_world).is_observer);
}

#[test]
fn typed_recipient_requests_preserve_the_network_order() {
    let mut host = ModelChatHost::default();
    let world = &mut ee_sim::World::new();
    for event in [ChatEvent::ToAll, ChatEvent::ToAllies, ChatEvent::ToEnemies, ChatEvent::ToCustom] {
        input_event(&mut host, event, world);
    }
    assert_eq!(host.chat_types, [0, 1, 2, 3]);
}
