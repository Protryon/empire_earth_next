//! The LAN lobby on the lobby service (docs/progress/lan-on-lobby-protocol-plan.md L4): [`LanBackend`] puts the
//! LAN mode of `ee_net::lobby::LobbyService` behind the screens' seam ([`LobbyBackend`]), so the staging screen the
//! Internet uses (`protocol.rs` over `lobby_staging`) runs LAN games. The state and the staging actions map as the
//! Internet's (`service_backend.rs`); what differs:
//! - there is no account: the screens' "me" is the LAN member (`LobbyState::lan_member`);
//! - hosting starts the pocket lobby ([`LanSession::host`], or the screens' `HostGame` with the LAN name), and a
//!   game is joined by its lobby's address and a LAN name ([`LanSession::join`]), not by a listed game's id;
//! - the account, room, friend and whisper actions do nothing (a pocket lobby serves none);
//! - the end of a LAN game's session is no message: the staging room closes (a kick still says so);
//! - a join without a password that the game refuses for its password asks for one ([`LanSession::password_needed`]:
//!   a Direct Connect row does not know whether its game has one) instead of saying it is wrong.

use ee_lobby_api::{GameSettings, Identity};
use ee_net::lobby::lan::Url;
use ee_net::lobby::{self as service, ActionKind, LanHost, LanJoinRequest, LobbyProblem, LobbyService, Secret};

use super::backend::{LobbyAction, LobbyBackend, LobbyNotice, LobbyState};
use super::service_backend::{map_action, map_notice, map_state, Local};

/// The most players a LAN game takes (the staging screen's slots).
pub const LAN_MAX_PLAYERS: u8 = 8;

/// A LAN game to host, from the LAN screen's form.
#[derive(Clone, PartialEq, Eq)]
pub struct LanHostForm {
    pub game_name: String,
    /// Empty: open to all.
    pub password: String,
    /// The host's LAN name.
    pub player_name: String,
}

impl std::fmt::Debug for LanHostForm {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("LanHostForm")
            .field("game_name", &self.game_name)
            .field("password", &(!self.password.is_empty()).then_some("***"))
            .field("player_name", &self.player_name)
            .finish()
    }
}

/// What the LAN screen asks of the LAN lobby beyond the screens' seam.
pub trait LanSession {
    /// Hosts a LAN game (the pocket lobby starts; the staging room opens once the host is in).
    fn host(&mut self, form: LanHostForm);
    /// Joins the LAN game whose pocket lobby is at `lobby`, by `player_name` (`password` empty: none).
    fn join(&mut self, lobby: Url, player_name: &str, password: &str);
    /// The host plays the saved game `name` (`bytes`): it is uploaded to the pocket lobby and named in the game's
    /// settings; every other player's service fetches it before the launch.
    fn share_saved_game(&mut self, name: &str, bytes: Vec<u8>);
    /// A join without a password was refused for the game's password: its lobby and LAN name, to ask for one and
    /// join again (once).
    fn password_needed(&mut self) -> Option<(Url, String)>;
}

/// The LAN mode's action for the screens' (`None`: nothing to send). `name` is the LAN name a hosted game takes.
pub fn map_lan_action(
    action: LobbyAction,
    state: &service::LobbyState,
    local: &Local,
    name: &str,
) -> Option<service::LobbyAction> {
    match action {
        LobbyAction::HostGame(game) => Some(service::LobbyAction::HostLan(LanHost {
            game_name: game.name,
            password: game.password.filter(|p| !p.is_empty()).map(Secret::new),
            name: name.to_owned(),
            max_players: game.max_players.clamp(2, LAN_MAX_PLAYERS),
            identity: identity(local),
            settings: GameSettings::default(),
        })),
        // leaving the LAN lobby leaves its game
        LobbyAction::SignOut => Some(service::LobbyAction::SignOut),
        // a LAN game is joined by its lobby's address (`LanSession::join`); a pocket lobby has no accounts, rooms,
        // friends or whispers
        LobbyAction::JoinGame { .. }
        | LobbyAction::Retry
        | LobbyAction::SignIn { .. }
        | LobbyAction::CreateAccount(_)
        | LobbyAction::RefreshRooms
        | LobbyAction::JoinRoom { .. }
        | LobbyAction::CreateRoom { .. }
        | LobbyAction::SendChat(_)
        | LobbyAction::Whisper { .. }
        | LobbyAction::Friend { .. }
        | LobbyAction::Ignore { .. }
        | LobbyAction::RefreshGames => None,
        other => map_action(other, state, local),
    }
}

