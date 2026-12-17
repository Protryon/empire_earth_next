//! The LAN screen (`lan_lobby`) on the lobby protocol (docs/progress/lan-on-lobby-protocol-plan.md L4), behind
//! `lan.protocol: lobby` in `config.yaml`: [`LanLobby`] keeps what the LAN browser shows and does beside the lobby
//! service's staging room (a [`ProtocolLobby`] over the LAN backend, `lan_backend.rs`):
//! - the LAN games L3's discovery browser found ([`LanLobby::set_found`]) as the LAN tab's rows, with their pings;
//! - the saved Direct Connect list (`lan.direct`, [`DirectEntry`]) as the Direct Connect tab's rows, its Add dialog
//!   (`lobby_dialogs`' Direct Connect form) and Remove;
//! - Join (a found game's pocket lobby, or a saved address) and Host (the pocket lobby) by the LAN name;
//! - the host's saved game: the staging room's Game Type -> Saved Game opens the saved-game list (`lobby_dialogs`'
//!   file dialog, as the LAN room's `EELobbyFileDialog`); the chosen one is shared through the pocket lobby
//!   ([`LanSession::share_saved_game`]) and every other player's service fetches it before the launch.
//!
//! The tabs, Options, Help, the LAN name and Exit stay the lobby's ([`LanCommand::Forward`]) until L6.

use std::net::{IpAddr, SocketAddr};

use crate::lobby::types::GameKey;
use ee_lobby_api::{GameStatus, ProblemCode, SkillLevel};
use ee_net::lobby::discovery::{BrowserOptions, FoundGame};
use ee_net::lobby::lan::{found_lobby_url, lobby_url, DirectEntry};

use super::super::lan_lobby::{self, LanGameRow};
use super::super::{lobby_dialogs, lobby_staging as ws};
use super::backend::LobbyBackend;
use super::lan_backend::{LanHostForm, LanSession};
use super::problem;
use super::protocol::ProtocolLobby;
use super::server_details::Server;

/// A lobby string by resource and name.
type Lookup = dyn Fn(&str, &str) -> Option<String> + Send;

/// A dialog of the LAN browser's own (the staging room's are the [`ProtocolLobby`]'s).
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum LanDialog {
    /// Direct Connect -> Add: a name and an address.
    DirectConnect,
    /// A refusal with its text.
    Message { title: String, text: String },
    /// The host's saved games to share (their file names in `Data\Saved Games`, `.ees` included), one selected.
    SavedGames { files: Vec<String>, selected: Option<usize> },
    /// The game at `lobby` needs a password: asked, then joined again by `name`.
    Password { lobby: ee_net::lobby::lan::Url, name: String },
}

/// What the live host does after a LAN screen action.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum LanCommand {
    /// Done here.
    None,
    /// Ask the LAN for its games again (the discovery browser's query).
    Refresh,
    /// The lobby's (the tabs, Options, Help, the LAN name, Exit).
    Forward(lan_lobby::Action),
    /// List the saved games for the host to choose from ([`LanLobby::show_saved_games`]).
    ListSavedGames,
}

/// What the live host does after a dialog's action.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum DialogCommand {
    /// Done here.
    None,
    /// Share this saved game (its file name in `Data\Saved Games`) with the game's players.
    ShareSavedGame(String),
}

/// A found game's row key: its pocket lobby's IPv4 address and port (an IPv6 lobby's address folded to four
/// bytes).
pub fn found_key(lobby: SocketAddr) -> GameKey {
    let ip = match lobby.ip() {
        IpAddr::V4(ip) => ip.octets(),
        IpAddr::V6(ip) => {
            let folded = ip
                .octets()
                .chunks(4)
                .fold(0u32, |sum, part| sum.rotate_left(7) ^ u32::from_be_bytes([part[0], part[1], part[2], part[3]]));
            // never a found IPv4 lobby's: 0.x.x.x is not announced
            let [_, b, c, d] = folded.to_be_bytes();
            [0, b, c, d]
        }
    };
    let [hi, lo] = lobby.port().to_be_bytes();
    GameKey([ip[0], ip[1], ip[2], ip[3], hi, lo])
}

/// A saved Direct Connect entry's row key: its place in the list.
pub fn direct_key(index: usize) -> GameKey {
    let [hi, lo] = u16::try_from(index).unwrap_or(u16::MAX).to_be_bytes();
    GameKey([255, 255, 255, 255, hi, lo])
}

