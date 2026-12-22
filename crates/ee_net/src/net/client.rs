//! `NESynchronousClient` whole (the original NESynchronousClient.cpp, LLE 0x1004607d..0x100472cf, with its inline
//! members): the lock-step multiplayer client. Its main thread ("CommMain") hands the received messages to the lag
//! simulator (and so to the recorder and `process_message`) and retries or fails a connect request on its timeout;
//! its receive thread ("CommRecv") reads the game connection's packets and the file transfer connection's records
//! and reports a lost connection after 75 s of silence. The lag simulator and the recorder are this object's own
//! (`lagloss`, `recplay`), their callbacks its methods.
//!
//! The original's two critical sections are re-entrant locks held where it held them (the incoming queue across
//! the main thread's whole hand-over, the outgoing queue across a tick's reply); the queues are reached only under
//! them and never across a call out. Every other field is an atomic: the original shared them between its threads
//! without a lock. The C++ class keeps the type callers hold, its virtual members (the game's `EEClient` overrides
//! them) and the base class's fields, all reached through the host.

use std::collections::VecDeque;
use std::sync::atomic::{AtomicU32, AtomicU8, AtomicUsize, Ordering::SeqCst};
use std::sync::{Arc, Mutex, MutexGuard, OnceLock, PoisonError, Weak};

use ee_base::fs;
use ee_net_tcp::plugin::ProtocolError;

use crate::net::handles::NetError;
use crate::net::lagloss::LagLoss;
use crate::net::qhost::*;
use crate::net::recplay::{RecPlay, MODE_PLAYING};
use parking_lot::ReentrantMutex;

/// `ESVERIFY_AT`'s unit for this file (QHost::verify)
pub const UNIT: u32 = 3;

pub const SLOT_SERVER: u8 = 0xfe;
pub const SLOT_NONE: u8 = 0xff;
/// `kConnectionAccepted`
pub const CONNECTION_ACCEPTED: i32 = 1;

/// The thread kinds this object starts (`QHost::thread_new`; 0 and 1 are the lone queues' own)
pub const THREAD_CL_LAG: u32 = 2;
pub const THREAD_CL_PLAYBACK: u32 = 3;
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
pub const MSG_XFER_STATUS: u8 = 0x3c;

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
/// The transfer message's ID and valid byte count.
const XFER_ID: u32 = 0;
const XFER_DATA_SIZE: u32 = 1;
/// An initial transfer block contains two little-endian words and a padded name.
fn transfer_header(data: &[u8]) -> Option<(u32, u32, &[u8])> {
    let (words, name) = data.split_at_checked(8)?;
    let id = u32::from_le_bytes(words[..4].try_into().unwrap());
    let size = u32::from_le_bytes(words[4..].try_into().unwrap());
    let end = name.iter().position(|&b| b == 0).unwrap_or(name.len());
    Some((id, size, &name[..end]))
}

pub use crate::net::comms::Comms;
pub use crate::net::ffi_client::EeNetClMsgFlag as MsgFlag;
pub use crate::net::ffi_comms::EeNetCommsField as BaseField;

/// A game the search found (`GetDetectedGame`).
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct DetectedGame {
    pub name: Vec<u8>,
    pub host: Vec<u8>,
    pub address: Vec<u8>,
}

/// How far a client's connect to its server is.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum ConnectionState {
    /// The server did not answer, however often it was asked.
    Failed,
    Connecting,
    Connected,
}

