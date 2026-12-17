//! [`LobbyService`]: the lobby client on the game's runtime, driven from the UI thread. Actions run as tasks on the
//! runtime and send their results back over a channel; [`LobbyService::poll`] applies them and the event stream's
//! items to the [`LobbyState`] without blocking.

use std::collections::VecDeque;
use std::future::Future;

use ee_lobby_api::game::GameListQuery;
use ee_lobby_api::{
    Account, ChatLine, ChatScope, GameChatText, GameSettings, GameSummary, Id, Launch, LobbySettings, Presence,
    ProblemCode, Room, ServerInfo, Sha256, Staging, UserSummary,
};
use ee_lobby_client::client::{ClientError, EventItem, EventStream, LobbyClient};
use time::OffsetDateTime;
use tokio::runtime::Handle;
use tokio::sync::mpsc;
use url::Url;

use super::action::{ActionKind, FileData, LobbyAction, LobbyNotice, LobbyProblem};
use super::remember::RememberStore;
use super::state::{ChatEntry, ChatPlace, Connection, LobbyState};
use crate::runtime::NetHandle;

/// The most event-stream items applied in one poll (the rest wait for the next frame).
const EVENTS_PER_POLL: usize = 512;

/// What a finished task hands back to the UI thread.
enum Outcome {
    Info(ServerInfo),
    Session {
        account: Account,
        events: EventStream,
    },
    Lists(Box<Lists>),
    Room {
        room: Room,
        members: Vec<UserSummary>,
    },
    LeftRoom(Id),
    Friends(Vec<UserSummary>),
    Games(Vec<GameSummary>),
    Staging(Box<Staging>),
    /// Hosted or joined: the new game's staging.
    Entered(Box<Staging>),
    LeftGame(Id),
    /// A file held: shared (with the staging that names it) or fetched.
    File {
        sha256: Sha256,
        data: FileData,
        staging: Option<Box<Staging>>,
    },
    /// A whisper was delivered: the sender's copy of the line.
    Whispered {
        to: Id,
        text: String,
    },
    Nothing,
}

/// The lists reloaded at sign-in, on "refresh" and after lost events. `room` and `staging` are the current room's
/// members and the current game's staging when asked for; `None` inside: gone.
struct Lists {
    info: Option<ServerInfo>,
    rooms: Vec<Room>,
    friends: Vec<UserSummary>,
    games: Vec<GameSummary>,
    room: Option<(Id, Option<Vec<UserSummary>>)>,
    staging: Option<(Id, Option<Staging>)>,
}

/// A task's result.
struct Done {
    /// The session it belongs to (results of an older session are dropped); `None`: any.
    session: Option<u64>,
    action: ActionKind,
    result: Result<Outcome, ClientError>,
}

/// The connected part (a server is configured).
struct Live {
    settings: LobbySettings,
    server: Url,
    client_version: String,
    client: LobbyClient,
    runtime: Handle,
    sender: mpsc::UnboundedSender<Done>,
    results: mpsc::UnboundedReceiver<Done>,
    events: Option<EventStream>,
    remember: RememberStore,
    /// This session's refresh token is remembered.
    keep: bool,
    /// The token last written (to write it again only when it rotates).
    remembered: Option<String>,
    /// The session number, bumped by every sign-in and sign-out.
    session: u64,
}

impl Live {
    fn spawn<F, Fut>(&self, action: ActionKind, session: Option<u64>, call: F)
    where
        F: FnOnce(LobbyClient) -> Fut,
        Fut: Future<Output = Result<Outcome, ClientError>> + Send + 'static,
    {
        let future = call(self.client.clone());
        let sender = self.sender.clone();
        self.runtime.spawn(async move {
            let result = future.await;
            // the service may be gone: nobody to tell
            let _ = sender.send(Done { session, action, result });
        });
    }

    /// Runs `call` for the current session.
    fn run<F, Fut>(&self, action: ActionKind, call: F)
    where
        F: FnOnce(LobbyClient) -> Fut,
        Fut: Future<Output = Result<Outcome, ClientError>> + Send + 'static,
    {
        self.spawn(action, Some(self.session), call);
    }

