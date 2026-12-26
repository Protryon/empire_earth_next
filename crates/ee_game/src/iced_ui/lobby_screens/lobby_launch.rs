//! A lobby game's launch, Internet or LAN (docs/progress/lobby-protocol-plan.md P5,
//! docs/progress/lan-on-lobby-protocol-plan.md L5): the lobby's [`Launch`] (this player's peer: 0 hosts; a relay
//! ticket or the host's address) and the staging room it launched. Both routes make the same session
//! (`lobby::launch`); only the sockets under it differ.
//!
//! 1. The sockets: an Internet launch's relay opens off the UI thread (`relay_host::open` blocks on the runtime)
//!    and becomes the socket layer of the next network session (`Protocol::begin_session`, when the session's
//!    server or client is made). A LAN or Direct Connect launch (`LaunchRoute::Direct`) keeps `tokio_host`'s own LAN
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

use std::sync::mpsc;
use std::time::{Duration, Instant};

use ee_lobby_api::{Id, Launch, Staging};
use ee_lobby_client::relay::{RelayOptions, HOST_PEER};
use ee_net::lobby::FileData;

use super::lan_launch::DirectLaunch;
use super::launch_state::{LaunchState, Making, Origin, Phase, Sockets};
use crate::lobby::launch::{self as internet, session, Plan};

/// How long the host waits for its players, and a client for its connection.
const CONNECT_WAIT: Duration = Duration::from_secs(90);

/// How long after a direct launch a client connects: the host makes its server on its own UI thread when the same
/// launch reaches it (a client's request before that is sent again, but only after 10 s).
const DIRECT_JOIN_DELAY: Duration = Duration::from_secs(1);

/// How many times a LAN client connects before it gives up. The host's server forgets the seats it gave when the
/// host's own connection request arrives, and a client that connected before it is refused or dropped: it connects
/// again (the relay holds its clients instead, `relay_host::HeldPeers`).
const DIRECT_JOIN_TRIES: u8 = 10;

fn with_launch<T>(f: impl FnOnce(&LaunchState) -> T) -> T {
    super::services::LOBBY.with(|lobby| f(&lobby.launch))
}

/// A launch is being made or its game is being played (the LAN page must not leave its game meanwhile).
pub(super) fn busy() -> bool {
    with_launch(LaunchState::busy)
}

fn set_phase(phase: Phase) {
    with_launch(|launch| launch.phase.set(phase));
}

/// The player left the lobby, or the game room of the launch: a launch still being made is given up, with its session
/// and its relay. (It would go on, at the next visit too, and a relay not yet used would carry the next game, a single
/// player's too.)
pub fn give_up() {
    if let Some(session) = super::super::mailbox(|m| m.crossplay.take()) {
        session.exit();
    }
    if with_launch(LaunchState::give_up) {
        eprintln!("lobby: left while a game was launched: the launch is given up");
        session::abandon();
        if let Some(protocol) = crate::ui_runtime::ui_objects::network() {
            protocol.end_chosen_host();
        }
    }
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
            set_phase(Phase::Failed(format!("the game's file {name}: {error}")));
            return None;
        }
    }
    Some(plan)
}

