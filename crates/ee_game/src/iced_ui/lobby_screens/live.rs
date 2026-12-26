//! The lobby screens' live hosts: what the iced screens (`lan_lobby`, `lobby_internet`, `lobby_dialogs`, `lobby_staging`)
//! read from the lobby (its shell, `crate::lobby::shell`, and the pages' lobby services) and the actions they send
//! back to it.

use ee_base::plat_ui::event::Event as Platform;
use ee_iced::events;
use iced_core::Event;

use super::super::{lobby_dialogs, lobby_internet, lobby_staging, ScreenId};
use super::protocol::Leaving;
use super::{lobby_covered, LobbyState};
use crate::lobby::shell::{self, Dialog};
use crate::lobby::types::{LanTab, LobbyOptionFlag};

// The game pump offers platform events to the current screen. An open prompt
// shields the underlying screen until the graphics thread has installed its layer.

/// Drive the lobby with the event the game's pump read, if any. Return true for a game-window event the main UI
/// still needs to handle.
pub fn drive_lobby(
    event: Option<&Platform>,
    sim_world: &mut ee_sim::World,
    world_cell: &'static crate::sim_world::WorldCell,
) -> bool {
    if let Some(e) = event {
        shell::observe_input(e);
    }
    super::super::pump_begin(sim_world);
    let protocol = super::protocol_live::active();
    if protocol {
        super::protocol_live::poll();
    }
    let lan = super::lan_protocol_live::active();
    if lan {
        super::lan_protocol_live::poll();
    }
    super::lan_protocol_live::watch_page();
    shell::watch_room(
        (protocol && super::protocol_live::with(|l| l.in_staging())) || super::lan_protocol_live::in_staging(),
    );
    super::lobby_launch::pump(sim_world, world_cell);
    if super::super::mailbox(|m| m.crossplay.is_some()) {
        // Preserve the platform cursor at event time, including releases
        // after a drag has crossed a panel.
        if let Some(e) = event {
            if let Some(input) = events::to_iced(e) {
                let pointer =
                    crate::ui_runtime::ui_objects::mouse().map_or_else(Default::default, |mouse| mouse.position());
                let at = matches!(input, Event::Mouse(_)).then_some(iced_core::Point::new(pointer.x, pointer.y));
                super::super::mailbox(|m| {
                    if let Platform::MouseDown(button) | Platform::MouseUp(button) = e {
                        m.events.push((
                            Event::Keyboard(iced_core::keyboard::Event::ModifiersChanged(events::modifiers(
                                button.modifiers,
                            ))),
                            None,
                        ));
                    }
                    m.events.push((input, at));
                });
            }
        }
        return matches!(
            event,
            Some(
                Platform::Close
                    | Platform::Resized { .. }
                    | Platform::FocusGained { .. }
                    | Platform::FocusLost
                    | Platform::Minimized
                    | Platform::Restored
            )
        );
    }
    let dialog = shell::has_dialog()
        || (protocol && super::protocol_live::with(|l| l.dialog().is_some()))
        || (lan && super::lan_protocol_live::has_dialog());
    let forward = event
        .filter(|e| {
            if dialog && super::dialog_input(e) {
                if super::super::mailbox(|m| m.stack.last() == Some(&ScreenId::LobbyDialogs)) {
                    offer_lobby(e);
                }
                return false;
            }
            !offer_lobby(e)
        })
        .is_some_and(|e| {
            matches!(
                e,
                Platform::FocusGained { .. }
                    | Platform::FocusLost
                    | Platform::Close
                    | Platform::Resized { .. }
                    | Platform::Minimized
                    | Platform::Restored
                    | Platform::KeyDown(_)
                    | Platform::KeyUp(_)
            )
        });
    shell::dispatch();
    forward
}

