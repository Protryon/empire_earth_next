//! The game camera, shared by the threads that move it, draw with it and let the simulation hear through it.

use std::sync::atomic::{AtomicU32, Ordering};
use std::sync::{Arc, RwLock};

use ee_base::math::types::{Ge3DPoint, GeQuaternion, GeTransformation};
use ee_sim::geom::viewport::GeViewport;
use ee_sim::world::camera_targets::{CameraTargets, CameraView};

/// `EECameraControl`'s plain members, in the class's order.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct EeAppCameraFields {
    /// the start orientations (slerped to `end_view_turn`/`end_offset_turn`)
    pub start_view_turn: GeQuaternion,
    pub start_offset_turn: GeQuaternion,
    /// the start points (lerped to `end_offset`/`end_focus`)
    pub start_offset: Ge3DPoint,
    pub start_focus: Ge3DPoint,
    /// the target key's orientations
    pub end_view_turn: GeQuaternion,
    pub end_offset_turn: GeQuaternion,
    pub end_offset: Ge3DPoint,
    pub end_focus: Ge3DPoint,
    pub view: GeTransformation,
    /// x = -10000: none
    pub target_point: Ge3DPoint,
    pub fraction: f32,
    pub rate: f32,
    /// 0 (near) .. 1 (far), past 1 with the port's farther zoom
    pub zoom: f32,
    /// the key's hold time
    pub wait: f32,
    pub waited: f32,
    pub turn_yaw: f32,
    pub turn_pitch: f32,
    /// 3: the free camera mode
    pub mode: i32,
    pub path_index: i32,
    pub changed: bool,
    pub follows_unit_b: bool,
    /// a path plays
    pub locked: bool,
}

/// `EECameraKey`'s layout (ee/EECameraKey.h, 0xa4 bytes): the view and offset turns, the offset, the focus, the hold
/// time, the speed (1 / duration) and the jump flag.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct EeAppCameraKey {
    pub view_turn: GeTransformation,
    pub offset_turn: GeTransformation,
    pub offset: Ge3DPoint,
    pub focus: Ge3DPoint,
    pub wait: f32,
    pub rate: f32,
    pub changed: bool,
}

impl Default for EeAppCameraKey {
    /// `EECameraKey()`: two identities, two zero points (the hold time untouched there: 0 here)
    fn default() -> Self {
        EeAppCameraKey {
            view_turn: GeTransformation::IDENTITY,
            offset_turn: GeTransformation::IDENTITY,
            offset: Ge3DPoint::default(),
            focus: Ge3DPoint::default(),
            wait: 0.0,
            rate: 0.0,
            changed: false,
        }
    }
}

impl Default for EeAppCameraFields {
    /// `EECameraControl()`: no target, mode 0, zoom 0.5, no path (the members its constructor leaves are 0 here)
    fn default() -> Self {
        let q = GeQuaternion { x: 0.0, y: 0.0, z: 0.0, w: 1.0 };
        EeAppCameraFields {
            start_view_turn: q,
            start_offset_turn: q,
            start_offset: Ge3DPoint::default(),
            start_focus: Ge3DPoint::default(),
            end_view_turn: q,
            end_offset_turn: q,
            end_offset: Ge3DPoint::default(),
            end_focus: Ge3DPoint::default(),
            view: GeTransformation::IDENTITY,
            target_point: Ge3DPoint::new(-10000.0, 0.0, 0.0),
            fraction: 0.0,
            rate: 0.0,
            zoom: 0.5,
            wait: 0.0,
            waited: 0.0,
            turn_yaw: 0.0,
            turn_pitch: 0.0,
            mode: 0,
            path_index: -1,
            changed: false,
            follows_unit_b: false,
            locked: false,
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
    /// Never held over another lock or a callback.
    record: parking_lot::Mutex<CameraRecord>,
    pub frame: FrameViewport,
    projection: Numbered<(GeViewport, bool)>,
    zoom: AtomicU32,
}

#[derive(Debug, Default)]
struct CameraRecord {
    fields: EeAppCameraFields,
    keys: Vec<EeAppCameraKey>,
    /// none before the first is published
    snapshot: Option<CameraSnapshot>,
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
        edit(&mut self.record.lock().fields)
    }

    /// The path's keys, under the same rule.
    pub fn edit_keys<R>(&self, edit: impl FnOnce(&mut Vec<EeAppCameraKey>) -> R) -> R {
        edit(&mut self.record.lock().keys)
    }

    pub fn publish(&self, snapshot: CameraSnapshot) {
        self.set_zoom(snapshot.zoom);
        self.record.lock().snapshot = Some(snapshot);
    }

    pub fn snapshot(&self) -> Option<CameraSnapshot> {
        self.record.lock().snapshot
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

    /// A copy of the game's viewport: the main view's camera, clipping, projections and rectangles.
    pub fn viewport(&self) -> GeViewport {
        self.projection().0
    }

    /// Change the game's viewport. `change` must not read the camera. The viewport as it is then.
    pub fn edit_viewport(&self, change: impl FnOnce(&mut GeViewport)) -> GeViewport {
        self.projection.edit(|(viewport, _)| change(viewport)).0
    }

    /// Whether the view is flat, as in a picture of the whole map.
    pub fn orthographic(&self) -> bool {
        self.projection().1
    }

    pub fn set_orthographic(&self, on: bool) {
        self.projection.edit(|(_, orthographic)| *orthographic = on);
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
        a.edit_fields(|f| f.mode = 2);
        a.edit_keys(|keys| keys.push(EeAppCameraKey::default()));
        a.publish(CameraSnapshot { focus: Default::default(), end_focus: Default::default(), zoom: 1.5, mode: 2 });
        assert_eq!(a.snapshot().unwrap().mode, 2);
        assert_eq!(b.edit_fields(|f| f.mode), 0);
        assert!(b.edit_keys(|keys| keys.is_empty()));
        assert!(b.snapshot().is_none());
    }

    #[test]
    fn projection_is_local_to_the_camera_and_keeps_the_matching_mode() {
        let a = GameCamera::default();
        let b = GameCamera::default();
        let mut view = GeViewport::default();
        view.set_rear_clipping_distance(300.);
        a.edit_viewport(|viewport| *viewport = view);
        a.set_orthographic(true);
        assert_eq!(a.projection(), (view, true));
        assert_eq!(b.projection(), (GeViewport::default(), false));
        let snapshot = a.projection();
        a.edit_viewport(|viewport| *viewport = GeViewport::default());
        a.set_orthographic(false);
        assert_eq!(snapshot, (view, true));
    }

    #[test]
    fn the_simulation_s_copy_follows_every_change() {
        let camera = GameCamera::default();
        let mut copy = CameraView::default();
        camera.refresh(&mut copy);
        assert_eq!(copy.numbers, [0, 0]);
        let game = GeViewport { y_clipping_plane: 70.0, ..Default::default() };
        camera.edit_viewport(|viewport| *viewport = game);
        camera.set_orthographic(true);
        camera.set_zoom(1.5);
        camera.refresh(&mut copy);
        assert_eq!((copy.game, copy.zoom, copy.frame), ((game, true), 1.5, GeViewport::default()));
        camera.frame.publish(game);
        assert_eq!(camera.frame.set_depth_range(0.25, 0.75).y_clipping_plane, 70.0);
        camera.refresh(&mut copy);
        assert_eq!((copy.frame.near_depth, copy.frame.far_depth, copy.numbers), (0.25, 0.75, [2, 2]));
    }
}
