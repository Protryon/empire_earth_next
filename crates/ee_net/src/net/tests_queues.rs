//! The lag simulator's golden (`golden_queues.txt`, recorded by tests/net/ne_queues_test over the Rust side, whose world
//! traces equal the original C++ units'; the message recorder's calls and thread, recorded with it, were taken out with
//! the recorder): each recorded call is made again on a fresh Rust object whose host answers from the record, and every
//! op the Rust makes must be the next recorded one, with the same arguments. The lag threads are real threads here too,
//! handed the baton where the record's `sw` lines say.

use std::cell::Cell;
use std::collections::HashMap;
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Arc, Condvar, Mutex};
use std::thread::JoinHandle;
use std::time::Duration;

use crate::net::handles::{status_code, NetError};
use crate::net::lagloss::LagLoss;
use crate::net::qhost::*;
use crate::net::tests_held::{Held, Record};
use ee_net_tcp::plugin::ProtocolError;

const GOLDEN: &str = include_str!("golden_queues.txt");

thread_local! {
    static ME: Cell<usize> = const { Cell::new(0) };
}

fn hex(data: &[u8]) -> String {
    if data.is_empty() {
        return "-".into();
    }
    data.iter().map(|b| format!("{b:02x}")).collect()
}

fn id(tok: &str) -> usize {
    tok[1..].parse().unwrap()
}

struct Shared {
    record: Arc<Record>,
    baton: Mutex<usize>,
    turn: Condvar,
    threads: Mutex<HashMap<usize, JoinHandle<()>>>,
    /// a thread found the Rust off the record: every waiter gives up
    failed: AtomicBool,
}

#[derive(Clone)]
struct Replay(Arc<Shared>);

impl Replay {
    fn pop(&self) -> String {
        let line = self.0.record.next();
        line.unwrap_or_else(|| self.fail("the record ended".into()))
    }
    fn fail(&self, why: String) -> ! {
        self.0.failed.store(true, Ordering::SeqCst);
        self.0.turn.notify_all();
        panic!("{why}");
    }
    /// Until the baton is `me`'s (a failure elsewhere, or a minute without it, fails this thread too)
    fn wait_for(&self, me: usize) {
        let mut b = self.0.baton.lock().unwrap();
        let mut waited = 0;
        while *b != me {
            if self.0.failed.load(Ordering::SeqCst) || waited > 600 {
                drop(b);
                self.fail(format!("thread {me} never got the baton back"));
            }
            b = self.0.turn.wait_timeout(b, Duration::from_millis(100)).unwrap().0;
            waited += 1;
        }
    }
    /// The baton to thread `k`; back when it is this thread's again (never for a thread whose body ended).
    fn switch_to(&self, k: usize, done: bool) {
        let me = ME.with(|m| m.get());
        {
            let mut b = self.0.baton.lock().unwrap();
            *b = k;
            self.0.turn.notify_all();
        }
        if !done {
            self.wait_for(me);
        }
    }
    /// The next recorded op, which must be `args`: its answer (the switches before it followed).
    fn op(&self, args: String) -> String {
        let want = format!("op {args}");
        let line = self.pop();
        if line != want {
            self.fail(format!("the record has `{line}`, the Rust made `{want}`"));
        }
        self.answer()
    }
    fn answer(&self) -> String {
        loop {
            let line = self.pop();
            if let Some(answer) = line.strip_prefix("= ") {
                return answer.to_string();
            }
            let k = line.strip_prefix("sw ").unwrap_or_else(|| panic!("`{line}` inside an op"));
            self.switch_to(k.parse().unwrap(), false);
        }
    }
    /// No message lives on that the record had freed by now.
    fn nothing_kept_too_long(&self) {
        let kept = self.0.record.kept_too_long();
        if !kept.is_empty() {
            self.fail(format!("the record had freed the messages {kept:?}"));
        }
    }
    fn num(&self, args: String) -> i64 {
        self.op(args).parse().unwrap()
    }
}