/// A saved entry's pocket lobby as a socket address (to ping it), when its host is an IP address.
pub fn direct_socket(entry: &DirectEntry) -> Option<SocketAddr> {
    let url = lobby_url(&entry.address).ok()?;
    let ip: IpAddr = url.host_str()?.trim_start_matches('[').trim_end_matches(']').parse().ok()?;
    Some(SocketAddr::new(ip, url.port()?))
}

/// The game list's skill column (`CreateGame::skill`: Open, Novice, Intermediate, Advanced, Expert).
fn skill_number(skill: Option<SkillLevel>) -> u8 {
    match skill {
        None => 0,
        Some(SkillLevel::Beginner) => 1,
        Some(SkillLevel::Intermediate) => 2,
        Some(SkillLevel::Advanced) => 3,
        Some(SkillLevel::Expert) => 4,
    }
}

/// The LAN tab's rows for the found games. `ping` is a lobby's round trip in milliseconds; `columns` the Starting
/// Epoch and Map Type columns' texts of a game's options.
pub fn found_rows(
    games: &[FoundGame],
    ping: impl Fn(SocketAddr) -> Option<u16>,
    columns: impl Fn(&BrowserOptions) -> (String, String),
) -> Vec<LanGameRow> {
    games
        .iter()
        .map(|found| {
            let game = &found.announce.game;
            let (starting_epoch, map_type) = columns(&found.announce.options);
            LanGameRow {
                key: found_key(found.lobby),
                name: game.name.clone(),
                address: found.lobby.ip().to_string(),
                players: u16::from(game.players),
                max_players: u16::from(game.max_players),
                ping: ping(found.lobby),
                has_password: game.password_protected,
                in_progress: game.status != GameStatus::Open,
                joinable: game.status == GameStatus::Open && game.players < game.max_players,
                skill: skill_number(game.skill),
                details: Default::default(),
                starting_epoch,
                map_type,
            }
        })
        .collect()
}

/// The Direct Connect tab's rows for the saved entries (what a game is there shows once joined).
pub fn direct_rows(entries: &[DirectEntry], ping: impl Fn(SocketAddr) -> Option<u16>) -> Vec<LanGameRow> {
    entries
        .iter()
        .enumerate()
        .map(|(index, entry)| LanGameRow {
            key: direct_key(index),
            name: entry.name.clone(),
            address: entry.address.clone(),
            ping: direct_socket(entry).and_then(&ping),
            joinable: true,
            ..LanGameRow::default()
        })
        .collect()
}

/// The LAN browser over the lobby protocol and its staging room.
pub struct LanLobby<B> {
    lobby: ProtocolLobby<B>,
    direct: Vec<DirectEntry>,
    /// The direct list changed since [`LanLobby::take_direct_changed`].
    direct_changed: bool,
    found: Vec<FoundGame>,
    dialog: Option<LanDialog>,
    lookup: Box<Lookup>,
    language: String,
}

impl<B: LobbyBackend + LanSession> LanLobby<B> {
    pub fn new(
        backend: B,
        language: &str,
        lookup: impl Fn(&str, &str) -> Option<String> + Send + Clone + 'static,
        direct: Vec<DirectEntry>,
    ) -> Self {
        Self {
            lobby: ProtocolLobby::new(backend, language, lookup.clone()),
            direct,
            direct_changed: false,
            found: Vec::new(),
            dialog: None,
            lookup: Box::new(lookup),
            language: language.to_owned(),
        }
    }

    /// The staging room's controller (the staging screen and its dialogs).
    pub fn lobby(&mut self) -> &mut ProtocolLobby<B> {
        &mut self.lobby
    }

    pub fn backend(&self) -> &B {
        self.lobby.backend()
    }

    /// Once a frame: the service's notices through the staging room's controller (the launches returned), and a
    /// join refused for its password asks for one.
    pub fn poll(&mut self) -> Vec<ee_lobby_api::Launch> {
        let launches = self.lobby.poll();
        if let Some((lobby, name)) = self.lobby.backend_mut().password_needed() {
            self.dialog = Some(LanDialog::Password { lobby, name });
        }
        launches
    }

    /// The staging room is up (hosting or joined).
    pub fn in_staging(&self) -> bool {
        self.lobby.in_staging()
    }

