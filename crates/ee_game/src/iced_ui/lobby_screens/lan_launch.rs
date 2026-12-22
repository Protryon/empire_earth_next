//! The LAN lobby's launch hand-off (docs/progress/lan-on-lobby-protocol-plan.md L4/L5): when the LAN game's lobby
//! service delivers a launch with a direct route ([`ee_lobby_api::LaunchRoute::Direct`]: the host's address and
//! game ports), the LAN lobby hands it as a [`DirectLaunch`] to the game's launch code (`lobby_launch.rs`: the one
//! launch of both routes, its session from `lobby/launch.rs` over the direct sockets instead of the relay).

use std::net::IpAddr;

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

#[cfg(test)]
mod tests {
    use super::*;

    fn launch(value: serde_json::Value) -> Launch {
        serde_json::from_value(value).unwrap()
    }

    #[test]
    fn a_direct_launch_keeps_its_route_and_file_and_a_relayed_one_is_none() {
        let direct = launch(serde_json::json!({"gameId": "game0001", "peer": 1,
            "direct": {"host": "192.168.1.20", "gamePort": 33334, "transferPort": 33335}}));
        let relayed = launch(serde_json::json!({"gameId": "game0001", "peer": 1, "ticket": "t",
            "relay": "wss://lobby.example.org/v1/games/game0001/relay"}));
        let me: Id = "user0001".parse().unwrap();

        assert_eq!(direct_launch(relayed, None, Some(&me), None), None);
        let file = ("Friday.ees".to_owned(), FileData::new(vec![1u8, 2, 3]));
        let got = direct_launch(direct.clone(), None, Some(&me), Some(&file)).expect("a direct route");
        assert_eq!((got.host.to_string().as_str(), got.game_port, got.transfer_port), ("192.168.1.20", 33334, 33335));
        assert_eq!((got.launch.peer, got.me.as_ref()), (1, Some(&me)));
        assert_eq!(got.launch, direct);
        assert_eq!(got.file.as_ref(), Some(&file), "the saved game travels with the launch");
    }
}
