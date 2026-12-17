//! The LAN and WON lobby screens' live hosts: what the iced screens (`lan_lobby`, `won_internet`, `won_dialogs`,
//! `won_staging`) read from the lobby (`ee_won_lobby`) and the actions they send back to it.

use ee_base::plat_ui::event::Event as Platform;
use ee_iced::events;
use ee_won_lobby::lobbyrun;
use iced_core::Event;

use super::super::{won_dialogs, won_internet, ScreenId};
use super::{lobby_covered, LobbyState};

// The game pump offers platform events to the current screen. An open prompt
// shields the underlying screen until the graphics thread has installed its layer.

/// Drive the lobby with the event the game's pump read, if any. Return true for a game-window event the main UI
/// still needs to handle.
pub fn drive_lobby(event: Option<&Platform>) -> bool {
    use ee_won_lobby::lanview::LobbyDialogKind;
    if let Some(e) = event {
        lobbyrun::observe_input(e);
    }
    super::super::pump_begin();
    let protocol = super::protocol_live::active();
    if protocol {
        super::protocol_live::poll();
    }
    // the LAN page on the lobby protocol (`lan.protocol: lobby`)
    let lan = super::lan_protocol_live::active();
    if lan {
        super::lan_protocol_live::poll();
    }
    super::lan_protocol_live::watch_page();
    super::lobby_launch::pump();
    // the service's screens own their dialogs; WON's (its start-up failure) stay out of the way
    let (dialog, owner) = if protocol {
        (super::protocol_live::with(|l| l.dialog().is_some()), ScreenId::WonDialogs)
    } else if lan && super::lan_protocol_live::has_dialog() {
        (true, ScreenId::WonDialogs)
    } else {
        let dialog = ee_won_lobby::lanview::active_dialog_kind();
        let owner = match dialog {
            Some(LobbyDialogKind::TermsOfUse) => ScreenId::WonInternet,
            _ => ScreenId::WonDialogs,
        };
        (dialog.is_some(), owner)
    };
    let forward = event
        .filter(|e| {
            if dialog && super::dialog_input(e) {
                if super::super::mailbox(|m| m.stack.last() == Some(&owner)) {
                    offer_lobby(e);
                }
                return false;
            }
            !offer_lobby(e)
        })
        .is_some_and(|e| {
            matches!(
                e,
                Platform::FocusGained
                    | Platform::FocusLost
                    | Platform::Close
                    | Platform::Resized { .. }
                    | Platform::Minimized
                    | Platform::Restored
                    | Platform::KeyDown(_)
                    | Platform::KeyUp(_)
            )
        });
    lobbyrun::dispatch();
    super::banner::update(ee_won_lobby::lanview::promotion());
    forward
}

/// The screens iced shows while the WON lobby is up (see [`super::choose_stack`]).
pub(in super::super) fn lobby_screens() -> Option<Vec<ScreenId>> {
    use ee_won_lobby::lanview::LobbyDialogKind;
    if super::protocol_live::active() && crate::won_glue::ee_app_won_lobby_state(1) {
        let (dialog, in_game) = super::protocol_live::with(|l| (l.dialog().is_some(), l.in_staging()));
        let state = LobbyState { iced_dialog: dialog, in_game, internet: true, ..Default::default() };
        return super::choose_stack(Some(state));
    }
    // the LAN page on the lobby protocol: its staging room is the service's; the page's dialogs its own or WON's
    if super::lan_protocol_live::active() && crate::won_glue::ee_app_won_lobby_state(1) {
        let won_dialog =
            ee_won_lobby::lanview::active_dialog_kind().is_some_and(|d| !matches!(d, LobbyDialogKind::TermsOfUse));
        let dialog = super::lan_protocol_live::has_dialog() || won_dialog;
        let in_game = super::lan_protocol_live::in_staging();
        let state = LobbyState { iced_dialog: dialog, in_game, lan: true, ..Default::default() };
        return super::choose_stack(Some(state));
    }
    // A failed initialization has no lobby singleton or base screen.
    if ee_won_lobby::lanview::active_dialog_kind() == Some(LobbyDialogKind::StartupError) {
        return Some(vec![ScreenId::WonDialogs]);
    }
    let shown = crate::won_glue::ee_app_won_lobby_state(1) && ee_won_lobby::lanview::is_open();
    let state = shown.then(|| {
        let dlg = ee_won_lobby::lanview::active_dialog_kind();
        let internet_dialog = matches!(dlg, Some(LobbyDialogKind::TermsOfUse));
        LobbyState {
            iced_dialog: dlg.is_some() && !internet_dialog,
            internet_dialog,
            // the staging screen once the lobby shows its own (the game entered), not during a join's prompts
            in_game: ee_won_lobby::lanview::in_staging() && ee_won_lobby::lanview::staging_browser().is_none(),
            internet: ee_won_lobby::gameprv::ee_won_lobby_on_login_screen()
                || ee_won_lobby::lanview::on_internet_screen(),
            lan: ee_won_lobby::lanview::on_lan_screen(),
        }
    });
    super::choose_stack(state)
}

