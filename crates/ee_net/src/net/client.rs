//! `NESynchronousClient` whole (the original NESynchronousClient.cpp, LLE 0x1004607d..0x100472cf, with its inline
//! members): the lock-step multiplayer client. Its main thread ("CommMain") hands the received messages to the lag
//! simulator (and so to `process_message`) and retries or fails a connect request on its timeout; its receive thread
//! ("CommRecv") reads the game connection's packets and reports a lost connection after 75 s of silence. The lag
//! simulator (`lagloss`) is this object's own, its callbacks its methods. (The original's file transfer connection is
//! gone, see `msgmgr`, and so is its recorder of the messages, which nothing in the game started.)
//!
//! The original's critical section around the incoming queue is a re-entrant lock held where it held it (across the main
//! thread's whole hand-over). The queues themselves are never locked across a call out. What several threads share is
//! an atomic, or behind a lock of its own. The C++ class keeps the type callers hold, its virtual members (the game's `EEClient` overrides
//! them) and the base class's fields, all reached through the host.

use std::collections::VecDeque;
use std::sync::atomic::{AtomicU32, AtomicU8, Ordering::SeqCst};
use std::sync::{Arc, Mutex, MutexGuard, OnceLock, PoisonError, Weak};
use std::time::Duration;

use ee_net_tcp::plugin::ProtocolError;

use crate::net::handles::NetError;
use crate::net::lagloss::LagLoss;
pub use crate::net::msgmgr::{SLOT_NONE, SLOT_SERVER};
use crate::net::qhost::*;
use crate::net::server;
use parking_lot::ReentrantMutex;

/// `ESVERIFY_AT`'s unit for this file (QHost::verify)
pub const UNIT: u32 = 3;

/// `kConnectionAccepted`
pub const CONNECTION_ACCEPTED: i32 = 1;

/// The thread kinds this object starts (`QHost::thread_new`; 0 and 1 are the lone queues' own)
pub const THREAD_CL_LAG: u32 = 2;
pub const THREAD_CL_MAIN: u32 = 4;
pub const THREAD_CL_RECEIVE: u32 = 5;

// message types (rust/net/msgid.h)
pub const MSG_CLIENT_CONNECTION_REQUEST_RESPONSE: u8 = 0x23;
pub const MSG_CLIENT_DISCONNECTION_NOTIFICATION: u8 = 0x24;
pub const MSG_COMMUNICATIONS_TICK: u8 = 0x26;
pub const MSG_START_GAME: u8 = 0x2d;
pub const MSG_STOP_GAME: u8 = 0x2f;
pub const MSG_WORLD_DATABASE_CHECKSUM: u8 = 0x31;
pub const MSG_PAUSE_GAME: u8 = 0x33;
pub const MSG_UNPAUSE_GAME: u8 = 0x35;
pub const MSG_CLIENT_RECONNECTION_REQUEST: u8 = 0x37;
pub const MSG_CLIENT_RECONNECTION_REQUEST_RESPONSE: u8 = 0x38;
pub const MSG_CLIENT_REQUEST_PAUSE: u8 = 0x39;
pub const MSG_SERVER_IS_ALIVE: u8 = 0x3a;
// the messages the client makes
pub const MSG_COMMUNICATIONS_TICK_RESPONSE: u8 = 0x27;
pub const MSG_START_GAME_RESPONSE: u8 = 0x2e;
pub const MSG_STOP_GAME_RESPONSE: u8 = 0x30;
pub const MSG_PAUSE_GAME_RESPONSE: u8 = 0x34;
pub const MSG_UNPAUSE_GAME_RESPONSE: u8 = 0x36;

// the members the client reads (NEMRecord's numbering: ee_netmsg engine.rs's wire order)
/// the tick's tick; the tick response's servers' tick; the start game's offset start time
const TICK_CT: u32 = 0;
const TICK_RESPONSE_SERVERS_TICK: u32 = 1;
const START_GAME_OFFSET: u32 = 0;
/// the connection response's error, send-to slot and tick
const CONNECTION_ERROR: u32 = 0;
const CONNECTION_SEND_TO_SLOT: u32 = 2;
const CONNECTION_CT: u32 = 3;
/// the reconnection response's new send-to slot and tick
const RECONNECTION_SEND_TO_SLOT: u32 = 1;
const RECONNECTION_CT: u32 = 2;
/// the pause's or unpause's unique id
const PAUSE_UNIQUE_ID: u32 = 0;

pub use crate::net::comms::Comms;
pub use crate::net::ffi_client::EeNetClMsgFlag as MsgFlag;
pub use crate::net::ffi_comms::EeNetCommsField as BaseField;

