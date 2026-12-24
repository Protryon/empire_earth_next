//! Pointer input in client pixels. While the game owns the pointer, only raw
//! device motion feeds its relative axes. The lobby uses the window cursor.
use std::time::{Duration, Instant};

use winit::dpi::PhysicalPosition;
use winit::event::{DeviceEvent, ElementState, MouseButton as WinitButton, MouseScrollDelta, WindowEvent};
use winit::raw_window_handle::{HasWindowHandle, RawWindowHandle};
use winit::window::{CursorGrabMode, CursorIcon};

use super::on_main;
use super::window::{GameWindow, WindowError};
use crate::plat_ui::event::{Event, Modifiers, MouseButton, MouseButtonEvent};

type Point = PhysicalPosition<i32>;

#[derive(Clone, Copy)]
struct Click {
    time: Instant,
    position: Point,
    count: u8,
}

/// Winit 0.30 on X11 uses a pointer grab with owner_events enabled.
/// XInput2 then delivers raw input both through the grab and to the root
/// listener. Each pair precedes a single window event while inside the client.
/// Outside, only the raw pair reaches us.
#[derive(Default)]
struct X11Pointer {
    grabbed: bool,
    outside: bool,
    second_motion: bool,
    button: Option<(u32, ElementState)>,
}

/// A click this long after the focus can be the one that gave it.
const FOCUS_CLICK: Duration = Duration::from_millis(500);

/// The focus just came back, and the game's own motion has not begun.
struct Return {
    time: Instant,
    /// The pointer moved since.
    moved: bool,
}

#[derive(Default)]
pub(super) struct Mouse {
    x11: Option<X11Pointer>,
    position: Point,
    /// The pointer is over the window, at `position`.
    inside: bool,
    returned: Option<Return>,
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
    /// The pointer's place in the window, while it is over it.
    pub(super) fn pointer(&self) -> Option<[i32; 2]> {
        self.inside.then_some([self.position.x, self.position.y])
    }

    /// The pointer's place for the game when `event` tells it after the focus came back. While the window had no
    /// focus the pointer went its own way, and a click into the window is meant for where the player sees it.
    pub(super) fn placed(&mut self, event: &WindowEvent, now: Instant) -> Option<Event> {
        match *event {
            WindowEvent::Focused(focused) => self.returned = focused.then_some(Return { time: now, moved: false }),
            WindowEvent::CursorMoved { position, .. } => {
                let first = self.returned.as_mut().filter(|returned| !returned.moved)?;
                first.moved = true;
                return Some(Event::PointerPlaced([position.x as i32, position.y as i32]));
            }
            WindowEvent::MouseInput { state: ElementState::Pressed, .. } => {
                let returned = self.returned.take()?;
                if now.duration_since(returned.time) < FOCUS_CLICK {
                    return self.pointer().map(Event::PointerPlaced);
                }
            }
            _ => {}
        }
        None
    }

    fn button(&mut self, button: WinitButton, down: bool, now: Instant) -> (MouseButton, u32) {
        let button = match button {
            WinitButton::Left => MouseButton::Left,
            WinitButton::Middle => MouseButton::Middle,
            WinitButton::Right => MouseButton::Right,
            WinitButton::Back => MouseButton::Back,
            WinitButton::Forward => MouseButton::Forward,
            WinitButton::Other(n) => return (MouseButton::Other(n), 1),
        };
        let id = button.number() as usize;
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
        (button, slot.map_or(1, |last| u32::from(last.count)))
    }

    fn button_input(&mut self, button: WinitButton, state: ElementState, modifiers: Modifiers) -> Event {
        let down = state == ElementState::Pressed;
        let (button, clicks) = self.button(button, down, Instant::now());
        let event = MouseButtonEvent { x: self.position.x, y: self.position.y, button, clicks, modifiers };
        if down {
            Event::MouseDown(event)
        } else {
            Event::MouseUp(event)
        }
    }

    fn wheel(&self, notches: f32, modifiers: Modifiers) -> Event {
        Event::MouseWheel { x: self.position.x, y: self.position.y, notches, modifiers }
    }

