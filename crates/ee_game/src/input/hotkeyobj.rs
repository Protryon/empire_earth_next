//! Live keyboard shortcuts, their event slots and the database table, all on the UI thread. Each key names a
//! hot key owned by the registry until destruction. Lookups share it before invoking any event or keyboard code.
//! Database keys and form-local copies use the system keyboard and delegate events to the form host.

use crate::ui_runtime::world_form::FormKey;
use ee_base::fs::ResultCode as _;
use std::cell::{RefCell, RefMut};
use std::collections::BTreeMap;
use std::mem::ManuallyDrop;
use std::rc::Rc;

#[cfg(test)]
use super::shortcut_table::EventCall;
use super::shortcut_table::{self as hotkey, CreateHost, EventSlotHost, KeysHost, KEY_SLOT};
use crate::ui_runtime::game_event::UiEvent;
use ee_base::input::{
    devices,
    entity::{self, Entity},
    hotkey::{self as keys, FireHost, HotKeyEvent, ScanCode},
    system,
};
use ee_data::keys::KeyIssuer;

ee_data::issued_keys! {
    /// A hot key, from its creation on. Only a registered one is found by its key.
    pub HotKey = HotKey;
}

/// The keyboard reads use the system keyboard. A form only delivers its events. Entities are
/// carried as integers ([`Entity::to_raw`], 0 for none) so the golden trace can supply its own.
pub trait HotKeyHost: std::fmt::Debug {
    /// A call of the original on an event, for the recorded hosts.
    #[cfg(test)]
    fn event_call(&self, _: HotKey, _: &UiEvent, _: EventCall) {}
    fn process(&self, key: HotKey, event: &UiEvent, sim_world: &mut ee_sim::World);
    /// `GetEntity`: the entity (0 for a code without a key) and the lookup's status (0, or the error's code).
    fn binding(&self, scan: ScanCode) -> (usize, i32) {
        match Entity::key(scan) {
            Ok(entity) => (entity.map_or(0, Entity::to_raw), 0),
            Err(e) => (0, e.code()),
        }
    }
    fn modifier_state(&self, scan: ScanCode) -> u32 {
        devices::modifier_state(scan.0)
    }
    fn keyboard_state(&self) -> u32 {
        system::keyboard_modifiers()
    }
    fn key_index(&self, handle: usize) -> ScanCode {
        Entity::from_raw(handle).map_or(ScanCode(0), Entity::index)
    }
    fn value(&self, handle: usize) -> i32 {
        Entity::from_raw(handle).map_or(0, Entity::value)
    }
    fn key_test(&self, handle: usize, event: HotKeyEvent) -> bool {
        Entity::from_raw(handle).is_some_and(|e| e.test(event))
    }
}

struct Registry {
    keys: KeyIssuer<HotKey>,
    live: BTreeMap<HotKey, HotKeyRef>,
    /// The shared table (`UIHotKey::sHotKey`): the hot keys `CreateHotKeys` made (none for an unused record).
    table: Vec<Option<HotKey>>,
}

/// The hot keys, for one use of them. No event runs or goes in `f`: it can come back here.
fn with<R>(f: impl FnOnce(&mut Registry) -> R) -> R {
    thread_local! {
        // The game deletes its hot keys. What a sudden end leaves here is not taken apart with the thread.
        static HOT_KEYS: ManuallyDrop<RefCell<Registry>> = const {
            ManuallyDrop::new(RefCell::new(Registry { keys: KeyIssuer::new(), live: BTreeMap::new(), table: Vec::new() }))
        };
    }
    #[cfg(not(test))]
    crate::ui_runtime::ui_objects::check_ui_thread("a hot key");
    HOT_KEYS.with(|keys| f(&mut keys.borrow_mut()))
}

fn register(hot_key: HotKeyRef) -> HotKey {
    let key = hot_key.key;
    with(|keys| keys.live.insert(key, hot_key));
    key
}

pub fn hotkey(key: HotKey) -> Option<HotKeyRef> {
    with(|keys| keys.live.get(&key).cloned())
}

/// The display name for a live binding, or no bytes when the shortcut has no named key.
pub fn display_name(handle: HotKey) -> Vec<u8> {
    let Some(key) = hotkey(handle) else { return Vec::new() };
    let (modifiers, key) = {
        let state = key.state();
        (state.modifiers, state.key)
    };
    entity::shortcut_name(modifiers.map(Entity::from_raw), Entity::from_raw(key))
}

