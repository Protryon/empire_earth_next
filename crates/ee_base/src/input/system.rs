//! The system input devices: the two device buffers the window thread fills, and the system keyboard and mouse that
//! the game threads read (`ISInitialize`, `ISShutdown`, `gISKeyboard`, `gISMouse`). The platform owns the active
//! window; headless sessions skip relative pointer mode entirely.
//!
//! The order of every call is the original's: the delay, the shutdown registration, the devices, the keyboard
//! (resumed at the clock's time), the window's pointer into relative mode and out again around the mouse's creation
//! (the original constructor resumed and suspended it); at shutdown the mouse suspended (relative mode off after it)
//! and destroyed, then the keyboard, then the devices.
//!
//! One lock holds all of it, and every call takes it once: it reads or changes the values under it and calls nothing
//! that could take another lock or wait. So a shutdown waits for the call that is using a device instead of freeing it
//! under it (PORT_LEARNINGS "The ee_base heap corruption"). The window's pointer mode changes without the lock.

use super::devices::{KeyState, Keyboard, Mouse};
use super::{Device, DeviceEvent};
use parking_lot::Mutex;

/// The system devices, and the keyboard and mouse that read them.
struct System {
    keyboard_device: Device,
    mouse_device: Device,
    keyboard: Keyboard,
    mouse: Mouse,
    /// Relative mode applies only to the platform's current game window.
    has_window: bool,
    /// The double-press delay in ms (`gDoublePressTimeDelta`; the keys add 200).
    double_press_delay: u32,
}

/// Which device button is the left one. It outlives the devices.
pub(super) struct Orientation {
    pub(super) left_handed: bool,
    pub(super) swapped: bool,
}

struct Input {
    /// Present between [`initialize`] and [`shutdown`].
    system: Option<System>,
    orientation: Orientation,
}

/// The window's pump fills the devices and every game thread reads them through entities that name no system, as
/// there is one keyboard and one mouse.
static INPUT: Mutex<Input> =
    Mutex::new(Input { system: None, orientation: Orientation { left_handed: false, swapped: false } });

/// Runs `body` on the system, or not at all without one. `body` must not call the input system: the lock is held.
fn with_system<R>(body: impl FnOnce(&mut System) -> R) -> Option<R> {
    INPUT.lock().system.as_mut().map(body)
}

/// Reads the system keyboard: `None` without one.
pub(super) fn with_keyboard<R>(read: impl FnOnce(&Keyboard) -> R) -> Option<R> {
    with_system(|system| read(&system.keyboard))
}

/// Reads the system mouse: `None` without one.
pub(super) fn with_mouse<R>(read: impl FnOnce(&Mouse) -> R) -> Option<R> {
    with_system(|system| read(&system.mouse))
}

pub(super) fn with_orientation<R>(body: impl FnOnce(&mut Orientation) -> R) -> R {
    body(&mut INPUT.lock().orientation)
}

fn now() -> u32 {
    crate::time::current_time()
}

#[cfg(not(test))]
fn set_mouse_relative(relative: bool) {
    // Raw motion still arrives when the pointer cannot be confined.
    let _ = crate::plat_winit::set_mouse_relative(relative);
}

/// The test build's window layer: records the calls.
#[cfg(test)]
pub(crate) static RELATIVE_CALLS: Mutex<Vec<bool>> = Mutex::new(Vec::new());
#[cfg(test)]
fn set_mouse_relative(relative: bool) {
    RELATIVE_CALLS.lock().push(relative);
}

/// The window's pointer into or out of relative mode, when the system has a window.
fn set_relative(relative: bool) {
    let has_window = with_system(|system| system.has_window);
    if has_window == Some(true) {
        set_mouse_relative(relative);
    }
}

/// Serialises the tests that use the system devices, keyboard and mouse (one set a process, as in the game).
/// Without it each created, replaced and shut down what the other was reading.
#[cfg(test)]
pub(crate) fn test_system() -> parking_lot::MutexGuard<'static, ()> {
    static LOCK: Mutex<()> = Mutex::new(());
    LOCK.lock()
}

/// The keys' names (UTF-8, up to the strings' terminator) from the resource strings `first_id`, `first_id + 1`, ...
/// (`ISInitialize`'s loop over `UResourceFile::GetString`): a string the table lacks records native error 1814 and
/// keeps the name before it (the loop's one string, empty at first).
pub fn key_names(first_id: u32) -> Vec<Vec<u8>> {
    let mut name = Vec::new();
    (0..super::devices::KEY_CODES.len() as u32)
        .map(|i| {
            if let Some(mut text) = crate::util::strings::resource_string_for_get((i + first_id) as u16) {
                text.truncate(text.iter().position(|&b| b == 0).unwrap_or(text.len()));
                name = text;
            }
            name.clone()
        })
        .collect()
}

/// `ISInitialize`: the devices, the system keyboard and the system mouse; a second call replaces them.
/// `key_names_from` names the keys from the resource strings starting at that id ([`key_names`]; `None`: the English
/// table); `has_window` lets the mouse take the window's pointer into relative mode; `double_press_delay` is the
/// longest time in ms between two presses of a double press. The game's shutdown calls [`shutdown`].
pub fn initialize(has_window: bool, key_names_from: Option<u32>, double_press_delay: u32) {
    let names = key_names_from.map(key_names);
    let (mut keyboard_device, mut mouse_device) = (Device::new(), Device::new());
    let keyboard = Keyboard::new(names.as_deref(), Some(&mut keyboard_device), now(), double_press_delay);
    if has_window {
        set_mouse_relative(true);
    }
    let mouse = Mouse::new(Some(&mut mouse_device));
    if has_window {
        set_mouse_relative(false);
    }
    let system = System { keyboard_device, mouse_device, keyboard, mouse, has_window, double_press_delay };
    INPUT.lock().system = Some(system);
}

