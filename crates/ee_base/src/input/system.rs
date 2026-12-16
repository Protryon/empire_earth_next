//! The system input devices: the two device buffers the window thread fills, and the system keyboard and mouse that
//! the game threads read (`ISInitialize`, `ISShutdown`, `gISKeyboard`, `gISMouse`). The platform owns the active
//! window; headless sessions skip relative pointer mode entirely.
//!
//! The order of every call is the original's: the delay, the shutdown registration, the devices, the keyboard
//! (resumed at the clock's time), the window's pointer into relative mode and out again around the mouse's creation
//! (the original constructor resumed and suspended it); at shutdown the mouse suspended (relative mode off after it)
//! and destroyed, then the keyboard, then the devices.
//!
//! Locks: a keyboard or mouse call holds that object's lock and, inside it, its device's slot (shared) and the
//! device's own; the window thread's events take the two slots (shared) and a device's lock. [`initialize`] and
//! [`shutdown`] take one slot at a time, exclusively, and nothing else: a shutdown waits for the calls that are using
//! a device instead of freeing it under them.

use super::devices::{Keyboard, Mouse};
use super::{Device, DeviceEvent};
use std::sync::atomic::{AtomicBool, AtomicU32, Ordering};
use std::sync::{Mutex, MutexGuard, RwLock, RwLockReadGuard};

/// A system device's slot: empty before [`initialize`] and after [`shutdown`].
type Slot = RwLock<Option<Device>>;

static KEYBOARD_DEVICE: Slot = RwLock::new(None);
static MOUSE_DEVICE: Slot = RwLock::new(None);

/// The system keyboard's and mouse's state: present between their creation and destruction.
static KEYBOARD: Mutex<Option<Keyboard>> = Mutex::new(None);
static MOUSE: Mutex<Option<Mouse>> = Mutex::new(None);

/// The double-press delay in ms (`gDoublePressTimeDelta`, 250 by default; the keys add 200).
static DOUBLE_PRESS_DELAY: AtomicU32 = AtomicU32::new(250);

/// Relative mode applies only to the platform's current game window.
static HAS_WINDOW: AtomicBool = AtomicBool::new(false);

fn delay() -> u32 {
    DOUBLE_PRESS_DELAY.load(Ordering::Relaxed)
}

fn now() -> u32 {
    crate::time::current_time()
}

/// The system device of a slot (`.as_ref()`: None without one), kept alive while the guard is held. The slots were
/// raw pointers once, and a shutdown on one thread freed the device a call on another thread was writing to: the
/// test binary's heap corruption (PORT_LEARNINGS "The ee_base heap corruption").
fn device(slot: &'static Slot) -> RwLockReadGuard<'static, Option<Device>> {
    slot.read().unwrap_or_else(|e| e.into_inner())
}

pub(super) fn keyboard_lock() -> MutexGuard<'static, Option<Keyboard>> {
    KEYBOARD.lock().unwrap_or_else(|e| e.into_inner())
}

pub(super) fn mouse_lock() -> MutexGuard<'static, Option<Mouse>> {
    MOUSE.lock().unwrap_or_else(|e| e.into_inner())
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
    RELATIVE_CALLS.lock().unwrap().push(relative);
}

fn set_relative(relative: bool) {
    if HAS_WINDOW.load(Ordering::Acquire) {
        set_mouse_relative(relative);
    }
}

/// Serialises the tests that use the system devices, keyboard and mouse (one set a process, as in the game).
/// Without it each created, replaced and shut down what the other was reading.
#[cfg(test)]
pub(crate) fn test_system() -> MutexGuard<'static, ()> {
    static LOCK: Mutex<()> = Mutex::new(());
    LOCK.lock().unwrap_or_else(|e| e.into_inner())
}

