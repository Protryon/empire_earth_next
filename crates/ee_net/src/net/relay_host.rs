//! The relay host: `ee_net_tcp`'s socket layer over the lobby's relay (docs/progress/lobby-protocol-plan.md, "The
//! relay", P5), so the TCP plug-in and the lockstep above it play an Internet game unchanged.
//!
//! What the plug-in does with its socket in a game, and what it becomes here:
//! - The host publishes a socket on 33334 (`publish`) and each client connects one to it (`connect`). One datagram is
//!   one relay frame on [`StreamChannel::Game`]; the relay keeps frame boundaries, order and delivery. Incoming
//!   datagrams go to the socket that asked for read events (the host's published socket, a client's connection).
//! - Addresses are virtual: peer `n` is 10.88.x.y with x.y = n + 1 ([`virtual_address`]), its datagrams come from port
//!   33334; the port offset is 0. Any name a client resolves is the host.
//! - No LAN discovery: `set_broadcast` fails (`SocketError::Unsupported`), so the plug-in's game search and the
//!   duplicate check before a publish find nothing.
//! - A client's datagrams are held until the host is on the relay (the relay drops what a client sends before).
//! - The host holds its clients' frames until its game socket is made, and, once the game asks for it ([`open`]:
//!   until [`HeldPeers::admit`]), until its own connection request is in: the game's server forgets every client's seat when
//!   the host's own request arrives, so a client accepted before it would be dropped at the start.
//! - When a peer leaves, its datagrams stop, as with UDP, and the lockstep's own timeouts notice. Sends fail once the
//!   relay closed.
//! - The relay's second channel, [`StreamChannel::Transfer`], carried the engine's file transfers. Nothing sends on it
//!   any more, and what comes on it is dropped.
//!
//! Sockets are entries of a table behind one lock, fed by a task pumping [`RelayEvents`] on the `ee_net` runtime;
//! writes go in order through a second task to [`RelaySender`]. Readiness follows `WSAEventSelect`: a socket's event
//! is set when it becomes readable and again after a read that leaves data behind. No read here waits: the plug-in waits
//! on events.
//!
//! The game picks this host for a session with [`OpenRelay::install`] (before the network session starts); see
//! [`Protocol::select_next_host`].

use std::collections::{HashMap, VecDeque};
use std::net::{Ipv4Addr, SocketAddrV4};
use std::sync::{Arc, Mutex, MutexGuard, PoisonError, Weak};

use ee_lobby_api::game::Launch;
use ee_lobby_client::relay::{
    RelayConnection, RelayError, RelayEvent, RelayEvents, RelayOptions, RelaySender, StreamChannel, HOST_PEER,
    MAX_PAYLOAD,
};
use ee_net_tcp::host::{parse_ipv4, Adapter, Event, Host, Sock, SocketError, SocketResult, ANY};
use tokio::sync::{mpsc, watch, Notify};

use crate::net::protocol::Protocol;
use crate::runtime::NetHandle;

/// The game's port (the plug-in's, with the relay's port offset of 0).
pub const GAME_PORT: u16 = 33334;

/// The virtual network, 10.88.0.0 (host order): peer `n` is this + n + 1.
const VIRTUAL_NET: u32 = 0x0a58_0000;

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

#[derive(Default)]
struct Socket {
    /// The event `select_event` asked for.
    event: Option<Event>,
    /// The bound port, `None` before a bind.
    port: Option<u16>,
    connected: bool,
    inbox: VecDeque<(Vec<u8>, SocketAddrV4)>,
}

impl Socket {
    /// The event to set now, if the socket has one and something to read.
    fn ready_event(&self) -> Option<Event> {
        self.event.clone().filter(|_| !self.inbox.is_empty())
    }
}

#[derive(Default)]
struct State {
    last: Sock,
    sockets: HashMap<Sock, Socket>,
    /// The socket the clients' or the host's datagrams go to.
    game: Option<Sock>,
    /// The relay connection ended.
    closed: bool,
    /// This side is the host ([`HOST_PEER`]).
    is_host: bool,
    /// The host's game socket has been made (a datagram for one that is gone is dropped, not held).
    game_made: bool,
    /// The host's datagrams that came before its game socket: a client sends as soon as the host is on the relay, which
    /// is before the host's session is made. Replayed, in order, when the socket is made.
    early: VecDeque<(u16, Vec<u8>)>,
    /// The host holds every client's datagram (in `early`) until the game admits its peers ([`RelayHost::admit_peers`]).
    holding: bool,
}

