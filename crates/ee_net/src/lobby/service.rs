//! [`LobbyService`]: the lobby client on the game's runtime, driven from the UI thread. Actions run as tasks on the
//! runtime and send their results back over a channel; [`LobbyService::poll`] applies them and the event stream's
//! items to the [`LobbyState`] without blocking.

use std::collections::VecDeque;
use std::future::Future;
use std::net::{IpAddr, Ipv4Addr, SocketAddr};
use std::sync::atomic::{AtomicU64, Ordering};
use std::sync::Arc;
use std::time::{Duration, Instant};

use ee_lobby_api::event::RemovalReason;
use ee_lobby_api::game::GameListQuery;
use ee_lobby_api::{
    Account, ChatLine, ChatScope, GameChatText, GameSettings, GameSummary, Id, JoinGame, Launch, LobbySettings,
    Presence, ProblemCode, Room, ServerInfo, Sha256, Staging, UserSummary,
};
use ee_lobby_client::client::{ClientError, EventItem, EventStream, LobbyClient};
use ee_lobby_pocket::{PocketConfig, PocketLobby, StartError};
use time::OffsetDateTime;
use tokio::runtime::Handle;
use tokio::sync::{mpsc, watch};
use url::Url;

use super::action::{ActionKind, FileData, LobbyAction, LobbyNotice, LobbyProblem};
use super::discovery::Advertiser;
use super::lan::{self, LanHost, LanJoinRequest, LanMember, LanSetup};
use super::remember::RememberStore;
use super::seats::seat_room;
use super::state::{ChatEntry, ChatPlace, Connection, LobbyState};
use crate::runtime::NetHandle;

/// The most event-stream items applied in one poll (the rest wait for the next frame).
const EVENTS_PER_POLL: usize = 512;
/// LAN mode: how long a LAN game's event stream may stay lost before the game is given up (the host is gone).
const LAN_STREAM_GRACE: Duration = Duration::from_secs(15);

/// What a finished task hands back to the UI thread.
enum Outcome {
    Info(ServerInfo),
    Session {
        account: Account,
        events: EventStream,
    },
    /// LAN mode: in a LAN game (hosted or joined).
    Lan {
        member: LanMember,
        events: EventStream,
        staging: Box<Staging>,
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
    result: Result<Outcome, LobbyProblem>,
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
    /// A leave or dissolve of the current game that is not answered yet.
    leaving: Option<Leaving>,
    /// LAN mode's part (`None`: the Internet service).
    lan: Option<LanPart>,
}

/// The player gave the seat up and waits for the lobby's answer. What a reload says about the game meanwhile no longer
/// counts: the lobby may have forgotten the player already.
///
/// A kick, and a host who dissolves the game under a joiner, can bring the same `Unauthorized` just before the event
/// that says why. That one still becomes a notice (`Refused` for `Resync`), because the client can't tell yet; the
/// LAN screens drop it. A test of a kick that fails on such a notice has met this, not a new fault.
struct Leaving {
    /// The session the leave belongs to: with the session's end it is over too.
    session: u64,
    /// A reload's answer was passed over: ask again if the leave is refused.
    missed: bool,
}

/// LAN mode: the setup and the hosted game's pocket lobby and announcement.
struct LanPart {
    setup: LanSetup,
    net: NetHandle,
    pocket: Option<PocketLobby>,
    advertiser: Option<Advertiser>,
    /// The pocket lobby's summary changes.
    changes: Option<watch::Receiver<u64>>,
    /// The staging revision last announced.
    announced: Option<u64>,
    /// Since when the LAN game's event stream is lost.
    lost_since: Option<Instant>,
}

impl LanPart {
    fn new(setup: LanSetup, net: NetHandle) -> Self {
        Self { setup, net, pocket: None, advertiser: None, changes: None, announced: None, lost_since: None }
    }

    /// Ends the hosted game (joiners are told) and its announcement.
    fn stop(&mut self) {
        self.advertiser = None;
        self.changes = None;
        self.announced = None;
        self.lost_since = None;
        if let Some(mut pocket) = self.pocket.take() {
            pocket.shutdown();
        }
    }

