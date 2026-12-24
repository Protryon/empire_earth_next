//! The improvement button against the real C++: a scratch driver (`build/sc27/ub`) ran the unmodified
//! `EEUIBUpgrade`'s `ButtonUp`, `GetCanUpgrade`, `GetDisabled`, `GetHelpString`, `MouseMove`, `MouseRButtonUp` and
//! `UpdateCost` (cut from e80deffc) and the new ones (forwarders and host over this module) over one fake world per
//! case (a selection or none, units of three classes with step factors of 0, below 0 and above, players that can buy
//! or not with a reason or an empty one, maxed improvements, the help-only and repair improvements, the scenario
//! editor's first unit or none, missing tech nodes and class entries, refusal intervals of 0, a help label or none,
//! cost labels), each case a sequence of 1-6 calls, comparing every effect and the button's fields after.
//! `golden_upgrade.txt` is the new side's host log: per call its kind and per op `op a b c answer|bytes` (units and
//! nodes as stable handles; the nested tooltip of `MouseMove` is the host's and not listed).

use super::*;

// Numeric codes describe the saved transcript only.
const EE_SCREENS_UP_OP_FIELD: u32 = 0;
const EE_SCREENS_UP_OP_SET_FIELD: u32 = 1;
const EE_SCREENS_UP_OP_HAS_GROUP: u32 = 2;
const EE_SCREENS_UP_OP_FIRST_UNIT: u32 = 3;
const EE_SCREENS_UP_OP_GROUP_COUNT: u32 = 4;
const EE_SCREENS_UP_OP_GROUP_UNIT: u32 = 5;
const EE_SCREENS_UP_OP_ALLOWED: u32 = 6;
const EE_SCREENS_UP_OP_CAN_BUY: u32 = 7;
const EE_SCREENS_UP_OP_EDITOR_UNIT: u32 = 8;
const EE_SCREENS_UP_OP_CAN_RAISE: u32 = 9;
const EE_SCREENS_UP_OP_MAXED: u32 = 10;
const EE_SCREENS_UP_OP_STEP: u32 = 11;
const EE_SCREENS_UP_OP_COST_FACTOR: u32 = 12;
const EE_SCREENS_UP_OP_LEVEL: u32 = 13;
const EE_SCREENS_UP_OP_NODE: u32 = 14;
const EE_SCREENS_UP_OP_TEXT_NAME: u32 = 15;
const EE_SCREENS_UP_OP_TEXT_GAIN: u32 = 16;
const EE_SCREENS_UP_OP_TEXT_STRING: u32 = 17;
const EE_SCREENS_UP_OP_TEXT_COST: u32 = 18;
const EE_SCREENS_UP_OP_OUT_APPEND: u32 = 19;
const EE_SCREENS_UP_OP_OUT_SET: u32 = 20;
const EE_SCREENS_UP_OP_OUT_BYTES: u32 = 21;
const EE_SCREENS_UP_OP_BASE_HELP: u32 = 22;
const EE_SCREENS_UP_OP_SOUND: u32 = 23;
const EE_SCREENS_UP_OP_UPGRADE: u32 = 24;
const EE_SCREENS_UP_OP_OUT_LENGTH: u32 = 25;
const EE_SCREENS_UP_OP_REFUSAL_INTERVAL: u32 = 26;
const EE_SCREENS_UP_OP_TIME: u32 = 27;
const EE_SCREENS_UP_OP_CHAT: u32 = 28;
const EE_SCREENS_UP_OP_UPDATE_HELP: u32 = 29;
const EE_SCREENS_UP_OP_PRESSED: u32 = 30;
const EE_SCREENS_UP_OP_BASE_BUTTON_UP: u32 = 31;
const EE_SCREENS_UP_OP_BASE_MOVE: u32 = 32;
const EE_SCREENS_UP_OP_HELP_TEXT: u32 = 33;
const EE_SCREENS_UP_OP_HELP_LABEL: u32 = 34;
const EE_SCREENS_UP_OP_CONTAINS: u32 = 35;
const EE_SCREENS_UP_OP_RELEASE_MOUSE: u32 = 36;
const EE_SCREENS_UP_OP_COST_DIFFERS: u32 = 37;
const EE_SCREENS_UP_OP_COST_SET: u32 = 38;
const EE_SCREENS_UP_OP_DIRTY: u32 = 39;
const EE_SCREENS_UP_OP_BG_OPACITY: u32 = 40;
const EE_SCREENS_UP_OP_BORDER_OPACITY: u32 = 41;
const EE_SCREENS_UP_OP_BORDER_THICKNESS: u32 = 42;
const EE_SCREENS_UP_OP_EDITOR_COMPLEX: u32 = 43;
const EE_SCREENS_UP_FIELD_ATTRIBUTE: i64 = 0;
const EE_SCREENS_UP_FIELD_EDITOR: i64 = 1;
const EE_SCREENS_UP_FIELD_LEVEL: i64 = 2;
const EE_SCREENS_UP_FIELD_DISABLED: i64 = 3;
const EE_SCREENS_UP_FIELD_LAST_MESSAGE: i64 = 4;
/// The attribute of a control that only shows its help.
const HELP_ONLY: i64 = 0x10;
const BG_OPACITY: f32 = 0.15;
const SOUND_PRESS: i64 = 1;
const SOUND_REFUSAL: i64 = 2;
const TO_HELD: i64 = 1;
trait Trace {
    fn op(&mut self, op: u32, a: i64, b: i64, c: i64) -> i64;
    fn append_help(&mut self, text: &str);

