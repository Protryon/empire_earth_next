//! `ee_net::lobby::discovery` on loopback: an advertiser and a browser on 127.0.0.1, each sending to the other's
//! port instead of broadcasting (broadcast is not dependable on CI machines).

use std::net::{Ipv4Addr, SocketAddr, UdpSocket};
use std::time::{Duration, Instant};

use ee_lobby_api::game::GameMode;
use ee_lobby_api::{GameStatus, GameSummary, Id, Presence, UserSummary};
use ee_net::lobby::discovery::{
    Advertiser, Announce, Browser, BrowserOptions, DiscoveryConfig, Message, DISCOVERY_PORT, EXPIRY, MAX_DATAGRAM,
    REPEAT,
};
use ee_net::runtime::NetRuntime;

const LOOPBACK: Ipv4Addr = Ipv4Addr::LOCALHOST;

fn announce(name: &str, lobby_port: u16) -> Announce {
    Announce {
        game: GameSummary {
            id: Id::try_from("lan-game-1".to_owned()).unwrap(),
            name: name.to_owned(),
            host: UserSummary {
                id: Id::try_from("lan-host-1".to_owned()).unwrap(),
                name: "Host".to_owned(),
                presence: Presence::InStaging,
                room_id: None,
                game_id: None,
            },
            players: 1,
            max_players: 8,
            status: GameStatus::Open,
            password_protected: false,
            skill: None,
            room_id: None,
            relay_rtt_ms: None,
            identity: None,
        },
        options: BrowserOptions { mode: Some(GameMode::RandomMap), map_type: Some(1), start_epoch: Some(4) },
        lobby_port,
    }
}

/// Two free loopback UDP ports (taken, then released).
fn free_ports() -> (u16, u16) {
    let a = UdpSocket::bind((LOOPBACK, 0)).unwrap();
    let b = UdpSocket::bind((LOOPBACK, 0)).unwrap();
    (a.local_addr().unwrap().port(), b.local_addr().unwrap().port())
}

/// A config listening on `listen` and sending to `to`, both on loopback.
fn config(listen: u16, to: u16, repeat: Duration, expiry: Duration) -> DiscoveryConfig {
    DiscoveryConfig {
        listen: SocketAddr::new(LOOPBACK.into(), listen),
        destination: SocketAddr::new(LOOPBACK.into(), to),
        repeat,
        expiry,
    }
}

/// Polls until `done` holds, as the UI thread would.
fn poll_until(browser: &mut Browser, what: &str, mut done: impl FnMut(&Browser) -> bool) {
    let deadline = Instant::now() + Duration::from_secs(10);
    loop {
        browser.poll();
        if done(browser) {
            return;
        }
        assert!(Instant::now() < deadline, "timed out waiting for {what}: {:?}", browser.games());
        std::thread::sleep(Duration::from_millis(10));
    }
}

#[test]
fn defaults_are_the_lan_ports() {
    let c = DiscoveryConfig::on_port(DISCOVERY_PORT);
    assert_eq!(c.listen, "0.0.0.0:8585".parse().unwrap());
    assert_eq!(c.destination, "255.255.255.255:8585".parse().unwrap());
    assert_eq!((c.repeat, c.expiry), (REPEAT, EXPIRY));
    assert_eq!(REPEAT, Duration::from_secs(30));
}

