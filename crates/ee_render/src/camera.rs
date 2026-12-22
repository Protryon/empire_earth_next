//! The game camera, shared by the threads that move it, draw with it and let the simulation hear through it.

use std::sync::atomic::{AtomicU32, Ordering};
use std::sync::{Arc, RwLock};

use ee_base::math::types::{Ge3DPoint, GeQuaternion, GeTransformation};
use ee_sim::geom::viewport::GeViewport;
use ee_sim::world::camera_targets::{CameraTargets, CameraView};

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

/// A value with the number of its last change, so a reader can keep a copy and refresh it only when it changed.
#[derive(Debug, Default)]
struct Numbered<T> {
    value: RwLock<T>,
    number: AtomicU32,
}

impl<T: Copy> Numbered<T> {
    fn get(&self) -> T {
        *self.value.read().unwrap()
    }

    fn edit(&self, change: impl FnOnce(&mut T)) -> T {
        let mut value = self.value.write().unwrap();
        change(&mut value);
        self.number.fetch_add(1, Ordering::Release);
        *value
    }

    fn refresh(&self, copy: &mut T, seen: &mut u32) {
        if self.number.load(Ordering::Acquire) != *seen {
            let value = self.value.read().unwrap();
            *copy = *value;
            // Nothing changes while the value is read.
            *seen = self.number.load(Ordering::Acquire);
        }
    }
}

/// The scene copies the game viewport once per frame, then changes the
/// frame's depth range between passes. Keep the game projection separate.
#[derive(Debug, Default)]
pub struct FrameViewport(Numbered<GeViewport>);

impl FrameViewport {
    pub fn snapshot(&self) -> GeViewport {
        self.0.get()
    }

    pub fn publish(&self, viewport: GeViewport) {
        self.0.edit(|current| *current = viewport);
    }

    pub fn set_depth_range(&self, near: f32, far: f32) -> GeViewport {
        self.0.edit(|viewport| {
            viewport.near_depth = near;
            viewport.far_depth = far;
        })
    }
}

/// The camera's record, its path and what it shows. The simulation shares only the followed units and the modes
/// ([`CameraTargets`]) and gets a copy of the rest ([`CameraView`]) when an update of the World begins.
#[derive(Debug, Default)]
pub struct GameCamera {
    pub targets: Arc<CameraTargets>,
    fields: parking_lot::Mutex<EeAppCameraFields>,
    keys: parking_lot::Mutex<Vec<EeAppCameraKey>>,
    snapshot: parking_lot::RwLock<Option<CameraSnapshot>>,
    pub frame: FrameViewport,
    projection: Numbered<(GeViewport, bool)>,
    zoom: AtomicU32,
}

impl std::ops::Deref for GameCamera {
    type Target = CameraTargets;
    fn deref(&self) -> &CameraTargets {
        &self.targets
    }
}

impl GameCamera {
    pub fn new(targets: Arc<CameraTargets>) -> Self {
        Self { targets, ..Default::default() }
    }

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

    /// The game viewport and projection mode are changed together.
    pub fn projection(&self) -> (GeViewport, bool) {
        self.projection.get()
    }

    pub fn set_projection(&self, viewport: GeViewport, orthographic: bool) {
        self.projection.edit(|current| *current = (viewport, orthographic));
    }

    /// Bring the simulation's copy up to date.
    pub fn refresh(&self, view: &mut CameraView) {
        let [frame, game] = &mut view.numbers;
        self.frame.0.refresh(&mut view.frame, frame);
        self.projection.refresh(&mut view.game, game);
        view.zoom = self.zoom();
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn camera_edits_keys_and_readings_stay_with_the_session() {
        let a = GameCamera::default();
        let b = GameCamera::default();
        a.edit_fields(|f| f.mMode = 2);
        a.keys().push(EeAppCameraKey::default());
        a.publish(CameraSnapshot { focus: Default::default(), end_focus: Default::default(), zoom: 1.5, mode: 2 });
        assert_eq!(a.snapshot().unwrap().mode, 2);
        assert_eq!(b.edit_fields(|f| f.mMode), 0);
        assert!(b.keys().is_empty());
        assert!(b.snapshot().is_none());
    }

    #[test]
    fn projection_is_local_to_the_camera_and_keeps_the_matching_mode() {
        let a = GameCamera::default();
        let b = GameCamera::default();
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
    fn the_simulation_s_copy_follows_every_change() {
        let camera = GameCamera::default();
        let mut copy = CameraView::default();
        camera.refresh(&mut copy);
        assert_eq!(copy.numbers, [0, 0]);
        let game = GeViewport { y_clipping_plane: 70.0, ..Default::default() };
        camera.set_projection(game, true);
        camera.set_zoom(1.5);
        camera.refresh(&mut copy);
        assert_eq!((copy.game, copy.zoom, copy.frame), ((game, true), 1.5, GeViewport::default()));
        camera.frame.publish(game);
        assert_eq!(camera.frame.set_depth_range(0.25, 0.75).y_clipping_plane, 70.0);
        camera.refresh(&mut copy);
        assert_eq!((copy.frame.near_depth, copy.frame.far_depth, copy.numbers), (0.25, 0.75, [2, 1]));
    }
}
