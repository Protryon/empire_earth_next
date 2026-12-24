//! The LAN screen's live host on the lobby protocol: the lobby's shell owns the LAN page (its tabs, Options, Help, the
//! LAN name: `crate::lobby`), while the game list comes from L3's discovery browser,
//! Direct Connect from the saved `lan.direct` list, and Host and Join from the lobby service's LAN mode, whose
//! staging room is the Internet's staging screen (docs/progress/lan-on-lobby-protocol-plan.md L4). A launch goes to
//! the game through `lobby_launch.rs` (L5); a host's saved game is chosen from the saved-game
//! list and shared through the pocket lobby. Leaving the LAN page (another lobby page) leaves its game.

use std::cell::RefCell;
use std::mem::ManuallyDrop;
use std::time::{Duration, Instant};

use crate::lobby::types::{GameOption, GameOptions, HelpBrowserState, LanTab, LobbyOptionsState};
use crate::lobby::{prefs, shell, strings};
use ee_net::lobby::discovery::{Browser, DiscoveryConfig, Pings};
use ee_net::lobby::lan;
use ee_net::lobby::{LanSetup, LobbyService};
use ee_net::runtime::NetHandle;

use super::super::{lan_lobby, lobby_dialogs, lobby_staging as ws};
use super::lan::{map_type_text, starting_epoch_text, LiveLanLobbyHost};
use super::lan_backend::LanBackend;
use super::lan_protocol::{direct_rows, found_rows, LanCommand, LanLobby};
use super::protocol::{DialogCommand, Leaving};
use super::protocol_live::FileWork;

/// How long after a failed bind the discovery browser is tried again.
const BROWSER_RETRY: Duration = Duration::from_secs(5);

struct Live {
    lobby: LanLobby<LanBackend>,
    net: NetHandle,
    browser: Option<Browser>,
    browser_tried: Option<Instant>,
    pings: Pings,
    /// The launches handed to the game this run.
    launched: u32,
}

// The UI thread's. Never dropped: the service lives as long as the program, so that nothing of it is torn down while
// the thread ends.
thread_local! {
    static LIVE: RefCell<Option<ManuallyDrop<Live>>> = const { RefCell::new(None) };
}

/// The network start-up made the LAN lobby.
fn started() -> bool {
    with(|_| ()).is_some()
}

/// Runs `f` on the LAN lobby (`None` before the network start-up). `f` must not come back here.
fn with<T>(f: impl FnOnce(&mut Live) -> T) -> Option<T> {
    crate::ui_runtime::ui_objects::check_ui_thread("the LAN lobby");
    LIVE.with_borrow_mut(|live| live.as_deref_mut().map(f))
}

fn lookup(resource: &str, name: &str) -> Option<String> {
    strings::strings().get(resource, name).map(str::to_owned)
}

/// Makes the LAN mode's lobby service on the game's network runtime (once, at the network start-up, beside the
/// Internet's).
pub fn start(handle: &NetHandle, version: &str, build: &crate::gamecpp::entry::BuildIdentity) {
    let service = LobbyService::lan(version, handle, LanSetup::game());
    let backend = LanBackend::new(service, Some(crate::gamecpp::entry::lobby_identity(build)));
    let lobby = LanLobby::new(backend, lookup, lan::read_direct());
    let live =
        Live { lobby, net: handle.clone(), browser: None, browser_tried: None, pings: Pings::new(handle), launched: 0 };
    LIVE.set(Some(ManuallyDrop::new(live)));
}

/// The lobby shows its LAN page.
pub(in super::super) fn active() -> bool {
    shell::on_lan_page() && started()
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
    start_browser();
    let polled = with(|l| {
        let launches = l.lobby.poll();
        l.launched += launches.len() as u32;
        let state = l.lobby.lobby().state();
        let (staging, me, file) = (state.staging.clone(), state.me().cloned(), state.game_file.clone());
        if let Some(browser) = &mut l.browser {
            if browser.poll() {
                l.lobby.set_found(browser.games().to_vec());
            }
        }
        l.pings.ping(l.lobby.ping_targets());
        let direct = l.lobby.take_direct_changed().then(|| l.lobby.direct().to_vec());
        (launches, staging, me, file, direct)
    });
    let Some((launches, staging, me, file, direct)) = polled else { return };
    if let Some(direct) = direct {
        lan::save_direct(&direct);
    }
    for launch in launches {
        let direct = super::lan_launch::direct_launch(launch, staging.as_ref(), me.as_ref(), file.as_ref());
        if let Some(direct) = direct {
            super::lobby_launch::begin_direct(direct);
        }
    }
}

