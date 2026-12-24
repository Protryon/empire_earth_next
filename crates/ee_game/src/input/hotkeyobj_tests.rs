//! UIHotKey's golden (`golden_hotkeyobj.txt`): the first sequences the round-20 driver (`build/ui20`) printed over
//! UIHotKey.cpp/.h at the round's base (a world of the keyboard's entities, their values and presses, the modifier
//! states, the events and forms; two hot keys, A by the default constructor and B copied from A partway), replayed op
//! for op against the Rust objects. Calls on B are numbered 50 higher; the driver's own: 90..92 the inline setters
//! (`SetEnabled`, `SetAlwaysFire`, `SetForm` on hot key b), 99 a digest of both objects.

use std::cell::RefCell;
use std::collections::VecDeque;

use super::*;

/// Operations on the keyboard and the attached events. Numeric values are the original replay trace IDs.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Op {
    /// *Pure*: entity `a`'s `GetValue()`.
    Value = 570,
    /// *Pure*: entity `a`'s `JustDoublePressed()`.
    DoublePressed = 571,
    /// *Pure*: entity `a`'s `JustPressed()`.
    JustPressed = 572,
    /// *Pure*: entity `a`'s `JustUnpressed()`.
    JustUnpressed = 573,
    /// *Pure*: `gISKeyboard->GetModifierState()`.
    KeyboardState = 574,
    /// *Pure*: `ISKeyboard::ComputeModifierState(a)`.
    ModifierState = 575,
    /// *Pure*: entity `a`'s `GetIndex()`.
    KeyIndex = 576,
    /// *Pure*: the entity `gISKeyboard->GetEntity(a, ...)` gives (NULL for a code without a key).
    Entity = 577,
    /// Event `a`'s `Uninitialize()` (b 0), `Dereference()` (1), `Reference()` (2) or `Initialize()` (3).
    EventCall = 578,
    /// Event `a`'s `ProcessEvent(the form, this hot key)`.
    Process = 579,
    /// *Pure*: `gISKeyboard->GetEntity(a, ...)`'s result.
    EntityResult = 582,
}

#[derive(Debug)]
struct Trace(fn(Option<HotKey>, Op, isize, isize) -> isize);

/// The event the golden numbers `n` (0: none).
fn event(n: usize) -> Option<UiEvent> {
    (n != 0).then(|| UiEvent::numbered(n))
}

impl Trace {
    fn read(&self, op: Op, arg: usize) -> isize {
        self.0(None, op, arg as isize, 0)
    }
}

impl HotKeyHost for Trace {
    fn event_call(&self, key: HotKey, event: &UiEvent, call: EventCall) {
        self.0(Some(key), Op::EventCall, event.number() as isize, call as isize);
    }
    fn process(&self, key: HotKey, event: &UiEvent, _sim_world: &mut ee_sim::World) {
        self.0(Some(key), Op::Process, event.number() as isize, 0);
    }
    fn binding(&self, scan: ScanCode) -> Result<usize, InputError> {
        let entity = self.read(Op::Entity, scan.0 as usize) as usize;
        if self.read(Op::EntityResult, scan.0 as usize) == 0 {
            Ok(entity)
        } else {
            // the recorded failure, which gave no entity
            assert_eq!(entity, 0);
            Err(InputError::BeyondEnd)
        }
    }
    fn modifier_state(&self, scan: ScanCode) -> u32 {
        self.read(Op::ModifierState, scan.0 as usize) as u32
    }
    fn keyboard_state(&self) -> u32 {
        self.read(Op::KeyboardState, 0) as u32
    }
    fn key_index(&self, handle: usize) -> ScanCode {
        ScanCode(self.read(Op::KeyIndex, handle) as u32)
    }
    fn value(&self, handle: usize) -> i32 {
        self.read(Op::Value, handle) as i32
    }
    fn key_test(&self, handle: usize, event: HotKeyEvent) -> bool {
        match event {
            HotKeyEvent::DoublePressed => self.read(Op::DoublePressed, handle) != 0,
            HotKeyEvent::JustPressed => self.read(Op::JustPressed, handle) != 0,
            HotKeyEvent::Pressed => self.value(handle) > 0,
            HotKeyEvent::JustUnpressed => self.read(Op::JustUnpressed, handle) != 0,
        }
    }
}

