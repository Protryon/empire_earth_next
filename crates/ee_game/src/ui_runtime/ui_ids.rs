//! The positions of the few controls that EE-SIM names in the load screens.
#![allow(non_camel_case_types)]

/// The controls of the in-game load screen, by position.
#[repr(u32)]
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum EELoadGameControl {
    kLoadGameLoadButton = 1,
    kLoadGameLoadFileListBox = 4,
}

/// The controls of the single player load screen, by position.
#[repr(u32)]
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum EESinglePlayerLoadGameControl {
    kSPLoadGameFileListBox = 4,
}
