//! Cloudflare bindings for the desktop lobby protocol. Deployment supplies
//! identity, time, random salts and tickets. The Rust rules produce each
//! mutation, response, event and its audience together.

/// Same Argon2id parameters as ee_lobby_server. The Worker supplies an
/// independent salt drawn by Web Crypto and stores the version with the hash.
#[cfg_attr(target_os = "unknown", wasm_bindgen::prelude::wasm_bindgen)]
pub fn derive_key(password: &str, salt: &[u8]) -> Vec<u8> {
    let mut out = vec![0; 32];
    if salt.len() != 16 || argon2::Argon2::default().hash_password_into(password.as_bytes(), salt, &mut out).is_err() {
        return Vec::new();
    }
    out
}

use ee_lobby_api::event::RemovalReason;
use ee_lobby_api::game::GameListQuery;
use ee_lobby_api::{
    ChatText, CreateAccount, CreateGame, CreateRoom, DeleteAccount, GameChatText, Id, JoinGame, JoinRoom, Launch,
    LaunchRoute, Problem, ProblemCode, Report, SetReady, Sha256, SignIn, SlotPatch, UpdateAccount, Validate,
};
use ee_lobby_rooms::{slot_index, Audience, Game, GamePlace, Games, Member, Outbox, RoomError, RoomResult};
use serde::{de::DeserializeOwned, Deserialize};
use serde_json::{json, Value};
use time::OffsetDateTime;
use url::Url;

fn parse<T: DeserializeOwned>(value: Value) -> RoomResult<T> {
    serde_json::from_value(value).map_err(|_| ProblemCode::Invalid.into())
}

fn checked<T: DeserializeOwned + Validate>(value: Value) -> RoomResult<T> {
    let body: T = parse(value)?;
    body.validate().map_err(|e| RoomError::with_detail(ProblemCode::Invalid, e.to_string()))?;
    Ok(body)
}

fn reply(result: RoomResult<Value>) -> String {
    match result {
        Ok(value) => value,
        Err(RoomError::Refused(problem)) => json!({"error":problem}),
        Err(RoomError::Internal(_)) => json!({"fault":true}),
    }
    .to_string()
}

fn validate(name: &str, body: Value) -> RoomResult<Value> {
    let body = match name {
        "CreateAccount" => json!(checked::<CreateAccount>(body)?),
        "UpdateAccount" => json!(checked::<UpdateAccount>(body)?),
        "DeleteAccount" => json!(parse::<DeleteAccount>(body)?),
        "SignIn" => json!(parse::<SignIn>(body)?),
        "CreateRoom" => json!(checked::<CreateRoom>(body)?),
        "JoinRoom" => json!(parse::<JoinRoom>(body)?),
        "ChatText" => json!(checked::<ChatText>(body)?),
        "Report" => json!(checked::<Report>(body)?),
        "UserQuery" => json!(checked::<ee_lobby_api::lobby::UserQuery>(body)?),
        "CreateGame" => json!(checked::<CreateGame>(body)?),
        "Problem" => json!(Problem::new(parse(body)?)),
        _ => return Err(ProblemCode::Invalid.into()),
    };
    Ok(json!({"body":body}))
}

/// Decode and validate requests before the Worker handles secrets or writes to storage.
#[cfg_attr(target_os = "unknown", wasm_bindgen::prelude::wasm_bindgen)]
pub fn decode(name: &str, raw: &str) -> String {
    reply(serde_json::from_str(raw).map_err(|_| ProblemCode::Invalid.into()).and_then(|value| validate(name, value)))
}

/// Only trusted storage and runtime inputs go here. Web requests supply only
/// the path, method, query and body. For a join, the Worker has already checked
/// the password against the salted hash. No password belongs in a snapshot.
#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
struct Call {
    member: Member,
    games: Vec<Game>,
    method: String,
    path: String,
    #[serde(default)]
    body: Value,
    #[serde(default)]
    query: Value,
    id: Option<Id>,
    now: i64,
    relay: Option<Url>,
    #[serde(default)]
    tickets: Vec<String>,
    #[serde(default)]
    file_stored: bool,
    #[serde(default)]
    password_ok: bool,
}

fn id(text: &str) -> RoomResult<Id> {
    text.parse().map_err(|_| ProblemCode::Invalid.into())
}

