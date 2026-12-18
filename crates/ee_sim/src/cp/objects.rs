//! Computer-player runtime object references (`EeCpObjects`), owned inside [`crate::world::ComputerPlayer`].

#![allow(non_snake_case)]

use std::sync::Arc;

use super::placement::EeCpPlacementObj;

/// `struct EECPNextState` (the next engine's state, Rust's `NextState`)
pub struct EeCxxCpNextState {
    _opaque: [u8; 0],
}

crate::units::player_objects::define_player_handle! {
    /// Opaque handle to `EECPNextState`.
    CpNextStateHandle => EeCxxCpNextState;
}

/// Computer-player runtime object handles.
#[derive(Clone, Debug, Default)]
pub struct EeCpObjects {
    /// the placement searches (with the town centre tile; made by `Init`, dropped with `ComputerPlayer`)
    pub placement: Option<Arc<EeCpPlacementObj>>,
    /// the next engine's state (null until made)
    pub mNextState: CpNextStateHandle,
    /// the per-unit Lua interface's state in [`World::ai_units_states`](crate::world::World::ai_units_states) (none
    /// until used)
    pub mUnitsState: Option<crate::ai::units_state::UnitsStateId>,
    /// port: its own difficulty (an index into gameoptions.yaml `difficulties`; None the game's): [`super::difficulty`]
    pub mOwnDifficulty: Option<u8>,
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn fresh_players_have_no_placement_or_scripts() {
        let o = EeCpObjects::default();
        assert!(o.placement.is_none());
        assert!(o.mNextState.is_null());
        assert!(o.mUnitsState.is_none());
    }
}
