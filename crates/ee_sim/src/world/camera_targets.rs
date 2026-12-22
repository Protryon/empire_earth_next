//! Camera flags used by both rendering and simulation. A slot owns one unit
//! reference. The holder releases it before publishing the empty slot.
use std::sync::atomic::{AtomicBool, AtomicU32, Ordering};

use crate::geom::viewport::GeViewport;
use ee_base::math::types::{Ge3DPoint, GeQuaternion, GeTransformation};

/// `EECameraControl`'s plain members, in the class's order.
#[derive(Clone, Copy, Debug, PartialEq)]
#[allow(non_snake_case)]
pub struct EeAppCameraFields {
    /// the start orientations (slerped to `mQ04C`/`mQ05C`)
    pub mQ014: GeQuaternion,
    pub mQ024: GeQuaternion,
    /// the start points (lerped to `mEndOffset`/`mEndFocus`)
    pub mStartOffset: Ge3DPoint,
    pub mStartFocus: Ge3DPoint,
    /// the target key's orientations
    pub mQ04C: GeQuaternion,
    pub mQ05C: GeQuaternion,
    pub mEndOffset: Ge3DPoint,
    pub mEndFocus: Ge3DPoint,
    pub mView: GeTransformation,
    /// x = -10000: none
    pub mTargetPoint: Ge3DPoint,
    pub mFraction: f32,
    pub mRate: f32,
    /// 0 (near) .. 1 (far), past 1 with the port's farther zoom
    pub mZoom: f32,
    /// the key's hold time
    pub mWait: f32,
    pub mWaited: f32,
    pub mTurnYaw: f32,
    pub mTurnPitch: f32,
    /// 3: the free camera mode
    pub mMode: i32,
    pub mPathIndex: i32,
    pub mChanged: bool,
    pub mIsFollowingUnitB: bool,
    /// a path plays
    pub mLocked: bool,
    pub mB0FF: bool,
}

/// `EECameraKey`'s layout (ee/EECameraKey.h, 0xa4 bytes): the view and offset turns, the offset, the focus, the hold
/// time, the speed (1 / duration) and the jump flag.
#[derive(Clone, Copy, Debug, PartialEq)]
#[allow(non_snake_case)]
pub struct EeAppCameraKey {
    pub mT00: GeTransformation,
    pub mT40: GeTransformation,
    pub mOffset: Ge3DPoint,
    pub mFocus: Ge3DPoint,
    pub mWait: f32,
    pub mRate: f32,
    pub mChanged: bool,
}

impl Default for EeAppCameraKey {
    /// `EECameraKey()`: two identities, two zero points (the hold time untouched there: 0 here)
    fn default() -> Self {
        EeAppCameraKey {
            mT00: GeTransformation::IDENTITY,
            mT40: GeTransformation::IDENTITY,
            mOffset: Ge3DPoint::default(),
            mFocus: Ge3DPoint::default(),
            mWait: 0.0,
            mRate: 0.0,
            mChanged: false,
        }
    }
}

impl Default for EeAppCameraFields {
    /// `EECameraControl()`: no target, mode 0, zoom 0.5, no path (the members its constructor leaves are 0 here)
    fn default() -> Self {
        let q = GeQuaternion { x: 0.0, y: 0.0, z: 0.0, w: 1.0 };
        EeAppCameraFields {
            mQ014: q,
            mQ024: q,
            mStartOffset: Ge3DPoint::default(),
            mStartFocus: Ge3DPoint::default(),
            mQ04C: q,
            mQ05C: q,
            mEndOffset: Ge3DPoint::default(),
            mEndFocus: Ge3DPoint::default(),
            mView: GeTransformation::IDENTITY,
            mTargetPoint: Ge3DPoint::new(-10000.0, 0.0, 0.0),
            mFraction: 0.0,
            mRate: 0.0,
            mZoom: 0.5,
            mWait: 0.0,
            mWaited: 0.0,
            mTurnYaw: 0.0,
            mTurnPitch: 0.0,
            mMode: 0,
            mPathIndex: -1,
            mChanged: false,
            mIsFollowingUnitB: false,
            mLocked: false,
            mB0FF: false,
        }
    }
}

/// The last committed camera values used by HUD and fixture readers.
#[derive(Clone, Copy, Debug)]
pub struct CameraSnapshot {
    pub focus: Ge3DPoint,
    pub end_focus: Ge3DPoint,
    pub zoom: f32,
    pub mode: i32,
}

const NONE: u32 = u32::MAX;

/// The scene copies the game viewport once per frame, then changes the
/// frame's depth range between passes. Keep the game projection separate.
#[derive(Debug, Default)]
pub struct FrameViewport(std::sync::RwLock<GeViewport>);

