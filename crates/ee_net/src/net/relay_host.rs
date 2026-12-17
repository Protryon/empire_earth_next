//! The relay host: `ee_net_tcp`'s socket layer over the lobby's relay (docs/progress/lobby-protocol-plan.md, "The
//! relay", P5), so the TCP plug-in and the lockstep above it play an Internet game unchanged.
//!
//! What the plug-in does with its sockets in a game, and what each becomes here:
//! - The game channel is **datagrams**: the host publishes a datagram socket on 33334 (`publish` with the xfer flag
//!   only) and each client connects a datagram socket to it (`connect` kind 2). One datagram is one relay frame on
//!   [`StreamChannel::Game`]; the relay keeps frame boundaries, order and delivery. Incoming datagrams go to the
//!   datagram socket that asked for read events (the host's published socket, a client's connection).
//! - The transfer channel is a **stream**: the host listens on 33335, a client connects to it (`connect_for_xfer`)
//!   and the host accepts (`accept_for_xfer`). The relay has no per-stream connect, so every [`StreamChannel::Transfer`]
//!   frame starts with a tag of this layer's own: open (a client's connect: an accept pending on the host's
//!   listener), data, or close (end of stream, either way).
//! - Addresses are virtual: peer `n` is 10.88.x.y with x.y = n + 1 ([`virtual_address`]), its game datagrams come
//!   from port 33334, its transfer stream from 33335; the port offset is 0. Any name a client resolves is the host.
//! - No LAN discovery: `set_broadcast` fails (WSAEOPNOTSUPP), so the plug-in's game search and the duplicate check
//!   before a publish find nothing.
//! - A client's transfer connect waits for the host to be on the relay ([`CONNECT_TIMEOUT`]); its datagrams are
//!   held until then (the relay drops what a client sends before the host joined).
//! - The host holds its clients' frames until its game socket (and transfer listener) is made, and, once the game
//!   asks for it ([`install`]: until [`admit_peers`]), until its own connection request is in: the game's server
//!   forgets every client's seat when the host's own request arrives, so a client accepted before it would be
//!   dropped at the start.
//! - A peer leaving ends its transfer stream (`recv` returns 0, the plug-in's `UNAVAILABLE`); its datagrams stop, as
//!   with UDP, and the lockstep's own timeouts notice. The relay closing ends every stream; sends then fail.
//!
//! Sockets are entries of a table behind one lock, fed by a task pumping [`RelayEvents`] on the `ee_net` runtime;
//! writes go in order through a second task to [`RelaySender`]. Readiness follows `WSAEventSelect`: a socket's event
//! is set when it becomes readable and again after a read that leaves data behind.
//!
//! The game picks this host for a session with [`install`] (before the network session starts); see
//! [`crate::net::tokio_host::select_next_host`].

use std::cell::Cell;
use std::collections::{HashMap, VecDeque};
use std::net::Ipv4Addr;
use std::sync::{Arc, Condvar, Mutex, MutexGuard, PoisonError};
use std::time::{Duration, Instant};

use ee_lobby_api::game::Launch;
use ee_lobby_client::relay::{
    RelayConnection, RelayError, RelayEvent, RelayEvents, RelayOptions, RelaySender, StreamChannel, HOST_PEER,
    MAX_PAYLOAD,
};
use ee_net_tcp::host::{
    net16, Adapter, Host, Sock, SockAddr, EVENT_READ, E_WOULD_BLOCK, SOCK_DGRAM, SOCK_INVALID, SOCK_STREAM,
};
use tokio::sync::{mpsc, watch, Notify};

use crate::runtime::NetHandle;

/// The game's datagram port and the transfer stream's port (the plug-in's, with the relay's port offset of 0).
pub const GAME_PORT: u16 = 33334;
pub const XFER_PORT: u16 = 33335;

/// How long a client's transfer connect waits for the host to be on the relay.
pub const CONNECT_TIMEOUT: Duration = Duration::from_secs(10);

/// The virtual network, 10.88.0.0 (host order): peer `n` is this + n + 1.
const VIRTUAL_NET: u32 = 0x0a58_0000;

/// The transfer frames' tags.
const TAG_OPEN: u8 = 0;
const TAG_DATA: u8 = 1;
const TAG_CLOSE: u8 = 2;

/// Winsock error codes for `Host::last_error`.
const WSAEINVAL: u32 = 10022;
const WSAENOTSOCK: u32 = 10038;
const WSAEMSGSIZE: u32 = 10040;
const WSAEOPNOTSUPP: u32 = 10045;
const WSAENETDOWN: u32 = 10050;
const WSAECONNRESET: u32 = 10054;
const WSAENOTCONN: u32 = 10057;
const WSAETIMEDOUT: u32 = 10060;
const WSAECONNREFUSED: u32 = 10061;
const WSAEHOSTUNREACH: u32 = 10065;
const WSAHOST_NOT_FOUND: u32 = 11001;

thread_local! {
    static LAST_ERROR: Cell<u32> = const { Cell::new(0) };
}

