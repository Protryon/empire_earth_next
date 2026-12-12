//! Constructor records for the archived control table replay.

use crate::rect::UiRect;

/// The control classes a table makes ([`EeUiTableMake::kind`]).
#[repr(u32)]
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum EeUiTableKind {
    Bitmap = 0,
    Button = 1,
    BlinkingButton = 2,
    ScalableButton = 3,
    DualButton = 4,
    CheckBox = 5,
    ComboBox = 6,
    FileComboBox = 7,
    EditBox = 8,
    FileListBox = 9,
    ListBox = 11,
    RadioButton = 12,
    ScrollBar = 13,
    ScrollingLabel = 14,
    Slider = 15,
    StatusBar = 16,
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
}