#[test]
fn announce_update_query_and_removal_on_loopback() {
    let rt = NetRuntime::new().unwrap();
    let net = rt.net_handle();
    let (host_port, browser_port) = free_ports();
    let long = Duration::from_secs(3600);

    // the advertiser first: its start announcement finds no one, so the browser hears the answer to its query
    let mut advertiser = Advertiser::start(&net, &config(host_port, browser_port, long, long), announce("one", 8888))
        .expect("advertiser");
    assert_eq!(advertiser.local_addr().port(), host_port);
    std::thread::sleep(Duration::from_millis(100));
    let mut browser = Browser::start(&net, &config(browser_port, host_port, long, long)).unwrap();
    poll_until(&mut browser, "the answer to the query", |b| b.games().len() == 1);
    let game = &browser.games()[0];
    assert_eq!(game.lobby, SocketAddr::new(LOOPBACK.into(), 8888));
    assert_eq!(game.announce, announce("one", 8888));
    assert_eq!(game.announce.open_slots(), 7);
    assert!(!browser.poll());

    // a change is announced at once
    let mut changed = announce("one", 8888);
    changed.game.players = 3;
    advertiser.update(changed.clone()).unwrap();
    poll_until(&mut browser, "the change", |b| b.games().first().map(|g| g.announce.game.players) == Some(3));

    // another game on the same port (a host and a browser on one machine) binds beside it
    drop(Browser::start(&net, &config(browser_port, host_port, long, long)).expect("a shared port"));

    // a larger announcement is refused and the old one stays
    let mut huge = changed.clone();
    huge.game.name = "x".repeat(MAX_DATAGRAM);
    assert!(advertiser.update(huge).is_err());

    // a stray datagram, another version and garbage are skipped
    let stray = UdpSocket::bind((LOOPBACK, 0)).unwrap();
    for bytes in [&b"EELD\x02\x01{}"[..], b"hello", &[0u8; 1500][..]] {
        stray.send_to(bytes, (LOOPBACK, browser_port)).unwrap();
    }
    stray.send_to(&Message::Removed { lobby_port: 9999 }.encode().unwrap(), (LOOPBACK, browser_port)).unwrap();
    std::thread::sleep(Duration::from_millis(100));
    browser.poll();
    assert_eq!(browser.games().len(), 1);
    assert_eq!(browser.games()[0].announce, changed);

    // stopping withdraws the game
    advertiser.stop();
    poll_until(&mut browser, "the removal", |b| b.games().is_empty());
}

#[test]
fn repeats_keep_a_game_and_silence_expires_it() {
    let rt = NetRuntime::new().unwrap();
    let net = rt.net_handle();
    let (host_port, browser_port) = free_ports();
    let repeat = Duration::from_millis(50);
    let expiry = Duration::from_millis(400);

    let mut browser = Browser::start(&net, &config(browser_port, host_port, repeat, expiry)).unwrap();
    let advertiser = Advertiser::start(&net, &config(host_port, browser_port, repeat, expiry), announce("two", 8890))
        .expect("advertiser");
    poll_until(&mut browser, "the announcement", |b| b.games().len() == 1);
    // well past the expiry, the repeats keep it
    std::thread::sleep(expiry * 2);
    assert!(!browser.poll() || browser.games().len() == 1);
    assert_eq!(browser.games().len(), 1);

    // an advertiser that vanishes without a word (its task gone, no Removed): the browser drops the game
    std::mem::forget(advertiser);
    drop(rt);
    let started = Instant::now();
    poll_until(&mut browser, "the expiry", |b| b.games().is_empty());
    assert!(started.elapsed() >= expiry / 2);
}

/// The game's own setup on one machine: a host and a browser both on 0.0.0.0 of one port, broadcasting. Ignored by
/// default (broadcast depends on the machine's network); `cargo test -p ee_net --test lan_discovery -- --ignored`.
#[test]
#[ignore = "needs a network interface that takes 255.255.255.255"]
fn host_and_browser_share_the_port_by_broadcast() {
    let rt = NetRuntime::new().unwrap();
    let net = rt.net_handle();
    let (port, _) = free_ports();
    let lan = DiscoveryConfig::on_port(port);
    let advertiser = Advertiser::start(&net, &lan, announce("three", 8891)).expect("advertiser");
    let mut browser = Browser::start(&net, &lan).expect("browser beside the advertiser");
    poll_until(&mut browser, "the broadcast announcement", |b| b.games().len() == 1);
    drop(advertiser);
    poll_until(&mut browser, "the broadcast removal", |b| b.games().is_empty());
}
