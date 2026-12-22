//! Apply saved technologies after installing all seats and before FinishLoad.
//! Event effects run against the staged world, in the same order as a live load.

use super::NativeSetup;
use crate::{
    ids::PlayerId,
    tech::{
        civ_session::{Replay, ReplayKind},
        nodes::{BoundTree, EeTechNodeFields},
    },
    units::player_body::MapRestrictions,
    world::{game_hooks::WorldStore, outputs::Output},
    World,
};

impl NativeSetup {
    pub fn technology(&self, player: PlayerId, id: i32) -> Option<&EeTechNodeFields> {
        let tree = self.player(player)?.objects.mTechnologies?;
        let node = self.world.tech().tree_get(tree, id)?;
        Some(self.world.tech().fields(node))
    }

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
            let handle = player.handle();
            // Map restrictions precede research. There is no HUD to notify.
            let mut docks = MapRestrictions::new(handle);
            while docks.advance(&mut self.world).is_break() {}
            // Saved counts already include units and alerts. Keep exploration
            // but clear their contributions before restoring either source.
            if self.world.map().is_some_and(|map| id.index() < map.player_count() as usize) {
                crate::units::tile_sight::MapPass::Fog(handle.raw_u64()).run(&mut self.world, None);
            }
            plan.push((handle, bound));
        }

        // The tree walk must release its borrow for nested events. Transfer the
        // candidate itself so those events share its RNG and installed records.
        // No host or display is attached. Drop the private store on unwind.
        let mut candidate = std::mem::take(&mut self.world);
        candidate.native_restore = true;
        let store = WorldStore::new(candidate);
        for (player, tree) in plan {
            store.update(|world| tree.walk_in(&store).apply_saved_state(true, true, world));
            store.update(|world| crate::units::uu_body::initialize_hit_points(&store, player.raw_u64(), world));
        }
        finish_replay(&mut self.world, store)
    }

    // Deferred population bonuses see the repaired roster and computer
    // managers. Never spend points or duplicate a purchased entry on load.
    pub(super) fn apply_deferred(&mut self) -> Result<(), &'static str> {
        let players: Vec<_> = self
            .pending
            .players
            .iter()
            .filter_map(|(state, _)| {
                let player = self.player(state.staged.player.player)?;
                (player.civilization.mDeferredUpgrades.mCount != 0).then(|| player.handle())
            })
            .collect();
        if !players.is_empty() {
            replay(&mut self.world, players, ReplayKind::Deferred)?;
        }
        Ok(())
    }
}

pub(super) fn reapply(world: &mut World, player: crate::ids::PlayerHandle) -> Result<(), &'static str> {
    let pl = world.player_by_handle(player).ok_or("missing native civilization owner")?;
    if pl.civilization.mPurchasedUpgrades.mCount == 0 {
        return Ok(());
    }
    replay(world, [player], ReplayKind::Reapply)
}

fn replay(
    world: &mut World,
    players: impl IntoIterator<Item = crate::ids::PlayerHandle>,
    kind: ReplayKind,
) -> Result<(), &'static str> {
    let mut candidate = std::mem::take(world);
    candidate.native_restore = true;
    let store = WorldStore::new(candidate);
    for player in players {
        // Live repair stops this player's replay at the first failed power
        // but continues with the next player. No premade UI capture is needed.
        let mut effects = Replay::new(kind, player);
        while effects.advance(&store, world).is_continue() {}
    }
    finish_replay(world, store)
}

fn finish_replay(world: &mut World, store: WorldStore) -> Result<(), &'static str> {
    *world = store.into_world();
    world.native_restore = false;
    // Upgrade replacement has already changed the model link and retained
    // effects. Only the renderer would acquire or release the graphic row.
    if world.take_outputs().unwrap_or_default().iter().any(|output| {
        !matches!(output, Output::ShowEpochName | Output::RefreshGroup | Output::UpdateJit | Output::GraphicMedia(_))
    }) {
        return Err("unexpected native technology output");
    }
    Ok(())
}