    pub(super) fn event(&mut self, event: &WindowEvent, modifiers: Modifiers) -> Option<Event> {
        if let Some(x11) = &mut self.x11 {
            match *event {
                WindowEvent::CursorLeft { .. } => x11.outside = true,
                WindowEvent::CursorEntered { .. } => x11.outside = false,
                WindowEvent::Focused(_) => {
                    x11.button = None;
                    x11.second_motion = false;
                }
                WindowEvent::AxisMotion { .. } | WindowEvent::CursorMoved { .. } => x11.second_motion = false,
                WindowEvent::MouseWheel { .. } => {
                    // X11 wheel buttons produce a LineDelta for both press and
                    // release. Continuous scrolling has no button transition.
                    if matches!(x11.button.take(), Some((4..=7, ElementState::Released))) {
                        return None;
                    }
                }
                _ => {}
            }
        }
        match *event {
            WindowEvent::Focused(focused) => {
                self.unfocused = !focused;
                self.tracking = false;
                if !focused {
                    self.buttons = 0;
                    self.clicks.fill(None);
                }
            }
            WindowEvent::CursorLeft { .. } => {
                self.tracking = false;
                self.inside = false;
            }
            WindowEvent::ScaleFactorChanged { scale_factor, .. } => self.scale = Some(scale_factor),
            WindowEvent::CursorMoved { position, .. } => {
                let old = self.position;
                self.position = Point::new(position.x as i32, position.y as i32);
                self.inside = true;
                if !self.relative {
                    self.click_position = self.position;
                    let (dx, dy) = if self.tracking {
                        (self.position.x.saturating_sub(old.x), self.position.y.saturating_sub(old.y))
                    } else {
                        (0, 0)
                    };
                    self.tracking = true;
                    return Some(Event::MouseMove { x: self.position.x, y: self.position.y, dx, dy, modifiers });
                }
            }
            WindowEvent::MouseInput { button, state, .. } => {
                return Some(self.button_input(button, state, modifiers));
            }
            WindowEvent::MouseWheel { delta, .. } => {
                let notches = match delta {
                    MouseScrollDelta::LineDelta(_, lines) => lines,
                    // The original Cocoa and Wayland backends use ten logical
                    // pixels per notch. The input device applies the 120x scale.
                    MouseScrollDelta::PixelDelta(p) => (p.y / self.scale.unwrap_or(1.0) / 10.0) as f32,
                };
                return Some(self.wheel(notches, modifiers));
            }
            _ => {}
        }
        None
    }

    pub(super) fn device(&mut self, event: &DeviceEvent, modifiers: Modifiers) -> Option<Event> {
        if self.unfocused {
            return None;
        }
        if let Some(x11) = &mut self.x11 {
            match *event {
                DeviceEvent::MouseMotion { .. } if x11.grabbed => {
                    // Count deliveries, never compare timestamps or deltas.
                    // At the clip boundary the window stops sending axis events.
                    x11.second_motion = !x11.second_motion;
                    if !x11.second_motion {
                        return None;
                    }
                }
                DeviceEvent::Button { button, state } => {
                    if x11.button.replace((button, state)) == Some((button, state)) {
                        return None;
                    }
                    if x11.grabbed && x11.outside {
                        let button = match button {
                            1 => WinitButton::Left,
                            2 => WinitButton::Middle,
                            3 => WinitButton::Right,
                            4 | 5 if state == ElementState::Pressed => {
                                return Some(self.wheel(if button == 4 { 1.0 } else { -1.0 }, modifiers));
                            }
                            8 => WinitButton::Back,
                            9 => WinitButton::Forward,
                            _ => return None,
                        };
                        return Some(self.button_input(button, state, modifiers));
                    }
                }
                DeviceEvent::MouseWheel { .. } => x11.button = None,
                _ => {}
            }
        }
        if self.relative {
            if let DeviceEvent::MouseMotion { delta: (x, y) } = *event {
                // from here on the game's pointer goes its own way
                self.returned = None;
                let (dx, dy) = (x as i32, y as i32);
                self.click_position.x = self.click_position.x.saturating_add(dx);
                self.click_position.y = self.click_position.y.saturating_add(dy);
                return Some(Event::MouseMove { x: self.position.x, y: self.position.y, dx, dy, modifiers });
            }
        }
        None
    }
}

/// The last pointer position in client pixels and the left, right and middle button bits.
pub fn mouse_state() -> ([i32; 2], u32) {
    mouse_state_at(false)
}

/// As [`mouse_state`], with the position projected onto the desktop where the compositor
/// provides a window origin. Winit has no global pointer query. The lobby asks for this
/// position when returning to the game.
pub fn mouse_desktop_state() -> ([i32; 2], u32) {
    mouse_state_at(true)
}

fn mouse_state_at(global: bool) -> ([i32; 2], u32) {
    on_main(move |_, state| {
        let mut p = state.mouse.position;
        if global {
            if let Some(origin) = state.window.as_ref().and_then(|w| w.inner_position().ok()) {
                p.x = p.x.saturating_add(origin.x);
                p.y = p.y.saturating_add(origin.y);
            }
        }
        ([p.x, p.y], state.mouse.buttons & 7)
    })
    .unwrap_or_default()
}

