//! The live roster defers manager restoration until all player links are
//! repaired. Native staging supports current saves with no seat replacement.
use super::{
    super::{NativeRoster, SavedSchedule},
    NativeSetup,
};
use crate::{
    ai::next_game::schedule,
    cp::{player_game::LoadedCpBlock, timers::Timers},
    World,
};

/// The world archive puts the timer arrays before ghosts and the claim
/// ranges and danger zones after them. Keep those first-tick edits separate.
pub(super) fn queue_timers(world: &mut World, timers: &Timers) {
    world.cp_timers.loaded =
        Some(Timers { claim_steps: Timers::ZERO.claim_steps, claim_last: Timers::ZERO.claim_last, ..*timers });
    world.fixups.restore_computer(LoadedCpBlock::Timers);
}

pub(super) fn queue_resources(world: &mut World, roster: &NativeRoster) -> Result<(), &'static str> {
    for (index, zones) in roster.zones.iter().enumerate() {
        if !zones.is_empty()
            && crate::ids::PlayerId::from_index(index).and_then(|id| world.computer_player(id)).is_none()
        {
            return Err("native danger zones require a computer player");
        }
    }
    world.cp_timers.claims = Some((roster.timers.claim_steps, roster.timers.claim_last));
    world.fixups.restore_computer(LoadedCpBlock::Claims(roster.zones.clone()));
    Ok(())
}

impl NativeSetup {
    /// Collect seats in the installed roster's order without running their
    /// startup grants. The saved cursor becomes active at the first repair.
    pub(super) fn restore_schedule(&mut self, saved: SavedSchedule) -> Result<(), &'static str> {
        let count = self.pending.players.iter().filter(|(_, cp)| cp.is_some()).count();
        if count == 0 && saved == SavedSchedule::default() {
            return Ok(());
        }
        if saved.next_player as usize >= count || self.pending.players.first().is_some_and(|(_, cp)| cp.is_some()) {
            return Err("invalid native computer schedule");
        }
        schedule::restore_installed_players(&mut self.world, SavedSchedule::default())?;
        schedule::queue_restore(saved, &mut self.world.fixups);
        Ok(())
    }

    pub fn ai_schedule(&self) -> SavedSchedule {
        schedule::snapshot(&self.world)
    }

    pub fn ai_timers(&self) -> &Timers {
        &self.world.cp_timers.running
    }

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
