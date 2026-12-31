//! The LAN mode's model onto the screens' and back, and two LAN backends on loopback: a hosted game joined, its
//! staging room on the Internet's staging screen, and a direct launch for the hook.

use std::net::{Ipv4Addr, SocketAddr};
use std::time::{Duration, Instant};

use ee_lobby_api::event::{RemovalReason, SessionEndReason};
use ee_lobby_api::{Id, ProblemCode};

use ee_net::lobby::lan::{found_lobby_url, PocketLimits};
use ee_net::lobby::{LanMember, LanSetup};
use ee_net::runtime::NetRuntime;

use super::*;
use crate::iced_ui::lobby_screens::backend::{Connection, HostGame};
use crate::iced_ui::lobby_screens::lan_launch;
use crate::iced_ui::lobby_screens::protocol::ProtocolLobby;
use crate::iced_ui::lobby_staging as ws;

fn id(text: &str) -> Id {
    text.parse().unwrap()
}

fn identity() -> Identity {
    Identity { build: "test-build".into(), data: "test-data".into(), mods: None }
}

fn member() -> LanMember {
    LanMember { id: id("lan_000b"), name: "Bob".into(), game_id: id("game_0001") }
}

#[test]
fn a_lan_session_is_the_screens_me_without_an_account() {
    let state = service::LobbyState::new(service::Connection::InLan { member: member() });
    let mapped = map_state(&state, &Local::default());
    assert_eq!(mapped.connection, Connection::SignedIn);
    assert!(mapped.account.is_none());
    assert_eq!(mapped.me(), Some(&id("lan_000b")));
    assert_eq!(mapped.my_name(), Some("Bob"));
}

#[test]
fn actions() {
    let state = service::LobbyState::new(service::Connection::InLan { member: member() });
    let local = Local { identity: Some(identity()), ..Local::default() };
    let map = |action| map_lan_action(action, &state, &local, "Max");

    let host = HostGame { name: "Friday".into(), password: Some(String::new()), max_players: 17, skill: None };
    match map(LobbyAction::HostGame(host)) {
        Some(service::LobbyAction::HostLan(host)) => {
            assert_eq!((host.game_name.as_str(), host.name.as_str()), ("Friday", "Max"));
            assert_eq!(host.password, None, "an empty password is none");
            assert_eq!(host.max_players, LAN_MAX_PLAYERS);
            assert_eq!(host.identity, identity());
        }
        other => panic!("{other:?}"),
    }
    assert_eq!(map(LobbyAction::SetReady(true)), Some(service::LobbyAction::SetReady(true)));
    assert_eq!(map(LobbyAction::Launch), Some(service::LobbyAction::Launch));
    assert_eq!(map(LobbyAction::LeaveGame), Some(service::LobbyAction::LeaveGame));
    assert_eq!(map(LobbyAction::SignOut), Some(service::LobbyAction::SignOut));
    for internet_only in [
        LobbyAction::JoinGame { game: id("game_0001"), password: None },
        LobbyAction::Whisper { to: id("lan_000c"), text: "psst".into() },
        LobbyAction::RefreshGames,
        LobbyAction::SignIn { name: "Max".into(), password: "pw".into(), remember: false },
    ] {
        assert_eq!(map(internet_only.clone()), None, "{internet_only:?}");
    }
}

#[test]
fn notices() {
    assert_eq!(map_lan_notice(service::LobbyNotice::SessionEnded(Some(SessionEndReason::ServerShutdown))), None);
    let removed = |reason| service::LobbyNotice::RemovedFromGame { game: id("game_0001"), reason };
    assert_eq!(map_lan_notice(removed(RemovalReason::Kicked)), Some(LobbyNotice::RemovedFromGame { banned: false }));
    assert_eq!(map_lan_notice(removed(RemovalReason::Dissolved)), None);
    let refused = service::LobbyNotice::Refused {
        action: ActionKind::JoinLan,
        problem: LobbyProblem::Refused { code: ProblemCode::WrongPassword, detail: None },
    };
    assert_eq!(map_lan_notice(refused), Some(LobbyNotice::Problem { code: ProblemCode::WrongPassword, detail: None }));
    let resync =
        service::LobbyNotice::Refused { action: ActionKind::Resync, problem: LobbyProblem::Network("x".into()) };
    assert_eq!(map_lan_notice(resync), None);
}

