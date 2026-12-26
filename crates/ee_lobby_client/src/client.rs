//! The REST client, sessions and the event stream (docs/progress/lobby-protocol-plan.md P2).
//!
//! [`LobbyClient`] has one typed async method per operation of `docs/lobby/openapi.yaml` (but the relay, which is
//! [`crate::relay`]'s), on reqwest with rustls. It holds the session: the access token goes on every call, and a
//! call refused with `401 unauthorized` is retried once after refreshing the session with the refresh token, which
//! rotates (the client keeps the latest; [`LobbyClient::refresh_token`] hands it to the game to store for "remember
//! me"; the password is never kept). [`LobbyClient::events`] opens the event stream, which reconnects by itself.
//! [`LobbyHandle`] runs the calls on a runtime for a caller that is not async (the UI thread).
//!
//! Request bodies are checked against the spec's limits ([`ee_lobby_api::Validate`]) before they are sent.
//!
//! A LAN host's pocket lobby speaks the same API over plain HTTP on the LAN: make the client with
//! [`LobbyClient::for_lan`] and open the session with [`LobbyClient::lan_join`] (a name, no account).

mod error;
mod events;
mod handle;
mod sse;

use std::fmt;
use std::sync::{Arc, Mutex, MutexGuard};
use std::time::{Duration, Instant};

use bytes::Bytes;
use ee_lobby_api::game::GameListQuery;
use ee_lobby_api::lobby::UserQuery;
use ee_lobby_api::validate::{check_range, limits};
use ee_lobby_api::{
    Account, ChatText, CreateAccount, CreateGame, CreateRoom, DeleteAccount, GameChatText, GameSettings, GameSummary,
    Id, JoinGame, JoinRoom, LanJoin, LanSession, LobbySettings, PasswordGrant, Problem, ProblemCode, RefreshGrant,
    Report, RequestPasswordReset, ResetPassword, Room, ServerInfo, Session, SetReady, Sha256, SignIn, SlotPatch,
    Staging, UpdateAccount, UserSummary, Validate, VerifyEmail,
};
use reqwest::header::{HeaderValue, ACCEPT, CONTENT_TYPE};
use reqwest::{Method, Response, StatusCode};
use serde::de::DeserializeOwned;
use serde::Serialize;
use sha2::Digest;
use url::Url;

pub use error::ClientError;
pub use events::{EventItem, EventStream, RESYNC_EVENT};
pub use handle::{LobbyHandle, Pending};

/// The limit on an ordinary call, from connecting to the last byte of the answer.
const REQUEST_TIMEOUT: Duration = Duration::from_secs(30);
/// The limit on a file upload or download.
const FILE_TIMEOUT: Duration = Duration::from_secs(600);
/// The limit on opening a connection.
const CONNECT_TIMEOUT: Duration = Duration::from_secs(15);
/// An access token this close to its expiry is refreshed before a call rather than after its refusal.
const REFRESH_MARGIN: Duration = Duration::from_secs(30);

/// The JSON merge patch media type (`PATCH` bodies).
const MERGE_PATCH: &str = "application/merge-patch+json";

/// The lobby service's client. Cheap to clone: clones share the connection pool and the session.
#[derive(Clone)]
pub struct LobbyClient {
    inner: Arc<Inner>,
}

struct Inner {
    http: reqwest::Client,
    /// The server's base URL (`https://lobby.example.org/`, or with a path prefix).
    base: Url,
    /// The game's version: the `User-Agent` and the sign-in grants' `clientVersion`.
    client_version: String,
    tokens: Mutex<Tokens>,
    /// One refresh at a time: calls refused together refresh once.
    refresh_gate: tokio::sync::Mutex<()>,
}

/// The session's secrets and account (secrets never printed).
#[derive(Default)]
struct Tokens {
    access: Option<String>,
    expires: Option<Instant>,
    refresh: Option<String>,
    account: Option<Account>,
    /// A LAN session: the member (its id and name) and its game.
    lan: Option<LanMember>,
}

pub use ee_lobby_api::lan::LanMember;

impl fmt::Debug for Tokens {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("Tokens")
            .field("access", &self.access.as_ref().map(|_| "***"))
            .field("refresh", &self.refresh.as_ref().map(|_| "***"))
            .field("account", &self.account.as_ref().map(|account| &account.name))
            .field("lan", &self.lan)
            .finish()
    }
}