/// How far a client's connect to its server is.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum ConnectionState {
    /// The server did not answer, however often it was asked.
    Failed,
    Connecting,
    Connected,
}

/// The client's calls out besides the queues' (`QHost`): the engine, the protocol and its connections, the messages
/// and the C++ class's virtual members.
pub trait ClientHost: QHost + Send + Sync + 'static {
    /// An open connection to the server (`NEConnection`).
    type Connection: Copy + Send + Sync + 'static;
    /// `TSEvent::WaitAny`
    fn wait_any(&self, events: &[&Self::Event], timeout: Option<Duration>) -> WaitAny;
    /// Real-time (unscaled) millisecond clock for transport timeouts.
    fn real_time(&self) -> u32 {
        self.time()
    }
    /// Real-time (unscaled) `TSEvent::WaitAny` for transport timeouts.
    fn wait_any_real(&self, events: &[&Self::Event], timeout: Option<Duration>) -> WaitAny {
        self.wait_any(events, timeout)
    }
    /// `SetPriority(TimeCritical)`
    fn thread_priority(&self, t: &Self::Thread);

    /// `Connect(name, host, address, 2, event, out, timeout)`
    fn connect(&self, name: &[u8], event: &Self::Event, timeout: u32) -> Result<Self::Connection, ProtocolError>;
    /// `NEConnection::Close()`
    fn conn_close(&self, connection: Self::Connection) -> Result<(), ProtocolError>;
    /// `NEConnection::Receive(buffer's size, buffer, length)`: the packet's length
    fn conn_receive(&self, connection: Self::Connection, buf: &mut [u8]) -> Result<usize, ProtocolError>;
    /// `NEConnection::Send(data, size)`
    fn conn_send(&self, connection: Self::Connection, data: &mut [u8]) -> Result<(), ProtocolError>;

    fn msg_type(&self, m: &Self::Msg) -> u8;
    fn msg_flag(&self, m: &Self::Msg, f: MsgFlag) -> bool;
    /// `SetForSpecificSlot` (false) or `SetOriginatingSlot` (true)
    fn msg_set_slot(&self, m: &mut Self::Msg, originating: bool, slot: u8);
    /// `GetSendToAllAndWaitMessageID(out)`
    fn msg_s2aw_id(&self, m: &Self::Msg) -> Option<u32>;
    /// An engine message scalar field, in record order.
    fn msg_get(&self, m: &Self::Msg, i: u32) -> usize;
    /// a new engine message of a type (`new NEMRecord(type, values)`): its fixed members in record order
    fn msg_new(&self, message_type: u8, values: &[u32]) -> Self::Msg;
    /// `NEMCommunicationsTickResponse::AddPlayerInput(input)`
    /// (false when the response is full; else it holds the input too)
    fn msg_add_input(&self, response: &mut Self::Msg, input: &Self::Msg) -> bool;
    /// `ExportMessage`: exported bytes of `m` (empty when failed)
    fn msg_export_bytes(&self, m: &Self::Msg) -> Vec<u8>;
    /// Optional cleanup hook after sending an exported message (used by golden replay tests).
    fn bytes_free(&self) {}

    fn is_playback_recording_session(&self) -> bool;
    fn connect_timeout(&self) -> u32;
    fn ignore_connection_timeout(&self) -> bool;
    fn set_connection_state(&self, state: ConnectionState);
    fn handle_message(&self, m: &Self::Msg);
    fn handle_user_input(&self, m: &mut Self::Msg);
    /// Notes an input that is too large for any answer to a tick, and so never sent
    fn refuse_user_input(&self, m: &Self::Msg);
    fn handle_connection_lost(&self);
    fn handle_start_game(&self, offset: u32) -> u32;
    fn handle_stop_game(&self);
    fn handle_connection_timeout_warning(&self, remaining: u32);
    /// the virtual `ProcessLocalUserInput(message, player)` (this class's own unless the game overrides it)
    fn process_local_user_input(&self, m: Self::Msg, player: u8) -> Result<(), NetError>;
    /// The game's client (LLE/UI round 2): `ProcessLocalUserInput` is the C++ base class's own, non-virtual since LLE
    /// round 13, so the client makes it itself ([`Client::process_user_input`]); the goldens' hosts answer it.
    fn native(&self) -> bool {
        false
    }
}

/// The queues' host: the client's, except that their callbacks are the client's methods and their threads the
/// client's kinds.
pub struct ClientQ<H: ClientHost> {
    client: Weak<Client<H>>,
}

