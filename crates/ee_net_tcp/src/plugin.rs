//! The TCP/IP plug-in's logic, generic over `Host`: the result codes and every branch are the former C++
//! (`TCP Protocol.cpp`), including its error paths (a would-block is 7, a closed peer 9, ...).
//!
//! Changes from the C++, kept small: `strcpy` into the fixed packet fields is bounded; the 1-second query loop's
//! sockets are closed on its failure paths too; a datagram's cipher loop has no 16-bit counter limit; the searcher
//! thread is a Rust thread woken by a channel instead of TSEvents, and it no longer sets the FPU mode.

use std::net::{Ipv4Addr, SocketAddrV4};
use std::sync::atomic::{AtomicBool, AtomicU32, Ordering};
use std::sync::mpsc::{self, RecvTimeoutError, Sender};
use std::sync::Arc;
use std::thread::JoinHandle;
use std::time::Duration;

use ee_base::random::URandom;
use parking_lot::Mutex;

use crate::cipher::Cipher;
use crate::host::*;

/// Why an NPIM entry point did not do its work; [`code`](Self::code) is the number the engine passes on.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum ProtocolError {
    /// A socket call failed.
    Socket(SocketError),
    /// The LAN has a game at this address already.
    Taken,
    /// No such client or detected game.
    BadIndex,
    /// Nothing has arrived yet.
    WouldBlock,
    /// The peer closed, the name is unknown, or the server was not opened for this.
    Unavailable,
    /// No client with that number to send to.
    IndexRange,
    /// A file transfer connection from no client of this server, or asked for without one.
    BadTransfer,
}

impl ProtocolError {
    pub const fn code(self) -> i32 {
        match self {
            Self::Socket(_) | Self::Taken => 1,
            Self::BadIndex => 3,
            Self::WouldBlock => 7,
            Self::Unavailable => 9,
            Self::IndexRange => 10,
            Self::BadTransfer => 13,
        }
    }
}

/// A read or an accept that failed; nothing being there yet is no failure of the socket.
impl From<SocketError> for ProtocolError {
    fn from(error: SocketError) -> Self {
        match error {
            SocketError::WouldBlock => Self::WouldBlock,
            error => Self::Socket(error),
        }
    }
}

impl std::fmt::Display for ProtocolError {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.write_str(match self {
            Self::Socket(error) => return write!(f, "a socket call failed: {error}"),
            Self::Taken => "a game has this address already",
            Self::BadIndex => "no such client or game",
            Self::WouldBlock => "nothing has arrived yet",
            Self::Unavailable => "not available",
            Self::IndexRange => "no client with that number",
            Self::BadTransfer => "no client for this file transfer",
        })
    }
}

impl std::error::Error for ProtocolError {}

/// An NPIM entry point's result.
pub type Status = Result<(), ProtocolError>;

/// The number the engine passes on for a result (0 for success).
pub fn status_code(status: Status) -> i32 {
    status.map_or_else(ProtocolError::code, |()| 0)
}

const GAME_PORT: u16 = 33334;
const XFER_PORT: u16 = 33335;
/// The port offset (`SIM_PORT_OFFSET`, TEST ONLY) that makes every port 0: the system picks a free one at the bind.
/// EE-SIM's default: a pair checked free at start could be taken by another process before the local server binds it,
/// whose publish then failed (and the random-map screen crashed on the unpublished server).
pub const ANY_PORT: i32 = -1;
const MAX_HOST_ADDRESSES: usize = 64;
const MAX_ADAPTERS: u32 = 64;
/// The most clients one server numbers. The engine keeps a client's number as a send slot of one byte, and 0xfe and
/// 0xff there are the server itself and no one: a 255th sender would have been taken for the server.
pub const MAX_CLIENTS: usize = 0xfe;
const QUERY_PACKET_SIZE: usize = 0x43;
const ANNOUNCEMENT_PACKET_SIZE: usize = 0x88;
const QUERY_PACKET_TYPE: u8 = 0x15;
const ANNOUNCEMENT_PACKET_TYPE: u8 = 0x16;
const NAME_FIELD: usize = 0x41;
const ADDRESS_FIELD: usize = 0x45;

/// An open connection (`TCPConnection`); [`Tcp::close_connection`] ends it.
#[derive(Clone, Copy, Debug)]
pub struct Connection {
    pub socket: Sock,
    /// The peer address (read back by `connect_for_xfer`, whose "host" is the client's game connection).
    pub address: SocketAddrV4,
    pub kind: SocketKind,
}

