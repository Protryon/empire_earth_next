//! The LAN host's pocket lobby (docs/progress/lan-on-lobby-protocol-plan.md, L2): an in-process lobby server for the
//! host's one game, speaking the lobby protocol's API (docs/lobby/openapi.yaml) so `ee_lobby_client` works against
//! it unchanged. The rules are `ee_lobby_rooms`', as on the lobby server; everything is in memory.
//!
//! What differs from the lobby server (`ee_lobby_server`):
//! - **No accounts.** A player joins by LAN name (`POST /v1/lan/join`, with the game's password if it has one) and
//!   gets a session token valid for this game only. Names are unique in the game, case-insensitively. The session
//!   ends when the player leaves or is kicked (a kicked name cannot join again), or when the game ends. The host is
//!   a member from the start ([`PocketLobby::host_session`]).
//! - **One game**, made at start from [`PocketConfig`]; `POST /v1/games` is refused. When the host leaves or
//!   dissolves it, every session ends (`session_ended`, `server_shutdown`): the lobby is over.
//! - **Direct launch.** The `launch` event carries the host's address as the player reached it and the game's ports
//!   ([`ee_lobby_api::LaunchRoute::Direct`]), not a relay ticket.
//! - **Files** (the saved game) are kept in memory, bounded by [`PocketLimits`].
//! - **Liveness**: a joiner with no open event stream for [`PocketLimits::stream_grace`] while the game is in staging
//!   leaves it.
//! - Routes it does not serve (accounts, rooms, users, friends, the relay) answer 404 `not_found`.
//!
//! Served: `GET /healthz`, `GET /v1/info` (with `lan`), `POST /v1/lan/join`, `DELETE /v1/session` (leave),
//! the game routes (`GET /v1/games`, `GET|DELETE /v1/games/{id}`, players, kick, settings, slots, ready, messages,
//! launch), `HEAD|GET|PUT /v1/files/{sha256}` and `GET /v1/events` (SSE, `Last-Event-ID`, `event: reset`, keep-alive).

mod auth;
mod error;
mod events;
mod files;
mod routes;
mod state;

use std::io;
use std::net::{IpAddr, Ipv4Addr, SocketAddr};
use std::time::Duration;

use ee_lobby_api::{GameSettings, GameSummary, Id, Identity, LanSession, Staging};
use tokio::runtime::Handle;
use tokio::sync::watch;
use tokio::task::JoinHandle;
use url::Url;

use state::Pocket;

/// The pocket lobby's port (the WON LAN lobby's; the harness adds its slot offset).
pub const DEFAULT_PORT: u16 = 8888;
/// The game's datagram port and the transfer stream's (without the harness offset).
pub const GAME_PORTS: (u16, u16) = (33334, 33335);

/// What a pocket lobby serves and how.
#[derive(Debug, Clone)]
pub struct PocketConfig {
    /// Where to listen (`0.0.0.0:8888` by default; port 0 picks one).
    pub bind: SocketAddr,
    /// The game's name (1 to 32 characters).
    pub game_name: String,
    /// The host's LAN name.
    pub host_name: String,
    /// The game's password; `None` or empty: none.
    pub password: Option<String>,
    /// 2 to 16. Unused capacity is available to observers.
    pub max_players: u8,
    /// What a joiner's build, data and mods must match.
    pub identity: Identity,
    /// The first settings (the host changes them later through the API).
    pub settings: GameSettings,
    /// The host's game sockets that a direct launch names: the datagram port and the transfer port.
    pub game_ports: (u16, u16),
    pub limits: PocketLimits,
}

impl Default for PocketConfig {
    fn default() -> Self {
        Self {
            bind: SocketAddr::new(IpAddr::V4(Ipv4Addr::UNSPECIFIED), DEFAULT_PORT),
            game_name: "LAN game".to_owned(),
            host_name: "Host".to_owned(),
            password: None,
            max_players: ee_lobby_api::validate::limits::MAX_PLAYERS_MAX,
            identity: Identity { build: String::new(), data: String::new(), mods: None },
            settings: GameSettings::default(),
            game_ports: GAME_PORTS,
            limits: PocketLimits::default(),
        }
    }
}

/// The pocket lobby's bounds.
#[derive(Debug, Clone)]
pub struct PocketLimits {
    /// Sessions at once, the host's included.
    pub max_members: usize,
    /// A JSON request body's largest size.
    pub max_body_bytes: usize,
    /// An uploaded file's largest size.
    pub max_file_bytes: u64,
    /// Files kept at once (files the game no longer names are dropped first).
    pub max_files: usize,
    /// Events kept for resuming streams.
    pub backlog: usize,
    /// The event stream's keep-alive comment interval.
    pub keep_alive: Duration,
    /// How long a joiner may be without an event stream in staging before it is taken out of the game.
    pub stream_grace: Duration,
    /// How long `shutdown` waits for open connections before closing them.
    pub shutdown_grace: Duration,
}

