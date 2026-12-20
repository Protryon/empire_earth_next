//! The Input System's device buffers (the original's `ISDeviceInput`): what the keyboard and the mouse read from
//! DirectInput 7 before the port, with its semantics, filled by the window thread's events (`ISHandleEvent`) and read
//! by the game threads (`ISKeyboard`, `ISMouse`). The system devices, keyboard and mouse are `system.rs`; the
//! entities the game reads through them are `entity.rs`.
//!
//! A device holds, under one lock:
//! - a buffer of up to 256 records (DirectInput's `DIPROP_BUFFERSIZE`) taken while it is acquired, read oldest first;
//!   records that did not fit are reported once (`DI_BUFFEROVERFLOW`);
//! - the keyboard's 256 key bytes (0x80 held, by `DIK_*` scan code);
//! - the mouse's motion since the last state read (X, Y, the wheel Z in `WHEEL_DELTA` units) and its four buttons.
//!
//! `golden_input.txt` is the trace of the original C++ class (`tests/input/is_device_golden.cpp`); `golden.rs`
//! replays it. The keyboard and the mouse that read the devices are `devices.rs` (round 2), with their own golden
//! (`golden_keyboard.txt`, `tests/input/is_keyboard_golden.cpp`, replayed by `golden_keyboard.rs`).

pub mod bindings;
pub mod devices;
pub mod entity;
#[cfg(test)]
mod golden;
#[cfg(test)]
mod golden_keyboard;
pub mod hotkey;
pub mod system;

use std::collections::VecDeque;
use std::sync::Mutex;

/// A failed entity lookup (`GetEntity`'s `kErrorBeyondEnd`): the index is past the device's table, or the device
/// is not there.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum InputError {
    BeyondEnd,
}

impl InputError {
    /// The engine's error code (`kErrorBeyondEnd`), for the hot-key database's load status.
    pub const fn code(self) -> i32 {
        match self {
            InputError::BeyondEnd => 0xa,
        }
    }
}

impl std::fmt::Display for InputError {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            InputError::BeyondEnd => f.write_str("input entity index beyond the end of the device's table"),
        }
    }
}

impl std::error::Error for InputError {}

/// A device read while the device is not acquired (DirectInput's `DIERR_NOTACQUIRED`).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct NotAcquired;

/// What [`Device::read_records`] took.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct RecordsRead {
    /// How many records were taken.
    pub count: u32,
    /// Records were dropped since the last read because the buffer was full (`DI_BUFFEROVERFLOW`).
    pub overflowed: bool,
}

/// DirectInput's mouse data offsets (the `DIMOUSESTATE` field offsets, `kISMouseOffset*`).
pub(crate) const MOUSE_OFFSET_X: u32 = 0;
pub(crate) const MOUSE_OFFSET_Y: u32 = 4;
pub(crate) const MOUSE_OFFSET_Z: u32 = 8;
pub(crate) const MOUSE_OFFSET_BUTTON0: u32 = 12;

/// The record buffer's size (`DIPROP_BUFFERSIZE`).
const BUFFER_SIZE: usize = 256;

/// A buffered record, with the Shift state at a mouse transition retained for queued orders.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct InputRecord {
    /// The `DIK_*` code (keyboard) or the `DIMOFS_*` offset (mouse).
    pub offset: u32,
    /// 0x80 / 0 for a press / release, the motion for an axis.
    pub data: u32,
    pub shift: bool,
}

/// The mouse state (DirectInput 7's `DIMOUSESTATE`): the X, Y and wheel motion and the four buttons.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct MouseState {
    pub x: i32,
    pub y: i32,
    pub z: i32,
    pub buttons: [u8; 4],
}

struct State {
    acquired: bool,
    /// Records were dropped since the last `read_records` (the buffer was full).
    lost: bool,
    records: VecDeque<InputRecord>,
    keys: [u8; 256],
    motion: [i32; 3],
    buttons: [u8; 4],
}

impl State {
    fn push(&mut self, offset: u32, data: u32) {
        self.record(InputRecord { offset, data, shift: false });
    }

    fn record(&mut self, record: InputRecord) {
        if !self.acquired {
            return;
        }
        if self.records.len() >= BUFFER_SIZE {
            self.lost = true;
            return;
        }
        self.records.push_back(record);
    }
}

/// One device (`ISDeviceInput`): the system keyboard's or the system mouse's.
pub struct Device {
    state: Mutex<State>,
}

impl Default for Device {
    fn default() -> Self {
        Self::new()
    }
}

impl Device {
    pub fn new() -> Self {
        Device {
            state: Mutex::new(State {
                acquired: false,
                lost: false,
                records: VecDeque::new(),
                keys: [0; 256],
                motion: [0; 3],
                buttons: [0; 4],
            }),
        }
    }