/// The keys' names (UTF-8, up to the strings' terminator) from the resource strings `first_id`, `first_id + 1`, ...
/// (`ISInitialize`'s loop over `UResourceFile::GetString`): a string the table lacks records native error 1814 and
/// keeps the name before it (the loop's one string, empty at first).
pub fn key_names(first_id: u32) -> Vec<Vec<u8>> {
    let mut name = Vec::new();
    (0..super::devices::KEY_CODES.len() as u32)
        .map(|i| {
            match crate::util::strings::resource_string_for_get((i + first_id) as u16) {
                Some(mut text) => {
                    text.truncate(text.iter().position(|&b| b == 0).unwrap_or(text.len()));
                    name = text;
                }
                None => {
                    crate::error::record_native_error(1814);
                }
            }
            name.clone()
        })
        .collect()
}

/// Sets the longest time between two presses of a double press (`ISSetDoublePressTimeDelta`).
pub fn set_double_press_delay(delay_ms: u32) {
    DOUBLE_PRESS_DELAY.store(delay_ms, Ordering::Relaxed);
}

/// Creates both system devices; a second call keeps the first ones.
fn create_devices() {
    for slot in [&KEYBOARD_DEVICE, &MOUSE_DEVICE] {
        slot.write().unwrap_or_else(|e| e.into_inner()).get_or_insert_with(Device::new);
    }
}

/// Destroys both system devices. A call that is using a device on another thread (the window thread inside
/// [`handle_event`]) finishes first.
fn destroy_devices() {
    for slot in [&KEYBOARD_DEVICE, &MOUSE_DEVICE] {
        let old = slot.write().unwrap_or_else(|e| e.into_inner()).take();
        drop(old); // outside the slot's lock
    }
}

/// Creates the system keyboard on its device (`ISKeyboard`'s constructor): `names` holds one name per key code, or
/// `None` for the English table. A second call replaces it.
fn create_keyboard(names: Option<&[Vec<u8>]>, time: u32) {
    let k = Keyboard::new(names, device(&KEYBOARD_DEVICE).as_ref(), time, delay());
    *keyboard_lock() = Some(k);
}

/// Creates the system mouse on its device (`ISMouse`'s constructor, without the window's relative mode). A second
/// call replaces it.
fn create_mouse() {
    let m = Mouse::new(device(&MOUSE_DEVICE).as_ref());
    *mouse_lock() = Some(m);
}

/// `ISInitialize`: the devices, the system keyboard and the system mouse. `key_names_from` names the keys from the
/// resource strings starting at that id ([`key_names`]; `None`: the English table); `has_window` lets the mouse take
/// the window's pointer into relative mode. [`shutdown`] is registered to run at the game's shutdown.
pub fn initialize(has_window: bool, key_names_from: Option<u32>, double_press_delay: u32) {
    let names = key_names_from.map(key_names);
    set_double_press_delay(double_press_delay);
    crate::util::system::register_shutdown(|_forced| shutdown());
    create_devices();
    create_keyboard(names.as_deref(), now());
    HAS_WINDOW.store(has_window, Ordering::Release);
    set_relative(true);
    create_mouse();
    set_relative(false);
}

/// `ISShutdown`: the mouse and the keyboard suspended and destroyed, then the devices. Without them only the
/// devices go.
pub fn shutdown() {
    if let Some(m) = mouse() {
        m.suspend();
    }
    *mouse_lock() = None;
    if let Some(k) = keyboard() {
        k.suspend();
    }
    *keyboard_lock() = None;
    HAS_WINDOW.store(false, Ordering::Release);
    destroy_devices();
}

/// `ISHandleEvent`: a window event into the system devices (the window thread's call).
pub fn handle_event(event: DeviceEvent) {
    let (keyboard, mouse) = (device(&KEYBOARD_DEVICE), device(&MOUSE_DEVICE));
    super::handle_event(keyboard.as_ref(), mouse.as_ref(), event);
}

/// The system keyboard (`gISKeyboard`), `None` outside [`initialize`]..[`shutdown`].
pub fn keyboard() -> Option<SystemKeyboard> {
    keyboard_lock().is_some().then_some(SystemKeyboard { _private: () })
}

