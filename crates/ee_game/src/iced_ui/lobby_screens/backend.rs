//! The Internet screens' seam to the lobby service (docs/progress/lobby-protocol-plan.md P3): what the screens read
//! ([`LobbyState`], a plain snapshot of the service's state in `ee_lobby_api` types), what they ask for
//! ([`LobbyAction`]) and what the service tells them once ([`LobbyNotice`], refusals with their [`ProblemCode`]).
//!
//! The shape follows `ee_net::lobby::LobbyService` (a typed state snapshot, an action enum, a notice queue polled
//! once a frame): the service implements [`LobbyBackend`] and the screens never see HTTP, tokens or events. The
//! adapter onto the original screens' models is `protocol.rs`; [`FakeBackend`] stands in for the service in tests.

use ee_lobby_api::{
    Account, ChatLine, CreateAccount, GameMode, GameSettings, GameSummary, Id, Identity, Launch, ProblemCode, Room,
    ServerInfo, SkillLevel, SlotPatch, Staging, UserSummary,
};
use ee_net::lobby::seats::{FileSeats, SeatError};
use ee_net::lobby::LanMember;

/// Where the client is with the service.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum Connection {
    /// `lobby.server` is empty: no Internet play (LAN only).
    #[default]
    NoServer,
    /// Fetching the server's info.
    Connecting,
    /// The server answered; nobody is signed in.
    SignedOut,
    /// A sign-in or account creation is under way.
    SigningIn,
    SignedIn,
    /// The server cannot be reached (it answered before, or never did).
    Unreachable,
}

/// The server's info and what it offers.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Server {
    pub info: ServerInfo,
    /// The server sends password resets by email (it has SMTP).
    pub email_reset: bool,
}

/// The room this client is in, with its members.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct CurrentRoom {
    pub room: Room,
    pub members: Vec<UserSummary>,
}

/// A chat line and, for a whisper this client sent, its receiver.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Chat {
    pub line: ChatLine,
    pub to: Option<UserSummary>,
    /// The line's number in the service's chat log, rising and kept while the line is shown (the log drops its
    /// oldest lines at its cap): `/clear` hides the lines below a number.
    pub seq: u64,
}

/// The service's state as the screens read it (cloned or borrowed once a frame).
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct LobbyState {
    pub connection: Connection,
    pub server: Option<Server>,
    /// The signed-in account.
    pub account: Option<Account>,
    /// The name of the account whose refresh token is stored ("remember password"): the login form's name.
    pub remembered: Option<String>,
    pub rooms: Vec<Room>,
    pub room: Option<CurrentRoom>,
    /// The room's chat and the whispers, oldest first.
    pub chat: Vec<Chat>,
    /// Friends with their presence (online or not).
    pub friends: Vec<UserSummary>,
    pub ignored: Vec<Id>,
    pub games: Vec<GameSummary>,
    /// The staging room this client is in (hosting or joined).
    pub staging: Option<Staging>,
    /// The staging room's chat, oldest first.
    pub staging_chat: Vec<Chat>,
    /// This client's build and data (what a joined game must match).
    pub identity: Option<Identity>,
    /// Present when the local game files support crossplay.
    pub duel: Option<std::sync::Arc<super::duel::Profile>>,
    /// The staging room's scenario or saved game once this client holds it (shared or fetched): its name and bytes.
    pub game_file: Option<(String, ee_net::lobby::FileData)>,
    /// The staging room's file being fetched by this client (its progress), until it is held.
    pub download: Option<ee_net::lobby::Download>,
    /// A LAN game's session (the LAN lobby, `lan_backend.rs`): this client by its LAN name, with no account.
    pub lan_member: Option<LanMember>,
}

impl LobbyState {
    /// Convert the simulation's human peers into account IDs. A partial or
    /// mismatched room must never cause a private line to become a broadcast.
    pub fn match_recipients(&self, peers: u16, local: u8, humans: usize) -> Vec<Id> {
        let Some(room) = &self.staging else { return Vec::new() };
        let mut players: Vec<_> = room
            .slots
            .iter()
            .filter(|s| s.kind == ee_lobby_api::SlotKind::Human)
            .filter_map(|slot| slot.user.as_ref())
            .collect();
        players.sort_by_key(|u| u.id != room.game.host.id);
        if players.len() != humans
            || humans > 16
            || local == 0
            || players.get(usize::from(local - 1)).map(|u| &u.id) != self.me()
        {
            return Vec::new();
        }
        players
            .into_iter()
            .enumerate()
            .filter_map(|(peer, user)| {
                (peers & (1 << peer) != 0 && Some(&user.id) != self.me()).then(|| user.id.clone())
            })
            .collect()
    }

