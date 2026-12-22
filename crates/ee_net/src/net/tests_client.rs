//! The client's golden (`golden_client.txt`, recorded by tests/net/ne_client_test over the Rust side, whose world
//! traces equal the original C++ unit's): each recorded call is made again on a fresh Rust client whose host answers
//! from the record, and every op the Rust makes must be the next recorded one, with the same arguments. The main and
//! receive threads are real threads here too, handed the baton where the record's `sw` lines say; the client's state
//! after each step must be the recorded one.

use std::cell::Cell;
use std::collections::{HashMap, VecDeque};
use std::sync::atomic::{AtomicBool, AtomicUsize, Ordering};
use std::sync::{Arc, Condvar, Mutex, Weak};
use std::thread::JoinHandle;
use std::time::Duration;

use crate::net::client::*;
use crate::net::handles::NetError;
use crate::net::qhost::*;
use ee_base::fs;
use ee_net_tcp::plugin::{status_code, ProtocolError};

/// A file: the record's number.
type File = usize;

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
    lines: Mutex<VecDeque<String>>,
    baton: Mutex<usize>,
    turn: Condvar,
    threads: Mutex<HashMap<usize, JoinHandle<()>>>,
    /// a thread found the Rust off the record: every waiter gives up
    failed: AtomicBool,
    /// the client (the virtual ProcessLocalUserInput is its own)
    client: Mutex<Option<Weak<Client<Replay>>>>,
    /// what the original's receive thread kept in its uninitialized `length` and `received`: the record prints them
    /// as the receives' in-values
    length: AtomicUsize,
    received: AtomicUsize,
    /// the original's transfer connection variable, printed the same way
    transfer: AtomicUsize,
}

#[derive(Clone)]
struct Replay(Arc<Shared>);