fn fail<T>(error: u32, result: T) -> T {
    LAST_ERROR.with(|e| e.set(error));
    result
}

fn signal(events: impl IntoIterator<Item = usize>) {
    for event in events {
        let _ = crate::net::native::handles::event_set(event);
    }
}

/// Peer `peer`'s virtual IPv4 address, in network order (as `SockAddr::address`).
pub fn virtual_address(peer: u16) -> u32 {
    u32::from_ne_bytes(Ipv4Addr::from(VIRTUAL_NET + u32::from(peer) + 1).octets())
}

/// The peer of a virtual address (network order).
pub fn peer_of(address: u32) -> Option<u16> {
    let host_order = u32::from(Ipv4Addr::from(address.to_ne_bytes()));
    host_order.checked_sub(VIRTUAL_NET + 1).and_then(|n| u16::try_from(n).ok())
}

fn peer_name(peer: u16) -> String {
    format!("relay-peer-{peer}")
}

/// Copies `text` into `out` as a C string, cut to fit.
fn copy_c_string(out: &mut [u8], text: &[u8]) -> bool {
    let Some(room) = out.len().checked_sub(1) else {
        return false;
    };
    let count = text.len().min(room);
    out[..count].copy_from_slice(&text[..count]);
    out[count] = 0;
    true
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
struct SocketId(Sock);

struct Socket {
    non_blocking: bool,
    /// The event `select_event` asked for (0: none).
    event: usize,
    kind: Kind,
}

enum Kind {
    Datagram(Datagram),
    Stream(Stream),
}

#[derive(Default)]
struct Datagram {
    /// The bound port (network order), `None` before a bind.
    port: Option<u16>,
    connected: Option<SockAddr>,
    inbox: VecDeque<(Vec<u8>, SockAddr)>,
}

enum Stream {
    Unbound { port: Option<u16> },
    Listening { port: u16, pending: VecDeque<SocketId> },
    Connected(Connected),
}

/// A transfer stream: to and from `peer`.
struct Connected {
    peer: u16,
    inbox: VecDeque<u8>,
    /// The other side closed, left, or the relay closed: reads return 0 once the inbox is empty.
    ended: bool,
}

impl Socket {
    fn readable(&self) -> bool {
        match &self.kind {
            Kind::Datagram(datagram) => !datagram.inbox.is_empty(),
            Kind::Stream(Stream::Listening { pending, .. }) => !pending.is_empty(),
            Kind::Stream(Stream::Connected(stream)) => !stream.inbox.is_empty() || stream.ended,
            Kind::Stream(Stream::Unbound { .. }) => false,
        }
    }

    /// The event to set now, if the socket has one and is readable.
    fn ready_event(&self) -> Option<usize> {
        (self.event != 0 && self.readable()).then_some(self.event)
    }
}

#[derive(Default)]
struct State {
    next: Sock,
    sockets: HashMap<SocketId, Socket>,
    /// The datagram socket the game channel's datagrams go to.
    game: Option<SocketId>,
    /// The listener transfer opens become pending accepts on (the host's).
    listener: Option<SocketId>,
    /// Each peer's open transfer stream (a client's: [`HOST_PEER`]'s).
    transfers: HashMap<u16, SocketId>,
    host_joined: bool,
    /// The relay connection ended.
    closed: bool,
    /// This side is the host ([`HOST_PEER`]).
    is_host: bool,
    /// The host's game socket / transfer listener has been made (a frame for one that is gone is dropped or
    /// refused, not held).
    game_made: bool,
    listened: bool,
    /// The host's frames that came before its game socket or listener: a client sends as soon as the host is on the
    /// relay, which is before the host's session is made. Replayed, in order, when the socket or listener is made.
    early: VecDeque<(StreamChannel, u16, Vec<u8>)>,
    /// The host holds every client frame (in `early`) until the game admits its peers ([`RelayHost::admit_peers`]).
    holding: bool,
}

/// The most frames the host holds for a session not yet made (past it the oldest go, as datagrams would).
const EARLY_FRAMES: usize = 4096;

impl State {
    fn add(&mut self, kind: Kind) -> SocketId {
        self.next += 1;
        let id = SocketId(self.next);
        self.sockets.insert(id, Socket { non_blocking: false, event: 0, kind });
        id
    }

    /// One game or transfer frame; the sockets it touched. A refused transfer open is pushed to `refused`.
    fn data(&mut self, channel: StreamChannel, peer: u16, bytes: Vec<u8>, refused: &mut Vec<u16>) -> Vec<SocketId> {
        let held = self.is_host
            && (self.holding
                || match channel {
                    StreamChannel::Game => !self.game_made,
                    StreamChannel::Transfer => !self.listened,
                });
        if held && !self.closed {
            if self.early.len() == EARLY_FRAMES {
                self.early.pop_front();
            }
            self.early.push_back((channel, peer, bytes));
            return Vec::new();
        }
        let mut touched = Vec::new();
        match channel {
            StreamChannel::Game => {
                if let Some(id) = self.game {
                    if let Some(Socket { kind: Kind::Datagram(datagram), .. }) = self.sockets.get_mut(&id) {
                        datagram.inbox.push_back((bytes, SockAddr::new(net16(GAME_PORT), virtual_address(peer))));
                        touched.push(id);
                    }
                }
            }
            StreamChannel::Transfer => match bytes.split_first() {
                Some((&TAG_OPEN, _)) if self.listener.is_some() => {
                    touched.extend(self.end_transfer(peer));
                    let id = self.add(Kind::Stream(Stream::Connected(Connected {
                        peer,
                        inbox: VecDeque::new(),
                        ended: false,
                    })));
                    self.transfers.insert(peer, id);
                    let listener = self.listener.expect("checked above");
                    if let Some(Socket { kind: Kind::Stream(Stream::Listening { pending, .. }), .. }) =
                        self.sockets.get_mut(&listener)
                    {
                        pending.push_back(id);
                    }
                    touched.push(listener);
                }
                // Nothing listens (or a client heard an open): refused, the stream ends at once.
                Some((&TAG_OPEN, _)) => refused.push(peer),
                Some((&TAG_DATA, rest)) => {
                    if let Some(&id) = self.transfers.get(&peer) {
                        if let Some(stream) = self.connected_mut(id) {
                            stream.inbox.extend(rest);
                            touched.push(id);
                        }
                    }
                }
                Some((&TAG_CLOSE, _)) => touched.extend(self.end_transfer(peer)),
                _ => {}
            },
        }
        touched
    }

    /// Replays the held frames of `channel` (its socket or listener was just made); the sockets they touched.
    fn replay(&mut self, channel: StreamChannel, refused: &mut Vec<u16>) -> Vec<SocketId> {
        let (now, later): (VecDeque<_>, VecDeque<_>) =
            std::mem::take(&mut self.early).into_iter().partition(|(held, ..)| *held == channel);
        self.early = later;
        now.into_iter().flat_map(|(channel, peer, bytes)| self.data(channel, peer, bytes, refused)).collect()
    }

    fn connected_mut(&mut self, id: SocketId) -> Option<&mut Connected> {
        match self.sockets.get_mut(&id).map(|socket| &mut socket.kind) {
            Some(Kind::Stream(Stream::Connected(stream))) => Some(stream),
            _ => None,
        }
    }

    /// Ends `peer`'s transfer stream, if open.
    fn end_transfer(&mut self, peer: u16) -> Option<SocketId> {
        let id = self.transfers.remove(&peer)?;
        self.connected_mut(id)?.ended = true;
        Some(id)
    }
}

#[derive(Default)]
struct Shared {
    state: Mutex<State>,
    changed: Condvar,
}

impl Shared {
    fn lock(&self) -> MutexGuard<'_, State> {
        self.state.lock().unwrap_or_else(PoisonError::into_inner)
    }

    fn wait<'a>(&self, state: MutexGuard<'a, State>) -> MutexGuard<'a, State> {
        self.changed.wait(state).unwrap_or_else(PoisonError::into_inner)
    }

    /// Applies one relay event; the events to set.
    fn apply(
        &self,
        event: RelayEvent,
        joined: &watch::Sender<bool>,
        out: &mpsc::UnboundedSender<Outgoing>,
    ) -> Vec<usize> {
        let mut state = self.lock();
        let mut touched = Vec::new();
        match event {
            RelayEvent::Data { channel, peer, bytes } => {
                let mut refused = Vec::new();
                touched.extend(state.data(channel, peer, bytes, &mut refused));
                for peer in refused {
                    let _ =
                        out.send(Outgoing::Frame { channel: StreamChannel::Transfer, peer, bytes: vec![TAG_CLOSE] });
                }
            }
            RelayEvent::PeerJoined(peer) => {
                if peer == HOST_PEER {
                    state.host_joined = true;
                    joined.send_replace(true);
                }
            }
            RelayEvent::PeerLeft(peer) => {
                touched.extend(state.end_transfer(peer));
                if peer == HOST_PEER {
                    state.host_joined = false;
                    joined.send_replace(false);
                }
            }
            RelayEvent::Closed(_) => {
                state.closed = true;
                let peers: Vec<u16> = state.transfers.keys().copied().collect();
                for peer in peers {
                    touched.extend(state.end_transfer(peer));
                }
            }
        }
        let events = touched.iter().filter_map(|id| state.sockets.get(id)?.ready_event()).collect();
        drop(state);
        self.changed.notify_all();
        events
    }
}