    /// Deliver each lobby game line to the HUD once. A staging-room conversation
    /// from before the launch stays in staging, including after a reconnect.
    pub fn match_chat(&self, next: &mut u64, lines: &mut Vec<(String, String, bool)>) {
        let before = *next;
        let incoming = self.chat.iter().filter(|entry| {
            entry.line.scope == ee_lobby_api::ChatScope::Whisper
                && entry.to.is_none()
                && self.staging.as_ref().is_some_and(|room| {
                    room.slots.iter().any(|slot| slot.user.as_ref().is_some_and(|user| user.id == entry.line.from.id))
                })
        });
        let mut recent: Vec<_> = self.staging_chat.iter().chain(incoming).filter(|line| line.seq >= before).collect();
        recent.sort_by_key(|line| line.seq);
        for line in recent {
            *next = line.seq.saturating_add(1);
            let from = &line.line.from;
            if from.presence == ee_lobby_api::Presence::InGame && lines.len() < 32 {
                lines.push((from.name.clone(), line.line.text.clone(), self.me() == Some(&from.id)));
            }
        }
    }

    pub fn for_game(&self, game: &GameSummary) -> Option<&Identity> {
        super::duel::choose(self.identity.as_ref(), self.duel.as_deref(), game.identity.as_ref())
    }

    pub fn in_duel(&self) -> bool {
        self.staging.as_ref().and_then(|s| s.game.identity.as_ref()).is_some_and(super::duel::is_duel)
    }

    /// This client's id: the signed-in account's, or the LAN member's.
    pub fn me(&self) -> Option<&Id> {
        self.account.as_ref().map(|a| &a.id).or(self.lan_member.as_ref().map(|m| &m.id))
    }

    /// This client's name: the signed-in account's, or the LAN name.
    pub fn my_name(&self) -> Option<&str> {
        self.account.as_ref().map(|a| a.name.as_str()).or(self.lan_member.as_ref().map(|m| m.name.as_str()))
    }
}

/// A new game (the service adds the identity and the staging settings it starts from).
#[derive(Clone, PartialEq, Eq)]
pub struct HostGame {
    pub name: String,
    pub password: Option<String>,
    pub max_players: u8,
    pub skill: Option<SkillLevel>,
}

impl std::fmt::Debug for HostGame {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("HostGame")
            .field("name", &self.name)
            .field("password", &self.password.as_ref().map(|_| "***"))
            .field("max_players", &self.max_players)
            .field("skill", &self.skill)
            .finish()
    }
}

/// What the screens ask the service for. Passwords never reach a log: the variants that carry one redact it.
#[derive(Clone, PartialEq, Eq)]
pub enum LobbyAction {
    /// Reconnect after [`Connection::Unreachable`].
    Retry,
    SignIn {
        name: String,
        password: String,
        remember: bool,
    },
    Guest {
        name: String,
    },
    /// The form's account, its terms version accepted.
    CreateAccount(CreateAccount),
    SignOut,
    RefreshRooms,
    JoinRoom {
        room: Id,
        password: Option<String>,
    },
    CreateRoom {
        name: String,
        password: Option<String>,
    },
    SendChat(String),
    Whisper {
        to: Id,
        text: String,
    },
    Friend {
        user: Id,
        add: bool,
    },
    Ignore {
        user: Id,
        ignored: bool,
    },
    RefreshGames,
    HostGame(HostGame),
    HostDuel(HostGame),
    JoinGame {
        game: Id,
        password: Option<String>,
    },
    // the staging room
    SetSlot {
        index: u8,
        patch: SlotPatch,
    },
    /// A merge patch of the game's settings (the host's).
    SetSettings(GameSettings),
    SetReady(bool),
    Kick {
        user: Id,
        ban: bool,
    },
    StagingChat {
        text: String,
        team_only: bool,
    },
    /// The host plays a scenario or saved game: its bytes are uploaded and named in the settings, then the room is
    /// seated for `seats` (planned by the service from the room it changes: `ee_net::lobby::seats`).
    ShareFile {
        mode: GameMode,
        name: String,
        bytes: Vec<u8>,
        seats: Option<FileSeats>,
    },
    Launch,
    LeaveGame,
}