/// Starts an Internet `launch` of `staging` for the account `me`: the game's file (a scenario or saved game the room
/// names, held as `file`) written where the game loads it, then the relay opens on a thread of its own; [`pump`]
/// goes on.
pub(super) fn begin(launch: Launch, staging: Option<&Staging>, me: Option<&Id>, file: Option<&(String, FileData)>) {
    if let Some(room) = staging.filter(|s| s.game.identity.as_ref().is_some_and(super::duel::is_duel)) {
        let result = begin_crossplay(launch, room, me);
        if let Err(problem) = result {
            super::protocol_live::with(|lobby| {
                lobby.staging_action(super::super::lobby_staging::Action::LeaveGame);
                lobby.game_error(problem);
            });
        }
        return;
    }
    let Some(plan) = prepare(&launch, staging, me, file) else { return };
    let Some(protocol) = crate::ui_runtime::ui_objects::network() else {
        eprintln!("lobby: no network: the launch of {} is dropped", launch.game_id);
        return;
    };
    let host = launch.peer == HOST_PEER;
    let making = Making { game: launch.game_id.clone(), host, plan, origin: Origin::Internet, tries: 0 };
    let (sender, opened) = mpsc::channel();
    let spawned = std::thread::Builder::new().name("lobby-launch".to_owned()).spawn(move || {
        let result = ee_net::net::relay_host::open(protocol.runtime(), &launch, RelayOptions::default());
        // nobody listens once another launch took this one's place or the lobby was left: the relay closes
        let _ = sender.send(result.map_err(|error| error.to_string()));
    });
    set_phase(match spawned {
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
    set_phase(Phase::Ready { making, sockets: Sockets::Direct(address), at });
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

/// Keep the original lobby and renderer alive during a crossplay match.
fn begin_crossplay(launch: Launch, room: &Staging, me: Option<&Id>) -> Result<(), String> {
    let profile = super::protocol_live::with(|lobby| lobby.state().duel.clone()).ok_or("Game data not available")?;
    let (opening, opponent) = profile.seat(room, &launch, me)?;
    let server = ee_net::lobby::settings::read().server.ok_or("Internet games are disabled")?;
    let runtime = crate::ui_runtime::ui_objects::network().ok_or("No network")?.runtime().clone();
    let session =
        super::super::crossplay::Session::begin(runtime, server, launch, opening.clone(), opponent.to_owned())?;
    super::super::mailbox(|m| {
        m.events.clear();
        m.crossplay = Some(session.clone());
    });
    set_phase(Phase::Crossplay(session));
    Ok(())
}

/// Once a pump (the UI thread): the next step of the launch.
pub(super) fn pump(sim_world: &mut ee_sim::World, world_cell: &'static crate::sim_world::WorldCell) {
    let next = match with_launch(|launch| launch.phase.take()) {
        Phase::Crossplay(session) if session.leaving() => {
            super::super::mailbox(|m| {
                m.crossplay = None;
                m.events.clear();
            });
            super::protocol_live::with(|lobby| {
                if lobby.state().staging.as_ref().is_some_and(|s| s.game.id == session.game) {
                    lobby.staging_action(super::super::lobby_staging::Action::LeaveGame);
                }
            });
            Phase::Idle
        }
        Phase::Crossplay(session) => Phase::Crossplay(session),
        Phase::Opening { making, opened } => match opened.try_recv() {
            Ok(Ok(relay)) => match world_cell.network() {
                Some(protocol) => {
                    let sockets = Sockets::Relay(relay.install(protocol));
                    Phase::Ready { making, sockets, at: Instant::now() }
                }
                None => Phase::Failed("no network".to_owned()),
            },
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
            let accepted = if host { None } else { session::accepted() };
            let connected = if host { session::all_connected(sim_world) } else { accepted == Some(true) };
            if connected {
                eprintln!("lobby: everyone is connected; the game starts");
                if crate::lobby::shell::launch_external(host) {
                    with_launch(|launch| launch.playing.set(Some((game, origin))));
                    Phase::Idle
                } else {
                    session::abandon();
                    Phase::Failed("the lobby is not running".to_owned())
                }
            } else if again
                .as_ref()
                .is_some_and(|(making, _)| accepted == Some(false) && making.tries < DIRECT_JOIN_TRIES)
            {
                let (making, host) = again.expect("checked above");
                eprintln!("lobby: the host refused or dropped the connection; connecting again ({})", making.tries + 1);
                session::abandon();
                Phase::Ready { making, sockets: Sockets::Direct(host), at: Instant::now() + DIRECT_JOIN_DELAY }
            } else if accepted == Some(false) || Instant::now() > until {
                session::abandon();
                let status = match (host, accepted) {
                    (true, _) => "not every player connected",
                    (false, Some(false)) => "the host refused or lost the connection",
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
    set_phase(next);
}

/// Back in the lobby after a game (`EELobbyReturnFromGame`): after a lobby game the game's network objects are
/// deleted, the sessions after it are LAN ones again (a relay closes), and the player leaves the game on its lobby
/// service (the host's leaving ends it for everyone; a player the server removed has no staging room left).
pub fn returned() {
    let Some((game, origin)) = with_launch(|launch| launch.playing.take()) else { return };
    eprintln!("lobby: back from the game {game}: leaving it");
    session::abandon();
    if let Some(protocol) = crate::ui_runtime::ui_objects::network() {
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
