//! Protocol compatibility, through the real desktop client. Run against local
//! Wrangler with cargo test -p ee_lobby_edge --test desktop -- --ignored.
#![cfg(not(target_arch = "wasm32"))]

use std::time::{Duration, SystemTime, UNIX_EPOCH};

use ee_lobby_api::{
    CreateAccount, CreateGame, Event, GameChatText, GameSettings, Identity, JoinGame, Launch, LobbySettings,
    ProblemCode, SlotPatch,
};
use ee_lobby_client::client::{EventItem, EventStream, LobbyClient};
use ee_lobby_client::relay::{RelayConnection, RelayEvent, RelayOptions, StreamChannel};

type Result<T> = std::result::Result<T, Box<dyn std::error::Error>>;

fn client() -> LobbyClient {
    let server = Some("http://127.0.0.1:8795/".parse().unwrap());
    LobbyClient::new(&LobbySettings { server, ca_file: None }, "0.1.0").unwrap()
}

async fn until(events: &mut EventStream, accept: impl Fn(&Event) -> bool) -> Event {
    loop {
        match events.next().await {
            Some(EventItem::Event { event, .. }) if accept(&event) => return event,
            Some(EventItem::Event { .. }) => {}
            other => panic!("unexpected stream state: {other:?}"),
        }
    }
}

async fn launched(events: &mut EventStream) -> Launch {
    match until(events, |e| matches!(e, Event::Launch(_))).await {
        Event::Launch(event) => event.launch,
        _ => unreachable!(),
    }
}

async fn protocol(a: &LobbyClient, b: &LobbyClient) -> Result<()> {
    let (mut host, mut guest) = (a.events(), b.events());
    assert!(matches!(host.next().await, Some(EventItem::Opened)));
    assert!(matches!(guest.next().await, Some(EventItem::Opened)));
    let room = a.rooms().await?.into_iter().find(|room| room.official).unwrap().id;
    a.join_room(&room, None).await?;
    b.join_room(&room, None).await?;
    assert!(a.room_members(&room).await?.iter().any(|member| member.id == b.account().unwrap().id));
    a.send_room_message(&room, "before hosting").await?;
    until(&mut guest, |e| matches!(e, Event::Chat(c) if c.line.text == "before hosting")).await;

    let identity = Identity { build: "same".into(), data: "data".into(), mods: None };
    let game = a
        .host_game(&CreateGame {
            name: "Native client check".into(),
            max_players: 2,
            identity: identity.clone(),
            password: Some("room password".into()),
            room_id: Some(room),
            skill: None,
            settings: GameSettings::default(),
        })
        .await?
        .game
        .id;
    assert!(b.games(&Default::default()).await?.iter().any(|summary| summary.id == game));
    let join = JoinGame { identity, password: Some("room password".into()), observer: false };
    let wrong = JoinGame { password: None, ..join.clone() };
    assert_eq!(b.join_game(&game, &wrong).await.unwrap_err().code(), Some(ProblemCode::WrongPassword));
    b.join_game(&game, &join).await?;
    let stage = b.update_slot(&game, 1, &SlotPatch { team: Some(2), ..Default::default() }).await?;
    assert_eq!(stage.slots[1].team, 2);
    a.send_game_message(&game, &GameChatText { text: "first".into(), team_only: false }).await?;
    until(&mut guest, |e| matches!(e, Event::Chat(c) if c.line.text == "first")).await;
    assert_eq!(a.launch_game(&game).await.unwrap_err().code(), Some(ProblemCode::NotReady));
    b.set_ready(&game, true).await?;

    // A scenario crosses more than one SQLite chunk, a changed setting
    // clears ready, and only a complete download re-enables it.
    // Every parallel test needs its own hash for the post-game deletion check.
    let mut data = vec![42; 600_000];
    let prefix = game.as_str().as_bytes();
    data[..prefix.len()].copy_from_slice(prefix);
    let hash = a.upload_file(&game, data.clone()).await?;
    assert!(b.has_file(&hash).await?);
    let patch = GameSettings { file: Some(hash.clone()), file_name: Some("test.scn".into()), ..Default::default() };
    let stage = a.update_settings(&game, &patch).await?;
    assert!(!stage.slots[1].ready && !stage.slots[1].has_files);
    assert_eq!(b.set_ready(&game, true).await.unwrap_err().code(), Some(ProblemCode::FilesMissing));
    assert_eq!(b.download_file(&hash).await?, data);
    b.set_ready(&game, true).await?;
    assert!(a.staging(&game).await?.slots[1].ready);

    a.launch_game(&game).await?;
    let (first, second) = (launched(&mut host).await, launched(&mut guest).await);
    assert_eq!((first.peer, second.peer), (0, 1));
    let mut right = RelayConnection::open(&second, RelayOptions::default()).await?;
    let mut left = RelayConnection::open(&first, RelayOptions::default()).await?;
    assert!(RelayConnection::open(&first, RelayOptions::default()).await.is_err());
    assert_eq!(left.recv().await, Some(RelayEvent::PeerJoined(1)));
    assert_eq!(right.recv().await, Some(RelayEvent::PeerJoined(0)));
    right.send(StreamChannel::Game, 0, &[0xff, 0, 0x11]).await?;
    assert_eq!(
        left.recv().await,
        Some(RelayEvent::Data { channel: StreamChannel::Game, peer: 1, bytes: vec![0xff, 0, 0x11] })
    );
    // More than one maximum-length frame on the other channel.
    left.send(StreamChannel::Transfer, 1, &data).await?;
    let mut received = Vec::new();
    while received.len() < data.len() {
        match right.recv().await {
            Some(RelayEvent::Data { channel: StreamChannel::Transfer, peer: 0, bytes }) => received.extend(bytes),
            _ => panic!("transfer interrupted"),
        }
    }
    assert_eq!(received, data);
    left.sender().disconnect(1).await?;
    assert_eq!(left.recv().await, Some(RelayEvent::PeerLeft(1)));
    left.close().await;
    b.leave_game(&game).await?;
    a.dissolve_game(&game).await?;
    // A pending retry can reach the server after the host dissolved the game.
    b.leave_game(&game).await?;
    assert!(!a.has_file(&hash).await?);
    Ok(())
}

