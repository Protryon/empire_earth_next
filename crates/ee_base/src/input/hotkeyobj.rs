//! Live keyboard shortcuts, their event slots and the database table. Each handle names an Arc owned by
//! the input registry until destruction. Lookups clone the Arc before invoking any event or keyboard code.
//! The host supplies the keyboard and event operations used by both database keys and form-local copies.

use std::collections::BTreeMap;
use std::sync::{Arc, Mutex};

use super::hotkey::{
    self, CreateHost, EventCall, EventSlotHost, FireHost, HotKey, HotKeyEvent, KeysHost, ScanCode, KEY_SLOT,
};

/// Operations on the keyboard and the attached events. Numeric values are the original replay trace IDs.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
#[repr(u32)]
pub enum HotKeyOp {
    /// *Pure*: entity `a`'s `GetValue()`.
    HkValue = 570,
    /// *Pure*: entity `a`'s `JustDoublePressed()`.
    HkDoublePressed = 571,
    /// *Pure*: entity `a`'s `JustPressed()`.
    HkJustPressed = 572,
    /// *Pure*: entity `a`'s `JustUnpressed()`.
    HkJustUnpressed = 573,
    /// *Pure*: `gISKeyboard->GetModifierState()`.
    HkKeyboardState = 574,
    /// *Pure*: `ISKeyboard::ComputeModifierState(a)`.
    HkModifierState = 575,
    /// *Pure*: entity `a`'s `GetIndex()`.
    HkKeyIndex = 576,
    /// *Pure*: the entity `gISKeyboard->GetEntity(a, ...)` gives (NULL for a code without a key).
    HkEntity = 577,
    /// Event `a`'s `Uninitialize()` (b 0), `Dereference()` (1), `Reference()` (2) or `Initialize()` (3).
    HkEventCall = 578,
    /// Event `a`'s `ProcessEvent(the form, this hot key)`.
    HkProcess = 579,
    /// *Pure*: `gISKeyboard->GetEntity(a, ...)`'s result.
    HkEntityResult = 582,
}

use HotKeyOp as Op;
pub type HotKeyHost = fn(HotKey, HotKeyOp, isize, isize) -> isize;

static LIVE: Mutex<BTreeMap<HotKey, HotKeyRef>> = Mutex::new(BTreeMap::new());

fn register(key: HotKeyRef) -> HotKey {
    let handle = key.handle();
    LIVE.lock().unwrap_or_else(|e| e.into_inner()).insert(handle, key);
    handle
}

pub fn hotkey(handle: HotKey) -> Option<HotKeyRef> {
    LIVE.lock().unwrap_or_else(|e| e.into_inner()).get(&handle).cloned()
}

/// The display name for a live binding, or no bytes when the shortcut has no named key.
pub fn display_name(handle: HotKey) -> Vec<u8> {
    let Some(key) = hotkey(handle) else { return Vec::new() };
    let (modifiers, key) = {
        let state = key.lock();
        (state.modifiers, state.key)
    };
    super::ffi::shortcut_name(modifiers, key)
}

pub fn hotkey_call(handle: HotKey, call: EeUiHotKeyCall, a: isize, b: isize) -> isize {
    hotkey(handle).map_or(0, |hk| hk.call(call, a, b))
}

#[derive(Debug, Default)]
struct HotKeyState {
    key: usize,
    modifiers: [usize; 3],
    double_pressed: usize,
    just_pressed: usize,
    just_unpressed: usize,
    pressed: usize,
    form: usize,
    modifier_state: u32,
    key_count: u32,
    enabled: bool,
    always_fire: bool,
}

/// A `UIHotKey` object owned by [`HotKeyRef`].
#[derive(Debug)]
pub struct EeUiHotKey {
    host: HotKeyHost,
    st: Mutex<HotKeyState>,
}

/// Shared handle to an [`EeUiHotKey`].
pub type HotKeyRef = Arc<EeUiHotKey>;

/// The inward calls (legacy op dispatcher, being migrated to typed methods on [`EeUiHotKey`]).
#[repr(u32)]
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum EeUiHotKeyCall {
    /// The default constructor's state.
    Init = 1,
    /// The copy constructor `UIHotKey(form b, *(record a))`.
    Copy = 2,
    /// The destructor: the four events released.
    Release = 3,
    /// `Set*Event(b)`: a 0 double-pressed, 1 just-pressed, 2 pressed, 3 just-unpressed (`HotKeyEvent`).
    SetEvent = 4,
    /// `SetModifier(a, slot b)`.
    SetModifier = 5,
    /// `SetKey(a)`.
    SetKey = 6,
    /// `CalculateKeyCount()`.
    CountKeys = 7,
    /// `FireEvents()`.
    FireEvents = 8,
}

