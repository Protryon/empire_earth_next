//! An Internet game's launch (docs/progress/lobby-protocol-plan.md P5): the lobby's [`Launch`] (a relay ticket and
//! this player's peer: 0 hosts) opens the relay off the UI thread (`relay_host::install` blocks on the runtime) and
//! makes it the socket layer of the next network session (`tokio_host::begin_session`, called when the session's
//! server or client is made). No LAN discovery is started on this path.
//!
//! Not wired yet: making that session. The LAN's is the WON staging's (`eegamefn.rs` `host_game` / `join_game` /
//! `start_hosted_game` over `won_glue.rs`'s ops, with `eeglue.rs` `fill_game_options` reading the WON staging
//! model); the Internet's needs the same ops fed from the service's `Staging` (the settings' map type, size,
//! epochs, resources, variant, difficulty, speed, unit limit, wonders and flags; each slot's kind, name, team,
//! colour and computer difficulty), then the lobby hidden and the loading started as `won_glue`'s `Hide` does.

use std::sync::{Mutex, MutexGuard};

use ee_lobby_api::Launch;
use ee_lobby_client::relay::RelayOptions;

/// Where the launch is.
#[derive(Debug)]
enum Phase {
    Idle,
    /// The relay is being opened.
    Opening,
    /// The relay is the next session's socket layer (peer).
    Ready(u16),
    Failed(String),
}

fn phase() -> MutexGuard<'static, Phase> {
    static PHASE: Mutex<Phase> = Mutex::new(Phase::Idle);
    PHASE.lock().unwrap_or_else(|e| e.into_inner())
}

/// Starts `launch`: the relay opens on a thread of its own; [`pump`] follows it.
pub(super) fn begin(launch: Launch) {
    let Some(handle) = ee_net::net::tokio_host::runtime_handle() else {
        eprintln!("lobby: no network runtime: the launch of {} is dropped", launch.game_id);
        return;
    };
    *phase() = Phase::Opening;
    let spawned = std::thread::Builder::new().name("lobby-launch".to_owned()).spawn(move || {
        let result = ee_net::net::relay_host::install(&handle, &launch, RelayOptions::default());
        *phase() = match result {
            Ok(()) => Phase::Ready(launch.peer),
            Err(error) => Phase::Failed(error.to_string()),
        };
    });
    if let Err(error) = spawned {
        *phase() = Phase::Failed(error.to_string());
    }
}

/// Once a pump: reports the relay's outcome once.
pub(super) fn pump() {
    let mut phase = phase();
    match &*phase {
        Phase::Ready(peer) => {
            let role = if *peer == ee_lobby_client::relay::HOST_PEER { "host" } else { "client" };
            eprintln!("lobby: the relay is open as peer {peer} ({role}); the next network session runs over it");
            // TODO(P5): make the session as the LAN staging does (see the module's docs)
            *phase = Phase::Idle;
        }
        Phase::Failed(error) => {
            eprintln!("lobby: the relay cannot be opened: {error}");
            *phase = Phase::Idle;
        }
        Phase::Idle | Phase::Opening => {}
    }
}
