//! The TCP/IP plug-in's logic, generic over `Host`: the result codes and every branch are the former C++
//! (`TCP Protocol.cpp`), including its error paths (a would-block is 7, a closed peer 9, ...).
//!
//! Changes from the C++, kept small: a datagram's cipher loop has no 16-bit counter limit; the search for games on the
//! LAN is gone (the lobby's discovery finds them).

use std::net::{Ipv4Addr, SocketAddrV4};
use std::sync::atomic::{AtomicBool, AtomicU32, Ordering};

use ee_base::random::URandom;
use parking_lot::Mutex;

use crate::cipher::Cipher;
use crate::host::*;

/// Why an NPIM entry point did not do its work; [`code`](Self::code) is the number the engine passes on.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum ProtocolError {
    /// A socket call failed.
    Socket(SocketError),
    /// No such client.
    BadIndex,
    /// Nothing has arrived yet.
    WouldBlock,
    /// The peer closed, the name is unknown, or the server was not opened for this.
    Unavailable,
    /// No client with that number to send to.
    IndexRange,
}

impl ProtocolError {
    pub const fn code(self) -> i32 {
        match self {
            Self::Socket(_) => 1,
            Self::BadIndex => 3,
            Self::WouldBlock => 7,
            Self::Unavailable => 9,
            Self::IndexRange => 10,
        }
    }
}

/// A read that failed; nothing being there yet is no failure of the socket.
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
            Self::BadIndex => "no such client",
            Self::WouldBlock => "nothing has arrived yet",
            Self::Unavailable => "not available",
            Self::IndexRange => "no client with that number",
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
/// The port offset (`SIM_PORT_OFFSET`, TEST ONLY) that makes the game port 0: the system picks a free one at the bind.
/// EE-SIM's default: a pair checked free at start could be taken by another process before the local server binds it,
/// whose publish then failed (and the random-map screen crashed on the unpublished server).
pub const ANY_PORT: i32 = -1;
const MAX_HOST_ADDRESSES: usize = 64;
const MAX_ADAPTERS: u32 = 64;
/// The most clients one server numbers. The engine keeps a client's number as a send slot of one byte, and 0xfe and
/// 0xff there are the server itself and no one: a 255th sender would have been taken for the server.
pub const MAX_CLIENTS: usize = 0xfe;

/// The first byte of a datagram: the key that the rest is enciphered with, 0 for none.
const KEY: usize = 0;
/// The byte after it: the kind of the message.
const KIND: usize = 1;
/// The kinds of message that a machine without a number may send, to get one: a player joins, or comes back.
const CONNECTION_REQUEST: u8 = 0x22;
const RECONNECTION_REQUEST: u8 = 0x37;
/// The bytes before a message's content. A shorter datagram asks for nothing.
const HEADER: usize = 4;

/// Whether the datagram asks for a client's number.
fn asks_to_join(datagram: &[u8]) -> bool {
    datagram.len() >= HEADER && matches!(datagram[KIND], CONNECTION_REQUEST | RECONNECTION_REQUEST)
}

/// An open connection (`TCPConnection`); [`Tcp::close_connection`] ends it.
#[derive(Clone, Copy, Debug)]
pub struct Connection {
    pub socket: Sock,
    /// The server's address: packets from others are skipped.
    pub address: SocketAddrV4,
}

/// A hosted server (`TCPServer`). The threads of its game share it.
pub struct Server {
    /// The socket of the clients' datagrams, when the game was published with one.
    pub datagram: Option<Sock>,
    allow_new_connections: AtomicBool,
    /// The clients' addresses, by the number the engine knows a client by; a reset one has port 0. Never held across a
    /// socket call.
    clients: Mutex<Vec<SocketAddrV4>>,
}

impl Default for Server {
    /// A server with no socket yet that takes new clients.
    fn default() -> Self {
        Server { datagram: None, allow_new_connections: AtomicBool::new(true), clients: Mutex::default() }
    }
}

impl Server {
    pub fn allow_new_connections(&self, allow: bool) {
        self.allow_new_connections.store(allow, Ordering::Relaxed);
    }

    pub fn allows_new_connections(&self) -> bool {
        self.allow_new_connections.load(Ordering::Relaxed)
    }

    /// The address of the client with a number, as it is now.
    pub fn client(&self, index: u32) -> Option<SocketAddrV4> {
        self.clients.lock().get(index as usize).copied()
    }

