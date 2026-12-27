//! The relay connection: a launched game's lockstep streams over `wss://.../v1/games/{gameId}/relay`.
//!
//! [`RelayConnection::open`] connects with the launch's ticket. Then the connection is a set of byte streams, two per
//! remote peer (game and transfer, [`StreamChannel`]): the host's connection has one pair per client, a client's one
//! pair, to the host ([`HOST_PEER`]). [`RelaySender::send`] writes bytes to a peer's stream (cut into frames of at most
//! [`MAX_PAYLOAD`]); [`RelayEvents::recv`] yields what arrives ([`RelayEvent`]): bytes, a peer joining or leaving
//! (a client hears of the host too: it may send once the host has joined), and finally why the connection closed.
//! Keep-alives go both ways on their own, and a server gone quiet closes the connection.
//!
//! That is the shape of a socket layer, so `ee_net::tcp`'s `Host` trait can sit on top: a peer joining is an accepted
//! (host) or completed (client) connection, its events are reads, [`RelaySender::send`] is a write, a peer leaving
//! is the socket closing, and [`RelaySender::disconnect`] closes one from the host's side.
//!
//! TLS is rustls with ring and the webpki roots, plus `lobby.ca_file`'s certificates with
//! [`RelayOptions::for_settings`] (as [`LobbyClient`](crate::client::LobbyClient) trusts them), or the caller's [`rustls::ClientConfig`]; a
//! plain `ws://` URL is accepted only for a loopback host.

mod connect;
mod pump;

use std::fmt;
use std::sync::Arc;
use std::time::Duration;

use ee_lobby_api::game::Launch;
pub use ee_lobby_api::relay::{Channel, HOST_PEER, MAX_PAYLOAD};
use ee_lobby_api::relay::{Control, Frame};
use ee_lobby_api::{LobbySettings, Problem};
use tokio::sync::mpsc;
use url::Url;

/// How to connect and how patient to be.
#[derive(Clone)]
pub struct RelayOptions {
    /// The TLS settings for `wss://`; `None`: ring with the webpki roots.
    pub tls: Option<Arc<rustls::ClientConfig>>,
    /// How often a keepAlive is sent.
    pub keep_alive: Duration,
    /// The connection closes when the server sent nothing for this long (it sends keepAlive more often).
    pub idle_timeout: Duration,
    /// Events and outgoing frames buffered before the reader or the writer waits.
    pub queue: usize,
}

impl Default for RelayOptions {
    fn default() -> Self {
        Self { tls: None, keep_alive: Duration::from_secs(15), idle_timeout: Duration::from_secs(45), queue: 256 }
    }
}

impl RelayOptions {
    /// The defaults, trusting `settings.ca_file`'s certificates (PEM) besides the webpki roots, as the REST client
    /// does: a self-hosted server with a private CA serves its relay on the same origin.
    pub fn for_settings(settings: &LobbySettings) -> Result<Self, RelayError> {
        let tls = match &settings.ca_file {
            Some(path) => Some(connect::tls_with_ca_file(path)?),
            None => None,
        };
        Ok(Self { tls, ..Self::default() })
    }
}

impl fmt::Debug for RelayOptions {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("RelayOptions")
            .field("tls", &self.tls.as_ref().map(|_| "custom"))
            .field("keep_alive", &self.keep_alive)
            .field("idle_timeout", &self.idle_timeout)
            .field("queue", &self.queue)
            .finish()
    }
}

/// One of a peer's two byte streams.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum StreamChannel {
    /// The lockstep game stream (TCP 33334 on a LAN).
    Game,
    /// The transfer stream (TCP 33335 on a LAN).
    Transfer,
}

impl From<StreamChannel> for Channel {
    fn from(channel: StreamChannel) -> Self {
        match channel {
            StreamChannel::Game => Self::Game,
            StreamChannel::Transfer => Self::Transfer,
        }
    }
}

/// Something that arrived on the relay.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum RelayEvent {
    /// Bytes of `peer`'s stream (on a client's connection `peer` is always [`HOST_PEER`]).
    Data { channel: StreamChannel, peer: u16, bytes: Vec<u8> },
    /// A peer connected: a client (on the host's connection) or the host (on a client's).
    PeerJoined(u16),
    /// A peer's connection ended.
    PeerLeft(u16),
    /// The connection ended; the last event.
    Closed(CloseReason),
}

/// Why the connection ended.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum CloseReason {
    /// [`RelaySender::close`], or every sender dropped.
    Local,
    /// The server closed it (the game ended, a bad frame, this side too slow), with the WebSocket close code.
    Server { code: Option<u16>, reason: String },
    /// The server sent nothing for [`RelayOptions::idle_timeout`].
    Idle,
    /// The connection failed or the server sent something that is not a relay frame.
    Error(String),
}

/// A failure to open or to use the relay.
#[derive(Debug)]
pub enum RelayError {
    /// The relay URL cannot be used (not ws/wss, no host, `ws://` to a host that is not loopback).
    Url(String),
    /// The TCP connection.
    Io(std::io::Error),
    /// The TLS settings or handshake.
    Tls(String),
    /// The server refused the upgrade (401: unknown or used ticket, 410: expired or the game ended).
    Refused { status: u16, problem: Option<Problem> },
    /// The WebSocket handshake.
    WebSocket(String),
    /// A client sending to a peer other than the host.
    NotThisPeer(u16),
    /// The connection is closed.
    Closed,
    /// The launch is direct (a LAN game): there is no relay to open.
    Direct,
}