/// The most datagrams the host holds for a session not yet made (past it the oldest go, as datagrams would).
const EARLY_FRAMES: usize = 4096;

impl State {
    /// One datagram: held, or given to the game's socket.
    fn data(&mut self, peer: u16, bytes: Vec<u8>) {
        if self.is_host && (self.holding || !self.game_made) && !self.closed {
            if self.early.len() == EARLY_FRAMES {
                self.early.pop_front();
            }
            self.early.push_back((peer, bytes));
        } else if let Some(socket) = self.game.and_then(|game| self.sockets.get_mut(&game)) {
            socket.inbox.push_back((bytes, SocketAddrV4::new(virtual_address(peer), GAME_PORT)));
        }
    }

    /// The held datagrams given to the game's socket, unless they still wait; the event to set.
    fn replay(&mut self) -> Option<Event> {
        for (peer, bytes) in std::mem::take(&mut self.early) {
            self.data(peer, bytes);
        }
        self.game_event()
    }

    /// The event of the game's socket, if it has something to read.
    fn game_event(&self) -> Option<Event> {
        self.sockets.get(&self.game?)?.ready_event()
    }
}

#[derive(Default)]
struct Shared(Mutex<State>);

impl Shared {
    fn lock(&self) -> MutexGuard<'_, State> {
        self.0.lock().unwrap_or_else(PoisonError::into_inner)
    }

    /// `work` on the state, then the event it answers set, the lock given back.
    fn then_signal(&self, work: impl FnOnce(&mut State) -> Option<Event>) {
        let event = work(&mut self.lock());
        if let Some(event) = event {
            event.set();
        }
    }

    fn apply(&self, event: RelayEvent, joined: &watch::Sender<bool>) {
        match event {
            RelayEvent::Data { channel: StreamChannel::Game, peer, bytes } => self.then_signal(|state| {
                state.data(peer, bytes);
                state.game_event()
            }),
            RelayEvent::Data { channel: StreamChannel::Transfer, .. } => {}
            RelayEvent::PeerJoined(peer) if peer == HOST_PEER => {
                joined.send_replace(true);
            }
            RelayEvent::PeerLeft(peer) if peer == HOST_PEER => {
                joined.send_replace(false);
            }
            RelayEvent::PeerJoined(_) | RelayEvent::PeerLeft(_) => {}
            RelayEvent::Closed(_) => self.lock().closed = true,
        }
    }

    /// Ends the holding, if the host still holds: the held datagrams go to the game's socket, or wait for it.
    fn admit(&self) {
        self.then_signal(|state| std::mem::take(&mut state.holding).then(|| state.replay()).flatten());
    }
}

/// What the writer task sends, in order.
enum Outgoing {
    Datagram { peer: u16, bytes: Vec<u8> },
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
        shared.lock().is_host = peer == HOST_PEER;
        let (out, outgoing) = mpsc::unbounded_channel();
        // The host is always "joined"; a client waits for PeerJoined(HOST_PEER).
        let (joined, joined_watch) = watch::channel(peer == HOST_PEER);
        let closing = Arc::new(Notify::new());
        handle.spawn(write(sender, outgoing, joined_watch, Arc::clone(&closing)));
        handle.spawn(pump(events, Arc::clone(&shared), joined));
        Self { peer, shared, out, closing }
    }

    /// This side's peer number ([`HOST_PEER`] for the host).
    pub fn peer(&self) -> u16 {
        self.peer
    }

    fn is_host(&self) -> bool {
        self.peer == HOST_PEER
    }

    /// The host holds its clients' frames until [`RelayHost::admit_peers`] (a client's side ignores this).
    pub fn hold_peers(&self) {
        self.shared.lock().holding = true;
    }

    /// Ends [`RelayHost::hold_peers`]: the held frames go to the game socket, once it is made.
    pub fn admit_peers(&self) {
        self.shared.admit();
    }

    /// The host disconnects a client from the game (a kick).
    pub fn disconnect(&self, peer: u16) {
        let _ = self.out.send(Outgoing::Disconnect(peer));
    }

    /// Whether the relay connection is still open.
    pub fn is_open(&self) -> bool {
        !self.shared.lock().closed
    }
}

