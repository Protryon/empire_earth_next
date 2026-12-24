//! The lock-step server's handle and the game's services (`server.rs`, `NESynchronousServer` whole in Rust).

use std::fmt;
use std::sync::{Arc, OnceLock, Weak};
use std::time::Duration;

use ee_net_tcp::plugin::{self, ProtocolError};

use crate::net::comms::Comms;
use crate::net::ffi::{MessageIo, QueueAdapter};
use crate::net::handles::{NetError, Slot};
use crate::net::native;
use crate::net::protocol::Plugin;
use crate::net::qhost::*;
use crate::net::server::{GameState, ManagerHost, Server, ServerArgs, ServerHost};
use ee_base::net_slot::NetSlot;

/// The messages' flags the server reads
#[repr(u32)]
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum EeNetSvMsgFlag {
    CanSendWhilePaused = 0,
    IsAvailableToSend = 1,
}

/// The events the inline members set (`sv_set_event`)
#[repr(u32)]
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum EeNetSvEvent {
    StartGame = 0,
    StopGame = 1,
    ResumeMigratedGame = 2,
    ForceNextCt = 3,
}

/// What the game serves the lock-step server and its message manager: its messages' members, flags and responses,
/// and the game's `EEServer` members. The protocol, the clock, the events and the threads are
/// the engine's own.
pub trait ServerServices<M>: Send + Sync {
    /// `GetType()`
    fn msg_type(&self, m: &M) -> u8;
    /// Whom the message is from
    fn msg_set_sender(&self, m: &mut M, slot: Option<NetSlot>);
    /// Whom the message is for: `None` for everybody
    fn msg_set_receiver(&self, m: &mut M, slot: Option<NetSlot>);
    /// The sender is the connection `slot`, and the message's type says who runs it
    fn msg_from_client(&self, m: &mut M, slot: NetSlot);
    /// One of the message's virtual flags
    fn msg_flag(&self, m: &M, flag: EeNetSvMsgFlag) -> bool;
    /// `GetOriginatingSlot()`
    fn msg_slot(&self, m: &M) -> Option<NetSlot>;
    /// An engine message's member `i` (`NEMRecord`'s numbering): its value, the players' inputs' count for the inputs
    fn msg_get(&self, m: &M, i: u32) -> u32;
    /// `NEMCommunicationsTick::AddPlayerInput(input)`
    fn msg_add_input(&self, tick: &mut M, input: &M) -> bool;
    /// `SetSendToAllAndWaitMessageID(id)`
    fn msg_set_s2aw_id(&self, m: &mut M, id: u32);
    /// `sent->IsResponse(resp)`
    fn msg_is_response(&self, sent: &M, resp: &M) -> bool;
    /// The response of a kind (tick, pause, unpause) to the server's message, from the server's slot
    fn new_response(&self, kind: u8, sent: &M) -> M;

    // the game's EEServer
    /// `BootPlayer(slot, booted, exiting)`
    fn boot_player(&self, slot: NetSlot, was_booted: bool, game_is_exiting: bool);
    /// `ServerSlot28()`
    fn server_slot28(&self) -> bool;
    /// TEST ONLY: the fixture's `commhold` tick the communications ticks stop at, the server standing at `pt`
    /// (`None` in a production game)
    fn test_physics_tick_hold(&self, pt: u32) -> Option<u32>;
    /// `IsMigrating()`
    fn is_migrating(&self) -> bool;
    /// `BeforeRemovingPlayers()`
    fn before_removing_players(&self);
    /// `HandleReconnectWaitTimedOut()`
    fn handle_reconnect_wait_timed_out(&self);
    /// `GetPlayerSendToSlot(player)`
    fn player_send_to_slot(&self, player: u8) -> Option<NetSlot>;
    /// `FilterPlayerInput(m)`
    fn filter_player_input(&self, m: &M) -> bool;
    /// Notes a client's message that is not taken in the game log
    fn refuse_player_input(&self, m: &M);
    /// `PrepareLocalInput(m)`
    fn prepare_local_input(&self, m: &mut M);
    /// `IsPlayerPresent(player)`
    fn is_player_present(&self, player: u8) -> bool;
    /// The lagging slots (the list is the tuner's for the call), a warning or the boot
    fn report_laggers(&self, slots: &[NetSlot], warning: bool);
    /// `ProcessSystemMessage(m)`
    fn process_system_message(&self, m: &M);
}

/// The constructor's arguments (NESynchronousServer's).
pub struct EeNetSvArgs {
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
    /// None: a game on this machine only, which needs no socket.
    pub network: Option<NetworkGame>,
}

/// How a game that others join is on the network.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct NetworkGame {
    /// The network adapter (1-based; 0: the system's choice).
    pub adapter: u32,
}

/// The game's server: the game's [`ServerServices`], its session's network plug-in (with the constructor's publish
/// arguments and the published server), the engine's clock, events and threads.
pub struct SvFfiHost<M: Message> {
    services: Box<dyn ServerServices<M>>,
    q: QueueAdapter<M>,
    network: Option<NetworkGame>,
    plugin: Arc<Plugin>,
    published: OnceLock<plugin::Server>,
}

impl<M: Message> SvFfiHost<M> {
    fn published(&self) -> Result<&plugin::Server, ProtocolError> {
        self.published.get().ok_or(ProtocolError::Unavailable)
    }

    /// `GetClientAddress(slot)`: the address of the client that sends from it.
    fn client_address(&self, slot: NetSlot) -> Result<Vec<u8>, ProtocolError> {
        self.plugin.get_client_address(self.published()?, u32::from(slot.raw()))
    }
}

