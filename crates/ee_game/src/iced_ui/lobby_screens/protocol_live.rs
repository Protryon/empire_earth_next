//! The Internet page on the lobby service: the lobby's Internet page (its login and rooms) shows the screens over
//! [`ProtocolLobby`], and their dialogs and staging room too. WON's Internet stack is not reached from here; the LAN
//! and Direct Connect pages stay the lobby's.

use ee_lobby_api::GameMode;

use crate::lobby::game_files::{self, FileSeats};
use crate::lobby::strings;

use super::backend::{LobbyBackend, NoService};
use super::protocol::{DialogCommand, ProtocolLobby, StagingCommand};
use super::services::LOBBY;

type Session = ProtocolLobby<Box<dyn LobbyBackend + Send>>;

/// The lobby service behind the Internet page, and its launches of this run.
pub(super) struct Service {
    lobby: Session,
    launched: u32,
}

impl Service {
    fn new(backend: Box<dyn LobbyBackend + Send>) -> Self {
        let lookup = |r: &str, n: &str| strings::strings().get(r, n).map(str::to_owned);
        Self { lobby: ProtocolLobby::new(backend, lookup), launched: 0 }
    }
}

/// Makes the lobby service (`config.yaml`'s `lobby` block; an empty `server`: LAN only, the screens show no
/// server) on the game's network runtime and puts it behind the screens. Once, after the network start-up summed
/// the identity. Never blocks: the server info and a remembered sign-in load on the runtime.
pub fn start_service(handle: &ee_net::runtime::NetHandle, build: &crate::gamecpp::entry::BuildIdentity) {
    LOBBY.with(|lobby| lobby.pages.start(|| make_services(handle, build)));
}

fn make_services(
    handle: &ee_net::runtime::NetHandle,
    build: &crate::gamecpp::entry::BuildIdentity,
) -> (Service, super::lan_protocol_live::Live) {
    // The game version ("v1.00.1234": the version and the lobby checksum's low bits) as dotted numbers, which the
    // server compares with its minimum client version
    let text = String::from_utf8_lossy(&build.version).into_owned();
    let version = text.trim_end_matches('\0').trim_start_matches('v').to_owned();
    // the profile folder of the game's one player (`Users\default`, made at start-up); the game runs in its data
    // root
    let profile = std::env::current_dir().unwrap_or_default().join("Users").join("default");
    let remember = ee_net::lobby::RememberStore::in_profile(profile);
    let service = ee_net::lobby::LobbyService::from_config(&version, handle, remember);
    let identity = crate::gamecpp::entry::lobby_identity(build);
    let backend = Box::new(super::service_backend::ServiceBackend::new(service, Some(identity)).discover_duels(handle));
    let internet = Service::new(backend);
    let lan = super::lan_protocol_live::make_lan(handle, &version, build);
    (internet, lan)
}

/// The lobby shows its Internet page (the login or the rooms): the service's screens stand in for it.
pub(in super::super) fn active() -> bool {
    crate::lobby::shell::on_internet_page()
}

/// Runs `f` on the service (made on first use, without a server when none was started). `f` must not come back here.
fn with_service<T>(f: impl FnOnce(&mut Service) -> T) -> T {
    crate::ui_runtime::ui_objects::check_ui_thread("the Internet lobby");
    LOBBY.with(|lobby| lobby.pages.internet(|| Service::new(Box::new(NoService::default())), f))
}

/// Runs `f` on the Internet lobby. `f` must not come back here.
pub(in super::super) fn with<T>(f: impl FnOnce(&mut Session) -> T) -> T {
    with_service(|service| f(&mut service.lobby))
}

/// Once a pump: the service's notices.
pub(in super::super) fn poll() {
    let (launches, staging, me, file) = with_service(|service| {
        let launches = service.lobby.poll();
        service.launched += launches.len() as u32;
        if let Some(session) = super::super::mailbox(|m| m.crossplay.clone()) {
            let state = service.lobby.state();
            if state.staging.as_ref().is_some_and(|room| room.game.id == session.game) {
                let outgoing = {
                    let mut chat = session.chat.lock();
                    let mut next = chat.received;
                    state.match_chat(&mut next, &mut chat.incoming);
                    chat.received = next;
                    std::mem::take(&mut chat.outgoing)
                };
                for line in outgoing {
                    use crate::iced_ui::chat_input::MatchLine;
                    match line {
                        MatchLine::Selected { text, peers, local, humans } => {
                            for to in service.lobby.state().match_recipients(peers, local, humans) {
                                service
                                    .lobby
                                    .backend_mut()
                                    .send(super::backend::LobbyAction::Whisper { to, text: text.clone() });
                            }
                            let name = service.lobby.state().my_name().unwrap_or_default().to_owned();
                            session.chat.lock().incoming.push((name, text, true));
                        }
                        MatchLine::Local(text) => {
                            let name = service.lobby.state().my_name().unwrap_or_default().to_owned();
                            session.chat.lock().incoming.push((name, text, true));
                        }
                        MatchLine::Room(text) => service
                            .lobby
                            .backend_mut()
                            .send(super::backend::LobbyAction::StagingChat { text, team_only: false }),
                    }
                }
            }
        }
        let state = service.lobby.state();
        (launches, state.staging.clone(), state.me().cloned(), state.game_file.clone())
    });
    for launch in launches {
        super::lobby_launch::begin(launch, staging.as_ref(), me.as_ref(), file.as_ref());
    }
}

