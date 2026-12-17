//! An Internet game's launch (docs/progress/lobby-protocol-plan.md P5): the lobby's [`Launch`] (a relay ticket and
//! this player's peer: 0 hosts) and the staging room it launched.
//!
//! 1. The relay opens off the UI thread (`relay_host::install` blocks on the runtime) and becomes the socket layer of
//!    the next network session (`tokio_host::begin_session`, when the session's server or client is made). No LAN
//!    discovery runs on this path.
//! 2. On the UI thread the session is made from the staging room (`won_glue::internet`): the host's server with the
//!    room's options and players and its own connection request, or a client connecting to the host.
//! 3. The host waits for every human to be connected (the LAN's connect dialog), a client for its connection to be
//!    accepted; then the lobby's run ends into the game (`eeglue::launch_external`): the host starts the hosted game,
//!    both hide the lobby, and the host's start-loading message starts the loading everywhere.
//! 4. Back from the game (the post-game summary closed, the lobby shown again: [`returned`]) the player leaves the
//!    launched game on the service, so its staging room closes, the server shows the player out of the game and a
//!    new game can be hosted or joined; the relay's socket layer gives way to the LAN's.

use std::sync::atomic::{AtomicU8, Ordering};
use std::sync::{Mutex, MutexGuard};
use std::time::{Duration, Instant};

use ee_lobby_api::{Id, Launch, Staging};
use ee_lobby_client::relay::{RelayOptions, HOST_PEER};
use ee_net::lobby::FileData;

use crate::won_glue::internet::{self, session, Plan};

/// How long the host waits for its players, and a client for its connection.
const CONNECT_WAIT: Duration = Duration::from_secs(90);

/// Where the launch is.
enum Phase {
    Idle,
    /// The relay is being opened.
    Opening {
        game: Id,
        host: bool,
        plan: Plan,
    },
    /// The relay is the next session's socket layer.
    Ready {
        game: Id,
        host: bool,
        plan: Plan,
    },
    Failed(String),
    /// The session is made; waiting for the connections.
    Connecting {
        game: Id,
        host: bool,
        until: Instant,
    },
}

/// The Internet game being played (launched into the game), until the player is back in the lobby.
fn playing() -> MutexGuard<'static, Option<Id>> {
    static PLAYING: Mutex<Option<Id>> = Mutex::new(None);
    PLAYING.lock().unwrap_or_else(|e| e.into_inner())
}

fn phase() -> MutexGuard<'static, Phase> {
    static PHASE: Mutex<Phase> = Mutex::new(Phase::Idle);
    PHASE.lock().unwrap_or_else(|e| e.into_inner())
}

/// A client's connection: 0 waiting, 1 accepted, 2 refused or lost.
static CONNECTION: AtomicU8 = AtomicU8::new(0);

/// The game's client was accepted by the host's server, or not (`EELobbyPostConnectStatus`).
pub fn connect_status(connected: bool) {
    CONNECTION.store(if connected { 1 } else { 2 }, Ordering::Release);
}

/// Starts `launch` of `staging` for the account `me`: the game's file (a scenario or saved game the room names,
/// held as `file`) written where the game loads it, then the relay opens on a thread of its own; [`pump`] goes on.
pub(super) fn begin(launch: Launch, staging: Option<&Staging>, me: Option<&Id>, file: Option<&(String, FileData)>) {
    let Some(plan) = staging.zip(me).and_then(|(staging, me)| internet::plan(staging, me)) else {
        eprintln!("lobby: the launch of {} has no seat for this player: dropped", launch.game_id);
        return;
    };
    if let Some(name) = &plan.options.file_name {
        let written = file
            .filter(|(held, _)| held == name)
            .ok_or_else(|| "the file is not here".to_owned())
            .and_then(|(_, data)| write_game_file(plan.options.load_type, name, data.bytes()));
        if let Err(error) = written {
            *phase() = Phase::Failed(format!("the game's file {name}: {error}"));
            return;
        }
    }
    let Some(handle) = ee_net::net::tokio_host::runtime_handle() else {
        eprintln!("lobby: no network runtime: the launch of {} is dropped", launch.game_id);
        return;
    };
    let host = launch.peer == HOST_PEER;
    *phase() = Phase::Opening { game: launch.game_id.clone(), host, plan };
    let spawned = std::thread::Builder::new().name("lobby-launch".to_owned()).spawn(move || {
        let result = ee_net::net::relay_host::install(&handle, &launch, RelayOptions::default());
        let mut phase = phase();
        *phase = match (result, std::mem::replace(&mut *phase, Phase::Idle)) {
            (Ok(()), Phase::Opening { game, host, plan }) => Phase::Ready { game, host, plan },
            (Ok(()), _) => Phase::Idle,
            (Err(error), _) => Phase::Failed(error.to_string()),
        };
    });
    if let Err(error) = spawned {
        *phase() = Phase::Failed(error.to_string());
    }
}