impl<M: Message> QHost for SvFfiHost<M> {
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

impl<M: Message> ServerHost for SvFfiHost<M> {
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
    fn sleep(&self, ms: u32) {
        native::sleep(ms)
    }
    fn sim_mode(&self) -> bool {
        ee_base::plat_core::sim::SIM_MODE.get()
    }
    fn manager(&self) -> &dyn ManagerHost<Msg = M> {
        self
    }
    fn publish(&self, data_event: &native::Event) -> Result<(), ProtocolError> {
        let Some(NetworkGame { adapter }) = self.network else {
            // nobody joins a local game: its player's input does not come through a socket, and a server without
            // one cannot fail because another program has the game's port
            return self.published.set(plugin::Server::default()).map_err(|_| ProtocolError::Unavailable);
        };
        let server = self
            .plugin
            .publish(data_event, adapter)
            .inspect_err(|error| eprintln!("network: the game's server could not take its port: {error}"))?;
        // (the constructor publishes once)
        self.published.set(server).map_err(|_| ProtocolError::Unavailable)
    }
    fn allow_new_connections(&self, allow: bool) {
        if let Some(server) = self.published.get() {
            server.allow_new_connections(allow);
        }
    }
    fn server_send_to(&self, slot: NetSlot, data: &mut [u8]) -> Result<(), ProtocolError> {
        self.plugin.send_to(self.published()?, u32::from(slot.raw()), data)
    }
    fn server_receive_from(&self, buf: &mut [u8]) -> Result<(usize, u32), ProtocolError> {
        let n = 0x200.min(buf.len());
        self.plugin.receive_from(self.published()?, &mut buf[..n])
    }
    fn server_close(&self) {
        if let Some(server) = self.published.get() {
            let _ = self.plugin.close_server(server);
        }
    }
    fn msg_type(&self, m: &M) -> u8 {
        self.services.msg_type(m)
    }
    fn msg_set_sender(&self, m: &mut M, slot: Option<NetSlot>) {
        self.services.msg_set_sender(m, slot)
    }
    fn msg_set_receiver(&self, m: &mut M, slot: Option<NetSlot>) {
        self.services.msg_set_receiver(m, slot)
    }
    fn msg_from_client(&self, m: &mut M, slot: NetSlot) {
        self.services.msg_from_client(m, slot)
    }
    fn msg_flag(&self, m: &M, f: crate::net::server::MsgFlag) -> bool {
        self.services.msg_flag(m, f)
    }
    fn msg_slot(&self, m: &M) -> Option<NetSlot> {
        self.services.msg_slot(m)
    }
    fn msg_get(&self, m: &M, i: u32) -> u32 {
        self.services.msg_get(m, i)
    }
    fn msg_new(&self, message_type: u8, values: &[u32]) -> M {
        (self.q.io.make_fixed)(message_type, values)
    }
    fn msg_tick_response_input(&self, m: &M, i: u32) -> Option<M> {
        (self.q.io.player_input)(m, i)
    }
    fn msg_add_input(&self, tick: &mut M, input: &M) -> bool {
        self.services.msg_add_input(tick, input)
    }
    fn msg_set_s2aw_id(&self, m: &mut M, id: u32) {
        self.services.msg_set_s2aw_id(m, id)
    }
    fn msg_export_bytes(&self, m: &M) -> Vec<u8> {
        (self.q.io.export)(m)
    }
    fn boot_player(&self, slot: NetSlot, was_booted: bool, game_is_exiting: bool) {
        self.services.boot_player(slot, was_booted, game_is_exiting)
    }
    fn server_slot28(&self) -> bool {
        self.services.server_slot28()
    }
    fn test_physics_tick_hold(&self, pt: u32) -> Option<u32> {
        // 0: no hold
        self.services.test_physics_tick_hold(pt).filter(|&at| at != 0)
    }
    fn is_migrating(&self) -> bool {
        self.services.is_migrating()
    }
    fn before_removing_players(&self) {
        self.services.before_removing_players()
    }
    fn handle_reconnect_wait_timed_out(&self) {
        self.services.handle_reconnect_wait_timed_out()
    }
    fn player_send_to_slot(&self, player: u8) -> Option<NetSlot> {
        self.services.player_send_to_slot(player)
    }
    fn filter_player_input(&self, m: &M) -> bool {
        self.services.filter_player_input(m)
    }
    fn refuse_player_input(&self, m: &M) {
        self.services.refuse_player_input(m)
    }
    fn prepare_local_input(&self, m: &mut M) {
        self.services.prepare_local_input(m)
    }
    fn is_player_present(&self, player: u8) -> bool {
        self.services.is_player_present(player)
    }
    fn report_laggers(&self, slots: &[NetSlot], warning: bool) {
        self.services.report_laggers(slots, warning)
    }
    fn process_system_message(&self, m: &M) {
        self.services.process_system_message(m)
    }
}

/// The message manager's calls out: the protocol server's sends and resets here, the reference counts the queues', the rest the game's.
impl<M: Message> ManagerHost for SvFfiHost<M> {
    type Msg = M;

    fn msg_type(&self, m: &M) -> u8 {
        self.services.msg_type(m)
    }
    fn msg_is_response(&self, sent: &M, resp: &M) -> bool {
        self.services.msg_is_response(sent, resp)
    }
    fn msg_slot(&self, m: &M) -> Option<NetSlot> {
        self.services.msg_slot(m)
    }
    fn msg_send_to(&self, slot: NetSlot, m: &M) -> Result<(), ProtocolError> {
        let mut data = (self.q.io.export)(m);
        self.server_send_to(slot, &mut data)
    }
    fn msg_tick(&self, m: &M) -> u32 {
        self.services.msg_get(m, 0)
    }
    fn new_response(&self, kind: u8, m: &M) -> M {
        self.services.new_response(kind, m)
    }
    fn process_system_message(&self, m: &M) {
        self.services.process_system_message(m)
    }
    fn reset_client_connection(&self, slot: NetSlot) {
        if let Some(server) = self.published.get() {
            server.reset_client_connection(u32::from(slot.raw()));
        }
    }
}

/// A handle to the lock-step server (`NESynchronousServer`): shared by its copies. A freed server's calls do
/// nothing: its reads answer `None` and its operations [`NetError::Gone`].
#[derive(Clone)]
pub struct ServerHandle<M: Message>(Slot<Server<SvFfiHost<M>>>);

impl<M: Message> fmt::Debug for ServerHandle<M> {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(if self.live().is_some() { "ServerHandle(live)" } else { "ServerHandle(freed)" })
    }
}

/// The game's physics seams pass the server to its communications tick.
impl<M: Message> ee_base::seam::FakeArg for ServerHandle<M> {}

impl<M: Message> ServerHandle<M> {
    /// `NESynchronousServer`'s constructor as the game calls it.
    #[allow(clippy::too_many_arguments)]
    pub fn new_game(
        plugin: Arc<Plugin>,
        services: Box<dyn ServerServices<M>>,
        io: MessageIo<M>,
        comms: Arc<Comms>,
        max_players: u8,
        default_send_interval: u32,
        pts_per_ct: u8,
        max_pts_per_second: u32,
        min_pts_per_second: u32,
        cost_factor: f32,
        max_send_interval: u32,
        send_interval_increment: u32,
        send_interval_decrement: u32,
        current_communications_tick: u32,
        current_physics_tick: u32,
        network: Option<NetworkGame>,
    ) -> Self {
        let args = EeNetSvArgs {
            max_players,
            default_send_interval,
            pts_per_ct,
            max_pts_per_second,
            min_pts_per_second,
            cost_factor,
            max_send_interval,
            send_interval_increment,
            send_interval_decrement,
            current_communications_tick,
            current_physics_tick,
            network,
        };
        Self::new(plugin, services, io, &args, comms)
    }

    /// The constructor (published or not: `get(GameWasPublished)`), through its session's `plugin`
    /// ([`Protocol::begin_session`](crate::net::protocol::Protocol::begin_session)).
    pub fn new(
        plugin: Arc<Plugin>,
        services: Box<dyn ServerServices<M>>,
        io: MessageIo<M>,
        a: &EeNetSvArgs,
        comms: Arc<Comms>,
    ) -> Self {
        let h = SvFfiHost { services, q: QueueAdapter { io }, network: a.network, plugin, published: OnceLock::new() };
        let sa = ServerArgs {
            max_players: a.max_players,
            default_send_interval: a.default_send_interval,
            pts_per_ct: a.pts_per_ct,
            max_pts_per_second: a.max_pts_per_second,
            min_pts_per_second: a.min_pts_per_second,
            cost_factor: a.cost_factor,
            max_send_interval: a.max_send_interval,
            send_interval_increment: a.send_interval_increment,
            send_interval_decrement: a.send_interval_decrement,
            current_communications_tick: a.current_communications_tick,
            current_physics_tick: a.current_physics_tick,
        };
        let server = Server::new(h, comms, sa);
        Self(Slot::new(server))
    }

