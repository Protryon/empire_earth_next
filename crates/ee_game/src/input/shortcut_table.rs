//! Game shortcut database records and lifetime rules for their event slots.

#[cfg(test)]
use ee_base::input::hotkey::key_count;
use ee_base::fs::Result;
use ee_base::input::hotkey::{ScanCode, KEY_NONE};

/// The calls the original's event setters made on an event.
#[cfg(test)]
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum EventCall {
    /// `Uninitialize`.
    Uninitialize = 0,
    /// `Dereference` (the event deletes itself at 0).
    Dereference = 1,
    /// `Reference`.
    Reference = 2,
    /// `Initialize`.
    Initialize = 3,
}

/// One of a hot key's four events.
pub trait EventSlotHost {
    type Event;
    fn set(&mut self, e: Option<Self::Event>);
    #[cfg(test)]
    fn get(&self) -> Option<Self::Event>;
    /// A call of the original on an event it shared by hand.
    #[cfg(test)]
    fn call(&mut self, e: &Self::Event, c: EventCall);
}

/// `SetDoublePressedEvent` .. `SetPressedEvent`: the slot takes the event and drops the one it held.
pub fn set_event<H: EventSlotHost>(h: &mut H, event: Option<H::Event>) {
    #[cfg(test)]
    if let Some(old) = h.get() {
        h.call(&old, EventCall::Uninitialize);
        h.call(&old, EventCall::Dereference);
    }
    h.set(event);
    #[cfg(test)]
    if let Some(new) = h.get() {
        h.call(&new, EventCall::Reference);
        h.call(&new, EventCall::Initialize);
    }
}

/// One UIDbDataHotKeys wire record. The four unused bytes and 100-byte label are skipped.
pub type HotKeyRecord = [u8; 124];
const _: () = assert!(core::mem::size_of::<HotKeyRecord>() == 124);

struct DbHotKey {
    id: i32,
    modifiers: [u32; 3],
    key: u32,
}

impl From<&HotKeyRecord> for DbHotKey {
    fn from(bytes: &HotKeyRecord) -> Self {
        let word = |offset: usize| u32::from_le_bytes(bytes[offset..offset + 4].try_into().unwrap());
        Self { id: word(4) as i32, modifiers: [word(108), word(112), word(116)], key: word(120) }
    }
}

/// Which key member `GetEntity` fills: a modifier slot (0 to 2) or the key.
pub const KEY_SLOT: usize = 3;

/// A hot key's keys (`SetModifier`, `CreateHotKeys`).
pub trait KeysHost {
    /// What names a hot key.
    type Key: Copy;
    /// `gISKeyboard->GetEntity(code, member)`, `member` a modifier slot or [`KEY_SLOT`]. A code past
    /// the keyboard's table is an error, and leaves the member without a key.
    fn get_entity(&mut self, key: Self::Key, code: ScanCode, member: usize) -> Result<()>;
    /// `ISKeyboard::ComputeModifierState(code)`.
    fn modifier_state(&mut self, code: ScanCode) -> u32;
    /// `mModifierState`.
    fn state(&self, key: Self::Key) -> u32;
    fn set_state(&mut self, key: Self::Key, state: u32);
    /// `mModifiers[slot] = NULL`.
    fn clear_modifier(&mut self, key: Self::Key, slot: usize);
    /// `CalculateKeyCount`.
    fn count_keys(&mut self, key: Self::Key);
}

/// `SetModifier(code, slot)`: the code's modifier state added, the slot's entity set, the keys counted again.
pub fn set_modifier<H: KeysHost>(h: &mut H, key: H::Key, code: ScanCode, slot: usize) {
    let s = h.state(key) | h.modifier_state(code);
    h.set_state(key, s);
    // (a code without a key leaves the slot empty)
    let _ = h.get_entity(key, code, slot);
    h.count_keys(key);
}

/// `CreateHotKeys`' file and table.
pub trait CreateHost: KeysHost {
    fn open(&mut self);
    fn read_count(&mut self) -> Result<u32>;
    fn read_record(&mut self, record: &mut HotKeyRecord) -> Result<()>;
    /// `new UIHotKey`.
    fn create(&mut self) -> Self::Key;
    /// `sHotKey.push_back(key)` (none for an unused record).
    fn push(&mut self, key: Option<Self::Key>);
    fn close(&mut self);
}

/// `CreateHotKeys`: every record of the file into the shared table, a hot key for each record with an id (its
/// modifiers' entities and states, then its key's), none for the others. A record whose read fails keeps the
/// previous record's bytes (zeros before the first). The result is the count's read when it fails, else the last
/// record's read or key lookup, as the C++ left it.
pub fn create(h: &mut impl CreateHost) -> Result<()> {
    h.open();
    let result = h.read_count().and_then(|count| {
        let mut result = Ok(());
        let mut bytes: HotKeyRecord = [0; 124];
        for _ in 0..count {
            result = h.read_record(&mut bytes);
            let record = DbHotKey::from(&bytes);
            let key = if record.id >= 0 {
                let k = h.create();
                for m in 0..3 {
                    let code = record.modifiers[m];
                    if code != KEY_NONE {
                        let _ = h.get_entity(k, ScanCode(code), m);
                        let s = h.state(k) | h.modifier_state(ScanCode(code));
                        h.set_state(k, s);
                    } else {
                        h.clear_modifier(k, m);
                    }
                }
                result = h.get_entity(k, ScanCode(record.key), KEY_SLOT);
                h.count_keys(k);
                Some(k)
            } else {
                None
            };
            h.push(key);
        }
        result
    });
    h.close();
    result
}

#[cfg(test)]
mod setters_tests;