/// What the writer task sends, in order.
enum Outgoing {
    Frame { channel: StreamChannel, peer: u16, bytes: Vec<u8> },
    Disconnect(u16),
    Close,
}

/// `ee_net_tcp`'s [`Host`] over a lobby relay connection: one per game session, the host's or a client's.
pub struct RelayHost {
    peer: u16,
    shared: Arc<Shared>,
    out: mpsc::UnboundedSender<Outgoing>,
    closing: Arc<Notify>,
}

impl RelayHost {
    /// Opens the relay of `launch` and wraps it. Blocks: call it from a game thread, not from the runtime.
    pub fn open(handle: &NetHandle, launch: &Launch, options: RelayOptions) -> Result<Self, RelayError> {
        let connection = handle.block_on(RelayConnection::open(launch, options))?;
        Ok(Self::new(handle, connection))
    }

    /// Wraps an open relay connection; its tasks run on `handle`.
    pub fn new(handle: &NetHandle, connection: RelayConnection) -> Self {
        let peer = connection.peer();
        let (sender, events) = connection.split();
        let shared = Arc::new(Shared::default());
        {
            let mut state = shared.lock();
            state.host_joined = peer == HOST_PEER;
            state.is_host = peer == HOST_PEER;
        }
        let (out, outgoing) = mpsc::unbounded_channel();
        // The host is always "joined"; a client waits for PeerJoined(HOST_PEER).
        let (joined, joined_watch) = watch::channel(peer == HOST_PEER);
        let closing = Arc::new(Notify::new());
        handle.spawn(write(sender, outgoing, joined_watch, Arc::clone(&closing)));
        handle.spawn(pump(events, Arc::clone(&shared), joined, out.clone()));
        Self { peer, shared, out, closing }
    }