    fn read(&mut self, op: u32, a: i64) -> i64 {
        self.op(op, a, 0, 0)
    }
    fn field(&mut self, field: i64) -> i64 {
        self.read(EE_SCREENS_UP_OP_FIELD, field)
    }
    fn editor_mode(&self) -> bool;
}

impl<T: Trace> UpgradeHost for T {
    fn attribute(&mut self) -> Option<EEImprovementKind> {
        EEImprovementKind::from_id(self.field(EE_SCREENS_UP_FIELD_ATTRIBUTE) as u32)
    }
    fn editor(&mut self) -> bool {
        self.field(EE_SCREENS_UP_FIELD_EDITOR) != 0
    }
    fn editor_unit(&mut self) -> Option<Unit> {
        let unit = self.read(EE_SCREENS_UP_OP_EDITOR_UNIT, 0);
        UnitHandle::from_raw(unit as usize).map(Unit)
    }
    fn selection(&mut self) -> Option<Unit> {
        if self.read(EE_SCREENS_UP_OP_HAS_GROUP, 0) == 0 {
            return None;
        }
        let unit = self.read(EE_SCREENS_UP_OP_FIRST_UNIT, 0);
        UnitHandle::from_raw(unit as usize).map(Unit)
    }
    fn has_selection(&mut self) -> bool {
        self.read(EE_SCREENS_UP_OP_GROUP_COUNT, 0) != 0
    }
    fn help_unit(&mut self) -> Option<Unit> {
        let op = if self.editor_mode() { EE_SCREENS_UP_OP_EDITOR_COMPLEX } else { EE_SCREENS_UP_OP_GROUP_UNIT };
        UnitHandle::from_raw(self.read(op, 0) as usize).map(Unit)
    }
    fn allowed(&mut self) -> bool {
        self.read(EE_SCREENS_UP_OP_ALLOWED, 0) != 0
    }
    fn can_buy(&mut self, u: Unit) -> bool {
        self.read(EE_SCREENS_UP_OP_CAN_BUY, u.0.raw() as i64) != 0
    }
    fn maxed(&mut self, u: Unit) -> bool {
        self.read(EE_SCREENS_UP_OP_MAXED, u.0.raw() as i64) != 0
    }
    fn can_raise(&mut self, u: Unit) -> bool {
        self.read(EE_SCREENS_UP_OP_CAN_RAISE, u.0.raw() as i64) != 0
    }
    fn step(&mut self, u: Unit) -> f32 {
        f32::from_bits(self.read(EE_SCREENS_UP_OP_STEP, u.0.raw() as i64) as u32)
    }
    fn level(&mut self, u: Unit) -> i32 {
        self.read(EE_SCREENS_UP_OP_LEVEL, u.0.raw() as i64) as i32
    }
    fn name(&mut self, u: Unit) {
        self.read(EE_SCREENS_UP_OP_TEXT_NAME, u.0.raw() as i64);
        self.read(if self.editor_mode() { EE_SCREENS_UP_OP_OUT_SET } else { EE_SCREENS_UP_OP_OUT_APPEND }, 0);
    }
    fn gain(&mut self, u: Unit, level: i32) {
        self.op(EE_SCREENS_UP_OP_TEXT_GAIN, u.0.raw() as i64, i64::from(level), 0);
        if self.editor_mode() {
            self.append_help(" ");
        }
        self.read(EE_SCREENS_UP_OP_OUT_APPEND, 0);
    }
    fn cost(&mut self, u: Unit, level: i32) {
        self.append_help(": ");
        let node = self.read(EE_SCREENS_UP_OP_NODE, u.0.raw() as i64);
        if node == 0 {
            self.append_help(NO_TECHNOLOGY_NODE);
            return;
        }
        let scale = f32::from_bits(self.read(EE_SCREENS_UP_OP_COST_FACTOR, u.0.raw() as i64) as u32) * level as f32;
        self.op(EE_SCREENS_UP_OP_TEXT_COST, node, u.0.raw() as i64, scale.to_bits() as i64);
        self.read(EE_SCREENS_UP_OP_OUT_APPEND, 0);
    }
    fn at_maximum(&mut self) {
        self.append_help(" ");
        self.read(EE_SCREENS_UP_OP_TEXT_STRING, 30020);
        self.read(EE_SCREENS_UP_OP_OUT_APPEND, 0);
    }
    fn disallowed(&mut self) {
        self.read(EE_SCREENS_UP_OP_TEXT_STRING, 30022);
        self.read(EE_SCREENS_UP_OP_OUT_SET, 0);
    }
    fn play_feedback(&mut self, accepted: bool) {
        self.read(EE_SCREENS_UP_OP_SOUND, if accepted { SOUND_PRESS } else { SOUND_REFUSAL });
    }
    fn apply(&mut self, u: Unit, change: Change) {
        self.op(EE_SCREENS_UP_OP_UPGRADE, u.0.raw() as i64, matches!(change, Change::Buy) as i64, 0);
    }
    fn has_reason(&mut self) -> bool {
        self.read(EE_SCREENS_UP_OP_OUT_LENGTH, 0) > 0
    }
    fn interval(&mut self) -> u32 {
        self.read(EE_SCREENS_UP_OP_REFUSAL_INTERVAL, 0) as u32
    }
    fn last_message(&mut self) -> u32 {
        self.field(EE_SCREENS_UP_FIELD_LAST_MESSAGE) as u32
    }
    fn now(&mut self) -> u32 {
        self.read(EE_SCREENS_UP_OP_TIME, 0) as u32
    }
    fn post_reason(&mut self) {
        self.read(EE_SCREENS_UP_OP_CHAT, 0);
    }
    fn remember_message(&mut self, now: u32) {
        self.op(EE_SCREENS_UP_OP_SET_FIELD, EE_SCREENS_UP_FIELD_LAST_MESSAGE, now.into(), 0);
    }
    fn base_help(&mut self) {
        self.read(EE_SCREENS_UP_OP_BASE_HELP, 0);
    }
    fn refresh_help(&mut self) {
        self.read(EE_SCREENS_UP_OP_UPDATE_HELP, 0);
    }
}

