//! The routing between a game's connections, independent of the WebSocket: a [`RelayLink`] is one attached
//! connection; what it receives goes in through [`RelayLink::deliver`], what it must send comes out of
//! [`RelayLink::recv`].
//!
//! Every connection has a bounded queue. A frame for a connection whose queue is full disconnects that connection:
//! a peer that cannot keep up is dropped rather than buffered without limit (the lockstep cannot run around it
//! anyway).

use std::collections::HashMap;
use std::fmt;
use std::sync::Arc;

use axum::body::Bytes;
use ee_lobby_api::relay::{Channel, Control, Frame, FrameError, HOST_PEER};
use ee_lobby_api::Id;
use tokio::sync::{mpsc, Notify};

use super::{RelayHub, TicketGrant};

/// One game's connections, by peer number (the host's is [`HOST_PEER`]).
#[derive(Default)]
pub(super) struct GameRelay {
    connections: HashMap<u16, Connection>,
}

/// The hub's side of an attached connection.
struct Connection {
    /// Tells this connection apart from an earlier or later one of the same peer.
    serial: u64,
    queue: mpsc::Sender<Bytes>,
    close: Arc<Notify>,
}

/// Why a connection's message was refused; the connection is closed.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum RelayViolation {
    /// Not a frame ([`Frame::decode`]).
    Malformed(FrameError),
    /// A frame this side may not send (a client's control other than keepAlive, the host addressing itself).
    Forbidden(&'static str),
    /// The connection was already detached (closed by the hub).
    Detached,
}

impl fmt::Display for RelayViolation {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::Malformed(error) => error.fmt(f),
            Self::Forbidden(what) => write!(f, "forbidden frame: {what}"),
            Self::Detached => f.write_str("the connection was closed"),
        }
    }
}

impl std::error::Error for RelayViolation {}

/// One connection attached to a game's relay ([`RelayHub::attach`]). Dropping it detaches the connection, and the
/// others are told (`peerLeft`).
pub struct RelayLink {
    hub: RelayHub,
    grant: TicketGrant,
    serial: u64,
    queue: mpsc::Receiver<Bytes>,
    close: Arc<Notify>,
}

impl RelayLink {
    /// Which game and peer this connection is.
    pub fn grant(&self) -> &TicketGrant {
        &self.grant
    }

    /// The next message to send on this connection (an encoded frame), or `None` once the hub closed it
    /// ([`RelayHub::close_game`], a full queue, a replacing connection).
    pub async fn recv(&mut self) -> Option<Bytes> {
        tokio::select! {
            biased;
            () = self.close.notified() => None,
            message = self.queue.recv() => message,
        }
    }

    /// Routes one message received on this connection. An error means the connection must close.
    ///
    /// A client's stream frames go to the host with the frame's peer set to the client's number, whatever the client
    /// wrote; a client's only control message is keepAlive. The host's stream frames go to the peer they name (or
    /// nowhere, if that peer is gone); the host may send keepAlive, and peerLeft about a peer to disconnect it.
    pub fn deliver(&self, message: &[u8]) -> Result<(), RelayViolation> {
        let frame = Frame::decode(message).map_err(RelayViolation::Malformed)?;
        let control = match frame.channel {
            Channel::Control => Some(frame.control_message().map_err(RelayViolation::Malformed)?),
            Channel::Game | Channel::Transfer => None,
        };
        let mut state = self.hub.lock();
        let Some(game) = state.games.get_mut(&self.grant.game) else {
            return Err(RelayViolation::Detached);
        };
        if game.connections.get(&self.grant.peer).map(|connection| connection.serial) != Some(self.serial) {
            return Err(RelayViolation::Detached);
        }
        let is_host = self.grant.peer == HOST_PEER;
        match (control, is_host) {
            (Some(Control::KeepAlive), _) => Ok(()),
            (Some(Control::PeerLeft), true) if frame.peer != HOST_PEER => {
                game.remove(frame.peer, None);
                Ok(())
            }
            (Some(_), true) => Err(RelayViolation::Forbidden("a host's control other than keepAlive or peerLeft")),
            (Some(_), false) => Err(RelayViolation::Forbidden("a client's control other than keepAlive")),
            (None, true) if frame.peer == HOST_PEER => Err(RelayViolation::Forbidden("the host addressing itself")),
            (None, true) => {
                let to = frame.peer;
                game.send(to, encode(&frame));
                Ok(())
            }
            (None, false) => {
                let frame = Frame { peer: self.grant.peer, ..frame };
                game.send(HOST_PEER, encode(&frame));
                Ok(())
            }
        }
    }
}

