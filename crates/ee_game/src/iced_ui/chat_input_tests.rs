//! Unit tests (Levels 1–3) for the iced In-Game Chat Input dialog (form 18, `chat_in_game_pop_up_dialog`).

use super::*;
use crate::iced_ui::nav::HotKey;
use crate::menu::chat::{input_event, ChatInputHost};
use iced_core::{Settings, Theme};
use iced_test::simulator::Simulator;

type Cpu = iced_tiny_skia::Renderer;

const SIZE: Size = Size::new(1024.0, 768.0);

struct FakeChatInputHost {
    text: String,
    active_radio: u32,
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
        recipient.control() == self.active_radio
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
fn update_handles_edit_send_cancel_and_recipient() {
    theme::load_test_fonts();
    let mut s = ChatInputDialog::new(Assets::synthetic(), sample_snapshot("", Recipient::All, false));
    assert_eq!(s.update(Message::EditText("Attack now!".into())), vec![Action::SetEditText("Attack now!".into())]);
    assert_eq!(s.text(), "Attack now!");

    assert_eq!(s.update(Message::SelectRecipient(Recipient::Allies)), vec![Action::SelectRecipient(CTL_ALLY)]);
    assert_eq!(s.recipient(), Recipient::Allies);

    assert_eq!(
        s.update(Message::Send),
        vec![Action::SetEditText("Attack now!".into()), Action::Event(EE_SCREENS_CH_SEND)]
    );
    assert_eq!(s.update(Message::Cancel), vec![Action::Event(EE_SCREENS_CH_ESCAPE)]);
}

#[test]
fn snapshot_read_reads_labels_text_and_active_radio() {
    let sim_world = &mut ee_sim::World::new();
    let mut host = FakeChatInputHost { text: "Hello".into(), active_radio: CTL_ENEMY, is_observer: false };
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
fn emitted_events_are_valid_toolkit_chat_events() {
    use crate::menu::chat::is_chat_event;
    let mut s = ChatInputDialog::new(Assets::synthetic(), sample_snapshot("hello", Recipient::All, false));
    assert!(s.update(Message::Send).iter().any(|a| matches!(a, Action::Event(ev) if is_chat_event(*ev))));
    assert!(s.update(Message::Cancel).iter().any(|a| matches!(a, Action::Event(ev) if is_chat_event(*ev))));
    for r in [Recipient::Allies, Recipient::All, Recipient::Enemies, Recipient::Custom] {
        assert!(s.update(Message::SelectRecipient(r)).iter().any(
            |a| matches!(a, Action::SelectRecipient(control) if *control == r.control() && is_chat_event(r.event()))
        ));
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
    fired: Vec<u32>,
    chat_types: Vec<u32>,
}

impl ChatInputView for ModelChatHost {
    fn string(&mut self, id: u32, _: &mut ee_sim::World) -> Vec<u8> {
        format!("S{id}").into_bytes()
    }
    fn typed(&mut self) -> Vec<u8> {
        self.model.edit_text(CTL_EDIT)
    }
    fn observer(&mut self, _: &ee_sim::World) -> bool {
        self.observer
    }
    fn checked(&mut self, recipient: Recipient) -> bool {
        self.model.radio_checked(recipient.control())
    }
}

impl ChatInputHost for ModelChatHost {
    fn send_on_enter(&mut self, event: u32) {
        self.add_hot_key(HotKey { key: HotKey::KEY_RETURN, modifier: HotKey::NO_MODIFIER, event });
    }
    fn add_hot_key(&mut self, key: HotKey) {
        self.model.add_hot_key(key);
    }
    fn clear_hot_keys(&mut self) {}
    fn check(&mut self, recipient: Recipient) {
        self.fired.extend(self.model.check_radio(recipient.control()));
    }
    fn on_check(&mut self, recipient: Recipient, event: u32) {
        self.model.set_trigger(recipient.control(), crate::iced_ui::nav::Trigger::Checked, event);
    }
    fn hide(&mut self, recipient: Recipient) {
        self.model.set_display_mode(recipient.control(), 0);
    }
    fn focus_edit_box(&mut self) {}
    fn on_keyboard(&mut self, _: u32) {}
    fn keyboard_captured(&mut self) -> bool {
        false
    }
    fn set_tab_stop(&mut self, _: u32) {}
    fn mouse_inside(&mut self) -> bool {
        false
    }
    fn close(&mut self) -> i32 {
        0
    }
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
    use crate::menu::chat::{EE_SCREENS_CH_NEXT_TYPE, EE_SCREENS_CH_OPEN, EE_SCREENS_CH_PREVIOUS_TYPE};
    let mut host = ModelChatHost { player_type: 1, ..Default::default() };
    assert_eq!(input_event(&mut host, EE_SCREENS_CH_OPEN, sim_world), Some(0));
    // the player's chat type (allies) checked before the radios' events were hung: nothing fired
    assert!(host.model.radio_checked(CTL_ALLY) && host.fired.is_empty());
    assert_eq!(host.model.hot_key(HotKey::KEY_RETURN, HotKey::NO_MODIFIER), Some(EE_SCREENS_CH_SEND));
    assert_eq!(host.model.hot_key(HotKey::KEY_ESCAPE, HotKey::NO_MODIFIER), Some(EE_SCREENS_CH_ESCAPE));
    assert_eq!(host.model.hot_key(HotKey::KEY_TAB, HotKey::NO_MODIFIER), Some(EE_SCREENS_CH_NEXT_TYPE));
    assert_eq!(host.model.hot_key(HotKey::KEY_TAB, HotKey::KEY_SHIFT), Some(EE_SCREENS_CH_PREVIOUS_TYPE));
    // the snapshot reads the model
    host.model.set_edit_text(CTL_EDIT, b"gg");
    let snap = Snapshot::read(&mut host, sim_world);
    assert_eq!((snap.text.as_str(), snap.recipient, snap.is_observer), ("gg", Recipient::Allies, false));
    // Tab: allies -> all, its check's event fired (the chat type), once
    input_event(&mut host, EE_SCREENS_CH_NEXT_TYPE, sim_world);
    assert!(host.model.radio_checked(CTL_ALL));
    assert_eq!(host.fired, vec![EE_SCREENS_CH_SEND_TYPE_ALL]);
    // Shift+Tab: back to allies
    input_event(&mut host, EE_SCREENS_CH_PREVIOUS_TYPE, sim_world);
    assert!(host.model.radio_checked(CTL_ALLY));
    assert_eq!(host.fired, vec![EE_SCREENS_CH_SEND_TYPE_ALL, EE_SCREENS_CH_SEND_TYPE_ALLIES]);
    // a radio checked again fires nothing
    host.check(Recipient::Allies);
    assert_eq!(host.fired.len(), 2);
}

#[test]
fn an_observers_open_hides_the_radios_on_the_model() {
    let sim_world = &mut ee_sim::World::new();
    let mut host = ModelChatHost { observer: true, ..Default::default() };
    input_event(&mut host, crate::menu::chat::EE_SCREENS_CH_OPEN, sim_world);
    for radio in [CTL_ALLY, CTL_ALL, CTL_ENEMY, CTL_CUSTOM] {
        assert_eq!(host.model.shown(radio), Some(false), "{radio}");
    }
    assert!(host.model.radio_checked(CTL_ALL));
    assert!(Snapshot::read(&mut host, sim_world).is_observer);
}

#[test]
fn typed_recipient_requests_preserve_the_network_order() {
    let mut host = ModelChatHost::default();
    let world = &mut ee_sim::World::new();
    for event in [
        EE_SCREENS_CH_SEND_TYPE_ALL,
        EE_SCREENS_CH_SEND_TYPE_ALLIES,
        EE_SCREENS_CH_SEND_TYPE_ENEMIES,
        EE_SCREENS_CH_SEND_TYPE_CUSTOM,
    ] {
        assert_eq!(input_event(&mut host, event, world), Some(0));
    }
    assert_eq!(host.chat_types, [0, 1, 2, 3]);
}
