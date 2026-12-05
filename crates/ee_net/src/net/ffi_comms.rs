//! Safe handle-table API of `NESynchronousCommunications`' state (`comms.rs`).

use std::sync::{Arc, Mutex};

use crate::net::comms::Comms;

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

/// Opaque handle to `NESynchronousCommunications` state (1-based; 0 is null).
pub type EeNetComms = usize;

static COMMS_TABLE: Mutex<Vec<Option<Arc<Comms>>>> = Mutex::new(Vec::new());

fn alloc_comms(c: Arc<Comms>) -> EeNetComms {
    let mut t = COMMS_TABLE.lock().unwrap_or_else(|e| e.into_inner());
    if let Some(i) = t.iter().position(Option::is_none) {
        t[i] = Some(c);
        i + 1
    } else {
        t.push(Some(c));
        t.len()
    }
}

fn get_comms(c: EeNetComms) -> Option<Arc<Comms>> {
    let idx = c.checked_sub(1)?;
    COMMS_TABLE.lock().unwrap_or_else(|e| e.into_inner()).get(idx).and_then(|s| s.clone())
}

/// The base class's constructor: the CTs processed given, the rest as the original's.
pub fn ee_net_comms_new(cts_processed: u32) -> EeNetComms {
    alloc_comms(Arc::new(Comms::new(cts_processed)))
}

/// The base class's destructor (the Rust server or client keeps the state while it lives).
pub fn ee_net_comms_free(c: EeNetComms) {
    if let Some(idx) = c.checked_sub(1) {
        if let Some(slot) = COMMS_TABLE.lock().unwrap_or_else(|e| e.into_inner()).get_mut(idx) {
            *slot = None;
        }
    }
}

/// A field's value (the last tick received as its 32 bits, a flag 0 or 1).
pub fn ee_net_comms_get(c: EeNetComms, f: EeNetCommsField) -> u32 {
    get_comms(c).map_or(0, |comms| comms.get(f))
}

/// A field set.
pub fn ee_net_comms_set(c: EeNetComms, f: EeNetCommsField, value: u32) {
    if let Some(comms) = get_comms(c) {
        comms.set(f, value);
    }
}

/// IncrementNumberOfCTsProcessedInPhysics.
pub fn ee_net_comms_increment_cts(c: EeNetComms) {
    if let Some(comms) = get_comms(c) {
        comms.increment_cts_processed();
    }
}

/// The shared state of a base class (the Rust server's or client's reference).
pub fn comms_of(c: EeNetComms) -> Arc<Comms> {
    get_comms(c).unwrap_or_else(|| Arc::new(Comms::new(0)))
}
