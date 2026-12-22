//! LAN game discovery for the pocket lobby (docs/progress/lan-on-lobby-protocol-plan.md L3): UDP datagrams on
//! [`DISCOVERY_PORT`] that announce a hosted game, withdraw it and ask for every game.
//!
//! - [`wire`]: the versioned datagram ([`Message`]: announce, removed, query) and its bounds.
//! - [`Advertiser`] (the host): broadcasts the game's [`Announce`] on start, on every change, on every query and
//!   every [`REPEAT`]; withdraws it when stopped or dropped.
//! - [`Pings`]: the round trip to each found game's pocket lobby (`GET /healthz`).
//! - [`Browser`] (a joiner): queries on start and on refresh, keeps the games heard ([`GameList`], keyed by the
//!   sender's IP and the advertised lobby port), drops one after [`EXPIRY`] unseen or when it is withdrawn. The UI
//!   thread polls it like `LobbyService`.
//!
//! Both bind the discovery port with address reuse, so a host and a browser on one machine (the harness runs two
//! games on one host) both hear the broadcasts. The ports take the harness slot's offset as WON's did
//! ([`lan_port`]). Datagrams that do not read (another version, malformed, too large) are skipped.
//!
//! The destination is configurable ([`DiscoveryConfig`]): tests unicast on loopback instead of broadcasting.

mod advertiser;
mod browser;
mod list;
mod ping;
pub mod wire;

use std::io;
use std::net::{Ipv4Addr, SocketAddr};
use std::time::Duration;

use socket2::{Domain, Protocol, Socket, Type};
use tokio::net::UdpSocket;
use tokio::runtime::Handle;

pub use advertiser::Advertiser;
pub use browser::Browser;
pub use list::{FoundGame, GameList};
pub use ping::{Pings, PING_EVERY, PING_TIMEOUT};
pub use wire::{Announce, BrowserOptions, Message, WireError, MAX_DATAGRAM};

/// The discovery port (WON's `LanBroadcastPort`).
pub const DISCOVERY_PORT: u16 = 8585;
/// The pocket lobby's TCP port (WON's LAN lobby port).
pub const POCKET_LOBBY_PORT: u16 = 8888;
/// How often a host repeats its announcement.
pub const REPEAT: Duration = Duration::from_secs(30);
/// How long a browser keeps a game it no longer hears.
pub const EXPIRY: Duration = Duration::from_secs(30);

/// The harness slot's port offset: `SIM_PORT_OFFSET` when 1..4095, else 0 (WON's `LobbyTestPortOffset`).
pub fn harness_port_offset() -> u16 {
    let offset = ee_base::plat_core::sim::SIM_PORT_OFFSET.get();
    if offset > 0 && offset < 4096 {
        offset as u16
    } else {
        0
    }
}

/// A LAN port with the harness slot's offset ([`DISCOVERY_PORT`], [`POCKET_LOBBY_PORT`]).
pub fn lan_port(base: u16) -> u16 {
    base.wrapping_add(harness_port_offset())
}

/// Where discovery listens and sends, and its timings.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct DiscoveryConfig {
    /// The local address bound (with address reuse).
    pub listen: SocketAddr,
    /// Where announcements and queries go: the broadcast address in the game, a peer's address in tests.
    pub destination: SocketAddr,
    /// The advertiser's repeat.
    pub repeat: Duration,
    /// The browser's expiry.
    pub expiry: Duration,
}

impl DiscoveryConfig {
    /// The game's: [`DISCOVERY_PORT`] with the harness offset, broadcast to 255.255.255.255.
    pub fn lan() -> Self {
        Self::on_port(lan_port(DISCOVERY_PORT))
    }

    /// Every interface on `port`, broadcast to 255.255.255.255 on `port`.
    pub fn on_port(port: u16) -> Self {
        Self {
            listen: SocketAddr::new(Ipv4Addr::UNSPECIFIED.into(), port),
            destination: SocketAddr::new(Ipv4Addr::BROADCAST.into(), port),
            repeat: REPEAT,
            expiry: EXPIRY,
        }
    }
}

/// The discovery socket on `listen`: address reuse (and port reuse on Unix, which BSD and macOS need to share a
/// port), broadcast allowed. Also returns a plain handle to it for sends outside the runtime (a drop, the UI
/// thread's refresh).
fn bind(runtime: &Handle, listen: SocketAddr) -> io::Result<(UdpSocket, std::net::UdpSocket)> {
    let socket = Socket::new(Domain::for_address(listen), Type::DGRAM, Some(Protocol::UDP))?;
    socket.set_reuse_address(true)?;
    #[cfg(unix)]
    socket.set_reuse_port(true)?;
    if listen.is_ipv4() {
        socket.set_broadcast(true)?;
    }
    socket.set_nonblocking(true)?;
    socket.bind(&listen.into())?;
    let plain: std::net::UdpSocket = socket.try_clone()?.into();
    let _entered = runtime.enter();
    Ok((UdpSocket::from_std(socket.into())?, plain))
}

/// The next readable datagram and its sender. Receive errors (a Windows ICMP reset, an oversized datagram) are
/// skipped after a short pause, as are datagrams that do not read.
async fn receive(socket: &UdpSocket, buffer: &mut [u8]) -> (Message, SocketAddr) {
    loop {
        match socket.recv_from(buffer).await {
            Ok((n, from)) => {
                if let Ok(message) = Message::decode(&buffer[..n]) {
                    return (message, from);
                }
            }
            Err(_) => tokio::time::sleep(Duration::from_millis(10)).await,
        }
    }
}

/// A receive buffer larger than any datagram accepted, so an oversized one is seen whole and refused.
const RECEIVE_BUFFER: usize = 2048;