/// The client's calls out besides the queues' (`QHost`): the engine, the protocol and its connections, the messages,
/// the received file and the C++ class's virtual members.
pub trait ClientHost: QHost + Send + Sync + 'static {
    /// An open connection to the server (`NEConnection`).
    type Connection: Copy + Send + Sync + 'static;
    /// `TSEvent::WaitAny`
    fn wait_any(&self, events: &[&Self::Event], timeout: u32) -> WaitAny;
    /// Real-time (unscaled) millisecond clock for transport timeouts.
    fn real_time(&self) -> u32 {
        self.time()
    }
    /// Real-time (unscaled) `TSEvent::WaitAny` for transport timeouts.
    fn wait_any_real(&self, events: &[&Self::Event], timeout: u32) -> WaitAny {
        self.wait_any(events, timeout)
    }
    /// `SetPriority(TimeCritical)`
    fn thread_priority(&self, t: &Self::Thread);

    /// `Connect(name, host, address, 2, event, out, timeout)`
    fn connect(
        &self,
        name: &[u8],
        host: &[u8],
        address: &[u8],
        event: &Self::Event,
        timeout: u32,
    ) -> Result<Self::Connection, ProtocolError>;
    /// `ConnectForXfer(connection, 1, event, out)`
    fn connect_for_xfer(
        &self,
        connection: Self::Connection,
        event: &Self::Event,
    ) -> Result<Self::Connection, ProtocolError>;
    /// `NEConnection::Close()`
    fn conn_close(&self, connection: Self::Connection) -> Result<(), ProtocolError>;
    /// `NEConnection::Receive(buffer's size, buffer, length)`: the packet's length
    fn conn_receive(&self, connection: Self::Connection, buf: &mut [u8]) -> Result<usize, ProtocolError>;
    /// `NEConnection::Send(data, size)`
    fn conn_send(&self, connection: Self::Connection, data: &mut [u8]) -> Result<(), ProtocolError>;
    fn detected_game_count(&self) -> u32;
    /// `GetDetectedGame(index)`
    fn detected_game(&self, index: u32) -> Result<DetectedGame, ProtocolError>;
    /// `SearchForGame(UString("Anything"), UString("EEService"), start)`
    fn search_for_game(&self, start: bool) -> Result<(), ProtocolError>;
    /// `XferReceive(size, buffer, received)`: the bytes read
    fn xfer_receive(&self, buf: &mut [u8]) -> Result<usize, ProtocolError>;
    /// `NEMXferMessage::StaticExportSize()`
    fn xfer_export_size(&self) -> u32;

    fn msg_type(&self, m: Msg) -> u8;
    fn msg_flag(&self, m: Msg, f: MsgFlag) -> bool;
    /// `SetForSpecificSlot` (false) or `SetOriginatingSlot` (true)
    fn msg_set_slot(&self, m: Msg, originating: bool, slot: u8);
    /// `GetSendToAllAndWaitMessageID(out)`
    fn msg_s2aw_id(&self, m: Msg) -> Option<u32>;
    /// An engine message scalar field, in record order.
    fn msg_get(&self, m: Msg, i: u32) -> usize;
    /// a new engine message of a type (`new NEMRecord(type, values)`): its fixed members in record order
    fn msg_new(&self, message_type: u8, values: &[u32]) -> Msg;
    /// an engine message from received bytes (`new NEMRecord(data)`: the transfer message)
    fn msg_import(&self, data: &[u8]) -> Msg;
    /// `NEMCommunicationsTickResponse::AddPlayerInput(input)`
    /// (false when the response is full)
    fn msg_add_input(&self, response: Msg, input: Msg) -> bool;
    /// `ExportMessage`: exported bytes of `m` (empty when failed)
    fn msg_export_bytes(&self, m: Msg) -> Vec<u8>;
    /// Optional cleanup hook after sending an exported message (used by golden replay tests).
    fn bytes_free(&self) {}
    /// Take a snapshot of the transfer block before calling into the file system.
    fn msg_xfer_data(&self, m: Msg) -> Vec<u8>;

    /// Write the valid portion of the received block: the count written.
    fn fsfile_write(&self, f: Self::File, data: &[u8]) -> fs::Result<usize>;
    fn fsfile_close(&self, f: Self::File);
    fn fsfile_delete(&self, f: Self::File);
    /// `delete` of the received file
    fn fsfile_free(&self, f: Self::File);

    // the C++ class's virtual members (the game's EEClient)
    /// Create the destination from the unpadded file name (None: no file made).
    fn create_xfer_file(&self, name: &[u8], size: u32) -> Option<Self::File>;
    fn is_playback_recording_session(&self) -> bool;
    fn connect_timeout(&self) -> u32;
    fn client_slot(&self) -> u8;
    fn ignore_connection_timeout(&self) -> bool;
    fn set_connection_state(&self, state: ConnectionState);
    fn handle_message(&self, m: Msg);
    fn handle_user_input(&self, m: Msg);
    fn handle_connection_lost(&self);
    fn handle_start_game(&self, offset: u32) -> u32;
    fn handle_stop_game(&self);
    fn handle_connection_timeout_warning(&self, remaining: u32);
    /// the virtual `ProcessLocalUserInput(message, player)` (this class's own unless the game overrides it)
    fn process_local_user_input(&self, m: Msg, player: u8) -> Result<(), NetError>;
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
    type File = H::File;
    fn time(&self) -> u32 {
        self.c().host.time()
    }
    fn verify(&self, unit: u32, line: u32) {
        self.c().host.verify(unit, line)
    }
    fn fpu_start(&self) {
        self.c().host.fpu_start()
    }
    fn fpu_check(&self) {
        self.c().host.fpu_check()
    }
    fn event_new(&self) -> H::Event {
        self.c().host.event_new()
    }
    fn event_free(&self, e: &H::Event) {
        self.c().host.event_free(e)
    }
    fn event_set(&self, e: &H::Event) {
        self.c().host.event_set(e)
    }
    fn event_clear(&self, e: &H::Event) {
        self.c().host.event_clear(e)
    }
    fn event_wait(&self, e: &H::Event, timeout: u32) -> Wait {
        self.c().host.event_wait(e, timeout)
    }
    fn thread_new(&self, kind: u32, body: ThreadBody) -> Option<H::Thread> {
        let kind = if kind == THREAD_LAG { THREAD_CL_LAG } else { THREAD_CL_PLAYBACK };
        let c = self.c();
        // the queue calls its client through a weak reference: the thread keeps the client until its body has ended
        let client = Arc::clone(&c);
        c.host.thread_new(
            kind,
            Box::new(move || {
                body();
                drop(client);
            }),
        )
    }
    fn thread_name(&self, t: &H::Thread, name: &str) {
        self.c().host.thread_name(t, name)
    }
    fn thread_free(&self, t: H::Thread) {
        self.c().host.thread_free(t)
    }
    fn msg_reference(&self, m: Msg) {
        self.c().host.msg_reference(m)
    }
    fn msg_dereference(&self, m: Msg) {
        self.c().host.msg_dereference(m)
    }
    fn msg_export_size(&self, m: Msg) -> u32 {
        self.c().host.msg_export_size(m)
    }
    fn msg_export(&self, m: Msg, buf: &mut [u8]) -> u32 {
        self.c().host.msg_export(m, buf)
    }
    fn msg_from_bytes(&self, data: Option<&[u8]>) -> Msg {
        self.c().host.msg_from_bytes(data)
    }
    fn deliver(&self, from: Delivery, m: Msg) {
        let c = self.c();
        match from {
            Delivery::Received => c.lag_receive_loss_callback(m),
            Delivery::Played => c.record_playback_callback(m),
        }
    }
    fn send(&self, m: Msg) -> Result<(), NetError> {
        self.c().lag_send_loss_callback(m)
    }
    fn file_create(&self, f: H::File) -> fs::Result<()> {
        self.c().host.file_create(f)
    }
    fn file_delete(&self, f: H::File) -> fs::Result<()> {
        self.c().host.file_delete(f)
    }
    fn file_open(&self, f: H::File, access: FileAccess) -> fs::Result<()> {
        self.c().host.file_open(f, access)
    }
    fn file_close(&self, f: H::File) {
        self.c().host.file_close(f)
    }
    fn file_write(&self, f: H::File, data: &[u8]) -> fs::Result<()> {
        self.c().host.file_write(f, data)
    }
    fn file_write_u32(&self, f: H::File, value: u32) -> fs::Result<()> {
        self.c().host.file_write_u32(f, value)
    }
    fn file_read_u32(&self, f: H::File) -> fs::Result<u32> {
        self.c().host.file_read_u32(f)
    }
    fn file_read(&self, f: H::File, buf: &mut [u8]) -> fs::Result<usize> {
        self.c().host.file_read(f, buf)
    }
}

