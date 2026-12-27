//! `ee_net::lobby::LobbyService`'s LAN mode on loopback (docs/progress/lan-on-lobby-protocol-plan.md L4): a host
//! service starts a pocket lobby and announces it, a discovery browser finds it, a second service joins it (found
//! or typed), staging changes and chat reach both, a launch is direct, and leaving or dissolving ends the LAN
//! sessions. Discovery unicasts between two loopback ports instead of broadcasting.

use std::io::{Read, Write};
use std::net::{Ipv4Addr, Shutdown, SocketAddr, TcpListener, TcpStream, UdpSocket};
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::Arc;
use std::time::{Duration, Instant};

use ee_lobby_api::event::RemovalReason;
use ee_lobby_api::{GameSettings, Identity, ProblemCode};
use ee_net::lobby::discovery::{Browser, DiscoveryConfig, Pings};
use ee_net::lobby::lan::{found_lobby_url, lobby_url};
use ee_net::lobby::pocket::PocketLimits;
use ee_net::lobby::{
    ActionKind, ChatEntry, Connection, LanHost, LanJoinRequest, LanSetup, LobbyAction, LobbyNotice, LobbyProblem,
    LobbyService, Secret,
};
use ee_net::runtime::NetRuntime;

const VERSION: &str = "0.1.0-test";
const LOOPBACK: Ipv4Addr = Ipv4Addr::LOCALHOST;
const GAME_PORTS: (u16, u16) = (40334, 40335);

fn identity() -> Identity {
    Identity { build: "test-build".into(), data: "test-data".into(), mods: None }
}

/// Two free loopback UDP ports (taken, then released).
fn free_ports() -> (u16, u16) {
    let a = UdpSocket::bind((LOOPBACK, 0)).unwrap();
    let b = UdpSocket::bind((LOOPBACK, 0)).unwrap();
    (a.local_addr().unwrap().port(), b.local_addr().unwrap().port())
}

fn discovery(listen: u16, to: u16) -> DiscoveryConfig {
    DiscoveryConfig {
        listen: SocketAddr::new(LOOPBACK.into(), listen),
        destination: SocketAddr::new(LOOPBACK.into(), to),
        repeat: Duration::from_secs(30),
        expiry: Duration::from_secs(30),
    }
}

/// A LAN setup on loopback: the pocket lobby on a free port, announced to `announce` (if any).
fn setup(announce: Option<DiscoveryConfig>) -> LanSetup {
    LanSetup {
        lobby_bind: SocketAddr::new(LOOPBACK.into(), 0),
        discovery: announce,
        game_ports: GAME_PORTS,
        limits: PocketLimits::default(),
    }
}

fn host_request(password: Option<&str>) -> LanHost {
    LanHost {
        game_name: "Max's LAN game".into(),
        password: password.map(Secret::from),
        name: "Max".into(),
        max_players: 4,
        identity: identity(),
        settings: GameSettings::default(),
    }
}

fn join_request(lobby: url::Url, name: &str, password: Option<&str>) -> LanJoinRequest {
    LanJoinRequest { lobby, name: name.into(), password: password.map(Secret::from), identity: identity() }
}

/// Polls `services` as the UI does until `done` holds (10 s at most). A refusal on the way fails the test.
fn wait(services: &mut [&mut LobbyService], what: &str, mut done: impl FnMut(&[&mut LobbyService]) -> bool) {
    let start = Instant::now();
    loop {
        for service in services.iter_mut() {
            service.poll();
            for notice in service.take_notices() {
                assert!(!matches!(notice, LobbyNotice::Refused { .. }), "{what}: {notice:?}");
            }
        }
        if done(services) {
            return;
        }
        assert!(start.elapsed() < Duration::from_secs(10), "no {what} within 10 s: {services:?}");
        std::thread::sleep(Duration::from_millis(10));
    }
}

/// Polls `service` until a notice `wanted` accepts arrives (10 s at most), keeping the others.
fn notice(service: &mut LobbyService, what: &str, mut wanted: impl FnMut(&LobbyNotice) -> bool) -> LobbyNotice {
    let start = Instant::now();
    loop {
        service.poll();
        if let Some(found) = service.take_notices().into_iter().find(|notice| wanted(notice)) {
            return found;
        }
        assert!(start.elapsed() < Duration::from_secs(10), "no {what} within 10 s: {service:?}");
        std::thread::sleep(Duration::from_millis(10));
    }
}

fn in_lan(service: &LobbyService) -> bool {
    matches!(service.state().connection, Connection::InLan { .. }) && service.state().staging.is_some()
}

fn players(service: &LobbyService) -> u8 {
    service.state().staging.as_ref().map_or(0, |staging| staging.game.players)
}