impl Drop for RelayLink {
    fn drop(&mut self) {
        let mut state = self.hub.lock();
        if let Some(game) = state.games.get_mut(&self.grant.game) {
            game.remove(self.grant.peer, Some(self.serial));
            if game.connections.is_empty() {
                state.games.remove(&self.grant.game);
            }
        }
    }
}

fn encode(frame: &Frame) -> Bytes {
    // Every frame here was decoded or built within MAX_PAYLOAD.
    Bytes::from(frame.encode().unwrap_or_default())
}

fn control(peer: u16, message: Control) -> Bytes {
    encode(&Frame::control(peer, message))
}

impl GameRelay {
    /// Attaches a connection for `peer`, replacing (and closing) an earlier one, and introduces it: the host learns
    /// of every connected client and every client of the host (`peerJoined`).
    pub(super) fn attach(&mut self, peer: u16, serial: u64, queue_len: usize) -> (mpsc::Receiver<Bytes>, Arc<Notify>) {
        self.remove(peer, None);
        let (queue, receiver) = mpsc::channel(queue_len);
        let close = Arc::new(Notify::new());
        self.connections.insert(peer, Connection { serial, queue, close: Arc::clone(&close) });
        if peer == HOST_PEER {
            let clients: Vec<u16> = self.connections.keys().copied().filter(|&p| p != HOST_PEER).collect();
            for client in clients {
                self.send(HOST_PEER, control(client, Control::PeerJoined));
                self.send(client, control(HOST_PEER, Control::PeerJoined));
            }
        } else if self.connections.contains_key(&HOST_PEER) {
            self.send(HOST_PEER, control(peer, Control::PeerJoined));
            self.send(peer, control(HOST_PEER, Control::PeerJoined));
        }
        (receiver, close)
    }

    /// Queues `message` for `peer`'s connection, if any; a connection that cannot take it is disconnected.
    fn send(&mut self, peer: u16, message: Bytes) {
        let Some(connection) = self.connections.get(&peer) else {
            return;
        };
        if connection.queue.try_send(message).is_err() {
            tracing::info!(peer, "relay connection cannot keep up; disconnected");
            self.remove(peer, None);
        }
    }

    /// Detaches `peer`'s connection (only if it is `serial`, when given) and tells the others: the host gets
    /// `peerLeft` about a client, every client `peerLeft` about the host. Telling may overflow and disconnect
    /// further connections, handled here too.
    fn remove(&mut self, peer: u16, serial: Option<u64>) {
        if serial.is_some_and(|serial| self.connections.get(&peer).map(|c| c.serial) != Some(serial)) {
            return;
        }
        let mut pending = vec![peer];
        while let Some(peer) = pending.pop() {
            let Some(connection) = self.connections.remove(&peer) else {
                continue;
            };
            connection.close.notify_one();
            let told: Vec<u16> = if peer == HOST_PEER {
                self.connections.keys().copied().collect()
            } else if self.connections.contains_key(&HOST_PEER) {
                vec![HOST_PEER]
            } else {
                Vec::new()
            };
            for to in told {
                let full = self
                    .connections
                    .get(&to)
                    .is_some_and(|c| c.queue.try_send(control(peer, Control::PeerLeft)).is_err());
                if full {
                    pending.push(to);
                }
            }
        }
    }

    /// Closes every connection without telling anyone (the game is over).
    pub(super) fn close_all(&mut self) {
        for (_, connection) in self.connections.drain() {
            connection.close.notify_one();
        }
    }
}

impl RelayHub {
    /// Attaches a connection for a redeemed ticket's holder. If the same peer is already connected, that connection
    /// is closed and replaced.
    pub fn attach(&self, grant: TicketGrant) -> RelayLink {
        let mut state = self.lock();
        state.next_serial += 1;
        let serial = state.next_serial;
        let queue_len = self.settings().queue_frames.max(1);
        let game = state.games.entry(grant.game.clone()).or_default();
        let (queue, close) = game.attach(grant.peer, serial, queue_len);
        drop(state);
        RelayLink { hub: self.clone(), grant, serial, queue, close }
    }

