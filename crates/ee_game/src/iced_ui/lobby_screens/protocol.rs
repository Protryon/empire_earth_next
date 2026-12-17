//! The Internet screens on the lobby service (docs/progress/lobby-protocol-plan.md P3): [`ProtocolLobby`] turns a
//! [`LobbyBackend`]'s state into the original screens' models (`lobby_internet`, `lobby_dialogs`, `lobby_staging`
//! snapshots) and their actions into [`LobbyAction`]s, so the screens keep the original's look and only what they
//! talk to changes.
//!
//! The screens' rows carry WON's numeric ids; here they are indexes (from 1) into the service's [`Id`]s this
//! controller has seen ([`Ids`]), stable for the session. The flow follows the original's: Create Account checks
//! the form, then the terms of use ask for acceptance, then the account is created; a refusal shows the lobby's
//! message box with the [`problem`](super::problem) table's text.

use crate::lobby::types::{
    ClientId, FriendStatus, GameWhisper, InternetFriend, InternetFriendAction, PlayerCommand, PlayerOptions, RoomId,
    WhisperTarget,
};
use ee_lobby_api::{
    ChatScope, GameMode as ApiMode, GameSettings as ApiSettings, GameStatus as ApiStatus, Id, Presence, ProblemCode,
    SkillLevel, SlotKind as ApiSlotKind, SlotPatch, UserSummary,
};

use super::super::{lobby_dialogs, lobby_internet as wi, lobby_staging as ws};
use super::backend::{Chat, Connection, HostGame, LobbyAction, LobbyBackend, LobbyNotice, LobbyState};
use super::problem;

/// The service's ids as the screens' numbers: index + 1 (0 is no one).
#[derive(Clone, Debug, Default)]
pub struct Ids(Vec<Id>);

impl Ids {
    /// The number of `id` (interned on first sight).
    pub fn number(&mut self, id: &Id) -> u32 {
        let index = self.0.iter().position(|known| known == id).unwrap_or_else(|| {
            self.0.push(id.clone());
            self.0.len() - 1
        });
        index as u32 + 1
    }

    /// The id of `number` (None: never handed out).
    pub fn id(&self, number: u32) -> Option<&Id> {
        self.0.get((number as usize).checked_sub(1)?)
    }
}

/// A message box or prompt over the Internet screens.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Dialog {
    /// A refusal (or a notice) with its text.
    Message { title: String, text: String },
    /// A password for a room or game.
    Password(Joining),
    /// The host's Create Game dialog.
    CreateGame,
    /// Add Friend by name.
    AddFriend,
}

/// What a password is asked for.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Joining {
    Room(Id),
    Game(Id),
}

/// A lobby string by resource and name.
type Lookup = dyn Fn(&str, &str) -> Option<String> + Send;

/// The pending account between Create and the terms' acceptance.
#[derive(Clone, PartialEq, Eq)]
struct PendingAccount {
    name: String,
    password: String,
    email: String,
}

/// The Internet screens' controller over a lobby service.
pub struct ProtocolLobby<B> {
    backend: B,
    /// the page the login screen shows (Login, CreateAccount, TermsOfUse) or the lobby
    view: wi::LobbySubView,
    pending: Option<PendingAccount>,
    dialog: Option<Dialog>,
    /// the lobby strings (resource, name) and the translation's folder name, for the problem texts
    lookup: Box<Lookup>,
    language: String,
    users: Ids,
    rooms: Ids,
    games: Ids,
    /// chat lines numbered ([`Chat::seq`]) below these are cleared (`/clear`)
    chat_cleared: u64,
    staging_chat_cleared: u64,
}

impl<B: LobbyBackend> ProtocolLobby<B> {
    pub fn new(backend: B, language: &str, lookup: impl Fn(&str, &str) -> Option<String> + Send + 'static) -> Self {
        ProtocolLobby {
            backend,
            view: wi::LobbySubView::Login,
            pending: None,
            dialog: None,
            lookup: Box::new(lookup),
            language: language.to_owned(),
            users: Ids::default(),
            rooms: Ids::default(),
            games: Ids::default(),
            chat_cleared: 0,
            staging_chat_cleared: 0,
        }
    }

    pub fn backend(&self) -> &B {
        &self.backend
    }

    /// The backend, for what only it offers (the LAN lobby's host and join, `lan_protocol.rs`).
    pub fn backend_mut(&mut self) -> &mut B {
        &mut self.backend
    }

    /// The service's state the screens are built from.
    pub fn state(&self) -> &LobbyState {
        self.backend.state()
    }