impl fmt::Debug for LobbyClient {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("LobbyClient")
            .field("base", &self.inner.base.as_str())
            .field("tokens", &*self.tokens())
            .finish_non_exhaustive()
    }
}

/// A request body, kept as bytes so the retry after a refresh can send it again.
#[derive(Clone)]
enum Body {
    None,
    Json(Bytes, &'static str),
    Octets(Bytes),
}

/// One request, as the retry needs it.
struct Call {
    method: Method,
    url: Url,
    /// Sends the access token (and may refresh and retry on `unauthorized`).
    auth: bool,
    body: Body,
    /// `None`: no overall limit (the event stream).
    timeout: Option<Duration>,
    /// The event stream: `Accept: text/event-stream`, and `Last-Event-ID` when resuming.
    event_stream: Option<Option<String>>,
}

impl Call {
    fn new(method: Method, url: Url) -> Self {
        Self { method, url, auth: true, body: Body::None, timeout: Some(REQUEST_TIMEOUT), event_stream: None }
    }

    /// Without the access token (server info, account creation, sign-in).
    fn anonymous(mut self) -> Self {
        self.auth = false;
        self
    }

    fn json<T: Serialize + ?Sized>(self, body: &T) -> Result<Self, ClientError> {
        self.encoded(body, "application/json")
    }

    fn merge_patch<T: Serialize + ?Sized>(self, body: &T) -> Result<Self, ClientError> {
        self.encoded(body, MERGE_PATCH)
    }

    fn encoded<T: Serialize + ?Sized>(mut self, body: &T, media_type: &'static str) -> Result<Self, ClientError> {
        let bytes = serde_json::to_vec(body).map_err(|error| ClientError::Body(error.to_string()))?;
        self.body = Body::Json(bytes.into(), media_type);
        Ok(self)
    }
}

/// The SHA-256 of `data` (a file's address on the server).
pub fn sha256_of(data: &[u8]) -> Sha256 {
    Sha256::from_digest(sha2::Sha256::digest(data).into())
}

impl LobbyClient {
    /// A client of the configured server. `client_version` is the game's version: it goes in the `User-Agent`
    /// (`EmpireEarthAoC/<version>`, nothing about the player) and in the sign-in requests.
    pub fn new(settings: &LobbySettings, client_version: impl Into<String>) -> Result<Self, ClientError> {
        let mut base = settings.server.clone().ok_or(ClientError::NotConfigured)?;
        if base.cannot_be_a_base() {
            return Err(ClientError::Config(format!("{base} cannot be a base URL")));
        }
        if !base.path().ends_with('/') {
            let path = format!("{}/", base.path());
            base.set_path(&path);
        }
        let client_version = client_version.into();
        let user_agent = HeaderValue::from_str(&format!("EmpireEarthAoC/{client_version}"))
            .map_err(|_| ClientError::Config(format!("client version {client_version:?} is not a header value")))?;
        let mut builder = reqwest::Client::builder()
            .use_rustls_tls()
            .user_agent(user_agent)
            .connect_timeout(CONNECT_TIMEOUT)
            // the API never redirects; following one could carry the bearer token elsewhere
            .redirect(reqwest::redirect::Policy::none());
        if let Some(path) = &settings.ca_file {
            let pem = std::fs::read(path)
                .map_err(|error| ClientError::Config(format!("lobby.ca_file {}: {error}", path.display())))?;
            let certificates = reqwest::Certificate::from_pem_bundle(&pem)
                .map_err(|error| ClientError::Config(format!("lobby.ca_file {}: {error}", path.display())))?;
            if certificates.is_empty() {
                return Err(ClientError::Config(format!("lobby.ca_file {}: no certificate", path.display())));
            }
            for certificate in certificates {
                builder = builder.add_root_certificate(certificate);
            }
        }
        let http = builder.build().map_err(|error| ClientError::Config(error.to_string()))?;
        Ok(Self {
            inner: Arc::new(Inner {
                http,
                base,
                client_version,
                tokens: Mutex::new(Tokens::default()),
                refresh_gate: tokio::sync::Mutex::new(()),
            }),
        })
    }

    /// A client of a LAN host's pocket lobby at `server` (`http://<address>:<port>/`: plain HTTP to any address,
    /// as the LAN game always was; no CA file). Sign in with [`LobbyClient::lan_join`].
    pub fn for_lan(server: Url, client_version: impl Into<String>) -> Result<Self, ClientError> {
        Self::new(&LobbySettings { server: Some(server), ca_file: None }, client_version)
    }