impl Drop for RelayHost {
    fn drop(&mut self) {
        // The writer sends what is queued, then closes; a client still waiting for the host stops waiting.
        let _ = self.out.send(Outgoing::Close);
        self.closing.notify_one();
    }
}

/// The open relay of a launch, not yet any session's: dropped, it closes.
pub struct OpenRelay(RelayHost);

/// Opens the relay of `launch` (blocks, as [`RelayHost::open`]). Without `options.tls`, the relay trusts
/// `config.yaml`'s `lobby.ca_file` besides the webpki roots, as the lobby's REST client does
/// ([`RelayOptions::for_settings`]).
///
/// The host's side holds its clients' frames until [`HeldPeers::admit`]: call it once the game's server has taken the
/// host's own connection request.
pub fn open(runtime: &NetHandle, launch: &Launch, mut options: RelayOptions) -> Result<OpenRelay, RelayError> {
    if options.tls.is_none() {
        options.tls = RelayOptions::for_settings(&crate::lobby::settings::read())?.tls;
    }
    let host = RelayHost::open(runtime, launch, options)?;
    host.hold_peers();
    Ok(OpenRelay(host))
}

impl OpenRelay {
    /// Makes the relay the socket layer of the next network session (the game's lockstep server or client, created
    /// after this). The LAN's `TokioHost` is back for the session after.
    pub fn install(self, protocol: &Protocol) -> HeldPeers {
        let held = HeldPeers(Arc::downgrade(&self.0.shared));
        protocol.select_next_host(Box::new(self.0));
        held
    }
}

/// The clients an installed relay host holds back, for the launch to pass on to the session it makes. It does not keep
/// the relay open.
#[derive(Debug)]
pub struct HeldPeers(Weak<Shared>);

impl HeldPeers {
    /// [`RelayHost::admit_peers`] on the relay host [`open`] made (nothing when it is gone).
    pub fn admit(self) {
        if let Some(shared) = self.0.upgrade() {
            shared.admit();
        }
    }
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
            Outgoing::Datagram { peer, bytes } => {
                let host_there = async { joined.wait_for(|joined| *joined).await.is_ok() };
                let go = tokio::select! {
                    there = host_there => there,
                    () = closing.notified() => false,
                };
                if !go {
                    break;
                }
                sender.send(StreamChannel::Game, peer, &bytes).await
            }
        };
        if matches!(result, Err(RelayError::Closed)) {
            break;
        }
    }
    sender.close().await;
}

/// The reader task: turns relay events into socket state until the connection ends.
async fn pump(mut events: RelayEvents, shared: Arc<Shared>, joined: watch::Sender<bool>) {
    while let Some(event) = events.recv().await {
        let last = matches!(event, RelayEvent::Closed(_));
        shared.apply(event, &joined);
        if last {
            return;
        }
    }
    shared.lock().closed = true;
}

impl Host for RelayHost {
    fn startup(&self) -> SocketResult {
        Ok(())
    }

    fn cleanup(&self) -> SocketResult {
        Ok(())
    }

    fn open(&self) -> SocketResult<Sock> {
        let mut state = self.shared.lock();
        state.last += 1;
        let socket = state.last;
        state.sockets.insert(socket, Socket::default());
        Ok(socket)
    }

    fn close(&self, socket: Sock) -> SocketResult {
        let mut state = self.shared.lock();
        state.game.take_if(|game| *game == socket);
        state.sockets.remove(&socket).map(drop).ok_or(SocketError::NotASocket)
    }

    fn bind(&self, socket: Sock, address: SocketAddrV4) -> SocketResult {
        let mut state = self.shared.lock();
        let entry = state.sockets.get_mut(&socket).ok_or(SocketError::NotASocket)?;
        if entry.port.is_some() && address != ANY {
            return Err(SocketError::InvalidArgument);
        }
        entry.port.get_or_insert(address.port());
        Ok(())
    }

    fn connect(&self, socket: Sock, _address: SocketAddrV4) -> SocketResult {
        let mut state = self.shared.lock();
        let entry = state.sockets.get_mut(&socket).ok_or(SocketError::NotASocket)?;
        entry.port.get_or_insert(0);
        entry.connected = true;
        Ok(())
    }