    /// Starts a new session: the old one's stream closes, its client signs out in the background, and a fresh
    /// client (no shared tokens) takes over.
    fn new_session(&mut self, keep: bool) {
        self.session = self.session.wrapping_add(1);
        self.events = None;
        self.keep = keep;
        self.remembered = None;
        let old = self.client.clone();
        if old.is_signed_in() {
            self.runtime.spawn(async move {
                let _ = old.sign_out().await;
            });
        }
        if let Ok(client) = LobbyClient::new(&self.settings, self.client_version.clone()) {
            self.client = client;
        }
    }

    /// Reloads the lists (and the current room's members and game's staging).
    fn load_lists(&self, action: ActionKind, info: bool, room: Option<Id>, game: Option<Id>) {
        self.run(action, move |client| async move {
            let info_call = async {
                if info {
                    client.server_info().await.map(Some)
                } else {
                    Ok(None)
                }
            };
            let room_call = async {
                match room {
                    Some(id) => gone_is_none(client.room_members(&id).await).map(|members| Some((id, members))),
                    None => Ok(None),
                }
            };
            let staging_call = async {
                match game {
                    Some(id) => gone_is_none(client.staging(&id).await).map(|staging| Some((id, staging))),
                    None => Ok(None),
                }
            };
            let all_games = GameListQuery::default();
            let (info, rooms, friends, games, room, staging) = tokio::try_join!(
                info_call,
                client.rooms(),
                client.friends(),
                client.games(&all_games),
                room_call,
                staging_call,
            )?;
            Ok(Outcome::Lists(Box::new(Lists { info, rooms, friends, games, room, staging })))
        });
    }

    /// Writes the refresh token again when it rotated (only for a remembered session).
    fn keep_token(&mut self) {
        if !self.keep {
            return;
        }
        let Some(token) = self.client.refresh_token() else { return };
        if self.remembered.as_deref() == Some(token.as_str()) {
            return;
        }
        if let Err(error) = self.remember.save(&self.server, &token) {
            eprintln!("lobby: the sign-in cannot be remembered: {error}");
        }
        self.remembered = Some(token);
    }
}

/// `Ok(None)` for a thing that is gone (not found, or no longer ours).
fn gone_is_none<T>(result: Result<T, ClientError>) -> Result<Option<T>, ClientError> {
    match result {
        Ok(value) => Ok(Some(value)),
        Err(error) if matches!(error.code(), Some(ProblemCode::NotFound | ProblemCode::Forbidden)) => Ok(None),
        Err(error) => Err(error),
    }
}

fn refuse(notices: &mut VecDeque<LobbyNotice>, action: ActionKind, problem: LobbyProblem) {
    notices.push_back(LobbyNotice::Refused { action, problem });
}

/// Signs in with `token` (the remembered one).
fn resume(live: &mut Live, state: &mut LobbyState, token: String) {
    live.new_session(true);
    state.clear_session();
    state.set_connection(Connection::SigningIn);
    live.run(ActionKind::Resume, |client| async move {
        let account = client.resume(&token).await?;
        Ok(Outcome::Session { account, events: client.events() })
    });
}

/// The game's side of the lobby service: owns the client and the event stream, and gives the UI a typed state
/// ([`LobbyService::state`]), actions ([`LobbyService::act`]) and notices ([`LobbyService::take_notices`]). Call
/// [`LobbyService::poll`] once per UI frame.
pub struct LobbyService {
    state: LobbyState,
    notices: VecDeque<LobbyNotice>,
    live: Option<Live>,
    /// The file last fetched (or being fetched) for the current game.
    fetching: Option<Sha256>,
}

impl std::fmt::Debug for LobbyService {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("LobbyService")
            .field("server", &self.live.as_ref().map(|live| live.server.as_str()))
            .field("connection", &self.state.connection)
            .finish_non_exhaustive()
    }
}