/// The screens iced shows while the lobby is shown (see [`super::choose_stack`]).
pub(in super::super) fn lobby_screens() -> Option<Vec<ScreenId>> {
    if !shell::is_shown() {
        return None;
    }
    let own_dialog = shell::has_dialog();
    let state = if super::protocol_live::active() {
        let (dialog, in_room) = super::protocol_live::with(|l| (l.dialog().is_some(), l.in_staging()));
        let in_game = in_room && !shell::browsing();
        LobbyState { iced_dialog: dialog || own_dialog, in_game, internet: true, ..Default::default() }
    } else if super::lan_protocol_live::active() {
        let dialog = super::lan_protocol_live::has_dialog() || own_dialog;
        let in_game = super::lan_protocol_live::in_staging() && !shell::browsing();
        LobbyState { iced_dialog: dialog, in_game, lan: true, ..Default::default() }
    } else {
        LobbyState {
            iced_dialog: own_dialog,
            internet: shell::on_internet_page(),
            lan: shell::on_lan_page(),
            ..Default::default()
        }
    };
    super::choose_stack(Some(state))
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

fn dialogs_texts() -> lobby_dialogs::Texts {
    lobby_dialogs::Texts::read(|r, n| crate::lobby::strings::strings().get(r, n).map(str::to_owned))
}

/// The shell's own dialog as the dialogs screen shows it.
fn shell_dialog(dialog: Dialog) -> lobby_dialogs::LobbyDialog {
    match dialog {
        Dialog::Message { title, details } => {
            lobby_dialogs::LobbyDialog::Error(lobby_dialogs::ErrorScreen::new(title, details, false))
        }
        // the LAN name and port dialogs (Options -> Add, Change): the name starts empty
        Dialog::LanName => lobby_dialogs::LobbyDialog::LanName(lobby_dialogs::LanNameDialog::new(String::new())),
        Dialog::LanPort => {
            let (lan, game) = shell::lan_port_dialog_ports();
            lobby_dialogs::LobbyDialog::LanPort(lobby_dialogs::LanPortDialog::new(lan, game))
        }
    }
}

/// The Internet screen is the lobby service's (`protocol_live`).
pub(in super::super) fn read_lobby_internet_snapshot() -> lobby_internet::Snapshot {
    let texts = super::protocol_live::internet_texts();
    super::protocol_live::with(|l| l.internet_snapshot(texts))
}

/// The service's controller takes the screen's actions; the lobby's own navigation comes back.
pub(in super::super) fn dispatch_lobby_internet_action(action: lobby_internet::Action) {
    if matches!(action, lobby_internet::Action::Logout) {
        return request_leave(Leaving::Lobby);
    }
    let Some(action) = super::protocol_live::with(|l| l.internet_action(action)) else { return };
    match action {
        lobby_internet::Action::BackToMainMenu => shell::exit(),
        lobby_internet::Action::SelectRootTab(lobby_internet::RootTab::Internet) => shell::show_internet(),
        lobby_internet::Action::SelectRootTab(lobby_internet::RootTab::Lan) => shell::show_lan(LanTab::Lan),
        lobby_internet::Action::SelectRootTab(lobby_internet::RootTab::DirectConnect) => {
            shell::show_lan(LanTab::DirectConnect)
        }
        lobby_internet::Action::OpenOptions => shell::show_lan(LanTab::Options),
        lobby_internet::Action::ReturnToGame => shell::return_to_room(),
        _ => {}
    }
}

/// The room's Leave Game button (the host's Dissolve Game), or the page's Logout button, the same one under every tab.
/// In a game both ask first whether to leave it, unless the player turned warnings and confirmations off
/// (`StagingLogic::LeaveGame(true)` in the original, WON 0x007f0c60). A game being launched is left at once.
pub(super) fn request_leave(leaving: Leaving) {
    let confirm = crate::lobby::prefs::flag(LobbyOptionFlag::ShowConfirmations);
    let starting = leaving == Leaving::Game && super::lobby_launch::busy();
    let asked = confirm
        && !starting
        && if super::protocol_live::active() {
            super::protocol_live::with(|l| l.ask_leave(leaving))
        } else {
            super::lan_protocol_live::ask_leave(leaving)
        };
    if !asked {
        leave(leaving);
    }
}

/// Leaves without a question, or after its OK.
pub(super) fn leave(leaving: Leaving) {
    match leaving {
        Leaving::Game => leave_game(),
        Leaving::Lobby => log_out(),
    }
}

/// Leaves the game (the host's ends) and gives up its launch.
fn leave_game() {
    super::lobby_launch::give_up();
    let action = lobby_staging::Action::LeaveGame;
    if super::protocol_live::active() {
        super::protocol_live::staging_action(action);
    } else if super::lan_protocol_live::in_staging() {
        super::lan_protocol_live::staging_action(action);
    }
}

/// This player is in a game's room, shown or behind the game that is played.
pub fn in_room() -> bool {
    super::protocol_live::active() && super::protocol_live::with(|l| l.in_staging())
        || super::lan_protocol_live::in_staging()
}

/// Leaves the room this player is in, without a question.
pub fn leave_room() {
    if in_room() {
        leave_game();
    }
}

/// Takes the lobby service's answers, which nothing else does while a game is played. Whether this player is still in
/// the room.
pub fn poll_room() -> bool {
    if super::protocol_live::active() {
        super::protocol_live::poll();
    } else if super::lan_protocol_live::active() {
        super::lan_protocol_live::poll();
    }
    in_room()
}

/// Logs out, which leaves the game this player is in and gives up its launch: the Internet page goes to its login,
/// the LAN page, which has none, to the main menu.
fn log_out() {
    super::lobby_launch::give_up();
    if super::protocol_live::active() {
        super::protocol_live::with(|l| l.log_out());
    } else {
        super::lan_protocol_live::log_out();
        shell::exit();
    }
}

/// The dialog on top: the shell's, else the page's.
pub(in super::super) fn read_lobby_dialogs_snapshot() -> Option<lobby_dialogs::Snapshot> {
    if let Some(dialog) = shell::dialog() {
        return Some(lobby_dialogs::Snapshot { dialog: shell_dialog(dialog), texts: dialogs_texts() });
    }
    if super::protocol_live::active() {
        let texts = super::protocol_live::dialogs_texts();
        return super::protocol_live::with(|l| l.dialogs_snapshot(texts));
    }
    if super::lan_protocol_live::active() && super::lan_protocol_live::has_dialog() {
        return super::lan_protocol_live::dialogs_snapshot();
    }
    None
}

pub(in super::super) fn dispatch_lobby_dialogs_action(action: lobby_dialogs::Action, sim_world: &ee_sim::World) {
    if shell::has_dialog() {
        return shell_dialog_action(action);
    }
    if super::protocol_live::active() {
        return super::protocol_live::dialogs_action(action, sim_world);
    }
    if super::lan_protocol_live::active() && super::lan_protocol_live::has_dialog() {
        super::lan_protocol_live::dialogs_action(action, sim_world);
    }
}

/// An action on the shell's dialog.
fn shell_dialog_action(action: lobby_dialogs::Action) {
    match action {
        lobby_dialogs::Action::SetLanName(name) => {
            shell::submit_lan_name(&name);
        }
        lobby_dialogs::Action::SetLanPort(port) => {
            shell::submit_lan_port(port);
        }
        lobby_dialogs::Action::ConfirmAccepted
        | lobby_dialogs::Action::CancelStatus
        | lobby_dialogs::Action::DismissDialog => shell::end_dialog(),
        // the pages' dialogs' actions
        _ => {}
    }
}

/// The fixture's name of the dialog on top (`none`: no dialog).
pub fn dialog_name() -> &'static str {
    use lobby_dialogs::LobbyDialog as D;
    match read_lobby_dialogs_snapshot().map(|s| s.dialog) {
        None => "none",
        Some(D::CreateGame { .. }) => "create_game",
        Some(D::DirectConnect(_)) => "direct_connect",
        Some(D::LanName(_)) => "lan_name",
        Some(D::LanPort(_)) => "lan_port",
        Some(D::Password(_)) => "password",
        Some(D::AddFriend(_)) => "add_friend",
        Some(D::ConnectWait(_)) => "connect_wait",
        Some(D::LobbyFile(_)) => "lobby_file",
        Some(D::Status(_)) => "status_wait",
        Some(D::Confirm(_)) => "yes_no",
        Some(D::Error(_)) => "message_box",
        Some(D::StartupError(_)) => "startup_error",
    }
}

/// The fixture's name of the page's view: the Internet page's login, account form or rooms, the LAN page, none.
pub fn subview_name() -> &'static str {
    if shell::on_lan_page() {
        return "lan";
    }
    if !shell::on_internet_page() {
        return "none";
    }
    match super::protocol_live::with(|l| l.view()) {
        lobby_internet::LobbySubView::Login | lobby_internet::LobbySubView::Root => "login",
        lobby_internet::LobbySubView::CreateAccount => "create_account",
        lobby_internet::LobbySubView::TermsOfUse => "tou",
        lobby_internet::LobbySubView::InternetLobby => "internet_lobby",
    }
}
