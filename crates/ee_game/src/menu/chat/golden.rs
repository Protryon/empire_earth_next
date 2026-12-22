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

const GOLDEN: &[u8] = include_bytes!("../golden_chat.txt");

fn event_name(event: u32) -> &'static str {
    match event {
        EE_SCREENS_CH_SEND => "class EEUIECESendMessage",
        EE_SCREENS_CH_KEYBOARD_FOCUS => "class EEUIECEChatKeyboardFocus",
        EE_SCREENS_CH_SEND_TYPE_ALL => "class EEUIECEChangeSendMessageType(0)",
        EE_SCREENS_CH_SEND_TYPE_ALLIES => "class EEUIECEChangeSendMessageType(1)",
        EE_SCREENS_CH_SEND_TYPE_ENEMIES => "class EEUIECEChangeSendMessageType(2)",
        EE_SCREENS_CH_SEND_TYPE_CUSTOM => "class EEUIECEChangeSendMessageType(3)",
        EE_SCREENS_CH_ESCAPE => "class EEUIECEEscape",
        EE_SCREENS_CH_NEXT_TYPE => "class EEUIECEChangeUserChatType(0)",
        EE_SCREENS_CH_PREVIOUS_TYPE => "class EEUIECEChangeUserChatType(1)",
        EE_SCREENS_CH_CLOSE => "class EEUIECECloseChat",
        EE_SCREENS_CH_OPEN => "class EEUIECEOpenChat",
        EE_SCREENS_CH_CANCEL => "class EEUIECECancel",
        EE_SCREENS_CL_OPEN => "class EEUIECLEOpenChatLog",
        EE_SCREENS_CL_CLOSE => "class EEUIECLECloseChatLog",
        EE_SCREENS_CL_MOUSE_PRESSED => "class EEUIECLEMousePressed",
        other => panic!("no name for {other:#x}"),
    }
}

/// The driver's world.
#[derive(Default)]
struct World {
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
    stored: Vec<(String, u32, u32)>,
    posted: VecDeque<u32>,
    lines: u32,
    align: u32,
}

impl World {
    fn line(&mut self, text: String) {
        self.out.extend(text.split('\n').map(str::to_string));
    }
    fn keep(&mut self, what: String, form: u32, event: u32) {
        if let Some(i) = self.stored.iter().position(|s| s.0 == what && s.1 == form) {
            self.stored.remove(i);
        }
        self.stored.push((what, form, event));
    }
}

const RADIO_ORDER: [u32; 4] = [3, 2, 4, 5]; // all, ally, enemy, custom (the driver's kRadios)