/// The screens' notice for the LAN mode's (`None`: the screens show it otherwise, or not at all).
pub fn map_lan_notice(notice: service::LobbyNotice) -> Option<LobbyNotice> {
    match notice {
        // the LAN game is over (left, dissolved, its host gone): the staging room closes
        service::LobbyNotice::SessionEnded(_) => None,
        // the staging reload after lost events: the stream's end says the rest
        service::LobbyNotice::Refused { action: ActionKind::Resync | ActionKind::ServerInfo, .. } => None,
        service::LobbyNotice::Refused { problem: LobbyProblem::NotConfigured, .. } => None,
        other => map_notice(other),
    }
}

fn identity(local: &Local) -> Identity {
    local.identity.clone().unwrap_or_else(|| Identity {
        build: "unknown".to_owned(),
        data: "unknown".to_owned(),
        mods: None,
    })
}

/// The LAN mode of [`LobbyService`] as the screens' [`LobbyBackend`].
pub struct LanBackend {
    service: LobbyService,
    local: Local,
    /// The LAN name a hosted game takes (the last one hosted or joined with).
    name: String,
    /// The last join: its lobby, LAN name and whether it gave a password.
    joining: Option<(Url, String, bool)>,
    password_needed: Option<(Url, String)>,
    state: LobbyState,
    mapped: Option<(u64, Local)>,
}

impl LanBackend {
    /// `service` must be the LAN mode's ([`LobbyService::lan`]).
    pub fn new(service: LobbyService, identity: Option<Identity>) -> Self {
        let local = Local { identity, ..Local::default() };
        let state = map_state(service.state(), &local);
        Self { service, local, name: String::new(), joining: None, password_needed: None, state, mapped: None }
    }

    /// The service (tests, the fixture's line).
    pub fn service(&self) -> &LobbyService {
        &self.service
    }

    /// A game is being joined or hosted, or is held.
    #[cfg(test)]
    pub fn busy(&self) -> bool {
        !matches!(self.service.state().connection, service::Connection::SignedOut | service::Connection::Disabled)
    }

    fn remap(&mut self) {
        let key = (self.service.state().revision, self.local.clone());
        if self.mapped.as_ref() != Some(&key) {
            self.state = map_state(self.service.state(), &self.local);
            self.mapped = Some(key);
        }
    }
}

impl LanSession for LanBackend {
    fn host(&mut self, form: LanHostForm) {
        self.name = form.player_name;
        let password = (!form.password.is_empty()).then_some(form.password);
        let game =
            super::backend::HostGame { name: form.game_name, password, max_players: LAN_MAX_PLAYERS, skill: None };
        self.send(LobbyAction::HostGame(game));
    }

    fn join(&mut self, lobby: Url, player_name: &str, password: &str) {
        self.name = player_name.to_owned();
        let password = (!password.is_empty()).then(|| Secret::new(password));
        self.joining = Some((lobby.clone(), player_name.to_owned(), password.is_some()));
        self.password_needed = None;
        let identity = identity(&self.local);
        let request = LanJoinRequest { lobby, name: player_name.to_owned(), password, identity };
        self.service.act(service::LobbyAction::JoinLan(request));
        self.remap();
    }

    fn share_saved_game(&mut self, name: &str, bytes: Vec<u8>) {
        let data = service::FileData::new(bytes);
        let mode = ee_lobby_api::GameMode::SavedGame;
        self.service.act(service::LobbyAction::ShareFile { mode, name: name.to_owned(), data });
        self.remap();
    }

    fn password_needed(&mut self) -> Option<(Url, String)> {
        self.password_needed.take()
    }
}

impl LobbyBackend for LanBackend {
    fn state(&self) -> &LobbyState {
        &self.state
    }

    fn send(&mut self, action: LobbyAction) {
        if let Some(action) = map_lan_action(action, self.service.state(), &self.local, &self.name) {
            self.service.act(action);
        }
        self.remap();
    }

    fn poll(&mut self) -> Vec<LobbyNotice> {
        self.service.poll();
        let mut notices = Vec::new();
        for notice in self.service.take_notices() {
            if let service::LobbyNotice::Refused { action: ActionKind::JoinLan, problem } = &notice {
                if problem.code() == Some(ee_lobby_api::ProblemCode::WrongPassword) {
                    if let Some((lobby, name, false)) = self.joining.take() {
                        self.password_needed = Some((lobby, name));
                        continue;
                    }
                }
            }
            notices.extend(map_lan_notice(notice));
        }
        if let Some(launch) = self.service.take_launch() {
            notices.push(LobbyNotice::Launch(launch));
        }
        self.remap();
        notices
    }
}

#[cfg(test)]
#[path = "lan_backend_tests.rs"]
mod tests;
