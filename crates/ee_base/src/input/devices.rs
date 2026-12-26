//! The Input System's keyboard and mouse with their entities (`ISKeyboard`, `ISMouse`, `ISKey`, `ISExtendedKey`,
//! `ISMouseButton`, `ISMouseAxis` before; LLE lane round 2): what the game reads each frame from the device buffers
//! (`Device`). The keyboard keeps, per `DIK_*` scan code, a transition count whose bit 0 is "held" and the count of
//! the previous refresh, so a key's presses and releases since then are the counts' difference; the mouse keeps the
//! same for its four buttons, and its motion. A press within the double-press delay of the previous one (+200 ms
//! for the keys) is a double press.
//!
//! Entities: the keys the keyboard created (121, by scan code), the three either-side keys 0xe0..0xe2 (Control,
//! Shift, Alt: a left/right pair), and the mouse's X, Y, Z axes and four buttons (0..6). The original held them
//! as `ISEntity*`; here they are [`super::entity::Entity`] values, whose state is the system keyboard's or mouse's.

use super::{Device, InputError, InputRecord, MouseState, NotAcquired, RecordsRead};

include!("keytable.rs");

/// Both answers from one keyboard refresh. A tap can start and end in that
/// refresh, leaving a new press even though the key is already up.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct KeyState {
    pub held: bool,
    pub just_pressed: bool,
}

/// The either-side keys: (index, left key, right key) for Control, Shift and Alt.
pub(crate) const EXTENDED: [(usize, usize, usize); 3] = [(0xe0, 0x1d, 0x9d), (0xe1, 0x2a, 0x36), (0xe2, 0x38, 0xb8)];

/// The modifier bit of a scan code (1 Shift, 2 Control, 4 Alt; the either-side keys count too).
pub fn modifier_state(key: u32) -> u32 {
    let mut state = 0;
    if key == 0x2a || key == 0x36 || key == 0xe1 {
        state = 1;
    }
    if key == 0x38 || key == 0xb8 || key == 0xe2 {
        state |= 4;
    }
    if key == 0x1d || key == 0x9d || key == 0xe0 {
        state |= 2;
    }
    state
}

/// Presses since the last refresh from a transition count and its previous value.
fn pressed_amount(current: u8, last: u8) -> u32 {
    let changes = current.wrapping_sub(last);
    let n = if changes & 1 == 0 {
        changes / 2
    } else if current & 1 != 0 {
        (changes - 1) / 2 + 1
    } else {
        (changes - 1) / 2
    };
    n as u32
}

/// Releases since the last refresh.
fn unpressed_amount(current: u8, last: u8) -> u32 {
    let changes = current.wrapping_sub(last);
    let n = if changes & 1 == 0 {
        changes / 2
    } else if current & 1 == 0 {
        (changes - 1) / 2 + 1
    } else {
        (changes - 1) / 2
    };
    n as u32
}

/// The original counts milliseconds modulo 2^32 and uses zero as a
/// timestamp, including during the first double-press window after launch.
#[derive(Clone, Copy, Default)]
pub(super) struct PressHistory {
    pub(super) time_ms: u32,
    pub(super) double: bool,
}

impl PressHistory {
    fn observe(&mut self, pressed: bool, now_ms: u32, window_ms: u32) {
        self.double = pressed && now_ms.wrapping_sub(self.time_ms) < window_ms;
        if pressed {
            self.time_ms = if self.double { 0 } else { now_ms };
        }
    }
}

fn read_records(
    dev: Option<&mut Device>,
    out: Option<&mut [InputRecord]>,
    count: u32,
) -> Result<RecordsRead, NotAcquired> {
    match dev {
        Some(d) => d.read_records(out, count),
        None => Err(NotAcquired),
    }
}

/// What a keyboard index holds.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum KeyKind {
    None,
    Key,
    /// An either-side key over its left and right keys.
    Extended(usize, usize),
}

/// The system keyboard (`ISKeyboard`).
pub struct Keyboard {
    names: Vec<Option<Vec<u8>>>,
    pub(crate) status: [u8; 256],
    pub(crate) last: [u8; 256],
    pub(crate) modifiers: u32,
    pub(crate) keys_down: i32,
    pub(crate) last_keys_down: i32,
    /// Events were read on the last refresh (the original's name: set on any read, not only an overflow).
    pub(crate) overflowed: bool,
    suspended: bool,
    pub(super) presses: [PressHistory; 256],
}

