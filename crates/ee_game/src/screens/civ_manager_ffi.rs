//! Civilization manager entry points.

use crate::screens::civ_manager_obj as m;
use crate::screens::game_cpp::Ffi;

pub fn ee_screens_civm_apply_upgrade(
    owner: &dyn ee_sim::world::game_hooks::GameWorld,
    upgrade: u32,
    player: i32,
) -> bool {
    m::apply_upgrade(&mut Ffi, owner, upgrade, player)
}
