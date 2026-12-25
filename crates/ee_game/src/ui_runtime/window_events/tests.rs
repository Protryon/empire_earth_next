//! The recorded window events (`E` lines of `golden_ui_thread.txt`) and the original's key and text handling, which
//! the recording still holds. Iced has taken that over, so it lives only here.

use super::*;

const GOLDEN: &str = include_str!("../golden_ui_thread.txt");

/// The recorded calls' numbers.
#[derive(Clone, Copy, Debug, PartialEq)]
enum Op {
    Has = 1,
    LobbyShown = 2,
    LobbyOpen = 3,
    LobbyShutdown = 4,
    PostQuit = 5,
    MusicVolume = 6,
    SetMusicVolume = 7,
    MasterVolume = 8,
    SetMasterVolume = 9,
    Mute = 10,
    Keyboard = 11,
    Mouse = 12,
    CenterMouse = 13,
    MuteInBackground = 17,
    Quitting = 18,
    FullScreen = 19,
    Minimize = 20,
    /// `gUIManager->UpdateTranslatedKey(a, 1)` (a: one character's bytes, zero-padded to 8).
    TranslatedKey = 25,
    /// (not the original's, whose pointer was its own alone)
    PlaceMouse = 26,
}

/// The globals [`Op::Has`] asks for.
const INTERFACE: i64 = 0;
const MANAGER: i64 = 1;
const CONDUCTOR: i64 = 2;
const SOUND: i64 = 3;
const KEYBOARD: i64 = 4;
const MOUSE: i64 = 5;
const WINDOW_AND_MOUSE: i64 = 6;
const WINDOW: i64 = 8;

/// A host that answers the numbered calls.
trait Trace {
    fn op(&mut self, op: Op, a: i64) -> i64;
}

/// The typed calls turned back into the numbers. `shown` is the lobby's last answer.
struct Numbered<'a, T: Trace> {
    trace: &'a mut T,
    shown: bool,
}

impl<T: Trace> Numbered<'_, T> {
    fn o(&mut self, op: Op) -> i64 {
        self.trace.op(op, 0)
    }
    fn has(&mut self, global: i64) -> bool {
        self.trace.op(Op::Has, global) != 0
    }
}

impl<T: Trace> WindowHost for Numbered<'_, T> {
    fn lobby_shown(&mut self) -> bool {
        self.shown = self.o(Op::LobbyShown) != 0;
        self.shown
    }
    fn lobby_open(&mut self) -> bool {
        self.o(Op::LobbyOpen) != 0
    }
    fn shut_lobby_down(&mut self) {
        self.o(Op::LobbyShutdown);
    }
    fn has_interface(&mut self) -> bool {
        self.has(INTERFACE)
    }
    fn quitting(&mut self) -> bool {
        self.o(Op::Quitting) != 0
    }
    fn post_quit(&mut self) {
        self.o(Op::PostQuit);
    }
    fn others_play(&mut self) -> bool {
        false
    }
    fn post_goodbye(&mut self) {
        unreachable!("nobody else plays")
    }
    fn has_conductor(&mut self) -> bool {
        self.has(CONDUCTOR)
    }
    fn music_volume(&mut self) -> f32 {
        f32::from_bits(self.o(Op::MusicVolume) as u32)
    }
    fn set_music_volume(&mut self, volume: f32) {
        self.trace.op(Op::SetMusicVolume, volume.to_bits().into());
    }
    fn has_sound(&mut self) -> bool {
        self.has(SOUND)
    }
    fn master_volume(&mut self) -> f32 {
        f32::from_bits(self.o(Op::MasterVolume) as u32)
    }
    fn set_master_volume(&mut self, volume: f32) {
        self.trace.op(Op::SetMasterVolume, volume.to_bits().into());
    }
    fn set_muted(&mut self, muted: bool) {
        self.trace.op(Op::Mute, muted.into());
    }
    fn mutes_in_background(&mut self) -> bool {
        self.o(Op::MuteInBackground) != 0
    }
    fn has_keyboard(&mut self) -> bool {
        self.has(KEYBOARD)
    }
    fn resume_keyboard(&mut self) {
        self.trace.op(Op::Keyboard, 1);
    }
    fn suspend_keyboard(&mut self) {
        self.trace.op(Op::Keyboard, 0);
    }
    fn has_mouse(&mut self) -> bool {
        self.has(MOUSE)
    }
    fn resume_mouse(&mut self) {
        self.trace.op(Op::Mouse, 1);
    }
    fn suspend_mouse(&mut self) {
        self.trace.op(Op::Mouse, 0);
    }
    fn has_window(&mut self) -> bool {
        self.has(WINDOW)
    }
    fn has_window_and_mouse(&mut self) -> bool {
        self.has(WINDOW_AND_MOUSE)
    }
    fn place_mouse(&mut self, at: [i32; 2]) -> bool {
        self.trace.op(Op::PlaceMouse, i64::from(at[0]) << 32 | i64::from(at[1])) != 0
    }
    fn center_mouse(&mut self) {
        self.o(Op::CenterMouse);
    }
    fn full_screen(&mut self) -> bool {
        self.o(Op::FullScreen) != 0
    }
    fn minimize(&mut self) {
        self.o(Op::Minimize);
    }
}

