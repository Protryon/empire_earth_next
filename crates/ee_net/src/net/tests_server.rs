//! The server's golden (`golden_server.txt`, recorded by tests/net/ne_server_test over the Rust side, whose world
//! traces equal the original C++ unit's): each recorded call is made again on a fresh Rust server whose hosts answer
//! from the record, and every op the Rust makes must be the next recorded one, with the same arguments. The main,
//! send and transfer threads are real threads here too, handed the baton where the record's `sw` lines say; the
//! server's state after each step must be the recorded one. Then the out-of-sync order's edges.

use std::cell::Cell;
use std::collections::{HashMap, VecDeque};
use std::sync::atomic::{AtomicBool, AtomicUsize, Ordering};
use std::sync::{Arc, Condvar, Mutex};
use std::thread::JoinHandle;
use std::time::Duration;

use ee_base::fs;
use ee_net_tcp::plugin::{status_code, ProtocolError};

use crate::net::handles::NetError;
use crate::net::msgmgr::BLOCK;
use crate::net::qhost::*;
use crate::net::server::*;

/// A file: the record's number.
type File = usize;

const GOLDEN: &str = include_str!("golden_server.txt");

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
    failed: AtomicBool,
    /// the published server the record names (0: none)
    published: AtomicUsize,
    allow_duplicates: AtomicBool,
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
    fn expect(&self, args: &str) {
        let want = format!("op {args}");
        let line = self.pop();
        if line != want {
            self.fail(format!("the record has `{line}`, the Rust made `{want}`"));
        }
    }
    fn op(&self, args: String) -> String {
        self.expect(&args);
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
    fn msg_export_size(&self, m: Msg) -> u32 {
        self.num(format!("14 m{m}")) as u32
    }
    fn msg_export(&self, _m: Msg, _buf: &mut [u8]) -> u32 {
        self.fail("the server's recorder only passes".into())
    }
    fn msg_from_bytes(&self, data: Option<&[u8]>) -> Msg {
        let Some(data) = data else { self.fail("no bytes".into()) };
        id(&self.op(format!("16 {}", hex(&data[..4]))))
    }
    fn deliver(&self, _from: Delivery, _m: Msg) {
        self.fail("the recorder delivers to the server".into())
    }
    fn send(&self, _m: Msg) -> Result<(), NetError> {
        self.fail("the recorder delivers to the server".into())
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

fn mtok(m: Msg) -> String {
    format!("m{m}")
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

/// The message manager's calls out as the record numbers them (the old host op codes)
mod mm_op {
    pub const MSG_REFERENCE: u32 = 0;
    pub const MSG_DEREFERENCE: u32 = 1;
    pub const MSG_TYPE: u32 = 2;
    pub const MSG_IS_RESPONSE: u32 = 3;
    pub const MSG_SLOT: u32 = 4;
    pub const MSG_SEND_TO: u32 = 5;
    pub const MSG_TICK: u32 = 6;
    pub const NEW_RESPONSE: u32 = 7;
    pub const PROCESS_SYSTEM_MESSAGE: u32 = 12;
    pub const RESET_CLIENT_CONNECTION: u32 = 17;
    pub const XFER_STATUS: u32 = 18;
    pub const XFER_SEND: u32 = 19;
    pub const FILE_CLONE: u32 = 20;
    pub const FILE_FREE: u32 = 21;
    pub const FILE_IS_OPEN: u32 = 22;
    pub const FILE_OPEN: u32 = 23;
    pub const FILE_CLOSE: u32 = 24;
    pub const FILE_LENGTH: u32 = 25;
    pub const FILE_READ: u32 = 26;
    pub const FILE_NAME: u32 = 27;
}

impl Replay {
    fn published(&self) -> usize {
        self.0.published.load(Ordering::SeqCst)
    }
    fn mm_msg(&self, o: u32, m: Msg) -> i64 {
        self.num(format!("x{o} {}", mtok(m)))
    }
    fn mm_file(&self, o: u32, f: File) -> i64 {
        self.num(format!("x{o} f{f}"))
    }
}

impl ManagerHost for Replay {
    type File = File;
    fn msg_reference(&self, m: Msg) {
        self.mm_msg(mm_op::MSG_REFERENCE, m);
    }
    fn msg_dereference(&self, m: Msg) {
        self.mm_msg(mm_op::MSG_DEREFERENCE, m);
    }
    fn msg_type(&self, m: Msg) -> u8 {
        self.mm_msg(mm_op::MSG_TYPE, m) as u8
    }
    fn msg_is_response(&self, sent: Msg, resp: Msg) -> bool {
        self.num(format!("x{} {} {}", mm_op::MSG_IS_RESPONSE, mtok(sent), mtok(resp))) != 0
    }
    fn msg_slot(&self, m: Msg) -> u8 {
        self.mm_msg(mm_op::MSG_SLOT, m) as u8
    }
    fn msg_send_to(&self, slot: u8, m: Msg) -> Result<(), ProtocolError> {
        status(self.num(format!("x{} {slot} {}", mm_op::MSG_SEND_TO, mtok(m))))
    }
    fn msg_tick(&self, m: Msg) -> u32 {
        self.mm_msg(mm_op::MSG_TICK, m) as u32
    }
    fn new_response(&self, kind: u8, m: Msg) -> Msg {
        id(&self.op(format!("x{} {kind} {}", mm_op::NEW_RESPONSE, mtok(m))))
    }
    fn process_system_message(&self, m: Msg) {
        self.mm_msg(mm_op::PROCESS_SYSTEM_MESSAGE, m);
    }
    fn reset_client_connection(&self, slot: u8) {
        self.num(format!("x{} {slot}", mm_op::RESET_CLIENT_CONNECTION));
    }
    fn xfer_status(&self, slot: u8, percent: u8, id: u32, status: u8) {
        self.num(format!("x{} {slot} {percent} {id} {status}", mm_op::XFER_STATUS));
    }
    fn xfer_send(&self, slot: u8, status: u8, data: &[u8]) -> bool {
        self.num(format!("x{} {slot} {status} {}", mm_op::XFER_SEND, hex(data))) != 0
    }
    fn file_clone(&self, spec: File) -> File {
        id(&self.op(format!("x{} f{spec}", mm_op::FILE_CLONE)))
    }
    fn file_free(&self, f: File) {
        self.mm_file(mm_op::FILE_FREE, f);
    }
    fn file_is_open(&self, f: File) -> bool {
        self.mm_file(mm_op::FILE_IS_OPEN, f) != 0
    }
    fn file_open(&self, f: File) -> bool {
        self.mm_file(mm_op::FILE_OPEN, f) != 0
    }
    fn file_close(&self, f: File) {
        self.mm_file(mm_op::FILE_CLOSE, f);
    }
    fn file_length(&self, f: File) -> u32 {
        self.mm_file(mm_op::FILE_LENGTH, f) as u32
    }
    fn file_read(&self, f: File, buf: &mut [u8; BLOCK]) -> Option<u32> {
        let ans = self.op(format!("x{} f{f}", mm_op::FILE_READ));
        let (r, bytes) = ans.split_once(' ').unwrap();
        let bytes = unhex(bytes);
        buf[..bytes.len()].copy_from_slice(&bytes);
        let r: i64 = r.parse().unwrap();
        (r >= 0).then_some(r as u32)
    }
    fn file_name(&self, f: File) -> Vec<u8> {
        self.op(format!("x{} f{f}", mm_op::FILE_NAME)).into_bytes()
    }
}

impl ServerHost for Replay {
    fn wait_any(&self, events: &[&usize], timeout: u32) -> WaitAny {
        let list: Vec<String> = events.iter().map(|e| format!("e{e}")).collect();
        recorded::wait_any(self.num(format!("s0 {} {timeout}", list.join(","))))
    }
    fn thread_priority(&self, t: &usize) {
        self.num(format!("s1 t{t}"));
    }
    fn sleep(&self, ms: u32) {
        self.num(format!("s2 {ms}"));
    }
    fn sim_mode(&self) -> bool {
        self.num("s3".into()) != 0
    }
    fn manager(&self) -> &dyn ManagerHost<File = File> {
        self
    }
    fn publish(&self, events: [&usize; 3]) -> Result<(), ProtocolError> {
        // (whether a second game of the name may be published was the constructor's argument)
        let twice = self.0.allow_duplicates.load(Ordering::SeqCst);
        let a = self.op(format!("s8 p e{},e{},e{} {}", events[0], events[1], events[2], twice as u32));
        let (r, v) = a.split_once(' ').unwrap();
        self.0.published.store(id(v), Ordering::SeqCst);
        status(r.parse().unwrap())
    }
    fn allow_new_connections(&self, allow: bool) {
        self.num(format!("s9 p v{} {}", self.published(), allow as u32));
    }
    fn accept_for_xfer(&self) {
        self.num(format!("s10 p v{}", self.published()));
    }
    fn search_for_game(&self, start: bool) -> Result<(), ProtocolError> {
        status(self.num(format!("s11 p {}", start as u32)))
    }
    fn server_send_to(&self, slot: u8, data: &mut [u8]) -> Result<(), ProtocolError> {
        status(self.num(format!("s12 v{} {slot} {}", self.published(), hex(data))))
    }
    fn server_receive_from(&self, buf: &mut [u8]) -> Result<(usize, u32), ProtocolError> {
        let a = self.op(format!("s13 v{}", self.published()));
        let w: Vec<&str> = a.split(' ').collect();
        status(w[0].parse().unwrap())?;
        buf.fill(0);
        let bytes = unhex(w[3]);
        buf[..bytes.len()].copy_from_slice(&bytes);
        Ok((w[1].parse().unwrap(), w[2].parse().unwrap()))
    }
    fn server_close(&self) {
        self.num(format!("s14 v{}", self.published()));
    }
    fn msg_type(&self, m: Msg) -> u8 {
        self.num(format!("s15 m{m}")) as u8
    }
    fn msg_set_slot(&self, m: Msg, originating: bool, slot: u8) {
        self.num(format!("s16 m{m} {} {slot}", originating as u32));
    }
    fn msg_flag(&self, m: Msg, f: MsgFlag) -> bool {
        self.num(format!("s17 m{m} {}", f as u32)) != 0
    }
    fn msg_slot(&self, m: Msg) -> u8 {
        self.num(format!("s37 m{m}")) as u8
    }
    fn msg_get(&self, m: Msg, i: u32) -> u32 {
        self.num(format!("s18 m{m} {i}")) as u32
    }
    fn msg_new(&self, message_type: u8, values: &[u32]) -> Msg {
        let v: String = values.iter().map(|v| format!(" {v}")).collect();
        id(&self.op(format!("s19 {message_type}{v}")))
    }
    fn msg_tick_response_input(&self, m: Msg, i: u32) -> Option<Msg> {
        let a = self.op(format!("s20 m{m} {i}"));
        let (r, input) = a.split_once(' ').unwrap();
        (r == "0").then(|| id(input))
    }
    fn msg_add_input(&self, tick: Msg, input: Msg) -> bool {
        self.num(format!("s21 m{tick} m{input}")) == 0
    }
    fn msg_set_s2aw_id(&self, m: Msg, id: u32) {
        self.num(format!("s22 m{m} {id}"));
    }
    fn msg_export_bytes(&self, m: Msg) -> Vec<u8> {
        let a = self.op(format!("s23 m{m}"));
        let (_n, bytes) = a.split_once(' ').unwrap();
        unhex(bytes)
    }
    fn bytes_free(&self) {
        self.num("s24".into());
    }
    fn boot_player(&self, slot: u8, was_booted: bool, game_is_exiting: bool) {
        self.num(format!("s25 {slot} {} {}", was_booted as u32, game_is_exiting as u32));
    }
    fn server_slot28(&self) -> bool {
        self.num("s26".into()) != 0
    }
    fn is_migrating(&self) -> bool {
        self.num("s27".into()) != 0
    }
    fn before_removing_players(&self) {
        self.num("s28".into());
    }
    fn handle_reconnect_wait_timed_out(&self) {
        self.num("s29".into());
    }
    fn player_send_to_slot(&self, player: u8) -> u8 {
        self.num(format!("s30 {player}")) as u8
    }
    fn filter_player_input(&self, m: Msg) -> bool {
        self.num(format!("s31 m{m}")) != 0
    }
    fn prepare_local_input(&self, m: Msg) {
        self.num(format!("s32 m{m}"));
    }
    fn is_player_present(&self, player: u8) -> bool {
        self.num(format!("s33 {player}")) != 0
    }
    fn report_laggers(&self, slots: &[u8], warning: bool) {
        self.num(format!("s34 {} {}", hex(slots), warning as u32));
    }
    fn process_system_message(&self, m: Msg) {
        self.num(format!("s35 m{m}"));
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
        published: AtomicUsize::new(0),
        allow_duplicates: AtomicBool::new(false),
    }));
    ME.with(|m| m.set(0));
    let mut server: Option<Arc<Server<Replay>>> = None;
    let mut comms: Option<Arc<Comms>> = None;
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
            let s = server.as_ref().unwrap();
            let fields = [
                SvGet::CurrentCommunicationsTick,
                SvGet::CurrentPhysicsTick,
                SvGet::GameState,
                SvGet::SendInterval,
                SvGet::PTsPerCt,
                SvGet::PTsPerSecond,
                SvGet::LastCtMessageId,
                SvGet::ProcessingSendToAllAndWait,
                SvGet::IsOos,
                SvGet::NextChecksumCt,
                SvGet::ReconnectCount,
                SvGet::LowestReconnectCt,
                SvGet::WaitForReconnectsTime,
                SvGet::GameWasPublished,
            ];
            let mut have: Vec<String> = fields.iter().map(|f| s.field(*f).to_string()).collect();
            let (i, w) = s.queue_lengths();
            have.push(i.to_string());
            have.push(w.to_string());
            let have = have.join(" ");
            if have != state {
                host.fail(format!("the server's state is `{have}`, the record's `{state}`"));
            }
            continue;
        }
        let call = line.strip_prefix("call ").unwrap_or_else(|| panic!("`{line}` between calls"));
        let w: Vec<&str> = call.split(' ').collect();
        let n = |i: usize| -> u32 { w[i].parse().unwrap() };
        let mut r: i64 = 0;
        match w[0] {
            "new" => {
                // the original's constructor looked up its protocol (`GetCount`, `GetProtocol(0)`); the game now
                // hands the server its plug-in
                assert_eq!((host.op("s6".into()), host.op("s7".into())), ("1".into(), "0 p".into()));
                let a = ServerArgs {
                    max_players: n(1) as u8,
                    default_send_interval: n(2),
                    pts_per_ct: n(3) as u8,
                    max_pts_per_second: n(4),
                    min_pts_per_second: n(5),
                    cost_factor: w[6].parse().unwrap(),
                    max_send_interval: n(7),
                    send_interval_increment: n(8),
                    send_interval_decrement: n(9),
                    current_communications_tick: n(10),
                    current_physics_tick: 0,
                };
                host.0.allow_duplicates.store(w[11] == "1", Ordering::SeqCst);
                // the C++ base class's fields: the driver's (one human; the base takes the first tick)
                let c = Arc::new(Comms::new(n(10)));
                c.set(BaseField::NumHumanPlayers, 1);
                comms = Some(c.clone());
                let s = Server::new(host.clone(), c, a);
                server = Some(s);
            }
            "free" => {
                let s = server.take().unwrap();
                s.release();
                drop(s);
            }
            "run" | "pass" | "packets" | "xferevent" => {}
            "base" => {
                // the driver's fields: the humans, multiplayer, paused, the average, the CTs processed
                let f = [
                    BaseField::NumHumanPlayers,
                    BaseField::IsMultiplayerSession,
                    BaseField::IsGamePaused,
                    BaseField::AveragePhysicsUpdateTime,
                    BaseField::CtsProcessed,
                ][n(1) as usize];
                comms.as_ref().unwrap().set(f, w[2].parse::<i64>().unwrap() as u32);
            }
            _ => {
                let s = server.as_ref().unwrap();
                match w[0] {
                    "startthreads" => s.start_threads(),
                    "stopthreads" => s.stop_threads(),
                    "input" => s.process_local_user_input(id(w[1]), n(2) as u8),
                    "start" => s.set_event(SvEvent::StartGame),
                    "stop" => s.set_event(SvEvent::StopGame),
                    "pause" => s.pause_game(true),
                    "unpause" => s.pause_game(false),
                    "s2aw" => {
                        // The send thread can wait for the world inside a tick, and the caller can hold the world.
                        s.while_a_tick_holds_the_queue(|| s.send_to_all_and_wait(id(w[1]), n(2), n(3)));
                    }
                    "allow" => s.allow_new_players(w[1] == "1"),
                    "interval" => s.set_send_interval(n(1)),
                    "forcect" => s.set_event(SvEvent::ForceNextCt),
                    "ping" => s.set_field(SvSet::Ping, n(1)),
                    "reconnects" => s.start_waiting_for_reconnects(n(1)),
                    "resume" => s.set_event(SvEvent::ResumeMigratedGame),
                    "setct" => s.set_field(SvSet::CurrentCommunicationsTick, n(1)),
                    "xfer" => {
                        r = if s.xfer_file_to_client(id(w[1]), 5, n(3) as u8).is_some() { 0 } else { 0x10 };
                    }
                    "abortxfer" => s.abort_xfer(n(1)),
                    "checksum" => s.log_checksum_response(n(1), n(2), SLOT_SERVER),
                    "broadcast" => r = status_code(s.broadcast_message(id(w[1]))).into(),
                    "remove" => {
                        s.remove_player_from_game_in_progress(n(1) as u8, w[2] == "1", w[3] == "1", w[4] == "1")
                    }
                    "send" => {
                        // the record has -1 for no number, a failed send's code in the number's place
                        r = if w[2] == "1" {
                            s.send_message_to_all(id(w[1]), w[4] == "1").map_or(-1, i64::from)
                        } else {
                            match s.send_message_to(n(3) as u8, id(w[1]), w[4] == "1") {
                                Ok(number) => i64::from(number),
                                Err(NetError::Protocol(error)) => i64::from(error.code()),
                                Err(_) => -1,
                            }
                        }
                    }
                    "locksct" => {
                        let _tick = s.lock_send_communications_tick();
                        s.with_communications_tick(|| ());
                    }
                    "slot" => {
                        if w[2] == "1" {
                            s.register_slot(n(1) as u8)
                        } else {
                            s.unregister_slot(n(1) as u8)
                        }
                    }
                    "state" => s.set_field(SvSet::GameState, n(1)),
                    "sendtoslot" => match w[1] {
                        "0" => s.set_send_to_slot_for_player(n(2) as u8, n(3) as u8),
                        "1" => r = s.send_to_slot_for_player(n(2) as u8) as i64,
                        _ => s.clear_send_to_slot_array(),
                    },
                    "search" => r = status_code(s.search_for_game(w[1] == "1")).into(),
                    "lowestcts" => s.mm().set_lowest_cts(n(1)),
                    "number" => r = s.mm().current_number() as i32 as i64,
                    "simtick" => s.sim_communications_tick(),
                    "tune" => r = s.tune_server() as i64,
                    _ => panic!("unknown call `{call}`"),
                }
            }
        }
        // (the world's own calls' rets come after the switches their threads made; the loop skips them)
        if !matches!(w[0], "run" | "pass" | "packets" | "base" | "xferevent") {
            expect_ret(&host, r);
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
fn the_server_golden_replays() {
    let seqs = sequences();
    assert!(seqs.len() >= 40);
    for (i, s) in seqs.into_iter().enumerate() {
        let r = std::thread::spawn(move || replay(s)).join();
        assert!(r.is_ok(), "sequence {} failed", i + 1);
    }
}

#[test]
fn the_record_reaches_the_lockstep_paths() {
    let s: Vec<String> = sequences().into_iter().flatten().collect();
    // ticks sent with inputs, a send-to-all-and-wait sent, a client's tick response's input replayed, laggers booted
    assert!(s.iter().any(|l| l.starts_with("op s21 ")), "no input went with a tick");
    assert!(s.iter().any(|l| l.starts_with("op s22 ")), "no send-to-all-and-wait went");
    assert!(s.iter().any(|l| l.starts_with("op s20 ")), "no client input was replayed");
    assert!(s.iter().any(|l| l.starts_with("op s19 38 ")), "no tick was made");
}
