//! Pointer input in client pixels. While the game owns the pointer, only raw
//! device motion feeds its relative axes. The lobby uses the window cursor.
use std::ffi::{c_int, c_void};
use std::ptr::null_mut;
use std::time::{Duration, Instant};

use winit::dpi::PhysicalPosition;
use winit::event::{DeviceEvent, ElementState, MouseButton, MouseScrollDelta, WindowEvent};
use winit::window::{Cursor, CursorGrabMode, CursorIcon, CustomCursor, MAX_CURSOR_SIZE};

use super::{on_main, set_last_error, window::PlatWindow};
use crate::plat_ui::event::{
    PlatInputEvent, PlatMouseData, PLAT_EVENT_MOUSE_DOWN, PLAT_EVENT_MOUSE_MOVE, PLAT_EVENT_MOUSE_UP,
    PLAT_EVENT_MOUSE_WHEEL,
};

type Point = PhysicalPosition<i32>;

#[derive(Clone, Copy)]
struct Click {
    time: Instant,
    position: Point,
    count: u8,
}

#[derive(Default)]
pub(super) struct Mouse {
    position: Point,
    // A locked OS cursor stays stationary even when the player moves.
    click_position: Point,
    tracking: bool,
    relative: bool,
    hidden: bool,
    unfocused: bool,
    buttons: u32,
    clicks: [Option<Click>; 5],
    scale: Option<f64>,
}

impl Mouse {
    fn button(&mut self, button: MouseButton, down: bool, now: Instant) -> (u32, u32) {
        let id = match button {
            MouseButton::Left => 1,
            MouseButton::Middle => 2,
            MouseButton::Right => 3,
            MouseButton::Back => 4,
            MouseButton::Forward => 5,
            MouseButton::Other(n) => return (u32::from(n), 1),
        };
        let slot = &mut self.clicks[id - 1];
        if down {
            self.buttons |= 1 << (id - 1);
            // Match the former platform defaults, per button. Releases report
            // the count of the corresponding press.
            let count = slot
                .filter(|last| {
                    now.duration_since(last.time) < Duration::from_millis(500)
                        && self.click_position.x.abs_diff(last.position.x) <= 32
                        && self.click_position.y.abs_diff(last.position.y) <= 32
                })
                .map_or(1, |last| last.count.saturating_add(1));
            *slot = Some(Click { time: now, position: self.click_position, count });
        } else {
            self.buttons &= !(1 << (id - 1));
        }
        (id as u32, slot.map_or(1, |last| u32::from(last.count)))
    }

    fn data(&self, modifiers: u32) -> PlatMouseData {
        PlatMouseData {
            x: self.position.x,
            y: self.position.y,
            delta_x: 0,
            delta_y: 0,
            button: 0,
            clicks: 0,
            wheel: 0.0,
            modifiers,
        }
    }

    pub(super) fn event(&mut self, event: &WindowEvent, modifiers: u32) -> Vec<PlatInputEvent> {
        match *event {
            WindowEvent::Focused(focused) => {
                self.unfocused = !focused;
                self.tracking = false;
                if !focused {
                    self.buttons = 0;
                    self.clicks.fill(None);
                }
            }
            WindowEvent::CursorLeft { .. } => self.tracking = false,
            WindowEvent::ScaleFactorChanged { scale_factor, .. } => self.scale = Some(scale_factor),
            WindowEvent::CursorMoved { position, .. } => {
                let old = self.position;
                self.position = Point::new(position.x as i32, position.y as i32);
                if !self.relative {
                    self.click_position = self.position;
                    let mut data = self.data(modifiers);
                    if self.tracking {
                        data.delta_x = self.position.x.saturating_sub(old.x);
                        data.delta_y = self.position.y.saturating_sub(old.y);
                    }
                    self.tracking = true;
                    return packet(PLAT_EVENT_MOUSE_MOVE, data);
                }
            }
            WindowEvent::MouseInput { button, state, .. } => {
                let down = state == ElementState::Pressed;
                let mut data = self.data(modifiers);
                (data.button, data.clicks) = self.button(button, down, Instant::now());
                return packet(if down { PLAT_EVENT_MOUSE_DOWN } else { PLAT_EVENT_MOUSE_UP }, data);
            }
            WindowEvent::MouseWheel { delta, .. } => {
                let mut data = self.data(modifiers);
                data.wheel = match delta {
                    MouseScrollDelta::LineDelta(_, lines) => lines,
                    // The original Cocoa and Wayland backends use ten logical
                    // pixels per notch. The input device applies the 120x scale.
                    MouseScrollDelta::PixelDelta(p) => (p.y / self.scale.unwrap_or(1.0) / 10.0) as f32,
                };
                return packet(PLAT_EVENT_MOUSE_WHEEL, data);
            }
            _ => {}
        }
        Vec::new()
    }