// the recorded events' kinds (platform/PlatWindow.h's PlatInputEventType)
const QUIT: u32 = 1;
const KEY_DOWN: u32 = 9;
const KEY_UP: u32 = 10;
const TEXT: u32 = 11;
const TEXT_EDITING: u32 = 12;

/// An event as the recording holds it.
struct Recorded<'a> {
    kind: u32,
    virtual_key: u32,
    text: &'a [u8],
}

impl Recorded<'_> {
    /// The event of today. The keys, the text and the pointer's kinds do nothing past the first event's set-up, so
    /// one of them stands for all.
    fn event(&self) -> Event {
        match self.kind {
            // (the quit event, which the window no longer has, did what closing does)
            QUIT | 2 => Event::Close,
            3 => Event::Resized { width: 640, height: 480 },
            4 => Event::FocusGained { pointer: None },
            5 => Event::FocusLost,
            6 => Event::Minimized,
            7 => Event::Restored,
            _ => Event::Text(String::new()),
        }
    }
}

/// The platform decoder's length of a character: one byte for malformed or truncated text.
fn utf8_length(text: &[u8]) -> usize {
    if text.is_empty() {
        0
    } else {
        ee_base::plat_core::utf8::decode(text).1
    }
}

/// The original's statics for the keys: Control and AltGr held, an input method's composition open.
#[derive(Default)]
struct Keys {
    composing: bool,
    control_down: bool,
    alt_down: bool,
}

impl Keys {
    fn handle(&mut self, h: &mut Numbered<impl Trace>, event: &Recorded) {
        // VK_CONTROL, VK_LCONTROL, VK_RCONTROL; VK_MENU, VK_RMENU (AltGr is Control and Alt)
        let control = matches!(event.virtual_key, 0x11 | 0xa2 | 0xa3);
        let alt = matches!(event.virtual_key, 0x12 | 0xa5);
        match event.kind {
            KEY_DOWN => {
                self.control_down |= control;
                self.alt_down |= alt;
            }
            KEY_UP => {
                self.control_down &= !control;
                self.alt_down &= !alt;
            }
            TEXT_EDITING => {
                if h.has(INTERFACE) && h.has(MANAGER) {
                    self.composing = !event.text.is_empty();
                }
            }
            TEXT => {
                if self.composing && h.has(INTERFACE) && h.has(MANAGER) {
                    self.composing = false;
                } else if !self.control_down || self.alt_down {
                    let mut rest = event.text;
                    while !rest.is_empty() {
                        // WM_CHAR's wParam: one character's bytes
                        let (character, tail) = rest.split_at(utf8_length(rest).min(rest.len()));
                        let mut key = [0u8; 8];
                        let n = character.len().min(8);
                        key[..n].copy_from_slice(&character[..n]);
                        if !matches!(key[0], b'\t' | 0x1b | 8 | b'\r') {
                            h.trace.op(Op::TranslatedKey, i64::from_le_bytes(key));
                        }
                        rest = tail;
                    }
                }
            }
            _ => {}
        }
    }
}

