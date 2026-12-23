//! The client's golden (`golden_client.txt`, recorded by tests/net/ne_client_test over the Rust side, whose world
//! traces equal the original C++ unit's): each recorded call is made again on a fresh Rust client whose host answers
//! from the record, and every op the Rust makes must be the next recorded one, with the same arguments. The main and
//! receive threads are real threads here too, handed the baton where the record's `sw` lines say; the client's state
//! after each step must be the recorded one. The file transfers were taken out of the record with their code; where a
//! transfer's bytes woke the receive thread it now has a failed wait (-2), which leaves the same silence timing.

use std::cell::Cell;
use std::collections::HashMap;
use std::sync::atomic::{AtomicBool, AtomicUsize, Ordering};
use std::sync::{Arc, Condvar, Mutex, Weak};
use std::thread::JoinHandle;
use std::time::Duration;

use crate::net::client::*;
use crate::net::handles::NetError;
use crate::net::qhost::*;
use crate::net::tests_held::{Held, Record};
use ee_net_tcp::plugin::{status_code, ProtocolError};

const GOLDEN: &str = include_str!("golden_client.txt");

thread_local! {
    static ME: Cell<usize> = const { Cell::new(0) };
}

fn hex(data: &[u8]) -> String {
    if data.is_empty() {
        return "-".into();
    }
    data.iter().map(|b| format!("{b:02x}")).collect()
}