impl LobbyService {
    /// The service for `settings` on `runtime`. `client_version` is the game's version (the `User-Agent` and the
    /// sign-in's `clientVersion`). Without a server (LAN only), or when the client cannot be made (an unreadable
    /// `ca_file`: said on stderr), the service is [`Connection::Disabled`]. Otherwise it loads the server info, and
    /// resumes the remembered sign-in, if `remember` holds one for this server.
    pub fn new(settings: &LobbySettings, client_version: &str, runtime: &NetHandle, remember: RememberStore) -> Self {
        let Some(server) = settings.server.clone() else { return Self::disabled() };
        let client = match LobbyClient::new(settings, client_version) {
            Ok(client) => client,
            Err(error) => {
                eprintln!("lobby: {error}: Internet play is off");
                return Self::disabled();
            }
        };
        let (sender, results) = mpsc::unbounded_channel();
        let live = Live {
            settings: settings.clone(),
            server,
            client_version: client_version.to_owned(),
            client,
            runtime: runtime.inner().clone(),
            sender,
            results,
            events: None,
            remember,
            keep: false,
            remembered: None,
            session: 0,
        };
        live.spawn(ActionKind::ServerInfo, None, |client| async move { client.server_info().await.map(Outcome::Info) });
        let mut live = live;
        let mut state = LobbyState::new(Connection::SignedOut);
        if let Some(token) = live.remember.load(&live.server) {
            resume(&mut live, &mut state, token);
        }
        Self { state, notices: VecDeque::new(), live: Some(live), fetching: None }
    }

    /// The service from `config.yaml`'s `lobby` block (see [`super::settings::read`]).
    pub fn from_config(client_version: &str, runtime: &NetHandle, remember: RememberStore) -> Self {
        Self::new(&super::settings::read(), client_version, runtime, remember)
    }

    /// No Internet play.
    pub fn disabled() -> Self {
        Self { state: LobbyState::new(Connection::Disabled), notices: VecDeque::new(), live: None, fetching: None }
    }

    /// The lobby as the screens show it.
    pub fn state(&self) -> &LobbyState {
        &self.state
    }

    /// The configured server.
    pub fn server(&self) -> Option<&Url> {
        self.live.as_ref().map(|live| &live.server)
    }

    /// The notices since the last call, oldest first.
    pub fn take_notices(&mut self) -> Vec<LobbyNotice> {
        self.notices.drain(..).collect()
    }

    /// The launched game to connect to, once.
    pub fn take_launch(&mut self) -> Option<Launch> {
        let launch = self.state.launch.take();
        if launch.is_some() {
            self.state.touch();
        }
        launch
    }

