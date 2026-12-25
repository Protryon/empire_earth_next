//! The chat forms against the real C++: a scratch driver (`build/sc8/chat_driver.cpp`) ran the unmodified
//! `EEUIEChatEvents.cpp` and `EEUIEChatLogEvents.cpp` (its form manager real in both builds) over fake forms, radio
//! buttons, the edit box, the log's label and scroll bar, hot keys, triggers, the keyboard event, the manager, the user
//! interface thread, the communications, the world, the cheat parser and the players: one session of 2,000 cases,
//! each perturbing the state (printed, with the log's entries), then opening or closing the chat form, pressing the
//! mouse inside or outside it, opening the chat log or pressing on it, adding log entries, firing a posted event or a
//! stored hot key, trigger or keyboard event (`golden_chat.txt`). The replay runs [`dispatch`] over a host that keeps
//! the same world and prints what the driver's fakes print for each host call. The driver relinked over
//! `EEScreens.cpp` and this crate prints the same file, and the same on seeds 2-4 at 25,000 cases.

use std::collections::VecDeque;

use super::*;
use crate::menu::menu_event::MenuEvent;

const GOLDEN: &[u8] = include_bytes!("../golden_chat.txt");

fn event_name(event: impl Into<MenuEvent>) -> &'static str {
    match event.into() {
        MenuEvent::Chat(ChatEvent::Send) => "class EEUIECESendMessage",
        MenuEvent::Chat(ChatEvent::KeyboardFocus) => "class EEUIECEChatKeyboardFocus",
        MenuEvent::Chat(ChatEvent::ToAll) => "class EEUIECEChangeSendMessageType(0)",
        MenuEvent::Chat(ChatEvent::ToAllies) => "class EEUIECEChangeSendMessageType(1)",
        MenuEvent::Chat(ChatEvent::ToEnemies) => "class EEUIECEChangeSendMessageType(2)",
        MenuEvent::Chat(ChatEvent::ToCustom) => "class EEUIECEChangeSendMessageType(3)",
        MenuEvent::Chat(ChatEvent::Escape) => "class EEUIECEEscape",
        MenuEvent::Chat(ChatEvent::NextType) => "class EEUIECEChangeUserChatType(0)",
        MenuEvent::Chat(ChatEvent::PreviousType) => "class EEUIECEChangeUserChatType(1)",
        MenuEvent::Chat(ChatEvent::Close) => "class EEUIECECloseChat",
        MenuEvent::Chat(ChatEvent::Open) => "class EEUIECEOpenChat",
        MenuEvent::Chat(ChatEvent::Cancel) => "class EEUIECECancel",
        MenuEvent::ChatLog(ChatLogEvent::Open) => "class EEUIECLEOpenChatLog",
        MenuEvent::ChatLog(ChatLogEvent::Close) => "class EEUIECLECloseChatLog",
        MenuEvent::ChatLog(ChatLogEvent::MousePressed) => "class EEUIECLEMousePressed",
        other => panic!("no name for {other:?}"),
    }
}

/// The driver's world.
#[derive(Default)]
struct Driver {
    out: Vec<String>,
    radios: [bool; 6],
    player: bool,
    observer: bool,
    chat_type: u32,
    edit: Vec<u8>,
    cheats: bool,
    code: (i64, i64),
    close: i64,
    inside: bool,
    captured: bool,
    name: Vec<u8>,
    entries: Vec<(Vec<u8>, Vec<u8>)>,
    /// The stored hot keys, triggers and keyboard event: (what, form, code).
    stored: Vec<(String, u32, MenuEvent)>,
    posted: VecDeque<ChatLogEvent>,
    lines: u32,
    align: u32,
}

impl Driver {
    fn line(&mut self, text: String) {
        self.out.extend(text.split('\n').map(str::to_string));
    }
    fn contains(&mut self) -> bool {
        self.line(format!("  contains -> {}", self.inside as i32));
        self.inside
    }
    fn keep(&mut self, what: String, form: u32, event: impl Into<MenuEvent>) {
        if let Some(i) = self.stored.iter().position(|s| s.0 == what && s.1 == form) {
            self.stored.remove(i);
        }
        self.stored.push((what, form, event.into()));
    }
}

