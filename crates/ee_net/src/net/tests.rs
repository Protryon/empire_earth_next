//! The message manager's golden (`golden_msgmgr.txt`, recorded by tests/net/ne_msgmgr_test over the Rust side, whose
//! world traces equal the original C++ manager's; the file transfers' calls and ops were taken out with that code): each recorded call is made again on a fresh Rust manager whose host
//! answers from the record, and every op the Rust makes must be the next recorded one, with the same arguments.

use ee_base::engine_message::EngineMessageKind as Kind;
use std::cell::{Cell, RefCell};
use std::collections::VecDeque;
use std::sync::{Arc, Weak};

use crate::net::handles::NetError;
use crate::net::msgmgr::{Host, MsgMgr};
use crate::net::tests_held::{Held, Record};
use ee_base::net_slot::NetSlot;
use ee_net_tcp::plugin::ProtocolError;

/// The record's -1 for no message's number, and 0xff for no slot.
const NONE32: u32 = u32::MAX;
fn slot(slot: Option<NetSlot>) -> u8 {
    NetSlot::to_wire(slot)
}

/// The seat of a number in the record.
fn slot_of(number: u32) -> NetSlot {
    NetSlot::from_wire(number as u8).expect("a seat")
}

const GOLDEN: &str = include_str!("golden_msgmgr.txt");

struct Replay {
    record: Arc<Record>,
}

impl Replay {
    /// The next recorded op, which must be `code` with these arguments: its answer
    fn op(&self, code: u32, a: String, b: String, c: String, d: String) -> String {
        let want = format!("op {code} {a} {b} {c} {d} = ");
        let line = self.record.next().unwrap_or_default();
        assert!(line.starts_with(&want), "expected `{line}`, the Rust made `{want}`");
        line[want.len()..].to_string()
    }
    fn num(&self, code: u32, a: usize, b: usize, c: usize, d: usize) -> i64 {
        self.op(code, a.to_string(), b.to_string(), c.to_string(), d.to_string()).parse().unwrap()
    }
    fn msg(&self, code: u32, m: &Held) -> i64 {
        self.op(code, m.to_string(), "0".into(), "0".into(), "0".into()).parse().unwrap()
    }
}

impl Host for Replay {
    type Msg = Held;
    fn msg_type(&self, m: &Held) -> Option<Kind> {
        Kind::from_byte(self.msg(2, m) as u8)
    }
    fn msg_is_response(&self, sent: &Held, resp: &Held) -> bool {
        self.op(3, sent.to_string(), resp.to_string(), "0".into(), "0".into()) != "0"
    }
    fn msg_slot(&self, m: &Held) -> Option<NetSlot> {
        NetSlot::from_wire(self.msg(4, m) as u8)
    }
    fn msg_send_to(&self, slot: NetSlot, m: &Held) -> Result<(), ProtocolError> {
        match self.op(5, slot.raw().to_string(), m.to_string(), "0".into(), "0".into()).as_str() {
            "0" => Ok(()),
            // the recorded driver's failure
            "5" => Err(ProtocolError::WouldBlock),
            other => panic!("no send answered {other}"),
        }
    }
    fn msg_tick(&self, m: &Held) -> u32 {
        self.msg(6, m) as u32
    }
    fn new_response(&self, kind: Kind, m: &Held) -> Held {
        self.record.message(&self.op(7, kind.byte().to_string(), m.to_string(), "0".into(), "0".into()))
    }
    fn next_tick(&self) -> Option<u32> {
        // the record has the last tick: -2 before the first
        Some(self.num(8, 0, 0, 0, 0) as i32).filter(|&last| last != -2).map(|last| last.wrapping_add(1) as u32)
    }
    fn set_next_tick(&self, tick: u32) {
        self.num(9, tick.wrapping_sub(1) as usize, 0, 0, 0);
    }
    fn cts_processed(&self) -> u32 {
        self.num(10, 0, 0, 0, 0) as u32
    }
    fn avg_physics(&self) -> u32 {
        self.num(11, 0, 0, 0, 0) as u32
    }
    fn process_system_message(&self, m: &Held) {
        self.msg(12, m);
    }
    fn force_ct(&self) {
        self.num(13, 0, 0, 0, 0);
    }
    fn last_ct_message_id(&self) -> Option<u32> {
        Some(self.num(14, 0, 0, 0, 0) as u32).filter(|&number| number != NONE32)
    }
    fn start_send_to_all_and_wait(&self, number: u32, kind: Option<Kind>, timeout: u32, retries: u32) {
        // (the record has one message of the game's, a vote on an edict)
        let kind = kind.map_or(0x41, Kind::byte);
        self.num(15, number as usize, kind.into(), timeout as usize, retries as usize);
    }
    fn time(&self) -> u32 {
        self.num(16, 0, 0, 0, 0) as u32
    }
    fn reset_client_connection(&self, slot: NetSlot) {
        self.num(17, slot.raw().into(), 0, 0, 0);
    }
}

