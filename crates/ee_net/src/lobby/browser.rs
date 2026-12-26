//! Browser HTTP queue for the desktop lobby. The page supplies fetch, bearer
//! storage and the SSE byte stream. The same LobbyState, event reducer and
//! Iced controller as the native game own the lobby throughout.
use std::collections::VecDeque;

use ee_lobby_api::{Event, Id, Launch, PasswordGrant, Problem, Room, Session, SignIn};
use serde_json::{json, Value};

use super::{ActionKind, Connection, LobbyAction as Action, LobbyNotice, LobbyProblem as ProblemKind, LobbyState};

/// What to apply on a successful response. Stage changes and lists may also
/// arrive on SSE while a fetch is pending.
enum Apply {
    Info,
    SignIn,
    Guest,
    SignOut,
    Rooms,
    Friends,
    Games,
    RoomCreated,
    Enter(Id),
    Members(Id),
    Leave(Id),
    EnterGame,
    Stage,
    LeaveGame(Id),
    Nothing,
}

struct Call {
    action: ActionKind,
    wire: Value,
    apply: Apply,
}

pub struct LobbyService {
    state: LobbyState,
    calls: VecDeque<Call>,
    pending: Option<Call>,
    notices: Vec<LobbyNotice>,
}

impl Default for LobbyService {
    fn default() -> Self {
        Self {
            state: LobbyState::new(Connection::SignedOut),
            calls: VecDeque::new(),
            pending: None,
            notices: Vec::new(),
        }
    }
}

impl LobbyService {
    pub fn state(&self) -> &LobbyState {
        &self.state
    }

    pub fn poll(&mut self) {
        // Delivery drives this service. All changes are already visible on
        // return from response() or event().
    }

    pub fn take_launch(&mut self) -> Option<Launch> {
        self.state.launch.take()
    }

    pub fn take_notices(&mut self) -> Vec<LobbyNotice> {
        std::mem::take(&mut self.notices)
    }

    pub fn act(&mut self, action: Action) {
        let kind = action.kind();
        if let Err(problem) = self.queue(kind, action) {
            self.notices.push(LobbyNotice::Refused { action: kind, problem });
        }
    }

    fn request(&mut self, action: ActionKind, method: &str, path: &str, body: Value, apply: Apply) {
        let wire = json!({"method":method, "path":path, "body":body});
        self.calls.push_back(Call { action, wire, apply });
    }

    fn get(&mut self, action: ActionKind, path: &str, apply: Apply) {
        self.request(action, "GET", path, Value::Null, apply);
    }