/// Writes a scenario's or saved game's bytes where the game loads it by name (`Data\Scenarios\`,
/// `Data\Saved Games\`; the game runs in its data root).
fn write_game_file(load_type: u32, name: &str, bytes: &[u8]) -> Result<(), String> {
    let folder = internet::file_folder(load_type).ok_or("not a scenario or saved game")?;
    let name = internet::safe_file_name(name).ok_or("not a plain file name")?;
    let directory = std::path::Path::new("Data").join(folder);
    std::fs::create_dir_all(&directory).map_err(|e| e.to_string())?;
    std::fs::write(directory.join(name), bytes).map_err(|e| e.to_string())
}

/// Once a pump (the UI thread): the next step of the launch.
pub(super) fn pump() {
    let mut phase = phase();
    let next = match std::mem::replace(&mut *phase, Phase::Idle) {
        Phase::Ready { game, host, plan } => {
            let role = if host { "host" } else { "client" };
            eprintln!("lobby: the relay is open; making the game's session as the {role} ({} humans)", plan.humans);
            CONNECTION.store(0, Ordering::Release);
            let made = if host { session::host_game(&plan) } else { session::join_game(&plan) };
            if made {
                Phase::Connecting { game, host, until: Instant::now() + CONNECT_WAIT }
            } else {
                session::abandon();
                Phase::Failed(format!("the game's {role} session could not be made"))
            }
        }
        Phase::Connecting { game, host, until } => {
            let connected = if host { session::all_connected() } else { CONNECTION.load(Ordering::Acquire) == 1 };
            if connected {
                eprintln!("lobby: everyone is connected; the game starts");
                if ee_won_lobby::eeglue::launch_external(host) {
                    *playing() = Some(game);
                    Phase::Idle
                } else {
                    session::abandon();
                    Phase::Failed("the lobby is not running".to_owned())
                }
            } else if (!host && CONNECTION.load(Ordering::Acquire) == 2) || Instant::now() > until {
                session::abandon();
                Phase::Failed("the players did not connect".to_owned())
            } else {
                Phase::Connecting { game, host, until }
            }
        }
        Phase::Failed(error) => {
            eprintln!("lobby: the launch failed: {error}");
            Phase::Idle
        }
        other => other,
    };
    *phase = next;
}

/// Back in the lobby after a game (`EELobbyReturnFromGame`): after an Internet game the game's network objects are
/// deleted, the sessions after it are LAN ones again (the relay closes), and the player leaves the game on the
/// service (the host's leaving ends it for everyone; a player the server removed has no staging room left).
pub fn returned() {
    let Some(game) = playing().take() else { return };
    eprintln!("lobby: back from the Internet game {game}: leaving it");
    session::abandon();
    ee_net::net::tokio_host::end_chosen_host();
    super::protocol_live::with(|lobby| {
        if lobby.state().staging.as_ref().is_some_and(|staging| staging.game.id == game) {
            lobby.staging_action(super::super::won_staging::Action::LeaveGame);
        } else {
            eprintln!("lobby: the Internet game {game} is no longer the staged one");
        }
    });
}
