//! What the plug-in needs from outside: the platform layer's sockets (`platform/PlatSocket.h`) and a little of the
//! engine (the error system, the clock). A trait so the plug-in's logic is tested with a fake network, no sockets.

/// `PlatSocket` (an `intptr_t`).
pub type Sock = isize;
pub const SOCK_INVALID: Sock = -1;

use std::net::{Ipv4Addr, SocketAddrV4};

/// The event a socket signals (the engine's `TSEvent`, shared with the thread that waits on it).
pub type Event = std::sync::Arc<ee_base::ts::Event>;

pub const SOCK_STREAM: i32 = 1;
pub const SOCK_DGRAM: i32 = 2;
pub const EVENT_READ: u32 = 0x01;
pub const EVENT_ACCEPT: u32 = 0x08;

/// Why a socket call failed: the errors a [`Host`] reports.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum SocketError {
    /// Nothing to read, accept or room to write yet: not a failure of the socket.
    WouldBlock,
    Interrupted,
    AccessDenied,
    InvalidArgument,
    /// The handle names no open socket.
    NotASocket,
    MessageTooLong,
    Unsupported,
    AddressInUse,
    AddressNotAvailable,
    NetworkDown,
    ConnectionAborted,
    ConnectionReset,
    NotConnected,
    TimedOut,
    ConnectionRefused,
    HostUnreachable,
    HostNotFound,
}

impl SocketError {
    /// The Winsock error number, which the engine's error system records and logs.
    pub const fn code(self) -> u32 {
        match self {
            Self::WouldBlock => 10035,
            Self::Interrupted => 10004,
            Self::AccessDenied => 10013,
            Self::InvalidArgument => 10022,
            Self::NotASocket => 10038,
            Self::MessageTooLong => 10040,
            Self::Unsupported => 10045,
            Self::AddressInUse => 10048,
            Self::AddressNotAvailable => 10049,
            Self::NetworkDown => 10050,
            Self::ConnectionAborted => 10053,
            Self::ConnectionReset => 10054,
            Self::NotConnected => 10057,
            Self::TimedOut => 10060,
            Self::ConnectionRefused => 10061,
            Self::HostUnreachable => 10065,
            Self::HostNotFound => 11001,
        }
    }
}

impl std::fmt::Display for SocketError {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.write_str(match self {
            Self::WouldBlock => "the socket is not ready",
            Self::Interrupted => "the call was interrupted",
            Self::AccessDenied => "access denied",
            Self::InvalidArgument => "invalid argument",
            Self::NotASocket => "no such socket",
            Self::MessageTooLong => "the message is too long",
            Self::Unsupported => "not supported by this socket",
            Self::AddressInUse => "the address is in use",
            Self::AddressNotAvailable => "the address is not available",
            Self::NetworkDown => "the network is down",
            Self::ConnectionAborted => "the connection was aborted",
            Self::ConnectionReset => "the peer reset the connection",
            Self::NotConnected => "the socket is not connected",
            Self::TimedOut => "timed out",
            Self::ConnectionRefused => "the connection was refused",
            Self::HostUnreachable => "no route to the host",
            Self::HostNotFound => "no such host",
        })
    }
}

impl std::error::Error for SocketError {}

/// The platform's maximum backlog (`PLAT_SOCKET_MAX_BACKLOG`).
pub const MAX_BACKLOG: i32 = 0x7fff_ffff;

/// An IPv4 network adapter (`PlatNetAdapter`, without its fixed-size text).
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Adapter {
    pub description: Vec<u8>,
    pub address: Ipv4Addr,
    pub netmask: Ipv4Addr,
}

/// `0.0.0.0:0`: no address yet, or bind to any address and a port the system picks.
pub const ANY: SocketAddrV4 = SocketAddrV4::new(Ipv4Addr::UNSPECIFIED, 0);