const RADIO_ORDER: [u32; 4] = [3, 2, 4, 5]; // all, ally, enemy, custom (the driver's kRadios)

impl ChatInputView for Driver {
    fn string(&mut self, id: u32, _: &mut World) -> Vec<u8> {
        format!("S{id}").into_bytes()
    }
    fn typed(&mut self) -> Vec<u8> {
        self.edit.clone()
    }
    fn observer(&mut self, _: &World) -> bool {
        self.observer
    }
    fn checked(&mut self, recipient: Recipient) -> bool {
        self.radios[recipient.control() as usize]
    }
}

impl ChatInputHost for Driver {
    fn send_on_enter(&mut self, event: ChatEvent) {
        self.line(format!("  trigger 1 1009 {}", event_name(event)));
        self.keep("trigger 1 1009".into(), 18, event);
        self.line(format!("  hotkeyobject 18 28 0 0 0 {} 0", event_name(event)));
        self.keep("hotkey 28 object".into(), 18, event);
    }
    fn add_hot_key(&mut self, key: HotKey, event: ChatEvent) {
        // (the recording's key and modifier codes; 32767: none)
        let (key, modifier) = match key {
            HotKey::Escape => (0x01, 32767),
            HotKey::Enter => (0x1c, 32767),
            HotKey::Tab => (0x0f, 32767),
            HotKey::ShiftTab => (0x0f, 0xe1),
        };
        self.line(format!("  hotkey 18 {key} {modifier} 32767 32767 {} null null null 0 0", event_name(event)));
        self.keep(format!("hotkey {key} {modifier}"), 18, event);
    }
    fn clear_hot_keys(&mut self) {
        self.line("  removehotkeys 18".into());
        self.stored.retain(|s| !(s.0.starts_with("hotkey") && s.1 == 18));
    }
    fn check(&mut self, recipient: Recipient) {
        self.line(format!("  check {}", recipient.control()));
        for r in RADIO_ORDER {
            self.radios[r as usize] = r == recipient.control();
        }
    }
    fn on_check(&mut self, recipient: Recipient, event: ChatEvent) {
        let trigger = format!("trigger {} 1001", recipient.control());
        self.line(format!("  {trigger} {}", event_name(event)));
        self.keep(trigger, 18, event);
    }
    fn hide(&mut self, recipient: Recipient) {
        self.line(format!("  mode {} 0", recipient.control()));
    }
    fn focus_edit_box(&mut self) {
        self.line("  tabbedto 1".into());
    }
    fn on_keyboard(&mut self, event: ChatEvent) {
        self.line(format!("  keyboardevent 18 {}", event_name(event)));
        self.keep("keyboard".into(), 18, event);
    }
    fn keyboard_captured(&mut self) -> bool {
        self.captured
    }
    fn set_tab_stop(&mut self, stop: u32) {
        self.line(format!("  tabstop 18 {stop}"));
    }
    fn mouse_inside(&mut self) -> bool {
        self.contains()
    }
    fn close(&mut self) -> i32 {
        self.line(format!("  closeform 11 -> {}", self.close));
        self.close as i32
    }
    fn has_player(&mut self, _: &World) -> bool {
        self.player
    }
    fn chat_type(&mut self, _: &World) -> u32 {
        self.chat_type
    }
    fn send_recipient(&mut self, recipient: Recipient) {
        self.line(format!("  local 161 255 {}", recipient.chat_type()));
    }
    fn cheats_enabled(&mut self, _: &World) -> bool {
        self.cheats
    }
    fn send_cheat(&mut self, line: &[u8], _: &mut World) {
        self.line(format!("  parsecheat '{}'", String::from_utf8_lossy(line)));
        if self.code.0 != 0 {
            self.line(format!("  local 133 255 {} {}", self.code.0, self.code.1));
        }
    }
    fn send_chat(&mut self, line: &[u8]) {
        self.line(format!("  local 125 255 '{}'", String::from_utf8_lossy(line)));
    }
}

