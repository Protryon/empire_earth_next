//! The command buttons against their recorded golden. The file holds the original's numbered operations; a
//! [`Numbered`] host turns each typed call into them.

use super::*;

trait Numbered {
    fn op(&mut self, op: u32, a: i64, b: i64, c: i64) -> i64;
    /// The bytes of the text just asked for.
    fn read_text(&mut self, len: usize) -> Vec<u8>;
    fn sent(&mut self, _: ButtonMessage) {}
    /// Whether the call is for the help, whose trade is taken as decoded.
    fn helping(&self) -> bool {
        false
    }

    fn o(&mut self, op: u32) -> i64 {
        self.op(op, 0, 0, 0)
    }
    fn a(&mut self, op: u32, a: i64) -> i64 {
        self.op(op, a, 0, 0)
    }
}

const IS_COMMAND: u32 = 1;
const BUTTON: u32 = 2;
const GAME_RESOURCES: u32 = 21;
const GAME_CLOCK: u32 = 22;
const WORLD_LONG: u32 = 23;
const CHAT_STRING: u32 = 24;
/// The recording's market numbers the resources it trades from 0.
const RECORDED_RESOURCES: [Resource; 4] = [Resource::Food, Resource::Wood, Resource::Stone, Resource::Iron];

fn recorded_resource(resource: Resource) -> i64 {
    RECORDED_RESOURCES.iter().position(|&r| r == resource).expect("a traded resource") as i64
}

const CAN_AFFORD_TRADE: u32 = 25;
const DECODE_TRADE: u32 = 26;
const SHIFT: u32 = 27;
const SOUND: u32 = 28;
const NODE_KIND: u32 = 29;
const NODE_CLASS: u32 = 30;
const CLASS_PRESENT: u32 = 31;
const CLASS_LAND_BUILDING: u32 = 32;
const CLASS_GATE: u32 = 33;
const MAKES_UNIT: u32 = 34;
const SEND: u32 = 13;
const CAN_PRODUCE: u32 = 38;
const TIME: u32 = 39;
const SET_LAST_ERROR: u32 = 41;
const CHAT_REASON: u32 = 42;
const COUNT: u32 = 52;
// the toolkit's own part of the presses and the copy
const BASE_BUTTON_UP: u32 = 47;
const RELEASE_MOUSE: u32 = 48;
const BUTTON_UP: u32 = 49;
const MOUSE_INSIDE: u32 = 50;
const BASE_COPY_DATA: u32 = 63;
const HELP_TEXT_READ: u32 = 66;
const HELP_OUT: u32 = 67;

/// The message's number and its two arguments.
fn message_words(message: ButtonMessage) -> [i64; 3] {
    match message {
        ButtonMessage::Unload => [1, 0, 0],
        ButtonMessage::Stop => [2, 0, 0],
        ButtonMessage::Disband => [3, 0, 0],
        ButtonMessage::SelfDestruct => [4, 0, 0],
        ButtonMessage::Patrol => [5, 0, 0],
        ButtonMessage::ReplantFarms => [6, 0, 0],
        ButtonMessage::ClearAirport => [7, 0, 0],
        ButtonMessage::Explore => [8, 0, 0],
        ButtonMessage::Lock(lock) => [9, lock.into(), 0],
        ButtonMessage::Pack(pack) => [10, pack.into(), 0],
        ButtonMessage::GoFanatic => [11, 0, 0],
        ButtonMessage::JustInTime => [12, 0, 0],
        ButtonMessage::Exchange { trade, shift } => {
            [13, recorded_resource(trade.resource) * 2 + i64::from(trade.sell), shift.into()]
        }
        ButtonMessage::Research { five } => [14, five.into(), 0],
        ButtonMessage::CancelResearch { five } => [15, five.into(), 0],
    }
}