/// One recorded sequence made again: the ops between a call and its result come from the record.
fn replay(sequence: &[&str]) {
    let record = Record::new([]);
    let message = |token: &str| record.message(token);
    let mut mm: Option<MsgMgr<Replay>> = None;
    let mut i = 0;
    while i < sequence.len() {
        let call = sequence[i].strip_prefix("call ").unwrap_or_else(|| panic!("a call, not `{}`", sequence[i]));
        i += 1;
        // the ops up to the result (or to the query's line)
        let mut ops = VecDeque::new();
        while i < sequence.len() && sequence[i].starts_with("op ") {
            ops.push_back(sequence[i].to_string());
            i += 1;
        }
        let m = match &mm {
            Some(m) => m,
            None => {
                assert_eq!(call, "new");
                mm = Some(MsgMgr::new(Replay { record: record.clone() }));
                mm.as_ref().unwrap().register_slot(NetSlot::Host);
                assert_eq!(sequence[i], "ret 0");
                i += 1;
                continue;
            }
        };
        record.set_lines(ops);
        let w: Vec<&str> = call.split(' ').collect();
        let n = |k: usize| -> u32 { w[k].parse::<u64>().unwrap() as u32 };
        let r: u64 = match w[0] {
            "reg" => !m.register_slot(slot_of(n(1))) as u64,
            "unreg" => {
                m.unregister_slot(slot_of(n(1)));
                0
            }
            "send" => u64::from(m.send(&message(w[1]), w[2] == "1").unwrap_or(NONE32)),
            "sendto" => match m.send_to(&message(w[1]), slot_of(n(2)), w[3] == "1") {
                Ok(number) => u64::from(number),
                Err(NetError::Protocol(_)) => 5,
                Err(_) => u64::from(NONE32),
            },
            "saw" => u64::from(m.send_to_all_and_wait(&message(w[1]), n(2), n(3)).unwrap_or(NONE32)),
            "logresp" => {
                m.log_response(&message(w[1]));
                0
            }
            "logtime" => {
                m.log_response_time(slot_of(n(1)), n(2), n(3) as u16);
                0
            }
            "out" => m.outstanding(n(1)) as u64,
            "resend" => {
                if m.resend(n(1)) {
                    0
                } else {
                    0xffff_ffff
                }
            }
            "who" => slot(m.who_has_not_responded(n(1))) as u64,
            "next" => slot(m.who_has_not_responded_next(slot_of(n(1)), n(2))) as u64,
            "query" => {
                let q = format!(
                    "q {} {} {} {} {} {} {}",
                    m.lowest_ct(),
                    m.highest_cpu(),
                    m.highest_response_time(),
                    slot(m.slowest_responder()),
                    slot(m.slowest_client_cpu()),
                    m.num_clients(),
                    m.current_number()
                );
                assert_eq!(sequence[i], q, "the queries after `{call}`");
                i += 1;
                0
            }
            "setnum" => {
                m.set_current_number(n(1));
                0
            }
            "setlow" => {
                m.set_lowest_cts(n(1));
                0
            }
            "force" => {
                m.set_force_ct(w[1] == "1");
                0
            }
            "free" => {
                m.release();
                0
            }
            other => panic!("unknown call `{other}`"),
        };
        assert_eq!(record.next(), None, "after `{call}` the record has an op the Rust did not make");
        assert_eq!(record.kept_too_long(), [] as [usize; 0], "after `{call}` the record had freed them");
        assert_eq!(sequence[i], format!("ret {r}"), "the result of `{call}`");
        i += 1;
    }
    drop(mm);
    assert_eq!(record.held(), [] as [usize; 0], "messages that nobody freed");
}

#[test]
fn the_golden_sequences_replay() {
    let mut sequences: Vec<Vec<&str>> = Vec::new();
    for line in GOLDEN.lines() {
        if line.starts_with("seq ") {
            sequences.push(Vec::new());
        } else {
            sequences.last_mut().unwrap().push(line);
        }
    }
    assert!(sequences.len() >= 100);
    for s in &sequences {
        replay(s);
    }
}

/// A host that answers every read with a default and records the calls that change something.
#[derive(Default)]
struct Log {
    calls: RefCell<Vec<String>>,
    /// Run when a slot's connection is reset: another thread's work in the middle of a call.
    on_reset: RefCell<Option<Box<dyn Fn()>>>,
    /// The slot whose answer to the stored messages is being logged.
    answering: Cell<Option<NetSlot>>,
}

