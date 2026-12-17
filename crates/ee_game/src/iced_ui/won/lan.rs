//! The LAN page's live host before the LAN lobby service has started (`lan_protocol_live` has the page's games,
//! Host and Join): the lobby shell's tabs, Options and Help, the texts through `crate::lobby::strings`; and the
//! page's own actions (its tabs, Options, Help, the name, Exit), run on the shell (UI thread).

use crate::lobby::types::{GameOption, GameOptions, HelpBrowserState, LanTab, LobbyOptionsState};
use crate::lobby::{filters, prefs, shell, strings};

use super::super::lan_lobby;

pub(super) struct LiveLanLobbyHost;

/// A lobby string of the EE game's options (`GameOptionsCtrl`).
fn options_string(key: &str) -> String {
    strings::strings().get("GameOptionsCtrl", key).map(str::to_owned).unwrap_or_default()
}

/// The Starting Epoch column's text (the epoch's name below 16, else empty).
pub(super) fn starting_epoch_text(o: &GameOptions) -> String {
    match o.get(GameOption::StartEpoch) {
        v @ 0..=15 => options_string(&format!("Epoch{}", v + 1)),
        _ => String::new(),
    }
}

/// The Map Type column's text (a random map's generator, else the second game type's name).
pub(super) fn map_type_text(o: &GameOptions) -> String {
    if o.get(GameOption::GameType) == 0 {
        crate::screens::ui_objects::map_generators().display_name(o.get(GameOption::MapType)).unwrap_or_default()
    } else {
        options_string("GameType2")
    }
}

impl lan_lobby::LanLobbyHost for LiveLanLobbyHost {
    fn texts(&mut self) -> lan_lobby::Texts {
        let mut texts = lan_lobby::Texts::read(|r, n| strings::strings().get(r, n).map(str::to_owned));
        texts.server_labels.restore_presets(filters::presets());
        texts
    }

    fn in_staging(&mut self) -> bool {
        false
    }
    fn active_tab(&mut self) -> LanTab {
        shell::lan_tab()
    }

    fn player_name(&mut self) -> String {
        prefs::lan_name()
    }

    /// (the found games are the lobby protocol's browser's: none before the network start-up)
    fn games(&mut self) -> Vec<lan_lobby::LanGameRow> {
        Vec::new()
    }

    fn lobby_options(&mut self) -> LobbyOptionsState {
        prefs::options_state()
    }

    fn help_state(&mut self) -> HelpBrowserState {
        shell::help_state()
    }
}

pub(in super::super) fn read_lan_lobby_snapshot() -> lan_lobby::Snapshot {
    // the page's games, Host and Join are the lobby protocol's
    if super::lan_protocol_live::active() {
        if let Some(snapshot) = super::lan_protocol_live::read_snapshot() {
            return snapshot;
        }
    }
    lan_lobby::Snapshot::read(&mut LiveLanLobbyHost)
}

pub(in super::super) fn dispatch_lan_lobby_action(action: lan_lobby::Action) {
    if super::lan_protocol_live::active() {
        super::lan_protocol_live::dispatch(action);
    } else {
        dispatch_page_action(action);
    }
}

/// A LAN page action of the shell's (its tabs, Options, Help, the LAN name, Exit).
pub(super) fn dispatch_page_action(action: lan_lobby::Action) {
    use lan_lobby::Action as A;
    match action {
        A::SelectTab(tab) => shell::set_lan_tab(tab),
        A::SetPlayerName(name) => prefs::set_lan_name(&name),
        A::Preset(change) => change.apply(),
        A::SetOptionFlag { flag, value } => shell::set_option_flag(flag, value),
        A::SetDefaultTab(tab_name) => prefs::set_default_tab(&tab_name),
        A::SetConnectionSpeed(idx) => prefs::set_connection_speed_index(idx),
        A::AddLanUsername => shell::ask_lan_name(),
        A::RemoveLanUsername => prefs::remove_lan_name(),
        A::ChangeLanBroadcastPort => shell::ask_lan_port(),
        A::ChooseNetworkAdapter => shell::ask_adapter(),
        A::ResetFilters => filters::reset(),
        A::RestoreDefaults => prefs::restore_defaults(),
        A::HelpAction(act) => shell::help_action(act),
        A::ExitLobby => shell::exit(),
        // the browser's own (the lobby protocol's LAN page)
        A::AddDirectConnect
        | A::RemoveDirectConnect(_)
        | A::Inspect(..)
        | A::StopRefresh
        | A::RefreshGames
        | A::JoinGame { .. }
        | A::HostGame { .. } => {}
    }
}