fn button_up<H: Trace>(h: &mut H) {
    buy(h);
    if h.read(EE_SCREENS_UP_OP_PRESSED, 0) != 0 {
        h.read(EE_SCREENS_UP_OP_BASE_BUTTON_UP, 0);
    }
}

fn mouse_move<H: Trace>(h: &mut H) -> i64 {
    if h.read(EE_SCREENS_UP_OP_GROUP_COUNT, 0) != 0 {
        if h.field(EE_SCREENS_UP_FIELD_ATTRIBUTE) != HELP_ONLY {
            let unit = h.read(EE_SCREENS_UP_OP_GROUP_UNIT, 0);
            let level = h.read(EE_SCREENS_UP_OP_LEVEL, unit);
            if level as i32 == h.field(EE_SCREENS_UP_FIELD_LEVEL) as i32 {
                return h.read(EE_SCREENS_UP_OP_BASE_MOVE, 0);
            }
            h.op(EE_SCREENS_UP_OP_SET_FIELD, EE_SCREENS_UP_FIELD_LEVEL, level, 0);
            h.read(EE_SCREENS_UP_OP_HELP_TEXT, 0);
        } else {
            h.read(EE_SCREENS_UP_OP_BASE_HELP, TO_HELD);
        }
        h.read(EE_SCREENS_UP_OP_HELP_LABEL, 0);
    }
    h.read(EE_SCREENS_UP_OP_BASE_MOVE, 0)
}