/// A dotted IPv4 address ("a.b.c.d", surrounding ASCII whitespace allowed, the text up to a NUL); None when the text
/// is not one.
pub fn parse_ipv4(text: &[u8]) -> Option<Ipv4Addr> {
    let end = text.iter().position(|&b| b == 0).unwrap_or(text.len());
    std::str::from_utf8(&text[..end]).ok()?.trim_matches(|c: char| c.is_ascii_whitespace()).parse().ok()
}

/// The platform and engine calls of the plug-in. Argument order and results are those of `PlatSocket.h`.
pub trait Host: Send + Sync + 'static {
    fn startup(&self) -> bool;
    fn cleanup(&self) -> bool;
    /// The last failed call's error on this thread; None before the first.
    fn last_error(&self) -> Option<SocketError>;
    fn open(&self, kind: i32) -> Sock;
    fn close(&self, socket: Sock) -> bool;
    fn bind(&self, socket: Sock, address: SocketAddrV4) -> bool;
    fn listen(&self, socket: Sock, backlog: i32) -> bool;
    /// A pending connection and its peer; else the error ([`SocketError::WouldBlock`] when none is pending).
    fn accept(&self, socket: Sock) -> Result<(Sock, SocketAddrV4), SocketError>;
    fn connect(&self, socket: Sock, address: SocketAddrV4) -> bool;
    /// The address a socket is bound to (`getsockname`).
    fn local_address(&self, socket: Sock) -> Option<SocketAddrV4>;
    fn set_non_blocking(&self, socket: Sock, non_blocking: bool) -> bool;
    fn set_broadcast(&self, socket: Sock, broadcast: bool) -> bool;
    /// The bytes sent; else the error.
    fn send(&self, socket: Sock, data: &[u8]) -> Result<usize, SocketError>;
    /// The bytes read, 0 when the peer closed; else the error ([`SocketError::WouldBlock`] when there are none yet).
    fn recv(&self, socket: Sock, data: &mut [u8]) -> Result<usize, SocketError>;
    /// [`Host::recv`] leaving the bytes to read.
    fn peek(&self, socket: Sock, data: &mut [u8]) -> Result<usize, SocketError>;
    /// The bytes sent; else the error.
    fn send_to(&self, socket: Sock, data: &[u8], to: SocketAddrV4) -> Result<usize, SocketError>;
    /// A datagram's size and sender; else the error ([`SocketError::WouldBlock`] when there is none yet).
    fn recv_from(&self, socket: Sock, data: &mut [u8]) -> Result<(usize, SocketAddrV4), SocketError>;
    fn select_event(&self, socket: Sock, event: &Event, mask: u32) -> bool;
    /// This machine's name.
    fn host_name(&self) -> Option<Vec<u8>>;
    /// A host name's IPv4 addresses (the text up to a NUL); empty when it has none.
    fn resolve_ipv4(&self, name: &[u8]) -> Vec<Ipv4Addr>;
    /// The name of an address; None when it has none.
    fn reverse_lookup(&self, address: Ipv4Addr) -> Option<Vec<u8>>;
    /// A dotted address (`inet_addr`); None when the text is not one.
    fn parse_ipv4(&self, text: &[u8]) -> Option<Ipv4Addr>;
    fn adapters(&self, max: u32) -> Vec<Adapter>;
    fn sleep_ms(&self, milliseconds: u32);
    fn time_ms(&self) -> u32;
    /// Leaves a native error number with the engine's error system.
    fn record_native_error(&self, error: u32);
    fn native_error(&self) -> u32;
    fn port_offset(&self) -> i32;

    /// Collects incoming datagrams on `socket` for `window_ms` real milliseconds, invoking `on_datagram` for each
    /// non-empty packet. Default implementation polls `recv_from` + `sleep_ms(1)` (used by the fake test host and
    /// `PlatHost`); async hosts override this with a real-time `tokio::time` window and zero busy-polling.
    fn collect_datagrams(&self, socket: Sock, window_ms: u32, on_datagram: &mut dyn FnMut(&mut [u8], SocketAddrV4)) {
        let deadline = self.time_ms().wrapping_add(window_ms);
        while deadline > self.time_ms() {
            let mut buffer = [0u8; 0x200];
            if let Ok((count @ 1.., from)) = self.recv_from(socket, &mut buffer) {
                on_datagram(&mut buffer[..count], from);
            }
            self.sleep_ms(1);
        }
    }
}

