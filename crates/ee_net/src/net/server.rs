//! `NESynchronousServer` whole (the original NESynchronousServer.cpp, LLE 0x10047400..0x10049eee, with its inline
//! members; PORT_LEARNINGS "LLE Network Engine, round 4"): the lock-step multiplayer server. Its main thread
//! ("CommMain") starts, pauses and stops the game, takes in the clients' packets, waits for the answers to
//! a send-to-all-and-wait (resending, then booting the laggers) and for reconnecting clients; its send thread
//! ("CommSend") sends a communications tick every send interval (`send_communications_tick`, the lock-step heart: the
//! inputs queued since the last tick, the physics ticks it lets run, the checksums it asks for). (The original's third
//! thread, "CommXfer", and its file transfers are gone: see `msgmgr`; so is its recorder of the messages, which nothing in
//! the game started.) The message manager (`msgmgr`) and the tuning (`tune`) are this object's own; their calls out that
//! reach the server are its methods.
//!
//! The original's critical sections are re-entrant locks held where it held them (the tick across its whole send; the
//! send-to-all-and-wait queue across the tick and the main thread's answer; the incoming inputs); the queues are
//! reached only under them and never across a call out. What several threads share is an atomic; what only one thread
//! uses is its own. The game's `EEServer`, the base class's fields and the published name are reached through the host.

use std::cell::Cell;
use std::collections::{BTreeMap, VecDeque};
use std::sync::atomic::{AtomicBool, AtomicU32, AtomicU8, Ordering::SeqCst};
use std::sync::{Arc, Mutex, MutexGuard, OnceLock, Weak};
use std::time::Duration;

use ee_net_tcp::plugin::ProtocolError;

use crate::msgid::{
    MSG_ADD_PLAYER_RESPONSE, MSG_CLIENT_CONNECTION_REQUEST, MSG_CLIENT_DISCONNECTION_NOTIFICATION,
    MSG_CLIENT_RECONNECTION_REQUEST, MSG_CLIENT_RECONNECTION_REQUEST_RESPONSE, MSG_COMMUNICATIONS_TICK,
    MSG_COMMUNICATIONS_TICK_RESPONSE, MSG_PAUSE_GAME, MSG_PAUSE_GAME_RESPONSE, MSG_PLAYER_CONNECTION_CHECK,
    MSG_PLAYER_CONNECTION_CHECK_RESPONSE, MSG_REMOVE_PLAYER, MSG_SERVER_IS_ALIVE, MSG_START_GAME_RESPONSE,
    MSG_STOP_GAME, MSG_STOP_GAME_RESPONSE, MSG_UNPAUSE_GAME, MSG_UNPAUSE_GAME_RESPONSE,
    MSG_WORLD_DATABASE_CHECKSUM_RESPONSE,
};
use crate::net::handles::NetError;
use crate::net::msgmgr::{Host as ManagerCalls, MsgMgr};
use crate::net::qhost::*;
use crate::net::tune::{f32_to_u32, Tune, TuneEvent, TuneHost};
use ee_base::net_slot::NetSlot;
use parking_lot::ReentrantMutex;

/// The lock outlives a server lookup, including removal during a callback.
pub type TickGuard = parking_lot::ArcReentrantMutexGuard<parking_lot::RawMutex, parking_lot::RawThreadId, Ticking>;

pub use crate::net::comms::Comms;

/// What a message's type says of it.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum MsgFlag {
    CanSendWhilePaused,
    IsAvailableToSend,
}

/// What the game tells the server's threads ([`Server::set_event`]).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum SvEvent {
    StartGame,
    StopGame,
    ResumeMigratedGame,
    ForceNextCt,
}

/// `ESVERIFY_AT`'s unit for this file (QHost::verify)
pub const UNIT: u32 = 4;

/// The thread kinds this object starts (`QHost::thread_new`; 0 to 5 are the queues' and the client's)
pub const THREAD_SV_MAIN: u32 = 7;
pub const THREAD_SV_SEND: u32 = 8;

/// How far the server's game is.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, PartialOrd, Ord)]
pub enum GameState {
    /// Players can join.
    #[default]
    Open,
    /// Nobody new gets in.
    Closed,
    /// The players load the game.
    Loading,
    Running,
    Paused,
}

/// The state, set by the main thread and the game and read by the send thread as well.
#[derive(Default)]
struct StateCell(AtomicU8);

impl StateCell {
    fn get(&self) -> GameState {
        match self.0.load(SeqCst) {
            0 => GameState::Open,
            1 => GameState::Closed,
            2 => GameState::Loading,
            3 => GameState::Running,
            _ => GameState::Paused,
        }
    }
    fn set(&self, state: GameState) {
        self.0.store(state as u8, SeqCst);
    }
}

/// The ticks from one checksum of the game's state to the next.
const CHECKSUM_INTERVAL: u32 = 1;
/// The first tick that asks for one
const FIRST_CHECKSUM: u32 = 40;
/// The send interval of a server that sends no ticks
const NO_TICKS: u32 = u32::MAX;

// the members the server reads (NEMRecord's numbering: ee_netmsg engine.rs's wire order)
/// the tick response's last tick processed, its average physics tick time and its players' inputs (their count)
const TICK_RESPONSE_LAST_CT: u32 = 0;
const TICK_RESPONSE_PHYSICS_TIME: u32 = 2;
const TICK_RESPONSE_INPUTS: u32 = 3;
/// the checksum response's tick and checksum
const CHECKSUM_RESPONSE_TICK: u32 = 0;
const CHECKSUM_RESPONSE_CHECKSUM: u32 = 1;

/// A received packet's buffer (`unsigned char theBuffer[0x200]`): a client sends no larger one
pub(super) const PACKET_SIZE: usize = 0x200;
/// A tick's packet: its inputs stop before their export reaches it (with 0x1c bytes of header)
const TICK_PACKET: u32 = 0x240;

/// How often a removed client is told so.
const REMOVAL_COPIES: u32 = 3;

