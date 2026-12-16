//! Safe handle-table API of the lock-step client (`client.rs`, `NESynchronousClient` whole in Rust).

use std::sync::atomic::{AtomicUsize, Ordering::SeqCst};
use std::sync::{Arc, Mutex};

use crate::net::client::*;
use crate::net::ffi::{MessageIo, QueueAdapter, QueueServices};
use crate::net::ffi_comms::{comms_of, EeNetComms};
use crate::net::ffi_protocol::*;
use crate::net::native;
use crate::net::qhost::{Ev, FileAccess, FileError, FileH, Msg, QHost, Thr};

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
    fn file_close(&self, f: FileH);
    /// The received file's `Delete()`
    fn file_delete(&self, f: FileH);
    /// `delete` of the received file
    fn file_free(&self, f: FileH);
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
    fn event_new(&self) -> Ev {
        self.q.event_new()
    }
    fn event_free(&self, e: Ev) {
        self.q.event_free(e)
    }
    fn event_set(&self, e: Ev) {
        self.q.event_set(e)
    }
    fn event_clear(&self, e: Ev) {
        self.q.event_clear(e)
    }
    fn event_wait(&self, e: Ev, timeout: u32) -> i32 {
        self.q.event_wait(e, timeout)
    }
    fn thread_new(&self, kind: u32, obj: usize, out: &mut Thr) -> i32 {
        self.q.thread_new(kind, obj, out)
    }
    fn thread_name(&self, t: Thr, name: &str) {
        self.q.thread_name(t, name)
    }
    fn thread_free(&self, t: Thr) {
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
    fn file_create(&self, f: FileH) -> Result<(), FileError> {
        self.q.file_create(f)
    }
    fn file_delete(&self, f: FileH) -> Result<(), FileError> {
        self.q.file_delete(f)
    }
    fn file_open(&self, f: FileH, access: FileAccess) -> Result<(), FileError> {
        self.q.file_open(f, access)
    }
    fn file_close(&self, f: FileH) {
        self.q.file_close(f)
    }
    fn file_write(&self, f: FileH, data: &[u8]) -> Result<(), FileError> {
        self.q.file_write(f, data)
    }
    fn file_write_u32(&self, f: FileH, value: u32) -> Result<(), FileError> {
        self.q.file_write_u32(f, value)
    }
    fn file_read_u32(&self, f: FileH, value: &mut u32) -> Result<(), FileError> {
        self.q.file_read_u32(f, value)
    }
    fn file_read(&self, f: FileH, buf: &mut [u8]) -> Result<(), FileError> {
        self.q.file_read(f, buf)
    }
}

