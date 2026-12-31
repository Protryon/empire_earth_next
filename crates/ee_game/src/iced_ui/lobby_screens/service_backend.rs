//! The lobby service (`ee_net::lobby::LobbyService`) behind the Internet screens' seam ([`LobbyBackend`]): its
//! state mapped onto the screens' [`LobbyState`], their [`LobbyAction`]s onto the service's, its notices onto
//! theirs. The mapping is plain functions over the two models ([`map_state`], [`map_action`], [`map_notice`]); the
//! [`ServiceBackend`] only adds what the service does not keep:
//! - the ignore list (the server filters ignored users; the client is never told the list),
//! - the name of the last account signed in this run (the login form's name; the service remembers only a token),
//! - whether the server answered at all (its info unreachable: [`Connection::Unreachable`]),
//! - the account being created (its sign-in becomes [`LobbyNotice::AccountCreated`]),
//! - the default room joined once after a sign-in, as the original lobby did,
//! - this build's [`Identity`], sent with a hosted or joined game.

use ee_lobby_api::game::GameListQuery;
use ee_lobby_api::{
    ChatLine, ChatScope, CreateGame, CreateRoom, Id, Identity, JoinGame, Presence, ProblemCode, UserSummary,
};
use ee_net::lobby::LobbyService;
use ee_net::lobby::{self as service, ActionKind, LobbyProblem, Secret};
use time::OffsetDateTime;

use super::backend::LobbyBackend;
use super::backend::{Chat, Connection, CurrentRoom, LobbyAction, LobbyNotice, LobbyState, Server, ShareRefusal};

/// What the adapter keeps beside the service's state.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Local {
    pub identity: Option<Identity>,
    pub duel: Option<std::sync::Arc<super::duel::Profile>>,
    pub ignored: Vec<Id>,
    /// The last account name signed in this run.
    pub remembered: Option<String>,
    /// The server info could not be loaded (cleared when it arrives).
    pub unreachable: bool,
    /// An account creation is under way.
    pub creating: bool,
    /// The default room was joined (or tried) in this session.
    pub entered_default_room: bool,
}

/// The screens' connection for the service's.
pub fn map_connection(state: &service::LobbyState, local: &Local) -> Connection {
    match &state.connection {
        service::Connection::Disabled => Connection::NoServer,
        _ if local.unreachable && state.server.is_none() => Connection::Unreachable,
        service::Connection::SignedOut if state.server.is_none() => Connection::Connecting,
        service::Connection::SignedOut => Connection::SignedOut,
        service::Connection::SigningIn => Connection::SigningIn,
        service::Connection::SignedIn { .. } | service::Connection::Reconnecting { .. } => Connection::SignedIn,
        service::Connection::Failed(LobbyProblem::Network(_)) => Connection::Unreachable,
        service::Connection::Failed(_) => Connection::SignedOut,
        // a LAN game's session (the LAN mode's, `lan_backend.rs`)
        service::Connection::InLan { .. } => Connection::SignedIn,
    }
}

/// The user `id` as the screens name them: a known summary (room members, friends, staging, game hosts), else
/// the id itself.
fn known_user(state: &service::LobbyState, id: &Id) -> UserSummary {
    let members = state.room.iter().flat_map(|current| current.members.iter());
    let staged = state.staging.iter().flat_map(|staging| staging.slots.iter().filter_map(|slot| slot.user.as_ref()));
    let hosts = state.games.iter().map(|game| &game.host);
    members.chain(state.friends.iter()).chain(staged).chain(hosts).find(|user| &user.id == id).cloned().unwrap_or_else(
        || UserSummary {
            id: id.clone(),
            name: id.to_string(),
            presence: Presence::Online,
            room_id: None,
            game_id: None,
        },
    )
}

/// The sender of server announcements (they carry no user).
fn server_user() -> UserSummary {
    UserSummary {
        id: "server00".parse().expect("a valid id"),
        name: String::new(),
        presence: Presence::Online,
        room_id: None,
        game_id: None,
    }
}