    pub(super) fn device(&mut self, event: &DeviceEvent, modifiers: u32) -> Vec<PlatInputEvent> {
        if self.relative && !self.unfocused {
            if let DeviceEvent::MouseMotion { delta: (x, y) } = *event {
                let mut data = self.data(modifiers);
                data.delta_x = x as i32;
                data.delta_y = y as i32;
                self.click_position.x = self.click_position.x.saturating_add(data.delta_x);
                self.click_position.y = self.click_position.y.saturating_add(data.delta_y);
                return packet(PLAT_EVENT_MOUSE_MOVE, data);
            }
        }
        Vec::new()
    }
}

fn packet(event_type: u32, mouse: PlatMouseData) -> Vec<PlatInputEvent> {
    let mut out = PlatInputEvent::zeroed();
    out.event_type = event_type;
    out.data.mouse = mouse;
    vec![out]
}

/// The lobby asks for the last client position when returning to the game.
/// Winit has no global pointer query. For a null window, project that position
/// onto the desktop where the compositor provides a window origin.
///
/// # Safety
/// Each non-null output must be writable for one i32.
pub unsafe fn PlatMouseGetState(window: *mut PlatWindow, out_x: *mut i32, out_y: *mut i32) -> u32 {
    let global = window.is_null();
    let (p, buttons) = on_main(move |_, state| {
        let mut p = state.mouse.position;
        if global {
            if let Some(origin) = state.window.as_ref().and_then(|w| w.inner_position().ok()) {
                p.x = p.x.saturating_add(origin.x);
                p.y = p.y.saturating_add(origin.y);
            }
        }
        (p, state.mouse.buttons & 7)
    })
    .unwrap_or_default();
    if !out_x.is_null() {
        // SAFETY: the caller supplies a writable coordinate.
        unsafe { out_x.write(p.x) };
    }
    if !out_y.is_null() {
        // SAFETY: the caller supplies a writable coordinate.
        unsafe { out_y.write(p.y) };
    }
    buttons
}

/// # Safety
/// A non-null window identifies the active game window.
pub unsafe fn PlatMouseSetRelative(window: *mut PlatWindow, relative: c_int) -> c_int {
    if window.is_null() {
        return 0;
    }
    on_main(move |_, state| {
        let Some(w) = &state.window else { return 0 };
        let enable = relative != 0;
        let grab = if enable {
            w.set_cursor_grab(CursorGrabMode::Locked).or_else(|_| w.set_cursor_grab(CursorGrabMode::Confined))
        } else {
            w.set_cursor_grab(CursorGrabMode::None)
        };
        // Raw motion still works on systems that cannot confine the pointer.
        if state.mouse.relative != enable {
            state.mouse.click_position = state.mouse.position;
            state.mouse.clicks.fill(None);
        }
        state.mouse.scale = Some(w.scale_factor());
        state.mouse.relative = enable;
        state.mouse.tracking = false;
        w.set_cursor_visible(!enable && !state.mouse.hidden);
        if let Err(error) = grab {
            set_last_error(error.to_string().as_bytes());
            return 0;
        }
        1
    })
    .unwrap_or_default()
}