impl Default for PocketLimits {
    fn default() -> Self {
        Self {
            max_members: 32,
            max_body_bytes: 64 * 1024,
            max_file_bytes: 64 * 1024 * 1024,
            max_files: 4,
            backlog: 1024,
            keep_alive: Duration::from_secs(15),
            stream_grace: Duration::from_secs(30),
            shutdown_grace: Duration::from_secs(2),
        }
    }
}

/// Why the pocket lobby could not start.
#[derive(Debug)]
pub enum StartError {
    /// The configuration is refused (the game's name, password or player count).
    Config(String),
    /// Binding the port.
    Io(io::Error),
}

impl std::fmt::Display for StartError {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            Self::Config(why) => write!(f, "pocket lobby: {why}"),
            Self::Io(error) => write!(f, "pocket lobby: {error}"),
        }
    }
}

impl std::error::Error for StartError {}

impl From<io::Error> for StartError {
    fn from(error: io::Error) -> Self {
        Self::Io(error)
    }
}

/// A running pocket lobby. Dropping it shuts it down ([`PocketLobby::shutdown`]).
pub struct PocketLobby {
    pocket: Pocket,
    local: SocketAddr,
    server: Option<JoinHandle<()>>,
}

impl std::fmt::Debug for PocketLobby {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("PocketLobby").field("local", &self.local).field("game", &self.pocket.game_id).finish()
    }
}

impl PocketLobby {
    /// Binds `config.bind`, makes the game with the host in slot 0, and serves on `runtime` (the game passes
    /// `ee_net`'s `NetHandle::inner`). Does not block.
    pub fn start(config: PocketConfig, runtime: &Handle) -> Result<Self, StartError> {
        let listener = std::net::TcpListener::bind(config.bind)?;
        listener.set_nonblocking(true)?;
        let local = listener.local_addr()?;
        let pocket = Pocket::new(config, runtime.clone()).map_err(StartError::Config)?;
        let listener = {
            let _entered = runtime.enter();
            tokio::net::TcpListener::from_std(listener)?
        };
        let router = routes::app(pocket.clone());
        let mut stopped = pocket.stopped();
        let server = runtime.spawn(async move {
            let service = router.into_make_service_with_connect_info::<auth::Peer>();
            let shutdown = async move {
                let _ = stopped.wait_for(|stopped| *stopped).await;
            };
            let _ = axum::serve(listener, service).with_graceful_shutdown(shutdown).await;
        });
        Ok(Self { pocket, local, server: Some(server) })
    }

    /// The address it listens on.
    pub fn local_addr(&self) -> SocketAddr {
        self.local
    }

    /// Its port (for discovery's announcement).
    pub fn port(&self) -> u16 {
        self.local.port()
    }

    /// Its base URL on this machine (`http://127.0.0.1:<port>/` when listening on every address).
    pub fn url(&self) -> Url {
        let ip = match self.local.ip() {
            IpAddr::V4(ip) if ip.is_unspecified() => IpAddr::V4(Ipv4Addr::LOCALHOST),
            IpAddr::V6(ip) if ip.is_unspecified() => IpAddr::V6(std::net::Ipv6Addr::LOCALHOST),
            ip => ip,
        };
        Url::parse(&format!("http://{}/", SocketAddr::new(ip, self.local.port()))).expect("an address is a URL")
    }

    /// The game's id.
    pub fn game_id(&self) -> &Id {
        &self.pocket.game_id
    }

    /// The host's session: hand it to the host's `LobbyClient` (`use_lan_session`) to play through this lobby.
    pub fn host_session(&self) -> LanSession {
        self.pocket.host_session()
    }

    /// The game as the game list shows it (for discovery's announcement); `None` once it has ended.
    pub fn summary(&self) -> Option<GameSummary> {
        self.pocket.summary()
    }

    /// The staging room (the settings, for discovery's options); `None` once the game has ended.
    pub fn staging(&self) -> Option<Staging> {
        self.pocket.staging()
    }

    /// Bumped on every change to the game's summary (players, status, its end): watch it to announce again.
    pub fn changes(&self) -> watch::Receiver<u64> {
        self.pocket.changes()
    }

    /// Ends the game (joiners get `removed_from_game` `dissolved`, then `session_ended` `server_shutdown`) and stops
    /// serving once the streams have them (open connections are closed after [`PocketLimits::shutdown_grace`]).
    pub fn shutdown(&mut self) {
        self.pocket.end();
        if let Some(server) = self.server.take() {
            let grace = self.pocket.config.limits.shutdown_grace;
            let abort = server.abort_handle();
            self.pocket.runtime.spawn(async move {
                if tokio::time::timeout(grace, server).await.is_err() {
                    abort.abort();
                }
            });
        }
    }
}

impl Drop for PocketLobby {
    fn drop(&mut self) {
        self.shutdown();
    }
}
