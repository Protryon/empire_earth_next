//! The UI thread's world reads answered in Rust (LLE/UI round 12): `EEUserInterface.cpp`'s one-statement shims over
//! `gWorld` (its records: the players, the local player's selected group, the units, the lag status, the options)
//! and the exports that take one of them. Each is the shim's statement; the logic over
//! [`Cpp`](crate::ui_host::game_cpp::Cpp) is unchanged.

use crate::editor::es_direct;
use crate::gamecpp::records;
use ee_sim::ids::UnitHandle;

/// `gWorld.GetCurrentPlayer()`.
pub(crate) fn mg_current_player(sim_world: &ee_sim::World) -> usize {
    es_direct::current_player(sim_world)
}
fn selected<R>(read: impl FnOnce(&[ee_sim::ids::UnitHandle]) -> R, sim_world: &ee_sim::World) -> R {
    crate::gamecpp::message::with_selected_members(es_direct::current_player(sim_world), read, sim_world)
}
pub(crate) fn selected_count(sim_world: &ee_sim::World) -> u32 {
    selected(|members| members.len() as u32, sim_world)
}
pub(crate) fn mf_selected_count(sim_world: &ee_sim::World) -> i64 {
    selected_count(sim_world) as i64
}
/// The selected group's unit `i` (its `EEComplexUnit*`).
pub(crate) fn sbt_unit(i: i64, sim_world: &ee_sim::World) -> usize {
    selected(|members| UnitHandle::opt_raw(members.get(i as i32 as usize).copied()), sim_world)
}
pub(crate) fn selected_first_unit(sim_world: &ee_sim::World) -> usize {
    sbt_unit(0, sim_world)
}
pub(crate) fn mg_world_unit(id: u32, sim_world: &ee_sim::World) -> usize {
    es_direct::world_unit(id as u64, sim_world)
}
/// `gWorld.mPlayers[player] == NULL || gWorld.mPlayers[player] == gWorld.GetCurrentPlayer()`.
pub(crate) fn uh_player_skipped(player: i32, sim_world: &ee_sim::World) -> bool {
    let p = records::player_at(&sim_world.shared, player as usize);
    p == 0 || p == es_direct::current_player(sim_world)
}
/// `gWorld.mUnitImprovementsAllowed == true`.
pub(crate) fn improvements_allowed(sim_world: &ee_sim::World) -> bool {
    crate::gamecpp::records::world_fields(&sim_world.shared).mUnitImprovementsAllowed
}
pub(crate) fn mf_lag_status(sim_world: &ee_sim::World) -> i64 {
    crate::gamecpp::records::world_fields(&sim_world.shared).mLagStatus as i64
}
/// `set_lobby_defaults(&gWorld.mLobbyOptions)`.
pub(crate) fn ug_options_defaults(sim_world: &ee_sim::World) {
    crate::gamecpp::options::set_lobby_defaults(
        records::user_interface().owner,
        records::lobby_options_ptr(&sim_world.shared),
        sim_world,
    )
}
/// `can_buy_civilization(&gWorld.mGameOptions)`.
pub(crate) fn ug_can_buy_civ(sim_world: &ee_sim::World) -> bool {
    crate::gamecpp::options::can_buy_civilization(records::world_options_ptr(records::world_handle(&sim_world.shared)))
}
fn saved_members(group: usize, world: &ee_sim::World) -> &[ee_sim::ids::UnitHandle] {
    ee_sim::ids::GroupId::from_raw(group as u64).map_or(&[], |id| ee_sim::units::group_obj::members(world, id))
}
pub(crate) fn group_count(group: usize, sim_world: &ee_sim::World) -> u32 {
    saved_members(group, sim_world).len() as u32
}
pub(crate) fn group_first_unit(group: usize, sim_world: &ee_sim::World) -> usize {
    saved_members(group, sim_world).first().map_or(0, |unit| unit.raw())
}