/// # Safety
/// A non-null window identifies the active game window.
pub unsafe fn PlatMouseWarp(window: *mut PlatWindow, x: i32, y: i32) {
    if window.is_null() {
        return;
    }
    on_main(move |_, state| {
        if let Some(w) = &state.window {
            let target = Point::new(x, y);
            match w.set_cursor_position(target) {
                Ok(()) => {
                    state.mouse.position = target;
                    state.mouse.click_position = target;
                    state.mouse.tracking = false;
                }
                Err(error) => set_last_error(error.to_string().as_bytes()),
            }
        }
    });
}

/// # Safety
/// Called within the lifetime of the window system.
pub unsafe extern "C" fn PlatCursorShow(show: c_int) {
    on_main(move |_, state| {
        state.mouse.hidden = show == 0;
        if let Some(w) = &state.window {
            w.set_cursor_visible(!state.mouse.hidden && !state.mouse.relative);
        }
    });
}

/// # Safety
/// Called within the lifetime of the window system.
pub unsafe fn PlatCursorSetSystem(cursor: u32) {
    let icon = match cursor {
        1 => CursorIcon::Pointer,
        2 => CursorIcon::Text,
        3 => CursorIcon::EwResize,
        4 => CursorIcon::NsResize,
        5 => CursorIcon::Move,
        _ => CursorIcon::Default,
    };
    on_main(move |_, state| {
        if let Some(w) = &state.window {
            w.set_cursor(icon);
        }
    });
}

fn rgba(pixels: &[u32]) -> Vec<u8> {
    pixels
        .iter()
        .flat_map(|pixel| {
            let [a, r, g, b] = pixel.to_be_bytes();
            [r, g, b, a]
        })
        .collect()
}

/// # Safety
/// A non-null bgra must hold width × height packed 0xAARRGGBB pixels.
pub unsafe fn PlatCursorCreate(
    bgra: *const u32,
    width: c_int,
    height: c_int,
    hot_x: c_int,
    hot_y: c_int,
) -> *mut c_void {
    let sizes = 1..=i32::from(MAX_CURSOR_SIZE);
    if bgra.is_null()
        || !sizes.contains(&width)
        || !sizes.contains(&height)
        || !(0..width).contains(&hot_x)
        || !(0..height).contains(&hot_y)
    {
        return null_mut();
    }
    // SAFETY: dimensions are bounded by MAX_CURSOR_SIZE, and the caller supplies the pixels.
    let pixels = unsafe { std::slice::from_raw_parts(bgra, width as usize * height as usize) };
    let Ok(source) = CustomCursor::from_rgba(rgba(pixels), width as u16, height as u16, hot_x as u16, hot_y as u16)
    else {
        return null_mut();
    };
    on_main(move |el, _| el.create_custom_cursor(source))
        .map_or(null_mut(), |cursor| Box::into_raw(Box::new(cursor)).cast())
}

/// # Safety
/// A non-null cursor must be a live handle returned by PlatCursorCreate.
pub unsafe fn PlatCursorSet(cursor: *mut c_void) {
    // SAFETY: the caller retains this cursor while its winit handle is cloned.
    let cursor = unsafe { cursor.cast::<CustomCursor>().as_ref() }.cloned();
    on_main(move |_, state| {
        if let Some(w) = &state.window {
            w.set_cursor(cursor.map_or_else(Cursor::default, Cursor::Custom));
        }
    });
}