impl<T: Numbered> ButtonHost for T {
    fn is_command(&mut self) -> bool {
        self.o(IS_COMMAND) != 0
    }
    fn button(&mut self) -> Option<Command> {
        Some(Command::from_button(self.o(BUTTON) as u32))
    }
    fn node_present(&mut self, _: &World) -> bool {
        self.o(71) != 0
    }
    fn node_kind(&mut self, _: &World) -> Option<EETechKind> {
        match self.o(NODE_KIND) {
            // the driver also asked with two kinds that no technology has: 2 was treated like a unit, 10 was not
            2 => Some(EETechKind::kTechKindUnit),
            kind => EETechKind::from_id(kind as u32),
        }
    }
    fn node_class(&mut self, _: &World) -> Option<ClassId> {
        // the recording has 0 or -1 for none
        u16::try_from(self.o(NODE_CLASS)).ok().filter(|&class| class > 0).map(ClassId::new)
    }
    fn node_makes_unit(&mut self, _: &World) -> bool {
        self.o(MAKES_UNIT) != 0
    }
    fn node_contains(&mut self, unit_type: ClassId, _: &World) -> bool {
        self.a(45, unit_type.raw().into()) != 0
    }
    fn node_name_id(&mut self, _: &World) -> i32 {
        self.o(72) as i32
    }
    fn node_calamity(&mut self, _: &World) -> Option<CalamityId> {
        CalamityId::from_record(self.o(54) as i32)
    }
    fn node_calamity_cost(&mut self, _: &World) -> i64 {
        self.o(44)
    }
    fn calamity_cost(&mut self, calamity: CalamityId, _: &World) -> i32 {
        self.a(55, calamity.raw().into()) as i32
    }
    fn class_present(&mut self, class: ClassId, _: &World) -> bool {
        self.a(CLASS_PRESENT, class.raw().into()) != 0
    }
    fn class_is_land_building(&mut self, class: ClassId, _: &World) -> bool {
        self.a(CLASS_LAND_BUILDING, class.raw().into()) != 0
    }
    fn class_is_gate(&mut self, class: ClassId, _: &World) -> bool {
        self.a(CLASS_GATE, class.raw().into()) != 0
    }
    fn class_upgrade_named(&mut self, class: ClassId, _: &World) -> bool {
        self.a(73, class.raw().into()) != 0
    }
    fn class_population(&mut self, class: ClassId, _: &World) -> i32 {
        self.a(74, class.raw().into()) as i32
    }
    fn class_name_id(&mut self, class: ClassId, _: &World) -> i64 {
        self.a(75, class.raw().into())
    }
    fn group_count(&mut self, _: &World) -> Option<u32> {
        let count = self.o(5);
        (count >= 0).then_some(count as u32)
    }
    fn has_unit(&mut self, index: u32, _: &World) -> bool {
        self.a(6, index.into()) != 0
    }
    fn unit_type(&mut self, index: u32, _: &World) -> ClassId {
        ClassId::new(self.a(7, index.into()) as u16)
    }
    fn held_power(&mut self, index: u32, _: &World) -> i64 {
        self.op(8, index.into(), 0, 0)
    }
    fn power(&mut self, index: u32, _: &World) -> i64 {
        self.op(8, index.into(), 1, 0)
    }
    fn is_cloaked(&mut self, index: u32, _: &World) -> bool {
        self.a(57, index.into()) != 0
    }
    fn is_priest(&mut self, index: u32, _: &World) -> bool {
        self.a(69, index.into()) != 0
    }
    fn conversion_cost(&mut self, index: u32, _: &World) -> i32 {
        self.a(70, index.into()) as i32
    }
    fn in_fanatic_set(&mut self, unit_type: ClassId, _: &World) -> bool {
        self.a(56, unit_type.raw().into()) != 0
    }
    fn find_transport(&mut self, _: &mut World) -> bool {
        self.o(10) != 0
    }
    fn transport_category(&mut self, _: &World) -> EEUnitCategory {
        EEUnitCategory::from_id(self.o(11) as u32).unwrap_or_default()
    }
    fn transport_type(&mut self, _: &World) -> ClassId {
        ClassId::new(self.o(12) as u16)
    }
    fn unload_cost(&mut self) -> i64 {
        self.o(9)
    }
    fn game_resources(&mut self, _: &World) -> i32 {
        self.o(GAME_RESOURCES) as i32
    }
    fn game_clock(&mut self, _: &World) -> f32 {
        f32::from_bits(self.o(GAME_CLOCK) as u32)
    }
    fn world_long(&mut self, index: i64) -> i64 {
        self.a(WORLD_LONG, index)
    }
    fn can_produce(&mut self, count: i64, _: &mut World) -> bool {
        self.a(CAN_PRODUCE, count) != 0
    }
    fn can_produce_quietly(&mut self, _: &mut World) -> bool {
        self.o(64) != 0
    }
    fn resource(&mut self, _: Resource, _: &mut World) -> i64 {
        unreachable!("the recorded trades are one operation")
    }
    fn trade_price(&mut self, trade: Trade, _: &World) -> i64 {
        self.op(68, recorded_resource(trade.resource), trade.sell.into(), 0)
    }
    fn trade(&mut self, trade: Trade) -> Option<Trade> {
        let helping = self.helping();
        let decoded = self.op(DECODE_TRADE, Command::Trade(trade).button().into(), helping.into(), 0);
        (helping || decoded >= 0).then(|| {
            let resource = RECORDED_RESOURCES[(decoded >> 1) as usize];
            Trade { resource, sell: decoded & 1 != 0 }
        })
    }
    fn can_afford_trade(&mut self, trade: Trade, _: &mut World) -> bool {
        self.a(CAN_AFFORD_TRADE, Command::Trade(trade).button().into()) != 0
    }
    fn shift_held(&mut self) -> bool {
        self.o(SHIFT) != 0
    }
    fn time(&mut self) -> u32 {
        self.o(TIME) as u32
    }
    fn last_refusal(&mut self) -> u32 {
        self.o(40) as u32
    }
    fn set_last_refusal(&mut self, time: u32) {
        self.a(SET_LAST_ERROR, time.into());
    }
    fn help_text(&mut self, text: HelpText, _: &World) -> Option<Vec<u8>> {
        let (kind, argument) = match text {
            HelpText::String(id) => (1, id),
            HelpText::ObjectHotKey => (2, 0),
            HelpText::NodeHotKey => (3, 0),
            HelpText::UpgradeName(class) => (4, class.raw().into()),
            HelpText::Cost => (5, 0),
        };
        let argument = RECORDED_RESOURCES
            .into_iter()
            .find(|&resource| kind == 1 && argument == i64::from(string_ids::IDS_RESOURCE_NAME_BASE) + resource as i64)
            .map_or(argument, |resource| i64::from(string_ids::IDS_RESOURCE_NAME_BASE) + recorded_resource(resource));
        let len = usize::try_from(self.op(65, kind, argument, 0)).ok()?;
        Some(self.read_text(len))
    }
    fn send(&mut self, message: ButtonMessage, _: &mut World) {
        let [a, b, c] = message_words(message);
        self.sent(message);
        self.op(SEND, a, b, c);
    }
    fn play_sound(&mut self, sound: EESoundID, _: &mut World) {
        self.a(SOUND, sound as i64);
    }
    fn show_menu(&mut self, menu: UnitMenu, shown: bool, _: &mut World) {
        self.op(3, menu.controls() as i64, menu.background().number().into(), shown.into());
    }
    fn refill_main_group(&mut self, flag: bool) {
        self.a(4, i64::from(!flag));
    }
    fn refresh_group(&mut self, _: &mut World) {
        self.o(18);
    }
    fn lock_cursor(&mut self, _: &mut World) {
        self.o(14);
    }
    fn set_pointer(&mut self, pointer: PointerShape, _: &mut World) {
        self.a(15, pointer as i64);
    }
    fn set_ui_state(&mut self, mode: MouseMode, _: &mut World) {
        self.a(16, crate::hud::main_form::golden::mode_state(mode));
    }
    fn show_cancel(&mut self) {
        self.o(17);
    }
    fn start_targeting(&mut self, mode: MouseMode, _: &mut World) {
        match mode {
            MouseMode::Heal => self.o(19),
            MouseMode::Convert => self.o(20),
            _ => panic!("{mode:?}"),
        };
    }
    fn start_wall(&mut self, _: &mut World) {
        self.o(36);
    }
    fn start_gate(&mut self, _: &mut World) {
        self.o(37);
    }
    fn start_calamity(&mut self, _: &mut World) {
        self.o(46);
    }
    fn build_unit(&mut self, _: &mut World) {
        self.o(35);
    }
    fn chat_string(&mut self, string: u32) {
        self.a(CHAT_STRING, string.into());
    }
    fn set_reason(&mut self, string: u32, _: &mut World) {
        self.a(43, string.into());
    }
    fn chat_reason(&mut self, _: &mut World) {
        self.o(CHAT_REASON);
    }
    fn queued_count(&mut self) -> i64 {
        self.o(COUNT)
    }
    fn show_queued_count(&mut self, shown: bool) {
        self.a(51, shown.into());
    }
    fn set_available(&mut self, available: bool) {
        self.a(58, available.into());
    }
    fn has_object(&mut self) -> bool {
        self.o(59) != 0
    }
    fn look(&mut self) -> ButtonLook {
        let state = self.o(60) as u32;
        let bitmaps = self.o(61);
        ButtonLook {
            state,
            normal_is_pressed: bitmaps & 1 != 0,
            focused_is_pressed: bitmaps & 2 != 0,
            no_pressed: bitmaps & 4 != 0,
        }
    }
    fn set_icon(&mut self, icon: Option<ButtonIcon>) {
        // (the recorded calls' numbers)
        let icon = icon.map_or(0, |icon| icon as u32 + 1);
        self.a(62, icon.into());
    }
}