// the events, by the original's member order
const EV_INCOMING_MESSAGE_AVAILABLE: usize = 0;
const EV_MAIN_EXIT: usize = 1;
const EV_MAIN_STARTED: usize = 2;
const EV_MAIN_FINISHED: usize = 3;
const EV_MAIN_START_CONNECT: usize = 4;
const EV_MAIN_END_CONNECT: usize = 5;
const EV_INCOMING_PACKET_AVAILABLE: usize = 6;
const EV_XFER_INCOMING_AVAILABLE: usize = 7;
const EV_RECEIVE_CAN_GO: usize = 8;
const EV_RECEIVE_EXIT: usize = 9;
const EV_RECEIVE_STARTED: usize = 10;
const EV_RECEIVE_FINISHED: usize = 11;
const EVENTS: usize = 12;

/// The receive thread's packet buffer (`unsigned char theBuffer[0x240]`)
const PACKET_SIZE: usize = 0x240;
/// The connection's silence before a warning, and before it is lost
const SILENCE_STEP: u32 = 10000;
const SILENCE_LOST: u32 = 75000;

/// A value the client's threads share, for one read or write.
fn lock<T>(value: &Mutex<T>) -> MutexGuard<'_, T> {
    value.lock().unwrap_or_else(PoisonError::into_inner)
}

pub struct Client<H: ClientHost> {
    pub host: H,
    /// the base class's fields (NESynchronousCommunications, shared with the C++ base)
    pub comms: Arc<Comms>,
    lag: OnceLock<LagLoss<ClientQ<H>>>,
    rec: OnceLock<RecPlay<ClientQ<H>>>,
    incoming_lock: ReentrantMutex<()>,
    incoming: Mutex<VecDeque<Msg>>,
    outgoing_lock: ReentrantMutex<()>,
    outgoing: Mutex<VecDeque<Msg>>,
    last_tick_response: AtomicUsize,
    /// Held only to read or replace it.
    connection: Mutex<Option<H::Connection>>,
    xfer_connection: Mutex<Option<H::Connection>>,
    start_connect_message: AtomicUsize,
    main_thread: ThreadSlot<H::Thread>,
    receive_thread: ThreadSlot<H::Thread>,
    events: [H::Event; EVENTS],
    current_physics_tick: AtomicU32,
    current_communications_tick: AtomicU32,
    last_user_input_time: AtomicU32,
    user_inputs_this_second: AtomicU32,
    last_playback_tick: AtomicU32,
    max_num_connection_trys: AtomicU32,
    num_connection_trys: AtomicU32,
    my_send_to_slot: AtomicU8,
}

