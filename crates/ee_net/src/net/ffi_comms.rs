//! The fields of `NESynchronousCommunications`' state (`comms.rs`).

/// The base class's fields
#[repr(u32)]
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum EeNetCommsField {
    /// last_tick_received (a `long`: -2 before the connection, -1 "none"; its 32 bits)
    LastTickReceived = 0,
    /// mPlayerNumber
    PlayerNumber = 1,
    /// mNumberOfCTsProcessedInPhysics
    CtsProcessed = 2,
    /// mAveragePhysicsUpdateTime
    AveragePhysicsUpdateTime = 3,
    /// mAverageTimeBetweenPhysicsTicks
    AverageTimeBetweenPhysicsTicks = 4,
    /// mNumHumanPlayers (a byte)
    NumHumanPlayers = 5,
    /// mIsGamePaused
    IsGamePaused = 6,
    /// mIsMultiplayerSession
    IsMultiplayerSession = 7,
}