impl Host for Log {
    type Msg = Arc<usize>;
    fn msg_type(&self, _: &Arc<usize>) -> Option<Kind> {
        None
    }
    fn msg_is_response(&self, _: &Arc<usize>, _: &Arc<usize>) -> bool {
        self.answering.get().is_some()
    }
    fn msg_slot(&self, _: &Arc<usize>) -> Option<NetSlot> {
        self.answering.get()
    }
    fn msg_send_to(&self, slot: NetSlot, m: &Arc<usize>) -> Result<(), ProtocolError> {
        self.calls.borrow_mut().push(format!("send {} {m}", slot.raw()));
        Ok(())
    }
    fn msg_tick(&self, _: &Arc<usize>) -> u32 {
        0
    }
    fn new_response(&self, _: Kind, _: &Arc<usize>) -> Arc<usize> {
        Arc::new(99)
    }
    fn next_tick(&self) -> Option<u32> {
        None
    }
    fn set_next_tick(&self, _: u32) {}
    fn cts_processed(&self) -> u32 {
        0
    }
    fn avg_physics(&self) -> u32 {
        0
    }
    fn process_system_message(&self, m: &Arc<usize>) {
        self.calls.borrow_mut().push(format!("system {m}"));
    }
    fn force_ct(&self) {
        self.calls.borrow_mut().push("force ct".to_owned());
    }
    fn last_ct_message_id(&self) -> Option<u32> {
        Some(0)
    }
    fn start_send_to_all_and_wait(&self, _: u32, _: Option<Kind>, _: u32, _: u32) {}
    fn time(&self) -> u32 {
        0
    }
    fn reset_client_connection(&self, _: NetSlot) {
        if let Some(work) = &*self.on_reset.borrow() {
            work();
        }
    }
}

#[test]
fn the_ring_keeps_the_last_fifty_and_release_frees_them() {
    let m = MsgMgr::new(Log::default());
    assert!(m.register_slot(NetSlot::Host));
    assert!(m.register_slot(NetSlot::Client(3)));
    assert!(!m.register_slot(NetSlot::Client(3)));
    let mut sent: Vec<Weak<usize>> = Vec::new();
    for i in 0..60usize {
        let message = Arc::new(1000 + i);
        assert_eq!(m.send(&message, true), Some(i as u32));
        sent.push(Arc::downgrade(&message));
    }
    let kept = || sent.iter().filter_map(Weak::upgrade).map(|message| *message).collect::<Vec<_>>();
    // number 9 left the ring, 10..59 are stored, each still owed by slot 3 (the server's own was logged? no: its
    // response is not one of these messages), so two slots owe each
    assert_eq!(m.outstanding(9), 0);
    assert_eq!(m.outstanding(10), 2);
    assert_eq!(m.who_has_not_responded(59), Some(NetSlot::Client(3)));
    assert_eq!(m.who_has_not_responded_next(NetSlot::Client(3), 59), Some(NetSlot::Host));
    assert_eq!(m.who_has_not_responded_next(NetSlot::Client(7), 59), None);
    assert_eq!(kept(), (1010..1060).collect::<Vec<_>>());
    m.release();
    assert!(kept().is_empty());
}

/// The game takes a slot out without the server's tick lock, so a tick can be sent in the middle of it.
#[test]
fn a_message_sent_while_a_slot_leaves_is_not_owed_by_it() {
    let m = std::rc::Rc::new(MsgMgr::new(Log::default()));
    m.register_slot(NetSlot::Host);
    m.register_slot(NetSlot::Client(3));
    m.register_slot(NetSlot::Client(4));
    let sender = std::rc::Rc::downgrade(&m);
    *m.host.on_reset.borrow_mut() = Some(Box::new(move || {
        let m = sender.upgrade().unwrap();
        m.send(&Arc::new(1000), true);
    }));
    m.unregister_slot(NetSlot::Client(3));
    // the send thread and the game can both ask for the same player
    m.unregister_slot(NetSlot::Client(3));
    assert_eq!(m.num_clients(), 2);
    // the two that are left answer: nobody else is waited for
    m.set_force_ct(true);
    for slot in [NetSlot::Host, NetSlot::Client(4)] {
        m.host.answering.set(Some(slot));
        m.log_response(&Arc::new(99));
    }
    let calls = m.host.calls.borrow();
    assert_eq!(
        calls.iter().filter(|c| c.starts_with("send") || *c == "force ct").collect::<Vec<_>>(),
        ["send 4 1000", "force ct"]
    );
}

/// A message that only the leaving slot had not answered is answered by its leaving.
#[test]
fn a_message_owed_only_by_a_leaving_slot_is_answered() {
    let m = MsgMgr::new(Log::default());
    m.register_slot(NetSlot::Client(3));
    let number = m.send(&Arc::new(1000), true).expect("a number");
    assert_eq!((m.outstanding(number), m.who_has_not_responded(number)), (1, Some(NetSlot::Client(3))));
    m.unregister_slot(NetSlot::Client(3));
    assert_eq!((m.outstanding(number), m.who_has_not_responded(number)), (0, None));
}
