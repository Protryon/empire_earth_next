//! The handle of `NESynchronousCommunications`' state (`comms.rs`).

use std::num::NonZeroUsize;
use std::sync::Arc;

use crate::net::comms::Comms;
use crate::net::handles::Table;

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

/// A handle to `NESynchronousCommunications`' state: never null, never reused (a freed one reads as zeros).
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

    /// A field's value (the last tick received as its 32 bits, a flag 0 or 1).
    pub fn get(self, f: EeNetCommsField) -> u32 {
        COMMS.get(self.0).map_or(0, |comms| comms.get(f))
    }

    /// A field set.
    pub fn set(self, f: EeNetCommsField, value: u32) {
        if let Some(comms) = COMMS.get(self.0) {
            comms.set(f, value);
        }
    }

    /// IncrementNumberOfCTsProcessedInPhysics.
    pub fn increment_cts(self) {
        if let Some(comms) = COMMS.get(self.0) {
            comms.increment_cts_processed();
        }
    }

    /// The shared state (the Rust server's or client's reference).
    pub(crate) fn state(self) -> Arc<Comms> {
        COMMS.get(self.0).unwrap_or_else(|| Arc::new(Comms::new(0)))
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_freed_state_reads_as_zeros_and_keeps_its_handle_unused() {
        let comms = CommsId::new(5);
        assert_eq!(comms.get(EeNetCommsField::CtsProcessed), 5);
        comms.increment_cts();
        comms.set(EeNetCommsField::NumHumanPlayers, 3);
        assert_eq!(comms.get(EeNetCommsField::CtsProcessed), 6);
        assert_eq!(comms.get(EeNetCommsField::NumHumanPlayers), 3);
        let shared = comms.state();
        comms.free();
        assert_eq!(comms.get(EeNetCommsField::CtsProcessed), 0);
        comms.set(EeNetCommsField::NumHumanPlayers, 9);
        assert_eq!(shared.get(EeNetCommsField::NumHumanPlayers), 3);
        let next = CommsId::new(0);
        assert_ne!(next, comms);
        assert_eq!(comms.get(EeNetCommsField::NumHumanPlayers), 0);
        next.free();
    }
}
