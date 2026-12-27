//! A shared file's seats against a pocket lobby (127.0.0.1, a free port): the plan from a room that changed since it
//! was read (a player joined) is refused, read again and planned once more (`ee_net::lobby::seats::seat_room`).

use ee_lobby_api::{Identity, JoinGame, SlotKind, Staging};
use ee_lobby_client::client::LobbyClient;
use ee_net::lobby::pocket::{PocketConfig, PocketLobby};
use ee_net::lobby::seats::{seat_room, FileSeats, SavedPlayer, SavedSeat, SeatError};
use ee_net::lobby::LobbyProblem;
use ee_net::runtime::NetRuntime;

const VERSION: &str = "0.1.0-test";

fn identity() -> Identity {
    Identity { build: "test-build".into(), data: "test-data".into(), mods: None }
}

/// A four-player pocket lobby hosted by Max, the host's client, and the room as the host first read it (Max alone);
/// then Bob joins (slot 1), so that read is stale.
async fn room_bob_joined(runtime: &NetRuntime) -> (PocketLobby, LobbyClient, Staging) {
    let config = PocketConfig {
        bind: "127.0.0.1:0".parse().unwrap(),
        game_name: "Max's LAN game".into(),
        host_name: "Max".into(),
        max_players: 4,
        identity: identity(),
        game_ports: (40334, 40335),
        ..PocketConfig::default()
    };
    let lobby = PocketLobby::start(config, runtime.handle()).expect("the pocket lobby starts");
    let host = LobbyClient::for_lan(lobby.url(), VERSION).unwrap();
    host.use_lan_session(&lobby.host_session());
    let stale = host.staging(lobby.game_id()).await.unwrap();
    let bob = LobbyClient::for_lan(lobby.url(), VERSION).unwrap();
    let session = bob.lan_join("Bob", None).await.unwrap();
    let join = JoinGame { password: None, identity: identity(), observer: false };
    bob.join_game(&session.game_id, &join).await.unwrap();
    (lobby, host, stale)
}

fn player(kind: SavedSeat, name: &str, team: u32, color: u32) -> SavedPlayer {
    SavedPlayer { kind, name: name.into(), team, color }
}

#[test]
fn a_saved_games_seats_are_planned_again_when_a_player_joined_meanwhile() {
    let runtime = NetRuntime::new().unwrap();
    runtime.handle().block_on(async {
        let (mut lobby, host, stale) = room_bob_joined(&runtime).await;
        let game = lobby.game_id().clone();
        assert!(stale.slots.iter().all(|slot| slot.user.as_ref().is_none_or(|user| user.name == "Max")));
        let mut players = vec![
            player(SavedSeat::Human, "Max", 1, 3),
            player(SavedSeat::Human, "Ann", 2, 4),
            player(SavedSeat::Human, "Bob", 2, 5),
        ];
        players.resize(8, player(SavedSeat::Closed, "", 0, 0));
        // from the stale room, slot 1 (Bob's now) would be Ann's reserved seat: refused, then planned from the room
        let seated = seat_room(&host, &game, &FileSeats::Saved(players), stale).await.expect("seated");
        let slots: Vec<_> = seated
            .slots
            .iter()
            .take(4)
            .map(|slot| (slot.kind, slot.user.as_ref().map(|user| user.name.clone()), slot.team, slot.color))
            .collect();
        assert_eq!(
            slots,
            [
                (SlotKind::Human, Some("Max".into()), 1, Some(3)),
                (SlotKind::Human, Some("Bob".into()), 2, Some(5)),
                (SlotKind::Reserved, None, 2, Some(4)),
                (SlotKind::Closed, None, 0, None),
            ]
        );
        assert_eq!(seated.slots[2].reserved_name.as_deref(), Some("Ann"));
        lobby.shutdown();
    });
}

#[test]
fn a_scenario_too_small_for_the_room_as_it_is_now_is_refused_by_its_count() {
    let runtime = NetRuntime::new().unwrap();
    runtime.handle().block_on(async {
        let (mut lobby, host, stale) = room_bob_joined(&runtime).await;
        let game = lobby.game_id().clone();
        // one player: fits the stale room (Max), not the room with Bob
        let refused = seat_room(&host, &game, &FileSeats::Scenario(1), stale).await;
        assert_eq!(refused.unwrap_err(), LobbyProblem::Seats(SeatError::TooMany(1)));
        lobby.shutdown();
    });
}
