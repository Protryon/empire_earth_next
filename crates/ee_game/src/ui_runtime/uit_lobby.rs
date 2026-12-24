//! The UI manager's lobby setters and background-table reads answered in Rust (LLE/UI round 12): `EEUserInterface.cpp`'s
//! one-statement shims over `gWorld.GetLobbyOptions()` (its record, `EeAppOptionsFields`, and its slots' records) and
//! over a `UIBackgroundTable` (its only base is its record, `EeUiBgTableFields`). The logic over
//! [`Cpp`](crate::ui_host::game_cpp::Cpp) is unchanged.

// (`c_ulong` is `u32` on Windows and `u64` on LP64: the casts between it and the calls' numbers stay)
#![allow(clippy::unnecessary_cast)]

use ee_data::world_constants::EEWorldConstant;
use ee_sim::app::options_fields::{EeAppOptionsPlayerFields, PlayerKind};
use ee_sim::ids::LobbySeat;

use crate::gamecpp::global_objects::with_lobby_options;

/// Keep the exclusive access inside a scalar field update.
fn edit_slot(seat: LobbySeat, edit: impl FnOnce(&mut EeAppOptionsPlayerFields), sim_world: &ee_sim::World) {
    with_lobby_options(&sim_world.shared, |options| {
        if let Some(slot) = options.player_mut(seat.player().raw().into()) {
            edit(slot);
        }
    });
}

pub(crate) fn lobby_set_map_size(v: u32, sim_world: &ee_sim::World) {
    with_lobby_options(&sim_world.shared, |options| options.fields_mut().map_size = v);
}
pub(crate) fn lobby_set_load_type(v: u32, sim_world: &ee_sim::World) {
    with_lobby_options(&sim_world.shared, |options| options.fields_mut().load_type = v);
}
/// `epoch_start = kTechEpochPrehistoric`.
pub(crate) fn lobby_set_epoch_prehistoric(sim_world: &ee_sim::World) {
    with_lobby_options(&sim_world.shared, |options| options.fields_mut().epoch_start = 0);
}
pub(crate) fn lobby_set_variant(v: u32, sim_world: &ee_sim::World) {
    with_lobby_options(&sim_world.shared, |options| options.fields_mut().variant = v);
}
pub(crate) fn lobby_player_set_type(seat: LobbySeat, kind: PlayerKind, sim_world: &ee_sim::World) {
    edit_slot(seat, |slot| slot.set_kind(kind), sim_world);
}
pub(crate) fn lobby_player_set_slot(seat: LobbySeat, v: u32, sim_world: &ee_sim::World) {
    edit_slot(seat, |slot| slot.slot = v, sim_world);
}
pub(crate) fn lobby_player_set_color(seat: LobbySeat, v: u32, sim_world: &ee_sim::World) {
    edit_slot(seat, |slot| slot.color = v, sim_world);
}
pub(crate) fn lobby_player_set_citizens(seat: LobbySeat, v: u32, sim_world: &ee_sim::World) {
    edit_slot(seat, |slot| slot.starting_citizens = v, sim_world);
}
pub(crate) fn lobby_player_set_local(seat: LobbySeat, v: bool, sim_world: &ee_sim::World) {
    edit_slot(seat, |slot| slot.is_local = v, sim_world);
}
pub(crate) fn lobby_player_set_ready(seat: LobbySeat, v: bool, sim_world: &ee_sim::World) {
    edit_slot(seat, |slot| slot.is_ready = v, sim_world);
}

// ---- the world table (`gWorldTable.GetLongValue(constant)`)

/// `gWorldTable.GetLongValue(constant)`.
pub(crate) fn world_long(constant: u32) -> i64 {
    crate::gamecpp::database::data().entry(constant).long_value as i64
}
pub(crate) fn sbt_world_long(constant: i64) -> i64 {
    world_long(constant as u32)
}
pub(crate) fn refusal_interval() -> u32 {
    world_long(EEWorldConstant::kWorldRefusalMessageInterval as u32) as u32
}
pub(crate) fn pt_points_max() -> u32 {
    world_long(EEWorldConstant::kWorldUnitImprovementPointsMax as u32) as u32
}
pub(crate) fn group_conversions_max() -> i32 {
    world_long(EEWorldConstant::kWorldConversionsStatisticMax as u32) as i32
}
