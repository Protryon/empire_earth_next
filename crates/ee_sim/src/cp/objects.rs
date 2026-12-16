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

/// Computer-player runtime object handles and engine kind.
#[derive(Clone, Debug)]
pub struct EeCpObjects {
    /// the placement searches (with the town centre tile; made by `Init`, dropped with `ComputerPlayer`)
    pub placement: Option<Arc<EeCpPlacementObj>>,
    /// the engine (`EECPEngineKind`: always kEECPEngineNext, 1)
    pub mEngine: u8,
    /// the next engine's state (null until made)
    pub mNextState: CpNextStateHandle,
    /// the per-unit Lua interface's state in [`World::ai_units_states`](crate::world::World::ai_units_states) (none
    /// until used)
    pub mUnitsState: Option<crate::ai::units_state::UnitsStateId>,
}

impl Default for EeCpObjects {
    /// default values: null handles, the next engine
    fn default() -> Self {
        EeCpObjects { placement: None, mEngine: 1, mNextState: CpNextStateHandle::NONE, mUnitsState: None }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn default_engine_is_next() {
        let o = EeCpObjects::default();
        assert_eq!(o.mEngine, 1);
        assert!(o.placement.is_none());
        assert!(o.mNextState.is_null());
        assert!(o.mUnitsState.is_none());
    }
}