    fn queue(&mut self, kind: ActionKind, action: Action) -> Result<(), ProblemKind> {
        let room = || self.state.room_id().cloned().ok_or(ProblemKind::NotInRoom);
        let game = || self.state.game_id().cloned().ok_or(ProblemKind::NotInGame);
        match action {
            Action::LoadServerInfo => self.get(kind, "info", Apply::Info),
            Action::Guest { name } => {
                self.state.set_connection(Connection::SigningIn);
                self.request(kind, "POST", "guests", json!(ee_lobby_api::GuestLogin { name }), Apply::Guest);
            }
            Action::SignIn { name, password, remember } => {
                self.state.set_connection(Connection::SigningIn);
                let grant = SignIn::Password(PasswordGrant {
                    name,
                    password: password.expose().to_owned(),
                    client_version: env!("CARGO_PKG_VERSION").into(),
                });
                self.request(kind, "POST", "session", json!(grant), Apply::SignIn);
                self.calls.back_mut().unwrap().wire["remember"] = json!(remember);
            }
            Action::CreateAccount { request, remember } => {
                self.state.set_connection(Connection::SigningIn);
                self.request(kind, "POST", "accounts", json!(request), Apply::SignIn);
                self.calls.back_mut().unwrap().wire["remember"] = json!(remember);
            }
            Action::Resume => {
                self.state.set_connection(Connection::SigningIn);
                self.request(
                    kind,
                    "POST",
                    "session",
                    json!({"grant":"refresh","clientVersion":env!("CARGO_PKG_VERSION")}),
                    Apply::SignIn,
                );
            }
            Action::SignOut => self.request(kind, "DELETE", "session", Value::Null, Apply::SignOut),
            Action::Refresh => {
                self.get(kind, "rooms", Apply::Rooms);
                self.get(kind, "friends", Apply::Friends);
                self.get(kind, "games", Apply::Games);
                if let Some(id) = self.state.room_id().cloned() {
                    self.get(kind, &format!("rooms/{id}/members"), Apply::Members(id));
                }
                if let Some(id) = self.state.game_id() {
                    self.get(kind, &format!("games/{id}"), Apply::Stage);
                }
            }
            Action::CreateRoom(room) => self.request(kind, "POST", "rooms", json!(room), Apply::RoomCreated),
            Action::JoinRoom { room, password } => {
                let body = password.map_or(json!({}), |p| json!({"password":p.expose()}));
                self.request(kind, "POST", &format!("rooms/{room}/members"), body, Apply::Enter(room));
            }
            Action::LeaveRoom => {
                let id = room()?;
                self.request(kind, "DELETE", &format!("rooms/{id}/members/me"), Value::Null, Apply::Leave(id));
            }
            Action::Chat(text) => {
                self.request(kind, "POST", &format!("rooms/{}/messages", room()?), json!({"text":text}), Apply::Nothing)
            }
            Action::Whisper { to, text } => {
                self.request(kind, "POST", &format!("users/{to}/messages"), json!({"text":text}), Apply::Nothing)
            }
            Action::AddFriend(id) | Action::RemoveFriend(id) => {
                let method = if kind == ActionKind::AddFriend { "PUT" } else { "DELETE" };
                self.request(kind, method, &format!("friends/{id}"), Value::Null, Apply::Nothing);
                self.get(kind, "friends", Apply::Friends);
            }
            Action::Ignore(id) | Action::Unignore(id) => {
                let method = if kind == ActionKind::Ignore { "PUT" } else { "DELETE" };
                self.request(kind, method, &format!("ignored/{id}"), Value::Null, Apply::Nothing);
            }
            Action::Report(report) => self.request(kind, "POST", "reports", json!(report), Apply::Nothing),
            Action::ListGames(_) => self.get(kind, "games", Apply::Games),
            Action::Host(create) => self.request(kind, "POST", "games", json!(create), Apply::EnterGame),
            Action::Join { game, request } => {
                self.request(kind, "POST", &format!("games/{game}/players"), json!(request), Apply::EnterGame)
            }
            Action::LeaveGame | Action::Dissolve => {
                let id = game()?;
                let suffix = if kind == ActionKind::Dissolve { "" } else { "/players/me" };
                self.request(kind, "DELETE", &format!("games/{id}{suffix}"), Value::Null, Apply::LeaveGame(id));
            }
            Action::Kick { user, ban } => self.request(
                kind,
                "DELETE",
                &format!("games/{}/players/{user}?ban={ban}", game()?),
                Value::Null,
                Apply::Nothing,
            ),
            Action::SetReady(ready) => {
                self.request(kind, "PUT", &format!("games/{}/ready", game()?), json!({"ready":ready}), Apply::Nothing)
            }
            Action::UpdateSlot { slot, patch } => {
                self.request(kind, "PATCH", &format!("games/{}/slots/{slot}", game()?), json!(patch), Apply::Stage)
            }
            Action::UpdateSettings(patch) => {
                self.request(kind, "PATCH", &format!("games/{}/settings", game()?), json!(patch), Apply::Stage)
            }
            Action::GameChat { text, team_only } => self.request(
                kind,
                "POST",
                &format!("games/{}/messages", game()?),
                json!({"text":text,"teamOnly":team_only}),
                Apply::Nothing,
            ),
            Action::Launch => {
                self.request(kind, "POST", &format!("games/{}/launch", game()?), Value::Null, Apply::Nothing)
            }
            Action::ShareFile { .. } => return Err(ProblemKind::NotConfigured),
            #[cfg(not(target_arch = "wasm32"))]
            Action::HostLan(_) | Action::JoinLan(_) => return Err(ProblemKind::NotConfigured),
        }
        Ok(())
    }

    /// Hand over a request exactly once. The next request waits for its response.
    pub fn next_request(&mut self) -> Option<Value> {
        if self.pending.is_some() {
            return None;
        }
        let mut request = self.calls.pop_front()?;
        let wire = request.wire.take();
        self.pending = Some(request);
        Some(wire)
    }

    pub fn event(&mut self, event: Event) {
        if self.state.connection.account().is_none() {
            return;
        }
        if let Some(notice) = self.state.apply_event(event) {
            if matches!(notice, LobbyNotice::SessionEnded(_)) {
                self.calls.clear();
                self.pending = None;
            }
            self.notices.push(notice);
        }
    }