#[derive(Debug, Default)]
struct HotKeyState {
    key: usize,
    modifiers: [usize; 3],
    double_pressed: Option<UiEvent>,
    just_pressed: Option<UiEvent>,
    just_unpressed: Option<UiEvent>,
    pressed: Option<UiEvent>,
    form: Option<FormKey>,
    modifier_state: u32,
    key_count: u32,
    enabled: bool,
    always_fire: bool,
}

/// A `UIHotKey` object owned by [`HotKeyRef`].
#[derive(Debug)]
pub struct EeUiHotKey {
    key: HotKey,
    host: &'static dyn HotKeyHost,
    st: RefCell<HotKeyState>,
}

/// Shared handle to an [`EeUiHotKey`].
pub type HotKeyRef = Rc<EeUiHotKey>;

impl EeUiHotKey {
    fn state(&self) -> RefMut<'_, HotKeyState> {
        self.st.borrow_mut()
    }

    fn with_state(host: &'static dyn HotKeyHost, state: HotKeyState) -> HotKeyRef {
        let key = with(|keys| keys.keys.issue());
        Rc::new(Self { key, host, st: RefCell::new(state) })
    }

    /// Creates a new detached `EeUiHotKey` (unregistered).
    pub fn new_detached(host: &'static dyn HotKeyHost) -> HotKeyRef {
        let hk = Self::with_state(host, HotKeyState { enabled: true, ..HotKeyState::default() });
        hk.count_keys();
        hk
    }

    /// Creates a new `EeUiHotKey` and registers it in the game registry, returning its key.
    pub fn create(host: &'static dyn HotKeyHost) -> HotKey {
        let hk = Self::new_detached(host);
        register(hk)
    }

    /// Bind a temporary shortcut before publishing its key to the form.
    pub fn create_bound(host: &'static dyn HotKeyHost, form: Option<FormKey>, scan: ScanCode) -> HotKey {
        let key = Self::new_detached(host);
        key.set_form(form);
        key.set_key(scan.0);
        register(key)
    }

    /// Copies `other` into a new detached `EeUiHotKey` bound to `form`.
    pub fn copy_detached(host: &'static dyn HotKeyHost, other: &EeUiHotKey, form: Option<FormKey>) -> HotKeyRef {
        let (key, modifiers) = {
            let o = other.state();
            (o.key, o.modifiers)
        };
        let hk = Self::with_state(host, HotKeyState { key, modifiers, ..HotKeyState::default() });
        for e in
            [HotKeyEvent::DoublePressed, HotKeyEvent::JustPressed, HotKeyEvent::JustUnpressed, HotKeyEvent::Pressed]
        {
            hk.set_event(e, other.event(e));
        }
        let (count, enabled, state, always) = {
            let o = other.state();
            (o.key_count, o.enabled, o.modifier_state, o.always_fire)
        };
        {
            let mut r = hk.state();
            r.form = form;
            r.key_count = count;
            r.enabled = enabled;
            r.modifier_state = state;
            r.always_fire = always;
        }
        hk
    }

    /// Copies `other` into a new `EeUiHotKey` registered in the game registry, returning its key.
    pub fn create_copy(host: &'static dyn HotKeyHost, other: &EeUiHotKey, form: Option<FormKey>) -> HotKey {
        let hk = Self::copy_detached(host, other, form);
        register(hk)
    }

    /// Removes the key before releasing events that can re-enter the game registry.
    pub fn destroy(key: HotKey) {
        let removed = with(|keys| keys.live.remove(&key));
        if let Some(hk) = removed {
            hk.release();
        }
    }

    pub(crate) fn event(&self, e: HotKeyEvent) -> Option<UiEvent> {
        let r = self.state();
        let event = match e {
            HotKeyEvent::DoublePressed => &r.double_pressed,
            HotKeyEvent::JustPressed => &r.just_pressed,
            HotKeyEvent::Pressed => &r.pressed,
            HotKeyEvent::JustUnpressed => &r.just_unpressed,
        };
        event.clone()
    }

    /// Sets one of the four event slots.
    pub fn set_event(&self, e: HotKeyEvent, event: Option<UiEvent>) {
        hotkey::set_event(&mut Slot(self, e), event);
    }

    /// Recomputes `mKeyCount` from the active key and modifier slots.
    pub fn count_keys(&self) {
        let n = {
            let r = self.state();
            keys::key_count(r.key != 0, [r.modifiers[0] != 0, r.modifiers[1] != 0, r.modifiers[2] != 0])
        };
        self.state().key_count = n;
    }

    /// Releases all four event slots.
    pub fn release(&self) {
        for e in
            [HotKeyEvent::DoublePressed, HotKeyEvent::JustPressed, HotKeyEvent::JustUnpressed, HotKeyEvent::Pressed]
        {
            self.set_event(e, None);
        }
    }

    /// `SetModifier(key_code, slot)`.
    pub fn set_modifier(&self, key_code: u32, slot: usize) {
        hotkey::set_modifier(&mut SingleKey(self), self.key, ScanCode(key_code), slot);
    }

    /// `SetKey(key_code)`.
    pub fn set_key(&self, key_code: u32) {
        SingleKey(self).get_entity(self.key, ScanCode(key_code), KEY_SLOT);
        self.count_keys();
    }

    /// `FireEvents()`.
    pub fn fire_events(&self, sim_world: &mut ee_sim::World) -> bool {
        keys::fire_events(&mut Fire(self, sim_world))
    }

    pub fn key(&self) -> usize {
        self.state().key
    }

    pub fn modifier(&self, slot: usize) -> usize {
        self.state().modifiers[slot]
    }

    pub fn form(&self) -> Option<FormKey> {
        self.state().form
    }

    pub fn set_form(&self, form: Option<FormKey>) {
        self.state().form = form;
    }

    pub fn enabled(&self) -> bool {
        self.state().enabled
    }

    pub fn set_enabled(&self, enabled: bool) {
        self.state().enabled = enabled;
    }

    pub fn always_fire(&self) -> bool {
        self.state().always_fire
    }

    pub fn set_always_fire(&self, always: bool) {
        self.state().always_fire = always;
    }

    pub fn key_count(&self) -> u32 {
        self.state().key_count
    }

    /// Snapshot of all fields for the golden digest test.
    #[cfg(test)]
    pub(crate) fn snapshot(&self) -> Snapshot {
        let r = self.state();
        (
            r.key,
            r.modifiers,
            [&r.double_pressed, &r.just_pressed, &r.just_unpressed, &r.pressed]
                .map(|e| e.as_ref().map_or(0, UiEvent::number)),
            r.form,
            r.modifier_state,
            r.key_count,
            r.enabled,
            r.always_fire,
        )
    }
}