/// Grabs the pointer for raw relative motion, or releases it. Raw motion still
/// works when the system refuses to confine the pointer, which is the error case.
pub fn set_mouse_relative(enable: bool) -> Result<(), WindowError> {
    on_main(move |_, state| {
        let Some(w) = &state.window else { return Err(WindowError::new("no game window")) };
        let grab = if enable {
            w.set_cursor_grab(CursorGrabMode::Locked).or_else(|_| w.set_cursor_grab(CursorGrabMode::Confined))
        } else {
            w.set_cursor_grab(CursorGrabMode::None)
        };
        if state.mouse.relative != enable {
            state.mouse.click_position = state.mouse.position;
            state.mouse.clicks.fill(None);
        }
        if matches!(w.window_handle().map(|h| h.as_raw()), Ok(RawWindowHandle::Xlib(_) | RawWindowHandle::Xcb(_))) {
            let x11 = state.mouse.x11.get_or_insert_with(Default::default);
            x11.grabbed = enable && grab.is_ok();
            x11.second_motion = false;
            x11.button = None;
        }
        state.mouse.scale = Some(w.scale_factor());
        state.mouse.relative = enable;
        state.mouse.tracking = false;
        w.set_cursor_visible(!enable && !state.mouse.hidden);
        grab.map_err(|error| WindowError::new(error.to_string()))
    })
    .unwrap_or_else(|| Err(WindowError::no_event_loop()))
}

impl GameWindow {
    /// Moves the pointer to a client position.
    pub fn warp_mouse(self, x: i32, y: i32) -> Result<(), WindowError> {
        on_main(move |_, state| {
            let Some(w) = &state.window else { return Err(WindowError::new("no game window")) };
            let target = Point::new(x, y);
            w.set_cursor_position(target).map_err(|error| WindowError::new(error.to_string()))?;
            state.mouse.position = target;
            state.mouse.inside = true;
            state.mouse.click_position = target;
            state.mouse.tracking = false;
            Ok(())
        })
        .unwrap_or_else(|| Err(WindowError::no_event_loop()))
    }
}

/// The platform cursor stays hidden while the game owns relative motion.
pub fn show_cursor(show: bool) {
    on_main(move |_, state| {
        state.mouse.hidden = !show;
        if let Some(w) = &state.window {
            w.set_cursor_visible(!state.mouse.hidden && !state.mouse.relative);
        }
    });
}

/// Restores the default arrow. The lobby resets the pointer before handing input back to the game.
pub fn reset_cursor() {
    on_main(|_, state| {
        if let Some(w) = &state.window {
            w.set_cursor(CursorIcon::Default);
        }
    });
}

#[cfg(test)]
mod tests {
    use super::*;
    use winit::event::{DeviceId, TouchPhase};

    const NONE: Modifiers = Modifiers::empty();

    /// A motion's position, movement and modifiers.
    fn motion(event: Option<Event>) -> (i32, i32, i32, i32, Modifiers) {
        match event {
            Some(Event::MouseMove { x, y, dx, dy, modifiers }) => (x, y, dx, dy, modifiers),
            other => panic!("not a motion: {other:?}"),
        }
    }

    /// A wheel event's notches.
    fn notches(event: Option<Event>) -> f32 {
        match event {
            Some(Event::MouseWheel { notches, .. }) => notches,
            other => panic!("not a wheel: {other:?}"),
        }
    }

    fn moved(x: f64, y: f64) -> WindowEvent {
        WindowEvent::CursorMoved { device_id: DeviceId::dummy(), position: PhysicalPosition::new(x, y) }
    }

    #[test]
    fn relative_and_client_motion_are_mutually_exclusive() {
        let mut mouse = Mouse::default();
        let raw = DeviceEvent::MouseMotion { delta: (-3., 4.) };
        assert!(mouse.device(&raw, NONE).is_none());
        assert_eq!(motion(mouse.event(&moved(56.2, 17.), NONE)), (56, 17, 0, 0, NONE));
        let (.., dx, dy, modifiers) = motion(mouse.event(&moved(53., 18.), Modifiers::SHIFT));
        assert_eq!((dx, dy, modifiers), (-3, 1, Modifiers::SHIFT));
        mouse.relative = true;
        assert!(mouse.event(&moved(61., 12.), NONE).is_none());
        let (.., dx, dy, modifiers) = motion(mouse.device(&raw, Modifiers::CONTROL));
        assert_eq!((dx, dy, modifiers), (-3, 4, Modifiers::CONTROL));
        mouse.event(&WindowEvent::Focused(false), NONE);
        assert!(mouse.device(&raw, NONE).is_none());
        mouse.event(&WindowEvent::Focused(true), NONE);
        assert!(mouse.device(&raw, NONE).is_some());
    }

