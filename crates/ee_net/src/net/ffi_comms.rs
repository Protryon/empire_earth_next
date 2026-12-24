//! The fields of `NESynchronousCommunications`' state (`comms.rs`).

/// The base class's fields
#[repr(u32)]
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum EeNetCommsField {
    /// last_tick_received (a `long`: -2 before the connection, -1 "none"; its 32 bits)
    LastTickReceived = 0,
    /// player_number
    PlayerNumber = 1,
    /// mNumberOfCTsProcessedInPhysics
    CtsProcessed = 2,
    /// average_physics_update_time
    AveragePhysicsUpdateTime = 3,
    /// mNumHumanPlayers (a byte)
    NumHumanPlayers = 4,
    /// mIsGamePaused
    IsGamePaused = 5,
    /// mIsMultiplayerSession
    IsMultiplayerSession = 6,
}