    #[cfg(test)]
    pub(crate) fn closed() -> Self {
        Self(Slot::closed())
    }

    fn live(&self) -> Option<Arc<Server<SvFfiHost<M>>>> {
        self.0.get()
    }

    /// An operation on the live server: [`NetError::Gone`] (nothing done) when there is none.
    fn op(&self, f: impl FnOnce(&Arc<Server<SvFfiHost<M>>>)) -> Result<(), NetError> {
        self.live().map(|srv| f(&srv)).ok_or(NetError::Gone)
    }

    /// Bind to this exact transport: a later server never receives local input meant for this one.
    pub fn downgrade(&self) -> Weak<Server<SvFfiHost<M>>> {
        self.live().as_ref().map(Arc::downgrade).unwrap_or_default()
    }

    /// The destructor's work, then the object freed.
    pub fn free(&self) {
        if let Some(server) = self.0.take() {
            server.release();
        }
    }

    pub fn start_threads(&self) -> Result<(), NetError> {
        self.op(|srv| srv.start_threads())
    }
    pub fn stop_threads(&self) -> Result<(), NetError> {
        self.op(|srv| srv.stop_threads())
    }
    pub fn current_communications_tick(&self) -> Option<u32> {
        self.live().map(|srv| srv.current_communications_tick())
    }
    pub fn set_current_communications_tick(&self, tick: u32) -> Result<(), NetError> {
        self.op(|srv| srv.set_current_communications_tick(tick))
    }
    /// How far the server has let the physics go.
    pub fn current_physics_tick(&self) -> Option<u32> {
        self.live().map(|srv| srv.current_physics_tick())
    }
    pub fn set_current_physics_tick(&self, tick: u32) -> Result<(), NetError> {
        self.op(|srv| srv.set_current_physics_tick(tick))
    }
    pub fn game_state(&self) -> Option<GameState> {
        self.live().map(|srv| srv.game_state())
    }
    pub fn set_game_state(&self, state: GameState) -> Result<(), NetError> {
        self.op(|srv| srv.set_game_state(state))
    }
    /// Whether the server has its ports.
    pub fn is_published(&self) -> Option<bool> {
        self.live().map(|srv| srv.is_published())
    }
    /// The number of the last tick's message: none before the first tick.
    pub fn last_ct_message_id(&self) -> Result<Option<u32>, NetError> {
        self.live().map(|srv| srv.last_ct_message_id()).ok_or(NetError::Gone)
    }
    /// The physics ticks of a communications tick.
    pub fn pts_per_ct(&self) -> Option<u8> {
        self.live().map(|srv| srv.pts_per_ct())
    }
    /// Whether the players are asked now and then if they are still there.
    pub fn set_ping(&self, on: bool) -> Result<(), NetError> {
        self.op(|srv| srv.set_ping(on))
    }
    /// `GetClientAddress(slot)`: `None` for a slot no client sends from.
    pub fn client_address(&self, slot: NetSlot) -> Option<Vec<u8>> {
        self.live()?.host.client_address(slot).ok()
    }
    pub fn set_event(&self, which: EeNetSvEvent) -> Result<(), NetError> {
        self.op(|srv| srv.set_event(which))
    }
    pub fn allow_new_players(&self, allow: bool) -> Result<(), NetError> {
        self.op(|srv| srv.allow_new_players(allow))
    }
    pub fn clear_send_to_slot_array(&self) -> Result<(), NetError> {
        self.op(|srv| srv.clear_send_to_slot_array())
    }
    pub fn set_send_to_slot_for_player(&self, player: u8, slot: NetSlot) -> Result<(), NetError> {
        self.op(|srv| srv.set_send_to_slot_for_player(player, slot))
    }
    pub fn send_to_slot_for_player(&self, player: u8) -> Option<NetSlot> {
        self.live().and_then(|srv| srv.send_to_slot_for_player(player))
    }
    pub fn set_send_interval(&self, interval: u32) -> Result<(), NetError> {
        self.op(|srv| srv.set_send_interval(interval))
    }
    pub fn start_waiting_for_reconnects(&self, time: u32) -> Result<(), NetError> {
        self.op(|srv| srv.start_waiting_for_reconnects(time))
    }
    /// Keep this transport and the tick guard alive until the edit returns.
    pub fn with_communications_tick<R>(&self, apply: impl FnOnce() -> R) -> Option<R> {
        Some(self.live()?.with_communications_tick(apply))
    }
    /// Keep the original server's lock through callbacks that may change the active session.
    pub fn lock_send_communications_tick(&self) -> Option<super::server::TickGuard> {
        Some(self.live()?.lock_send_communications_tick())
    }
    pub fn sim_communications_tick(&self) -> Result<(), NetError> {
        self.op(|srv| srv.sim_communications_tick())
    }
    /// `BroadcastMessage`: the first failed send's status as [`NetError::Protocol`].
    pub fn broadcast_message(&self, msg: &M) -> Result<(), NetError> {
        Ok(self.live().ok_or(NetError::Gone)?.broadcast_message(msg)?)
    }
    pub fn message_manager_current_number(&self) -> Option<u32> {
        self.live().map(|srv| srv.mm().current_number())
    }
    pub fn set_message_manager_lowest_cts(&self, ct: u32) -> Result<(), NetError> {
        self.op(|srv| srv.mm().set_lowest_cts(ct))
    }
    pub fn log_checksum_response(&self, tick: u32, checksum: u32, slot: NetSlot) -> Result<(), NetError> {
        self.op(|srv| srv.log_checksum_response(tick, checksum, slot))
    }
    pub fn log_response(&self, msg: &M) -> Result<(), NetError> {
        self.op(|srv| srv.log_response(msg))
    }
    pub fn pause_game(&self, pause: bool) -> Result<(), NetError> {
        self.op(|srv| srv.pause_game(pause))
    }
    /// `ProcessLocalUserInput`: the input queued, or dropped when it may not be sent now.
    pub fn process_local_user_input(&self, msg: M, receiver: Option<NetSlot>) -> Result<(), NetError> {
        self.op(|srv| srv.process_local_user_input(msg, receiver))
    }
    pub fn register_slot(&self, slot: NetSlot) -> Result<(), NetError> {
        self.op(|srv| srv.register_slot(slot))
    }
    pub fn unregister_slot(&self, slot: NetSlot) -> Result<(), NetError> {
        self.op(|srv| srv.unregister_slot(slot))
    }
    pub fn remove_player_from_game_in_progress(
        &self,
        slot: NetSlot,
        was_booted: bool,
        is_oos: bool,
        game_is_exiting: bool,
    ) -> Result<(), NetError> {
        self.op(|srv| srv.remove_player_from_game_in_progress(slot, was_booted, is_oos, game_is_exiting))
    }
    /// `SendTo` one client: the message's number.
    pub fn send_message_to(&self, slot: NetSlot, msg: &M, guaranteed: bool) -> Result<u32, NetError> {
        self.live().ok_or(NetError::Gone)?.send_message_to(slot, msg, guaranteed)
    }
    /// `Send` to all: a guaranteed message's number.
    pub fn send_message_to_all(&self, msg: &M, guaranteed: bool) -> Result<Option<u32>, NetError> {
        Ok(self.live().ok_or(NetError::Gone)?.send_message_to_all(msg, guaranteed))
    }
    /// `SendToAllAndWait`: queued for the next tick.
    pub fn send_to_all_and_wait(&self, msg: M, timeout: u32, retries: u32) -> Result<(), NetError> {
        self.op(|srv| srv.send_to_all_and_wait(msg, timeout, retries))
    }
    pub fn tune_server(&self) -> Option<bool> {
        self.live().map(|srv| srv.tune_server())
    }
    pub fn queue_lengths(&self) -> Option<(u32, u32)> {
        self.live().map(|srv| {
            let (i, w) = srv.queue_lengths();
            (i as u32, w as u32)
        })
    }
}