const GOLDEN: &str = include_str!("golden_hotkeyobj.txt");

struct Fnv(u32);

impl Fnv {
    fn mix(&mut self, v: u64) {
        for i in 0..8 {
            self.0 = (self.0 ^ ((v >> (i * 8)) as u8) as u32).wrapping_mul(16777619);
        }
    }
}

fn digest(keys: &[Option<HotKeyRef>; 2]) -> isize {
    let mut h = Fnv(2166136261);
    for slot in keys {
        let (key, modifiers, events, form, mod_state, key_count, enabled, always_fire) =
            slot.as_ref().map_or((0, [0; 3], [0; 4], None, 0, 0, false, false), |k| k.snapshot());
        h.mix(key as u64);
        for m in modifiers {
            h.mix(m as u64);
        }
        for e in events {
            h.mix(e as u64);
        }
        h.mix(FormKey::word(form) as u64);
        h.mix(mod_state as u64);
        h.mix(key_count as u64);
        h.mix(enabled as u64 | (always_fire as u64) << 1);
    }
    h.0 as isize
}

fn dispatch(keys: &[Option<HotKeyRef>; 2], call: u32, a: isize, b: isize, sim_world: &mut ee_sim::World) -> isize {
    match call {
        90 => {
            if let Some(k) = keys[b as usize].as_ref() {
                k.set_enabled(a != 0);
            }
        }
        91 => {
            if let Some(k) = keys[b as usize].as_ref() {
                k.set_always_fire(a != 0);
            }
        }
        92 => {
            if let Some(k) = keys[b as usize].as_ref() {
                k.set_form(FormKey::from_word(a as usize));
            }
        }
        99 => return digest(keys),
        _ => {
            let (who, call) = if (50..90).contains(&call) { (1, call - 50) } else { (0, call) };
            let hk = keys[who].clone().expect("hotkey created");
            match call {
                3 => hk.release(),
                4 => {
                    let e = match a {
                        0 => HotKeyEvent::DoublePressed,
                        1 => HotKeyEvent::JustPressed,
                        2 => HotKeyEvent::Pressed,
                        _ => HotKeyEvent::JustUnpressed,
                    };
                    hk.set_event(e, event(b as usize));
                }
                5 => hk.set_modifier(a as u32, b as usize),
                6 => hk.set_key(a as u32),
                7 => hk.count_keys(),
                8 => return hk.fire_events(sim_world) as isize,
                _ => panic!("unexpected hotkey call {call}"),
            }
        }
    }
    0
}

// The driver answers keyboard queries with its last `set` and records event calls in order.
// No hotkey operation writes floats or returns a nonzero event result.
#[derive(Default)]
struct World {
    answers: BTreeMap<(u32, isize), isize>,
    trace: VecDeque<String>,
}

thread_local! {
    static WORLD: RefCell<World> = RefCell::default();
}

const ZERO: &str = "00000000 00000000 00000000 00000000";

fn host_current(_: Option<HotKey>, op: Op, a: isize, b: isize) -> isize {
    WORLD.with_borrow_mut(|world| match op {
        Op::EventCall | Op::Process => {
            world.trace.push_back(format!("op {} {a} {b} 0 0 {ZERO}", op as u32));
            world.trace.push_back(format!("= 0 {ZERO}"));
            0
        }
        _ => world.answers[&(op as u32, a)],
    })
}