    /// The server's base URL.
    pub fn server(&self) -> &Url {
        &self.inner.base
    }

    // ---- the session ----

    /// Whether the client holds a session.
    pub fn is_signed_in(&self) -> bool {
        self.tokens().access.is_some()
    }

    /// The signed-in account (as of the last sign-in or refresh).
    pub fn account(&self) -> Option<Account> {
        self.tokens().account.clone()
    }

    /// The current refresh token, for the game to store ("remember me"); it changes on every refresh, so store it
    /// again after one. Never log it.
    pub fn refresh_token(&self) -> Option<String> {
        self.tokens().refresh.clone()
    }

    /// `POST /v1/accounts`: creates an account and signs in.
    pub async fn create_account(&self, request: &CreateAccount) -> Result<Account, ClientError> {
        request.validate()?;
        let call = Call::new(Method::POST, self.url(&["accounts"])).anonymous().json(request)?;
        let session: Session = self.json(call).await?;
        Ok(self.store(session))
    }

    /// `POST /v1/session` with a password.
    pub async fn sign_in(&self, name: &str, password: &str) -> Result<Account, ClientError> {
        let grant = SignIn::Password(PasswordGrant {
            name: name.to_owned(),
            password: password.to_owned(),
            client_version: self.inner.client_version.clone(),
        });
        let call = Call::new(Method::POST, self.url(&["session"])).anonymous().json(&grant)?;
        let session: Session = self.json(call).await?;
        Ok(self.store(session))
    }

    /// `POST /v1/guests` on servers that advertise temporary guest play.
    pub async fn sign_in_guest(&self, name: &str) -> Result<Account, ClientError> {
        let grant = ee_lobby_api::GuestLogin { name: name.to_owned() };
        let call = Call::new(Method::POST, self.url(&["guests"])).anonymous().json(&grant)?;
        let session: ee_lobby_api::GuestSession = self.json(call).await?;
        *self.tokens() = Tokens {
            access: Some(session.access_token),
            expires: Some(Instant::now() + Duration::from_secs(session.expires_in.into())),
            account: Some(session.account.clone()),
            ..Tokens::default()
        };
        Ok(session.account)
    }

    /// `POST /v1/lan/join` (a pocket lobby only): joins the LAN game's lobby by name, with the game's password if it
    /// has one. The session token is kept like an access token (it has no refresh); join the game itself next
    /// ([`LobbyClient::join_game`] with [`LanSession::game_id`]).
    pub async fn lan_join(&self, name: &str, password: Option<&str>) -> Result<LanSession, ClientError> {
        let request = LanJoin { name: name.to_owned(), password: password.map(str::to_owned) };
        request.validate()?;
        let call = Call::new(Method::POST, self.url(&["lan", "join"])).anonymous().json(&request)?;
        let session: LanSession = self.json(call).await?;
        self.use_lan_session(&session);
        Ok(session)
    }

    /// Holds a LAN session issued another way: the host's own session, which its pocket lobby makes at start.
    pub fn use_lan_session(&self, session: &LanSession) {
        let mut tokens = self.tokens();
        *tokens = Tokens {
            access: Some(session.access_token.clone()),
            lan: Some(LanMember {
                id: session.id.clone(),
                name: session.name.clone(),
                game_id: session.game_id.clone(),
            }),
            ..Tokens::default()
        };
    }

    /// The member a LAN session stands for, if the client holds one.
    pub fn lan_member(&self) -> Option<LanMember> {
        self.tokens().lan.clone()
    }

    /// `POST /v1/session` with a stored refresh token ("remember me"); the token rotates.
    pub async fn resume(&self, refresh_token: &str) -> Result<Account, ClientError> {
        let session = self.refresh_grant(refresh_token).await?;
        Ok(self.store(session))
    }

    /// Refreshes the session now (calls do it by themselves when needed).
    pub async fn refresh(&self) -> Result<(), ClientError> {
        let _gate = self.inner.refresh_gate.lock().await;
        self.refresh_locked().await
    }