/// Starts the discovery browser when there is none, again some time after a failed bind.
fn start_browser() {
    let due = with(|l| {
        let due = l.browser.is_none() && l.browser_tried.is_none_or(|tried| tried.elapsed() >= BROWSER_RETRY);
        due.then(|| {
            l.browser_tried = Some(Instant::now());
            l.net.clone()
        })
    });
    let Some(net) = due.flatten() else { return };
    match Browser::start(&net, &DiscoveryConfig::lan()) {
        Ok(browser) => {
            with(|l| l.browser = Some(browser));
        }
        Err(error) => eprintln!("lan: the discovery browser cannot listen: {error}"),
    }
}

/// Once a pump: a LAN game left open behind another lobby page (the player switched pages while in it) is left (a
/// host's leaving dissolves it), unless it is being launched or played.
pub(in super::super) fn watch_page() {
    if !started() || active() || super::lobby_launch::busy() {
        return;
    }
    if !(shell::is_shown() && shell::is_open()) {
        return;
    }
    with(|l| {
        use super::backend::{LobbyAction, LobbyBackend as _};
        use ee_net::lobby::Connection;
        if matches!(l.lobby.backend().service().state().connection, Connection::InLan { .. } | Connection::SigningIn) {
            eprintln!("lan: the LAN page was left: leaving its game");
            l.lobby.lobby().backend_mut().send(LobbyAction::SignOut);
        }
    });
}

/// After a launched LAN game: leaves `game` on the LAN lobby service (false: it is not the staged game any more).
pub(super) fn leave_game(game: &ee_lobby_api::Id) -> bool {
    with(|l| {
        let staged = l.lobby.in_staging()
            && l.lobby.lobby().state().staging.as_ref().is_some_and(|staging| &staging.game.id == game);
        if staged {
            l.lobby.lobby().staging_action(ws::Action::LeaveGame);
        }
        staged
    })
    .unwrap_or(false)
}

/// The three options the browser's columns show, as the staging screen's options.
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

/// The shell's page with the LAN lobby's games: each question takes only the state it asks for.
struct LobbyLanHost;

impl lan_lobby::LanLobbyHost for LobbyLanHost {
    fn texts(&mut self) -> lan_lobby::Texts {
        LiveLanLobbyHost.texts()
    }
    fn in_staging(&mut self) -> bool {
        with(|l| l.lobby.in_staging()).unwrap_or(false)
    }
    fn active_tab(&mut self) -> LanTab {
        shell::lan_tab()
    }
    fn player_name(&mut self) -> String {
        prefs::lan_name()
    }
    fn pending_pings(&mut self) -> usize {
        with(|l| l.pings.pending()).unwrap_or(0)
    }
    fn games(&mut self) -> Vec<lan_lobby::LanGameRow> {
        with(|l| found_rows(l.lobby.found(), |lobby| l.pings.millis(lobby), columns)).unwrap_or_default()
    }
    fn direct_games(&mut self) -> Vec<lan_lobby::LanGameRow> {
        with(|l| direct_rows(l.lobby.direct(), |lobby| l.pings.millis(lobby))).unwrap_or_default()
    }
    fn lobby_options(&mut self) -> LobbyOptionsState {
        prefs::options_state()
    }
    fn help_state(&mut self) -> HelpBrowserState {
        shell::help_state()
    }
}

/// The LAN screen's model.
pub(in super::super) fn read_snapshot() -> lan_lobby::Snapshot {
    lan_lobby::Snapshot::read(&mut LobbyLanHost)
}