    pub fn client_count(&self) -> usize {
        self.clients.lock().len()
    }

    /// The number of the client at `from`.
    fn client_at(&self, from: SocketAddrV4) -> Option<u32> {
        self.clients.lock().iter().position(|&client| client == from).map(|i| i as u32)
    }

    /// A new client's number; None when the server takes no more.
    pub(crate) fn add_client(&self, address: SocketAddrV4) -> Option<u32> {
        let mut clients = self.clients.lock();
        if !self.allows_new_connections() || address.port() == 0 || clients.len() >= MAX_CLIENTS {
            return None;
        }
        clients.push(address);
        Some(clients.len() as u32 - 1)
    }

    /// A client's address is no longer its own: what comes from there is a new client's.
    pub fn reset_client_connection(&self, index: u32) {
        if let Some(client) = self.clients.lock().get_mut(index as usize) {
            client.set_port(0);
        }
    }
}

/// The plug-in. All state the engine sees is here or behind the raw handles.
pub struct Tcp<H: Host> {
    pub host: H,
    cipher: Mutex<Cipher>,
    random: Mutex<Option<URandom>>,
    valid: AtomicBool,
    adapter_index: AtomicU32,
}

fn c_field(field: &[u8]) -> &[u8] {
    match field.iter().position(|&b| b == 0) {
        Some(end) => &field[..end],
        None => field,
    }
}

impl<H: Host> Tcp<H> {
    pub fn new(host: H) -> Self {
        Tcp {
            host,
            cipher: Mutex::new(Cipher::new()),
            random: Mutex::new(None),
            valid: AtomicBool::new(false),
            adapter_index: AtomicU32::new(0),
        }
    }

    pub fn is_valid(&self) -> bool {
        self.valid.load(Ordering::Relaxed)
    }

    fn game_port(&self) -> u16 {
        let offset = self.host.port_offset();
        if offset == ANY_PORT {
            return 0;
        }
        (i32::from(GAME_PORT) + offset) as u16
    }

