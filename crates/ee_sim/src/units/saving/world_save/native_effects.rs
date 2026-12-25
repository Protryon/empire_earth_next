//! Recreate generated effects after saved health, research and owner links
//! have settled. Affecting and active lists refer to these slots by index
//! and are restored separately on the first tick.
use super::{NativeSetup, SavedUnitId};
use crate::units::dop_repair;

impl NativeSetup {
    pub(super) fn restore_effects(&mut self) -> Result<(), &'static str> {
        // Trims were recorded during the same player and bucket walk.
        let mut trims = std::mem::take(&mut self.pending_trim).into_iter().peekable();
        for (state, _) in &self.pending.players {
            for raw in self.owner_order(state.staged.player.player) {
                let saved = SavedUnitId::new(raw);
                let unit = self.world.units().get_by_saved(saved).ok_or("missing native effect owner")?;
                if unit.is_complex_alloc() {
                    let handle = unit.key().ok_or("unregistered native effect owner")?;
                    let auto = trims.next_if_eq(&saved).is_some();
                    dop_repair::stage_effects(&mut self.world, handle, self.version, auto)?;
                }
            }
        }
        if trims.next().is_some() {
            return Err("unmatched native waypoint trim");
        }
        // Cast areas follow class effects in each owner's generated list.
        crate::tech::calamity_record::ActiveCasts::stage_cloaks(&mut self.world)
    }
}
