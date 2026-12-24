//! The portrait against the real C++: a scratch driver (`build/sc27/pt`) ran the unmodified `EEUICPortrait`'s
//! `GetBarRectangles`, `DrawPolygons`, `GetHelpString`, `MouseLButtonDown` and `Update` (cut from e80deffc; `SetUnit` from
//! 2cac466f, round 28's `build/sc28/pt`) and the new
//! ones (forwarders and host over this module) over one fake world per case (the shown unit alive or not, on the map
//! or not, its complex unit missing, the local player's or not; production times below 0, research of no technology
//! or of a missing node, nodes that make units with an upgraded class or not and build times of 0; improvements
//! researched or not, at level 1 or later, world times of 0; levels past the maximum; portraits of width 0; the mouse
//! on the bars' edges and the middle line), each case a sequence of 1-5 calls, comparing every effect and the
//! portrait's members after. `golden_portrait.txt` is the new side's host log: per call its kind and per op
//! `op a b answer|floats in|floats out|text` (units and nodes as stable handles).

use super::{replay::*, *};
use ee_sim::tech_tree_ids::EETechTreeTechID;

const NO_TECHNOLOGY: i64 = EETechTreeTechID::kTechNone as i64;

const GOLDEN: &str = include_str!("../golden_portrait.txt");

/// A float's bits as the golden's x86 build would print them: x86's default NaN has the sign set (0xffc00000), arm64's
/// does not (0x7fc00000). A NaN's sign changes no comparison or conversion the HUD makes, only these bits.
fn x86_bits(x: f32) -> u32 {
    if !cfg!(any(target_arch = "x86", target_arch = "x86_64")) && x.to_bits() == 0x7fc0_0000 {
        0xffc0_0000
    } else {
        x.to_bits()
    }
}

struct Op {
    op: u32,
    a: i64,
    b: i64,
    ret: i64,
    before: Vec<u32>,
    after: Vec<u32>,
    text: String,
}

struct Trace<'a> {
    ops: std::slice::Iter<'a, Op>,
    case: String,
}

impl Replay for Trace<'_> {
    fn level_text(&mut self, text: &str) {
        let want = self.ops.as_slice().first().expect("extra portrait text");
        assert_eq!(text, want.text, "{}: the text", self.case);
        self.op(EE_SCREENS_PT_OP_TEXT, 0, text.len() as i64, &mut []);
    }

    fn op(&mut self, op: u32, a: i64, b: i64, f: &mut [f32]) -> i64 {
        let want = self.ops.next().unwrap_or_else(|| panic!("{}: an extra op {op} {a} {b}", self.case));
        assert_eq!((op, a, b), (want.op, want.a, want.b), "{}", self.case);
        let bits: Vec<u32> = f.iter().map(|&x| x86_bits(x)).collect();
        assert_eq!(bits, want.before, "{}: op {op}'s floats", self.case);
        for (x, &w) in f.iter_mut().zip(&want.after) {
            *x = f32::from_bits(w);
        }
        // The original looked "no technology" up in the tree like any other. The game never finds a node for it.
        if op == EE_SCREENS_PT_OP_RESEARCH && want.ret == NO_TECHNOLOGY {
            if let Some(lookup) =
                self.ops.as_slice().first().filter(|next| (next.op, next.a) == (EE_SCREENS_PT_OP_NODE, NO_TECHNOLOGY))
            {
                assert_eq!(lookup.ret, 0, "{}: a node of no technology", self.case);
                self.ops.next();
            }
        }
        want.ret
    }
}

fn hex_list(s: &str) -> Vec<u32> {
    s.split(' ').filter(|x| !x.is_empty()).map(|x| u32::from_str_radix(x, 16).unwrap()).collect()
}

