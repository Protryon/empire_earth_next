//! The service's model onto the screens' and back.

use super::*;
use crate::iced_ui::lobby_screens::backend::HostGame;
use ee_lobby_api::event::RemovalReason;
use ee_lobby_api::{Account, Room, ServerInfo, Staging};
use serde_json::{json, Value};

fn id(text: &str) -> Id {
    text.parse().unwrap()
}

fn from<T: serde::de::DeserializeOwned>(value: Value) -> T {
    serde_json::from_value(value).unwrap()
}

fn user(id: &str, name: &str) -> Value {
    json!({"id": id, "name": name, "presence": "in_room"})
}

fn account() -> Account {
    from(json!({"id": "user_mine", "name": "Me", "email": "me@example.org", "emailVerified": false,
                "created": "2026-12-16T10:00:00Z"}))
}

fn info() -> ServerInfo {
    from(json!({"name": "Test", "apiVersion": "1", "minClientVersion": "0.1.0", "passwordResetByEmail": true}))
}

fn room(id: &str, official: bool) -> Room {
    from(json!({"id": id, "name": "Lobby", "members": 1, "passwordProtected": false, "official": official}))
}

fn line(text: &str, scope: &str) -> ChatLine {
    from(json!({"from": user("user_000a", "A"), "text": text, "at": "2026-12-16T10:00:00Z", "scope": scope}))
}

fn staging(game: &str) -> Staging {
    from(json!({"game": {"id": game, "name": "Game", "host": user("user_000h", "Host"), "players": 1,
                         "maxPlayers": 4, "status": "open", "passwordProtected": false},
                "slots": [{"index": 0, "kind": "human", "user": user("user_000h", "Host"), "team": 1,
                           "ready": false, "hasFiles": true}],
                "settings": {}, "revision": 1}))
}

fn signed_in() -> service::LobbyState {
    let mut state = service::LobbyState::new(service::Connection::SignedIn { account: account() });
    state.server = Some(info());
    state
}

#[test]
fn connections() {
    let local = Local::default();
    let mut state = service::LobbyState::new(service::Connection::Disabled);
    assert_eq!(map_connection(&state, &local), Connection::NoServer);
    state.connection = service::Connection::SignedOut;
    assert_eq!(map_connection(&state, &local), Connection::Connecting, "no server info yet");
    let unreachable = Local { unreachable: true, ..Local::default() };
    assert_eq!(map_connection(&state, &unreachable), Connection::Unreachable);
    state.server = Some(info());
    assert_eq!(map_connection(&state, &local), Connection::SignedOut);
    state.connection = service::Connection::SigningIn;
    assert_eq!(map_connection(&state, &local), Connection::SigningIn);
    state.connection = service::Connection::Reconnecting { account: account() };
    assert_eq!(map_connection(&state, &local), Connection::SignedIn);
    state.connection = service::Connection::Failed(LobbyProblem::Network("down".into()));
    assert_eq!(map_connection(&state, &local), Connection::Unreachable);
    state.connection = service::Connection::Failed(LobbyProblem::Server("garbled".into()));
    assert_eq!(map_connection(&state, &local), Connection::SignedOut);
}

#[test]
fn the_state_with_chat_split_by_place() {
    let mut state = signed_in();
    state.room =
        Some(service::CurrentRoom { room: room("room_0001", true), members: vec![from(user("user_000b", "B"))] });
    state.staging = Some(staging("game_0001"));
    let lines = [
        (service::ChatPlace::Room(id("room_0001")), line("hi", "room")),
        (service::ChatPlace::Room(id("room_0002")), line("elsewhere", "room")),
        (service::ChatPlace::Game(id("game_0001")), line("gl", "game")),
        (service::ChatPlace::Game(id("game_0002")), line("old game", "game")),
        (service::ChatPlace::Whisper, line("psst", "whisper")),
        (service::ChatPlace::WhisperTo(id("user_000b")), line("back", "whisper")),
    ];
    for (place, line) in lines {
        state.chat.push_back(service::ChatEntry::Line { place, line });
    }
    state.chat.push_back(service::ChatEntry::Announcement("restart".into()));
    let local = Local {
        identity: Some(Identity { build: "abc".into(), data: "0000beef".into(), mods: None }),
        ignored: vec![id("user_000c")],
        ..Local::default()
    };
    let mapped = map_state(&state, &local);
    assert_eq!(mapped.connection, Connection::SignedIn);
    assert_eq!(mapped.account.as_ref().map(|a| a.name.as_str()), Some("Me"));
    assert_eq!(mapped.remembered.as_deref(), Some("Me"));
    assert!(mapped.server.as_ref().unwrap().email_reset);
    let texts: Vec<_> = mapped.chat.iter().map(|c| c.line.text.as_str()).collect();
    assert_eq!(texts, ["hi", "psst", "back", "restart"]);
    assert_eq!(mapped.chat[2].to.as_ref().map(|u| u.name.as_str()), Some("B"), "the receiver by a known name");
    assert_eq!(mapped.chat[3].line.scope, ChatScope::Announcement);
    let staged: Vec<_> = mapped.staging_chat.iter().map(|c| c.line.text.as_str()).collect();
    assert_eq!(staged, ["gl"]);
    assert_eq!(mapped.ignored, [id("user_000c")]);
    assert_eq!(mapped.identity, local.identity);
    assert_eq!(mapped.room.as_ref().unwrap().members.len(), 1);

    // signed out: the last name stays for the login form
    let out = service::LobbyState::new(service::Connection::SignedOut);
    let local = Local { remembered: Some("Me".into()), ..Local::default() };
    assert_eq!(map_state(&out, &local).remembered.as_deref(), Some("Me"));
}

