//! The main game cursor owns one selection snapshot through picking and release.

use super::hud_direct::EeScreensCursorRead;
use crate::screens::cursor::{cursor_kind, CursorHost};
use core::ffi::c_void;

impl CursorHost for EeScreensCursorRead {
    fn op(&mut self, op: u32, a: u32, b: u32, f: &mut [f32; 3]) -> i32 {
        if let Some(r) = crate::screens::hud_direct::cursor(self, op, a, b, f) {
            return r;
        }
        crate::screens::cursor_calls::call(&mut crate::screens::game_cpp::Ffi, self, op, a, b, f).unwrap_or(0)
    }
}

/// `EEUIFMainGame::UpdateCursorKind` (0x266f8b): picks the mouse cursor for the unit under it from what the local
/// player's selection can do to it (`cursor_kind` over a single snapshot).
///
/// # Safety
/// The world has its local player.
pub unsafe fn ee_screens_update_cursor_kind() {
    // SAFETY: the contract
    unsafe {
        let player = crate::screens::es_direct::current_player() as *mut c_void;
        // `player->mSelectedGroup`
        let group = (*ee_sim::world::player_fields::objects_of(player as u64)).mSelectedGroup.cast::<c_void>();
        let mut read = crate::screens::hud_direct::EeScreensCursorRead::new(
            player,
            group,
            crate::screens::uit_world::group_first_unit(crate::screens::uit_direct::rec::<u8>(
                group as usize,
                crate::screens::uit_direct::Rec::SelectedGroup,
            ) as usize) as *mut c_void,
        );
        crate::screens::uit_direct::cur_set_pointer(cursor_kind(&mut read));
    }
}
