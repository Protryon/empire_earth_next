//! The LAN lobby screen's live host: the lobby's LAN state through `ee_won_lobby::lanview`, its texts through
//! `ee_won_lobby::lobbystrings`, and its actions run on the lobby (UI thread).

use ee_won_lobby::lanview::{self, GameOption};
use ee_won_lobby::lobbystrings;

use super::super::lan_lobby;

pub(super) struct LiveLanLobbyHost;

/// A lobby string of the EE game's options (`GameOptionsCtrl`).
fn options_string(key: &str) -> String {
    lobbystrings::strings().get("GameOptionsCtrl", key).map(str::to_owned).unwrap_or_default()
}

/// The Starting Epoch column's text (the lobby's `GetEpochText(start)`: the epoch's name below 16, else empty).
pub(super) fn starting_epoch_text(o: &lanview::GameOptions) -> String {
    match o.get(GameOption::StartEpoch) {
        v @ 0..=15 => options_string(&format!("Epoch{}", v + 1)),
        _ => String::new(),
    }
}

/// The Map Type column's text (the lobby's `EELobbyGetMapTypeText`: a random map's generator, else the second game
/// type's name).
pub(super) fn map_type_text(o: &lanview::GameOptions) -> String {
    if o.get(GameOption::GameType) == 0 {
        crate::screens::ui_objects::map_generators().display_name(o.get(GameOption::MapType)).unwrap_or_default()
    } else {
        options_string("GameType2")
    }
}

impl lan_lobby::LanLobbyHost for LiveLanLobbyHost {
    fn texts(&mut self) -> lan_lobby::Texts {
        let mut texts = lan_lobby::Texts::read(|r, n| lobbystrings::strings().get(r, n).map(str::to_owned));
        texts.server_labels.restore_presets(ee_won_lobby::server_filter::presets());
        texts
    }

    fn in_staging(&mut self) -> bool {
        lanview::in_staging()
    }
    fn active_tab(&mut self) -> lanview::LanTab {
        lanview::active_tab()
    }

    fn player_name(&mut self) -> String {
        lanview::player_name()
    }

    /// (the found games are the lobby protocol's browser's: none before the network start-up)
    fn games(&mut self) -> Vec<lan_lobby::LanGameRow> {
        Vec::new()
    }

    fn lobby_options(&mut self) -> lanview::LobbyOptionsState {
        lanview::lobby_options()
    }

    fn help_state(&mut self) -> lanview::HelpBrowserState {
        lanview::help_state()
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
    }
}

/// A LAN page action the WON lobby still takes (its tabs, Options, Help, the LAN name, Exit).
pub(super) fn dispatch_won_lan_action(action: lan_lobby::Action) {
    use lan_lobby::Action as A;
    match action {
        A::SelectTab(tab) => lanview::set_active_tab(tab),
        A::SetPlayerName(name) => lanview::set_player_name(&name),
        A::Preset(change) => change.apply(),
        A::SetOptionFlag { flag, value } => lanview::set_lobby_option_flag(flag, value),
        A::SetDefaultTab(tab_name) => lanview::set_default_tab(&tab_name),
        A::SetConnectionSpeed(idx) => lanview::set_connection_speed_index(idx),
        A::AddLanUsername => lanview::add_lan_name_dialog(),
        A::RemoveLanUsername => lanview::remove_lan_name(),
        A::ChangeLanBroadcastPort => lanview::change_lan_broadcast_port_dialog(),
        A::ChooseNetworkAdapter => lanview::choose_network_adapter_dialog(),
        A::ResetFilters => lanview::reset_filters(),
        A::RestoreDefaults => lanview::restore_defaults(),
        A::HelpAction(act) => lanview::help_action(act),
        A::ExitLobby => lanview::exit_lobby(),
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
