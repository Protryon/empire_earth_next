//! The lock-step client's handle and the game's services (`client.rs`, `NESynchronousClient` whole in Rust).

use std::num::NonZeroUsize;
use std::sync::atomic::{AtomicUsize, Ordering::SeqCst};
use std::sync::{Arc, Weak};

use ee_base::fs::{self, FileHandle};

use crate::net::client::*;
use crate::net::ffi::{MessageIo, QueueAdapter, QueueServices};
use crate::net::ffi_comms::CommsId;
use crate::net::ffi_protocol::*;
use crate::net::handles::{NetError, Table};
use crate::net::native;
use crate::net::qhost::{FileAccess, Msg, QHost, Wait, WaitAny, ERROR_ALREADY_EXISTS};

/// A message's virtual flags
#[repr(u32)]
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum EeNetClMsgFlag {
    CountsTowardsPlayerInputThrottle = 0,
    CanSendWhilePaused = 1,
    IsAvailableToSend = 2,
}

/// What the game serves the lock-step client: its messages' members and flags, the received transfer file, and the
/// game's `EEClient` members. The transport (the protocol, its connections and the game search), the clock, the events
/// and the threads are the engine's own.
pub trait ClientServices: Send + Sync {
    /// `NEMRecord::XferExportSize`: the transfer message's exported size
    fn xfer_export_size(&self) -> u32;
    /// `GetType()`
    fn msg_type(&self, m: Msg) -> u8;
    /// One of the message's virtual flags
    fn msg_flag(&self, m: Msg, flag: MsgFlag) -> bool;
    /// `SetOriginatingSlot(slot)` (`originating`) or `SetForSpecificSlot(slot)`
    fn msg_set_slot(&self, m: Msg, originating: bool, slot: u8);
    /// An engine message's member `i` (`NEMRecord`'s numbering)
    fn msg_get(&self, m: Msg, i: u32) -> usize;
    /// `NEMCommunicationsTickResponse::AddPlayerInput(input)`
    fn msg_add_input(&self, response: Msg, input: Msg) -> i32;
    /// The received file's `Close()`
    fn file_close(&self, f: FileHandle);
    /// The received file's `Delete()`
    fn file_delete(&self, f: FileHandle);
    /// `delete` of the received file
    fn file_free(&self, f: FileHandle);
    /// `IsPlaybackRecordingSession()` (the game: a server migration in progress)
    fn is_playback_recording_session(&self) -> bool;
    /// `GetConnectTimeout()` (the game: its network adapter preference)
    fn connect_timeout(&self) -> u32;
    /// `GetClientSlot()`: 0xff until the server accepts the client
    fn client_slot(&self) -> u8;
    /// `IgnoreConnectionTimeout()`: set once booted
    fn ignore_connection_timeout(&self) -> bool;
    /// `SetConnectionState(state)`: 0 could not connect, 1 connecting, 4 connecting with retries
    fn set_connection_state(&self, state: i32);
    /// `HandleMessage(m)`
    fn handle_message(&self, m: Msg);
    /// `HandleUserInput(m)`
    fn handle_user_input(&self, m: Msg);
    /// `HandleConnectionLost()`
    fn handle_connection_lost(&self);
    /// `HandleStartGame(offset)`
    fn handle_start_game(&self, offset: u32) -> u32;
    /// `HandleStopGame()`
    fn handle_stop_game(&self);
    /// `HandleConnectionTimeoutWarning(remaining)`
    fn handle_connection_timeout_warning(&self, remaining: u32);
}

/// The service the game searches for
const SERVICE: &[u8] = b"EEService";

/// The game's client: the game's [`ClientServices`], the engine's protocol (protocol 0, which `protocol_get` records),
/// clock, events and threads.
pub struct ClFfiHost {
    services: Box<dyn ClientServices>,
    q: QueueAdapter,
    protocol: AtomicUsize,
}

impl ClFfiHost {
    fn p(&self) -> usize {
        self.protocol.load(SeqCst)
    }
}

