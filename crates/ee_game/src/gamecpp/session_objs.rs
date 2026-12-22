//! The game's lock-step server and client objects' own bodies (were EEServer.cpp's and EEClient.cpp's members): the
//! constructors' members and locks, the destructors, the fast selection's reset, the session's frame
//! (`EESession`), a client's connection request, the connection response sent to a slot, a refused client, a slot's
//! full player information, a ping statistic, the first free player slot, the warning sounds, a transfer's progress.
//! The C++ calls and members were one-statement cases of EEServer.cpp's `EECore11OpC2` (the file went in game core
//! round 24: they are server_direct.rs').
//!
//! Network code: a single-player game makes a server (the constructor, the destructor) but sends nothing; the rest
//! only a LAN game (the lead's gates) runs.

use ee_base::fs::FileHandle;
use std::collections::BTreeMap;
use std::num::NonZeroUsize;
use std::sync::{Mutex, MutexGuard};

use ee_sim::netmsg::session::{self as logic, client_record, server_record};
use ee_sim::world::game_hooks::SharedWorld;
use parking_lot::ReentrantMutex;
use std::sync::{Arc, Weak};

use super::entry::{BuildIdentity, UNSUMMED_IDENTITY};
use super::net::Net;
use super::server::SS_SLOT_NONE;
use super::server_direct as sd;
use super::wstr;
use super::P;
use crate::app::game_options::EeAppOptionsPlayerFields;
use crate::lle::nemsg;
use crate::sim_world::{Closing, WorldCell};
use ee_net::net::client::ConnectionState;
use ee_net::net::comms::Comms;
use ee_net::net::ffi_client::ClientHandle;
use ee_net::net::ffi_server::{NetworkGame, ServerHandle};

/// `kConnectionRemovedByHost` (rust/net/msgid.h; EEServer.cpp asserts it).
const CONNECTION_REMOVED_BY_HOST: i64 = 5;

/// What a server knows of its clients' slots (were EEServer's `mSendToSlots` and `mBehindFirewall`, `std::map`s).
#[derive(Default)]
pub(crate) struct Seats {
    /// The network slot of each lobby slot.
    send_to: BTreeMap<u8, u8>,
    /// Whether the client of each network slot is behind a firewall.
    firewalled: BTreeMap<u8, bool>,
}

impl Seats {
    /// EEServer::GetSendToSlot: a lobby slot's network slot, 0xff when none.
    pub(super) fn send_to(&self, lobby: u8) -> u8 {
        self.send_to.get(&lobby).copied().unwrap_or(0xff)
    }

    /// EEServer::GetLobbySlot: the first lobby slot (in slot order) that uses a network slot, 0 when none.
    fn lobby_slot(&self, send_to: u8) -> u8 {
        self.send_to.iter().find(|(_, &v)| v == send_to).map_or(0, |(&k, _)| k)
    }

    /// The host's own connection request empties the lobby's slots; the firewall flags stay.
    pub(super) fn clear_slots(&mut self) {
        self.send_to.clear();
    }

    /// A lobby slot's network slot, unless it has one already.
    pub(super) fn insert(&mut self, lobby: u8, send_to: u8) {
        self.send_to.entry(lobby).or_insert(send_to);
    }

    pub(super) fn erase(&mut self, lobby: u8) {
        self.send_to.remove(&lobby);
    }

    /// A client's firewall flag, unless the slot has one already.
    fn set_firewalled(&mut self, slot: u8, flag: bool) {
        self.firewalled.entry(slot).or_insert(flag);
    }

