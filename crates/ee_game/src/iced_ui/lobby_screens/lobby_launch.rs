//! A lobby game's launch, Internet or LAN (docs/progress/lobby-protocol-plan.md P5,
//! docs/progress/lan-on-lobby-protocol-plan.md L5): the lobby's [`Launch`] (this player's peer: 0 hosts; a relay
//! ticket or the host's address) and the staging room it launched. Both routes make the same session
//! (`lobby::launch`); only the sockets under it differ.
//!
//! 1. The sockets: an Internet launch's relay opens off the UI thread (`relay_host::install` blocks on the runtime)
//!    and becomes the socket layer of the next network session (`Protocol::begin_session`, when the session's
//!    server or client is made). A LAN or Direct Connect launch ([`Route::Direct`]) keeps `tokio_host`'s own LAN
//!    sockets: the host's server listens on the game port (33334 plus the harness offset), a client
//!    connects to the host's address as it reached the host's pocket lobby, a moment after the launch (the host's
//!    server is made on its own UI thread at the same time).
//! 2. On the UI thread the session is made from the staging room (`lobby::launch`): the host's server with the
//!    room's options and players (filled before its threads start) and its own connection request, or a client
//!    connecting to the host. A saved game or scenario the room names (held as the launch's file) is written where
//!    the game loads it first.
//! 3. The host waits for every human to be connected (the LAN's connect dialog), a client for its connection to be
//!    accepted; then the lobby's run ends into the game (`lobby::shell::launch_external`): the host starts the hosted game,
//!    both hide the lobby, and the host's start-loading message starts the loading everywhere.
//! 4. Back from the game (the post-game summary closed, the lobby shown again: [`returned`]) the player leaves the
//!    launched game on its lobby service (the Internet's or the LAN page's), so its staging room closes (a LAN
//!    host's leaving dissolves the game and shuts its pocket lobby down) and a new game can be hosted or joined; a
//!    relay's socket layer gives way to the LAN's.

use std::cell::Cell;
use std::net::IpAddr;
use std::sync::atomic::{AtomicU8, Ordering};
use std::sync::mpsc;
use std::time::{Duration, Instant};

use ee_lobby_api::{Id, Launch, Staging};
use ee_lobby_client::relay::{RelayOptions, HOST_PEER};
use ee_net::lobby::FileData;
use ee_net::net::relay_host::HeldPeers;

use super::lan_launch::DirectLaunch;
use crate::lobby::launch::{self as internet, session, Plan};

/// How long the host waits for its players, and a client for its connection.
const CONNECT_WAIT: Duration = Duration::from_secs(90);

/// How long after a direct launch a client connects: the host makes its server on its own UI thread when the same
/// launch reaches it (a client's request before that is sent again, but only after 10 s).
const DIRECT_JOIN_DELAY: Duration = Duration::from_secs(1);

/// How many times a LAN client connects before it gives up. The host's server forgets the seats it gave when the
/// host's own connection request arrives, and a client that connected before it is refused or dropped: it connects
/// again (the relay holds its clients instead, [`HeldPeers`]).
const DIRECT_JOIN_TRIES: u8 = 10;

/// The lobby a game was launched from (where the player leaves it after the game).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Origin {
    /// The Internet page's lobby service (the relay).
    Internet,
    /// The LAN page's (a pocket lobby: LAN or Direct Connect).
    Lan,
}

/// What the session is made over.
#[derive(Debug)]
enum Sockets {
    /// The relay `relay_host::install` chose for the next session, whose clients wait for the host's.
    Relay(HeldPeers),
    /// `tokio_host`'s LAN sockets: a client connects to the host at this address.
    Direct(IpAddr),
}

impl Sockets {
    /// The address a client's connect names (any name reaches the host over the relay).
    fn address(&self) -> String {
        match self {
            Self::Relay(_) => "relay-host".to_owned(),
            Self::Direct(host) => host.to_string(),
        }
    }

    /// How often a client asks for its seat on one connection: after 10 s without an answer, then every 5 s. A LAN
    /// client makes a new connection instead ([`DIRECT_JOIN_TRIES`]); over the relay this one is all it has.
    fn requests(&self) -> u32 {
        match self {
            Self::Relay(_) => 3,
            Self::Direct(_) => 1,
        }
    }
}

/// A launch being made.
#[derive(Clone)]
struct Making {
    game: Id,
    host: bool,
    plan: Plan,
    origin: Origin,
    /// The connects made so far (a LAN client's, [`DIRECT_JOIN_TRIES`]).
    tries: u8,
}

/// Where the launch is.
#[derive(Default)]
enum Phase {
    #[default]
    Idle,
    /// The relay is being opened, on a thread that sends how it went.
    Opening {
        making: Making,
        opened: mpsc::Receiver<Result<HeldPeers, String>>,
    },
    /// The sockets are ready: the session is made once `at` has passed.
    Ready {
        making: Making,
        sockets: Sockets,
        at: Instant,
    },
    Failed(String),
    /// The session is made; waiting for the connections.
    Connecting {
        game: Id,
        host: bool,
        origin: Origin,
        until: Instant,
        /// A LAN client's launch and its host, to connect again if the host refuses or drops it.
        again: Option<(Making, IpAddr)>,
    },
}