#[cfg(test)]
pub(crate) mod tests {
    use super::*;
    use crate::msgid::{
        MSG_CLIENT_CONNECTION_REQUEST, MSG_CLIENT_CONNECTION_REQUEST_RESPONSE, MSG_CLIENT_RECONNECTION_REQUEST,
        MSG_COMMUNICATIONS_TICK_RESPONSE,
    };
    use crate::net::client::{ConnectionState, CONNECTION_ACCEPTED};
    use crate::net::ffi::tests::io;
    use crate::net::ffi_client::{ClientHandle, ClientServices, EeNetClMsgFlag as ClientFlag};
    use crate::net::protocol::tests::unused_plugin;
    use crate::net::server::MsgFlag;
    use std::sync::atomic::{AtomicBool, AtomicUsize, Ordering::SeqCst};
    use std::sync::Mutex;

    /// One typed call the server or its message manager made on the game.
    #[derive(Clone, Debug, PartialEq, Eq)]
    enum Call {
        Type(usize),
        SetSender(usize, Option<NetSlot>),
        SetReceiver(usize, Option<NetSlot>),
        FromClient(usize, NetSlot),
        Flag(usize, MsgFlag),
        Slot(usize),
        Get(usize, u32),
        AddInput(usize, usize),
        SetS2awId(usize, u32),
        IsResponse(usize, usize),
        NewResponse(u8, usize),
        Boot(NetSlot, bool, bool),
        Slot28,
        Hold(u32),
        Migrating,
        BeforeRemoving,
        ReconnectTimedOut,
        SendToSlot(u8),
        Filter(usize),
        Refuse(usize),
        Prepare(usize),
        Present(u8),
        Laggers(Vec<NetSlot>, bool),
        System(usize),
    }

    /// Logs every call in order; each answer is derived from the call so a wrong forward shows.
    /// While the flag is set, the next call panics (and clears it).
    #[derive(Default)]
    struct Log(Mutex<Vec<Call>>, AtomicBool);

    impl Log {
        fn push(&self, call: Call) {
            self.0.lock().unwrap().push(call);
            assert!(!self.1.swap(false, SeqCst), "this call dies");
        }
    }

    impl ServerServices<usize> for Arc<Log> {
        fn msg_type(&self, m: &usize) -> u8 {
            self.push(Call::Type(*m));
            *m as u8 + 1
        }
        fn msg_from_client(&self, m: &mut usize, slot: NetSlot) {
            self.push(Call::FromClient(*m, slot));
        }
        fn msg_set_sender(&self, m: &mut usize, slot: Option<NetSlot>) {
            self.push(Call::SetSender(*m, slot));
        }
        fn msg_set_receiver(&self, m: &mut usize, slot: Option<NetSlot>) {
            self.push(Call::SetReceiver(*m, slot));
        }
        fn msg_flag(&self, m: &usize, flag: MsgFlag) -> bool {
            self.push(Call::Flag(*m, flag));
            flag == MsgFlag::IsAvailableToSend
        }
        fn msg_slot(&self, m: &usize) -> Option<NetSlot> {
            self.push(Call::Slot(*m));
            Some(NetSlot::Client(*m as u8 + 2))
        }
        fn msg_get(&self, m: &usize, i: u32) -> u32 {
            self.push(Call::Get(*m, i));
            *m as u32 * 100 + i
        }
        fn msg_add_input(&self, tick: &mut usize, input: &usize) -> bool {
            self.push(Call::AddInput(*tick, *input));
            *input == 9
        }
        fn msg_set_s2aw_id(&self, m: &mut usize, id: u32) {
            self.push(Call::SetS2awId(*m, id));
        }
        fn msg_is_response(&self, sent: &usize, resp: &usize) -> bool {
            self.push(Call::IsResponse(*sent, *resp));
            sent + 1 == *resp
        }
        fn new_response(&self, kind: u8, sent: &usize) -> usize {
            self.push(Call::NewResponse(kind, *sent));
            sent + 1000
        }
        fn boot_player(&self, slot: NetSlot, was_booted: bool, game_is_exiting: bool) {
            self.push(Call::Boot(slot, was_booted, game_is_exiting));
        }
        fn server_slot28(&self) -> bool {
            self.push(Call::Slot28);
            true
        }
        fn test_physics_tick_hold(&self, pt: u32) -> Option<u32> {
            self.push(Call::Hold(pt));
            (pt != 1).then_some(pt / 2)
        }
        fn is_migrating(&self) -> bool {
            self.push(Call::Migrating);
            false
        }
        fn before_removing_players(&self) {
            self.push(Call::BeforeRemoving);
        }
        fn handle_reconnect_wait_timed_out(&self) {
            self.push(Call::ReconnectTimedOut);
        }
        fn player_send_to_slot(&self, player: u8) -> Option<NetSlot> {
            self.push(Call::SendToSlot(player));
            Some(NetSlot::Client(player + 10))
        }
        fn refuse_player_input(&self, m: &usize) {
            self.push(Call::Refuse(*m));
        }
        fn filter_player_input(&self, m: &usize) -> bool {
            self.push(Call::Filter(*m));
            m.is_multiple_of(2)
        }
        fn prepare_local_input(&self, m: &mut usize) {
            self.push(Call::Prepare(*m));
        }
        fn is_player_present(&self, player: u8) -> bool {
            self.push(Call::Present(player));
            player < 8
        }
        fn report_laggers(&self, slots: &[NetSlot], warning: bool) {
            self.push(Call::Laggers(slots.to_vec(), warning));
        }
        fn process_system_message(&self, m: &usize) {
            self.push(Call::System(*m));
        }
    }

    fn host() -> (SvFfiHost<usize>, Arc<Log>) {
        let log = Arc::new(Log::default());
        let h = SvFfiHost {
            services: Box::new(log.clone()),
            q: QueueAdapter { io: io() },
            network: None,
            plugin: unused_plugin(),
            published: OnceLock::new(),
        };
        (h, log)
    }

    fn server_on(plugin: &Arc<Plugin>, network: Option<NetworkGame>, services: Arc<Log>) -> ServerHandle<usize> {
        server_with(plugin, network, Box::new(services), io())
    }