/// The service's state as the screens read it.
pub fn map_state(state: &service::LobbyState, local: &Local) -> LobbyState {
    let account = state.connection.account().cloned();
    let room_id = state.room_id();
    let game_id = state.game_id();
    let mut chat = Vec::new();
    let mut staging_chat = Vec::new();
    for (seq, entry) in (state.chat_dropped..).zip(&state.chat) {
        match entry {
            service::ChatEntry::Line { place, line } => match place {
                service::ChatPlace::Room(room) if Some(room) == room_id => {
                    chat.push(Chat { line: line.clone(), to: None, seq })
                }
                service::ChatPlace::Room(_) => {}
                service::ChatPlace::Game(game) if Some(game) == game_id => {
                    staging_chat.push(Chat { line: line.clone(), to: None, seq })
                }
                service::ChatPlace::Game(_) => {}
                service::ChatPlace::Whisper => chat.push(Chat { line: line.clone(), to: None, seq }),
                service::ChatPlace::WhisperTo(to) => {
                    chat.push(Chat { line: line.clone(), to: Some(known_user(state, to)), seq })
                }
            },
            service::ChatEntry::Announcement(text) => {
                let at = OffsetDateTime::now_utc();
                let line = ChatLine { from: server_user(), text: text.clone(), at, scope: ChatScope::Announcement };
                chat.push(Chat { line, to: None, seq });
            }
        }
    }
    LobbyState {
        connection: map_connection(state, local),
        server: state
            .server
            .as_ref()
            .map(|info| Server { info: info.clone(), email_reset: info.password_reset_by_email }),
        remembered: account.as_ref().map(|account| account.name.clone()).or_else(|| local.remembered.clone()),
        account,
        rooms: state.rooms.clone(),
        room: state
            .room
            .as_ref()
            .map(|current| CurrentRoom { room: current.room.clone(), members: current.members.clone() }),
        chat,
        friends: state.friends.clone(),
        ignored: local.ignored.clone(),
        games: state.games.clone(),
        staging: state.staging.clone(),
        staging_chat,
        identity: local.identity.clone(),
        duel: local.duel.clone(),
        game_file: state.game_file().map(|(name, data)| (name.to_owned(), data.clone())),
        download: state.download.clone(),
        lan_member: state.connection.lan_member().cloned(),
    }
}

/// The service's action for the screens' (`None`: nothing to send). `state` is the service's: the current room
/// for a hosted game, the connection for a retry.
pub fn map_action(action: LobbyAction, state: &service::LobbyState, local: &Local) -> Option<service::LobbyAction> {
    use service::LobbyAction as S;
    let identity = || local.identity.clone().unwrap_or_else(unknown_identity);
    Some(match action {
        LobbyAction::Retry => match state.connection {
            service::Connection::Failed(_) => S::Resume,
            _ => S::LoadServerInfo,
        },
        LobbyAction::SignIn { name, password, remember } => {
            S::SignIn { name, password: Secret::new(password), remember }
        }
        LobbyAction::Guest { name } => S::Guest { name },
        LobbyAction::CreateAccount(request) => S::CreateAccount { request, remember: false },
        LobbyAction::SignOut => S::SignOut,
        LobbyAction::RefreshRooms => S::Refresh,
        LobbyAction::JoinRoom { room, password } => S::JoinRoom { room, password: password.map(Secret::new) },
        LobbyAction::CreateRoom { name, password } => S::CreateRoom(CreateRoom { name, password }),
        LobbyAction::SendChat(text) => S::Chat(text),
        LobbyAction::Whisper { to, text } => S::Whisper { to, text },
        LobbyAction::Friend { user, add: true } => S::AddFriend(user),
        LobbyAction::Friend { user, add: false } => S::RemoveFriend(user),
        LobbyAction::Ignore { user, ignored: true } => S::Ignore(user),
        LobbyAction::Ignore { user, ignored: false } => S::Unignore(user),
        LobbyAction::RefreshGames => S::ListGames(GameListQuery::default()),
        LobbyAction::HostGame(game) => S::Host(CreateGame {
            name: game.name,
            password: game.password,
            max_players: game.max_players,
            skill: game.skill,
            room_id: state.room_id().cloned(),
            identity: identity(),
            settings: Default::default(),
        }),
        LobbyAction::HostDuel(game) => S::Host(CreateGame {
            name: game.name,
            password: game.password,
            max_players: game.max_players,
            skill: game.skill,
            room_id: state.room_id().cloned(),
            identity: local.duel.as_ref()?.identity.clone(),
            settings: ee_lobby_api::GameSettings {
                mode: Some(ee_lobby_api::GameMode::RandomMap),
                ..Default::default()
            },
        }),
        LobbyAction::JoinGame { game, password } => {
            let host = state.games.iter().find(|g| g.id == game).and_then(|g| g.identity.as_ref());
            let identity = super::duel::choose(local.identity.as_ref(), local.duel.as_deref(), host)
                .cloned()
                .unwrap_or_else(unknown_identity);
            S::Join { game, request: JoinGame { password, identity, observer: false } }
        }
        LobbyAction::SetSlot { index, patch } => S::UpdateSlot { slot: index, patch },
        LobbyAction::SetSettings(settings) => S::UpdateSettings(settings),
        LobbyAction::SetReady(ready) => S::SetReady(ready),
        LobbyAction::Kick { user, ban } => S::Kick { user, ban },
        LobbyAction::StagingChat { text, team_only } => S::GameChat { text, team_only },
        LobbyAction::ShareFile { mode, name, bytes, seats } => {
            S::ShareFile { mode, name, data: service::FileData::new(bytes), seats }
        }
        LobbyAction::Launch => S::Launch,
        LobbyAction::LeaveGame => S::LeaveGame,
    })
}