/// An operation's second argument and its answer. The driver researched any of 16 improvements, but 13 is none and
/// nothing sets it. An operation of the recording that has it is read as one of the area effect: the portrait passes on
/// what is researched, whichever it is.
fn named_improvement(op: u32, b: i64, ret: i64) -> (i64, i64) {
    const NAMELESS: i64 = 13;
    let named = EEImprovementKind::kImprovementAreaEffect as i64;
    match op {
        EE_SCREENS_PT_OP_RESEARCHED if ret == NAMELESS => (b, named),
        EE_SCREENS_PT_OP_IMPROVEMENT_LEVEL
        | EE_SCREENS_PT_OP_IMPROVEMENT_TIME
        | EE_SCREENS_PT_OP_REMOVE_IMPROVEMENT
            if b == NAMELESS =>
        {
            (named, ret)
        }
        _ => (b, ret),
    }
}

fn parse_op(line: &str) -> Op {
    let parts: Vec<&str> = line.splitn(4, '|').collect();
    let v: Vec<i64> = parts[0].split(' ').map(|x| x.parse().unwrap()).collect();
    let (b, ret) = named_improvement(v[0] as u32, v[2], v[3]);
    Op {
        op: v[0] as u32,
        a: v[1],
        b,
        ret,
        before: hex_list(parts[1]),
        after: hex_list(parts[2]),
        text: parts[3].to_string(),
    }
}

#[test]
fn replays_the_golden() {
    let mut case = String::new();
    let mut kind = ' ';
    let mut ops: Vec<Op> = Vec::new();
    let (mut cases, mut calls, mut impossible) = (0, 0, 0);
    let mut kinds = [0u32; 5];
    let mut arg = 0i64;
    for line in GOLDEN.lines() {
        if line.starts_with("case ") {
            case = line.to_string();
            cases += 1;
        } else if let Some(k) = line.strip_prefix("> ") {
            kind = k.chars().next().unwrap();
            arg = k.get(2..).map_or(0, |a| a.parse().unwrap());
            ops.clear();
        } else if let Some(r) = line.strip_prefix("= ") {
            // The driver answered some lookups of "no technology" with a node. No tree has one: the ids are
            // the table's, which end at 15038. These calls are left out.
            if ops.iter().any(|o| (o.op, o.a) == (EE_SCREENS_PT_OP_NODE, NO_TECHNOLOGY) && o.ret != 0) {
                impossible += 1;
                continue;
            }
            let want: i64 = r.parse().unwrap();
            let mut h = Trace { ops: ops.iter(), case: format!("{case} {kind}") };
            let got = match kind {
                'U' => {
                    update(&mut h);
                    0
                }
                'D' => draw(&mut h),
                'H' => help(&mut h) as i64,
                'M' => {
                    mouse_down(&mut h);
                    0
                }
                'S' => {
                    set_unit(&mut h, arg);
                    0
                }
                _ => panic!("{kind}"),
            };
            assert!(h.ops.next().is_none(), "{case} {kind}: ops left");
            assert_eq!(got, want, "{case} {kind}");
            kinds["UDHMS".find(kind).unwrap()] += 1;
            calls += 1;
        } else {
            ops.push(parse_op(line));
        }
    }
    assert!(cases >= 1000, "{cases}");
    assert!(kinds.iter().all(|&k| k > 300), "{kinds:?}");
    assert!(calls > 2500, "{calls}");
    assert_eq!((impossible, calls), (142, 3171));
}

#[test]
fn both_bars_split_the_rectangle() {
    let s = State { level: 0, training: true, improvement: true };
    let (first, second) = bar_rectangles([0.0, 10.0, 40.0, 30.0], s);
    assert_eq!(second, [0.0, 10.0, 40.0, 20.0]);
    assert_eq!(first, [0.0, 11.0, 40.0, 30.0]);
    let (first, second) = bar_rectangles([0.0, 10.0, 40.0, 30.0], State { improvement: false, ..s });
    assert_eq!((first, second), ([0.0, 10.0, 40.0, 30.0], [0.0, 10.0, 40.0, 30.0]));
}