    /// `DELETE /v1/session`: signs out (the server revokes the refresh token). The client forgets the session even
    /// when the call fails.
    pub async fn sign_out(&self) -> Result<(), ClientError> {
        let result = if self.is_signed_in() {
            self.empty(Call::new(Method::DELETE, self.url(&["session"]))).await
        } else {
            Ok(())
        };
        *self.tokens() = Tokens::default();
        result
    }

    // ---- server info and the account ----

    /// `GET /v1/info`: the server's name, MOTD, news, terms of use and minimum client version.
    pub async fn server_info(&self) -> Result<ServerInfo, ClientError> {
        self.json(Call::new(Method::GET, self.url(&["info"])).anonymous()).await
    }

    /// `GET /v1/accounts/me`.
    pub async fn me(&self) -> Result<Account, ClientError> {
        self.json(Call::new(Method::GET, self.url(&["accounts", "me"]))).await
    }

    /// `PATCH /v1/accounts/me`: changes the password or the email.
    pub async fn update_me(&self, request: &UpdateAccount) -> Result<Account, ClientError> {
        request.validate()?;
        self.json(Call::new(Method::PATCH, self.url(&["accounts", "me"])).json(request)?).await
    }

    /// `DELETE /v1/accounts/me`: deletes the account (the current password is required). The client forgets the
    /// session.
    pub async fn delete_account(&self, password: &str) -> Result<(), ClientError> {
        let request = DeleteAccount { password: password.to_owned() };
        self.empty(Call::new(Method::DELETE, self.url(&["accounts", "me"])).json(&request)?).await?;
        *self.tokens() = Tokens::default();
        Ok(())
    }

    /// `POST /v1/accounts/me/verification-mail`: mails a new verification link (when the server has mail).
    pub async fn send_verification_mail(&self) -> Result<(), ClientError> {
        self.empty(Call::new(Method::POST, self.url(&["accounts", "me", "verification-mail"]))).await
    }

    /// `POST /v1/email-verifications`: confirms an address with the token from its mail.
    pub async fn verify_email(&self, token: &str) -> Result<(), ClientError> {
        let request = VerifyEmail { token: token.to_owned() };
        self.empty(Call::new(Method::POST, self.url(&["email-verifications"])).anonymous().json(&request)?).await
    }

    /// `POST /v1/password-resets`: asks for a reset mail. The server answers the same whether or not the address
    /// has an account.
    pub async fn request_password_reset(&self, email: &str) -> Result<(), ClientError> {
        let request = RequestPasswordReset { email: email.to_owned() };
        request.validate()?;
        self.empty(Call::new(Method::POST, self.url(&["password-resets"])).anonymous().json(&request)?).await
    }

    /// `POST /v1/password-resets/confirmations`: sets a new password with the token from the reset mail (every
    /// session of the account ends; sign in again).
    pub async fn reset_password(&self, token: &str, new_password: &str) -> Result<(), ClientError> {
        let request = ResetPassword { token: token.to_owned(), new_password: new_password.to_owned() };
        request.validate()?;
        let path = self.url(&["password-resets", "confirmations"]);
        self.empty(Call::new(Method::POST, path).anonymous().json(&request)?).await
    }

    // ---- rooms and chat ----

    /// `GET /v1/rooms`.
    pub async fn rooms(&self) -> Result<Vec<Room>, ClientError> {
        self.json(Call::new(Method::GET, self.url(&["rooms"]))).await
    }

    /// `POST /v1/rooms`: creates a room and joins it.
    pub async fn create_room(&self, request: &CreateRoom) -> Result<Room, ClientError> {
        request.validate()?;
        self.json(Call::new(Method::POST, self.url(&["rooms"])).json(request)?).await
    }

    /// `GET /v1/rooms/{roomId}/members`.
    pub async fn room_members(&self, room: &Id) -> Result<Vec<UserSummary>, ClientError> {
        self.json(Call::new(Method::GET, self.url(&["rooms", room.as_str(), "members"]))).await
    }

    /// `POST /v1/rooms/{roomId}/members`: joins the room (and leaves the current one).
    pub async fn join_room(&self, room: &Id, password: Option<&str>) -> Result<(), ClientError> {
        let mut call = Call::new(Method::POST, self.url(&["rooms", room.as_str(), "members"]));
        if let Some(password) = password {
            call = call.json(&JoinRoom { password: Some(password.to_owned()) })?;
        }
        self.empty(call).await
    }

