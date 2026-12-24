//! The lock-step client's handle and the game's services (`client.rs`, `NESynchronousClient` whole in Rust).

use std::fmt;
use std::sync::{Arc, Weak};
use std::time::Duration;

use ee_net_tcp::plugin::{Connection, ProtocolError};

use crate::net::client::*;
use crate::net::comms::Comms;
use crate::net::ffi::{MessageIo, QueueAdapter};
use crate::net::handles::{NetError, Slot};
use crate::net::native;
use crate::net::protocol::Plugin;
use crate::net::qhost::{Message, QHost, ThreadBody, Wait, WaitAny};
use crate::net::Seat;

/// A message's virtual flags
#[repr(u32)]
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum EeNetClMsgFlag {
    CountsTowardsPlayerInputThrottle = 0,
    CanSendWhilePaused = 1,
    IsAvailableToSend = 2,
}

/// What the game serves the lock-step client: its messages' members and flags, and the game's `EEClient`
/// members. The transport (the protocol, its connections), the clock, the events
/// and the threads are the engine's own.
pub trait ClientServices<M>: Send + Sync {
    /// `GetType()`
    fn msg_type(&self, m: &M) -> u8;
    /// One of the message's virtual flags
    fn msg_flag(&self, m: &M, flag: MsgFlag) -> bool;
    /// Whom the message is from
    fn msg_set_sender(&self, m: &mut M, seat: Option<Seat>);
    /// Whom the message is for: `None` for everybody
    fn msg_set_receiver(&self, m: &mut M, seat: Option<Seat>);
    /// An engine message's member `i` (`NEMRecord`'s numbering)
    fn msg_get(&self, m: &M, i: u32) -> usize;
    /// `NEMCommunicationsTickResponse::AddPlayerInput(input)`
    fn msg_add_input(&self, response: &mut M, input: &M) -> bool;
    /// `IsPlaybackRecordingSession()` (the game: a server migration in progress)
    fn is_playback_recording_session(&self) -> bool;
    /// `GetConnectTimeout()` (the game: its network adapter preference)
    fn connect_timeout(&self) -> u32;
    /// `IgnoreConnectionTimeout()`: set once booted
    fn ignore_connection_timeout(&self) -> bool;
    /// `SetConnectionState(state)`
    fn set_connection_state(&self, state: ConnectionState);
    /// `HandleMessage(m)`
    fn handle_message(&self, m: &M);
    /// `HandleUserInput(m)`
    fn handle_user_input(&self, m: &mut M);
    /// Notes an input in the game log that is too large to be sent
    fn refuse_user_input(&self, m: &M);
    /// `HandleConnectionLost()`
    fn handle_connection_lost(&self);
    /// `HandleStartGame(offset)`
    fn handle_start_game(&self, offset: u32) -> u32;
    /// `HandleStopGame()`
    fn handle_stop_game(&self);
    /// `HandleConnectionTimeoutWarning(remaining)`
    fn handle_connection_timeout_warning(&self, remaining: u32);
}

/// The game's client: the game's [`ClientServices`], its session's network plug-in, the engine's clock, events and
/// threads.
pub struct ClFfiHost<M: Message> {
    services: Box<dyn ClientServices<M>>,
    q: QueueAdapter<M>,
    plugin: Arc<Plugin>,
}

impl<M: Message> QHost for ClFfiHost<M> {
    type Event = native::Event;
    type Thread = native::Thread;
    type Msg = M;
    fn time(&self) -> u32 {
        self.q.time()
    }
    fn verify(&self, unit: u32, line: u32) {
        self.q.verify(unit, line)
    }
    fn round_to_nearest(&self) {
        self.q.round_to_nearest()
    }
    fn event_new(&self) -> native::Event {
        self.q.event_new()
    }
    fn event_set(&self, e: &native::Event) {
        self.q.event_set(e)
    }
    fn event_clear(&self, e: &native::Event) {
        self.q.event_clear(e)
    }
    fn event_wait(&self, e: &native::Event, timeout: Option<Duration>) -> Wait {
        self.q.event_wait(e, timeout)
    }
    fn thread_new(&self, kind: u32, name: &str, body: ThreadBody) -> Option<native::Thread> {
        self.q.thread_new(kind, name, body)
    }
    fn thread_free(&self, t: native::Thread) {
        self.q.thread_free(t)
    }
    fn msg_export_size(&self, m: &M) -> u32 {
        self.q.msg_export_size(m)
    }
    fn msg_from_bytes(&self, data: &[u8]) -> Option<M> {
        self.q.msg_from_bytes(data)
    }
}

