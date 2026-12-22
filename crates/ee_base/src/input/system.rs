//! The system input devices: the two device buffers the window thread fills, and the system keyboard and mouse that
//! the game threads read (`ISInitialize`, `ISShutdown`, `gISKeyboard`, `gISMouse`). The platform owns the active
//! window; headless sessions skip relative pointer mode entirely.
//!
//! The order of every call is the original's: the delay, the shutdown registration, the devices, the keyboard
//! (resumed at the clock's time), the window's pointer into relative mode and out again around the mouse's creation
//! (the original constructor resumed and suspended it); at shutdown the mouse suspended (relative mode off after it)
//! and destroyed, then the keyboard, then the devices.
//!
//! Locks: a call shares the system, then takes the keyboard's or the mouse's state and, inside it, its device's own
//! lock; the window thread's events share the system and take a device's lock. [`initialize`] and [`shutdown`] take
//! the system exclusively and nothing else, so a shutdown waits for the calls that are using a device instead of
//! freeing it under them (PORT_LEARNINGS "The ee_base heap corruption"). The window's pointer mode changes with none
//! of these held.

use super::devices::{Keyboard, Mouse};
use super::{Device, DeviceEvent};
use parking_lot::{MappedRwLockReadGuard, Mutex, RwLock, RwLockReadGuard};

/// The system devices, and the keyboard and mouse that read them.
struct System {
    keyboard_device: Device,
    mouse_device: Device,
    keyboard: Mutex<Keyboard>,
    mouse: Mutex<Mouse>,
    /// Relative mode applies only to the platform's current game window.
    has_window: bool,
    /// The double-press delay in ms (`gDoublePressTimeDelta`; the keys add 200).
    double_press_delay: u32,
}

/// Present between [`initialize`] and [`shutdown`]. The window's thread fills the devices and every game thread reads
/// them through entities that name no system, as there is one keyboard and one mouse.
static SYSTEM: RwLock<Option<System>> = RwLock::new(None);

fn system() -> Option<MappedRwLockReadGuard<'static, System>> {
    RwLockReadGuard::try_map(SYSTEM.read(), Option::as_ref).ok()
}

/// Reads the system keyboard: `None` without one.
pub(super) fn with_keyboard<R>(read: impl FnOnce(&Keyboard) -> R) -> Option<R> {
    system().map(|system| read(&system.keyboard.lock()))
}

/// Reads the system mouse: `None` without one.
pub(super) fn with_mouse<R>(read: impl FnOnce(&Mouse) -> R) -> Option<R> {
    system().map(|system| read(&system.mouse.lock()))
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
    if system().is_some_and(|system| system.has_window) {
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
/// longest time in ms between two presses of a double press. [`shutdown`] is registered to run at the game's shutdown.
pub fn initialize(has_window: bool, key_names_from: Option<u32>, double_press_delay: u32) {
    let names = key_names_from.map(key_names);
    crate::util::system::register_shutdown(|_forced| shutdown());
    let (keyboard_device, mouse_device) = (Device::new(), Device::new());
    let keyboard = Keyboard::new(names.as_deref(), Some(&keyboard_device), now(), double_press_delay);
    if has_window {
        set_mouse_relative(true);
    }
    let mouse = Mouse::new(Some(&mouse_device));
    if has_window {
        set_mouse_relative(false);
    }
    *SYSTEM.write() = Some(System {
        keyboard_device,
        mouse_device,
        keyboard: Mutex::new(keyboard),
        mouse: Mutex::new(mouse),
        has_window,
        double_press_delay,
    });
}

/// `ISShutdown`: the mouse and the keyboard suspended and destroyed with their devices. A call that is using a device
/// on another thread (the window thread inside [`handle_event`]) finishes first.
pub fn shutdown() {
    if let Some(m) = mouse() {
        m.suspend();
    }
    if let Some(k) = keyboard() {
        k.suspend();
    }
    *SYSTEM.write() = None;
}

/// `ISHandleEvent`: a window event into the system devices (the window thread's call).
pub fn handle_event(event: DeviceEvent) {
    if let Some(system) = system() {
        super::handle_event(Some(&system.keyboard_device), Some(&system.mouse_device), event);
    }
}

/// The system keyboard (`gISKeyboard`), `None` outside [`initialize`]..[`shutdown`].
pub fn keyboard() -> Option<SystemKeyboard> {
    system().map(|_| SystemKeyboard { _private: () })
}

/// The system mouse (`gISMouse`), `None` outside [`initialize`]..[`shutdown`].
pub fn mouse() -> Option<SystemMouse> {
    system().map(|_| SystemMouse { _private: () })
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
    fn with(self, f: impl FnOnce(&mut Keyboard, &System)) {
        if let Some(system) = system() {
            f(&mut system.keyboard.lock(), &system);
        }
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
        self.with(|kb, system| kb.refresh(Some(&system.keyboard_device), time, system.double_press_delay));
    }

    /// `Refresh` at the clock's time.
    pub fn refresh(self) {
        self.refresh_at(now());
    }

    /// `Resume` at `time`: the device acquired and the whole state read again.
    pub fn resume_at(self, time: u32) {
        self.with(|kb, system| kb.resume(Some(&system.keyboard_device), time, system.double_press_delay));
    }

    /// `Resume` at the clock's time.
    pub fn resume(self) {
        self.resume_at(now());
    }

    /// `Suspend`: the device's events no longer buffered.
    pub fn suspend(self) {
        self.with(|kb, system| kb.suspend(Some(&system.keyboard_device)));
    }
}

/// The system mouse (`ISMouse`). A mouse destroyed after the handle was taken reads as nothing held, and its calls
/// do nothing.
#[derive(Clone, Copy, Debug)]
pub struct SystemMouse {
    _private: (),
}

impl SystemMouse {
    fn with(self, f: impl FnOnce(&mut Mouse, &System)) {
        if let Some(system) = system() {
            f(&mut system.mouse.lock(), &system);
        }
    }

    /// `GetShouldUpdate`: events were read, a button changed or the mouse moved.
    pub fn should_update(self) -> bool {
        with_mouse(Mouse::should_update).unwrap_or(false)
    }

    /// `Refresh` at `time` (`TMGetTime`).
    pub fn refresh_at(self, time: u32) {
        self.with(|ms, system| ms.refresh(Some(&system.mouse_device), time, system.double_press_delay));
    }

    /// `Refresh` at the clock's time.
    pub fn refresh(self) {
        self.refresh_at(now());
    }

    /// `RefreshXY`: the motion since the last read.
    pub fn refresh_xy(self) {
        self.with(|ms, system| ms.refresh_xy(Some(&system.mouse_device)));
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
        self.with(|ms, system| ms.resume(Some(&system.mouse_device)));
    }

    fn suspend_device(self) {
        self.with(|ms, system| ms.suspend(Some(&system.mouse_device)));
    }

    /// `SetUseBufferedMovement`: false keeps the motion at zero.
    pub fn set_use_buffered_movement(self, used: bool) {
        self.with(|ms, _| ms.set_use_buffered_movement(used));
    }
}

#[cfg(test)]
#[path = "system_tests.rs"]
mod tests;