impl QHost for ClFfiHost {
    type Event = native::Event;
    type Thread = native::Thread;
    type File = FileHandle;
    fn time(&self) -> u32 {
        self.q.time()
    }
    fn verify(&self, unit: u32, line: u32) {
        self.q.verify(unit, line)
    }
    fn fpu_start(&self) {
        self.q.fpu_start()
    }
    fn fpu_check(&self) {
        self.q.fpu_check()
    }
    fn event_new(&self) -> native::Event {
        self.q.event_new()
    }
    fn event_free(&self, e: &native::Event) {
        self.q.event_free(e)
    }
    fn event_set(&self, e: &native::Event) {
        self.q.event_set(e)
    }
    fn event_clear(&self, e: &native::Event) {
        self.q.event_clear(e)
    }
    fn event_wait(&self, e: &native::Event, timeout: u32) -> Wait {
        self.q.event_wait(e, timeout)
    }
    fn thread_new(&self, kind: u32, obj: usize) -> Option<native::Thread> {
        self.q.thread_new(kind, obj)
    }
    fn thread_name(&self, t: &native::Thread, name: &str) {
        self.q.thread_name(t, name)
    }
    fn thread_free(&self, t: native::Thread) {
        self.q.thread_free(t)
    }
    fn msg_reference(&self, m: Msg) {
        self.q.msg_reference(m)
    }
    fn msg_dereference(&self, m: Msg) {
        self.q.msg_dereference(m)
    }
    fn msg_export_size(&self, m: Msg) -> u32 {
        self.q.msg_export_size(m)
    }
    fn msg_export(&self, m: Msg, buf: &mut [u8]) -> u32 {
        self.q.msg_export(m, buf)
    }
    fn msg_from_bytes(&self, data: Option<&[u8]>) -> Msg {
        self.q.msg_from_bytes(data)
    }
    fn deliver(&self, kind: u32, m: Msg) -> i32 {
        self.q.deliver(kind, m)
    }
    fn file_create(&self, f: FileHandle) -> fs::Result<()> {
        self.q.file_create(f)
    }
    fn file_delete(&self, f: FileHandle) -> fs::Result<()> {
        self.q.file_delete(f)
    }
    fn file_open(&self, f: FileHandle, access: FileAccess) -> fs::Result<()> {
        self.q.file_open(f, access)
    }
    fn file_close(&self, f: FileHandle) {
        self.q.file_close(f)
    }
    fn file_write(&self, f: FileHandle, data: &[u8]) -> fs::Result<()> {
        self.q.file_write(f, data)
    }
    fn file_write_u32(&self, f: FileHandle, value: u32) -> fs::Result<()> {
        self.q.file_write_u32(f, value)
    }
    fn file_read_u32(&self, f: FileHandle, value: &mut u32) -> fs::Result<()> {
        self.q.file_read_u32(f, value)
    }
    fn file_read(&self, f: FileHandle, buf: &mut [u8]) -> fs::Result<usize> {
        self.q.file_read(f, buf)
    }
}