/// A hot key's key, modifiers, events, form, modifier state, key count and flags.
#[cfg(test)]
type Snapshot = (usize, [usize; 3], [usize; 4], Option<FormKey>, u32, u32, bool, bool);

/// One event member.
struct Slot<'a>(&'a EeUiHotKey, HotKeyEvent);

impl EventSlotHost for Slot<'_> {
    type Event = UiEvent;
    #[cfg(test)]
    fn get(&self) -> Option<UiEvent> {
        self.0.event(self.1)
    }
    fn set(&mut self, e: Option<UiEvent>) {
        let mut r = self.0.state();
        let slot = match self.1 {
            HotKeyEvent::DoublePressed => &mut r.double_pressed,
            HotKeyEvent::JustPressed => &mut r.just_pressed,
            HotKeyEvent::Pressed => &mut r.pressed,
            HotKeyEvent::JustUnpressed => &mut r.just_unpressed,
        };
        let old = std::mem::replace(slot, e);
        // The old event may be the last of its kind: drop it with the hot key free.
        drop(r);
        drop(old);
    }
    #[cfg(test)]
    fn call(&mut self, e: &UiEvent, c: EventCall) {
        self.0.host.event_call(self.0.key, e, c);
    }
}

/// `FireEvents`' view.
struct Fire<'a>(&'a EeUiHotKey, &'a mut ee_sim::World);

impl FireHost for Fire<'_> {
    fn enabled(&self) -> bool {
        self.0.enabled()
    }
    fn modifier_value(&mut self, i: usize) -> Option<i32> {
        let m = self.0.modifier(i);
        (m != 0).then(|| self.0.host.value(m))
    }
    fn keyboard_state(&mut self) -> u32 {
        self.0.host.keyboard_state()
    }
    fn own_state(&self) -> u32 {
        self.0.state().modifier_state
    }
    fn key_state(&mut self) -> u32 {
        self.0.host.modifier_state(self.0.host.key_index(self.0.key()))
    }
    fn has_event(&self, e: HotKeyEvent) -> bool {
        self.0.event(e).is_some()
    }
    fn key_test(&mut self, e: HotKeyEvent) -> bool {
        self.0.host.key_test(self.0.key(), e)
    }
    fn process(&mut self, e: HotKeyEvent) {
        if let Some(event) = self.0.event(e) {
            self.0.host.process(self.0.key, &event, self.1);
        }
    }
}