    /// The Internet screen's view (the login, the account form, the rooms).
    #[cfg_attr(test, allow(dead_code))]
    pub fn view(&self) -> wi::LobbySubView {
        self.view
    }

    /// The open message box or prompt.
    pub fn dialog(&self) -> Option<&Dialog> {
        self.dialog.as_ref()
    }

    /// The staging room is up (hosting or joined).
    pub fn in_staging(&self) -> bool {
        self.state().staging.is_some()
    }

    /// The text of `code`.
    pub fn problem_text(&self, code: ProblemCode) -> String {
        problem::text(code, &self.language, &self.lookup)
    }

    fn show_problem(&mut self, code: ProblemCode) {
        let title = problem::title(&self.lookup);
        self.dialog = Some(Dialog::Message { title, text: self.problem_text(code) });
    }

    /// Once a frame: the service's notices (refusals into the message box), and the page follows the session. The
    /// launches are returned: the game's own launch takes them.
    pub fn poll(&mut self) -> Vec<ee_lobby_api::Launch> {
        let mut launches = Vec::new();
        for notice in self.backend.poll() {
            match notice {
                LobbyNotice::Problem { code, .. } => {
                    // a refused account goes back to its form
                    if self.view == wi::LobbySubView::TermsOfUse {
                        self.view = wi::LobbySubView::CreateAccount;
                    }
                    self.show_problem(code);
                }
                LobbyNotice::AccountCreated => self.pending = None,
                LobbyNotice::RemovedFromGame { banned } => {
                    // GameStagingLogic's message boxes (`BannedTitle`/`BannedDetails`, `KickedTitle`/...)
                    let (title, details) =
                        if banned { ("BannedTitle", "BannedDetails") } else { ("KickedTitle", "KickedDetails") };
                    let get = |name: &str| (self.lookup)("GameStagingLogic", name).unwrap_or_else(|| name.to_owned());
                    self.dialog = Some(Dialog::Message { title: get(title), text: get(details) });
                }
                LobbyNotice::Launch(launch) => launches.push(launch),
            }
        }
        let signed_in = self.state().account.is_some();
        self.view = match self.view {
            wi::LobbySubView::InternetLobby if !signed_in => wi::LobbySubView::Login,
            _ if signed_in => wi::LobbySubView::InternetLobby,
            view => view,
        };
        if signed_in {
            self.pending = None;
        }
        launches
    }

    // ---- the login and lobby screen (`lobby_internet`)

