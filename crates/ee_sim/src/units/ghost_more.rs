//! Ghost construction, persistence and farm positions.
use super::obj_fields::{EeUnitsGhostFields, GhostObj};
#[cfg(not(test))]
use crate::ids::PlayerHandle;

impl GhostObj {
    /// Reset leaves orientation, the overlap set and the spare word intact.
    pub(crate) fn reset(&mut self) {
        let f = &mut self.fields;
        *f = EeUnitsGhostFields { mUnitSet: f.mUnitSet, mU332: f.mU332, mAnimation: 7, ..Default::default() };
        self.position([0.; 3]);
    }
}

/// The two wire words saved before player/class repair. A successful first
/// read is retained even if the second word fails.
#[derive(Default, Debug, PartialEq)]
pub struct SavedGhost {
    pub class: u32,
    pub player: u32,
}

impl SavedGhost {
    pub fn load<E>(&mut self, mut read: impl FnMut(&mut u32) -> Result<(), E>) -> Result<(), E> {
        read(&mut self.class)?;
        read(&mut self.player)
    }

    pub fn save<E>(&self, mut write: impl FnMut(u32) -> Result<(), E>) -> Result<(), E> {
        write(self.class)?;
        write(self.player)
    }

    pub fn checksum_lines(&self, class_name: &str) -> [String; 2] {
        [
            format!("The Ghost Unit Player Number was: {}", self.player as i32),
            format!("The Object Type was {class_name}"),
        ]
    }
}

#[cfg(test)]
#[path = "ghost_more_tests.rs"]
mod tests;