    #[test]
    fn button_numbering_masks_and_focus_loss() {
        let mut mouse = Mouse::default();
        mouse.event(&moved(8., 11.), NONE);
        let press =
            |button| WindowEvent::MouseInput { device_id: DeviceId::dummy(), button, state: ElementState::Pressed };
        let modifiers = Modifiers::SHIFT | Modifiers::CONTROL;
        for (expected, button) in [
            (MouseButton::Left, WinitButton::Left),
            (MouseButton::Middle, WinitButton::Middle),
            (MouseButton::Right, WinitButton::Right),
            (MouseButton::Back, WinitButton::Back),
            (MouseButton::Forward, WinitButton::Forward),
        ] {
            assert_eq!(
                mouse.event(&press(button), modifiers),
                Some(Event::MouseDown(MouseButtonEvent { x: 8, y: 11, button: expected, clicks: 1, modifiers }))
            );
        }
        assert_eq!(mouse.buttons & 7, 7);
        let release = WindowEvent::MouseInput {
            device_id: DeviceId::dummy(),
            button: WinitButton::Middle,
            state: ElementState::Released,
        };
        assert!(matches!(mouse.event(&release, NONE), Some(Event::MouseUp(up)) if up.button == MouseButton::Middle));
        assert_eq!(mouse.buttons & 7, 5);
        mouse.event(&WindowEvent::Focused(false), NONE);
        assert_eq!(mouse.buttons, 0);
        assert!(mouse.clicks.iter().all(Option::is_none));
    }

    fn press() -> WindowEvent {
        let device_id = DeviceId::dummy();
        WindowEvent::MouseInput { device_id, button: WinitButton::Right, state: ElementState::Pressed }
    }

    /// The window's events through both of its readers: the places the game gets, with the focus's own.
    fn places(mouse: &mut Mouse, events: &[WindowEvent], now: Instant) -> Vec<Option<[i32; 2]>> {
        let mut out = Vec::new();
        for event in events {
            if matches!(event, WindowEvent::Focused(true)) {
                out.push(mouse.pointer());
            }
            if let Some(Event::PointerPlaced(at)) = mouse.placed(event, now) {
                out.push(Some(at));
            }
            mouse.event(event, NONE);
        }
        out
    }

    #[test]
    fn a_click_that_gives_the_focus_is_where_the_player_sees_the_pointer() {
        let now = Instant::now();
        let mut mouse = Mouse { relative: true, ..Default::default() };
        // the game's pointer went its own way before the focus left
        places(&mut mouse, &[moved(10., 10.), WindowEvent::Focused(false)], now);
        mouse.relative = false;
        // the pointer is known before the focus comes, and at the click
        let focus = WindowEvent::Focused(true);
        let seen = places(&mut mouse, &[moved(300., 200.), focus.clone(), press(), press()], now);
        assert_eq!(seen, [Some([300, 200]), Some([300, 200])]);
        // the place comes after the focus, while the game already has the pointer (macOS tells it with the click)
        places(&mut mouse, &[WindowEvent::Focused(false)], now);
        let seen = places(&mut mouse, &[WindowEvent::CursorLeft { device_id: DeviceId::dummy() }, focus.clone()], now);
        assert_eq!(seen, [None]);
        mouse.relative = true;
        let seen = places(&mut mouse, &[moved(40., 50.), press(), moved(41., 50.), press()], now);
        assert_eq!(seen, [Some([40, 50]), Some([40, 50])]);
    }

    #[test]
    fn the_games_own_pointer_is_not_put_back_by_a_later_click() {
        let now = Instant::now();
        let mut mouse = Mouse { relative: true, ..Default::default() };
        let focus = [moved(300., 200.), WindowEvent::Focused(true)];
        places(&mut mouse, &focus, now);
        assert_eq!(places(&mut mouse, &[press()], now + FOCUS_CLICK), [], "a click long after the focus");
        places(&mut mouse, &focus, now);
        assert!(mouse.device(&DeviceEvent::MouseMotion { delta: (3., 0.) }, NONE).is_some());
        assert_eq!(places(&mut mouse, &[moved(300., 200.), press()], now), [], "after the game's own motion");
    }

