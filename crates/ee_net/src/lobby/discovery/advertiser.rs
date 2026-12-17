//! [`Advertiser`]: the host's side of discovery.

use std::io;
use std::net::SocketAddr;
use std::sync::Arc;

use tokio::net::UdpSocket;
use tokio::sync::watch;
use tokio::task::JoinHandle;
use tokio::time::{interval, MissedTickBehavior};

use super::wire::{Announce, Message, WireError};
use super::{bind, receive, DiscoveryConfig, RECEIVE_BUFFER};
use crate::runtime::NetHandle;

/// Announces a hosted game: on start, on every change ([`Advertiser::update`]), on every query heard and every
/// [`DiscoveryConfig::repeat`]. Dropping it (or [`Advertiser::stop`]) sends `Removed`.
#[derive(Debug)]
pub struct Advertiser {
    plain: std::net::UdpSocket,
    local: SocketAddr,
    destination: SocketAddr,
    lobby_port: u16,
    current: watch::Sender<Arc<Vec<u8>>>,
    task: JoinHandle<()>,
}

impl Advertiser {
    /// Binds [`DiscoveryConfig::listen`] and starts announcing `announce` to [`DiscoveryConfig::destination`]. An
    /// announcement too large for one datagram is refused (`InvalidInput`).
    pub fn start(runtime: &NetHandle, config: &DiscoveryConfig, announce: Announce) -> io::Result<Self> {
        let lobby_port = announce.lobby_port;
        let bytes = encode(announce).map_err(|e| io::Error::new(io::ErrorKind::InvalidInput, e))?;
        let (socket, plain) = bind(runtime.inner(), config.listen)?;
        let local = socket.local_addr()?;
        let (current, watched) = watch::channel(Arc::new(bytes));
        let task = runtime.spawn(run(socket, config.clone(), watched));
        Ok(Self { plain, local, destination: config.destination, lobby_port, current, task })
    }

    /// Announces a changed game at once (nothing is sent when it did not change). A game moved to another lobby
    /// port is withdrawn from the old one first.
    pub fn update(&mut self, announce: Announce) -> Result<(), WireError> {
        let lobby_port = announce.lobby_port;
        let bytes = encode(announce)?;
        if lobby_port != self.lobby_port {
            self.send_removed();
            self.lobby_port = lobby_port;
        }
        self.current.send_if_modified(|current| {
            let changed = **current != bytes;
            if changed {
                *current = Arc::new(bytes);
            }
            changed
        });
        Ok(())
    }

    /// The bound address.
    pub fn local_addr(&self) -> SocketAddr {
        self.local
    }

    /// Withdraws the game and stops.
    pub fn stop(self) {}

    fn send_removed(&self) {
        if let Ok(bytes) = (Message::Removed { lobby_port: self.lobby_port }).encode() {
            let _ = self.plain.send_to(&bytes, self.destination);
        }
    }
}

impl Drop for Advertiser {
    fn drop(&mut self) {
        self.task.abort();
        self.send_removed();
    }
}

fn encode(announce: Announce) -> Result<Vec<u8>, WireError> {
    Message::Announce(Box::new(announce)).encode()
}

/// Sends the current announcement on every tick (the first at once), change and query.
async fn run(socket: UdpSocket, config: DiscoveryConfig, mut current: watch::Receiver<Arc<Vec<u8>>>) {
    let mut repeat = interval(config.repeat);
    repeat.set_missed_tick_behavior(MissedTickBehavior::Delay);
    let mut buffer = vec![0u8; RECEIVE_BUFFER];
    let mut watching = true;
    loop {
        tokio::select! {
            _ = repeat.tick() => {}
            changed = current.changed(), if watching => {
                if changed.is_err() {
                    // the advertiser is gone; the task is being aborted
                    watching = false;
                    continue;
                }
            }
            (message, _) = receive(&socket, &mut buffer) => {
                if message != Message::Query {
                    continue;
                }
            }
        }
        let bytes = current.borrow_and_update().clone();
        let _ = socket.send_to(&bytes, config.destination).await;
    }
}