/// A boxed host is a host: the Network Engine picks its host at run time (`TokioHost` on a LAN, the lobby's relay
/// for an Internet game) behind one `Tcp<Box<dyn Host>>`.
impl<H: Host + ?Sized> Host for Box<H> {
    fn startup(&self) -> bool {
        (**self).startup()
    }
    fn cleanup(&self) -> bool {
        (**self).cleanup()
    }
    fn last_error(&self) -> Option<SocketError> {
        (**self).last_error()
    }
    fn open(&self, kind: i32) -> Sock {
        (**self).open(kind)
    }
    fn close(&self, socket: Sock) -> bool {
        (**self).close(socket)
    }
    fn bind(&self, socket: Sock, address: SocketAddrV4) -> bool {
        (**self).bind(socket, address)
    }
    fn listen(&self, socket: Sock, backlog: i32) -> bool {
        (**self).listen(socket, backlog)
    }
    fn accept(&self, socket: Sock) -> Result<(Sock, SocketAddrV4), SocketError> {
        (**self).accept(socket)
    }
    fn connect(&self, socket: Sock, address: SocketAddrV4) -> bool {
        (**self).connect(socket, address)
    }
    fn local_address(&self, socket: Sock) -> Option<SocketAddrV4> {
        (**self).local_address(socket)
    }
    fn set_non_blocking(&self, socket: Sock, non_blocking: bool) -> bool {
        (**self).set_non_blocking(socket, non_blocking)
    }
    fn set_broadcast(&self, socket: Sock, broadcast: bool) -> bool {
        (**self).set_broadcast(socket, broadcast)
    }
    fn send(&self, socket: Sock, data: &[u8]) -> Result<usize, SocketError> {
        (**self).send(socket, data)
    }
    fn recv(&self, socket: Sock, data: &mut [u8]) -> Result<usize, SocketError> {
        (**self).recv(socket, data)
    }
    fn peek(&self, socket: Sock, data: &mut [u8]) -> Result<usize, SocketError> {
        (**self).peek(socket, data)
    }
    fn send_to(&self, socket: Sock, data: &[u8], to: SocketAddrV4) -> Result<usize, SocketError> {
        (**self).send_to(socket, data, to)
    }
    fn recv_from(&self, socket: Sock, data: &mut [u8]) -> Result<(usize, SocketAddrV4), SocketError> {
        (**self).recv_from(socket, data)
    }
    fn select_event(&self, socket: Sock, event: &Event, mask: u32) -> bool {
        (**self).select_event(socket, event, mask)
    }
    fn host_name(&self) -> Option<Vec<u8>> {
        (**self).host_name()
    }
    fn resolve_ipv4(&self, name: &[u8]) -> Vec<Ipv4Addr> {
        (**self).resolve_ipv4(name)
    }
    fn reverse_lookup(&self, address: Ipv4Addr) -> Option<Vec<u8>> {
        (**self).reverse_lookup(address)
    }
    fn parse_ipv4(&self, text: &[u8]) -> Option<Ipv4Addr> {
        (**self).parse_ipv4(text)
    }
    fn adapters(&self, max: u32) -> Vec<Adapter> {
        (**self).adapters(max)
    }
    fn sleep_ms(&self, milliseconds: u32) {
        (**self).sleep_ms(milliseconds)
    }
    fn time_ms(&self) -> u32 {
        (**self).time_ms()
    }
    fn record_native_error(&self, error: u32) {
        (**self).record_native_error(error)
    }
    fn native_error(&self) -> u32 {
        (**self).native_error()
    }
    fn port_offset(&self) -> i32 {
        (**self).port_offset()
    }
    fn collect_datagrams(&self, socket: Sock, window_ms: u32, on_datagram: &mut dyn FnMut(&mut [u8], SocketAddrV4)) {
        (**self).collect_datagrams(socket, window_ms, on_datagram)
    }
}
