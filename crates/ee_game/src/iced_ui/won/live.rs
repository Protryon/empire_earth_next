//! The LAN and WON lobby screens' live hosts: what the iced screens (`lan_lobby`, `won_internet`, `won_dialogs`,
//! `won_staging`) read from the lobby (`ee_won_lobby`) and the actions they send back to it.

use std::cell::Cell;

use ee_base::plat_ui::event::PlatInput;
use ee_iced::events::{self, KeyInput, TextInput};

use super::super::{won_dialogs, won_internet, ScreenId};
use super::{lobby_covered, LobbyState};

// ---- the lobby bridge: the WON lobby owns the UI thread while it is open and runs its own message loops (the
// lobby's, each modal dialog's), which never reach the game's window pump. The platform's wait filter stands in
// for the pump there: each wait of those loops runs `pump_begin` (the screen stack chosen, here the lobby's one
// screen; its snapshot read, its actions run), and while an iced screen covers the lobby, the events go through the
// screen stack's own routing (`offer_mouse` for buttons and the wheel, `deliver_key` for keys, text, the IME and a
// paste into the focused input), with one difference from a game screen: every key and text event is the screen's,
// as the lobby's windows under it are not drawn (the pointer's moves still go to them). A modal dialog of the
// lobby's own uncovers it: the stack is emptied, the lobby's frame shown again with the dialog, which gets the input.
//
// Why a filter and not the game's pump: the lobby's loops wait in `ee_base` (`PlatWindowWaitEvent`), which cannot
// call up into `ee_game`; the filter is that one call up, a function pointer set once when the lobby first opens
// (`OnceLock`, never changed after: no mutable state). The state it acts on is the screen stack's mailbox.

thread_local! {
    /// The UI thread is inside `pump_begin` (an action it runs may enter one of the lobby's modal loops, whose
    /// waits must not run the pump again).
    static PUMPING: Cell<bool> = const { Cell::new(false) };
}

/// Installs the lobby's wait filter (once; the lobby's loops are the platform wait's only callers).
pub fn install_lobby_filter() {
    ee_base::plat_ui::window::set_wait_filter(lobby_wait_filter);
}

/// The lobby's window manager has a modal dialog up (UI thread).
fn lobby_modal_open() -> bool {
    use ee_won_gui::wmobj::{EeWonWmCall, EeWonWmField};
    let manager = ee_won_gui::gamewin::ee_won_wm_default() as isize;
    ee_won_gui::gamewin::made::wm_obj(manager)
        .is_some_and(|wm| wm.call(EeWonWmCall::GetField, EeWonWmField::ModalComponent as isize, 0, 0, 0) != 0)
}

/// The screen iced shows while the WON lobby is up (see [`super::choose`]).
pub(in super::super) fn lobby_screen() -> Option<Option<ScreenId>> {
    let shown = crate::won_glue::ee_app_won_lobby_state(1) && ee_won_lobby::lanview::is_open();
    let state = shown.then(|| LobbyState {
        modal: lobby_modal_open(),
        in_game: ee_won_lobby::lanview::in_game(),
        internet: ee_won_lobby::gameprv::ee_won_lobby_on_login_screen() || ee_won_lobby::lanview::on_internet_screen(),
        lan: ee_won_lobby::lanview::on_lan_screen(),
    });
    super::choose(state, ScreenId::is_enabled)
}

/// The platform wait's filter (UI thread): `None` as a wait begins, then each event; true takes the event.
fn lobby_wait_filter(event: Option<&PlatInput<'_>>) -> bool {
    let Some(input) = event else {
        if PUMPING.get() {
            // a modal loop entered from an action: a dialog of the lobby's uncovers it
            if lobby_covered() && lobby_modal_open() {
                // the stack emptied here (the pump does not run inside the action): the next pump opens the
                // lobby's screen again once the dialog is gone
                super::super::mailbox(|m| m.stack.clear());
            }
        } else {
            PUMPING.set(true);
            super::super::pump_begin();
            PUMPING.set(false);
        }
        return false;
    };
    if !lobby_covered() {
        return false;
    }
    // the screen stack's routing (`offer`'s): buttons and the wheel by the screen's hit test; keys and text to the
    // screen, with its focused input's paste. Unlike over a game screen, every key is the screen's: the lobby's own
    // windows under it are not shown, so none of their (invisible) inputs may take one.
    let event = match *input {
        PlatInput::Mouse { event_type, button, wheel } => {
            return events::mouse_event(event_type, button, wheel).is_some_and(super::super::offer_mouse);
        }
        PlatInput::Key { event_type, virtual_key, modifiers, repeat } => {
            events::key_event(KeyInput { event_type, virtual_key, modifiers, repeat })
        }
        PlatInput::Text { event_type, text, cursor, length } => {
            events::text_event(TextInput { event_type, bytes: text, cursor, length })
        }
        PlatInput::Other { event_type } => {
            // the window's focus: the screen's too, and still the lobby's
            if let Some(event) = events::window_event(event_type) {
                super::super::deliver_key(event, false);
            }
            return false;
        }
    };
    let Some(event) = event else { return false };
    let focused = super::super::mailbox(|m| m.text_focused);
    super::super::deliver_key(event, focused);
    true
}