impl std::fmt::Debug for LobbyAction {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        let hidden = |p: &Option<String>| p.as_ref().map(|_| "***");
        match self {
            Self::SignIn { name, remember, .. } => {
                f.debug_struct("SignIn").field("name", name).field("remember", remember).finish()
            }
            Self::CreateAccount(account) => f.debug_tuple("CreateAccount").field(account).finish(),
            Self::JoinRoom { room, password } => {
                f.debug_struct("JoinRoom").field("room", room).field("password", &hidden(password)).finish()
            }
            Self::CreateRoom { name, password } => {
                f.debug_struct("CreateRoom").field("name", name).field("password", &hidden(password)).finish()
            }
            Self::JoinGame { game, password } => {
                f.debug_struct("JoinGame").field("game", game).field("password", &hidden(password)).finish()
            }
            Self::HostGame(game) => f.debug_tuple("HostGame").field(game).finish(),
            Self::HostDuel(game) => f.debug_tuple("HostDuel").field(game).finish(),
            Self::Retry => f.write_str("Retry"),
            Self::Guest { name } => f.debug_struct("Guest").field("name", name).finish(),
            Self::SignOut => f.write_str("SignOut"),
            Self::RefreshRooms => f.write_str("RefreshRooms"),
            Self::SendChat(text) => f.debug_tuple("SendChat").field(text).finish(),
            Self::Whisper { to, text } => f.debug_struct("Whisper").field("to", to).field("text", text).finish(),
            Self::Friend { user, add } => f.debug_struct("Friend").field("user", user).field("add", add).finish(),
            Self::Ignore { user, ignored } => {
                f.debug_struct("Ignore").field("user", user).field("ignored", ignored).finish()
            }
            Self::RefreshGames => f.write_str("RefreshGames"),
            Self::SetSlot { index, patch } => {
                f.debug_struct("SetSlot").field("index", index).field("patch", patch).finish()
            }
            Self::SetSettings(settings) => f.debug_tuple("SetSettings").field(settings).finish(),
            Self::SetReady(ready) => f.debug_tuple("SetReady").field(ready).finish(),
            Self::Kick { user, ban } => f.debug_struct("Kick").field("user", user).field("ban", ban).finish(),
            Self::StagingChat { text, team_only } => {
                f.debug_struct("StagingChat").field("text", text).field("team_only", team_only).finish()
            }
            Self::ShareFile { mode, name, bytes, seats } => f
                .debug_struct("ShareFile")
                .field("mode", mode)
                .field("name", name)
                .field("bytes", &bytes.len())
                .field("seats", seats)
                .finish(),
            Self::Launch => f.write_str("Launch"),
            Self::LeaveGame => f.write_str("LeaveGame"),
        }
    }
}

/// What the service tells the screens once.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum LobbyNotice {
    /// A refused action (or a lost session): its code and the server's detail, if any.
    Problem { code: ProblemCode, detail: Option<String> },
    /// The host's share of a scenario or saved game was refused.
    ShareRefused(ShareRefusal),
    /// The account was created (it is signed in next).
    AccountCreated,
    /// The host removed this client from its game.
    RemovedFromGame { banned: bool },
    /// The game starts: the game's own launch takes it from here.
    Launch(Launch),
}

/// Why a share of a scenario or saved game failed.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum ShareRefusal {
    /// The file cannot seat the room's people (a seated player missing from the saved game, more people than the
    /// scenario's players).
    Seats(SeatError),
    /// The room changed under the share's seats twice (players joined meanwhile).
    RoomChanged,
    /// The server refused the upload or the settings: its code and detail.
    Problem { code: ProblemCode, detail: Option<String> },
}

/// The lobby service as the screens see it.
pub trait LobbyBackend {
    /// The current state.
    fn state(&self) -> &LobbyState;
    /// Ask for something; the outcome comes back in the state or as a notice.
    fn send(&mut self, action: LobbyAction);
    /// The notices since the last poll (once a frame).
    fn poll(&mut self) -> Vec<LobbyNotice>;
}

/// A backend for tests: its state is set by hand, its actions recorded, its notices queued.
#[derive(Debug, Default)]
pub struct FakeBackend {
    pub state: LobbyState,
    pub sent: Vec<LobbyAction>,
    pub notices: Vec<LobbyNotice>,
}

impl LobbyBackend for FakeBackend {
    fn state(&self) -> &LobbyState {
        &self.state
    }

    fn send(&mut self, action: LobbyAction) {
        self.sent.push(action);
    }

    fn poll(&mut self) -> Vec<LobbyNotice> {
        std::mem::take(&mut self.notices)
    }
}

impl<B: LobbyBackend + ?Sized> LobbyBackend for Box<B> {
    fn state(&self) -> &LobbyState {
        (**self).state()
    }

    fn send(&mut self, action: LobbyAction) {
        (**self).send(action);
    }

    fn poll(&mut self) -> Vec<LobbyNotice> {
        (**self).poll()
    }
}

/// No service installed (`lobby.server` empty, or no client yet): the screens show "disconnected".
#[derive(Debug, Default)]
pub struct NoService(LobbyState);

impl LobbyBackend for NoService {
    fn state(&self) -> &LobbyState {
        &self.0
    }

    fn send(&mut self, _: LobbyAction) {}

    fn poll(&mut self) -> Vec<LobbyNotice> {
        Vec::new()
    }
}
