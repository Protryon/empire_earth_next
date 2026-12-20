//! Input entities (`ISEntity`): a key of the system keyboard or an axis or button of the system mouse. An entity is
//! a plain value; its state is the live device's, so an entity of a destroyed device reads as nothing held.

use super::devices::{ButtonChange, Keyboard, Mouse, MOUSE_ENTITY_COUNT};
use super::hotkey::{HotKeyEvent, ScanCode};
use super::system::{keyboard_lock, mouse_lock};
use super::InputError;

/// A keyboard key by its `DIK_*` scan code (0xe0..=0xe2 the either-side Control, Shift and Alt), or a mouse entity
/// by its index (0..=2 the X, Y and wheel axes, 3..=6 the buttons).
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum Entity {
    Key(u8),
    Mouse(u8),
}

/// [`Entity::to_raw`]'s tag bits.
const RAW_KEY: usize = 0x100;
const RAW_MOUSE: usize = 0x200;

impl Entity {
    /// `gISKeyboard->GetEntity(scan)`: the system keyboard's key with that scan code (`None` for a code without a
    /// key). A code past the table, or no system keyboard, is an error.
    pub fn key(scan: ScanCode) -> Result<Option<Entity>, InputError> {
        let present = keyboard_lock().as_ref().ok_or(InputError::BeyondEnd)?.entity(scan.0)?;
        Ok(present.then_some(Entity::Key(scan.0 as u8)))
    }

    /// `gISMouse->GetEntity(index)`: the system mouse's axis or button (`None` without a mouse or past the table).
    pub fn mouse(index: u32) -> Option<Entity> {
        if mouse_lock().is_none() {
            return None;
        }
        Mouse::entity(index).ok()?.then_some(Entity::Mouse(index as u8))
    }

    /// `GetIndex`: a key's scan code or a mouse entity's index.
    pub fn index(self) -> ScanCode {
        match self {
            Entity::Key(i) | Entity::Mouse(i) => ScanCode(u32::from(i)),
        }
    }

    /// A non-zero integer for the callers that carry entities in integer slots; [`Entity::from_raw`] reverses it.
    pub fn to_raw(self) -> usize {
        match self {
            Entity::Key(i) => RAW_KEY | usize::from(i),
            Entity::Mouse(i) => RAW_MOUSE | usize::from(i),
        }
    }

    /// The entity of [`Entity::to_raw`]'s integer: `None` for zero or any integer it does not give.
    pub fn from_raw(raw: usize) -> Option<Entity> {
        let index = (raw & 0xff) as u8;
        match raw & !0xff {
            RAW_KEY => Some(Entity::Key(index)),
            RAW_MOUSE if usize::from(index) < MOUSE_ENTITY_COUNT => Some(Entity::Mouse(index)),
            _ => None,
        }
    }

    fn read<T: Default>(self, key: impl FnOnce(&Keyboard, usize) -> T, button: impl FnOnce(&Mouse, usize) -> T) -> T {
        match self {
            Entity::Key(i) => keyboard_lock().as_ref().map(|k| key(k, usize::from(i))).unwrap_or_default(),
            Entity::Mouse(i) => mouse_lock().as_ref().map(|m| button(m, usize::from(i))).unwrap_or_default(),
        }
    }

    /// `GetValue`: a key or button 1 held, 0 not; an axis its motion since the last refresh.
    pub fn value(self) -> i32 {
        self.read(|k, i| k.value(i), |m, i| m.value(i))
    }

    /// Shift on either edge of the current mouse click, through its release frame.
    pub fn shifted_click(self) -> bool {
        self.read(|_, _| false, Mouse::shifted_click)
    }

    /// In order, even when a release and the next press share a single refresh.
    pub fn button_changes(self) -> Vec<ButtonChange> {
        self.read(|_, _| Vec::new(), Mouse::button_changes)
    }

    /// `GetNormalizedValue`: a key or button 0x7fff held; an axis its motion over its granularity (the wheel in
    /// notches).
    pub fn normalized_value(self) -> i32 {
        self.read(|k, i| k.normalized_value(i), |m, i| m.normalized_value(i))
    }

    /// A hot-key event's test (`GetValue() > 0`, `JustPressed`, `JustUnpressed`, `JustDoublePressed`).
    pub fn test(self, event: HotKeyEvent) -> bool {
        use HotKeyEvent::*;
        match event {
            Pressed => self.value() > 0,
            JustPressed => self.read(|k, i| k.just_pressed(i), |m, i| m.pressed_amount(i) > 0),
            JustUnpressed => self.read(|k, i| k.just_unpressed(i), |m, i| m.unpressed_amount(i) > 0),
            DoublePressed => self.read(|k, i| k.just_double_pressed(i), |m, i| m.just_double_pressed(i)),
        }
    }

    fn name(self, keyboard: Option<&Keyboard>) -> Option<&[u8]> {
        match self {
            Entity::Key(i) => keyboard?.name(usize::from(i)),
            Entity::Mouse(i) => Mouse::name(usize::from(i)),
        }
    }
}

/// `GetHotKeyName` of a shortcut: "Ctrl + Shift + A" from its modifiers' and key's names, copied under one keyboard
/// lock so a keyboard replacement cannot change a name mid-copy. Empty when the key has no name.
pub fn shortcut_name(modifiers: [Option<Entity>; 3], key: Option<Entity>) -> Vec<u8> {
    let keyboard = keyboard_lock();
    let name = |entity: Option<Entity>| entity?.name(keyboard.as_ref());
    super::hotkey::hot_key_name(modifiers.map(name), name(key).unwrap_or_default())
}

#[cfg(test)]
#[path = "entity_tests.rs"]
mod tests;