fn replay(golden: &str, sim_world: &mut ee_sim::World) -> usize {
    let mut keys = [None::<HotKeyRef>, None];
    let mut checked = 0;
    for (i, line) in golden.lines().enumerate() {
        let w: Vec<_> = line.split_ascii_whitespace().collect();
        let number = |at: usize| w[at].parse::<isize>().unwrap();
        if let Some(actual) = WORLD.with_borrow_mut(|world| world.trace.pop_front()) {
            assert_eq!(actual, line, "golden line {}", i + 1);
            checked += usize::from(w[0] != "=");
            continue;
        }
        match w[0] {
            "seq" => WORLD.with_borrow_mut(|world| world.answers.clear()),
            "set" => WORLD.with_borrow_mut(|world| {
                world.answers.insert((number(1) as u32, number(2)), number(3));
            }),
            "new" => keys[0] = Some(EeUiHotKey::new_detached(&Trace(host_current))),
            "copy" => {
                let src = keys[0].as_ref().expect("source hotkey");
                keys[1] =
                    Some(EeUiHotKey::copy_detached(&Trace(host_current), src, FormKey::from_word(number(1) as usize)));
            }
            "free" => {
                // Release the events, retaining both snapshots for the next digest as the driver did.
                for key in keys.iter().take(1 + number(1) as usize).flatten() {
                    key.release();
                }
            }
            "call" => {
                let result = dispatch(&keys, number(1) as u32, number(2), number(3), sim_world);
                WORLD.with_borrow_mut(|world| world.trace.push_back(format!("ret {result} {ZERO}")));
            }
            _ => panic!("golden line {}: unexpected {line}", i + 1),
        }
    }
    WORLD.with_borrow(|world| assert!(world.trace.is_empty(), "golden line after end"));
    checked
}

#[test]
fn golden_replays() {
    let sim_world = &mut ee_sim::World::new();
    assert_eq!(replay(GOLDEN, sim_world), 618);
}

#[test]
#[should_panic(expected = "golden line")]
fn a_changed_keyboard_state_fails() {
    let sim_world = &mut ee_sim::World::new();
    // every keyboard modifier state one higher: the fires that passed the state test no longer do
    let g: Vec<String> = GOLDEN
        .lines()
        .map(|l| match l.strip_prefix("set 574 0 ") {
            Some(rest) => {
                let w: Vec<&str> = rest.split(' ').collect();
                format!("set 574 0 {} {}", w[0].parse::<u32>().unwrap() + 1, w[1..].join(" "))
            }
            None => l.to_string(),
        })
        .collect();
    replay(&g.join("\n"), sim_world);
}

#[test]
fn database_slots_and_copies_have_separate_lifetimes() {
    struct File(u32);
    impl HotKeyFile for File {
        fn open(&mut self) {}
        fn read_count(&mut self) -> fs::Result<u32> {
            Ok(3)
        }
        fn read_record(&mut self, record: &mut hotkey::HotKeyRecord) -> fs::Result<()> {
            let id = if self.0 < 2 { self.0 as i32 } else { -1 };
            record[4..8].copy_from_slice(&id.to_le_bytes());
            if self.0 == 0 {
                record[108..112].copy_from_slice(&42_u32.to_le_bytes());
                record[112..116].copy_from_slice(&keys::KEY_NONE.to_le_bytes());
                record[116..120].copy_from_slice(&keys::KEY_NONE.to_le_bytes());
                record[120..].copy_from_slice(&37_u32.to_le_bytes());
            }
            // A short second read updates only the ID. The previous binding must survive.
            self.0 += 1;
            fs::Error::check(if self.0 == 2 { 9 } else { 0 })
        }
        fn close(&mut self) {
            assert_eq!(self.0, 3);
        }
    }
    fn keyboard(_: Option<HotKey>, op: Op, a: isize, _: isize) -> isize {
        match op {
            Op::Entity => a + 1000,
            Op::ModifierState => 1,
            Op::EntityResult => 0,
            _ => panic!("unexpected {op:?}"),
        }
    }

    assert!(with(|keys| keys.table.is_empty()));
    assert_eq!(create_all(&mut File(0), &Trace(keyboard)), Ok(()));
    assert_eq!(with(|keys| keys.table.len()), 3);
    assert!(with(|keys| keys.table[0].is_some()), "slot zero is populated but reserved");
    for i in [-1, 0, 2, 3, i32::MAX] {
        assert_eq!(database_key(i), None);
    }
    let key = database_key(1).unwrap();
    let src = hotkey(key).unwrap();
    assert_eq!(src.key(), 1037);
    assert_eq!(src.modifier(0), 1042);
    assert_eq!(src.key_count(), 2);
    let copy = EeUiHotKey::create_copy(&Trace(keyboard), &src, None);
    delete_all();
    assert_eq!(database_key(1), None);
    assert!(hotkey(key).is_none());
    assert_eq!(hotkey(copy).unwrap().key_count(), 2);
    EeUiHotKey::destroy(copy);
    assert!(hotkey(copy).is_none());
}

