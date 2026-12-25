//! The main game cursor owns one selection snapshot through picking and release.

use crate::input::cursor::cursor_kind;
use crate::input::cursor_calls::LiveCursor;
use crate::ui_host::game_cpp::Ffi;

/// `EEUIFMainGame::UpdateCursorKind` (0x266f8b): picks the mouse cursor for the unit under it from what the local
/// player's selection can do to it (`cursor_kind` over a single snapshot).
pub fn update_cursor_kind(owner: Option<&'static crate::sim_world::WorldCell>, sim_world: &mut ee_sim::World) {
    if let Some(mut read) = crate::hud::hud_views::cursor_selection(owner, sim_world) {
        let shape = cursor_kind(&mut LiveCursor { calls: &mut Ffi, read: &mut read }, sim_world);
        if let Some(owner) = owner {
            owner.mouse.set_pointer(shape);
        }
    }
}