    /// `DELETE /v1/rooms/{roomId}/members/me`.
    pub async fn leave_room(&self, room: &Id) -> Result<(), ClientError> {
        self.empty(Call::new(Method::DELETE, self.url(&["rooms", room.as_str(), "members", "me"]))).await
    }

    /// `POST /v1/rooms/{roomId}/messages`: says `text` in the room (it comes back as a chat event).
    pub async fn send_room_message(&self, room: &Id, text: &str) -> Result<(), ClientError> {
        let body = ChatText { text: text.to_owned() };
        body.validate()?;
        self.empty(Call::new(Method::POST, self.url(&["rooms", room.as_str(), "messages"])).json(&body)?).await
    }

    /// `POST /v1/users/{userId}/messages`: whispers `text` to a user.
    pub async fn whisper(&self, user: &Id, text: &str) -> Result<(), ClientError> {
        let body = ChatText { text: text.to_owned() };
        body.validate()?;
        self.empty(Call::new(Method::POST, self.url(&["users", user.as_str(), "messages"])).json(&body)?).await
    }

    // ---- users ----

    /// `GET /v1/users?name=`: users whose name contains `name`.
    pub async fn find_users(&self, name: &str) -> Result<Vec<UserSummary>, ClientError> {
        UserQuery { name: name.to_owned() }.validate()?;
        let mut url = self.url(&["users"]);
        url.query_pairs_mut().append_pair("name", name);
        self.json(Call::new(Method::GET, url)).await
    }

    /// `GET /v1/friends`: friends with their presence.
    pub async fn friends(&self) -> Result<Vec<UserSummary>, ClientError> {
        self.json(Call::new(Method::GET, self.url(&["friends"]))).await
    }

    /// `PUT /v1/friends/{userId}`.
    pub async fn add_friend(&self, user: &Id) -> Result<(), ClientError> {
        self.empty(Call::new(Method::PUT, self.url(&["friends", user.as_str()]))).await
    }

    /// `DELETE /v1/friends/{userId}`.
    pub async fn remove_friend(&self, user: &Id) -> Result<(), ClientError> {
        self.empty(Call::new(Method::DELETE, self.url(&["friends", user.as_str()]))).await
    }

    /// `PUT /v1/ignored/{userId}`: no chat or invites from them.
    pub async fn ignore_user(&self, user: &Id) -> Result<(), ClientError> {
        self.empty(Call::new(Method::PUT, self.url(&["ignored", user.as_str()]))).await
    }

    /// `DELETE /v1/ignored/{userId}`.
    pub async fn unignore_user(&self, user: &Id) -> Result<(), ClientError> {
        self.empty(Call::new(Method::DELETE, self.url(&["ignored", user.as_str()]))).await
    }

    /// `POST /v1/reports`.
    pub async fn report_user(&self, report: &Report) -> Result<(), ClientError> {
        report.validate()?;
        self.empty(Call::new(Method::POST, self.url(&["reports"])).json(report)?).await
    }

    // ---- the game list and staging ----

    /// `GET /v1/games`, filtered by `query`.
    pub async fn games(&self, query: &GameListQuery) -> Result<Vec<GameSummary>, ClientError> {
        query.validate()?;
        let mut url = self.url(&["games"]);
        {
            let mut pairs = url.query_pairs_mut();
            if let Some(status) = query.status {
                pairs.append_pair("status", &wire_text(&status)?);
            }
            if let Some(room) = &query.room_id {
                pairs.append_pair("roomId", room.as_str());
            }
            if let Some(text) = &query.q {
                pairs.append_pair("q", text);
            }
        }
        if url.query() == Some("") {
            url.set_query(None);
        }
        self.json(Call::new(Method::GET, url)).await
    }

    /// `POST /v1/games`: creates a game; the caller is its host and enters its staging room.
    pub async fn host_game(&self, request: &CreateGame) -> Result<Staging, ClientError> {
        request.validate()?;
        self.json(Call::new(Method::POST, self.url(&["games"])).json(request)?).await
    }

    /// `GET /v1/games/{gameId}`: the staging room's state (players in the game only).
    pub async fn staging(&self, game: &Id) -> Result<Staging, ClientError> {
        self.json(Call::new(Method::GET, self.url(&["games", game.as_str()]))).await
    }

    /// `DELETE /v1/games/{gameId}`: the host dissolves the game.
    pub async fn dissolve_game(&self, game: &Id) -> Result<(), ClientError> {
        self.empty(Call::new(Method::DELETE, self.url(&["games", game.as_str()]))).await
    }