impl FrameViewport {
    pub fn snapshot(&self) -> GeViewport {
        *self.0.read().unwrap()
    }

    pub fn publish(&self, viewport: GeViewport) {
        *self.0.write().unwrap() = viewport;
    }

    pub fn set_depth_range(&self, near: f32, far: f32) -> GeViewport {
        let mut viewport = self.0.write().unwrap();
        viewport.near_depth = near;
        viewport.far_depth = far;
        *viewport
    }
}

#[derive(Debug)]
pub struct CameraTargets {
    fields: parking_lot::Mutex<EeAppCameraFields>,
    keys: parking_lot::Mutex<Vec<EeAppCameraKey>>,
    snapshot: parking_lot::RwLock<Option<CameraSnapshot>>,
    pub frame: FrameViewport,
    zoom: AtomicU32,
    ids: [AtomicU32; 2],
    free: AtomicBool,
    following: AtomicBool,
    scene_current: AtomicBool,
    lists_current: AtomicBool,
    counts_own_frames: AtomicBool,
    max_zoom: AtomicU32,
    reset_target: AtomicBool,
    projection: std::sync::RwLock<(GeViewport, bool)>,
}

/// The farthest zoom before the settings are applied.
pub const DEFAULT_MAX_ZOOM: f32 = 2.0;

impl Default for CameraTargets {
    fn default() -> Self {
        Self {
            fields: Default::default(),
            keys: Default::default(),
            snapshot: Default::default(),
            frame: Default::default(),
            zoom: AtomicU32::new(0),
            ids: [AtomicU32::new(NONE), AtomicU32::new(NONE)],
            free: AtomicBool::new(false),
            following: AtomicBool::new(false),
            scene_current: AtomicBool::new(false),
            lists_current: AtomicBool::new(false),
            counts_own_frames: AtomicBool::new(false),
            max_zoom: AtomicU32::new(DEFAULT_MAX_ZOOM.to_bits()),
            reset_target: AtomicBool::new(false),
            projection: Default::default(),
        }
    }
}

impl CameraTargets {
    /// Use a short edit or copy the fields before invoking host callbacks.
    pub fn edit_fields<R>(&self, edit: impl FnOnce(&mut EeAppCameraFields) -> R) -> R {
        edit(&mut self.fields.lock())
    }

    pub fn keys(&self) -> parking_lot::MutexGuard<'_, Vec<EeAppCameraKey>> {
        self.keys.lock()
    }

    pub fn publish(&self, snapshot: CameraSnapshot) {
        self.set_zoom(snapshot.zoom);
        *self.snapshot.write() = Some(snapshot);
    }

    pub fn snapshot(&self) -> Option<CameraSnapshot> {
        *self.snapshot.read()
    }

    pub fn set_zoom(&self, value: f32) {
        self.zoom.store(value.to_bits(), Ordering::Relaxed);
    }

    pub fn zoom(&self) -> f32 {
        f32::from_bits(self.zoom.load(Ordering::Relaxed))
    }

    pub fn clipping_and_mode(&self) -> (f32, bool) {
        let (viewport, ortho) = &*self.projection.read().unwrap();
        (viewport.y_clipping_plane, *ortho)
    }

    /// The game viewport and projection mode are changed together. Readers
    /// never retain a lock while accessing models, sound or the world.
    pub fn projection(&self) -> (GeViewport, bool) {
        *self.projection.read().unwrap()
    }

    pub fn set_projection(&self, viewport: GeViewport, orthographic: bool) {
        *self.projection.write().unwrap() = (viewport, orthographic);
    }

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
    fn camera_edits_keys_and_readings_stay_with_the_session() {
        let a = CameraTargets::default();
        let b = CameraTargets::default();
        a.edit_fields(|f| f.mMode = 2);
        a.keys().push(EeAppCameraKey::default());
        a.publish(CameraSnapshot { focus: Default::default(), end_focus: Default::default(), zoom: 1.5, mode: 2 });
        assert_eq!(a.snapshot().unwrap().mode, 2);
        assert_eq!(b.edit_fields(|f| f.mMode), 0);
        assert!(b.keys().is_empty());
        assert!(b.snapshot().is_none());
    }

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
    fn projection_is_local_to_the_camera_and_keeps_the_matching_mode() {
        let a = CameraTargets::default();
        let b = CameraTargets::default();
        let mut view = GeViewport::default();
        view.set_rear_clipping_distance(300.);
        a.set_projection(view, true);
        assert_eq!(a.projection(), (view, true));
        assert_eq!(b.projection(), (GeViewport::default(), false));
        let snapshot = a.projection();
        a.set_projection(GeViewport::default(), false);
        assert_eq!(snapshot, (view, true));
    }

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
