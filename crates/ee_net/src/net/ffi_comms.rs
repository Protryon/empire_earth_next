//! The handle of `NESynchronousCommunications`' state (`comms.rs`).

use std::num::NonZeroUsize;
use std::sync::Arc;

use crate::net::comms::Comms;
use crate::net::handles::{NetError, Table};

/// The base class's fields
#[repr(u32)]
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum EeNetCommsField {
    /// mLastTickReceived (a `long`: -2 before the connection, -1 "none"; its 32 bits)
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

/// A handle to `NESynchronousCommunications`' state: never null, never reused (a freed one reads `None`).
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub struct CommsId(NonZeroUsize);

static COMMS: Table<Comms> = Table::new();

impl CommsId {
    /// The base class's constructor: the CTs processed given, the rest as the original's.
    pub fn new(cts_processed: u32) -> Self {
        Self(COMMS.insert(Arc::new(Comms::new(cts_processed))))
    }

    /// The base class's destructor (the Rust server or client keeps the state while it lives).
    pub fn free(self) {
        COMMS.take(self.0);
    }

    fn live(self) -> Result<Arc<Comms>, NetError> {
        COMMS.get(self.0).ok_or(NetError::Gone)
    }

    /// A field's value (the last tick received as its 32 bits, a flag 0 or 1); `None` for a freed state.
    pub fn get(self, f: EeNetCommsField) -> Option<u32> {
        self.live().ok().map(|comms| comms.get(f))
    }

    /// A field set.
    pub fn set(self, f: EeNetCommsField, value: u32) -> Result<(), NetError> {
        self.live().map(|comms| comms.set(f, value))
    }

    /// IncrementNumberOfCTsProcessedInPhysics.
    pub fn increment_cts(self) -> Result<(), NetError> {
        self.live().map(|comms| comms.increment_cts_processed())
    }

    /// The shared state (the Rust server's or client's reference); a freed handle's server or client gets a state of
    /// its own that nothing else sees.
    pub(crate) fn state(self) -> Arc<Comms> {
        COMMS.get(self.0).unwrap_or_else(|| Arc::new(Comms::new(0)))
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_freed_state_is_gone_and_keeps_its_handle_unused() {
        let comms = CommsId::new(5);
        assert_eq!(comms.get(EeNetCommsField::CtsProcessed), Some(5));
        assert_eq!(comms.increment_cts(), Ok(()));
        assert_eq!(comms.set(EeNetCommsField::NumHumanPlayers, 3), Ok(()));
        assert_eq!(comms.get(EeNetCommsField::CtsProcessed), Some(6));
        assert_eq!(comms.get(EeNetCommsField::NumHumanPlayers), Some(3));
        let shared = comms.state();
        comms.free();
        assert_eq!(comms.get(EeNetCommsField::CtsProcessed), None);
        assert_eq!(comms.set(EeNetCommsField::NumHumanPlayers, 9), Err(NetError::Gone));
        assert_eq!(comms.increment_cts(), Err(NetError::Gone));
        assert_eq!(shared.get(EeNetCommsField::NumHumanPlayers), 3);
        assert_eq!(shared.get(EeNetCommsField::CtsProcessed), 6);
        let next = CommsId::new(0);
        assert_ne!(next, comms);
        assert_eq!(comms.get(EeNetCommsField::NumHumanPlayers), None);
        comms.free();
        next.free();
    }

    #[test]
    fn a_never_made_state_is_gone() {
        let never = CommsId(NonZeroUsize::new(usize::MAX).unwrap());
        assert_eq!(never.get(EeNetCommsField::PlayerNumber), None);
        assert_eq!(never.set(EeNetCommsField::PlayerNumber, 1), Err(NetError::Gone));
        assert_eq!(never.increment_cts(), Err(NetError::Gone));
        assert_eq!(never.state().get(EeNetCommsField::PlayerNumber), 0);
    }
}