/// What a game is published with (`NPIMPublish`).
pub struct Publication<'a> {
    pub name: &'a [u8],
    pub address: &'a [u8],
    /// Open the stream socket / the datagram and transfer sockets.
    pub listening: bool,
    pub xfer: bool,
    /// Set when a client's packet, a transfer's bytes and a transfer's connection arrive.
    pub data_event: &'a Event,
    pub listen_event: &'a Event,
    pub accept_event: &'a Event,
    /// Publish even when the LAN has a game at this address: no search for one first.
    pub allow_duplicates: bool,
    /// Answer the LAN's game searches.
    pub announce: bool,
    /// The network adapter (1-based; 0: the system's choice).
    pub adapter: u32,
}

/// A hosted server (`TCPServer`). The threads of its game share it.
pub struct Server {
    /// The socket that takes stream connections, when the game was published with one.
    pub stream: Option<Sock>,
    /// The socket of the clients' datagrams, when the game was published with one.
    pub datagram: Option<Sock>,
    /// The bound port.
    pub port: u16,
    pub name: Vec<u8>,
    pub address: Vec<u8>,
    pub allow_duplicates: bool,
    pub announce: bool,
    allow_new_connections: AtomicBool,
    /// By the number the engine knows a client by. Never held across a socket call.
    clients: Mutex<Vec<ServedClient>>,
}

/// One client of a [`Server`].
#[derive(Clone, Copy, Debug)]
pub struct ServedClient {
    /// Its datagrams' address; a reset one has port 0.
    pub address: SocketAddrV4,
    /// Its file transfer connection, once accepted.
    pub transfer: Option<Connection>,
}

impl Server {
    /// A server with no sockets yet that takes new clients.
    pub fn new(name: &[u8], address: &[u8], allow_duplicates: bool, announce: bool) -> Self {
        Server {
            stream: None,
            datagram: None,
            port: 0,
            name: name.to_vec(),
            address: address.to_vec(),
            allow_duplicates,
            announce,
            allow_new_connections: AtomicBool::new(true),
            clients: Mutex::default(),
        }
    }

    pub fn allow_new_connections(&self, allow: bool) {
        self.allow_new_connections.store(allow, Ordering::Relaxed);
    }

    pub fn allows_new_connections(&self) -> bool {
        self.allow_new_connections.load(Ordering::Relaxed)
    }

    /// The client with a number, as it is now.
    pub fn client(&self, index: u32) -> Option<ServedClient> {
        self.clients.lock().get(index as usize).copied()
    }

    pub fn client_count(&self) -> usize {
        self.clients.lock().len()
    }

    /// The number of the client at `from`.
    fn client_at(&self, from: SocketAddrV4) -> Option<u32> {
        self.clients.lock().iter().position(|c| c.address == from).map(|i| i as u32)
    }

    /// A new client's number; None when the server takes no more.
    pub(crate) fn add_client(&self, address: SocketAddrV4) -> Option<u32> {
        let mut clients = self.clients.lock();
        if !self.allows_new_connections() || address.port() == 0 || clients.len() >= MAX_CLIENTS {
            return None;
        }
        clients.push(ServedClient { address, transfer: None });
        Some(clients.len() as u32 - 1)
    }

    /// Gives a transfer connection from `ip` to the client there; false when no client is.
    fn bind_transfer(&self, ip: Ipv4Addr, connection: Connection) -> bool {
        let mut clients = self.clients.lock();
        let client = clients.iter_mut().find(|c| c.address.port() != 0 && *c.address.ip() == ip);
        client.map(|c| c.transfer = Some(connection)).is_some()
    }

    /// A client's address is no longer its own: what comes from there is a new client's.
    pub fn reset_client_connection(&self, index: u32) {
        if let Some(client) = self.clients.lock().get_mut(index as usize) {
            client.address.set_port(0);
        }
    }

    /// `ResetXfer`: every client's transfer connection forgotten. The clients stay, so a later
    /// [`Tcp::accept_for_xfer`] binds each one's connection again.
    pub fn reset_xfer(&self) {
        self.clients.lock().iter_mut().for_each(|client| client.transfer = None);
    }
}

/// A game found by the LAN search.
#[derive(Clone)]
pub struct DetectedGame {
    pub stream_address: SocketAddrV4,
    pub datagram_address: SocketAddrV4,
    pub name: Vec<u8>,
    pub host: Vec<u8>,
    pub address: Vec<u8>,
}

struct Searcher {
    exit: Sender<()>,
    thread: JoinHandle<()>,
}

