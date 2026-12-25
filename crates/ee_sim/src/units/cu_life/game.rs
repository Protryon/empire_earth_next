use super::*;
use crate::units::cu_body::game::Game;

/// `EEComplexUnit::StepAside(player, class, x, y, force)` on `unit`.
pub fn complex_step_aside(
    owner: &dyn crate::world::game_hooks::GameWorld,
    unit: Option<UnitHandle>,
    actors: (Option<PlayerHandle>, Option<UnitClassHandle>),
    tile: (i64, i64),
    force: bool,
    sim_world: &mut crate::World,
) -> bool {
    step_aside(&mut Game::for_owner(owner), unit, actors.0, actors.1, tile.0, tile.1, force, sim_world)
}
