//! Restore the native search queues on the first tick, in the same order
//! as the live loader. Graph resolution runs after every group has had
//! the chance to register its pending request IDs.
use super::NativeSetup;
use crate::astar::pm::LoadedPaths;

impl NativeSetup {
    pub(super) fn restore_paths(&mut self) -> Result<(), &'static str> {
        let Some(terrain) = &mut self.terrain else { return Ok(()) };
        let tail = terrain.tail.take().ok_or("native world tail already staged")?;
        if LoadedPaths::Searches(tail.searches).install(&mut self.world) != 0 {
            return Err("native tile search manager unavailable");
        }
        self.world.fixups.restore_groups(tail.groups);
        if LoadedPaths::Graphs(tail.graphs).install(&mut self.world) != 0 {
            return Err("native graph search manager unavailable");
        }
        self.world.fixups.restore_technologies(tail.disabled_techs);
        Ok(())
    }
}
