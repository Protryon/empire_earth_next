//! What the simulation and the game share of the camera. A slot owns one unit reference. The holder releases it
//! before publishing the empty slot.
use std::sync::atomic::{AtomicBool, AtomicU32, Ordering};

use crate::geom::viewport::GeViewport;
use crate::ids::SavedUnitId;

/// The number of an empty slot: no unit has it.
const NONE: u32 = u32::MAX;

/// The two units that the camera can hold on to.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum CameraSlot {
    /// The unit it stays over.
    Focus,
    /// The unit it looks at.
    Facing,
}

impl CameraSlot {
    pub const ALL: [Self; 2] = [Self::Focus, Self::Facing];
}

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
    scene_current: AtomicBool,
    lists_current: AtomicBool,
    counts_own_frames: AtomicBool,
    max_zoom: AtomicU32,
    reset_target: AtomicBool,
}

/// The farthest zoom before the settings are applied.
pub const DEFAULT_MAX_ZOOM: f32 = 2.0;

impl Default for CameraTargets {
    fn default() -> Self {
        Self {
            ids: [AtomicU32::new(NONE), AtomicU32::new(NONE)],
            free: AtomicBool::new(false),
            following: AtomicBool::new(false),
            scene_current: AtomicBool::new(false),
            lists_current: AtomicBool::new(false),
            counts_own_frames: AtomicBool::new(false),
            max_zoom: AtomicU32::new(DEFAULT_MAX_ZOOM.to_bits()),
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

    /// Whether the graphics thread has applied the clocks, the camera and the lights for the frame it is preparing.
    /// Several passes ask for them and only the first does the work. A new frame, a changed view and the editor's
    /// edits clear the mark.
    pub fn scene_current(&self) -> bool {
        self.scene_current.load(Ordering::Relaxed)
    }
    pub fn set_scene_current(&self, on: bool) {
        self.scene_current.store(on, Ordering::Relaxed);
    }

    /// The same mark for the frame's render lists.
    pub fn lists_current(&self) -> bool {
        self.lists_current.load(Ordering::Relaxed)
    }
    pub fn set_lists_current(&self, on: bool) {
        self.lists_current.store(on, Ordering::Relaxed);
    }

    /// Whether frames are numbered by counting them instead of following the physics ticks: in the editor, once the
    /// game's end begins, and while a screenshot is assembled.
    pub fn counts_own_frames(&self) -> bool {
        self.counts_own_frames.load(Ordering::Relaxed)
    }
    pub fn set_counts_own_frames(&self, on: bool) {
        self.counts_own_frames.store(on, Ordering::Relaxed);
    }

    /// The farthest zoom the player may reach (the setting `camera: maximum_zoom_out`). The original stopped at 1.0.
    /// Past it the distance keeps growing and the pitch stays.
    pub fn max_zoom(&self) -> f32 {
        f32::from_bits(self.max_zoom.load(Ordering::Relaxed))
    }
    pub fn set_max_zoom(&self, zoom: f32) {
        self.max_zoom.store(zoom.to_bits(), Ordering::Relaxed);
    }

    pub fn unit(&self, slot: CameraSlot) -> Option<SavedUnitId> {
        SavedUnitId::from_record(self.ids[slot as usize].load(Ordering::Relaxed) as i32)
    }
    pub fn set_unit(&self, slot: CameraSlot, id: Option<SavedUnitId>) {
        self.ids[slot as usize].store(id.map_or(NONE, SavedUnitId::raw), Ordering::Relaxed);
    }

    /// The physics thread drops the reference immediately. The camera owner
    /// clears its facing point before next reading the camera record.
    pub fn release(&self, slot: CameraSlot, drop_reference: impl FnOnce(SavedUnitId)) {
        let id = self.unit(slot);
        if let Some(id) = id {
            drop_reference(id);
        }
        self.finish_release(slot, id);
    }

    /// A last holder can run a destructor after the world is released.
    /// Leave the slot visible until that destructor has returned.
    pub(crate) fn finish_release(&self, slot: CameraSlot, id: Option<SavedUnitId>) {
        if id.is_some() {
            self.set_unit(slot, None);
        }
        if slot == CameraSlot::Facing {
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
    fn frame_marks_are_separate_and_stay_with_the_session() {
        let marks = |c: &CameraTargets| (c.scene_current(), c.lists_current(), c.counts_own_frames(), c.following());
        let a = CameraTargets::default();
        let b = CameraTargets::default();
        assert_eq!(marks(&a), (false, false, false, false));
        a.set_scene_current(true);
        assert_eq!(marks(&a), (true, false, false, false));
        a.set_lists_current(true);
        a.set_scene_current(false);
        assert_eq!(marks(&a), (false, true, false, false));
        a.set_counts_own_frames(true);
        a.set_lists_current(false);
        assert_eq!(marks(&a), (false, false, true, false));
        assert_eq!(marks(&b), (false, false, false, false));
        a.set_max_zoom(1.5);
        assert_eq!((a.max_zoom(), b.max_zoom()), (1.5, DEFAULT_MAX_ZOOM));
    }

    #[test]
    fn release_keeps_the_reference_visible_until_dropped_and_resets_only_the_second_target() {
        let a = crate::World::new();
        let b = crate::World::new();
        let targets = &a.shared.camera;
        targets.set_following(true);
        targets.set_free(true);
        let (focus, facing) = (CameraSlot::Focus, CameraSlot::Facing);
        let twelve = SavedUnitId::new(12);
        targets.set_unit(focus, Some(twelve));
        targets.set_unit(facing, Some(twelve));
        targets.release(focus, |id| assert_eq!((id, targets.unit(focus)), (twelve, Some(twelve))));
        assert!(!targets.take_target_reset());
        assert_eq!(targets.unit(facing), Some(twelve));
        targets.release(facing, |id| assert_eq!((id, targets.unit(facing)), (twelve, Some(twelve))));
        assert!(targets.take_target_reset());
        assert!(!targets.take_target_reset());
        assert_eq!((targets.unit(focus), targets.unit(facing)), (None, None));
        assert!(!b.shared.camera.free() && !b.shared.camera.following());
    }
}