impl QHost for Replay {
    type Event = usize;
    type Thread = usize;
    type Msg = Held;
    fn time(&self) -> u32 {
        self.num("0".into()) as u32
    }
    fn verify(&self, unit: u32, line: u32) {
        self.num(format!("1 {unit} {line}"));
    }
    fn round_to_nearest(&self) {
        self.num("3".into());
    }
    fn event_new(&self) -> usize {
        id(&self.op("4".into()))
    }
    fn event_free(&self, e: &usize) {
        self.num(format!("5 e{e}"));
    }
    fn event_set(&self, e: &usize) {
        self.num(format!("6 e{e}"));
    }
    fn event_clear(&self, e: &usize) {
        self.num(format!("7 e{e}"));
    }
    fn event_wait(&self, e: &usize, timeout: Option<Duration>) -> Wait {
        recorded::wait(self.num(format!("8 e{e} {}", recorded::timeout(timeout))))
    }
    fn thread_new(&self, kind: u32, _name: &str, body: ThreadBody) -> Option<usize> {
        let answer = self.op(format!("9 {kind}"));
        let (t, r) = answer.split_once(' ').unwrap();
        let k = id(t);
        let host = self.clone();
        let handle = std::thread::spawn(move || {
            ME.with(|m| m.set(k));
            host.wait_for(k);
            body();
            let end = host.pop();
            if end != "end" {
                host.fail(format!("`{end}` where the thread ended"));
            }
            let line = host.pop();
            let next = line.strip_prefix("sw ").unwrap_or_else(|| panic!("`{line}` after a thread's end"));
            host.switch_to(next.parse().unwrap(), true);
        });
        self.0.threads.lock().unwrap().insert(k, handle);
        (r == "0").then_some(k)
    }
    fn thread_name(&self, t: &usize, name: &str) {
        self.num(format!("10 t{t} {name}"));
    }
    fn thread_free(&self, t: usize) {
        self.num(format!("11 t{t}"));
        let handle = self.0.threads.lock().unwrap().remove(&t);
        if let Some(h) = handle {
            h.join().unwrap();
        }
    }
    fn msg_export_size(&self, m: &Held) -> u32 {
        self.num(format!("14 {m}")) as u32
    }
    fn msg_from_bytes(&self, data: &[u8]) -> Option<Held> {
        let answer = self.op(format!("16 {}", hex(data)));
        (answer != "m0").then(|| self.0.record.message(&answer))
    }
}

impl LagHost for Replay {
    fn received(&self, m: Held) {
        self.num(format!("17 0 {m}"));
    }
    fn send(&self, m: Held) -> Result<(), NetError> {
        match self.num(format!("17 1 {m}")) {
            0 => Ok(()),
            7 => Err(NetError::Protocol(ProtocolError::WouldBlock)),
            other => self.fail(format!("a send answered {other}")),
        }
    }
}

fn expect_ret(host: &Replay, r: i64) {
    let line = host.pop();
    if line != format!("ret {r}") {
        host.fail(format!("the record has `{line}`, the Rust returned {r}"));
    }
    host.nothing_kept_too_long();
}

/// One recorded sequence made again: its calls, in order, on the main replay thread.
fn replay(lines: Vec<String>) {
    let host = Replay(Arc::new(Shared {
        record: Record::new(lines),
        baton: Mutex::new(0),
        turn: Condvar::new(),
        threads: Mutex::new(HashMap::new()),
        failed: AtomicBool::new(false),
    }));
    ME.with(|m| m.set(0));
    let mut lag: Option<Arc<LagLoss<Replay>>> = None;
    while let Some(line) = host.0.record.next() {
        if let Some(k) = line.strip_prefix("sw ") {
            host.switch_to(k.parse().unwrap(), false);
            continue;
        }
        if line.starts_with("ret ") {
            continue;
        }
        let call = line.strip_prefix("call ").unwrap_or_else(|| panic!("`{line}` between calls"));
        let w: Vec<&str> = call.split(' ').collect();
        let msg = |t: &str| host.0.record.message(t);
        match w[..] {
            ["new"] => {
                let l = Arc::new(LagLoss::new(host.clone()));
                l.disable_lag(false);
                l.disable_receive_loss();
                l.disable_send_loss();
                lag = Some(l);
                expect_ret(&host, 0);
            }
            ["free"] => {
                let l = lag.take().unwrap();
                l.release();
                drop(l);
                expect_ret(&host, 0);
            }
            ["run"] | ["pass", _] => {}
            // the original's NULL message, which it passed over: a caller has a message now or makes no call
            ["ll", "process" | "send", "m0"] => expect_ret(&host, 0),
            ["ll", "process", m] => {
                lag.as_ref().unwrap().process(msg(m));
                expect_ret(&host, 0);
            }
            ["ll", "send", m] => {
                let r = lag.as_ref().unwrap().send(msg(m));
                expect_ret(&host, status_code(r).into());
            }
            ["ll", "enablelag", a, b] => {
                let l = lag.as_ref().unwrap();
                l.enable_lag(a.parse().unwrap(), b.parse().unwrap());
                expect_ret(&host, 0);
            }
            ["ll", "disablelag", f] => {
                lag.as_ref().unwrap().disable_lag(f == "1");
                expect_ret(&host, 0);
            }
            ["ll", "loss", kind, p] => {
                let l = lag.as_ref().unwrap();
                let p: f32 = p.parse().unwrap();
                match kind {
                    "0" => l.enable_receive_loss(p),
                    "1" => l.enable_send_loss(p),
                    "2" => l.disable_receive_loss(),
                    _ => l.disable_send_loss(),
                }
                expect_ret(&host, 0);
            }
            _ => panic!("unknown call `{call}`"),
        }
    }
    assert!(host.0.threads.lock().unwrap().is_empty(), "a thread was never freed");
    assert!(!host.0.failed.load(Ordering::SeqCst));
    assert_eq!(host.0.record.held(), [] as [usize; 0], "messages that nobody freed");
}

