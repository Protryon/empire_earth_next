//! Field IDs for the server's tuning and booting (`tune.rs`).

/// The server's fields the tuning reads and writes
#[repr(u32)]
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum EeNetTuField {
    /// mSendInterval (read, written)
    SendInterval = 0,
    /// mSendIntervalIncrement
    SendIntervalIncrement = 1,
    /// mMaxSendInterval
    MaxSendInterval = 2,
    /// mPTsPerSecond (read, written)
    PTsPerSecond = 3,
    /// mMaxPhysicsTicksPerSecond
    MaxPTsPerSecond = 4,
    /// mMinPhysicsTicksPerSecond
    MinPTsPerSecond = 5,
    /// mPhysicsTickCostFactor (the f32's bits)
    CostFactor = 6,
    /// mDefaultSendInterval
    DefaultSendInterval = 7,
    /// mLastCTMessageID
    LastCtMessageId = 8,
    /// mGameState
    GameState = 9,
    /// mIsMultiplayerSession
    IsMultiplayerSession = 10,
    /// the virtual GetCurrentCommunicationsTick()
    CurrentCommunicationsTick = 11,
    /// mPTsPerCT (written)
    PTsPerCt = 12,
}