    /// A datagram send's result code.
    fn sent_code(&self, sent: Result<usize, SocketError>, size: usize) -> Status {
        match sent {
            Ok(count) if count == size => Ok(()),
            Ok(_) => Err(ProtocolError::Unavailable),
            Err(error) => Err(ProtocolError::Socket(error)),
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
        let probe = self.host.open().map_err(|_| ProtocolError::Unavailable)?;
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

    pub fn close_connection(&self, connection: Connection) -> Status {
        self.close_socket(connection.socket)
    }

    /// Closes a server's socket, if it has one.
    pub fn close_server(&self, server: &Server) -> Status {
        server.datagram.map_or(Ok(()), |socket| self.close_socket(socket))
    }

    fn close_socket(&self, socket: Sock) -> Status {
        self.host.close(socket).map_err(ProtocolError::Socket)
    }

    /// Closes a socket that did its work or whose own call failed: only that call's result counts.
    fn close_unused(&self, socket: Sock) {
        let _ = self.host.close(socket);
    }

    /// `NPIMConnect`: a connection to the game at `name`, an address or a machine's name.
    pub fn connect(&self, name: &[u8], event: &Event, adapter: u32) -> Result<Connection, ProtocolError> {
        self.adapter_index.store(self.find_adapter_address_index(adapter), Ordering::Relaxed);
        let socket = self.host.open().map_err(ProtocolError::Socket)?;
        let Some(ip) = self.resolve_address(name) else {
            self.close_unused(socket);
            return Err(ProtocolError::Unavailable);
        };
        self.or_close(socket, self.host.bind(socket, ANY))?;
        self.signal_on(socket, event);
        Ok(Connection { socket, address: SocketAddrV4::new(ip, self.game_port()) })
    }

    /// The result of the calls that prepared a new socket; a failure closes it.
    fn or_close(&self, socket: Sock, result: SocketResult) -> Status {
        result.map_err(|error| {
            self.close_unused(socket);
            ProtocolError::Socket(error)
        })
    }

    /// Has `event` set when `socket` has something to read. A socket that cannot signal says so again at its next call.
    fn signal_on(&self, socket: Sock, event: &Event) {
        let _ = self.host.select_event(socket, event);
    }

    /// The first address of a machine's name, else (a dotted address whose machine has a name) that address:
    /// gethostbyname, else inet_addr + gethostbyaddr.
    fn resolve_address(&self, name: &[u8]) -> Option<Ipv4Addr> {
        let named = self.host.resolve_ipv4(name).first().copied();
        named.or_else(|| self.host.parse_ipv4(name).filter(|&parsed| self.host.reverse_lookup(parsed).is_some()))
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
        Ok(client.ip().to_string().into_bytes())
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
            if let Ok(socket) = self.host.open() {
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

    /// Creates a non-blocking socket bound to `port` (restarting the plug-in first, as the C++
    /// `CreateSocket` does).
    fn create_socket(&self, port: u16) -> Result<Sock, ProtocolError> {
        // (a failure shows in the socket call below)
        let _ = self.deactivate();
        let _ = self.activate();
        let socket = self.host.open().map_err(ProtocolError::Socket)?;
        let local = SocketAddrV4::new(Ipv4Addr::UNSPECIFIED, port);
        self.or_close(socket, self.host.set_non_blocking(socket, true).and_then(|()| self.host.bind(socket, local)))?;
        Ok(socket)
    }

    /// `NPIMPublish`: the game's socket, open to its clients. `data_event` is set when a client's packet arrives;
    /// `adapter` is the network adapter (1-based; 0: the system's choice).
    pub fn publish(&self, data_event: &Event, adapter: u32) -> Result<Server, ProtocolError> {
        self.adapter_index.store(self.find_adapter_address_index(adapter), Ordering::Relaxed);
        let socket = self.create_socket(self.game_port())?;
        self.signal_on(socket, data_event);
        Ok(Server { datagram: Some(socket), ..Default::default() })
    }

    /// `NPIMReceive`: the bytes received. Other senders' packets are skipped.
    pub fn receive(&self, connection: &Connection, buffer: &mut [u8]) -> Result<usize, ProtocolError> {
        loop {
            let (n, from) = self.receive_datagram(connection.socket, buffer)?;
            if from == connection.address {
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
        let key = buffer[KEY];
        self.encipher(&mut buffer[KIND..n], key);
        Ok((n, from))
    }

    /// `NPIMReceiveFrom`: the bytes received and their client's number. Strangers'
    /// packets are dropped ([`ProtocolError::WouldBlock`]); a new client the server does not take
    /// reads as 0 bytes from client 0.
    pub fn receive_from(&self, server: &Server, buffer: &mut [u8]) -> Result<(usize, u32), ProtocolError> {
        let socket = server.datagram.ok_or(ProtocolError::Unavailable)?;
        let (n, from) = self.receive_datagram(socket, buffer)?;
        if let Some(index) = server.client_at(from) {
            return Ok((n, index));
        }
        if asks_to_join(&buffer[..n]) {
            return Ok(server.add_client(from).map_or((0, 0), |index| (n, index)));
        }
        Err(ProtocolError::WouldBlock)
    }

    /// Enciphers a message with a new key, which goes with it.
    fn seal(&self, datagram: &mut [u8]) {
        if !datagram.is_empty() {
            let key = self.new_key();
            datagram[KEY] = key;
            self.encipher(&mut datagram[KIND..], key);
        }
    }

    /// `NPIMSend`.
    pub fn send(&self, connection: &Connection, data: &mut [u8]) -> Status {
        self.seal(data);
        self.sent_code(self.host.send_to(connection.socket, data, connection.address), data.len())
    }

    /// `NPIMSendTo`.
    pub fn send_to(&self, server: &Server, index: u32, data: &mut [u8]) -> Status {
        let socket = server.datagram.ok_or(ProtocolError::Unavailable)?;
        let client = server.client(index).ok_or(ProtocolError::IndexRange)?;
        self.seal(data);
        self.sent_code(self.host.send_to(socket, data, client), data.len())
    }

    /// `NPIMSendSingle`: one datagram from a temporary socket. `Ok` when the socket could not even be opened, as the
    /// C++ does.
    pub fn send_single(&self, host_name: &[u8], port: u16, data: &[u8]) -> Status {
        let Ok(socket) = self.host.open() else { return Ok(()) };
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

    #[cfg(test)]
    pub(crate) fn set_adapter_index(&self, index: u32) {
        self.adapter_index.store(index, Ordering::Relaxed);
    }

    #[cfg(test)]
    pub(crate) fn key_buffer_filled(&self) -> bool {
        self.cipher.lock().key_buffer().is_some()
    }
}