    /// The Internet screen's model, its texts the lobby's (`texts`).
    pub fn internet_snapshot(&mut self, mut texts: wi::Texts) -> wi::Snapshot {
        texts.password_desc = problem::password_rule(&texts.password_desc);
        let view = self.view;
        let state = self.backend.state().clone();
        let me = state.me().cloned();
        let connection_status = match state.connection {
            Connection::NoServer | Connection::Unreachable => wi::ConnectionStatus::Disconnected,
            Connection::Connecting | Connection::SigningIn => wi::ConnectionStatus::Connecting,
            Connection::SignedOut => wi::ConnectionStatus::Connected,
            Connection::SignedIn => wi::ConnectionStatus::Authenticated,
        };
        let info = state.server.as_ref().map(|s| &s.info);
        let rooms = state
            .rooms
            .iter()
            .map(|room| wi::LobbyRoomRow {
                id: room_id(self.rooms.number(&room.id)),
                name: room.name.clone(),
                user_count: u16::try_from(room.members).unwrap_or(u16::MAX),
                max_users: 0,
                has_password: room.password_protected,
            })
            .collect();
        let current_room = state.room.as_ref().map(|r| room_id(self.rooms.number(&r.room.id)));
        let games = state
            .games
            .iter()
            .map(|game| {
                let matches = match (&state.identity, &game.identity) {
                    (Some(mine), Some(theirs)) => mine == theirs,
                    _ => true,
                };
                wi::LobbyGameRow {
                    id: self.games.number(&game.id),
                    name: game.name.clone(),
                    host: game.host.name.clone(),
                    players: game.players,
                    max_players: game.max_players,
                    skill_level: game.skill.map_or(0, skill_number),
                    status: match game.status {
                        ApiStatus::Open => wi::GameStatus::Open,
                        ApiStatus::Full => wi::GameStatus::Full,
                        ApiStatus::InProgress => wi::GameStatus::InProgress,
                    },
                    // the relay round trip (the owner's decision: the ping column measures to the relay)
                    ping_ms: game.relay_rtt_ms.map(|ms| u16::try_from(ms).unwrap_or(u16::MAX)),
                    join_allowed: matches,
                    has_password: game.password_protected,
                    ..Default::default()
                }
            })
            .collect();
        let members = state.room.as_ref().map_or(&[][..], |r| &r.members[..]);
        let players = members
            .iter()
            .map(|user| {
                let number = self.users.number(&user.id);
                wi::LobbyPlayerRow {
                    options: PlayerOptions {
                        user_id: number,
                        away: user.presence == Presence::Away,
                        blocked: None,
                        invited: None,
                        anonymous: false,
                        chat: String::new(),
                        game: String::new(),
                    },
                    id: client_number(number),
                    name: user.name.clone(),
                    is_friend: state.friends.iter().any(|f| f.id == user.id),
                    is_muted: false,
                    is_ignored: state.ignored.contains(&user.id),
                    is_moderator: false,
                    is_local: me.as_ref() == Some(&user.id),
                }
            })
            .collect();
        let friends = state
            .friends
            .iter()
            .map(|user| InternetFriend {
                user_id: self.users.number(&user.id),
                name: user.name.clone(),
                status: friend_status(user),
                location: String::new(),
            })
            .collect();
        let chat: Vec<wi::LobbyChatEntry> =
            state.chat.iter().filter(|c| c.seq >= self.chat_cleared).map(|c| chat_entry(c, me.as_ref())).collect();
        let reply_target = state
            .chat
            .iter()
            .rev()
            .find(|c| c.line.scope == ChatScope::Whisper && Some(&c.line.from.id) != me.as_ref())
            .map(|c| self.whisper_target(&c.line.from));
        let news =
            info.map(|i| i.news.iter().map(|n| format!("{}\n{}", n.title, n.body)).collect::<Vec<_>>().join("\n\n"));
        let selected_room =
            current_room.and_then(|id| state.rooms.iter().position(|r| room_id(self.rooms.number(&r.id)) == id));
        let mut snapshot = wi::Snapshot {
            texts,
            sub_view: view,
            host_sub_view: Some(view),
            connection_status,
            motd: info.and_then(|i| i.motd.clone()).unwrap_or_default(),
            server_news: news.unwrap_or_default(),
            username: state.account.as_ref().map(|a| a.name.clone()).or(state.remembered.clone()).unwrap_or_default(),
            is_logged_in: state.account.is_some(),
            tou_text: info.and_then(|i| i.terms_of_use.clone()).unwrap_or_default(),
            account_rules: wi::AccountRules::Lobby,
            rooms,
            current_room,
            selected_room,
            games,
            players,
            friends,
            chat,
            reply_target,
            ..Default::default()
        };
        snapshot.selected_game = (!snapshot.games.is_empty()).then_some(0);
        snapshot.selected_player = (!snapshot.players.is_empty()).then_some(0);
        snapshot
    }

    fn whisper_target(&mut self, user: &UserSummary) -> WhisperTarget {
        let number = self.users.number(&user.id);
        WhisperTarget { id: ClientId(client_number(number)), user_id: number, name: user.name.clone() }
    }

    fn user(&self, number: u32) -> Option<Id> {
        self.users.id(number).cloned()
    }

    fn send(&mut self, action: LobbyAction) {
        self.backend.send(action);
    }