/// `ISShutdown`: the mouse and the keyboard suspended and destroyed with their devices. A call that is using a device
/// on another thread (the pump inside [`handle_event`]) finishes first.
pub fn shutdown() {
    if let Some(m) = mouse() {
        m.suspend();
    }
    if let Some(k) = keyboard() {
        k.suspend();
    }
    INPUT.lock().system = None;
}

/// `ISHandleEvent`: a window event into the system devices (the pump's call).
pub fn handle_event(event: DeviceEvent) {
    with_system(|system| {
        super::handle_event(Some(&mut system.keyboard_device), Some(&mut system.mouse_device), event);
    });
}

/// Test the named key and read both transition bits under one device lock.
/// Missing keys and a keyboard outside its lifetime give no sample.
pub fn key_state(key: crate::lle_enums::KeyCode) -> Option<KeyState> {
    with_keyboard(|keyboard| keyboard.state(key)).flatten()
}

/// The system keyboard (`gISKeyboard`), `None` outside [`initialize`]..[`shutdown`].
pub fn keyboard() -> Option<SystemKeyboard> {
    with_system(|_| SystemKeyboard { _private: () })
}

/// The system mouse (`gISMouse`), `None` outside [`initialize`]..[`shutdown`].
pub fn mouse() -> Option<SystemMouse> {
    with_system(|_| SystemMouse { _private: () })
}

/// The modifiers the system keyboard holds (1 Shift, 2 Control, 4 Alt): 0 without a keyboard.
pub fn keyboard_modifiers() -> u32 {
    with_keyboard(Keyboard::modifiers).unwrap_or(0)
}

/// The system keyboard (`ISKeyboard`). A keyboard destroyed after the handle was taken reads as nothing held, and
/// its calls do nothing.
#[derive(Clone, Copy, Debug)]
pub struct SystemKeyboard {
    _private: (),
}

impl SystemKeyboard {
    fn with(self, f: impl FnOnce(&mut Keyboard, &mut Device, u32)) {
        with_system(|system| f(&mut system.keyboard, &mut system.keyboard_device, system.double_press_delay));
    }

    /// `GetModifierState`: the modifiers held (1 Shift, 2 Control, 4 Alt).
    pub fn modifiers(self) -> u32 {
        keyboard_modifiers()
    }

    /// `GetShouldUpdate`: events were read, or a key is or was held.
    pub fn should_update(self) -> bool {
        with_keyboard(Keyboard::should_update).unwrap_or(false)
    }

    /// `Refresh` at `time` (`TMGetTime`).
    pub fn refresh_at(self, time: u32) {
        self.with(|kb, device, delay| kb.refresh(Some(device), time, delay));
    }

    /// `Refresh` at the clock's time.
    pub fn refresh(self) {
        self.refresh_at(now());
    }

    /// `Resume` at `time`: the device acquired and the whole state read again.
    pub fn resume_at(self, time: u32) {
        self.with(|kb, device, delay| kb.resume(Some(device), time, delay));
    }

    /// `Resume` at the clock's time.
    pub fn resume(self) {
        self.resume_at(now());
    }

    /// `Suspend`: the device's events no longer buffered.
    pub fn suspend(self) {
        self.with(|kb, device, _| kb.suspend(Some(device)));
    }
}

/// The system mouse (`ISMouse`). A mouse destroyed after the handle was taken reads as nothing held, and its calls
/// do nothing.
#[derive(Clone, Copy, Debug)]
pub struct SystemMouse {
    _private: (),
}

impl SystemMouse {
    fn with(self, f: impl FnOnce(&mut Mouse, &mut Device, u32)) {
        with_system(|system| f(&mut system.mouse, &mut system.mouse_device, system.double_press_delay));
    }

    /// `GetShouldUpdate`: events were read, a button changed or the mouse moved.
    pub fn should_update(self) -> bool {
        with_mouse(Mouse::should_update).unwrap_or(false)
    }

    /// `Refresh` at `time` (`TMGetTime`).
    pub fn refresh_at(self, time: u32) {
        self.with(|ms, device, delay| ms.refresh(Some(device), time, delay));
    }

    /// `Refresh` at the clock's time.
    pub fn refresh(self) {
        self.refresh_at(now());
    }

    /// `RefreshXY`: the motion since the last read.
    pub fn refresh_xy(self) {
        self.with(|ms, device, _| ms.refresh_xy(Some(device)));
    }

    /// `Resume`: the window's pointer into relative mode, then the device acquired and the state read again.
    pub fn resume(self) {
        set_relative(true);
        self.resume_device();
    }

    /// `Suspend`: the device released, then the window's pointer out of relative mode.
    pub fn suspend(self) {
        self.suspend_device();
        set_relative(false);
    }

    fn resume_device(self) {
        self.with(|ms, device, _| ms.resume(Some(device)));
    }

    fn suspend_device(self) {
        self.with(|ms, device, _| {
            ms.suspend(Some(device));
            ms.let_go();
        });
    }

    /// Whether the mouse is suspended (the window lost the focus): its events are dropped until it resumes.
    pub fn is_suspended(self) -> bool {
        with_mouse(Mouse::is_suspended).unwrap_or(false)
    }

    /// `SetUseBufferedMovement`: false keeps the motion at zero.
    pub fn set_use_buffered_movement(self, used: bool) {
        self.with(|ms, _, _| ms.set_use_buffered_movement(used));
    }
}

#[cfg(test)]
#[path = "system_tests.rs"]
mod tests;
