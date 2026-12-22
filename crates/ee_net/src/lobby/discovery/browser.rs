//! [`Browser`]: the joiner's side of discovery.

use std::io;
use std::net::SocketAddr;
use std::sync::{Arc, Mutex, MutexGuard, PoisonError};
use std::time::{Duration, Instant};

use tokio::net::UdpSocket;
use tokio::sync::Notify;
use tokio::task::JoinHandle;
use tokio::time::{interval, MissedTickBehavior};

use super::list::{FoundGame, GameList};
use super::wire::Message;
use super::{bind, receive, DiscoveryConfig, RECEIVE_BUFFER};
use crate::runtime::NetHandle;

/// How often the receive task drops expired games (so a waiter on [`Browser::changed`] sees them go).
const EXPIRE_TICK: Duration = Duration::from_secs(1);

/// What the receive task and the UI thread share.
#[derive(Debug)]
struct Shared {
    list: Mutex<GameList>,
    changed: Notify,
}

impl Shared {
    fn list(&self) -> MutexGuard<'_, GameList> {
        self.list.lock().unwrap_or_else(PoisonError::into_inner)
    }
}

/// The LAN's games. The UI thread calls [`Browser::poll`] once per frame and reads [`Browser::games`];
/// [`Browser::refresh`] asks every host to announce again.
#[derive(Debug)]
pub struct Browser {
    shared: Arc<Shared>,
    plain: std::net::UdpSocket,
    local: SocketAddr,
    destination: SocketAddr,
    task: JoinHandle<()>,
    seen: u64,
    games: Vec<FoundGame>,
}

impl Browser {
    /// Binds [`DiscoveryConfig::listen`], starts listening and sends a query to [`DiscoveryConfig::destination`].
    pub fn start(runtime: &NetHandle, config: &DiscoveryConfig) -> io::Result<Self> {
        let (socket, plain) = bind(runtime.inner(), config.listen)?;
        let local = socket.local_addr()?;
        let shared = Arc::new(Shared { list: Mutex::new(GameList::new(config.expiry)), changed: Notify::new() });
        let task = runtime.spawn(run(socket, shared.clone()));
        let browser = Self { shared, plain, local, destination: config.destination, task, seen: 0, games: Vec::new() };
        browser.refresh()?;
        Ok(browser)
    }

    /// Asks every host to announce its game.
    pub fn refresh(&self) -> io::Result<()> {
        let query = Message::Query.encode().map_err(|e| io::Error::new(io::ErrorKind::InvalidData, e))?;
        self.plain.send_to(&query, self.destination).map(|_| ())
    }

    /// Takes in what was heard and drops what expired; `true` when [`Browser::games`] changed. Never blocks for
    /// longer than the receive task's brief hold of the list.
    pub fn poll(&mut self) -> bool {
        let mut list = self.shared.list();
        list.expire(Instant::now());
        if list.generation() == self.seen {
            return false;
        }
        self.seen = list.generation();
        self.games = list.snapshot();
        true
    }

    /// The games as of the last [`Browser::poll`], ordered by name.
    pub fn games(&self) -> &[FoundGame] {
        &self.games
    }

    /// Waits until the list changes after this call or the last wait (for async callers; the UI polls).
    pub async fn changed(&self) {
        self.shared.changed.notified().await;
    }

    /// The bound address.
    pub fn local_addr(&self) -> SocketAddr {
        self.local
    }
}

impl Drop for Browser {
    fn drop(&mut self) {
        self.task.abort();
    }
}

/// Applies every datagram heard and expires the list once a second.
async fn run(socket: UdpSocket, shared: Arc<Shared>) {
    let mut tick = interval(EXPIRE_TICK);
    tick.set_missed_tick_behavior(MissedTickBehavior::Delay);
    let mut buffer = vec![0u8; RECEIVE_BUFFER];
    loop {
        let changed = tokio::select! {
            _ = tick.tick() => shared.list().expire(Instant::now()),
            (message, from) = receive(&socket, &mut buffer) => shared.list().apply(from.ip(), message, Instant::now()),
        };
        if changed {
            shared.changed.notify_one();
        }
    }
}
