//! Restore the native search queues on the first tick, in the same order
//! as the live loader. Graph resolution runs after every group has had
//! the chance to register its pending request IDs.
use super::NativeSetup;
use crate::astar::pm::{self, LoadedPaths, PathCall, Pending};
use crate::world::game_hooks::WorldStore;

impl NativeSetup {
    pub(super) fn restore_paths(&mut self) -> Result<(), &'static str> {
        let Some(terrain) = &mut self.terrain else { return Ok(()) };
        let tail = terrain.tail.take().ok_or("native world tail already staged")?;
        let walkers = self.pending.players.iter().flat_map(|(state, _)| {
            state.staged.units.iter().filter_map(|(base, record)| {
                let [x, y] = record.as_ref()?.path?;
                Some(Pending { unit: base.id, tile: (x, y) })
            })
        });
        self.world.path_manager.as_mut().ok_or("missing native path manager")?.stage_walkers(walkers)?;
        if LoadedPaths::Searches(tail.searches).install(&mut self.world) != 0 {
            return Err("native tile search manager unavailable");
        }
        self.world.fixups.restore_groups(tail.groups);
        if LoadedPaths::Graphs(tail.graphs).install(&mut self.world) != 0 {
            return Err("native graph search manager unavailable");
        }
        self.world.fixups.restore_technologies(tail.disabled_techs);
        self.world.fixups.restore_world(crate::units::world_save::Pending::PlayerRules(tail.rules));
        self.world.fixups.restore_world(crate::units::world_save::Pending::SharedFormations(tail.formations));
        self.world.mods.stage(tail.mods);
        if let Some(round) = &self.round {
            self.world.scenario_mut().restore_messages(round.victory.manager, tail.messages, false)?;
        }
        Ok(())
    }

    /// RequestPendingPaths runs before NotifyPlayersLoaded. Only walkers
    /// without a complete saved search need to reenter path setup.
    pub(super) fn retry_pending_paths(&mut self) -> Result<(), &'static str> {
        if self.terrain.is_none() {
            return Ok(());
        }
        let pending = |world: &crate::World| {
            world.path_manager.as_ref().ok_or("missing native path manager")?.has_pending_walkers()
        };
        if pending(&self.world)? {
            let store = WorldStore::new(std::mem::take(&mut self.world));
            store.update(|world| pm::call(&store, PathCall::RequestPendingPaths, world));
            self.world = store.into_world();
            if pending(&self.world)? || self.world.has_outputs() {
                return Err("incomplete native path restart");
            }
        }
        Ok(())
    }
}