// The launch belongs to the UI thread. Each step takes the phase out, works without holding anything (it makes and
// deletes network sessions) and puts the next phase back.
thread_local! {
    static PHASE: Cell<Phase> = const { Cell::new(Phase::Idle) };
    /// The lobby game being played (launched into the game), until the player is back in the lobby.
    static PLAYING: Cell<Option<(Id, Origin)>> = const { Cell::new(None) };
}

/// A client's connection: 0 waiting, 1 accepted, 2 refused or lost.
static CONNECTION: AtomicU8 = AtomicU8::new(0);

/// The game's client was accepted by the host's server, or not (`EELobbyPostConnectStatus`).
pub fn connect_status(connected: bool) {
    CONNECTION.store(if connected { 1 } else { 2 }, Ordering::Release);
}

/// A launch is being made or its game is being played (the LAN page must not leave its game meanwhile).
pub(super) fn busy() -> bool {
    let phase = PHASE.take();
    let making = !matches!(phase, Phase::Idle);
    PHASE.set(phase);
    let playing = PLAYING.take();
    let busy = making || playing.is_some();
    PLAYING.set(playing);
    busy
}

/// The plan of `launch` for this player, with the room's file written where the game loads it; `None` (said on
/// stderr, or the phase failed) when there is nothing to launch.
fn prepare(
    launch: &Launch,
    staging: Option<&Staging>,
    me: Option<&Id>,
    file: Option<&(String, FileData)>,
) -> Option<Plan> {
    let Some(plan) = staging.zip(me).and_then(|(staging, me)| internet::plan(staging, me)) else {
        eprintln!("lobby: the launch of {} has no seat for this player: dropped", launch.game_id);
        return None;
    };
    if let Some(name) = &plan.options.file_name {
        let written = file
            .filter(|(held, _)| held == name)
            .ok_or_else(|| "the file is not here".to_owned())
            .and_then(|(_, data)| write_game_file(plan.options.load_type, name, data.bytes()));
        if let Err(error) = written {
            PHASE.set(Phase::Failed(format!("the game's file {name}: {error}")));
            return None;
        }
    }
    Some(plan)
}

/// Starts an Internet `launch` of `staging` for the account `me`: the game's file (a scenario or saved game the room
/// names, held as `file`) written where the game loads it, then the relay opens on a thread of its own; [`pump`]
/// goes on.
pub(super) fn begin(launch: Launch, staging: Option<&Staging>, me: Option<&Id>, file: Option<&(String, FileData)>) {
    let Some(plan) = prepare(&launch, staging, me, file) else { return };
    let Some(protocol) = ee_net::net::protocol::current() else {
        eprintln!("lobby: no network: the launch of {} is dropped", launch.game_id);
        return;
    };
    let host = launch.peer == HOST_PEER;
    let making = Making { game: launch.game_id.clone(), host, plan, origin: Origin::Internet, tries: 0 };
    let (sender, opened) = mpsc::channel();
    let spawned = std::thread::Builder::new().name("lobby-launch".to_owned()).spawn(move || {
        let result = ee_net::net::relay_host::install(&protocol, &launch, RelayOptions::default());
        // nobody listens once another launch took this one's place
        let _ = sender.send(result.map_err(|error| error.to_string()));
    });
    PHASE.set(match spawned {
        Ok(_) => Phase::Opening { making, opened },
        Err(error) => Phase::Failed(error.to_string()),
    });
}

/// Starts a LAN or Direct Connect launch: the session over the LAN sockets, a client's connecting to the host's
/// address (the game port is the LAN's, with this slot's offset, on both ends).
pub(super) fn begin_direct(launch: DirectLaunch) {
    let DirectLaunch { launch, host: address, game_port, staging, me, file } = launch;
    let (port, _) = ee_net::lobby::lan::LanSetup::game().game_ports;
    if game_port != port {
        eprintln!("lan: the host names the game port {game_port}; this game connects to {port}");
    }
    let Some(plan) = prepare(&launch, staging.as_ref(), me.as_ref(), file.as_ref()) else { return };
    let host = launch.peer == HOST_PEER;
    let at = if host { Instant::now() } else { Instant::now() + DIRECT_JOIN_DELAY };
    let role = if host { "hosting it" } else { "joining the host" };
    eprintln!("lan: the game {} launched; {role} at {address} (game port {port})", launch.game_id);
    let making = Making { game: launch.game_id.clone(), host, plan, origin: Origin::Lan, tries: 0 };
    PHASE.set(Phase::Ready { making, sockets: Sockets::Direct(address), at });
}

/// Writes a scenario's or saved game's bytes where the game loads it by name (`Data\Scenarios\`,
/// `Data\Saved Games\`; the game runs in its data root).
fn write_game_file(load_type: u32, name: &str, bytes: &[u8]) -> Result<(), String> {
    let folder = internet::file_folder(load_type).ok_or("not a scenario or saved game")?;
    let name = internet::safe_file_name(name).ok_or("not a plain file name")?;
    let directory = std::path::Path::new("Data").join(folder);
    if let Some(kept) = internet::write_shared_file(&directory, name, bytes).map_err(|e| e.to_string())? {
        eprintln!("lobby: the host's {folder} file {name} is another than yours; yours is now called {kept}");
    }
    Ok(())
}

