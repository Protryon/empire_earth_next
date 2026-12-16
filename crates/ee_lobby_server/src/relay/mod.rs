//! The relay: `GET /v1/games/{gameId}/relay`, a WebSocket carrying the lockstep streams between a game's host and
//! its peers (`ee_lobby_api::relay` frames).
//!
//! The launch issues each player a ticket ([`RelayHub::issue_ticket`]); the player opens the relay with it once
//! ([`tickets`]). The hub then routes frames between the game's host (peer 0) and its clients ([`hub`]); the
//! WebSocket side ([`socket`]) only pumps messages, keeps the connection alive and drops it when idle.

mod hub;
mod socket;
mod tickets;

use std::collections::HashMap;
use std::sync::{Arc, Mutex, MutexGuard};
use std::time::{Duration, Instant};

use axum::routing::get;
use axum::Router;
use ee_lobby_api::Id;

pub use hub::{RelayLink, RelayViolation};
pub use tickets::TicketRefusal;

use crate::state::AppState;

/// The relay's timings and limits.
#[derive(Debug, Clone)]
pub struct RelaySettings {
    /// How long a ticket opens the relay after it was issued.
    pub ticket_ttl: Duration,
    /// How often the server sends keepAlive on an otherwise quiet connection.
    pub keep_alive: Duration,
    /// A connection that sent nothing (no frame, no keepAlive, no ping) for this long is dropped. Also the longest a
    /// send to a client may take.
    pub idle_timeout: Duration,
    /// Frames queued per connection before it counts as unable to keep up and is dropped.
    pub queue_frames: usize,
}

impl Default for RelaySettings {
    fn default() -> Self {
        Self {
            ticket_ttl: Duration::from_secs(120),
            keep_alive: Duration::from_secs(15),
            idle_timeout: Duration::from_secs(45),
            queue_frames: 1024,
        }
    }
}

/// Relay tickets and the live connections of every launched game. Cheap to clone: everything is shared.
#[derive(Clone, Default)]
pub struct RelayHub {
    inner: Arc<Inner>,
}

#[derive(Default)]
struct Inner {
    settings: RelaySettings,
    state: Mutex<HubState>,
}

struct HubState {
    tickets: tickets::TicketBook,
    games: HashMap<Id, hub::GameRelay>,
    next_serial: u64,
}

impl Default for HubState {
    fn default() -> Self {
        Self::new(&RelaySettings::default())
    }
}

impl HubState {
    fn new(settings: &RelaySettings) -> Self {
        Self { tickets: tickets::TicketBook::new(settings.ticket_ttl), games: HashMap::new(), next_serial: 0 }
    }
}

/// A relay ticket's holder: which game, which account, which peer number (0 is the host).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct TicketGrant {
    pub game: Id,
    pub account: Id,
    pub peer: u16,
}

impl RelayHub {
    /// A hub with other timings than the defaults (tests, the binary's configuration).
    pub fn with_settings(settings: RelaySettings) -> Self {
        let state = Mutex::new(HubState::new(&settings));
        Self { inner: Arc::new(Inner { settings, state }) }
    }

    pub fn settings(&self) -> &RelaySettings {
        &self.inner.settings
    }

    /// A one-use ticket for `grant` (the launch hands one to each player), valid for [`RelaySettings::ticket_ttl`].
    pub fn issue_ticket(&self, grant: TicketGrant) -> String {
        self.lock().tickets.issue(grant, Instant::now())
    }

    /// Whether `ticket` would open `game`'s relay, without using it.
    pub fn check_ticket(&self, game: &Id, ticket: &str) -> Result<TicketGrant, TicketRefusal> {
        self.lock().tickets.check(game, ticket, Instant::now()).cloned()
    }

    /// Uses `ticket` to open `game`'s relay: its holder, once.
    pub fn redeem_ticket(&self, game: &Id, ticket: &str) -> Result<TicketGrant, TicketRefusal> {
        self.lock().tickets.redeem(game, ticket, Instant::now())
    }

    /// Ends a game's relay (the game was dissolved or finished): every connection closes and the game's unused
    /// tickets stop working.
    pub fn close_game(&self, game: &Id) {
        let mut state = self.lock();
        state.tickets.close_game(game);
        if let Some(mut relay) = state.games.remove(game) {
            relay.close_all();
        }
    }

    fn lock(&self) -> MutexGuard<'_, HubState> {
        // The state stays consistent between statements; a panic elsewhere does not poison the relay.
        self.inner.state.lock().unwrap_or_else(|poisoned| poisoned.into_inner())
    }
}

pub fn routes() -> Router<AppState> {
    Router::new().route("/v1/games/{game_id}/relay", get(socket::open_relay))
}