    fn local_address(&self, socket: Sock) -> SocketResult<SocketAddrV4> {
        let state = self.shared.lock();
        let entry = state.sockets.get(&socket).ok_or(SocketError::NotASocket)?;
        let port = entry.port.ok_or(SocketError::InvalidArgument)?;
        let ip = if entry.connected { virtual_address(self.peer) } else { Ipv4Addr::UNSPECIFIED };
        Ok(SocketAddrV4::new(ip, port))
    }

    /// No read of the relay's waits.
    fn set_non_blocking(&self, socket: Sock, _non_blocking: bool) -> SocketResult {
        self.shared.lock().sockets.contains_key(&socket).then_some(()).ok_or(SocketError::NotASocket)
    }

    /// No broadcast on the relay: the plug-in's LAN search and duplicate check fail here and find nothing.
    fn set_broadcast(&self, _socket: Sock, _broadcast: bool) -> SocketResult {
        Err(SocketError::Unsupported)
    }

    /// One datagram to `to`, a virtual address: a client reaches only the host.
    fn send_to(&self, socket: Sock, data: &[u8], to: SocketAddrV4) -> SocketResult<usize> {
        let closed = {
            let mut state = self.shared.lock();
            let entry = state.sockets.get_mut(&socket).ok_or(SocketError::NotASocket)?;
            entry.port.get_or_insert(0);
            state.closed
        };
        if closed {
            return Err(SocketError::NetworkDown);
        }
        let peer = peer_of(*to.ip())
            .filter(|&peer| peer != self.peer && (self.is_host() || peer == HOST_PEER))
            .ok_or(SocketError::HostUnreachable)?;
        if data.len() > MAX_PAYLOAD {
            return Err(SocketError::MessageTooLong);
        }
        if !data.is_empty() {
            let datagram = Outgoing::Datagram { peer, bytes: data.to_vec() };
            self.out.send(datagram).map_err(|_| SocketError::NetworkDown)?;
        }
        Ok(data.len())
    }

    fn recv_from(&self, socket: Sock, data: &mut [u8]) -> SocketResult<(usize, SocketAddrV4)> {
        let ((bytes, from), again) = {
            let mut state = self.shared.lock();
            let entry = state.sockets.get_mut(&socket).ok_or(SocketError::NotASocket)?;
            if entry.port.is_none() {
                return Err(SocketError::InvalidArgument);
            }
            let datagram = entry.inbox.pop_front().ok_or(SocketError::WouldBlock)?;
            // WSAEventSelect re-arms a read that leaves data behind.
            (datagram, entry.ready_event())
        };
        if let Some(event) = again {
            event.set();
        }
        let count = data.len().min(bytes.len());
        data[..count].copy_from_slice(&bytes[..count]);
        Ok((count, from))
    }

    fn select_event(&self, socket: Sock, event: &Event) -> SocketResult {
        let ready = {
            let mut state = self.shared.lock();
            let entry = state.sockets.get_mut(&socket).ok_or(SocketError::NotASocket)?;
            entry.event = Some(Event::clone(event));
            state.game = Some(socket);
            state.game_made = true;
            state.replay()
        };
        if let Some(event) = ready {
            event.set();
        }
        Ok(())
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
        address.into_iter().collect()
    }

    fn reverse_lookup(&self, address: Ipv4Addr) -> Option<Vec<u8>> {
        peer_of(address).map(|peer| peer_name(peer).into_bytes())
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

    #[test]
    fn a_launch_admits_the_held_peers_of_its_own_relay() {
        let host = |tag: u8| {
            let mut state =
                State { is_host: true, holding: true, game_made: true, game: Some(1), ..Default::default() };
            state.sockets.insert(1, Socket::default());
            state.data(3, vec![tag]);
            Arc::new(Shared(Mutex::new(state)))
        };
        let waiting = |shared: &Shared| shared.lock().sockets[&1].inbox.len();
        let (first, second) = (host(1), host(2));
        let held = [&first, &second].map(|shared| HeldPeers(Arc::downgrade(shared)));
        let [of_first, of_second] = held;
        of_first.admit();
        assert_eq!((waiting(&first), waiting(&second)), (1, 0));
        // a relay that closed meanwhile has nobody to admit
        drop(second);
        of_second.admit();
    }
}
