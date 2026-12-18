//! The live roster defers manager restoration until all player links are
//! repaired. Native staging supports current saves with no seat replacement.
use super::NativeSetup;

impl NativeSetup {
    pub(super) fn restore_cp(&mut self) -> Result<(), &'static str> {
        if !self.pending.players.iter().any(|(_, ai)| ai.is_some()) {
            return Ok(());
        }
        let world = &mut self.world;
        if world.standalone_physics().is_none()
            || world.map().is_none()
            || crate::astar::world_view::search_terrain(world).is_none()
        {
            return Err("native computer managers require terrain and physics");
        }
        // Restore draws share a stream across all seats. As in the game's
        // multiplayer load, the first fixup pass reinstates the saved seed
        // before replaying saved favorites and running state.
        world.set_loaded_seed(Some(world.shared.random.seed()));
        for (state, ai) in &self.pending.players {
            if ai.is_some() {
                crate::cp::player_game::stage_managers(world, state.staged.player.player, self.version)?;
            }
        }
        Ok(())
    }
}