    fn server_with(
        plugin: &Arc<Plugin>,
        network: Option<NetworkGame>,
        services: Box<dyn ServerServices<usize>>,
        messages: MessageIo<usize>,
    ) -> ServerHandle<usize> {
        let args = EeNetSvArgs {
            max_players: 16,
            default_send_interval: 0x15e,
            pts_per_ct: 8,
            max_pts_per_second: 40,
            min_pts_per_second: 10,
            cost_factor: 0.3,
            max_send_interval: 1000,
            send_interval_increment: 50,
            send_interval_decrement: 25,
            current_communications_tick: 0,
            current_physics_tick: 0,
            network,
        };
        ServerHandle::new(plugin.clone(), services, messages, &args, Arc::new(Comms::new(0)))
    }

    #[test]
    fn a_local_game_starts_while_another_program_has_the_games_port() {
        let taken = std::net::UdpSocket::bind("0.0.0.0:0").unwrap();
        let offset = i32::from(taken.local_addr().unwrap().port()) - 33334;
        let runtime = crate::runtime::NetRuntime::new().unwrap();
        let sockets = crate::net::tokio_host::TokioHost::with_port_offset(runtime.net_handle(), offset);
        let plugin: Arc<Plugin> = Arc::new(plugin::Tcp::new(Box::new(sockets)));

        let network = server_on(&plugin, Some(NetworkGame { adapter: 0 }), Arc::default());
        assert_eq!(network.is_published(), Some(false), "the port is taken");
        network.free();

        let local = server_on(&plugin, None, Arc::default());
        assert_eq!(local.is_published(), Some(true));
        assert_eq!(local.start_threads(), Ok(()));
        assert_eq!(local.stop_threads(), Ok(()));
        local.free();
    }

    /// The stop waited for the thread's last word, which one that panicked never gave.
    #[test]
    fn a_server_stops_although_one_of_its_threads_died() {
        let log = Arc::new(Log::default());
        let server = server_on(&unused_plugin(), None, log.clone());
        assert_eq!(server.start_threads(), Ok(()));
        log.1.store(true, SeqCst);
        server.set_event(EeNetSvEvent::StartGame).unwrap();
        let patience = std::time::Instant::now() + std::time::Duration::from_secs(20);
        while log.1.load(SeqCst) {
            assert!(std::time::Instant::now() < patience, "a tick of the running game asks the game");
            std::thread::sleep(std::time::Duration::from_millis(5));
        }
        assert_eq!(server.stop_threads(), Ok(()));
        server.free();
    }

    /// The new host of a game may leave while it still waits for the other players to come back.
    #[test]
    fn a_server_stops_while_it_waits_for_players_to_come_back() {
        let server = server_on(&unused_plugin(), None, Arc::default());
        assert_eq!(server.start_threads(), Ok(()));
        assert_eq!(server.start_waiting_for_reconnects(1), Ok(()));
        // the main thread takes this event after the one before: once the time is 0, it waits for the players
        server.set_event(EeNetSvEvent::ResumeMigratedGame).unwrap();
        let patience = std::time::Instant::now() + std::time::Duration::from_secs(20);
        while server.live().unwrap().reconnects_awaited() != 0 {
            assert!(std::time::Instant::now() < patience, "the main thread did not begin to wait");
            std::thread::sleep(std::time::Duration::from_millis(5));
        }
        let (stopped, stop) = std::sync::mpsc::channel();
        std::thread::spawn(move || {
            assert_eq!(server.stop_threads(), Ok(()));
            server.free();
            stopped.send(()).unwrap();
        });
        stop.recv_timeout(std::time::Duration::from_secs(20)).expect("the server does not stop");
    }

    /// A message as a number: its type, the sender its bytes name, and the message inside it, as two more bytes.
    #[derive(Default)]
    struct Received {
        senders: Mutex<std::collections::HashMap<usize, Option<NetSlot>>>,
        /// What came to the game: the type and the sender of each.
        inputs: Mutex<Vec<(u8, Option<NetSlot>)>>,
        /// What the server did not take, the same.
        refused: Mutex<Vec<(u8, Option<NetSlot>)>>,
        /// Whether the game lets an input into a tick, and the types of those that went.
        takes: std::sync::atomic::AtomicBool,
        sent: Mutex<Vec<u8>>,
        /// The requests to join that the game answers: the sender of each.
        requests: Mutex<Vec<Option<NetSlot>>>,
        /// The server that sends the answers (none are sent without it).
        answers: OnceLock<ServerHandle<usize>>,
    }

    impl ServerServices<usize> for Arc<Received> {
        fn msg_type(&self, m: &usize) -> u8 {
            *m as u8
        }
        fn msg_set_sender(&self, m: &mut usize, slot: Option<NetSlot>) {
            self.senders.lock().unwrap().insert(*m, slot);
        }
        fn msg_set_receiver(&self, _: &mut usize, _: Option<NetSlot>) {}
        fn msg_from_client(&self, m: &mut usize, slot: NetSlot) {
            self.senders.lock().unwrap().insert(*m, Some(slot));
        }
        fn msg_flag(&self, _: &usize, _: MsgFlag) -> bool {
            true
        }
        fn msg_slot(&self, m: &usize) -> Option<NetSlot> {
            self.senders.lock().unwrap().get(m).copied().unwrap_or(NetSlot::from_wire((m >> 8) as u8))
        }
        fn msg_get(&self, m: &usize, i: u32) -> u32 {
            u32::from(i == 3 && m >> 16 != 0)
        }
        fn msg_add_input(&self, _: &mut usize, input: &usize) -> bool {
            self.sent.lock().unwrap().push(*input as u8);
            true
        }
        fn msg_set_s2aw_id(&self, _: &mut usize, _: u32) {}
        fn msg_is_response(&self, _: &usize, _: &usize) -> bool {
            false
        }
        fn new_response(&self, _: u8, _: &usize) -> usize {
            0
        }
        fn boot_player(&self, _: NetSlot, _: bool, _: bool) {}
        fn server_slot28(&self) -> bool {
            false
        }
        fn test_physics_tick_hold(&self, _: u32) -> Option<u32> {
            None
        }
        fn is_migrating(&self) -> bool {
            false
        }
        fn before_removing_players(&self) {}
        fn handle_reconnect_wait_timed_out(&self) {}
        fn player_send_to_slot(&self, _: u8) -> Option<NetSlot> {
            None
        }
        fn filter_player_input(&self, m: &usize) -> bool {
            self.inputs.lock().unwrap().push((self.msg_type(m), self.msg_slot(m)));
            self.takes.load(SeqCst)
        }
        fn refuse_player_input(&self, m: &usize) {
            self.refused.lock().unwrap().push((self.msg_type(m), self.msg_slot(m)));
        }
        fn prepare_local_input(&self, _: &mut usize) {}
        fn is_player_present(&self, _: u8) -> bool {
            false
        }
        fn report_laggers(&self, _: &[NetSlot], _: bool) {}
        fn process_system_message(&self, m: &usize) {
            if self.msg_type(m) == MSG_CLIENT_CONNECTION_REQUEST {
                let slot = self.msg_slot(m);
                self.requests.lock().unwrap().push(slot);
                if let Some(server) = self.answers.get() {
                    server
                        .send_message_to(slot.unwrap(), &MSG_CLIENT_CONNECTION_REQUEST_RESPONSE.into(), true)
                        .unwrap();
                }
            }
        }
    }