/// The event through the handler of today, then its key and text part.
fn handle(trace: &mut impl Trace, state: &WindowState, keys: &mut Keys, event: &Recorded) {
    let mut h = Numbered { trace, shown: false };
    handle_event(&mut h, state, &event.event());
    if !h.shown {
        keys.handle(&mut h, event);
    }
}

/// One line's recorded calls: `(op, a, b, c)` in order, answered with the fifth number.
struct Replay {
    ops: Vec<[i64; 5]>,
    at: usize,
    line: usize,
}

impl Trace for Replay {
    fn op(&mut self, op: Op, a: i64) -> i64 {
        let want = self.ops.get(self.at).unwrap_or_else(|| panic!("line {}: extra {op:?}", self.line));
        assert_eq!([op as i64, a, 0, 0], want[..4], "line {}: call {}", self.line, self.at);
        self.at += 1;
        want[4]
    }
}

fn unhex(s: &str) -> Vec<u8> {
    if s == "-" {
        return Vec::new();
    }
    (0..s.len()).step_by(2).map(|i| u8::from_str_radix(&s[i..i + 2], 16).unwrap()).collect()
}

/// The recorded calls without the retired ones: the input method's window (21 to 24, iced's), and the pointer thread's
/// (docs/progress/renderer-simplification-plan.md R4), which are its question (`Has` 7), its show or hide post (14) and
/// the hide's wait (15, and each sleep, 16, after it).
fn still_asked(recorded: Vec<[i64; 5]>) -> Vec<[i64; 5]> {
    let mut waiting = false;
    recorded
        .into_iter()
        .filter(|op| {
            let pointer = matches!(op[..2], [1, 7]) || op[0] == 14 || op[0] == 15 || (op[0] == 16 && waiting);
            waiting = op[0] == 15 || (op[0] == 16 && waiting);
            !pointer && !(21..=24).contains(&op[0])
        })
        .collect()
}

/// `build/sc22/ui/driver.cpp 1 3000 golden`: the window events, one sequence (the statics carry over), whose calls the
/// driver checked against the original's.
#[test]
fn golden_window_events() {
    let (state, mut keys) = (WindowState::default(), Keys::default());
    let mut events = 0;
    for (k, line) in GOLDEN.lines().enumerate().filter(|(_, line)| line.starts_with("E ")) {
        let mut parts = line.split('|');
        let head: Vec<&str> = parts.next().unwrap().split(' ').collect();
        let recorded = parts
            .map(|call| {
                let v: Vec<i64> = call.split(' ').map(|x| x.parse().unwrap()).collect();
                v.try_into().unwrap()
            })
            .collect();
        let text = unhex(head[5]);
        let event = Recorded { kind: head[1].parse().unwrap(), virtual_key: head[2].parse().unwrap(), text: &text };
        let mut ops = still_asked(recorded);
        // The original centred the pointer when the focus went. It stays where it is now: these are the last calls.
        if let (Event::FocusLost, Some(at)) =
            (event.event(), ops.iter().position(|op| op[..2] == [1, WINDOW_AND_MOUSE]))
        {
            let centred = ops.split_off(at);
            assert_eq!(centred.len(), 1 + usize::from(centred[0][4] != 0), "line {}", k + 1);
            assert!(centred.get(1).is_none_or(|op| op[0] == Op::CenterMouse as i64), "line {}", k + 1);
        }
        let mut h = Replay { ops, at: 0, line: k + 1 };
        handle(&mut h, &state, &mut keys, &event);
        assert_eq!(h.at, h.ops.len(), "line {}: calls missing", k + 1);
        events += 1;
    }
    assert!(events >= 2000);
}

/// Every call; answers from the queue, then 0.
#[derive(Default)]
struct Log(Vec<Op>, std::collections::VecDeque<i64>);

