//! What the player asks of the lobby ([`LobbyAction`]) and what the lobby tells the player outside the state
//! ([`LobbyNotice`]: refusals, removal from a game, the end of the session).

use std::fmt;
use std::sync::Arc;

use ee_lobby_api::event::{RemovalReason, SessionEndReason};
use ee_lobby_api::game::GameListQuery;
use ee_lobby_api::{
    CreateAccount, CreateGame, CreateRoom, GameMode, GameSettings, Id, JoinGame, ProblemCode, Report, SlotPatch,
};
#[cfg(not(target_arch = "wasm32"))]
use ee_lobby_client::client::ClientError;

#[cfg(not(target_arch = "wasm32"))]
use super::lan::{LanHost, LanJoinRequest};

/// A password, never printed (`Debug` shows `***`).
#[derive(Clone, PartialEq, Eq)]
pub struct Secret(String);

impl Secret {
    pub fn new(text: impl Into<String>) -> Self {
        Self(text.into())
    }

    /// The text, for the request that sends it.
    pub fn expose(&self) -> &str {
        &self.0
    }
}

impl fmt::Debug for Secret {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str("***")
    }
}

impl From<&str> for Secret {
    fn from(text: &str) -> Self {
        Self::new(text)
    }
}

impl From<String> for Secret {
    fn from(text: String) -> Self {
        Self(text)
    }
}

/// A scenario's or saved game's bytes (`Debug` shows only the length).
#[derive(Clone, PartialEq, Eq)]
pub struct FileData(pub Arc<[u8]>);

impl FileData {
    pub fn new(bytes: impl Into<Arc<[u8]>>) -> Self {
        Self(bytes.into())
    }

    pub fn bytes(&self) -> &[u8] {
        &self.0
    }
}

impl fmt::Debug for FileData {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "FileData({} bytes)", self.0.len())
    }
}

/// Everything the player can do in the lobby. Each runs asynchronously; its result updates the state, and a refusal
/// becomes a [`LobbyNotice::Refused`]. Room and game actions act on the current room and game.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum LobbyAction {
    /// Signs in with a password; `remember` keeps the refresh token (never the password) for the next start.
    SignIn {
        name: String,
        password: Secret,
        remember: bool,
    },
    /// A temporary Internet session on a lobby offering guest play.
    Guest {
        name: String,
    },
    /// Creates an account and signs in with it.
    CreateAccount {
        request: CreateAccount,
        remember: bool,
    },
    /// Signs in again with the remembered refresh token (after a failed start-up resume).
    Resume,
    /// Signs out and forgets the remembered token.
    SignOut,
    /// Reloads the server info, rooms, friends and the game list.
    Refresh,
    /// Loads the server info again (after it could not be reached; no session needed).
    LoadServerInfo,
    /// Creates a room and enters it.
    CreateRoom(CreateRoom),
    /// Enters a room (leaving the current one).
    JoinRoom {
        room: Id,
        password: Option<Secret>,
    },
    /// Leaves the current room.
    LeaveRoom,
    /// Says a line in the current room.
    Chat(String),
    /// Whispers to a user.
    Whisper {
        to: Id,
        text: String,
    },
    AddFriend(Id),
    RemoveFriend(Id),
    Ignore(Id),
    Unignore(Id),
    Report(Report),
    /// Reloads the game list with a filter.
    ListGames(GameListQuery),
    /// Hosts a game and enters its staging room.
    Host(CreateGame),
    /// Joins a game and enters its staging room.
    Join {
        game: Id,
        request: JoinGame,
    },
    /// Leaves the current game.
    LeaveGame,
    /// The host ends the current game.
    Dissolve,
    /// The host removes a player (and with `ban` keeps them out).
    Kick {
        user: Id,
        ban: bool,
    },
    SetReady(bool),
    /// Changes a slot (the host any, a player their own team and colour).
    UpdateSlot {
        slot: u8,
        patch: SlotPatch,
    },
    /// The host changes the settings (see `LobbyClient::update_settings`).
    UpdateSettings(GameSettings),
    /// The host plays a scenario or a saved game: the file is uploaded, then named in the settings with `mode`
    /// (every other player fetches it by itself: [`LobbyState::file_needed`](super::LobbyState::file_needed)).
    ShareFile {
        mode: GameMode,
        name: String,
        data: FileData,
        /// The seats the file gives (`None`: the room's slots stay): the slot patches are planned from the room
        /// the settings change returns, and once more from a fresh read when one is refused (someone joined
        /// meanwhile; [`LobbyProblem::SeatsChanged`] when that fails too).
        seats: Option<super::seats::FileSeats>,
    },
    /// Says a line in the staging room, to all or to the team.
    GameChat {
        text: String,
        team_only: bool,
    },
    /// The host starts the game; the launch arrives as `LobbyState::launch`.
    Launch,
    /// LAN mode: hosts a LAN game (starts the pocket lobby, signs in to it, announces it on discovery).
    #[cfg(not(target_arch = "wasm32"))]
    HostLan(LanHost),
    /// LAN mode: joins a found or typed LAN game by LAN name.
    #[cfg(not(target_arch = "wasm32"))]
    JoinLan(LanJoinRequest),
}