    /// This side's peer number ([`HOST_PEER`] for the host).
    pub fn peer(&self) -> u16 {
        self.peer
    }

    fn is_host(&self) -> bool {
        self.peer == HOST_PEER
    }

    /// Refuses the transfer opens of `peers` (nothing listens): their streams end at once.
    fn refuse(&self, peers: Vec<u16>) {
        for peer in peers {
            let _ = self.out.send(Outgoing::Frame { channel: StreamChannel::Transfer, peer, bytes: vec![TAG_CLOSE] });
        }
    }

    /// The host holds its clients' frames until [`RelayHost::admit_peers`] (a client's side ignores this).
    pub fn hold_peers(&self) {
        self.shared.lock().holding = true;
    }

    /// Ends [`RelayHost::hold_peers`]: the held frames go to the game socket and transfer listener already made (the
    /// others' wait for theirs, as before).
    pub fn admit_peers(&self) {
        admit(&self.shared, &self.out);
    }

    /// The host disconnects a client from the game (a kick); its transfer stream ends.
    pub fn disconnect(&self, peer: u16) {
        let _ = self.out.send(Outgoing::Disconnect(peer));
    }

    /// Whether the relay connection is still open.
    pub fn is_open(&self) -> bool {
        !self.shared.lock().closed
    }

    fn queue(&self, channel: StreamChannel, peer: u16, bytes: Vec<u8>) -> bool {
        self.out.send(Outgoing::Frame { channel, peer, bytes }).is_ok()
    }

    /// Sends `data` on `peer`'s transfer stream, in tagged frames.
    fn queue_stream(&self, peer: u16, data: &[u8]) -> bool {
        data.chunks(MAX_PAYLOAD - 1).all(|chunk| {
            let mut bytes = Vec::with_capacity(chunk.len() + 1);
            bytes.push(TAG_DATA);
            bytes.extend_from_slice(chunk);
            self.queue(StreamChannel::Transfer, peer, bytes)
        })
    }

    /// Sends one datagram to `to` (a virtual address); the bytes sent, or -1.
    fn send_datagram(&self, closed: bool, data: &[u8], to: &SockAddr) -> i32 {
        if closed {
            return fail(WSAENETDOWN, -1);
        }
        let reachable = match peer_of(to.address) {
            Some(peer) if peer != self.peer && (self.is_host() || peer == HOST_PEER) => Some(peer),
            _ => None,
        };
        let Some(peer) = reachable else {
            return fail(WSAEHOSTUNREACH, -1);
        };
        if data.len() > MAX_PAYLOAD {
            return fail(WSAEMSGSIZE, -1);
        }
        if data.is_empty() || self.queue(StreamChannel::Game, peer, data.to_vec()) {
            data.len() as i32
        } else {
            fail(WSAENETDOWN, -1)
        }
    }

    /// A client's transfer connect: waits for the host, then opens the stream.
    fn connect_transfer(&self, id: SocketId) -> bool {
        let deadline = Instant::now() + CONNECT_TIMEOUT;
        let mut state = self.shared.lock();
        while !state.host_joined {
            if state.closed {
                return fail(WSAECONNREFUSED, false);
            }
            let left = deadline.saturating_duration_since(Instant::now());
            if left.is_zero() {
                return fail(WSAETIMEDOUT, false);
            }
            state = self.shared.changed.wait_timeout(state, left).unwrap_or_else(PoisonError::into_inner).0;
        }
        let Some(socket) = state.sockets.get_mut(&id) else {
            return fail(WSAENOTSOCK, false);
        };
        socket.kind =
            Kind::Stream(Stream::Connected(Connected { peer: HOST_PEER, inbox: VecDeque::new(), ended: false }));
        let ended = state.end_transfer(HOST_PEER).and_then(|old| state.sockets.get(&old)?.ready_event());
        state.transfers.insert(HOST_PEER, id);
        drop(state);
        signal(ended);
        self.queue(StreamChannel::Transfer, HOST_PEER, vec![TAG_OPEN]) || fail(WSAENETDOWN, false)
    }