/// The server's calls out besides the queues' (`QHost`): the engine, the protocol and its server, the messages, the
/// message manager's calls that reach the game, and the game's `EEServer`.
pub trait ServerHost: QHost + Send + Sync + 'static {
    /// `TSEvent::WaitAny`
    fn wait_any(&self, events: &[&Self::Event], timeout: Option<Duration>) -> WaitAny;
    /// Real-time (unscaled) millisecond clock for transport timeouts, pings, and RTT measurement.
    fn real_time(&self) -> u32 {
        self.time()
    }
    /// Real-time (unscaled) `TSEvent::WaitAny` for transport timeouts.
    fn wait_any_real(&self, events: &[&Self::Event], timeout: Option<Duration>) -> WaitAny {
        self.wait_any(events, timeout)
    }
    /// `SetPriority(TimeCritical)`
    fn thread_priority(&self, t: &Self::Thread);
    /// `PlatSleep(ms)`
    fn sleep(&self, ms: u32);
    /// `SIM_MODE` (TEST ONLY: the headless simulation's physics thread sends the ticks)
    fn sim_mode(&self) -> bool;
    /// The message manager's calls out that leave the server (NESynchronousServer::MessageManagerHost's)
    fn manager(&self) -> &dyn ManagerHost<Msg = Self::Msg>;

    /// Opens the game to its clients: a packet sets the event. The host keeps the published server, which the calls
    /// below act on. Without one they do nothing or answer [`ProtocolError::Unavailable`].
    fn publish(&self, input: &Self::Event) -> Result<(), ProtocolError>;
    /// `AllowNewConnections(server, allow)`
    fn allow_new_connections(&self, allow: bool);
    /// `NEServer::SendTo(slot, data, size)`
    fn server_send_to(&self, slot: NetSlot, data: &mut [u8]) -> Result<(), ProtocolError>;
    /// `NEServer::ReceiveFrom(size, buffer, size out, index out)`: the packet's size and its client's number
    fn server_receive_from(&self, buf: &mut [u8]) -> Result<(usize, u32), ProtocolError>;
    /// `NEServer::Close()`
    fn server_close(&self);

    fn msg_type(&self, m: &Self::Msg) -> u8;
    /// `SetForSpecificSlot` (false) or `SetOriginatingSlot` (true)
    /// Whom the message is from.
    fn msg_set_sender(&self, m: &mut Self::Msg, slot: Option<NetSlot>);
    /// Whom the message is for: `None` for everybody.
    fn msg_set_receiver(&self, m: &mut Self::Msg, slot: Option<NetSlot>);
    /// The message came over the connection `slot`: that is its sender, and its type says who runs it. What the
    /// message itself says of either is not read.
    fn msg_from_client(&self, m: &mut Self::Msg, slot: NetSlot);
    fn msg_flag(&self, m: &Self::Msg, f: MsgFlag) -> bool;
    /// `GetOriginatingSlot()` (any message)
    fn msg_slot(&self, m: &Self::Msg) -> Option<NetSlot>;
    /// an engine message's member `i` (`NEMRecord`'s numbering): its value, the players' inputs' count for the inputs
    fn msg_get(&self, m: &Self::Msg, i: u32) -> u32;
    /// a new engine message of a type (`new NEMRecord(type, values)`): its fixed members in record order
    fn msg_new(&self, message_type: u8, values: &[u32]) -> Self::Msg;
    /// `NEMCommunicationsTickResponse::GetPlayerInput(i, out)`
    fn msg_tick_response_input(&self, m: &Self::Msg, i: u32) -> Option<Self::Msg>;
    /// `NEMCommunicationsTick::AddPlayerInput(input)`: whether it had room; then it holds the input too
    fn msg_add_input(&self, tick: &mut Self::Msg, input: &Self::Msg) -> bool;
    /// `SetSendToAllAndWaitMessageID(id)`
    fn msg_set_s2aw_id(&self, m: &mut Self::Msg, id: u32);
    /// `ExportMessage`: exported bytes of `m`
    fn msg_export_bytes(&self, m: &Self::Msg) -> Vec<u8>;
    /// Optional cleanup hook after broadcasting an exported message (used by golden replay tests).
    fn bytes_free(&self) {}

    // the game's `EEServer`
    fn boot_player(&self, slot: NetSlot, was_booted: bool, game_is_exiting: bool);
    fn server_slot28(&self) -> bool;
    fn is_migrating(&self) -> bool;
    fn before_removing_players(&self);
    fn handle_reconnect_wait_timed_out(&self);
    fn player_send_to_slot(&self, player: u8) -> Option<NetSlot>;
    /// Whether the input goes with the next tick; the game did what is to do with any other.
    fn filter_player_input(&self, m: &Self::Msg) -> bool;
    /// Notes a player's message that is not taken in the game log.
    fn refuse_player_input(&self, m: &Self::Msg);
    fn prepare_local_input(&self, m: &mut Self::Msg);
    fn is_player_present(&self, player: u8) -> bool;
    fn report_laggers(&self, slots: &[NetSlot], warning: bool);
    fn process_system_message(&self, m: &Self::Msg);

    /// TEST ONLY (the test profile's fixture, `commhold`): the physics tick the communications ticks are to let the
    /// physics run no further than, the server standing at `pt` (a tick past it goes out with its inputs and fewer
    /// or no PTs); `None` in a production game.
    fn test_physics_tick_hold(&self, _pt: u32) -> Option<u32> {
        None
    }
}

/// The message manager's calls out that leave the server (`msgmgr::Host` but the server's own fields, which
/// [`Back`] answers): the messages, the protocol server and the game.
pub trait ManagerHost {
    type Msg: Message;
    fn msg_type(&self, m: &Self::Msg) -> u8;
    /// `sent->IsResponse(resp)`
    fn msg_is_response(&self, sent: &Self::Msg, resp: &Self::Msg) -> bool;
    /// `GetOriginatingSlot()`
    fn msg_slot(&self, m: &Self::Msg) -> Option<NetSlot>;
    /// The message exported and sent to `slot` by the protocol server's `SendTo`: its result
    fn msg_send_to(&self, slot: NetSlot, m: &Self::Msg) -> Result<(), ProtocolError>;
    /// `GetCurrentCommunicationsTick()`
    fn msg_tick(&self, m: &Self::Msg) -> u32;
    /// The response of a kind (tick, pause, unpause) to the server's message, from the server's slot
    fn new_response(&self, kind: u8, m: &Self::Msg) -> Self::Msg;
    /// `ProcessSystemMessage(m)`
    fn process_system_message(&self, m: &Self::Msg);
    /// `ResetClientConnection(slot)`
    fn reset_client_connection(&self, slot: NetSlot);
}

/// A weak pointer back to the server for the objects it owns (it frees them first)
pub struct Back<H: ServerHost> {
    srv: Weak<Server<H>>,
}

impl<H: ServerHost> Back<H> {
    fn s(&self) -> Arc<Server<H>> {
        self.srv.upgrade().expect("server outlives its owned objects")
    }
}

/// The message manager's calls out: the server's fields here, the rest the host's [`ManagerHost`]
impl<H: ServerHost> ManagerCalls for Back<H> {
    type Msg = H::Msg;
    fn msg_type(&self, m: &H::Msg) -> u8 {
        self.s().host.manager().msg_type(m)
    }
    fn msg_is_response(&self, sent: &H::Msg, resp: &H::Msg) -> bool {
        self.s().host.manager().msg_is_response(sent, resp)
    }
    fn msg_slot(&self, m: &H::Msg) -> Option<NetSlot> {
        self.s().host.manager().msg_slot(m)
    }
    fn msg_send_to(&self, slot: NetSlot, m: &H::Msg) -> Result<(), ProtocolError> {
        self.s().host.manager().msg_send_to(slot, m)
    }
    fn msg_tick(&self, m: &H::Msg) -> u32 {
        self.s().host.manager().msg_tick(m)
    }
    fn new_response(&self, kind: u8, m: &H::Msg) -> H::Msg {
        self.s().host.manager().new_response(kind, m)
    }
    // the base class's fields
    fn next_tick(&self) -> Option<u32> {
        self.s().comms.next_tick()
    }
    fn set_next_tick(&self, tick: u32) {
        self.s().comms.set_next_tick(Some(tick));
    }
    fn cts_processed(&self) -> u32 {
        self.s().comms.cts_processed()
    }
    fn avg_physics(&self) -> u32 {
        self.s().comms.average_physics_update()
    }
    fn process_system_message(&self, m: &H::Msg) {
        self.s().host.manager().process_system_message(m)
    }
    fn force_ct(&self) {
        let s = self.s();
        s.host.event_set(&s.events.send_force_ct);
    }
    fn last_ct_message_id(&self) -> Option<u32> {
        self.s().last_ct_message_id()
    }
    fn start_send_to_all_and_wait(&self, number: u32, kind: u8, timeout: u32, retries: u32) {
        let s = self.s();
        s.set_awaited(Some(Awaited { number, kind, timeout, retries }));
        s.host.event_set(&s.events.wait_for_response);
    }
    fn time(&self) -> u32 {
        self.s().host.real_time()
    }
    fn reset_client_connection(&self, slot: NetSlot) {
        self.s().host.manager().reset_client_connection(slot)
    }
}

