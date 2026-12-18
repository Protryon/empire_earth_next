//! The Internet page on the lobby service: the lobby's Internet page (its login and rooms) shows the screens over
//! [`ProtocolLobby`], and their dialogs and staging room too. WON's Internet stack is not reached from here; the LAN
//! and Direct Connect pages stay the lobby's.

use std::sync::atomic::{AtomicU32, Ordering};
use std::sync::{Mutex, MutexGuard};

use crate::lobby::strings;

use super::backend::{LobbyBackend, NoService};
use super::protocol::{DialogCommand, ProtocolLobby, StagingCommand};

type Session = ProtocolLobby<Box<dyn LobbyBackend + Send>>;

fn session() -> MutexGuard<'static, Option<Session>> {
    static SESSION: Mutex<Option<Session>> = Mutex::new(None);
    SESSION.lock().unwrap_or_else(|e| e.into_inner())
}

/// The lobby service the screens talk to; without one the screens show no server.
pub fn install_backend(backend: Box<dyn LobbyBackend + Send>) {
    let lookup = |r: &str, n: &str| strings::strings().get(r, n).map(str::to_owned);
    *session() = Some(ProtocolLobby::new(backend, super::fonts::installed_language(), lookup));
}

/// Makes the lobby service (`config.yaml`'s `lobby` block; an empty `server`: LAN only, the screens show no
/// server) on the game's network runtime and puts it behind the screens. Once, after the network start-up summed
/// the identity. Never blocks: the server info and a remembered sign-in load on the runtime.
pub fn start_service(handle: &ee_net::runtime::NetHandle) {
    // `gGameVersion` ("v1.00.1234": the version and the lobby checksum's low bits) as dotted numbers, which the
    // server compares with its minimum client version
    let text = String::from_utf8_lossy(&crate::gamecpp::server_direct::game_version()).into_owned();
    let version = text.trim_end_matches('\0').trim_start_matches('v').to_owned();
    // the profile folder of the game's one player (`Users\default`, made at start-up); the game runs in its data
    // root
    let profile = std::env::current_dir().unwrap_or_default().join("Users").join("default");
    let remember = ee_net::lobby::RememberStore::in_profile(profile);
    let service = ee_net::lobby::LobbyService::from_config(&version, handle, remember);
    let identity = crate::gamecpp::entry::lobby_identity();
    install_backend(Box::new(super::service_backend::ServiceBackend::new(service, Some(identity))));
    // the LAN page's service (`lan.protocol: lobby`)
    super::lan_protocol_live::start(handle, &version);
}

/// The lobby shows its Internet page (the login or the rooms): the service's screens stand in for it.
pub(in super::super) fn active() -> bool {
    crate::lobby::shell::on_internet_page()
}

/// Runs `f` on the session (made on first use, with no service when none was installed).
pub(in super::super) fn with<T>(f: impl FnOnce(&mut Session) -> T) -> T {
    let mut guard = session();
    let lobby = guard.get_or_insert_with(|| {
        let lookup = |r: &str, n: &str| strings::strings().get(r, n).map(str::to_owned);
        ProtocolLobby::new(Box::new(NoService::default()), super::fonts::installed_language(), lookup)
    });
    f(lobby)
}

/// The launches that arrived this run (the fixture's `lobbynet ... launched`).
static LAUNCHED: AtomicU32 = AtomicU32::new(0);

/// Once a pump: the service's notices.
pub(in super::super) fn poll() {
    let (launches, staging, me, file) = with(|l| {
        let launches = l.poll();
        let state = l.state();
        (launches, state.staging.clone(), state.me().cloned(), state.game_file.clone())
    });
    for launch in launches {
        LAUNCHED.fetch_add(1, Ordering::AcqRel);
        super::lobby_launch::begin(launch, staging.as_ref(), me.as_ref(), file.as_ref());
    }
}

/// The fixture's line on the lobby service (tools/harness/README.md, "The Internet game gate"): signed in, in a
/// room, the room's chat lines, the games listed, the humans in this player's staging room and how many of them
/// are ready, the launches received, the room's members the server shows in a game (staging or playing), the
/// staging room's file held and how many of its people hold it.
pub fn lobbynet_line() -> String {
    with(|l| {
        let state = l.state();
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
            LAUNCHED.load(Ordering::Acquire),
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

/// A staging room command the live host carries out (the Internet's and the LAN page's): the host's file picker
/// lists the game type's files.
pub(super) fn carry_out_staging<B: LobbyBackend>(lobby: &mut ProtocolLobby<B>, command: StagingCommand) {
    if let StagingCommand::ListFiles(mode) = command {
        lobby.show_game_files(mode, crate::lobby::game_files::list(mode));
    }
}

/// A dialog command the live host carries out: the chosen file read (a saved game's seats from its header) and
/// shared with the game's players.
pub(super) fn carry_out_dialog<B: LobbyBackend>(
    lobby: &mut ProtocolLobby<B>,
    command: DialogCommand,
    sim_world: &ee_sim::World,
) {
    use crate::lobby::game_files;
    let DialogCommand::ShareFile { mode, name } = command else { return };
    let bytes = match game_files::read(mode, &name) {
        Ok(bytes) => bytes,
        Err(error) => {
            eprintln!("lobby: the file {name}: {error}");
            return lobby.show_file_error();
        }
    };
    let Some(seats) = game_files::file_seats(mode, &name, sim_world) else {
        eprintln!("lobby: the {mode:?} {name}: its header cannot be read");
        return lobby.show_file_error();
    };
    eprintln!("lobby: sharing the {mode:?} {name} ({} bytes, {seats:?})", bytes.len());
    lobby.share_file(mode, &name, bytes, Some(&seats));
}

/// The lobby's texts for the Internet screen.
pub(in super::super) fn internet_texts() -> super::super::lobby_internet::Texts {
    super::super::lobby_internet::Texts::read(|r, n| strings::strings().get(r, n).map(str::to_owned))
}

pub(in super::super) fn dialogs_texts() -> super::super::lobby_dialogs::Texts {
    super::super::lobby_dialogs::Texts::read(|r, n| strings::strings().get(r, n).map(str::to_owned))
}