    /// The number of connections attached to `game` (tests, metrics).
    pub fn connection_count(&self, game: &Id) -> usize {
        self.lock().games.get(game).map_or(0, |game| game.connections.len())
    }

    /// The number of connections attached over every game (metrics).
    pub fn total_connections(&self) -> usize {
        self.lock().games.values().map(|game| game.connections.len()).sum()
    }
}

#[cfg(test)]
mod tests {
    use std::time::Duration;

    use super::*;
    use crate::relay::RelaySettings;

    fn grant(peer: u16) -> TicketGrant {
        TicketGrant { game: "gameAAAA".parse().unwrap(), account: "account1".parse().unwrap(), peer }
    }

    fn frame(channel: Channel, peer: u16, payload: &[u8]) -> Vec<u8> {
        Frame::new(channel, peer, payload.to_vec()).encode().unwrap()
    }

    async fn next(link: &mut RelayLink) -> Frame {
        let message = tokio::time::timeout(Duration::from_secs(1), link.recv()).await.unwrap().unwrap();
        Frame::decode(&message).unwrap()
    }

    #[tokio::test]
    async fn routes_and_rewrites_peers() {
        let hub = RelayHub::default();
        let mut host = hub.attach(grant(0));
        let mut one = hub.attach(grant(1));
        assert_eq!(next(&mut host).await, Frame::control(1, Control::PeerJoined));
        assert_eq!(next(&mut one).await, Frame::control(0, Control::PeerJoined));

        one.deliver(&frame(Channel::Game, 7, b"hi")).unwrap();
        assert_eq!(next(&mut host).await, Frame::new(Channel::Game, 1, b"hi".to_vec()));
        host.deliver(&frame(Channel::Transfer, 1, b"yo")).unwrap();
        assert_eq!(next(&mut one).await, Frame::new(Channel::Transfer, 1, b"yo".to_vec()));
        // To a peer that is not there: dropped.
        host.deliver(&frame(Channel::Game, 9, b"lost")).unwrap();

        assert!(matches!(one.deliver(&[9]), Err(RelayViolation::Malformed(_))));
        assert!(matches!(
            one.deliver(&Frame::control(1, Control::PeerJoined).encode().unwrap()),
            Err(RelayViolation::Forbidden(_))
        ));
        drop(one);
        assert_eq!(next(&mut host).await, Frame::control(1, Control::PeerLeft));
        assert_eq!(hub.connection_count(&grant(0).game), 1);
    }

    #[tokio::test]
    async fn a_full_queue_disconnects() {
        let hub = RelayHub::with_settings(RelaySettings { queue_frames: 2, ..RelaySettings::default() });
        let mut host = hub.attach(grant(0));
        let mut one = hub.attach(grant(1));
        next(&mut host).await;
        // The client's queue holds peerJoined; two more overflow it.
        host.deliver(&frame(Channel::Game, 1, b"a")).unwrap();
        host.deliver(&frame(Channel::Game, 1, b"b")).unwrap();
        assert_eq!(next(&mut host).await, Frame::control(1, Control::PeerLeft));
        assert!(tokio::time::timeout(Duration::from_secs(1), one.recv()).await.unwrap().is_none());
        assert_eq!(one.deliver(&frame(Channel::Game, 1, b"c")), Err(RelayViolation::Detached));
    }

    #[tokio::test]
    async fn the_host_leaving_and_kicking() {
        let hub = RelayHub::default();
        let mut host = hub.attach(grant(0));
        let mut one = hub.attach(grant(1));
        let mut two = hub.attach(grant(2));
        for _ in 0..2 {
            next(&mut host).await;
        }
        next(&mut one).await;
        next(&mut two).await;
        host.deliver(&Frame::control(2, Control::PeerLeft).encode().unwrap()).unwrap();
        assert!(two.recv().await.is_none());
        assert_eq!(next(&mut host).await, Frame::control(2, Control::PeerLeft));
        drop(host);
        assert_eq!(next(&mut one).await, Frame::control(0, Control::PeerLeft));
    }
}
