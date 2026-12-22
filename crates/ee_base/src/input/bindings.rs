//! The bindings the screens share: the two mouse buttons, which the settings can swap, and the live Shift key.

use super::entity::Entity;
use super::hotkey::{HotKeyEvent, ScanCode};
use crate::lle_enums::{KeyCode, MouseEntity};
use std::sync::RwLock;

/// A mouse button by its place on the screen's instructions: the settings swap which device button it is.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum MouseButton {
    Left,
    Right,
}

struct Orientation {
    left_handed: bool,
    swapped: bool,
}

static ORIENTATION: RwLock<Orientation> = RwLock::new(Orientation { left_handed: false, swapped: false });

fn write() -> std::sync::RwLockWriteGuard<'static, Orientation> {
    ORIENTATION.write().unwrap_or_else(|e| e.into_inner())
}

/// The orientation the game starts with. As in the original, the buttons themselves are not swapped for it, only by
/// a later change.
pub fn initialize_mouse_buttons(left_handed: bool) {
    write().left_handed = left_handed;
}

/// A change of the setting swaps the buttons.
pub fn set_mouse_left_handed(left_handed: bool) {
    let mut orientation = write();
    if orientation.left_handed != left_handed {
        orientation.left_handed = left_handed;
        orientation.swapped = !orientation.swapped;
    }
}

/// Without a mouse every button reads as released.
impl MouseButton {
    /// The device's button (`None` without a mouse).
    pub fn entity(self) -> Option<Entity> {
        let swapped = ORIENTATION.read().unwrap_or_else(|e| e.into_inner()).swapped;
        let left = (self == MouseButton::Left) != swapped;
        Entity::mouse(if left { MouseEntity::LeftButton } else { MouseEntity::RightButton } as u32)
    }

    pub fn value(self) -> i32 {
        self.entity().map_or(0, Entity::value)
    }

    pub fn test(self, event: HotKeyEvent) -> bool {
        self.entity().is_some_and(|e| e.test(event))
    }

    pub fn shifted_click(self) -> bool {
        self.entity().is_some_and(Entity::shifted_click)
    }
}

const SHIFT: ScanCode = ScanCode(KeyCode::Shift as u32);

/// Physics queries the live keyboard independently of any form bindings.
/// A missing keyboard or failed lookup must not end the player's Shift mode.
pub fn shift_key_up() -> bool {
    Entity::key(SHIFT).is_ok_and(|shift| shift.map_or(0, Entity::value) == 0)
}

/// Shift is held, or was pressed and let go between two polls.
pub fn shift_pressed() -> bool {
    let shift = Entity::key(SHIFT).ok().flatten();
    shift.is_some_and(|shift| shift.test(HotKeyEvent::JustPressed) || shift.value() != 0)
}