impl<H: ClientHost> Client<H> {
    /// The constructor: the threads' events, the lag simulator with lag and loss off, the recorder
    /// passing, the receive thread allowed to go.
    pub fn new(host: H, comms: Arc<Comms>) -> Arc<Self> {
        let events: [H::Event; EVENTS] = std::array::from_fn(|_| host.event_new());
        let c = Arc::new(Client {
            host,
            comms,
            lag: OnceLock::new(),
            rec: OnceLock::new(),
            incoming_lock: ReentrantMutex::new(()),
            incoming: Mutex::new(VecDeque::new()),
            outgoing_lock: ReentrantMutex::new(()),
            outgoing: Mutex::new(VecDeque::new()),
            last_tick_response: AtomicUsize::new(0),
            connection: Mutex::new(None),
            xfer_connection: Mutex::new(None),
            start_connect_message: AtomicUsize::new(0),
            main_thread: ThreadSlot::new(),
            receive_thread: ThreadSlot::new(),
            events,
            current_physics_tick: AtomicU32::new(0),
            current_communications_tick: AtomicU32::new(0),
            last_user_input_time: AtomicU32::new(0),
            user_inputs_this_second: AtomicU32::new(0),
            last_playback_tick: AtomicU32::new(0),
            max_num_connection_trys: AtomicU32::new(1),
            num_connection_trys: AtomicU32::new(0),
            my_send_to_slot: AtomicU8::new(SLOT_NONE),
        });
        let me = Arc::downgrade(&c);
        let lag = LagLoss::new(ClientQ { client: me.clone() });
        let _ = c.lag.set(lag);
        c.lag().disable_lag(false);
        c.lag().disable_receive_loss();
        c.lag().disable_send_loss();
        let rec = RecPlay::new(ClientQ { client: me });
        let _ = c.rec.set(rec);
        c.rec().pass_mode();
        c.host.event_set(c.ev(EV_RECEIVE_CAN_GO));
        c
    }

    /// The destructor's work: the last tick reply given back, the search stopped, the threads, the recorder, the lag
    /// simulator and the events freed.
    pub fn release(&self) {
        let r = self.last_tick_response.load(SeqCst);
        if r != 0 {
            self.host.msg_dereference(r);
        }
        let _ = self.search_for_game(false);
        self.receive_thread.free(&self.host);
        self.main_thread.free(&self.host);
        self.rec().release();
        self.lag().release();
        for e in &self.events {
            self.host.event_free(e);
        }
    }

    pub fn lag(&self) -> &LagLoss<ClientQ<H>> {
        self.lag.get().unwrap()
    }
    pub fn rec(&self) -> &RecPlay<ClientQ<H>> {
        self.rec.get().unwrap()
    }
    fn ev(&self, i: usize) -> &H::Event {
        &self.events[i]
    }
    fn verify(&self, ok: bool, line: u32) {
        if !ok {
            self.host.verify(UNIT, line);
        }
    }
    fn with_incoming<R>(&self, f: impl FnOnce(&mut VecDeque<Msg>) -> R) -> R {
        f(&mut lock(&self.incoming))
    }
    fn with_outgoing<R>(&self, f: impl FnOnce(&mut VecDeque<Msg>) -> R) -> R {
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
    pub fn detected_game_count(&self) -> u32 {
        self.host.detected_game_count()
    }
    pub fn record_playback_mode(&self) -> u8 {
        self.rec().mode()
    }

    /// `ClearIncomingMessages`: every received message not yet handed over given back.
    pub fn clear_incoming_messages(&self) {
        let _g = self.incoming_lock.lock();
        while let Some(m) = self.with_incoming(|q| q.pop_front()) {
            self.host.msg_dereference(m);
        }
    }

    /// `SendStartConnectMessage`: the main thread told to time the connect request (which this holds).
    pub fn send_start_connect_message(&self, m: Msg) {
        self.host.event_set(self.ev(EV_MAIN_START_CONNECT));
        self.host.set_connection_state(ConnectionState::Connecting);
        self.start_connect_message.store(m, SeqCst);
        self.host.msg_reference(m);
    }

    pub fn send_end_connect_message(&self) {
        self.host.event_set(self.ev(EV_MAIN_END_CONNECT));
    }

    /// `SendExitMessage` and `StopThreads`: the receive thread, then the main thread, told to exit and waited for.
    pub fn stop_threads(&self) {
        self.host.event_set(self.ev(EV_RECEIVE_EXIT));
        self.host.event_wait(self.ev(EV_RECEIVE_FINISHED), WAIT_INFINITE);
        self.host.event_set(self.ev(EV_MAIN_EXIT));
        self.host.event_wait(self.ev(EV_MAIN_FINISHED), WAIT_INFINITE);
    }

    /// `StartThreads`: the main and receive threads made at time-critical priority, waited for and named.
    pub fn start_threads(self: &Arc<Self>) {
        let body = |run: fn(&Self), waited_for: &'static [usize]| {
            let (me, lost) = (Arc::clone(self), Arc::clone(self));
            thread_body(move || run(&me), move || waited_for.iter().for_each(|&e| lost.host.event_set(lost.ev(e))))
        };
        // (the receive thread waits for the main thread's word, too)
        let main = &[EV_MAIN_STARTED, EV_MAIN_FINISHED, EV_RECEIVE_CAN_GO];
        let t = self.host.thread_new(THREAD_CL_MAIN, body(Self::main_thread, main));
        self.verify(t.is_some(), 1245);
        self.main_thread.put(t);
        let receive = &[EV_RECEIVE_STARTED, EV_RECEIVE_FINISHED];
        let t = self.host.thread_new(THREAD_CL_RECEIVE, body(Self::receive_thread, receive));
        self.verify(t.is_some(), 1246);
        self.receive_thread.put(t);
        self.main_thread.with(|t| self.host.thread_priority(t));
        self.receive_thread.with(|t| self.host.thread_priority(t));
        self.host.event_wait(self.ev(EV_MAIN_STARTED), WAIT_INFINITE);
        self.host.event_wait(self.ev(EV_RECEIVE_STARTED), WAIT_INFINITE);
        self.main_thread.with(|t| self.host.thread_name(t, "CommMain"));
        self.receive_thread.with(|t| self.host.thread_name(t, "CommRecv"));
    }

