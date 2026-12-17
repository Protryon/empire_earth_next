//! The LAN and WON lobby screens' live hosts: what the iced screens (`lan_lobby`, `won_internet`, `won_dialogs`,
//! `won_staging`) read from the lobby (`ee_won_lobby`) and the actions they send back to it.

use ee_base::plat_ui::event::{InputEvent, KeyData, MouseData, TextData};
use ee_iced::events::{self, KeyInput, TextInput};
use ee_won_lobby::lobbyrun;

use super::super::{won_dialogs, won_internet, ScreenId};
use super::{lobby_covered, LobbyState};

// The game pump offers platform events to the current screen. An open prompt
// shields the underlying screen until the graphics thread has installed its layer.

/// A platform event the game's pump read while the lobby is driven: its header and its union's members.
pub struct PumpedEvent<'a> {
    pub input: &'a InputEvent,
    pub key: &'a KeyData,
    pub mouse: &'a MouseData,
    pub text: &'a TextData,
}

/// Return true for a game-window event the main UI still needs to handle.
pub fn drive_lobby(event: Option<PumpedEvent<'_>>) -> bool {
    use ee_base::plat_ui::event::*;
    use ee_won_lobby::lanview::LobbyDialogKind;
    if let Some(e) = &event {
        lobbyrun::observe_input(e.input, e.key.modifiers);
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
            if dialog && super::dialog_input(e.input.event_type) {
                if super::super::mailbox(|m| m.stack.last() == Some(&owner)) {
                    offer_lobby(e);
                }
                return false;
            }
            !offer_lobby(e)
        })
        .is_some_and(|e| {
            matches!(
                e.input.event_type,
                PLAT_EVENT_FOCUS_GAINED
                    | PLAT_EVENT_FOCUS_LOST
                    | PLAT_EVENT_CLOSE
                    | PLAT_EVENT_QUIT
                    | PLAT_EVENT_EXPOSED
                    | PLAT_EVENT_RESIZED
                    | PLAT_EVENT_MINIMIZED
                    | PLAT_EVENT_RESTORED
                    | PLAT_EVENT_KEY_DOWN
                    | PLAT_EVENT_KEY_UP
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
fn offer_lobby(e: &PumpedEvent<'_>) -> bool {
    if !lobby_covered() {
        return false;
    }
    let event_type = e.input.event_type;
    if let Some(event) = events::mouse_event(event_type, e.mouse.button, e.mouse.wheel) {
        return super::super::offer_mouse(event);
    }
    let key =
        KeyInput { event_type, virtual_key: e.key.virtual_key, modifiers: e.key.modifiers, repeat: e.key.repeat != 0 };
    let event = events::key_event(key).or_else(|| {
        events::text_event(TextInput { event_type, bytes: &e.text.text, cursor: e.text.cursor, length: e.text.length })
    });
    let Some(event) = event else {
        // the window's focus: the screen's too, and still the lobby's
        if let Some(event) = events::window_event(event_type) {
            super::super::deliver_key(event, false);
        }
        return false;
    };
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
            ee_won_lobby::lanview::LobbyDialogKind::YesNo => {
                // the lobby's question (lobbyops YesNo) is its OkCancelDialog: OK and Cancel
                won_dialogs::WonDialog::Confirm(won_dialogs::ConfirmDialog::ok_cancel(d.title, d.details))
            }
            ee_won_lobby::lanview::LobbyDialogKind::StatusWait { cancelable } => {
                won_dialogs::WonDialog::Status(won_dialogs::StatusDialog::new(d.title, d.details, cancelable))
            }
            ee_won_lobby::lanview::LobbyDialogKind::AddFriend => {
                won_dialogs::WonDialog::AddFriend(won_dialogs::AddFriendDialog::new())
            }
            ee_won_lobby::lanview::LobbyDialogKind::Password => {
                won_dialogs::WonDialog::Password(won_dialogs::PasswordDialog::new(d.details))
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
            ee_won_lobby::lanview::LobbyDialogKind::ConnectWait => {
                use ee_won_lobby::lanview::ConnectLine;
                let (is_host, rows) = ee_won_lobby::lanview::connect_dialog()?;
                let players = rows
                    .into_iter()
                    .map(|r| won_dialogs::ConnectPlayerRow {
                        slot: r.slot,
                        name: r.name,
                        ping_ms: None,
                        state: match r.line {
                            ConnectLine::Ready => won_dialogs::ConnectPlayerState::Connected,
                            ConnectLine::Searching => won_dialogs::ConnectPlayerState::Connecting,
                            ConnectLine::Failed => won_dialogs::ConnectPlayerState::Failed,
                        },
                    })
                    .collect();
                won_dialogs::WonDialog::ConnectWait(won_dialogs::ConnectWaitDialog::new(
                    String::new(),
                    is_host,
                    players,
                ))
            }
            ee_won_lobby::lanview::LobbyDialogKind::LobbyFile => {
                let (names, selected) = ee_won_lobby::lanview::file_dialog()?;
                won_dialogs::WonDialog::LobbyFile(won_dialogs::LobbyFileDialog::from_lobby(names, selected))
            }
            ee_won_lobby::lanview::LobbyDialogKind::CreateGame { internet } => won_dialogs::WonDialog::CreateGame {
                internet,
                form: ee_won_lobby::lanview::create_game_defaults(internet),
            },
            // Direct Connect -> Add: both inputs start empty, as the dialog's Reset leaves them
            ee_won_lobby::lanview::LobbyDialogKind::DirectConnect => {
                won_dialogs::WonDialog::DirectConnect(won_dialogs::DirectConnectDialog::new())
            }
            ee_won_lobby::lanview::LobbyDialogKind::TermsOfUse => {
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
        won_dialogs::Action::LeaveGame => ee_won_lobby::gameprv::lan_leave_game(),
        won_dialogs::Action::ConfirmAccepted => ee_won_lobby::lanview::end_dialog(true),
        won_dialogs::Action::CancelStatus | won_dialogs::Action::DismissDialog => {
            ee_won_lobby::lanview::end_dialog(false);
        }
        won_dialogs::Action::SubmitPassword(password) => {
            ee_won_lobby::lanview::submit_password(&password);
        }
        won_dialogs::Action::SelectNetworkAdapter(host) => {
            ee_won_lobby::lanview::activate_adapter(host);
        }
        // the connect dialog's one button (Abort Launch / Leave Game) ends it cancelled, as the lobby's does
        won_dialogs::Action::AbortLaunch => ee_won_lobby::lanview::end_dialog(false),
        won_dialogs::Action::LoadSavedGame { index } => {
            ee_won_lobby::lanview::load_saved_game(index);
        }
        won_dialogs::Action::DeleteSavedGame { index } => {
            ee_won_lobby::lanview::delete_saved_game(index);
        }
        won_dialogs::Action::CreateGame(form) => {
            ee_won_lobby::lanview::submit_create_game(form);
        }
        // the Direct Connect dialog's Add: its name and address into the lobby's dialog, which adds the game
        won_dialogs::Action::DirectConnect { name, address } => {
            ee_won_lobby::lanview::submit_direct_connect(&name, &address);
        }
        // the Internet's dialogs are the service's (above)
        won_dialogs::Action::AddFriend(_) | won_dialogs::Action::RetryLobby => {}
    }
}