fn backend(runtime: &NetRuntime) -> LanBackend {
    let setup = LanSetup {
        lobby_bind: SocketAddr::new(Ipv4Addr::LOCALHOST.into(), 0),
        discovery: None,
        game_ports: (40334, 40335),
        limits: PocketLimits::default(),
    };
    let service = LobbyService::lan("0.1.0-test", &runtime.net_handle(), setup);
    LanBackend::new(service, Some(identity()))
}

/// Polls the lobbies until `done` holds (10 s at most); their launches are kept.
fn wait(
    lobbies: &mut [&mut ProtocolLobby<LanBackend>],
    launches: &mut Vec<ee_lobby_api::Launch>,
    what: &str,
    mut done: impl FnMut(&[&mut ProtocolLobby<LanBackend>], &[ee_lobby_api::Launch]) -> bool,
) {
    let start = Instant::now();
    loop {
        for lobby in lobbies.iter_mut() {
            launches.extend(lobby.poll());
            assert!(lobby.dialog().is_none(), "{what}: {:?}", lobby.dialog());
        }
        if done(lobbies, launches) {
            return;
        }
        assert!(start.elapsed() < Duration::from_secs(10), "no {what} within 10 s");
        std::thread::sleep(Duration::from_millis(10));
    }
}

fn snapshot(lobby: &mut ProtocolLobby<LanBackend>) -> Option<ws::Snapshot> {
    lobby.staging_snapshot(ws::Texts::default(), Vec::new(), Vec::new())
}

#[test]
fn a_hosted_lan_game_joined_on_the_staging_screen_and_launched_direct() {
    let runtime = NetRuntime::new().unwrap();
    let lookup = |_: &str, _: &str| None;
    let mut host = ProtocolLobby::new(backend(&runtime), lookup);
    let mut bob = ProtocolLobby::new(backend(&runtime), lookup);
    let mut launches = Vec::new();

    host.backend_mut().host(LanHostForm {
        game_name: "Friday".into(),
        max_players: 16,
        password: String::new(),
        player_name: "Max".into(),
    });
    assert!(host.backend().busy());
    wait(&mut [&mut host], &mut launches, "the hosted game", |l, _| l[0].in_staging());
    let lobby = host.backend().service().hosted_lobby().expect("a pocket lobby");

    bob.backend_mut().join(found_lobby_url(lobby), "Bob", "");
    wait(&mut [&mut host, &mut bob], &mut launches, "Bob in the game", |l, _| {
        l.iter().all(|lobby| lobby.state().staging.as_ref().is_some_and(|s| s.game.players == 2))
    });

    // the staging screen: each is its own local player, the host is the host
    let host_view = snapshot(&mut host).unwrap();
    let bob_view = snapshot(&mut bob).unwrap();
    assert!(host_view.is_host && !bob_view.is_host);
    assert_eq!((host_view.local_player_name.as_str(), bob_view.local_player_name.as_str()), ("Max", "Bob"));
    let local = |view: &ws::Snapshot| {
        view.slots.iter().find_map(|slot| match &slot.kind {
            ws::SlotKind::Human { name, is_local: true, .. } => Some(name.clone()),
            _ => None,
        })
    };
    assert_eq!((local(&host_view).as_deref(), local(&bob_view).as_deref()), (Some("Max"), Some("Bob")));

    // Bob readies, the host launches: both get the host's address for the hook
    bob.staging_action(ws::Action::SetReady(true));
    wait(&mut [&mut host, &mut bob], &mut launches, "Bob ready", |l, _| {
        l[0].state().staging.as_ref().is_some_and(|s| s.slots.get(1).is_some_and(|slot| slot.ready))
    });
    host.staging_action(ws::Action::LaunchGame);
    wait(&mut [&mut host, &mut bob], &mut launches, "the launches", |_, got| got.len() == 2);
    for launch in launches {
        let direct = lan_launch::direct_launch(launch, None, None, None).expect("a direct route");
        assert_eq!((direct.host.to_string().as_str(), direct.game_port), ("127.0.0.1", 40334));
    }
}