impl<M: Message> ClientHost for ClFfiHost<M> {
    type Connection = Connection;
    fn wait_any(&self, events: &[&native::Event], timeout: Option<Duration>) -> WaitAny {
        native::wait_any(events, timeout)
    }
    fn real_time(&self) -> u32 {
        native::real_time()
    }
    fn wait_any_real(&self, events: &[&native::Event], timeout: Option<Duration>) -> WaitAny {
        native::wait_any_real(events, timeout)
    }
    fn thread_priority(&self, t: &native::Thread) {
        native::thread_priority(t)
    }
    /// The plug-in takes the timeout as its network adapter.
    fn connect(&self, name: &[u8], event: &native::Event, timeout: u32) -> Result<Connection, ProtocolError> {
        self.plugin.connect(name, event, timeout)
    }
    fn conn_close(&self, connection: Connection) -> Result<(), ProtocolError> {
        self.plugin.close_connection(connection)
    }
    fn conn_receive(&self, connection: Connection, buf: &mut [u8]) -> Result<usize, ProtocolError> {
        self.plugin.receive(&connection, buf)
    }
    fn conn_send(&self, connection: Connection, data: &mut [u8]) -> Result<(), ProtocolError> {
        self.plugin.send(&connection, data)
    }
    fn msg_type(&self, m: &M) -> u8 {
        self.services.msg_type(m)
    }
    fn msg_flag(&self, m: &M, f: MsgFlag) -> bool {
        self.services.msg_flag(m, f)
    }
    fn msg_set_sender(&self, m: &mut M, seat: Option<Seat>) {
        self.services.msg_set_sender(m, seat)
    }
    fn msg_set_receiver(&self, m: &mut M, seat: Option<Seat>) {
        self.services.msg_set_receiver(m, seat)
    }
    fn msg_s2aw_id(&self, m: &M) -> Option<u32> {
        (self.q.io.wait_id)(m)
    }
    fn msg_get(&self, m: &M, i: u32) -> usize {
        self.services.msg_get(m, i)
    }
    fn msg_new(&self, message_type: u8, values: &[u32]) -> M {
        (self.q.io.make_fixed)(message_type, values)
    }
    fn msg_add_input(&self, response: &mut M, input: &M) -> bool {
        self.services.msg_add_input(response, input)
    }
    fn msg_export_bytes(&self, m: &M) -> Vec<u8> {
        (self.q.io.export)(m)
    }
    fn is_playback_recording_session(&self) -> bool {
        self.services.is_playback_recording_session()
    }
    fn connect_timeout(&self) -> u32 {
        self.services.connect_timeout()
    }
    fn ignore_connection_timeout(&self) -> bool {
        self.services.ignore_connection_timeout()
    }
    fn set_connection_state(&self, state: ConnectionState) {
        self.services.set_connection_state(state)
    }
    fn handle_message(&self, m: &M) {
        self.services.handle_message(m)
    }
    fn handle_user_input(&self, m: &mut M) {
        self.services.handle_user_input(m)
    }
    fn refuse_user_input(&self, m: &M) {
        self.services.refuse_user_input(m)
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
    fn process_local_user_input(&self, _m: M, _: Option<Seat>) -> Result<(), NetError> {
        Ok(())
    }
    fn native(&self) -> bool {
        true
    }
}

/// A handle to the lock-step client (`NESynchronousClient`): shared by its copies. A freed client's calls do
/// nothing: its reads answer `None` and its operations [`NetError::Gone`].
#[derive(Clone)]
pub struct ClientHandle<M: Message>(Slot<Client<ClFfiHost<M>>>);

impl<M: Message> fmt::Debug for ClientHandle<M> {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(if self.live().is_some() { "ClientHandle(live)" } else { "ClientHandle(freed)" })
    }
}

