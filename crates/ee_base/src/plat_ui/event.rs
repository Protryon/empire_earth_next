//! Window input events shared by the platform queue, the game and the lobby.

use std::fmt;
use std::ops::{BitAnd, BitAndAssign, BitOr, BitOrAssign, Not, Range};

/// The keyboard modifiers held (and the lock keys on) when a key or pointer event happened.
#[derive(Clone, Copy, Default, PartialEq, Eq, Hash)]
pub struct Modifiers(u8);

impl Modifiers {
    pub const SHIFT: Self = Self(0x1);
    pub const CONTROL: Self = Self(0x2);
    pub const ALT: Self = Self(0x4);
    /// The logo key: Windows, Command or Super.
    pub const GUI: Self = Self(0x8);
    pub const CAPS_LOCK: Self = Self(0x10);
    pub const NUM_LOCK: Self = Self(0x20);

    const NAMES: [(Self, &'static str); 6] = [
        (Self::SHIFT, "SHIFT"),
        (Self::CONTROL, "CONTROL"),
        (Self::ALT, "ALT"),
        (Self::GUI, "GUI"),
        (Self::CAPS_LOCK, "CAPS_LOCK"),
        (Self::NUM_LOCK, "NUM_LOCK"),
    ];

    /// No modifier.
    pub const fn empty() -> Self {
        Self(0)
    }

    /// The flag bits (shift 0x1, control 0x2, alt 0x4, logo 0x8, caps lock 0x10, num lock 0x20).
    pub const fn bits(self) -> u8 {
        self.0
    }

    pub const fn is_empty(self) -> bool {
        self.0 == 0
    }

    /// Whether every flag of `other` is set.
    pub const fn contains(self, other: Self) -> bool {
        self.0 & other.0 == other.0
    }

    /// Whether any flag of `other` is set.
    pub const fn intersects(self, other: Self) -> bool {
        self.0 & other.0 != 0
    }

    pub fn insert(&mut self, other: Self) {
        self.0 |= other.0;
    }

    pub fn remove(&mut self, other: Self) {
        self.0 &= !other.0;
    }

    pub fn toggle(&mut self, other: Self) {
        self.0 ^= other.0;
    }

    /// Insert `other` when `on`, else remove it.
    pub fn set(&mut self, other: Self, on: bool) {
        if on {
            self.insert(other);
        } else {
            self.remove(other);
        }
    }
}

impl BitOr for Modifiers {
    type Output = Self;
    fn bitor(self, other: Self) -> Self {
        Self(self.0 | other.0)
    }
}

impl BitOrAssign for Modifiers {
    fn bitor_assign(&mut self, other: Self) {
        self.0 |= other.0;
    }
}

impl BitAnd for Modifiers {
    type Output = Self;
    fn bitand(self, other: Self) -> Self {
        Self(self.0 & other.0)
    }
}

impl BitAndAssign for Modifiers {
    fn bitand_assign(&mut self, other: Self) {
        self.0 &= other.0;
    }
}

impl Not for Modifiers {
    type Output = Self;
    fn not(self) -> Self {
        Self(!self.0 & 0x3f)
    }
}

impl fmt::Debug for Modifiers {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str("Modifiers(")?;
        let mut first = true;
        for (flag, name) in Self::NAMES {
            if self.contains(flag) {
                if !first {
                    f.write_str(" | ")?;
                }
                f.write_str(name)?;
                first = false;
            }
        }
        f.write_str(")")
    }
}

/// A key press or release.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct KeyEvent {
    /// The physical key's DirectInput scan code (`DIK_*`, from its position, not the layout).
    pub scan_code: u32,
    /// The layout's Win32 virtual key (`VK_*`).
    pub virtual_key: u32,
    pub modifiers: Modifiers,
    /// An auto-repeat of a held key.
    pub repeat: bool,
}

/// A mouse button.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum MouseButton {
    Left,
    Middle,
    Right,
    Back,
    Forward,
    /// Another button by the window system's number.
    Other(u16),
}

impl MouseButton {
    /// The game's button number: 1 left, 2 middle, 3 right, 4 back, 5 forward, else the system's.
    pub fn number(self) -> u32 {
        match self {
            Self::Left => 1,
            Self::Middle => 2,
            Self::Right => 3,
            Self::Back => 4,
            Self::Forward => 5,
            Self::Other(n) => u32::from(n),
        }
    }
}

/// A mouse button press or release at a client position.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct MouseButtonEvent {
    pub x: i32,
    pub y: i32,
    pub button: MouseButton,
    /// 1 for a single click, 2 for a double click, ...; a release repeats its press's count.
    pub clicks: u32,
    pub modifiers: Modifiers,
}

/// One input event from the game window, in the order the window system delivered it.
#[derive(Clone, Debug, PartialEq)]
pub enum Event {
    /// The user asked to close the window.
    Close,
    /// The client area's new size in physical pixels.
    Resized {
        width: u32,
        height: u32,
    },
    /// The window has the focus: the system's pointer at its last place in the window, `None` when it is elsewhere.
    FocusGained {
        pointer: Option<[i32; 2]>,
    },
    /// The system's pointer is at this client position. It comes soon after the focus, which can come before the
    /// pointer's place: once for the pointer's first motion, and once right before the click that gave the focus.
    PointerPlaced([i32; 2]),
    FocusLost,
    Minimized,
    Restored,
    KeyDown(KeyEvent),
    KeyUp(KeyEvent),
    /// Committed text: typed characters or an input method's result.
    Text(String),
    /// An input method's composition (preedit), replacing the previous one; empty when it ends. The selection is
    /// a byte range of `text` on character boundaries, `None` when the cursor is hidden.
    TextEditing {
        text: String,
        selection: Option<Range<usize>>,
    },
    /// Pointer motion: the client position and, from the last position or from raw motion while the pointer is
    /// relative, the movement in pixels.
    MouseMove {
        x: i32,
        y: i32,
        dx: i32,
        dy: i32,
        modifiers: Modifiers,
    },
    MouseDown(MouseButtonEvent),
    MouseUp(MouseButtonEvent),
    /// The wheel at a client position, in notches (positive away from the user).
    MouseWheel {
        x: i32,
        y: i32,
        notches: f32,
        modifiers: Modifiers,
    },
}

#[cfg(test)]
#[path = "event_tests.rs"]
mod tests;
