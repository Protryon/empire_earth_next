//! TEST ONLY: the SGVW trace (object storage plan, lane S): every value the screens and the scenario editor read
//! from the game's objects, with its arguments, in the order they are read. It is the gate for moving the screens'
//! game reads (the read view's C++ fills, `game_view.rs`; the world reads of `EEScreens.cpp`; the editor's unit and
//! player tab hosts, `EESEUnit.cpp` and `EESERBUnitTypes.cpp`) onto the world's typed views: the trace is recorded
//! where the Rust asks, before the answer is made, so the same lines must come out whichever side answers.
//!
//! On when `EE_SGVW` names a file (it is replaced). One line per read:
//!
//! - `V <name> <arg> -> <answer>`: a value of `game_view.rs` ([`value`]);
//! - `T <name> <arg> -> "<text>"`: a text of it ([`text`]; bytes outside printable ASCII as `\xNN`);
//! - `C <name> <arg> -> <answer>`: a world query recorded by its controller;
//! - `HK <aircraft> <records>`, `DP <index> <record>`, `PH <record>`, `PR <index> <record>`: the hot keys' unit
//!   snapshot, the diplomacy form's player, the post-game summary's history and record (their record fills);
//! - `E <op> <i> <f> -> <i> <f> <answer>`: what an editor tab asks of the world (`EditorOp`): its integers and floats before and after, and its answer.
//!
//! Each line ends `|L<r><w> t<n>`: the world lock's read and write holds by the reading thread when the read began
//! (`sim_world::held_depths`), and the thread's number (1 for the first thread that read, and so on). A line equal to the
//! one before it is not repeated: `R <n>` counts its repeats, written before the next different line.

use std::fmt::Write as _;

#[cfg(not(test))]
use crate::editor::editor_players::Rule;

/// What the editor's Players and Units tabs ask of the world, by its number in the trace.
#[cfg(not(test))]
#[derive(Clone, Copy, Debug)]
pub(crate) enum EditorOp {
    /// The rules' unit limit.
    UnitLimitRules = 30,
    NumPlayers = 31,
    PlayerExists = 32,
    MaxPlayers = 33,
    IsComputer = 35,
    /// The tech types sorted from the tech tree, and the two lists filled for a filter and a player.
    TechTypes = 36,
    FillTechs = 37,
    /// One of a player's values ([`TracedPlayer`]) read, or set and read back.
    PlayerGet = 39,
    PlayerSet = 40,
    CivSelect = 42,
    CivApply = 43,
    NameToEdit = 45,
    NameFromEdit = 46,
    DiplomacyName = 47,
    EpochRange = 48,
    ApplyColor = 49,
    Enemy = 50,
    SetStance = 51,
    /// One of the world's values ([`TracedWorld`]) read or set.
    WorldGet = 52,
    WorldSet = 53,
    /// A tech tree's reload posted to the load thread.
    LoadThread = 54,
    GateHighlights = 314,
    ShowUnit = 324,
    PlaceInfo = 334,
    StartBuild = 335,
    PostGhost = 336,
    SelectedCount = 338,
    CargoCount = 339,
    CargoAdd = 340,
    ListAdd = 343,
    ClassCount = 344,
    Class = 345,
    Pick = 348,
    HoldGate = 349,
    DeleteSelection = 355,
}

/// A player's values in the trace.
#[cfg(not(test))]
#[derive(Clone, Copy, Debug)]
pub(crate) enum TracedPlayer {
    Cap = 1,
    CurrentEpoch = 2,
    EndEpoch = 3,
    SharedLos = 5,
    OptionsColor = 6,
    OptionsCpu = 7,
    Ai = 8,
    Citizens = 9,
    Id = 10,
    OptionsEngine = 11,
}

/// The world's values in the trace, then the game options' copies.
#[cfg(not(test))]
#[derive(Clone, Copy, Debug)]
pub(crate) enum TracedWorld {
    Population,
    Wonders,
    Rule(Rule),
    OptionUnitLimit,
    OptionWonders,
    OptionRule(Rule),
}

