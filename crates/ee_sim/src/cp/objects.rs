//! Computer-player runtime object references (`EeCpObjects`), owned inside [`crate::world::ComputerPlayer`].

use std::sync::Arc;

use super::placement::EeCpPlacementObj;

/// Computer-player runtime object handles.
#[derive(Debug, Default)]
pub struct EeCpObjects {
    /// the placement searches (with the town centre tile; made by `Init`, dropped with `ComputerPlayer`)
    pub placement: Option<Arc<EeCpPlacementObj>>,
    /// The strategy, made when first needed.
    pub(crate) strategy: Option<crate::ai::next_state::LiveNext>,
    /// the per-unit Lua interface's state in [`World::ai_units_states`](crate::world::World::ai_units_states) (none
    /// until used)
    pub units_state: Option<crate::ai::units_state::UnitsStateId>,
    /// port: its own difficulty (an index into gameoptions.yaml `difficulties`; None the game's): [`super::difficulty`]
    pub own_difficulty: Option<u8>,
    /// The game named this player, not a person or a scenario: texts show the AI in place of the stored name
    /// ([`SharedWorld::shown_name`](crate::world::game_hooks::SharedWorld::shown_name)).
    pub default_name: bool,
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
        assert!(o.units_state.is_none());
        assert!(!o.default_name);
    }
}