impl Keyboard {
    /// The constructor: the keys named by `names` (UTF-8, in `KEY_CODES`' order; `None`: the English table), resumed (the
    /// state read), then the either-side keys "<left> and <right>"; left suspended.
    pub fn new(names: Option<&[Vec<u8>]>, mut dev: Option<&mut Device>) -> Keyboard {
        let mut k = Keyboard {
            names: vec![None; 256],
            status: [0; 256],
            last: [0; 256],
            modifiers: 0,
            keys_down: 0,
            last_keys_down: 0,
            overflowed: false,
            suspended: false,
            presses: [PressHistory::default(); 256],
        };
        for (i, &code) in KEY_CODES.iter().enumerate() {
            let name = match names {
                Some(n) => n.get(i).cloned().unwrap_or_default(),
                None => KEY_NAMES[i].as_bytes().to_vec(),
            };
            k.names[code as usize] = Some(name);
        }
        k.resume(dev.as_deref_mut());
        k.status = [0; 256];
        k.last = [0; 256];
        for (index, left, right) in EXTENDED {
            let mut name = k.names[left].clone().unwrap_or_default();
            name.extend_from_slice(b" and ");
            name.extend_from_slice(k.names[right].as_deref().unwrap_or_default());
            k.names[index] = Some(name);
        }
        k.overflowed = false;
        k.suspend(dev);
        k
    }

    pub fn kind(&self, index: usize) -> KeyKind {
        match EXTENDED.iter().find(|e| e.0 == index) {
            Some(&(_, left, right)) => KeyKind::Extended(left, right),
            None if index < 256 && self.names[index].is_some() => KeyKind::Key,
            None => KeyKind::None,
        }
    }

    /// A key's name (UTF-8).
    pub fn name(&self, index: usize) -> Option<&[u8]> {
        self.names.get(index)?.as_deref()
    }

    /// `GetEntity`: whether a key is there; an index past the table is an error.
    pub fn entity(&self, index: u32) -> Result<bool, InputError> {
        if index <= 255 {
            Ok(self.kind(index as usize) != KeyKind::None)
        } else {
            Err(InputError::BeyondEnd)
        }
    }

    pub(super) fn state(&self, key: crate::lle_enums::KeyCode) -> Option<KeyState> {
        let index = key as usize;
        self.entity(key as u32)
            .ok()?
            .then(|| KeyState { held: self.value(index) != 0, just_pressed: self.just_pressed(index) })
    }

    pub fn modifiers(&self) -> u32 {
        self.modifiers
    }

    pub fn should_update(&self) -> bool {
        self.overflowed || self.keys_down > 0 || self.last_keys_down > 0
    }

    pub fn is_suspended(&self) -> bool {
        self.suspended
    }

    /// `Refresh`: the buffered key events since the last call.
    pub fn refresh(&mut self, mut dev: Option<&mut Device>, time: u32, window: u32) {
        self.last_keys_down = self.keys_down;
        self.last = self.status;
        if self.overflowed {
            // Only real keys can start pairs. A completed pair is
            // visible for one refresh and has no pending first press.
            for pair in &mut self.presses {
                pair.double = false;
            }
        }
        self.overflowed = false;
        let mut data = [InputRecord::default(); 256];
        let Ok(RecordsRead { count, overflowed }) = read_records(dev.as_deref_mut(), Some(&mut data), 256) else {
            return;
        };
        if overflowed {
            self.overflowed = true;
            self.recompute(dev);
        } else if count > 0 {
            self.overflowed = true;
            for record in &data[..count as usize] {
                let ofs = record.offset as usize;
                if ofs > 255 {
                    continue; // the keyboard's device records scan codes 1..=0xff only
                }
                let modifier = modifier_state(record.offset);
                if record.data & 0x80 != 0 {
                    if self.status[ofs] & 1 == 0 {
                        self.keys_down = self.keys_down.wrapping_add(1);
                        self.status[ofs] = self.status[ofs].wrapping_add(1);
                    }
                    if ofs < 0xdd {
                        self.modifiers |= modifier;
                    }
                } else {
                    if self.status[ofs] & 1 != 0 {
                        self.keys_down = self.keys_down.wrapping_sub(1);
                        self.status[ofs] = self.status[ofs].wrapping_add(1);
                    }
                    if ofs < 0xdd {
                        self.modifiers ^= modifier;
                    }
                }
                if self.kind(ofs) == KeyKind::Key {
                    // The keyboard grants 200 ms more than a mouse click.
                    let pressed = pressed_amount(self.status[ofs], self.last[ofs]) > 0;
                    self.presses[ofs].observe(pressed, time, window.wrapping_add(200));
                }
            }
        }
    }

