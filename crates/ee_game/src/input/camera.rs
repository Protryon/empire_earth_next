//! Camera input for the game and the editor. Both use the same movement
//! rules and retain separate grabs until the middle mouse button releases.
//! Camera values and mouse controls retain their native types during the gesture.

use std::cell::RefCell;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum ScrollDirection {
    Up,
    Down,
    Left,
    Right,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum CameraEvent {
    /// The grave key's press and release around the free camera's rotation: the cursor held still.
    Freeze(bool),
    /// The free camera's turn around its target (the scenario editor's).
    Revolve,
    /// The free camera's turn, the grave key held.
    Rotate,
    /// The arrow keys.
    Scroll(ScrollDirection),
    /// The bracket keys.
    Zoom { out: bool },
    /// The mouse wheel.
    Wheel,
    /// The middle button's grab scroll of a form's view.
    Grab(View),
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

/// The camera's modes, as far as the input events tell them apart.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum CameraMode {
    /// The game's own views: the zoom gives the pitch.
    Zoomed,
    /// Turned by hand (the renderer's mode 2).
    Turned,
    /// The renderer's free camera (its mode 3). Outside a cinematic a zoom event returns it to the first mode.
    Free,
}

impl CameraMode {
    pub fn from_number(mode: i32) -> Self {
        match mode {
            2 => Self::Turned,
            ee_render::view::camera_math::MODE_FREE => Self::Free,
            _ => Self::Zoomed,
        }
    }
}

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

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum View {
    Game,
    Editor,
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
    pub(crate) fn events(self, view: View, grabbing: bool) -> impl Iterator<Item = CameraEvent> {
        [
            (grabbing && self.moved).then_some(CameraEvent::Grab(view)),
            self.wheel.then_some(CameraEvent::Wheel),
            self.pressed.then_some(CameraEvent::Grab(view)),
            self.released.then_some(CameraEvent::Grab(view)),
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
    fn mode(&self, world: &ee_sim::World) -> CameraMode;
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

/// The free camera outside a cinematic: the camera back to mode 0 at the default zoom (the zoom events' first step).
fn leave_free_mode<H: CameraHost + ?Sized>(h: &mut H, sim_world: &mut ee_sim::World) -> bool {
    if !h.cinematic(sim_world) && h.mode(sim_world) == CameraMode::Free {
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
    if h.mode(sim_world) == CameraMode::Turned && h.free() {
        if revolve {
            h.revolve(ax, ay, sim_world);
        } else {
            h.rotate(ax, ay, sim_world);
        }
    }
}

/// `EEUIEKeyboardScroll`: one step up, down, left or right, scaled by the zoom and the grab scroll speed.
fn keyboard_scroll<H: CameraHost + ?Sized>(h: &mut H, direction: ScrollDirection, sim_world: &mut ee_sim::World) {
    let speed = h.grab_speed();
    let zoom = h.zoom();
    let (mut dx, mut dy) = (0.0f32, 0.0f32);
    match direction {
        ScrollDirection::Up => dy = (speed + 0.5) * (zoom + 0.5) * KEYBOARD_SCROLL_FACTOR,
        ScrollDirection::Down => dy = -((zoom + 0.5) * ((speed + 0.5) * KEYBOARD_SCROLL_FACTOR)),
        ScrollDirection::Left => dx = -((zoom + 0.5) * ((speed + 0.5) * KEYBOARD_SCROLL_FACTOR)),
        ScrollDirection::Right => dx = (speed + 0.5) * (zoom + 0.5) * KEYBOARD_SCROLL_FACTOR,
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
    if !h.zoom_enabled(ZoomSource::Keys) || leave_free_mode(h, sim_world) {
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
    if !h.zoom_enabled(ZoomSource::Wheel) || !h.present(Axis::Wheel) || leave_free_mode(h, sim_world) {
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
    grabs: &RefCell<CameraGrabs>,
    view: View,
    sim_world: &mut ee_sim::World,
) {
    let form = view as usize;
    if !h.present(Axis::Middle) {
        return;
    }
    let grabbing = grabs.borrow()[form].grabbing;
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
            grabs.borrow_mut()[form].grabbing = false;
            #[cfg(test)]
            h.record_grab(form, false);
            h.freeze(false);
        }
    } else if h.value(Axis::Middle) == 1 {
        grabs.borrow_mut()[form].grabbing = true;
        #[cfg(test)]
        h.record_grab(form, true);
        h.freeze(true);
    }
}

/// Runs one of the camera events.
pub fn dispatch<H: CameraHost + ?Sized>(
    h: &mut H,
    grabs: &RefCell<CameraGrabs>,
    event: CameraEvent,
    sim_world: &mut ee_sim::World,
) {
    match event {
        CameraEvent::Freeze(frozen) => {
            if h.mode(sim_world) == CameraMode::Turned {
                h.freeze(frozen);
            }
        }
        CameraEvent::Revolve => turn(h, true, sim_world),
        CameraEvent::Rotate => turn(h, false, sim_world),
        CameraEvent::Scroll(direction) => keyboard_scroll(h, direction, sim_world),
        CameraEvent::Zoom { out } => hot_key_zoom(h, out, sim_world),
        CameraEvent::Wheel => wheel_zoom(h, sim_world),
        CameraEvent::Grab(view) => grab_scroll(h, grabs, view, sim_world),
    }
}

/// A form's grab made anew or released with its form: not grabbing.
pub fn reset_grab(grabs: &RefCell<CameraGrabs>, form: usize) {
    if let Some(grab) = grabs.borrow_mut().get_mut(form) {
        *grab = CameraGrab::default();
    }
}

#[cfg(test)]
mod golden;

#[cfg(test)]
mod tests {
    use super::*;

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
        assert_eq!(down.events(View::Game, false).collect::<Vec<_>>(), [CameraEvent::Grab(View::Game)]);
        assert_eq!(down.events(View::Editor, false).collect::<Vec<_>>(), [CameraEvent::Grab(View::Editor)]);
        assert_eq!(moving().events(View::Editor, true).collect::<Vec<_>>(), [CameraEvent::Grab(View::Editor)]);
        assert_eq!(
            CameraPointer { released: true, ..Default::default() }.events(View::Editor, true).collect::<Vec<_>>(),
            [CameraEvent::Grab(View::Editor)]
        );
        let release = CameraPointer { wheel: true, released: true, ..moving() };
        assert_eq!(
            release.events(View::Game, true).collect::<Vec<_>>(),
            [CameraEvent::Grab(View::Game), CameraEvent::Wheel, CameraEvent::Grab(View::Game)]
        );
    }

    #[test]
    fn a_reset_grab_is_not_grabbing() {
        let grabs = RefCell::new([CameraGrab { grabbing: true }; 2]);
        reset_grab(&grabs, 1);
        assert!(grabs.borrow()[0].grabbing && !grabs.borrow()[1].grabbing);
        reset_grab(&grabs, 7);
    }
}