    /// A dialog is open: the browser's or the staging room's.
    pub fn has_dialog(&self) -> bool {
        self.dialog.is_some() || self.lobby.dialog().is_some()
    }

    #[cfg(test)]
    pub fn dialog(&self) -> Option<&LanDialog> {
        self.dialog.as_ref()
    }

    /// The games the discovery browser holds.
    pub fn set_found(&mut self, games: Vec<FoundGame>) {
        self.found = games;
    }

    pub fn found(&self) -> &[FoundGame] {
        &self.found
    }

    /// The saved Direct Connect list.
    pub fn direct(&self) -> &[DirectEntry] {
        &self.direct
    }

    /// Whether the Direct Connect list changed (to save it) since the last call.
    pub fn take_direct_changed(&mut self) -> bool {
        std::mem::take(&mut self.direct_changed)
    }

    /// The pocket lobbies to ping: the found games' and the saved addresses that are IP addresses.
    pub fn ping_targets(&self) -> Vec<SocketAddr> {
        let found = self.found.iter().map(|game| game.lobby);
        found.chain(self.direct.iter().filter_map(direct_socket)).collect()
    }

    /// A typed Direct Connect address that is not one (`WONStatus.InvalidAddress`, then the address).
    fn show_bad_address(&mut self, address: &str) {
        let text = (self.lookup)("WONStatus", "InvalidAddress").unwrap_or_else(|| "The address is invalid.".to_owned());
        let text = format!("{text}\n{}", address.trim());
        self.dialog = Some(LanDialog::Message { title: problem::title(&self.lookup), text });
    }

    /// The saved games for the host to choose from (after [`LanCommand::ListSavedGames`]), by file name.
    pub fn show_saved_games(&mut self, files: Vec<String>) {
        self.dialog = Some(LanDialog::SavedGames { files, selected: None });
    }

    /// The staging room's action: the host's Game Type -> Saved Game lists the saved games first (the game type
    /// changes with the shared file; a cancel keeps the room's), the rest is the staging room's.
    pub fn staging_action(&mut self, action: ws::Action) -> LanCommand {
        if action == ws::Action::SetGameMode(ws::GameMode::SavedGame) {
            return LanCommand::ListSavedGames;
        }
        self.lobby.staging_action(action);
        LanCommand::None
    }

    fn show_message(&mut self, code: ProblemCode, detail: Option<String>) {
        let mut text = problem::text(code, &self.language, &self.lookup);
        if let Some(detail) = detail {
            text = format!("{text}\n{detail}");
        }
        self.dialog = Some(LanDialog::Message { title: problem::title(&self.lookup), text });
    }

    /// A LAN screen action. `player_name` is the LAN name the game is hosted or joined with.
    pub fn action(&mut self, action: lan_lobby::Action, player_name: &str) -> LanCommand {
        use lan_lobby::Action as A;
        match action {
            A::AddDirectConnect => self.dialog = Some(LanDialog::DirectConnect),
            A::RemoveDirectConnect(key) => {
                if let Some(index) = (0..self.direct.len()).find(|&i| direct_key(i) == key) {
                    self.direct.remove(index);
                    self.direct_changed = true;
                }
            }
            A::JoinGame { target, password } => {
                if self.in_staging() {
                    return LanCommand::None;
                }
                let lobby = match target.server {
                    Server::Lan(key) => self
                        .found
                        .iter()
                        .find(|game| found_key(game.lobby) == key)
                        .map(|game| Ok(found_lobby_url(game.lobby))),
                    Server::Direct(key) => (0..self.direct.len())
                        .find(|&i| direct_key(i) == key)
                        .map(|i| lobby_url(&self.direct[i].address).map_err(|_| self.direct[i].address.clone())),
                    Server::Internet(_) => None,
                };
                match lobby {
                    Some(Ok(lobby)) => self.lobby.backend_mut().join(lobby, player_name, &password),
                    Some(Err(address)) => self.show_bad_address(&address),
                    // the row went away meanwhile
                    None => self.show_message(ProblemCode::NotFound, None),
                }
            }
            A::HostGame { name, password } => {
                if !self.in_staging() {
                    let form = LanHostForm { game_name: name, password, player_name: player_name.to_owned() };
                    self.lobby.backend_mut().host(form);
                }
            }
            A::RefreshGames => return LanCommand::Refresh,
            // the rows' details and pings are the browser's own; the WON query has no counterpart
            A::Inspect(..) | A::StopRefresh => {}
            other => return LanCommand::Forward(other),
        }
        LanCommand::None
    }

