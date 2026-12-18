//! Computer-player runtime object references (`EeCpObjects`), owned inside [`crate::world::ComputerPlayer`].

#![allow(non_snake_case)]

use std::sync::Arc;

use super::placement::EeCpPlacementObj;

/// Computer-player runtime object handles.
#[derive(Clone, Debug, Default)]
pub struct EeCpObjects {
    /// the placement searches (with the town centre tile; made by `Init`, dropped with `ComputerPlayer`)
    pub placement: Option<Arc<EeCpPlacementObj>>,
    /// Lazy per-player strategy state, shared for brief operations outside the player borrow.
    pub(crate) strategy: Option<crate::ai::next_state::LiveNext>,
    /// the per-unit Lua interface's state in [`World::ai_units_states`](crate::world::World::ai_units_states) (none
    /// until used)
    pub mUnitsState: Option<crate::ai::units_state::UnitsStateId>,
    /// port: its own difficulty (an index into gameoptions.yaml `difficulties`; None the game's): [`super::difficulty`]
    pub mOwnDifficulty: Option<u8>,
}

impl EeCpObjects {
    pub fn has_strategy(&self) -> bool {
        self.strategy.is_some()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn fresh_players_have_no_placement_or_scripts() {
        let o = EeCpObjects::default();
        assert!(o.placement.is_none());
        assert!(!o.has_strategy());
        assert!(o.mUnitsState.is_none());
    }
}