    #[test]
    fn press_and_release_share_the_click_count() {
        let mut mouse = Mouse::default();
        let now = Instant::now();
        let button = WinitButton::Right;
        let right = MouseButton::Right;
        assert_eq!(mouse.button(button, true, now), (right, 1));
        assert_eq!(mouse.button(button, false, now), (right, 1));
        assert_eq!(mouse.button(button, true, now), (right, 2));
        assert_eq!(mouse.button(button, false, now), (right, 2));
        mouse.relative = true;
        mouse.device(&DeviceEvent::MouseMotion { delta: (33., 0.) }, NONE);
        assert_eq!(mouse.button(button, true, now), (right, 1));
        assert_eq!(mouse.button(button, true, now + Duration::from_millis(500)), (right, 1));
        assert_eq!(mouse.button(WinitButton::Other(9), true, now), (MouseButton::Other(9), 1));
    }

    #[test]
    fn wheel_uses_notches_and_the_last_physical_position() {
        let mut mouse = Mouse { scale: Some(2.), ..Default::default() };
        mouse.event(&moved(125., 43.), NONE);
        for (delta, expected) in [
            (MouseScrollDelta::LineDelta(7., 1.25), 1.25),
            (MouseScrollDelta::PixelDelta(PhysicalPosition::new(0., -10.)), -0.5),
        ] {
            let wheel = WindowEvent::MouseWheel { device_id: DeviceId::dummy(), delta, phase: TouchPhase::Moved };
            assert_eq!(
                mouse.event(&wheel, Modifiers::ALT),
                Some(Event::MouseWheel { x: 125, y: 43, notches: expected, modifiers: Modifiers::ALT })
            );
        }
    }

    fn x11_mouse(grabbed: bool) -> Mouse {
        Mouse { x11: Some(X11Pointer { grabbed, ..Default::default() }), relative: grabbed, ..Default::default() }
    }

    #[test]
    fn x11_grab_preserves_equal_steps_with_and_without_window_axes() {
        let mut mouse = x11_mouse(true);
        let raw = DeviceEvent::MouseMotion { delta: (40., 0.) };
        let axis = WindowEvent::AxisMotion { device_id: DeviceId::dummy(), axis: 0, value: 40. };
        for with_axis in [true, false, true] {
            for _ in 0..100 {
                assert_eq!(motion(mouse.device(&raw, NONE)).2, 40);
                assert!(mouse.device(&raw, NONE).is_none());
                if with_axis {
                    assert!(mouse.event(&axis, NONE).is_none());
                }
            }
        }
        // A window axis also ends a group on a server with single delivery.
        for _ in 0..2 {
            assert!(mouse.device(&raw, NONE).is_some());
            mouse.event(&axis, NONE);
        }
    }

    #[test]
    fn x11_discrete_wheel_counts_the_press_and_keeps_continuous_scroll() {
        let mut mouse = x11_mouse(true);
        let wheel = WindowEvent::MouseWheel {
            device_id: DeviceId::dummy(),
            delta: MouseScrollDelta::LineDelta(0., 1.),
            phase: TouchPhase::Moved,
        };
        for state in [ElementState::Pressed, ElementState::Released] {
            for _ in 0..2 {
                assert!(mouse.device(&DeviceEvent::Button { button: 4, state }, NONE).is_none());
            }
            assert_eq!(mouse.event(&wheel, NONE).is_some(), state.is_pressed());
        }
        assert_eq!(notches(mouse.event(&wheel, NONE)), 1.);
    }

    #[test]
    fn x11_buttons_continue_at_the_grab_boundary() {
        let mut mouse = x11_mouse(true);
        let device_id = DeviceId::dummy();
        mouse.event(&WindowEvent::CursorLeft { device_id }, NONE);
        for button in [1, 3, 5] {
            for state in [ElementState::Pressed, ElementState::Released] {
                let event = DeviceEvent::Button { button, state };
                let first = mouse.device(&event, Modifiers::SHIFT);
                match (button, first) {
                    (5, first) if state.is_pressed() => assert_eq!(notches(first), -1.),
                    (5, first) => assert!(first.is_none()),
                    (_, Some(Event::MouseDown(e))) if state.is_pressed() => assert_eq!(e.button.number(), button),
                    (_, Some(Event::MouseUp(e))) if !state.is_pressed() => assert_eq!(e.button.number(), button),
                    (_, other) => panic!("{button} {state:?}: {other:?}"),
                }
                assert!(mouse.device(&event, Modifiers::SHIFT).is_none());
            }
        }
        assert_eq!(mouse.buttons, 0);
        mouse.event(&WindowEvent::CursorEntered { device_id }, NONE);
        assert!(mouse.device(&DeviceEvent::Button { button: 1, state: ElementState::Pressed }, NONE).is_none());
    }
}