impl<H: ClientHost> ClientQ<H> {
    fn c(&self) -> Arc<Client<H>> {
        self.client.upgrade().expect("client outlives its queues")
    }
}

impl<H: ClientHost> QHost for ClientQ<H> {
    type Event = H::Event;
    type Thread = H::Thread;
    type Msg = H::Msg;
    fn time(&self) -> u32 {
        self.c().host.time()
    }
    fn verify(&self, unit: u32, line: u32) {
        self.c().host.verify(unit, line)
    }
    fn round_to_nearest(&self) {
        self.c().host.round_to_nearest()
    }
    fn event_new(&self) -> H::Event {
        self.c().host.event_new()
    }
    fn event_set(&self, e: &H::Event) {
        self.c().host.event_set(e)
    }
    fn event_clear(&self, e: &H::Event) {
        self.c().host.event_clear(e)
    }
    fn event_wait(&self, e: &H::Event, timeout: Option<Duration>) -> Wait {
        self.c().host.event_wait(e, timeout)
    }
    fn thread_new(&self, _kind: u32, name: &str, body: ThreadBody) -> Option<H::Thread> {
        let c = self.c();
        // the queue calls its client through a weak reference: the thread keeps the client until its body has ended
        let client = Arc::clone(&c);
        c.host.thread_new(
            THREAD_CL_LAG,
            name,
            Box::new(move || {
                body();
                drop(client);
            }),
        )
    }
    fn thread_free(&self, t: H::Thread) {
        self.c().host.thread_free(t)
    }
    fn msg_export_size(&self, m: &H::Msg) -> u32 {
        self.c().host.msg_export_size(m)
    }
    fn msg_from_bytes(&self, data: &[u8]) -> Option<H::Msg> {
        self.c().host.msg_from_bytes(data)
    }
}

impl<H: ClientHost> LagHost for ClientQ<H> {
    fn received(&self, m: H::Msg) {
        self.c().lag_receive_loss_callback(m);
    }
    fn send(&self, m: H::Msg) -> Result<(), NetError> {
        self.c().lag_send_loss_callback(m)
    }
}

/// The events the client's threads wait for, and those that say how far they are.
struct Events<E> {
    incoming_message_available: E,
    main_exit: E,
    main_started: E,
    main_finished: E,
    main_start_connect: E,
    main_end_connect: E,
    incoming_packet_available: E,
    receive_can_go: E,
    receive_exit: E,
    receive_started: E,
    receive_finished: E,
}

impl<E> Events<E> {
    /// Each made by `make`, in this order (the record gives every event its number).
    fn new(make: impl Fn() -> E) -> Self {
        Self {
            incoming_message_available: make(),
            main_exit: make(),
            main_started: make(),
            main_finished: make(),
            main_start_connect: make(),
            main_end_connect: make(),
            incoming_packet_available: make(),
            receive_can_go: make(),
            receive_exit: make(),
            receive_started: make(),
            receive_finished: make(),
        }
    }
}

/// The receive thread's packet buffer (`unsigned char theBuffer[0x240]`)
const PACKET_SIZE: usize = 0x240;
/// The connection's silence before a warning, and before it is lost
const SILENCE_STEP: u32 = 10000;
const SILENCE_LOST: u32 = 75000;

/// A value the client's threads share, for one read or write.
fn lock<T>(value: &Mutex<T>) -> MutexGuard<'_, T> {
    value.lock().unwrap_or_else(PoisonError::into_inner)
}

/// How many inputs a client sends in a second
const INPUTS_A_SECOND: u32 = 10;

/// The inputs of the present second. Any thread of the game may send one.
#[derive(Default)]
struct Throttle {
    since: u32,
    inputs: u32,
}

impl Throttle {
    /// Whether the second is over: `time` begins the next one.
    fn new_second(&mut self, time: u32) -> bool {
        let over = time.wrapping_sub(self.since) > 1000;
        if over {
            *self = Self { since: time, inputs: 0 };
        }
        over
    }
    fn is_full(&self) -> bool {
        self.inputs >= INPUTS_A_SECOND
    }
    /// Whether there was room for one more.
    fn count(&mut self) -> bool {
        let room = !self.is_full();
        self.inputs += u32::from(room);
        room
    }
}

