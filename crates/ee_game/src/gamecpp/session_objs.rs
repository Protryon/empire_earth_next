//! The game's lock-step server and client objects' own bodies (were EEServer.cpp's and EEClient.cpp's members): the
//! constructors' members, the destructors, the fast selection's reset, the session's frame (`EESession`), a client's
//! connection request, the connection response sent to a slot, a refused client, a slot's full player information, a
//! ping statistic, the first free player slot, the warning sounds. Their calls into the game are server_direct.rs'.
//!
//! Network code: a single-player game makes a server (the constructor, the destructor) but sends nothing; the rest
//! only a LAN game (the lead's gates) runs.

use std::collections::BTreeMap;
use std::num::NonZeroUsize;
use std::sync::{Mutex, MutexGuard};

use ee_sim::app::options::GameOptionsPlayer;
use ee_sim::app::options_fields::PlayerKind;
use ee_sim::ids::{LobbySeat, NetSlot, PlayerId};
use ee_sim::netmsg::session::{self as logic, client_record, server_record};
use ee_sim::world::game_hooks::SharedWorld;
use std::sync::{Arc, Weak};

use super::entry::{BuildIdentity, UNSUMMED_IDENTITY};
use super::net::{ClientHandle, Net, ServerHandle};
use super::server_direct as sd;
use crate::app::game_options::EeAppOptionsPlayerFields;
use crate::lle::nemsg::{self, NetMessage};
use crate::sim_world::{Closing, WorldCell};
use ee_net::net::client::ConnectionState;
use ee_net::net::client_handle::ClientAdapter;
use ee_net::net::comms::Comms;
use ee_net::net::server::GameState;
use ee_net::net::server::ServerArgs;
use ee_net::net::server_handle::{NetworkGame, ServerAdapter};
use ee_sim::message_ids::{EngineMessageKind, GameMessageKind, MessageKind};

/// `kConnectionRemovedByHost`.
const CONNECTION_REMOVED_BY_HOST: i64 = 5;

/// What a server knows of its clients' slots (were EEServer's `mSendToSlots` and `behind_firewall`, `std::map`s).
#[derive(Default)]
pub(crate) struct Seats {
    /// The connection of each seat's player.
    send_to: BTreeMap<LobbySeat, NetSlot>,
    /// Whether each client is behind a firewall.
    firewalled: BTreeMap<NetSlot, bool>,
}

impl Seats {
    /// EEServer::GetSendToSlot.
    pub(super) fn send_to(&self, seat: LobbySeat) -> Option<NetSlot> {
        self.send_to.get(&seat).copied()
    }

    /// The host's own connection request empties the lobby's slots; the firewall flags stay.
    pub(super) fn clear_slots(&mut self) {
        self.send_to.clear();
    }

    /// A seat's connection, unless it has one already.
    pub(super) fn insert(&mut self, seat: LobbySeat, send_to: NetSlot) {
        self.send_to.entry(seat).or_insert(send_to);
    }

    pub(super) fn erase(&mut self, seat: LobbySeat) {
        self.send_to.remove(&seat);
    }

    /// Empty the seat of the client `slot`. The seat it had.
    pub(super) fn take(&mut self, slot: NetSlot) -> Option<LobbySeat> {
        let seat = *self.send_to.iter().find(|&(_, &held)| held == slot)?.0;
        self.send_to.remove(&seat);
        Some(seat)
    }

    /// A client's firewall flag, unless it has one already.
    fn set_firewalled(&mut self, slot: NetSlot, flag: bool) {
        self.firewalled.entry(slot).or_insert(flag);
    }

    /// A client's firewall flag. Reading that of a client that has none settles it as false.
    pub(super) fn firewalled(&mut self, slot: NetSlot) -> bool {
        *self.firewalled.entry(slot).or_insert(false)
    }
}

/// Reads or changes a server's slots; None for a client's session or a closed one. `f` must not call back into the
/// session table.
pub(super) fn with_seats<R>(server: SessionId, f: impl FnOnce(&mut Seats) -> R) -> Option<R> {
    let mut table = sessions();
    let Role::Server(_, _, seats) = &mut table.live.get_mut(&server)?.role else { return None };
    Some(f(seats))
}

/// The connection of a seat's player on this session's server, none also when it is no server.
pub(super) fn send_to_slot(server: SessionId, seat: LobbySeat) -> Option<NetSlot> {
    with_seats(server, |seats| seats.send_to(seat)).flatten()
}

/// [`send_to_slot`] on the current session.
pub(crate) fn current_send_to_slot(seat: LobbySeat) -> Option<NetSlot> {
    send_to_slot(current()?, seat)
}

/// EEServer's and EEClient's plain tails: their records (ee_sim records.rs).
pub(crate) use ee_sim::records::{EeClientFields as EeGamecppClientTail, EeServerFields as EeGamecppServerTail};

use ee_sim::netmsg::bodies::LoadingReplies;

enum Role {
    Server(Box<EeGamecppServerTail>, LoadingReplies, Seats),
    Client(EeGamecppClientTail),
}

// Keep the exact client/server generation. Numeric ee_net slots can be
// recycled when a client is replaced by a migrated server.
#[derive(Clone)]
pub(crate) enum FarmTransport {
    Server(Weak<ee_net::net::server::Server<ServerAdapter<NetMessage>>>),
    Client(Weak<ee_net::net::client::Client<ClientAdapter<NetMessage>>>),
    #[cfg(test)]
    Probe {
        slot: u8,
        sent: Arc<dyn Fn(ee_sim::ids::SavedUnitId) + Send + Sync>,
    },
}

fn replant_message(unit_id: ee_sim::ids::SavedUnitId) -> NetMessage {
    super::mrecord::new_record(
        GameMessageKind::ReplantFarms,
        &[super::mrecord::EeGamecppMrValue::integer(i64::from(unit_id.raw()))],
    )
}

impl FarmTransport {
    /// Whether this machine sends the order for the finished granary. Each sends only what the others accept from it.
    pub(crate) fn asks_for_fields(&self, unit_id: ee_sim::ids::SavedUnitId, world: &ee_sim::World) -> bool {
        let slot = match self {
            Self::Server(_) => Some(NetSlot::Host.raw()),
            // (a client that has no seat yet asks for nothing: no player has its number)
            Self::Client(weak) => weak.upgrade().map(|client| NetSlot::to_wire(client.my_send_to_slot())),
            #[cfg(test)]
            Self::Probe { slot, .. } => Some(*slot),
        };
        slot.is_some_and(|slot| ee_sim::netmsg::bodies::asks_for_fields(world, slot, unit_id.raw()))
    }

    /// Keep playback filtering in RecPlay::process and the client send path.
    /// Skipping client admission here would also skip its input throttle.
    pub(crate) fn propose_replant(&self, unit_id: ee_sim::ids::SavedUnitId) {
        match self {
            Self::Server(weak) => {
                if let Some(server) = weak.upgrade() {
                    server.process_local_user_input(replant_message(unit_id), None);
                }
            }
            Self::Client(weak) => {
                if let Some(client) = weak.upgrade() {
                    client.process_user_input(replant_message(unit_id), None, false).ok();
                }
            }
            #[cfg(test)]
            Self::Probe { sent, .. } => sent(unit_id),
        }
    }
}

/// Each game cell owns its route, independently of the process-wide network
/// slot table. Only Session holds a strong registration. Dropping a retired
/// client cannot unregister a replacement server.
#[derive(Default)]
pub(crate) struct FarmRoute(Mutex<Weak<FarmTransport>>);