fn sequences() -> Vec<Vec<String>> {
    let mut out: Vec<Vec<String>> = Vec::new();
    for line in GOLDEN.lines() {
        if line.starts_with("seq ") {
            out.push(Vec::new());
        } else {
            out.last_mut().unwrap().push(line.to_string());
        }
    }
    out
}

#[test]
fn the_golden_replays() {
    let seqs = sequences();
    assert!(seqs.len() >= 50);
    for (i, s) in seqs.into_iter().enumerate() {
        let r = std::thread::spawn(move || replay(s)).join();
        assert!(r.is_ok(), "sequence {} failed", i + 1);
    }
}

// ---- unit tests without the record

#[derive(Default)]
struct Log {
    ops: Mutex<Vec<String>>,
    clock: Mutex<u32>,
}

#[derive(Clone, Default)]
struct Plain(Arc<Log>);

impl Plain {
    fn log(&self, s: String) {
        self.0.ops.lock().unwrap().push(s);
    }
}

impl QHost for Plain {
    type Event = usize;
    type Thread = usize;
    type Msg = usize;
    fn time(&self) -> u32 {
        *self.0.clock.lock().unwrap()
    }
    fn verify(&self, _unit: u32, line: u32) {
        self.log(format!("verify {line}"));
    }
    fn round_to_nearest(&self) {}
    fn event_new(&self) -> usize {
        1
    }
    fn event_free(&self, _e: &usize) {}
    fn event_set(&self, e: &usize) {
        self.log(format!("set {e}"));
    }
    fn event_clear(&self, _e: &usize) {}
    fn event_wait(&self, _e: &usize, _timeout: Option<Duration>) -> Wait {
        Wait::Set
    }
    fn thread_new(&self, _kind: u32, _name: &str, body: ThreadBody) -> Option<usize> {
        // (a thread that runs on and does nothing: a body dropped is a thread that did not start)
        std::mem::forget(body);
        Some(9)
    }
    fn thread_name(&self, _t: &usize, name: &str) {
        self.log(format!("name {name}"));
    }
    fn thread_free(&self, _t: usize) {}
    fn msg_export_size(&self, _m: &usize) -> u32 {
        3
    }
    fn msg_from_bytes(&self, data: &[u8]) -> Option<usize> {
        self.log(format!("message {}", hex(data)));
        None
    }
}

impl LagHost for Plain {
    fn received(&self, m: usize) {
        self.log(format!("received {m}"));
    }
    fn send(&self, m: usize) -> Result<(), NetError> {
        self.log(format!("send {m}"));
        Ok(())
    }
}

#[test]
fn lagged_messages_sort_after_equal_times() {
    let host = Plain::default();
    let l = Arc::new(LagLoss::new(host.clone()));
    l.enable_lag(50, 50);
    *host.0.clock.lock().unwrap() = 100;
    l.process(1);
    *host.0.clock.lock().unwrap() = 90;
    l.process(2);
    *host.0.clock.lock().unwrap() = 100;
    l.process(3);
    assert_eq!(l.lagged(), vec![(140, 2), (150, 1), (150, 3)]);
}

#[test]
fn the_loss_roll_is_the_original_expression() {
    // seed 1: the first draw 0x269ec3 + 0x343fd = 2,745,024 / 2^31 = 0.00127823..; * 99 + 1 = 1.1265..
    let host = Plain::default();
    *host.0.clock.lock().unwrap() = 1;
    let l = LagLoss::new(host.clone());
    l.enable_send_loss(1.13);
    assert_eq!(l.send(5), Ok(()));
    l.enable_send_loss(1.12);
    // the second draw is far larger: sent
    assert_eq!(l.send(6), Ok(()));
    let ops = host.0.ops.lock().unwrap().clone();
    assert_eq!(ops, ["send 6"]);
}