    /// Reads from a socket (`peek`: without taking the bytes); waits on a blocking socket unless peeking.
    fn read(&self, socket: Sock, data: &mut [u8], mut from: Option<&mut SockAddr>, peek: bool) -> i32 {
        let id = SocketId(socket);
        let mut state = self.shared.lock();
        loop {
            let Some(entry) = state.sockets.get_mut(&id) else {
                return fail(WSAENOTSOCK, -1);
            };
            let count = match &mut entry.kind {
                Kind::Stream(Stream::Connected(stream)) if !stream.inbox.is_empty() => {
                    let count = data.len().min(stream.inbox.len());
                    for (to, byte) in data.iter_mut().zip(stream.inbox.iter()) {
                        *to = *byte;
                    }
                    if !peek {
                        stream.inbox.drain(..count);
                    }
                    Some(count)
                }
                Kind::Stream(Stream::Connected(stream)) if stream.ended => return 0,
                Kind::Stream(Stream::Connected(_)) => None,
                Kind::Datagram(datagram) if datagram.port.is_some() => {
                    match if peek { datagram.inbox.front().cloned() } else { datagram.inbox.pop_front() } {
                        Some((bytes, address)) => {
                            let count = data.len().min(bytes.len());
                            data[..count].copy_from_slice(&bytes[..count]);
                            if let Some(from) = from.as_mut() {
                                **from = address;
                            }
                            Some(count)
                        }
                        None => None,
                    }
                }
                Kind::Datagram(_) => return fail(WSAEINVAL, -1),
                Kind::Stream(_) => return fail(WSAENOTCONN, -1),
            };
            if let Some(count) = count {
                // WSAEventSelect re-arms a read that leaves data behind.
                let again = entry.ready_event();
                drop(state);
                signal(again);
                return count as i32;
            }
            if peek || entry.non_blocking {
                return fail(E_WOULD_BLOCK, -1);
            }
            state = self.shared.wait(state);
        }
    }
}

impl Drop for RelayHost {
    fn drop(&mut self) {
        // The writer sends what is queued, then closes; a client still waiting for the host stops waiting.
        let _ = self.out.send(Outgoing::Close);
        self.closing.notify_one();
    }
}

/// Opens the relay of `launch` and makes it the socket layer of the next network session (the game's lockstep
/// server or client, created after this). The LAN's `TokioHost` is back for the session after. Without
/// `options.tls`, the relay trusts `config.yaml`'s `lobby.ca_file` besides the webpki roots, as the lobby's REST
/// client does ([`RelayOptions::for_settings`]).
///
/// The host's side holds its clients' frames until [`admit_peers`]: call it once the game's server has taken the host's
/// own connection request.
pub fn install(handle: &NetHandle, launch: &Launch, mut options: RelayOptions) -> Result<(), RelayError> {
    if options.tls.is_none() {
        options.tls = RelayOptions::for_settings(&crate::lobby::settings::read())?.tls;
    }
    let host = RelayHost::open(handle, launch, options)?;
    host.hold_peers();
    *installed() = Some((Arc::downgrade(&host.shared), host.out.clone()));
    crate::net::tokio_host::select_next_host(Box::new(host));
    Ok(())
}

/// The relay host [`install`] made last: its state and its writer.
type Installed = Option<(std::sync::Weak<Shared>, mpsc::UnboundedSender<Outgoing>)>;

fn installed() -> MutexGuard<'static, Installed> {
    static INSTALLED: Mutex<Installed> = Mutex::new(None);
    INSTALLED.lock().unwrap_or_else(PoisonError::into_inner)
}

/// [`RelayHost::admit_peers`] on the relay host [`install`] made (nothing when it is gone).
pub fn admit_peers() {
    let Some((shared, out)) = installed().take() else { return };
    if let Some(shared) = shared.upgrade() {
        admit(&shared, &out);
    }
}

/// The held frames replayed to the sockets made; their events set, refused transfer opens answered.
fn admit(shared: &Shared, out: &mpsc::UnboundedSender<Outgoing>) {
    let mut state = shared.lock();
    if !std::mem::replace(&mut state.holding, false) {
        return;
    }
    let mut refused = Vec::new();
    let mut touched = Vec::new();
    if state.game_made {
        touched.extend(state.replay(StreamChannel::Game, &mut refused));
    }
    if state.listened {
        touched.extend(state.replay(StreamChannel::Transfer, &mut refused));
    }
    let events: Vec<usize> = touched.iter().filter_map(|id| state.sockets.get(id)?.ready_event()).collect();
    drop(state);
    for peer in refused {
        let _ = out.send(Outgoing::Frame { channel: StreamChannel::Transfer, peer, bytes: vec![TAG_CLOSE] });
    }
    shared.changed.notify_all();
    events.into_iter().for_each(|event| signal(Some(event)));
}

