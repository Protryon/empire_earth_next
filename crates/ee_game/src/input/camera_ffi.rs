//! The camera events' host over the C++ calls (`camera.rs`; `UI Events/EEScreens.cpp`) and the forms' grab scroll
//! records.

use std::sync::Mutex;

use crate::input::camera::{CameraGrab, CameraGrabs, CameraHost};
use crate::menu::menus_ffi::Form;

/// The main game form's and the scenario editor's grab scrolls.
static GRABS: Mutex<CameraGrabs> = Mutex::new([CameraGrab { grabbing: false }; 2]);

/// One of the camera events and its result; `None` for another form's.
pub(crate) fn dispatch(host: &mut Form, event: u32, sim_world: &mut ee_sim::World) -> Option<i32> {
    if !crate::input::camera::is_camera_event(event) {
        return None;
    }
    let Some(owner) = crate::ui_runtime::ui_objects::manager() else { return Some(0) };
    let camera =
        crate::gamecpp::camera_io::CameraIoHost::new(sim_world.shared.clone(), owner.owner, &owner.session.camera);
    crate::input::camera::dispatch(&mut Input { form: host, camera }, &GRABS, event, sim_world)
}

/// Route wheel and middle-button input for the active world view.
pub(crate) fn pointer(view: crate::input::camera::View, sim_world: &mut ee_sim::World) {
    use ee_base::input::{entity::Entity, hotkey::HotKeyEvent};
    use ee_base::lle_enums::MouseEntity as Axis;
    let value = |axis: Axis| Entity::mouse(axis as u32).map_or(0, Entity::value);
    let middle = |event| Entity::mouse(Axis::MiddleButton as u32).is_some_and(|e| e.test(event));
    let grabbing = GRABS.lock().unwrap()[view as usize].grabbing;
    let pointer = crate::input::camera::CameraPointer {
        moved: grabbing && (value(Axis::XAxis) != 0 || value(Axis::YAxis) != 0),
        wheel: value(Axis::ZAxis) != 0,
        pressed: middle(HotKeyEvent::JustPressed),
        released: middle(HotKeyEvent::JustUnpressed),
    };
    let mut host = Form::model();
    for event in pointer.events(view, grabbing) {
        dispatch(&mut host, event, sim_world);
    }
}

/// Retain one manager's camera across a gesture, including any reentrant form calls.
struct Input<'a> {
    form: &'a mut Form,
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

    fn call(&mut self, op: u32, a: u32, b: u32, sim_world: &mut ee_sim::World) -> u32 {
        self.form.op(op, a, b, 0, 0, sim_world)
    }
}

/// Clear any previous grab when the game or editor starts or closes.
pub fn ee_screens_camera_grab_reset(form: u32) {
    crate::input::camera::reset_grab(&GRABS, form as usize);
}
