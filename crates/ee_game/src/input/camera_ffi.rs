//! Live camera input. Resolve a device at the time of each read so a
//! gesture cannot retain a stale binding after a device change.

use std::cell::RefCell;

use crate::input::camera::{Axis, View, ZoomSource};
use crate::input::camera::{CameraGrab, CameraGrabs, CameraHost};
use crate::ui_host::game_cpp::{Cpp, Ffi};
use ee_base::input::entity::Entity;
use ee_base::lle_enums::MouseEntity;

fn mouse(axis: Axis) -> Option<Entity> {
    let device = match axis {
        Axis::X => MouseEntity::XAxis,
        Axis::Y => MouseEntity::YAxis,
        Axis::Middle => MouseEntity::MiddleButton,
        Axis::Wheel => MouseEntity::ZAxis,
    };
    Entity::mouse(device as u32)
}

thread_local! {
    /// The main game form's and the scenario editor's grab scrolls.
    static GRABS: RefCell<CameraGrabs> = const { RefCell::new([CameraGrab { grabbing: false }; 2]) };
}

/// One of the camera events and its result; `None` for another form's.
pub(crate) fn dispatch(event: u32, sim_world: &mut ee_sim::World) -> Option<i32> {
    if !crate::input::camera::is_camera_event(event) {
        return None;
    }
    let Some(owner) = crate::ui_runtime::ui_objects::manager() else { return Some(0) };
    let camera =
        crate::gamecpp::camera_io::CameraIoHost::new(sim_world.shared.clone(), owner.owner, &owner.owner.camera);
    GRABS.with(|grabs| {
        crate::input::camera::dispatch(&mut Input { targets: &owner.owner.camera, camera }, grabs, event, sim_world)
    })
}

/// Route wheel and middle-button input for the active world view.
pub(crate) fn pointer(view: View, sim_world: &mut ee_sim::World) {
    use ee_base::input::hotkey::HotKeyEvent;
    let value = |axis| mouse(axis).map_or(0, Entity::value);
    let middle = |event| mouse(Axis::Middle).is_some_and(|e| e.test(event));
    let grabbing = GRABS.with_borrow(|grabs| grabs[view as usize].grabbing);
    let pointer = crate::input::camera::CameraPointer {
        moved: grabbing && (value(Axis::X) != 0 || value(Axis::Y) != 0),
        wheel: value(Axis::Wheel) != 0,
        pressed: middle(HotKeyEvent::JustPressed),
        released: middle(HotKeyEvent::JustUnpressed),
    };
    for event in pointer.events(view, grabbing) {
        dispatch(event, sim_world);
    }
}

/// Retain one manager's camera across a gesture, including any reentrant form calls.
struct Input<'a> {
    targets: &'a ee_render::camera::GameCamera,
    camera: crate::gamecpp::camera_io::CameraIoHost<'a>,
}

impl CameraHost for Input<'_> {
    fn revolve(&mut self, yaw: f32, pitch: f32, sim_world: &ee_sim::World) {
        self.camera.revolve(yaw, pitch, sim_world);
    }
    fn rotate(&mut self, yaw: f32, pitch: f32, sim_world: &ee_sim::World) {
        self.camera.rotate(yaw, pitch, sim_world);
    }
    fn scroll(&mut self, dx: f32, dy: f32, sim_world: &mut ee_sim::World) {
        self.camera.scroll(dx, dy, sim_world);
    }
    fn set_zoom(&mut self, zoom: f32, sim_world: &mut ee_sim::World) {
        self.camera.set_zoom(zoom, sim_world);
    }
    fn reset_zoom(&mut self, sim_world: &mut ee_sim::World) {
        self.camera.set_zoom(1., sim_world);
    }
    fn set_changed(&mut self) {
        self.camera.set_changed();
    }

    fn freeze(&mut self, frozen: bool) {
        Ffi.sc_cam_freeze(frozen);
    }
    fn present(&self, axis: Axis) -> bool {
        mouse(axis).is_some()
    }
    fn value(&self, axis: Axis) -> i32 {
        mouse(axis).map_or(0, Entity::value)
    }
    fn wheel_delta(&self) -> i32 {
        mouse(Axis::Wheel).map_or(0, Entity::normalized_value)
    }
    fn free(&self) -> bool {
        self.targets.free()
    }
    fn zoom(&self) -> f32 {
        self.targets.zoom()
    }
    fn grab_speed(&self) -> f32 {
        Ffi.gv_grab_scroll_speed()
    }
    fn max_zoom(&self) -> f32 {
        self.targets.max_zoom()
    }
    fn zoom_enabled(&self, source: ZoomSource) -> bool {
        match source {
            ZoomSource::Wheel => Ffi.gv_zoom_enabled(),
            ZoomSource::Keys => Ffi.gv_settings_zoom(),
        }
    }
    fn cinematic(&self, world: &ee_sim::World) -> bool {
        ee_sim::world::WorldView::from_world(world).is_some_and(|view| view.fields().get().mInCinematic)
    }
    fn mode(&self, _: &ee_sim::World) -> u32 {
        self.targets.snapshot().map_or(0, |s| s.mode) as u32
    }
    fn reset_mode(&mut self, world: &mut ee_sim::World) {
        self.camera.set_mode(0, world);
    }
}

/// Clear any previous grab when the game or editor starts or closes.
pub(crate) fn reset_grab(view: View) {
    GRABS.with(|grabs| crate::input::camera::reset_grab(grabs, view as usize));
}