/// Says lines until `service` hears its own (its event stream is open).
fn until_live(service: &mut LobbyService) {
    let start = Instant::now();
    loop {
        service.act(LobbyAction::GameChat { text: "ping".into(), team_only: false });
        let sent = Instant::now();
        while sent.elapsed() < Duration::from_millis(200) {
            service.poll();
            if !service.state().chat.is_empty() {
                return;
            }
            std::thread::sleep(Duration::from_millis(10));
        }
        assert!(start.elapsed() < Duration::from_secs(10), "the event stream did not open: {service:?}");
    }
}

fn hosted(runtime: &NetRuntime, announce: Option<DiscoveryConfig>, password: Option<&str>) -> LobbyService {
    let mut host = LobbyService::lan(VERSION, &runtime.net_handle(), setup(announce));
    assert!(host.is_lan());
    assert_eq!(host.state().connection, Connection::SignedOut, "no game yet");
    host.act(LobbyAction::HostLan(host_request(password)));
    wait(&mut [&mut host], "the hosted game", |s| in_lan(s[0]));
    let member = host.state().connection.lan_member().unwrap().clone();
    assert_eq!(member.name, "Max");
    assert!(host.state().connection.account().is_none(), "a LAN session has no account");
    assert!(host.hosted_lobby().is_some());
    until_live(&mut host);
    host
}

/// A way to the lobby at `to` that lets no event stream through until `open` holds -> its address.
fn slow_streams(to: SocketAddr, open: Arc<AtomicBool>) -> SocketAddr {
    let listener = TcpListener::bind((LOOPBACK, 0)).unwrap();
    let address = listener.local_addr().unwrap();
    std::thread::spawn(move || {
        for client in listener.incoming().map_while(Result::ok) {
            let (mut client, mut server) = (client, TcpStream::connect(to).unwrap());
            let (mut answers, mut back) = (server.try_clone().unwrap(), client.try_clone().unwrap());
            std::thread::spawn(move || {
                let _ = std::io::copy(&mut answers, &mut back);
                let _ = back.shutdown(Shutdown::Both);
            });
            let open = open.clone();
            std::thread::spawn(move || {
                let mut request = [0; 16384];
                while let Some(size) = client.read(&mut request).ok().filter(|&size| size > 0) {
                    while request.starts_with(b"GET /v1/events") && !open.load(Ordering::Acquire) {
                        std::thread::sleep(Duration::from_millis(5));
                    }
                    if server.write_all(&request[..size]).is_err() {
                        break;
                    }
                }
                let _ = server.shutdown(Shutdown::Both);
            });
        }
    });
    address
}

/// A player's room is loaded before the event stream opens: who comes in between is in no event.
#[test]
fn a_change_before_the_stream_opens_is_seen() {
    let runtime = NetRuntime::new().unwrap();
    let mut host = hosted(&runtime, None, None);
    let lobby = host.hosted_lobby().unwrap();
    let open = Arc::new(AtomicBool::new(false));
    let slow = slow_streams(lobby, open.clone());

    let mut bob = LobbyService::lan(VERSION, &runtime.net_handle(), setup(None));
    bob.act(LobbyAction::JoinLan(join_request(found_lobby_url(slow), "Bob", None)));
    wait(&mut [&mut host, &mut bob], "Bob in the game", |s| in_lan(s[1]));
    let mut eve = LobbyService::lan(VERSION, &runtime.net_handle(), setup(None));
    eve.act(LobbyAction::JoinLan(join_request(found_lobby_url(lobby), "Eve", None)));
    wait(&mut [&mut host, &mut bob, &mut eve], "Eve at the host", |s| players(s[0]) == 3);
    assert_eq!(players(&bob), 2, "Bob hears nothing yet");

    open.store(true, Ordering::Release);
    wait(&mut [&mut host, &mut bob, &mut eve], "Eve at Bob", |s| players(s[1]) == 3);
}