fn mouse_r_up<H: Trace>(h: &mut H) -> i64 {
    if h.read(EE_SCREENS_UP_OP_CONTAINS, 0) != 0 {
        sell(h);
    }
    h.read(EE_SCREENS_UP_OP_UPDATE_HELP, 0);
    if can_upgrade(h).is_some() {
        h.read(EE_SCREENS_UP_OP_BASE_BUTTON_UP, 0);
    }
    h.read(EE_SCREENS_UP_OP_RELEASE_MOUSE, 0);
    0
}

/// `UpdateCost` (the out text is the new cost): the cost label's text when it changed; when the greyed-out state
/// changed, the button's tint and border (none when greyed out), dirty.
#[cfg(test)]
fn update_cost<H: Trace>(h: &mut H) {
    if h.read(EE_SCREENS_UP_OP_COST_DIFFERS, 0) != 0 {
        h.read(EE_SCREENS_UP_OP_COST_SET, 0);
        h.read(EE_SCREENS_UP_OP_DIRTY, 0);
    }
    if (h.field(EE_SCREENS_UP_FIELD_DISABLED) != 0) == disabled(h) {
        return;
    }
    let now = disabled(h);
    h.op(EE_SCREENS_UP_OP_SET_FIELD, EE_SCREENS_UP_FIELD_DISABLED, now as i64, 0);
    if !now {
        h.read(EE_SCREENS_UP_OP_BG_OPACITY, BG_OPACITY.to_bits() as i64);
        h.read(EE_SCREENS_UP_OP_BORDER_OPACITY, (BG_OPACITY * 3.0).to_bits() as i64);
        h.read(EE_SCREENS_UP_OP_BORDER_THICKNESS, 1);
    } else {
        h.read(EE_SCREENS_UP_OP_BG_OPACITY, 0.0f32.to_bits() as i64);
        h.read(EE_SCREENS_UP_OP_BORDER_THICKNESS, 0);
    }
    h.read(EE_SCREENS_UP_OP_DIRTY, 0);
}

const GOLDEN: &str = include_str!("../golden_upgrade.txt");

struct Op {
    op: u32,
    a: i64,
    b: i64,
    c: i64,
    ret: i64,
    bytes: String,
}

struct Replay<'a> {
    ops: std::slice::Iter<'a, Op>,
    case: String,
    editor: bool,
}

