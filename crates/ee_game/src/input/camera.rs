//! Camera input for the game and the editor. Both use the same movement
//! rules and retain separate grabs until the middle mouse button releases.
//! Numeric event IDs are decoded at the form boundary. Camera values and
//! mouse controls retain their native types during the gesture.

use std::sync::Mutex;

/// The grave key's press and release around the free camera's rotation (`EEUIEDisableMouseMove`,
/// `EEUIEEnableMouseMove`).
pub const EE_SCREENS_CAM_DISABLE_MOUSE_MOVE: u32 = 0x0b40;
pub const EE_SCREENS_CAM_ENABLE_MOUSE_MOVE: u32 = 0x0b41;
/// The free camera's revolve (the scenario editor's) and rotate (both forms', the grave key held).
pub const EE_SCREENS_CAM_REVOLVE: u32 = 0x0b42;
pub const EE_SCREENS_CAM_ROTATE: u32 = 0x0b43;
/// The arrow keys (`EEUIEKeyboardScroll(0..3)`: up, down, left, right).
pub const EE_SCREENS_CAM_SCROLL_UP: u32 = 0x0b44;
pub const EE_SCREENS_CAM_SCROLL_DOWN: u32 = 0x0b45;
pub const EE_SCREENS_CAM_SCROLL_LEFT: u32 = 0x0b46;
pub const EE_SCREENS_CAM_SCROLL_RIGHT: u32 = 0x0b47;
/// The bracket keys (`EEUIEHotKeyZoom(0)` in, `(1)` out).
pub const EE_SCREENS_CAM_ZOOM_IN: u32 = 0x0b48;
pub const EE_SCREENS_CAM_ZOOM_OUT: u32 = 0x0b49;
/// The mouse wheel.
pub const EE_SCREENS_CAM_WHEEL_ZOOM: u32 = 0x0b4a;
/// The middle button's grab scroll of the main game form and of the scenario editor's form (`EECreateGrabScroll`).
pub const EE_SCREENS_CAM_GRAB_MAIN: u32 = 0x0b4b;
pub const EE_SCREENS_CAM_GRAB_EDITOR: u32 = 0x0b4c;

