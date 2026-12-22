//! The TCP/IP plug-in's logic, generic over `Host`: the result codes and every branch are the former C++
//! (`TCP Protocol.cpp`), including its error paths (a would-block is 7, a closed peer 9, ...).
//!
//! Changes from the C++, kept small: `strcpy` into the fixed packet fields is bounded; the 1-second query loop's
//! sockets are closed on its failure paths too; a datagram's cipher loop has no 16-bit counter limit; the searcher
//! thread is a Rust thread woken by a channel instead of TSEvents, and it no longer sets the FPU mode.

use std::net::{Ipv4Addr, SocketAddrV4};
use std::sync::atomic::{AtomicBool, AtomicIsize, AtomicU32, Ordering};
use std::sync::mpsc::{self, RecvTimeoutError, Sender};
use std::sync::{Arc, Mutex};
use std::thread::JoinHandle;
use std::time::Duration;

use ee_base::random::URandom;

use crate::cipher::Cipher;
use crate::host::*;

/// Why an NPIM entry point did not do its work; [`code`](Self::code) is the number the engine passes on.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum ProtocolError {
    /// A socket call failed; its error was recorded with the engine.
    Native,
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
            Self::Native => 1,
            Self::BadIndex => 3,
            Self::WouldBlock => 7,
            Self::Unavailable => 9,
            Self::IndexRange => 10,
            Self::BadTransfer => 13,
        }
    }
}