/// The writer task: sends the queued frames in order (a client's once the host joined), then closes.
async fn write(
    sender: RelaySender,
    mut outgoing: mpsc::UnboundedReceiver<Outgoing>,
    mut joined: watch::Receiver<bool>,
    closing: Arc<Notify>,
) {
    while let Some(next) = outgoing.recv().await {
        let result = match next {
            Outgoing::Close => break,
            Outgoing::Disconnect(peer) => sender.disconnect(peer).await,
            Outgoing::Frame { channel, peer, bytes } => {
                let host_there = async { joined.wait_for(|joined| *joined).await.is_ok() };
                let go = tokio::select! {
                    there = host_there => there,
                    () = closing.notified() => false,
                };
                if !go {
                    break;
                }
                sender.send(channel, peer, &bytes).await
            }
        };
        if matches!(result, Err(RelayError::Closed)) {
            break;
        }
    }
    sender.close().await;
}

/// The reader task: turns relay events into socket state until the connection ends.
async fn pump(
    mut events: RelayEvents,
    shared: Arc<Shared>,
    joined: watch::Sender<bool>,
    out: mpsc::UnboundedSender<Outgoing>,
) {
    while let Some(event) = events.recv().await {
        let last = matches!(event, RelayEvent::Closed(_));
        signal(shared.apply(event, &joined, &out));
        if last {
            return;
        }
    }
    let reason = ee_lobby_client::relay::CloseReason::Error("the relay events ended".to_owned());
    signal(shared.apply(RelayEvent::Closed(reason), &joined, &out));
}

impl Host for RelayHost {
    fn startup(&self) -> bool {
        true
    }

    fn cleanup(&self) -> bool {
        true
    }

    fn last_error(&self) -> u32 {
        LAST_ERROR.with(Cell::get)
    }

    fn open(&self, kind: i32) -> Sock {
        let kind = match kind {
            SOCK_STREAM => Kind::Stream(Stream::Unbound { port: None }),
            SOCK_DGRAM => Kind::Datagram(Datagram::default()),
            _ => return fail(WSAEINVAL, SOCK_INVALID),
        };
        self.shared.lock().add(kind).0
    }

    fn close(&self, socket: Sock) -> bool {
        let id = SocketId(socket);
        let mut state = self.shared.lock();
        let Some(removed) = state.sockets.remove(&id) else {
            return fail(WSAENOTSOCK, false);
        };
        let mut closes = Vec::new();
        match removed.kind {
            Kind::Datagram(_) => {
                if state.game == Some(id) {
                    state.game = None;
                }
            }
            Kind::Stream(Stream::Listening { pending, .. }) => {
                if state.listener == Some(id) {
                    state.listener = None;
                }
                for pending in pending {
                    if let Some(Socket { kind: Kind::Stream(Stream::Connected(stream)), .. }) =
                        state.sockets.remove(&pending)
                    {
                        if state.transfers.get(&stream.peer) == Some(&pending) {
                            state.transfers.remove(&stream.peer);
                            closes.push(stream.peer);
                        }
                    }
                }
            }
            Kind::Stream(Stream::Connected(stream)) => {
                if state.transfers.get(&stream.peer) == Some(&id) {
                    state.transfers.remove(&stream.peer);
                    if !stream.ended {
                        closes.push(stream.peer);
                    }
                }
            }
            Kind::Stream(Stream::Unbound { .. }) => {}
        }
        let closed = state.closed;
        drop(state);
        self.shared.changed.notify_all();
        if !closed {
            for peer in closes {
                self.queue(StreamChannel::Transfer, peer, vec![TAG_CLOSE]);
            }
        }
        true
    }

    fn bind(&self, socket: Sock, address: &SockAddr) -> bool {
        let mut state = self.shared.lock();
        let Some(entry) = state.sockets.get_mut(&SocketId(socket)) else {
            return fail(WSAENOTSOCK, false);
        };
        match &mut entry.kind {
            Kind::Datagram(datagram) if datagram.port.is_none() => datagram.port = Some(address.port),
            Kind::Stream(Stream::Unbound { port }) if port.is_none() => *port = Some(address.port),
            // `Tcp::connect` binds a connected socket to 0.0.0.0:0, which it already is.
            Kind::Datagram(_) | Kind::Stream(Stream::Connected(_)) if address.port == 0 && address.address == 0 => {}
            _ => return fail(WSAEINVAL, false),
        }
        true
    }

    fn listen(&self, socket: Sock, _backlog: i32) -> bool {
        let id = SocketId(socket);
        let mut state = self.shared.lock();
        let Some(entry) = state.sockets.get_mut(&id) else {
            return fail(WSAENOTSOCK, false);
        };
        let Kind::Stream(Stream::Unbound { port: Some(port) }) = entry.kind else {
            return fail(WSAEINVAL, false);
        };
        entry.kind = Kind::Stream(Stream::Listening { port, pending: VecDeque::new() });
        if port == net16(XFER_PORT) {
            state.listener = Some(id);
            state.listened = true;
            let mut refused = Vec::new();
            let touched = state.replay(StreamChannel::Transfer, &mut refused);
            let events: Vec<usize> = touched.iter().filter_map(|id| state.sockets.get(id)?.ready_event()).collect();
            drop(state);
            self.refuse(refused);
            self.shared.changed.notify_all();
            events.into_iter().for_each(|event| signal(Some(event)));
            return true;
        }
        true
    }