impl<M: Message> ClientHandle<M> {
    /// The constructor (the events): the client connects through its session's
    /// `plugin` ([`Protocol::begin_session`](crate::net::protocol::Protocol::begin_session)).
    pub fn new(plugin: Arc<Plugin>, services: Box<dyn ClientServices<M>>, io: MessageIo<M>, comms: Arc<Comms>) -> Self {
        let q = QueueAdapter { io };
        let h = ClFfiHost { services, q, plugin };
        let client = Client::new(h, comms);
        Self(Slot::new(client))
    }

    #[cfg(test)]
    pub(crate) fn closed() -> Self {
        Self(Slot::closed())
    }

    fn live(&self) -> Option<Arc<Client<ClFfiHost<M>>>> {
        self.0.get()
    }

    /// An operation on the live client: [`NetError::Gone`] (nothing done) when there is none.
    fn op(&self, f: impl FnOnce(&Arc<Client<ClFfiHost<M>>>)) -> Result<(), NetError> {
        self.live().map(|client| f(&client)).ok_or(NetError::Gone)
    }

    /// Bind to this exact transport: a later client never receives local input meant for this one.
    pub fn downgrade(&self) -> Weak<Client<ClFfiHost<M>>> {
        self.live().as_ref().map(Arc::downgrade).unwrap_or_default()
    }

    /// The destructor's work, then the object freed.
    pub fn free(&self) {
        if let Some(client) = self.0.take() {
            client.release();
        }
    }