/// `KeysHost` for a single hot key (`SetModifier`, `SetKey`).
struct SingleKey<'a>(&'a EeUiHotKey);

impl KeysHost for SingleKey<'_> {
    type Key = HotKey;
    fn get_entity(&mut self, _key: HotKey, scan: ScanCode, member: usize) -> i32 {
        let (entity, result) = self.0.host.binding(scan);
        {
            let mut r = self.0.state();
            match member {
                KEY_SLOT => r.key = entity,
                m => r.modifiers[m] = entity,
            }
        }
        result
    }
    fn modifier_state(&mut self, scan: ScanCode) -> u32 {
        self.0.host.modifier_state(scan)
    }
    fn state(&self, _key: HotKey) -> u32 {
        self.0.state().modifier_state
    }
    fn set_state(&mut self, _key: HotKey, state: u32) {
        self.0.state().modifier_state = state;
    }
    fn clear_modifier(&mut self, _key: HotKey, slot: usize) {
        self.0.state().modifiers[slot] = 0;
    }
    fn count_keys(&mut self, _key: HotKey) {
        self.0.count_keys();
    }
}

/// Database reads supplied by the caller. The game owns the record layout and table lifetime.
pub trait HotKeyFile {
    fn open(&mut self);
    fn read_count(&mut self, count: &mut u32) -> i32;
    fn read_record(&mut self, record: &mut hotkey::HotKeyRecord) -> i32;
    fn close(&mut self);
}

impl HotKeyFile for ee_base::fs::GameFile {
    fn open(&mut self) {
        let _ = self.as_file_mut().open(ee_base::lle_enums::FileAccess::Read);
    }
    fn read_count(&mut self, count: &mut u32) -> i32 {
        ee_base::fs::FsFile::read_u32(self).store_in(count)
    }
    fn read_record(&mut self, record: &mut hotkey::HotKeyRecord) -> i32 {
        ee_base::fs::status_code(&ee_base::fs::FsFile::read_bytes(self, record))
    }
    fn close(&mut self) {
        let _ = self.as_file_mut().close();
    }
}

struct Create<'a> {
    host: &'static dyn HotKeyHost,
    file: &'a mut dyn HotKeyFile,
}

impl KeysHost for Create<'_> {
    type Key = HotKey;
    fn get_entity(&mut self, key: HotKey, scan: ScanCode, member: usize) -> i32 {
        let (entity, result) = self.host.binding(scan);
        if let Some(hk) = hotkey(key) {
            let mut r = hk.state();
            match member {
                KEY_SLOT => r.key = entity,
                m => r.modifiers[m] = entity,
            }
        }
        result
    }
    fn modifier_state(&mut self, scan: ScanCode) -> u32 {
        self.host.modifier_state(scan)
    }
    fn state(&self, key: HotKey) -> u32 {
        hotkey(key).map_or(0, |hk| hk.state().modifier_state)
    }
    fn set_state(&mut self, key: HotKey, state: u32) {
        if let Some(hk) = hotkey(key) {
            hk.state().modifier_state = state;
        }
    }
    fn clear_modifier(&mut self, key: HotKey, slot: usize) {
        if let Some(hk) = hotkey(key) {
            hk.state().modifiers[slot] = 0;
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
    fn read_record(&mut self, record: &mut hotkey::HotKeyRecord) -> i32 {
        self.file.read_record(record)
    }
    fn create(&mut self) -> HotKey {
        EeUiHotKey::create(self.host)
    }
    fn push(&mut self, key: Option<HotKey>) {
        with(|keys| keys.table.push(key));
    }
    fn close(&mut self) {
        self.file.close()
    }
}

pub fn create_all(file: &mut dyn HotKeyFile, host: &'static dyn HotKeyHost) -> i32 {
    hotkey::create(&mut Create { host, file })
}

/// Detach the table before releasing events, which may call back into the registry.
pub fn delete_all() {
    let all = with(|keys| core::mem::take(&mut keys.table));
    for key in all.into_iter().flatten() {
        EeUiHotKey::destroy(key);
    }
}

/// Database indices start at one. Invalid indices and unused records have no key.
pub fn database_key(index: i32) -> Option<HotKey> {
    let index = usize::try_from(index).ok().filter(|&index| index != 0)?;
    with(|keys| keys.table.get(index).copied()).flatten()
}

#[cfg(test)]
#[path = "hotkeyobj_tests.rs"]
mod tests;