pub struct Client<H: ClientHost> {
    pub host: H,
    /// the base class's fields (NESynchronousCommunications, shared with the C++ base)
    pub comms: Arc<Comms>,
    lag: OnceLock<LagLoss<ClientQ<H>>>,
    incoming_lock: ReentrantMutex<()>,
    incoming: Mutex<VecDeque<H::Msg>>,
    /// The guaranteed inputs. Anyone appends; only the main thread takes them, from the front.
    outgoing: Mutex<VecDeque<H::Msg>>,
    last_tick_response: Mutex<Option<H::Msg>>,
    /// Held only to read or replace it.
    connection: Mutex<Option<H::Connection>>,
    start_connect_message: Mutex<Option<H::Msg>>,
    main_thread: ThreadSlot<H::Thread>,
    receive_thread: ThreadSlot<H::Thread>,
    events: Events<H::Event>,
    current_physics_tick: AtomicU32,
    current_communications_tick: AtomicU32,
    throttle: Mutex<Throttle>,
    last_s2aw_tick: AtomicU32,
    max_num_connection_trys: AtomicU32,
    num_connection_trys: AtomicU32,
    my_send_to_slot: AtomicU8,
}

impl<H: ClientHost> Client<H> {
    /// The constructor: the threads' events, the lag simulator with lag and loss off, the
    /// receive thread allowed to go.
    pub fn new(host: H, comms: Arc<Comms>) -> Arc<Self> {
        let events = Events::new(|| host.event_new());
        let c = Arc::new(Client {
            host,
            comms,
            lag: OnceLock::new(),
            incoming_lock: ReentrantMutex::new(()),
            incoming: Mutex::new(VecDeque::new()),
            outgoing: Mutex::new(VecDeque::new()),
            last_tick_response: Mutex::new(None),
            connection: Mutex::new(None),
            start_connect_message: Mutex::new(None),
            main_thread: ThreadSlot::new(),
            receive_thread: ThreadSlot::new(),
            events,
            current_physics_tick: AtomicU32::new(0),
            current_communications_tick: AtomicU32::new(0),
            throttle: Mutex::default(),
            last_s2aw_tick: AtomicU32::new(0),
            max_num_connection_trys: AtomicU32::new(1),
            num_connection_trys: AtomicU32::new(0),
            my_send_to_slot: AtomicU8::new(SLOT_NONE),
        });
        let me = Arc::downgrade(&c);
        let lag = LagLoss::new(ClientQ { client: me });
        let _ = c.lag.set(lag);
        c.lag().disable_lag(false);
        c.lag().disable_receive_loss();
        c.lag().disable_send_loss();
        c.host.event_set(&c.events.receive_can_go);
        c
    }

    /// The destructor's work: the last tick reply dropped, the threads and the lag
    /// simulator freed.
    pub fn release(&self) {
        drop(lock(&self.last_tick_response).take());
        self.receive_thread.free(&self.host);
        self.main_thread.free(&self.host);
        self.lag().release();
    }

    pub fn lag(&self) -> &LagLoss<ClientQ<H>> {
        self.lag.get().unwrap()
    }
    fn verify(&self, ok: bool, line: u32) {
        if !ok {
            self.host.verify(UNIT, line);
        }
    }
    fn with_incoming<R>(&self, f: impl FnOnce(&mut VecDeque<H::Msg>) -> R) -> R {
        f(&mut lock(&self.incoming))
    }
    fn with_outgoing<R>(&self, f: impl FnOnce(&mut VecDeque<H::Msg>) -> R) -> R {
        f(&mut lock(&self.outgoing))
    }

    // ---- the accessors (the header's inline members)
    pub fn connection(&self) -> Option<H::Connection> {
        *lock(&self.connection)
    }
    pub fn current_communications_tick(&self) -> u32 {
        self.current_communications_tick.load(SeqCst)
    }
    pub fn set_current_communications_tick(&self, tick: u32) {
        self.current_communications_tick.store(tick, SeqCst)
    }
    pub fn current_physics_tick(&self) -> u32 {
        self.current_physics_tick.load(SeqCst)
    }
    pub fn set_current_physics_tick(&self, tick: u32) {
        self.current_physics_tick.store(tick, SeqCst)
    }
    pub fn my_send_to_slot(&self) -> u8 {
        self.my_send_to_slot.load(SeqCst)
    }
    pub fn set_my_send_to_slot(&self, slot: u8) {
        self.my_send_to_slot.store(slot, SeqCst)
    }
    pub fn num_connection_trys(&self) -> u32 {
        self.num_connection_trys.load(SeqCst)
    }
    pub fn set_max_num_connection_trys(&self, max: u32) {
        self.max_num_connection_trys.store(max, SeqCst)
    }

    /// `ClearIncomingMessages`: every received message not yet handed over dropped.
    pub fn clear_incoming_messages(&self) {
        let _g = self.incoming_lock.lock();
        while let Some(m) = self.with_incoming(|q| q.pop_front()) {
            drop(m);
        }
    }

