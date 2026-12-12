//! Constructor arguments for the editor's programmatically created controls.
//! Historical variants remain available to the retail table replay.

use crate::rect::UiRect;
use core::ffi::{c_char, c_void};

/// The control classes a table makes ([`EeUiTableMake::kind`]).
#[repr(u32)]
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum EeUiTableKind {
    #[cfg(test)]
    Bitmap = 0,
    Button = 1,
    #[cfg(test)]
    BlinkingButton = 2,
    #[cfg(test)]
    ScalableButton = 3,
    #[cfg(test)]
    DualButton = 4,
    #[cfg(test)]
    CheckBox = 5,
    #[cfg(test)]
    ComboBox = 6,
    #[cfg(test)]
    FileComboBox = 7,
    #[cfg(test)]
    EditBox = 8,
    #[cfg(test)]
    FileListBox = 9,
    #[cfg(test)]
    ListBox = 11,
    #[cfg(test)]
    RadioButton = 12,
    #[cfg(test)]
    ScrollBar = 13,
    #[cfg(test)]
    ScrollingLabel = 14,
    #[cfg(test)]
    Slider = 15,
    #[cfg(test)]
    StatusBar = 16,
    #[cfg(test)]
    TextLabel = 17,
}

/// Each kind reads the fields its constructor takes.
#[derive(Clone, Copy, Debug)]
pub struct EeUiTableMake {
    pub kind: EeUiTableKind,
    pub id: u32,
    pub form: isize,
    pub index: u32,
    pub border: u32,
    pub font: isize,
    /// A `UWideString`.
    pub text: isize,
    /// A `std::vector<UWideString>`.
    pub strings: isize,
    pub normal: isize,
    pub focused: isize,
    pub pressed: isize,
    /// The combo box's text box type, the scroll bar's and slider's style, the label's type.
    pub style: i32,
    pub max_chars: i32,
    pub blink_rate: i32,
    /// The combo boxes' list height.
    pub list_height: i32,
    /// The edit box's numbers only, the list box's auto-select, the radio button's push button (a tab), the check
    /// box's bitmap scale.
    pub flag_a: bool,
    /// The edit box's multi-line, the radio button's start check.
    pub flag_b: bool,
    /// The edit box's start check (`mStartChecked`), the radio button's bitmap scale.
    pub flag_c: bool,
    pub rect: UiRect,
    pub normal_rect: UiRect,
    pub focused_rect: UiRect,
    pub pressed_rect: UiRect,
    /// The scroll bar's length, the file combo box's width.
    pub length: f32,
    /// The text label's text as characters, when `text` is 0 (a maker of Rust's: `direct::make`).
    pub chars: *const c_char,
}

impl EeUiTableMake {
    /// The arguments every control takes, the rest zero (a maker of Rust's: `direct::make`).
    pub fn of(kind: EeUiTableKind, id: u32, form: *mut c_void, index: u32, border: u32, rect: UiRect) -> Self {
        let zero = UiRect::new(0.0, 0.0, 0.0, 0.0);
        EeUiTableMake {
            kind,
            id,
            form: form as isize,
            index,
            border,
            font: 0,
            text: 0,
            strings: 0,
            normal: 0,
            focused: 0,
            pressed: 0,
            style: 0,
            max_chars: 0,
            blink_rate: 0,
            list_height: 0,
            flag_a: false,
            flag_b: false,
            flag_c: false,
            rect,
            normal_rect: zero,
            focused_rect: zero,
            pressed_rect: zero,
            length: 0.0,
            chars: core::ptr::null(),
        }
    }
}
