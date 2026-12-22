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
//! - No LAN discovery: `set_broadcast` fails (`SocketError::Unsupported`), so the plug-in's game search and the duplicate check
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
use std::net::{Ipv4Addr, SocketAddrV4};
use std::sync::{Arc, Condvar, Mutex, MutexGuard, PoisonError};
use std::time::{Duration, Instant};

use ee_lobby_api::game::Launch;
use ee_lobby_client::relay::{
    RelayConnection, RelayError, RelayEvent, RelayEvents, RelayOptions, RelaySender, StreamChannel, HOST_PEER,
    MAX_PAYLOAD,
};
use ee_net_tcp::host::{
    parse_ipv4, Adapter, Event, Host, Sock, SocketError, ANY, EVENT_READ, SOCK_DGRAM, SOCK_INVALID, SOCK_STREAM,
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

thread_local! {
    static LAST_ERROR: Cell<Option<SocketError>> = const { Cell::new(None) };
}

fn fail<T>(error: SocketError, result: T) -> T {
    LAST_ERROR.with(|e| e.set(Some(error)));
    result
}

/// A failed I/O call: `error`, also the last error.
fn failed<T>(error: SocketError) -> Result<T, SocketError> {
    fail(error, Err(error))
}

fn signal(events: impl IntoIterator<Item = Event>) {
    for event in events {
        event.set();
    }
}

/// Peer `peer`'s virtual IPv4 address.
pub fn virtual_address(peer: u16) -> Ipv4Addr {
    Ipv4Addr::from(VIRTUAL_NET + u32::from(peer) + 1)
}

/// The peer of a virtual address.
pub fn peer_of(address: Ipv4Addr) -> Option<u16> {
    u32::from(address).checked_sub(VIRTUAL_NET + 1).and_then(|n| u16::try_from(n).ok())
}

fn peer_name(peer: u16) -> String {
    format!("relay-peer-{peer}")
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
struct SocketId(Sock);

struct Socket {
    non_blocking: bool,
    /// The event `select_event` asked for (0: none).
    event: Option<Event>,
    kind: Kind,
}

enum Kind {
    Datagram(Datagram),
    Stream(Stream),
}

#[derive(Default)]
struct Datagram {
    /// The bound port, `None` before a bind.
    port: Option<u16>,
    connected: Option<SocketAddrV4>,
    inbox: VecDeque<(Vec<u8>, SocketAddrV4)>,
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
    fn ready_event(&self) -> Option<Event> {
        self.event.clone().filter(|_| self.readable())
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
        self.sockets.insert(id, Socket { non_blocking: false, event: None, kind });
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
                        datagram.inbox.push_back((bytes, SocketAddrV4::new(virtual_address(peer), GAME_PORT)));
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
    ) -> Vec<Event> {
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
    fn send_datagram(&self, closed: bool, data: &[u8], to: SocketAddrV4) -> Result<usize, SocketError> {
        if closed {
            return failed(SocketError::NetworkDown);
        }
        let reachable = match peer_of(*to.ip()) {
            Some(peer) if peer != self.peer && (self.is_host() || peer == HOST_PEER) => Some(peer),
            _ => None,
        };
        let Some(peer) = reachable else {
            return failed(SocketError::HostUnreachable);
        };
        if data.len() > MAX_PAYLOAD {
            return failed(SocketError::MessageTooLong);
        }
        if data.is_empty() || self.queue(StreamChannel::Game, peer, data.to_vec()) {
            Ok(data.len())
        } else {
            failed(SocketError::NetworkDown)
        }
    }

    /// A client's transfer connect: waits for the host, then opens the stream.
    fn connect_transfer(&self, id: SocketId) -> bool {
        let deadline = Instant::now() + CONNECT_TIMEOUT;
        let mut state = self.shared.lock();
        while !state.host_joined {
            if state.closed {
                return fail(SocketError::ConnectionRefused, false);
            }
            let left = deadline.saturating_duration_since(Instant::now());
            if left.is_zero() {
                return fail(SocketError::TimedOut, false);
            }
            state = self.shared.changed.wait_timeout(state, left).unwrap_or_else(PoisonError::into_inner).0;
        }
        let Some(socket) = state.sockets.get_mut(&id) else {
            return fail(SocketError::NotASocket, false);
        };
        socket.kind =
            Kind::Stream(Stream::Connected(Connected { peer: HOST_PEER, inbox: VecDeque::new(), ended: false }));
        let ended = state.end_transfer(HOST_PEER).and_then(|old| state.sockets.get(&old)?.ready_event());
        state.transfers.insert(HOST_PEER, id);
        drop(state);
        signal(ended);
        self.queue(StreamChannel::Transfer, HOST_PEER, vec![TAG_OPEN]) || fail(SocketError::NetworkDown, false)
    }

    /// Reads from a socket (`peek`: without taking the bytes); waits on a blocking socket unless peeking.
    fn read(&self, socket: Sock, data: &mut [u8], peek: bool) -> Result<(usize, SocketAddrV4), SocketError> {
        let id = SocketId(socket);
        let mut state = self.shared.lock();
        loop {
            let Some(entry) = state.sockets.get_mut(&id) else {
                return failed(SocketError::NotASocket);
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
                    Some((count, ANY))
                }
                Kind::Stream(Stream::Connected(stream)) if stream.ended => return Ok((0, ANY)),
                Kind::Stream(Stream::Connected(_)) => None,
                Kind::Datagram(datagram) if datagram.port.is_some() => {
                    match if peek { datagram.inbox.front().cloned() } else { datagram.inbox.pop_front() } {
                        Some((bytes, address)) => {
                            let count = data.len().min(bytes.len());
                            data[..count].copy_from_slice(&bytes[..count]);
                            Some((count, address))
                        }
                        None => None,
                    }
                }
                Kind::Datagram(_) => return failed(SocketError::InvalidArgument),
                Kind::Stream(_) => return failed(SocketError::NotConnected),
            };
            if let Some(read) = count {
                // WSAEventSelect re-arms a read that leaves data behind.
                let again = entry.ready_event();
                drop(state);
                signal(again);
                return Ok(read);
            }
            if peek || entry.non_blocking {
                return failed(SocketError::WouldBlock);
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
    let events: Vec<Event> = touched.iter().filter_map(|id| state.sockets.get(id)?.ready_event()).collect();
    drop(state);
    for peer in refused {
        let _ = out.send(Outgoing::Frame { channel: StreamChannel::Transfer, peer, bytes: vec![TAG_CLOSE] });
    }
    shared.changed.notify_all();
    signal(events);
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

    fn last_error(&self) -> Option<SocketError> {
        LAST_ERROR.with(Cell::get)
    }

    fn open(&self, kind: i32) -> Sock {
        let kind = match kind {
            SOCK_STREAM => Kind::Stream(Stream::Unbound { port: None }),
            SOCK_DGRAM => Kind::Datagram(Datagram::default()),
            _ => return fail(SocketError::InvalidArgument, SOCK_INVALID),
        };
        self.shared.lock().add(kind).0
    }

    fn close(&self, socket: Sock) -> bool {
        let id = SocketId(socket);
        let mut state = self.shared.lock();
        let Some(removed) = state.sockets.remove(&id) else {
            return fail(SocketError::NotASocket, false);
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

    fn bind(&self, socket: Sock, address: SocketAddrV4) -> bool {
        let mut state = self.shared.lock();
        let Some(entry) = state.sockets.get_mut(&SocketId(socket)) else {
            return fail(SocketError::NotASocket, false);
        };
        match &mut entry.kind {
            Kind::Datagram(datagram) if datagram.port.is_none() => datagram.port = Some(address.port()),
            Kind::Stream(Stream::Unbound { port }) if port.is_none() => *port = Some(address.port()),
            // `Tcp::connect` binds a connected socket to 0.0.0.0:0, which it already is.
            Kind::Datagram(_) | Kind::Stream(Stream::Connected(_)) if address == ANY => {}
            _ => return fail(SocketError::InvalidArgument, false),
        }
        true
    }

    fn listen(&self, socket: Sock, _backlog: i32) -> bool {
        let id = SocketId(socket);
        let mut state = self.shared.lock();
        let Some(entry) = state.sockets.get_mut(&id) else {
            return fail(SocketError::NotASocket, false);
        };
        let Kind::Stream(Stream::Unbound { port: Some(port) }) = entry.kind else {
            return fail(SocketError::InvalidArgument, false);
        };
        entry.kind = Kind::Stream(Stream::Listening { port, pending: VecDeque::new() });
        if port == XFER_PORT {
            state.listener = Some(id);
            state.listened = true;
            let mut refused = Vec::new();
            let touched = state.replay(StreamChannel::Transfer, &mut refused);
            let events: Vec<Event> = touched.iter().filter_map(|id| state.sockets.get(id)?.ready_event()).collect();
            drop(state);
            self.refuse(refused);
            self.shared.changed.notify_all();
            signal(events);
            return true;
        }
        true
    }

    fn accept(&self, socket: Sock) -> Result<(Sock, SocketAddrV4), SocketError> {
        let id = SocketId(socket);
        let mut state = self.shared.lock();
        loop {
            let Some(entry) = state.sockets.get_mut(&id) else {
                return failed(SocketError::NotASocket);
            };
            let Kind::Stream(Stream::Listening { pending, .. }) = &mut entry.kind else {
                return failed(SocketError::InvalidArgument);
            };
            if let Some(accepted) = pending.pop_front() {
                let again = entry.ready_event();
                let from = state.connected_mut(accepted).map(|stream| stream.peer);
                drop(state);
                signal(again);
                let peer = from.map_or(ANY, |from| SocketAddrV4::new(virtual_address(from), XFER_PORT));
                return Ok((accepted.0, peer));
            }
            if entry.non_blocking {
                return failed(SocketError::WouldBlock);
            }
            if state.closed {
                return failed(SocketError::NetworkDown);
            }
            state = self.shared.wait(state);
        }
    }

    fn connect(&self, socket: Sock, address: SocketAddrV4) -> bool {
        let id = SocketId(socket);
        let mut state = self.shared.lock();
        let Some(entry) = state.sockets.get_mut(&id) else {
            return fail(SocketError::NotASocket, false);
        };
        match &mut entry.kind {
            Kind::Datagram(datagram) => {
                datagram.port.get_or_insert(0);
                datagram.connected = Some(address);
                true
            }
            // Only a client's transfer stream: the game channel is datagrams, and the host connects to no one.
            Kind::Stream(Stream::Unbound { .. }) if !self.is_host() && address.port() == XFER_PORT => {
                drop(state);
                self.connect_transfer(id)
            }
            Kind::Stream(Stream::Unbound { .. }) => fail(SocketError::ConnectionRefused, false),
            Kind::Stream(_) => fail(SocketError::InvalidArgument, false),
        }
    }

    fn local_address(&self, socket: Sock) -> Option<SocketAddrV4> {
        let state = self.shared.lock();
        let own = virtual_address(self.peer);
        let name = match state.sockets.get(&SocketId(socket)).map(|entry| &entry.kind) {
            None => return fail(SocketError::NotASocket, None),
            Some(Kind::Datagram(Datagram { port: Some(port), connected, .. })) => {
                SocketAddrV4::new(if connected.is_some() { own } else { Ipv4Addr::UNSPECIFIED }, *port)
            }
            Some(Kind::Stream(Stream::Unbound { port: Some(port) } | Stream::Listening { port, .. })) => {
                SocketAddrV4::new(Ipv4Addr::UNSPECIFIED, *port)
            }
            Some(Kind::Stream(Stream::Connected(_))) => SocketAddrV4::new(own, XFER_PORT),
            Some(_) => return fail(SocketError::InvalidArgument, None),
        };
        Some(name)
    }

    fn set_non_blocking(&self, socket: Sock, non_blocking: bool) -> bool {
        match self.shared.lock().sockets.get_mut(&SocketId(socket)) {
            Some(entry) => {
                entry.non_blocking = non_blocking;
                true
            }
            None => fail(SocketError::NotASocket, false),
        }
    }

    /// No broadcast on the relay: the plug-in's LAN search and duplicate check fail here and find nothing.
    fn set_broadcast(&self, _socket: Sock, _broadcast: bool) -> bool {
        fail(SocketError::Unsupported, false)
    }

    fn send(&self, socket: Sock, data: &[u8]) -> Result<usize, SocketError> {
        let state = self.shared.lock();
        let closed = state.closed;
        match state.sockets.get(&SocketId(socket)).map(|entry| &entry.kind) {
            None => failed(SocketError::NotASocket),
            Some(Kind::Stream(Stream::Connected(stream))) => {
                let peer = stream.peer;
                if stream.ended || closed {
                    return failed(SocketError::ConnectionReset);
                }
                drop(state);
                if self.queue_stream(peer, data) {
                    Ok(data.len())
                } else {
                    failed(SocketError::ConnectionReset)
                }
            }
            Some(Kind::Datagram(Datagram { connected: Some(to), .. })) => {
                let to = *to;
                drop(state);
                self.send_datagram(closed, data, to)
            }
            Some(_) => failed(SocketError::NotConnected),
        }
    }

    fn recv(&self, socket: Sock, data: &mut [u8]) -> Result<usize, SocketError> {
        self.read(socket, data, false).map(|(count, _)| count)
    }

    fn peek(&self, socket: Sock, data: &mut [u8]) -> Result<usize, SocketError> {
        self.read(socket, data, true).map(|(count, _)| count)
    }

    fn send_to(&self, socket: Sock, data: &[u8], to: SocketAddrV4) -> Result<usize, SocketError> {
        let mut state = self.shared.lock();
        let closed = state.closed;
        match state.sockets.get_mut(&SocketId(socket)).map(|entry| &mut entry.kind) {
            Some(Kind::Datagram(datagram)) => {
                datagram.port.get_or_insert(0);
                drop(state);
                self.send_datagram(closed, data, to)
            }
            Some(Kind::Stream(_)) => failed(SocketError::InvalidArgument),
            None => failed(SocketError::NotASocket),
        }
    }

    fn recv_from(&self, socket: Sock, data: &mut [u8]) -> Result<(usize, SocketAddrV4), SocketError> {
        self.read(socket, data, false)
    }

    fn select_event(&self, socket: Sock, event: &Event, mask: u32) -> bool {
        let id = SocketId(socket);
        let mut state = self.shared.lock();
        let Some(entry) = state.sockets.get_mut(&id) else {
            return fail(SocketError::NotASocket, false);
        };
        entry.event = (mask != 0).then(|| Event::clone(event));
        if entry.event.is_some() {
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
                ready.dedup_by(|a, b| match (a, b) {
                    (Some(a), Some(b)) => Event::ptr_eq(a, b),
                    (a, b) => a.is_none() && b.is_none(),
                });
            }
        }
        drop(state);
        ready.into_iter().for_each(signal);
        true
    }

    /// No LAN discovery on the relay.
    fn collect_datagrams(&self, _socket: Sock, _window_ms: u32, _on_datagram: &mut dyn FnMut(&mut [u8], SocketAddrV4)) {
    }

    fn host_name(&self) -> Option<Vec<u8>> {
        Some(peer_name(self.peer).into_bytes())
    }

    /// This side's own name is its virtual address, a virtual address is itself, and on a client any other name is
    /// the host (the only peer it reaches).
    fn resolve_ipv4(&self, name: &[u8]) -> Vec<Ipv4Addr> {
        let name = name.split(|&b| b == 0).next().unwrap_or_default();
        let parsed = parse_ipv4(name).filter(|&parsed| peer_of(parsed).is_some());
        let address = if name == peer_name(self.peer).as_bytes() {
            Some(virtual_address(self.peer))
        } else if parsed.is_some() {
            parsed
        } else if !self.is_host() {
            Some(virtual_address(HOST_PEER))
        } else {
            None
        };
        match address {
            Some(address) => vec![address],
            None => fail(SocketError::HostNotFound, Vec::new()),
        }
    }

    fn reverse_lookup(&self, address: Ipv4Addr) -> Option<Vec<u8>> {
        match peer_of(address) {
            Some(peer) => Some(peer_name(peer).into_bytes()),
            None => fail(SocketError::HostNotFound, None),
        }
    }

    fn parse_ipv4(&self, text: &[u8]) -> Option<Ipv4Addr> {
        parse_ipv4(text)
    }

    fn adapters(&self, max: u32) -> Vec<Adapter> {
        let relay = Adapter {
            description: b"Lobby relay".to_vec(),
            address: virtual_address(self.peer),
            netmask: Ipv4Addr::new(255, 255, 0, 0),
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
        assert_eq!(virtual_address(HOST_PEER), Ipv4Addr::new(10, 88, 0, 1));
        assert_eq!(virtual_address(255), Ipv4Addr::new(10, 88, 1, 0));
        for peer in [0, 1, 2, 255, 256, u16::MAX] {
            assert_eq!(peer_of(virtual_address(peer)), Some(peer));
        }
        assert_eq!(peer_of(Ipv4Addr::new(10, 88, 0, 0)), None);
        assert_eq!(peer_of(Ipv4Addr::LOCALHOST), None);
    }
}
