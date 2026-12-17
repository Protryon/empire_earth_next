//! The UI thread's world reads answered in Rust (LLE/UI round 12): `EEUserInterface.cpp`'s one-statement shims over
//! `gWorld` (its records: the players, the local player's selected group, the units, the lag status, the options)
//! and the exports that take one of them. Each is the shim's statement; the logic over
//! [`Cpp`](crate::screens::game_cpp::Cpp) is unchanged.

use core::ffi::c_void;

use crate::gamecpp::records;
use crate::screens::es_direct;

/// `gWorld.GetCurrentPlayer()`.
pub(crate) fn mg_current_player() -> usize {
    es_direct::current_player()
}
fn selected<R>(read: impl FnOnce(&[u64]) -> R) -> R {
    crate::gamecpp::message::with_selected_members(
        crate::gamecpp::records::user_interface().owner,
        es_direct::current_player(),
        read,
    )
}
pub(crate) fn selected_count() -> u32 {
    selected(|members| members.len() as u32)
}
pub(crate) fn mf_selected_count() -> i64 {
    selected_count() as i64
}
/// The selected group's unit `i` (its `EEComplexUnit*`).
pub(crate) fn sbt_unit(i: i64) -> usize {
    selected(|members| members.get(i as i32 as usize).copied().unwrap_or(0) as usize)
}
pub(crate) fn selected_first_unit() -> usize {
    sbt_unit(0)
}
pub(crate) fn mg_world_unit(id: u32) -> usize {
    es_direct::world_unit(id as u64)
}
/// `gWorld.mPlayers[player] == NULL || gWorld.mPlayers[player] == gWorld.GetCurrentPlayer()`.
pub(crate) fn uh_player_skipped(player: i32) -> bool {
    let p = records::g_player(player as usize);
    p == 0 || p == es_direct::current_player()
}
/// `gWorld.mUnitImprovementsAllowed == true`.
pub(crate) fn upx_allowed(_call: usize, _a: i64, _b: i64) -> i64 {
    crate::gamecpp::records::world_fields().mUnitImprovementsAllowed as i64
}
pub(crate) fn mf_lag_status() -> i64 {
    crate::gamecpp::records::world_fields().mLagStatus as i64
}
/// `ee_gamecpp_options_set_defaults(&gWorld.mLobbyOptions)`.
pub(crate) fn ug_options_defaults() {
    crate::gamecpp::options::ee_gamecpp_options_set_defaults(
        records::user_interface().owner,
        records::lobby_options_ptr() as *mut c_void,
    )
}
/// `ee_gamecpp_options_can_buy_civilization(&gWorld.mGameOptions)`.
pub(crate) fn ug_can_buy_civ() -> bool {
    crate::gamecpp::options::ee_gamecpp_options_can_buy_civilization(
        records::world_options_ptr(records::g_world()) as *mut c_void
    )
}
pub(crate) fn group_count(group: usize) -> u32 {
    crate::gamecpp::message::group_len(records::user_interface().owner, group)
}
pub(crate) fn group_first_unit(group: usize) -> usize {
    crate::gamecpp::message::group_unit(records::user_interface().owner, group, 0)
}