impl FarmRoute {
    pub(super) fn restore_replants(&self, ids: Vec<u32>) {
        use ee_sim::ids::SavedUnitId;
        let Some(FarmTransport::Server(weak)) = self.capture() else { return };
        let Some(server) = weak.upgrade() else { return };
        server.restore_local_inputs(ids.into_iter().map(|id| replant_message(SavedUnitId::new(id))).collect());
    }

    pub(super) fn pending_replants(&self) -> Vec<u32> {
        let Some(FarmTransport::Server(weak)) = self.capture() else { return Vec::new() };
        let Some(server) = weak.upgrade() else { return Vec::new() };
        let replants = |message: &NetMessage| nemsg::message_type(message) == GameMessageKind::ReplantFarms.into();
        let mut ids: Vec<_> =
            server.pending_local_inputs(replants).iter().map(|order| super::mrecord::word(order, 1)).collect();
        // All ones is the player's manual selection, not an automatic
        // order tied to a saved granary.
        ids.retain(|&id| id != u32::MAX);
        ids
    }

    pub(crate) fn publish(&self, transport: &Arc<FarmTransport>) {
        *self.0.lock().unwrap_or_else(|e| e.into_inner()) = Arc::downgrade(transport);
    }

    /// Bind the outputs to this generation before releasing the world.
    /// Clone only the weak network handles so in-flight work cannot keep
    /// the registration alive or switch to a replacement after migration.
    pub(crate) fn capture(&self) -> Option<FarmTransport> {
        let transport = self.0.lock().unwrap_or_else(|e| e.into_inner()).upgrade()?;
        Some((*transport).clone())
    }
}

fn publish(owner: &crate::sim_world::WorldCell, id: SessionId, transport: FarmTransport) {
    let transport = Arc::new(transport);
    let mut table = sessions();
    let session = table.live.get_mut(&id).expect("new session");
    assert!(!session.closing.is_closed());
    session.farms = Some(transport.clone());
    table.current = Some(id);
    owner.farms.publish(&transport);
}

fn detach(id: SessionId) {
    if let Some(session) = sessions().live.get_mut(&id) {
        session.farms = None;
    }
}

/// The game's network session: the last one published, until it is cleared. It stays the current one while and
/// after it closes, when its lookups find nothing.
pub(crate) fn current() -> Option<SessionId> {
    sessions().current
}

/// The build this session compares its peers with: its game's (the unsummed one after the session has closed).
pub(super) fn build_identity(id: SessionId) -> &'static BuildIdentity {
    let owner = sessions().live.get(&id).and_then(|session| session.owner);
    owner.map_or(UNSUMMED_IDENTITY, |owner| owner.build_identity())
}

pub(super) fn current_build_identity() -> &'static BuildIdentity {
    current().map_or(UNSUMMED_IDENTITY, build_identity)
}

/// No session is current any more.
pub(super) fn take_current() -> Option<SessionId> {
    sessions().current.take()
}

pub(crate) fn clear_communications() {
    if let Some(id) = take_current() {
        detach(id);
    }
}

/// A network session of the game. Ids are never used twice, so one that outlives its session finds nothing, even
/// after the transport's own slot has a new occupant.
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord)]
pub struct SessionId(NonZeroUsize);

#[cfg(test)]
impl SessionId {
    /// The id a test's own number stands for; no session need have it.
    pub(crate) fn fixture(tag: usize) -> Self {
        Self(NonZeroUsize::new(tag).expect("0 is no session"))
    }
}

struct Session {
    owner: Option<&'static crate::sim_world::WorldCell>,
    world: Weak<SharedWorld>,
    farms: Option<Arc<FarmTransport>>,
    net: Net,
    role: Role,
    /// Set when the session is being deleted. A network thread that waits for the World then gives up, and handles
    /// nothing more.
    closing: Closing,
}

// Network callbacks receive a session ID. Register it before creating the
// transport, and keep it live until the worker threads and callbacks stop.
struct Sessions {
    next: NonZeroUsize,
    current: Option<SessionId>,
    live: BTreeMap<SessionId, Session>,
}

fn sessions() -> MutexGuard<'static, Sessions> {
    static SESSIONS: Mutex<Sessions> =
        Mutex::new(Sessions { next: NonZeroUsize::MIN, current: None, live: BTreeMap::new() });
    SESSIONS.lock().unwrap_or_else(|e| e.into_inner())
}

fn create_session(
    owner: &'static crate::sim_world::WorldCell,
    comms: Arc<Comms>,
    role: Role,
) -> (SessionId, Arc<ee_sim::app::capture::Recording>) {
    let shared = owner.shared();
    (sessions().insert(comms, role, &shared, Some(owner)), shared.recording.clone())
}

impl Sessions {
    fn insert(
        &mut self,
        comms: Arc<Comms>,
        role: Role,
        shared: &Arc<SharedWorld>,
        owner: Option<&'static crate::sim_world::WorldCell>,
    ) -> SessionId {
        let session = Session {
            owner,
            world: Arc::downgrade(shared),
            net: Net { comms: Some(comms), server: None, client: None },
            role,
            closing: Closing::default(),
            farms: None,
        };
        let id = SessionId(self.next);
        self.next = self.next.checked_add(1).expect("session IDs exhausted");
        self.live.insert(id, session);
        id
    }
}

pub(crate) fn handles(id: SessionId) -> Net {
    sessions().live.get(&id).map(|s| s.net.clone()).unwrap_or_default()
}

// Read and update plain fields only. Do not invoke network callbacks here.
pub(crate) fn with_server_tail<R>(server: SessionId, f: impl FnOnce(&mut EeGamecppServerTail) -> R) -> R {
    let mut table = sessions();
    let session = table.live.get_mut(&server).expect("server session is live");
    let Role::Server(fields, _, _) = &mut session.role else { panic!("expected server session") };
    f(fields)
}

pub(crate) fn with_replies<R>(server: SessionId, edit: impl FnOnce(&mut LoadingReplies) -> R) -> Option<R> {
    let mut table = sessions();
    let Role::Server(_, replies, _) = &mut table.live.get_mut(&server)?.role else { return None };
    Some(edit(replies))
}

pub(crate) fn with_client_tail<R>(client: SessionId, f: impl FnOnce(&mut EeGamecppClientTail) -> R) -> R {
    let mut table = sessions();
    let session = table.live.get_mut(&client).expect("client session is live");
    let Role::Client(fields) = &mut session.role else { panic!("expected client session") };
    f(fields)
}

/// Whether the host accepted the current session's client. None: it has not answered, or this machine is no client.
#[cfg_attr(test, allow(dead_code))]
pub(crate) fn client_accepted() -> Option<bool> {
    let table = sessions();
    match &table.live.get(&table.current?)?.role {
        Role::Client(fields) => fields.accepted,
        _ => None,
    }
}

/// The current session's server fields. The caller has checked that this machine hosts it.
pub(crate) fn with_current_server<R>(f: impl FnOnce(&mut EeGamecppServerTail) -> R) -> R {
    with_server_tail(current().expect("a current session"), f)
}

/// The current session's client fields. The caller has checked that this machine joined it.
pub(crate) fn with_current_client<R>(f: impl FnOnce(&mut EeGamecppClientTail) -> R) -> R {
    with_client_tail(current().expect("a current session"), f)
}

/// The constructor's members (the loads, the lag mask, the flags), in the C++'s order.
pub fn server_members(t: &mut EeGamecppServerTail) {
    t.num_load_responses = 0;
    t.load_state = 0;
    t.num_dropped_loaders = 0;
    t.has_left_game = false;
    t.lag_mask = 0;
    t.is_migrating = false;
}

/// ResetFastSelection: no selection executing, id 0, empty table.
pub fn server_reset_fast(t: &mut EeGamecppServerTail) {
    t.is_executing_selection = false;
    t.fast_selection_id = 0;
    t.fast_selection.fill(0);
}

