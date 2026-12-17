//! Apply saved technologies after installing all seats and before FinishLoad.
//! Event effects run against the staged world, in the same order as a live load.

use super::NativeSetup;
use crate::{
    ids::PlayerId,
    tech::nodes::{BoundTree, EeTechNodeFields},
    world::{game_hooks::WorldStore, outputs::Output},
};

impl NativeSetup {
    pub fn epoch(&self, player: PlayerId, index: i32) -> Option<&EeTechNodeFields> {
        let node = self.research(player)?.epoch(index.into())?;
        Some(self.world.tech().fields(node))
    }

    pub(super) fn apply_technologies(&mut self) -> Result<(), &'static str> {
        if self.world.tech().events.event_by_id(0).is_none() {
            return Err("missing native technology events");
        }
        let mut plan = Vec::with_capacity(self.pending.players.len());
        for (state, _) in &self.pending.players {
            let id = state.staged.player.player;
            let player = self.player(id).ok_or("missing native technology player")?;
            let tree = player.objects.mTechnologies.ok_or("missing native technology tree")?;
            let bound = BoundTree::resolve(&self.world, tree).ok_or("invalid native technology tree")?;
            let fields = self.world.tech().tree_fields(tree);
            if !fields.mIsLoaded || fields.mSaved.is_none() {
                return Err("missing native research state");
            }
            plan.push((player.as_handle(), bound));
        }

        // The tree walk must release its borrow for nested events. Transfer the
        // candidate itself so those events share its RNG and installed records.
        // No host or display is attached. Drop the private store on unwind.
        let mut candidate = std::mem::take(&mut self.world);
        candidate.native_restore = true;
        let store = WorldStore::new(candidate);
        for (player, tree) in plan {
            tree.walk_in(&store).apply_saved_state(true, true);
            crate::units::uu_body::initialize_hit_points(&store, player);
        }
        self.world = store.into_world();
        self.world.native_restore = false;
        if self
            .world
            .take_outputs()
            .unwrap_or_default()
            .iter()
            .any(|output| !matches!(output, Output::ShowEpochName | Output::RefreshGroup | Output::UpdateJit))
        {
            return Err("unexpected native technology output");
        }
        Ok(())
    }
}