    fn lock(&self) -> std::sync::MutexGuard<'_, State> {
        self.state.lock().unwrap_or_else(|e| e.into_inner())
    }

    /// A newly acquired device starts with an empty buffer and no motion.
    pub fn acquire(&self) {
        let mut s = self.lock();
        if !s.acquired {
            s.records.clear();
            s.lost = false;
            s.motion = [0; 3];
        }
        s.acquired = true;
    }

    pub fn unacquire(&self) {
        self.lock().acquired = false;
    }

    pub fn is_acquired(&self) -> bool {
        self.lock().acquired
    }

    /// Takes up to `count` records, oldest first, into `out` (`None` discards them).
    pub fn read_records(&self, mut out: Option<&mut [InputRecord]>, count: u32) -> Result<RecordsRead, NotAcquired> {
        let mut s = self.lock();
        if !s.acquired {
            return Err(NotAcquired);
        }
        let mut n: u32 = 0;
        while n < count {
            let Some(record) = s.records.pop_front() else { break };
            if let Some(out) = out.as_deref_mut() {
                out[n as usize] = record;
            }
            n += 1;
        }
        let overflowed = std::mem::take(&mut s.lost);
        Ok(RecordsRead { count: n, overflowed })
    }

    /// The keyboard's 256 key bytes.
    pub fn key_state(&self) -> Result<[u8; 256], NotAcquired> {
        let s = self.lock();
        if !s.acquired {
            return Err(NotAcquired);
        }
        Ok(s.keys)
    }

    /// The motion since the last call and the buttons; the motion restarts.
    pub fn mouse_state(&self) -> Result<MouseState, NotAcquired> {
        let mut s = self.lock();
        if !s.acquired {
            return Err(NotAcquired);
        }
        let state = MouseState { x: s.motion[0], y: s.motion[1], z: s.motion[2], buttons: s.buttons };
        s.motion = [0; 3];
        Ok(state)
    }

    /// A key by its scan code (1..=0xff); only a change is recorded (no auto-repeat). The key bytes change even
    /// when the device is not acquired.
    pub fn key(&self, scan_code: u32, down: bool) {
        if scan_code == 0 || scan_code > 0xff {
            return;
        }
        let mut s = self.lock();
        let state = if down { 0x80 } else { 0 };
        if s.keys[scan_code as usize] != state {
            s.keys[scan_code as usize] = state;
            s.push(scan_code, state as u32);
        }
    }

    pub fn mouse_move(&self, dx: i32, dy: i32) {
        let mut s = self.lock();
        if s.acquired {
            s.motion[0] = s.motion[0].wrapping_add(dx);
            s.motion[1] = s.motion[1].wrapping_add(dy);
            if dx != 0 {
                s.push(MOUSE_OFFSET_X, dx as u32);
            }
            if dy != 0 {
                s.push(MOUSE_OFFSET_Y, dy as u32);
            }
        }
    }

    pub fn mouse_wheel(&self, delta: i32) {
        let mut s = self.lock();
        if s.acquired && delta != 0 {
            s.motion[2] = s.motion[2].wrapping_add(delta);
            s.push(MOUSE_OFFSET_Z, delta as u32);
        }
    }

    /// A button in DirectInput's order (0 left, 1 right, 2 middle, 3 side); others are ignored. The button bytes
    /// change even when the device is not acquired.
    pub fn mouse_button(&self, button: u32, down: bool) {
        self.button_event(button, down, false);
    }

    fn button_event(&self, button: u32, down: bool, shift: bool) {
        if button > 3 {
            return;
        }
        let mut s = self.lock();
        let state = if down { 0x80 } else { 0 };
        if s.buttons[button as usize] != state {
            s.buttons[button as usize] = state;
            s.record(InputRecord { offset: MOUSE_OFFSET_BUTTON0 + button, data: state as u32, shift });
        }
    }
}

/// The recorded replays' event type numbers (`include/platform/PlatWindow.h`'s `PlatInputEventType`).
#[cfg(test)]
pub(crate) mod event {
    pub(crate) const FOCUS_LOST: u32 = 5;
    pub(crate) const KEY_DOWN: u32 = 9;
    pub(crate) const KEY_UP: u32 = 10;
    pub(crate) const MOUSE_MOVE: u32 = 13;
    pub(crate) const MOUSE_DOWN: u32 = 14;
    pub(crate) const MOUSE_UP: u32 = 15;
    pub(crate) const MOUSE_WHEEL: u32 = 16;
}