/// A pumped event offered to the iced screens over the lobby: true when one took it.
fn offer_lobby(e: &Platform) -> bool {
    if !lobby_covered() {
        return false;
    }
    let Some(event) = events::to_iced(e) else { return false };
    match event {
        Event::Mouse(_) => return super::super::offer_mouse(event),
        Event::Window(_) => {
            // the window's focus: the screen's too, and still the lobby's
            super::super::deliver_key(event, false);
            return false;
        }
        _ => {}
    }
    let focused = super::super::mailbox(|m| m.text_focused);
    super::super::deliver_key(event, focused);
    true
}

// ---- the screens' hosts

struct LiveWonDialogsHost;

impl won_dialogs::WonDialogsHost for LiveWonDialogsHost {
    fn texts(&mut self) -> won_dialogs::Texts {
        won_dialogs::Texts::read(|r, n| ee_won_lobby::lobbystrings::strings().get(r, n).map(str::to_owned))
    }

    fn active_dialog(&mut self) -> Option<won_dialogs::WonDialog> {
        let d = ee_won_lobby::lanview::active_dialog()?;
        Some(match d.kind {
            ee_won_lobby::lanview::LobbyDialogKind::StartupError => {
                let ok = ee_won_lobby::lobbystrings::strings()
                    .get("LobbyGlobal", "OK")
                    .filter(|s| !s.is_empty())
                    .unwrap_or("Ok");
                won_dialogs::WonDialog::StartupError(won_dialogs::StartupError {
                    title: d.title,
                    details: d.details,
                    ok: ok.to_owned(),
                })
            }
            ee_won_lobby::lanview::LobbyDialogKind::MessageBox => {
                won_dialogs::WonDialog::Error(won_dialogs::ErrorScreen::new(d.title, d.details, false))
            }
            // the lobby's LAN name and port dialogs (Options -> Add, Change): the name starts empty, as the lobby's
            ee_won_lobby::lanview::LobbyDialogKind::LanName => {
                won_dialogs::WonDialog::LanName(won_dialogs::LanNameDialog::new(String::new()))
            }
            ee_won_lobby::lanview::LobbyDialogKind::LanPort => {
                let (lan, game) = ee_won_lobby::lanview::lan_port_dialog_ports();
                won_dialogs::WonDialog::LanPort(won_dialogs::LanPortDialog::new(lan, game))
            }
            // the lobby's adapter, connect and file dialogs: their rows read from the lobby's own lists
            ee_won_lobby::lanview::LobbyDialogKind::ChooseAdapter => {
                let (rows, selected) = ee_won_lobby::lanview::adapter_dialog()?;
                let adapters = rows
                    .into_iter()
                    .map(|r| won_dialogs::NetworkAdapterEntry { host: r.host, name: r.name, ip_text: r.address })
                    .collect();
                won_dialogs::WonDialog::ChooseNetworkAdapter(won_dialogs::ChooseNetworkAdapterDialog::from_lobby(
                    adapters, selected,
                ))
            }
            // the WON LAN room's and Internet's dialogs: never opened since the lobby service took both pages
            ee_won_lobby::lanview::LobbyDialogKind::YesNo
            | ee_won_lobby::lanview::LobbyDialogKind::StatusWait { .. }
            | ee_won_lobby::lanview::LobbyDialogKind::AddFriend
            | ee_won_lobby::lanview::LobbyDialogKind::Password
            | ee_won_lobby::lanview::LobbyDialogKind::ConnectWait
            | ee_won_lobby::lanview::LobbyDialogKind::LobbyFile
            | ee_won_lobby::lanview::LobbyDialogKind::CreateGame { .. }
            | ee_won_lobby::lanview::LobbyDialogKind::DirectConnect
            | ee_won_lobby::lanview::LobbyDialogKind::TermsOfUse => {
                return None;
            }
        })
    }
}