/// The host's recorded ops of one golden press: each `(op, a, b, c)` must come in order, answered with its result;
/// the help text's bytes (read into a, or handed out at a) as payloads.
struct Replay {
    ops: Vec<[i64; 5]>,
    payloads: Vec<Option<Vec<u8>>>,
    at: usize,
    line: usize,
    helping: bool,
}

/// One op's numbers and its payload (" x" and hex).
fn parse_op(f: &str) -> ([i64; 5], Option<Vec<u8>>) {
    let (nums, payload) = match f.find(" x") {
        Some(i) => {
            let hex = &f[i + 2..];
            let bytes = (0..hex.len() / 2).map(|k| u8::from_str_radix(&hex[2 * k..2 * k + 2], 16).unwrap()).collect();
            (&f[..i], Some(bytes))
        }
        None => (f, None),
    };
    let v: Vec<i64> = nums.split(' ').map(|x| x.parse().unwrap()).collect();
    ([v[0], v[1], v[2], v[3], v[4]], payload)
}

impl Replay {
    fn text_payload(&mut self, op: u32, len: usize) -> Vec<u8> {
        let want = self.ops[self.at];
        assert_eq!([i64::from(op), 0, len as i64, 0], want[..4], "line {}: op {}", self.line, self.at);
        let bytes = self.payloads[self.at].take().unwrap_or_default();
        self.at += 1;
        assert_eq!(bytes.len(), len, "line {}: payload length", self.line);
        bytes
    }
}