    /// Rereads the whole state (the buffered events discarded, the modifiers reset).
    fn recompute(&mut self, dev: Option<&mut Device>) {
        self.status = [0; 256];
        self.last = [0; 256];
        self.modifiers = 0;
        let Some(d) = dev else { return };
        let Ok(state) = d.key_state() else { return };
        let _ = d.read_records(None, u32::MAX);
        self.keys_down = 0;
        for (i, &s) in state.iter().enumerate() {
            if s & 0x80 == 0x80 {
                self.status[i] = 1;
                self.keys_down = self.keys_down.wrapping_add(1);
                if i < 0xdd {
                    self.modifiers |= modifier_state(i as u32);
                }
            } else {
                self.status[i] = 0;
            }
            // Reading a held key creates no press. Preserve any pending
            // first press for the next buffered transition.
            self.last[i] = self.status[i];
            self.presses[i].double = false;
        }
    }

    pub fn resume(&mut self, mut dev: Option<&mut Device>) {
        if let Some(d) = dev.as_deref_mut() {
            d.acquire();
        }
        self.suspended = false;
        self.recompute(dev);
    }

    pub fn suspend(&mut self, dev: Option<&mut Device>) {
        if let Some(d) = dev {
            d.unacquire();
        }
        self.suspended = true;
    }

    // ---- the entities, by index (an absent one reads as released)

    pub fn value(&self, index: usize) -> i32 {
        match self.kind(index) {
            KeyKind::Key => (self.status[index] & 1) as i32,
            KeyKind::Extended(l, r) => self.value(l) | self.value(r),
            KeyKind::None => 0,
        }
    }

    pub fn normalized_value(&self, index: usize) -> i32 {
        match self.kind(index) {
            KeyKind::Extended(l, r) => self.normalized_value(l) | self.normalized_value(r),
            _ => {
                if self.value(index) != 0 {
                    0x7fff
                } else {
                    0
                }
            }
        }
    }

    pub fn pressed_amount(&self, index: usize) -> u32 {
        match self.kind(index) {
            KeyKind::Key => pressed_amount(self.status[index], self.last[index]),
            KeyKind::Extended(..) => self.just_pressed(index) as u32,
            KeyKind::None => 0,
        }
    }

    pub fn unpressed_amount(&self, index: usize) -> u32 {
        match self.kind(index) {
            KeyKind::Key => unpressed_amount(self.status[index], self.last[index]),
            KeyKind::Extended(..) => self.just_unpressed(index) as u32,
            KeyKind::None => 0,
        }
    }

    pub fn just_pressed(&self, index: usize) -> bool {
        match self.kind(index) {
            KeyKind::Extended(l, r) => self.just_pressed(l) || self.just_pressed(r),
            _ => self.pressed_amount(index) > 0,
        }
    }

    pub fn just_unpressed(&self, index: usize) -> bool {
        match self.kind(index) {
            KeyKind::Extended(l, r) => self.just_unpressed(l) || self.just_unpressed(r),
            _ => self.unpressed_amount(index) > 0,
        }
    }

    /// A key's double press; never an either-side key's (the original's pair held copies of its two keys made at
    /// construction, whose double-press flags nothing updated).
    pub fn just_double_pressed(&self, index: usize) -> bool {
        self.kind(index) == KeyKind::Key && self.presses[index].double
    }
}

/// The mouse's entities: the X, Y, Z axes, then the left, right, middle and side buttons.
pub(crate) const MOUSE_ENTITY_COUNT: usize = 7;
const MOUSE_NAMES: [&str; MOUSE_ENTITY_COUNT] =
    ["X Axis", "Y Axis", "Z Axis", "Left button", "Right button", "Middle button", "Other button"];
/// The axes' granularity (DirectInput's: 1 for X and Y, `WHEEL_DELTA` for the wheel).
const AXIS_GRANULARITY: [i32; 3] = [1, 1, 120];

/// One physical button transition. On release, Shift includes the matching press.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub struct ButtonChange {
    pub down: bool,
    pub shift: bool,
}