    /// Starts `action`; its result arrives through [`LobbyService::poll`].
    pub fn act(&mut self, action: LobbyAction) {
        let kind = action.kind();
        let Some(live) = &mut self.live else {
            self.notices.push_back(LobbyNotice::Refused { action: kind, problem: LobbyProblem::NotConfigured });
            return;
        };
        let room = self.state.room_id().cloned();
        let game = self.state.game_id().cloned();
        match action {
            LobbyAction::SignIn { name, password, remember } => {
                live.new_session(remember);
                self.state.clear_session();
                self.state.set_connection(Connection::SigningIn);
                live.run(kind, |client| async move {
                    let account = client.sign_in(&name, password.expose()).await?;
                    Ok(Outcome::Session { account, events: client.events() })
                });
            }
            LobbyAction::CreateAccount { request, remember } => {
                live.new_session(remember);
                self.state.clear_session();
                self.state.set_connection(Connection::SigningIn);
                live.run(kind, |client| async move {
                    let account = client.create_account(&request).await?;
                    Ok(Outcome::Session { account, events: client.events() })
                });
            }
            LobbyAction::Resume => match live.remember.load(&live.server) {
                Some(token) => resume(live, &mut self.state, token),
                None => refuse(&mut self.notices, kind, LobbyProblem::NothingRemembered),
            },
            LobbyAction::SignOut => {
                live.new_session(false);
                live.remember.forget();
                self.state.clear_session();
                self.state.set_connection(Connection::SignedOut);
            }
            LobbyAction::Refresh => live.load_lists(kind, true, room, game),
            LobbyAction::LoadServerInfo => {
                live.spawn(kind, None, |client| async move { client.server_info().await.map(Outcome::Info) })
            }
            LobbyAction::CreateRoom(request) => live.run(kind, |client| async move {
                let room = client.create_room(&request).await?;
                let members = client.room_members(&room.id).await?;
                Ok(Outcome::Room { room, members })
            }),
            LobbyAction::JoinRoom { room, password } => live.run(kind, |client| async move {
                client.join_room(&room, password.as_ref().map(|password| password.expose())).await?;
                let (rooms, members) = tokio::try_join!(client.rooms(), client.room_members(&room))?;
                let room = rooms
                    .into_iter()
                    .find(|listed| listed.id == room)
                    .ok_or_else(|| ClientError::Body(format!("room {room} is not listed")))?;
                Ok(Outcome::Room { room, members })
            }),
            LobbyAction::LeaveRoom => match room {
                Some(room) => live.run(kind, |client| async move {
                    client.leave_room(&room).await?;
                    Ok(Outcome::LeftRoom(room))
                }),
                None => refuse(&mut self.notices, kind, LobbyProblem::NotInRoom),
            },
            LobbyAction::Chat(text) => match room {
                Some(room) => live.run(kind, |client| async move {
                    client.send_room_message(&room, &text).await.map(|()| Outcome::Nothing)
                }),
                None => refuse(&mut self.notices, kind, LobbyProblem::NotInRoom),
            },
            LobbyAction::Whisper { to, text } => live.run(kind, |client| async move {
                client.whisper(&to, &text).await?;
                Ok(Outcome::Whispered { to, text })
            }),
            LobbyAction::AddFriend(user) => live.run(kind, |client| async move {
                client.add_friend(&user).await?;
                client.friends().await.map(Outcome::Friends)
            }),
            LobbyAction::RemoveFriend(user) => live.run(kind, |client| async move {
                client.remove_friend(&user).await?;
                client.friends().await.map(Outcome::Friends)
            }),
            LobbyAction::Ignore(user) => {
                live.run(kind, |client| async move { client.ignore_user(&user).await.map(|()| Outcome::Nothing) })
            }
            LobbyAction::Unignore(user) => {
                live.run(kind, |client| async move { client.unignore_user(&user).await.map(|()| Outcome::Nothing) })
            }
            LobbyAction::Report(report) => {
                live.run(kind, |client| async move { client.report_user(&report).await.map(|()| Outcome::Nothing) })
            }
            LobbyAction::ListGames(query) => {
                live.run(kind, |client| async move { client.games(&query).await.map(Outcome::Games) })
            }
            LobbyAction::Host(request) => live.run(kind, |client| async move {
                client.host_game(&request).await.map(|staging| Outcome::Entered(Box::new(staging)))
            }),
            LobbyAction::Join { game, request } => live.run(kind, |client| async move {
                client.join_game(&game, &request).await.map(|staging| Outcome::Entered(Box::new(staging)))
            }),
            other => {
                let Some(game) = game else {
                    self.notices.push_back(LobbyNotice::Refused { action: kind, problem: LobbyProblem::NotInGame });
                    return;
                };
                Self::act_in_game(live, other, game);
            }
        }
    }