impl fmt::Display for RelayError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::Url(why) => write!(f, "relay URL: {why}"),
            Self::Io(error) => write!(f, "relay connection: {error}"),
            Self::Tls(error) => write!(f, "relay TLS: {error}"),
            Self::Refused { status, problem: Some(problem) } => {
                write!(f, "relay refused ({status} {})", problem.code.as_str())
            }
            Self::Refused { status, problem: None } => write!(f, "relay refused ({status})"),
            Self::WebSocket(error) => write!(f, "relay WebSocket: {error}"),
            Self::NotThisPeer(peer) => write!(f, "a client's relay reaches only the host, not peer {peer}"),
            Self::Closed => f.write_str("the relay connection is closed"),
            Self::Direct => f.write_str("a direct launch has no relay"),
        }
    }
}

impl std::error::Error for RelayError {
    fn source(&self) -> Option<&(dyn std::error::Error + 'static)> {
        match self {
            Self::Io(error) => Some(error),
            _ => None,
        }
    }
}

/// An open relay connection: its sending half and its events. [`RelayConnection::split`] parts them (a writer task,
/// a reader task).
#[derive(Debug)]
pub struct RelayConnection {
    sender: RelaySender,
    events: RelayEvents,
}

impl RelayConnection {
    /// Opens the relay of `launch` (its URL, ticket and peer number). A direct launch (LAN) has no relay:
    /// [`RelayError::Direct`].
    pub async fn open(launch: &Launch, options: RelayOptions) -> Result<Self, RelayError> {
        let (relay, ticket) = launch.relay().ok_or(RelayError::Direct)?;
        Self::connect(relay, ticket, launch.peer, options).await
    }

    /// Opens the relay at `relay` (`wss://.../v1/games/{gameId}/relay`) with `ticket`, as peer `peer`.
    pub async fn connect(relay: &Url, ticket: &str, peer: u16, options: RelayOptions) -> Result<Self, RelayError> {
        let socket = connect::open(relay, ticket, &options).await?;
        let queue = options.queue.max(1);
        let (commands, command_queue) = mpsc::channel(queue);
        let (event_queue, events) = mpsc::channel(queue);
        tokio::spawn(pump::run(socket, peer, options, command_queue, event_queue));
        Ok(Self { sender: RelaySender { peer, commands }, events: RelayEvents { events } })
    }

    /// This side's peer number.
    pub fn peer(&self) -> u16 {
        self.sender.peer
    }

    /// Whether this side is the game's host.
    pub fn is_host(&self) -> bool {
        self.sender.is_host()
    }

    /// A sender (cheap to clone).
    pub fn sender(&self) -> RelaySender {
        self.sender.clone()
    }

    /// See [`RelaySender::send`].
    pub async fn send(&self, channel: StreamChannel, peer: u16, bytes: &[u8]) -> Result<(), RelayError> {
        self.sender.send(channel, peer, bytes).await
    }

    /// See [`RelayEvents::recv`].
    pub async fn recv(&mut self) -> Option<RelayEvent> {
        self.events.recv().await
    }

    /// See [`RelaySender::close`].
    pub async fn close(&self) {
        self.sender.close().await;
    }

    /// The sending half and the events.
    pub fn split(self) -> (RelaySender, RelayEvents) {
        (self.sender, self.events)
    }
}

/// Sends on a relay connection. The connection closes when every sender is dropped.
#[derive(Debug, Clone)]
pub struct RelaySender {
    peer: u16,
    commands: mpsc::Sender<pump::Command>,
}

impl RelaySender {
    /// This side's peer number.
    pub fn peer(&self) -> u16 {
        self.peer
    }

    /// Whether this side is the game's host.
    pub fn is_host(&self) -> bool {
        self.peer == HOST_PEER
    }

    /// Writes `bytes` to `peer`'s `channel` stream: a client's to [`HOST_PEER`] only, the host's to a client. Long
    /// writes go as several frames; waits while the connection's queue is full.
    pub async fn send(&self, channel: StreamChannel, peer: u16, bytes: &[u8]) -> Result<(), RelayError> {
        let frame_peer = match (self.is_host(), peer) {
            (true, HOST_PEER) | (false, 1..) => return Err(RelayError::NotThisPeer(peer)),
            (true, peer) => peer,
            // A client's frames carry its own number; the server sets it anyway.
            (false, HOST_PEER) => self.peer,
        };
        for chunk in bytes.chunks(MAX_PAYLOAD) {
            self.frame(Frame::new(channel.into(), frame_peer, chunk.to_vec())).await?;
        }
        Ok(())
    }

    /// The host disconnects a client (a kick, or its socket closing); the host then hears it left.
    pub async fn disconnect(&self, peer: u16) -> Result<(), RelayError> {
        if !self.is_host() || peer == HOST_PEER {
            return Err(RelayError::NotThisPeer(peer));
        }
        self.frame(Frame::control(peer, Control::PeerLeft)).await
    }

    /// Closes the connection (the events end with [`CloseReason::Local`]).
    pub async fn close(&self) {
        let _ = self.commands.send(pump::Command::Close).await;
    }

    async fn frame(&self, frame: Frame) -> Result<(), RelayError> {
        let message = frame.encode().map_err(|error| RelayError::WebSocket(error.to_string()))?;
        self.commands.send(pump::Command::Send(message)).await.map_err(|_| RelayError::Closed)
    }
}

/// What arrives on a relay connection.
#[derive(Debug)]
pub struct RelayEvents {
    events: mpsc::Receiver<RelayEvent>,
}

impl RelayEvents {
    /// The next event; `None` after [`RelayEvent::Closed`].
    pub async fn recv(&mut self) -> Option<RelayEvent> {
        self.events.recv().await
    }
}