/// The system mouse (`ISMouse`).
pub struct Mouse {
    pub(crate) buttons: [u8; 4],
    pub(crate) last_buttons: [u8; 4],
    shifted: [bool; 4],
    changes: [Vec<ButtonChange>; 4],
    pub(crate) state: MouseState,
    pub(crate) last_state: MouseState,
    pub(crate) overflowed: bool,
    use_buffered: bool,
    suspended: bool,
    pub(super) presses: [PressHistory; 4],
}

impl Mouse {
    /// The constructor: resumed (the state read), the buttons cleared, left suspended.
    pub fn new(mut dev: Option<&mut Device>) -> Mouse {
        let mut m = Mouse {
            buttons: [0; 4],
            last_buttons: [0; 4],
            shifted: [false; 4],
            changes: Default::default(),
            state: MouseState::default(),
            last_state: MouseState::default(),
            overflowed: false,
            use_buffered: true,
            suspended: false,
            presses: [PressHistory::default(); 4],
        };
        m.resume(dev.as_deref_mut());
        m.buttons = [0; 4];
        m.last_buttons = [0; 4];
        m.overflowed = false;
        m.suspend(dev);
        m
    }

    pub fn name(index: usize) -> Option<&'static [u8]> {
        MOUSE_NAMES.get(index).map(|n| n.as_bytes())
    }

    /// `GetEntity`: every index in range is an axis or a button.
    pub fn entity(index: u32) -> Result<bool, InputError> {
        if index < MOUSE_ENTITY_COUNT as u32 {
            Ok(true)
        } else {
            Err(InputError::BeyondEnd)
        }
    }

    pub fn should_update(&self) -> bool {
        self.overflowed
            || self.buttons != self.last_buttons
            || self.state.x != 0
            || self.state.y != 0
            || self.state.z != 0
    }

    pub fn set_use_buffered_movement(&mut self, used: bool) {
        self.use_buffered = used;
    }

    pub fn is_suspended(&self) -> bool {
        self.suspended
    }

    /// Clears the state, then reads the device's buttons and motion directly and flushes its buffer.
    fn recompute(&mut self, dev: Option<&mut Device>) {
        self.state = MouseState::default();
        self.last_state = MouseState::default();
        self.buttons = [0; 4];
        self.last_buttons = [0; 4];
        self.shifted = [false; 4];
        self.changes.iter_mut().for_each(Vec::clear);
        let Some(d) = dev else { return };
        match d.mouse_state() {
            Ok(state) => self.state = state,
            Err(NotAcquired) => return,
        }
        let _ = d.read_records(None, u32::MAX);
        for i in 0..4 {
            self.buttons[i] = (self.state.buttons[i] & 0x80 == 0x80) as u8;
        }
        if !self.use_buffered {
            self.state.x = 0;
            self.state.y = 0;
            self.state.z = 0;
        }
        self.last_buttons = self.buttons;
        self.last_state = self.state;
    }

    /// `Refresh`: the motion since the last call, the wheel and the buttons' presses and releases from the buffer.
    pub fn refresh(&mut self, mut dev: Option<&mut Device>, time: u32, window: u32) {
        self.last_state = self.state;
        self.last_buttons = self.buttons;
        self.changes.iter_mut().for_each(Vec::clear);
        let mut data = [InputRecord::default(); 256];
        let read = read_records(dev.as_deref_mut(), Some(&mut data), 256);
        self.state.x = 0;
        self.state.y = 0;
        self.state.z = 0;
        self.overflowed = false;
        if let Ok(RecordsRead { count: count @ 1.., overflowed }) = read {
            self.overflowed = true;
            if overflowed {
                self.recompute(dev);
            } else {
                if let Some(Ok(s)) = dev.map(Device::mouse_state) {
                    self.state.x = s.x;
                    self.state.y = s.y;
                }
                for record in &data[..count as usize] {
                    let value = record.data;
                    match record.offset {
                        12..=15 => {
                            let b = (record.offset - 12) as usize;
                            self.state.buttons[b] = value as u8;
                            let held = self.buttons[b] & 1 != 0;
                            if (value & 0x80 == 0x80 && !held) || (value == 0 && held) {
                                // Shift can be released before the mouse, even within this buffer.
                                // A new press starts a fresh click for this physical button.
                                self.shifted[b] = record.shift || (held && self.shifted[b]);
                                self.changes[b].push(ButtonChange { down: !held, shift: self.shifted[b] });
                                self.buttons[b] = self.buttons[b].wrapping_add(1);
                            }
                        }
                        8 => self.state.z = self.state.z.wrapping_add(value as i32),
                        _ => {}
                    }
                }
                if !self.use_buffered {
                    self.state.x = 0;
                    self.state.y = 0;
                    self.state.z = 0;
                }
            }
        }
        for b in 0..4 {
            let pressed = self.pressed_amount(3 + b) > 0;
            self.presses[b].observe(pressed, time, window);
        }
    }

    /// `RefreshXY`: the motion since the last read (zero when buffered movement is off).
    pub fn refresh_xy(&mut self, dev: Option<&mut Device>) {
        if let Some(Ok(s)) = dev.map(Device::mouse_state) {
            self.state.x = s.x;
            self.state.y = s.y;
        }
        if !self.use_buffered {
            self.state.x = 0;
            self.state.y = 0;
        }
    }

    pub fn resume(&mut self, mut dev: Option<&mut Device>) {
        if let Some(d) = dev.as_deref_mut() {
            d.acquire();
        }
        self.suspended = false;
        self.recompute(dev);
    }

    pub fn suspend(&mut self, dev: Option<&mut Device>) {
        if let Some(d) = dev {
            d.unacquire();
        }
        self.suspended = true;
    }

    /// No button is held any more, and none was released: a drag ends without the click it would have been. (The
    /// original's suspended mouse held its buttons on.)
    pub fn let_go(&mut self) {
        self.buttons = [0; 4];
        self.last_buttons = [0; 4];
    }

    // ---- the entities, by index 0..6

    pub fn value(&self, index: usize) -> i32 {
        match index {
            0 => self.state.x,
            1 => self.state.y,
            2 => self.state.z,
            3..=6 => (self.buttons[index - 3] & 1) as i32,
            _ => 0,
        }
    }

    pub fn normalized_value(&self, index: usize) -> i32 {
        match index {
            0..=2 => self.value(index) / AXIS_GRANULARITY[index],
            _ => {
                if self.value(index) != 0 {
                    0x7fff
                } else {
                    0
                }
            }
        }
    }

    pub fn pressed_amount(&self, index: usize) -> u32 {
        match index {
            3..=6 => pressed_amount(self.buttons[index - 3], self.last_buttons[index - 3]),
            _ => 0,
        }
    }

    pub fn unpressed_amount(&self, index: usize) -> u32 {
        match index {
            3..=6 => unpressed_amount(self.buttons[index - 3], self.last_buttons[index - 3]),
            _ => 0,
        }
    }

    pub fn just_double_pressed(&self, index: usize) -> bool {
        matches!(index, 3..=6) && self.presses[index - 3].double
    }

    pub(super) fn shifted_click(&self, index: usize) -> bool {
        matches!(index, 3..=6)
            && self.shifted[index - 3]
            && (self.value(index) != 0 || self.unpressed_amount(index) != 0)
    }

    pub(super) fn button_changes(&self, index: usize) -> Vec<ButtonChange> {
        match index {
            3..=6 => self.changes[index - 3].clone(),
            _ => Vec::new(),
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn key_table_is_unique_and_named() {
        let mut seen = [false; 256];
        for &c in &KEY_CODES {
            assert!(!seen[c as usize], "{c:#x} twice");
            seen[c as usize] = true;
            assert!(!(0xe0..=0xe2).contains(&c));
        }
        let k = Keyboard::new(None, None);
        assert_eq!(k.name(0x1e).unwrap(), b"A key");
        assert_eq!(k.name(0xe1).unwrap(), b"SHIFT key (left) and SHIFT key (right)");
        assert!(k.name(0).is_none());
        assert_eq!(k.entity(0), Ok(false));
        assert_eq!(k.entity(256), Err(InputError::BeyondEnd));
        assert_eq!(Mouse::entity(6), Ok(true));
        assert_eq!(Mouse::entity(7), Err(InputError::BeyondEnd));
    }

    #[test]
    fn resource_names_and_either_side_keys() {
        let names: Vec<Vec<u8>> = (0..KEY_CODES.len()).map(|i| format!("k{i}").into_bytes()).collect();
        let k = Keyboard::new(Some(&names), None);
        assert_eq!(k.name(0x01).unwrap(), b"k0");
        assert_eq!(k.name(0xe0).unwrap(), b"k28 and k102");
    }

    #[test]
    fn a_keyboard_sample_distinguishes_taps_holds_and_an_absent_key() {
        use crate::lle_enums::KeyCode;
        let mut d = Device::new();
        let mut k = Keyboard::new(None, Some(&mut d));
        k.resume(Some(&mut d));
        assert_eq!(k.state(KeyCode::NoKey), None);
        assert_eq!(k.state(KeyCode::F9), Some(KeyState::default()));
        d.key(KeyCode::F9 as u32, true);
        d.key(KeyCode::F9 as u32, false);
        d.key(0x2a, true);
        k.refresh(Some(&mut d), 1000, 250);
        assert_eq!(k.state(KeyCode::F9), Some(KeyState { held: false, just_pressed: true }));
        assert_eq!(k.state(KeyCode::Shift), Some(KeyState { held: true, just_pressed: true }));
        k.refresh(Some(&mut d), 1100, 250);
        assert_eq!(k.state(KeyCode::F9), Some(KeyState::default()));
        assert_eq!(k.state(KeyCode::Shift), Some(KeyState { held: true, just_pressed: false }));
    }

    #[test]
    fn a_pair_uses_a_strict_window_on_the_wrapping_clock() {
        let mut press = PressHistory::default();
        press.observe(true, u32::MAX - 49, 100);
        assert!(!press.double);
        press.observe(false, u32::MAX, 100);
        assert_eq!(press.time_ms, u32::MAX - 49);
        let mut boundary = press;
        press.observe(true, 49, 100);
        assert!(press.double);
        assert_eq!(press.time_ms, 0);
        boundary.observe(true, 50, 100);
        assert!(!boundary.double);
        assert_eq!(boundary.time_ms, 50);
        let mut first = PressHistory::default();
        first.observe(true, 1, 100);
        assert!(first.double);
    }

    #[test]
    fn resuming_a_held_key_preserves_the_first_press() {
        let mut d = Device::new();
        let mut k = Keyboard::new(None, Some(&mut d));
        k.resume(Some(&mut d));
        let shift = 0x2a;
        d.key(shift, true);
        k.refresh(Some(&mut d), 1_000, 250);
        k.suspend(Some(&mut d));
        k.resume(Some(&mut d));
        assert_eq!(k.value(shift as usize), 1);
        assert!(!k.just_pressed(shift as usize));
        assert!(!k.just_double_pressed(shift as usize));
        d.key(shift, false);
        d.key(shift, true);
        k.refresh(Some(&mut d), 1_449, 250);
        assert!(k.just_double_pressed(shift as usize));
    }

    #[test]
    fn press_release_and_double_press() {
        let mut d = Device::new();
        let mut k = Keyboard::new(None, Some(&mut d));
        k.resume(Some(&mut d));
        d.key(0x2a, true);
        k.refresh(Some(&mut d), 1000, 250);
        assert!(k.just_pressed(0x2a) && k.just_pressed(0xe1) && k.value(0xe1) == 1);
        assert_eq!(k.modifiers(), 1);
        assert_eq!(k.normalized_value(0xe1), 0x7fff);
        d.key(0x2a, false);
        d.key(0x2a, true);
        k.refresh(Some(&mut d), 1300, 250);
        assert_eq!((k.pressed_amount(0x2a), k.unpressed_amount(0x2a)), (1, 1));
        assert!(k.just_double_pressed(0x2a) && !k.just_double_pressed(0xe1));
        k.refresh(Some(&mut d), 1400, 250);
        assert!(!k.just_double_pressed(0x2a) && k.value(0x2a) == 1 && k.should_update());
    }

    #[test]
    fn mouse_wheel_and_buttons() {
        let mut d = Device::new();
        let mut m = Mouse::new(Some(&mut d));
        m.resume(Some(&mut d));
        d.mouse_wheel(-240);
        d.mouse_move(3, -4);
        d.mouse_button(1, true);
        m.refresh(Some(&mut d), 10, 250);
        assert_eq!((m.value(0), m.value(1), m.value(2), m.normalized_value(2)), (3, -4, -240, -2));
        assert!(m.pressed_amount(4) == 1 && m.value(4) == 1 && m.should_update());
        m.set_use_buffered_movement(false);
        d.mouse_move(5, 5);
        m.refresh_xy(Some(&mut d));
        assert_eq!((m.value(0), m.value(1)), (0, 0));
    }
}