/// The plug-in. All state the engine sees is here or behind the raw handles.
pub struct Tcp<H: Host> {
    pub host: H,
    detected: Mutex<Vec<DetectedGame>>,
    /// One search at a time: each binds the game's port to hear the answers.
    search_lock: Mutex<()>,
    cipher: Mutex<Cipher>,
    random: Mutex<Option<URandom>>,
    valid: AtomicBool,
    /// This client's transfer connection.
    xfer_socket: Mutex<Option<Sock>>,
    /// Where the clients' transfer connections come in.
    listen_socket: Mutex<Option<Sock>>,
    adapter_index: AtomicU32,
    searcher: Mutex<Option<Searcher>>,
}

fn c_field(field: &[u8]) -> &[u8] {
    match field.iter().position(|&b| b == 0) {
        Some(end) => &field[..end],
        None => field,
    }
}

/// `strcpy` into a fixed field: the text, cut to fit, and its terminator.
fn copy_c_string(field: &mut [u8], text: &[u8]) {
    let count = text.len().min(field.len() - 1);
    field[..count].copy_from_slice(&text[..count]);
    field[count] = 0;
}

impl<H: Host> Tcp<H> {
    pub fn new(host: H) -> Self {
        Tcp {
            host,
            detected: Mutex::new(Vec::new()),
            search_lock: Mutex::new(()),
            cipher: Mutex::new(Cipher::new()),
            random: Mutex::new(None),
            valid: AtomicBool::new(false),
            xfer_socket: Mutex::new(None),
            listen_socket: Mutex::new(None),
            adapter_index: AtomicU32::new(0),
            searcher: Mutex::new(None),
        }
    }

    pub fn is_valid(&self) -> bool {
        self.valid.load(Ordering::Relaxed)
    }

    fn port(&self, port: u16) -> u16 {
        let offset = self.host.port_offset();
        if offset == ANY_PORT {
            return 0;
        }
        (i32::from(port) + offset) as u16
    }

    /// A datagram send's result code.
    fn sent_code(&self, sent: Result<usize, SocketError>, size: usize) -> Status {
        match sent {
            Ok(count) if count == size => Ok(()),
            Ok(_) => Err(ProtocolError::Unavailable),
            Err(error) => Err(ProtocolError::Socket(error)),
        }
    }

    /// A stream read's result: a closed peer is [`ProtocolError::Unavailable`].
    fn read_result(read: Result<usize, SocketError>) -> Result<usize, ProtocolError> {
        match read {
            Ok(0) => Err(ProtocolError::Unavailable),
            Ok(count) => Ok(count),
            Err(error) => Err(error.into()),
        }
    }

    fn new_key(&self) -> u8 {
        let mut random = self.random.lock();
        let Some(random) = random.as_mut() else {
            return 1;
        };
        (random.generate() * 254.0 + 1.0) as i32 as u8
    }

    fn encipher(&self, data: &mut [u8], key: u8) {
        self.cipher.lock().apply(data, key);
    }

    /// `NPIMActivate`.
    pub fn activate(&self) -> Status {
        self.host.startup().map_err(ProtocolError::Socket)?;
        let probe = self.host.open(SocketKind::Stream).map_err(|_| ProtocolError::Unavailable)?;
        self.close_unused(probe);
        self.valid.store(true, Ordering::Relaxed);
        *self.random.lock() = Some(URandom::new(self.host.time_ms()));
        self.get_status();
        Ok(())
    }

    /// `NPIMDeactivate`.
    pub fn deactivate(&self) -> Status {
        self.host.cleanup().map_err(ProtocolError::Socket)?;
        self.cipher.lock().clear();
        *self.random.lock() = None;
        self.valid.store(false, Ordering::Relaxed);
        Ok(())
    }

    /// `NPIMGetStatus`: (re)fills the cipher's key buffer.
    pub fn get_status(&self) {
        self.cipher.lock().fill_key_buffer();
    }

    /// Closes a connection, and the plug-in's transfer listener with it: the result says whether both closed.
    pub fn close_connection(&self, connection: Connection) -> Status {
        let closed = self.close_socket(connection.socket);
        closed.and(self.close_listener())
    }

    /// Closes a server's sockets and the transfer listener: the result says whether all closed.
    pub fn close_server(&self, server: &Server) -> Status {
        let stream = server.stream.map_or(Ok(()), |socket| self.close_socket(socket));
        let datagram = server.datagram.map_or(Ok(()), |socket| self.close_socket(socket));
        let listener = self.close_listener();
        stream.and(datagram).and(listener)
    }

