//! The LAN screen's live host on the lobby protocol (`lan.protocol: lobby` in `config.yaml`; the default `won`
//! keeps the WON LAN lobby, `lan.rs`): the WON lobby still owns the LAN page (its tabs, Options, Help, the LAN
//! name), while the game list comes from L3's discovery browser, Direct Connect from the saved `lan.direct` list,
//! and Host and Join from the lobby service's LAN mode, whose staging room is the Internet's staging screen
//! (docs/progress/lan-on-lobby-protocol-plan.md L4). A launch goes to the game through `lan_launch.rs` (L5).

use std::sync::{Mutex, MutexGuard, OnceLock};
use std::time::{Duration, Instant};

use ee_net::lobby::discovery::{Browser, DiscoveryConfig, Pings};
use ee_net::lobby::lan::{self, LanProtocol};
use ee_net::lobby::{LanSetup, LobbyService};
use ee_net::runtime::NetHandle;
use ee_won_lobby::lanview::{self, GameOption, GameOptions};
use ee_won_lobby::lobbystrings;

use super::super::{lan_lobby, won_dialogs, won_staging as ws};
use super::lan::{map_type_text, starting_epoch_text, LiveLanLobbyHost};
use super::lan_backend::LanBackend;
use super::lan_protocol::{direct_rows, found_rows, LanCommand, LanLobby};

/// How long after a failed bind the discovery browser is tried again.
const BROWSER_RETRY: Duration = Duration::from_secs(5);

struct Live {
    lobby: LanLobby<LanBackend>,
    net: NetHandle,
    browser: Option<Browser>,
    browser_tried: Option<Instant>,
    pings: Pings,
}

/// `lan.protocol`, read once at the network start-up.
static PROTOCOL: OnceLock<LanProtocol> = OnceLock::new();

fn live() -> MutexGuard<'static, Option<Live>> {
    static LIVE: Mutex<Option<Live>> = Mutex::new(None);
    LIVE.lock().unwrap_or_else(|e| e.into_inner())
}

fn with<T>(f: impl FnOnce(&mut Live) -> T) -> Option<T> {
    live().as_mut().map(f)
}

fn lookup(resource: &str, name: &str) -> Option<String> {
    lobbystrings::strings().get(resource, name).map(str::to_owned)
}

/// Reads `lan.protocol` and, for `lobby`, makes the LAN mode's lobby service on the game's network runtime (once,
/// at the network start-up, beside the Internet's).
pub fn start(handle: &NetHandle, version: &str) {
    let protocol = *PROTOCOL.get_or_init(lan::read_protocol);
    if protocol != LanProtocol::Lobby {
        return;
    }
    let service = LobbyService::lan(version, handle, LanSetup::game());
    let backend = LanBackend::new(service, Some(crate::gamecpp::entry::lobby_identity()));
    let lobby = LanLobby::new(backend, super::fonts::installed_language(), lookup, lan::read_direct());
    *live() = Some(Live { lobby, net: handle.clone(), browser: None, browser_tried: None, pings: Pings::new(handle) });
}

/// The LAN page runs on the lobby protocol: `lan.protocol: lobby` and the WON lobby shows its LAN page.
pub(in super::super) fn active() -> bool {
    PROTOCOL.get() == Some(&LanProtocol::Lobby) && lanview::is_open() && lanview::on_lan_screen() && live().is_some()
}

/// This player is in a LAN game's staging room on the lobby protocol.
pub(in super::super) fn in_staging() -> bool {
    active() && with(|l| l.lobby.in_staging()).unwrap_or(false)
}

/// A dialog of the LAN page's or its staging room's is open.
pub(in super::super) fn has_dialog() -> bool {
    with(|l| l.lobby.has_dialog()).unwrap_or(false)
}

/// Once a pump while active: the service's results and notices (a launch handed to the game), the discovery
/// browser's games and the pings.
pub(in super::super) fn poll() {
    let launches = with(|l| {
        let launches = l.lobby.lobby().poll();
        let state = l.lobby.lobby().state();
        let (staging, me) = (state.staging.clone(), state.me().cloned());
        if l.browser.is_none() && l.browser_tried.is_none_or(|tried| tried.elapsed() >= BROWSER_RETRY) {
            l.browser_tried = Some(Instant::now());
            match Browser::start(&l.net, &DiscoveryConfig::lan()) {
                Ok(browser) => l.browser = Some(browser),
                Err(error) => eprintln!("lan: the discovery browser cannot listen: {error}"),
            }
        }
        if let Some(browser) = &mut l.browser {
            if browser.poll() {
                l.lobby.set_found(browser.games().to_vec());
            }
        }
        l.pings.ping(l.lobby.ping_targets());
        if l.lobby.take_direct_changed() {
            lan::save_direct(l.lobby.direct());
        }
        (launches, staging, me)
    });
    let Some((launches, staging, me)) = launches else { return };
    for launch in launches {
        // TODO(L5): the hook's implementation starts the game (`won_glue/internet.rs`)
        let _ = super::lan_launch::hand_off(launch, staging.as_ref(), me.as_ref());
    }
}