    /// The Internet screen's action: sent to the service, or handled here. The navigation that stays the lobby's
    /// (back to the main menu, the LAN and Direct Connect tabs, the options) is returned for the caller.
    pub fn internet_action(&mut self, action: wi::Action) -> Option<wi::Action> {
        use wi::Action as A;
        match action {
            A::BackToMainMenu | A::SelectRootTab(wi::RootTab::Lan | wi::RootTab::DirectConnect) | A::OpenOptions => {
                return Some(action)
            }
            A::SelectRootTab(wi::RootTab::Internet) => {
                if self.state().account.is_none() {
                    self.view = wi::LobbySubView::Login;
                    self.pending = None;
                }
            }
            A::RetryInit | A::IgnoreInit(_) => self.send(LobbyAction::Retry),
            A::Login { username, password, remember_password } => {
                self.send(LobbyAction::SignIn { name: username, password, remember: remember_password })
            }
            A::OpenCreateAccount => self.view = wi::LobbySubView::CreateAccount,
            // the form was checked (`AccountRules::Lobby`): the terms next, as AccountLogic asks for them
            A::CreateAccount { username, password, email, .. } => {
                self.pending = Some(PendingAccount { name: username, password, email });
                self.view = wi::LobbySubView::TermsOfUse;
            }
            A::AcceptTou => {
                self.view = wi::LobbySubView::CreateAccount;
                let version = self.state().server.as_ref().and_then(|s| s.info.terms_version).unwrap_or(0);
                if let Some(p) = self.pending.clone() {
                    self.send(LobbyAction::CreateAccount(ee_lobby_api::CreateAccount {
                        name: p.name,
                        password: p.password,
                        email: p.email,
                        accept_terms_version: version,
                    }));
                }
            }
            A::DeclineTou => {
                self.pending = None;
                self.view = wi::LobbySubView::CreateAccount;
            }
            A::Logout => {
                self.send(LobbyAction::SignOut);
                self.view = wi::LobbySubView::Login;
            }
            A::RefreshRooms | A::PreviewServer { .. } => self.send(LobbyAction::RefreshRooms),
            A::JoinRoom { room_id, .. } => {
                let room = self.rooms.id(room_id.address).cloned()?;
                if self.state().rooms.iter().any(|r| r.id == room && r.password_protected) {
                    self.dialog = Some(Dialog::Password(Joining::Room(room)));
                } else {
                    self.send(LobbyAction::JoinRoom { room, password: None });
                }
            }
            A::CreateRoom { name, password } => self.send(LobbyAction::CreateRoom { name, password }),
            A::RefreshGames | A::StopRefresh => {
                if matches!(action, A::RefreshGames) {
                    self.send(LobbyAction::RefreshGames)
                }
            }
            A::JoinGame { game_id, .. } => self.join_game(game_id),
            A::HostGame => {
                if !self.in_staging() {
                    self.dialog = Some(Dialog::CreateGame);
                }
            }
            A::SendRoomChat(text) => self.send(LobbyAction::SendChat(text)),
            A::SendWhisper { target, text } | A::Reply { target, text } => {
                if let Some(to) = self.user(target.user_id) {
                    self.send(LobbyAction::Whisper { to, text });
                }
            }
            A::ClearChat => self.chat_cleared = cleared_after(&self.state().chat, self.chat_cleared),
            A::AddFriend(target) => self.friend(target.user_id, true),
            A::ToggleIgnore { target, ignored } => {
                if let Some(user) = self.user(target.user_id) {
                    self.send(LobbyAction::Ignore { user, ignored });
                }
            }
            A::PlayerMenu { target, command } => match command {
                PlayerCommand::Friend(add) => self.friend(target.user_id, add),
                PlayerCommand::Ignore(ignored) => {
                    if let Some(user) = self.user(target.user_id) {
                        self.send(LobbyAction::Ignore { user, ignored });
                    }
                }
                // away, block and invite are WON's
                PlayerCommand::Away(_) | PlayerCommand::Block(_) | PlayerCommand::Invite(_) => {}
            },
            A::Friend(InternetFriendAction::Add) => self.dialog = Some(Dialog::AddFriend),
            A::Friend(InternetFriendAction::Remove(user_id)) => self.friend(user_id, false),
            A::Friend(InternetFriendAction::JoinRoom(user_id) | InternetFriendAction::Locate(user_id)) => {
                let room = self
                    .user(user_id)
                    .and_then(|id| self.state().friends.iter().find(|f| f.id == id).and_then(|f| f.room_id.clone()));
                if let Some(room) = room {
                    self.send(LobbyAction::JoinRoom { room, password: None });
                }
            }
            A::Friend(InternetFriendAction::Refresh) => {}
            // the service has no server presets, game details, staging tab or chat commands of WON's
            A::Preset(_) | A::Inspect(..) | A::ReturnToGame | A::ChatCommand(_) => {}
        }
        None
    }

    fn friend(&mut self, user_id: u32, add: bool) {
        if let Some(user) = self.user(user_id) {
            self.send(LobbyAction::Friend { user, add });
        }
    }

    fn join_game(&mut self, number: u32) {
        let Some(id) = self.games.id(number).cloned() else { return };
        let Some(game) = self.state().games.iter().find(|g| g.id == id) else { return };
        // the build and data must match the host's: the server would refuse, so say why before asking
        if let (Some(mine), Some(theirs)) = (&self.state().identity, &game.identity) {
            if mine != theirs {
                return self.show_problem(ProblemCode::IdentityMismatch);
            }
        }
        if game.password_protected {
            self.dialog = Some(Dialog::Password(Joining::Game(id)));
        } else {
            self.send(LobbyAction::JoinGame { game: id, password: None });
        }
    }