/// `(long)lrintf(value)` on x86-64: round half to even; out of range, the conversion's indefinite value (the most
/// negative `long`: 32-bit on Windows, 64-bit on LP64 systems). (arm64 saturates instead: a wheel of more than
/// 17 million notches, which no device reports.)
pub(crate) fn lrintf_long(value: f32) -> i32 {
    let rounded = value.round_ties_even();
    let limit = (i32::MAX as f32).abs(); // 2^31 or 2^63, exact as a float
    if rounded >= -limit && rounded < limit {
        rounded as i32
    } else {
        i32::MIN
    }
}

/// A window event the devices read (`ISHandleEvent`'s cases).
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum DeviceEvent {
    /// A key by its `DIK_*` scan code.
    Key { scan_code: u32, down: bool },
    /// The mouse's raw motion.
    MouseMove { dx: i32, dy: i32 },
    /// A button as the platform numbers it (`PlatWindow.h`'s 1 left, 2 middle, 3 right, 4 side).
    MouseButton { button: u32, down: bool, shift: bool },
    /// The wheel, in notches.
    MouseWheel(f32),
    /// The window lost the focus: what is held is let go.
    FocusLost,
}

impl DeviceEvent {
    /// The device event of a window event (`None` for an event the devices ignore).
    pub fn from_window_event(event: &crate::plat_ui::event::Event) -> Option<Self> {
        use crate::plat_ui::event::Event;
        Some(match event {
            Event::KeyDown(key) => DeviceEvent::Key { scan_code: key.scan_code, down: true },
            Event::KeyUp(key) => DeviceEvent::Key { scan_code: key.scan_code, down: false },
            Event::MouseMove { dx, dy, .. } => DeviceEvent::MouseMove { dx: *dx, dy: *dy },
            Event::MouseDown(mouse) | Event::MouseUp(mouse) => DeviceEvent::MouseButton {
                button: mouse.button.number(),
                down: matches!(event, Event::MouseDown(_)),
                shift: mouse.modifiers.contains(crate::plat_ui::event::Modifiers::SHIFT),
            },
            Event::MouseWheel { notches, .. } => DeviceEvent::MouseWheel(*notches),
            Event::FocusLost => DeviceEvent::FocusLost,
            _ => return None,
        })
    }

    /// The device event of a recorded event's type number and fields (`None` for a type the devices ignore). Only
    /// the fields of the event's type are read.
    #[cfg(test)]
    pub(crate) fn from_platform(kind: u32, scan_code: u32, dx: i32, dy: i32, button: u32, wheel: f32) -> Option<Self> {
        Some(match kind {
            event::KEY_DOWN | event::KEY_UP => DeviceEvent::Key { scan_code, down: kind == event::KEY_DOWN },
            event::MOUSE_MOVE => DeviceEvent::MouseMove { dx, dy },
            event::MOUSE_DOWN | event::MOUSE_UP => {
                DeviceEvent::MouseButton { button, down: kind == event::MOUSE_DOWN, shift: false }
            }
            event::MOUSE_WHEEL => DeviceEvent::MouseWheel(wheel),
            event::FOCUS_LOST => DeviceEvent::FocusLost,
            _ => return None,
        })
    }
}