    // ---- the connections

    /// `Connect`: a failed one leaves the connection there was.
    pub fn connect(&self, name: &[u8], host: &[u8], address: &[u8]) -> Result<(), ProtocolError> {
        let timeout = self.host.connect_timeout();
        let new = self.host.connect(name, host, address, self.ev(EV_INCOMING_PACKET_AVAILABLE), timeout)?;
        *lock(&self.connection) = Some(new);
        Ok(())
    }

    /// `ConnectForXfer`: the file transfer connection opened when connected.
    fn connect_for_xfer(&self) {
        let Some(connection) = self.connection() else { return };
        if let Ok(new) = self.host.connect_for_xfer(connection, self.ev(EV_XFER_INCOMING_AVAILABLE)) {
            *lock(&self.xfer_connection) = Some(new);
        }
    }

    /// `Disconnect`: the connection's close, or [`NetError::NotConnected`] with none open; the file transfer's
    /// connection closed either way.
    pub fn disconnect(&self) -> Result<(), NetError> {
        let connection = lock(&self.connection).take();
        let closed = match connection {
            Some(connection) => self.host.conn_close(connection).map_err(NetError::from),
            None => Err(NetError::NotConnected),
        };
        let transfer = lock(&self.xfer_connection).take();
        if let Some(transfer) = transfer {
            let _ = self.host.conn_close(transfer);
        }
        closed
    }

    pub fn detected_game(&self, index: u32) -> Result<DetectedGame, ProtocolError> {
        self.host.detected_game(index)
    }

    /// `SearchForGame`: "EEService" games searched for (or no longer).
    pub fn search_for_game(&self, start: bool) -> Result<(), ProtocolError> {
        self.host.search_for_game(start)
    }

    // ---- the queues' callbacks

    /// `LagReceiveLossCallback`: a received message on to the recorder.
    fn lag_receive_loss_callback(&self, m: Msg) {
        self.rec().process(m);
    }

    /// `LagSendLossCallback`: a message exported and sent on the connection unless a recording plays back; given
    /// back either way.
    fn lag_send_loss_callback(&self, m: Msg) -> Result<(), NetError> {
        let result = if self.rec().mode() == MODE_PLAYING {
            Ok(())
        } else {
            let mut data = self.host.msg_export_bytes(m);
            self.verify(!data.is_empty(), 296);
            let sent = self.connection().map_or(Ok(()), |c| self.host.conn_send(c, &mut data));
            self.host.bytes_free();
            sent.map_err(NetError::from)
        };
        self.host.msg_dereference(m);
        result
    }

    /// `RecordPlaybackCallback`: a message processed, except a send-to-all-and-wait message of a tick already seen
    /// (given back).
    fn record_playback_callback(&self, m: Msg) {
        match self.host.msg_s2aw_id(m) {
            None => self.process_message(m),
            Some(tick) if tick > self.last_playback_tick.load(SeqCst) => {
                self.last_playback_tick.store(tick, SeqCst);
                self.process_message(m);
            }
            Some(_) => self.host.msg_dereference(m),
        }
    }

    // ---- the threads

    /// `Main`: the received messages handed to the lag simulator (given back when not connected), the exit, and the
    /// connect request's timing: 10 s after its start, then a retry every 5 s while tries are left, else it fails.
    pub fn main_thread(&self) {
        let mut timeout = WAIT_INFINITE;
        self.host.event_set(self.ev(EV_MAIN_STARTED));
        self.host.fpu_start();
        let events = [
            self.ev(EV_INCOMING_MESSAGE_AVAILABLE),
            self.ev(EV_MAIN_EXIT),
            self.ev(EV_MAIN_START_CONNECT),
            self.ev(EV_MAIN_END_CONNECT),
        ];
        loop {
            self.host.fpu_check();
            match self.host.wait_any_real(&events, timeout) {
                WaitAny::Set(0) => {
                    self.host.event_clear(events[0]);
                    {
                        let _g = self.incoming_lock.lock();
                        while let Some(m) = self.with_incoming(|q| q.pop_front()) {
                            if self.connection().is_none() {
                                self.host.msg_dereference(m);
                            } else {
                                self.lag().process(m);
                            }
                        }
                    }
                    self.host.event_set(self.ev(EV_RECEIVE_CAN_GO));
                }
                WaitAny::Set(1) => {
                    self.host.event_clear(events[1]);
                    self.host.event_set(self.ev(EV_MAIN_FINISHED));
                    return;
                }
                WaitAny::Set(2) => {
                    self.host.event_clear(events[2]);
                    timeout = 10000;
                }
                WaitAny::Set(3) => {
                    self.host.event_clear(events[3]);
                    self.host.set_connection_state(ConnectionState::Connected);
                    timeout = WAIT_INFINITE;
                }
                WaitAny::TimedOut => {
                    let trys = self.num_connection_trys.load(SeqCst).wrapping_add(1);
                    self.num_connection_trys.store(trys, SeqCst);
                    let m = self.start_connect_message.load(SeqCst);
                    if trys < self.max_num_connection_trys.load(SeqCst) {
                        self.host.msg_reference(m);
                        timeout = 5000;
                        self.local_user_input(m, SLOT_NONE);
                    } else {
                        self.max_num_connection_trys.store(1, SeqCst);
                        self.num_connection_trys.store(0, SeqCst);
                        self.host.msg_dereference(m);
                        timeout = WAIT_INFINITE;
                        self.start_connect_message.store(0, SeqCst);
                        self.host.set_connection_state(ConnectionState::Failed);
                    }
                }
                // a failed wait (the original read the error and went on); any other answer is not made
                _ => {}
            }
        }
    }