    /// `POST /v1/games/{gameId}/players`: joins a game (the password and the identity must match the host's).
    pub async fn join_game(&self, game: &Id, request: &JoinGame) -> Result<Staging, ClientError> {
        self.json(Call::new(Method::POST, self.url(&["games", game.as_str(), "players"])).json(request)?).await
    }

    /// `DELETE /v1/games/{gameId}/players/me`.
    pub async fn leave_game(&self, game: &Id) -> Result<(), ClientError> {
        self.empty(Call::new(Method::DELETE, self.url(&["games", game.as_str(), "players", "me"]))).await
    }

    /// `DELETE /v1/games/{gameId}/players/{userId}`: the host removes a player, and with `ban` keeps them out.
    pub async fn kick_player(&self, game: &Id, user: &Id, ban: bool) -> Result<(), ClientError> {
        let mut url = self.url(&["games", game.as_str(), "players", user.as_str()]);
        if ban {
            url.query_pairs_mut().append_pair("ban", "true");
        }
        self.empty(Call::new(Method::DELETE, url)).await
    }

    /// `PATCH /v1/games/{gameId}/settings`: the host changes the settings (a JSON merge patch: fields left `None`
    /// stay, but `file` and `fileName` are always sent, so pass the current ones to keep them).
    pub async fn update_settings(&self, game: &Id, patch: &GameSettings) -> Result<Staging, ClientError> {
        self.json(Call::new(Method::PATCH, self.url(&["games", game.as_str(), "settings"])).merge_patch(patch)?).await
    }

    /// `PATCH /v1/games/{gameId}/slots/{slot}`: changes a slot (the host any, a player their own team and colour).
    pub async fn update_slot(&self, game: &Id, slot: u8, patch: &SlotPatch) -> Result<Staging, ClientError> {
        check_range("slot", slot, 0, limits::SLOTS - 1)?;
        let url = self.url(&["games", game.as_str(), "slots", &slot.to_string()]);
        self.json(Call::new(Method::PATCH, url).merge_patch(patch)?).await
    }

    /// `PUT /v1/games/{gameId}/ready`.
    pub async fn set_ready(&self, game: &Id, ready: bool) -> Result<(), ClientError> {
        self.empty(Call::new(Method::PUT, self.url(&["games", game.as_str(), "ready"])).json(&SetReady { ready })?)
            .await
    }

    /// `POST /v1/games/{gameId}/messages`: staging chat, to everyone or to the sender's team.
    pub async fn send_game_message(&self, game: &Id, message: &GameChatText) -> Result<(), ClientError> {
        message.validate()?;
        self.empty(Call::new(Method::POST, self.url(&["games", game.as_str(), "messages"])).json(message)?).await
    }

    /// `POST /v1/games/{gameId}/launch`: the host starts; each player gets a launch event with its relay ticket.
    pub async fn launch_game(&self, game: &Id) -> Result<(), ClientError> {
        self.empty(Call::new(Method::POST, self.url(&["games", game.as_str(), "launch"]))).await
    }

    // ---- files ----

    /// `HEAD /v1/files/{sha256}`: whether the server has the file.
    pub async fn has_file(&self, sha256: &Sha256) -> Result<bool, ClientError> {
        match self.empty(Call::new(Method::HEAD, self.url(&["files", sha256.as_str()]))).await {
            Ok(()) => Ok(true),
            Err(ClientError::Status(404)) => Ok(false),
            Err(error) if error.code() == Some(ProblemCode::NotFound) => Ok(false),
            Err(error) => Err(error),
        }
    }

    /// `PUT /v1/files/{sha256}?gameId=`: uploads a scenario or saved game for `game`; returns its address.
    pub async fn upload_file(&self, game: &Id, data: impl Into<Bytes>) -> Result<Sha256, ClientError> {
        let data = data.into();
        let sha256 = sha256_of(&data);
        let mut url = self.url(&["files", sha256.as_str()]);
        url.query_pairs_mut().append_pair("gameId", game.as_str());
        let mut call = Call::new(Method::PUT, url);
        call.body = Body::Octets(data);
        call.timeout = Some(FILE_TIMEOUT);
        self.empty(call).await?;
        Ok(sha256)
    }