    // ---- the message boxes and prompts (`lobby_dialogs`)

    /// The dialog screen's model while a dialog is open.
    pub fn dialogs_snapshot(&self, texts: lobby_dialogs::Texts) -> Option<lobby_dialogs::Snapshot> {
        let dialog = match self.dialog.as_ref()? {
            Dialog::Message { title, text } => {
                lobby_dialogs::LobbyDialog::Error(lobby_dialogs::ErrorScreen::new(title.clone(), text.clone(), false))
            }
            Dialog::Password(_) => {
                let prompt = (self.lookup)("LobbyGlobal", "Password").unwrap_or_default();
                lobby_dialogs::LobbyDialog::Password(lobby_dialogs::PasswordDialog::new(prompt))
            }
            Dialog::CreateGame => lobby_dialogs::LobbyDialog::CreateGame {
                internet: true,
                form: crate::lobby::types::CreateGame::default(),
            },
            Dialog::AddFriend => lobby_dialogs::LobbyDialog::AddFriend(lobby_dialogs::AddFriendDialog::new()),
        };
        Some(lobby_dialogs::Snapshot { dialog, texts })
    }

    /// A dialog's action.
    pub fn dialogs_action(&mut self, action: lobby_dialogs::Action) {
        use lobby_dialogs::Action as A;
        let Some(dialog) = self.dialog.take() else { return };
        match (dialog, action) {
            (Dialog::Password(Joining::Room(room)), A::SubmitPassword(password)) => {
                self.send(LobbyAction::JoinRoom { room, password: Some(password) })
            }
            (Dialog::Password(Joining::Game(game)), A::SubmitPassword(password)) => {
                self.send(LobbyAction::JoinGame { game, password: Some(password) })
            }
            (Dialog::CreateGame, A::CreateGame(form)) => {
                use crate::lobby::types::GameAccess;
                let password = (form.access == GameAccess::Password).then_some(form.password);
                self.send(LobbyAction::HostGame(HostGame {
                    name: form.name,
                    password,
                    max_players: ws::MAX_PLAYER_SLOTS as u8,
                    skill: skill_level(form.skill),
                }));
            }
            (Dialog::AddFriend, A::AddFriend(name)) => {
                let user = self.known_user(&name);
                match user {
                    Some(user) => self.send(LobbyAction::Friend { user, add: true }),
                    None => self.show_problem(ProblemCode::NotFound),
                }
            }
            // a typed action the open dialog does not take keeps it open
            (dialog, A::SubmitPassword(_) | A::CreateGame(_) | A::AddFriend(_)) => self.dialog = Some(dialog),
            // OK on a message, Cancel on a prompt
            _ => {}
        }
    }

    /// A user this client has seen by `name` (the room's members, friends, the game list's hosts).
    fn known_user(&self, name: &str) -> Option<Id> {
        let state = self.state();
        let members = state.room.iter().flat_map(|r| r.members.iter());
        let hosts = state.games.iter().map(|g| &g.host);
        members
            .chain(state.friends.iter())
            .chain(hosts)
            .find(|u| u.name.eq_ignore_ascii_case(name))
            .map(|u| u.id.clone())
    }

    // ---- the staging room (`lobby_staging`)