#[test]
fn release_callbacks_see_the_handle_already_removed() {
    fn host(key: Option<HotKey>, op: Op, _: isize, call: isize) -> isize {
        assert_eq!(op, Op::EventCall);
        let releasing = call == EventCall::Uninitialize as isize || call == EventCall::Dereference as isize;
        assert_eq!(hotkey(key.unwrap()).is_none(), releasing);
        0
    }
    let key = EeUiHotKey::create(&Trace(host));
    let live = hotkey(key).unwrap();
    live.set_event(HotKeyEvent::JustPressed, event(1));
    EeUiHotKey::destroy(key);
    assert_eq!(live.event(HotKeyEvent::JustPressed), None);
}

#[test]
fn temporary_key_is_registered_with_its_form_and_binding() {
    fn keyboard(_: Option<HotKey>, op: Op, a: isize, _: isize) -> isize {
        match op {
            Op::Entity => a + 1000,
            Op::EntityResult => 0,
            _ => panic!("unexpected {op:?}"),
        }
    }
    let handle = EeUiHotKey::create_bound(&Trace(keyboard), FormKey::from_word(23), ScanCode(37));
    let key = hotkey(handle).unwrap();
    assert_eq!((key.form(), key.key(), key.key_count()), (FormKey::from_word(23), 1037, 1));
    assert!(!key.always_fire());
    key.set_always_fire(true);
    assert!(key.always_fire());
    EeUiHotKey::destroy(handle);
    assert!(hotkey(handle).is_none());
    assert!(display_name(handle).is_empty());
}

/// Exercise the real keyboard through the default host, including modifier and held-key state.
#[test]
fn shift_and_a_dispatch_press_hold_and_release_on_the_system_keyboard() {
    let sim_world = &mut ee_sim::World::new();
    use ee_base::input::DeviceEvent;
    let key_event = |scan_code, down| system::handle_event(DeviceEvent::Key { scan_code, down });

    system::initialize(false, None, 250);
    struct Shutdown;
    impl Drop for Shutdown {
        fn drop(&mut self) {
            system::shutdown();
        }
    }
    let _shutdown = Shutdown;
    let k = system::keyboard().unwrap();
    #[derive(Debug)]
    struct Events(std::sync::Mutex<Vec<usize>>);
    impl HotKeyHost for Events {
        fn process(&self, _: HotKey, event: &UiEvent, _sim_world: &mut ee_sim::World) {
            self.0.lock().unwrap().push(event.number());
        }
    }
    static EVENTS: Events = Events(std::sync::Mutex::new(Vec::new()));
    let key = EeUiHotKey::new_detached(&EVENTS);
    key.set_modifier(0xe1, 0);
    key.set_key(0x1e);
    key.set_event(HotKeyEvent::JustPressed, event(17));
    key.set_event(HotKeyEvent::Pressed, event(18));
    key.set_event(HotKeyEvent::JustUnpressed, event(19));
    assert_eq!(key.key_count(), 2);
    k.resume_at(0);
    key_event(0x36, true);
    k.refresh_at(10);
    assert!(!key.fire_events(sim_world));
    key_event(0x1e, true);
    k.refresh_at(20);
    assert_eq!(EVENTS.value(key.modifier(0)), 1);
    assert_eq!(EVENTS.value(key.key()), 1);
    assert_eq!(EVENTS.keyboard_state(), 1);
    assert!(key.fire_events(sim_world));
    k.refresh_at(30);
    assert!(key.fire_events(sim_world));
    key.set_enabled(false);
    k.refresh_at(40);
    assert!(!key.fire_events(sim_world));
    key.set_enabled(true);
    key_event(0x1e, false);
    k.refresh_at(50);
    assert!(key.fire_events(sim_world));
    k.refresh_at(60);
    assert!(!key.fire_events(sim_world));
    assert_eq!(*EVENTS.0.lock().unwrap(), [17, 18, 19]);
    key.release();
}