/// A LAN screen action: the browser's here, the page's (tabs, Options, Help, the name) the shell's.
pub(in super::super) fn dispatch(action: lan_lobby::Action) {
    let name = prefs::lan_name();
    let command = with(|l| {
        let command = l.lobby.action(action, &name);
        if command == LanCommand::Refresh {
            l.lobby.set_found(Vec::new());
            if let Some(browser) = &l.browser {
                let _ = browser.refresh();
            }
        }
        command
    });
    if let Some(LanCommand::Forward(action)) = command {
        super::lan::dispatch_page_action(action);
    }
}

/// Asks whether to leave the LAN game (false: not in one).
pub(super) fn ask_leave(leaving: Leaving) -> bool {
    with(|l| l.lobby.lobby().ask_leave(leaving)).unwrap_or(false)
}

/// Leaves the LAN game, if this player is in one.
pub(super) fn log_out() {
    with(|l| l.lobby.lobby().log_out());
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
    let command = with(|l| l.lobby.staging_action(action));
    if let Some(work) = command.and_then(FileWork::of_staging) {
        with(|l| work.hand_to(l.lobby.lobby()));
    }
}

pub(in super::super) fn dialogs_snapshot() -> Option<lobby_dialogs::Snapshot> {
    let texts = lobby_dialogs::Texts::read(lookup);
    with(|l| l.lobby.dialogs_snapshot(texts))?
}

pub(in super::super) fn dialogs_action(action: lobby_dialogs::Action, sim_world: &ee_sim::World) {
    let command = with(|l| l.lobby.dialogs_action(action));
    if let Some(DialogCommand::Leave(leaving)) = command {
        return super::live::leave(leaving);
    }
    if let Some(work) = command.and_then(|command| FileWork::of_dialog(command, sim_world)) {
        with(|l| work.hand_to(l.lobby.lobby()));
    }
}

/// The fixture's line on the LAN lobby service (tools/harness/README.md, "The LAN game gate"): the switch, the LAN
/// page shown on the lobby protocol, in a LAN game, hosting, the games found, the saved Direct Connect entries,
/// the humans in the staging room and how many are ready, the staging room's chat lines, the game's saved game held,
/// a LAN dialog open, the launches handed to the game, the computers in the staging room. Empty before the network start-up.
pub fn lannet_line() -> String {
    if !started() {
        return String::new();
    }
    let fields = with(|l| {
        use super::backend::LobbyBackend as _;
        let state = l.lobby.backend().state();
        let dialog = l.lobby.has_dialog();
        let humans: Vec<_> = state
            .staging
            .iter()
            .flat_map(|staging| staging.slots.iter())
            .filter(|slot| slot.kind == ee_lobby_api::SlotKind::Human && slot.user.is_some())
            .collect();
        let slots = state.staging.iter().flat_map(|staging| staging.slots.iter());
        let computers = slots.filter(|slot| slot.kind == ee_lobby_api::SlotKind::Computer).count();
        // Report the launch settings acknowledged by the lobby, including its defaults.
        // The fixture must wait for those after a click, before cycling the same control again.
        let settings = state.staging.as_ref().map_or_else(String::new, |room| {
            let o = crate::lobby::launch::options(&room.settings);
            format!(
                " map_size {} map_type {} resources {} unit_limit {} epoch_end {} variant {} wonders {}",
                o.map_size.map_or(-1, i64::from),
                o.map_type,
                o.resources,
                o.unit_limit,
                o.epoch_end,
                o.variant,
                o.wonders,
            )
        });
        format!(
            " ingame {} hosting {} found {} direct {} staging {} ready {} chat {} file {} dialog {} launched {} computers {computers}{settings}",
            u8::from(state.staging.is_some()),
            u8::from(l.lobby.backend().service().hosted_lobby().is_some()),
            l.lobby.found().len(),
            l.lobby.direct().len(),
            humans.len(),
            humans.iter().filter(|slot| slot.ready).count(),
            state.staging_chat.len(),
            u8::from(state.game_file.is_some()),
            u8::from(dialog),
            l.launched,
        )
    });
    let page = u8::from(active());
    format!("lannet protocol lobby page {page}{}\n", fields.unwrap_or_default())
}