impl EeUiHotKey {
    fn lock(&self) -> std::sync::MutexGuard<'_, HotKeyState> {
        self.st.lock().unwrap_or_else(|e| e.into_inner())
    }

    /// Creates a new detached `EeUiHotKey` (unregistered).
    pub fn new_detached(host: HotKeyHost) -> HotKeyRef {
        let hk = Arc::new(Self { host, st: Mutex::new(HotKeyState { enabled: true, ..HotKeyState::default() }) });
        hk.count_keys();
        hk
    }

    /// Creates a new `EeUiHotKey` and registers it in the input registry, returning its handle.
    pub fn create(host: HotKeyHost) -> HotKey {
        let hk = Self::new_detached(host);
        register(hk)
    }

    /// Copies `other` into a new detached `EeUiHotKey` bound to `form`.
    pub fn copy_detached(host: HotKeyHost, other: &EeUiHotKey, form: usize) -> HotKeyRef {
        let (key, modifiers) = {
            let o = other.lock();
            (o.key, o.modifiers)
        };
        let hk = Arc::new(Self { host, st: Mutex::new(HotKeyState { key, modifiers, ..HotKeyState::default() }) });
        for e in
            [HotKeyEvent::DoublePressed, HotKeyEvent::JustPressed, HotKeyEvent::JustUnpressed, HotKeyEvent::Pressed]
        {
            hk.set_event(e, other.event(e));
        }
        let (count, enabled, state, always) = {
            let o = other.lock();
            (o.key_count, o.enabled, o.modifier_state, o.always_fire)
        };
        {
            let mut r = hk.lock();
            r.form = form;
            r.key_count = count;
            r.enabled = enabled;
            r.modifier_state = state;
            r.always_fire = always;
        }
        hk
    }

    /// Copies `other` into a new `EeUiHotKey` registered in the input registry, returning its handle.
    pub fn create_copy(host: HotKeyHost, other: &EeUiHotKey, form: usize) -> HotKey {
        let hk = Self::copy_detached(host, other, form);
        register(hk)
    }

    /// Removes the handle before releasing events that can re-enter the input registry.
    pub fn destroy(handle: HotKey) {
        let removed = LIVE.lock().unwrap_or_else(|e| e.into_inner()).remove(&handle);
        if let Some(hk) = removed {
            hk.release();
        }
    }

    fn handle(&self) -> HotKey {
        HotKey(core::ptr::from_ref(self).addr())
    }

    fn op(&self, op: Op, a: isize, b: isize) -> isize {
        (self.host)(self.handle(), op, a, b)
    }

    fn event(&self, e: HotKeyEvent) -> usize {
        let r = self.lock();
        match e {
            HotKeyEvent::DoublePressed => r.double_pressed,
            HotKeyEvent::JustPressed => r.just_pressed,
            HotKeyEvent::Pressed => r.pressed,
            HotKeyEvent::JustUnpressed => r.just_unpressed,
        }
    }

    /// Sets one of the four event slots, updating event refcounts.
    pub fn set_event(&self, e: HotKeyEvent, event: usize) {
        hotkey::set_event(&mut Slot(self, e), event);
    }

    /// Recomputes `mKeyCount` from the active key and modifier slots.
    pub fn count_keys(&self) {
        let n = {
            let r = self.lock();
            hotkey::key_count(r.key != 0, [r.modifiers[0] != 0, r.modifiers[1] != 0, r.modifiers[2] != 0])
        };
        self.lock().key_count = n;
    }

    /// Releases all four event slots.
    pub fn release(&self) {
        for e in
            [HotKeyEvent::DoublePressed, HotKeyEvent::JustPressed, HotKeyEvent::JustUnpressed, HotKeyEvent::Pressed]
        {
            self.set_event(e, 0);
        }
    }

    /// `SetModifier(key_code, slot)`.
    pub fn set_modifier(&self, key_code: u32, slot: usize) {
        hotkey::set_modifier(&mut SingleKey(self), self.handle(), ScanCode(key_code), slot);
    }

    /// `SetKey(key_code)`.
    pub fn set_key(&self, key_code: u32) {
        SingleKey(self).get_entity(self.handle(), ScanCode(key_code), KEY_SLOT);
        self.count_keys();
    }

    /// `FireEvents()`.
    pub fn fire_events(&self) -> bool {
        hotkey::fire_events(&mut Fire(self))
    }

    pub fn key(&self) -> usize {
        self.lock().key
    }

    pub fn modifiers(&self) -> [usize; 3] {
        self.lock().modifiers
    }

    pub fn modifier(&self, slot: usize) -> usize {
        self.lock().modifiers[slot]
    }

    pub fn form(&self) -> usize {
        self.lock().form
    }

    pub fn set_form(&self, form: usize) {
        self.lock().form = form;
    }

    pub fn enabled(&self) -> bool {
        self.lock().enabled
    }

    pub fn set_enabled(&self, enabled: bool) {
        self.lock().enabled = enabled;
    }

    pub fn always_fire(&self) -> bool {
        self.lock().always_fire
    }

    pub fn set_always_fire(&self, always: bool) {
        self.lock().always_fire = always;
    }

    pub fn key_count(&self) -> u32 {
        self.lock().key_count
    }

    /// Snapshot of all fields for the golden digest test.
    #[cfg(test)]
    pub(crate) fn snapshot(&self) -> (usize, [usize; 3], [usize; 4], usize, u32, u32, bool, bool) {
        let r = self.lock();
        (
            r.key,
            r.modifiers,
            [r.double_pressed, r.just_pressed, r.just_unpressed, r.pressed],
            r.form,
            r.modifier_state,
            r.key_count,
            r.enabled,
            r.always_fire,
        )
    }

    /// One method ([`EeUiHotKeyCall`]).
    pub fn call(&self, call: EeUiHotKeyCall, a: isize, b: isize) -> isize {
        use EeUiHotKeyCall as C;
        match call {
            C::Init | C::Copy => unreachable!("use EeUiHotKey::create / create_copy"),
            C::Release => self.release(),
            C::SetEvent => {
                let e = match a {
                    0 => HotKeyEvent::DoublePressed,
                    1 => HotKeyEvent::JustPressed,
                    2 => HotKeyEvent::Pressed,
                    _ => HotKeyEvent::JustUnpressed,
                };
                self.set_event(e, b as usize);
            }
            C::SetModifier => self.set_modifier(a as u32, b as usize),
            C::SetKey => self.set_key(a as u32),
            C::CountKeys => self.count_keys(),
            C::FireEvents => return self.fire_events() as isize,
        }
        0
    }
}