    fn close_listener(&self) -> Status {
        let listener = self.listen_socket.lock().take();
        listener.map_or(Ok(()), |socket| self.close_socket(socket))
    }

    fn close_socket(&self, socket: Sock) -> Status {
        self.host.close(socket).map_err(ProtocolError::Socket)
    }

    /// Closes a socket that did its work or whose own call failed: only that call's result counts.
    fn close_unused(&self, socket: Sock) {
        let _ = self.host.close(socket);
    }

    pub fn accept(&self, server: &Server) -> Result<Connection, ProtocolError> {
        let listener = server.stream.ok_or(ProtocolError::Unavailable)?;
        let (socket, _) = self.host.accept(listener)?;
        Ok(Connection { socket, address: ANY, kind: SocketKind::Stream })
    }

    /// A client's file transfer connection, given to its client (by address; the port is not compared).
    pub fn accept_for_xfer(&self, server: &Server) -> Result<Connection, ProtocolError> {
        let listener = (*self.listen_socket.lock()).ok_or(ProtocolError::Unavailable)?;
        let (socket, peer) = self.host.accept(listener)?;
        let connection = Connection { socket, address: ANY, kind: SocketKind::Stream };
        if !server.bind_transfer(*peer.ip(), connection) {
            self.close_unused(socket);
            return Err(ProtocolError::BadTransfer);
        }
        Ok(connection)
    }

    /// `NPIMConnect`.
    pub fn connect(
        &self,
        name: &[u8],
        host_name: &[u8],
        address: &[u8],
        kind: SocketKind,
        event: &Event,
        adapter: u32,
    ) -> Result<Connection, ProtocolError> {
        self.adapter_index.store(self.find_adapter_address_index(adapter), Ordering::Relaxed);
        let (socket, target) = self.resolve_address(name, host_name, address, kind)?;
        let ready = match kind {
            SocketKind::Stream => self.host.connect(socket, target),
            SocketKind::Datagram => Ok(()),
        };
        self.or_close(socket, ready.and_then(|()| self.host.bind(socket, ANY)))?;
        self.signal_on(socket, event, EVENT_READ);
        Ok(Connection { socket, address: target, kind })
    }

    /// `NPIMConnectForXfer`: `host` is the client's game connection.
    pub fn connect_for_xfer(&self, host: &Connection, event: &Event) -> Result<Connection, ProtocolError> {
        *self.xfer_socket.lock() = None;
        let socket = self.host.open(SocketKind::Stream).map_err(ProtocolError::Socket)?;
        let address = SocketAddrV4::new(*host.address.ip(), self.port(XFER_PORT));
        self.or_close(socket, self.host.connect(socket, address))?;
        *self.xfer_socket.lock() = Some(socket);
        self.signal_on(socket, event, EVENT_READ);
        Ok(Connection { socket, address, kind: SocketKind::Stream })
    }

    /// The result of the calls that prepared a new socket; a failure closes it.
    fn or_close(&self, socket: Sock, result: SocketResult) -> Status {
        result.map_err(|error| {
            self.close_unused(socket);
            ProtocolError::Socket(error)
        })
    }

    /// Has `event` set when `socket` is ready for what `mask` names. A socket that cannot signal says so again at its
    /// next call.
    fn signal_on(&self, socket: Sock, event: &Event, mask: u32) {
        let _ = self.host.select_event(socket, event, mask);
    }

    /// The socket for a connection to a game and the game's address; else the result code.
    fn resolve_address(
        &self,
        name: &[u8],
        host_name: &[u8],
        address: &[u8],
        kind: SocketKind,
    ) -> Result<(Sock, SocketAddrV4), ProtocolError> {
        let detected = self.detected.lock();
        let socket = self.host.open(kind).map_err(ProtocolError::Socket)?;
        if !detected.is_empty() {
            let found = detected.iter().find(|g| g.name == name && g.host == host_name && g.address == address);
            match found {
                Some(game) => {
                    let found = match kind {
                        SocketKind::Stream => game.stream_address,
                        SocketKind::Datagram => game.datagram_address,
                    };
                    Ok((socket, SocketAddrV4::new(*found.ip(), self.port(GAME_PORT))))
                }
                None => {
                    self.close_unused(socket);
                    Err(ProtocolError::BadIndex)
                }
            }
        } else {
            // gethostbyname, else (a dotted address) inet_addr + gethostbyaddr
            let found =
                self.host.resolve_ipv4(name).first().copied().or_else(|| {
                    self.host.parse_ipv4(name).filter(|&parsed| self.host.reverse_lookup(parsed).is_some())
                });
            match found {
                Some(ip) => Ok((socket, SocketAddrV4::new(ip, self.port(GAME_PORT)))),
                None => {
                    self.close_unused(socket);
                    Err(ProtocolError::Unavailable)
                }
            }
        }
    }

