//! The camera events' host over the C++ calls (`camera.rs`; `UI Events/EEScreens.cpp`) and the forms' grab scroll
//! records.

use std::sync::Mutex;

use crate::screens::camera::{CameraGrab, CameraGrabs, CameraHost};
use crate::screens::menus_ffi::Form;

/// The main game form's and the scenario editor's grab scrolls.
static GRABS: Mutex<CameraGrabs> = Mutex::new([CameraGrab { grabbing: false }; 2]);

/// One of the camera events and its result; `None` for another form's.
pub(crate) fn dispatch(host: &mut Form, event: u32) -> Option<i32> {
    crate::screens::camera::dispatch(host, &GRABS, event)
}

/// Process the main view's camera bindings independently of the editor form events.
pub(crate) fn hud_pointer() {
    use ee_base::input::{bindings::EntityHandle, hotkey::HotKeyEvent};
    use ee_base::lle_enums::ISMouseEntity as Axis;
    let mouse = |axis: Axis| EntityHandle::mouse(axis as u32);
    let middle = mouse(Axis::kMouseMiddleButton);
    let grabbing = GRABS.lock().unwrap()[0].grabbing;
    let pointer = super::camera::HudPointer {
        moved: grabbing && (mouse(Axis::kMouseXAxis).value() != 0 || mouse(Axis::kMouseYAxis).value() != 0),
        wheel: mouse(Axis::kMouseZAxis).value() != 0,
        pressed: middle.test(HotKeyEvent::JustPressed),
        released: middle.test(HotKeyEvent::JustUnpressed),
    };
    let mut host = Form::model();
    for event in pointer.events(grabbing) {
        dispatch(&mut host, event);
    }
}

impl CameraHost for Form {
    fn call(&mut self, op: u32, a: u32, b: u32) -> u32 {
        use super::camera::{EE_SCREENS_OP_CAM_GRAB_BEGIN, EE_SCREENS_OP_CAM_GRAB_END};
        // The editor still saves and restores a form move event. The HUD uses GRABS directly.
        if a == 0 && matches!(op, EE_SCREENS_OP_CAM_GRAB_BEGIN | EE_SCREENS_OP_CAM_GRAB_END) {
            return 0;
        }
        self.op(op, a, b, 0, 0)
    }
}

/// A form's grab scroll (0 the main game form's, 1 the scenario editor's) made anew or released with its form: the
/// mouse move event it saved released, not grabbing (`EECreateGrabScroll`, `EEReleaseGrabScroll`).
pub fn ee_screens_camera_grab_reset(form: u32) {
    if form != 0 {
        crate::screens::toolkit::release_grab(form);
    }
    crate::screens::camera::reset_grab(&GRABS, form as usize);
}