    const ORDER: u8 = 0x4d;
    /// The first machine that connected, and the second.
    const FIRST: Option<NetSlot> = Some(NetSlot::Client(0));
    const SECOND: Option<NetSlot> = Some(NetSlot::Client(1));

    /// A server on a free port of this machine, and what came to its game.
    struct Hosted {
        server: ServerHandle<usize>,
        received: Arc<Received>,
        port: u16,
        runtime: crate::runtime::NetRuntime,
    }

    pub(crate) fn sockets(runtime: &crate::runtime::NetRuntime, port: u16) -> Arc<Plugin> {
        let offset = i32::from(port) - 33334;
        let sockets = crate::net::tokio_host::TokioHost::with_port_offset(runtime.net_handle(), offset);
        Arc::new(plugin::Tcp::new(Box::new(sockets)))
    }

    impl Hosted {
        fn new() -> Self {
            Self::with(io())
        }

        fn with(messages: MessageIo<usize>) -> Self {
            let runtime = crate::runtime::NetRuntime::new().unwrap();
            let port = std::net::UdpSocket::bind("0.0.0.0:0").unwrap().local_addr().unwrap().port();
            let received = Arc::new(Received::default());
            let messages = MessageIo {
                import: Box::new(|bytes| {
                    let mut inside = [0; 2];
                    inside[..bytes.len() - 4].copy_from_slice(&bytes[4..]);
                    Some(usize::from_le_bytes([bytes[1], bytes[3], inside[0], inside[1], 0, 0, 0, 0]))
                }),
                // (a number of its own: the same bytes can come alone as well)
                player_input: |m, _| Some(m >> 16 | 1 << 40),
                ..messages
            };
            let network = Some(NetworkGame { adapter: 0 });
            let services = Box::new(received.clone());
            let server = server_with(&sockets(&runtime, port), network, services, messages);
            assert_eq!(server.is_published(), Some(true));
            assert_eq!(server.start_threads(), Ok(()));
            Self { server, received, port, runtime }
        }

        /// A machine that sends packets to the server.
        fn client(&self) -> impl Fn(&[u8]) {
            let client = sockets(&self.runtime, self.port);
            client.get_status(); // (the cipher's key)
            let event = Arc::new(ee_base::ts::Event::new(false));
            let connection = client.connect(b"127.0.0.1", &event, 0).unwrap();
            move |bytes| client.send(&connection, &mut bytes.to_vec()).unwrap()
        }

        /// The types and the senders that the game got, and those the server refused, once both are that many.
        fn wait(&self, inputs: usize, refused: usize) -> [Vec<(u8, Option<NetSlot>)>; 2] {
            let patience = std::time::Instant::now() + std::time::Duration::from_secs(20);
            loop {
                let got = [&self.received.inputs, &self.received.refused].map(|list| list.lock().unwrap().clone());
                if got[0].len() >= inputs && got[1].len() >= refused {
                    return got;
                }
                assert!(std::time::Instant::now() < patience, "{got:?}");
                std::thread::sleep(std::time::Duration::from_millis(5));
            }
        }

        fn stop(self) {
            assert_eq!(self.server.stop_threads(), Ok(()));
            self.server.free();
        }
    }

    /// The sender of a client's message is its connection, whatever its bytes say: as a packet of its own and inside
    /// the answer to a tick.
    #[test]
    fn a_client_sends_only_as_itself() {
        let hosted = Hosted::new();
        let send = hosted.client();
        send(&[0, MSG_CLIENT_CONNECTION_REQUEST, 0xff, 0xff]);
        // the host's number, two other players' and, as the game's own client writes it, the connection's
        for sender in [0xfe, 1, 5, 0] {
            send(&[0, ORDER, 0xff, sender]);
            send(&[0, MSG_COMMUNICATIONS_TICK_RESPONSE, 0xff, 0, ORDER, sender]);
        }
        let [inputs, refused] = hosted.wait(8, 0);
        assert_eq!(inputs, [(ORDER, FIRST); 8], "every order came, as the connection's own");
        assert!(refused.is_empty());
        hosted.stop();
    }

    /// A connection without a seat sends nothing to the game: one that never asked for a seat, and one whose player
    /// was removed. A player who comes back to the game's new host has a seat again.
    #[test]
    fn only_a_seated_client_sends() {
        let hosted = Hosted::new();
        let send = hosted.client();
        let order = || {
            send(&[0, ORDER, 0xff, 0]);
            send(&[0, MSG_COMMUNICATIONS_TICK_RESPONSE, 0xff, 0, ORDER, 0]);
        };
        // nobody is expected back yet: the connection has a number, but no seat
        send(&[0, MSG_CLIENT_RECONNECTION_REQUEST, 0xff, 0xff]);
        order();
        let unseated = [(ORDER, FIRST), (MSG_COMMUNICATIONS_TICK_RESPONSE, FIRST)];
        assert_eq!(hosted.wait(0, 2), [vec![], unseated.to_vec()]);

        assert_eq!(hosted.server.start_waiting_for_reconnects(1), Ok(()));
        send(&[0, MSG_CLIENT_RECONNECTION_REQUEST, 0xff, 0xff]);
        order();
        assert_eq!(hosted.wait(2, 2), [vec![(ORDER, FIRST); 2], unseated.to_vec()]);

        // another player joins, and is removed again: the address is a stranger's then
        let second = hosted.client();
        second(&[0, MSG_CLIENT_CONNECTION_REQUEST, 0xff, 0xff]);
        second(&[0, ORDER, 0xff, 1]);
        assert_eq!(hosted.wait(3, 2)[0][2], (ORDER, SECOND));
        assert_eq!(hosted.server.unregister_slot(NetSlot::Client(1)), Ok(()));
        second(&[0, ORDER, 0xff, 1]);
        order();
        assert_eq!(hosted.wait(5, 2)[0][3..], [(ORDER, FIRST); 2]);
        // the game goes on: a server that still waits for players to come back does not stop
        assert_eq!(hosted.server.set_event(EeNetSvEvent::StartGame), Ok(()));
        hosted.stop();
    }

    /// A saved game's waiting orders go out as the server's own, whatever slot they had when it was saved.
    #[test]
    fn restored_orders_carry_the_servers_slot() {
        let received = Arc::new(Received::default());
        let messages = MessageIo { make_fixed: |kind, _| usize::from(kind), ..io() };
        let server = server_with(&unused_plugin(), None, Box::new(received.clone()), messages);
        let saved_by = |slot: usize| slot << 8 | usize::from(ORDER);
        server.live().unwrap().restore_local_inputs(vec![saved_by(3), saved_by(0xff)]);
        assert_eq!(server.start_threads(), Ok(()));
        assert_eq!(server.set_event(EeNetSvEvent::StartGame), Ok(()));
        let patience = std::time::Instant::now() + std::time::Duration::from_secs(20);
        let orders =
            || received.inputs.lock().unwrap().iter().filter(|input| input.0 == ORDER).copied().collect::<Vec<_>>();
        while orders().len() < 2 {
            assert!(std::time::Instant::now() < patience, "the first tick of the game takes them");
            std::thread::sleep(std::time::Duration::from_millis(5));
        }
        assert_eq!(server.stop_threads(), Ok(()));
        assert_eq!(orders(), [(ORDER, Some(NetSlot::Host)); 2]);
        server.free();
    }