    pub fn response(&mut self, status: u16, body: Value) {
        let Some(Call { action, apply, .. }) = self.pending.take() else { return };
        if matches!(apply, Apply::SignOut) {
            self.calls.clear();
            self.state.clear_session();
            self.state.set_connection(Connection::SignedOut);
            return;
        }
        let result = if status == 0 {
            Err(ProblemKind::Network("Lobby unavailable".into()))
        } else if !(200..300).contains(&status) {
            let error = match serde_json::from_value::<Problem>(body) {
                Ok(error) => {
                    // A simultaneous host departure may already have dissolved the room.
                    if status == 404 && error.code == ee_lobby_api::ProblemCode::NotFound {
                        if let Apply::LeaveGame(id) = &apply {
                            self.state.leave_game(id);
                            return;
                        }
                    }
                    ProblemKind::Refused { code: error.code, detail: error.detail }
                }
                Err(_) => ProblemKind::Server(format!("Lobby returned HTTP {status}")),
            };
            Err(error)
        } else {
            self.accept(apply, body).map_err(|_| ProblemKind::Server("Invalid lobby response".into()))
        };
        if let Err(problem) = result {
            if matches!(action, ActionKind::SignIn | ActionKind::Resume | ActionKind::CreateAccount) {
                self.state.set_connection(Connection::SignedOut);
                if action == ActionKind::Resume {
                    return;
                }
            } else if status == 401 {
                self.calls.clear();
                self.state.clear_session();
                self.state.set_connection(Connection::SignedOut);
            }
            self.notices.push(LobbyNotice::Refused { action, problem });
        }
    }

    fn accept(&mut self, apply: Apply, body: Value) -> Result<(), serde_json::Error> {
        use serde_json::from_value as read;
        match apply {
            Apply::Info => self.state.server = Some(read(body)?),
            Apply::SignIn | Apply::Guest => {
                let account = match apply {
                    Apply::Guest => read::<ee_lobby_api::GuestSession>(body)?.account,
                    _ => read::<Session>(body)?.account,
                };
                self.state.clear_session();
                self.state.set_connection(Connection::SignedIn { account });
                self.act(Action::Refresh);
            }
            Apply::Rooms => self.state.rooms = read(body)?,
            Apply::Friends => self.state.friends = read(body)?,
            Apply::Games => self.state.games = read(body)?,
            Apply::Enter(id) => {
                if let Some(room) = self.state.rooms.iter().find(|room| room.id == id) {
                    self.state.enter_room(room.clone(), Vec::new());
                }
                self.get(ActionKind::JoinRoom, &format!("rooms/{id}/members"), Apply::Members(id));
            }
            Apply::RoomCreated => {
                let room: Room = read(body)?;
                let id = room.id.clone();
                self.state.enter_room(room, Vec::new());
                self.get(ActionKind::JoinRoom, &format!("rooms/{id}/members"), Apply::Members(id));
            }
            Apply::Members(id) => {
                if let Some(room) = self.state.room.as_mut().filter(|room| room.room.id == id) {
                    room.members = read(body)?;
                }
            }
            Apply::Leave(id) => self.state.leave_room(&id),
            Apply::EnterGame => self.state.enter_game(read(body)?),
            Apply::Stage => self.state.set_staging(read(body)?),
            Apply::LeaveGame(id) => self.state.leave_game(&id),
            Apply::SignOut | Apply::Nothing => {}
        }
        self.state.touch();
        Ok(())
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use ee_lobby_api::ProblemCode;

    #[test]
    fn stale_departure_clears_the_room_but_a_refusal_preserves_it() {
        let mut client = LobbyService::default();
        client.state.enter_game(
            serde_json::from_value(json!({
                "game":{"id":"game_0001","name":"Game","host":{"id":"user_host","name":"Host","presence":"in_staging"},
                        "players":2,"maxPlayers":4,"status":"open","passwordProtected":false},
                "slots":[], "settings":{}, "revision":1
            }))
            .unwrap(),
        );
        for code in [ProblemCode::Forbidden, ProblemCode::NotFound] {
            client.act(Action::LeaveGame);
            assert_eq!(client.next_request().unwrap()["path"], "games/game_0001/players/me");
            let problem = Problem::new(code);
            client.response(problem.status, json!(problem));
            let refused = code == ProblemCode::Forbidden;
            assert_eq!(client.state().game_id().is_some(), refused);
            assert_eq!(client.take_notices().len(), usize::from(refused));
        }
    }
}