impl ChatLogHost for Driver {
    fn string(&mut self, id: u32, _: &mut World) -> Vec<u8> {
        format!("S{id}").into_bytes()
    }
    fn entries(&mut self, _: &World) -> Vec<ChatEntry> {
        self.entries.iter().map(|(sender, text)| ChatEntry { sender: sender.clone(), text: text.clone() }).collect()
    }
    fn player_name(&mut self, _: &mut World) -> Vec<u8> {
        self.name.clone()
    }
    fn start(&mut self) {
        self.line("  deletearray 401".into());
        self.lines = 0;
        self.align = 0;
    }
    fn center(&mut self) {
        self.align = 1;
    }
    fn append(&mut self, line: &[u8]) {
        self.line(format!("  append 401 '{}' align {}", String::from_utf8_lossy(line), self.align));
        self.lines += 1;
    }
    fn scroll_to_end(&mut self) {
        self.line(format!("  startline {}", self.lines as i64 - 1));
    }
    fn mouse_inside(&mut self) -> bool {
        self.contains()
    }
    fn pop(&mut self, _: &mut World) {
        self.line("  pop".into());
    }
    fn post_event(&mut self, event: ChatLogEvent) {
        self.line(format!("  postevent {} 999", event_name(event)));
        self.posted.push_back(event);
    }
    fn pause(&mut self) {
        self.line("  worldpause".into());
    }
    fn unpause(&mut self) {
        self.line("  worldunpause".into());
    }
}

/// A line's quoted texts and plain words.
fn words(line: &str) -> Vec<String> {
    let mut out = Vec::new();
    let mut rest = line.trim_start();
    while !rest.is_empty() {
        if let Some(r) = rest.strip_prefix('\'') {
            let end = r.find('\'').unwrap();
            out.push(r[..end].to_string());
            rest = r[end + 1..].trim_start();
        } else {
            let end = rest.find(' ').unwrap_or(rest.len());
            out.push(rest[..end].to_string());
            rest = rest[end..].trim_start();
        }
    }
    out
}

fn read_state(w: &mut Driver, line: &str) {
    let v = words(line);
    assert_eq!(v[0], "state");
    let at = |key: &str| v.iter().position(|x| x == key).unwrap_or_else(|| panic!("no {key}")) + 1;
    let r = at("radios");
    for (i, radio) in RADIO_ORDER.iter().enumerate() {
        w.radios[*radio as usize] = v[r + i] == "1";
    }
    w.player = v[at("player")] == "1";
    w.observer = v[at("observer")] == "1";
    w.chat_type = v[at("chattype")].parse().unwrap();
    w.edit = v[at("edit")].clone().into_bytes();
    w.cheats = v[at("cheats")] == "1";
    let c = at("code");
    w.code = (v[c].parse().unwrap(), v[c + 1].parse().unwrap());
    w.close = v[at("close")].parse().unwrap();
    w.inside = v[at("inside")] == "1";
    w.captured = v[at("captured")] == "1";
    w.name = v[at("name")].clone().into_bytes();
    let e = at("entries");
    let n: usize = v[e].parse().unwrap();
    w.entries =
        (0..n).map(|i| (v[e + 1 + 2 * i].clone().into_bytes(), v[e + 2 + 2 * i].clone().into_bytes())).collect();
}

