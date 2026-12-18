//! The main game cursor owns one selection snapshot through picking and release.

use super::hud_direct::EeScreensCursorRead;
use crate::screens::cursor::{cursor_kind, CursorHost};

impl CursorHost for EeScreensCursorRead<'_> {
    fn op(&mut self, op: u32, a: u32, b: u32, f: &mut [f32; 3], sim_world: &mut ee_sim::World) -> i32 {
        if let Some(r) = crate::screens::hud_direct::cursor(self, op, a, b, f, sim_world) {
            return r;
        }
        crate::screens::cursor_calls::call(&mut crate::screens::game_cpp::Ffi, self, op, a, b, f, sim_world)
            .unwrap_or(0)
    }
}

/// `EEUIFMainGame::UpdateCursorKind` (0x266f8b): picks the mouse cursor for the unit under it from what the local
/// player's selection can do to it (`cursor_kind` over a single snapshot).
pub fn ee_screens_update_cursor_kind(scope: &crate::sim_world::WorldScope, sim_world: &mut ee_sim::World) {
    if let Some(mut read) = super::hud_views::cursor_selection(scope, sim_world) {
        super::uit_direct::cur_set_pointer(cursor_kind(&mut read, sim_world));
    }
}