fn apply(call: Call, games: &mut Games, out: &mut Outbox) -> RoomResult<Value> {
    let caller = &call.member.id;
    let path: Vec<_> = call.path.split('/').collect();
    match (call.method.as_str(), path.as_slice()) {
        ("GET", ["games"]) => return Ok(json!(games.list(&checked::<GameListQuery>(call.query)?))),
        ("POST", ["games"]) => {
            let mut create = checked::<CreateGame>(call.body)?;
            create.password = create.password.filter(|p| !p.is_empty()).map(|_| "*".into());
            let game = call.id.ok_or(ProblemCode::Invalid)?;
            return Ok(json!(games.host(game, call.member, create, out).staging));
        }
        ("GET", ["games", key]) => return Ok(json!(games.staging_for(&id(key)?, caller)?)),
        ("DELETE", ["games", key]) => games.dissolve_by(&id(key)?, caller, out)?,
        ("POST", ["games", key, "players"]) => {
            let mut join: JoinGame = parse(call.body)?;
            join.password = call.password_ok.then(|| "*".to_owned());
            return Ok(json!(games.join(&id(key)?, call.member, &join, out)?.staging));
        }
        ("DELETE", ["games", key, "players", "me"]) => {
            games.leave_game(&id(key)?, caller, out)?;
        }
        ("DELETE", ["games", key, "players", user]) => {
            let ban = match call.query.get("ban").and_then(Value::as_str) {
                Some("true") => true,
                Some("false") | None => false,
                Some(_) => return Err(ProblemCode::Invalid.into()),
            };
            games.kick(&id(key)?, caller, &id(user)?, ban, out)?;
        }
        ("PATCH", ["games", key, "settings"]) => {
            return Ok(json!(games.update_settings(&id(key)?, caller, &call.body, out)?));
        }
        ("PATCH", ["games", key, "slots", slot]) => {
            let patch: SlotPatch = parse(call.body)?;
            return Ok(json!(games.update_slot(&id(key)?, caller, slot_index(slot)?, &patch, out)?));
        }
        ("PUT", ["games", key, "ready"]) => {
            games.set_ready(&id(key)?, caller, parse::<SetReady>(call.body)?.ready, out)?;
        }
        ("POST", ["games", key, "messages"]) => {
            let at = OffsetDateTime::from_unix_timestamp(call.now).map_err(|_| ProblemCode::Invalid)?;
            games.chat(&id(key)?, &call.member, checked::<GameChatText>(call.body)?, at, out)?;
        }
        ("POST", ["games", key, "launch"]) => {
            let game_id = id(key)?;
            let file = games.launch_file(&game_id, caller)?;
            let relay = call.relay.ok_or(ProblemCode::Invalid)?;
            if call.tickets.len() < games.find(&game_id)?.members().count() {
                return Err(ProblemCode::Invalid.into());
            }
            games.launch(&game_id, caller, file.as_ref(), call.file_stored, out, |_, peer| Launch {
                game_id: game_id.clone(),
                peer,
                route: LaunchRoute::Relay { relay: relay.clone(), ticket: call.tickets[usize::from(peer)].clone() },
            })?;
        }
        ("FETCHED", ["files", hash]) => {
            let sha: Sha256 = hash.parse().map_err(|_| ProblemCode::Invalid)?;
            games.mark_has_files(caller, &sha, out);
        }
        ("DISCONNECT", ["games"]) => {
            games.leave(caller, RemovalReason::HostLeft, out);
        }
        _ => return Err(ProblemCode::NotFound.into()),
    }
    Ok(Value::Null)
}

fn run(mut call: Call) -> RoomResult<Value> {
    // Usually one game. Moving between games also needs the old one, so the
    // old host leaving and the new seat assignment commit atomically.
    let mut games = Games::default();
    let mut before = Vec::new();
    for game in std::mem::take(&mut call.games) {
        for member in game.members() {
            games.member_of.insert(member.id.clone(), game.id.clone());
        }
        before.push((game.id.clone(), game.revision));
        games.games.insert(game.id.clone(), game);
    }
    let mut out = Outbox::default();
    let body = apply(call, &mut games, &mut out)?;
    if out.events.is_empty() && out.places.is_empty() {
        return Ok(json!({"body":body}));
    }
    let mut events = Vec::new();
    for (audience, event) in out.events {
        let users = match audience {
            Audience::Everyone => None,
            Audience::Accounts(ids) => Some(ids),
        };
        events.push((users, event));
    }
    let places: Vec<_> = out
        .places
        .into_iter()
        .map(|change| {
            let (state, game) = match change.place {
                Some(GamePlace::Staging(game)) => ("in_staging", Some(game)),
                Some(GamePlace::Playing(game)) => ("in_game", Some(game)),
                None => ("online", None),
            };
            (change.account, state, game)
        })
        .collect();
    let mut deleted = Vec::new();
    for (id, revision) in before {
        match games.games.get(&id) {
            Some(game) if game.revision == revision => {
                games.games.remove(&id);
            }
            None => deleted.push(id),
            Some(_) => {}
        }
    }
    let changed: Vec<_> = games.games.into_values().collect();
    Ok(json!({"body":body, "changed":changed, "deleted":deleted, "events":events, "places":places}))
}