impl std::fmt::Display for ProtocolError {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.write_str(match self {
            Self::Native => "a socket call failed",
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

/// A connection handle (`TCPConnection`): the engine's handle slot holds a pointer to one.
#[derive(Clone, Copy)]
pub struct Connection {
    pub socket: Sock,
    /// The peer address (read back by `connect_for_xfer`, whose "host" is the client's game connection).
    pub address: SocketAddrV4,
    /// 1 = stream.
    pub state: i32,
}

/// A hosted server (`TCPServer`).
pub struct Server {
    pub socket: Sock,
    pub xfer_socket: Sock,
    /// The datagram peers; a reset one has port 0.
    pub clients: Vec<SocketAddrV4>,
    pub connections: Vec<Option<Connection>>,
    pub listening: bool,
    pub xfer: bool,
    pub name: Vec<u8>,
    pub address: Vec<u8>,
    /// The bound port.
    pub port: u16,
    pub allow_new_connections: bool,
    pub flag55: bool,
    pub announce: bool,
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
    socket_lock: Mutex<()>,
    xfer_lock: Mutex<()>,
    cipher: Mutex<Cipher>,
    random: Mutex<Option<URandom>>,
    valid: AtomicBool,
    xfer_socket: AtomicIsize,
    listen_socket: AtomicIsize,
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
            socket_lock: Mutex::new(()),
            xfer_lock: Mutex::new(()),
            cipher: Mutex::new(Cipher::new()),
            random: Mutex::new(None),
            valid: AtomicBool::new(false),
            xfer_socket: AtomicIsize::new(SOCK_INVALID),
            listen_socket: AtomicIsize::new(SOCK_INVALID),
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

    fn record_error(&self) {
        self.host.record_native_error(self.last_error_code());
        self.host.native_error();
    }

    /// The last failed call's number for the engine (0 when none failed).
    fn last_error_code(&self) -> u32 {
        self.host.last_error().map_or(0, SocketError::code)
    }

    fn record(&self, error: SocketError) {
        self.host.record_native_error(error.code());
        self.host.native_error();
    }

    fn native_error_code(&self) -> ProtocolError {
        self.record_error();
        ProtocolError::Native
    }

    fn native_error(&self, error: SocketError) -> ProtocolError {
        self.record(error);
        ProtocolError::Native
    }

    /// A datagram send's result code.
    fn sent_code(&self, sent: Result<usize, SocketError>, size: usize) -> Status {
        match sent {
            Ok(count) if count == size => Ok(()),
            Ok(_) => Err(ProtocolError::Unavailable),
            Err(error) => Err(self.native_error(error)),
        }
    }

    /// A stream read's result code: `received` is set on success and on a would-block.
    fn received_code(&self, read: Result<usize, SocketError>, received: &mut u32) -> Status {
        match read {
            Ok(0) => Err(ProtocolError::Unavailable),
            Ok(count) => {
                *received = count as u32;
                Ok(())
            }
            Err(SocketError::WouldBlock) => {
                *received = 0;
                Err(ProtocolError::WouldBlock)
            }
            Err(error) => {
                self.host.record_native_error(error.code());
                Err(ProtocolError::Native)
            }
        }
    }

    fn would_block_or_error(&self, error: SocketError) -> Status {
        self.host.record_native_error(error.code());
        if error == SocketError::WouldBlock {
            Err(ProtocolError::WouldBlock)
        } else {
            Err(ProtocolError::Native)
        }
    }

    fn new_key(&self) -> u8 {
        let mut random = self.random.lock().expect("no panics while locked");
        let Some(random) = random.as_mut() else {
            return 1;
        };
        (random.generate() * 254.0 + 1.0) as i32 as u8
    }

    fn encipher(&self, data: &mut [u8], key: u8) {
        self.cipher.lock().expect("no panics while locked").apply(data, key);
    }

    /// `NPIMActivate`.
    pub fn activate(&self) -> Status {
        if !self.host.startup() {
            self.host.record_native_error(self.last_error_code());
            return Err(ProtocolError::Native);
        }
        let probe = self.host.open(SOCK_STREAM);
        if probe == SOCK_INVALID {
            return Err(ProtocolError::Unavailable);
        }
        self.host.close(probe);
        self.valid.store(true, Ordering::Relaxed);
        *self.random.lock().expect("no panics while locked") = Some(URandom::new(self.host.time_ms()));
        self.get_status();
        Ok(())
    }

    /// `NPIMDeactivate`.
    pub fn deactivate(&self) -> Status {
        if !self.host.cleanup() {
            self.host.record_native_error(self.last_error_code());
            return Err(ProtocolError::Native);
        }
        self.cipher.lock().expect("no panics while locked").clear();
        *self.random.lock().expect("no panics while locked") = None;
        self.valid.store(false, Ordering::Relaxed);
        Ok(())
    }

    /// `NPIMGetStatus`: (re)fills the cipher's key buffer.
    pub fn get_status(&self) {
        self.cipher.lock().expect("no panics while locked").fill_key_buffer();
    }

    pub fn close_connection(&self, slot: &mut Option<Box<Connection>>) -> Status {
        let mut result;
        let closed = slot.as_ref().is_some_and(|c| self.host.close(c.socket));
        if closed {
            *slot = None;
            result = Ok(());
        } else {
            result = Err(self.native_error_code());
        }
        if !self.host.close(self.listen_socket.load(Ordering::Relaxed)) {
            result = Err(self.native_error_code());
        }
        result
    }

    pub fn close_server(&self, slot: &mut Option<Box<Server>>) -> Status {
        let Some(server) = slot.as_mut() else {
            return Ok(());
        };
        let mut result = Ok(());
        if server.listening && !self.host.close(server.socket) {
            result = Err(self.native_error_code());
        }
        if server.xfer && !self.host.close(server.xfer_socket) {
            result = Err(self.native_error_code());
        }
        if !self.host.close(self.listen_socket.load(Ordering::Relaxed)) {
            result = Err(self.native_error_code());
        }
        if result.is_ok() {
            *slot = None;
        }
        result
    }

    pub fn accept(&self, server: &Server, out: &mut Option<Box<Connection>>) -> Status {
        if !server.listening {
            return Err(ProtocolError::Unavailable);
        }
        match self.host.accept(server.socket) {
            Ok((socket, _)) => {
                *out = Some(Box::new(Connection { socket, address: ANY, state: 1 }));
                Ok(())
            }
            Err(error) => self.would_block_or_error(error),
        }
    }

    pub fn accept_for_xfer(&self, server: &mut Server, out: &mut Option<Box<Connection>>) -> Status {
        let _lock = self.xfer_lock.lock().expect("no panics while locked");
        let (socket, peer) = match self.host.accept(self.listen_socket.load(Ordering::Relaxed)) {
            Ok(accepted) => accepted,
            Err(error) => return self.would_block_or_error(error),
        };
        let slot = server.clients.iter().position(|c| c.port() != 0 && peer.ip() == c.ip());
        let Some(i) = slot else {
            self.host.close(socket);
            return Err(ProtocolError::BadTransfer);
        };
        let conn = Connection { socket, address: ANY, state: 1 };
        *out = Some(Box::new(conn));
        if server.connections.len() <= i {
            server.connections.resize(i + 1, None);
        }
        server.connections[i] = Some(conn);
        Ok(())
    }

    pub fn allow_new_connections(&self, server: &mut Server, allow: bool) {
        server.allow_new_connections = allow;
    }

    /// `NPIMConnect`. `kind` 1 = stream, otherwise datagram; 0 is [`ProtocolError::Unavailable`].
    #[allow(clippy::too_many_arguments)]
    pub fn connect(
        &self,
        name: &[u8],
        host_name: &[u8],
        address: &[u8],
        kind: i32,
        event: &Event,
        adapter: u32,
        out: &mut Option<Box<Connection>>,
    ) -> Status {
        if kind == 0 {
            return Err(ProtocolError::Unavailable);
        }
        self.adapter_index.store(self.find_adapter_address_index(adapter), Ordering::Relaxed);
        let (socket, target) = self.resolve_address(name, host_name, address, kind)?;
        if kind == 1 && !self.host.connect(socket, target) {
            let code = Err(self.native_error_code());
            self.host.close(socket);
            return code;
        }
        let _lock = self.socket_lock.lock().expect("no panics while locked");
        if self.host.bind(socket, ANY) {
            self.host.select_event(socket, event, EVENT_READ);
            *out = Some(Box::new(Connection { socket, address: target, state: kind }));
            Ok(())
        } else {
            self.host.record_native_error(self.last_error_code());
            self.host.close(socket);
            Err(ProtocolError::Native)
        }
    }

    /// `NPIMConnectForXfer`: `host` is the client's game connection.
    pub fn connect_for_xfer(
        &self,
        host: Option<&Connection>,
        mode: i32,
        event: &Event,
        out: &mut Option<Box<Connection>>,
    ) -> Status {
        let Some(host) = host.filter(|_| mode == 1) else {
            return Err(ProtocolError::BadTransfer);
        };
        let socket = self.host.open(SOCK_STREAM);
        self.xfer_socket.store(socket, Ordering::Relaxed);
        if socket != SOCK_INVALID {
            let address = SocketAddrV4::new(*host.address.ip(), self.port(XFER_PORT));
            if self.host.connect(socket, address) {
                *out = Some(Box::new(Connection { socket, address, state: 1 }));
                self.host.select_event(socket, event, EVENT_READ);
                return Ok(());
            }
        }
        Err(self.native_error_code())
    }

    /// The socket for a connection to a game and the game's address; else the result code.
    fn resolve_address(
        &self,
        name: &[u8],
        host_name: &[u8],
        address: &[u8],
        kind: i32,
    ) -> Result<(Sock, SocketAddrV4), ProtocolError> {
        let detected = self.detected.lock().expect("no panics while locked");
        let socket = self.host.open(if kind == 1 { SOCK_STREAM } else { SOCK_DGRAM });
        if socket == SOCK_INVALID {
            return Err(self.native_error_code());
        }
        if !detected.is_empty() {
            let found = detected.iter().find(|g| g.name == name && g.host == host_name && g.address == address);
            match found {
                Some(game) => {
                    let found = if kind == 1 { game.stream_address } else { game.datagram_address };
                    Ok((socket, SocketAddrV4::new(*found.ip(), self.port(GAME_PORT))))
                }
                None => {
                    self.host.close(socket);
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
                    self.host.close(socket); // the C++ leaked it here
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
        match server.clients.get(index as usize) {
            Some(client) => Ok(client.ip().to_string().into_bytes()),
            None => Err(ProtocolError::BadIndex),
        }
    }

    pub fn detected_game(&self, index: u32) -> Option<DetectedGame> {
        self.detected.lock().expect("no panics while locked").get(index as usize).cloned()
    }

    pub fn detected_game_count(&self) -> u32 {
        self.detected.lock().expect("no panics while locked").len() as u32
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
            let socket = self.host.open(SOCK_DGRAM);
            if socket != SOCK_INVALID {
                let remote = SocketAddrV4::new(Ipv4Addr::new(128, 127, 126, 125), 7);
                if self.host.connect(socket, remote) {
                    if let Some(bound) = self.host.local_address(socket) {
                        local = *bound.ip();
                    }
                }
                self.host.close(socket);
            }
        }
        local.to_string().into_bytes()
    }

    pub fn is_alive(&self, connection: &Connection) -> bool {
        if connection.state != 1 {
            return true;
        }
        let mut byte = [0u8; 1];
        match self.host.peek(connection.socket, &mut byte) {
            Ok(count) => count > 0,
            Err(error) => error == SocketError::WouldBlock,
        }
    }

    /// Creates a non-blocking stream or datagram socket bound to `*port` (restarting the plug-in first, as the C++
    /// `CreateSocket` does); `(result, socket, bound port)`.
    fn create_socket(&self, kind: i32, port: u16) -> (Status, Sock, u16) {
        // (a failure shows in the socket call below)
        let _ = self.deactivate();
        let _ = self.activate();
        let socket = self.host.open(if kind == 1 { SOCK_STREAM } else { SOCK_DGRAM });
        if socket == SOCK_INVALID {
            return (Err(self.native_error_code()), SOCK_INVALID, port);
        }
        if !self.host.set_non_blocking(socket, true) {
            let code = Err(self.native_error_code());
            self.host.close(socket);
            return (code, SOCK_INVALID, port);
        }
        let bound = if self.host.bind(socket, SocketAddrV4::new(Ipv4Addr::UNSPECIFIED, port)) {
            self.host.local_address(socket)
        } else {
            None
        };
        let Some(bound) = bound.map(|address| address.port()) else {
            let code = Err(self.native_error_code());
            self.host.close(socket);
            return (code, SOCK_INVALID, port);
        };
        if kind != 1 || self.host.listen(socket, MAX_BACKLOG) {
            (Ok(()), socket, bound)
        } else {
            let code = Err(self.native_error_code());
            self.host.close(socket);
            (code, SOCK_INVALID, bound)
        }
    }

    /// `NPIMPublish`. `listening`/`xfer` are the flag bits; `flag55` = the engine's "do not check for duplicates".
    #[allow(clippy::too_many_arguments)]
    pub fn publish(
        self: &Arc<Self>,
        name: &[u8],
        address: &[u8],
        listening: bool,
        xfer: bool,
        data_event: &Event,
        listen_event: &Event,
        accept_event: &Event,
        out: &mut Option<Box<Server>>,
        flag55: bool,
        announce: bool,
        adapter: u32,
    ) -> Status {
        let mut port = self.port(GAME_PORT);
        let found = if !flag55 && self.query_games(name).is_ok() {
            let games = self.detected.lock().expect("no panics while locked");
            games.iter().any(|g| g.address == address)
        } else {
            false
        };
        if found {
            let error = self.host.native_error();
            self.host.record_native_error(error);
            return Err(ProtocolError::Native);
        }
        self.adapter_index.store(self.find_adapter_address_index(adapter), Ordering::Relaxed);
        let mut server = Box::new(Server {
            socket: SOCK_INVALID,
            xfer_socket: SOCK_INVALID,
            clients: Vec::new(),
            connections: Vec::new(),
            listening,
            xfer,
            name: Vec::new(),
            address: Vec::new(),
            port: 0,
            allow_new_connections: false,
            flag55,
            announce,
        });
        let mut result = Ok(());
        if listening {
            let (code, socket, bound) = self.create_socket(1, port);
            port = bound;
            result = code;
            if code.is_ok() {
                server.port = bound;
                server.socket = socket;
                server.allow_new_connections = false;
                self.host.select_event(socket, data_event, EVENT_READ);
            }
        }
        if result.is_ok() && xfer {
            let (code, socket, bound) = self.create_socket(2, port);
            result = code;
            if code.is_ok() {
                server.port = bound;
                server.xfer_socket = socket;
                server.allow_new_connections = true;
                self.host.select_event(socket, data_event, EVENT_READ);
            }
        }
        if result.is_err() {
            if server.socket != SOCK_INVALID {
                self.host.close(server.socket);
            }
            if server.xfer_socket != SOCK_INVALID {
                self.host.close(server.xfer_socket);
            }
            return result;
        }
        server.name = name.to_vec();
        server.address = address.to_vec();
        *out = Some(server);
        let listen = self.host.open(SOCK_STREAM);
        self.listen_socket.store(listen, Ordering::Relaxed);
        if listen == SOCK_INVALID || !self.host.set_non_blocking(listen, true) {
            self.host.record_native_error(self.last_error_code());
            self.host.close(listen);
            return Err(ProtocolError::Native);
        }
        let local = SocketAddrV4::new(Ipv4Addr::UNSPECIFIED, self.port(XFER_PORT));
        if !self.host.bind(listen, local) || !self.host.listen(listen, MAX_BACKLOG) {
            self.host.record_native_error(self.last_error_code());
            self.host.close(listen);
            return Err(ProtocolError::Native);
        }
        self.host.select_event(listen, listen_event, EVENT_READ);
        self.host.select_event(listen, accept_event, EVENT_ACCEPT);
        Ok(())
    }

    /// `NPIMReceive`: `(result, received)`. A datagram's discovery packets are dropped and other senders skipped.
    pub fn receive(&self, connection: &Connection, buffer: &mut [u8], received: &mut u32) -> Status {
        if connection.state == 1 {
            return self.received_code(self.host.recv(connection.socket, buffer), received);
        }
        loop {
            let (n, from) = match self.host.recv_from(connection.socket, buffer) {
                Ok((0, _)) => return Err(ProtocolError::Unavailable),
                Ok(read) => read,
                Err(error) => return self.received_code(Err(error), received),
            };
            let key = buffer[0];
            self.encipher(&mut buffer[1..n], key);
            if (n == ANNOUNCEMENT_PACKET_SIZE && buffer[1] == ANNOUNCEMENT_PACKET_TYPE)
                || (n == QUERY_PACKET_SIZE && buffer[1] == QUERY_PACKET_TYPE)
            {
                *received = 0;
                continue;
            }
            if from == connection.address {
                *received = n as u32;
                return Ok(());
            }
        }
    }

    /// `NPIMReceiveFrom`: returns the result; `received`/`index` as the C++.
    pub fn receive_from(&self, server: &mut Server, buffer: &mut [u8], received: &mut u32, index: &mut u32) -> Status {
        if !server.xfer {
            return Err(ProtocolError::Unavailable);
        }
        let (n, from) = match self.host.recv_from(server.xfer_socket, buffer) {
            Ok((0, _)) => return Err(ProtocolError::Unavailable),
            Ok(read) => read,
            Err(error) => return self.received_code(Err(error), received),
        };
        let key = buffer[0];
        self.encipher(&mut buffer[1..n], key);
        if n == QUERY_PACKET_SIZE && buffer[1] == QUERY_PACKET_TYPE {
            *received = 0;
            if c_field(&buffer[2..2 + NAME_FIELD]) == server.name.as_slice()
                && server.allow_new_connections
                && !server.flag55
                && server.announce
            {
                self.send_announcement(server, from);
            }
            return Err(ProtocolError::WouldBlock);
        }
        let existing = server.clients.iter().position(|&c| c == from);
        if let Some(i) = existing {
            *index = i as u32;
            *received = n as u32;
            return Ok(());
        }
        if n >= 4 && (buffer[1] == 0x22 || buffer[1] == 0x37) {
            if server.allow_new_connections && from.port() != 0 && server.clients.len() < MAX_CLIENTS {
                server.clients.push(from);
                *index = (server.clients.len() - 1) as u32;
                *received = n as u32;
                server.connections.push(None);
            } else {
                *index = 0;
                *received = 0;
            }
            return Ok(());
        }
        *received = 0;
        Err(ProtocolError::WouldBlock)
    }

    fn send_announcement(&self, server: &Server, mut from: SocketAddrV4) {
        let socket = self.host.open(SOCK_DGRAM);
        if socket == SOCK_INVALID {
            self.record_error();
            return;
        }
        let mut packet = [0u8; ANNOUNCEMENT_PACKET_SIZE];
        packet[1] = ANNOUNCEMENT_PACKET_TYPE;
        copy_c_string(&mut packet[2..2 + NAME_FIELD], &server.name);
        copy_c_string(&mut packet[0x43..0x43 + ADDRESS_FIELD], &server.address);
        let key = self.new_key();
        packet[0] = key;
        self.encipher(&mut packet[1..], key);
        from.set_port(self.port(GAME_PORT));
        if let Err(error) = self.host.send_to(socket, &packet, from) {
            self.record(error);
        }
        self.host.close(socket);
    }

    pub fn reset_client_connection(&self, server: &mut Server, index: u32) {
        if let Some(client) = server.clients.get_mut(index as usize) {
            client.set_port(0);
        }
    }

    /// `ResetXfer`: every client's transfer connection forgotten. The slots stay, one per client (`clients`), so a
    /// later `accept_for_xfer` binds its client's slot again (emptying the list made that index out of bounds: a
    /// saved game's launch reset the transfer, then accepted the joiner's connection, and the host panicked).
    pub fn reset_xfer(&self, server: &mut Server) {
        server.connections.iter_mut().for_each(|connection| *connection = None);
    }

    /// `NPIMSend`.
    pub fn send(&self, connection: &Connection, data: &mut [u8]) -> Status {
        if connection.state == 1 {
            let mut remaining = data;
            while !remaining.is_empty() {
                match self.host.send(connection.socket, remaining) {
                    Ok(count) => remaining = &mut remaining[count..],
                    Err(error) => return Err(self.native_error(error)),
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
        if !server.xfer {
            return Err(ProtocolError::Unavailable);
        }
        let Some(client) = server.clients.get(index as usize) else {
            return Err(ProtocolError::IndexRange);
        };
        if !data.is_empty() {
            let key = self.new_key();
            data[0] = key;
            self.encipher(&mut data[1..], key);
        }
        self.sent_code(self.host.send_to(server.xfer_socket, data, *client), data.len())
    }

    /// `NPIMSendSingle`: one datagram from a temporary socket. `Ok` when the socket could not even be opened, as the
    /// C++ does.
    pub fn send_single(&self, host_name: &[u8], port: u16, data: &[u8]) -> Status {
        let socket = self.host.open(SOCK_DGRAM);
        if socket == SOCK_INVALID {
            return Ok(());
        }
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
            if self.host.bind(socket, ANY) {
                result = self.sent_code(self.host.send_to(socket, data, to), data.len());
            } else {
                result = Err(self.native_error_code());
            }
        }
        self.host.close(socket);
        result
    }

    pub fn xfer_receive(&self, buffer: &mut [u8], received: &mut u32) -> Status {
        self.received_code(self.host.recv(self.xfer_socket.load(Ordering::Relaxed), buffer), received)
    }

    pub fn xfer_send_to(&self, server: &Server, index: u32, data: &[u8]) -> Status {
        let _lock = self.xfer_lock.lock().expect("no panics while locked");
        let Some(Some(connection)) = server.connections.get(index as usize) else {
            return Err(ProtocolError::IndexRange);
        };
        let socket = connection.socket;
        let mut remaining = data;
        while !remaining.is_empty() {
            match self.host.send(socket, remaining) {
                Ok(count) => remaining = &remaining[count..],
                Err(SocketError::WouldBlock) => self.host.sleep_ms(1),
                Err(_) => return Err(ProtocolError::Native),
            }
        }
        Ok(())
    }

    /// Broadcasts a game query and gathers the announcements answering within a second into the detected list.
    pub fn query_games(&self, name: &[u8]) -> Status {
        if name.is_empty() {
            return Ok(());
        }
        let _lock = self.socket_lock.lock().expect("no panics while locked");
        let send_socket = self.host.open(SOCK_DGRAM);
        if send_socket == SOCK_INVALID {
            return Err(self.native_error_code());
        }
        let result = self.query_games_with(send_socket, name);
        self.host.close(send_socket);
        result
    }

    fn query_games_with(&self, send_socket: Sock, name: &[u8]) -> Status {
        let to = SocketAddrV4::new(Ipv4Addr::BROADCAST, self.port(GAME_PORT));
        if !self.host.set_broadcast(send_socket, true) {
            return Err(self.native_error_code());
        }
        let local = SocketAddrV4::new(Ipv4Addr::UNSPECIFIED, self.port(GAME_PORT));
        let receive_socket = self.host.open(SOCK_DGRAM);
        if !self.host.bind(receive_socket, local) || !self.host.set_non_blocking(receive_socket, true) {
            let code = Err(self.native_error_code());
            self.host.close(receive_socket);
            return code;
        }
        let mut query = [0u8; QUERY_PACKET_SIZE];
        query[1] = QUERY_PACKET_TYPE;
        copy_c_string(&mut query[2..2 + NAME_FIELD], name);
        let key = self.new_key();
        query[0] = key;
        self.encipher(&mut query[1..], key);
        if let Err(error) = self.host.send_to(send_socket, &query, to) {
            let code = Err(self.native_error(error));
            self.host.close(receive_socket);
            return code;
        }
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
        *self.detected.lock().expect("no panics while locked") = found;
        self.host.close(receive_socket);
        Ok(())
    }

    /// `NPIMSearchForGame`: starts or stops the background search.
    pub fn search_for_game(self: &Arc<Self>, name: &[u8], start: bool) -> Status {
        if name.is_empty() {
            return Ok(());
        }
        let mut guard = self.searcher.lock().expect("no panics while locked");
        if start {
            if guard.is_none() {
                self.detected.lock().expect("no panics while locked").clear();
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
            self.detected.lock().expect("no panics while locked").clear();
        }
        Ok(())
    }

    #[cfg(test)]
    pub(crate) fn set_adapter_index(&self, index: u32) {
        self.adapter_index.store(index, Ordering::Relaxed);
    }

    #[cfg(test)]
    pub(crate) fn listen_socket(&self) -> Sock {
        self.listen_socket.load(Ordering::Relaxed)
    }

    #[cfg(test)]
    pub(crate) fn set_detected(&self, games: Vec<DetectedGame>) {
        *self.detected.lock().expect("no panics while locked") = games;
    }

    #[cfg(test)]
    pub(crate) fn key_buffer_filled(&self) -> bool {
        self.cipher.lock().expect("no panics while locked").key_buffer().is_some()
    }
}