#[test]
fn golden_chat() {
    let sim_world = &mut ee_sim::World::new();
    let text = String::from_utf8(GOLDEN.to_vec()).unwrap().replace("\r\n", "\n");
    let mut cases: Vec<Vec<&str>> = Vec::new();
    for line in text.lines() {
        if line.starts_with("case ") {
            cases.push(Vec::new());
        }
        cases.last_mut().unwrap().push(line);
    }
    assert_eq!(cases.len(), 2000);
    let mut w = Driver::default();
    let mut kinds = std::collections::BTreeSet::new();
    for (n, case) in cases.iter().enumerate() {
        // (case 0 first makes the log's form manager: the driver's state line asks for it)
        let s = case.iter().position(|l| l.starts_with("  state")).unwrap();
        read_state(&mut w, case[s]);
        let action_line = case[s + 1];
        let action = words(action_line);
        w.out.clear();
        let event = match action[0].as_str() {
            "open" => Some(ChatEvent::Open.into()),
            "close" => Some(ChatEvent::Close.into()),
            "cancel" => Some(ChatEvent::Cancel.into()),
            "logopen" => Some(ChatLogEvent::Open.into()),
            "logpressed" => Some(ChatLogEvent::MousePressed.into()),
            "entries" => None,
            "posted" => Some(w.posted.pop_front().unwrap().into()),
            "fire" => {
                let found = w.stored.iter().find(|st| {
                    let fire = format!(" fire {} {}", st.0, event_name(st.2));
                    fire == action_line
                });
                Some(found.unwrap_or_else(|| panic!("case {n}: {action_line}")).2)
            }
            other => panic!("case {n}: {other}"),
        };
        if let Some(e) = event {
            kinds.insert(e.number());
            if action[0] != "fire" {
                assert_eq!(event_name(e), action[1..].join(" "), "case {n}");
            }
            let result = match e {
                MenuEvent::Chat(event) => input_event(&mut w, event, sim_world),
                MenuEvent::ChatLog(event) => {
                    log_event(&mut w, event, sim_world);
                    0
                }
                other => panic!("case {n}: {other:?}"),
            };
            w.line(format!("  result {result}"));
        }
        let r = |i: usize| w.radios[RADIO_ORDER[i] as usize] as i32;
        let after = format!("  after radios {} {} {} {} lines {}", r(0), r(1), r(2), r(3), w.lines);
        w.line(after);
        let expected = &case[s + 2..];
        for (i, e) in expected.iter().enumerate() {
            assert!(i < w.out.len(), "case {n} ({action_line}): missing line {i}: {e}");
            assert_eq!(w.out[i], *e, "case {n} ({action_line}) line {i}");
        }
        assert_eq!(w.out.len(), expected.len(), "case {n}: extra lines {:?}", &w.out[expected.len()..]);
    }
    assert_eq!(kinds.len(), 15);
}

/// A pasted text was one message that no tick could carry, and it held up every order after it.
#[test]
fn a_long_line_is_cut_to_what_a_message_carries() {
    use crate::lle::nemsg;
    let long = ["a".repeat(3000), "\u{e4}".repeat(1500), format!("a{}", "\u{20ac}".repeat(1000))];
    for text in &long {
        let line = sent_part(text.as_bytes());
        assert!(text.starts_with(std::str::from_utf8(line).expect("whole characters")));
        assert!((398..=400).contains(&line.len()), "{}", line.len());
        let message = crate::gamecpp::mrecord::new_record(
            ee_sim::message_ids::GameMessageKind::InGameChat,
            &[crate::gamecpp::mrecord::EeGamecppMrValue::string(line)],
        );
        let tick = nemsg::make_fixed(ee_sim::message_ids::EngineMessageKind::CommunicationsTick, &[0; 5]);
        let size = nemsg::export_size(&message);
        assert!(size + nemsg::export_size(&tick) + 0x1c < 0x240 && size <= 0x200, "{size} bytes");
    }
    assert_eq!(sent_part(b"hello"), b"hello");
    assert_eq!(sent_part(b""), b"");
}

#[test]
fn playtest_note_is_flushed_locally_and_never_sent_as_chat_or_cheat() {
    use ee_sim::units::physics_save::EeUnitsPhysicsSaved;
    let mut world = ee_sim::World::new();
    world.install_legacy_physics(EeUnitsPhysicsSaved { game_time: 12345, ..Default::default() });
    let path = std::env::temp_dir().join(format!("ee-local-note-{}.log", std::process::id()));
    crate::game_log::start(&world.shared.log, std::fs::File::create_new(&path).unwrap());
    let mut host =
        Driver { edit: "/note p2 raid → mills\ncheck".as_bytes().to_vec(), cheats: true, ..Default::default() };
    input_event(&mut host, ChatEvent::Send, &mut world);
    world.shared.log.sync();
    let line = std::fs::read_to_string(&path).unwrap();
    world.shared.log.close();
    std::fs::remove_file(path).unwrap();
    let newline = if cfg!(windows) { "\r\n" } else { "\n" };
    assert_eq!(line, format!("EE-GAME 12345 p0 note text=p2 raid → mills check{newline}"));
    assert!(host.out.iter().all(|s| !s.contains("raid")));
    host.edit = b"normal chat".to_vec();
    input_event(&mut host, ChatEvent::Send, &mut world);
    assert!(host.out.iter().any(|s| s.contains("local 125 255 'normal chat'")));
}
