//! What the simulation and the game share of the camera. A slot owns one unit reference. The holder releases it
//! before publishing the empty slot.
use std::sync::atomic::{AtomicBool, AtomicU32, Ordering};

use crate::geom::viewport::GeViewport;

const NONE: u32 = u32::MAX;

/// The camera as sounds are placed by it: a copy the game refreshes when an update of the World begins.
#[derive(Clone, Copy, Debug, Default)]
pub struct CameraView {
    /// The viewport of the frame being drawn.
    pub frame: GeViewport,
    /// The live game viewport, and whether it is orthographic.
    pub game: (GeViewport, bool),
    pub zoom: f32,
    /// The change numbers of the two viewports.
    pub numbers: [u32; 2],
}

/// Followed units and camera modes. Each is one independent value.
#[derive(Debug)]
pub struct CameraTargets {
    ids: [AtomicU32; 2],
    free: AtomicBool,
    following: AtomicBool,
    reset_target: AtomicBool,
}

impl Default for CameraTargets {
    fn default() -> Self {
        Self {
            ids: [AtomicU32::new(NONE), AtomicU32::new(NONE)],
            free: AtomicBool::new(false),
            following: AtomicBool::new(false),
            reset_target: AtomicBool::new(false),
        }
    }
}

impl CameraTargets {
    pub fn free(&self) -> bool {
        self.free.load(Ordering::Relaxed)
    }
    pub fn set_free(&self, on: bool) {
        self.free.store(on, Ordering::Relaxed);
    }
    pub fn following(&self) -> bool {
        self.following.load(Ordering::Relaxed)
    }
    pub fn set_following(&self, on: bool) {
        self.following.store(on, Ordering::Relaxed);
    }
    pub fn unit(&self, slot: u32) -> u32 {
        self.ids[usize::from(slot != 0)].load(Ordering::Relaxed)
    }
    pub fn set_unit(&self, slot: u32, id: u32) {
        self.ids[usize::from(slot != 0)].store(id, Ordering::Relaxed);
    }

    /// The physics thread drops the reference immediately. The camera owner
    /// clears its facing point before next reading the camera record.
    pub fn release(&self, slot: u32, drop_reference: impl FnOnce(u32)) {
        let id = self.unit(slot);
        if id != NONE {
            drop_reference(id);
        }
        self.finish_release(slot, id);
    }

    /// A last holder can run a destructor after the world is released.
    /// Leave the slot visible until that destructor has returned.
    pub(crate) fn finish_release(&self, slot: u32, id: u32) {
        if id != NONE {
            self.set_unit(slot, NONE);
        }
        if slot != 0 {
            self.reset_target.store(true, Ordering::Release);
        }
    }

    pub fn take_target_reset(&self) -> bool {
        self.reset_target.swap(false, Ordering::AcqRel)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn release_keeps_the_reference_visible_until_dropped_and_resets_only_the_second_target() {
        let a = crate::World::new();
        let b = crate::World::new();
        let targets = &a.shared.camera;
        targets.set_following(true);
        targets.set_free(true);
        targets.set_unit(0, 12);
        targets.set_unit(1, 12);
        targets.release(0, |id| assert_eq!((id, targets.unit(0)), (12, 12)));
        assert!(!targets.take_target_reset());
        assert_eq!(targets.unit(1), 12);
        targets.release(1, |id| assert_eq!((id, targets.unit(1)), (12, 12)));
        assert!(targets.take_target_reset());
        assert!(!targets.take_target_reset());
        assert_eq!((targets.unit(0), targets.unit(1)), (NONE, NONE));
        assert!(!b.shared.camera.free() && !b.shared.camera.following());
    }
}