    /// The index of an adapter's IP in the local host's address list (0 when not found).
    fn find_adapter_address_index(&self, adapter: u32) -> u32 {
        if adapter == 0 {
            return 0;
        }
        let adapters = self.host.adapters(MAX_ADAPTERS);
        if adapters.is_empty() {
            return 0;
        }
        let Some(chosen) = adapters.get(adapter as usize - 1) else {
            return 0;
        };
        if chosen.address.is_unspecified() {
            return 0;
        }
        let Some(name) = self.host.host_name() else {
            return 0;
        };
        let addresses = self.local_addresses(&name);
        addresses.iter().position(|&a| a == chosen.address).map_or(0, |i| i as u32)
    }

    /// The first addresses a name resolves to, as many as the C++ kept.
    fn local_addresses(&self, name: &[u8]) -> Vec<Ipv4Addr> {
        let mut addresses = self.host.resolve_ipv4(c_field(name));
        addresses.truncate(MAX_HOST_ADDRESSES);
        addresses
    }

    pub fn get_client_address(&self, server: &Server, index: u32) -> Result<Vec<u8>, ProtocolError> {
        let client = server.client(index).ok_or(ProtocolError::BadIndex)?;
        Ok(client.address.ip().to_string().into_bytes())
    }

    pub fn detected_game(&self, index: u32) -> Option<DetectedGame> {
        self.detected.lock().get(index as usize).cloned()
    }

    pub fn detected_game_count(&self) -> u32 {
        self.detected.lock().len() as u32
    }

    /// Up to 10 adapter descriptions, in the system's order.
    pub fn enumerate_network_adapters(&self) -> Vec<Vec<u8>> {
        self.host.adapters(10).into_iter().take(10).map(|a| a.description).collect()
    }

    /// `NPIMGetLocalAddress`: the chosen adapter's address as text, else the address a UDP socket gets.
    pub fn get_local_address(&self, adapter: u32) -> Vec<u8> {
        let index = self.find_adapter_address_index(adapter);
        self.adapter_index.store(index, Ordering::Relaxed);
        let mut local = self
            .host
            .host_name()
            .and_then(|name| self.local_addresses(&name).get(index as usize).copied())
            .unwrap_or(Ipv4Addr::UNSPECIFIED);
        if local.is_unspecified() {
            if let Ok(socket) = self.host.open(SocketKind::Datagram) {
                let remote = SocketAddrV4::new(Ipv4Addr::new(128, 127, 126, 125), 7);
                let bound = self.host.connect(socket, remote).and_then(|()| self.host.local_address(socket));
                if let Ok(bound) = bound {
                    local = *bound.ip();
                }
                self.close_unused(socket);
            }
        }
        local.to_string().into_bytes()
    }

    pub fn is_alive(&self, connection: &Connection) -> bool {
        if connection.kind == SocketKind::Datagram {
            return true;
        }
        let mut byte = [0u8; 1];
        match self.host.peek(connection.socket, &mut byte) {
            Ok(count) => count > 0,
            Err(error) => error == SocketError::WouldBlock,
        }
    }

    /// Creates a non-blocking stream or datagram socket bound to `port` (restarting the plug-in first, as the C++
    /// `CreateSocket` does): the socket and its bound port.
    fn create_socket(&self, kind: SocketKind, port: u16) -> Result<(Sock, u16), ProtocolError> {
        // (a failure shows in the socket call below)
        let _ = self.deactivate();
        let _ = self.activate();
        let socket = self.host.open(kind).map_err(ProtocolError::Socket)?;
        let ready = || -> SocketResult<u16> {
            self.host.set_non_blocking(socket, true)?;
            self.host.bind(socket, SocketAddrV4::new(Ipv4Addr::UNSPECIFIED, port))?;
            let bound = self.host.local_address(socket)?.port();
            if kind == SocketKind::Stream {
                self.host.listen(socket, MAX_BACKLOG)?;
            }
            Ok(bound)
        };
        ready().map(|bound| (socket, bound)).map_err(|error| {
            self.close_unused(socket);
            ProtocolError::Socket(error)
        })
    }