#[cfg(not(test))]
impl TracedWorld {
    pub(crate) fn number(self) -> i32 {
        match self {
            Self::Population => 1,
            Self::Wonders => 2,
            Self::Rule(rule) => 3 + rule as i32,
            Self::OptionUnitLimit => 8,
            Self::OptionWonders => 9,
            Self::OptionRule(rule) => 10 + rule as i32,
        }
    }
}

/// A text as the trace writes it: printable ASCII as is (but `\` and `"`), the rest as `\xNN`.
pub(crate) fn quote(text: &[u8]) -> String {
    let mut s = String::with_capacity(text.len() + 2);
    s.push('"');
    for &c in text {
        if (0x20..0x7f).contains(&c) && c != b'\\' && c != b'"' {
            s.push(c as char);
        } else {
            let _ = write!(s, "\\x{c:02x}");
        }
    }
    s.push('"');
    s
}

/// A value the trace writes: a flag as 0 or 1, a number, a float's bits.
pub(crate) trait TraceValue {
    fn traced(&self) -> String;
}
impl TraceValue for bool {
    fn traced(&self) -> String {
        u32::from(*self).to_string()
    }
}
impl TraceValue for u32 {
    fn traced(&self) -> String {
        self.to_string()
    }
}
impl TraceValue for crate::hud::main_form::HotKeyMode {
    fn traced(&self) -> String {
        (*self as u32).to_string()
    }
}
/// A call that answers nothing: 0 on the trace, as the original's calls gave for success.
impl TraceValue for () {
    fn traced(&self) -> String {
        "0".to_string()
    }
}
impl TraceValue for i32 {
    fn traced(&self) -> String {
        self.cast_unsigned().to_string()
    }
}
impl TraceValue for f32 {
    fn traced(&self) -> String {
        self.to_bits().to_string()
    }
}

/// The value `read` gives, on the trace as `name` of `arg`.
pub(crate) fn value<T: TraceValue>(name: &str, arg: u32, read: impl FnOnce() -> T) -> T {
    let begun = begin();
    let value = read();
    if let Some(at) = begun {
        record(at, &format!("V {name} {arg} -> {}", value.traced()));
    }
    value
}

/// The text `read` gives, on the trace as `name` of `arg`.
pub(crate) fn text(name: &str, arg: u32, read: impl FnOnce() -> Vec<u8>) -> Vec<u8> {
    let begun = begin();
    let text = read();
    if let Some(at) = begun {
        record(at, &format!("T {name} {arg} -> {}", quote(&text)));
    }
    text
}

/// The lines so far and the repeat count of the last one.
#[derive(Default)]
pub(crate) struct Lines {
    last: String,
    repeats: u32,
}

impl Lines {
    /// What to write for `line`: nothing for a repeat of the last line, else the last line's repeats (`R <n>`)
    /// and `line`.
    pub(crate) fn push(&mut self, line: &str) -> String {
        if line == self.last {
            self.repeats += 1;
            return String::new();
        }
        let mut out = String::new();
        if self.repeats > 0 {
            let _ = writeln!(out, "R {}", self.repeats);
        }
        out.push_str(line);
        out.push('\n');
        self.last = line.to_owned();
        self.repeats = 0;
        out
    }
}

/// A read's line: its body and where it began (the world lock's holds, the thread).
pub(crate) fn line(body: &str, held: (i32, i32), thread: u32) -> String {
    format!("{body} |L{}{} t{thread}", held.0, held.1)
}

/// An editor op's line (`E`): the op, its integers and floats before and after, its answer.
pub(crate) fn editor_line(
    op: u32,
    before: (&[i32; 4], &[f32; 4]),
    after: (&[i32; 4], &[f32; 4]),
    answer: i32,
) -> String {
    let bits = |f: &[f32; 4]| f.map(f32::to_bits);
    format!("E {op} {:?} {:x?} -> {:?} {:x?} {answer}", before.0, bits(before.1), after.0, bits(after.1))
}

pub(crate) use game::*;