/// A synchronous call inside the Durable Object's SQLite transaction. `body`
/// alone is public. Everything else belongs to storage or a scoped event.
#[cfg_attr(target_os = "unknown", wasm_bindgen::prelude::wasm_bindgen)]
pub fn games(raw: &str) -> String {
    reply(serde_json::from_str(raw).map_err(|_| ProblemCode::Invalid.into()).and_then(run))
}

/// Verify a binary packet with the desktop codec. Return its destination, or
/// -1 for a keepalive consumed by the relay and -2 for a violation.
/// A host can disconnect a peer, returned as 65536 + peer.
/// The host chooses a destination. A client's peer field is never trusted.
#[cfg_attr(target_os = "unknown", wasm_bindgen::prelude::wasm_bindgen)]
pub fn destination(sender: u16, bytes: &[u8]) -> i32 {
    use ee_lobby_api::relay::{Channel, Control, Frame, HOST_PEER};
    let Ok(frame) = Frame::decode(bytes) else { return -2 };
    if frame.channel == Channel::Control {
        return match frame.control_message() {
            Ok(Control::KeepAlive) => -1,
            Ok(Control::PeerLeft) if sender == HOST_PEER && frame.peer != HOST_PEER => 65536 + i32::from(frame.peer),
            _ => -2,
        };
    }
    if sender == HOST_PEER {
        if frame.peer == HOST_PEER {
            return -2;
        }
        return frame.peer.into();
    }
    HOST_PEER.into()
}

/// Only the relay emits peer transitions.
#[cfg_attr(target_os = "unknown", wasm_bindgen::prelude::wasm_bindgen)]
pub fn control(peer: u16, kind: &str) -> Vec<u8> {
    use ee_lobby_api::relay::{Control, Frame};
    let message = match kind {
        "join" => Control::PeerJoined,
        "leave" => Control::PeerLeft,
        _ => Control::KeepAlive,
    };
    Frame::control(peer, message).encode().expect("a control always fits in a frame")
}

#[cfg(test)]
mod tests {
    use super::*;
    use ee_lobby_api::relay::{Channel, Frame};

    #[test]
    fn relay_permissions_and_limits() {
        let frame = Frame::new(Channel::Game, 3, vec![1, 2]).encode().unwrap();
        assert_eq!(destination(0, &frame), 3);
        assert_eq!(destination(1, &frame), 0);
        assert_eq!(destination(0, &control(1, "leave")), 65537);
        for sender in [0, 1] {
            assert_eq!(destination(sender, &control(1, "join")), -2);
            assert_eq!(destination(sender, &control(0, "leave")), -2);
            assert_eq!(destination(sender, &control(1, "keep")), -1);
            assert_eq!(destination(sender, &[0; 2]), -2);
            assert_eq!(destination(sender, &[0; 65540]), -2);
        }
        assert_eq!(destination(1, &control(2, "leave")), -2);
    }

    #[test]
    fn a_persisted_room_has_no_password_and_checks_the_verifier() {
        let mut call = json!({"member":{"id":"host0001","name":"Alice"},"games":[],"now":10,
            "method":"POST","path":"games","id":"game0001","body":{"name":"Match","maxPlayers":2,
            "identity":{"build":"one","data":"two"},"settings":{},"password":"not-in-storage"}});
        let result = games(&call.to_string());
        assert!(!result.contains("not-in-storage"));
        let response: Value = serde_json::from_str(&result).unwrap();
        assert_eq!(response["body"]["game"]["passwordProtected"], true);
        call["games"] = response["changed"].clone();
        call["path"] = json!("games/game0001/players");
        call["member"] = json!({"id":"peer0001","name":"Bob"});
        call["body"]["password"] = json!("*");
        assert_eq!(run(parse(call.clone()).unwrap()).unwrap_err().code(), Some(ProblemCode::WrongPassword));
        call["passwordOk"] = json!(true);
        let join = run(parse(call).unwrap()).unwrap();
        assert_eq!(join["body"]["game"]["players"], 2);
        assert_eq!(join["places"][0][1], "in_staging");
    }
}