    /// `Receive`: the game connection's packets read into messages for the main thread (one batch at a time: the
    /// main thread lets the next go), the transfer connection's records assembled and written to the received
    /// file, and the connection's silence: a warning every 10 s, after 75 s the connection lost (when connected,
    /// in a game, and the game does not ignore it).
    pub fn receive_thread(&self) {
        let mut exit = false;
        let mut timed_out = false;
        let mut xfer_buffer: Vec<u8> = Vec::new();
        let mut xfer_received: u32 = 0;
        let mut file: Option<H::File> = None;
        let mut last_time: u32 = 0;
        let mut elapsed: u32 = 0;
        let mut timeout: u32 = SILENCE_STEP;
        let mut buffer = [0u8; PACKET_SIZE];
        let mut xfer_id: u32;
        let percent_done: u32 = 100;
        let status_id: u32 = 3;
        self.host.event_set(self.ev(EV_RECEIVE_STARTED));
        self.host.fpu_start();
        let events =
            [self.ev(EV_INCOMING_PACKET_AVAILABLE), self.ev(EV_RECEIVE_EXIT), self.ev(EV_XFER_INCOMING_AVAILABLE)];
        loop {
            self.host.fpu_check();
            self.host.real_time();
            match self.host.wait_any_real(&events, timeout) {
                WaitAny::Set(0) => 'packets: {
                    self.host.event_clear(events[0]);
                    self.host.event_wait(self.ev(EV_RECEIVE_CAN_GO), WAIT_INFINITE);
                    self.host.event_clear(self.ev(EV_RECEIVE_CAN_GO));
                    let mut count = 0u32;
                    if let Some(c) = self.connection() {
                        while let Ok(length) = self.host.conn_receive(c, &mut buffer) {
                            let m = buffer.get(..length).map_or(0, |data| self.host.msg_from_bytes(Some(data)));
                            if m != 0 {
                                let _g = self.incoming_lock.lock();
                                self.with_incoming(|q| q.push_back(m));
                                count += 1;
                            }
                        }
                        if count > 0 {
                            self.host.event_set(self.ev(EV_INCOMING_MESSAGE_AVAILABLE));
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
                    self.host.event_set(self.ev(EV_RECEIVE_CAN_GO));
                }
                WaitAny::Set(1) => {
                    timeout = SILENCE_STEP;
                    elapsed = 0;
                    self.host.event_clear(events[1]);
                    exit = true;
                }
                WaitAny::Set(2) => {
                    timeout = SILENCE_STEP;
                    elapsed = 0;
                    self.host.event_clear(events[2]);
                    // (NEMXferMessage::StaticExportSize(), a constant, read once)
                    let size = self.host.xfer_export_size();
                    if xfer_received == 0 {
                        xfer_buffer = vec![0u8; size as usize];
                    }
                    let want = size.wrapping_sub(xfer_received);
                    let from = (xfer_received as usize).min(xfer_buffer.len());
                    let to = from.saturating_add(want as usize).min(xfer_buffer.len());
                    let received = self.host.xfer_receive(&mut xfer_buffer[from..to]).unwrap_or(0);
                    xfer_received = xfer_received.wrapping_add(received as u32);
                    if xfer_received > size {
                        self.host.verify(UNIT, 1038);
                    } else if xfer_received == size {
                        let x = self.host.msg_import(&xfer_buffer);
                        xfer_buffer = Vec::new();
                        xfer_received = 0;
                        if x == 0 {
                            continue;
                        }
                        match self.host.msg_get(x, XFER_ID) as u8 {
                            0 => {
                                let data = self.host.msg_xfer_data(x);
                                let Some((id, file_size, name)) = transfer_header(&data) else {
                                    self.host.msg_dereference(x);
                                    continue;
                                };
                                xfer_id = id;
                                file = self.host.create_xfer_file(name, file_size);
                                if file.is_none() {
                                    let slot = self.host.client_slot();
                                    let values = [slot as u32, percent_done, xfer_id, status_id];
                                    let s = self.host.msg_new(MSG_XFER_STATUS, &values);
                                    self.local_user_input(s, SLOT_SERVER);
                                }
                            }
                            1 => {
                                if let Some(file) = file {
                                    let data = self.host.msg_xfer_data(x);
                                    let n = self.host.msg_get(x, XFER_DATA_SIZE) as u32;
                                    if let Some(payload) = data.get(..n as usize) {
                                        let _ = self.host.fsfile_write(file, payload);
                                    }
                                } else {
                                    xfer_id = 0xffff;
                                    let slot = self.host.client_slot();
                                    let values = [slot as u32, percent_done, xfer_id, status_id];
                                    let s = self.host.msg_new(MSG_XFER_STATUS, &values);
                                    self.local_user_input(s, SLOT_SERVER);
                                }
                            }
                            2 => {
                                if let Some(file) = file.take() {
                                    self.host.fsfile_close(file);
                                    self.host.fsfile_free(file);
                                }
                            }
                            3 => {
                                if let Some(file) = file.take() {
                                    self.host.fsfile_close(file);
                                    self.host.fsfile_delete(file);
                                    self.host.fsfile_free(file);
                                }
                            }
                            _ => {}
                        }
                        self.host.msg_dereference(x);
                    }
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
        self.host.event_set(self.ev(EV_RECEIVE_FINISHED));
    }

    // ---- the game's inputs

    /// `ProcessLocalUserInput(m, player)`: the game's client makes it itself (`H::native`), else the host answers.
    /// One that is dropped has been given back; its sender does not wait for it.
    fn local_user_input(&self, m: Msg, player: u8) {
        let _ = if self.host.native() {
            self.process_user_input(m, player, false)
        } else {
            self.host.process_local_user_input(m, player)
        };
    }

    /// `ProcessGuaranteedLocalUserInput` / `ProcessLocalUserInput` (`guaranteed` false): `ProcessUserInputMessage`.
    /// At most 10 inputs a second that count towards the throttle; an accepted input is sent (or queued for the
    /// next tick's reply when guaranteed) unless a recording plays back or the game is paused (some messages go
    /// anyway) or the message is not available to send. Dropped inputs are given back ([`NetError::Dropped`]).
    pub fn process_user_input(&self, m: Msg, player: u8, guaranteed: bool) -> Result<(), NetError> {
        let mut result = Err(NetError::Dropped);
        let mut accepted = true;
        let time = self.host.time();
        if time.wrapping_sub(self.last_user_input_time.load(SeqCst)) > 1000 {
            self.user_inputs_this_second.store(0, SeqCst);
            self.last_user_input_time.store(time, SeqCst);
        } else if self.user_inputs_this_second.load(SeqCst) < 10
            && self.host.msg_flag(m, MsgFlag::CountsTowardsPlayerInputThrottle)
        {
            self.user_inputs_this_second.fetch_add(1, SeqCst);
        } else {
            accepted = false;
        }
        if accepted {
            self.host.msg_set_slot(m, false, player);
            let send = (!self.host.is_playback_recording_session()
                || self.host.msg_type(m) == MSG_CLIENT_RECONNECTION_REQUEST)
                && (self.comms.get(BaseField::IsGamePaused) == 0
                    || self.comms.get(BaseField::IsMultiplayerSession) == 0
                    || self.host.msg_flag(m, MsgFlag::CanSendWhilePaused)
                    || self.host.msg_type(m) == MSG_CLIENT_REQUEST_PAUSE
                    || self.host.msg_type(m) == MSG_CLIENT_RECONNECTION_REQUEST
                    || self.host.msg_type(m) == MSG_CLIENT_DISCONNECTION_NOTIFICATION)
                && self.host.msg_flag(m, MsgFlag::IsAvailableToSend);
            if send {
                self.host.msg_set_slot(m, true, self.my_send_to_slot.load(SeqCst));
                self.host.handle_user_input(m);
                if !guaranteed {
                    result = self.send_a_message(m);
                } else {
                    let _g = self.outgoing_lock.lock();
                    self.with_outgoing(|q| q.push_back(m));
                    result = Ok(());
                }
            } else {
                self.host.msg_dereference(m);
            }
        } else {
            self.host.msg_dereference(m);
        }
        result
    }

    /// `SendAMessage`: through the lag simulator.
    fn send_a_message(&self, m: Msg) -> Result<(), NetError> {
        self.lag().send(m)
    }

    /// An answer to the server. One that is lost is asked for again: the server repeats what has no answer.
    fn answer(&self, m: Msg) {
        let _ = self.send_a_message(m);
    }

    fn new_tick_response(&self, tick: u32) -> Msg {
        let average = self.comms.get(BaseField::AveragePhysicsUpdateTime);
        let processed = self.comms.get(BaseField::CtsProcessed);
        // the last tick processed, the servers' tick, the average physics tick time
        self.host.msg_new(MSG_COMMUNICATIONS_TICK_RESPONSE, &[processed, tick, average])
    }

    /// `ProcessCommunicationsTickMessage`: a new tick handled and answered with the queued inputs (the answer kept);
    /// an old tick answered again (the kept answer when it was that tick's); nothing before the connection's reply.
    fn process_communications_tick_message(&self, m: Msg) {
        let tick = self.host.msg_get(m, TICK_CT) as u32;
        let last = self.comms.get(BaseField::LastTickReceived);
        if last as i32 != -2 {
            let response;
            if tick <= last && last as i32 != -1 {
                let kept = self.last_tick_response.load(SeqCst);
                if kept == 0 || tick != self.host.msg_get(kept, TICK_RESPONSE_SERVERS_TICK) as u32 {
                    response = self.new_tick_response(tick);
                } else {
                    response = kept;
                    self.host.msg_reference(response);
                }
            } else {
                self.current_communications_tick.fetch_add(1, SeqCst);
                self.comms.set(BaseField::LastTickReceived, tick);
                self.host.handle_message(m);
                response = self.new_tick_response(tick);
                {
                    let _g = self.outgoing_lock.lock();
                    if !self.host.is_playback_recording_session() {
                        while let Some(input) = self.with_outgoing(|q| q.front().copied()) {
                            if !self.host.msg_add_input(response, input) {
                                break;
                            }
                            self.with_outgoing(|q| q.pop_front());
                        }
                    }
                }
                let kept = self.last_tick_response.load(SeqCst);
                if kept != 0 {
                    self.host.msg_dereference(kept);
                }
                self.last_tick_response.store(response, SeqCst);
                self.host.msg_reference(response);
            }
            self.host.msg_set_slot(response, true, self.my_send_to_slot.load(SeqCst));
            self.answer(response);
        }
        self.host.msg_dereference(m);
    }

    /// `ProcessMessage`: a message from the server.
    fn process_message(&self, m: Msg) {
        match self.host.msg_type(m) {
            MSG_STOP_GAME => {
                self.host.handle_stop_game();
                let r = self.host.msg_new(MSG_STOP_GAME_RESPONSE, &[]);
                self.answer(r);
            }
            MSG_START_GAME => {
                let offset = self.host.msg_get(m, START_GAME_OFFSET) as u32;
                let time = self.host.handle_start_game(offset);
                let r = self.host.msg_new(MSG_START_GAME_RESPONSE, &[time]);
                self.answer(r);
                self.host.handle_message(m);
            }
            MSG_COMMUNICATIONS_TICK => self.process_communications_tick_message(m),
            MSG_CLIENT_CONNECTION_REQUEST_RESPONSE => {
                let slot = self.host.msg_get(m, CONNECTION_SEND_TO_SLOT) as u8;
                if slot != SLOT_NONE {
                    self.my_send_to_slot.store(self.host.msg_get(m, CONNECTION_SEND_TO_SLOT) as u8, SeqCst);
                    self.connect_for_xfer();
                }
                self.comms.set(BaseField::LastTickReceived, -2i32 as u32);
                self.host.event_set(self.ev(EV_MAIN_END_CONNECT));
                self.host.handle_message(m);
                if self.host.msg_get(m, CONNECTION_ERROR) as i32 == CONNECTION_ACCEPTED {
                    let ct = self.host.msg_get(m, CONNECTION_CT) as u32;
                    self.comms.set(BaseField::LastTickReceived, ct.wrapping_sub(1));
                }
            }
            MSG_WORLD_DATABASE_CHECKSUM => self.host.handle_message(m),
            MSG_SERVER_IS_ALIVE => self.host.msg_dereference(m),
            MSG_CLIENT_RECONNECTION_REQUEST_RESPONSE => {
                let slot = self.host.msg_get(m, RECONNECTION_SEND_TO_SLOT) as u8;
                if slot != SLOT_NONE {
                    self.my_send_to_slot.store(self.host.msg_get(m, RECONNECTION_SEND_TO_SLOT) as u8, SeqCst);
                }
                self.host.handle_message(m);
                let ct = self.host.msg_get(m, RECONNECTION_CT) as u32;
                self.comms.set(BaseField::LastTickReceived, ct.wrapping_sub(1));
            }
            MSG_UNPAUSE_GAME => {
                let id = self.host.msg_get(m, PAUSE_UNIQUE_ID) as u32;
                let r = self.host.msg_new(MSG_UNPAUSE_GAME_RESPONSE, &[id]);
                self.host.msg_set_slot(r, true, self.my_send_to_slot.load(SeqCst));
                self.answer(r);
                self.comms.set(BaseField::IsGamePaused, 0);
            }
            MSG_PAUSE_GAME => {
                let id = self.host.msg_get(m, PAUSE_UNIQUE_ID) as u32;
                let r = self.host.msg_new(MSG_PAUSE_GAME_RESPONSE, &[id]);
                self.host.msg_set_slot(r, true, self.my_send_to_slot.load(SeqCst));
                self.answer(r);
                self.comms.set(BaseField::IsGamePaused, 1);
            }
            _ => self.host.handle_message(m),
        }
    }
}

#[cfg(test)]
mod transfer_tests {
    use super::*;

    #[test]
    fn initial_block_reads_both_words_and_only_the_name() {
        let data = b"\x34\x12\0\0\x78\x56\0\0sample.scn\0padding";
        assert_eq!(transfer_header(data), Some((0x1234, 0x5678, &b"sample.scn"[..])));
        assert_eq!(transfer_header(&data[..7]), None);
        assert_eq!(transfer_header(&data[..11]), Some((0x1234, 0x5678, &b"sam"[..])));
    }
}