    /// `SendStartConnectMessage`: the main thread told to time the connect request (which this holds).
    pub fn send_start_connect_message(&self, m: H::Msg) {
        self.host.event_set(&self.events.main_start_connect);
        self.host.set_connection_state(ConnectionState::Connecting);
        *lock(&self.start_connect_message) = Some(m);
    }

    /// `SendExitMessage` and `StopThreads`: the receive thread, then the main thread, told to exit and waited for.
    pub fn stop_threads(&self) {
        self.host.event_set(&self.events.receive_exit);
        self.host.event_wait(&self.events.receive_finished, None);
        self.host.event_set(&self.events.main_exit);
        self.host.event_wait(&self.events.main_finished, None);
    }

    /// `StartThreads`: the main and receive threads made at time-critical priority and waited for.
    pub fn start_threads(self: &Arc<Self>) {
        let body = |run: fn(&Self), waited_for: fn(&Events<H::Event>) -> Vec<&H::Event>| {
            let (me, lost) = (Arc::clone(self), Arc::clone(self));
            thread_body(
                move || run(&me),
                move || waited_for(&lost.events).into_iter().for_each(|e| lost.host.event_set(e)),
            )
        };
        // (the receive thread waits for the main thread's word, too)
        let main = body(Self::main_thread, |e| vec![&e.main_started, &e.main_finished, &e.receive_can_go]);
        let t = self.host.thread_new(THREAD_CL_MAIN, "CommMain", main);
        self.verify(t.is_some(), 1245);
        self.main_thread.put(t);
        let receive = body(Self::receive_thread, |e| vec![&e.receive_started, &e.receive_finished]);
        let t = self.host.thread_new(THREAD_CL_RECEIVE, "CommRecv", receive);
        self.verify(t.is_some(), 1246);
        self.receive_thread.put(t);
        self.main_thread.with(|t| self.host.thread_priority(t));
        self.receive_thread.with(|t| self.host.thread_priority(t));
        self.host.event_wait(&self.events.main_started, None);
        self.host.event_wait(&self.events.receive_started, None);
    }

    // ---- the connections

    /// `Connect`: a failed one leaves the connection there was.
    pub fn connect(&self, name: &[u8]) -> Result<(), ProtocolError> {
        let timeout = self.host.connect_timeout();
        let new = self.host.connect(name, &self.events.incoming_packet_available, timeout)?;
        *lock(&self.connection) = Some(new);
        Ok(())
    }

    /// `Disconnect`: the connection's close, or [`NetError::NotConnected`] with none open.
    pub fn disconnect(&self) -> Result<(), NetError> {
        let connection = lock(&self.connection).take();
        match connection {
            Some(connection) => self.host.conn_close(connection).map_err(NetError::from),
            None => Err(NetError::NotConnected),
        }
    }

    // ---- the queues' callbacks

    /// `LagReceiveLossCallback`: a message processed, except a send-to-all-and-wait message of a tick already seen
    /// (dropped).
    fn lag_receive_loss_callback(&self, m: H::Msg) {
        match self.host.msg_s2aw_id(&m) {
            None => self.process_message(m),
            Some(tick) if tick > self.last_s2aw_tick.load(SeqCst) => {
                self.last_s2aw_tick.store(tick, SeqCst);
                self.process_message(m);
            }
            Some(_) => {}
        }
    }

    /// `LagSendLossCallback`: a message exported and sent on the connection.
    fn lag_send_loss_callback(&self, m: H::Msg) -> Result<(), NetError> {
        let mut data = self.host.msg_export_bytes(&m);
        self.verify(!data.is_empty(), 296);
        let sent = self.connection().map_or(Ok(()), |c| self.host.conn_send(c, &mut data));
        self.host.bytes_free();
        sent.map_err(NetError::from)
    }

    // ---- the threads