    const LARGE: u8 = 0x96;

    /// Messages with their sizes: [`LARGE`] is longer than a tick can be.
    fn sized() -> MessageIo<usize> {
        let export_size = |m: &usize| if *m as u8 == LARGE { 0x300 } else { 20 };
        MessageIo { make_fixed: |kind, _| usize::from(kind), export_size, ..io() }
    }

    /// The same for an order that another machine sent, as a packet of its own or inside its answer to a tick.
    #[test]
    fn a_players_order_too_large_for_a_tick_is_refused() {
        let hosted = Hosted::with(sized());
        hosted.received.takes.store(true, SeqCst);
        let send = hosted.client();
        send(&[0, MSG_CLIENT_CONNECTION_REQUEST, 0xff, 0xff]);
        send(&[0, LARGE, 0xff, 0]);
        send(&[0, MSG_COMMUNICATIONS_TICK_RESPONSE, 0xff, 0, LARGE, 0]);
        send(&[0, ORDER, 0xff, 0]);
        hosted.wait(3, 0);
        assert_eq!(hosted.server.sim_communications_tick(), Ok(()));
        let [_, refused] = hosted.wait(3, 2);
        assert_eq!(refused, [(LARGE, FIRST); 2]);
        let patience = std::time::Instant::now() + std::time::Duration::from_secs(20);
        while hosted.received.sent.lock().unwrap().is_empty() {
            assert!(std::time::Instant::now() < patience, "the order behind the large ones never went");
            std::thread::sleep(std::time::Duration::from_millis(5));
        }
        assert_eq!(*hosted.received.sent.lock().unwrap(), [ORDER]);
        hosted.stop();
    }

    /// An order that no tick can carry stayed first in the queue: the game took no order after it.
    #[test]
    fn an_order_too_large_for_a_tick_holds_up_no_other() {
        let received = Arc::new(Received::default());
        received.takes.store(true, SeqCst);
        let server = server_with(&unused_plugin(), None, Box::new(received.clone()), sized());
        for order in [ORDER, LARGE, ORDER + 1] {
            assert_eq!(server.process_local_user_input(order.into(), None), Ok(()));
        }
        assert_eq!(server.start_threads(), Ok(()));
        assert_eq!(server.set_event(EeNetSvEvent::StartGame), Ok(()));
        let patience = std::time::Instant::now() + std::time::Duration::from_secs(20);
        while received.sent.lock().unwrap().len() < 2 {
            assert!(std::time::Instant::now() < patience, "the order behind the large one never went");
            std::thread::sleep(std::time::Duration::from_millis(5));
        }
        assert_eq!(server.stop_threads(), Ok(()));
        assert_eq!(*received.sent.lock().unwrap(), [ORDER, ORDER + 1]);
        assert_eq!(*received.refused.lock().unwrap(), [(LARGE, Some(NetSlot::Host))]);
        server.free();
    }

    /// A client asks again while no answer comes, and the first one can be lost.
    #[test]
    fn a_second_request_to_join_is_answered_too() {
        let hosted = Hosted::new();
        let send = hosted.client();
        let requests = |inputs| {
            send(&[0, ORDER, 0xff, 0]);
            hosted.wait(inputs, 0);
            hosted.received.requests.lock().unwrap().clone()
        };
        send(&[0, MSG_CLIENT_CONNECTION_REQUEST, 0xff, 0xff]);
        assert_eq!(requests(1), [FIRST]);
        send(&[0, MSG_CLIENT_CONNECTION_REQUEST, 0xff, 0xff]);
        assert_eq!(requests(2), [FIRST; 2]);
        // the game did not take the first one: the connection starts again, with the next number
        assert_eq!(hosted.server.unregister_slot(NetSlot::Client(0)), Ok(()));
        send(&[0, MSG_CLIENT_CONNECTION_REQUEST, 0xff, 0xff]);
        assert_eq!(requests(3), [FIRST, FIRST, SECOND]);
        hosted.stop();
    }

    /// A message of a joining player: its type. The answers that nobody took are counted.
    struct Letter {
        kind: u8,
        lost: Arc<AtomicUsize>,
    }

    impl Drop for Letter {
        fn drop(&mut self) {
            if self.kind == MSG_CLIENT_CONNECTION_REQUEST_RESPONSE {
                self.lost.fetch_add(1, SeqCst);
            }
        }
    }

    /// A joining player's game: how its connection is doing, and the messages it got.
    #[derive(Default)]
    struct Joiner {
        state: Mutex<Option<ConnectionState>>,
        taken: Mutex<Vec<Arc<Letter>>>,
    }

    impl ClientServices<Arc<Letter>> for Arc<Joiner> {
        fn msg_type(&self, m: &Arc<Letter>) -> u8 {
            m.kind
        }
        fn msg_flag(&self, _: &Arc<Letter>, _: ClientFlag) -> bool {
            true
        }
        fn msg_set_sender(&self, _: &mut Arc<Letter>, _: Option<NetSlot>) {}
        fn msg_set_receiver(&self, _: &mut Arc<Letter>, _: Option<NetSlot>) {}
        fn msg_get(&self, _: &Arc<Letter>, i: u32) -> usize {
            // (the first member is the answer's result)
            usize::from(i == 0) * CONNECTION_ACCEPTED as usize
        }
        fn msg_add_input(&self, _: &mut Arc<Letter>, _: &Arc<Letter>) -> bool {
            false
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
        fn set_connection_state(&self, state: ConnectionState) {
            *self.state.lock().unwrap() = Some(state);
        }
        fn handle_message(&self, m: &Arc<Letter>) {
            self.taken.lock().unwrap().push(m.clone());
        }
        fn handle_user_input(&self, _: &mut Arc<Letter>) {}
        fn refuse_user_input(&self, _: &Arc<Letter>) {}
        fn handle_connection_lost(&self) {}
        fn handle_start_game(&self, _: u32) -> u32 {
            0
        }
        fn handle_stop_game(&self) {}
        fn handle_connection_timeout_warning(&self, _: u32) {}
    }