    /// `GET /v1/files/{sha256}`: downloads a file and checks its hash.
    pub async fn download_file(&self, sha256: &Sha256) -> Result<Vec<u8>, ClientError> {
        self.download_file_with_progress(sha256, |_, _| {}).await
    }

    /// [`Self::download_file`], telling `progress` the bytes received so far and the file's size (when the server
    /// sends its length) as they arrive: once at the start, then after every chunk.
    pub async fn download_file_with_progress(
        &self,
        sha256: &Sha256,
        progress: impl Fn(u64, Option<u64>),
    ) -> Result<Vec<u8>, ClientError> {
        let mut call = Call::new(Method::GET, self.url(&["files", sha256.as_str()]));
        call.timeout = Some(FILE_TIMEOUT);
        let mut response = self.execute(&call).await?;
        let total = response.content_length();
        // the length is the server's word: never reserve more than a file may be
        let mut data = Vec::with_capacity(total.unwrap_or(0).min(64 << 20) as usize);
        progress(0, total);
        while let Some(chunk) = response.chunk().await? {
            data.extend_from_slice(&chunk);
            progress(data.len() as u64, total);
        }
        if sha256_of(&data) != *sha256 {
            return Err(ClientError::Body(format!("the file does not hash to {sha256}")));
        }
        Ok(data)
    }

    // ---- the event stream ----

    /// Opens the event stream on the current tokio runtime (call it from within one). See [`EventStream`].
    pub fn events(&self) -> EventStream {
        EventStream::spawn(self.clone())
    }

    /// `GET /v1/events`, resuming after `last_event_id`: the open stream's response.
    async fn open_events(&self, last_event_id: Option<&str>) -> Result<Response, ClientError> {
        let mut call = Call::new(Method::GET, self.url(&["events"]));
        call.timeout = None;
        call.event_stream = Some(last_event_id.map(str::to_owned));
        let response = self.execute(&call).await?;
        let media_type = response.headers().get(CONTENT_TYPE).and_then(|value| value.to_str().ok()).unwrap_or("");
        if !media_type.trim_start().to_ascii_lowercase().starts_with("text/event-stream") {
            return Err(ClientError::Body(format!("the event stream is {media_type:?}, not text/event-stream")));
        }
        Ok(response)
    }

    // ---- the mechanics ----

    fn tokens(&self) -> MutexGuard<'_, Tokens> {
        // the lock guards plain data and no code can panic while holding it; a poisoned lock is still usable
        self.inner.tokens.lock().unwrap_or_else(|poisoned| poisoned.into_inner())
    }

    /// `/v1/<segments>` on the server (each segment percent-encoded).
    fn url(&self, segments: &[&str]) -> Url {
        let mut url = self.inner.base.clone();
        url.path_segments_mut()
            .expect("checked in new: the base URL can be a base")
            .pop_if_empty()
            .push("v1")
            .extend(segments);
        url
    }

    /// Keeps a new session; returns its account.
    fn store(&self, session: Session) -> Account {
        let mut tokens = self.tokens();
        tokens.access = Some(session.access_token);
        tokens.expires = Some(Instant::now() + Duration::from_secs(session.expires_in.into()));
        tokens.refresh = Some(session.refresh_token);
        tokens.account = Some(session.account.clone());
        tokens.lan = None;
        session.account
    }

    async fn refresh_grant(&self, refresh_token: &str) -> Result<Session, ClientError> {
        let grant = SignIn::Refresh(RefreshGrant {
            refresh_token: refresh_token.to_owned(),
            client_version: self.inner.client_version.clone(),
        });
        // sent directly, not through `execute`, which refreshes through here
        let call = Call::new(Method::POST, self.url(&["session"])).anonymous().json(&grant)?;
        decode(check(self.send(&call, None).await?).await?).await
    }

    /// Refreshes with the held refresh token (the caller holds the gate). A refusal ends the session.
    async fn refresh_locked(&self) -> Result<(), ClientError> {
        let refresh = self.tokens().refresh.clone().ok_or(ClientError::NotSignedIn)?;
        match self.refresh_grant(&refresh).await {
            Ok(session) => {
                self.store(session);
                Ok(())
            }
            Err(error @ ClientError::Problem(_)) => {
                *self.tokens() = Tokens::default();
                Err(error)
            }
            Err(error) => Err(error),
        }
    }