/// The three options the browser's columns show, as the WON lobby's options.
fn columns(options: &ee_net::lobby::discovery::BrowserOptions) -> (String, String) {
    use ee_lobby_api::game::GameMode;
    let mut o = GameOptions::default();
    o.0[GameOption::GameType as usize] = match options.mode {
        None | Some(GameMode::RandomMap) => 0,
        Some(GameMode::SavedGame) => 1,
        Some(GameMode::Scenario) => 2,
    };
    o.0[GameOption::MapType as usize] = options.map_type.map_or(0, u32::from);
    // an unknown epoch shows none (the column's text is empty from 16)
    o.0[GameOption::StartEpoch as usize] = options.start_epoch.map_or(u32::MAX, u32::from);
    (starting_epoch_text(&o), map_type_text(&o))
}

struct LobbyLanHost<'a>(&'a mut Live);

impl lan_lobby::LanLobbyHost for LobbyLanHost<'_> {
    fn texts(&mut self) -> lan_lobby::Texts {
        LiveLanLobbyHost.texts()
    }
    fn in_staging(&mut self) -> bool {
        self.0.lobby.in_staging()
    }
    fn active_tab(&mut self) -> lanview::LanTab {
        lanview::active_tab()
    }
    fn player_name(&mut self) -> String {
        lanview::player_name()
    }
    fn pending_pings(&mut self) -> usize {
        self.0.pings.pending()
    }
    fn games(&mut self) -> Vec<lan_lobby::LanGameRow> {
        let pings = &self.0.pings;
        found_rows(self.0.lobby.found(), |lobby| pings.millis(lobby), columns)
    }
    fn direct_games(&mut self) -> Vec<lan_lobby::LanGameRow> {
        let pings = &self.0.pings;
        direct_rows(self.0.lobby.direct(), |lobby| pings.millis(lobby))
    }
    fn lobby_options(&mut self) -> lanview::LobbyOptionsState {
        lanview::lobby_options()
    }
    fn help_state(&mut self) -> lanview::HelpBrowserState {
        lanview::help_state()
    }
}

/// The LAN screen's model.
pub(in super::super) fn read_snapshot() -> Option<lan_lobby::Snapshot> {
    with(|l| lan_lobby::Snapshot::read(&mut LobbyLanHost(l)))
}

/// A LAN screen action: the browser's here, the page's (tabs, Options, Help, the name, Exit) the WON lobby's.
pub(in super::super) fn dispatch(action: lan_lobby::Action) {
    let name = lanview::player_name();
    let command = with(|l| {
        let command = l.lobby.action(action, &name);
        if matches!(command, LanCommand::Forward(lan_lobby::Action::ExitLobby)) {
            // leaving the lobby leaves the LAN game
            use super::backend::{LobbyAction, LobbyBackend as _};
            l.lobby.lobby().backend_mut().send(LobbyAction::SignOut);
        }
        if command == LanCommand::Refresh {
            l.lobby.set_found(Vec::new());
            if let Some(browser) = &l.browser {
                let _ = browser.refresh();
            }
        }
        command
    });
    if let Some(LanCommand::Forward(action)) = command {
        super::lan::dispatch_won_lan_action(action);
    }
}

/// The staging screen's model for the LAN game (`None`: not in one).
pub(in super::super) fn staging_snapshot(
    texts: ws::Texts,
    map_types: Vec<String>,
    colors: Vec<[u8; 3]>,
) -> Option<ws::Snapshot> {
    let mut snap = with(|l| l.lobby.lobby().staging_snapshot(texts, map_types, colors))??;
    // the LAN page's chrome, not the Internet's
    snap.internet = false;
    Some(snap)
}

pub(in super::super) fn staging_action(action: ws::Action) {
    with(|l| l.lobby.lobby().staging_action(action));
}

pub(in super::super) fn dialogs_snapshot() -> Option<won_dialogs::Snapshot> {
    let texts = won_dialogs::Texts::read(lookup);
    with(|l| l.lobby.dialogs_snapshot(texts))?
}

pub(in super::super) fn dialogs_action(action: won_dialogs::Action) {
    with(|l| l.lobby.dialogs_action(action));
}

/// The fixture's line on the LAN lobby service (for L5's harness): the switch, in a LAN game, hosting, the games
/// found, the saved Direct Connect entries, the humans in the staging room and how many are ready. Empty with
/// `lan.protocol: won`.
pub fn lannet_line() -> String {
    let protocol = PROTOCOL.get().copied().unwrap_or_default();
    if protocol != LanProtocol::Lobby {
        return String::new();
    }
    let protocol = protocol.as_str();
    let fields = with(|l| {
        use super::backend::LobbyBackend as _;
        let state = l.lobby.backend().state();
        let humans: Vec<_> = state
            .staging
            .iter()
            .flat_map(|staging| staging.slots.iter())
            .filter(|slot| slot.kind == ee_lobby_api::SlotKind::Human && slot.user.is_some())
            .collect();
        format!(
            " ingame {} hosting {} found {} direct {} staging {} ready {}",
            u8::from(state.staging.is_some()),
            u8::from(l.lobby.backend().service().hosted_lobby().is_some()),
            l.lobby.found().len(),
            l.lobby.direct().len(),
            humans.len(),
            humans.iter().filter(|slot| slot.ready).count(),
        )
    });
    format!("lannet protocol {protocol}{}\n", fields.unwrap_or_default())
}