impl ClientHost for ClFfiHost {
    fn wait_any(&self, events: &[&native::Event], timeout: u32) -> WaitAny {
        native::wait_any(events, timeout)
    }
    fn real_time(&self) -> u32 {
        native::real_time()
    }
    fn wait_any_real(&self, events: &[&native::Event], timeout: u32) -> WaitAny {
        native::wait_any_real(events, timeout)
    }
    fn thread_priority(&self, t: &native::Thread) {
        native::thread_priority(t)
    }
    fn protocol_count(&self) -> u32 {
        pr_count()
    }
    fn protocol_get(&self, out: &mut usize) -> i32 {
        let r = pr_get(0, out);
        self.protocol.store(*out, SeqCst);
        r
    }
    fn connect(
        &self,
        name: &[u8],
        host: &[u8],
        address: &[u8],
        event: &native::Event,
        out: &mut usize,
        timeout: u32,
    ) -> i32 {
        pr_connect(self.p(), name, host, address, 2, event, out, timeout)
    }
    fn connect_for_xfer(&self, connection: usize, event: &native::Event, out: &mut usize) -> i32 {
        pr_connect_for_xfer(self.p(), connection, 1, event, out)
    }
    fn conn_close(&self, connection: usize) -> i32 {
        pr_close(self.p(), connection, false)
    }
    fn conn_receive(&self, connection: usize, buf: &mut [u8], length: &mut u32) -> i32 {
        pr_receive(self.p(), connection, buf, length)
    }
    fn conn_send(&self, connection: usize, data: &mut [u8]) -> i32 {
        pr_send(self.p(), connection, data)
    }
    fn detected_game_count(&self) -> u32 {
        pr_detected_game_count(self.p())
    }
    fn detected_game(&self, index: u32) -> (i32, Option<DetectedGameInfo>) {
        pr_detected_game(self.p(), index)
    }
    fn search_for_game(&self, start: bool) -> i32 {
        pr_search_for_game(self.p(), SERVICE, start)
    }
    fn xfer_receive(&self, buf: &mut [u8], received: &mut u32) -> i32 {
        pr_xfer_receive(self.p(), buf, received)
    }
    fn xfer_export_size(&self) -> u32 {
        self.services.xfer_export_size()
    }
    fn msg_type(&self, m: Msg) -> u8 {
        self.services.msg_type(m)
    }
    fn msg_flag(&self, m: Msg, f: MsgFlag) -> bool {
        self.services.msg_flag(m, f)
    }
    fn msg_set_slot(&self, m: Msg, originating: bool, slot: u8) {
        self.services.msg_set_slot(m, originating, slot)
    }
    fn msg_s2aw_id(&self, m: Msg, out: &mut u32) -> bool {
        (self.q.io.wait_id)(m, out)
    }
    fn msg_get(&self, m: Msg, i: u32) -> usize {
        self.services.msg_get(m, i)
    }
    fn msg_new(&self, message_type: u8, values: &[u32]) -> Msg {
        (self.q.io.make_fixed)(message_type, values)
    }
    fn msg_import(&self, data: &[u8]) -> Msg {
        (self.q.io.import_transfer)(data)
    }
    fn msg_add_input(&self, response: Msg, input: Msg) -> i32 {
        self.services.msg_add_input(response, input)
    }
    fn msg_export_bytes(&self, m: Msg) -> Vec<u8> {
        (self.q.io.export)(m)
    }
    fn msg_xfer_data(&self, m: Msg) -> Vec<u8> {
        (self.q.io.transfer_data)(m)
    }
    fn fsfile_write(&self, f: FileHandle, data: &[u8], written: &mut u32) -> fs::Result<()> {
        let result = (self.q.io.file_write)(f, data);
        *written = result.as_ref().map_or(0, |&n| n as u32);
        result.map(drop)
    }
    fn fsfile_close(&self, f: FileHandle) {
        self.services.file_close(f)
    }
    fn fsfile_delete(&self, f: FileHandle) {
        self.services.file_delete(f)
    }
    fn fsfile_free(&self, f: FileHandle) {
        self.services.file_free(f)
    }
    fn create_xfer_file(&self, name: &[u8], size: u32) -> Option<FileHandle> {
        (self.q.io.create_transfer_file)(name, size)
    }
    fn is_playback_recording_session(&self) -> bool {
        self.services.is_playback_recording_session()
    }
    fn connect_timeout(&self) -> u32 {
        self.services.connect_timeout()
    }
    fn client_slot(&self) -> u8 {
        self.services.client_slot()
    }
    fn ignore_connection_timeout(&self) -> bool {
        self.services.ignore_connection_timeout()
    }
    fn set_connection_state(&self, state: i32) {
        self.services.set_connection_state(state)
    }
    fn handle_message(&self, m: Msg) {
        self.services.handle_message(m)
    }
    fn handle_user_input(&self, m: Msg) {
        self.services.handle_user_input(m)
    }
    fn handle_connection_lost(&self) {
        self.services.handle_connection_lost()
    }
    fn handle_start_game(&self, offset: u32) -> u32 {
        self.services.handle_start_game(offset)
    }
    fn handle_stop_game(&self) {
        self.services.handle_stop_game()
    }
    fn handle_connection_timeout_warning(&self, remaining: u32) {
        self.services.handle_connection_timeout_warning(remaining)
    }
    /// Never reached: the game's client makes its local inputs itself ([`ClientHost::native`]).
    fn process_local_user_input(&self, _m: Msg, _player: u8) -> i32 {
        0
    }
    fn native(&self) -> bool {
        true
    }
}