impl ClientHost for ClFfiHost {
    fn wait_any(&self, events: &[Ev], timeout: u32) -> i32 {
        native::wait_any(events, timeout)
    }
    fn real_time(&self) -> u32 {
        native::real_time()
    }
    fn wait_any_real(&self, events: &[Ev], timeout: u32) -> i32 {
        native::wait_any_real(events, timeout)
    }
    fn thread_priority(&self, t: Thr) {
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
    fn connect(&self, name: &[u8], host: &[u8], address: &[u8], event: Ev, out: &mut usize, timeout: u32) -> i32 {
        pr_connect(self.p(), name, host, address, 2, event, out, timeout)
    }
    fn connect_for_xfer(&self, connection: usize, event: Ev, out: &mut usize) -> i32 {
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
    fn fsfile_write(&self, f: FileH, data: &[u8], written: &mut u32) -> i32 {
        let (status, count) = (self.q.io.file_write)(f, data);
        *written = count;
        status
    }
    fn fsfile_close(&self, f: FileH) {
        self.services.file_close(f)
    }
    fn fsfile_delete(&self, f: FileH) {
        self.services.file_delete(f)
    }
    fn fsfile_free(&self, f: FileH) {
        self.services.file_free(f)
    }
    fn create_xfer_file(&self, name: &[u8], size: u32) -> FileH {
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

/// Opaque handle to `NESynchronousClient` (1-based; 0 is null).
pub type EeNetClient = usize;

static CLIENT_TABLE: Mutex<Vec<Option<Arc<Client<ClFfiHost>>>>> = Mutex::new(Vec::new());

fn alloc_client(c: Arc<Client<ClFfiHost>>) -> EeNetClient {
    let mut t = CLIENT_TABLE.lock().unwrap_or_else(|e| e.into_inner());
    let h = if let Some(i) = t.iter().position(Option::is_none) {
        t[i] = Some(c.clone());
        i + 1
    } else {
        t.push(Some(c.clone()));
        t.len()
    };
    c.set_handle(h);
    h
}

/// Bind to this exact transport. A reused numeric slot must never receive
/// local input intended for a previous communications session.
pub fn downgrade(handle: EeNetClient) -> std::sync::Weak<Client<ClFfiHost>> {
    cl(handle).as_ref().map(Arc::downgrade).unwrap_or_default()
}

fn cl(c: EeNetClient) -> Option<Arc<Client<ClFfiHost>>> {
    let idx = c.checked_sub(1)?;
    CLIENT_TABLE.lock().unwrap_or_else(|e| e.into_inner()).get(idx).and_then(|slot| slot.clone())
}

/// The constructor (protocol 0, the events, the lag simulator, the recorder).
pub fn cl_new(
    services: Box<dyn ClientServices>,
    queue: Box<dyn QueueServices>,
    io: MessageIo,
    comms: EeNetComms,
) -> EeNetClient {
    let q = QueueAdapter { services: queue, io };
    let h = ClFfiHost { services, q, protocol: AtomicUsize::new(0) };
    alloc_client(Client::new(h, comms_of(comms)))
}

/// The destructor's work, then the object freed.
pub fn cl_free(c: EeNetClient) {
    let taken = c
        .checked_sub(1)
        .and_then(|idx| CLIENT_TABLE.lock().unwrap_or_else(|e| e.into_inner()).get_mut(idx).and_then(Option::take));
    if let Some(client) = taken {
        client.release();
    }
}

pub fn cl_main_thread(c: EeNetClient) -> u32 {
    cl(c).map_or(0, |client| client.main_thread())
}
pub fn cl_receive_thread(c: EeNetClient) -> u32 {
    cl(c).map_or(0, |client| client.receive_thread())
}
pub fn cl_lag_thread(c: EeNetClient) -> u32 {
    cl(c).map_or(0, |client| client.lag_thread())
}
pub fn cl_playback_thread(c: EeNetClient) -> u32 {
    cl(c).map_or(0, |client| client.playback_thread())
}

pub fn cl_start_threads(c: EeNetClient) {
    if let Some(client) = cl(c) {
        client.start_threads(c);
    }
}
pub fn cl_stop_threads(c: EeNetClient) {
    if let Some(client) = cl(c) {
        client.stop_threads();
    }
}
pub fn cl_send_start_connect_message(c: EeNetClient, msg: usize) {
    if let Some(client) = cl(c) {
        client.send_start_connect_message(msg);
    }
}
pub fn cl_connect_text(c: EeNetClient, name: &[u8], host: &[u8], address: &[u8]) -> i32 {
    cl(c).map_or(0, |client| client.connect(name, host, address))
}
pub fn cl_disconnect(c: EeNetClient) -> i32 {
    cl(c).map_or(0, |client| client.disconnect())
}
pub fn cl_detected_game(c: EeNetClient, index: u32) -> (i32, Option<DetectedGameInfo>) {
    cl(c).map_or((0, None), |client| client.detected_game(index))
}
pub fn cl_detected_game_count(c: EeNetClient) -> u32 {
    cl(c).map_or(0, |client| client.detected_game_count())
}
pub fn cl_search_for_game(c: EeNetClient, start: bool) -> i32 {
    cl(c).map_or(0, |client| client.search_for_game(start))
}
pub fn cl_process_user_input(c: EeNetClient, msg: usize, player: u8, guaranteed: bool) -> i32 {
    cl(c).map_or(0, |client| client.process_user_input(msg, player, guaranteed))
}
pub fn cl_connection(c: EeNetClient) -> usize {
    cl(c).map_or(0, |client| client.connection())
}
pub fn cl_current_communications_tick(c: EeNetClient) -> u32 {
    cl(c).map_or(0, |client| client.current_communications_tick())
}
pub fn cl_set_current_communications_tick(c: EeNetClient, tick: u32) {
    if let Some(client) = cl(c) {
        client.set_current_communications_tick(tick);
    }
}
pub fn cl_current_physics_tick(c: EeNetClient) -> u32 {
    cl(c).map_or(0, |client| client.current_physics_tick())
}
pub fn cl_set_current_physics_tick(c: EeNetClient, tick: u32) {
    if let Some(client) = cl(c) {
        client.set_current_physics_tick(tick);
    }
}
pub fn cl_my_send_to_slot(c: EeNetClient) -> u8 {
    cl(c).map_or(0, |client| client.my_send_to_slot())
}
pub fn cl_set_my_send_to_slot(c: EeNetClient, slot: u8) {
    if let Some(client) = cl(c) {
        client.set_my_send_to_slot(slot);
    }
}
pub fn cl_num_connection_trys(c: EeNetClient) -> u32 {
    cl(c).map_or(0, |client| client.num_connection_trys())
}
pub fn cl_set_max_num_connection_trys(c: EeNetClient, max: u32) {
    if let Some(client) = cl(c) {
        client.set_max_num_connection_trys(max);
    }
}
pub fn cl_record_playback_mode(c: EeNetClient) -> u8 {
    cl(c).map_or(1, |client| client.record_playback_mode())
}
pub fn cl_set_slow_playback(c: EeNetClient) {
    if let Some(client) = cl(c) {
        client.rec().set_slow_playback();
    }
}
pub fn cl_set_normal_playback(c: EeNetClient) {
    if let Some(client) = cl(c) {
        client.rec().set_normal_playback();
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::net::ffi::tests::{io, Log as QueueLog};

    /// One typed call the client made on the game.
    #[derive(Clone, Debug, PartialEq, Eq)]
    enum Call {
        ExportSize,
        Type(Msg),
        Flag(Msg, MsgFlag),
        SetSlot(Msg, bool, u8),
        Get(Msg, u32),
        AddInput(Msg, Msg),
        Close(FileH),
        Delete(FileH),
        Free(FileH),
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
        fn file_close(&self, f: FileH) {
            self.push(Call::Close(f));
        }
        fn file_delete(&self, f: FileH) {
            self.push(Call::Delete(f));
        }
        fn file_free(&self, f: FileH) {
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
        h.fsfile_close(11);
        h.fsfile_delete(11);
        h.fsfile_free(11);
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
                Close(11),
                Delete(11),
                Free(11),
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
        assert_eq!(h.fsfile_write(2, b"abcd", &mut written), 0);
        assert_eq!(written, 4);
        assert!(log.0.lock().unwrap().is_empty());
    }
}