/// The Internet screen is the lobby service's (`protocol_live`): WON's Internet stack is gone.
pub(in super::super) fn read_won_internet_snapshot() -> won_internet::Snapshot {
    let texts = super::protocol_live::internet_texts();
    super::protocol_live::with(|l| l.internet_snapshot(texts))
}

/// The service's controller takes the screen's actions; the lobby's own navigation comes back.
pub(in super::super) fn dispatch_won_internet_action(action: won_internet::Action) {
    use ee_won_lobby::lanview::{self, LanTab};
    let Some(action) = super::protocol_live::with(|l| l.internet_action(action)) else { return };
    match action {
        won_internet::Action::BackToMainMenu => lanview::exit_lobby(),
        won_internet::Action::SelectRootTab(won_internet::RootTab::Internet) => lanview::return_to_internet(),
        won_internet::Action::SelectRootTab(won_internet::RootTab::Lan) => lanview::open_lan_tab(LanTab::Lan),
        won_internet::Action::SelectRootTab(won_internet::RootTab::DirectConnect) => {
            lanview::open_lan_tab(LanTab::DirectConnect)
        }
        won_internet::Action::OpenOptions => lanview::open_lan_tab(LanTab::Options),
        _ => {}
    }
}

pub(in super::super) fn read_won_dialogs_snapshot() -> Option<won_dialogs::Snapshot> {
    if super::protocol_live::active() {
        let texts = super::protocol_live::dialogs_texts();
        return super::protocol_live::with(|l| l.dialogs_snapshot(texts));
    }
    if super::lan_protocol_live::active() && super::lan_protocol_live::has_dialog() {
        return super::lan_protocol_live::dialogs_snapshot();
    }
    won_dialogs::Snapshot::read(&mut LiveWonDialogsHost)
}

pub(in super::super) fn dispatch_won_dialogs_action(action: won_dialogs::Action) {
    if super::protocol_live::active() {
        return super::protocol_live::with(|l| l.dialogs_action(action));
    }
    if super::lan_protocol_live::active() && super::lan_protocol_live::has_dialog() {
        return super::lan_protocol_live::dialogs_action(action);
    }
    match action {
        // the lobby's LAN name dialog takes it (its OK saves it); without one, the name is set directly
        won_dialogs::Action::SetLanName(name) => {
            if !ee_won_lobby::lanview::submit_lan_name(&name) {
                ee_won_lobby::gameprv::lan_set_player_name(&name);
            }
        }
        won_dialogs::Action::SetLanPort(port) => {
            ee_won_lobby::lanview::submit_lan_port(port);
        }
        won_dialogs::Action::ConfirmAccepted => ee_won_lobby::lanview::end_dialog(true),
        won_dialogs::Action::CancelStatus | won_dialogs::Action::DismissDialog => {
            ee_won_lobby::lanview::end_dialog(false);
        }
        won_dialogs::Action::SelectNetworkAdapter(host) => {
            ee_won_lobby::lanview::activate_adapter(host);
        }
        // the dialogs of the LAN room and the Internet are the service's (above)
        won_dialogs::Action::LeaveGame
        | won_dialogs::Action::SubmitPassword(_)
        | won_dialogs::Action::AbortLaunch
        | won_dialogs::Action::LoadSavedGame { .. }
        | won_dialogs::Action::DeleteSavedGame { .. }
        | won_dialogs::Action::CreateGame(_)
        | won_dialogs::Action::DirectConnect { .. } => {}
        // the Internet's dialogs are the service's (above)
        won_dialogs::Action::AddFriend(_) | won_dialogs::Action::RetryLobby => {}
    }
}