impl Trace for Log {
    fn op(&mut self, op: Op, _: i64) -> i64 {
        self.0.push(op);
        self.1.pop_front().unwrap_or(0)
    }
}

impl Log {
    fn keys(&self) -> usize {
        self.0.iter().filter(|op| **op == Op::TranslatedKey).count()
    }
}

/// The game's window with a pointer of its own.
#[derive(Default)]
struct Pointer {
    at: [i32; 2],
    asked: Vec<Op>,
}

impl Trace for Pointer {
    fn op(&mut self, op: Op, a: i64) -> i64 {
        self.asked.push(op);
        match op {
            Op::PlaceMouse => {
                let at = [(a >> 32) as i32, a as i32];
                let inside = (0..800).contains(&at[0]) && (0..600).contains(&at[1]);
                if inside {
                    self.at = at;
                }
                inside.into()
            }
            Op::CenterMouse => {
                self.at = [400, 300];
                0
            }
            Op::Has => 1,
            _ => 0,
        }
    }
}

#[test]
fn the_focus_brings_the_pointer_back_to_the_systems_place() {
    let state = WindowState::default();
    let mut game = Pointer { at: [700, 20], ..Default::default() };
    let mut run = |event: Event| {
        handle_event(&mut Numbered { trace: &mut game, shown: false }, &state, &event);
        (game.at, game.asked.drain(..).filter(|op| matches!(op, Op::CenterMouse | Op::PlaceMouse)).count())
    };
    assert_eq!(run(Event::FocusLost), ([700, 20], 0), "it stays when the focus goes");
    assert_eq!(run(Event::FocusGained { pointer: Some([31, 45]) }), ([31, 45], 1));
    assert_eq!(run(Event::PointerPlaced([32, 46])), ([32, 46], 1));
    assert_eq!(run(Event::PointerPlaced([-3, 46])), ([32, 46], 1), "outside the window");
    run(Event::FocusLost);
    assert_eq!(run(Event::FocusGained { pointer: None }), ([400, 300], 1), "the middle when nobody knows");
    assert_eq!(run(Event::FocusGained { pointer: Some([900, 5]) }), ([400, 300], 2), "the middle for one outside");
}

#[test]
fn control_without_alt_swallows_typed_text() {
    let (state, mut keys) = (WindowState::default(), Keys::default());
    let mut run = |kind, virtual_key| {
        let mut log = Log::default();
        handle(&mut log, &state, &mut keys, &Recorded { kind, virtual_key, text: b"ab" });
        log
    };
    run(KEY_DOWN, 0xa2);
    assert_eq!(run(TEXT, 0).keys(), 0);
    // AltGr (Control + right Alt) types
    run(KEY_DOWN, 0xa5);
    assert_eq!(run(TEXT, 0).keys(), 2);
    // the volumes are read once, at the first event
    assert!(!run(KEY_UP, 0x11).0.contains(&Op::MasterVolume));
}

#[test]
fn ime_commit_is_not_replayed_as_shortcuts_and_following_typing_still_works() {
    let (state, mut keys) = (WindowState::default(), Keys::default());
    state.started.store(true, Relaxed);
    // Each event sees a hidden lobby. Preedit and commit also see a live UI and manager.
    let mut log = Log(Vec::new(), [0, 1, 1, 0, 1, 1, 0].into());
    let event = |kind, text| Recorded { kind, virtual_key: 0, text };
    handle(&mut log, &state, &mut keys, &event(TEXT_EDITING, b"a"));
    assert!(keys.composing);
    handle(&mut log, &state, &mut keys, &event(TEXT, "あ".as_bytes()));
    assert!(!keys.composing);
    assert_eq!(log.keys(), 0);
    handle(&mut log, &state, &mut keys, &event(TEXT, "é".as_bytes()));
    assert_eq!(log.keys(), 1);
    assert_eq!(utf8_length(&[0xe2, 0x82]), 1);
    assert_eq!(utf8_length(&[]), 0);
}