    /// The actions on the current game.
    fn act_in_game(live: &Live, action: LobbyAction, game: Id) {
        let kind = action.kind();
        let staged = |staging: Staging| Outcome::Staging(Box::new(staging));
        match action {
            LobbyAction::LeaveGame => live.run(kind, |client| async move {
                client.leave_game(&game).await?;
                Ok(Outcome::LeftGame(game))
            }),
            LobbyAction::Dissolve => live.run(kind, |client| async move {
                client.dissolve_game(&game).await?;
                Ok(Outcome::LeftGame(game))
            }),
            LobbyAction::Kick { user, ban } => live.run(kind, |client| async move {
                client.kick_player(&game, &user, ban).await.map(|()| Outcome::Nothing)
            }),
            LobbyAction::SetReady(ready) => {
                live.run(kind, |client| async move { client.set_ready(&game, ready).await.map(|()| Outcome::Nothing) })
            }
            LobbyAction::UpdateSlot { slot, patch } => {
                live.run(kind, |client| async move { client.update_slot(&game, slot, &patch).await.map(staged) })
            }
            LobbyAction::UpdateSettings(settings) => {
                live.run(kind, |client| async move { client.update_settings(&game, &settings).await.map(staged) })
            }
            LobbyAction::GameChat { text, team_only } => live.run(kind, |client| async move {
                let message = GameChatText { text, team_only };
                client.send_game_message(&game, &message).await.map(|()| Outcome::Nothing)
            }),
            LobbyAction::ShareFile { mode, name, data } => live.run(kind, |client| async move {
                let sha256 = client.upload_file(&game, data.0.to_vec()).await?;
                let patch = GameSettings {
                    mode: Some(mode),
                    file: Some(sha256.clone()),
                    file_name: Some(name),
                    ..GameSettings::default()
                };
                let staging = client.update_settings(&game, &patch).await?;
                Ok(Outcome::File { sha256, data, staging: Some(Box::new(staging)) })
            }),
            LobbyAction::Launch => {
                live.run(kind, |client| async move { client.launch_game(&game).await.map(|()| Outcome::Nothing) })
            }
            _ => unreachable!("act handles the actions outside a game"),
        }
    }

    /// Fetches the file the current game names, once per file (a failed fetch is a notice; it is tried again only
    /// when the game names another file).
    fn fetch_needed_file(&mut self) {
        let Some(live) = &self.live else { return };
        let Some(sha256) = self.state.file_needed().cloned() else {
            self.fetching = None;
            return;
        };
        if self.fetching.as_ref() == Some(&sha256) {
            return;
        }
        self.fetching = Some(sha256.clone());
        live.run(ActionKind::FetchFile, |client| async move {
            let data = client.download_file(&sha256).await?;
            Ok(Outcome::File { sha256, data: FileData::new(data), staging: None })
        });
    }

    /// Applies the finished actions and the pushed events to the state. Never blocks; call it once per UI frame.
    /// Returns whether the state changed.
    pub fn poll(&mut self) -> bool {
        let before = self.state.revision;
        let Some(live) = &mut self.live else { return false };
        let mut finished = Vec::new();
        while let Ok(done) = live.results.try_recv() {
            finished.push(done);
        }
        for done in finished {
            self.apply_result(done);
        }
        let Some(live) = &mut self.live else { return false };
        let mut items = Vec::new();
        if let Some(events) = &mut live.events {
            while items.len() < EVENTS_PER_POLL {
                match events.try_next() {
                    Some(item) => items.push(item),
                    None => break,
                }
            }
        }
        for item in items {
            self.apply_item(item);
        }
        self.fetch_needed_file();
        if let Some(live) = &mut self.live {
            if self.state.connection.account().is_some() {
                live.keep_token();
            }
        }
        self.state.revision != before
    }