    /// A slot's firewall flag. Reading a slot that has none settles it as false.
    pub(super) fn firewalled(&mut self, slot: u8) -> bool {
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

/// The network slot of a lobby slot on this session's server, 0xff when it has none or is no server.
pub(super) fn send_to_slot(server: SessionId, lobby: u8) -> u8 {
    with_seats(server, |seats| seats.send_to(lobby)).unwrap_or(0xff)
}

/// [`send_to_slot`] on the current session.
pub(crate) fn current_send_to_slot(lobby: u8) -> u8 {
    current().map_or(0xff, |server| send_to_slot(server, lobby))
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
    Server(Weak<ee_net::net::server::Server<ee_net::net::ffi_server::SvFfiHost>>),
    Client(Weak<ee_net::net::client::Client<ee_net::net::ffi_client::ClFfiHost>>),
    #[cfg(test)]
    Probe(Arc<dyn Fn(ee_sim::ids::SavedUnitId) + Send + Sync>),
}

fn replant_message(unit_id: ee_sim::ids::SavedUnitId) -> usize {
    super::mrecord::new_record(
        ee_sim::message_ids::EEMessageID::kMessageReplantFarms as u8,
        &[super::mrecord::EeGamecppMrValue::integer(i64::from(unit_id.raw()))],
    )
}

impl FarmTransport {
    /// Keep playback filtering in RecPlay::process and the client send path.
    /// Skipping client admission here would also skip its input throttle.
    pub(crate) fn propose_replant(&self, unit_id: ee_sim::ids::SavedUnitId) {
        // Both transports consume the record, even on rejection. Allocate
        // only once the owning transport has been retained for the call.
        let message = || replant_message(unit_id);
        match self {
            Self::Server(weak) => {
                if let Some(server) = weak.upgrade() {
                    server.process_local_user_input(message(), 0xff);
                }
            }
            Self::Client(weak) => {
                if let Some(client) = weak.upgrade() {
                    // (one the throttle drops has been given back)
                    client.process_user_input(message(), 0xff, false).ok();
                }
            }
            #[cfg(test)]
            Self::Probe(probe) => probe(unit_id),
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
        use ee_net::net::server::OwnedMessage;
        use ee_sim::ids::SavedUnitId;
        let Some(FarmTransport::Server(weak)) = self.capture() else { return };
        let Some(server) = weak.upgrade() else { return };
        let messages =
            ids.into_iter().map(|id| OwnedMessage::new(replant_message(SavedUnitId::new(id)), nemsg::release));
        server.restore_local_inputs(messages.collect());
    }

    pub(super) fn pending_replants(&self) -> Vec<u32> {
        let Some(FarmTransport::Server(weak)) = self.capture() else { return Vec::new() };
        let Some(server) = weak.upgrade() else { return Vec::new() };
        let kind = ee_sim::message_ids::EEMessageID::kMessageReplantFarms as u8;
        let mut ids = server.pending_local_values(kind, 1);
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

impl SessionId {
    /// The id the screens and the fixture pass as a number (none for 0).
    pub(crate) fn from_raw(raw: usize) -> Option<Self> {
        NonZeroUsize::new(raw).map(Self)
    }

    pub(crate) fn raw(self) -> usize {
        self.0.get()
    }
}

struct Session {
    owner: Option<&'static crate::sim_world::WorldCell>,
    world: Weak<SharedWorld>,
    farms: Option<Arc<FarmTransport>>,
    net: Net,
    role: Role,
    locks: SessionLocks,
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
            locks: SessionLocks::new(),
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

pub(super) fn with_replies<R>(server: SessionId, edit: impl FnOnce(&mut LoadingReplies) -> R) -> Option<R> {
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

/// The current session's server fields. The caller has checked that this machine hosts it.
pub(crate) fn with_current_server<R>(f: impl FnOnce(&mut EeGamecppServerTail) -> R) -> R {
    with_server_tail(current().expect("a current session"), f)
}

/// The current session's client fields. The caller has checked that this machine joined it.
pub(crate) fn with_current_client<R>(f: impl FnOnce(&mut EeGamecppClientTail) -> R) -> R {
    with_client_tail(current().expect("a current session"), f)
}

/// The constructor's members (the votes, the loads, the lag mask, the flags), in the C++'s order.
pub fn server_members(t: &mut EeGamecppServerTail) {
    t.mVoteEdict = 0;
    t.mVoted = [false; 256];
    t.mYesVotes = 0;
    t.mNoVotes = 0;
    t.mNumVotes = 0;
    t.mNumLoadResponses = 0;
    t.mLoadState = 0;
    t.mNumDroppedLoaders = 0;
    t.mHasLeftGame = false;
    t.mLagMask = 0;
    t.mIsMigrating = false;
}

/// ResetFastSelection: no selection executing, id 0, empty table.
pub fn server_reset_fast(t: &mut EeGamecppServerTail) {
    t.mIsExecutingSelection = false;
    t.mU348 = 0;
    t.mFastSelectionID = 0;
    t.mFastSelection = [0; 16];
}

/// The client's constructor's members: no lobby slot yet, server migration allowed.
pub fn client_members(t: &mut EeGamecppClientTail) {
    t.mUISlotNumber = 0xff;
    t.mHasLeftGame = false;
    t.mIsMigrating = false;
    t.mAllowServerMigration = true;
    t.mIgnoreConnectionTimeout = false;
    t.mIsServerLost = false;
    t.mHasLoaded = false;
    t.mServerLostAfterLoading = false;
    t.mWasBooted = false;
}

/// EEClient::ResetFastSelection.
pub fn client_reset_fast(t: &mut EeGamecppClientTail) {
    t.mIsExecutingSelection = false;
    t.mUF2 = 0;
    t.mFastSelectionID = 0;
    t.mFastSelection = [0; 16];
}

/// The first player index below `max` whose world player is NULL (`present(i)` false), else 0xff.
pub fn free_player_slot(max: u8, mut present: impl FnMut(u8) -> bool) -> u8 {
    (0..max).find(|&i| !present(i)).unwrap_or(0xff)
}

// Never borrow the mutable communications record to acquire a lock. The
// network threads share these sections and stop before their removal.
#[derive(Clone, Copy, Eq, Ord, PartialEq, PartialOrd)]
pub(super) enum SessionLock {
    Fast,
    Search,
    Attempt,
}

type SessionLocks = BTreeMap<SessionLock, Arc<ReentrantMutex<()>>>;

fn install_locks(key: SessionId, kinds: &[SessionLock]) {
    let mut table = sessions();
    let locks = &mut table.live.get_mut(&key).expect("new session").locks;
    for &kind in kinds {
        let previous = locks.insert(kind, Arc::new(ReentrantMutex::new(())));
        assert!(previous.is_none());
    }
}

fn remove_locks(key: SessionId) {
    if let Some(session) = sessions().live.get_mut(&key) {
        session.locks.clear();
    }
}

pub(super) type SectionGuard = parking_lot::ArcReentrantMutexGuard<parking_lot::RawMutex, parking_lot::RawThreadId, ()>;

pub(super) fn session_lock(key: SessionId, kind: SessionLock) -> SectionGuard {
    // Release the table before waiting. The guard retains this exact lock
    // even if a callback retires the session or replaces its transport.
    let section = sessions().live.get(&key).and_then(|s| s.locks.get(&kind).cloned()).expect("session lock is live");
    section.lock_arc()
}

/// EEServer's constructor body: the members, the fast selection, the three locks (search, fast selection, attempt).
fn server_init(s: SessionId) {
    with_server_tail(s, |t| {
        server_members(t);
        server_reset_fast(t);
    });
    with_seats(s, |seats| *seats = Seats::default());
    install_locks(s, &[SessionLock::Search, SessionLock::Fast, SessionLock::Attempt]);
}

/// EEServer's destructor body: the threads stopped, the three locks released.
fn server_drop(s: SessionId) {
    if let Some(server) = handles(s).server {
        server.stop_threads().ok();
    }
    remove_locks(s);
    with_seats(s, |seats| *seats = Seats::default());
}

/// EEClient's constructor body: the members, the fast selection, the lock.
fn client_init(c: SessionId) {
    with_client_tail(c, |t| {
        client_members(t);
        client_reset_fast(t);
    });
    install_locks(c, &[SessionLock::Fast]);
}

/// EEClient's destructor body.
fn client_drop(c: SessionId) {
    if let Some(client) = handles(c).client {
        client.stop_threads().ok();
    }
    remove_locks(c);
}

/// The network plug-in of the session about to be made.
fn network_session() -> Arc<ee_net::net::protocol::Plugin> {
    ee_net::net::protocol::current().expect("the network engine runs").begin_session()
}

/// Allocate the server before installing its network callbacks. `network`: how others join (None: a single player
/// game, which opens no socket).
pub fn server_new(
    name: &[u8],
    network: Option<NetworkGame>,
    ct: u32,
    pt: u32,
    world_cell: &'static crate::sim_world::WorldCell,
) {
    // an Internet game's relay, chosen at its launch (or the LAN's sockets back after one)
    let plugin = network_session();
    let comms = Arc::new(Comms::new(ct));
    let owner = world_cell;
    let (id, recording) = create_session(
        owner,
        comms.clone(),
        Role::Server(Box::new(server_record()), LoadingReplies::default(), Seats::default()),
    );
    let (max_pts, min_pts, pt_thresh, max_ct, ct_up, ct_down) = super::global_objects::with_settings(|p| {
        (
            p.mMaxPTsPerSecond as u32,
            p.mMinPTsPerSecond as u32,
            100.0f32 / p.mPTRateTuningThreshold as f32,
            p.mMaxCTSendInterval as u32,
            p.mCTSendIntervalStepUp as u32,
            p.mCTSendIntervalStepDown as u32,
        )
    });
    let name_bytes = ee_base::ustring::until_nul(name);
    let server = ServerHandle::new_game(
        plugin,
        Box::new(GameServer(id, owner, closing(id))),
        Box::new(nemsg::GameQueue),
        nemsg::message_io(owner, recording, closing(id)),
        comms,
        16,
        0x15e,
        0x3c,
        max_pts,
        min_pts,
        pt_thresh,
        max_ct,
        ct_up,
        ct_down,
        ct as u32,
        pt as u32,
        name_bytes,
        network,
    );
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
    let plugin = network_session();
    let comms = Arc::new(Comms::new(0));
    let owner = world_cell;
    let (id, recording) = create_session(owner, comms.clone(), Role::Client(client_record()));
    let client = ClientHandle::new(
        plugin,
        Box::new(GameClient(id, owner, closing(id))),
        Box::new(nemsg::GameQueue),
        nemsg::message_io(owner, recording, closing(id)),
        comms,
    );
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
pub fn ee_gamecpp_client_reset_fast() {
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
        let _guard = super::WorldReadGuard::acquire();
        sim_world.advance_start_draw(&shared);
    }

    fn session(&mut self) -> logic::Session<'_, Self> {
        let server = self.server;
        logic::Session::new(self, server)
    }

    pub(super) fn new(comms: SessionId, server: bool) -> Self {
        let incoming = logic::LobbyPlayer { fields: crate::app::game_options::player_default(), name: Vec::new() };
        Self { comms, server, incoming, version: Vec::new() }
    }
}

/// A client's connection request (firewall flag, version, name, binary checksum) on the server: its player (team 0,
/// human, the default citizens, no ping, not ready), its firewall flag, then the request checked and answered
/// (ProcessConnectionRequest); the request released.
pub(super) fn take_connection_request(server: SessionId, request: P, sim_world: &ee_sim::World) {
    let mut frame = Frame::new(server, true);
    let incoming = &mut frame.incoming;
    incoming.name = crate::lle::netrecord::string(request, 2);
    incoming.fields.mTeam = 0;
    incoming.fields.mType = 1;
    incoming.fields.mStartingCitizens = citizens_default();
    incoming.fields.mPing = 0.0;
    incoming.fields.mIsReady = false;
    let origin = crate::lle::nemsg::originating_slot(request);
    let behind_firewall = crate::lle::netrecord::value(request, 0) != 0;
    with_seats(server, |seats| seats.set_firewalled(origin, behind_firewall));
    frame.version = crate::lle::netrecord::string(request, 1);
    let checksum = crate::lle::netrecord::value(request, 3) as u32;
    logic::connection_request(&mut frame.session(), i64::from(origin), i64::from(checksum), sim_world);
    crate::lle::nemsg::release(request);
}

/// The connection response (error, send-to slot, lobby slot) sent to `slot` from the server's, the slot forgotten
/// after it when `unregister`.
pub(super) fn send_connection_response(
    server: SessionId,
    slot: i64,
    error: i64,
    send_to: i64,
    ui_slot: i64,
    unregister: bool,
) {
    let response = sd::new_connection_response(server, error, send_to, ui_slot);
    crate::lle::nemsg::set_originating_slot(response as usize, SLOT_SERVER);
    if let Some(engine) = handles(server).server {
        super::net::connection_response(engine, response, slot as u8, unregister);
    } else {
        crate::lle::nemsg::release(response);
    }
}

/// A lobby slot's player options sent to everyone (a copy of the plain members and the name; the loaded type, the
/// local flag and the transfer id as a new player has them), then the slot's line refreshed.
pub(crate) fn send_full_player_information(server: SessionId, options: P) {
    let from = crate::gamecpp::records::options_player(options);
    let player = EeAppOptionsPlayerFields {
        mType: from.mType,
        mColor: from.mColor,
        mTeam: from.mTeam,
        mStartingCitizens: from.mStartingCitizens,
        mPing: from.mPing,
        mIsReady: from.mIsReady,
        mSlot: from.mSlot,
        mB36: from.mB36,
        mEngine: from.mEngine,
        mComputerDifficulty: from.mComputerDifficulty,
        ..crate::app::game_options::player_default()
    };
    let name = wstr::bytes(sd::player_name_of(options));
    let info = super::mrecord::new_full_player(&player, &name);
    handles(server).local_input(info, SS_SLOT_NONE as u8).ok();
    super::msg_direct::ui_lobby_update_player(i64::from(player.mSlot), 8);
}

/// `EENewFullPlayer(player, player.mName)`: a lobby slot player's message.
pub fn new_player_info(player: P) -> P {
    let name = wstr::bytes(sd::player_name_of(player));
    let fields = crate::gamecpp::records::options_player(player);
    super::mrecord::new_full_player(&fields, &name)
}

/// Send the removal response and unregister the network slot before refreshing the lobby.
#[cfg(not(test))]
pub(crate) fn refuse_slot(server: SessionId, slot: u8) {
    let send_to = send_to_slot(server, slot);
    send_connection_response(server, i64::from(send_to), CONNECTION_REMOVED_BY_HOST, SS_SLOT_NONE, 0xff, true);
    with_seats(server, |seats| seats.erase(slot));
}

/// A human slot's connection quality sent to everyone (under the options' read lock).
pub(super) fn send_ping_stat(
    server: SessionId,
    player: i64,
    ping: f32,
    shared: &ee_sim::world::game_hooks::SharedWorld,
) {
    let options = super::records::lobby_options_ptr(shared);
    let lock = super::ts_lock(super::global_objects::options_lock(options));
    lock.read_lock();
    // SAFETY: the options' slot's plain members, read under the lock
    let kind = crate::gamecpp::records::options_player(super::global_objects::opt_slot(options, player as u32)).mType;
    if kind == 1 || kind == 2 {
        // kMessageUpdatePingStat {(unsigned char) player, the ping (a float)} to the server's local input
        let values = [
            super::mrecord::EeGamecppMrValue::integer(player as u8 as i64),
            super::mrecord::EeGamecppMrValue {
                floats: [ping, 0.0, 0.0],
                is_float: true,
                ..super::mrecord::EeGamecppMrValue::integer(0)
            },
        ];
        let message =
            super::mrecord::new_record(ee_sim::message_ids::EEMessageID::kMessageUpdatePingStat as u8, &values);
        handles(server).local_input(message, 0xff).ok();
    }
    lock.read_unlock();
}

/// EEServer::HandleXferStatus: a file transfer's progress sent for the lobby slot of the network slot.
fn server_xfer_status(server: SessionId, slot: u8, percent: u8, xfer_id: u32, status: u8) {
    let player = with_seats(server, |seats| seats.lobby_slot(slot)).unwrap_or(0) as i64;
    // ProcessLocalUserInput(new NEMRecord(kNetMessageXferStatus, {player, percent, id, status}), kSlotNone)
    let values = [player as u8 as u32, percent as u32, xfer_id, status as u32];
    let message = crate::lle::nemsg::make_fixed(ee_net::msgid::NEMessageID::kNetMessageXferStatus as u8, &values);
    handles(server).local_input(message, 0xff).ok();
}

// ---- the engine's calls out to the game (were NESynchronousServer::GameHost<EEServer>,
// GameMessageManagerHost<EEServer> and EEClient::Host over EEServer's and EEClient's one-line members)

/// Each entry owns its scratch player registers through nested session calls.
pub(crate) fn boot(server: SessionId, slot: i64, booted: bool, exiting: bool) {
    logic::boot(&mut Frame::new(server, true).session(), slot, booted, exiting);
}
pub(crate) fn reconnect_wait_timed_out(server: SessionId, sim_world: &ee_sim::World) {
    logic::reconnect_wait_timed_out(&mut Frame::new(server, true).session(), sim_world);
}
pub(super) fn send_slot_info(server: SessionId, sim_world: &ee_sim::World) {
    logic::send_slot_info(&mut Frame::new(server, true).session(), sim_world);
}

/// `IsPlayerPresent`: a world player index that holds a player.
fn player_present(player: u8, sim_world: &ee_sim::World) -> bool {
    let shared = &sim_world.shared;
    (player as u32) < crate::gamecpp::records::world_rts(shared).mNumPlayers
        && crate::gamecpp::records::player_at(shared, player as usize) != 0
}

/// `gWorldTable.GetLongValue(kWorldStartingCitizensDefault)`.
pub fn citizens_default() -> u32 {
    let row = ee_data::world_constants::EEWorldConstant::kWorldStartingCitizensDefault as u32;
    crate::gamecpp::database::data().entry(row).mLongValue as u32
}

/// `kSlotServer`.
pub const SLOT_SERVER: u8 = 0xfe;

/// `GetPlayerSendToSlot`: a world player's network slot, 0xff when the player is not present.
pub fn player_send_to_slot(player: u8, sim_world: &ee_sim::World) -> u8 {
    if player_present(player, sim_world) {
        super::records::player_rts(crate::gamecpp::records::player_at(&sim_world.shared, player as usize), sim_world)
            .mSlot
    } else {
        0xff
    }
}

/// `ExecuteRemovePlayer` on the current session (the server's or the client's): a player left.
pub fn remove_player(player: u8, booted: bool, out_of_synch: bool, exiting: bool, sim_world: &mut ee_sim::World) {
    let comms = current().expect("a current session");
    let server = handles(comms).is_server();
    let mut frame = Frame::new(comms, server);
    if server {
        logic::server_remove(&mut frame.session(), i64::from(player), booted, out_of_synch, exiting, sim_world);
    } else {
        logic::client_remove(&mut frame.session(), i64::from(player), out_of_synch, exiting, sim_world);
    }
}

/// The server's and its message manager's calls out to the game (were `EEServer`'s members): the session's members
/// and logic, the messages and the transfer files.
struct GameServer(SessionId, &'static WorldCell, Closing);

fn server_field(message: usize, index: u32) -> u32 {
    // Orders and transport records share a header, but their fields live in
    // separate stores. A pending granary order is a game record.
    if nemsg::is_game(message) {
        super::mrecord::word(message, index)
    } else {
        nemsg::value(message, index) as u32
    }
}

impl ee_net::net::ffi_server::ServerServices for GameServer {
    fn msg_type(&self, m: usize) -> u8 {
        nemsg::message_type(m)
    }
    fn msg_set_slot(&self, m: usize, originating: bool, slot: u8) {
        nemsg::set_slot(m, originating, slot);
    }
    fn msg_flag(&self, m: usize, flag: ee_net::net::server::MsgFlag) -> bool {
        use ee_net::net::server::MsgFlag as F;
        match flag {
            F::CanSendWhilePaused => nemsg::can_send_while_paused(m),
            F::IsAvailableToSend => nemsg::is_available_to_send(m, &self.1.shared()),
        }
    }
    fn msg_slot(&self, m: usize) -> u8 {
        nemsg::originating_slot(m)
    }
    fn msg_get(&self, m: usize, i: u32) -> u32 {
        server_field(m, i)
    }
    fn msg_add_input(&self, tick: usize, input: usize) -> bool {
        nemsg::add_input(tick, input)
    }
    fn msg_set_s2aw_id(&self, m: usize, id: u32) {
        nemsg::set_s2aw_id(m, id);
    }
    fn msg_is_response(&self, sent: usize, resp: usize) -> bool {
        nemsg::is_response(sent, resp)
    }
    fn new_response(&self, kind: u8, sent: usize) -> usize {
        nemsg::new_response(self.0, kind, sent)
    }
    /// a transfer's file spec, the manager's own copy (FSFileSpec's copy constructor: the names, closed, read)
    fn file_clone(&self, spec: FileHandle) -> FileHandle {
        sd::file_clone(spec)
    }
    fn file_free(&self, f: FileHandle) {
        sd::file_free(f);
    }
    fn file_is_open(&self, f: FileHandle) -> bool {
        f.is_open()
    }
    fn file_open(&self, f: FileHandle) -> bool {
        f.open(1).is_ok()
    }
    fn file_close(&self, f: FileHandle) {
        let _ = f.close();
    }
    fn file_length(&self, f: FileHandle) -> u32 {
        f.length().unwrap_or(0)
    }
    fn boot_player(&self, slot: u8, was_booted: bool, game_is_exiting: bool) {
        boot(self.0, i64::from(slot), was_booted, game_is_exiting);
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
        with_server_tail(self.0, |t| t.mIsMigrating)
    }
    fn before_removing_players(&self) {}
    fn handle_reconnect_wait_timed_out(&self) {
        self.1.inspect_until(&self.2, |sim_world| reconnect_wait_timed_out(self.0, sim_world));
    }
    fn player_send_to_slot(&self, player: u8) -> u8 {
        // The game asks for this from inside its own edits too: never enter the World here.
        self.1.present.send_slot(player)
    }
    fn filter_player_input(&self, m: usize) -> bool {
        logic::filter_input(&mut Frame::new(self.0, true).session(), m as u64, |edit| {
            // The host joins through the local input filter. A remote join
            // already holds the tick lock while waiting for this same world.
            let passed = if nemsg::message_type(m) == ee_net::net::server::MSG_CLIENT_CONNECTION_REQUEST {
                let server = handles(self.0).server;
                server.and_then(|s| s.with_communications_tick(|| self.1.command_until(&self.2, edit))).flatten()
            } else {
                self.1.command_until(&self.2, edit)
            };
            passed.unwrap_or_else(|| {
                nemsg::release(m);
                false
            })
        })
    }
    fn prepare_local_input(&self, m: usize) {
        logic::prepare_input(&mut Frame::new(self.0, true).session(), m as u64, |edit| {
            self.1.command_until(&self.2, edit);
        })
    }
    fn is_player_present(&self, player: u8) -> bool {
        // The caller can hold the communications tick lock: never wait for the World here.
        self.1.present.has(player)
    }
    fn report_laggers(&self, slots: &[u8], warning: bool) {
        // The broadcast includes the host, whose system message handler
        // needs a fresh command after both the inspection and guard end.
        super::net::before_local_delivery(|| {
            self.1.inspect_until(&self.2, |sim_world| {
                ee_sim::netmsg::session::report_laggers(&mut Frame::new(self.0, true), slots, warning, sim_world);
            });
        })
    }
    fn process_system_message(&self, m: usize) {
        // The handler releases these two kinds: ask before it runs.
        use ee_net::net::server::{MSG_CLIENT_CONNECTION_REQUEST, MSG_CLIENT_DISCONNECTION_NOTIFICATION};
        let released =
            matches!(nemsg::message_type(m), MSG_CLIENT_CONNECTION_REQUEST | MSG_CLIENT_DISCONNECTION_NOTIFICATION);
        let handled = self.1.command_until(&self.2, |sim_world| {
            logic::system_message(&mut Frame::new(self.0, true).session(), m as u64, sim_world);
        });
        if handled.is_none() && released {
            nemsg::release(m);
        }
    }
    fn xfer_status(&self, slot: u8, percent: u8, id: u32, status: u8) {
        server_xfer_status(self.0, slot, percent, id, status);
    }
}

/// The client's calls out to the game (were `EEClient`'s members): the session's members and logic, the messages
/// and the received transfer file.
struct GameClient(SessionId, &'static WorldCell, Closing);

impl ee_net::net::ffi_client::ClientServices for GameClient {
    fn xfer_export_size(&self) -> u32 {
        nemsg::xfer_export_size()
    }
    fn msg_type(&self, m: usize) -> u8 {
        nemsg::message_type(m)
    }
    fn msg_flag(&self, m: usize, flag: ee_net::net::client::MsgFlag) -> bool {
        use ee_net::net::client::MsgFlag as F;
        match flag {
            F::CountsTowardsPlayerInputThrottle => nemsg::counts_towards_throttle(m),
            F::CanSendWhilePaused => nemsg::can_send_while_paused(m),
            F::IsAvailableToSend => nemsg::is_available_to_send(m, &self.1.shared()),
        }
    }
    fn msg_set_slot(&self, m: usize, originating: bool, slot: u8) {
        nemsg::set_slot(m, originating, slot);
    }
    fn msg_get(&self, m: usize, i: u32) -> usize {
        nemsg::value(m, i)
    }
    fn msg_add_input(&self, response: usize, input: usize) -> bool {
        nemsg::add_input(response, input)
    }
    fn file_close(&self, f: FileHandle) {
        let _ = f.close();
    }
    fn file_delete(&self, f: FileHandle) {
        let _ = f.delete();
    }
    /// the transfer's file spec (CreateXferFile's)
    fn file_free(&self, f: FileHandle) {
        sd::file_free(f);
    }
    /// a server migration in progress
    fn is_playback_recording_session(&self) -> bool {
        with_client_tail(self.0, |t| t.mIsMigrating)
    }
    /// the network adapter preference (gNetworkAdapter)
    fn connect_timeout(&self) -> u32 {
        super::global_objects::with_settings(|p| p.mNetworkAdapter as u32)
    }
    fn client_slot(&self) -> u8 {
        with_client_tail(self.0, |t| t.mUISlotNumber)
    }
    fn ignore_connection_timeout(&self) -> bool {
        with_client_tail(self.0, |t| t.mIgnoreConnectionTimeout)
    }
    fn set_connection_state(&self, state: ConnectionState) {
        // `EEClient::SetConnectionState`'s numbers
        let state = match state {
            ConnectionState::Failed => 0,
            ConnectionState::Connecting => 1,
            ConnectionState::Connected => 2,
        };
        logic::connection_state(&mut Frame::new(self.0, false).session(), state);
    }
    fn handle_message(&self, m: usize) {
        self.1.command_until(&self.2, |sim_world| {
            logic::client_message(&mut Frame::new(self.0, false).session(), m as u64, sim_world);
        });
    }
    fn handle_user_input(&self, m: usize) {
        logic::prepare_input(&mut Frame::new(self.0, false).session(), m as u64, |edit| {
            self.1.command_until(&self.2, edit);
        })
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
        super::server::ee_gamecpp_client_timeout_warning(remaining);
    }
}

#[cfg(test)]
mod tests {
    use super::super::server::SS_SLOT_SERVER;
    use super::*;

    fn new_comms() -> Arc<Comms> {
        Arc::new(Comms::new(0))
    }

    #[test]
    fn selection_locks_are_recursive_and_scoped_to_one_session() {
        let [first, second] = [(), ()].map(|()| {
            let (key, _) = create_session(crate::sim_world::cell(), new_comms(), Role::Client(client_record()));
            install_locks(key, &[SessionLock::Fast]);
            key
        });
        let weak = Arc::downgrade(&sessions().live[&first].locks[&SessionLock::Fast]);
        let outer = session_lock(first, SessionLock::Fast);
        let inner = session_lock(first, SessionLock::Fast);
        let other = session_lock(second, SessionLock::Fast);
        remove_locks(first);
        drop(inner);
        let retained = weak.upgrade().expect("outer guard retains the retired section");
        let contender = retained.clone();
        assert!(std::thread::spawn(move || contender.try_lock().is_none()).join().unwrap());
        drop(outer);
        assert!(std::thread::spawn(move || retained.try_lock().is_some()).join().unwrap());
        assert!(weak.upgrade().is_none());
        drop(other);
        for key in [first, second] {
            sessions().live.remove(&key);
        }
    }

    #[test]
    fn the_send_to_slots_keep_the_maps_order_and_first_insert() {
        let mut seats = Seats::default();
        assert_eq!(seats.send_to(3), 0xff);
        assert_eq!(seats.lobby_slot(7), 0);
        seats.insert(5, 7);
        seats.insert(2, 7);
        seats.insert(5, 9);
        assert_eq!(seats.send_to(5), 7);
        assert_eq!(seats.lobby_slot(7), 2);
        seats.erase(2);
        assert_eq!(seats.lobby_slot(7), 5);
        seats.set_firewalled(7, true);
        seats.clear_slots();
        assert_eq!(seats.send_to(5), 0xff);
        assert!(seats.firewalled(7));
        // a slot read before its client's request keeps the answer it gave
        assert!(!seats.firewalled(8));
        seats.set_firewalled(8, true);
        assert!(!seats.firewalled(8));
    }

    #[test]
    fn the_tails_have_the_cpp_offsets() {
        assert_eq!(std::mem::offset_of!(EeGamecppServerTail, mVoteEdict), 256);
        assert_eq!(std::mem::offset_of!(EeGamecppServerTail, mLagMask), 262);
        assert_eq!(std::mem::offset_of!(EeGamecppServerTail, mNumVotes), 264);
        assert_eq!(std::mem::offset_of!(EeGamecppServerTail, mNumDroppedLoaders), 267);
        assert_eq!(std::mem::offset_of!(EeGamecppServerTail, mFastSelection), 268);
        assert_eq!(std::mem::offset_of!(EeGamecppServerTail, mU348), 284);
        assert_eq!(std::mem::offset_of!(EeGamecppServerTail, mHasLeftGame), 288);
        assert_eq!(std::mem::offset_of!(EeGamecppClientTail, mUISlotNumber), 1);
        assert_eq!(std::mem::offset_of!(EeGamecppClientTail, mUF2), 18);
        assert_eq!(std::mem::offset_of!(EeGamecppClientTail, mIsExecutingSelection), 20);
        assert_eq!(std::mem::offset_of!(EeGamecppClientTail, mWasBooted), 27);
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
            assert_eq!(t.mUISlotNumber, 0);
            assert!(!t.mAllowServerMigration);
        });
        assert_eq!(with_server_tail(server, |t| t.mVoted), [false; 256]);
        with_seats(server, |seats| seats.insert(1, 4)).expect("a server has seats");
        assert_eq!((send_to_slot(server, 1), send_to_slot(client, 1)), (4, 0xff));
        assert_eq!(with_replies(client, |_| ()), None);
        assert_eq!(with_replies(server, |_| ()), Some(()));
        sessions().live.remove(&server);
        assert_eq!(with_replies(server, |_| ()), None);
        assert_eq!(send_to_slot(server, 1), 0xff);
        sessions().live.remove(&client);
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
        let kind = ee_sim::message_ids::EEMessageID::kMessageReplantFarms as u8;
        let m = new_record(kind, &[EeGamecppMrValue::integer(0x8000_0002)]);
        let id = server_field(m, 1);
        nemsg::release(m);
        assert_eq!(id, 0x8000_0002);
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
        std::thread::spawn(move || with_client_tail(first, |t| t.mHasLeftGame = true)).join().unwrap();
        assert!(with_client_tail(first, |t| t.mHasLeftGame));
        sessions().live.remove(&first);
        let (next, _) = create_session(crate::sim_world::cell(), comms.clone(), Role::Client(client_record()));
        assert_ne!(first, next);
        assert!(begin_close(first).is_none());
        assert!(handles(first).comms.is_none());
        assert!(!with_client_tail(next, |t| t.mHasLeftGame));
        sessions().live.remove(&next);
    }

    /// Each player who leaves (or joins) sends such a message, and its handler is the last to use it.
    #[test]
    fn a_notice_is_released_once_whether_or_not_its_session_still_handles_it() {
        use ee_net::net::ffi_server::ServerServices;
        let owner: &'static _ = Box::leak(Box::new(WorldCell::isolated()));
        let role = Role::Server(Box::new(server_record()), LoadingReplies::default(), Seats::default());
        let (id, _) = create_session(owner, new_comms(), role);
        let server = GameServer(id, owner, closing(id));
        let notice = || nemsg::make_fixed(ee_net::net::server::MSG_CLIENT_DISCONNECTION_NOTIFICATION, &[0]);
        let handled = notice();
        server.process_system_message(handled);
        assert!(!crate::lle::netrecord::is_live(handled));
        server.2.close();
        let refused = notice();
        server.process_system_message(refused);
        assert!(!crate::lle::netrecord::is_live(refused));
        sessions().live.remove(&id);
    }

    /// The host leaves, or an edict's last vote comes in: the game has the World and sends to every player.
    #[test]
    fn the_server_finds_a_players_slot_while_its_caller_edits_the_world() {
        use ee_net::net::ffi_server::ServerServices;
        let owner: &'static _ = Box::leak(Box::new(WorldCell::isolated()));
        let server = GameServer(SessionId::from_raw(1).unwrap(), owner, Closing::default());
        let player = owner.command(|world| {
            let mut player = Box::new(ee_sim::world::Player::new());
            player.rts.mSlot = 4;
            let player = world.register_unplaced_player(player);
            owner.edit_roster(
                |roster| {
                    roster.set_player(1, player.raw());
                    roster.set_count(2);
                },
                world,
            );
            assert_eq!(server.player_send_to_slot(1), 0xff, "a player who has just come has no slot yet");
            player
        });
        owner.command(|world| {
            assert_eq!([0, 1, 2, 200].map(|player| server.player_send_to_slot(player)), [0xff, 4, 0xff, 0xff]);
            super::super::records::with_player_mut(player, |player| player.rts.mSlot = 7, world);
        });
        assert_eq!(server.player_send_to_slot(1), 7);
        owner.command(|world| owner.edit_roster(|roster| roster.set_player(1, 0), world));
        assert_eq!(server.player_send_to_slot(1), 0xff);
    }

    /// Cancelling a join (or a restart, a load, a failed launch) deletes the session with the World held, and waits for
    /// its network threads. One that had just got a message waited for the World: neither went on.
    #[test]
    fn a_message_in_work_does_not_hold_up_the_end_of_its_session() {
        use crate::sim_world::{ready_on_this_thread, WorldScope};
        use ee_net::net::ffi_client::ClientServices;
        let _ready = ready_on_this_thread();
        let owner: &'static _ = Box::leak(Box::new(WorldCell::isolated()));
        let (id, _) = create_session(owner, Arc::new(Comms::new(0)), Role::Client(client_record()));
        let client = GameClient(id, owner, closing(id));
        let (said, heard) = std::sync::mpsc::channel();
        let world = WorldScope::write_guard();
        std::thread::spawn(move || {
            let _ready = ready_on_this_thread();
            let m = nemsg::make_fixed(ee_net::msgid::NEMessageID::kNetMessageXferStatus as u8, &[0; 4]);
            said.send(false).unwrap();
            client.handle_message(m);
            let entered = client.1.command_until(&client.2, |_| ()).is_some();
            nemsg::release(m);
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
        assert_eq!(SessionId::from_raw(first.raw()), Some(first));
        assert_eq!(SessionId::from_raw(0), None);
    }

    #[test]
    fn the_constructors_set_what_the_cpp_set() {
        let mut t = server_record();
        t.mVoted[7] = true;
        t.mVoteEdict = 3;
        t.mHasLeftGame = true;
        t.mFastSelection[15] = 9;
        t.mIsExecutingSelection = true;
        server_members(&mut t);
        server_reset_fast(&mut t);
        assert!(!t.mVoted.iter().any(|&v| v));
        assert_eq!(
            (t.mVoteEdict, t.mHasLeftGame, t.mFastSelection, t.mIsExecutingSelection),
            (0, false, [0; 16], false)
        );
        let mut c = client_record();
        c.mWasBooted = true;
        c.mFastSelectionID = 4;
        client_members(&mut c);
        client_reset_fast(&mut c);
        assert_eq!(
            (c.mUISlotNumber, c.mAllowServerMigration, c.mWasBooted, c.mFastSelectionID),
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
    fn the_slot_constants_are_the_engine_s() {
        assert_eq!((SS_SLOT_SERVER, SS_SLOT_NONE, CONNECTION_REMOVED_BY_HOST), (0xfe, 0xff, 5));
    }
}