/// The tuning's calls out: the server's fields, events, message manager and the game
impl<H: ServerHost> TuneHost for Back<H> {
    fn send_interval(&self) -> u32 {
        self.s().send_interval.load(SeqCst)
    }
    fn set_send_interval(&self, interval: u32) {
        self.s().send_interval.store(interval, SeqCst);
    }
    fn send_interval_increment(&self) -> u32 {
        self.s().send_interval_increment
    }
    fn max_send_interval(&self) -> u32 {
        self.s().max_send_interval
    }
    fn default_send_interval(&self) -> u32 {
        self.s().default_send_interval
    }
    fn pts_per_second(&self) -> u8 {
        self.s().sct_lock.lock().pts_per_second.get()
    }
    fn set_pts_per_second(&self, pts: u8) {
        self.s().sct_lock.lock().pts_per_second.set(pts);
    }
    fn max_pts_per_second(&self) -> u32 {
        self.s().max_pts_per_second
    }
    fn min_pts_per_second(&self) -> u32 {
        self.s().min_pts_per_second
    }
    fn set_pts_per_ct(&self, pts: u8) {
        self.s().pts_per_ct.store(pts, SeqCst);
    }
    fn cost_factor(&self) -> f32 {
        self.s().cost_factor
    }
    fn game_state(&self) -> GameState {
        self.s().game_state()
    }
    fn is_multiplayer(&self) -> bool {
        self.s().comms.is_multiplayer()
    }
    fn signal(&self, which: TuneEvent) {
        let s = self.s();
        s.host.event_set(match which {
            TuneEvent::ChangeSendInterval => &s.events.change_send_interval,
            TuneEvent::Pause => &s.events.pause_game,
            TuneEvent::Unpause => &s.events.unpause_game,
        });
    }
    fn last_ct_message_id(&self) -> Option<u32> {
        self.s().last_ct_message_id()
    }
    fn mm_outstanding(&self, number: Option<u32>) -> u8 {
        number.map_or(0, |number| self.s().mm().outstanding(number))
    }
    fn mm_highest_response_time(&self) -> u32 {
        self.s().mm().highest_response_time()
    }
    fn mm_highest_cpu(&self) -> u16 {
        self.s().mm().highest_cpu()
    }
    fn mm_resend(&self, number: Option<u32>) {
        if let Some(number) = number {
            self.s().mm().resend(number);
        }
    }
    fn mm_who(&self, number: Option<u32>) -> Option<NetSlot> {
        self.s().mm().who_has_not_responded(number?)
    }
    fn mm_who_next(&self, slot: NetSlot, number: Option<u32>) -> Option<NetSlot> {
        self.s().mm().who_has_not_responded_next(slot, number?)
    }
    fn mm_slowest_responder(&self) -> Option<NetSlot> {
        self.s().mm().slowest_responder()
    }
    fn mm_slowest_client_cpu(&self) -> Option<NetSlot> {
        self.s().mm().slowest_client_cpu()
    }
    fn mm_set_force_ct(&self, on: bool) {
        self.s().mm().set_force_ct(on)
    }
    fn unregister_slot(&self, slot: NetSlot) {
        self.s().unregister_slot(slot)
    }
    fn before_removing_players(&self) {
        self.s().host.before_removing_players()
    }
    fn boot_player(&self, slot: NetSlot, was_booted: bool, game_is_exiting: bool) {
        self.s().host.boot_player(slot, was_booted, game_is_exiting)
    }
    fn report_laggers(&self, slots: &[NetSlot], warning: bool) {
        self.s().host.report_laggers(slots, warning)
    }
    fn remove_player_input(&self, slot: NetSlot) {
        let s = self.s();
        // the player; not out of sync, not exiting, booted
        let m = s.host.msg_new(MSG_REMOVE_PLAYER, &[slot.raw().into(), 0, 0, 1]);
        s.process_local_user_input(m, None);
    }
}

/// The events the server's threads wait for, and those that say how far they are.
struct Events<E> {
    /// A client's packet has come.
    input_available: E,
    change_send_interval: E,
    main_started: E,
    main_exit: E,
    main_finished: E,
    send_started: E,
    send_exit: E,
    send_finished: E,
    send_force_ct: E,
    start_game: E,
    pause_game: E,
    unpause_game: E,
    resume_migrated: E,
    stop_game: E,
    wait_for_response: E,
    wait_for_reconnects: E,
}

impl<E> Events<E> {
    /// Each made by `make`, in this order (the record gives every event its number).
    fn new(make: impl Fn() -> E) -> Self {
        Self {
            input_available: make(),
            change_send_interval: make(),
            main_started: make(),
            main_exit: make(),
            main_finished: make(),
            send_started: make(),
            send_exit: make(),
            send_finished: make(),
            send_force_ct: make(),
            start_game: make(),
            pause_game: make(),
            unpause_game: make(),
            resume_migrated: make(),
            stop_game: make(),
            wait_for_response: make(),
            wait_for_reconnects: make(),
        }
    }
}

/// What a new server begins with.
#[derive(Clone, Copy, Debug)]
pub struct ServerArgs {
    pub max_players: u8,
    pub default_send_interval: u32,
    pub pts_per_ct: u8,
    pub max_pts_per_second: u32,
    pub min_pts_per_second: u32,
    pub cost_factor: f32,
    pub max_send_interval: u32,
    pub send_interval_increment: u32,
    pub send_interval_decrement: u32,
    pub current_communications_tick: u32,
    pub current_physics_tick: u32,
}

/// The checksums of each tick: (checksum, slot) in a `std::multimap`'s order (by checksum, equal ones as they came)
#[derive(Default)]
struct Checks {
    responses: BTreeMap<u32, Vec<(u32, NetSlot)>>,
    oos_slots: Vec<NetSlot>,
    /// The checksums of a tick differed; the next tick removes the players of `oos_slots`.
    is_oos: bool,
}

impl Checks {
    fn insert(&mut self, tick: u32, checksum: u32, slot: NetSlot) {
        let list = self.responses.entry(tick).or_default();
        let at = list.partition_point(|e| e.0 <= checksum);
        list.insert(at, (checksum, slot));
    }
}

/// A queued send-to-all-and-wait: the message, its answers' timeout and retries
struct S2aw<M> {
    m: M,
    timeout: u32,
    retries: u32,
}

/// The send-to-all-and-wait whose answers the main thread waits for: its message's number and type, how long it waits
/// before it sends it again, and how often
#[derive(Clone, Copy)]
struct Awaited {
    number: u32,
    kind: u8,
    timeout: u32,
    retries: u32,
}

/// What only a tick reads and writes: it holds the tick's lock.
pub struct Ticking {
    last_ping_time: Cell<u32>,
    pts_per_second: Cell<u8>,
}

/// After a new host took over: how many clients it waits for, and how many have come back.
#[derive(Clone, Copy, Default)]
struct Reconnects {
    expected: u32,
    came: u32,
}

impl Reconnects {
    fn are_missing(&self) -> bool {
        self.came < self.expected
    }
}

/// A wait of as many milliseconds as a send interval (without an end while no ticks are sent)
fn wait_ms(interval: u32) -> Option<Duration> {
    (interval != NO_TICKS).then(|| Duration::from_millis(interval.into()))
}

struct PlayerInputs<M> {
    queued: VecDeque<M>,
    /// A saved game's, until play starts.
    restored: VecDeque<M>,
    /// The restored one that a tick is taking in: a save made meanwhile keeps it.
    resuming: Option<M>,
}

impl<M> Default for PlayerInputs<M> {
    fn default() -> Self {
        Self { queued: VecDeque::new(), restored: VecDeque::new(), resuming: None }
    }
}

impl<M: Clone> PlayerInputs<M> {
    /// The next restored input for a tick of `ticks` physics ticks.
    fn resume(&mut self, ticks: u8) -> Option<M> {
        // Startup uses 0xff and the save barrier and pause use zero.
        // Those packets run before the first playable tick.
        if ticks == 0 || ticks == 0xff {
            return None;
        }
        self.resuming = self.restored.pop_front();
        self.resuming.clone()
    }

    /// The restored input is queued, or refused.
    #[must_use]
    fn resumed(&mut self, admitted: Option<M>) -> Option<M> {
        self.queued.extend(admitted);
        self.resuming.take()
    }

    fn pending(&self) -> impl Iterator<Item = &M> {
        self.queued.iter().chain(&self.resuming).chain(&self.restored)
    }
}

pub struct Server<H: ServerHost> {
    pub host: H,
    /// the base class's fields (NESynchronousCommunications, shared with the C++ base)
    pub comms: Arc<Comms>,
    mm: OnceLock<MsgMgr<Back<H>>>,
    tune: OnceLock<Tune<Back<H>>>,
    checks: Mutex<Checks>,
    inputs: Mutex<PlayerInputs<H::Msg>>,
    s2aw: Mutex<Vec<S2aw<H::Msg>>>,
    /// Set by a tick before it signals the main thread, which ends it: until then no other such message goes out.
    awaited: Mutex<Option<Awaited>>,
    /// One tick at a time.
    sct_lock: Arc<ReentrantMutex<Ticking>>,
    send_to_slot: Mutex<BTreeMap<u8, NetSlot>>,
    main_thread: ThreadSlot<H::Thread>,
    send_thread: ThreadSlot<H::Thread>,
    events: Events<H::Event>,
    /// Whether the clients can reach this server. One whose ports are taken has no threads and takes no message.
    published: bool,
    cost_factor: f32,
    game_state: StateCell,
    current_physics_tick: AtomicU32,
    current_ct: AtomicU32,
    send_interval: AtomicU32,
    default_send_interval: u32,
    /// `u32::MAX` before the first tick ([`Self::last_ct_message_id`])
    last_ct_message_id: AtomicU32,
    max_pts_per_second: u32,
    min_pts_per_second: u32,
    max_send_interval: u32,
    send_interval_increment: u32,
    reconnects: Mutex<Reconnects>,
    pts_per_ct: AtomicU8,
    max_players: u8,
    ping: AtomicBool,
    /// The original's record is older than the rule that only a seated client sends: its clients have no seats.
    #[cfg(test)]
    pub(crate) takes_from_all: AtomicBool,
}