    fn accept(&self, socket: Sock, peer: Option<&mut SockAddr>) -> Sock {
        let id = SocketId(socket);
        let mut state = self.shared.lock();
        loop {
            let Some(entry) = state.sockets.get_mut(&id) else {
                return fail(WSAENOTSOCK, SOCK_INVALID);
            };
            let Kind::Stream(Stream::Listening { pending, .. }) = &mut entry.kind else {
                return fail(WSAEINVAL, SOCK_INVALID);
            };
            if let Some(accepted) = pending.pop_front() {
                let again = entry.ready_event();
                let from = state.connected_mut(accepted).map(|stream| stream.peer);
                drop(state);
                signal(again);
                if let (Some(out), Some(from)) = (peer, from) {
                    *out = SockAddr::new(net16(XFER_PORT), virtual_address(from));
                }
                return accepted.0;
            }
            if entry.non_blocking {
                return fail(E_WOULD_BLOCK, SOCK_INVALID);
            }
            if state.closed {
                return fail(WSAENETDOWN, SOCK_INVALID);
            }
            state = self.shared.wait(state);
        }
    }

    fn connect(&self, socket: Sock, address: &SockAddr) -> bool {
        let id = SocketId(socket);
        let mut state = self.shared.lock();
        let Some(entry) = state.sockets.get_mut(&id) else {
            return fail(WSAENOTSOCK, false);
        };
        match &mut entry.kind {
            Kind::Datagram(datagram) => {
                datagram.port.get_or_insert(0);
                datagram.connected = Some(*address);
                true
            }
            // Only a client's transfer stream: the game channel is datagrams, and the host connects to no one.
            Kind::Stream(Stream::Unbound { .. }) if !self.is_host() && address.port == net16(XFER_PORT) => {
                drop(state);
                self.connect_transfer(id)
            }
            Kind::Stream(Stream::Unbound { .. }) => fail(WSAECONNREFUSED, false),
            Kind::Stream(_) => fail(WSAEINVAL, false),
        }
    }

    fn get_name(&self, socket: Sock, address: &mut SockAddr) -> bool {
        let state = self.shared.lock();
        let own = virtual_address(self.peer);
        let name = match state.sockets.get(&SocketId(socket)).map(|entry| &entry.kind) {
            None => return fail(WSAENOTSOCK, false),
            Some(Kind::Datagram(Datagram { port: Some(port), connected, .. })) => {
                SockAddr::new(*port, if connected.is_some() { own } else { 0 })
            }
            Some(Kind::Stream(Stream::Unbound { port: Some(port) } | Stream::Listening { port, .. })) => {
                SockAddr::new(*port, 0)
            }
            Some(Kind::Stream(Stream::Connected(_))) => SockAddr::new(net16(XFER_PORT), own),
            Some(_) => return fail(WSAEINVAL, false),
        };
        *address = name;
        true
    }

    fn set_non_blocking(&self, socket: Sock, non_blocking: bool) -> bool {
        match self.shared.lock().sockets.get_mut(&SocketId(socket)) {
            Some(entry) => {
                entry.non_blocking = non_blocking;
                true
            }
            None => fail(WSAENOTSOCK, false),
        }
    }

    /// No broadcast on the relay: the plug-in's LAN search and duplicate check fail here and find nothing.
    fn set_broadcast(&self, _socket: Sock, _broadcast: bool) -> bool {
        fail(WSAEOPNOTSUPP, false)
    }

    fn send(&self, socket: Sock, data: &[u8]) -> i32 {
        let state = self.shared.lock();
        let closed = state.closed;
        match state.sockets.get(&SocketId(socket)).map(|entry| &entry.kind) {
            None => fail(WSAENOTSOCK, -1),
            Some(Kind::Stream(Stream::Connected(stream))) => {
                let peer = stream.peer;
                if stream.ended || closed {
                    return fail(WSAECONNRESET, -1);
                }
                drop(state);
                if self.queue_stream(peer, data) {
                    data.len() as i32
                } else {
                    fail(WSAECONNRESET, -1)
                }
            }
            Some(Kind::Datagram(Datagram { connected: Some(to), .. })) => {
                let to = *to;
                drop(state);
                self.send_datagram(closed, data, &to)
            }
            Some(_) => fail(WSAENOTCONN, -1),
        }
    }

    fn recv(&self, socket: Sock, data: &mut [u8]) -> i32 {
        self.read(socket, data, None, false)
    }

    fn peek(&self, socket: Sock, data: &mut [u8]) -> i32 {
        self.read(socket, data, None, true)
    }