    /// `Main`: the received messages handed to the lag simulator (dropped when not connected), the exit, and the
    /// connect request's timing: 10 s after its start, then a retry every 5 s while tries are left, else it fails.
    pub fn main_thread(&self) {
        let mut timeout = None;
        self.host.event_set(&self.events.main_started);
        let events = [
            &self.events.incoming_message_available,
            &self.events.main_exit,
            &self.events.main_start_connect,
            &self.events.main_end_connect,
        ];
        loop {
            self.host.round_to_nearest();
            match self.host.wait_any_real(&events, timeout) {
                WaitAny::Set(0) => {
                    self.host.event_clear(&self.events.incoming_message_available);
                    {
                        let _g = self.incoming_lock.lock();
                        while let Some(m) = self.with_incoming(|q| q.pop_front()) {
                            if self.connection().is_some() {
                                self.lag().process(m);
                            }
                        }
                    }
                    self.host.event_set(&self.events.receive_can_go);
                }
                WaitAny::Set(1) => {
                    self.host.event_clear(&self.events.main_exit);
                    self.host.event_set(&self.events.main_finished);
                    return;
                }
                WaitAny::Set(2) => {
                    self.host.event_clear(&self.events.main_start_connect);
                    timeout = Some(Duration::from_secs(10));
                }
                WaitAny::Set(3) => {
                    self.host.event_clear(&self.events.main_end_connect);
                    self.host.set_connection_state(ConnectionState::Connected);
                    timeout = None;
                }
                WaitAny::TimedOut => {
                    let trys = self.num_connection_trys.load(SeqCst).wrapping_add(1);
                    self.num_connection_trys.store(trys, SeqCst);
                    if trys < self.max_num_connection_trys.load(SeqCst) {
                        timeout = Some(Duration::from_secs(5));
                        let m = lock(&self.start_connect_message).clone();
                        if let Some(m) = m {
                            self.local_user_input(m, SLOT_NONE);
                        }
                    } else {
                        self.max_num_connection_trys.store(1, SeqCst);
                        self.num_connection_trys.store(0, SeqCst);
                        timeout = None;
                        drop(lock(&self.start_connect_message).take());
                        self.host.set_connection_state(ConnectionState::Failed);
                    }
                }
                // a failed wait (the original read the error and went on); any other answer is not made
                _ => {}
            }
        }
    }