    /// Refreshes because `stale` was refused or is about to expire, unless another call already replaced it.
    async fn refresh_after(&self, stale: &str) -> Result<String, ClientError> {
        let _gate = self.inner.refresh_gate.lock().await;
        if let Some(current) = self.tokens().access.clone().filter(|current| current != stale) {
            return Ok(current);
        }
        self.refresh_locked().await?;
        self.tokens().access.clone().ok_or(ClientError::NotSignedIn)
    }

    /// The access token for a call, refreshed first when it is about to expire.
    async fn access_token(&self) -> Result<String, ClientError> {
        let (token, expiring) = {
            let tokens = self.tokens();
            let token = tokens.access.clone().ok_or(ClientError::NotSignedIn)?;
            let expiring = tokens.refresh.is_some()
                && tokens
                    .expires
                    .is_some_and(|expires| expires.saturating_duration_since(Instant::now()) < REFRESH_MARGIN);
            (token, expiring)
        };
        if expiring {
            return self.refresh_after(&token).await;
        }
        Ok(token)
    }

    /// Sends `call` once, with `token` as the bearer.
    async fn send(&self, call: &Call, token: Option<&str>) -> Result<Response, ClientError> {
        let mut request = self.inner.http.request(call.method.clone(), call.url.clone());
        if let Some(timeout) = call.timeout {
            request = request.timeout(timeout);
        }
        if let Some(token) = token {
            request = request.bearer_auth(token);
        }
        match &call.event_stream {
            Some(last_event_id) => {
                request = request.header(ACCEPT, "text/event-stream");
                if let Some(id) = last_event_id {
                    request = request.header("Last-Event-ID", id);
                }
            }
            None => request = request.header(ACCEPT, "application/json, application/problem+json"),
        }
        request = match &call.body {
            Body::None => request,
            Body::Json(bytes, media_type) => request.header(CONTENT_TYPE, *media_type).body(bytes.clone()),
            Body::Octets(bytes) => request.header(CONTENT_TYPE, "application/octet-stream").body(bytes.clone()),
        };
        Ok(request.send().await?)
    }

    /// Sends `call`; on `401 unauthorized` with a refresh token held, refreshes and sends it once more. Returns a
    /// successful response, or the refusal as an error.
    async fn execute(&self, call: &Call) -> Result<Response, ClientError> {
        if !call.auth {
            return check(self.send(call, None).await?).await;
        }
        let token = self.access_token().await?;
        let response = self.send(call, Some(&token)).await?;
        if response.status() != StatusCode::UNAUTHORIZED {
            return check(response).await;
        }
        let refusal = refusal(response).await;
        if refusal.code() != Some(ProblemCode::Unauthorized) || self.tokens().refresh.is_none() {
            return Err(refusal);
        }
        let token = self.refresh_after(&token).await?;
        check(self.send(call, Some(&token)).await?).await
    }

    /// Runs `call` and reads its JSON answer.
    async fn json<T: DeserializeOwned>(&self, call: Call) -> Result<T, ClientError> {
        decode(self.execute(&call).await?).await
    }

    /// Runs `call`, whose answer has no body.
    async fn empty(&self, call: Call) -> Result<(), ClientError> {
        self.execute(&call).await.map(drop)
    }
}

/// `response` when successful, else its refusal.
async fn check(response: Response) -> Result<Response, ClientError> {
    if response.status().is_success() {
        Ok(response)
    } else {
        Err(refusal(response).await)
    }
}

/// A successful response's JSON body.
async fn decode<T: DeserializeOwned>(response: Response) -> Result<T, ClientError> {
    let bytes = response.bytes().await?;
    serde_json::from_slice(&bytes).map_err(|error| ClientError::Body(error.to_string()))
}

/// The error an unsuccessful response stands for: its problem, or its bare status.
async fn refusal(response: Response) -> ClientError {
    let status = response.status().as_u16();
    match response.bytes().await {
        Ok(body) => match serde_json::from_slice::<Problem>(&body) {
            Ok(problem) => ClientError::Problem(problem),
            Err(_) => ClientError::Status(status),
        },
        Err(_) => ClientError::Status(status),
    }
}

/// A unit enum's value as its JSON text (`open` for `GameStatus::Open`).
fn wire_text<T: Serialize>(value: &T) -> Result<String, ClientError> {
    match serde_json::to_value(value) {
        Ok(serde_json::Value::String(text)) => Ok(text),
        _ => Err(ClientError::Body("a query value is not a string".to_owned())),
    }
}