impl Numbered for Replay {
    fn op(&mut self, op: u32, a: i64, b: i64, c: i64) -> i64 {
        let want = self.ops.get(self.at).copied().unwrap_or_else(|| panic!("line {}: extra op {op}", self.line));
        assert!(self.payloads[self.at].is_none());
        assert_eq!([op as i64, a, b, c], want[..4], "line {}: op {}", self.line, self.at);
        self.at += 1;
        if op == COUNT && want[4] != 0 {
            // the original wrote the count's text here
            return self.op(53, want[4], 0, 0).max(want[4]);
        }
        // the original asked twice whether a building is a gate
        if op == CLASS_GATE && self.ops.get(self.at).is_some_and(|next| next[0] == i64::from(MAKES_UNIT)) {
            let twice = self.ops.get(self.at + 1);
            assert_eq!(twice, Some(&want), "line {}: op {}", self.line, self.at);
            self.at += 2;
        }
        want[4]
    }
    fn read_text(&mut self, len: usize) -> Vec<u8> {
        self.text_payload(HELP_TEXT_READ, len)
    }
    fn helping(&self) -> bool {
        self.helping
    }
}

/// `EEUIFMGStatusButton::ButtonUp`: the press, then the toolkit's.
fn button_up(h: &mut impl Numbered, world: &mut World) {
    button_up_with_modifiers(h, ClickModifiers::default(), world);
    h.o(BASE_BUTTON_UP);
}