/// A handle to the lock-step client (`NESynchronousClient`): never null, never reused. A freed client's calls do
/// nothing: its reads answer `None` and its operations [`NetError::Gone`].
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub struct ClientId(NonZeroUsize);

static CLIENTS: Table<Client<ClFfiHost>> = Table::new();

impl ClientId {
    /// The constructor (protocol 0, the events, the lag simulator, the recorder).
    pub fn new(
        services: Box<dyn ClientServices>,
        queue: Box<dyn QueueServices>,
        io: MessageIo,
        comms: CommsId,
    ) -> Self {
        let q = QueueAdapter { services: queue, io };
        let h = ClFfiHost { services, q, protocol: AtomicUsize::new(0) };
        let client = Client::new(h, comms.state());
        let id = Self(CLIENTS.insert(client.clone()));
        client.set_handle(id.raw());
        id
    }

    /// The handle a thread entry was given (`QHost::thread_new`'s object).
    pub(crate) fn from_raw(raw: usize) -> Option<Self> {
        NonZeroUsize::new(raw).map(Self)
    }

    fn raw(self) -> usize {
        self.0.get()
    }

    fn live(self) -> Option<Arc<Client<ClFfiHost>>> {
        CLIENTS.get(self.0)
    }

    /// An operation on the live client: [`NetError::Gone`] (nothing done) when there is none.
    fn op(self, f: impl FnOnce(&Client<ClFfiHost>)) -> Result<(), NetError> {
        self.live().map(|client| f(&client)).ok_or(NetError::Gone)
    }

    /// Bind to this exact transport: a later client never receives local input meant for this one.
    pub fn downgrade(self) -> Weak<Client<ClFfiHost>> {
        self.live().as_ref().map(Arc::downgrade).unwrap_or_default()
    }

    /// The destructor's work, then the object freed.
    pub fn free(self) {
        if let Some(client) = CLIENTS.take(self.0) {
            client.release();
        }
    }