#[test]
fn actions() {
    let mut state = signed_in();
    state.room = Some(service::CurrentRoom { room: room("room_0001", true), members: Vec::new() });
    let identity = Identity { build: "abc".into(), data: "0000beef".into(), mods: None };
    let local = Local { identity: Some(identity.clone()), ..Local::default() };
    let map = |action| map_action(action, &state, &local).unwrap();

    let host = map(LobbyAction::HostGame(HostGame { name: "G".into(), password: None, max_players: 4, skill: None }));
    match host {
        service::LobbyAction::Host(game) => {
            assert_eq!(game.room_id, Some(id("room_0001")));
            assert_eq!(game.identity, identity);
            assert_eq!(game.max_players, 4);
        }
        other => panic!("{other:?}"),
    }
    match map(LobbyAction::JoinGame { game: id("game_0001"), password: Some("pw".into()) }) {
        service::LobbyAction::Join { game, request } => {
            assert_eq!(game, id("game_0001"));
            assert_eq!(request.password.as_deref(), Some("pw"));
            assert_eq!(request.identity, identity);
        }
        other => panic!("{other:?}"),
    }
    match map(LobbyAction::SignIn { name: "Me".into(), password: "secret".into(), remember: true }) {
        service::LobbyAction::SignIn { name, password, remember } => {
            assert_eq!((name.as_str(), password.expose(), remember), ("Me", "secret", true));
        }
        other => panic!("{other:?}"),
    }
    assert_eq!(map(LobbyAction::RefreshRooms), service::LobbyAction::Refresh);
    assert_eq!(map(LobbyAction::RefreshGames), service::LobbyAction::ListGames(GameListQuery::default()));
    assert_eq!(
        map(LobbyAction::Friend { user: id("user_000b"), add: false }),
        service::LobbyAction::RemoveFriend(id("user_000b"))
    );
    assert_eq!(
        map(LobbyAction::Ignore { user: id("user_000b"), ignored: true }),
        service::LobbyAction::Ignore(id("user_000b"))
    );
    assert_eq!(
        map(LobbyAction::StagingChat { text: "x".into(), team_only: true }),
        service::LobbyAction::GameChat { text: "x".into(), team_only: true }
    );
    assert_eq!(map(LobbyAction::Launch), service::LobbyAction::Launch);
    // a retry reloads the server info, or resumes after a failed resume
    assert_eq!(map(LobbyAction::Retry), service::LobbyAction::LoadServerInfo);
    state.connection = service::Connection::Failed(LobbyProblem::Network("down".into()));
    assert_eq!(map_action(LobbyAction::Retry, &state, &local), Some(service::LobbyAction::Resume));
}

#[test]
fn notices() {
    let refused = |action, problem| map_notice(service::LobbyNotice::Refused { action, problem });
    assert_eq!(
        refused(ActionKind::SignIn, LobbyProblem::Refused { code: ProblemCode::BadCredentials, detail: None }),
        Some(LobbyNotice::Problem { code: ProblemCode::BadCredentials, detail: None })
    );
    assert_eq!(refused(ActionKind::ServerInfo, LobbyProblem::Network("down".into())), None);
    assert!(matches!(
        refused(ActionKind::Chat, LobbyProblem::Network("down".into())),
        Some(LobbyNotice::Problem { code: ProblemCode::Invalid, detail: Some(_) })
    ));
    // a share's refusals keep what they are about
    use super::super::backend::ShareRefusal;
    use ee_net::lobby::seats::SeatError;
    assert_eq!(
        refused(ActionKind::ShareFile, LobbyProblem::Seats(SeatError::TooMany(1))),
        Some(LobbyNotice::ShareRefused(ShareRefusal::Seats(SeatError::TooMany(1))))
    );
    assert_eq!(
        refused(ActionKind::ShareFile, LobbyProblem::SeatsChanged),
        Some(LobbyNotice::ShareRefused(ShareRefusal::RoomChanged))
    );
    assert_eq!(
        refused(ActionKind::ShareFile, LobbyProblem::Refused { code: ProblemCode::TooLarge, detail: None }),
        Some(LobbyNotice::ShareRefused(ShareRefusal::Problem { code: ProblemCode::TooLarge, detail: None }))
    );
    assert_eq!(refused(ActionKind::ShareFile, LobbyProblem::NotConfigured), None);
    let removed = |reason| map_notice(service::LobbyNotice::RemovedFromGame { game: id("game_0001"), reason });
    assert_eq!(removed(RemovalReason::Banned), Some(LobbyNotice::RemovedFromGame { banned: true }));
    assert_eq!(removed(RemovalReason::Kicked), Some(LobbyNotice::RemovedFromGame { banned: false }));
    assert_eq!(removed(RemovalReason::Dissolved), None);
}

#[test]
fn a_disabled_service_shows_no_server_and_keeps_the_ignore_list() {
    let mut backend = ServiceBackend::new(LobbyService::disabled(), None);
    assert_eq!(backend.state().connection, Connection::NoServer);
    backend.send(LobbyAction::Ignore { user: id("user_000c"), ignored: true });
    assert_eq!(backend.state().ignored, [id("user_000c")]);
    backend.send(LobbyAction::Ignore { user: id("user_000c"), ignored: false });
    assert!(backend.state().ignored.is_empty());
    // the refusals of a disabled service are not message boxes on top of "no server"
    assert!(backend.poll().is_empty());
}