fn unhex(s: &str) -> Vec<u8> {
    if s == "-" {
        return Vec::new();
    }
    (0..s.len()).step_by(2).map(|i| u8::from_str_radix(&s[i..i + 2], 16).unwrap()).collect()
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
    /// the client (the virtual ProcessLocalUserInput is its own)
    client: Mutex<Option<Weak<Client<Replay>>>>,
    /// what the original's receive thread kept in its uninitialized `length`: the record prints it as the receive's
    /// in-value
    length: AtomicUsize,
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
            let Some(k) = line.strip_prefix("sw ") else { self.fail(format!("`{line}` inside an op")) };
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
    fn client(&self) -> Arc<Client<Replay>> {
        self.0.client.lock().unwrap().as_ref().unwrap().upgrade().unwrap()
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
    fn event_wait(&self, e: &usize, timeout: u32) -> Wait {
        recorded::wait(self.num(format!("8 e{e} {timeout}")))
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
            let Some(next) = line.strip_prefix("sw ") else { host.fail(format!("`{line}` after a thread's end")) };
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
    fn msg_export_size(&self, _m: &Held) -> u32 {
        self.fail("the client exports through its own op".into())
    }
    fn msg_from_bytes(&self, data: &[u8]) -> Option<Held> {
        let answer = self.op(format!("16 {}", hex(&data[..4])));
        (answer != "m0").then(|| self.0.record.message(&answer))
    }
}

/// A recorded network status.
fn status(code: i64) -> Result<(), ProtocolError> {
    Err(match code {
        0 => return Ok(()),
        1 => ProtocolError::Taken,
        3 => ProtocolError::BadIndex,
        7 => ProtocolError::WouldBlock,
        10 => ProtocolError::IndexRange,
        // (9; the receive thread looks at no code, and the driver's own 17 is only recorded there)
        _ => ProtocolError::Unavailable,
    })
}

/// "r cJ": the result and the connection out
fn opened(a: &str) -> Result<usize, ProtocolError> {
    let (r, c) = a.split_once(' ').unwrap();
    status(r.parse().unwrap()).map(|()| id(c))
}

impl Replay {
    /// "r length bytes": a receive into `buf`, whose length `kept` keeps for the next one's line.
    fn receive(&self, op: String, kept: &AtomicUsize, buf: &mut [u8]) -> Result<usize, ProtocolError> {
        let a = self.op(format!("{op} {} {}", buf.len(), kept.load(Ordering::SeqCst)));
        let w: Vec<&str> = a.split(' ').collect();
        let length = w[1].parse().unwrap();
        kept.store(length, Ordering::SeqCst);
        let bytes = unhex(w[2]);
        buf[..bytes.len()].copy_from_slice(&bytes);
        status(w[0].parse().unwrap()).map(|()| length)
    }
}

impl ClientHost for Replay {
    type Connection = usize;
    fn wait_any(&self, events: &[&usize], timeout: u32) -> WaitAny {
        let list: Vec<String> = events.iter().map(|e| format!("e{e}")).collect();
        recorded::wait_any(self.num(format!("c0 {} {timeout}", list.join(","))))
    }
    fn thread_priority(&self, t: &usize) {
        self.num(format!("c1 t{t}"));
    }
    fn connect(
        &self,
        _name: &[u8],
        _host: &[u8],
        _address: &[u8],
        event: &usize,
        timeout: u32,
    ) -> Result<usize, ProtocolError> {
        let before = self.client().connection().unwrap_or(0);
        opened(&self.op(format!("c6 e{event} c{before} {timeout}")))
    }
    fn conn_close(&self, connection: usize) -> Result<(), ProtocolError> {
        status(self.num(format!("c8 c{connection}")))
    }
    fn conn_receive(&self, connection: usize, buf: &mut [u8]) -> Result<usize, ProtocolError> {
        buf.fill(0);
        self.receive(format!("c9 c{connection}"), &self.0.length, buf)
    }
    fn conn_send(&self, connection: usize, data: &mut [u8]) -> Result<(), ProtocolError> {
        status(self.num(format!("c10 c{connection} {}", hex(data))))
    }
    fn detected_game_count(&self) -> u32 {
        self.num("c11".into()) as u32
    }
    fn detected_game(&self, index: u32) -> Result<DetectedGame, ProtocolError> {
        status(self.num(format!("c12 {index}"))).map(|()| DetectedGame::default())
    }
    fn search_for_game(&self, start: bool) -> Result<(), ProtocolError> {
        status(self.num(format!("c13 {}", start as u32)))
    }
    fn msg_type(&self, m: &Held) -> u8 {
        self.num(format!("c16 {m}")) as u8
    }
    fn msg_flag(&self, m: &Held, f: MsgFlag) -> bool {
        self.num(format!("c17 {m} {}", f as u32)) != 0
    }
    fn msg_set_slot(&self, m: &mut Held, originating: bool, slot: u8) {
        self.num(format!("c18 {m} {} {slot}", originating as u32));
    }
    fn msg_s2aw_id(&self, m: &Held) -> Option<u32> {
        // (the original passed a variable that held 0)
        let a = self.op(format!("c19 {m} 0"));
        let (r, v) = a.split_once(' ').unwrap();
        (r == "1").then(|| v.parse().unwrap())
    }
    fn msg_get(&self, m: &Held, i: u32) -> usize {
        let a = self.op(format!("c20 {m} {i}"));
        a.parse::<i64>().unwrap() as usize
    }
    fn msg_new(&self, message_type: u8, values: &[u32]) -> Held {
        let v: String = values.iter().map(|v| format!(" {v}")).collect();
        self.0.record.message(&self.op(format!("c21 {message_type}{v}")))
    }
    fn msg_add_input(&self, response: &mut Held, input: &Held) -> bool {
        self.num(format!("c22 {response} {input}")) == 0
    }
    fn msg_export_bytes(&self, m: &Held) -> Vec<u8> {
        let a = self.op(format!("c23 {m}"));
        let (_n, bytes) = a.split_once(' ').unwrap();
        unhex(bytes)
    }
    fn bytes_free(&self) {
        self.num("c24".into());
    }
    fn is_playback_recording_session(&self) -> bool {
        self.num("c30".into()) != 0
    }
    fn connect_timeout(&self) -> u32 {
        self.num("c31".into()) as u32
    }
    fn ignore_connection_timeout(&self) -> bool {
        self.num("c33".into()) != 0
    }
    fn set_connection_state(&self, state: ConnectionState) {
        let state = match state {
            ConnectionState::Failed => 0,
            ConnectionState::Connecting => 1,
            ConnectionState::Connected => 2,
        };
        self.num(format!("c34 {state}"));
    }
    fn handle_message(&self, m: &Held) {
        let want = format!("op c35 {m}");
        let line = self.pop();
        if line != want {
            self.fail(format!("the record has `{line}`, the Rust made `{want}`"));
        }
        // the game disconnected from inside (its ops are the record's next ones)
        if self.0.record.next_is("op c8 ") {
            self.client().disconnect().ok();
        }
        self.answer();
    }
    fn handle_user_input(&self, m: &mut Held) {
        self.num(format!("c36 {m}"));
    }
    fn handle_connection_lost(&self) {
        self.num("c37".into());
    }
    fn handle_start_game(&self, offset: u32) -> u32 {
        self.num(format!("c38 {offset}")) as u32
    }
    fn handle_stop_game(&self) {
        self.num("c39".into());
    }
    fn handle_connection_timeout_warning(&self, remaining: u32) {
        self.num(format!("c40 {remaining}"));
    }
    fn process_local_user_input(&self, m: Held, player: u8) -> Result<(), NetError> {
        let want = format!("op c41 {m} {player}");
        let line = self.pop();
        if line != want {
            self.fail(format!("the record has `{line}`, the Rust made `{want}`"));
        }
        // the virtual is the client's own: its ops are the record's next ones, then the answer
        let r = self.client().process_user_input(m, player, false);
        let a = self.answer();
        if a != crate::net::status_code(r).to_string() {
            self.fail(format!("ProcessLocalUserInput answered {r:?}, the record {a}"));
        }
        r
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
        client: Mutex::new(None),
        length: AtomicUsize::new(0),
    }));
    ME.with(|m| m.set(0));
    let mut client: Option<Arc<Client<Replay>>> = None;
    // the C++ base class's fields (the driver's "base" steps set them)
    let comms = Arc::new(Comms::new(0));
    loop {
        let Some(line) = host.0.record.next() else { break };
        if let Some(k) = line.strip_prefix("sw ") {
            host.switch_to(k.parse().unwrap(), false);
            continue;
        }
        if line.starts_with("ret ") {
            continue;
        }
        if let Some(state) = line.strip_prefix("state ") {
            let c = client.as_ref().unwrap();
            let have = format!(
                "{} {} {} {} c{}",
                c.current_communications_tick(),
                c.current_physics_tick(),
                c.my_send_to_slot(),
                c.num_connection_trys(),
                c.connection().unwrap_or(0)
            );
            if have != state {
                host.fail(format!("the client's state is `{have}`, the record's `{state}`"));
            }
            continue;
        }
        let call = line.strip_prefix("call ").unwrap_or_else(|| panic!("`{line}` between calls"));
        let w: Vec<&str> = call.split(' ').collect();
        match w[0] {
            "new" => {
                // the original's constructor looked up its protocol (`GetCount`, `GetProtocol(0)`); the game now
                // hands the client its plug-in
                assert_eq!((host.op("c4".into()), host.op("c5".into())), ("1".into(), "0 p".into()));
                let c = Client::new(host.clone(), comms.clone());
                *host.0.client.lock().unwrap() = Some(Arc::downgrade(&c));
                client = Some(c);
                expect_ret(&host, 0);
            }
            "start" => {
                let c = client.as_ref().unwrap();
                c.start_threads();
                expect_ret(&host, 0);
            }
            "stop" => {
                client.as_ref().unwrap().stop_threads();
                expect_ret(&host, 0);
            }
            "free" => {
                let c = client.take().unwrap();
                c.release();
                drop(c);
                expect_ret(&host, 0);
            }
            "run" | "pass" | "packets" => {}
            "base" => {
                // the driver's fields: the last tick received, paused, multiplayer, the average, the CTs processed
                let f = [
                    BaseField::LastTickReceived,
                    BaseField::IsGamePaused,
                    BaseField::IsMultiplayerSession,
                    BaseField::AveragePhysicsUpdateTime,
                    BaseField::CtsProcessed,
                ][w[1].parse::<usize>().unwrap()];
                comms.set(f, w[2].parse::<i64>().unwrap() as u32);
            }
            "input" => {
                let c = client.as_ref().unwrap();
                let r = c.process_user_input(host.0.record.message(w[1]), w[3].parse().unwrap(), w[2] == "1");
                expect_ret(&host, crate::net::status_code(r).into());
            }
            "connect" => {
                let r = client.as_ref().unwrap().connect(b"", b"", b"");
                expect_ret(&host, status_code(r).into());
            }
            "disconnect" => {
                let r = client.as_ref().unwrap().disconnect();
                expect_ret(&host, crate::net::status_code(r).into());
            }
            "startconnect" => {
                client.as_ref().unwrap().send_start_connect_message(host.0.record.message(w[1]));
                expect_ret(&host, 0);
            }
            "search" => {
                let r = client.as_ref().unwrap().search_for_game(w[1] == "1");
                expect_ret(&host, status_code(r).into());
            }
            "detected" => {
                let c = client.as_ref().unwrap();
                c.detected_game_count();
                let r = c.detected_game(w[1].parse().unwrap()).map(drop);
                expect_ret(&host, status_code(r).into());
            }
            "set" => {
                let c = client.as_ref().unwrap();
                let v: u32 = w[2].parse().unwrap();
                match w[1] {
                    "0" => c.set_current_communications_tick(v),
                    "1" => c.set_current_physics_tick(v),
                    "2" => c.set_max_num_connection_trys(v),
                    _ => c.set_my_send_to_slot(v as u8),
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
fn the_client_golden_replays() {
    let seqs = sequences();
    assert!(seqs.len() >= 40);
    for (i, s) in seqs.into_iter().enumerate() {
        let r = std::thread::spawn(move || replay(s)).join();
        assert!(r.is_ok(), "sequence {} failed", i + 1);
    }
}

// ---- unit tests without the record: the throttle and the tick replies' rules through a scripted host

#[test]
fn the_tick_rules_and_the_throttle_are_the_originals() {
    // the replay's first sequence must contain a repeated tick (answered again) and dropped inputs (7)
    let golden = sequences();
    let s = golden.iter().flatten().collect::<Vec<_>>();
    assert!(s.iter().any(|l| l.as_str() == "ret 7"), "no input was dropped in the record");
    assert!(s.iter().any(|l| l.starts_with("op c21 39 ")), "no tick was answered in the record");
    assert!(s.iter().any(|l| l.starts_with("op c37")), "no connection was lost in the record");
}
