//! The server's golden (`golden_server.txt`, recorded by tests/net/ne_server_test over the Rust side, whose world
//! traces equal the original C++ unit's; the transfer thread and the transfers' calls were taken out with that code;
//! the lines that give a tick answer's inputs their sender were added by hand; an event is a value that
//! goes with its server and a thread is named where it starts, so their freeing and naming were taken out, and the events
//! are now made before Publish, for a server whose ports are taken as well): each recorded call is made again on a fresh Rust server whose hosts answer
//! from the record, and every op the Rust makes must be the next recorded one, with the same arguments. The main
//! and send threads are real threads here too, handed the baton where the record's `sw` lines say; the
//! server's state after each step must be the recorded one. Then the out-of-sync order's edges.

use ee_base::engine_message::EngineMessageKind as Kind;
use std::cell::Cell;
use std::collections::HashMap;
use std::sync::atomic::{AtomicBool, AtomicUsize, Ordering};
use std::sync::{Arc, Condvar, Mutex};
use std::thread::JoinHandle;
use std::time::Duration;

use ee_net_tcp::plugin::{status_code, ProtocolError};

use crate::net::handles::NetError;
use crate::net::qhost::*;
use crate::net::server::*;
use crate::net::tests_held::{Held, Record};
use ee_base::net_slot::NetSlot;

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
    record: Arc<Record>,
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
    fn event_set(&self, e: &usize) {
        self.num(format!("6 e{e}"));
    }
    fn event_clear(&self, e: &usize) {
        self.num(format!("7 e{e}"));
    }
    fn event_wait(&self, e: &usize, timeout: Option<Duration>) -> Wait {
        recorded::wait(self.num(format!("8 e{e} {}", recorded::timeout(timeout))))
    }
    fn thread_new(&self, thread: CommThread, body: ThreadBody) -> Option<usize> {
        let answer = self.op(format!("9 {}", thread as u32));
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
        let answer = self.op(format!("16 {}", hex(&data[..4])));
        (answer != "m0").then(|| self.0.record.message(&answer))
    }
}

/// A recorded network status.
fn status(code: i64) -> Result<(), ProtocolError> {
    Err(match code {
        0 => return Ok(()),
        1 => ProtocolError::Socket(ee_net_tcp::host::SocketError::ConnectionReset),
        3 => ProtocolError::BadIndex,
        7 => ProtocolError::WouldBlock,
        10 => ProtocolError::IndexRange,
        // (9; the receive thread looks at no code, and the driver's own 17 is only recorded there)
        _ => ProtocolError::Unavailable,
    })
}

/// The message manager's calls out as the record numbers them (the old host op codes)
mod mm_op {
    pub const MSG_TYPE: u32 = 2;
    pub const MSG_IS_RESPONSE: u32 = 3;
    pub const MSG_SLOT: u32 = 4;
    pub const MSG_SEND_TO: u32 = 5;
    pub const MSG_TICK: u32 = 6;
    pub const NEW_RESPONSE: u32 = 7;
    pub const PROCESS_SYSTEM_MESSAGE: u32 = 12;
    pub const RESET_CLIENT_CONNECTION: u32 = 17;
}

impl Replay {
    fn published(&self) -> usize {
        self.0.published.load(Ordering::SeqCst)
    }
    fn mm_msg(&self, o: u32, m: &Held) -> i64 {
        self.num(format!("x{o} {m}"))
    }
}

impl ManagerHost for Replay {
    type Msg = Held;
    fn msg_type(&self, m: &Held) -> Option<Kind> {
        Kind::from_byte(self.mm_msg(mm_op::MSG_TYPE, m) as u8)
    }
    fn msg_is_response(&self, sent: &Held, resp: &Held) -> bool {
        self.num(format!("x{} {sent} {resp}", mm_op::MSG_IS_RESPONSE)) != 0
    }
    fn msg_slot(&self, m: &Held) -> Option<NetSlot> {
        NetSlot::from_wire(self.mm_msg(mm_op::MSG_SLOT, m) as u8)
    }
    fn msg_send_to(&self, slot: NetSlot, m: &Held) -> Result<(), ProtocolError> {
        let slot = slot.raw();
        status(self.num(format!("x{} {slot} {m}", mm_op::MSG_SEND_TO)))
    }
    fn msg_tick(&self, m: &Held) -> u32 {
        self.mm_msg(mm_op::MSG_TICK, m) as u32
    }
    fn new_response(&self, kind: Kind, m: &Held) -> Held {
        self.0.record.message(&self.op(format!("x{} {} {m}", mm_op::NEW_RESPONSE, kind.byte())))
    }
    fn process_system_message(&self, m: &Held) {
        self.mm_msg(mm_op::PROCESS_SYSTEM_MESSAGE, m);
    }
    fn reset_client_connection(&self, slot: NetSlot) {
        let slot = slot.raw();
        self.num(format!("x{} {slot}", mm_op::RESET_CLIENT_CONNECTION));
    }
}

