//! The WON front end's plain data records (R6 WON lobby and network round 42, the data records pass): the plain
//! members of `EEWonNetGameInfo` (ee/EEWonNet.h) as a `#[repr(C)]` record. Each C++ class derives from its
//! record (its first and only base, so the object's address is the record's) and keeps direct field access; the
//! Rust (wonnet.rs, wonfront.rs) reads and writes the fields here where a host case per field did. No functions: the
//! header is included by the classes' headers.
#![allow(non_snake_case)]

/// `EEWonNetGameInfo`'s numbers (the original's +0x3c..+0x4c, after the three texts).
#[repr(C)]
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct EeWonNetInfoFields {
    pub mHumans: u32,
    /// humans and computers
    pub mPlayers: u32,
    pub mHostClientId: u32,
    /// bit 0 open (Start clears it), bit 1 firewalled (EEWonNet::mIsBehindFirewall)
    pub mFlags: u32,
    pub mRoomGroupId: u16,
}