    /// `Receive`: the game connection's packets read into messages for the main thread (one batch at a time: the
    /// main thread lets the next go), and the connection's silence: a warning every 10 s, after 75 s the connection lost (when connected,
    /// in a game, and the game does not ignore it).
    pub fn receive_thread(&self) {
        let mut exit = false;
        let mut timed_out = false;
        let mut last_time: u32 = 0;
        let mut elapsed: u32 = 0;
        let mut timeout: u32 = SILENCE_STEP;
        let mut buffer = [0u8; PACKET_SIZE];
        self.host.event_set(&self.events.receive_started);
        let events = [&self.events.incoming_packet_available, &self.events.receive_exit];
        loop {
            self.host.round_to_nearest();
            self.host.real_time();
            match self.host.wait_any_real(&events, Some(Duration::from_millis(timeout.into()))) {
                WaitAny::Set(0) => 'packets: {
                    self.host.event_clear(&self.events.incoming_packet_available);
                    self.host.event_wait(&self.events.receive_can_go, None);
                    self.host.event_clear(&self.events.receive_can_go);
                    let mut count = 0u32;
                    if let Some(c) = self.connection() {
                        while let Ok(length) = self.host.conn_receive(c, &mut buffer) {
                            let m = buffer.get(..length).and_then(|data| self.host.msg_from_bytes(data));
                            if let Some(m) = m {
                                let _g = self.incoming_lock.lock();
                                self.with_incoming(|q| q.push_back(m));
                                count += 1;
                            }
                        }
                        if count > 0 {
                            self.host.event_set(&self.events.incoming_message_available);
                            timeout = SILENCE_STEP;
                            last_time = self.host.real_time();
                            elapsed = 0;
                            break 'packets;
                        }
                    }
                    if self.host.real_time().wrapping_sub(last_time) < SILENCE_STEP {
                        timeout = SILENCE_STEP.wrapping_sub(self.host.real_time().wrapping_sub(last_time));
                    } else {
                        timed_out = true;
                    }
                    self.host.event_set(&self.events.receive_can_go);
                }
                WaitAny::Set(1) => {
                    timeout = SILENCE_STEP;
                    elapsed = 0;
                    self.host.event_clear(&self.events.receive_exit);
                    exit = true;
                }
                WaitAny::TimedOut => timed_out = true,
                WaitAny::Failed => {
                    timeout = SILENCE_STEP;
                    elapsed = 0;
                }
                _ => {}
            }
            if timed_out {
                elapsed = elapsed.wrapping_add(SILENCE_STEP);
                if elapsed >= SILENCE_LOST {
                    if self.connection().is_some()
                        && self.current_communications_tick.load(SeqCst) != 0
                        && !self.host.ignore_connection_timeout()
                    {
                        self.host.real_time();
                        self.clear_incoming_messages();
                        self.host.handle_connection_lost();
                    }
                    elapsed = 0;
                } else {
                    self.host.handle_connection_timeout_warning(SILENCE_LOST - elapsed);
                }
                timed_out = false;
                timeout = SILENCE_STEP;
                last_time = self.host.real_time();
            }
            if exit {
                break;
            }
        }
        self.host.event_set(&self.events.receive_finished);
    }

    // ---- the game's inputs

    /// `ProcessLocalUserInput(m, player)`: the game's client makes it itself (`H::native`), else the host answers.
    /// Its sender does not wait for one that is dropped.
    fn local_user_input(&self, m: H::Msg, player: u8) {
        let _ = if self.host.native() {
            self.process_user_input(m, player, false)
        } else {
            self.host.process_local_user_input(m, player)
        };
    }

    /// `ProcessGuaranteedLocalUserInput` / `ProcessLocalUserInput` (`guaranteed` false): `ProcessUserInputMessage`.
    /// At most 10 inputs a second that count towards the throttle; an accepted input is sent (or queued for the
    /// next tick's reply when guaranteed) unless a recording plays back or the game is paused (some messages go
    /// anyway) or the message is not available to send. A dropped input answers [`NetError::Dropped`].
    pub fn process_user_input(&self, mut m: H::Msg, player: u8, guaranteed: bool) -> Result<(), NetError> {
        let mut result = Err(NetError::Dropped);
        let time = self.host.time();
        let mut accepted = lock(&self.throttle).new_second(time);
        if !accepted
            && !lock(&self.throttle).is_full()
            && self.host.msg_flag(&m, MsgFlag::CountsTowardsPlayerInputThrottle)
        {
            accepted = lock(&self.throttle).count();
        }
        if accepted {
            self.host.msg_set_slot(&mut m, false, player);
            let send = (!self.host.is_playback_recording_session()
                || self.host.msg_type(&m) == MSG_CLIENT_RECONNECTION_REQUEST)
                && (self.comms.get(BaseField::IsGamePaused) == 0
                    || self.comms.get(BaseField::IsMultiplayerSession) == 0
                    || self.host.msg_flag(&m, MsgFlag::CanSendWhilePaused)
                    || self.host.msg_type(&m) == MSG_CLIENT_REQUEST_PAUSE
                    || self.host.msg_type(&m) == MSG_CLIENT_RECONNECTION_REQUEST
                    || self.host.msg_type(&m) == MSG_CLIENT_DISCONNECTION_NOTIFICATION)
                && self.host.msg_flag(&m, MsgFlag::IsAvailableToSend);
            if send {
                self.host.msg_set_slot(&mut m, true, self.my_send_to_slot.load(SeqCst));
                self.host.handle_user_input(&mut m);
                if !guaranteed {
                    result = self.send_a_message(m);
                } else {
                    self.with_outgoing(|q| q.push_back(m));
                    result = Ok(());
                }
            }
        }
        result
    }

    /// `SendAMessage`: through the lag simulator.
    fn send_a_message(&self, m: H::Msg) -> Result<(), NetError> {
        self.lag().send(m)
    }

    /// An answer to the server. One that is lost is asked for again: the server repeats what has no answer.
    fn answer(&self, m: H::Msg) {
        let _ = self.send_a_message(m);
    }

    fn new_tick_response(&self, tick: u32) -> H::Msg {
        let average = self.comms.get(BaseField::AveragePhysicsUpdateTime);
        let processed = self.comms.get(BaseField::CtsProcessed);
        // the last tick processed, the servers' tick, the average physics tick time
        self.host.msg_new(MSG_COMMUNICATIONS_TICK_RESPONSE, &[processed, tick, average])
    }

    /// The queued inputs go into a tick's answer, as many as the server can read in one packet. One that is too large for
    /// any answer would keep back every input after it for good: it is left out.
    fn add_waiting_inputs(&self, response: &mut H::Msg) {
        let empty = self.host.msg_export_size(response);
        let mut size = empty;
        while let Some(input) = self.with_outgoing(|q| q.front().cloned()) {
            let input_size = self.host.msg_export_size(&input);
            let fits = |size: u32| size.saturating_add(input_size) <= server::PACKET_SIZE as u32;
            if !fits(empty) {
                self.host.refuse_user_input(&input);
            } else if fits(size) && self.host.msg_add_input(response, &input) {
                size += input_size;
            } else {
                break;
            }
            self.with_outgoing(|q| q.pop_front());
        }
    }

    /// `ProcessCommunicationsTickMessage`: a new tick handled and answered with the queued inputs (the answer kept);
    /// an old tick answered again (the kept answer when it was that tick's); nothing before the connection's reply.
    fn process_communications_tick_message(&self, m: &H::Msg) {
        let tick = self.host.msg_get(m, TICK_CT) as u32;
        let last = self.comms.get(BaseField::LastTickReceived);
        if last as i32 != -2 {
            let mut response;
            if tick <= last && last as i32 != -1 {
                let kept = lock(&self.last_tick_response).clone();
                response = kept
                    .filter(|kept| tick == self.host.msg_get(kept, TICK_RESPONSE_SERVERS_TICK) as u32)
                    .unwrap_or_else(|| self.new_tick_response(tick));
                self.host.msg_set_slot(&mut response, true, self.my_send_to_slot.load(SeqCst));
            } else {
                self.current_communications_tick.fetch_add(1, SeqCst);
                self.comms.set(BaseField::LastTickReceived, tick);
                self.host.handle_message(m);
                response = self.new_tick_response(tick);
                if !self.host.is_playback_recording_session() {
                    self.add_waiting_inputs(&mut response);
                }
                self.host.msg_set_slot(&mut response, true, self.my_send_to_slot.load(SeqCst));
                let before = lock(&self.last_tick_response).replace(response.clone());
                drop(before);
            }
            self.answer(response);
        }
    }

    /// `ProcessMessage`: a message from the server.
    fn process_message(&self, m: H::Msg) {
        match self.host.msg_type(&m) {
            MSG_STOP_GAME => {
                self.host.handle_stop_game();
                let r = self.host.msg_new(MSG_STOP_GAME_RESPONSE, &[]);
                self.answer(r);
            }
            MSG_START_GAME => {
                let offset = self.host.msg_get(&m, START_GAME_OFFSET) as u32;
                let time = self.host.handle_start_game(offset);
                let r = self.host.msg_new(MSG_START_GAME_RESPONSE, &[time]);
                self.answer(r);
                self.host.handle_message(&m);
            }
            MSG_COMMUNICATIONS_TICK => self.process_communications_tick_message(&m),
            MSG_CLIENT_CONNECTION_REQUEST_RESPONSE => {
                let slot = self.host.msg_get(&m, CONNECTION_SEND_TO_SLOT) as u8;
                if slot != SLOT_NONE {
                    self.my_send_to_slot.store(self.host.msg_get(&m, CONNECTION_SEND_TO_SLOT) as u8, SeqCst);
                }
                self.comms.set(BaseField::LastTickReceived, -2i32 as u32);
                self.host.event_set(&self.events.main_end_connect);
                self.host.handle_message(&m);
                if self.host.msg_get(&m, CONNECTION_ERROR) as i32 == CONNECTION_ACCEPTED {
                    let ct = self.host.msg_get(&m, CONNECTION_CT) as u32;
                    self.comms.set(BaseField::LastTickReceived, ct.wrapping_sub(1));
                }
            }
            MSG_WORLD_DATABASE_CHECKSUM => self.host.handle_message(&m),
            MSG_SERVER_IS_ALIVE => {}
            MSG_CLIENT_RECONNECTION_REQUEST_RESPONSE => {
                let slot = self.host.msg_get(&m, RECONNECTION_SEND_TO_SLOT) as u8;
                if slot != SLOT_NONE {
                    self.my_send_to_slot.store(self.host.msg_get(&m, RECONNECTION_SEND_TO_SLOT) as u8, SeqCst);
                }
                self.host.handle_message(&m);
                let ct = self.host.msg_get(&m, RECONNECTION_CT) as u32;
                self.comms.set(BaseField::LastTickReceived, ct.wrapping_sub(1));
            }
            MSG_UNPAUSE_GAME => {
                let id = self.host.msg_get(&m, PAUSE_UNIQUE_ID) as u32;
                let mut r = self.host.msg_new(MSG_UNPAUSE_GAME_RESPONSE, &[id]);
                self.host.msg_set_slot(&mut r, true, self.my_send_to_slot.load(SeqCst));
                self.answer(r);
                self.comms.set(BaseField::IsGamePaused, 0);
            }
            MSG_PAUSE_GAME => {
                let id = self.host.msg_get(&m, PAUSE_UNIQUE_ID) as u32;
                let mut r = self.host.msg_new(MSG_PAUSE_GAME_RESPONSE, &[id]);
                self.host.msg_set_slot(&mut r, true, self.my_send_to_slot.load(SeqCst));
                self.answer(r);
                self.comms.set(BaseField::IsGamePaused, 1);
            }
            _ => self.host.handle_message(&m),
        }
    }
}