/// `EEUIFMGStatusButton::MouseRButtonUp`: a command runs; a tech node under the pointer cancels one queued item.
fn right_button_up(h: &mut impl Numbered, world: &mut World) {
    h.o(RELEASE_MOUSE);
    if h.is_command() {
        button_up(h, world);
        h.o(BUTTON_UP);
    } else if h.o(MOUSE_INSIDE) != 0 {
        cancel_tech(h, ClickModifiers::default(), world);
        h.o(BASE_BUTTON_UP);
    }
}

const GOLDEN: &str = include_str!("../golden_status_button.txt");

/// `build/sc24/sb/driver.cpp 1 5000 golden` (round 22's driver with `CopyData` and `GetHelpString`): per call (L:
/// `ButtonUp`, R: `MouseRButtonUp`, C: `CopyData`, H: `GetHelpString`, the last two's originals the ones before
/// command_panel.rs, a137f1a9^), the new host's ops and answers; the driver checked them against the original's
/// calls.
#[test]
fn golden_status_button() {
    let world = &mut World::new();
    let mut n = 0;
    let mut copies = 0;
    let mut helps = 0;
    for (k, line) in GOLDEN.lines().enumerate() {
        let mut parts = line.split('|');
        let kind = parts.next().unwrap();
        let (ops, payloads) = parts.map(parse_op).unzip();
        let mut h = Replay { ops, payloads, at: 0, line: k + 1, helping: kind == "H" };
        match kind {
            "R" => right_button_up(&mut h, world),
            "H" => {
                let out = help_bytes(&mut h, world);
                assert_eq!(out, h.text_payload(HELP_OUT, out.len()), "line {}: help string", k + 1);
                helps += 1;
            }
            "C" => {
                copy_data(&mut h, world);
                h.o(BASE_COPY_DATA);
                copies += 1;
            }
            _ => button_up(&mut h, world),
        }
        assert_eq!(h.at, h.ops.len(), "line {}: ops missing", k + 1);
        n += 1;
    }
    assert!(n >= 3000 && copies >= 500 && helps >= 500, "{n} cases, {copies} CopyData, {helps} GetHelpString");
}

/// Every message kind is sent somewhere in the golden.
#[test]
fn golden_sends_every_message() {
    let mut seen = std::collections::BTreeSet::new();
    for line in GOLDEN.lines() {
        for f in line.split('|').skip(1) {
            let (v, _) = parse_op(f);
            if v[0] == SEND as i64 {
                seen.insert(v[1]);
            }
        }
    }
    let kinds =
        message_words(ButtonMessage::Unload)[0]..=message_words(ButtonMessage::CancelResearch { five: false })[0];
    for kind in kinds {
        assert!(seen.contains(&kind), "message {kind} never sent in the golden");
    }
}

/// Every op and its answers from a queue (then 0).
#[derive(Default)]
struct Log(Vec<(u32, i64, i64, i64)>, Vec<(u32, i64)>, Vec<ButtonMessage>);

impl Numbered for Log {
    fn op(&mut self, op: u32, a: i64, b: i64, c: i64) -> i64 {
        self.0.push((op, a, b, c));
        self.1.iter().find(|x| x.0 == op).map_or(0, |x| x.1)
    }
    fn read_text(&mut self, len: usize) -> Vec<u8> {
        vec![0; len]
    }
    fn sent(&mut self, message: ButtonMessage) {
        self.2.push(message);
    }
}