pub fn is_camera_event(event: u32) -> bool {
    (EE_SCREENS_CAM_DISABLE_MOUSE_MOVE..=EE_SCREENS_CAM_GRAB_EDITOR).contains(&event)
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Axis {
    X,
    Y,
    Middle,
    Wheel,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum ZoomSource {
    Keys,
    Wheel,
}

/// The camera's modes: 2 free, 3 the zoom's own (the zoom events return it to 0 outside a cinematic).
const MODE_FREE: u32 = 2;
const MODE_ZOOM: u32 = 3;
const HALF_DEGREE: f32 = 0.008726646;
const KEYBOARD_SCROLL_FACTOR: f32 = 0.05;
const GRAB_SCROLL_FACTOR: f32 = 0.07;
const ZOOM_STEP_MINIMUM: f32 = 0.0035;
const ZOOM_STEP_SCALE: f32 = 0.006_499_999_7;
const HALF_PI: f32 = 1.570_796_4;
const WHEEL_ZOOM_STEP: f32 = 0.05;

/// A form's grab scroll: whether its middle button is held (the original's `EEUIEGrabScroll::mIsGrabbing`).
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct CameraGrab {
    pub grabbing: bool,
}

#[derive(Clone, Copy)]
pub(crate) enum View {
    Game,
    Editor,
}

impl View {
    fn grab(self) -> u32 {
        match self {
            Self::Game => EE_SCREENS_CAM_GRAB_MAIN,
            Self::Editor => EE_SCREENS_CAM_GRAB_EDITOR,
        }
    }
}

/// Deliver motion during a grab, then wheel
/// movement, then middle-button transitions in the same order as the form did.
#[derive(Clone, Copy, Default)]
pub(crate) struct CameraPointer {
    pub moved: bool,
    pub wheel: bool,
    pub pressed: bool,
    pub released: bool,
}

impl CameraPointer {
    pub(crate) fn events(self, view: View, grabbing: bool) -> impl Iterator<Item = u32> {
        [
            (grabbing && self.moved).then_some(view.grab()),
            self.wheel.then_some(EE_SCREENS_CAM_WHEEL_ZOOM),
            self.pressed.then_some(view.grab()),
            self.released.then_some(view.grab()),
        ]
        .into_iter()
        .flatten()
    }
}

/// The two forms' grab scrolls (0 the main game form's, 1 the scenario editor's).
pub type CameraGrabs = [CameraGrab; 2];

/// The camera's, the mouse's and the settings' calls of the camera events.
pub trait CameraHost {
    fn revolve(&mut self, yaw: f32, pitch: f32, sim_world: &ee_sim::World);
    fn rotate(&mut self, yaw: f32, pitch: f32, sim_world: &ee_sim::World);
    fn scroll(&mut self, dx: f32, dy: f32, sim_world: &mut ee_sim::World);
    fn set_zoom(&mut self, zoom: f32, sim_world: &mut ee_sim::World);
    fn reset_zoom(&mut self, sim_world: &mut ee_sim::World);
    fn set_changed(&mut self);

    fn freeze(&mut self, frozen: bool);
    fn present(&self, axis: Axis) -> bool;
    fn value(&self, axis: Axis) -> i32;
    fn wheel_delta(&self) -> i32;
    fn free(&self) -> bool;
    fn zoom(&self) -> f32;
    fn grab_speed(&self) -> f32;
    fn zoom_enabled(&self, source: ZoomSource) -> bool;
    fn cinematic(&self, world: &ee_sim::World) -> bool;
    fn max_zoom(&self) -> f32;
    fn cosine(&self, angle: f32) -> f32 {
        ee_base::math::um::um_cos(angle)
    }
    fn mode(&self, world: &ee_sim::World) -> u32;
    fn reset_mode(&mut self, world: &mut ee_sim::World);
    #[cfg(test)]
    fn record_grab(&mut self, form: usize, grabbing: bool);
}

/// `<windows.h>`'s `max` and `min` (the original's: `a > b ? a : b`, `a < b ? a : b`).
fn max(a: f32, b: f32) -> f32 {
    if a > b {
        a
    } else {
        b
    }
}
fn min(a: f32, b: f32) -> f32 {
    if a < b {
        a
    } else {
        b
    }
}

/// Mode 3 outside a cinematic: the camera back to mode 0 at the default zoom (the zoom events' first step).
fn leave_zoom_mode<H: CameraHost + ?Sized>(h: &mut H, sim_world: &mut ee_sim::World) -> bool {
    if !h.cinematic(sim_world) && h.mode(sim_world) == MODE_ZOOM {
        h.reset_mode(sim_world);
        h.reset_zoom(sim_world);
        h.set_changed();
        return true;
    }
    false
}

/// `EEUIERevolveCamera` / `EEUIERotateCamera`: the free camera turned by the mouse's motion, half a degree a unit
/// (the revolve inverted; the rotate inverted at zoom 0).
fn turn<H: CameraHost + ?Sized>(h: &mut H, revolve: bool, sim_world: &mut ee_sim::World) {
    let x = h.value(Axis::X);
    let y = h.value(Axis::Y);
    let (mut ax, mut ay) = if revolve {
        // (the original negates the integer, then converts it)
        (x.wrapping_neg() as f32 * HALF_DEGREE, y.wrapping_neg() as f32 * HALF_DEGREE)
    } else {
        (x as f32 * HALF_DEGREE, y as f32 * HALF_DEGREE)
    };
    if !revolve && h.zoom() == 0.0 {
        ax = -ax;
        ay = -ay;
    }
    if h.mode(sim_world) == MODE_FREE && h.free() {
        if revolve {
            h.revolve(ax, ay, sim_world);
        } else {
            h.rotate(ax, ay, sim_world);
        }
    }
}

/// `EEUIEKeyboardScroll`: one step up, down, left or right, scaled by the zoom and the grab scroll speed.
fn keyboard_scroll<H: CameraHost + ?Sized>(h: &mut H, direction: u32, sim_world: &mut ee_sim::World) {
    let speed = h.grab_speed();
    let zoom = h.zoom();
    let (mut dx, mut dy) = (0.0f32, 0.0f32);
    match direction {
        0 => dy = (speed + 0.5) * (zoom + 0.5) * KEYBOARD_SCROLL_FACTOR,
        1 => dy = -((zoom + 0.5) * ((speed + 0.5) * KEYBOARD_SCROLL_FACTOR)),
        2 => dx = -((zoom + 0.5) * ((speed + 0.5) * KEYBOARD_SCROLL_FACTOR)),
        _ => dx = (speed + 0.5) * (zoom + 0.5) * KEYBOARD_SCROLL_FACTOR,
    }
    h.scroll(dx, dy, sim_world);
}

/// `EEUIEHotKeyZoom`: one step in or out (the step grows with the zoom), clamped to 0..the farthest zoom; in mode 3
/// outside a cinematic the camera's mode left instead; nothing with the zoom off.
fn hot_key_zoom<H: CameraHost + ?Sized>(h: &mut H, out: bool, sim_world: &mut ee_sim::World) {
    let mut zoom = h.zoom();
    let angle = zoom * HALF_PI;
    let cos = h.cosine(HALF_PI - angle);
    let mut step = min(max(cos, 0.0), 1.0);
    if !h.zoom_enabled(ZoomSource::Keys) || leave_zoom_mode(h, sim_world) {
        return;
    }
    step = step * ZOOM_STEP_SCALE + ZOOM_STEP_MINIMUM;
    zoom = if out { zoom + step } else { zoom - step };
    zoom = min(max(zoom, 0.0), h.max_zoom());
    h.set_zoom(zoom, sim_world);
}

/// `EEUIEWheelZoom`: the wheel's motion zooms (clamped to 0..the farthest zoom); in mode 3 outside a cinematic the
/// camera's mode left instead; nothing with the zoom off or no wheel.
fn wheel_zoom<H: CameraHost + ?Sized>(h: &mut H, sim_world: &mut ee_sim::World) {
    let mut zoom = h.zoom();
    if !h.zoom_enabled(ZoomSource::Wheel) || !h.present(Axis::Wheel) || leave_zoom_mode(h, sim_world) {
        return;
    }
    zoom -= h.wheel_delta() as f32 * WHEEL_ZOOM_STEP;
    let farthest = h.max_zoom();
    if zoom < 0.0 {
        zoom = 0.0;
    } else if zoom > farthest {
        zoom = farthest;
    }
    h.set_zoom(zoom, sim_world);
}

/// `EEUIEGrabScroll`: while the middle button is held the camera scrolls by the mouse's motion (scaled by the zoom
/// and the grab speed), the grab taking the form's mouse move events with the cursor frozen; the release gives them
/// back. Its form's record is locked only around its own reads and writes.
fn grab_scroll<H: CameraHost + ?Sized>(
    h: &mut H,
    grabs: &Mutex<CameraGrabs>,
    form: usize,
    sim_world: &mut ee_sim::World,
) {
    if !h.present(Axis::Middle) {
        return;
    }
    let grabbing = grabs.lock().unwrap()[form].grabbing;
    if grabbing {
        let x = h.value(Axis::X);
        let speed = h.grab_speed();
        let zoom = h.zoom();
        let dx = x as f32 * (zoom + 0.5) * (speed + 0.5) * GRAB_SCROLL_FACTOR;
        let y = h.value(Axis::Y);
        let dy = -(y as f32 * (speed + 0.5) * (zoom + 0.5) * GRAB_SCROLL_FACTOR);
        if dx != 0.0 || dy != 0.0 {
            h.scroll(dx, dy, sim_world);
        }
        if h.value(Axis::Middle) == 0 {
            grabs.lock().unwrap()[form].grabbing = false;
            #[cfg(test)]
            h.record_grab(form, false);
            h.freeze(false);
        }
    } else if h.value(Axis::Middle) == 1 {
        grabs.lock().unwrap()[form].grabbing = true;
        #[cfg(test)]
        h.record_grab(form, true);
        h.freeze(true);
    }
}

/// One of the camera events; `None` for another form's, else its `ProcessEvent` result (always 0).
pub fn dispatch<H: CameraHost + ?Sized>(
    h: &mut H,
    grabs: &Mutex<CameraGrabs>,
    event: u32,
    sim_world: &mut ee_sim::World,
) -> Option<i32> {
    match event {
        EE_SCREENS_CAM_DISABLE_MOUSE_MOVE | EE_SCREENS_CAM_ENABLE_MOUSE_MOVE => {
            if h.mode(sim_world) == MODE_FREE {
                h.freeze(event == EE_SCREENS_CAM_DISABLE_MOUSE_MOVE);
            }
        }
        EE_SCREENS_CAM_REVOLVE => turn(h, true, sim_world),
        EE_SCREENS_CAM_ROTATE => turn(h, false, sim_world),
        EE_SCREENS_CAM_SCROLL_UP..=EE_SCREENS_CAM_SCROLL_RIGHT => {
            keyboard_scroll(h, event - EE_SCREENS_CAM_SCROLL_UP, sim_world)
        }
        EE_SCREENS_CAM_ZOOM_IN | EE_SCREENS_CAM_ZOOM_OUT => {
            hot_key_zoom(h, event == EE_SCREENS_CAM_ZOOM_OUT, sim_world)
        }
        EE_SCREENS_CAM_WHEEL_ZOOM => wheel_zoom(h, sim_world),
        EE_SCREENS_CAM_GRAB_MAIN | EE_SCREENS_CAM_GRAB_EDITOR => {
            grab_scroll(h, grabs, (event - EE_SCREENS_CAM_GRAB_MAIN) as usize, sim_world)
        }
        _ => return None,
    }
    Some(0)
}

/// A form's grab made anew or released with its form: not grabbing.
pub fn reset_grab(grabs: &Mutex<CameraGrabs>, form: usize) {
    if let Some(grab) = grabs.lock().unwrap().get_mut(form) {
        *grab = CameraGrab::default();
    }
}

#[cfg(test)]
mod golden;

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn events() {
        assert!(is_camera_event(EE_SCREENS_CAM_DISABLE_MOUSE_MOVE) && is_camera_event(EE_SCREENS_CAM_GRAB_EDITOR));
        assert!(!is_camera_event(0x0b3f) && !is_camera_event(0x0b4d));
    }

    #[test]
    fn the_macros_keep_their_first_argument_on_a_tie_and_drop_a_nan() {
        assert_eq!(max(f32::NAN, 0.0), 0.0);
        assert_eq!(min(f32::NAN, 1.0), 1.0);
        assert_eq!(max(-0.0, 0.0).to_bits(), 0.0f32.to_bits());
    }

    #[test]
    fn hud_motion_respects_capture_and_preserves_wheel_and_release_order() {
        let moving = || CameraPointer { moved: true, ..Default::default() };
        assert_eq!(moving().events(View::Game, false).next(), None);
        let down = CameraPointer { pressed: true, ..moving() };
        assert_eq!(down.events(View::Game, false).collect::<Vec<_>>(), [EE_SCREENS_CAM_GRAB_MAIN]);
        assert_eq!(down.events(View::Editor, false).collect::<Vec<_>>(), [EE_SCREENS_CAM_GRAB_EDITOR]);
        assert_eq!(moving().events(View::Editor, true).collect::<Vec<_>>(), [EE_SCREENS_CAM_GRAB_EDITOR]);
        assert_eq!(
            CameraPointer { released: true, ..Default::default() }.events(View::Editor, true).collect::<Vec<_>>(),
            [EE_SCREENS_CAM_GRAB_EDITOR]
        );
        let release = CameraPointer { wheel: true, released: true, ..moving() };
        assert_eq!(
            release.events(View::Game, true).collect::<Vec<_>>(),
            [EE_SCREENS_CAM_GRAB_MAIN, EE_SCREENS_CAM_WHEEL_ZOOM, EE_SCREENS_CAM_GRAB_MAIN]
        );
    }

    #[test]
    fn a_reset_grab_is_not_grabbing() {
        let grabs = Mutex::new([CameraGrab { grabbing: true }; 2]);
        reset_grab(&grabs, 1);
        assert!(grabs.lock().unwrap()[0].grabbing && !grabs.lock().unwrap()[1].grabbing);
        reset_grab(&grabs, 7);
    }
}