/// The system mouse (`gISMouse`), `None` outside [`initialize`]..[`shutdown`].
pub fn mouse() -> Option<SystemMouse> {
    mouse_lock().is_some().then_some(SystemMouse { _private: () })
}

/// The modifiers the system keyboard holds (1 Shift, 2 Control, 4 Alt): 0 without a keyboard.
pub fn keyboard_modifiers() -> u32 {
    keyboard_lock().as_ref().map_or(0, |kb| kb.modifiers())
}

/// The system keyboard (`ISKeyboard`). A keyboard destroyed after the handle was taken reads as nothing held, and
/// its calls do nothing.
#[derive(Clone, Copy, Debug)]
pub struct SystemKeyboard {
    _private: (),
}

impl SystemKeyboard {
    fn with(self, f: impl FnOnce(&mut Keyboard)) {
        if let Some(kb) = keyboard_lock().as_mut() {
            f(kb);
        }
    }

    /// `GetModifierState`: the modifiers held (1 Shift, 2 Control, 4 Alt).
    pub fn modifiers(self) -> u32 {
        keyboard_modifiers()
    }

    /// `GetShouldUpdate`: events were read, or a key is or was held.
    pub fn should_update(self) -> bool {
        keyboard_lock().as_ref().is_some_and(|kb| kb.should_update())
    }

    /// `Refresh` at `time` (`TMGetTime`).
    pub fn refresh_at(self, time: u32) {
        self.with(|kb| kb.refresh(device(&KEYBOARD_DEVICE).as_ref(), time, delay()));
    }

    /// `Refresh` at the clock's time.
    pub fn refresh(self) {
        self.refresh_at(now());
    }

    /// `Resume` at `time`: the device acquired and the whole state read again.
    pub fn resume_at(self, time: u32) {
        self.with(|kb| kb.resume(device(&KEYBOARD_DEVICE).as_ref(), time, delay()));
    }

    /// `Resume` at the clock's time.
    pub fn resume(self) {
        self.resume_at(now());
    }

    /// `Suspend`: the device's events no longer buffered.
    pub fn suspend(self) {
        self.with(|kb| kb.suspend(device(&KEYBOARD_DEVICE).as_ref()));
    }
}

/// The system mouse (`ISMouse`). A mouse destroyed after the handle was taken reads as nothing held, and its calls
/// do nothing.
#[derive(Clone, Copy, Debug)]
pub struct SystemMouse {
    _private: (),
}

impl SystemMouse {
    fn with(self, f: impl FnOnce(&mut Mouse)) {
        if let Some(ms) = mouse_lock().as_mut() {
            f(ms);
        }
    }

    /// `GetShouldUpdate`: events were read, a button changed or the mouse moved.
    pub fn should_update(self) -> bool {
        mouse_lock().as_ref().is_some_and(|ms| ms.should_update())
    }

    /// `Refresh` at `time` (`TMGetTime`).
    pub fn refresh_at(self, time: u32) {
        self.with(|ms| ms.refresh(device(&MOUSE_DEVICE).as_ref(), time, delay()));
    }

    /// `Refresh` at the clock's time.
    pub fn refresh(self) {
        self.refresh_at(now());
    }

    /// `RefreshXY`: the motion since the last read.
    pub fn refresh_xy(self) {
        self.with(|ms| ms.refresh_xy(device(&MOUSE_DEVICE).as_ref()));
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
        self.with(|ms| ms.resume(device(&MOUSE_DEVICE).as_ref()));
    }

    fn suspend_device(self) {
        self.with(|ms| ms.suspend(device(&MOUSE_DEVICE).as_ref()));
    }

    /// `SetUseBufferedMovement`: false keeps the motion at zero.
    pub fn set_use_buffered_movement(self, used: bool) {
        self.with(|ms| ms.set_use_buffered_movement(used));
    }
}

#[cfg(test)]
#[path = "system_tests.rs"]
mod tests;