    /// `NPIMPublish`: the game's sockets, and the listener for its clients' file transfers.
    pub fn publish(&self, game: &Publication) -> Result<Server, ProtocolError> {
        let port = self.port(GAME_PORT);
        if !game.allow_duplicates
            && self.query_games(game.name).is_ok()
            && self.detected.lock().iter().any(|g| g.address == game.address)
        {
            return Err(ProtocolError::Taken);
        }
        self.adapter_index.store(self.find_adapter_address_index(game.adapter), Ordering::Relaxed);
        let mut server = Server::new(game.name, game.address, game.allow_duplicates, game.announce);
        self.open_sockets(&mut server, game, port)?;
        if let Err(error) = self.open_transfer_listener(game) {
            server.stream.into_iter().chain(server.datagram).for_each(|socket| self.close_unused(socket));
            return Err(error);
        }
        Ok(server)
    }

    /// The server's stream socket and then its datagram socket, on the port the first one got.
    fn open_sockets(&self, server: &mut Server, game: &Publication, mut port: u16) -> Status {
        if game.listening {
            let (socket, bound) = self.create_socket(SocketKind::Stream, port)?;
            port = bound;
            (server.stream, server.port) = (Some(socket), bound);
            self.signal_on(socket, game.data_event, EVENT_READ);
        }
        if game.xfer {
            let (socket, bound) = self
                .create_socket(SocketKind::Datagram, port)
                .inspect_err(|_| server.stream.into_iter().for_each(|socket| self.close_unused(socket)))?;
            (server.datagram, server.port) = (Some(socket), bound);
            self.signal_on(socket, game.data_event, EVENT_READ);
        }
        // (only the datagram socket takes new clients)
        server.allow_new_connections(game.xfer);
        Ok(())
    }

    fn open_transfer_listener(&self, game: &Publication) -> Status {
        let listener = self.host.open(SocketKind::Stream).map_err(ProtocolError::Socket)?;
        let local = SocketAddrV4::new(Ipv4Addr::UNSPECIFIED, self.port(XFER_PORT));
        let ready = self
            .host
            .set_non_blocking(listener, true)
            .and_then(|()| self.host.bind(listener, local))
            .and_then(|()| self.host.listen(listener, MAX_BACKLOG));
        self.or_close(listener, ready)?;
        if let Some(earlier) = self.listen_socket.lock().replace(listener) {
            self.close_unused(earlier);
        }
        self.signal_on(listener, game.listen_event, EVENT_READ);
        self.signal_on(listener, game.accept_event, EVENT_ACCEPT);
        Ok(())
    }

    /// `NPIMReceive`: the bytes received. A datagram's discovery packets are dropped and other senders skipped.
    pub fn receive(&self, connection: &Connection, buffer: &mut [u8]) -> Result<usize, ProtocolError> {
        if connection.kind == SocketKind::Stream {
            return Self::read_result(self.host.recv(connection.socket, buffer));
        }
        loop {
            let (n, from) = self.receive_datagram(connection.socket, buffer)?;
            let discovery = (n == ANNOUNCEMENT_PACKET_SIZE && buffer[1] == ANNOUNCEMENT_PACKET_TYPE)
                || (n == QUERY_PACKET_SIZE && buffer[1] == QUERY_PACKET_TYPE);
            if !discovery && from == connection.address {
                return Ok(n);
            }
        }
    }

    /// A datagram, deciphered, and its sender.
    fn receive_datagram(&self, socket: Sock, buffer: &mut [u8]) -> Result<(usize, SocketAddrV4), ProtocolError> {
        let (n, from) = self.host.recv_from(socket, buffer)?;
        if n == 0 {
            return Err(ProtocolError::Unavailable);
        }
        let key = buffer[0];
        self.encipher(&mut buffer[1..n], key);
        Ok((n, from))
    }

    /// `NPIMReceiveFrom`: the bytes received and their client's number. A LAN search's query is answered, and
    /// other strangers' packets are dropped ([`ProtocolError::WouldBlock`]); a new client the server does not take
    /// reads as 0 bytes from client 0.
    pub fn receive_from(&self, server: &Server, buffer: &mut [u8]) -> Result<(usize, u32), ProtocolError> {
        let socket = server.datagram.ok_or(ProtocolError::Unavailable)?;
        let (n, from) = self.receive_datagram(socket, buffer)?;
        if n == QUERY_PACKET_SIZE && buffer[1] == QUERY_PACKET_TYPE {
            if c_field(&buffer[2..2 + NAME_FIELD]) == server.name.as_slice()
                && server.allows_new_connections()
                && !server.allow_duplicates
                && server.announce
            {
                self.send_announcement(server, from);
            }
            return Err(ProtocolError::WouldBlock);
        }
        if let Some(index) = server.client_at(from) {
            return Ok((n, index));
        }
        if n >= 4 && (buffer[1] == 0x22 || buffer[1] == 0x37) {
            return Ok(server.add_client(from).map_or((0, 0), |index| (n, index)));
        }
        Err(ProtocolError::WouldBlock)
    }