#[test]
fn jit_waits_for_the_deathmatch_delay() {
    let world = &mut World::new();
    let clock = |clock: f32| (GAME_CLOCK, clock.to_bits() as i64);
    let answers = |time| vec![(BUTTON, 0x29), (GAME_RESOURCES, 4), clock(time), (WORLD_LONG, 60)];
    let mut h = Log(Vec::new(), answers(59_999.0), Vec::new());
    command_with_modifiers(&mut h, ClickModifiers::default(), world);
    assert!(h.0.contains(&(CHAT_STRING, string_ids::IDS_JUST_IN_TIME_MANUFACTURING_IS_NOT.into(), 0, 0)));
    assert_eq!(h.2, []);
    // at the delay: sent
    let mut h = Log(Vec::new(), answers(60_000.0), Vec::new());
    command_with_modifiers(&mut h, ClickModifiers::default(), world);
    assert_eq!(h.2, [ButtonMessage::JustInTime]);
    assert_eq!(h.0.last().unwrap(), &(SOUND, EESoundID::kSoundButton1 as i64, 0, 0));
}

#[test]
fn a_refusal_waits_for_the_interval() {
    let world = &mut World::new();
    // time 100, last error 0, interval 100: not past it, no chat
    let mut h = Log(Vec::new(), vec![(WORLD_LONG, 100), (TIME, 100)], Vec::new());
    button_up(&mut h, world);
    assert!(h.0.contains(&(SOUND, EESoundID::kSoundButton2 as i64, 0, 0)));
    assert!(!h.0.iter().any(|o| o.0 == CHAT_REASON));
    let mut h = Log(Vec::new(), vec![(WORLD_LONG, 100), (TIME, 101)], Vec::new());
    button_up(&mut h, world);
    assert!(h.0.iter().any(|o| o.0 == CHAT_REASON));
    assert!(h.0.contains(&(SET_LAST_ERROR, 101, 0, 0)));
}

#[test]
fn the_market_buttons() {
    let trade = |button| match Command::from_button(button) {
        Command::Trade(trade) => Some((trade.resource as i64, trade.sell)),
        _ => None,
    };
    assert_eq!(trade(0x5db), None);
    assert_eq!(trade(0x5e4), None);
    let all: Vec<_> = (0x5dc..=0x5e3).map(|button| trade(button).unwrap()).collect();
    assert_eq!(all, [(2, false), (3, false), (4, false), (6, false), (2, true), (3, true), (4, true), (6, true)]);
    // a sale takes 100 of the resource, a purchase its price in gold
    assert_eq!(Trade { resource: Resource::Iron, sell: true }.needs(70), (Resource::Iron, 100));
    assert_eq!(Trade { resource: Resource::Iron, sell: false }.needs(70), (Resource::Gold, 70));
}

/// A button for the HUD's own tests: a command, or a unit to train that can be produced. The pointer is the HUD's,
/// so asking for it fails.
#[derive(Default)]
pub(crate) struct FakeButton {
    pub(crate) command: Option<u32>,
    /// `None`: asking fails.
    pub(crate) shift: Option<bool>,
    pub(crate) messages: Vec<ButtonMessage>,
    pub(crate) produce_counts: Vec<i64>,
}

impl Numbered for FakeButton {
    fn op(&mut self, op: u32, a: i64, _: i64, _: i64) -> i64 {
        match op {
            IS_COMMAND => self.command.is_some().into(),
            BUTTON => self.command.unwrap_or(0).into(),
            CAN_AFFORD_TRADE | NODE_KIND | CLASS_PRESENT => 1,
            DECODE_TRADE => 3,
            NODE_CLASS => 7,
            SHIFT => self.shift.expect("iced owns the modifiers").into(),
            BUTTON_UP | MOUSE_INSIDE | RELEASE_MOUSE => panic!("iced owns the pointer"),
            CAN_PRODUCE => {
                self.produce_counts.push(a);
                1
            }
            _ => 0,
        }
    }
    fn read_text(&mut self, len: usize) -> Vec<u8> {
        vec![0; len]
    }
    fn sent(&mut self, message: ButtonMessage) {
        self.messages.push(message);
    }
}
