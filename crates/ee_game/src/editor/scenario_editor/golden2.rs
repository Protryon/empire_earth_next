//! The editor form's and its tabs' events against the real C++: a scratch driver (`build/sc14/se2_driver.cpp`) ran
//! the unmodified event bodies (extracted verbatim from their units by `build/sc14/make_g2_old.py`) on a fake editor
//! form, each case drawing the event, its control id, the elevation sliders' values, the manager's editor flag, the
//! file's open result, an edit box's lines for the "///" expansion (digits, commas, other characters, numbers past
//! `i32::MAX`, a two-byte character), and now and then the exit question's yes or no; every call out was printed
//! (the tabs', the camera's turns' matrices, the files', the controls' display modes, the labels' and edit box's
//! texts, the posted actions and load screens, the question). The driver relinked over the new unit (`EEScreenEvent`s
//! over this module and `ee_screenscpp_se`, `_text`, `_set_text`) printed the same on seeds 1-4 (3,000 cases each).
//! Its host log is `golden_scenario_editor2.txt` (seed 1): per case `case N code open-answer`, then the host calls
//! `op a b answer`, the texts `t which arg hex` and the edit box's text set `p hex` (`-` for an empty text).

use super::captured::*;
use super::*;

const GOLDEN: &str = include_str!("../golden_scenario_editor2.txt");

enum Call {
    Op([u32; 4]),
    Text(LookupText, Vec<u8>),
    Put(Vec<u8>),
}

fn hex(s: &str) -> Vec<u8> {
    if s == "-" {
        return Vec::new();
    }
    (0..s.len()).step_by(2).map(|i| u8::from_str_radix(&s[i..i + 2], 16).unwrap()).collect()
}

struct Replay<'a> {
    calls: std::slice::Iter<'a, Call>,
    case: &'a str,
}

impl NumberedLog for Replay<'_> {
    fn call(&mut self, op: Op, a: u32, b: u32) -> u32 {
        match self.calls.next() {
            Some(Call::Op(want)) => {
                assert_eq!([op as u32, a, b], want[..3], "{}", self.case);
                want[3]
            }
            _ => panic!("{}: call {op:?} {a} {b} not in the log here", self.case),
        }
    }
    fn text(&mut self, text: LookupText) -> Vec<u8> {
        match self.calls.next() {
            Some(Call::Text(want, answer)) => {
                assert_eq!(text, *want, "{}", self.case);
                answer.clone()
            }
            _ => panic!("{}: text {text:?} not in the log here", self.case),
        }
    }
    fn set_edit_text(&mut self, text: &[u8]) {
        match self.calls.next() {
            Some(Call::Put(want)) => assert_eq!(text, &want[..], "{}", self.case),
            _ => panic!("{}: a text set not in the log here", self.case),
        }
    }
}

fn blocks() -> Vec<(&'static str, Vec<Call>)> {
    let mut out: Vec<(&'static str, Vec<Call>)> = Vec::new();
    for line in GOLDEN.lines() {
        if let Some(rest) = line.strip_prefix(" t ") {
            let w: Vec<&str> = rest.split(' ').collect();
            let arg = w[1].parse().unwrap();
            let text = if w[0] == "0" { LookupText::Line(arg) } else { LookupText::String(arg) };
            out.last_mut().unwrap().1.push(Call::Text(text, hex(w[2])));
        } else if let Some(rest) = line.strip_prefix(" p ") {
            out.last_mut().unwrap().1.push(Call::Put(hex(rest)));
        } else if let Some(call) = line.strip_prefix(' ') {
            let v: Vec<u32> = call.split(' ').map(|x| x.parse().unwrap()).collect();
            out.last_mut().unwrap().1.push(Call::Op([v[0], v[1], v[2], v[3]]));
        } else {
            out.push((line, Vec::new()));
        }
    }
    out
}

#[test]
fn replays_the_golden() {
    let sim_world = &mut ee_sim::World::new();
    let blocks = blocks();
    let mut seen = std::collections::BTreeMap::new();
    let mut sets = 0;
    for (header, expected) in &blocks {
        let words: Vec<&str> = header.split(' ').collect();
        let code: u32 = words[2].parse().unwrap();
        let open: i32 = words[3].parse().unwrap();
        let mut h = Captured::new(Replay { calls: expected.iter(), case: header });
        let want = if code == ScenarioEvent::OpenCivBuilder.number() { open } else { 0 };
        if matches!(code, 0x2426 | 0x2427) {
            use crate::editor::{editor_effects_tests::replay_effect_radio, editor_tscreen::RadioAction};
            // Those two radios used to post form events. Replay their captured
            // entity and expected result through the direct effect handler.
            assert_eq!(dispatch_captured(&mut h, code, sim_world), None, "{header}");
            let first = h.log.call(Op::EntityId, 0, 0) == 0x988;
            if code == 0x2426 {
                let visible = u32::from(replay_effect_radio(RadioAction::Message, first, sim_world));
                h.log.call(Op::Show, 0x983, visible);
                h.log.call(Op::Show, 0x96d, visible);
            } else {
                let areas = replay_effect_radio(RadioAction::Place, first, sim_world);
                h.log.call(Op::EffectAreas, u32::from(areas), 0);
            }
        } else {
            assert_eq!(dispatch_captured(&mut h, code, sim_world), Some(want), "{header}");
        }
        assert!(h.log.calls.next().is_none(), "{header}: calls left");
        *seen.entry(code).or_insert(0) += 1;
        sets += expected.iter().filter(|c| matches!(c, Call::Put(_))).count();
    }
    assert_eq!(blocks.len(), 3000);
    assert_eq!(seen.len(), 15, "{seen:?}");
    assert!(seen.values().all(|&n| n > 30), "{seen:?}");
    assert!(sets > 100, "{sets}");
}

/// A host for the "///" expansion: the box's lines and the strings `<id>`.
struct Find {
    lines: Vec<&'static [u8]>,
    set: Option<Vec<u8>>,
}

impl NumberedLog for Find {
    fn call(&mut self, op: Op, _: u32, _: u32) -> u32 {
        assert_eq!(op, Op::EditLines);
        self.lines.len() as u32
    }
    fn text(&mut self, text: LookupText) -> Vec<u8> {
        match text {
            LookupText::Line(line) => self.lines[line as usize].to_vec(),
            LookupText::String(id) => format!("<{id}>").into_bytes(),
        }
    }
    fn set_edit_text(&mut self, text: &[u8]) {
        self.set = Some(text.to_vec());
    }
}

fn find(lines: &[&'static [u8]], sim_world: &mut ee_sim::World) -> Option<String> {
    let mut h = Captured::new(Find { lines: lines.to_vec(), set: None });
    dispatch_captured(&mut h, ControlEvent::FindText.number(), sim_world);
    h.log.set.map(|s| String::from_utf8(s).unwrap())
}

#[test]
fn the_expansion_reads_ids_across_lines_and_stops_at_another_character() {
    let sim_world = &mut ee_sim::World::new();
    assert_eq!(find(&[b"///12,3"], sim_world).as_deref(), Some("<12><3>"));
    assert_eq!(find(&[b"///1", b"2,", b"3"], sim_world).as_deref(), Some("<12><3>"));
    assert_eq!(find(&[b"///7,x,9"], sim_world).as_deref(), Some("<7>"));
    assert_eq!(find(&[b"///,"], sim_world).as_deref(), Some("<0>"));
    assert_eq!(find(&[b"///99999999999"], sim_world).as_deref(), Some("<2147483647>"));
    assert_eq!(find(&[b"//12"], sim_world), None);
    assert_eq!(find(&[b"///"], sim_world), None);
}