impl Trace for Replay<'_> {
    fn editor_mode(&self) -> bool {
        self.editor
    }
    fn append_help(&mut self, text: &str) {
        let want = self.ops.as_slice().first().expect("extra help text");
        assert_eq!(text, want.bytes, "{}: the bytes", self.case);
        self.op(EE_SCREENS_UP_OP_OUT_BYTES, 0, text.len() as i64, 0);
    }

    fn op(&mut self, op: u32, a: i64, b: i64, c: i64) -> i64 {
        let want = self.ops.next().unwrap_or_else(|| panic!("{}: an extra op {op} {a} {b} {c}", self.case));
        assert_eq!((op, a, b, c), (want.op, want.a, want.b, want.c), "{}", self.case);
        if op == EE_SCREENS_UP_OP_FIELD && a == EE_SCREENS_UP_FIELD_EDITOR {
            self.editor = want.ret != 0;
        }
        want.ret
    }
}

fn parse_op(line: &str) -> Op {
    let (nums, bytes) = line.split_once('|').unwrap();
    let v: Vec<i64> = nums.split(' ').map(|x| x.parse().unwrap()).collect();
    Op { op: v[0] as u32, a: v[1], b: v[2], c: v[3], ret: v[4], bytes: bytes.to_string() }
}

#[test]
fn replays_the_golden() {
    let mut case = String::new();
    let mut kind = ' ';
    let mut ops: Vec<Op> = Vec::new();
    let (mut cases, mut calls) = (0, 0);
    let mut kinds = [0u32; 7];
    for line in GOLDEN.lines() {
        if line.starts_with("case ") {
            case = line.to_string();
            cases += 1;
        } else if let Some(k) = line.strip_prefix("> ") {
            kind = k.chars().next().unwrap();
            ops.clear();
        } else if let Some(r) = line.strip_prefix("= ") {
            let want: i64 = r.parse().unwrap();
            let mut h = Replay { editor: false, ops: ops.iter(), case: format!("{case} {kind}") };
            let got = match kind {
                'B' => {
                    button_up(&mut h);
                    0
                }
                'C' => can_upgrade(&mut h).is_some() as i64,
                'X' => disabled(&mut h) as i64,
                'H' => help(&mut h) as i64,
                'M' => mouse_move(&mut h),
                'R' => mouse_r_up(&mut h),
                'U' => {
                    update_cost(&mut h);
                    0
                }
                _ => panic!("{kind}"),
            };
            assert!(h.ops.next().is_none(), "{case} {kind}: ops left");
            assert_eq!(got, want, "{case} {kind}");
            kinds["BCXHMRU".find(kind).unwrap()] += 1;
            calls += 1;
        } else {
            ops.push(parse_op(line));
        }
    }
    assert!(cases >= 1000, "{cases}");
    assert!(kinds.iter().all(|&k| k > 150), "{kinds:?}");
    assert!(calls > 3000, "{calls}");
}

/// The greyed-out tint: none and no border; the normal: 0.15 and a 0.45 border one pixel thick.
#[test]
fn the_tint_follows_the_greyed_out_state() {
    struct Tint(Vec<(u32, i64)>, bool);
    impl Trace for Tint {
        fn editor_mode(&self) -> bool {
            true
        }
        fn append_help(&mut self, _: &str) {
            panic!("unexpected help in a cost update");
        }
        fn op(&mut self, op: u32, a: i64, _: i64, _: i64) -> i64 {
            self.0.push((op, a));
            match op {
                EE_SCREENS_UP_OP_FIELD if a == EE_SCREENS_UP_FIELD_EDITOR => 1,
                EE_SCREENS_UP_OP_FIELD if a == EE_SCREENS_UP_FIELD_DISABLED => self.1 as i64,
                EE_SCREENS_UP_OP_EDITOR_UNIT => 7,
                EE_SCREENS_UP_OP_CAN_RAISE => 1,
                _ => 0,
            }
        }
    }
    let mut h = Tint(Vec::new(), true);
    update_cost(&mut h);
    assert!(h.0.contains(&(EE_SCREENS_UP_OP_BG_OPACITY, 0.15f32.to_bits() as i64)));
    assert!(h.0.contains(&(EE_SCREENS_UP_OP_BORDER_OPACITY, (0.15f32 * 3.0).to_bits() as i64)));
    assert!(h.0.contains(&(EE_SCREENS_UP_OP_BORDER_THICKNESS, 1)));
}