    /// Starts announcing the hosted game (when discovery is set up; a failure is said on stderr: Direct Connect
    /// still reaches the game).
    fn advertise(&mut self) {
        let (Some(pocket), Some(config)) = (&self.pocket, &self.setup.discovery) else { return };
        let Some(summary) = pocket.summary() else { return };
        let announce = lan::announce(summary, pocket.staging().as_ref(), pocket.port());
        match Advertiser::start(&self.net, config, announce) {
            Ok(advertiser) => self.advertiser = Some(advertiser),
            Err(error) => eprintln!("lan: the game cannot be announced on {}: {error}", config.listen),
        }
        self.changes = Some(pocket.changes());
    }

    /// Announces the hosted game again when its summary or its staging (`revision`) changed; withdraws it once it
    /// has ended.
    fn announce_changes(&mut self, revision: Option<u64>) {
        let (Some(pocket), Some(advertiser)) = (&self.pocket, &mut self.advertiser) else { return };
        let changed = self.changes.as_mut().is_some_and(|changes| changes.has_changed().unwrap_or(false));
        if !changed && revision == self.announced {
            return;
        }
        if let Some(changes) = &mut self.changes {
            changes.borrow_and_update();
        }
        self.announced = revision;
        match pocket.summary() {
            Some(summary) => {
                let staging = pocket.staging();
                if let Err(error) = advertiser.update(lan::announce(summary, staging.as_ref(), pocket.port())) {
                    eprintln!("lan: the game cannot be announced: {error}");
                }
            }
            None => self.advertiser = None,
        }
    }
}

impl Live {
    fn spawn<F, Fut>(&self, action: ActionKind, session: Option<u64>, call: F)
    where
        F: FnOnce(LobbyClient) -> Fut,
        Fut: Future<Output = Result<Outcome, ClientError>> + Send + 'static,
    {
        self.spawn_task(action, session, call);
    }