/// The client's constructor's members: no lobby slot yet, server migration allowed.
pub fn client_members(t: &mut EeGamecppClientTail) {
    t.ui_slot_number = 0xff;
    t.has_left_game = false;
    t.is_migrating = false;
    t.allow_server_migration = true;
    t.ignore_connection_timeout = false;
    t.is_server_lost = false;
    t.has_loaded = false;
    t.server_lost_after_loading = false;
    t.was_booted = false;
    t.current_physics_tick = 0;
    t.accepted = None;
}

/// EEClient::ResetFastSelection.
pub fn client_reset_fast(t: &mut EeGamecppClientTail) {
    t.is_executing_selection = false;
    t.fast_selection_id = 0;
    t.fast_selection.fill(0);
}

/// The first player index below `max` whose world player is NULL (`present(i)` false), else 0xff.
pub fn free_player_slot(max: u8, mut present: impl FnMut(u8) -> bool) -> u8 {
    (0..max).find(|&i| !present(i)).unwrap_or(0xff)
}

/// EEServer's constructor body: the members, the fast selection.
fn server_init(s: SessionId) {
    with_server_tail(s, |t| {
        server_members(t);
        server_reset_fast(t);
    });
    with_seats(s, |seats| *seats = Seats::default());
}

/// EEServer's destructor body: the threads stopped.
fn server_drop(s: SessionId) {
    if let Some(server) = handles(s).server {
        server.stop_threads().ok();
    }
    with_seats(s, |seats| *seats = Seats::default());
}

/// EEClient's constructor body: the members, the fast selection.
fn client_init(c: SessionId) {
    with_client_tail(c, |t| {
        client_members(t);
        client_reset_fast(t);
    });
}

/// EEClient's destructor body.
fn client_drop(c: SessionId) {
    if let Some(client) = handles(c).client {
        client.stop_threads().ok();
    }
}

/// The network plug-in of the session about to be made.
fn network_session(cell: &WorldCell) -> Arc<ee_net::net::protocol::Plugin> {
    cell.network().expect("the network engine runs").begin_session()
}

/// Allocate the server before installing its network callbacks. `network`: how others join (None: a single player
/// game, which opens no socket).
pub fn server_new(network: Option<NetworkGame>, ct: u32, pt: u32, world_cell: &'static crate::sim_world::WorldCell) {
    // an Internet game's relay, chosen at its launch (or the LAN's sockets back after one)
    let plugin = network_session(world_cell);
    let comms = Arc::new(Comms::new(ct));
    let owner = world_cell;
    let (id, recording) = create_session(
        owner,
        comms.clone(),
        Role::Server(Box::new(server_record()), LoadingReplies::default(), Seats::default()),
    );
    let args = super::global_objects::with_settings(|p| ServerArgs {
        // Broadcast and removal iterate world IDs below this bound, including Gaia.
        max_players: PlayerId::MAX_SLOTS as u8,
        default_send_interval: 350,
        pts_per_ct: 60,
        max_pts_per_second: p.max_pts_per_second as u32,
        min_pts_per_second: p.min_pts_per_second as u32,
        cost_factor: 100.0 / p.pt_rate_tuning_threshold as f32,
        max_send_interval: p.max_ct_send_interval as u32,
        send_interval_increment: p.ct_send_interval_step_up as u32,
        send_interval_decrement: p.ct_send_interval_step_down as u32,
        current_communications_tick: ct,
        current_physics_tick: pt,
    });
    let services = Box::new(GameServer(id, owner, closing(id)));
    let server = ServerHandle::new(plugin, services, nemsg::message_io(recording), comms, args, network);
    let farms = FarmTransport::Server(server.downgrade());
    sessions().live.get_mut(&id).expect("new session").net.server = Some(server);
    server_init(id);
    publish(owner, id, farms);
}

/// Allocates and constructs an `EEClient` (`new EEClient`).
///
/// # Safety
/// Must be called on the main thread when the network subsystem is initialized.
pub fn client_new(world_cell: &'static crate::sim_world::WorldCell) {
    let plugin = network_session(world_cell);
    let comms = Arc::new(Comms::new(0));
    let owner = world_cell;
    let (id, recording) = create_session(owner, comms.clone(), Role::Client(client_record()));
    let client =
        ClientHandle::new(plugin, Box::new(GameClient(id, owner, closing(id))), nemsg::message_io(recording), comms);
    let farms = FarmTransport::Client(client.downgrade());
    sessions().live.get_mut(&id).expect("new session").net.client = Some(client);
    client_init(id);
    publish(owner, id, farms);
}

fn closing(id: SessionId) -> Closing {
    sessions().live.get(&id).expect("new session").closing.clone()
}

fn begin_close(id: SessionId) -> Option<(Net, bool)> {
    let mut table = sessions();
    let session = table.live.get_mut(&id)?;
    if session.closing.is_closed() {
        return None;
    }
    session.closing.close();
    Some((session.net.clone(), matches!(session.role, Role::Server(..))))
}

/// Stop workers without holding the session table. A nested delete during
/// disconnection cannot free the handles a second time.
///
/// The caller may hold the World. A network thread that waits for it gives up once the session is closing (see
/// [`Closing`]), so the wait below ends, and the ports are free for the next session when this returns.
pub(crate) fn comms_delete(id: SessionId) {
    let Some((net, server)) = begin_close(id) else { return };
    detach(id);
    if server {
        server_drop(id);
        if let Some(server) = net.server {
            server.free();
        }
    } else {
        client_drop(id);
        if let Some(client) = net.client {
            client.free();
        }
    }
    sessions().live.remove(&id);
}

/// EEClient::ResetFastSelection.
pub fn reset_client_fast_selection() {
    with_current_client(client_reset_fast);
}

pub(super) struct Frame {
    pub comms: SessionId,
    pub server: bool,
    pub incoming: logic::LobbyPlayer,
    pub version: Vec<u8>,
}

impl Frame {
    pub(super) fn owner(&self) -> Option<&'static crate::sim_world::WorldCell> {
        sessions().live.get(&self.comms)?.owner
    }
    /// Retain the transport's world for one message, without holding the
    /// session table across dispatch or a reentrant disconnect.
    pub(super) fn message_world(&self, active: &Arc<SharedWorld>) -> Option<Arc<SharedWorld>> {
        let world = sessions().live.get(&self.comms)?.world.upgrade()?;
        Arc::ptr_eq(&world, active).then_some(world)
    }

    /// Draw only from the game that registered this transport.
    pub(super) fn start_draw(&self, owner: &crate::sim_world::WorldCell, sim_world: &mut ee_sim::World) {
        let Some(shared) = self.message_world(&owner.shared()) else { return };
        sim_world.advance_start_draw(&shared);
    }

    fn session(&mut self) -> logic::Session<'_, Self> {
        let server = self.server;
        logic::Session::new(self, server)
    }

    pub(super) fn new(comms: SessionId, server: bool) -> Self {
        let incoming = logic::LobbyPlayer { fields: EeAppOptionsPlayerFields::open(), name: Vec::new() };
        Self { comms, server, incoming, version: Vec::new() }
    }
}

/// A client's connection request (firewall flag, version, name, binary checksum) on the server: its player (team 0,
/// human, the default citizens, no ping, not ready), its firewall flag, then the request checked and answered
/// (ProcessConnectionRequest).
pub(super) fn take_connection_request(server: SessionId, request: &NetMessage, sim_world: &mut ee_sim::World) {
    let mut frame = Frame::new(server, true);
    let incoming = &mut frame.incoming;
    incoming.name = crate::lle::netrecord::string(request, 2);
    incoming.fields.team = 0;
    incoming.fields.set_kind(PlayerKind::Human);
    incoming.fields.starting_citizens = citizens_default();
    incoming.fields.ping = 0.0;
    incoming.fields.is_ready = false;
    let origin = nemsg::originating_slot(request);
    let behind_firewall = crate::lle::netrecord::value(request, 0) != 0;
    if let Some(client) = origin {
        with_seats(server, |seats| seats.set_firewalled(client, behind_firewall));
    }
    frame.version = crate::lle::netrecord::string(request, 1);
    let checksum = crate::lle::netrecord::value(request, 3) as u32;
    if let Some(origin) = origin {
        logic::connection_request(&mut frame.session(), origin, checksum, sim_world);
    }
}