    /// The staging room's model, with the lobby's texts, the game's map types and the player colours.
    pub fn staging_snapshot(
        &mut self,
        texts: ws::Texts,
        map_types: Vec<String>,
        colors: Vec<[u8; 3]>,
    ) -> Option<ws::Snapshot> {
        let state = self.backend.state().clone();
        let staging = state.staging.as_ref()?;
        let me = state.me().cloned();
        let host = staging.game.host.id.clone();
        let mut slots = Vec::new();
        let mut observers = Vec::new();
        for slot in &staging.slots {
            let human = |this: &mut Self| {
                slot.user.as_ref().map(|user| {
                    let number = client_number(this.users.number(&user.id));
                    (number, user.name.clone(), me.as_ref() == Some(&user.id), user.id == host)
                })
            };
            if slot.kind == ApiSlotKind::Observer {
                let kind = match human(self) {
                    Some((player_id, name, is_local, _)) => {
                        ws::ObserverKind::Human { player_id, name, ping_ms: 0, is_local, ready: slot.ready }
                    }
                    None => ws::ObserverKind::Open,
                };
                observers.push(ws::ObserverSlot { slot_index: observers.len() as u8, kind });
                continue;
            }
            let kind = match slot.kind {
                ApiSlotKind::Open | ApiSlotKind::Observer => ws::SlotKind::Open,
                ApiSlotKind::Reserved => {
                    ws::SlotKind::Reserved { name: slot.reserved_name.clone().unwrap_or_default() }
                }
                ApiSlotKind::Closed => ws::SlotKind::Closed,
                ApiSlotKind::Computer => ws::SlotKind::Computer,
                ApiSlotKind::Human => match human(self) {
                    Some((player_id, name, is_local, is_host)) => {
                        ws::SlotKind::Human { player_id, name, ping_ms: 0, is_host, is_local }
                    }
                    None => ws::SlotKind::Open,
                },
            };
            slots.push(ws::PlayerSlot {
                slot_index: slot.index,
                kind,
                team: match slot.team {
                    0 => ws::TeamChoice::None,
                    n => ws::TeamChoice::Numbered(n),
                },
                color_idx: slot.color.unwrap_or(slot.index),
                ready: slot.ready,
                ..ws::PlayerSlot::open(slot.index)
            });
        }
        let s = &staging.settings;
        let index = |v: Option<u16>, default: usize| v.map_or(default, usize::from);
        let flag = |name: &str, default: bool| s.flags.get(name).copied().unwrap_or(default);
        let d = ws::GameSettings::default();
        let settings = ws::GameSettings {
            game_name: staging.game.name.clone(),
            game_mode: match s.mode {
                None | Some(ApiMode::RandomMap) => ws::GameMode::RandomMap,
                Some(ApiMode::SavedGame) => ws::GameMode::SavedGame,
                Some(ApiMode::Scenario) => ws::GameMode::Scenario,
            },
            selected_file: s.file_name.clone(),
            map_type_idx: index(s.map_type, d.map_type_idx),
            map_size_idx: index(s.map_size, d.map_size_idx),
            starting_epoch_idx: index(s.start_epoch, d.starting_epoch_idx),
            ending_epoch_idx: index(s.end_epoch, d.ending_epoch_idx),
            resources_idx: index(s.resources, d.resources_idx),
            variant_idx: index(s.variant, d.variant_idx),
            difficulty_idx: index(s.difficulty, d.difficulty_idx),
            game_speed_idx: index(s.speed, d.game_speed_idx),
            unit_limit: s.unit_limit.map_or(d.unit_limit, u32::from),
            wonders_idx: index(s.wonders, d.wonders_idx),
            reveal_map: flag("reveal_map", d.reveal_map),
            lock_teams: flag("lock_teams", d.lock_teams),
            lock_speed: flag("lock_speed", d.lock_speed),
            custom_civs_allowed: flag("custom_civs_allowed", d.custom_civs_allowed),
            victory_allowed: flag("victory_allowed", d.victory_allowed),
        };
        let cleared = self.staging_chat_cleared;
        let chat = state
            .staging_chat
            .iter()
            .filter(|c| c.seq >= cleared)
            .map(|c| {
                let line = &c.line;
                let whisper = match (line.scope, &c.to) {
                    (ChatScope::Whisper, Some(to)) => Some(GameWhisper::Outgoing(to.name.clone())),
                    (ChatScope::Whisper, None) => Some(GameWhisper::Incoming(self.whisper_target(&line.from))),
                    _ => None,
                };
                ws::ChatEntry {
                    sender: line.from.name.clone(),
                    text: line.text.clone(),
                    is_system: line.scope == ChatScope::Announcement,
                    emote: false,
                    is_team: line.scope == ChatScope::Team,
                    whisper,
                }
            })
            .collect();
        let chat_peers = staging
            .slots
            .iter()
            .filter_map(|s| s.user.as_ref())
            .filter(|u| me.as_ref() != Some(&u.id))
            .map(|u| self.whisper_target(u))
            .collect();
        let me_number = me.as_ref().map_or(0, |id| client_number(self.users.number(id)));
        let mut snap = ws::Snapshot {
            texts,
            map_types,
            colors,
            local_player_id: me_number,
            local_player_name: state.my_name().unwrap_or_default().to_owned(),
            is_host: me.as_ref() == Some(&host),
            slots,
            observers,
            settings,
            chat,
            internet: true,
            chat_peers,
            ..Default::default()
        };
        while snap.slots.len() < ws::MAX_PLAYER_SLOTS {
            snap.slots.push(ws::PlayerSlot::open(snap.slots.len() as u8));
        }
        snap.slots.truncate(ws::MAX_PLAYER_SLOTS);
        snap.observers.truncate(ws::MAX_OBSERVER_SLOTS);
        Some(snap)
    }