    fn apply_result(&mut self, done: Done) {
        let Some(live) = &mut self.live else { return };
        if done.session.is_some_and(|session| session != live.session) {
            return;
        }
        let outcome = match done.result {
            Ok(outcome) => outcome,
            Err(error) => {
                let problem = LobbyProblem::from(error);
                match done.action {
                    ActionKind::SignIn | ActionKind::CreateAccount => {
                        self.state.set_connection(Connection::SignedOut);
                    }
                    ActionKind::Resume if problem.code().is_some() => {
                        // the token is refused (expired, revoked): forget it
                        live.remember.forget();
                        self.state.set_connection(Connection::SignedOut);
                    }
                    ActionKind::Resume => self.state.set_connection(Connection::Failed(problem.clone())),
                    _ => {}
                }
                self.notices.push_back(LobbyNotice::Refused { action: done.action, problem });
                return;
            }
        };
        match outcome {
            Outcome::Info(info) => {
                self.state.server = Some(info);
                self.state.touch();
            }
            Outcome::Session { account, events } => {
                live.events = Some(events);
                if live.keep {
                    live.keep_token();
                } else {
                    live.remember.forget();
                }
                self.state.set_connection(Connection::SignedIn { account });
                live.load_lists(ActionKind::Refresh, false, None, None);
            }
            Outcome::Lists(lists) => self.apply_lists(*lists),
            Outcome::Room { room, members } => self.state.enter_room(room, members),
            Outcome::LeftRoom(room) => self.state.leave_room(&room),
            Outcome::Friends(friends) => {
                self.state.friends = friends;
                self.state.touch();
            }
            Outcome::Games(games) => {
                self.state.games = games;
                self.state.touch();
            }
            Outcome::Staging(staging) => self.state.set_staging(*staging),
            Outcome::Entered(staging) => self.state.enter_game(*staging),
            Outcome::LeftGame(game) => self.state.leave_game(&game),
            Outcome::File { sha256, data, staging } => {
                self.state.files.insert(sha256, data);
                if let Some(staging) = staging {
                    self.state.set_staging(*staging);
                }
                self.state.touch();
            }
            Outcome::Whispered { to, text } => {
                if let Some(account) = self.state.connection.account() {
                    let from = UserSummary {
                        id: account.id.clone(),
                        name: account.name.clone(),
                        presence: Presence::Online,
                        room_id: self.state.room_id().cloned(),
                        game_id: self.state.game_id().cloned(),
                    };
                    let line = ChatLine { from, text, at: OffsetDateTime::now_utc(), scope: ChatScope::Whisper };
                    self.state.push_chat(ChatEntry::Line { place: ChatPlace::WhisperTo(to), line });
                }
            }
            Outcome::Nothing => {}
        }
    }

    fn apply_lists(&mut self, lists: Lists) {
        let state = &mut self.state;
        if let Some(info) = lists.info {
            state.server = Some(info);
        }
        state.rooms = lists.rooms;
        state.friends = lists.friends;
        state.games = lists.games;
        if let Some(current) = &mut state.room {
            if let Some(room) = state.rooms.iter().find(|room| room.id == current.room.id) {
                current.room = room.clone();
            }
        }
        match lists.room {
            Some((room, None)) => state.leave_room(&room),
            Some((room, Some(members))) => {
                if let Some(current) = state.room.as_mut().filter(|current| current.room.id == room) {
                    current.members = members;
                }
            }
            None => {}
        }
        match lists.staging {
            Some((game, None)) => state.leave_game(&game),
            Some((_, Some(staging))) => state.set_staging(staging),
            None => {}
        }
        state.touch();
    }

    fn apply_item(&mut self, item: EventItem) {
        let Some(live) = &mut self.live else { return };
        match item {
            EventItem::Event { event, .. } => {
                if let Some(notice) = self.state.apply_event(event) {
                    if matches!(notice, LobbyNotice::SessionEnded(_)) {
                        live.events = None;
                    }
                    self.notices.push_back(notice);
                }
            }
            EventItem::Reconnected => {
                if let Some(account) = self.state.connection.account().cloned() {
                    self.state.set_connection(Connection::SignedIn { account });
                }
            }
            EventItem::Disconnected(_) => {
                if let Connection::SignedIn { account } = &self.state.connection {
                    let account = account.clone();
                    self.state.set_connection(Connection::Reconnecting { account });
                }
            }
            EventItem::ResyncNeeded => {
                let (room, game) = (self.state.room_id().cloned(), self.state.game_id().cloned());
                live.load_lists(ActionKind::Resync, false, room, game);
            }
            EventItem::Ended(error) => {
                live.events = None;
                let signed_in = self.state.connection.account().is_some();
                self.state.clear_session();
                match error {
                    Some(error) => self.state.set_connection(Connection::Failed(error.into())),
                    None if signed_in => self.state.set_connection(Connection::SignedOut),
                    None => {}
                }
            }
        }
    }
}