#[test]
fn host_discover_join_change_chat_leave_and_dissolve() {
    let runtime = NetRuntime::new().unwrap();
    let (advertiser_port, browser_port) = free_ports();
    let mut host = hosted(&runtime, Some(discovery(advertiser_port, browser_port)), None);

    // the browser finds it, and the lobby answers pings
    let mut browser = Browser::start(&runtime.net_handle(), &discovery(browser_port, advertiser_port)).unwrap();
    let start = Instant::now();
    while browser.games().is_empty() {
        browser.poll();
        assert!(start.elapsed() < Duration::from_secs(10), "the game was not found");
        std::thread::sleep(Duration::from_millis(10));
    }
    let found = browser.games()[0].clone();
    assert_eq!(found.announce.game.name, "Max's LAN game");
    assert_eq!(Some(found.lobby), host.hosted_lobby());
    let mut pings = Pings::new(&runtime.net_handle());
    let start = Instant::now();
    while pings.millis(found.lobby).is_none() {
        pings.ping([found.lobby]);
        assert!(start.elapsed() < Duration::from_secs(10), "no ping answered");
        std::thread::sleep(Duration::from_millis(10));
    }

    // Bob joins the found game
    let mut bob = LobbyService::lan(VERSION, &runtime.net_handle(), setup(None));
    bob.act(LobbyAction::JoinLan(join_request(found_lobby_url(found.lobby), "Bob", None)));
    wait(&mut [&mut host, &mut bob], "Bob in the game", |s| in_lan(s[1]) && players(s[0]) == 2);
    assert_eq!(bob.state().connection.lan_member().unwrap().name, "Bob");
    until_live(&mut bob);

    // the host's settings reach Bob and the announcement
    let settings = GameSettings { map_type: Some(4), ..GameSettings::default() };
    host.act(LobbyAction::UpdateSettings(settings));
    wait(&mut [&mut host, &mut bob], "the settings at Bob", |s| {
        s[1].state().staging.as_ref().is_some_and(|staging| staging.settings.map_type == Some(4))
    });
    let start = Instant::now();
    while browser.games().first().is_none_or(|game| game.announce.options.map_type != Some(4)) {
        browser.poll();
        host.poll();
        assert!(start.elapsed() < Duration::from_secs(10), "the change was not announced: {:?}", browser.games());
        std::thread::sleep(Duration::from_millis(10));
    }
    assert_eq!(browser.games()[0].announce.game.players, 2);

    // chat both ways
    bob.act(LobbyAction::GameChat { text: "hello from Bob".into(), team_only: false });
    let said = |service: &LobbyService, text: &str| {
        service.state().chat.iter().any(|entry| matches!(entry, ChatEntry::Line { line, .. } if line.text == text))
    };
    wait(&mut [&mut host, &mut bob], "Bob's line at the host", |s| said(s[0], "hello from Bob"));

    // Bob leaves: his LAN session ends, the host's game goes on
    bob.act(LobbyAction::LeaveGame);
    wait(&mut [&mut host, &mut bob], "Bob gone", |s| {
        s[1].state().connection == Connection::SignedOut && s[1].state().staging.is_none() && players(s[0]) == 1
    });

    // the host dissolves: its session ends and the game is withdrawn
    host.act(LobbyAction::Dissolve);
    wait(&mut [&mut host], "the host out", |s| s[0].state().connection == Connection::SignedOut);
    assert!(host.hosted_lobby().is_none());
    let start = Instant::now();
    while !browser.games().is_empty() {
        browser.poll();
        assert!(start.elapsed() < Duration::from_secs(10), "the game was not withdrawn");
        std::thread::sleep(Duration::from_millis(10));
    }
}

#[test]
fn a_player_who_left_a_game_joins_it_again() {
    let runtime = NetRuntime::new().unwrap();
    let mut host = hosted(&runtime, None, None);
    let lobby = lobby_url(&host.hosted_lobby().unwrap().to_string()).unwrap();
    let mut bob = LobbyService::lan(VERSION, &runtime.net_handle(), setup(None));
    for _ in 0..2 {
        bob.act(LobbyAction::JoinLan(join_request(lobby.clone(), "Bob", None)));
        wait(&mut [&mut host, &mut bob], "Bob in the game", |s| in_lan(s[1]) && players(s[0]) == 2);
        assert_eq!(players(&bob), 2, "Bob sees the room");
        bob.act(LobbyAction::LeaveGame);
        wait(&mut [&mut host, &mut bob], "Bob gone", |s| {
            s[1].state().connection == Connection::SignedOut && s[1].state().staging.is_none() && players(s[0]) == 1
        });
    }
}