    /// [`Self::spawn`] of a task that fails with the service's own problems too.
    fn spawn_task<F, Fut, E>(&self, action: ActionKind, session: Option<u64>, call: F)
    where
        F: FnOnce(LobbyClient) -> Fut,
        Fut: Future<Output = Result<Outcome, E>> + Send + 'static,
        E: Into<LobbyProblem>,
    {
        let future = call(self.client.clone());
        let sender = self.sender.clone();
        self.runtime.spawn(async move {
            let result = future.await.map_err(Into::into);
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

    /// Starts a LAN game's session on `client` (LAN mode; after [`Live::end_lan`]).
    fn begin_lan(&mut self, client: LobbyClient) {
        self.server = client.server().clone();
        self.client = client;
    }

    /// Ends the LAN game's session (LAN mode): the stream closes, the client leaves, a hosted game ends.
    fn end_lan(&mut self) {
        let Some(lan) = &mut self.lan else { return };
        lan.stop();
        self.session = self.session.wrapping_add(1);
        self.events = None;
        let old = self.client.clone();
        if old.is_signed_in() {
            self.runtime.spawn(async move {
                let _ = old.sign_out().await;
            });
        }
    }

    /// Reloads the lists (and the current room's members and game's staging).
    fn load_lists(&self, action: ActionKind, info: bool, room: Option<Id>, game: Option<Id>) {
        if self.lan.is_some() {
            // a pocket lobby has no rooms, friends or game list: only the game's staging
            return self.run(action, move |client| async move {
                let staging = match game {
                    Some(id) => Some((id.clone(), gone_is_none(client.staging(&id).await)?)),
                    None => None,
                };
                let info = if info { Some(client.server_info().await?) } else { None };
                let (rooms, friends, games, room) = (Vec::new(), Vec::new(), Vec::new(), None);
                Ok(Outcome::Lists(Box::new(Lists { info, rooms, friends, games, room, staging })))
            });
        }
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

/// LAN mode: hosts `host`'s game. The pocket lobby starts at once (a refused configuration or a taken port is the
/// action's refusal); the host's client takes its host session, loads the staging room and opens the event stream
/// on the runtime; discovery announces the game.
fn host_lan(live: &mut Live, state: &mut LobbyState, host: LanHost) -> Result<(), LobbyProblem> {
    let Some(lan) = &live.lan else { return Err(LobbyProblem::NotConfigured) };
    let password = host.password.map(|password| password.expose().to_owned()).filter(|p| !p.is_empty());
    let config = PocketConfig {
        bind: lan.setup.lobby_bind,
        game_name: host.game_name,
        host_name: host.name,
        password,
        max_players: host.max_players,
        identity: host.identity,
        settings: host.settings,
        game_ports: lan.setup.game_ports,
        limits: lan.setup.limits.clone(),
    };
    // the previous game (hosted or joined) ends before the port is bound again
    live.end_lan();
    state.clear_session();
    state.set_connection(Connection::SignedOut);
    let pocket = PocketLobby::start(config, &live.runtime).map_err(|error| match error {
        StartError::Config(why) => LobbyProblem::Invalid(why),
        StartError::Io(error) => LobbyProblem::Network(format!("the LAN lobby cannot listen: {error}")),
    })?;
    let client = LobbyClient::for_lan(pocket.url(), live.client_version.clone()).map_err(LobbyProblem::from)?;
    client.use_lan_session(&pocket.host_session());
    let game = pocket.game_id().clone();
    live.begin_lan(client);
    if let Some(lan) = &mut live.lan {
        lan.pocket = Some(pocket);
        lan.advertise();
    }
    state.set_connection(Connection::SigningIn);
    live.run(ActionKind::HostLan, |client| async move {
        let member = client.lan_member().ok_or(ClientError::NotSignedIn)?;
        let staging = client.staging(&game).await?;
        Ok(Outcome::Lan { member, events: client.events(), staging: Box::new(staging) })
    });
    Ok(())
}

/// LAN mode: joins the game at `request.lobby` by LAN name, then the game itself; a refused game join leaves the
/// pocket lobby again.
fn join_lan(live: &mut Live, state: &mut LobbyState, request: LanJoinRequest) -> Result<(), LobbyProblem> {
    let client = LobbyClient::for_lan(request.lobby, live.client_version.clone()).map_err(LobbyProblem::from)?;
    live.end_lan();
    live.begin_lan(client);
    state.clear_session();
    state.set_connection(Connection::SigningIn);
    let LanJoinRequest { name, password, identity, .. } = request;
    live.run(ActionKind::JoinLan, |client| async move {
        let password = password.map(|password| password.expose().to_owned()).filter(|p| !p.is_empty());
        let session = client.lan_join(&name, password.as_deref()).await?;
        let join = JoinGame { password, identity, observer: false };
        match client.join_game(&session.game_id, &join).await {
            Ok(staging) => {
                let member = client.lan_member().ok_or(ClientError::NotSignedIn)?;
                Ok(Outcome::Lan { member, events: client.events(), staging: Box::new(staging) })
            }
            Err(error) => {
                let _ = client.sign_out().await;
                Err(error)
            }
        }
    });
    Ok(())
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
    /// The fetch's bytes received and size (`u64::MAX`: not known), shared with its task.
    progress: Arc<(AtomicU64, AtomicU64)>,
}

impl std::fmt::Debug for LobbyService {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("LobbyService")
            .field("server", &self.live.as_ref().map(|live| live.server.as_str()))
            .field("connection", &self.state.connection)
            .finish_non_exhaustive()
    }
}

/// A concurrently dissolved game has no remaining membership. Preserve
/// genuine permission and transport errors so the caller can resync.
fn departure(game: Id, left: Result<(), ClientError>) -> Result<Outcome, ClientError> {
    match left {
        Err(e) if e.code() != Some(ProblemCode::NotFound) => Err(e),
        _ => Ok(Outcome::LeftGame(game)),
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
            leaving: None,
            lan: None,
        };
        live.spawn(ActionKind::ServerInfo, None, |client| async move { client.server_info().await.map(Outcome::Info) });
        let mut live = live;
        let mut state = LobbyState::new(Connection::SignedOut);
        if let Some(token) = live.remember.load(&live.server) {
            resume(&mut live, &mut state, token);
        }
        Self { state, notices: VecDeque::new(), live: Some(live), fetching: None, progress: Arc::default() }
    }

    /// The service from `config.yaml`'s `lobby` block (see [`super::settings::read`]).
    pub fn from_config(client_version: &str, runtime: &NetHandle, remember: RememberStore) -> Self {
        Self::new(&super::settings::read(), client_version, runtime, remember)
    }

    /// The LAN mode (docs/progress/lan-on-lobby-protocol-plan.md L4, `super::lan`): no server and no account. The
    /// service waits [`Connection::SignedOut`] until [`LobbyAction::HostLan`] starts a pocket lobby on `runtime`
    /// (`setup`'s address and game ports) and signs this client in with its host session, or
    /// [`LobbyAction::JoinLan`] joins another host's by LAN name; it is then [`Connection::InLan`] and the staging,
    /// game and launch actions work as on the Internet. Leaving (the host's leave dissolves the game), a kick or
    /// the game's end take it back to `SignedOut`. The account and room actions are refused (`NotConfigured`).
    pub fn lan(client_version: &str, runtime: &NetHandle, setup: LanSetup) -> Self {
        let home = SocketAddr::new(IpAddr::V4(Ipv4Addr::LOCALHOST), setup.lobby_bind.port());
        let server = lan::found_lobby_url(home);
        let client = match LobbyClient::for_lan(server.clone(), client_version) {
            Ok(client) => client,
            Err(error) => {
                eprintln!("lobby: {error}: LAN play is off");
                return Self::disabled();
            }
        };
        let (sender, results) = mpsc::unbounded_channel();
        let live = Live {
            settings: super::settings::lan_only(),
            server,
            client_version: client_version.to_owned(),
            client,
            runtime: runtime.inner().clone(),
            sender,
            results,
            events: None,
            remember: RememberStore::none(),
            keep: false,
            remembered: None,
            session: 0,
            leaving: None,
            lan: Some(LanPart::new(setup, runtime.clone())),
        };
        Self {
            state: LobbyState::new(Connection::SignedOut),
            notices: VecDeque::new(),
            live: Some(live),
            fetching: None,
            progress: Arc::default(),
        }
    }

    /// Whether this is the LAN mode's service ([`LobbyService::lan`]).
    pub fn is_lan(&self) -> bool {
        self.live.as_ref().is_some_and(|live| live.lan.is_some())
    }

    /// LAN mode: the hosted game's pocket lobby address (`None`: not hosting).
    pub fn hosted_lobby(&self) -> Option<SocketAddr> {
        let pocket = self.live.as_ref()?.lan.as_ref()?.pocket.as_ref()?;
        Some(pocket.local_addr())
    }

    /// No Internet play.
    pub fn disabled() -> Self {
        Self {
            state: LobbyState::new(Connection::Disabled),
            notices: VecDeque::new(),
            live: None,
            fetching: None,
            progress: Arc::default(),
        }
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
        let lan_mode = live.lan.is_some();
        match action {
            LobbyAction::HostLan(_) | LobbyAction::JoinLan(_) if !lan_mode => {
                refuse(&mut self.notices, kind, LobbyProblem::NotConfigured)
            }
            LobbyAction::SignIn { .. }
            | LobbyAction::Guest { .. }
            | LobbyAction::CreateAccount { .. }
            | LobbyAction::Resume
                if lan_mode =>
            {
                refuse(&mut self.notices, kind, LobbyProblem::NotConfigured)
            }
            LobbyAction::HostLan(host) => {
                if let Err(problem) = host_lan(live, &mut self.state, host) {
                    refuse(&mut self.notices, kind, problem);
                }
            }
            LobbyAction::JoinLan(request) => {
                if let Err(problem) = join_lan(live, &mut self.state, request) {
                    refuse(&mut self.notices, kind, problem);
                }
            }
            LobbyAction::SignOut if lan_mode => {
                live.end_lan();
                self.state.clear_session();
                self.state.set_connection(Connection::SignedOut);
            }
            LobbyAction::Guest { name } => {
                live.new_session(false);
                self.state.clear_session();
                self.state.set_connection(Connection::SigningIn);
                live.run(kind, |client| async move {
                    let account = client.sign_in_guest(&name).await?;
                    Ok(Outcome::Session { account, events: client.events() })
                });
            }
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
    fn act_in_game(live: &mut Live, action: LobbyAction, game: Id) {
        let kind = action.kind();
        let staged = |staging: Staging| Outcome::Staging(Box::new(staging));
        match action {
            LobbyAction::LeaveGame => {
                live.leaving = Some(Leaving { session: live.session, missed: false });
                live.run(kind, |client| async move {
                    let left = client.leave_game(&game).await;
                    departure(game, left)
                });
            }
            LobbyAction::Dissolve => {
                live.leaving = Some(Leaving { session: live.session, missed: false });
                live.run(kind, |client| async move {
                    let left = client.dissolve_game(&game).await;
                    departure(game, left)
                });
            }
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
            LobbyAction::ShareFile { mode, name, data, seats } => {
                live.spawn_task(kind, Some(live.session), |client| async move {
                    let sha256 = client.upload_file(&game, data.0.to_vec()).await?;
                    let patch = GameSettings {
                        mode: Some(mode),
                        file: Some(sha256.clone()),
                        file_name: Some(name),
                        ..GameSettings::default()
                    };
                    let mut staging = client.update_settings(&game, &patch).await?;
                    if let Some(seats) = &seats {
                        staging = seat_room(&client, &game, seats, staging).await?;
                    }
                    Ok::<_, LobbyProblem>(Outcome::File { sha256, data, staging: Some(Box::new(staging)) })
                })
            }
            LobbyAction::Launch => {
                live.run(kind, |client| async move { client.launch_game(&game).await.map(|()| Outcome::Nothing) })
            }
            _ => unreachable!("act handles the actions outside a game"),
        }
    }

    /// Fetches the file the current game names, once per file (a failed fetch is a notice; it is tried again only
    /// when the game names another file).
    fn fetch_needed_file(&mut self) {
        if self.live.is_none() {
            return;
        }
        let Some(sha256) = self.state.file_needed().cloned() else {
            self.fetching = None;
            if self.state.download.take().is_some() {
                self.state.touch();
            }
            return;
        };
        if self.fetching.as_ref() == Some(&sha256) {
            self.show_progress(&sha256);
            return;
        }
        self.fetching = Some(sha256.clone());
        let progress = Arc::new((AtomicU64::new(0), AtomicU64::new(u64::MAX)));
        self.progress = progress.clone();
        self.show_progress(&sha256);
        let Some(live) = &self.live else { return };
        live.run(ActionKind::FetchFile, |client| async move {
            let shown = |received, total: Option<u64>| {
                progress.1.store(total.unwrap_or(u64::MAX), Ordering::Relaxed);
                progress.0.store(received, Ordering::Relaxed);
            };
            let data = client.download_file_with_progress(&sha256, shown).await?;
            Ok(Outcome::File { sha256, data: FileData::new(data), staging: None })
        });
    }

    /// The fetch of `file` as the state shows it (a change touches the state).
    fn show_progress(&mut self, file: &Sha256) {
        let total = self.progress.1.load(Ordering::Relaxed);
        let download = super::state::Download {
            file: file.clone(),
            received: self.progress.0.load(Ordering::Relaxed),
            total: (total != u64::MAX).then_some(total),
        };
        if self.state.download.as_ref() != Some(&download) {
            self.state.download = Some(download);
            self.state.touch();
        }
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
        let session = live.session;
        for item in items {
            // an item that ended the session (a LAN game's end) drops the rest of the old stream's
            if self.live.as_ref().is_some_and(|live| live.session != session) {
                break;
            }
            self.apply_item(item);
        }
        self.fetch_needed_file();
        if let Some(live) = &mut self.live {
            if self.state.connection.account().is_some() {
                live.keep_token();
            }
        }
        self.poll_lan();
        self.state.revision != before
    }

    /// LAN mode, once a poll: the hosted game's announcement follows its changes, and a game whose stream stayed
    /// lost for [`LAN_STREAM_GRACE`] is given up (its host is gone).
    fn poll_lan(&mut self) {
        let Some(live) = &mut self.live else { return };
        let revision = self.state.staging.as_ref().map(|staging| staging.revision);
        let Some(lan) = &mut live.lan else { return };
        lan.announce_changes(revision);
        if lan.lost_since.is_some_and(|since| since.elapsed() >= LAN_STREAM_GRACE) {
            if let Some(game) = self.state.game_id().cloned() {
                self.notices.push_back(LobbyNotice::RemovedFromGame { game, reason: RemovalReason::HostLeft });
            }
            self.end_lan_session();
        }
    }

    /// LAN mode: out of the LAN game, waiting for the next.
    fn end_lan_session(&mut self) {
        let Some(live) = &mut self.live else { return };
        live.end_lan();
        self.state.clear_session();
        self.state.set_connection(Connection::SignedOut);
    }

    fn apply_result(&mut self, mut done: Done) {
        let Some(live) = &mut self.live else { return };
        if done.session.is_some_and(|session| session != live.session) {
            return;
        }
        match done.action {
            ActionKind::LeaveGame | ActionKind::Dissolve => {
                let missed = live.leaving.take().is_some_and(|leaving| leaving.missed);
                if missed && done.result.is_err() {
                    // still in the game: what was passed over is asked for again
                    let (room, game) = (self.state.room_id().cloned(), self.state.game_id().cloned());
                    live.load_lists(ActionKind::Resync, false, room, game);
                }
            }
            ActionKind::Resync | ActionKind::Refresh => {
                let session = live.session;
                if let Some(leaving) = live.leaving.as_mut().filter(|leaving| leaving.session == session) {
                    if live.lan.is_some() {
                        // a pocket lobby's reload is about the game alone, and it knows no player who left
                        leaving.missed = true;
                        return;
                    }
                    if let Ok(Outcome::Lists(lists)) = &mut done.result {
                        leaving.missed |= lists.staging.take().is_some();
                    }
                }
            }
            _ => {}
        }
        let outcome = match done.result {
            Ok(outcome) => outcome,
            Err(problem) => {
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
                    ActionKind::HostLan | ActionKind::JoinLan => {
                        live.end_lan();
                        self.state.clear_session();
                        self.state.set_connection(Connection::SignedOut);
                    }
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
            Outcome::Lan { member, events, staging } => {
                live.events = Some(events);
                self.state.set_connection(Connection::InLan { member });
                self.state.enter_game(*staging);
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
            Outcome::LeftGame(game) => {
                self.state.leave_game(&game);
                // a LAN session is its one game's
                if live.lan.is_some() {
                    self.end_lan_session();
                }
            }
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

    /// LAN mode: one item of the LAN game's stream. The session ends with the game: removed (left, kicked,
    /// dissolved), the session ended, or the stream ended.
    fn apply_lan_item(&mut self, item: EventItem) {
        let Some(live) = &mut self.live else { return };
        let Some(lan) = &mut live.lan else { return };
        match item {
            EventItem::Event { event, .. } => {
                if let Some(notice) = self.state.apply_event(event) {
                    let over = matches!(notice, LobbyNotice::RemovedFromGame { .. } | LobbyNotice::SessionEnded(_));
                    self.notices.push_back(notice);
                    if over {
                        self.end_lan_session();
                    }
                }
            }
            EventItem::Opened => {
                // the staging room was loaded before the stream opened: a change in between came in no event
                lan.lost_since = None;
                let game = self.state.game_id().cloned();
                live.load_lists(ActionKind::Resync, false, None, game);
            }
            EventItem::Reconnected => lan.lost_since = None,
            EventItem::Disconnected(_) => {
                lan.lost_since.get_or_insert_with(Instant::now);
            }
            EventItem::ResyncNeeded => {
                let game = self.state.game_id().cloned();
                live.load_lists(ActionKind::Resync, false, None, game);
            }
            EventItem::Ended(_) => {
                if let Some(game) = self.state.game_id().cloned() {
                    self.notices.push_back(LobbyNotice::RemovedFromGame { game, reason: RemovalReason::HostLeft });
                }
                self.end_lan_session();
            }
        }
    }

    fn apply_item(&mut self, item: EventItem) {
        if self.is_lan() {
            return self.apply_lan_item(item);
        }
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
            EventItem::Opened | EventItem::Reconnected => {
                let first = matches!(item, EventItem::Opened);
                if let Some(account) = self.state.connection.account().cloned() {
                    self.state.set_connection(Connection::SignedIn { account });
                }
                if first {
                    // (what changed since the lists were loaded came in no event)
                    let (room, game) = (self.state.room_id().cloned(), self.state.game_id().cloned());
                    live.load_lists(ActionKind::Resync, false, room, game);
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

#[cfg(test)]
#[path = "service_tests.rs"]
mod tests;