/// One event member.
struct Slot<'a>(&'a EeUiHotKey, HotKeyEvent);

impl EventSlotHost for Slot<'_> {
    fn get(&self) -> hotkey::Event {
        self.0.event(self.1)
    }
    fn set(&mut self, e: hotkey::Event) {
        let which = self.1;
        let mut r = self.0.lock();
        match which {
            HotKeyEvent::DoublePressed => r.double_pressed = e,
            HotKeyEvent::JustPressed => r.just_pressed = e,
            HotKeyEvent::Pressed => r.pressed = e,
            HotKeyEvent::JustUnpressed => r.just_unpressed = e,
        }
    }
    fn call(&mut self, e: hotkey::Event, c: EventCall) {
        self.0.op(Op::HkEventCall, e as isize, c as isize);
    }
}

/// `FireEvents`' view.
struct Fire<'a>(&'a EeUiHotKey);

impl FireHost for Fire<'_> {
    fn enabled(&self) -> bool {
        self.0.enabled()
    }
    fn modifier_value(&mut self, i: usize) -> Option<i32> {
        let m = self.0.modifier(i);
        (m != 0).then(|| self.0.op(Op::HkValue, m as isize, 0) as i32)
    }
    fn keyboard_state(&mut self) -> u32 {
        self.0.op(Op::HkKeyboardState, 0, 0) as u32
    }
    fn own_state(&self) -> u32 {
        self.0.lock().modifier_state
    }
    fn key_state(&mut self) -> u32 {
        let index = self.0.op(Op::HkKeyIndex, self.0.key() as isize, 0);
        self.0.op(Op::HkModifierState, index, 0) as u32
    }
    fn has_event(&self, e: HotKeyEvent) -> bool {
        self.0.event(e) != 0
    }
    fn key_test(&mut self, e: HotKeyEvent) -> bool {
        let key = self.0.key() as isize;
        match e {
            HotKeyEvent::DoublePressed => self.0.op(Op::HkDoublePressed, key, 0) != 0,
            HotKeyEvent::JustPressed => self.0.op(Op::HkJustPressed, key, 0) != 0,
            HotKeyEvent::Pressed => self.0.op(Op::HkValue, key, 0) > 0,
            HotKeyEvent::JustUnpressed => self.0.op(Op::HkJustUnpressed, key, 0) != 0,
        }
    }
    fn process(&mut self, e: HotKeyEvent) {
        self.0.op(Op::HkProcess, self.0.event(e) as isize, 0);
    }
}

/// `KeysHost` for a single hot key (`SetModifier`, `SetKey`).
struct SingleKey<'a>(&'a EeUiHotKey);

