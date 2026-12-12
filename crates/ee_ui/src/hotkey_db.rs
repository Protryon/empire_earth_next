//! Binary record for the legacy UI database reader. Translate the binding fields into input values.

/// One hot key record of the UI database (`UIDbDataHotKeys`, 124 bytes on every target).
#[repr(C)]
#[derive(Clone, Copy)]
pub struct DbHotKey {
    pub unused: u32,
    /// Negative: no hot key in this slot.
    pub id: i32,
    pub label: [u8; 100],
    /// `DIK_*` codes, [`KEY_NONE`]: none.
    pub modifiers: [u32; 3],
    pub key: u32,
}

const _: () = assert!(core::mem::size_of::<DbHotKey>() == 124);

impl DbHotKey {
    /// A record of zero bytes (the C++'s was uninitialised until the first read).
    pub fn zeroed() -> DbHotKey {
        Self { unused: 0, id: 0, label: [0; 100], modifiers: [0; 3], key: 0 }
    }
}

impl From<&DbHotKey> for crate::hotkey::DbHotKey {
    fn from(record: &DbHotKey) -> Self {
        Self { id: record.id, modifiers: record.modifiers, key: record.key }
    }
}