/// The screens' notice for the service's (`None`: the screens show it otherwise, or not at all).
pub fn map_notice(notice: service::LobbyNotice) -> Option<LobbyNotice> {
    use ee_lobby_api::event::{RemovalReason, SessionEndReason};
    Some(match notice {
        service::LobbyNotice::Refused { action: ActionKind::ShareFile, problem } => {
            LobbyNotice::ShareRefused(match problem {
                LobbyProblem::Seats(error) => ShareRefusal::Seats(error),
                LobbyProblem::SeatsChanged => ShareRefusal::RoomChanged,
                problem => {
                    match map_notice(service::LobbyNotice::Refused { action: ActionKind::UpdateSettings, problem })? {
                        LobbyNotice::Problem { code, detail } => ShareRefusal::Problem { code, detail },
                        other => return Some(other),
                    }
                }
            })
        }
        service::LobbyNotice::Refused { action, problem } => {
            let (code, detail) = match problem {
                LobbyProblem::Refused { code, detail } => (code, detail),
                // the server cannot be reached at start: the screens show "disconnected" (no message box)
                LobbyProblem::Network(_) if matches!(action, ActionKind::ServerInfo | ActionKind::Resume) => {
                    return None
                }
                LobbyProblem::Invalid(text) => (ProblemCode::Invalid, Some(text)),
                LobbyProblem::NotSignedIn => (ProblemCode::Unauthorized, None),
                LobbyProblem::NotInRoom | LobbyProblem::NotInGame => (ProblemCode::NotFound, None),
                // nothing to resume: the login form is already up; no server: the screens show none
                LobbyProblem::NothingRemembered | LobbyProblem::NotConfigured => return None,
                other => (ProblemCode::Invalid, Some(other.to_string())),
            };
            LobbyNotice::Problem { code, detail }
        }
        service::LobbyNotice::RemovedFromGame { reason, .. } => match reason {
            RemovalReason::Kicked => LobbyNotice::RemovedFromGame { banned: false },
            RemovalReason::Banned => LobbyNotice::RemovedFromGame { banned: true },
            // the game is gone: the staging room closes (the state no longer holds it)
            RemovalReason::Dissolved | RemovalReason::HostLeft => return None,
        },
        service::LobbyNotice::SessionEnded(reason) => {
            let code = match reason {
                Some(SessionEndReason::Banned) => ProblemCode::Banned,
                _ => ProblemCode::Unauthorized,
            };
            LobbyNotice::Problem { code, detail: None }
        }
    })
}

/// No identity known (tests, or before the network start-up summed the data).
fn unknown_identity() -> Identity {
    Identity { build: "unknown".to_owned(), data: "unknown".to_owned(), mods: None }
}

/// [`LobbyService`] as the screens' [`LobbyBackend`].
pub struct ServiceBackend {
    service: LobbyService,
    #[cfg(not(target_os = "unknown"))]
    discovery: Option<super::super::crossplay::Discovery>,
    local: Local,
    state: LobbyState,
    /// The service revision and local state [`Self::state`] was mapped from.
    mapped: Option<(u64, Local)>,
}