    /// The staging room's action.
    pub fn staging_action(&mut self, action: ws::Action) {
        use ws::Action as A;
        let settings = |f: fn(&mut ApiSettings)| {
            let mut patch = ApiSettings::default();
            f(&mut patch);
            patch
        };
        let one = |v: usize| Some(u16::try_from(v).unwrap_or(u16::MAX));
        let action = match action {
            A::SetSlotKind { slot, kind } => {
                let kind = match kind {
                    ws::SlotKind::Open => ApiSlotKind::Open,
                    ws::SlotKind::Closed => ApiSlotKind::Closed,
                    ws::SlotKind::Computer => ApiSlotKind::Computer,
                    ws::SlotKind::Human { .. } | ws::SlotKind::Reserved { .. } => return,
                };
                self.slot(slot, SlotPatch { kind: Some(kind), ..Default::default() })
            }
            A::SetObserverKind { slot, kind } => {
                let kind = match kind {
                    ws::ObserverKind::Open => ApiSlotKind::Observer,
                    ws::ObserverKind::Closed => ApiSlotKind::Closed,
                    ws::ObserverKind::Human { .. } => return,
                };
                let index = self.observer_index(slot);
                index.map(|index| LobbyAction::SetSlot {
                    index,
                    patch: SlotPatch { kind: Some(kind), ..Default::default() },
                })
            }
            A::SetSlotTeam { slot, team } => {
                let team = match team {
                    ws::TeamChoice::None | ws::TeamChoice::Random => 0,
                    ws::TeamChoice::Numbered(n) => n,
                };
                self.slot(slot, SlotPatch { team: Some(team), ..Default::default() })
            }
            A::SetSlotColor { slot, color_idx } => {
                self.slot(slot, SlotPatch { color: Some(color_idx), ..Default::default() })
            }
            A::KickPlayer { player_id, ban } => {
                self.user(u32::from(player_id)).map(|user| LobbyAction::Kick { user, ban })
            }
            A::SetGameMode(mode) => {
                let mode = match mode {
                    ws::GameMode::RandomMap => ApiMode::RandomMap,
                    ws::GameMode::SavedGame => ApiMode::SavedGame,
                    ws::GameMode::Scenario => ApiMode::Scenario,
                };
                Some(LobbyAction::SetSettings(ApiSettings { mode: Some(mode), ..Default::default() }))
            }
            A::SetMapType(v) => Some(LobbyAction::SetSettings(ApiSettings { map_type: one(v), ..Default::default() })),
            A::SetMapSize(v) => Some(LobbyAction::SetSettings(ApiSettings { map_size: one(v), ..Default::default() })),
            A::SetEpochRange { start, end } => Some(LobbyAction::SetSettings(ApiSettings {
                start_epoch: one(start),
                end_epoch: one(end),
                ..Default::default()
            })),
            A::SetResources(v) => {
                Some(LobbyAction::SetSettings(ApiSettings { resources: one(v), ..Default::default() }))
            }
            A::SetVariant(v) => Some(LobbyAction::SetSettings(ApiSettings { variant: one(v), ..Default::default() })),
            A::SetDifficulty(v) => {
                Some(LobbyAction::SetSettings(ApiSettings { difficulty: one(v), ..Default::default() }))
            }
            A::SetGameSpeed(v) => Some(LobbyAction::SetSettings(ApiSettings { speed: one(v), ..Default::default() })),
            A::SetUnitLimit(v) => Some(LobbyAction::SetSettings(ApiSettings {
                unit_limit: Some(u16::try_from(v).unwrap_or(u16::MAX)),
                ..Default::default()
            })),
            A::SetWonders(v) => Some(LobbyAction::SetSettings(ApiSettings { wonders: one(v), ..Default::default() })),
            A::SetFlag { name, value } => {
                let mut patch = settings(|_| {});
                patch.flags.insert(name.to_owned(), value);
                Some(LobbyAction::SetSettings(patch))
            }
            A::SendChat(text) => Some(LobbyAction::StagingChat { text, team_only: false }),
            A::SendTeamChat(text) => Some(LobbyAction::StagingChat { text, team_only: true }),
            A::SendWhisper { target, text } => self.user(target.user_id).map(|to| LobbyAction::Whisper { to, text }),
            A::ClearChat { .. } => {
                self.staging_chat_cleared = cleared_after(&self.state().staging_chat, self.staging_chat_cleared);
                None
            }
            A::SetReady(ready) => Some(LobbyAction::SetReady(ready)),
            A::LaunchGame => Some(LobbyAction::Launch),
            A::LeaveGame => Some(LobbyAction::LeaveGame),
            // the original's citizens and observe options, join requests, browser tabs and chat commands are WON's
            A::SetSlotCitizens { .. }
            | A::SetObserving { .. }
            | A::ChatCommand { .. }
            | A::SelectTab(_)
            | A::Browse(_)
            | A::AnswerJoin { .. } => None,
        };
        if let Some(mut action) = action {
            if let LobbyAction::SetSettings(patch) = &mut action {
                self.keep_file(patch);
            }
            self.send(action);
        }
    }