/// The fixture's line on the lobby service (tools/harness/README.md, "The Internet game gate"): signed in, in a
/// room, the room's chat lines, the games listed, the humans in this player's staging room and how many of them
/// are ready, the launches received, the room's members the server shows in a game (staging or playing), the
/// staging room's file held and how many of its people hold it.
pub fn lobbynet_line() -> String {
    with_service(|service| {
        let state = service.lobby.state();
        let humans: Vec<_> = state
            .staging
            .iter()
            .flat_map(|staging| staging.slots.iter())
            .filter(|slot| slot.kind == ee_lobby_api::SlotKind::Human && slot.user.is_some())
            .collect();
        let holders = state.staging.iter().flat_map(|staging| staging.slots.iter());
        let holders = holders.filter(|slot| slot.user.is_some() && slot.has_files).count();
        format!(
            "lobbynet signedin {} room {} chat {} games {} staging {} ready {} launched {} away {} file {} files {}\n",
            u8::from(state.account.is_some()),
            u8::from(state.room.is_some()),
            state.chat.len(),
            state.games.len(),
            humans.len(),
            humans.iter().filter(|slot| slot.ready).count(),
            service.launched,
            state.room.iter().flat_map(|room| room.members.iter()).filter(|member| in_game(member.presence)).count(),
            u8::from(state.game_file.is_some()),
            holders,
        )
    })
}

/// The server shows the user in a game (its staging room, or playing).
fn in_game(presence: ee_lobby_api::Presence) -> bool {
    matches!(presence, ee_lobby_api::Presence::InStaging | ee_lobby_api::Presence::InGame)
}

/// A command's file work done (the Internet's and the LAN page's), for the lobby to show or share: the files are
/// read before the lobby is taken again.
pub(super) enum FileWork {
    /// The host's file picker lists the game type's files.
    Picker { mode: GameMode, files: Vec<String> },
    /// The chosen file, a saved game's seats from its header.
    Share { mode: GameMode, name: String, bytes: Vec<u8>, seats: FileSeats },
    /// The chosen file cannot be read (said on stderr).
    Unreadable,
}

impl FileWork {
    /// The work a staging room command asks for.
    pub(super) fn of_staging(command: StagingCommand) -> Option<Self> {
        match command {
            StagingCommand::None => None,
            StagingCommand::ListFiles(mode) => Some(Self::Picker { mode, files: game_files::list(mode) }),
        }
    }

    /// The work a dialog command asks for.
    pub(super) fn of_dialog(command: DialogCommand, sim_world: &ee_sim::World) -> Option<Self> {
        let DialogCommand::ShareFile { mode, name } = command else { return None };
        let bytes = match game_files::read(mode, &name) {
            Ok(bytes) => bytes,
            Err(error) => {
                eprintln!("lobby: the file {name}: {error}");
                return Some(Self::Unreadable);
            }
        };
        let Some(seats) = game_files::file_seats(mode, &name, sim_world) else {
            eprintln!("lobby: the {mode:?} {name}: its header cannot be read");
            return Some(Self::Unreadable);
        };
        eprintln!("lobby: sharing the {mode:?} {name} ({} bytes, {seats:?})", bytes.len());
        Some(Self::Share { mode, name, bytes, seats })
    }

    pub(super) fn hand_to<B: LobbyBackend>(self, lobby: &mut ProtocolLobby<B>) {
        match self {
            Self::Picker { mode, files } => lobby.show_game_files(mode, files),
            Self::Share { mode, name, bytes, seats } => lobby.share_file(mode, &name, bytes, Some(&seats)),
            Self::Unreadable => lobby.show_file_error(),
        }
    }
}

/// An action on the Internet game's staging room.
pub(in super::super) fn staging_action(action: super::super::lobby_staging::Action) {
    let command = with(|l| l.staging_action(action));
    if let Some(work) = FileWork::of_staging(command) {
        with(|l| work.hand_to(l));
    }
}

/// An action on the Internet page's dialog.
pub(in super::super) fn dialogs_action(action: super::super::lobby_dialogs::Action, sim_world: &ee_sim::World) {
    let command = with(|l| l.dialogs_action(action));
    if let DialogCommand::Leave(leaving) = command {
        return super::live::leave(leaving);
    }
    if let Some(work) = FileWork::of_dialog(command, sim_world) {
        with(|l| work.hand_to(l));
    }
}

/// The lobby's texts for the Internet screen.
pub(in super::super) fn internet_texts() -> super::super::lobby_internet::Texts {
    super::super::lobby_internet::Texts::read(|r, n| strings::strings().get(r, n).map(str::to_owned))
}

pub(in super::super) fn dialogs_texts() -> super::super::lobby_dialogs::Texts {
    super::super::lobby_dialogs::Texts::read(|r, n| strings::strings().get(r, n).map(str::to_owned))
}
