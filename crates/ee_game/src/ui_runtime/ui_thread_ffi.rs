//! Dispatch thread messages on their receiving UI and handle window events.

use crate::ui_host::game_cpp::Ffi;
use crate::ui_runtime::ui_message_calls::Messages;
use crate::ui_runtime::ui_objects::EeScreensUserInterfaceFields;
use crate::ui_runtime::ui_thread::{handle_message, LobbyUpdate};
use crate::ui_runtime::window_events::{handle_event, WindowState};

/// What changed in the lobby, on its form.
pub(crate) fn update_lobby(update: LobbyUpdate, sim_world: &mut ee_sim::World) {
    use crate::lobby::lobby_form_ffi as lobby;
    let _world = crate::gamecpp::WorldReadGuard::acquire();
    match update {
        LobbyUpdate::Player { slot, flags } => lobby::ee_screens_lobby_update_player(slot, flags, sim_world),
        LobbyUpdate::Options => lobby::ee_screens_lobby_update_game_options(sim_world),
        LobbyUpdate::TransferProgress { slot, progress } => {
            lobby::ee_screens_lobby_show_transfer_progress(slot, progress, sim_world)
        }
        LobbyUpdate::Form => lobby::ee_screens_lobby_update_form(sim_world),
    }
}

/// `EEUserInterface::HandleMessage`: the thread message `posted` with its two parameters, on the UI object `ui`.
pub(super) fn ee_screens_ui_message(
    ui: &EeScreensUserInterfaceFields,
    posted: ee_base::ts::Posted,
    sim_world: &mut ee_sim::World,
) {
    let mut game = Ffi;
    handle_message(
        &mut Messages::new(&mut game, ui),
        posted.message,
        posted.first as i64,
        posted.second as i64,
        sim_world,
    );
}

static WINDOW_STATE: WindowState = WindowState::new();

/// Iced receives characters and preedit text in the window pump. Only window
/// state changes need the game thread handler.
pub fn ee_screens_ui_event(event: &ee_base::plat_ui::event::Event) {
    let c = &mut Ffi;
    handle_event(&mut crate::ui_runtime::window_events_calls::Host(c), &WINDOW_STATE, event);
}