    pub fn main_thread(self) -> Option<u32> {
        self.live().map(|client| client.main_thread())
    }
    pub fn receive_thread(self) -> Option<u32> {
        self.live().map(|client| client.receive_thread())
    }
    pub fn lag_thread(self) -> Option<u32> {
        self.live().map(|client| client.lag_thread())
    }
    pub fn playback_thread(self) -> Option<u32> {
        self.live().map(|client| client.playback_thread())
    }
    pub fn start_threads(self) -> Result<(), NetError> {
        self.op(|client| client.start_threads(self.raw()))
    }
    pub fn stop_threads(self) -> Result<(), NetError> {
        self.op(|client| client.stop_threads())
    }
    pub fn send_start_connect_message(self, msg: usize) -> Result<(), NetError> {
        self.op(|client| client.send_start_connect_message(msg))
    }
    /// `Connect`: the plug-in's status as [`NetError::Engine`] when it failed.
    pub fn connect_text(self, name: &[u8], host: &[u8], address: &[u8]) -> Result<(), NetError> {
        NetError::check(self.live().ok_or(NetError::Gone)?.connect(name, host, address))
    }
    /// `Disconnect`: [`NetError::NotConnected`] with no connection open, else the close's status.
    pub fn disconnect(self) -> Result<(), NetError> {
        match self.live().ok_or(NetError::Gone)?.disconnect() {
            ERROR_ALREADY_EXISTS => Err(NetError::NotConnected),
            code => NetError::check(code),
        }
    }
    /// `GetDetectedGame(index)`: the game's name, host and address, or the plug-in's status (past the last).
    pub fn detected_game(self, index: u32) -> Result<DetectedGameInfo, NetError> {
        match self.live().ok_or(NetError::Gone)?.detected_game(index) {
            (_, Some(game)) => Ok(game),
            (code, None) => Err(NetError::Engine(code)),
        }
    }
    pub fn detected_game_count(self) -> Option<u32> {
        self.live().map(|client| client.detected_game_count())
    }
    /// `SearchForGame`: the plug-in's status as [`NetError::Engine`] when it failed.
    pub fn search_for_game(self, start: bool) -> Result<(), NetError> {
        NetError::check(self.live().ok_or(NetError::Gone)?.search_for_game(start))
    }
    /// `ProcessUserInput`: [`NetError::Engine`] for an input throttled or not sendable (7) or a failed send.
    pub fn process_user_input(self, msg: usize, player: u8, guaranteed: bool) -> Result<(), NetError> {
        NetError::check(self.live().ok_or(NetError::Gone)?.process_user_input(msg, player, guaranteed))
    }
    pub fn connection(self) -> Option<usize> {
        self.live().map(|client| client.connection())
    }
    pub fn current_communications_tick(self) -> Option<u32> {
        self.live().map(|client| client.current_communications_tick())
    }
    pub fn set_current_communications_tick(self, tick: u32) -> Result<(), NetError> {
        self.op(|client| client.set_current_communications_tick(tick))
    }
    pub fn current_physics_tick(self) -> Option<u32> {
        self.live().map(|client| client.current_physics_tick())
    }
    pub fn set_current_physics_tick(self, tick: u32) -> Result<(), NetError> {
        self.op(|client| client.set_current_physics_tick(tick))
    }
    pub fn my_send_to_slot(self) -> Option<u8> {
        self.live().map(|client| client.my_send_to_slot())
    }
    pub fn set_my_send_to_slot(self, slot: u8) -> Result<(), NetError> {
        self.op(|client| client.set_my_send_to_slot(slot))
    }
    pub fn num_connection_trys(self) -> Option<u32> {
        self.live().map(|client| client.num_connection_trys())
    }
    pub fn set_max_num_connection_trys(self, max: u32) -> Result<(), NetError> {
        self.op(|client| client.set_max_num_connection_trys(max))
    }
    pub fn record_playback_mode(self) -> Option<u8> {
        self.live().map(|client| client.record_playback_mode())
    }
    pub fn set_slow_playback(self) -> Result<(), NetError> {
        self.op(|client| client.rec().set_slow_playback())
    }
    pub fn set_normal_playback(self) -> Result<(), NetError> {
        self.op(|client| client.rec().set_normal_playback())
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::net::ffi::tests::{io, Log as QueueLog};
    use std::sync::Mutex;

    /// One typed call the client made on the game.
    #[derive(Clone, Debug, PartialEq, Eq)]
    enum Call {
        ExportSize,
        Type(Msg),
        Flag(Msg, MsgFlag),
        SetSlot(Msg, bool, u8),
        Get(Msg, u32),
        AddInput(Msg, Msg),
        Close(FileHandle),
        Delete(FileHandle),
        Free(FileHandle),
        Migrating,
        ConnectTimeout,
        Slot,
        IgnoreTimeout,
        State(i32),
        Message(Msg),
        UserInput(Msg),
        Lost,
        Start(u32),
        Stop,
        Warning(u32),
    }

    /// Logs every call in order; each answer is derived from the call so a wrong forward shows.
    #[derive(Default)]
    struct Log(Mutex<Vec<Call>>);

    impl Log {
        fn push(&self, call: Call) {
            self.0.lock().unwrap().push(call);
        }
    }

    impl ClientServices for Arc<Log> {
        fn xfer_export_size(&self) -> u32 {
            self.push(Call::ExportSize);
            0x40c
        }
        fn msg_type(&self, m: Msg) -> u8 {
            self.push(Call::Type(m));
            m as u8 + 1
        }
        fn msg_flag(&self, m: Msg, flag: MsgFlag) -> bool {
            self.push(Call::Flag(m, flag));
            flag == MsgFlag::CanSendWhilePaused
        }
        fn msg_set_slot(&self, m: Msg, originating: bool, slot: u8) {
            self.push(Call::SetSlot(m, originating, slot));
        }
        fn msg_get(&self, m: Msg, i: u32) -> usize {
            self.push(Call::Get(m, i));
            m * 100 + i as usize
        }
        fn msg_add_input(&self, response: Msg, input: Msg) -> i32 {
            self.push(Call::AddInput(response, input));
            -(input as i32)
        }
        fn file_close(&self, f: FileHandle) {
            self.push(Call::Close(f));
        }
        fn file_delete(&self, f: FileHandle) {
            self.push(Call::Delete(f));
        }
        fn file_free(&self, f: FileHandle) {
            self.push(Call::Free(f));
        }
        fn is_playback_recording_session(&self) -> bool {
            self.push(Call::Migrating);
            true
        }
        fn connect_timeout(&self) -> u32 {
            self.push(Call::ConnectTimeout);
            7
        }
        fn client_slot(&self) -> u8 {
            self.push(Call::Slot);
            0xff
        }
        fn ignore_connection_timeout(&self) -> bool {
            self.push(Call::IgnoreTimeout);
            false
        }
        fn set_connection_state(&self, state: i32) {
            self.push(Call::State(state));
        }
        fn handle_message(&self, m: Msg) {
            self.push(Call::Message(m));
        }
        fn handle_user_input(&self, m: Msg) {
            self.push(Call::UserInput(m));
        }
        fn handle_connection_lost(&self) {
            self.push(Call::Lost);
        }
        fn handle_start_game(&self, offset: u32) -> u32 {
            self.push(Call::Start(offset));
            offset ^ 1
        }
        fn handle_stop_game(&self) {
            self.push(Call::Stop);
        }
        fn handle_connection_timeout_warning(&self, remaining: u32) {
            self.push(Call::Warning(remaining));
        }
    }

    fn host() -> (ClFfiHost, Arc<Log>, Arc<QueueLog>) {
        let log = Arc::new(Log::default());
        let queue = Arc::new(QueueLog::default());
        let q = QueueAdapter { services: Box::new(queue.clone()), io: io() };
        (ClFfiHost { services: Box::new(log.clone()), q, protocol: AtomicUsize::new(0) }, log, queue)
    }

    /// A handle that names no client (never made; a freed entry reads the same, `handles.rs`): reads `None`,
    /// operations [`NetError::Gone`], nothing done.
    #[test]
    fn a_never_made_client_is_gone() {
        assert!(ClientId::from_raw(0).is_none());
        let gone = ClientId::from_raw(usize::MAX).unwrap();
        assert_eq!(gone.main_thread(), None);
        assert_eq!(gone.receive_thread(), None);
        assert_eq!(gone.connect_text(b"n", b"EEService", b""), Err(NetError::Gone));
        assert_eq!(gone.disconnect(), Err(NetError::Gone));
        assert_eq!(gone.detected_game(0), Err(NetError::Gone));
        assert_eq!(gone.detected_game_count(), None);
        assert_eq!(gone.search_for_game(true), Err(NetError::Gone));
        assert_eq!(gone.process_user_input(5, 0, true), Err(NetError::Gone));
        assert_eq!(gone.connection(), None);
        assert_eq!(gone.current_communications_tick(), None);
        assert_eq!(gone.current_physics_tick(), None);
        assert_eq!(gone.my_send_to_slot(), None);
        assert_eq!(gone.num_connection_trys(), None);
        assert_eq!(gone.record_playback_mode(), None);
        assert!(gone.downgrade().upgrade().is_none());
        assert_eq!(gone.start_threads(), Err(NetError::Gone));
        assert_eq!(gone.stop_threads(), Err(NetError::Gone));
        assert_eq!(gone.send_start_connect_message(5), Err(NetError::Gone));
        assert_eq!(gone.set_current_communications_tick(1), Err(NetError::Gone));
        assert_eq!(gone.set_current_physics_tick(1), Err(NetError::Gone));
        assert_eq!(gone.set_my_send_to_slot(1), Err(NetError::Gone));
        assert_eq!(gone.set_max_num_connection_trys(1), Err(NetError::Gone));
        assert_eq!(gone.set_slow_playback(), Err(NetError::Gone));
        assert_eq!(gone.set_normal_playback(), Err(NetError::Gone));
        gone.free();
        assert_eq!(NetError::Gone.code(), 3);
    }

    /// Every game call reaches the game once, in the client's order, with its arguments; every answer (status codes
    /// included) comes back unchanged.
    #[test]
    fn game_calls_keep_their_order_arguments_and_answers() {
        let (h, log, queue) = host();
        assert_eq!(h.xfer_export_size(), 0x40c);
        assert_eq!(h.msg_type(4), 5);
        assert!(h.msg_flag(4, MsgFlag::CanSendWhilePaused));
        assert!(!h.msg_flag(4, MsgFlag::IsAvailableToSend));
        assert!(!h.msg_flag(4, MsgFlag::CountsTowardsPlayerInputThrottle));
        h.msg_set_slot(4, true, 3);
        h.msg_set_slot(4, false, 0xfe);
        assert_eq!(h.msg_get(4, 2), 402);
        assert_eq!(h.msg_add_input(4, 9), -9);
        let eleven = crate::net::ffi::tests::file();
        h.fsfile_close(eleven);
        h.fsfile_delete(eleven);
        h.fsfile_free(eleven);
        assert!(h.is_playback_recording_session());
        assert_eq!(h.connect_timeout(), 7);
        assert_eq!(h.client_slot(), 0xff);
        assert!(!h.ignore_connection_timeout());
        h.set_connection_state(-1);
        h.set_connection_state(4);
        h.handle_message(6);
        h.handle_user_input(8);
        h.handle_connection_lost();
        assert_eq!(h.handle_start_game(0x10), 0x11);
        h.handle_stop_game();
        h.handle_connection_timeout_warning(3000);
        use Call::*;
        assert_eq!(
            *log.0.lock().unwrap(),
            [
                ExportSize,
                Type(4),
                Flag(4, MsgFlag::CanSendWhilePaused),
                Flag(4, MsgFlag::IsAvailableToSend),
                Flag(4, MsgFlag::CountsTowardsPlayerInputThrottle),
                SetSlot(4, true, 3),
                SetSlot(4, false, 0xfe),
                Get(4, 2),
                AddInput(4, 9),
                Close(eleven),
                Delete(eleven),
                Free(eleven),
                Migrating,
                ConnectTimeout,
                Slot,
                IgnoreTimeout,
                State(-1),
                State(4),
                Message(6),
                UserInput(8),
                Lost,
                Start(0x10),
                Stop,
                Warning(3000),
            ]
        );
        assert!(queue.calls.lock().unwrap().is_empty());
        eleven.free();
    }

    /// The client makes its local inputs itself and the message I/O answers the export and the received file's
    /// writes: none of them reaches the game's client services.
    #[test]
    fn engine_calls_stay_with_the_engine() {
        let (h, log, _) = host();
        assert!(h.native());
        assert_eq!(h.process_local_user_input(5, 1), 0);
        assert_eq!(h.msg_export_bytes(5), [5, 5, 5]);
        let mut written = 0;
        let two = crate::net::ffi::tests::file();
        assert_eq!(h.fsfile_write(two, b"abcd", &mut written), Ok(()));
        assert_eq!(written, 4);
        two.free();
        assert!(log.0.lock().unwrap().is_empty());
    }
}