#[test]
fn a_typed_address_with_a_password_and_the_hosts_leave() {
    let runtime = NetRuntime::new().unwrap();
    let mut host = hosted(&runtime, None, Some("secret"));
    let address = host.hosted_lobby().unwrap().to_string();
    let lobby = lobby_url(&address).unwrap();

    // a wrong password is refused and leaves the joiner out
    let mut bob = LobbyService::lan(VERSION, &runtime.net_handle(), setup(None));
    bob.act(LobbyAction::JoinLan(join_request(lobby.clone(), "Bob", Some("wrong"))));
    let refused = notice(&mut bob, "the refusal", |n| matches!(n, LobbyNotice::Refused { .. }));
    match refused {
        LobbyNotice::Refused { action: ActionKind::JoinLan, problem: LobbyProblem::Refused { code, .. } } => {
            assert_eq!(code, ProblemCode::WrongPassword)
        }
        other => panic!("{other:?}"),
    }
    assert_eq!(bob.state().connection, Connection::SignedOut);

    bob.act(LobbyAction::JoinLan(join_request(lobby, "Bob", Some("secret"))));
    wait(&mut [&mut host, &mut bob], "Bob in the game", |s| in_lan(s[1]) && players(s[0]) == 2);
    until_live(&mut bob);

    // the host leaves: Bob is out
    host.act(LobbyAction::LeaveGame);
    let removed = notice(&mut bob, "Bob's removal", |n| matches!(n, LobbyNotice::RemovedFromGame { .. }));
    assert!(matches!(
        removed,
        LobbyNotice::RemovedFromGame { reason: RemovalReason::Dissolved | RemovalReason::HostLeft, .. }
    ));
    wait(&mut [&mut host, &mut bob], "both out", |s| {
        s.iter().all(|service| service.state().connection == Connection::SignedOut && service.state().staging.is_none())
    });
}

#[test]
fn the_launch_is_direct() {
    let runtime = NetRuntime::new().unwrap();
    let mut host = hosted(&runtime, None, None);
    let lobby = found_lobby_url(host.hosted_lobby().unwrap());
    let mut bob = LobbyService::lan(VERSION, &runtime.net_handle(), setup(None));
    bob.act(LobbyAction::JoinLan(join_request(lobby, "Bob", None)));
    wait(&mut [&mut host, &mut bob], "Bob in the game", |s| in_lan(s[1]) && players(s[0]) == 2);
    until_live(&mut bob);

    bob.act(LobbyAction::SetReady(true));
    wait(&mut [&mut host, &mut bob], "Bob ready", |s| {
        s[0].state().staging.as_ref().is_some_and(|staging| staging.slots.get(1).is_some_and(|slot| slot.ready))
    });
    host.act(LobbyAction::Launch);
    let mut launches = [None, None];
    let start = Instant::now();
    while launches.iter().any(Option::is_none) {
        for (service, launch) in [&mut host, &mut bob].into_iter().zip(&mut launches) {
            service.poll();
            if launch.is_none() {
                *launch = service.take_launch();
            }
        }
        assert!(start.elapsed() < Duration::from_secs(10), "no launch: {launches:?}");
        std::thread::sleep(Duration::from_millis(10));
    }
    for (launch, peer) in launches.into_iter().zip([0, 1]) {
        let launch = launch.unwrap();
        assert_eq!(launch.peer, peer);
        let direct = launch.direct().expect("a LAN launch is direct");
        assert_eq!(
            (direct.host.to_string().as_str(), direct.game_port, direct.transfer_port),
            ("127.0.0.1", 40334, 40335)
        );
    }
}

#[test]
fn each_mode_refuses_the_others_actions() {
    let runtime = NetRuntime::new().unwrap();
    let mut lan = LobbyService::lan(VERSION, &runtime.net_handle(), setup(None));
    lan.act(LobbyAction::SignIn { name: "Max".into(), password: Secret::from("pw"), remember: false });
    lan.act(LobbyAction::LeaveGame);
    let notices = lan.take_notices();
    assert!(
        matches!(notices[0], LobbyNotice::Refused { action: ActionKind::SignIn, problem: LobbyProblem::NotConfigured }),
        "{notices:?}"
    );
    assert!(matches!(notices[1], LobbyNotice::Refused { problem: LobbyProblem::NotInGame, .. }), "{notices:?}");

    let mut internet = LobbyService::disabled();
    assert!(!internet.is_lan());
    internet.act(LobbyAction::HostLan(host_request(None)));
    assert!(matches!(
        internet.take_notices()[..],
        [LobbyNotice::Refused { action: ActionKind::HostLan, problem: LobbyProblem::NotConfigured }]
    ));

    // a taken port is the host action's refusal
    let taken = std::net::TcpListener::bind((LOOPBACK, 0)).unwrap();
    let mut busy = LanSetup { lobby_bind: taken.local_addr().unwrap(), ..setup(None) };
    busy.discovery = None;
    let mut host = LobbyService::lan(VERSION, &runtime.net_handle(), busy);
    host.act(LobbyAction::HostLan(host_request(None)));
    assert!(matches!(
        host.take_notices()[..],
        [LobbyNotice::Refused { action: ActionKind::HostLan, problem: LobbyProblem::Network(_) }]
    ));
    assert_eq!(host.state().connection, Connection::SignedOut);
}