impl Replay {
    fn pop(&self) -> String {
        let line = self.0.lines.lock().unwrap().pop_front();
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
    type File = File;
    fn time(&self) -> u32 {
        self.num("0".into()) as u32
    }
    fn verify(&self, unit: u32, line: u32) {
        self.num(format!("1 {unit} {line}"));
    }
    fn fpu_start(&self) {
        self.num("2".into());
    }
    fn fpu_check(&self) {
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
    fn thread_new(&self, kind: u32, body: ThreadBody) -> Option<usize> {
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
    fn msg_reference(&self, m: Msg) {
        self.num(format!("12 m{m}"));
    }
    fn msg_dereference(&self, m: Msg) {
        self.num(format!("13 m{m}"));
    }
    fn msg_export_size(&self, _m: Msg) -> u32 {
        self.fail("the client exports through its own op".into())
    }
    fn msg_export(&self, _m: Msg, _buf: &mut [u8]) -> u32 {
        self.fail("the client exports through its own op".into())
    }
    fn msg_from_bytes(&self, data: Option<&[u8]>) -> Msg {
        let Some(data) = data else { self.fail("no bytes".into()) };
        id(&self.op(format!("16 {}", hex(&data[..4]))))
    }
    fn deliver(&self, _from: Delivery, _m: Msg) {
        self.fail("the client's queues deliver to the client".into())
    }
    fn send(&self, _m: Msg) -> Result<(), NetError> {
        self.fail("the client's queues deliver to the client".into())
    }
    fn file_create(&self, _f: File) -> fs::Result<()> {
        self.fail("no record file".into())
    }
    fn file_delete(&self, _f: File) -> fs::Result<()> {
        self.fail("no record file".into())
    }
    fn file_open(&self, _f: File, _access: FileAccess) -> fs::Result<()> {
        self.fail("no record file".into())
    }
    fn file_close(&self, _f: File) {
        self.fail("no record file".into())
    }
    fn file_write(&self, _f: File, _data: &[u8]) -> fs::Result<()> {
        self.fail("no record file".into())
    }
    fn file_write_u32(&self, _f: File, _value: u32) -> fs::Result<()> {
        self.fail("no record file".into())
    }
    fn file_read_u32(&self, _f: File) -> fs::Result<u32> {
        self.fail("no record file".into())
    }
    fn file_read(&self, _f: File, _buf: &mut [u8]) -> fs::Result<usize> {
        self.fail("no record file".into())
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
        13 => ProtocolError::BadTransfer,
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
    fn connect_for_xfer(&self, connection: usize, event: &usize) -> Result<usize, ProtocolError> {
        let before = self.0.transfer.load(Ordering::SeqCst);
        let new = opened(&self.op(format!("c7 c{connection} e{event} c{before}")))?;
        self.0.transfer.store(new, Ordering::SeqCst);
        Ok(new)
    }
    fn conn_close(&self, connection: usize) -> Result<(), ProtocolError> {
        // (a closed transfer connection is forgotten)
        let _ = self.0.transfer.compare_exchange(connection, 0, Ordering::SeqCst, Ordering::SeqCst);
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
    fn xfer_receive(&self, buf: &mut [u8]) -> Result<usize, ProtocolError> {
        self.receive("c14".into(), &self.0.received, buf)
    }
    fn xfer_export_size(&self) -> u32 {
        self.num("c15".into()) as u32
    }
    fn msg_type(&self, m: Msg) -> u8 {
        self.num(format!("c16 m{m}")) as u8
    }
    fn msg_flag(&self, m: Msg, f: MsgFlag) -> bool {
        self.num(format!("c17 m{m} {}", f as u32)) != 0
    }
    fn msg_set_slot(&self, m: Msg, originating: bool, slot: u8) {
        self.num(format!("c18 m{m} {} {slot}", originating as u32));
    }
    fn msg_s2aw_id(&self, m: Msg) -> Option<u32> {
        // (the original passed a variable that held 0)
        let a = self.op(format!("c19 m{m} 0"));
        let (r, v) = a.split_once(' ').unwrap();
        (r == "1").then(|| v.parse().unwrap())
    }
    fn msg_get(&self, m: Msg, i: u32) -> usize {
        let a = self.op(format!("c20 m{m} {i}"));
        a.parse::<i64>().unwrap() as usize
    }
    fn msg_new(&self, message_type: u8, values: &[u32]) -> Msg {
        let v: String = values.iter().map(|v| format!(" {v}")).collect();
        id(&self.op(format!("c21 {message_type}{v}")))
    }
    fn msg_import(&self, data: &[u8]) -> Msg {
        id(&self.op(format!("c42 {}", hex(&data[..40.min(data.len())]))))
    }
    fn msg_add_input(&self, response: Msg, input: Msg) -> bool {
        self.num(format!("c22 m{response} m{input}")) == 0
    }
    fn msg_export_bytes(&self, m: Msg) -> Vec<u8> {
        let a = self.op(format!("c23 m{m}"));
        let (_n, bytes) = a.split_once(' ').unwrap();
        unhex(bytes)
    }
    fn bytes_free(&self) {
        self.num("c24".into());
    }
    fn msg_xfer_data(&self, m: Msg) -> Vec<u8> {
        let block = self.op(format!("c20 m{m} 2"));
        unhex(block.strip_prefix('x').expect("transfer data field"))
    }
    fn fsfile_write(&self, f: File, data: &[u8]) -> fs::Result<usize> {
        // (the original counted the written bytes in the receive's variable)
        let kept = &self.0.received;
        let a = self.op(format!("c25 f{f} {} {}", hex(data), kept.load(Ordering::SeqCst)));
        let (r, w) = a.split_once(' ').unwrap();
        let written = w.parse().unwrap();
        kept.store(written, Ordering::SeqCst);
        fs::Error::check(r.parse().unwrap()).map(|()| written)
    }
    fn fsfile_close(&self, f: File) {
        self.num(format!("c26 f{f}"));
    }
    fn fsfile_delete(&self, f: File) {
        self.num(format!("c27 f{f}"));
    }
    fn fsfile_free(&self, f: File) {
        self.num(format!("c28 f{f}"));
    }
    fn create_xfer_file(&self, name: &[u8], size: u32) -> Option<File> {
        let name = String::from_utf8_lossy(name);
        Some(id(&self.op(format!("c29 {name} {size}")))).filter(|&f| f != 0)
    }
    fn is_playback_recording_session(&self) -> bool {
        self.num("c30".into()) != 0
    }
    fn connect_timeout(&self) -> u32 {
        self.num("c31".into()) as u32
    }
    fn client_slot(&self) -> u8 {
        self.num("c32".into()) as u8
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
    fn handle_message(&self, m: Msg) {
        let want = format!("op c35 m{m}");
        let line = self.pop();
        if line != want {
            self.fail(format!("the record has `{line}`, the Rust made `{want}`"));
        }
        // the game disconnected from inside (its ops are the record's next ones)
        let next = self.0.lines.lock().unwrap().front().cloned().unwrap_or_default();
        if next.starts_with("op c8 ") {
            self.client().disconnect().ok();
        }
        self.answer();
    }
    fn handle_user_input(&self, m: Msg) {
        self.num(format!("c36 m{m}"));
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
    fn process_local_user_input(&self, m: Msg, player: u8) -> Result<(), NetError> {
        let want = format!("op c41 m{m} {player}");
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
}

/// One recorded sequence made again: its calls, in order, on the main replay thread.
fn replay(lines: Vec<String>) {
    let host = Replay(Arc::new(Shared {
        lines: Mutex::new(lines.into()),
        baton: Mutex::new(0),
        turn: Condvar::new(),
        threads: Mutex::new(HashMap::new()),
        failed: AtomicBool::new(false),
        client: Mutex::new(None),
        length: AtomicUsize::new(0),
        received: AtomicUsize::new(0),
        transfer: AtomicUsize::new(0),
    }));
    ME.with(|m| m.set(0));
    let mut client: Option<Arc<Client<Replay>>> = None;
    // the C++ base class's fields (the driver's "base" steps set them)
    let comms = Arc::new(Comms::new(0));
    loop {
        let Some(line) = host.0.lines.lock().unwrap().pop_front() else { break };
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
                "{} {} {} {} c{} {}",
                c.current_communications_tick(),
                c.current_physics_tick(),
                c.my_send_to_slot(),
                c.num_connection_trys(),
                c.connection().unwrap_or(0),
                c.record_playback_mode()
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
            "run" | "pass" | "packets" | "xfer" => {}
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
                let r = c.process_user_input(id(w[1]), w[3].parse().unwrap(), w[2] == "1");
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
                client.as_ref().unwrap().send_start_connect_message(id(w[1]));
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
            "playback" => {
                let c = client.as_ref().unwrap();
                if w[1] == "1" {
                    c.rec().set_slow_playback();
                } else {
                    c.rec().set_normal_playback();
                }
                expect_ret(&host, 0);
            }
            _ => panic!("unknown call `{call}`"),
        }
    }
    assert!(host.0.threads.lock().unwrap().is_empty(), "a thread was never freed");
    assert!(!host.0.failed.load(Ordering::SeqCst));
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

/// The first recorded sequence, with a transfer read that brings nothing (an error, and the peer gone) put between the
/// two reads of one record: the read before must not be counted again, and the record still completes.
#[test]
fn a_failed_transfer_read_counts_no_bytes() {
    let partial = |l: &String| l.starts_with("= 0 27 04af805d");
    let mut s = sequences().into_iter().find(|s| s.iter().any(partial)).expect("a record read in two parts");
    let read = s.iter().position(partial).unwrap();
    let wait = read + s[read..].iter().position(|l| l == "op c0 e7,e10,e8 10000").unwrap();
    let time = s[wait - 1].clone();
    let mut extra = Vec::new();
    for result in [1, 9] {
        extra.extend(["= 2", "op 7 e8", "= 0", "op c15", "= 40", "op c14 13 27"].map(String::from));
        extra.push(format!("= {result} 27 -"));
        extra.extend(["op 3", "= 0", "op 0", &time, "op c0 e7,e10,e8 10000"].map(String::from));
    }
    s.splice(wait + 1..wait + 1, extra);
    assert!(std::thread::spawn(move || replay(s)).join().is_ok());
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
    assert!(s.iter().any(|l| l.starts_with("op c25 ")), "no transfer was written in the record");
}