/// The trace in the game: the file, the world lock, the thread numbers.
mod game {
    use std::io::Write as _;
    use std::sync::atomic::{AtomicU32, Ordering::Relaxed};
    use std::sync::{Mutex, OnceLock};

    use super::Lines;

    struct Sink {
        file: std::fs::File,
        lines: Lines,
    }

    /// The trace's file, off unless `EE_SGVW` asks for it. Its lock stays: it keeps whole lines of several threads apart.
    static SINK: OnceLock<Option<Mutex<Sink>>> = OnceLock::new();
    static THREADS: AtomicU32 = AtomicU32::new(0);

    thread_local! {
        static THREAD: u32 = THREADS.fetch_add(1, Relaxed) + 1;
    }

    fn sink() -> Option<&'static Mutex<Sink>> {
        SINK.get_or_init(|| {
            let path = std::env::var_os("EE_SGVW")?;
            let file = std::fs::File::create(path).ok()?;
            Some(Mutex::new(Sink { file, lines: Lines::default() }))
        })
        .as_ref()
    }

    /// Where a read began, when the trace is on: the world lock's holds by this thread and its number.
    #[derive(Clone, Copy)]
    pub(crate) struct Begun((i32, i32), u32);

    /// A read begins: `None` when the trace is off.
    pub(crate) fn begin() -> Option<Begun> {
        sink()?;
        let held = if crate::sim_world::is_lock_ready() { crate::sim_world::held_depths() } else { (0, 0) };
        Some(Begun(held, THREAD.with(|t| *t)))
    }

    /// The read begun at `b` with its line's body.
    pub(crate) fn record(b: Begun, body: &str) {
        let Some(sink) = sink() else { return };
        let line = super::line(body, b.0, b.1);
        let mut s = sink.lock().unwrap_or_else(|e| e.into_inner());
        let out = s.lines.push(&line);
        if !out.is_empty() {
            let _ = s.file.write_all(out.as_bytes());
        }
    }

    /// What an editor tab asks of the world, through `call`.
    #[cfg(not(test))]
    pub(crate) fn editor(
        op: super::EditorOp,
        i: &mut [i32; 4],
        f: &mut [f32; 4],
        call: impl FnOnce(&mut [i32; 4], &mut [f32; 4]) -> i32,
    ) -> i32 {
        let begun = begin();
        let before = (*i, *f);
        let r = call(i, f);
        if let Some(b) = begun {
            record(b, &super::editor_line(op as u32, (&before.0, &before.1), (i, f), r));
        }
        r
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn quotes_bytes() {
        assert_eq!(quote(b"Ab 1"), "\"Ab 1\"");
        assert_eq!(quote(b"a\\b\"c"), "\"a\\x5cb\\x22c\"");
        assert_eq!(quote("é\n".as_bytes()), "\"\\xc3\\xa9\\x0a\"");
        assert_eq!(quote(b""), "\"\"");
    }

    #[test]
    fn repeats_are_counted() {
        let mut l = Lines::default();
        assert_eq!(l.push("a"), "a\n");
        assert_eq!(l.push("a"), "");
        assert_eq!(l.push("a"), "");
        assert_eq!(l.push("b"), "R 2\nb\n");
        assert_eq!(l.push("a"), "a\n");
        assert_eq!(l.push("b"), "b\n");
    }

    #[test]
    fn formats_lines() {
        assert_eq!(line("V players 3 -> 4", (1, 0), 2), "V players 3 -> 4 |L10 t2");
        assert_eq!(
            [true.traced(), 7u32.traced(), (-1i32).traced(), 1f32.traced()],
            ["1", "7", "4294967295", "1065353216"]
        );
        assert_eq!(
            editor_line(39, (&[1, 2, 0, 0], &[0.0, 1.0, 0.0, 0.0]), (&[1, 2, 7, 0], &[0.5, 1.0, 0.0, 0.0]), 7),
            "E 39 [1, 2, 0, 0] [0, 3f800000, 0, 0] -> [1, 2, 7, 0] [3f000000, 3f800000, 0, 0] 7"
        );
    }
}