impl KeysHost for SingleKey<'_> {
    fn get_entity(&mut self, _key: HotKey, ScanCode(code): ScanCode, member: usize) -> i32 {
        let entity = self.0.op(Op::HkEntity, code as isize, 0) as usize;
        {
            let mut r = self.0.lock();
            match member {
                KEY_SLOT => r.key = entity,
                m => r.modifiers[m] = entity,
            }
        }
        self.0.op(Op::HkEntityResult, code as isize, 0) as i32
    }
    fn modifier_state(&mut self, ScanCode(code): ScanCode) -> u32 {
        self.0.op(Op::HkModifierState, code as isize, 0) as u32
    }
    fn state(&self, _key: HotKey) -> u32 {
        self.0.lock().modifier_state
    }
    fn set_state(&mut self, _key: HotKey, state: u32) {
        self.0.lock().modifier_state = state;
    }
    fn clear_modifier(&mut self, _key: HotKey, slot: usize) {
        self.0.lock().modifiers[slot] = 0;
    }
    fn count_keys(&mut self, _key: HotKey) {
        self.0.count_keys();
    }
}

/// The shared table (`UIHotKey::sHotKey`): the handles of the hot keys `CreateHotKeys` made (0 for unused).
static HOT_KEYS: Mutex<Vec<HotKey>> = Mutex::new(Vec::new());

fn table() -> std::sync::MutexGuard<'static, Vec<HotKey>> {
    HOT_KEYS.lock().unwrap_or_else(|e| e.into_inner())
}

/// Database reads supplied by the caller. The input layer owns the record layout and table lifetime.
pub trait HotKeyFile {
    fn open(&mut self);
    fn read_count(&mut self, count: &mut u32) -> i32;
    fn read_record(&mut self, record: &mut hotkey::DbHotKey) -> i32;
    fn close(&mut self);
}

struct Create<'a> {
    host: HotKeyHost,
    file: &'a mut dyn HotKeyFile,
}

impl KeysHost for Create<'_> {
    fn get_entity(&mut self, key: HotKey, ScanCode(code): ScanCode, member: usize) -> i32 {
        let entity = (self.host)(HotKey::default(), Op::HkEntity, code as isize, 0) as usize;
        if let Some(hk) = hotkey(key) {
            let mut r = hk.lock();
            match member {
                KEY_SLOT => r.key = entity,
                m => r.modifiers[m] = entity,
            }
        }
        (self.host)(HotKey::default(), Op::HkEntityResult, code as isize, 0) as i32
    }
    fn modifier_state(&mut self, ScanCode(code): ScanCode) -> u32 {
        (self.host)(HotKey::default(), Op::HkModifierState, code as isize, 0) as u32
    }
    fn state(&self, key: HotKey) -> u32 {
        hotkey(key).map_or(0, |hk| hk.lock().modifier_state)
    }
    fn set_state(&mut self, key: HotKey, state: u32) {
        if let Some(hk) = hotkey(key) {
            hk.lock().modifier_state = state;
        }
    }
    fn clear_modifier(&mut self, key: HotKey, slot: usize) {
        if let Some(hk) = hotkey(key) {
            hk.lock().modifiers[slot] = 0;
        }
    }
    fn count_keys(&mut self, key: HotKey) {
        if let Some(hk) = hotkey(key) {
            hk.count_keys();
        }
    }
}

impl CreateHost for Create<'_> {
    fn open(&mut self) {
        self.file.open()
    }
    fn read_count(&mut self, count: &mut u32) -> i32 {
        self.file.read_count(count)
    }
    fn read_record(&mut self, record: &mut hotkey::DbHotKey) -> i32 {
        self.file.read_record(record)
    }
    fn create(&mut self) -> HotKey {
        EeUiHotKey::create(self.host)
    }
    fn push(&mut self, key: HotKey) {
        table().push(key);
    }
    fn close(&mut self) {
        self.file.close()
    }
}

pub fn create_all(file: &mut dyn HotKeyFile, host: HotKeyHost) -> i32 {
    hotkey::create(&mut Create { host, file })
}

/// Detach the table before releasing events, which may call back into the registry.
pub fn delete_all() {
    let all = core::mem::take(&mut *table());
    for k in all {
        if k != HotKey::default() {
            EeUiHotKey::destroy(k);
        }
    }
}

/// Database indices start at one. Invalid indices and unused records have no key.
pub fn database_key(index: i32) -> HotKey {
    if index <= 0 {
        return HotKey::default();
    }
    table().get(index as usize).copied().unwrap_or_default()
}

#[cfg(test)]
#[path = "hotkeyobj_tests.rs"]
mod tests;