/// Which action (or which of the service's own calls) a result belongs to.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum ActionKind {
    SignIn,
    CreateAccount,
    Resume,
    SignOut,
    Refresh,
    /// The server info, loaded at start.
    ServerInfo,
    /// The reload after events were lost.
    Resync,
    CreateRoom,
    JoinRoom,
    LeaveRoom,
    Chat,
    Whisper,
    AddFriend,
    RemoveFriend,
    Ignore,
    Unignore,
    Report,
    ListGames,
    Host,
    Join,
    LeaveGame,
    Dissolve,
    Kick,
    SetReady,
    UpdateSlot,
    UpdateSettings,
    ShareFile,
    /// The fetch of the file the current game names (the service's own, see `LobbyState::file_needed`).
    FetchFile,
    GameChat,
    Launch,
    HostLan,
    JoinLan,
}

impl LobbyAction {
    pub fn kind(&self) -> ActionKind {
        match self {
            Self::SignIn { .. } | Self::Guest { .. } => ActionKind::SignIn,
            Self::CreateAccount { .. } => ActionKind::CreateAccount,
            Self::Resume => ActionKind::Resume,
            Self::SignOut => ActionKind::SignOut,
            Self::Refresh => ActionKind::Refresh,
            Self::LoadServerInfo => ActionKind::ServerInfo,
            Self::CreateRoom(_) => ActionKind::CreateRoom,
            Self::JoinRoom { .. } => ActionKind::JoinRoom,
            Self::LeaveRoom => ActionKind::LeaveRoom,
            Self::Chat(_) => ActionKind::Chat,
            Self::Whisper { .. } => ActionKind::Whisper,
            Self::AddFriend(_) => ActionKind::AddFriend,
            Self::RemoveFriend(_) => ActionKind::RemoveFriend,
            Self::Ignore(_) => ActionKind::Ignore,
            Self::Unignore(_) => ActionKind::Unignore,
            Self::Report(_) => ActionKind::Report,
            Self::ListGames(_) => ActionKind::ListGames,
            Self::Host(_) => ActionKind::Host,
            Self::Join { .. } => ActionKind::Join,
            Self::LeaveGame => ActionKind::LeaveGame,
            Self::Dissolve => ActionKind::Dissolve,
            Self::Kick { .. } => ActionKind::Kick,
            Self::SetReady(_) => ActionKind::SetReady,
            Self::UpdateSlot { .. } => ActionKind::UpdateSlot,
            Self::UpdateSettings(_) => ActionKind::UpdateSettings,
            Self::ShareFile { .. } => ActionKind::ShareFile,
            Self::GameChat { .. } => ActionKind::GameChat,
            Self::Launch => ActionKind::Launch,
            #[cfg(not(target_arch = "wasm32"))]
            Self::HostLan(_) => ActionKind::HostLan,
            #[cfg(not(target_arch = "wasm32"))]
            Self::JoinLan(_) => ActionKind::JoinLan,
        }
    }
}