impl ServiceBackend {
    pub fn new(service: LobbyService, identity: Option<Identity>) -> Self {
        let local = Local { identity, ..Local::default() };
        let state = map_state(service.state(), &local);
        Self {
            service,
            local,
            state,
            mapped: None,
            #[cfg(not(target_os = "unknown"))]
            discovery: None,
        }
    }

    #[cfg(not(target_os = "unknown"))]
    pub fn discover_duels(mut self, runtime: &ee_net::runtime::NetHandle) -> Self {
        if self.local.identity.as_ref().is_some_and(|id| id.mods.is_none()) {
            self.discovery =
                self.service.server().and_then(|server| super::super::crossplay::Discovery::new(runtime, server));
        }
        self
    }

    #[cfg(target_os = "unknown")]
    pub fn with_duels(mut self, profile: std::sync::Arc<super::duel::Profile>) -> Self {
        self.local.duel = Some(profile);
        self.remap();
        self
    }

    #[cfg(target_os = "unknown")]
    pub fn service_mut(&mut self) -> &mut LobbyService {
        &mut self.service
    }

    fn remap(&mut self) {
        let key = (self.service.state().revision, self.local.clone());
        if self.mapped.as_ref() != Some(&key) {
            self.state = map_state(self.service.state(), &self.local);
            self.mapped = Some(key);
        }
    }

    /// Joins the first official room (else the first) once per session, as the original lobby put the player in
    /// its default room after the login.
    fn enter_default_room(&mut self) {
        let state = self.service.state();
        if state.connection.account().is_none() {
            self.local.entered_default_room = false;
            return;
        }
        if self.local.entered_default_room || state.room.is_some() || state.rooms.is_empty() {
            return;
        }
        let room = state.rooms.iter().find(|room| room.official && !room.password_protected).or(state.rooms.first());
        if let Some(room) = room {
            let room = room.id.clone();
            self.local.entered_default_room = true;
            self.service.act(service::LobbyAction::JoinRoom { room, password: None });
        }
    }
}

impl LobbyBackend for ServiceBackend {
    fn state(&self) -> &LobbyState {
        &self.state
    }

    fn send(&mut self, action: LobbyAction) {
        match &action {
            LobbyAction::Ignore { user, ignored: true } if !self.local.ignored.contains(user) => {
                self.local.ignored.push(user.clone())
            }
            LobbyAction::Ignore { user, ignored: false } => self.local.ignored.retain(|known| known != user),
            LobbyAction::CreateAccount(_) => self.local.creating = true,
            LobbyAction::SignIn { .. } | LobbyAction::Guest { .. } => self.local.creating = false,
            LobbyAction::Retry => self.local.unreachable = false,
            _ => {}
        }
        if let Some(action) = map_action(action, self.service.state(), &self.local) {
            self.service.act(action);
        }
        self.remap();
    }

    fn poll(&mut self) -> Vec<LobbyNotice> {
        self.service.poll();
        #[cfg(not(target_os = "unknown"))]
        if let Some(profile) = self.discovery.as_mut().and_then(|pending| pending.poll()) {
            self.local.duel = Some(profile);
            self.discovery = None;
        }
        let mut notices = Vec::new();
        for notice in self.service.take_notices() {
            match &notice {
                service::LobbyNotice::Refused { action: ActionKind::ServerInfo, problem: LobbyProblem::Network(_) } => {
                    self.local.unreachable = true
                }
                service::LobbyNotice::Refused { action: ActionKind::CreateAccount, .. } => self.local.creating = false,
                _ => {}
            }
            notices.extend(map_notice(notice));
        }
        let state = self.service.state();
        if state.server.is_some() {
            self.local.unreachable = false;
        }
        if let Some(account) = state.connection.account() {
            self.local.remembered = Some(account.name.clone());
            if std::mem::take(&mut self.local.creating) {
                notices.push(LobbyNotice::AccountCreated);
            }
        }
        self.enter_default_room();
        if let Some(launch) = self.service.take_launch() {
            notices.push(LobbyNotice::Launch(launch));
        }
        self.remap();
        notices
    }
}

#[cfg(test)]
#[path = "service_backend_tests.rs"]
mod tests;
