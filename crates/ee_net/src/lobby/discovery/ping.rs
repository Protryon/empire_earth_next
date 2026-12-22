//! [`Pings`]: the round trip to each found game's pocket lobby (`GET /healthz`), for the LAN browser's Ping column.

use std::collections::HashMap;
use std::net::SocketAddr;
use std::sync::{Arc, Mutex, MutexGuard, PoisonError};
use std::time::{Duration, Instant};

use crate::runtime::NetHandle;

/// How often a lobby is pinged again.
pub const PING_EVERY: Duration = Duration::from_secs(10);
/// A ping slower than this is lost.
pub const PING_TIMEOUT: Duration = Duration::from_secs(3);

#[derive(Debug, Default)]
struct Entry {
    /// The last round trip; `None`: none answered yet, or the last was lost.
    rtt: Option<Duration>,
    /// When the last ping was sent.
    sent: Option<Instant>,
    /// A ping is under way.
    pending: bool,
}

/// Pings pocket lobbies on the runtime; the UI thread asks with [`Pings::ping`] once per frame (each lobby is
/// pinged at most every [`PING_EVERY`], one ping at a time) and reads [`Pings::rtt`].
#[derive(Debug)]
pub struct Pings {
    runtime: NetHandle,
    http: Option<reqwest::Client>,
    entries: Arc<Mutex<HashMap<SocketAddr, Entry>>>,
    every: Duration,
}

impl Pings {
    pub fn new(runtime: &NetHandle) -> Self {
        Self::every(runtime, PING_EVERY)
    }

    /// Pings repeated every `every` (tests).
    pub fn every(runtime: &NetHandle, every: Duration) -> Self {
        let http = reqwest::Client::builder()
            .timeout(PING_TIMEOUT)
            .redirect(reqwest::redirect::Policy::none())
            .no_proxy()
            .build()
            .map_err(|error| eprintln!("lan pings: {error}"))
            .ok();
        Self { runtime: runtime.clone(), http, entries: Arc::default(), every }
    }

    fn entries(&self) -> MutexGuard<'_, HashMap<SocketAddr, Entry>> {
        self.entries.lock().unwrap_or_else(PoisonError::into_inner)
    }

    /// Pings the lobbies in `lobbies` that are due, and forgets the others.
    pub fn ping(&mut self, lobbies: impl IntoIterator<Item = SocketAddr>) {
        let Some(http) = self.http.clone() else { return };
        let now = Instant::now();
        let wanted: Vec<SocketAddr> = lobbies.into_iter().collect();
        let mut due = Vec::new();
        {
            let mut entries = self.entries();
            entries.retain(|lobby, _| wanted.contains(lobby));
            for lobby in wanted {
                let entry = entries.entry(lobby).or_default();
                let stale = entry.sent.is_none_or(|sent| now.saturating_duration_since(sent) >= self.every);
                if !entry.pending && stale {
                    entry.pending = true;
                    entry.sent = Some(now);
                    due.push(lobby);
                }
            }
        }
        for lobby in due {
            let (http, entries) = (http.clone(), self.entries.clone());
            self.runtime.spawn(async move {
                let start = Instant::now();
                let answered = match http.get(format!("http://{lobby}/healthz")).send().await {
                    Ok(response) => response.status().is_success(),
                    Err(_) => false,
                };
                let rtt = answered.then(|| start.elapsed());
                let mut entries = entries.lock().unwrap_or_else(PoisonError::into_inner);
                if let Some(entry) = entries.get_mut(&lobby) {
                    entry.pending = false;
                    entry.rtt = rtt;
                }
            });
        }
    }

    /// The last round trip to `lobby` (`None`: not answered yet, or lost).
    pub fn rtt(&self, lobby: SocketAddr) -> Option<Duration> {
        self.entries().get(&lobby).and_then(|entry| entry.rtt)
    }

    /// The round trip in milliseconds, as the browser shows it.
    pub fn millis(&self, lobby: SocketAddr) -> Option<u16> {
        self.rtt(lobby).map(|rtt| u16::try_from(rtt.as_millis()).unwrap_or(u16::MAX))
    }

    /// Pings under way.
    pub fn pending(&self) -> usize {
        self.entries().values().filter(|entry| entry.pending).count()
    }
}