#[test]
fn hud_improvements_buy_and_sell_without_a_second_pointer_hit_test() {
    let op = |op, a, b, ret| Op { op, a, b, c: 0, ret, bytes: String::new() };
    let run = |right, expected: Vec<Op>| {
        let mut h = Replay { editor: false, ops: expected.iter(), case: format!("HUD right button {right}") };
        hud_click(&mut h, right);
        assert!(h.ops.next().is_none());
    };
    let game = || op(EE_SCREENS_UP_OP_FIELD, EE_SCREENS_UP_FIELD_EDITOR, 0, 0);
    let group = || op(EE_SCREENS_UP_OP_HAS_GROUP, 0, 0, 1);
    let unit = || op(EE_SCREENS_UP_OP_FIRST_UNIT, 0, 0, 11);
    let help = || op(EE_SCREENS_UP_OP_UPDATE_HELP, 0, 0, 0);
    run(
        false,
        vec![
            game(),
            group(),
            unit(),
            op(EE_SCREENS_UP_OP_ALLOWED, 0, 0, 1),
            op(EE_SCREENS_UP_OP_CAN_BUY, 11, 0, 1),
            op(EE_SCREENS_UP_OP_SOUND, SOUND_PRESS, 0, 0),
            op(EE_SCREENS_UP_OP_UPGRADE, 11, 1, 0),
            help(),
        ],
    );
    run(true, vec![game(), group(), unit(), op(EE_SCREENS_UP_OP_UPGRADE, 11, 0, 0), help()]);
    run(true, vec![game(), op(EE_SCREENS_UP_OP_HAS_GROUP, 0, 0, 0), help()]);
}

#[test]
fn hud_refusal_posts_the_reason_only_after_the_interval() {
    let op = |op, a, b, ret| Op { op, a, b, c: 0, ret, bytes: String::new() };
    for now in [110, 111] {
        let mut ops = Vec::new();
        for check in [EE_SCREENS_UP_OP_CAN_BUY, EE_SCREENS_UP_OP_MAXED] {
            ops.extend([
                op(EE_SCREENS_UP_OP_FIELD, EE_SCREENS_UP_FIELD_EDITOR, 0, 0),
                op(EE_SCREENS_UP_OP_HAS_GROUP, 0, 0, 1),
                op(EE_SCREENS_UP_OP_FIRST_UNIT, 0, 0, 22),
                op(EE_SCREENS_UP_OP_ALLOWED, 0, 0, 1),
                op(check, 22, 0, 0),
            ]);
        }
        ops.extend([
            op(EE_SCREENS_UP_OP_FIELD, EE_SCREENS_UP_FIELD_ATTRIBUTE, 0, 3),
            op(EE_SCREENS_UP_OP_STEP, 22, 0, 1.0f32.to_bits() as i64),
            op(EE_SCREENS_UP_OP_SOUND, SOUND_REFUSAL, 0, 0),
            op(EE_SCREENS_UP_OP_OUT_LENGTH, 0, 0, 12),
            op(EE_SCREENS_UP_OP_REFUSAL_INTERVAL, 0, 0, 10),
            op(EE_SCREENS_UP_OP_FIELD, EE_SCREENS_UP_FIELD_LAST_MESSAGE, 0, 100),
            op(EE_SCREENS_UP_OP_TIME, 0, 0, now),
        ]);
        if now == 111 {
            ops.extend([
                op(EE_SCREENS_UP_OP_CHAT, 0, 0, 0),
                op(EE_SCREENS_UP_OP_TIME, 0, 0, 112),
                op(EE_SCREENS_UP_OP_SET_FIELD, EE_SCREENS_UP_FIELD_LAST_MESSAGE, 112, 0),
            ]);
        }
        ops.push(op(EE_SCREENS_UP_OP_UPDATE_HELP, 0, 0, 0));
        let mut h = Replay { editor: false, ops: ops.iter(), case: format!("refusal at {now}") };
        hud_click(&mut h, false);
        assert!(h.ops.next().is_none());
    }
}