/// One window event as `ISHandleEvent` gets it: buttons map to DirectInput's order (0 left, 1 right, 2 middle,
/// 3 side), the wheel to `WHEEL_DELTA` (120 a notch).
pub fn handle_event(keyboard: Option<&Device>, mouse: Option<&Device>, event: DeviceEvent) {
    match event {
        DeviceEvent::Key { scan_code, down } => {
            if let Some(k) = keyboard {
                k.key(scan_code, down);
            }
        }
        DeviceEvent::MouseMove { dx, dy } => {
            if let Some(m) = mouse {
                m.mouse_move(dx, dy);
            }
        }
        DeviceEvent::MouseButton { button, down, shift } => {
            const BUTTONS: [u32; 6] = [4, 0, 2, 1, 3, 4];
            let b = if button < 6 { BUTTONS[button as usize] } else { 4 };
            if let Some(m) = mouse {
                m.button_event(b, down, shift);
            }
        }
        DeviceEvent::MouseWheel(wheel) => {
            if let Some(m) = mouse {
                m.mouse_wheel(lrintf_long(wheel * 120.0));
            }
        }
        DeviceEvent::FocusLost => {
            if let Some(k) = keyboard {
                for i in 1..256 {
                    k.key(i, false);
                }
            }
            if let Some(m) = mouse {
                for i in 0..4 {
                    m.mouse_button(i, false);
                }
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn buffer_overflows_once() {
        let d = Device::new();
        d.acquire();
        for _ in 0..300 {
            d.mouse_move(1, 0);
        }
        let mut out = [InputRecord::default(); 300];
        assert_eq!(d.read_records(Some(&mut out), 300), Ok(RecordsRead { count: 256, overflowed: true }));
        assert_eq!(d.read_records(Some(&mut out), 300), Ok(RecordsRead { count: 0, overflowed: false }));
        assert_eq!(d.mouse_state().unwrap().x, 300);
        assert_eq!(d.mouse_state().unwrap().x, 0);
    }

    #[test]
    fn keys_change_unacquired_but_record_nothing() {
        let d = Device::new();
        d.key(0x1d, true);
        d.key(0x100, true);
        d.key(0, true);
        d.acquire();
        let keys = d.key_state().unwrap();
        assert_eq!(keys[0x1d], 0x80);
        assert_eq!(keys.iter().filter(|&&k| k != 0).count(), 1);
        assert_eq!(d.read_records(None, 10), Ok(RecordsRead { count: 0, overflowed: false }));
        d.key(0x1d, true); // no change: no record
        d.key(0x1d, false);
        let mut out = [InputRecord::default(); 4];
        assert_eq!(d.read_records(Some(&mut out), 4).unwrap().count, 1);
        assert_eq!(out[0], InputRecord { offset: 0x1d, data: 0, shift: false });
    }

    #[test]
    fn not_acquired_reads() {
        let d = Device::new();
        assert_eq!(d.key_state(), Err(NotAcquired));
        assert_eq!(d.mouse_state(), Err(NotAcquired));
        assert_eq!(d.read_records(None, 5), Err(NotAcquired));
    }

    #[test]
    fn window_events_become_device_events() {
        use crate::plat_ui::event::{Event, KeyEvent, Modifiers, MouseButton, MouseButtonEvent};
        let modifiers = Modifiers::SHIFT;
        let key = KeyEvent { scan_code: 0x1e, virtual_key: 0x41, modifiers, repeat: false };
        let right = MouseButtonEvent { x: 1, y: 2, button: MouseButton::Right, clicks: 1, modifiers };
        for (event, expected) in [
            (Event::KeyDown(key), Some(DeviceEvent::Key { scan_code: 0x1e, down: true })),
            (Event::KeyUp(key), Some(DeviceEvent::Key { scan_code: 0x1e, down: false })),
            (Event::MouseMove { x: 5, y: 6, dx: -3, dy: 4, modifiers }, Some(DeviceEvent::MouseMove { dx: -3, dy: 4 })),
            (Event::MouseDown(right), Some(DeviceEvent::MouseButton { button: 3, down: true, shift: true })),
            (Event::MouseUp(right), Some(DeviceEvent::MouseButton { button: 3, down: false, shift: true })),
            (Event::MouseWheel { x: 0, y: 0, notches: -1.5, modifiers }, Some(DeviceEvent::MouseWheel(-1.5))),
            (Event::FocusLost, Some(DeviceEvent::FocusLost)),
            (Event::FocusGained, None),
            (Event::Text("a".into()), None),
        ] {
            assert_eq!(DeviceEvent::from_window_event(&event), expected, "{event:?}");
        }
    }

    #[test]
    fn events_map_buttons_and_wheel() {
        let k = Device::new();
        let m = Device::new();
        m.acquire();
        handle_event(Some(&k), Some(&m), DeviceEvent::MouseButton { button: 3, down: true, shift: true }); // right -> 1
        handle_event(Some(&k), Some(&m), DeviceEvent::MouseWheel(2.5));
        handle_event(Some(&k), Some(&m), DeviceEvent::MouseWheel(0.0125)); // 1.5 -> 2
        let mut out = [InputRecord::default(); 4];
        assert_eq!(m.read_records(Some(&mut out), 4).unwrap().count, 3);
        assert_eq!(out[0], InputRecord { offset: 13, data: 0x80, shift: true });
        assert_eq!(out[1], InputRecord { offset: 8, data: 300, shift: false });
        assert_eq!(out[2], InputRecord { offset: 8, data: 2, shift: false });
        handle_event(Some(&k), Some(&m), DeviceEvent::FocusLost);
        assert_eq!(m.read_records(Some(&mut out), 4).unwrap().count, 1);
        assert_eq!(out[0], InputRecord { offset: 13, data: 0, shift: false });
    }

    #[test]
    fn lrintf_out_of_range_is_indefinite() {
        assert_eq!(lrintf_long(2.5), 2);
        assert_eq!(lrintf_long(-0.5), 0);
        assert_eq!(lrintf_long(f32::INFINITY), i32::MIN);
        assert_eq!(lrintf_long(f32::NAN), i32::MIN);
    }
}