#[tokio::test]
#[ignore = "requires a local play Worker at 127.0.0.1:8795"]
async fn desktop_to_desktop() -> Result<()> {
    let a = client();
    let b = client();
    assert_eq!(a.server_info().await?.api_version, "1");
    let suffix = format!("{:x}", SystemTime::now().duration_since(UNIX_EPOCH)?.as_micros() as u32);
    let password = "only-a-local-test";
    for (client, prefix) in [(&a, "Blue"), (&b, "Red")] {
        let name = format!("{prefix}{suffix}");
        let account = client
            .create_account(&CreateAccount {
                name: name.clone(),
                email: format!("{name}@example.com"),
                password: password.into(),
                accept_terms_version: 0,
            })
            .await?;
        assert_eq!(account, client.me().await?);
        client.sign_out().await?;
        assert_eq!(client.sign_in(&name, password).await?, account);
        client.refresh().await?;
        assert_eq!(account, client.me().await?);
    }
    let result = tokio::time::timeout(Duration::from_secs(20), protocol(&a, &b)).await;
    b.delete_account(password).await?;
    a.delete_account(password).await?;
    result?
}

#[tokio::test]
#[ignore = "requires a local play Worker at 127.0.0.1:8795"]
async fn sixteen_clients_connect_and_exchange_game_frames() -> Result<()> {
    tokio::time::timeout(Duration::from_secs(180), async {
        let mut clients = Vec::<LobbyClient>::new();
        for _ in 0..16 {
            let player = client();
            match player.sign_in_guest("").await {
                // The normal per-address guest limit can span two minutes
                // when all sixteen clients run on the same machine.
                Err(e) if e.code() == Some(ProblemCode::RateLimited) => {
                    // Keep existing guests present during the cooldown. The
                    // local Worker expires disconnected players after 60s.
                    tokio::time::sleep(Duration::from_secs(31)).await;
                    for client in &clients {
                        client.rooms().await?;
                    }
                    tokio::time::sleep(Duration::from_secs(30)).await;
                    player.sign_in_guest("").await?;
                }
                result => {
                    result?;
                }
            }
            clients.push(player);
        }
        let host = &clients[0];
        let identity = Identity { build: "local".into(), data: "sixteen".into(), mods: None };
        let game = host
            .host_game(&CreateGame {
                name: "Full relay".into(),
                max_players: 16,
                password: None,
                room_id: None,
                skill: None,
                settings: GameSettings::default(),
                identity: identity.clone(),
            })
            .await?
            .game
            .id;
        let join = JoinGame { identity, password: None, observer: false };
        for player in &clients[1..] {
            player.join_game(&game, &join).await?;
            player.set_ready(&game, true).await?;
        }
        assert_eq!(host.staging(&game).await?.game.players, 16);
        // Start all event subscriptions together after any rate-limit wait.
        // No connection has to idle while the other guests sign in.
        let mut events = Vec::new();
        for player in &clients {
            let mut stream = player.events();
            assert!(matches!(stream.next().await, Some(EventItem::Opened)));
            events.push(stream);
        }
        host.launch_game(&game).await?;
        let mut hub = RelayConnection::open(&launched(&mut events[0]).await, RelayOptions::default()).await?;
        let mut peers = Vec::new();
        for (i, stream) in events[1..].iter_mut().enumerate() {
            let id = (i + 1) as u16;
            let launch = launched(stream).await;
            assert_eq!(launch.peer, id);
            let mut peer = RelayConnection::open(&launch, RelayOptions::default()).await?;
            assert_eq!(hub.recv().await, Some(RelayEvent::PeerJoined(id)));
            assert_eq!(peer.recv().await, Some(RelayEvent::PeerJoined(0)));
            peers.push(peer);
        }
        for (i, peer) in peers.iter_mut().enumerate() {
            let id = (i + 1) as u16;
            let bytes = vec![id as u8; 12];
            peer.send(StreamChannel::Game, 0, &bytes).await?;
            assert_eq!(
                hub.recv().await,
                Some(RelayEvent::Data { channel: StreamChannel::Game, peer: id, bytes: bytes.clone() })
            );
            hub.send(StreamChannel::Game, id, &bytes).await?;
            assert_eq!(peer.recv().await, Some(RelayEvent::Data { channel: StreamChannel::Game, peer: 0, bytes }));
        }
        host.dissolve_game(&game).await?;
        for player in clients {
            player.sign_out().await?;
        }
        Ok(())
    })
    .await?
}

#[tokio::test]
#[ignore = "needs the local play Worker"]
async fn temporary_players_use_the_same_desktop_client() -> Result<()> {
    let a = client();
    let b = client();
    assert!(a.server_info().await?.guest_login);
    let first = a.sign_in_guest("").await?;
    let second = b.sign_in_guest("").await?;
    assert_ne!(first.id, second.id);
    assert!(first.name.starts_with("~Guest") && second.name.starts_with("~Guest"));
    assert!(a.refresh_token().is_none() && b.refresh_token().is_none());
    let result = tokio::time::timeout(Duration::from_secs(20), protocol(&a, &b)).await;
    b.sign_out().await?;
    a.sign_out().await?;
    assert!(!a.is_signed_in() && !b.is_signed_in());
    result?
}