    fn send_announcement(&self, server: &Server, mut from: SocketAddrV4) {
        let Ok(socket) = self.host.open(SocketKind::Datagram) else { return };
        let mut packet = [0u8; ANNOUNCEMENT_PACKET_SIZE];
        packet[1] = ANNOUNCEMENT_PACKET_TYPE;
        copy_c_string(&mut packet[2..2 + NAME_FIELD], &server.name);
        copy_c_string(&mut packet[0x43..0x43 + ADDRESS_FIELD], &server.address);
        let key = self.new_key();
        packet[0] = key;
        self.encipher(&mut packet[1..], key);
        from.set_port(self.port(GAME_PORT));
        let _ = self.host.send_to(socket, &packet, from);
        self.close_unused(socket);
    }

    /// `NPIMSend`.
    pub fn send(&self, connection: &Connection, data: &mut [u8]) -> Status {
        if connection.kind == SocketKind::Stream {
            let mut remaining = data;
            while !remaining.is_empty() {
                match self.host.send(connection.socket, remaining) {
                    Ok(count) => remaining = &mut remaining[count..],
                    Err(error) => return Err(ProtocolError::Socket(error)),
                }
            }
            return Ok(());
        }
        if !data.is_empty() {
            let key = self.new_key();
            data[0] = key;
            self.encipher(&mut data[1..], key);
        }
        self.sent_code(self.host.send_to(connection.socket, data, connection.address), data.len())
    }

    /// `NPIMSendTo`.
    pub fn send_to(&self, server: &Server, index: u32, data: &mut [u8]) -> Status {
        let socket = server.datagram.ok_or(ProtocolError::Unavailable)?;
        let client = server.client(index).ok_or(ProtocolError::IndexRange)?;
        if !data.is_empty() {
            let key = self.new_key();
            data[0] = key;
            self.encipher(&mut data[1..], key);
        }
        self.sent_code(self.host.send_to(socket, data, client.address), data.len())
    }

    /// `NPIMSendSingle`: one datagram from a temporary socket. `Ok` when the socket could not even be opened, as the
    /// C++ does.
    pub fn send_single(&self, host_name: &[u8], port: u16, data: &[u8]) -> Status {
        let Ok(socket) = self.host.open(SocketKind::Datagram) else { return Ok(()) };
        let mut result = Ok(());
        let mut addresses = self.local_addresses(host_name);
        if addresses.is_empty() {
            if let Some(parsed) = self.host.parse_ipv4(host_name) {
                if self.host.reverse_lookup(parsed).is_some() {
                    addresses.push(parsed);
                }
            }
        }
        let mut to = ANY;
        if !addresses.is_empty() {
            // the index comes from the local host's list; an address the remote list lacks is 0
            let index = self.adapter_index.load(Ordering::Relaxed) as usize;
            let ip = addresses.get(index).copied().unwrap_or(Ipv4Addr::UNSPECIFIED);
            to = SocketAddrV4::new(ip, port);
        } else {
            result = Err(ProtocolError::Unavailable);
        }
        if result.is_ok() {
            result = match self.host.bind(socket, ANY) {
                Ok(()) => self.sent_code(self.host.send_to(socket, data, to), data.len()),
                Err(error) => Err(ProtocolError::Socket(error)),
            };
        }
        self.close_unused(socket);
        result
    }

    /// The bytes that came on this client's transfer connection.
    pub fn xfer_receive(&self, buffer: &mut [u8]) -> Result<usize, ProtocolError> {
        let socket = (*self.xfer_socket.lock()).ok_or(ProtocolError::Unavailable)?;
        Self::read_result(self.host.recv(socket, buffer))
    }

    /// The bytes on a client's transfer connection, all of them: waits while its buffer is full, holding no lock.
    pub fn xfer_send_to(&self, server: &Server, index: u32, data: &[u8]) -> Status {
        let transfer = server.client(index).and_then(|client| client.transfer).ok_or(ProtocolError::IndexRange)?;
        let socket = transfer.socket;
        let mut remaining = data;
        while !remaining.is_empty() {
            match self.host.send(socket, remaining) {
                Ok(count) => remaining = &remaining[count..],
                Err(SocketError::WouldBlock) => self.host.sleep_ms(1),
                Err(error) => return Err(ProtocolError::Socket(error)),
            }
        }
        Ok(())
    }