impl<H: ServerHost> Server<H> {
    /// The constructor: the events, Publish (the clients' packets set the input event), the message manager with the
    /// server's own slot, the tuning.
    pub fn new(host: H, comms: Arc<Comms>, a: ServerArgs) -> Arc<Self> {
        let events = Events::new(|| host.event_new());
        let published = host.publish(&events.input_available).is_ok();
        let s = Arc::new(Server {
            host,
            comms,
            mm: OnceLock::new(),
            tune: OnceLock::new(),
            checks: Mutex::new(Checks::default()),
            inputs: Mutex::default(),
            s2aw: Mutex::new(Vec::new()),
            awaited: Mutex::new(None),
            sct_lock: Arc::new(ReentrantMutex::new(Ticking {
                last_ping_time: Cell::new(0),
                // (1000 / interval * PTs, in unsigned long, kept as a byte; an interval of 0 crashed the original)
                pts_per_second: Cell::new(
                    1000u32.checked_div(a.default_send_interval).unwrap_or(0).wrapping_mul(a.pts_per_ct as u32) as u8,
                ),
            })),
            send_to_slot: Mutex::new(BTreeMap::new()),
            main_thread: ThreadSlot::new(),
            send_thread: ThreadSlot::new(),
            events,
            published,
            cost_factor: a.cost_factor,
            game_state: StateCell::default(),
            current_physics_tick: AtomicU32::new(a.current_physics_tick),
            current_ct: AtomicU32::new(a.current_communications_tick),
            send_interval: AtomicU32::new(NO_TICKS),
            default_send_interval: a.default_send_interval,
            last_ct_message_id: AtomicU32::new(u32::MAX),
            max_pts_per_second: a.max_pts_per_second,
            min_pts_per_second: a.min_pts_per_second,
            max_send_interval: a.max_send_interval,
            send_interval_increment: a.send_interval_increment,
            reconnects: Mutex::default(),
            pts_per_ct: AtomicU8::new(a.pts_per_ct),
            max_players: a.max_players,
            ping: AtomicBool::new(false),
            #[cfg(test)]
            takes_from_all: AtomicBool::new(false),
        });
        let me = Arc::downgrade(&s);
        let mm = MsgMgr::new(Back { srv: me.clone() });
        let _ = s.mm.set(mm);
        s.mm().register_slot(NetSlot::Host);
        let tune = Tune::new(Back { srv: me }, a.send_interval_decrement);
        let _ = s.tune.set(tune);
        s
    }

    /// The destructor's work: a published server's threads and network server, the message manager
    pub fn release(&self) {
        if self.published {
            self.send_thread.free(&self.host);
            self.main_thread.free(&self.host);
        }
        self.mm().release();
        if self.published {
            self.host.server_close();
        }
    }