    fn send_to(&self, socket: Sock, data: &[u8], to: &SockAddr) -> i32 {
        let mut state = self.shared.lock();
        let closed = state.closed;
        match state.sockets.get_mut(&SocketId(socket)).map(|entry| &mut entry.kind) {
            Some(Kind::Datagram(datagram)) => {
                datagram.port.get_or_insert(0);
                drop(state);
                self.send_datagram(closed, data, to)
            }
            Some(Kind::Stream(_)) => fail(WSAEINVAL, -1),
            None => fail(WSAENOTSOCK, -1),
        }
    }

    fn recv_from(&self, socket: Sock, data: &mut [u8], from: &mut SockAddr) -> i32 {
        self.read(socket, data, Some(from), false)
    }

    fn select_event(&self, socket: Sock, event: usize, mask: u32) -> bool {
        let id = SocketId(socket);
        let mut state = self.shared.lock();
        let Some(entry) = state.sockets.get_mut(&id) else {
            return fail(WSAENOTSOCK, false);
        };
        let event = if mask == 0 { 0 } else { event };
        entry.event = event;
        if event != 0 {
            // WSAEventSelect makes the socket non-blocking.
            entry.non_blocking = true;
        }
        let mut ready = vec![entry.ready_event()];
        if matches!(entry.kind, Kind::Datagram(_)) && mask & EVENT_READ != 0 {
            state.game = Some(id);
            if !state.game_made {
                state.game_made = true;
                let touched = state.replay(StreamChannel::Game, &mut Vec::new());
                ready = touched.iter().map(|id| state.sockets.get(id).and_then(Socket::ready_event)).collect();
                ready.push(state.sockets.get(&id).and_then(Socket::ready_event));
                ready.dedup();
            }
        }
        drop(state);
        ready.into_iter().for_each(signal);
        true
    }

    /// No LAN discovery on the relay.
    fn collect_datagrams(&self, _socket: Sock, _window_ms: u32, _on_datagram: &mut dyn FnMut(&mut [u8], SockAddr)) {}

    fn get_host_name(&self, name: &mut [u8]) -> bool {
        copy_c_string(name, peer_name(self.peer).as_bytes()) || fail(WSAEINVAL, false)
    }

    /// This side's own name is its virtual address, a virtual address is itself, and on a client any other name is
    /// the host (the only peer it reaches).
    fn resolve_ipv4(&self, name: &[u8], addresses: &mut [u32]) -> u32 {
        let name = name.split(|&b| b == 0).next().unwrap_or_default();
        let parsed = ee_base::net_info::parse_ipv4(name).filter(|&parsed| peer_of(parsed).is_some());
        let address = if name == peer_name(self.peer).as_bytes() {
            Some(virtual_address(self.peer))
        } else if parsed.is_some() {
            parsed
        } else if !self.is_host() {
            Some(virtual_address(HOST_PEER))
        } else {
            None
        };
        match (address, addresses.first_mut()) {
            (Some(address), Some(slot)) => {
                *slot = address;
                1
            }
            _ => fail(WSAHOST_NOT_FOUND, 0),
        }
    }

    fn reverse_lookup(&self, address: u32, name: &mut [u8]) -> bool {
        match peer_of(address) {
            Some(peer) => copy_c_string(name, peer_name(peer).as_bytes()) || fail(WSAEINVAL, false),
            None => fail(WSAHOST_NOT_FOUND, false),
        }
    }

    fn parse_ipv4(&self, text: &[u8]) -> u32 {
        ee_base::net_info::parse_ipv4(text).unwrap_or(ee_base::net_info::INADDR_NONE)
    }

    fn format_ipv4(&self, address: u32) -> Vec<u8> {
        ee_base::net_info::format_ipv4(address)
    }

    fn adapters(&self, max: u32) -> Vec<Adapter> {
        let relay = Adapter {
            description: b"Lobby relay".to_vec(),
            address: virtual_address(self.peer),
            netmask: u32::from_ne_bytes([255, 255, 0, 0]),
        };
        if max == 0 {
            Vec::new()
        } else {
            vec![relay]
        }
    }

    fn sleep_ms(&self, milliseconds: u32) {
        crate::net::native::sleep_real(milliseconds);
    }

    fn time_ms(&self) -> u32 {
        crate::net::native::real_time()
    }

    fn record_native_error(&self, error: u32) {
        ee_base::error::record_native_error(error);
    }

    fn native_error(&self) -> u32 {
        ee_base::error::native_error()
    }

    fn port_offset(&self) -> i32 {
        0
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn virtual_addresses_round_trip() {
        assert_eq!(ee_base::net_info::format_ipv4(virtual_address(HOST_PEER)), b"10.88.0.1");
        assert_eq!(ee_base::net_info::format_ipv4(virtual_address(255)), b"10.88.1.0");
        for peer in [0, 1, 2, 255, 256, u16::MAX] {
            assert_eq!(peer_of(virtual_address(peer)), Some(peer));
        }
        assert_eq!(ee_base::net_info::parse_ipv4(b"10.88.0.0").and_then(peer_of), None);
        assert_eq!(ee_base::net_info::parse_ipv4(b"127.0.0.1").and_then(peer_of), None);
    }
}