    pub fn start_threads(&self) -> Result<(), NetError> {
        self.op(|client| client.start_threads())
    }
    pub fn stop_threads(&self) -> Result<(), NetError> {
        self.op(|client| client.stop_threads())
    }
    pub fn send_start_connect_message(&self, msg: M) -> Result<(), NetError> {
        self.op(|client| client.send_start_connect_message(msg))
    }
    /// `Connect`: the plug-in's status as [`NetError::Protocol`] when it failed.
    pub fn connect(&self, name: &[u8]) -> Result<(), NetError> {
        Ok(self.live().ok_or(NetError::Gone)?.connect(name)?)
    }
    /// `Disconnect`: [`NetError::NotConnected`] with no connection open, else the close's status.
    pub fn disconnect(&self) -> Result<(), NetError> {
        self.live().ok_or(NetError::Gone)?.disconnect()
    }
    /// `ProcessUserInput`: [`NetError::Engine`] for an input throttled or not sendable (7) or a failed send.
    pub fn process_user_input(&self, msg: M, receiver: Option<Seat>, guaranteed: bool) -> Result<(), NetError> {
        self.live().ok_or(NetError::Gone)?.process_user_input(msg, receiver, guaranteed)
    }
    /// Whether a connection to a server is open (`GetConnection() != NULL`).
    pub fn is_connected(&self) -> bool {
        self.live().is_some_and(|client| client.connection().is_some())
    }
    pub fn current_communications_tick(&self) -> Option<u32> {
        self.live().map(|client| client.current_communications_tick())
    }
    pub fn set_current_communications_tick(&self, tick: u32) -> Result<(), NetError> {
        self.op(|client| client.set_current_communications_tick(tick))
    }
    pub fn current_physics_tick(&self) -> Option<u32> {
        self.live().map(|client| client.current_physics_tick())
    }
    pub fn set_current_physics_tick(&self, tick: u32) -> Result<(), NetError> {
        self.op(|client| client.set_current_physics_tick(tick))
    }
    pub fn my_send_to_slot(&self) -> Option<Seat> {
        self.live().and_then(|client| client.my_send_to_slot())
    }
    pub fn set_my_send_to_slot(&self, seat: Option<Seat>) -> Result<(), NetError> {
        self.op(|client| client.set_my_send_to_slot(seat))
    }
    pub fn num_connection_trys(&self) -> Option<u32> {
        self.live().map(|client| client.num_connection_trys())
    }
    pub fn set_max_num_connection_trys(&self, max: u32) -> Result<(), NetError> {
        self.op(|client| client.set_max_num_connection_trys(max))
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::net::ffi::tests::io;
    use crate::net::ffi_comms::EeNetCommsField;
    use crate::net::ffi_server::tests::sockets;
    use crate::net::protocol::tests::unused_plugin;
    use std::sync::Mutex;

    /// One typed call the client made on the game.
    #[derive(Clone, Debug, PartialEq, Eq)]
    enum Call {
        Type(usize),
        Flag(usize, MsgFlag),
        SetSender(usize, Option<Seat>),
        SetReceiver(usize, Option<Seat>),
        Get(usize, u32),
        AddInput(usize, usize),
        Migrating,
        ConnectTimeout,
        IgnoreTimeout,
        State(ConnectionState),
        Message(usize),
        UserInput(usize),
        Refused(usize),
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

    impl ClientServices<usize> for Arc<Log> {
        fn msg_type(&self, m: &usize) -> u8 {
            self.push(Call::Type(*m));
            *m as u8 + 1
        }
        fn msg_flag(&self, m: &usize, flag: MsgFlag) -> bool {
            self.push(Call::Flag(*m, flag));
            flag == MsgFlag::CanSendWhilePaused
        }
        fn msg_set_sender(&self, m: &mut usize, seat: Option<Seat>) {
            self.push(Call::SetSender(*m, seat));
        }
        fn msg_set_receiver(&self, m: &mut usize, seat: Option<Seat>) {
            self.push(Call::SetReceiver(*m, seat));
        }
        fn msg_get(&self, m: &usize, i: u32) -> usize {
            self.push(Call::Get(*m, i));
            m * 100 + i as usize
        }
        fn msg_add_input(&self, response: &mut usize, input: &usize) -> bool {
            self.push(Call::AddInput(*response, *input));
            *input == 9
        }
        fn is_playback_recording_session(&self) -> bool {
            self.push(Call::Migrating);
            true
        }
        fn connect_timeout(&self) -> u32 {
            self.push(Call::ConnectTimeout);
            7
        }
        fn ignore_connection_timeout(&self) -> bool {
            self.push(Call::IgnoreTimeout);
            false
        }
        fn set_connection_state(&self, state: ConnectionState) {
            self.push(Call::State(state));
        }
        fn handle_message(&self, m: &usize) {
            self.push(Call::Message(*m));
        }
        fn handle_user_input(&self, m: &mut usize) {
            self.push(Call::UserInput(*m));
        }
        fn refuse_user_input(&self, m: &usize) {
            self.push(Call::Refused(*m));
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

    fn host() -> (ClFfiHost<usize>, Arc<Log>) {
        let log = Arc::new(Log::default());
        (ClFfiHost { services: Box::new(log.clone()), q: QueueAdapter { io: io() }, plugin: unused_plugin() }, log)
    }

    /// A freed client's handle: reads `None`, operations [`NetError::Gone`], nothing done.
    #[test]
    fn a_freed_client_is_gone() {
        let gone = ClientHandle::<usize>::closed();
        assert_eq!(gone.connect(b"n"), Err(NetError::Gone));
        assert_eq!(gone.disconnect(), Err(NetError::Gone));
        assert_eq!(gone.process_user_input(5, None, true), Err(NetError::Gone));
        assert!(!gone.is_connected());
        assert_eq!(gone.current_communications_tick(), None);
        assert_eq!(gone.current_physics_tick(), None);
        assert_eq!(gone.my_send_to_slot(), None);
        assert_eq!(gone.num_connection_trys(), None);
        assert!(gone.downgrade().upgrade().is_none());
        assert_eq!(gone.start_threads(), Err(NetError::Gone));
        assert_eq!(gone.stop_threads(), Err(NetError::Gone));
        assert_eq!(gone.send_start_connect_message(5), Err(NetError::Gone));
        assert_eq!(gone.set_current_communications_tick(1), Err(NetError::Gone));
        assert_eq!(gone.set_current_physics_tick(1), Err(NetError::Gone));
        assert_eq!(gone.set_my_send_to_slot(None), Err(NetError::Gone));
        assert_eq!(gone.set_max_num_connection_trys(1), Err(NetError::Gone));
        gone.free();
        assert_eq!(NetError::Gone.code(), 3);
    }

    /// Every game call reaches the game once, in the client's order, with its arguments; every answer (status codes
    /// included) comes back unchanged.
    #[test]
    fn game_calls_keep_their_order_arguments_and_answers() {
        let (h, log) = host();
        assert_eq!(h.msg_type(&4), 5);
        assert!(h.msg_flag(&4, MsgFlag::CanSendWhilePaused));
        assert!(!h.msg_flag(&4, MsgFlag::IsAvailableToSend));
        assert!(!h.msg_flag(&4, MsgFlag::CountsTowardsPlayerInputThrottle));
        h.msg_set_sender(&mut 4, Some(Seat::Client(3)));
        h.msg_set_receiver(&mut 4, Some(Seat::Host));
        assert_eq!(h.msg_get(&4, 2), 402);
        assert!(h.msg_add_input(&mut 4, &9));
        assert!(!h.msg_add_input(&mut 4, &8));
        assert!(h.is_playback_recording_session());
        assert_eq!(h.connect_timeout(), 7);
        assert!(!h.ignore_connection_timeout());
        h.set_connection_state(ConnectionState::Connecting);
        h.set_connection_state(ConnectionState::Failed);
        h.handle_message(&6);
        h.handle_user_input(&mut 8);
        h.refuse_user_input(&9);
        h.handle_connection_lost();
        assert_eq!(h.handle_start_game(0x10), 0x11);
        h.handle_stop_game();
        h.handle_connection_timeout_warning(3000);
        use Call::*;
        assert_eq!(
            *log.0.lock().unwrap(),
            [
                Type(4),
                Flag(4, MsgFlag::CanSendWhilePaused),
                Flag(4, MsgFlag::IsAvailableToSend),
                Flag(4, MsgFlag::CountsTowardsPlayerInputThrottle),
                SetSender(4, Some(Seat::Client(3))),
                SetReceiver(4, Some(Seat::Host)),
                Get(4, 2),
                AddInput(4, 9),
                AddInput(4, 8),
                Migrating,
                ConnectTimeout,
                IgnoreTimeout,
                State(ConnectionState::Connecting),
                State(ConnectionState::Failed),
                Message(6),
                UserInput(8),
                Refused(9),
                Lost,
                Start(0x10),
                Stop,
                Warning(3000),
            ]
        );
    }

    /// The client makes its local inputs itself and the message I/O answers the export: neither reaches the game's
    /// client services.
    #[test]
    fn engine_calls_stay_with_the_engine() {
        let (h, log) = host();
        assert!(h.native());
        assert_eq!(h.process_local_user_input(5, None), Ok(()));
        assert_eq!(h.msg_export_bytes(&5), [5, 5, 5]);
        assert!(log.0.lock().unwrap().is_empty());
    }

    /// A joining player's game whose messages are their own bytes: a key, the kind, two slots, then an answer's tick and
    /// the inputs in it, or an input's number and its length in tens.
    #[derive(Default)]
    struct Bytes {
        /// The numbers of the inputs that were left out.
        refused: Mutex<Vec<u8>>,
    }

    impl ClientServices<Vec<u8>> for Arc<Bytes> {
        fn msg_type(&self, m: &Vec<u8>) -> u8 {
            m[1]
        }
        fn msg_flag(&self, _: &Vec<u8>, _: MsgFlag) -> bool {
            true
        }
        fn msg_set_sender(&self, _: &mut Vec<u8>, _: Option<Seat>) {}
        fn msg_set_receiver(&self, _: &mut Vec<u8>, _: Option<Seat>) {}
        fn msg_get(&self, m: &Vec<u8>, _: u32) -> usize {
            m[4].into()
        }
        fn msg_add_input(&self, response: &mut Vec<u8>, input: &Vec<u8>) -> bool {
            response.extend(input);
            true
        }
        fn is_playback_recording_session(&self) -> bool {
            false
        }
        fn connect_timeout(&self) -> u32 {
            0
        }
        fn ignore_connection_timeout(&self) -> bool {
            true
        }
        fn set_connection_state(&self, _: ConnectionState) {}
        fn handle_message(&self, _: &Vec<u8>) {}
        fn handle_user_input(&self, _: &mut Vec<u8>) {}
        fn refuse_user_input(&self, m: &Vec<u8>) {
            self.refused.lock().unwrap().push(m[4]);
        }
        fn handle_connection_lost(&self) {}
        fn handle_start_game(&self, _: u32) -> u32 {
            0
        }
        fn handle_stop_game(&self) {}
        fn handle_connection_timeout_warning(&self, _: u32) {}
    }

    /// What waits for the next tick goes with the answers to it and to those after it, as much as the server reads of
    /// one packet each time. An input that is longer than that alone is left out.
    #[test]
    fn waiting_inputs_go_in_answers_that_the_server_can_read() {
        use crate::net::client::{MSG_COMMUNICATIONS_TICK, MSG_COMMUNICATIONS_TICK_RESPONSE};
        use crate::net::server::{self, MSG_CLIENT_CONNECTION_REQUEST};
        const INPUT: u8 = 0x4d;
        const TOO_LONG: u8 = 4;
        let runtime = crate::runtime::NetRuntime::new().unwrap();
        let port = std::net::UdpSocket::bind("0.0.0.0:0").unwrap().local_addr().unwrap().port();
        let host = sockets(&runtime, port);
        host.get_status(); // (the cipher's key)
        let server = host.publish(&Arc::new(ee_base::ts::Event::new(false)), 0).unwrap();
        // the next packet, as the server's thread reads it
        let receive = || {
            let patience = std::time::Instant::now() + std::time::Duration::from_secs(20);
            loop {
                let mut buffer = [0; server::PACKET_SIZE];
                if let Ok((size, client)) = host.receive_from(&server, &mut buffer) {
                    return (buffer[..size].to_vec(), client);
                }
                assert!(std::time::Instant::now() < patience, "no packet came");
                std::thread::sleep(std::time::Duration::from_millis(5));
            }
        };

        let messages = MessageIo {
            export: |m: &Vec<u8>| m.clone(),
            export_size: |m| m.len() as u32,
            import: Box::new(|bytes| Some(bytes.to_vec())),
            make_fixed: |kind, values| vec![0, kind, 0xff, 0xff, values[1] as u8],
            wait_id: |_| None,
            player_input: |_, _| None,
        };
        let plugin = sockets(&runtime, port);
        plugin.get_status();
        let comms = Arc::new(Comms::new(0));
        let game = Arc::new(Bytes::default());
        let client = ClientHandle::new(plugin, Box::new(game.clone()), messages, comms.clone());
        assert_eq!(client.start_threads(), Ok(()));
        assert_eq!(client.connect(b"127.0.0.1"), Ok(()));
        assert_eq!(client.process_user_input(vec![0, MSG_CLIENT_CONNECTION_REQUEST, 0xff, 0xff], None, false), Ok(()));
        let (request, number) = receive();
        assert_eq!(request[1], MSG_CLIENT_CONNECTION_REQUEST);
        // the server took the player in: the next tick is the first
        comms.set(EeNetCommsField::LastTickReceived, u32::MAX);
        for number in 1..=8 {
            let tens = if number == TOO_LONG { 60 } else { 12 };
            let mut input = vec![0; usize::from(tens) * 10];
            input[..6].copy_from_slice(&[0, INPUT, 0xff, 0xff, number, tens]);
            assert_eq!(client.process_user_input(input, None, true), Ok(()));
        }

        let mut came = Vec::new();
        for tick in 0..3 {
            host.send_to(&server, number, &mut [0, MSG_COMMUNICATIONS_TICK, 0xff, 0xff, tick]).unwrap();
            let (answer, _) = receive();
            assert_eq!((answer[1], answer[4]), (MSG_COMMUNICATIONS_TICK_RESPONSE, tick));
            let (mut inputs, mut numbers) = (&answer[5..], Vec::new());
            while !inputs.is_empty() {
                numbers.push(inputs[4]);
                inputs = inputs.get(usize::from(inputs[5]) * 10..).expect("a whole input");
            }
            came.push(numbers);
        }
        assert_eq!(came, [vec![1, 2, 3, 5], vec![6, 7, 8], vec![]]);
        assert_eq!(*game.refused.lock().unwrap(), [TOO_LONG]);
        assert_eq!(client.stop_threads(), Ok(()));
        client.free();
        assert_eq!(host.close_server(&server), Ok(()));
    }
}
