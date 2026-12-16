//! The state every handler shares: the database, the event hub and each area's in-memory store.

use std::sync::Arc;

use sqlx::PgPool;

use crate::config::ServerConfig;
use crate::events::EventHub;
use crate::games::GameStore;
use crate::limits::Limits;
use crate::metrics::Metrics;
use crate::relay::RelayHub;
use crate::social::SocialStore;

/// Cheap to clone: everything is shared.
#[derive(Clone)]
pub struct AppState {
    pub config: Arc<ServerConfig>,
    /// Durable state: accounts, tokens, friends, bans, files' metadata.
    pub db: PgPool,
    pub events: EventHub,
    /// Rooms, members and presence ([`crate::social`]).
    pub social: SocialStore,
    /// Listed games and their staging rooms ([`crate::games`]).
    pub games: GameStore,
    /// Relay tickets and connections ([`crate::relay`]).
    pub relay: RelayHub,
    /// The rate limiters ([`crate::limits`]).
    pub limits: Limits,
    /// Request counters and gauges ([`crate::metrics`]).
    pub metrics: Metrics,
}

impl AppState {
    pub fn new(config: ServerConfig, db: PgPool) -> Self {
        let limits = Limits::new(&config.rate_limits);
        Self {
            config: Arc::new(config),
            db,
            events: EventHub::default(),
            social: SocialStore::default(),
            games: GameStore::default(),
            relay: RelayHub::default(),
            limits,
            metrics: Metrics::default(),
        }
    }
}