#[test]
fn a_protected_game_asks_for_its_password_and_a_saved_game_reaches_the_joiner() {
    let runtime = NetRuntime::new().unwrap();
    let lookup = |_: &str, _: &str| None;
    let mut host = ProtocolLobby::new(backend(&runtime), lookup);
    let mut bob = ProtocolLobby::new(backend(&runtime), lookup);
    let mut launches = Vec::new();
    host.backend_mut().host(LanHostForm {
        game_name: "Locked".into(),
        max_players: 8,
        password: "pw".into(),
        player_name: "Max".into(),
    });
    wait(&mut [&mut host], &mut launches, "the hosted game", |l, _| l[0].in_staging());
    let lobby = found_lobby_url(host.backend().service().hosted_lobby().expect("a pocket lobby"));

    // no password (a Direct Connect row cannot know): asked for, not a message
    bob.backend_mut().join(lobby.clone(), "Bob", "");
    let start = Instant::now();
    let asked = loop {
        bob.poll();
        assert!(bob.dialog().is_none(), "{:?}", bob.dialog());
        if let Some(asked) = bob.backend_mut().password_needed() {
            break asked;
        }
        assert!(start.elapsed() < Duration::from_secs(10), "no password asked for");
        std::thread::sleep(Duration::from_millis(10));
    };
    assert_eq!(asked, (lobby.clone(), "Bob".to_owned()));
    bob.backend_mut().join(asked.0, &asked.1, "pw");
    wait(&mut [&mut host, &mut bob], &mut launches, "Bob in the game", |l, _| l[1].in_staging());

    // shared at once: the host's view may not show Bob yet, but the service seats the room as the pocket lobby has
    // it (a plan from the stale view would make Bob's slot a reserved seat, refused)

    // the host's saved game: shared, named in the settings, its players seated, fetched by Bob
    use crate::lobby::game_files::{SavedPlayer, SavedSeat};
    let player = |kind, name: &str, team, color| SavedPlayer { kind, name: name.into(), team, color };
    let mut players = vec![
        player(SavedSeat::Human, "Bob", 2, 5),
        player(SavedSeat::Human, "Max", 1, 3),
        player(SavedSeat::Computer, "", 2, 0),
    ];
    players.resize(8, player(SavedSeat::Closed, "", 0, 0));
    let seats = crate::lobby::game_files::FileSeats::Saved(players);
    host.share_file(ee_lobby_api::GameMode::SavedGame, "Friday.ees", b"saved".to_vec(), Some(&seats));
    wait(&mut [&mut host, &mut bob], &mut launches, "the saved game at Bob", |l, _| {
        l[1].state().game_file.as_ref().is_some_and(|(name, data)| name == "Friday.ees" && data.bytes() == b"saved")
            // the seats are set one by one, the closed ones last
            && l[0].state().staging.as_ref().is_some_and(|s| {
                s.slots.iter().filter(|s| s.has_files).count() == 3
                    && s.slots.iter().skip(3).all(|s| s.kind == ee_lobby_api::SlotKind::Closed)
            })
    });
    let staging = host.state().staging.as_ref().unwrap();
    let seats: Vec<_> = staging.slots.iter().take(4).map(|s| (s.kind, s.team, s.color)).collect();
    use ee_lobby_api::SlotKind as K;
    assert_eq!(
        seats,
        [(K::Human, 1, Some(3)), (K::Human, 2, Some(5)), (K::Computer, 2, Some(0)), (K::Closed, 0, None)],
        "the seated players keep their slots with their saved teams and colours, the others fill the free ones"
    );
    let snapshot = bob.staging_snapshot(Default::default(), Vec::new(), Vec::new()).unwrap();
    assert!(snapshot.file_transfer.as_ref().is_some_and(|ft| ft.file_name == "Friday.ees" && ft.all_complete()));
    let settings = &host.state().staging.as_ref().unwrap().settings;
    assert_eq!(settings.mode, Some(ee_lobby_api::GameMode::SavedGame));
    let plan = crate::lobby::launch::options(settings);
    assert_eq!((plan.load_type, plan.file_name.as_deref()), (2, Some("Friday.ees")), "a saved game's launch");

    // a wrong password is still a message
    let mut eve = ProtocolLobby::new(backend(&runtime), lookup);
    eve.backend_mut().join(lobby, "Eve", "nope");
    let start = Instant::now();
    while eve.dialog().is_none() {
        eve.poll();
        assert!(start.elapsed() < Duration::from_secs(10), "no refusal");
        std::thread::sleep(Duration::from_millis(10));
    }
    assert!(eve.backend_mut().password_needed().is_none());
}