/// Why something failed, as the screens explain it.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum LobbyProblem {
    /// The server refused; `code` picks the screen's message.
    Refused { code: ProblemCode, detail: Option<String> },
    /// The request breaks the protocol's limits (a name too short, a line too long); it was not sent.
    Invalid(String),
    /// The server cannot be reached, or the connection failed.
    Network(String),
    /// The server answered something the client cannot read.
    Server(String),
    /// The action needs a session.
    NotSignedIn,
    /// No lobby server is configured (LAN only), or the action is not one of the service's mode (an account's in
    /// LAN mode, a LAN game's outside it).
    NotConfigured,
    /// The `lobby` settings are refused (or the extra CA cannot be read).
    Config(String),
    /// A room action without a current room.
    NotInRoom,
    /// A game action without a current game.
    NotInGame,
    /// "Resume" without a remembered sign-in.
    NothingRemembered,
    /// A shared file cannot seat the room's people (planned from the room as the share found it).
    Seats(super::seats::SeatError),
    /// A shared file's seats were refused twice: the room kept changing under the share (a player joined).
    SeatsChanged,
}

impl LobbyProblem {
    /// The server's problem code, when it refused with one.
    pub fn code(&self) -> Option<ProblemCode> {
        match self {
            Self::Refused { code, .. } => Some(*code),
            _ => None,
        }
    }
}

#[cfg(not(target_arch = "wasm32"))]
impl From<ClientError> for LobbyProblem {
    fn from(error: ClientError) -> Self {
        match error {
            ClientError::Problem(problem) => Self::Refused { code: problem.code, detail: problem.detail },
            ClientError::Invalid(error) => Self::Invalid(error.to_string()),
            ClientError::Transport(_) | ClientError::Cancelled => Self::Network(error.to_string()),
            ClientError::Status(_) | ClientError::Body(_) => Self::Server(error.to_string()),
            ClientError::NotSignedIn => Self::NotSignedIn,
            ClientError::NotConfigured => Self::NotConfigured,
            ClientError::Config(text) => Self::Config(text),
        }
    }
}

impl fmt::Display for LobbyProblem {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::Refused { code, detail: Some(detail) } => write!(f, "{}: {detail}", code.as_str()),
            Self::Refused { code, detail: None } => f.write_str(code.as_str()),
            Self::Invalid(text) | Self::Network(text) | Self::Server(text) | Self::Config(text) => f.write_str(text),
            Self::NotSignedIn => f.write_str("not signed in"),
            Self::NotConfigured => f.write_str("no lobby server is configured"),
            Self::NotInRoom => f.write_str("not in a room"),
            Self::NotInGame => f.write_str("not in a game"),
            Self::NothingRemembered => f.write_str("no remembered sign-in"),
            Self::Seats(super::seats::SeatError::NotInGame(name)) => write!(f, "{name} is not in the saved game"),
            Self::Seats(super::seats::SeatError::TooMany(count)) => {
                write!(f, "more people than the scenario's {count} players")
            }
            Self::Seats(error @ super::seats::SeatError::RoomTooSmall { .. }) => error.fmt(f),
            Self::SeatsChanged => f.write_str("the room changed while the file was shared"),
        }
    }
}

/// What the UI is told once (drained with `LobbyService::take_notices`).
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum LobbyNotice {
    /// An action failed.
    Refused { action: ActionKind, problem: LobbyProblem },
    /// The player is out of a game (kicked, banned, the game dissolved, the host left).
    RemovedFromGame { game: Id, reason: RemovalReason },
    /// The server ended the session.
    SessionEnded(Option<SessionEndReason>),
}
