//! The UI thread's world reads answered in Rust (LLE/UI round 12): `EEUserInterface.cpp`'s one-statement shims over
//! `gWorld` (its records: the players, the local player's selected group, the units, the lag status, the options)
//! and the exports that take one of them. Each is the shim's statement; the logic over
//! [`Cpp`](crate::ui_host::game_cpp::Cpp) is unchanged.

use crate::gamecpp::records;
use ee_sim::ids::{PlayerHandle, PlayerId, UnitHandle};

/// `gWorld.GetCurrentPlayer()`.
pub(crate) fn mg_current_player(sim_world: &ee_sim::World) -> Option<PlayerHandle> {
    records::current_player_in(sim_world)
}
fn selected<R>(read: impl FnOnce(&[ee_sim::ids::UnitHandle]) -> R, sim_world: &ee_sim::World) -> R {
    crate::gamecpp::message::with_selected_members(records::current_player_in(sim_world), read, sim_world)
}
pub(crate) fn selected_count(sim_world: &ee_sim::World) -> u32 {
    selected(|members| members.len() as u32, sim_world)
}
pub(crate) fn mf_selected_count(sim_world: &ee_sim::World) -> i64 {
    selected_count(sim_world) as i64
}
/// The selected group's unit `i`.
pub(crate) fn sbt_unit(i: u32, sim_world: &ee_sim::World) -> Option<UnitHandle> {
    selected(|members| members.get(i as usize).copied(), sim_world)
}
pub(crate) fn selected_first_unit(sim_world: &ee_sim::World) -> Option<UnitHandle> {
    selected(|members| members.first().copied(), sim_world)
}
pub(crate) fn mg_world_unit(id: u32, sim_world: &ee_sim::World) -> Option<UnitHandle> {
    crate::gamecpp::map::unit_by_id(id, sim_world)
}
/// `gWorld.players[player] == NULL || gWorld.players[player] == gWorld.GetCurrentPlayer()`.
pub(crate) fn uh_player_skipped(player: PlayerId, sim_world: &ee_sim::World) -> bool {
    let player = records::player_in(sim_world, player.index());
    player.is_none() || player == records::current_player_in(sim_world)
}
/// `gWorld.unit_improvements_allowed == true`.
pub(crate) fn improvements_allowed(sim_world: &ee_sim::World) -> bool {
    sim_world.world_record.unit_improvements_allowed
}
pub(crate) fn mf_lag_status(sim_world: &ee_sim::World) -> i64 {
    sim_world.world_record.lag_status as i64
}
/// `set_lobby_defaults(&gWorld.lobby_options)`.
pub(crate) fn ug_options_defaults(sim_world: &ee_sim::World) {
    crate::gamecpp::options::set_lobby_defaults(
        records::user_interface().owner,
        records::lobby_options_ptr(&sim_world.shared),
        sim_world,
    )
}
/// `can_buy_civilization(&gWorld.game_options)`.
pub(crate) fn ug_can_buy_civ(sim_world: &ee_sim::World) -> bool {
    crate::gamecpp::options::can_buy_civilization(records::world_options_ptr(records::world_handle(&sim_world.shared)))
}
/// The first unit of the current player's saved group `index` (none without the group or with an empty one).
pub(crate) fn saved_group_first_unit(index: u32, sim_world: &ee_sim::World) -> Option<UnitHandle> {
    let group = crate::hud::hud_views::hot_key_group(index, sim_world)?;
    ee_sim::units::group_obj::members(sim_world, group).first().copied()
}