/// The answer to a join request (error, connection, seat) from the server's machine to `slot`, which is forgotten after
/// it when `unregister`.
pub(super) fn send_connection_response(
    server: SessionId,
    slot: NetSlot,
    error: i64,
    send_to: Option<NetSlot>,
    seat: Option<LobbySeat>,
    unregister: bool,
) {
    let mut response = sd::new_connection_response(server, error, send_to, seat);
    nemsg::set_originating_slot(&mut response, Some(NetSlot::Host));
    if let Some(engine) = handles(server).server {
        super::net::connection_response(engine, response, slot, unregister);
    }
}

/// A lobby slot's player options sent to everyone (a copy of the plain members and the name; the loaded type, the
/// local flag as a new player has them), then the slot's line refreshed.
pub(crate) fn send_full_player_information(server: SessionId, slot: &GameOptionsPlayer) {
    let from = &slot.fields;
    let player = EeAppOptionsPlayerFields {
        kind: from.kind,
        color: from.color,
        team: from.team,
        starting_citizens: from.starting_citizens,
        ping: from.ping,
        is_ready: from.is_ready,
        slot: from.slot,
        b36: from.b36,
        engine: from.engine,
        computer_difficulty: from.computer_difficulty,
        ..EeAppOptionsPlayerFields::open()
    };
    let info = super::mrecord::new_full_player(&player, slot.name.bytes());
    handles(server).local_input(info, None).ok();
    if let Some(seat) = LobbySeat::from_index(player.slot as usize) {
        super::msg_direct::ui_lobby_update_player(seat, None);
    }
}

/// `EENewFullPlayer(player, player.name)`: a lobby slot player's message.
pub fn new_player_info(player: &GameOptionsPlayer) -> NetMessage {
    super::mrecord::new_full_player(&player.fields, player.name.bytes())
}

/// Send the removal response and unregister the seat's connection before refreshing the lobby.
#[cfg(not(test))]
pub(crate) fn refuse_slot(server: SessionId, seat: LobbySeat) {
    if let Some(client) = send_to_slot(server, seat) {
        send_connection_response(server, client, CONNECTION_REMOVED_BY_HOST, None, None, true);
    }
    with_seats(server, |seats| seats.erase(seat));
}

/// A human player's connection quality sent to everyone.
pub(super) fn send_ping_stat(server: SessionId, seat: LobbySeat, ping: f32, sim_world: &ee_sim::World) {
    if sim_world.lobby_options.seat(seat).fields.kind().is_person() {
        // UpdatePingStat {the seat, the ping (a float)} to the server's local input
        let values = [
            super::mrecord::EeGamecppMrValue::integer(seat.raw().into()),
            super::mrecord::EeGamecppMrValue {
                floats: [ping, 0.0, 0.0],
                is_float: true,
                ..super::mrecord::EeGamecppMrValue::integer(0)
            },
        ];
        let message = super::mrecord::new_record(GameMessageKind::UpdatePingStat, &values);
        handles(server).local_input(message, None).ok();
    }
}

// ---- the engine's calls out to the game (were NESynchronousServer::GameHost<EEServer>,
// GameMessageManagerHost<EEServer> and EEClient::Host over EEServer's and EEClient's one-line members)

/// Each entry owns its scratch player registers through nested session calls.
pub(crate) fn boot(
    server: SessionId,
    slot: NetSlot,
    booted: bool,
    exiting: bool,
    sim_world: Option<&mut ee_sim::World>,
) {
    logic::boot(&mut Frame::new(server, true).session(), slot, booted, exiting, sim_world);
}
pub(crate) fn reconnect_wait_timed_out(server: SessionId, sim_world: &ee_sim::World) {
    logic::reconnect_wait_timed_out(&mut Frame::new(server, true).session(), sim_world);
}
pub(super) fn send_slot_info(server: SessionId, sim_world: &ee_sim::World) {
    logic::send_slot_info(&mut Frame::new(server, true).session(), sim_world);
}

/// `IsPlayerPresent`: a world player index that holds a player.
fn player_present(player: PlayerId, sim_world: &ee_sim::World) -> bool {
    u32::from(player.raw()) < sim_world.rts_record.num_players
        && crate::gamecpp::records::player_in(sim_world, player.index()).is_some()
}

/// `gWorldTable.GetLongValue(kWorldStartingCitizensDefault)`.
pub fn citizens_default() -> u32 {
    let row = ee_data::world_constants::EEWorldConstant::kWorldStartingCitizensDefault as u32;
    crate::gamecpp::database::data().entry(row).long_value as u32
}

/// `GetPlayerSendToSlot`: a world player's connection.
pub fn player_send_to_slot(player: PlayerId, sim_world: &ee_sim::World) -> Option<NetSlot> {
    if !player_present(player, sim_world) {
        return None;
    }
    let player = crate::gamecpp::records::player_in(sim_world, player.index());
    NetSlot::from_wire(super::records::player_rts(player, sim_world).slot)
}

/// `ExecuteRemovePlayer` on the current session (the server's or the client's): a player left.
pub fn remove_player(
    leaver: logic::Leaver,
    booted: bool,
    out_of_synch: bool,
    exiting: bool,
    sim_world: &mut ee_sim::World,
) {
    let comms = current().expect("a current session");
    let server = handles(comms).is_server();
    let mut frame = Frame::new(comms, server);
    if server {
        logic::server_remove(&mut frame.session(), leaver, booted, out_of_synch, exiting, sim_world);
    } else {
        logic::client_remove(&mut frame.session(), leaver, out_of_synch, exiting, sim_world);
    }
}