/// # Safety
/// A non-null cursor must be a unique, live handle returned by PlatCursorCreate.
pub unsafe fn PlatCursorDestroy(cursor: *mut c_void) {
    if !cursor.is_null() {
        // SAFETY: consume exactly the Box allocated in PlatCursorCreate.
        unsafe { drop(Box::from_raw(cursor.cast::<CustomCursor>())) };
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use winit::event::{DeviceId, TouchPhase};

    fn read(events: &[PlatInputEvent], kind: u32) -> PlatMouseData {
        assert_eq!(events.len(), 1);
        assert_eq!(events[0].event_type, kind);
        // SAFETY: every event from this translator stores the mouse variant.
        unsafe { events[0].data.mouse }
    }

    fn moved(x: f64, y: f64) -> WindowEvent {
        WindowEvent::CursorMoved { device_id: DeviceId::dummy(), position: PhysicalPosition::new(x, y) }
    }

    #[test]
    fn relative_and_client_motion_are_mutually_exclusive() {
        let mut mouse = Mouse::default();
        let raw = DeviceEvent::MouseMotion { delta: (-3., 4.) };
        assert!(mouse.device(&raw, 0).is_empty());
        let first = read(&mouse.event(&moved(56.2, 17.), 0), PLAT_EVENT_MOUSE_MOVE);
        assert_eq!((first.x, first.y, first.delta_x, first.delta_y), (56, 17, 0, 0));
        let next = read(&mouse.event(&moved(53., 18.), 1), PLAT_EVENT_MOUSE_MOVE);
        assert_eq!((next.delta_x, next.delta_y, next.modifiers), (-3, 1, 1));
        mouse.relative = true;
        assert!(mouse.event(&moved(61., 12.), 0).is_empty());
        let delta = read(&mouse.device(&raw, 2), PLAT_EVENT_MOUSE_MOVE);
        assert_eq!((delta.delta_x, delta.delta_y, delta.modifiers), (-3, 4, 2));
        mouse.event(&WindowEvent::Focused(false), 0);
        assert!(mouse.device(&raw, 0).is_empty());
        mouse.event(&WindowEvent::Focused(true), 0);
        assert_eq!(mouse.device(&raw, 0).len(), 1);
    }

    #[test]
    fn button_numbering_masks_and_focus_loss() {
        let mut mouse = Mouse::default();
        mouse.event(&moved(8., 11.), 0);
        let press =
            |button| WindowEvent::MouseInput { device_id: DeviceId::dummy(), button, state: ElementState::Pressed };
        for (id, button) in [
            (1, MouseButton::Left),
            (2, MouseButton::Middle),
            (3, MouseButton::Right),
            (4, MouseButton::Back),
            (5, MouseButton::Forward),
        ] {
            let data = read(&mouse.event(&press(button), 3), PLAT_EVENT_MOUSE_DOWN);
            assert_eq!((data.button, data.clicks, data.modifiers, data.x, data.y), (id, 1, 3, 8, 11));
        }
        assert_eq!(mouse.buttons & 7, 7);
        mouse.event(&WindowEvent::Focused(false), 0);
        assert_eq!(mouse.buttons, 0);
        assert!(mouse.clicks.iter().all(Option::is_none));
    }

    #[test]
    fn press_and_release_share_the_click_count() {
        let mut mouse = Mouse::default();
        let now = Instant::now();
        let button = MouseButton::Right;
        assert_eq!(mouse.button(button, true, now), (3, 1));
        assert_eq!(mouse.button(button, false, now), (3, 1));
        assert_eq!(mouse.button(button, true, now), (3, 2));
        assert_eq!(mouse.button(button, false, now), (3, 2));
        mouse.relative = true;
        mouse.device(&DeviceEvent::MouseMotion { delta: (33., 0.) }, 0);
        assert_eq!(mouse.button(button, true, now), (3, 1));
        assert_eq!(mouse.button(button, true, now + Duration::from_millis(500)), (3, 1));
    }

    #[test]
    fn wheel_uses_notches_and_the_last_physical_position() {
        let mut mouse = Mouse { scale: Some(2.), ..Default::default() };
        mouse.event(&moved(125., 43.), 0);
        for (delta, expected) in [
            (MouseScrollDelta::LineDelta(7., 1.25), 1.25),
            (MouseScrollDelta::PixelDelta(PhysicalPosition::new(0., -10.)), -0.5),
        ] {
            let wheel = WindowEvent::MouseWheel { device_id: DeviceId::dummy(), delta, phase: TouchPhase::Moved };
            let data = read(&mouse.event(&wheel, 4), PLAT_EVENT_MOUSE_WHEEL);
            assert_eq!((data.x, data.y, data.wheel, data.modifiers), (125, 43, expected, 4));
        }
    }

    #[test]
    fn packed_cursor_pixels_keep_transparency_and_channel_order() {
        assert_eq!(rgba(&[0x80123456, 0x00ffffff]), [0x12, 0x34, 0x56, 0x80, 255, 255, 255, 0]);
    }
}