    /// A client joins a server over the sockets of this machine, and its first `lost` answers do not arrive.
    fn join_with_lost_answers(lost: usize) {
        let hosted = Hosted::new();
        assert!(hosted.received.answers.set(hosted.server.clone()).is_ok());
        let joiner = Arc::new(Joiner::default());
        let lost_answers = Arc::new(AtomicUsize::new(0));
        let count = lost_answers.clone();
        let letter = move |kind| Arc::new(Letter { kind, lost: count.clone() });
        let request = letter(MSG_CLIENT_CONNECTION_REQUEST);
        let loses = Arc::new(AtomicBool::new(lost > 0));
        let losing = loses.clone();
        let messages = MessageIo {
            export: |m: &Arc<Letter>| vec![0, m.kind, 0xff, 0xff],
            export_size: |_| 4,
            // (the test server makes all its own messages 0: its keep-alives are no messages here)
            import: Box::new(move |bytes| {
                let message = (bytes[1] != 0).then(|| letter(bytes[1]));
                message.filter(|_| !losing.load(SeqCst))
            }),
            make_fixed: |_, _| panic!("the joining player makes no message"),
            wait_id: |_| None,
            player_input: |_, _| None,
        };
        let plugin = sockets(&hosted.runtime, hosted.port);
        plugin.get_status(); // (the cipher's key)
        let services = Box::new(joiner.clone());
        let client = ClientHandle::new(plugin, services, messages, Arc::new(Comms::new(0)));
        let state = || *joiner.state.lock().unwrap();
        assert_eq!(client.start_threads(), Ok(()));
        assert_eq!(client.connect(b"127.0.0.1"), Ok(()));
        assert_eq!(client.set_max_num_connection_trys(3), Ok(()));
        assert_eq!(client.send_start_connect_message(request.clone()), Ok(()));
        assert_eq!(client.process_user_input(request, None, false), Ok(()));
        // it asks again after 10 seconds, then every 5, and says when it gives up
        let patience = std::time::Instant::now() + std::time::Duration::from_secs(60);
        while state() == Some(ConnectionState::Connecting) {
            assert!(std::time::Instant::now() < patience);
            if lost_answers.load(SeqCst) >= lost {
                loses.store(false, SeqCst);
            }
            std::thread::sleep(std::time::Duration::from_millis(5));
        }
        let requests = hosted.received.requests.lock().unwrap().clone();
        assert_eq!((state(), lost_answers.load(SeqCst)), (Some(ConnectionState::Connected), lost), "{requests:?}");
        assert_eq!(requests, vec![FIRST; lost + 1], "each request was answered, on the connection's one seat");
        assert_eq!(client.stop_threads(), Ok(()));
        assert_eq!(client.disconnect(), Ok(()));
        client.free();
        hosted.stop();
    }

    #[test]
    fn a_client_joins_although_its_first_answers_are_lost() {
        std::thread::scope(|scope| {
            for lost in 0..3 {
                scope.spawn(move || join_with_lost_answers(lost));
            }
        });
    }

    /// Every call on a freed server's handle: reads `None`, operations [`NetError::Gone`], nothing done.
    fn assert_gone(gone: ServerHandle<usize>) {
        assert!(gone.with_communications_tick(|| panic!("retired server ran a world edit")).is_none());
        assert_eq!(gone.is_published(), None);
        assert_eq!(gone.set_ping(true), Err(NetError::Gone));
        assert_eq!(gone.client_address(NetSlot::Host), None);
        assert_eq!(gone.send_to_slot_for_player(1), None);
        assert_eq!(gone.message_manager_current_number(), None);
        assert_eq!(gone.queue_lengths(), None);
        assert_eq!(gone.tune_server(), None);
        assert_eq!(gone.process_local_user_input(5, None), Err(NetError::Gone));
        assert_eq!(gone.broadcast_message(&5), Err(NetError::Gone));
        assert_eq!(gone.send_message_to(NetSlot::Host, &5, true), Err(NetError::Gone));
        assert_eq!(gone.send_message_to_all(&5, true), Err(NetError::Gone));
        assert_eq!(gone.send_to_all_and_wait(5, 1, 1), Err(NetError::Gone));
        assert!(gone.downgrade().upgrade().is_none());
        assert_eq!(gone.pause_game(true), Err(NetError::Gone));
        assert_eq!(gone.start_threads(), Err(NetError::Gone));
        assert_eq!(gone.register_slot(NetSlot::Host), Err(NetError::Gone));
        assert_eq!(gone.log_response(&5), Err(NetError::Gone));
        assert_eq!(gone.sim_communications_tick(), Err(NetError::Gone));
        gone.free();
    }

    #[test]
    fn a_freed_server_is_gone() {
        assert_gone(ServerHandle::closed());
    }

    /// The server's calls on the game reach it once each, in order, with their arguments, and their answers come
    /// back unchanged; a hold at tick 0 is no hold.
    #[test]
    fn server_calls_keep_their_order_arguments_and_answers() {
        let (h, log) = host();
        assert_eq!(ServerHost::msg_type(&h, &4), 5);
        h.msg_set_sender(&mut 4, Some(NetSlot::Client(3)));
        h.msg_set_receiver(&mut 4, Some(NetSlot::Host));
        h.msg_from_client(&mut 4, NetSlot::Client(2));
        assert!(!h.msg_flag(&4, MsgFlag::CanSendWhilePaused));
        assert!(h.msg_flag(&4, MsgFlag::IsAvailableToSend));
        assert_eq!(ServerHost::msg_slot(&h, &4), Some(NetSlot::Client(6)));
        assert_eq!(h.msg_get(&4, 3), 403);
        assert!(h.msg_add_input(&mut 4, &9));
        assert!(!h.msg_add_input(&mut 4, &8));
        h.msg_set_s2aw_id(&mut 4, 77);
        h.boot_player(NetSlot::Client(2), true, false);
        assert!(h.server_slot28());
        assert_eq!(h.test_physics_tick_hold(40), Some(20));
        assert_eq!(h.test_physics_tick_hold(1), None);
        assert_eq!(h.test_physics_tick_hold(0), None);
        assert!(!h.is_migrating());
        h.before_removing_players();
        h.handle_reconnect_wait_timed_out();
        assert_eq!(h.player_send_to_slot(3), Some(NetSlot::Client(13)));
        assert!(h.filter_player_input(&6));
        h.refuse_player_input(&7);
        h.prepare_local_input(&mut 6);
        assert!(!h.is_player_present(9));
        h.report_laggers(&[NetSlot::Client(1), NetSlot::Client(4)], true);
        ServerHost::process_system_message(&h, &5);
        use Call::*;
        assert_eq!(
            *log.0.lock().unwrap(),
            [
                Type(4),
                SetSender(4, Some(NetSlot::Client(3))),
                SetReceiver(4, Some(NetSlot::Host)),
                FromClient(4, NetSlot::Client(2)),
                Flag(4, MsgFlag::CanSendWhilePaused),
                Flag(4, MsgFlag::IsAvailableToSend),
                Slot(4),
                Get(4, 3),
                AddInput(4, 9),
                AddInput(4, 8),
                SetS2awId(4, 77),
                Boot(NetSlot::Client(2), true, false),
                Slot28,
                Hold(40),
                Hold(1),
                Hold(0),
                Migrating,
                BeforeRemoving,
                ReconnectTimedOut,
                SendToSlot(3),
                Filter(6),
                Refuse(7),
                Prepare(6),
                Present(9),
                Laggers(vec![NetSlot::Client(1), NetSlot::Client(4)], true),
                System(5),
            ]
        );
    }

    /// The message manager's calls: the tick is the message's first member, the rest the game's, all in the
    /// manager's order.
    #[test]
    fn manager_calls_keep_their_order_arguments_and_answers() {
        let (h, log) = host();
        let m = h.manager();
        assert_eq!(m.msg_type(&4), 5);
        assert!(m.msg_is_response(&4, &5));
        assert_eq!(m.msg_slot(&4), Some(NetSlot::Client(6)));
        assert_eq!(m.msg_tick(&4), 400);
        assert_eq!(m.new_response(0x26, &4), 1004);
        m.process_system_message(&4);
        use Call::*;
        assert_eq!(
            *log.0.lock().unwrap(),
            [Type(4), IsResponse(4, 5), Slot(4), Get(4, 0), NewResponse(0x26, 4), System(4),]
        );
    }
}
