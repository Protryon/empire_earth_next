//! UIHotKey's golden (`golden_hotkeyobj.txt`): the first sequences the round-20 driver (`build/ui20`) printed over
//! UIHotKey.cpp/.h at the round's base (a world of the keyboard's entities, their values and presses, the modifier
//! states, the events and forms; two hot keys, A by the default constructor and B copied from A partway), replayed op
//! for op against the Rust objects. Calls on B are numbered 50 higher; the driver's own: 90..92 the inline setters
//! (`SetEnabled`, `SetAlwaysFire`, `SetForm` on hot key b), 99 a digest of both objects.

use std::cell::RefCell;
use std::collections::VecDeque;

use super::*;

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
            slot.as_ref().map_or((0, [0; 3], [0; 4], 0, 0, 0, false, false), |k| k.snapshot());
        h.mix(key as u64);
        for m in modifiers {
            h.mix(m as u64);
        }
        for e in events {
            h.mix(e as u64);
        }
        h.mix(form as u64);
        h.mix(mod_state as u64);
        h.mix(key_count as u64);
        h.mix(enabled as u64 | (always_fire as u64) << 1);
    }
    h.0 as isize
}

fn call_from_u32(call: u32) -> EeUiHotKeyCall {
    match call {
        3 => EeUiHotKeyCall::Release,
        4 => EeUiHotKeyCall::SetEvent,
        5 => EeUiHotKeyCall::SetModifier,
        6 => EeUiHotKeyCall::SetKey,
        7 => EeUiHotKeyCall::CountKeys,
        8 => EeUiHotKeyCall::FireEvents,
        _ => panic!("unexpected hotkey call {call}"),
    }
}

fn dispatch(keys: &[Option<HotKeyRef>; 2], call: u32, a: isize, b: isize) -> isize {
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
                k.set_form(a as *mut c_void);
            }
        }
        99 => return digest(keys),
        _ => {
            let (who, call) = if (50..90).contains(&call) { (1, call - 50) } else { (0, call) };
            let hk = keys[who].clone().expect("hotkey created");
            return hk.call(call_from_u32(call), a, b);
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

fn host_current(_: *mut c_void, op: Op, a: isize, b: isize) -> isize {
    WORLD.with_borrow_mut(|world| match op {
        Op::HkEventCall | Op::HkProcess => {
            world.trace.push_back(format!("op {} {a} {b} 0 0 {ZERO}", op as u32));
            world.trace.push_back(format!("= 0 {ZERO}"));
            0
        }
        _ => world.answers[&(op as u32, a)],
    })
}

fn replay(golden: &str) -> usize {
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
            "new" => keys[0] = Some(EeUiHotKey::new_detached(host_current)),
            "copy" => {
                let src = keys[0].as_ref().expect("source hotkey");
                keys[1] = Some(EeUiHotKey::copy_detached(host_current, src, number(1) as *mut c_void));
            }
            "free" => {
                // Release the events, retaining both snapshots for the next digest as the driver did.
                for key in keys.iter().take(1 + number(1) as usize).flatten() {
                    key.release();
                }
            }
            "call" => {
                let result = dispatch(&keys, number(1) as u32, number(2), number(3));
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
    assert_eq!(replay(GOLDEN), 618);
}

#[test]
#[should_panic(expected = "golden line")]
fn a_changed_keyboard_state_fails() {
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
    replay(&g.join("\n"));
}

#[test]
fn database_slots_and_copies_have_separate_lifetimes() {
    struct File(u32);
    impl HotKeyFile for File {
        fn open(&mut self) {}
        fn read_count(&mut self, count: &mut u32) -> i32 {
            *count = 3;
            0
        }
        fn read_record(&mut self, record: &mut hotkey::DbHotKey) -> i32 {
            record.id = if self.0 < 2 { self.0 as i32 } else { -1 };
            record.key = 37;
            record.modifiers = [42, hotkey::KEY_NONE, hotkey::KEY_NONE];
            self.0 += 1;
            0
        }
        fn close(&mut self) {
            assert_eq!(self.0, 3);
        }
    }
    fn keyboard(_: *mut c_void, op: Op, a: isize, _: isize) -> isize {
        match op {
            Op::HkEntity => a + 1000,
            Op::HkModifierState => 1,
            Op::HkEntityResult => 0,
            _ => panic!("unexpected {op:?}"),
        }
    }

    assert!(table().is_empty());
    assert_eq!(create_all(&mut File(0), keyboard), 0);
    assert_eq!(table().len(), 3);
    assert_ne!(table()[0], 0, "slot zero is populated but reserved");
    for i in [-1, 0, 2, 3, i32::MAX] {
        assert!(database_key(i).is_null());
    }
    let key = database_key(1);
    let src = hotkey(key).unwrap();
    assert_eq!(src.key() as usize, 1037);
    assert_eq!(src.modifier(0) as usize, 1042);
    assert_eq!(src.key_count(), 2);
    let copy = EeUiHotKey::create_copy(keyboard, &src, core::ptr::null_mut());
    delete_all();
    assert!(database_key(1).is_null());
    assert!(hotkey(key).is_none());
    assert_eq!(hotkey(copy).unwrap().key_count(), 2);
    EeUiHotKey::destroy(copy);
    assert!(hotkey(copy).is_none());
}

#[test]
fn release_callbacks_see_the_handle_already_removed() {
    fn host(key: *mut c_void, op: Op, _: isize, call: isize) -> isize {
        assert_eq!(op, Op::HkEventCall);
        let releasing = call == EventCall::Uninitialize as isize || call == EventCall::Dereference as isize;
        assert_eq!(hotkey(key).is_none(), releasing);
        0
    }
    let key = EeUiHotKey::create(host);
    let event = core::ptr::dangling_mut();
    let live = hotkey(key).unwrap();
    live.set_event(HotKeyEvent::JustPressed, event);
    EeUiHotKey::destroy(key);
    assert!(live.event(HotKeyEvent::JustPressed).is_null());
}
