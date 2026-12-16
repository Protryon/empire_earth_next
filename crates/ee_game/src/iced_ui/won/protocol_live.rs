//! The Internet page on the lobby service: the lobby's Internet page (its login and rooms) shows the screens over
//! [`ProtocolLobby`], and their dialogs and staging room too. WON's Internet stack is not reached from here; the LAN
//! and Direct Connect pages stay the lobby's.

use std::sync::{Mutex, MutexGuard};

use ee_won_lobby::lobbystrings;

use super::backend::{LobbyBackend, NoService};
use super::protocol::ProtocolLobby;

type Session = ProtocolLobby<Box<dyn LobbyBackend + Send>>;

fn session() -> MutexGuard<'static, Option<Session>> {
    static SESSION: Mutex<Option<Session>> = Mutex::new(None);
    SESSION.lock().unwrap_or_else(|e| e.into_inner())
}

/// The lobby service the screens talk to; without one the screens show no server.
pub fn install_backend(backend: Box<dyn LobbyBackend + Send>) {
    let lookup = |r: &str, n: &str| lobbystrings::strings().get(r, n).map(str::to_owned);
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
}

/// The lobby shows its Internet page (the login or the rooms): the service's screens stand in for it.
pub(in super::super) fn active() -> bool {
    ee_won_lobby::lanview::on_login_screen() || ee_won_lobby::lanview::on_internet_screen()
}

/// Runs `f` on the session (made on first use, with no service when none was installed).
pub(in super::super) fn with<T>(f: impl FnOnce(&mut Session) -> T) -> T {
    let mut guard = session();
    let lobby = guard.get_or_insert_with(|| {
        let lookup = |r: &str, n: &str| lobbystrings::strings().get(r, n).map(str::to_owned);
        ProtocolLobby::new(Box::new(NoService::default()), super::fonts::installed_language(), lookup)
    });
    f(lobby)
}

/// The launches the service announced, for the game's launch over the relay (P4; none are started yet).
#[allow(dead_code)] // the launch over the relay (P4) takes them
pub fn take_launches() -> Vec<ee_lobby_api::Launch> {
    std::mem::take(&mut *launches())
}

fn launches() -> MutexGuard<'static, Vec<ee_lobby_api::Launch>> {
    static LAUNCHES: Mutex<Vec<ee_lobby_api::Launch>> = Mutex::new(Vec::new());
    LAUNCHES.lock().unwrap_or_else(|e| e.into_inner())
}

/// Once a pump: the service's notices.
pub(in super::super) fn poll() {
    let new = with(|l| l.poll());
    launches().extend(new);
}

/// The lobby's texts for the Internet screen.
pub(in super::super) fn internet_texts() -> super::super::won_internet::Texts {
    super::super::won_internet::Texts::read(|r, n| lobbystrings::strings().get(r, n).map(str::to_owned))
}

pub(in super::super) fn dialogs_texts() -> super::super::won_dialogs::Texts {
    super::super::won_dialogs::Texts::read(|r, n| lobbystrings::strings().get(r, n).map(str::to_owned))
}