    pub fn mm(&self) -> &MsgMgr<Back<H>> {
        self.mm.get().unwrap()
    }
    pub fn tune(&self) -> &Tune<Back<H>> {
        self.tune.get().unwrap()
    }
    fn verify(&self, ok: bool, line: u32) {
        if !ok {
            self.host.verify(UNIT, line);
        }
    }
    fn multiplayer(&self) -> bool {
        self.comms.is_multiplayer()
    }
    /// A message taken in: the server's own to ProcessLocalUserInput2, the clients' to ProcessPendingPlayerInputs2. A
    /// server whose Publish failed takes none.
    fn take_in(&self, m: H::Msg) {
        if let Some(m) = self.admit(m) {
            self.with_inputs(|q| q.queued.push_back(m));
        }
    }
    /// The message, if it is an input for the next tick.
    fn admit(&self, m: H::Msg) -> Option<H::Msg> {
        if !self.published {
            return None;
        }
        match self.msg_slot(&m) {
            Some(NetSlot::Host) => self.process_local_user_input2(m),
            Some(client) => self.process_pending_player_inputs2(m, client),
            None => {
                self.host.refuse_player_input(&m);
                None
            }
        }
    }
    fn with_inputs<R>(&self, f: impl FnOnce(&mut PlayerInputs<H::Msg>) -> R) -> R {
        f(&mut self.inputs.lock().unwrap_or_else(|e| e.into_inner()))
    }
    fn with_s2aw<R>(&self, f: impl FnOnce(&mut Vec<S2aw<H::Msg>>) -> R) -> R {
        f(&mut self.s2aw.lock().unwrap_or_else(|e| e.into_inner()))
    }
    pub fn last_ct_message_id(&self) -> Option<u32> {
        Some(self.last_ct_message_id.load(SeqCst)).filter(|&number| number != u32::MAX)
    }
    fn awaited(&self) -> Option<Awaited> {
        *self.awaited.lock().unwrap_or_else(|e| e.into_inner())
    }
    fn set_awaited(&self, awaited: Option<Awaited>) {
        *self.awaited.lock().unwrap_or_else(|e| e.into_inner()) = awaited;
    }
    fn reconnects(&self) -> MutexGuard<'_, Reconnects> {
        self.reconnects.lock().unwrap_or_else(|e| e.into_inner())
    }
    fn checks(&self) -> MutexGuard<'_, Checks> {
        self.checks.lock().unwrap_or_else(|e| e.into_inner())
    }
    fn slots(&self) -> MutexGuard<'_, BTreeMap<u8, NetSlot>> {
        self.send_to_slot.lock().unwrap_or_else(|e| e.into_inner())
    }
    /// A message from the server's slot (the original's `new X; SetOriginatingSlot(server); ...`)
    fn new_server_message(&self, message_type: u8, values: &[u32]) -> H::Msg {
        let mut m = self.host.msg_new(message_type, values);
        self.host.msg_set_sender(&mut m, Some(NetSlot::Host));
        m
    }

    // ---- the accessors (the header's inline members)
    pub fn current_communications_tick(&self) -> u32 {
        self.current_ct.load(SeqCst)
    }
    pub fn set_current_communications_tick(&self, tick: u32) {
        self.current_ct.store(tick, SeqCst);
    }
    /// How far the server has let the physics go.
    pub fn current_physics_tick(&self) -> u32 {
        self.current_physics_tick.load(SeqCst)
    }
    pub fn set_current_physics_tick(&self, tick: u32) {
        self.current_physics_tick.store(tick, SeqCst);
    }
    pub fn game_state(&self) -> GameState {
        self.game_state.get()
    }
    pub fn set_game_state(&self, state: GameState) {
        self.game_state.set(state);
    }
    /// Whether the server has its ports. It has no threads otherwise.
    pub fn is_published(&self) -> bool {
        self.published
    }
    /// The physics ticks of a communications tick.
    pub fn pts_per_ct(&self) -> u8 {
        self.pts_per_ct.load(SeqCst)
    }
    /// How many players are awaited after a change of host.
    pub fn reconnects_awaited(&self) -> u32 {
        self.reconnects().expected
    }
    /// Whether the players are asked now and then if they are still there.
    pub fn set_ping(&self, on: bool) {
        self.ping.store(on, SeqCst);
    }
    /// What the recorded sessions note of the server between two calls.
    #[cfg(test)]
    pub fn recorded_state(&self) -> [u32; 12] {
        let reconnects = self.reconnects().came;
        let pts_per_second = self.sct_lock.lock().pts_per_second.get();
        [
            self.current_communications_tick(),
            self.current_physics_tick(),
            self.game_state() as u32,
            self.send_interval.load(SeqCst),
            self.pts_per_ct().into(),
            pts_per_second.into(),
            self.last_ct_message_id().unwrap_or(u32::MAX),
            self.awaited().is_some().into(),
            self.is_oos().into(),
            reconnects,
            self.reconnects_awaited(),
            self.is_published().into(),
        ]
    }
    /// AllowNewPlayers: open (or closed) to new players, and the protocol's server told
    pub fn allow_new_players(&self, allow: bool) {
        self.game_state.set(if allow { GameState::Open } else { GameState::Closed });
        self.host.allow_new_connections(allow);
    }
    pub fn clear_send_to_slot_array(&self) {
        self.slots().clear();
    }
    /// SetSendToSlotForPlayer: a player's slot, unless it has one (std::map::insert)
    pub fn set_send_to_slot_for_player(&self, player: u8, slot: NetSlot) {
        self.slots().entry(player).or_insert(slot);
    }
    pub fn send_to_slot_for_player(&self, player: u8) -> Option<NetSlot> {
        self.slots().get(&player).copied()
    }
    pub fn set_send_interval(&self, interval: u32) {
        self.send_interval.store(interval, SeqCst);
        self.host.event_set(&self.events.change_send_interval);
    }
    /// The events the inline members set: StartGame, StopGame, ResumeMigratedGame, ForceNextCT
    pub fn set_event(&self, which: SvEvent) {
        self.host.event_set(match which {
            SvEvent::StartGame => &self.events.start_game,
            SvEvent::StopGame => &self.events.stop_game,
            SvEvent::ResumeMigratedGame => &self.events.resume_migrated,
            SvEvent::ForceNextCt => &self.events.send_force_ct,
        });
    }
    pub fn start_waiting_for_reconnects(&self, clients: u32) {
        self.reconnects().expected = clients;
        self.host.event_set(&self.events.wait_for_reconnects);
    }
    /// Local connection requests enter the same world callback as remote
    /// requests. Take the reentrant tick lock first on both paths.
    pub(crate) fn with_communications_tick<R>(&self, apply: impl FnOnce() -> R) -> R {
        let _tick = self.sct_lock.lock();
        apply()
    }

    pub fn lock_send_communications_tick(&self) -> TickGuard {
        self.sct_lock.lock_arc()
    }

    /// SimGameRunning (TEST ONLY): running or paused
    pub fn sim_game_running(&self) -> bool {
        matches!(self.game_state(), GameState::Running | GameState::Paused)
    }

    // ---- the members

    pub fn boot_all_laggers(&self, number: u32) {
        self.tune().boot_all_laggers(Some(number))
    }

    /// BroadcastMessage: the message to every present player's slot; the first send error stops it and is answered
    pub fn broadcast_message(&self, m: &H::Msg) -> Result<(), ProtocolError> {
        let mut data = self.host.msg_export_bytes(m);
        let result = (0..self.max_players).try_for_each(|player| {
            if !self.host.is_player_present(player) {
                return Ok(());
            }
            match self.host.player_send_to_slot(player) {
                None => Ok(()),
                Some(slot) => self.host.server_send_to(slot, &mut data),
            }
        });
        self.host.bytes_free();
        result
    }

    pub fn is_oos(&self) -> bool {
        self.checks().is_oos
    }

    /// LogChecksumResponse: collects a tick's checksums; once as many have come as there are humans, a tick whose
    /// checksums differ names its out-of-sync slots (two humans: every client; more: the slots off the most common
    /// checksum, the server's winning a tie, the server's slot first) and the server is out of sync. The ticks before
    /// it are forgotten (the tick itself is kept, as the original's erase left it).
    pub fn log_checksum_response(&self, tick: u32, checksum: u32, slot: NetSlot) {
        let num_players = self.comms.human_players();
        let mut c = self.checks();
        if tick == 0 || num_players <= 1 {
            return;
        }
        let known = c.responses.contains_key(&tick);
        c.insert(tick, checksum, slot);
        if !known {
            return;
        }
        let list = c.responses[&tick].clone();
        if list.len() != num_players as usize {
            return;
        }
        let mut counts: BTreeMap<u32, u32> = BTreeMap::new();
        for e in &list {
            *counts.entry(e.0).or_insert(0) += 1;
        }
        if counts.len() != 1 {
            // (the field read again under the lock, as the original did; a getter, no call back)
            if self.comms.human_players() == 2 {
                for e in &list {
                    if e.1 != NetSlot::Host {
                        c.oos_slots.push(e.1);
                    }
                }
            } else {
                let servers = list.iter().find(|e| e.1 == NetSlot::Host).map_or(0, |e| e.0);
                let mut highest = 0u32;
                let mut most_common = 0u32;
                for (&k, &n) in &counts {
                    if n > highest || (n == highest && k == servers) {
                        most_common = k;
                        highest = n;
                    }
                }
                for e in &list {
                    if e.0 != most_common {
                        c.oos_slots.push(e.1);
                    }
                }
                if c.oos_slots.len() > 1 {
                    // std::sort with "the server's slot before any other" over a few slots: an insertion sort, so
                    // the others keep their order
                    c.oos_slots.sort_by_key(|&s| s != NetSlot::Host);
                }
            }
            c.is_oos = true;
        }
        c.responses.retain(|&t, _| t >= tick);
    }

    pub fn log_response(&self, m: &H::Msg) {
        self.mm().log_response(m)
    }

    /// PauseGame and UnpauseGame: the request queued to every client, its answers awaited
    pub fn pause_game(&self, pause: bool) {
        let message_type = if pause { MSG_PAUSE_GAME } else { MSG_UNPAUSE_GAME };
        let m = self.new_server_message(message_type, &[self.current_ct.load(SeqCst)]);
        self.send_to_all_and_wait(m, 3000, 40);
    }

    /// ProcessCommunicationsTickResponse: a client's inputs replayed, its response time and answer logged
    fn process_communications_tick_response(&self, m: &H::Msg, client: NetSlot) {
        let mut i = 0;
        while i < self.host.msg_get(m, TICK_RESPONSE_INPUTS) {
            if let Some(mut input) = self.host.msg_tick_response_input(m, i) {
                self.host.msg_from_client(&mut input, client);
                self.take_in(input);
            }
            i += 1;
        }
        let ct = self.host.msg_get(m, TICK_RESPONSE_LAST_CT);
        let cpu = self.host.msg_get(m, TICK_RESPONSE_PHYSICS_TIME);
        self.mm().log_response_time(client, ct, cpu as u16);
        self.mm().log_response(m);
    }

    /// ProcessLocalUserInput: the server's player's input, unless paused in a multiplayer game (or not to be sent),
    /// taken in
    pub fn process_local_user_input(&self, m: H::Msg, receiver: Option<NetSlot>) {
        if let Some(m) = self.prepare_local_user_input(m, receiver) {
            self.take_in(m);
        }
    }

    fn prepare_local_user_input(&self, mut m: H::Msg, receiver: Option<NetSlot>) -> Option<H::Msg> {
        let send =
            (!self.multiplayer() || !self.comms.is_paused() || self.host.msg_flag(&m, MsgFlag::CanSendWhilePaused))
                && self.host.msg_flag(&m, MsgFlag::IsAvailableToSend);
        if send {
            self.host.msg_set_sender(&mut m, Some(NetSlot::Host));
            self.host.msg_set_receiver(&mut m, receiver);
            self.host.prepare_local_input(&mut m);
        }
        send.then_some(m)
    }

    /// ProcessLocalUserInput2 (the server's own input): for the next tick, unless
    /// migrating (but the two types a migration sends) or paused in a multiplayer game
    fn process_local_user_input2(&self, mut m: H::Msg) -> Option<H::Msg> {
        let dropped = (self.host.is_migrating() && self.host.msg_type(&m) != 0x7c && self.host.msg_type(&m) != 0x91)
            || (self.game_state() == GameState::Paused
                && self.multiplayer()
                && !self.host.msg_flag(&m, MsgFlag::IsAvailableToSend));
        if dropped {
            return None;
        }
        self.host.msg_set_sender(&mut m, Some(NetSlot::Host));
        self.host.filter_player_input(&m).then_some(m)
    }

    /// A single-player save can interrupt delivery between admission and
    /// the next communications tick. The waiting messages of one type, in
    /// delivery order. They stay queued: never consume the running game's inputs.
    pub fn pending_local_inputs(&self, kind: u8) -> Vec<H::Msg> {
        if self.multiplayer() {
            return Vec::new();
        }
        // Release the queue before inspecting records through the host.
        let mut inputs = self.with_inputs(|q| q.pending().cloned().collect::<Vec<_>>());
        inputs.retain(|m| self.host.msg_type(m) == kind);
        inputs
    }

    /// Keep saved local orders away from the loading handshake. Replace any
    /// abandoned launch, whose messages go even if play never starts.
    pub fn restore_local_inputs(&self, messages: Vec<H::Msg>) {
        let previous = self.with_inputs(|q| std::mem::replace(&mut q.restored, messages.into()));
        drop(previous);
    }

    /// ProcessPendingPlayerInputs: one client packet read, its message taken in with the client's slot
    fn process_pending_player_inputs(&self) {
        let mut buf = [0u8; PACKET_SIZE];
        let Ok((size, index)) = self.host.server_receive_from(&mut buf) else { return };
        let m = buf.get(..size).and_then(|data| self.host.msg_from_bytes(data));
        if let Some(mut m) = m {
            self.host.msg_from_client(&mut m, NetSlot::Client(index as u8));
            self.take_in(m);
        }
    }

    /// ProcessPendingPlayerInputs2 (a client's message): connection and reconnection requests, tick responses,
    /// checksums and pause answers handled; any other is an input for the next tick. Only a request counts from a
    /// connection that has no seat, or has lost it.
    fn process_pending_player_inputs2(&self, m: H::Msg, client: NetSlot) -> Option<H::Msg> {
        let message_type = self.host.msg_type(&m);
        let request = matches!(message_type, MSG_CLIENT_CONNECTION_REQUEST | MSG_CLIENT_RECONNECTION_REQUEST);
        #[cfg(not(test))]
        let takes_from_all = false;
        #[cfg(test)]
        let takes_from_all = self.takes_from_all.load(SeqCst);
        if !request && !takes_from_all && !self.mm().is_registered(client) {
            self.host.refuse_player_input(&m);
            return None;
        }
        match message_type {
            MSG_ADD_PLAYER_RESPONSE | MSG_START_GAME_RESPONSE | MSG_STOP_GAME_RESPONSE => {}
            MSG_CLIENT_CONNECTION_REQUEST => {
                // Tick delivery holds this lock while entering the world. Take
                // it first here too, before the host enters the world and
                // re-enters the tick lock to update lobby slots.
                self.with_communications_tick(|| {
                    // (one that has its seat asks again when the answer was lost: nothing else repeats it)
                    if self.game_state() == GameState::Open {
                        self.mm().register_slot(client);
                        self.host.process_system_message(&m);
                    }
                });
            }
            MSG_CLIENT_DISCONNECTION_NOTIFICATION => {
                // Tick delivery enters the world under this lock: the same order here.
                let _tick = self.sct_lock.lock();
                self.host.process_system_message(&m);
            }
            MSG_COMMUNICATIONS_TICK_RESPONSE => self.process_communications_tick_response(&m, client),
            MSG_PLAYER_CONNECTION_CHECK_RESPONSE => self.host.process_system_message(&m),
            MSG_WORLD_DATABASE_CHECKSUM_RESPONSE => {
                let tick = self.host.msg_get(&m, CHECKSUM_RESPONSE_TICK);
                let checksum = self.host.msg_get(&m, CHECKSUM_RESPONSE_CHECKSUM);
                self.log_checksum_response(tick, checksum, client);
            }
            MSG_PAUSE_GAME_RESPONSE | MSG_UNPAUSE_GAME_RESPONSE => self.mm().log_response(&m),
            MSG_CLIENT_RECONNECTION_REQUEST => {
                let _l = self.sct_lock.lock();
                if self.reconnects().are_missing()
                    && self.game_state() == GameState::Open
                    && (takes_from_all || !self.mm().is_registered(client))
                {
                    self.mm().register_slot(client);
                    // the error, the new send-to slot, the tick
                    let values = [0, client.raw().into(), self.current_ct.load(SeqCst)];
                    let response = self.host.msg_new(MSG_CLIENT_RECONNECTION_REQUEST_RESPONSE, &values);
                    // (one that could not be sent is dropped)
                    let _ = self.mm().send_to(&response, client, true);
                    self.host.process_system_message(&m);
                    // the game took the seat away again: it was not the player's to have
                    if !self.mm().is_registered(client) {
                        return None;
                    }
                    let Reconnects { came, expected } = {
                        let mut reconnects = self.reconnects();
                        reconnects.came = reconnects.came.wrapping_add(1);
                        *reconnects
                    };
                    if came == expected {
                        self.comms.set_human_players((came as u8).wrapping_add(1));
                        self.host.event_set(&self.events.resume_migrated);
                    }
                }
            }
            _ => return self.host.filter_player_input(&m).then_some(m),
        }
        None
    }

    fn msg_slot(&self, m: &H::Msg) -> Option<NetSlot> {
        self.host.msg_slot(m)
    }

    pub fn register_slot(&self, slot: NetSlot) {
        self.mm().register_slot(slot);
    }

    /// RemovePlayerFromGameInProgress: the player whose send slot is `slot` (the server's slot: its own player 0xfe)
    /// is announced removed; a booted client's slot is unregistered and counted out of the humans
    pub fn remove_player_from_game_in_progress(
        &self,
        slot: NetSlot,
        was_booted: bool,
        is_oos: bool,
        game_is_exiting: bool,
    ) {
        let mut player = NetSlot::Host.raw();
        let mut found = true;
        if slot != NetSlot::Host {
            found = false;
            player = 1;
            while player < self.max_players {
                self.host.player_send_to_slot(player);
                if !self.host.is_player_present(player) || self.host.player_send_to_slot(player) != Some(slot) {
                    player = player.wrapping_add(1);
                    continue;
                }
                found = true;
                break;
            }
        }
        if !found {
            return;
        }
        let values = [player as u32, is_oos as u32, game_is_exiting as u32, was_booted as u32];
        let m = self.host.msg_new(MSG_REMOVE_PLAYER, &values);
        if was_booted && slot != NetSlot::Host {
            self.tell_removed(slot, &m);
            self.unregister_slot(slot);
            let n = self.comms.human_players();
            self.comms.set_human_players(n.wrapping_sub(1));
        }
        self.process_local_user_input(m, None);
    }

    /// A removed client gets no further tick, and the others hear of its removal in one. Without a word of its own it
    /// would take the host for lost and make itself the host of a game of its own.
    fn tell_removed(&self, slot: NetSlot, m: &H::Msg) {
        if !self.mm().is_registered(slot) {
            return;
        }
        // nothing sends a datagram to this client again if it is lost
        for _ in 0..REMOVAL_COPIES {
            self.host.manager().msg_send_to(slot, m).ok();
        }
    }

    /// SendCommunicationsTick: the next tick to every client with the inputs queued since the last (a keep-alive
    /// instead while the tuning holds the game); the first queued send-to-all-and-wait goes out first and holds the
    /// physics until its answers come; out of sync, the out-of-sync players are removed after the tick
    pub fn send_communications_tick(&self, generate_checksum: bool, tune: bool) {
        let ticking = self.sct_lock.lock();
        if !self.is_oos() && tune && !self.tune().tune_server() {
            let m = self.new_server_message(MSG_SERVER_IS_ALIVE, &[]);
            self.mm().send(&m, false);
            return;
        }
        // One look for the whole tick: the main thread may see the last answer come in while the tick is made.
        let mut awaits = self.awaited().is_some();
        if !awaits {
            // (it stays in the queue until it is sent)
            let next = self.with_s2aw(|q| q.first().map(|r| (r.m.clone(), r.timeout, r.retries)));
            if let Some((mut m, timeout, retries)) = next {
                self.host.msg_set_s2aw_id(&mut m, self.current_ct.load(SeqCst));
                awaits = self.mm().send_to_all_and_wait(&m, timeout, retries).is_some();
                drop(self.with_s2aw(|q| q.remove(0)));
            }
        }
        let pts: u8;
        let game_state = self.game_state();
        if game_state != GameState::Running {
            pts = if game_state == GameState::Paused || awaits { 0 } else { 0xff };
            if self.ping.load(SeqCst) && self.host.real_time().wrapping_sub(ticking.last_ping_time.get()) > 3000 {
                let now = self.host.real_time();
                ticking.last_ping_time.set(now);
                let m = self.host.msg_new(MSG_PLAYER_CONNECTION_CHECK, &[now]);
                self.process_local_user_input(m, None);
            }
        } else if !self.is_oos() && !awaits && (!self.host.server_slot28() || !self.multiplayer()) {
            let now = self.current_physics_tick.load(SeqCst);
            pts = match self.host.test_physics_tick_hold(now) {
                Some(hold) => self.pts_per_ct.load(SeqCst).min(hold.saturating_sub(now).min(0xff) as u8),
                None => self.pts_per_ct.load(SeqCst),
            };
            self.current_physics_tick.fetch_add(pts as u32, SeqCst);
        } else {
            pts = 0;
        }
        let checksum = ((generate_checksum && pts > 0) || self.is_oos()) && self.multiplayer();
        // the tick, its PTs, the PTs a second, the checksum flag, the world dump (out of sync)
        let rate = ticking.pts_per_second.get().into();
        let values = [self.current_ct.load(SeqCst), pts as u32, rate, checksum as u32, self.is_oos() as u32];
        let mut tick = self.host.msg_new(MSG_COMMUNICATIONS_TICK, &values);
        let empty = self.host.msg_export_size(&tick);
        let mut size = empty;
        if !awaits {
            while let Some(message) = self.with_inputs(|q| q.resume(pts)) {
                // (the filter can wait for the World, so the queue is free meanwhile)
                let send = !self.multiplayer();
                let prepared = send.then(|| self.prepare_local_user_input(message, None)).flatten();
                let admitted = prepared.and_then(|m| self.admit(m));
                drop(self.with_inputs(|q| q.resumed(admitted)));
            }
            while let Some(input) = self.with_inputs(|q| q.queued.front().cloned()) {
                let input_size = self.host.msg_export_size(&input);
                let fits = |size: u32| input_size.wrapping_add(size).wrapping_add(0x1c) < TICK_PACKET;
                if !fits(empty) {
                    // too large for any tick: it would keep back every order after it for good
                    self.with_inputs(|q| q.queued.pop_front());
                    self.host.refuse_player_input(&input);
                    continue;
                }
                if !fits(size) {
                    break;
                }
                self.with_inputs(|q| q.queued.pop_front());
                self.host.msg_add_input(&mut tick, &input);
                size = size.wrapping_add(self.host.msg_export_size(&input));
            }
        }
        self.host.msg_set_sender(&mut tick, Some(NetSlot::Host));
        let id = self.mm().send(&tick, true);
        self.last_ct_message_id.store(id.unwrap_or(u32::MAX), SeqCst);
        self.current_ct.fetch_add(1, SeqCst);
        self.remove_oos_players();
    }

    /// SendCommunicationsTick's out-of-sync block (after the tick went): the game is told players go, each
    /// out-of-sync slot's player is removed as booted, and the server is in sync again
    pub fn remove_oos_players(&self) {
        if !self.is_oos() {
            return;
        }
        self.host.before_removing_players();
        let mut i = 0;
        loop {
            let slot = {
                let c = self.checks();
                if i >= c.oos_slots.len() {
                    break;
                }
                c.oos_slots[i]
            };
            self.remove_player_from_game_in_progress(slot, true, true, false);
            i += 1;
        }
        let mut checks = self.checks();
        checks.is_oos = false;
        checks.oos_slots.clear();
    }

    /// SimCommunicationsTick (TEST ONLY, platform/PlatSim.h): the headless simulation's next tick, sent by its physics
    /// thread: the configured maximum rate and the default interval's PTs per tick, never tuned
    pub fn sim_communications_tick(&self) {
        {
            let ticking = self.sct_lock.lock();
            let rate = self.max_pts_per_second as u8;
            ticking.pts_per_second.set(rate);
            let pts = f32_to_u32(rate as f32 / (1000.0f32 / self.default_send_interval as f32));
            self.pts_per_ct.store(if pts < 0xff { pts as u8 } else { 0xfe }, SeqCst);
        }
        self.send_communications_tick(false, false);
    }

    pub fn send_message_to(&self, slot: NetSlot, m: &H::Msg, guaranteed: bool) -> Result<u32, NetError> {
        self.mm().send_to(m, slot, guaranteed)
    }
    pub fn send_message_to_all(&self, m: &H::Msg, guaranteed: bool) -> Option<u32> {
        self.mm().send(m, guaranteed)
    }

    /// SendToAllAndWait: queued for the next tick, with its answers' timeout and retries
    ///
    /// A tick can wait for the world (the lag report, an input's filter): a caller that holds the world, as a save from
    /// the UI does, must not wait for the tick here. The tick takes only the queue's first entry, so an append cannot
    /// disturb it.
    pub fn send_to_all_and_wait(&self, m: H::Msg, timeout: u32, retries: u32) {
        self.with_s2aw(|q| q.push(S2aw { m, timeout, retries }));
    }

    /// StartThreads: the main and send threads of a published server, started and waited for
    pub fn start_threads(self: &Arc<Self>) {
        if !self.published {
            return;
        }
        let body = |run: fn(&Self), waited_for: fn(&Events<H::Event>) -> [&H::Event; 2]| {
            let (me, lost) = (Arc::clone(self), Arc::clone(self));
            thread_body(
                move || run(&me),
                move || waited_for(&lost.events).into_iter().for_each(|e| lost.host.event_set(e)),
            )
        };
        let main: fn(&Events<H::Event>) -> [&H::Event; 2] = |e| [&e.main_started, &e.main_finished];
        let send: fn(&Events<H::Event>) -> [&H::Event; 2] = |e| [&e.send_started, &e.send_finished];
        for (kind, name, run, waited_for, slot, line) in [
            (THREAD_SV_MAIN, "CommMain", Self::main_thread as fn(&Self), main, &self.main_thread, 1584),
            (THREAD_SV_SEND, "CommSend", Self::send_thread, send, &self.send_thread, 1585),
        ] {
            let t = self.host.thread_new(kind, name, body(run, waited_for));
            self.verify(t.is_some(), line);
            slot.put(t);
        }
        self.main_thread.with(|t| self.host.thread_priority(t));
        self.send_thread.with(|t| self.host.thread_priority(t));
        self.host.event_wait(&self.events.main_started, None);
        self.host.event_wait(&self.events.send_started, None);
    }

    /// StopThreads: the send and main threads told to end and waited for
    pub fn stop_threads(&self) {
        if !self.published {
            return;
        }
        let e = &self.events;
        for (exit, finished) in [(&e.send_exit, &e.send_finished), (&e.main_exit, &e.main_finished)] {
            self.host.event_set(exit);
            self.host.event_wait(finished, None);
        }
    }

    pub fn tune_server(&self) -> bool {
        self.tune().tune_server()
    }

    /// UnregisterSlot: a client's slot (never the server's or none) out of the message manager
    pub fn unregister_slot(&self, slot: NetSlot) {
        if slot != NetSlot::Host {
            self.mm().unregister_slot(slot);
        }
    }

    /// The main thread ("CommMain"): the game started, paused, unpaused and stopped; the clients' packets read; a
    /// send-to-all-and-wait's answers awaited (the send interval 3 s meanwhile in a multiplayer game; resent at each
    /// timeout, the laggers booted after the retries); reconnecting clients awaited (20 s, cut to 3 s once all came)
    pub fn main_thread(&self) {
        let mut saved_send_interval = NO_TICKS;
        let mut exit = false;
        let mut deadline: u32 = 0;
        let mut timed_out = false;
        let mut wait_state = 0u32;
        let mut retries: u32 = 0;
        self.host.event_set(&self.events.main_started);
        let events = [
            &self.events.start_game,
            &self.events.pause_game,
            &self.events.stop_game,
            &self.events.main_exit,
            &self.events.input_available,
            &self.events.wait_for_response,
            &self.events.wait_for_reconnects,
            &self.events.resume_migrated,
            &self.events.unpause_game,
        ];
        self.game_state.set(GameState::Open);
        self.send_interval.store(self.default_send_interval, SeqCst);
        self.host.event_set(&self.events.change_send_interval);
        let mut timeout = None;
        loop {
            self.host.round_to_nearest();
            match self.host.wait_any_real(&events, timeout) {
                WaitAny::Set(0) => {
                    self.host.event_clear(&self.events.start_game);
                    self.game_state.set(GameState::Running);
                    self.send_interval.store(self.default_send_interval, SeqCst);
                    self.host.event_set(&self.events.change_send_interval);
                    if wait_state == 2 {
                        timeout = None;
                        wait_state = 0;
                    }
                }
                WaitAny::Set(1) => {
                    self.host.event_clear(&self.events.pause_game);
                    if wait_state != 2 && self.game_state() == GameState::Running {
                        self.game_state.set(GameState::Paused);
                        self.comms.set_paused(true);
                    }
                }
                WaitAny::TimedOut => timed_out = true,
                WaitAny::Failed => {}
                WaitAny::Set(2) => {
                    self.host.event_clear(&self.events.stop_game);
                    if wait_state != 2 {
                        let mut m = self.host.msg_new(MSG_STOP_GAME, &[]);
                        self.host.msg_set_sender(&mut m, Some(NetSlot::Host));
                        self.mm().send(&m, true);
                        self.game_state.set(GameState::Open);
                        self.send_interval.store(NO_TICKS, SeqCst);
                        self.host.event_set(&self.events.change_send_interval);
                    }
                }
                WaitAny::Set(3) => {
                    self.host.event_clear(&self.events.main_exit);
                    exit = true;
                }
                WaitAny::Set(4) => {
                    self.host.event_clear(&self.events.input_available);
                    self.process_pending_player_inputs();
                    if wait_state == 1 {
                        timed_out = true;
                    }
                    if wait_state == 2 && self.host.real_time() > deadline {
                        self.host.handle_reconnect_wait_timed_out();
                    }
                }
                WaitAny::Set(5) => {
                    self.host.event_clear(&self.events.wait_for_response);
                    saved_send_interval = self.send_interval.load(SeqCst);
                    if self.multiplayer() {
                        self.send_interval.store(3000, SeqCst);
                        self.host.event_set(&self.events.change_send_interval);
                    }
                    timeout = wait_ms(saved_send_interval);
                    deadline = self.host.real_time().wrapping_add(self.awaited().map_or(0, |a| a.timeout));
                    retries = 0;
                    wait_state = 1;
                }
                WaitAny::Set(6) => {
                    self.host.event_clear(&self.events.wait_for_reconnects);
                    timeout = Some(Duration::from_secs(1));
                    deadline = self.host.real_time().wrapping_add(20000);
                    wait_state = 2;
                }
                WaitAny::Set(7) => {
                    self.host.event_clear(&self.events.resume_migrated);
                    self.reconnects().expected = 0;
                    let now = self.host.real_time();
                    if now < deadline && deadline.wrapping_sub(now) > 3500 {
                        deadline = now.wrapping_add(3000);
                    }
                }
                WaitAny::Set(8) => {
                    self.host.event_clear(&self.events.unpause_game);
                    if wait_state != 2 && self.game_state() == GameState::Paused {
                        self.comms.set_paused(false);
                        self.game_state.set(GameState::Running);
                    }
                }
                _ => {}
            }
            if timed_out {
                match (wait_state, self.awaited()) {
                    (1, Some(Awaited { number, kind, timeout: patience, retries: most })) => {
                        if self.mm().outstanding(number) == 0 {
                            match kind {
                                MSG_PAUSE_GAME if self.game_state() != GameState::Paused => {
                                    self.host.event_set(&self.events.pause_game);
                                }
                                MSG_UNPAUSE_GAME if self.game_state() == GameState::Paused => {
                                    self.host.event_set(&self.events.unpause_game);
                                }
                                _ => {}
                            }
                            self.set_awaited(None);
                            self.send_interval.store(saved_send_interval, SeqCst);
                            self.host.event_set(&self.events.change_send_interval);
                            timeout = None;
                            wait_state = 0;
                        } else if self.host.real_time() > deadline {
                            retries = retries.wrapping_add(1);
                            if retries >= most {
                                self.boot_all_laggers(number);
                                self.send_interval.store(self.default_send_interval, SeqCst);
                                self.host.event_set(&self.events.change_send_interval);
                                timeout = None;
                            } else {
                                self.mm().resend(number);
                                deadline = self.host.real_time().wrapping_add(patience);
                            }
                        }
                    }
                    (2, _) if self.host.real_time() > deadline => self.host.handle_reconnect_wait_timed_out(),
                    _ => {}
                }
                timed_out = false;
            }
            if exit {
                break;
            }
        }
        self.host.event_set(&self.events.main_finished);
    }

    /// The send thread ("CommSend"): a tick every send interval (50 ms early, the lateness carried to the next),
    /// with a checksum from [`FIRST_CHECKSUM`] on; a forced tick at once; a new interval from the change event
    pub fn send_thread(&self) {
        // 50 ms early; `drift` is what the last tick was off by (32 bits, as on Windows)
        let wait = |interval: u32, drift: i32| {
            let early = (drift as u32).wrapping_add(interval).wrapping_sub(50) as i32;
            (interval != NO_TICKS).then(|| Duration::from_millis(u64::try_from(early).unwrap_or(1)))
        };
        let mut send_interval = self.send_interval.load(SeqCst);
        let mut timeout = wait(send_interval, 0);
        let mut last_time = self.host.time();
        let mut next_checksum = FIRST_CHECKSUM;
        self.host.event_set(&self.events.send_started);
        let events = [&self.events.change_send_interval, &self.events.send_exit, &self.events.send_force_ct];
        loop {
            self.host.round_to_nearest();
            let result = self.host.wait_any(&events, timeout);
            let now = self.host.time();
            let drift = last_time.wrapping_sub(now).wrapping_add(send_interval) as i32;
            match result {
                WaitAny::Set(0) => {
                    self.host.event_clear(&self.events.change_send_interval);
                    send_interval = self.send_interval.load(SeqCst);
                    timeout = wait(send_interval, 0);
                    last_time = now;
                }
                WaitAny::Set(1) => {
                    self.host.event_clear(&self.events.send_exit);
                    self.host.event_set(&self.events.send_finished);
                    return;
                }
                WaitAny::Set(2) => {
                    self.host.event_clear(&self.events.send_force_ct);
                    if !(self.host.sim_mode() && self.sim_game_running()) {
                        self.send_communications_tick(false, true);
                    }
                    self.mm().set_force_ct(false);
                    timeout = wait(send_interval, 0);
                    last_time = now;
                }
                WaitAny::TimedOut => {
                    if self.host.sim_mode() && self.sim_game_running() {
                        timeout = Some(Duration::from_millis(50));
                        last_time = now;
                        continue;
                    }
                    if self.current_ct.load(SeqCst) >= next_checksum {
                        self.send_communications_tick(true, true);
                        next_checksum = next_checksum.wrapping_add(CHECKSUM_INTERVAL);
                    } else {
                        self.send_communications_tick(false, true);
                    }
                    timeout = wait(send_interval, drift);
                    last_time = (drift as u32).wrapping_add(now);
                }
                _ => {}
            }
        }
    }

    /// `f` while another thread is in a tick: it must not wait for it.
    #[cfg(test)]
    pub(crate) fn while_a_tick_is_made<R>(&self, f: impl FnOnce() -> R) -> R
    where
        Self: Sync,
    {
        let (held, holding) = std::sync::mpsc::channel();
        let (done, finished) = std::sync::mpsc::channel();
        std::thread::scope(|scope| {
            scope.spawn(move || {
                let _tick = self.sct_lock.lock();
                held.send(()).unwrap();
                finished.recv_timeout(std::time::Duration::from_secs(5)).expect("the call waited for the tick");
            });
            holding.recv().unwrap();
            let result = f();
            done.send(()).unwrap();
            result
        })
    }

    /// The queues' lengths (the tests): the incoming inputs, the send-to-all-and-waits
    pub fn queue_lengths(&self) -> (usize, usize) {
        let i = self.with_inputs(|q| q.queued.len());
        let s = self.with_s2aw(|q| q.len());
        (i, s)
    }
}

#[cfg(test)]
mod restored_input_tests {
    use super::*;

    #[test]
    fn restored_inputs_wait_for_physics_and_are_consumed_once_in_order() {
        let mut q = PlayerInputs::default();
        q.restored.extend([7, 3, 7]);
        for ticks in [0xff, 0xff, 0] {
            assert_eq!(q.resume(ticks), None);
        }
        for next in [7, 3, 7] {
            assert_eq!(q.resume(14), Some(next));
            assert_eq!(q.resumed(Some(next)), Some(next));
        }
        assert_eq!(q.queued, [7, 3, 7]);
        assert_eq!(q.resume(14), None);
    }

    #[test]
    fn a_save_finds_each_restored_input_once_while_a_tick_takes_them_in() {
        let mut q = PlayerInputs::default();
        q.restored.extend([1, 2, 3]);
        for (admitted, left) in [(true, vec![1, 2, 3]), (false, vec![1, 3]), (true, vec![1, 3])] {
            let next = q.resume(14).unwrap();
            assert!(q.pending().any(|&m| m == next));
            assert_eq!(q.resumed(admitted.then_some(next)), Some(next));
            assert_eq!(q.pending().copied().collect::<Vec<_>>(), left);
        }
    }
}