// ---- the screens' hosts

struct LiveWonInternetHost;

impl won_internet::WonInternetHost for LiveWonInternetHost {
    fn texts(&mut self) -> won_internet::Texts {
        won_internet::Texts::read(|r, n| ee_won_lobby::lobbystrings::strings().get(r, n).map(str::to_owned))
    }

    fn connection_status(&mut self) -> won_internet::ConnectionStatus {
        if ee_won_lobby::gameprv::ee_won_lobby_game_screen_type() == 2 {
            won_internet::ConnectionStatus::Authenticated
        } else if ee_won_lobby::gameprv::ee_won_lobby_on_login_screen() {
            won_internet::ConnectionStatus::Connected
        } else {
            won_internet::ConnectionStatus::Disconnected
        }
    }

    // the announcements and the community news come from the WON servers (not wired yet: none)
    fn motd(&mut self) -> String {
        String::new()
    }

    fn server_news(&mut self) -> String {
        String::new()
    }

    fn username(&mut self) -> String {
        ee_won_lobby::gameprv::lan_player_name()
    }

    fn is_logged_in(&mut self) -> bool {
        ee_won_lobby::gameprv::ee_won_lobby_game_screen_type() == 2
    }

    fn is_moderator(&mut self) -> bool {
        false
    }

    // the terms of use and the credits are the servers' too (none yet: the screen shows the lobby's request to
    // agree to the terms)
    fn tou_text(&mut self) -> String {
        String::new()
    }

    fn credits_text(&mut self) -> String {
        String::new()
    }

    fn rooms(&mut self) -> Vec<won_internet::WonRoomRow> {
        Vec::new()
    }

    fn games(&mut self) -> Vec<won_internet::WonGameRow> {
        Vec::new()
    }

    fn players(&mut self) -> Vec<won_internet::WonPlayerRow> {
        Vec::new()
    }

    fn bad_users(&mut self) -> Vec<won_internet::BadUserEntry> {
        Vec::new()
    }

    fn chat_log(&mut self) -> Vec<won_internet::WonChatEntry> {
        Vec::new()
    }
}

struct LiveWonDialogsHost;

impl won_dialogs::WonDialogsHost for LiveWonDialogsHost {
    fn texts(&mut self) -> won_dialogs::Texts {
        won_dialogs::Texts::read(|r, n| ee_won_lobby::lobbystrings::strings().get(r, n).map(str::to_owned))
    }

    fn active_dialog(&mut self) -> Option<won_dialogs::WonDialog> {
        None
    }
}

pub(in super::super) fn read_won_internet_snapshot() -> won_internet::Snapshot {
    won_internet::Snapshot::read(&mut LiveWonInternetHost)
}

pub(in super::super) fn dispatch_won_internet_action(action: won_internet::Action) {
    match action {
        won_internet::Action::BackToMainMenu => ee_won_lobby::gameprv::lan_exit_lobby(),
        won_internet::Action::RefreshGames => ee_won_lobby::gameprv::lan_refresh_games(),
        won_internet::Action::HostGame => ee_won_lobby::gameprv::lan_host_game(),
        won_internet::Action::SelectRootTab(_)
        | won_internet::Action::OpenOptions
        | won_internet::Action::Login { .. }
        | won_internet::Action::CreateAccount { .. }
        | won_internet::Action::AcceptTou
        | won_internet::Action::DeclineTou
        | won_internet::Action::JoinRoom { .. }
        | won_internet::Action::CreateRoom { .. }
        | won_internet::Action::JoinGame { .. }
        | won_internet::Action::SendRoomChat(_)
        | won_internet::Action::SendWhisper { .. }
        | won_internet::Action::AddFriend(_)
        | won_internet::Action::ToggleIgnore { .. }
        | won_internet::Action::AdminAction { .. }
        | won_internet::Action::RemoveBadUser(_)
        | won_internet::Action::Logout => {}
    }
}

pub(in super::super) fn read_won_dialogs_snapshot() -> Option<won_dialogs::Snapshot> {
    won_dialogs::Snapshot::read(&mut LiveWonDialogsHost)
}

pub(in super::super) fn dispatch_won_dialogs_action(action: won_dialogs::Action) {
    match action {
        won_dialogs::Action::SetLanName(name) => ee_won_lobby::gameprv::lan_set_player_name(&name),
        won_dialogs::Action::LeaveGame => ee_won_lobby::gameprv::lan_leave_game(),
        won_dialogs::Action::DirectConnect { .. }
        | won_dialogs::Action::DirectConnectSaveHistory(_)
        | won_dialogs::Action::SetLanPort(_)
        | won_dialogs::Action::SubmitPassword(_)
        | won_dialogs::Action::AddFriend(_)
        | won_dialogs::Action::SelectNetworkAdapter(_)
        | won_dialogs::Action::SaveLobbyOptions(_)
        | won_dialogs::Action::AbortLaunch
        | won_dialogs::Action::LoadSavedGame { .. }
        | won_dialogs::Action::DeleteSavedGame { .. }
        | won_dialogs::Action::CancelStatus
        | won_dialogs::Action::ConfirmAccepted
        | won_dialogs::Action::RetryLobby
        | won_dialogs::Action::DismissDialog => {}
    }
}