    /// The dialog screen's model: the browser's dialog, else the staging room's.
    pub fn dialogs_snapshot(&self, texts: lobby_dialogs::Texts) -> Option<lobby_dialogs::Snapshot> {
        let dialog = match self.dialog.as_ref() {
            Some(LanDialog::DirectConnect) => {
                lobby_dialogs::LobbyDialog::DirectConnect(lobby_dialogs::DirectConnectDialog::new())
            }
            Some(LanDialog::Message { title, text }) => {
                lobby_dialogs::LobbyDialog::Error(lobby_dialogs::ErrorScreen::new(title.clone(), text.clone(), false))
            }
            Some(LanDialog::Password { .. }) => {
                let prompt = (self.lookup)("LobbyGlobal", "Password").unwrap_or_default();
                lobby_dialogs::LobbyDialog::Password(lobby_dialogs::PasswordDialog::new(prompt))
            }
            Some(LanDialog::SavedGames { files, selected }) => {
                let names = files.iter().map(|file| saved_game_name(file).to_owned()).collect();
                lobby_dialogs::LobbyDialog::LobbyFile(lobby_dialogs::LobbyFileDialog::from_lobby(names, *selected))
            }
            None => return self.lobby.dialogs_snapshot(texts),
        };
        Some(lobby_dialogs::Snapshot { dialog, texts })
    }

    /// A dialog's action: the browser's dialog, else the staging room's.
    pub fn dialogs_action(&mut self, action: lobby_dialogs::Action) -> DialogCommand {
        let Some(dialog) = self.dialog.take() else {
            self.lobby.dialogs_action(action);
            return DialogCommand::None;
        };
        match (dialog, action) {
            (LanDialog::Password { lobby, name }, lobby_dialogs::Action::SubmitPassword(password)) => {
                self.lobby.backend_mut().join(lobby, &name, &password)
            }
            (dialog @ LanDialog::Password { .. }, lobby_dialogs::Action::DirectConnect { .. })
            | (dialog @ LanDialog::Password { .. }, lobby_dialogs::Action::CreateGame(_)) => self.dialog = Some(dialog),
            (LanDialog::SavedGames { files, selected }, lobby_dialogs::Action::LoadSavedGame { index }) => {
                match index.or(selected).and_then(|index| files.get(index)) {
                    Some(file) => return DialogCommand::ShareSavedGame(file.clone()),
                    // Load with nothing selected does nothing
                    None => self.dialog = Some(LanDialog::SavedGames { files, selected }),
                }
            }
            // a saved game is not deleted from here; other typed actions keep the list open
            (LanDialog::SavedGames { files, selected }, action)
                if !matches!(action, lobby_dialogs::Action::DismissDialog) =>
            {
                let selected = match action {
                    lobby_dialogs::Action::DeleteSavedGame { index } => index.or(selected),
                    _ => selected,
                };
                self.dialog = Some(LanDialog::SavedGames { files, selected });
            }
            (LanDialog::DirectConnect, lobby_dialogs::Action::DirectConnect { name, address }) => {
                if lobby_url(&address).is_err() {
                    self.show_bad_address(&address);
                    return DialogCommand::None;
                }
                let Some(entry) = DirectEntry::new(&name, &address) else { return DialogCommand::None };
                match self.direct.iter_mut().find(|known| known.address == entry.address) {
                    Some(known) => known.name = entry.name,
                    None => self.direct.push(entry),
                }
                self.direct_changed = true;
            }
            // a typed action the open dialog does not take keeps it open
            (
                LanDialog::DirectConnect,
                lobby_dialogs::Action::SubmitPassword(_) | lobby_dialogs::Action::CreateGame(_),
            ) => self.dialog = Some(LanDialog::DirectConnect),
            // OK on a message, Cancel on the form or the list
            _ => {}
        }
        DialogCommand::None
    }
}

/// A saved game's name as the list shows it: its file name without `.ees`.
pub fn saved_game_name(file: &str) -> &str {
    match file.len().checked_sub(4) {
        Some(at) if file.is_char_boundary(at) && file[at..].eq_ignore_ascii_case(".ees") => &file[..at],
        _ => file,
    }
}

#[cfg(test)]
#[path = "lan_protocol_tests.rs"]
mod tests;