    /// Broadcasts a game query and gathers the announcements answering within a second into the detected list.
    pub fn query_games(&self, name: &[u8]) -> Status {
        if name.is_empty() {
            return Ok(());
        }
        let _one_search = self.search_lock.lock();
        let send_socket = self.host.open(SocketKind::Datagram).map_err(ProtocolError::Socket)?;
        let result = self.query_games_with(send_socket, name);
        self.close_unused(send_socket);
        result
    }

    fn query_games_with(&self, send_socket: Sock, name: &[u8]) -> Status {
        let to = SocketAddrV4::new(Ipv4Addr::BROADCAST, self.port(GAME_PORT));
        self.host.set_broadcast(send_socket, true).map_err(ProtocolError::Socket)?;
        let local = SocketAddrV4::new(Ipv4Addr::UNSPECIFIED, self.port(GAME_PORT));
        let receive_socket = self.host.open(SocketKind::Datagram).map_err(ProtocolError::Socket)?;
        let ready =
            self.host.bind(receive_socket, local).and_then(|()| self.host.set_non_blocking(receive_socket, true));
        self.or_close(receive_socket, ready)?;
        let mut query = [0u8; QUERY_PACKET_SIZE];
        query[1] = QUERY_PACKET_TYPE;
        copy_c_string(&mut query[2..2 + NAME_FIELD], name);
        let key = self.new_key();
        query[0] = key;
        self.encipher(&mut query[1..], key);
        self.or_close(receive_socket, self.host.send_to(send_socket, &query, to).map(drop))?;
        let mut found: Vec<DetectedGame> = Vec::new();
        self.host.collect_datagrams(receive_socket, 1000, &mut |packet, from| {
            let key = packet[0];
            self.encipher(&mut packet[1..], key);
            if packet.len() == ANNOUNCEMENT_PACKET_SIZE && packet[1] == ANNOUNCEMENT_PACKET_TYPE {
                let ip = from.ip().to_string().into_bytes();
                if found.iter().all(|g| g.name != ip) {
                    found.push(DetectedGame {
                        name: ip,
                        host: c_field(&packet[2..2 + NAME_FIELD]).to_vec(),
                        address: c_field(&packet[0x43..0x43 + ADDRESS_FIELD]).to_vec(),
                        stream_address: ANY,
                        datagram_address: from,
                    });
                }
            }
        });
        *self.detected.lock() = found;
        self.close_unused(receive_socket);
        Ok(())
    }

    /// `NPIMSearchForGame`: starts or stops the background search.
    pub fn search_for_game(self: &Arc<Self>, name: &[u8], start: bool) -> Status {
        if name.is_empty() {
            return Ok(());
        }
        let mut guard = self.searcher.lock();
        if start {
            if guard.is_none() {
                self.detected.lock().clear();
                let (exit, inbox) = mpsc::channel();
                let tcp = Arc::clone(self);
                let name = name.to_vec();
                let thread = std::thread::spawn(move || loop {
                    match inbox.recv_timeout(Duration::from_millis(50)) {
                        Ok(()) | Err(RecvTimeoutError::Disconnected) => break,
                        Err(RecvTimeoutError::Timeout) => {
                            // (a failed round leaves the list as it was; the next one tries again)
                            let _ = tcp.query_games(&name);
                        }
                    }
                });
                *guard = Some(Searcher { exit, thread });
            }
        } else {
            if let Some(searcher) = guard.take() {
                let _ = searcher.exit.send(());
                let _ = searcher.thread.join();
            }
            self.detected.lock().clear();
        }
        Ok(())
    }

    #[cfg(test)]
    pub(crate) fn set_adapter_index(&self, index: u32) {
        self.adapter_index.store(index, Ordering::Relaxed);
    }

    #[cfg(test)]
    pub(crate) fn listen_socket(&self) -> &Mutex<Option<Sock>> {
        &self.listen_socket
    }

    #[cfg(test)]
    pub(crate) fn set_detected(&self, games: Vec<DetectedGame>) {
        *self.detected.lock() = games;
    }

    #[cfg(test)]
    pub(crate) fn key_buffer_filled(&self) -> bool {
        self.cipher.lock().key_buffer().is_some()
    }
}