/// The server's and its message manager's calls out to the game (were `EEServer`'s members): the session's members
/// and logic, the messages.
struct GameServer(SessionId, &'static WorldCell, Closing);

impl GameServer {
    /// An edit of the World by one of the server's threads. None, and no edit, once the session is closing: that
    /// removes every player with the session.
    ///
    /// The order of the locks, for everyone: the server's tick lock, the World, the tick lock again (it is
    /// re-entrant, and a join takes it inside the World).
    /// - A thread that holds the World and not the tick lock never takes the tick lock: the send thread holds it while
    ///   it waits here.
    /// - The session has no lock of its own. Of two threads that remove one player, the one that takes the seat does it
    ///   (`logic::boot`), and it does not take the seat before it is in here.
    fn edit<R>(&self, edit: impl FnOnce(&mut ee_sim::World) -> R) -> Option<R> {
        self.1.command_until(&self.2, edit)
    }
}

/// A field of an engine message or of an order: a pending granary order is a game record.
fn server_field(message: &NetMessage, index: u32) -> u32 {
    if nemsg::is_game(message) {
        super::mrecord::word(message, index)
    } else {
        nemsg::value(message, index) as u32
    }
}

/// The engine's type of a message, `None` for the game's own.
fn engine_type(m: &NetMessage) -> Option<EngineMessageKind> {
    match nemsg::message_type(m) {
        MessageKind::Engine(kind) => Some(kind),
        MessageKind::Game(_) => None,
    }
}

impl ee_net::net::server_handle::ServerServices<NetMessage> for GameServer {
    fn msg_goes_while_migrating(&self, m: &NetMessage) -> bool {
        use GameMessageKind::{GameRestarting, MigrationSlotInfo};
        matches!(nemsg::message_type(m), MessageKind::Game(MigrationSlotInfo | GameRestarting))
    }
    fn msg_type(&self, m: &NetMessage) -> Option<EngineMessageKind> {
        engine_type(m)
    }
    fn msg_set_sender(&self, m: &mut NetMessage, slot: Option<NetSlot>) {
        nemsg::set_originating_slot(m, slot);
    }
    fn msg_set_receiver(&self, m: &mut NetMessage, slot: Option<NetSlot>) {
        nemsg::set_for_specific_slot(m, slot);
    }
    fn msg_from_client(&self, m: &mut NetMessage, client: NetSlot) {
        nemsg::set_from_client(m, client);
    }
    fn msg_flag(&self, m: &NetMessage, flag: ee_net::net::server::MsgFlag) -> bool {
        use ee_net::net::server::MsgFlag as F;
        match flag {
            F::CanSendWhilePaused => nemsg::can_send_while_paused(m),
            F::IsAvailableToSend => nemsg::is_available_to_send(m, &self.1.shared()),
        }
    }
    fn msg_slot(&self, m: &NetMessage) -> Option<NetSlot> {
        nemsg::originating_slot(m)
    }
    fn msg_get(&self, m: &NetMessage, i: u32) -> u32 {
        server_field(m, i)
    }
    fn msg_add_input(&self, tick: &mut NetMessage, input: &NetMessage) -> bool {
        nemsg::add_input(tick, input)
    }
    fn msg_set_s2aw_id(&self, m: &mut NetMessage, id: u32) {
        nemsg::set_s2aw_id(m, id);
    }
    fn msg_is_response(&self, sent: &NetMessage, resp: &NetMessage) -> bool {
        nemsg::is_response(sent, resp)
    }
    fn new_response(&self, kind: EngineMessageKind, sent: &NetMessage) -> NetMessage {
        nemsg::new_response(self.0, kind, sent)
    }
    fn boot_player(&self, slot: NetSlot, was_booted: bool, game_is_exiting: bool) {
        let remove = |world: Option<&mut ee_sim::World>| boot(self.0, slot, was_booted, game_is_exiting, world);
        // Only in the open lobby does a boot change the options: it empties the player's seat.
        if handles(self.0).game_state() == GameState::Open {
            self.edit(|world| remove(Some(world)));
        } else {
            remove(None);
        }
    }
    /// the world has no teams
    fn server_slot28(&self) -> bool {
        !self.1.has_teams()
    }
    /// TEST ONLY: the fixture's communications tick hold (fixture `commhold`; never set in a production game)
    fn test_physics_tick_hold(&self, pt: u32) -> Option<u32> {
        crate::fixture::scene::comm_hold_at(pt)
    }
    fn is_migrating(&self) -> bool {
        with_server_tail(self.0, |t| t.is_migrating)
    }
    fn before_removing_players(&self) {}
    fn handle_reconnect_wait_timed_out(&self) {
        self.1.inspect_until(&self.2, |sim_world| reconnect_wait_timed_out(self.0, sim_world));
    }
    fn player_send_to_slot(&self, player: u8) -> Option<NetSlot> {
        // The game asks for this from inside its own edits too: never enter the World here.
        PlayerId::new(player).and_then(|player| self.1.present.send_slot(player))
    }
    fn filter_player_input(&self, m: &NetMessage) -> bool {
        logic::filter_input(&mut Frame::new(self.0, true).session(), m, |edit| {
            // The host joins through the local input filter: the tick lock first (see `edit`). The answer that it
            // has joined is sent inside that edit, waits for its end (`before_local_delivery`) and is filtered here
            // by the same thread, still with the tick lock: the same order.
            let passed = if engine_type(m) == Some(EngineMessageKind::ClientConnectionRequest) {
                let server = handles(self.0).server;
                server.and_then(|s| s.with_communications_tick(|| self.edit(edit))).flatten()
            } else {
                self.edit(edit)
            };
            passed.unwrap_or(false)
        })
    }
    fn refuse_player_input(&self, m: &NetMessage) {
        logic::SessHost::refuse(&mut Frame::new(self.0, true), m);
    }
    fn prepare_local_input(&self, m: &mut NetMessage) {
        logic::prepare_input(&mut Frame::new(self.0, true).session(), m, |edit| {
            self.edit(edit);
        })
    }
    fn is_player_present(&self, player: u8) -> bool {
        // The caller can hold the communications tick lock: never wait for the World here.
        PlayerId::new(player).is_some_and(|player| self.1.present.has(player))
    }
    fn report_laggers(&self, slots: &[NetSlot], warning: bool) {
        // The broadcast includes the host, whose system message handler
        // needs a fresh command after both the inspection and guard end.
        super::net::before_local_delivery(|| {
            self.1.inspect_until(&self.2, |sim_world| {
                ee_sim::netmsg::session::report_laggers(&mut Frame::new(self.0, true), slots, warning, sim_world);
            });
        })
    }
    fn process_system_message(&self, m: &NetMessage) {
        self.edit(|sim_world| {
            logic::system_message(&mut Frame::new(self.0, true).session(), m, sim_world);
        });
    }
}

/// The client's calls out to the game (were `EEClient`'s members): the session's members and logic, the messages.
struct GameClient(SessionId, &'static WorldCell, Closing);

/// What a client learns of its connection. Only another machine's host is worth telling the player about, and which
/// it is stands in the lobby's options. The connection is also started from inside an edit of the World, so the UI
/// thread looks them up.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum ClientNotice {
    /// `EEClient::SetConnectionState`'s number.
    State(i64),
    /// The host is silent; this many milliseconds are left before it counts as lost.
    Silent { remaining: u32 },
}

impl GameClient {
    fn notice(&self, notice: ClientNotice) {
        super::msg_direct::ui_client_notice(self.0, notice);
    }
}

/// Tell the player what the client of `session` learned, unless the session is over.
pub(crate) fn client_notice(session: SessionId, notice: ClientNotice, sim_world: &ee_sim::World) {
    if current() != Some(session) {
        return;
    }
    let mut frame = Frame::new(session, false);
    match notice {
        ClientNotice::State(state) => logic::connection_state(&mut frame.session(), state, sim_world),
        ClientNotice::Silent { remaining } => logic::connection_silent(&mut frame.session(), remaining, sim_world),
    }
}

impl ee_net::net::client_handle::ClientServices<NetMessage> for GameClient {
    fn msg_type(&self, m: &NetMessage) -> Option<EngineMessageKind> {
        engine_type(m)
    }
    fn msg_flag(&self, m: &NetMessage, flag: ee_net::net::client::MsgFlag) -> bool {
        use ee_net::net::client::MsgFlag as F;
        match flag {
            F::CountsTowardsPlayerInputThrottle => nemsg::counts_towards_throttle(m),
            F::CanSendWhilePaused => nemsg::can_send_while_paused(m),
            F::IsAvailableToSend => nemsg::is_available_to_send(m, &self.1.shared()),
        }
    }
    fn msg_set_sender(&self, m: &mut NetMessage, slot: Option<NetSlot>) {
        nemsg::set_originating_slot(m, slot);
    }
    fn msg_set_receiver(&self, m: &mut NetMessage, slot: Option<NetSlot>) {
        nemsg::set_for_specific_slot(m, slot);
    }
    fn msg_get(&self, m: &NetMessage, i: u32) -> usize {
        nemsg::value(m, i)
    }
    fn msg_add_input(&self, response: &mut NetMessage, input: &NetMessage) -> bool {
        nemsg::add_input(response, input)
    }
    /// a server migration in progress
    fn is_playback_recording_session(&self) -> bool {
        with_client_tail(self.0, |t| t.is_migrating)
    }
    /// the network adapter preference (gNetworkAdapter)
    fn connect_timeout(&self) -> u32 {
        super::global_objects::with_settings(|p| p.network_adapter as u32)
    }
    fn ignore_connection_timeout(&self) -> bool {
        with_client_tail(self.0, |t| t.ignore_connection_timeout)
    }
    fn set_connection_state(&self, state: ConnectionState) {
        // `EEClient::SetConnectionState`'s numbers
        let state = match state {
            ConnectionState::Failed => 0,
            ConnectionState::Connecting => 1,
            ConnectionState::Connected => 2,
        };
        self.notice(ClientNotice::State(state));
    }
    fn handle_message(&self, m: &NetMessage) {
        self.1.command_until(&self.2, |sim_world| {
            logic::client_message(&mut Frame::new(self.0, false).session(), m, sim_world);
        });
    }
    fn handle_user_input(&self, m: &mut NetMessage) {
        logic::prepare_input(&mut Frame::new(self.0, false).session(), m, |edit| {
            self.1.command_until(&self.2, edit);
        })
    }
    fn refuse_user_input(&self, m: &NetMessage) {
        self.1.shared().log.refused(NetSlot::to_wire(nemsg::originating_slot(m)), nemsg::message_type(m));
    }
    fn handle_connection_lost(&self) {
        self.1.command_until(&self.2, |world| {
            logic::connection_lost(&mut Frame::new(self.0, false).session(), world);
        });
    }
    fn handle_start_game(&self, _offset: u32) -> u32 {
        self.1.command_until(&self.2, |sim_world| {
            logic::client_start_game(&mut Frame::new(self.0, false).session(), sim_world);
        });
        0
    }
    fn handle_stop_game(&self) {}
    fn handle_connection_timeout_warning(&self, remaining: u32) {
        self.notice(ClientNotice::Silent { remaining });
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn seat(index: usize) -> LobbySeat {
        LobbySeat::from_index(index).expect("a line of the lobby")
    }

    fn new_comms() -> Arc<Comms> {
        Arc::new(Comms::new(0))
    }

    /// While a game loads, the host's kick and both of the server's threads can remove the same player. It leaves once: one
    /// answer stands in for its own, and one loader fewer is waited for.
    #[test]
    fn a_player_removed_by_two_threads_at_once_leaves_once() {
        use ee_net::net::server_handle::ServerServices;
        use std::sync::Barrier;
        const ROUNDS: usize = 1000;
        let owner: &'static _ = Box::leak(Box::new(WorldCell::isolated()));
        let role = Role::Server(Box::new(server_record()), LoadingReplies::default(), Seats::default());
        let comms = new_comms();
        let (id, recording) = create_session(owner, comms.clone(), role);
        let runtime = ee_net::runtime::NetRuntime::new().unwrap();
        // (a single player server: no sockets; its threads are not started, so what is sent stays in its queue)
        let sockets: Box<dyn ee_net::tcp::host::Host> =
            Box::new(ee_net::net::tokio_host::TokioHost::new(runtime.net_handle()));
        let args = ServerArgs {
            max_players: PlayerId::MAX_SLOTS as u8,
            default_send_interval: 350,
            pts_per_ct: 60,
            max_pts_per_second: 20,
            min_pts_per_second: 10,
            cost_factor: 1.0,
            max_send_interval: 1000,
            send_interval_increment: 1,
            send_interval_decrement: 1,
            current_communications_tick: 0,
            current_physics_tick: 0,
        };
        let server = ServerHandle::new(
            Arc::new(ee_net::net::protocol::Plugin::new(sockets)),
            Box::new(GameServer(id, owner, closing(id))),
            nemsg::message_io(recording),
            comms,
            args,
            None,
        );
        server.set_game_state(GameState::Closed).unwrap();
        sessions().live.get_mut(&id).unwrap().net.server = Some(server.clone());
        with_server_tail(id, |tail| tail.load_state = 2);
        let queue = server.downgrade().upgrade().unwrap();
        for round in 1..=ROUNDS {
            with_seats(id, |seats| seats.insert(seat(3), NetSlot::from_wire(5).unwrap()));
            // (the two wait only for each other: whatever panics ends the test, nobody is left at the barrier)
            let start = Barrier::new(2);
            std::thread::scope(|scope| {
                for _ in 0..2 {
                    scope.spawn(|| {
                        start.wait();
                        GameServer(id, owner, closing(id)).boot_player(NetSlot::Client(5), true, false);
                    });
                }
            });
            let answers =
                |message: &NetMessage| nemsg::message_type(message) == GameMessageKind::LoadMainScreenResponse.into();
            let sent = queue.pending_local_inputs(answers).len();
            let dropped = with_server_tail(id, |tail| tail.num_dropped_loaders);
            assert_eq!((sent, dropped), (round, round as u8), "round {round}");
        }
        assert_eq!(send_to_slot(id, seat(3)), None);
        sessions().live.remove(&id);
        drop(queue);
        server.free();
    }

    #[test]
    fn the_send_to_slots_keep_the_first_insert() {
        let mut seats = Seats::default();
        let [two, three, five, nine] = [2, 3, 5, 9].map(seat);
        let [seven, eight, other] = [7, 8, 9].map(NetSlot::Client);
        assert_eq!(seats.send_to(three), None);
        for (seat, connection) in [(five, seven), (two, seven), (five, other)] {
            seats.insert(seat, connection);
        }
        assert_eq!(seats.send_to(five), Some(seven));
        assert_eq!(seats.send_to(two), Some(seven));
        seats.erase(two);
        assert_eq!((seats.send_to(two), seats.send_to(five)), (None, Some(seven)));
        seats.insert(nine, eight);
        assert_eq!([(); 2].map(|()| seats.take(seven)), [Some(five), None]);
        assert_eq!((seats.send_to(five), seats.send_to(nine)), (None, Some(eight)));
        seats.set_firewalled(seven, true);
        seats.clear_slots();
        assert_eq!(seats.send_to(nine), None);
        assert!(seats.firewalled(seven));
        // a client whose flag was read before its request keeps the answer it gave
        assert!(!seats.firewalled(eight));
        seats.set_firewalled(eight, true);
        assert!(!seats.firewalled(eight));
    }

    #[test]
    fn fast_selection_includes_player_sixteen_without_moving_the_other_members() {
        assert_eq!(std::mem::offset_of!(EeGamecppServerTail, fast_selection), 5);
        assert_eq!(std::mem::offset_of!(EeGamecppServerTail, fast_selection_id), 22);
        assert_eq!(std::mem::offset_of!(EeGamecppClientTail, ui_slot_number), 1);
        assert_eq!(std::mem::offset_of!(EeGamecppClientTail, fast_selection), 2);
        assert_eq!(std::mem::offset_of!(EeGamecppClientTail, fast_selection_id), 19);
        assert_eq!(std::mem::offset_of!(EeGamecppClientTail, is_executing_selection), 20);
        assert_eq!(std::mem::offset_of!(EeGamecppClientTail, was_booted), 27);
        // (the engine's client had this one)
        assert_eq!(std::mem::offset_of!(EeGamecppClientTail, current_physics_tick), 28);
    }

    #[test]
    fn communications_callbacks_start_with_only_the_comms_handle() {
        let (server_comms, client_comms) = (new_comms(), new_comms());
        let (server, _) = create_session(
            crate::sim_world::cell(),
            server_comms.clone(),
            Role::Server(Box::new(server_record()), LoadingReplies::default(), Seats::default()),
        );
        let (client, _) = create_session(crate::sim_world::cell(), client_comms.clone(), Role::Client(client_record()));
        for (id, expected) in [(server, server_comms), (client, client_comms)] {
            let net = handles(id);
            assert!(Arc::ptr_eq(&net.comms.unwrap(), &expected));
            assert!(net.server.is_none() && net.client.is_none());
        }
        with_client_tail(client, |t| {
            assert_eq!(t.ui_slot_number, 0);
            assert!(!t.allow_server_migration);
        });
        assert_eq!(with_server_tail(server, |t| t.load_state), 0);
        with_seats(server, |seats| seats.insert(seat(1), NetSlot::from_wire(4).unwrap())).expect("a server has seats");
        assert_eq!((send_to_slot(server, seat(1)), send_to_slot(client, seat(1))), (NetSlot::from_wire(4), None));
        assert_eq!(with_replies(client, |_| ()), None);
        assert_eq!(with_replies(server, |_| ()), Some(()));
        sessions().live.remove(&server);
        assert_eq!(with_replies(server, |_| ()), None);
        assert_eq!(send_to_slot(server, seat(1)), None);
        sessions().live.remove(&client);
    }

    /// The game is started from inside an edit of the World, and the end of a scenario's message, which needs the World
    /// too, can be before the start in the physics thread's queue.
    #[test]
    fn a_game_starts_while_the_physics_thread_waits_for_the_world() {
        use crate::physics::{EePhysicsObject, Physics};
        use crate::physics::{PhysicsTimer, WorkerMessage};
        use ee_sim::netmsg::session::SessHost as _;
        const DIALOG: WorkerMessage = WorkerMessage::Dialog(1);
        const START: WorkerMessage = WorkerMessage::Timer(PhysicsTimer::Start);
        const TIME: std::time::Duration = std::time::Duration::from_secs(20);
        let owner: &'static WorldCell = Box::leak(Box::new(WorldCell::isolated()));
        let worker = Arc::new(EePhysicsObject {
            owner,
            shared: owner.shared(),
            rts: Default::default(),
            members: Default::default(),
        });
        owner.install_physics(&worker);
        let (read, messages) = std::sync::mpsc::channel();
        let physics = worker.clone();
        let publish = |thread: &Arc<_>| assert!(worker.rts.thread.set(Arc::clone(thread)).is_ok());
        ee_base::ts::MessageThread::spawn_with("simulation", 0, publish, move || {
            let _ready = crate::sim_world::ready_on_this_thread();
            let thread = physics.rts.thread.get().unwrap().clone();
            let next = || {
                thread.wait_posted(TIME);
                thread.receive().expect("a message")
            };
            let dialog = next();
            Physics::from_worker(physics.clone()).handle_message(dialog);
            read.send([dialog, next()]).unwrap();
        })
        .unwrap();
        let session = sessions().insert(new_comms(), Role::Client(client_record()), &owner.shared(), Some(owner));
        let (said, started) = std::sync::mpsc::channel();
        std::thread::spawn(move || {
            let _ready = crate::sim_world::ready_on_this_thread();
            owner.command(|sim_world| {
                owner.physics().worker().rts.thread.get().unwrap().post(DIALOG);
                Frame::new(session, false).start_physics(sim_world);
                assert!(owner.physics().worker().rts.timer_on(), "whoever stops the game now waits for its start");
            });
            said.send(()).unwrap();
        });
        started.recv_timeout(TIME).expect("the start still waits for the physics thread, with the World in hand");
        assert_eq!(messages.recv_timeout(TIME), Ok([DIALOG, START]));
        sessions().live.remove(&session);
        owner.detach_physics(&worker);
    }

    #[test]
    fn start_draw_releases_session_table_and_ignores_retired_transports() {
        let owner = Arc::new(crate::sim_world::WorldCell::isolated());
        let shared = owner.shared();
        let comms = new_comms();
        let session = sessions().insert(comms.clone(), Role::Client(client_record()), &shared, None);
        let frame = Frame::new(session, false);
        let seed = |cell: &crate::sim_world::WorldCell| {
            (cell as &dyn ee_sim::world::game_hooks::GameWorld).inspect(|world| world.gameplay_seed())
        };
        let mut expected = ee_base::random::LcgRandom { seed: seed(&owner), ..Default::default() };
        let replacement = crate::sim_world::WorldCell::isolated();
        let other_seed = seed(&replacement);
        (&replacement as &dyn ee_sim::world::game_hooks::GameWorld)
            .update(|sim_world| frame.start_draw(&replacement, sim_world));
        assert_eq!(seed(&replacement), other_seed);
        assert_eq!(seed(&owner), expected.seed);

        (owner.as_ref() as &dyn ee_sim::world::game_hooks::GameWorld).update(|world| {
            world.observe_draws(move |seed, world| {
                assert!(Arc::ptr_eq(&handles(session).comms.unwrap(), &comms));
                assert_eq!(world.gameplay_seed(), seed);
                world.ignore_draws();
                sessions().live.remove(&session);
            });
        });
        (owner.as_ref() as &dyn ee_sim::world::game_hooks::GameWorld)
            .update(|sim_world| frame.start_draw(&owner, sim_world));
        assert_eq!(seed(&owner), expected.next_in_series());
        assert!(handles(session).comms.is_none());
        (owner.as_ref() as &dyn ee_sim::world::game_hooks::GameWorld)
            .update(|sim_world| frame.start_draw(&owner, sim_world));
        assert_eq!(seed(&owner), expected.seed);
    }

    #[test]
    fn server_reads_pending_granary_ids_from_the_game_record() {
        use crate::gamecpp::mrecord::{new_record, EeGamecppMrValue};
        let kind = GameMessageKind::ReplantFarms;
        let m = new_record(kind, &[EeGamecppMrValue::integer(0x8000_0002)]);
        assert_eq!(server_field(&m, 1), 0x8000_0002);
    }

    #[test]
    fn replants_bind_to_one_generation_and_do_not_keep_it_registered() {
        let route = FarmRoute::default();
        assert!(route.capture().is_none());
        let client = Arc::new(FarmTransport::Client(Weak::new()));
        route.publish(&client);
        let first = route.capture().unwrap();
        let server = Arc::new(FarmTransport::Server(Weak::new()));
        route.publish(&server);
        drop(client);
        let next = route.capture().unwrap();
        drop(server);
        assert!(route.capture().is_none());
        assert!(matches!(first, FarmTransport::Client(_)));
        assert!(matches!(next, FarmTransport::Server(_)));
        first.propose_replant(ee_sim::ids::SavedUnitId::new(17));
        next.propose_replant(ee_sim::ids::SavedUnitId::new(42));
    }

    #[test]
    fn an_in_flight_message_keeps_its_world_across_transport_replacement() {
        let first = Arc::new(SharedWorld::default());
        let weak = Arc::downgrade(&first);
        let comms = new_comms();
        let id = sessions().insert(comms.clone(), Role::Client(client_record()), &first, None);
        let frame = Frame::new(id, false);
        let second = Arc::new(SharedWorld::default());
        assert!(frame.message_world(&second).is_none());
        let live = frame.message_world(&first).unwrap();
        assert!(Arc::ptr_eq(&first, &live));
        sessions().live.remove(&id);
        drop(first);

        let replacement = sessions().insert(comms.clone(), Role::Client(client_record()), &second, None);
        assert!(frame.message_world(&live).is_none());
        assert!(Arc::ptr_eq(&second, &Frame::new(replacement, false).message_world(&second).unwrap()));
        assert!(Arc::ptr_eq(&live, &weak.upgrade().unwrap()));
        drop(live);
        assert!(weak.upgrade().is_none());
        sessions().live.remove(&replacement);
    }

    #[test]
    fn closing_sessions_stay_visible_during_callbacks_and_cannot_close_twice() {
        let comms = new_comms();
        let (first, _) = create_session(crate::sim_world::cell(), comms.clone(), Role::Client(client_record()));
        assert!(Arc::ptr_eq(&begin_close(first).unwrap().0.comms.unwrap(), &comms));
        assert!(begin_close(first).is_none());
        std::thread::spawn(move || with_client_tail(first, |t| t.has_left_game = true)).join().unwrap();
        assert!(with_client_tail(first, |t| t.has_left_game));
        sessions().live.remove(&first);
        let (next, _) = create_session(crate::sim_world::cell(), comms.clone(), Role::Client(client_record()));
        assert_ne!(first, next);
        assert!(begin_close(first).is_none());
        assert!(handles(first).comms.is_none());
        assert!(!with_client_tail(next, |t| t.has_left_game));
        sessions().live.remove(&next);
    }

    /// The host leaves: the game has the World and sends to every player.
    #[test]
    fn the_server_finds_a_players_slot_while_its_caller_edits_the_world() {
        use ee_net::net::server_handle::ServerServices;
        let owner: &'static _ = Box::leak(Box::new(WorldCell::isolated()));
        let server = GameServer(SessionId::fixture(1), owner, Closing::default());
        let player = owner.command(|world| {
            let mut player = Box::new(ee_sim::world::Player::new());
            player.rts.slot = 4;
            let player = world.register_unplaced_player(player);
            owner.edit_roster(
                |roster| {
                    roster.set_player(1, Some(player));
                    roster.set_count(2);
                },
                world,
            );
            assert_eq!(server.player_send_to_slot(1), None, "a player who has just come has no slot yet");
            player
        });
        owner.command(|world| {
            assert_eq!(
                [0, 1, 2, 200].map(|player| server.player_send_to_slot(player)),
                [None, Some(NetSlot::Client(4)), None, None]
            );
            super::super::records::with_player_mut(player, |player| player.rts.slot = 7, world);
        });
        assert_eq!(server.player_send_to_slot(1), Some(NetSlot::Client(7)));
        owner.command(|world| owner.edit_roster(|roster| roster.set_player(1, None), world));
        assert_eq!(server.player_send_to_slot(1), None);
    }

    /// Cancelling a join (or a restart, a load, a failed launch) deletes the session with the World held, and waits for
    /// its network threads. One that had just got a message waited for the World: neither went on.
    #[test]
    fn a_message_in_work_does_not_hold_up_the_end_of_its_session() {
        use crate::sim_world::{ready_on_this_thread, WorldScope};
        use ee_net::net::client_handle::ClientServices;
        let _ready = ready_on_this_thread();
        let owner: &'static _ = Box::leak(Box::new(WorldCell::isolated()));
        let (id, _) = create_session(owner, Arc::new(Comms::new(0)), Role::Client(client_record()));
        let client = GameClient(id, owner, closing(id));
        let (said, heard) = std::sync::mpsc::channel();
        let world = WorldScope::write_guard();
        std::thread::spawn(move || {
            let _ready = ready_on_this_thread();
            let m = nemsg::make_fixed(EngineMessageKind::ClientDisconnectionNotification, &[0]);
            said.send(false).unwrap();
            client.handle_message(&m);
            let entered = client.1.command_until(&client.2, |_| ()).is_some();
            said.send(entered).unwrap();
        });
        heard.recv().unwrap();
        // Not needed for the result: it lets the message reach its wait.
        std::thread::sleep(std::time::Duration::from_millis(100));
        assert!(heard.try_recv().is_err(), "the message did not wait for the World");
        comms_delete(id);
        let entered = heard.recv_timeout(std::time::Duration::from_secs(20)).expect("the message still waits");
        assert!(!entered, "a closed session entered the World");
        drop(world);
    }

    /// The server boots a silent player in the open lobby while the game has the World: it waits for the World with the
    /// seat still taken, so the host's own kick can remove the player meanwhile. Closing the session ends the wait, and takes the
    /// player away with all the others.
    #[test]
    fn a_boot_in_the_open_lobby_waits_for_the_world_alone_and_ends_with_its_session() {
        use crate::sim_world::{ready_on_this_thread, WorldScope};
        use ee_net::net::server_handle::ServerServices;
        let _ready = ready_on_this_thread();
        let owner: &'static _ = Box::leak(Box::new(WorldCell::isolated()));
        let role = Role::Server(Box::new(server_record()), LoadingReplies::default(), Seats::default());
        let (id, _) = create_session(owner, new_comms(), role);
        with_seats(id, |seats| seats.insert(seat(3), NetSlot::from_wire(5).unwrap()));
        let server = GameServer(id, owner, closing(id));
        let world = WorldScope::write_guard();
        let (said, heard) = std::sync::mpsc::channel();
        std::thread::spawn(move || {
            let _ready = ready_on_this_thread();
            said.send(()).unwrap();
            server.boot_player(NetSlot::Client(5), true, false);
            said.send(()).unwrap();
        });
        heard.recv().unwrap();
        std::thread::sleep(std::time::Duration::from_millis(100));
        assert!(heard.try_recv().is_err(), "the boot did not wait for the World");
        assert_eq!(send_to_slot(id, seat(3)), NetSlot::from_wire(5), "the boot took the seat before it had the World");
        comms_delete(id);
        heard.recv_timeout(std::time::Duration::from_secs(20)).expect("the boot still waits");
        assert_eq!(send_to_slot(id, seat(3)), None);
        drop(world);
    }

    #[test]
    fn a_closed_session_stays_current_until_cleared_and_finds_nothing() {
        let mut table = Sessions { next: NonZeroUsize::MIN, current: None, live: BTreeMap::new() };
        let comms = new_comms();
        let shared = Arc::new(SharedWorld::default());
        let first = table.insert(comms.clone(), Role::Client(client_record()), &shared, None);
        table.current = Some(first);
        table.live.remove(&first);
        assert_eq!(table.current, Some(first));
        assert!(!table.live.contains_key(&first));
        let second = table.insert(comms.clone(), Role::Client(client_record()), &shared, None);
        assert_ne!(first, second);
        assert!(!table.live.contains_key(&first) && table.live.contains_key(&second));
    }

    #[test]
    fn the_constructors_set_what_the_cpp_set() {
        let mut t = server_record();
        t.load_state = 2;
        t.lag_mask = 3;
        t.has_left_game = true;
        t.fast_selection[16] = 9;
        t.is_executing_selection = true;
        server_members(&mut t);
        server_reset_fast(&mut t);
        assert_eq!(
            (t.load_state, t.lag_mask, t.has_left_game, t.fast_selection, t.is_executing_selection),
            (0, 0, false, [0; PlayerId::MAX_SLOTS], false)
        );
        let mut c = client_record();
        c.was_booted = true;
        c.fast_selection_id = 4;
        c.fast_selection[16] = 9;
        client_members(&mut c);
        client_reset_fast(&mut c);
        assert_eq!(c.fast_selection, [0; PlayerId::MAX_SLOTS]);
        assert_eq!(
            (c.ui_slot_number, c.allow_server_migration, c.was_booted, c.fast_selection_id),
            (0xff, true, false, 0)
        );
    }

    #[test]
    fn the_free_slot_is_the_first_empty_below_the_maximum() {
        assert_eq!(free_player_slot(4, |i| i < 2), 2);
        assert_eq!(free_player_slot(4, |_| true), 0xff);
        assert_eq!(free_player_slot(0, |_| false), 0xff);
        assert_eq!(free_player_slot(3, |_| false), 0);
    }

    #[test]
    fn the_removal_s_number_is_the_engine_s() {
        assert_eq!(CONNECTION_REMOVED_BY_HOST, 5);
    }
}
