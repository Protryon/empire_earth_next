//! The interface's tech tree calls Rust answers itself (player/tech lane, round 4): the calls of
//! [`Cpp`](crate::ui_host::game_cpp::Cpp) marked `= tech_direct::name` in game_cpp.rs. Each was a one-statement C++
//! shim (EEUIShell.cpp, EEUIFMainGame.cpp, EEUIFMGMainGroup.cpp, EEUIBUpgrade.cpp, EEUICPortrait.cpp; round 6: the
//! main group's, status button's, portrait's and main form's node reads in EEUserInterface.cpp) reading a tree or a
//! node, which are Rust records (ee_sim tech tree_objects.rs, tech_tree objects.rs).

#![allow(clippy::unnecessary_cast)] // c_long is i32 on Windows, i64 on LP64

use crate::tech_tree::objects::{get, handle_of, player_tree, tree_data, with_tree};

use crate::gamecpp::map::local_player as current_player;
use crate::tech_tree::objects::world_player as player_at;

/// The node `id` of `tree`'s data (`tree->Get(id)->mData`, a copy).
fn data(tree: usize, id: i64, sim_world: &ee_sim::World) -> ee_sim::tech::nodes::EeTechNodeDataFields {
    tree_data(tree, id as i32, sim_world)
}

/// `gWorld.mPlayers[selection + 1]->GetTechTree()`.
pub(crate) fn sh_player_tree(selection: u32, sim_world: &ee_sim::World) -> usize {
    player_tree(player_at(selection as i64 + 1, sim_world), sim_world)
}

/// `tree->Get(technology)->mData->mID`.
pub(crate) fn sh_tree_data_id(t: usize, technology: i64, sim_world: &ee_sim::World) -> i64 {
    data(t, technology, sim_world).mID as i64
}

/// `gWorld.GetCurrentPlayer()->mTechnologies != NULL`.
pub(crate) fn mf_has_techs(sim_world: &ee_sim::World) -> bool {
    player_tree(current_player(sim_world), sim_world) != 0
}

/// `gWorld.GetCurrentPlayer()->mTechnologies->mMediaID`.
pub(crate) fn mf_player_media_id(sim_world: &ee_sim::World) -> i64 {
    with_tree(player_tree(current_player(sim_world), sim_world), |t| t.mMediaID as i64, sim_world)
}

/// `player->GetTechTree()->Get(technology)`.
pub(crate) fn mg_player_node(player: usize, technology: i64, sim_world: &ee_sim::World) -> usize {
    handle_of(get(player_tree(player, sim_world), technology as i32, sim_world))
}

/// `gWorld.GetCurrentPlayer()->GetTechTree()->Get(technology)` (the upgrade button's).
pub(crate) fn up_node(technology: i64, sim_world: &ee_sim::World) -> Option<ee_sim::ids::TechNodeId> {
    get(player_tree(current_player(sim_world), sim_world), technology as i32, sim_world)
}

/// `gWorld.GetCurrentPlayer()->GetTechTree()->Get(id)` (the portrait's).
pub(crate) fn pt_node(id: i64, sim_world: &ee_sim::World) -> usize {
    handle_of(get(player_tree(current_player(sim_world), sim_world), id as i32, sim_world))
}
