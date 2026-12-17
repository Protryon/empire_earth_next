//! The LAN lobby's launch hand-off (docs/progress/lan-on-lobby-protocol-plan.md L4/L5): when the LAN game's lobby
//! service delivers a launch with a direct route ([`ee_lobby_api::LaunchRoute::Direct`]: the host's address and
//! game ports), the LAN lobby hands it to the game's launch code through [`DirectLauncher`].
//!
//! The game's launch code (`lobby_launch.rs`: the one launch of both routes, its session from
//! `won_glue/internet.rs` over the direct sockets instead of the relay) implements [`DirectLauncher`] and is
//! installed with [`install`] when the LAN lobby service starts. Without one a direct launch is only said on stderr.

use std::net::IpAddr;
use std::sync::{Mutex, MutexGuard};

use ee_lobby_api::{Id, Launch, Staging};
use ee_net::lobby::FileData;

/// A direct launch as the game's launch code takes it.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct DirectLaunch {
    /// The launch (its game id and this player's peer number; its route is direct).
    pub launch: Launch,
    /// The host's address as this player reached its pocket lobby.
    pub host: IpAddr,
    /// The host's game datagram port and transfer port.
    pub game_port: u16,
    pub transfer_port: u16,
    /// The staging room at the launch (the slots and settings the game is made from).
    pub staging: Option<Staging>,
    /// This player's id in the LAN game.
    pub me: Option<Id>,
    /// The game's saved game (or scenario) as this player holds it: its name and bytes (shared by the host, fetched
    /// by the others before the launch).
    pub file: Option<(String, FileData)>,
}

/// The game's launch code for a LAN game (`lobby_launch.rs`).
pub trait DirectLauncher: Send {
    /// Starts the game session for `launch` (on the UI thread; it must not block).
    fn begin(&mut self, launch: DirectLaunch);
}

fn launcher() -> MutexGuard<'static, Option<Box<dyn DirectLauncher>>> {
    static LAUNCHER: Mutex<Option<Box<dyn DirectLauncher>>> = Mutex::new(None);
    LAUNCHER.lock().unwrap_or_else(|e| e.into_inner())
}

/// Installs the game's launch code for direct launches (replacing any before it).
pub fn install(launcher_impl: Box<dyn DirectLauncher>) {
    *launcher() = Some(launcher_impl);
}

/// Why a launch was not handed off.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum NotHanded {
    /// The launch is the relay's (an Internet launch), not direct.
    NotDirect,
    /// No launch code is installed.
    NoLauncher,
}

/// The direct launch of `launch`, or `None` for a relayed one.
pub fn direct_launch(
    launch: Launch,
    staging: Option<&Staging>,
    me: Option<&Id>,
    file: Option<&(String, FileData)>,
) -> Option<DirectLaunch> {
    let direct = launch.direct()?.clone();
    Some(DirectLaunch {
        host: direct.host,
        game_port: direct.game_port,
        transfer_port: direct.transfer_port,
        launch,
        staging: staging.cloned(),
        me: me.cloned(),
        file: file.cloned(),
    })
}

/// Hands a launch from the LAN lobby to the installed [`DirectLauncher`].
pub fn hand_off(
    launch: Launch,
    staging: Option<&Staging>,
    me: Option<&Id>,
    file: Option<&(String, FileData)>,
) -> Result<(), NotHanded> {
    let direct = direct_launch(launch, staging, me, file).ok_or(NotHanded::NotDirect)?;
    let mut guard = launcher();
    let Some(launcher) = guard.as_mut() else {
        eprintln!(
            "lan: the game {} launched (direct to {}:{}), but no LAN launch is installed",
            direct.launch.game_id, direct.host, direct.game_port
        );
        return Err(NotHanded::NoLauncher);
    };
    launcher.begin(direct);
    Ok(())
}

#[cfg(test)]
mod tests {
    use std::sync::{Arc, Mutex};

    use super::*;

    struct Recorder(Arc<Mutex<Vec<DirectLaunch>>>);

    impl DirectLauncher for Recorder {
        fn begin(&mut self, launch: DirectLaunch) {
            self.0.lock().unwrap().push(launch);
        }
    }

    fn launch(value: serde_json::Value) -> Launch {
        serde_json::from_value(value).unwrap()
    }

    #[test]
    fn the_hook_receives_the_direct_route_and_relayed_launches_are_not_its() {
        let direct = launch(serde_json::json!({"gameId": "game0001", "peer": 1,
            "direct": {"host": "192.168.1.20", "gamePort": 33334, "transferPort": 33335}}));
        let relayed = launch(serde_json::json!({"gameId": "game0001", "peer": 1, "ticket": "t",
            "relay": "wss://lobby.example.org/v1/games/game0001/relay"}));
        let me: Id = "user0001".parse().unwrap();

        // the one test that installs a launcher (the hook is global)
        assert_eq!(hand_off(relayed.clone(), None, Some(&me), None), Err(NotHanded::NotDirect));
        let seen = Arc::new(Mutex::new(Vec::new()));
        install(Box::new(Recorder(seen.clone())));
        assert_eq!(hand_off(relayed, None, Some(&me), None), Err(NotHanded::NotDirect));
        let file = ("Friday.ees".to_owned(), FileData::new(vec![1u8, 2, 3]));
        assert_eq!(hand_off(direct.clone(), None, Some(&me), Some(&file)), Ok(()));
        let seen = seen.lock().unwrap();
        assert_eq!(seen.len(), 1);
        let got = &seen[0];
        assert_eq!((got.host.to_string().as_str(), got.game_port, got.transfer_port), ("192.168.1.20", 33334, 33335));
        assert_eq!((got.launch.peer, got.me.as_ref()), (1, Some(&me)));
        assert_eq!(got.launch, direct);
        assert_eq!(got.file.as_ref(), Some(&file), "the saved game travels with the launch");
    }
}
