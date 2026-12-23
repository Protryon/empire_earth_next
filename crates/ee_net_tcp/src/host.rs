//! What the plug-in needs from outside: the platform layer's sockets (`platform/PlatSocket.h`) and a little of the
//! engine (the error system, the clock). A trait so the plug-in's logic is tested with a fake network, no sockets.

/// An open socket, by its host's own number.
pub type Sock = isize;

use std::net::{Ipv4Addr, SocketAddrV4};

/// The event a socket signals (the engine's `TSEvent`, shared with the thread that waits on it).
pub type Event = std::sync::Arc<ee_base::ts::Event>;

/// Why a socket call failed: the errors a [`Host`] reports.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum SocketError {
    /// Nothing to read or no room to write yet: not a failure of the socket.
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
        })
    }
}

impl std::error::Error for SocketError {}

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

/// A socket call's result.
pub type SocketResult<T = ()> = Result<T, SocketError>;

/// The platform and engine calls of the plug-in.
pub trait Host: Send + Sync + 'static {
    fn startup(&self) -> SocketResult;
    fn cleanup(&self) -> SocketResult;
    /// A new datagram socket.
    fn open(&self) -> SocketResult<Sock>;
    fn close(&self, socket: Sock) -> SocketResult;
    fn bind(&self, socket: Sock, address: SocketAddrV4) -> SocketResult;
    /// Fixes the peer, so [`Host::local_address`] tells which of this machine's addresses reaches it.
    fn connect(&self, socket: Sock, address: SocketAddrV4) -> SocketResult;
    /// The address a socket is bound to (`getsockname`).
    fn local_address(&self, socket: Sock) -> SocketResult<SocketAddrV4>;
    fn set_non_blocking(&self, socket: Sock, non_blocking: bool) -> SocketResult;
    fn set_broadcast(&self, socket: Sock, broadcast: bool) -> SocketResult;
    /// The bytes sent; else the error.
    fn send_to(&self, socket: Sock, data: &[u8], to: SocketAddrV4) -> SocketResult<usize>;
    /// A datagram's size and sender; else the error ([`SocketError::WouldBlock`] when there is none yet).
    fn recv_from(&self, socket: Sock, data: &mut [u8]) -> SocketResult<(usize, SocketAddrV4)>;
    /// Has `event` set whenever `socket` has a datagram to read; the socket does not block from now on.
    fn select_event(&self, socket: Sock, event: &Event) -> SocketResult;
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
    fn startup(&self) -> SocketResult {
        (**self).startup()
    }
    fn cleanup(&self) -> SocketResult {
        (**self).cleanup()
    }
    fn open(&self) -> SocketResult<Sock> {
        (**self).open()
    }
    fn close(&self, socket: Sock) -> SocketResult {
        (**self).close(socket)
    }
    fn bind(&self, socket: Sock, address: SocketAddrV4) -> SocketResult {
        (**self).bind(socket, address)
    }
    fn connect(&self, socket: Sock, address: SocketAddrV4) -> SocketResult {
        (**self).connect(socket, address)
    }
    fn local_address(&self, socket: Sock) -> SocketResult<SocketAddrV4> {
        (**self).local_address(socket)
    }
    fn set_non_blocking(&self, socket: Sock, non_blocking: bool) -> SocketResult {
        (**self).set_non_blocking(socket, non_blocking)
    }
    fn set_broadcast(&self, socket: Sock, broadcast: bool) -> SocketResult {
        (**self).set_broadcast(socket, broadcast)
    }
    fn send_to(&self, socket: Sock, data: &[u8], to: SocketAddrV4) -> SocketResult<usize> {
        (**self).send_to(socket, data, to)
    }
    fn recv_from(&self, socket: Sock, data: &mut [u8]) -> SocketResult<(usize, SocketAddrV4)> {
        (**self).recv_from(socket, data)
    }
    fn select_event(&self, socket: Sock, event: &Event) -> SocketResult {
        (**self).select_event(socket, event)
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
    fn port_offset(&self) -> i32 {
        (**self).port_offset()
    }
    fn collect_datagrams(&self, socket: Sock, window_ms: u32, on_datagram: &mut dyn FnMut(&mut [u8], SocketAddrV4)) {
        (**self).collect_datagrams(socket, window_ms, on_datagram)
    }
}