    /// A settings patch keeps the room's scenario or saved game (the patch's `file` and `fileName` are always sent:
    /// null would clear them), unless it changes the game type.
    fn keep_file(&self, patch: &mut ApiSettings) {
        let Some(current) = self.state().staging.as_ref().map(|staging| &staging.settings) else { return };
        if patch.mode.is_none() || patch.mode == current.mode {
            patch.file.clone_from(&current.file);
            patch.file_name.clone_from(&current.file_name);
        }
    }

    /// The service's slot index of the screen's player slot `slot`.
    fn slot(&self, slot: usize, patch: SlotPatch) -> Option<LobbyAction> {
        let staging = self.state().staging.as_ref()?;
        let players = staging.slots.iter().filter(|s| s.kind != ApiSlotKind::Observer);
        let index = players.clone().nth(slot).map(|s| s.index).or_else(|| u8::try_from(slot).ok())?;
        Some(LobbyAction::SetSlot { index, patch })
    }

    fn observer_index(&self, slot: usize) -> Option<u8> {
        let staging = self.state().staging.as_ref()?;
        staging.slots.iter().filter(|s| s.kind == ApiSlotKind::Observer).nth(slot).map(|s| s.index)
    }
}

fn room_id(number: u32) -> RoomId {
    RoomId { address: number, port: 0, group: None }
}

/// A user's number as the screens' client id.
fn client_number(number: u32) -> u16 {
    u16::try_from(number).unwrap_or(u16::MAX)
}

/// The game list's skill column (`CreateGame::skill`: Open, Novice, Intermediate, Advanced, Expert).
fn skill_number(skill: SkillLevel) -> u8 {
    match skill {
        SkillLevel::Beginner => 1,
        SkillLevel::Intermediate => 2,
        SkillLevel::Advanced => 3,
        SkillLevel::Expert => 4,
    }
}

fn skill_level(number: u8) -> Option<SkillLevel> {
    match number {
        1 => Some(SkillLevel::Beginner),
        2 => Some(SkillLevel::Intermediate),
        3 => Some(SkillLevel::Advanced),
        4 => Some(SkillLevel::Expert),
        _ => None,
    }
}

fn friend_status(user: &UserSummary) -> FriendStatus {
    match user.presence {
        Presence::Online | Presence::Away => FriendStatus::Online,
        Presence::InRoom => FriendStatus::InChat,
        Presence::InStaging | Presence::InGame => FriendStatus::InGame,
    }
}

/// The `/clear` mark that hides every line of `chat` (by number, so the log dropping its oldest lines at its cap
/// does not hide the lines after); `mark` when there is nothing to clear.
fn cleared_after(chat: &[Chat], mark: u64) -> u64 {
    chat.last().map_or(mark, |last| mark.max(last.seq + 1))
}

fn chat_entry(chat: &Chat, me: Option<&Id>) -> wi::LobbyChatEntry {
    let line = &chat.line;
    let channel = match line.scope {
        ChatScope::Room | ChatScope::Game | ChatScope::Team => wi::ChatChannel::Room,
        ChatScope::Whisper => wi::ChatChannel::Whisper,
        ChatScope::Announcement => wi::ChatChannel::System,
    };
    // an outgoing whisper names its receiver
    let recipient = (line.scope == ChatScope::Whisper && me == Some(&line.from.id))
        .then(|| chat.to.as_ref().map(|u| u.name.clone()))
        .flatten();
    wi::LobbyChatEntry {
        timestamp: format!("{:02}:{:02}", line.at.hour(), line.at.minute()),
        sender: line.from.name.clone(),
        recipient,
        text: line.text.clone(),
        channel,
    }
}

#[cfg(test)]
#[path = "protocol_tests.rs"]
mod tests;