/// The seat of a number in the record.
fn slot_of(number: u32) -> NetSlot {
    NetSlot::from_wire(number as u8).expect("a seat")
}

impl ServerHost for Replay {
    fn wait_any(&self, events: &[&usize], timeout: Option<Duration>) -> WaitAny {
        let list: Vec<String> = events.iter().map(|e| format!("e{e}")).collect();
        recorded::wait_any(self.num(format!("s0 {} {}", list.join(","), recorded::timeout(timeout))))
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
    fn manager(&self) -> &dyn ManagerHost<Msg = Held> {
        self
    }
    fn publish(&self, input: &usize) -> Result<(), ProtocolError> {
        // (whether a second game of the name may be published was the constructor's argument)
        let twice = self.0.allow_duplicates.load(Ordering::SeqCst);
        let a = self.op(format!("s8 p e{input} {}", twice as u32));
        let (r, v) = a.split_once(' ').unwrap();
        self.0.published.store(id(v), Ordering::SeqCst);
        status(r.parse().unwrap())
    }
    fn allow_new_connections(&self, allow: bool) {
        self.num(format!("s9 p v{} {}", self.published(), allow as u32));
    }
    fn server_send_to(&self, slot: NetSlot, data: &mut [u8]) -> Result<(), ProtocolError> {
        let slot = slot.raw();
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
    fn msg_type(&self, m: &Held) -> Option<Kind> {
        Kind::from_byte(self.num(format!("s15 {m}")) as u8)
    }
    fn msg_set_sender(&self, m: &mut Held, slot: Option<NetSlot>) {
        self.num(format!("s16 {m} 1 {}", NetSlot::to_wire(slot)));
    }
    fn msg_set_receiver(&self, m: &mut Held, slot: Option<NetSlot>) {
        self.num(format!("s16 {m} 0 {}", NetSlot::to_wire(slot)));
    }
    fn msg_from_client(&self, m: &mut Held, slot: NetSlot) {
        let slot = slot.raw();
        self.num(format!("s16 {m} 1 {slot}"));
    }
    fn msg_flag(&self, m: &Held, f: MsgFlag) -> bool {
        self.num(format!("s17 {m} {}", f as u32)) != 0
    }
    fn msg_slot(&self, m: &Held) -> Option<NetSlot> {
        NetSlot::from_wire(self.num(format!("s37 {m}")) as u8)
    }
    fn msg_get(&self, m: &Held, i: u32) -> u32 {
        self.num(format!("s18 {m} {i}")) as u32
    }
    fn msg_new(&self, kind: Kind, values: &[u32]) -> Held {
        let v: String = values.iter().map(|v| format!(" {v}")).collect();
        self.0.record.message(&self.op(format!("s19 {}{v}", kind.byte())))
    }
    fn msg_tick_response_input(&self, m: &Held, i: u32) -> Option<Held> {
        let a = self.op(format!("s20 {m} {i}"));
        let (r, input) = a.split_once(' ').unwrap();
        (r == "0").then(|| self.0.record.message(input))
    }
    fn msg_add_input(&self, tick: &mut Held, input: &Held) -> bool {
        self.num(format!("s21 {tick} {input}")) == 0
    }
    fn msg_set_s2aw_id(&self, m: &mut Held, id: u32) {
        self.num(format!("s22 {m} {id}"));
    }
    fn msg_export_bytes(&self, m: &Held) -> Vec<u8> {
        let a = self.op(format!("s23 {m}"));
        let (_n, bytes) = a.split_once(' ').unwrap();
        unhex(bytes)
    }
    fn bytes_free(&self) {
        self.num("s24".into());
    }
    fn boot_player(&self, slot: NetSlot, was_booted: bool, game_is_exiting: bool) {
        let slot = slot.raw();
        self.num(format!("s25 {slot} {} {}", was_booted as u32, game_is_exiting as u32));
    }
    fn server_slot28(&self) -> bool {
        self.num("s26".into()) != 0
    }
    fn is_migrating(&self) -> bool {
        self.num("s27".into()) != 0
    }
    /// The record asked for the type, up to twice: 0x7c and 0x91 were the two.
    fn msg_goes_while_migrating(&self, m: &Held) -> bool {
        [0x7c, 0x91].into_iter().any(|sent| self.num(format!("s15 {m}")) == sent)
    }
    fn before_removing_players(&self) {
        self.num("s28".into());
    }
    fn handle_reconnect_wait_timed_out(&self) {
        self.num("s29".into());
    }
    fn player_send_to_slot(&self, player: u8) -> Option<NetSlot> {
        NetSlot::from_wire(self.num(format!("s30 {player}")) as u8)
    }
    fn refuse_player_input(&self, m: &Held) {
        self.fail(format!("{m} came from a client without a seat"));
    }
    fn filter_player_input(&self, m: &Held) -> bool {
        self.num(format!("s31 {m}")) != 0
    }
    fn prepare_local_input(&self, m: &mut Held) {
        self.num(format!("s32 {m}"));
    }
    fn is_player_present(&self, player: u8) -> bool {
        self.num(format!("s33 {player}")) != 0
    }
    fn report_laggers(&self, slots: &[NetSlot], warning: bool) {
        self.num(format!("s34 {} {}", hex(&slots.iter().map(|slot| slot.raw()).collect::<Vec<_>>()), warning as u32));
    }
    fn process_system_message(&self, m: &Held) {
        self.num(format!("s35 {m}"));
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
        published: AtomicUsize::new(0),
        allow_duplicates: AtomicBool::new(false),
    }));
    ME.with(|m| m.set(0));
    let mut server: Option<Arc<Server<Replay>>> = None;
    let mut comms: Option<Arc<Comms>> = None;
    let message = |token: &str| host.0.record.message(token);
    while let Some(line) = host.0.record.next() {
        if let Some(k) = line.strip_prefix("sw ") {
            host.switch_to(k.parse().unwrap(), false);
            continue;
        }
        if line.starts_with("ret ") {
            continue;
        }
        if let Some(state) = line.strip_prefix("state ") {
            let s = server.as_ref().unwrap();
            let mut have = s.recorded_state().map(|value| value.to_string()).to_vec();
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
                c.set_human_players(1);
                comms = Some(c.clone());
                let s = Server::new(host.clone(), c, a);
                s.takes_from_all.store(true, Ordering::SeqCst);
                server = Some(s);
            }
            "free" => {
                let s = server.take().unwrap();
                s.release();
                drop(s);
            }
            "run" | "pass" | "packets" => {}
            "base" => {
                // the driver's fields: the humans, multiplayer, paused, the average, the CTs processed
                let c = comms.as_ref().unwrap();
                let value = w[2].parse::<i64>().unwrap() as u32;
                match n(1) {
                    0 => c.set_human_players(value as u8),
                    1 => c.set_multiplayer(value != 0),
                    2 => c.set_paused(value != 0),
                    3 => c.set_average_physics_update(value),
                    _ => c.set_cts_processed(value),
                }
            }
            _ => {
                let s = server.as_ref().unwrap();
                match w[0] {
                    "startthreads" => s.start_threads(),
                    "stopthreads" => s.stop_threads(),
                    "input" => s.process_local_user_input(message(w[1]), NetSlot::from_wire(n(2) as u8)),
                    "start" => s.set_event(SvEvent::StartGame),
                    "stop" => s.set_event(SvEvent::StopGame),
                    "pause" => s.pause_game(true),
                    "unpause" => s.pause_game(false),
                    "s2aw" => {
                        // The send thread can wait for the world inside a tick, and the caller can hold the world.
                        s.while_a_tick_is_made(|| s.send_to_all_and_wait(message(w[1]), n(2), n(3)));
                    }
                    "allow" => s.allow_new_players(w[1] == "1"),
                    "interval" => s.set_send_interval(n(1)),
                    "forcect" => s.set_event(SvEvent::ForceNextCt),
                    "ping" => s.set_ping(n(1) != 0),
                    "reconnects" => s.start_waiting_for_reconnects(n(1)),
                    "resume" => s.set_event(SvEvent::ResumeMigratedGame),
                    "setct" => s.set_current_communications_tick(n(1)),
                    "checksum" => s.log_checksum_response(n(1), n(2), NetSlot::Host),
                    "broadcast" => r = status_code(s.broadcast_message(&message(w[1]))).into(),
                    "remove" => {
                        s.remove_player_from_game_in_progress(slot_of(n(1)), w[2] == "1", w[3] == "1", w[4] == "1")
                    }
                    "send" => {
                        // the record has -1 for no number, a failed send's code in the number's place
                        r = if w[2] == "1" {
                            s.send_message_to_all(&message(w[1]), w[4] == "1").map_or(-1, i64::from)
                        } else {
                            match s.send_message_to(slot_of(n(3)), &message(w[1]), w[4] == "1") {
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
                            s.register_slot(slot_of(n(1)))
                        } else {
                            s.unregister_slot(slot_of(n(1)))
                        }
                    }
                    "state" => s.set_game_state(match n(1) {
                        0 => GameState::Open,
                        1 => GameState::Closed,
                        2 => GameState::Loading,
                        3 => GameState::Running,
                        _ => GameState::Paused,
                    }),
                    "sendtoslot" => match w[1] {
                        "0" => s.set_send_to_slot_for_player(n(2) as u8, slot_of(n(3))),
                        "1" => r = NetSlot::to_wire(s.send_to_slot_for_player(n(2) as u8)).into(),
                        _ => s.clear_send_to_slot_array(),
                    },
                    "lowestcts" => s.mm().set_lowest_cts(n(1)),
                    "number" => r = s.mm().current_number() as i32 as i64,
                    "simtick" => s.sim_communications_tick(),
                    "tune" => r = s.tune_server() as i64,
                    _ => panic!("unknown call `{call}`"),
                }
            }
        }
        // (the world's own calls' rets come after the switches their threads made; the loop skips them)
        if !matches!(w[0], "run" | "pass" | "packets" | "base") {
            expect_ret(&host, r);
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
fn the_server_golden_replays() {
    let seqs = sequences();
    assert!(seqs.len() >= 40);
    for (i, s) in seqs.into_iter().enumerate() {
        let r = std::thread::spawn(move || replay(s)).join();
        assert!(r.is_ok(), "sequence {} failed", i + 1);
    }
}

/// A client out of sync is told of its removal while its connection still stands: no tick reaches it afterwards.
#[test]
fn a_removed_client_is_told_before_its_connection_goes() {
    let mut lines: Vec<String> = sequences().swap_remove(0).into_iter().take_while(|line| line != "ret 0").collect();
    lines.extend(TOLD_REMOVAL.lines().map(str::to_string));
    std::thread::spawn(move || replay(lines)).join().expect("the removal's calls");
}

/// Player 2 of the client on slot 1 is removed as out of sync.
const TOLD_REMOVAL: &str = "ret 0
call slot 1 1
ret 0
call remove 1 1 1 0
op s30 1
= 0
op s33 1
= 1
op s30 1
= 0
op s30 2
= 1
op s33 2
= 1
op s30 2
= 1
op s19 43 2 1 0 1
= m1
op x5 1 m1
= 0
op x5 1 m1
= 0
op x5 1 m1
= 0
op x17 1
= 0
op s17 m1 1
= 0
op 13 m1
= 0
ret 0
call free
op s14 v1
= 0
ret 0";

#[test]
fn the_record_reaches_the_lockstep_paths() {
    let s: Vec<String> = sequences().into_iter().flatten().collect();
    // ticks sent with inputs, a send-to-all-and-wait sent, a client's tick response's input replayed, laggers booted
    assert!(s.iter().any(|l| l.starts_with("op s21 ")), "no input went with a tick");
    assert!(s.iter().any(|l| l.starts_with("op s22 ")), "no send-to-all-and-wait went");
    assert!(s.iter().any(|l| l.starts_with("op s20 ")), "no client input was replayed");
    assert!(s.iter().any(|l| l.starts_with("op s19 38 ")), "no tick was made");
}