/// Once a pump (the UI thread): the next step of the launch.
pub(super) fn pump(sim_world: &ee_sim::World, world_cell: &'static crate::sim_world::WorldCell) {
    let next = match PHASE.take() {
        Phase::Opening { making, opened } => match opened.try_recv() {
            Ok(Ok(held)) => Phase::Ready { making, sockets: Sockets::Relay(held), at: Instant::now() },
            Ok(Err(error)) => Phase::Failed(error),
            Err(mpsc::TryRecvError::Empty) => Phase::Opening { making, opened },
            Err(mpsc::TryRecvError::Disconnected) => Phase::Failed("the relay's thread stopped".to_owned()),
        },
        Phase::Ready { making, sockets, at } if Instant::now() < at => Phase::Ready { making, sockets, at },
        Phase::Ready { making, sockets, .. } => {
            let again = match sockets {
                Sockets::Direct(host) if !making.host => {
                    Some((Making { tries: making.tries + 1, ..making.clone() }, host))
                }
                _ => None,
            };
            let Making { game, host, plan, origin, .. } = making;
            let role = if host { "host" } else { "client" };
            let over = match sockets {
                Sockets::Relay(_) => "the relay is open",
                Sockets::Direct(_) => "over the LAN",
            };
            eprintln!("lobby: {over}; making the game's session as the {role} ({} humans)", plan.humans);
            CONNECTION.store(0, Ordering::Release);
            let made = if host {
                let held = match sockets {
                    Sockets::Relay(held) => Some(held),
                    Sockets::Direct(_) => None,
                };
                session::host_game(&plan, held, sim_world, world_cell)
            } else {
                session::join_game(&plan, &sockets.address(), sockets.requests(), sim_world, world_cell)
            };
            if made {
                Phase::Connecting { game, host, origin, until: Instant::now() + CONNECT_WAIT, again }
            } else {
                session::abandon();
                Phase::Failed(format!("the game's {role} session could not be made"))
            }
        }
        Phase::Connecting { game, host, origin, until, again } => {
            let connected =
                if host { session::all_connected(sim_world) } else { CONNECTION.load(Ordering::Acquire) == 1 };
            if connected {
                eprintln!("lobby: everyone is connected; the game starts");
                if crate::lobby::shell::launch_external(host) {
                    PLAYING.set(Some((game, origin)));
                    Phase::Idle
                } else {
                    session::abandon();
                    Phase::Failed("the lobby is not running".to_owned())
                }
            } else if again
                .as_ref()
                .is_some_and(|(making, _)| CONNECTION.load(Ordering::Acquire) == 2 && making.tries < DIRECT_JOIN_TRIES)
            {
                let (making, host) = again.expect("checked above");
                eprintln!("lobby: the host refused or dropped the connection; connecting again ({})", making.tries + 1);
                session::abandon();
                Phase::Ready { making, sockets: Sockets::Direct(host), at: Instant::now() + DIRECT_JOIN_DELAY }
            } else if (!host && CONNECTION.load(Ordering::Acquire) == 2) || Instant::now() > until {
                session::abandon();
                let status = match (host, CONNECTION.load(Ordering::Acquire)) {
                    (true, _) => "not every player connected",
                    (false, 2) => "the host refused or lost the connection",
                    (false, _) => "no answer from the host",
                };
                Phase::Failed(format!("the players did not connect: {status}"))
            } else {
                Phase::Connecting { game, host, origin, until, again }
            }
        }
        Phase::Failed(error) => {
            eprintln!("lobby: the launch failed: {error}");
            Phase::Idle
        }
        Phase::Idle => Phase::Idle,
    };
    PHASE.set(next);
}

/// Back in the lobby after a game (`EELobbyReturnFromGame`): after a lobby game the game's network objects are
/// deleted, the sessions after it are LAN ones again (a relay closes), and the player leaves the game on its lobby
/// service (the host's leaving ends it for everyone; a player the server removed has no staging room left).
pub fn returned() {
    let Some((game, origin)) = PLAYING.take() else { return };
    eprintln!("lobby: back from the game {game}: leaving it");
    session::abandon();
    if let Some(protocol) = ee_net::net::protocol::current() {
        protocol.end_chosen_host();
    }
    let leave = |staging: Option<&Staging>| staging.is_some_and(|staging| staging.game.id == game);
    let left = match origin {
        Origin::Internet => super::protocol_live::with(|lobby| {
            let staged = leave(lobby.state().staging.as_ref());
            if staged {
                lobby.staging_action(super::super::lobby_staging::Action::LeaveGame);
            }
            staged
        }),
        Origin::Lan => super::lan_protocol_live::leave_game(&game),
    };
    if !left {
        eprintln!("lobby: the game {game} is no longer the staged one");
    }
}