impl ChatHost for World {
    fn call(&mut self, op: crate::menu::chat::ChatOp, _sim_world: &mut ee_sim::World) -> u32 {
        match op {
            ChatOp::Recipient(a) => self.line(format!("  local 161 255 {a}")),
            ChatOp::BindSend(a) => {
                self.line(format!("  trigger 1 1009 {}", event_name(a)));
                self.keep("trigger 1 1009".into(), 18, a);
                self.line(format!("  hotkeyobject 18 28 0 0 0 {} 0", event_name(a)));
                self.keep("hotkey 28 object".into(), 18, a);
            }
            ChatOp::Hotkey(a, b, c) => {
                self.line(format!("  hotkey 18 {a} {b} 32767 32767 {} null null null 0 0", event_name(c)));
                self.keep(format!("hotkey {a} {b}"), 18, c);
            }
            ChatOp::HasPlayer => return self.player as u32,
            ChatOp::Observer => return self.observer as u32,
            ChatOp::PlayerType => return self.chat_type,
            ChatOp::Check(a) => {
                self.line(format!("  check {a}"));
                for r in RADIO_ORDER {
                    self.radios[r as usize] = r == a;
                }
            }
            ChatOp::Checked(a) => return self.radios[a as usize] as u32,
            ChatOp::Display(a, b) => self.line(format!("  mode {a} {b}")),
            ChatOp::Focus(a) => self.line(format!("  tabbedto {a}")),
            ChatOp::OnTrigger(a, b, c) => {
                self.line(format!("  trigger {a} {b} {}", event_name(c)));
                self.keep(format!("trigger {a} {b}"), 18, c);
            }
            ChatOp::BindFocus(a) => {
                self.line(format!("  keyboardevent 18 {}", event_name(a)));
                self.keep("keyboard".into(), 18, a);
            }
            ChatOp::ClearHotkeys => {
                self.line("  removehotkeys 18".into());
                self.stored.retain(|s| !(s.0.starts_with("hotkey") && s.1 == 18));
            }
            ChatOp::MouseInside => {
                self.line(format!("  contains -> {}", self.inside as i32));
                return self.inside as u32;
            }
            ChatOp::CloseInput => {
                self.line(format!("  closeform 11 -> {}", self.close));
                return self.close as u32;
            }
            ChatOp::Cheats => return self.cheats as u32,
            ChatOp::KeyboardCaptured => return self.captured as u32,
            ChatOp::TabStop(a) => self.line(format!("  tabstop 18 {a}")),
            ChatOp::Pause => self.line("  worldpause".into()),
            ChatOp::StartLog => {
                self.line("  deletearray 401".into());
                self.lines = 0;
                self.align = 0;
            }
            ChatOp::LogCount => return self.entries.len() as u32,
            ChatOp::CenterLog => self.align = 1,
            ChatOp::ScrollToEnd => self.line(format!("  startline {}", self.lines as i64 - 1)),
            ChatOp::Unpause => self.line("  worldunpause".into()),
            ChatOp::Pop => self.line("  pop".into()),
            ChatOp::Post(a) => {
                self.line(format!("  postevent {} 999", event_name(a)));
                self.posted.push_back(a);
            }
        }
        0
    }
    fn text(&mut self, which: crate::menu::chat::ChatText, _sim_world: &mut ee_sim::World) -> Vec<u8> {
        match which {
            ChatText::Input => self.edit.clone(),
            ChatText::Sender(arg) => self.entries[arg as usize].0.clone(),
            ChatText::Message(arg) => self.entries[arg as usize].1.clone(),
            ChatText::Player => self.name.clone(),
        }
    }
    fn put_text(&mut self, which: crate::menu::chat::ChatOutput, text: &[u8], _sim_world: &mut ee_sim::World) {
        let t = String::from_utf8_lossy(text).into_owned();
        match which {
            ChatOutput::Cheat => {
                self.line(format!("  parsecheat '{t}'"));
                if self.code.0 != 0 {
                    self.line(format!("  local 133 255 {} {}", self.code.0, self.code.1));
                }
            }
            ChatOutput::Chat => self.line(format!("  local 125 255 '{t}'")),
            ChatOutput::Log => {
                self.line(format!("  append 401 '{t}' align {}", self.align));
                self.lines += 1;
            }
        }
    }
    fn string(&mut self, id: u32, _sim_world: &mut ee_sim::World) -> Vec<u8> {
        format!("S{id}").into_bytes()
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

fn read_state(w: &mut World, line: &str) {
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
    let mut w = World::default();
    let mut kinds = std::collections::BTreeSet::new();
    for (n, case) in cases.iter().enumerate() {
        // (case 0 first makes the log's form manager: the driver's state line asks for it)
        let s = case.iter().position(|l| l.starts_with("  state")).unwrap();
        read_state(&mut w, case[s]);
        let action_line = case[s + 1];
        let action = words(action_line);
        w.out.clear();
        let event = match action[0].as_str() {
            "open" => Some(EE_SCREENS_CH_OPEN),
            "close" => Some(EE_SCREENS_CH_CLOSE),
            "cancel" => Some(EE_SCREENS_CH_CANCEL),
            "logopen" => Some(EE_SCREENS_CL_OPEN),
            "logpressed" => Some(EE_SCREENS_CL_MOUSE_PRESSED),
            "entries" => None,
            "posted" => Some(w.posted.pop_front().unwrap()),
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
            kinds.insert(e);
            if action[0] != "fire" {
                assert_eq!(event_name(e), action[1..].join(" "), "case {n}");
            }
            let result = dispatch(&mut w, e, sim_world).unwrap();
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

#[test]
fn playtest_note_is_flushed_locally_and_never_sent_as_chat_or_cheat() {
    use ee_sim::units::physics_save::EeUnitsPhysicsSaved;
    let mut world = ee_sim::World::new();
    world.install_legacy_physics(EeUnitsPhysicsSaved { mGameTime: 12345, ..Default::default() });
    let path = std::env::temp_dir().join(format!("ee-local-note-{}.log", std::process::id()));
    crate::game_log::start(&world.shared.log, std::fs::File::create_new(&path).unwrap());
    let mut host =
        World { edit: "/note p2 raid → mills\ncheck".as_bytes().to_vec(), cheats: true, ..Default::default() };
    dispatch(&mut host, EE_SCREENS_CH_SEND, &mut world);
    world.shared.log.sync();
    let line = std::fs::read_to_string(&path).unwrap();
    world.shared.log.close();
    std::fs::remove_file(path).unwrap();
    let newline = if cfg!(windows) { "\r\n" } else { "\n" };
    assert_eq!(line, format!("EE-GAME 12345 p0 note text=p2 raid → mills check{newline}"));
    assert!(host.out.iter().all(|s| !s.contains("raid")));
    host.edit = b"normal chat".to_vec();
    dispatch(&mut host, EE_SCREENS_CH_SEND, &mut world);
    assert!(host.out.iter().any(|s| s.contains("local 125 255 'normal chat'")));
}
