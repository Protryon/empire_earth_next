//! Control kinds, font sizing policy and the shared control border palette.

/// Bevel shadow and highlight from the original game startup, in GE floating-point RGB.
pub const BEVEL_DARK: [f32; 3] = [0.34765625, 0.39453125, 0.390625];
pub const BEVEL_LIGHT: [f32; 3] = [0.69140625, 0.76171875, 0.7578125];

/// UI database control type (UIControlsTable::CreateControl; >= 1000: EEUIManager::CreateUserDefinedControl)
/// (the original's `enum UIDbControlType`; its variants are `kDbControl<Name>`)
#[repr(u32)]
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum DbControlType {
    /// CreateBitmap (provisional name)
    Bitmap = 0,
    /// CreateButton: new UIButton (provisional name)
    Button = 1,
    /// CreateCheckBox (provisional name)
    CheckBox = 2,
    /// CreateComboBox: UIComboBox text box type 0 (an edit box) (provisional name)
    EditableComboBox = 3,
    /// CreateComboBox: UIComboBox text box type 1 (a text label; db GS Video Card Combo Box) (provisional name)
    ComboBox = 4,
    /// CreateEditBox: UIEditBox numbers only + multi-line; text set from the number (provisional name)
    NumberMultiLineEditBox = 5,
    /// CreateEditBox: UIEditBox numbers only, single line (provisional name)
    NumberEditBox = 6,
    /// CreateEditBox: UIEditBox multi-line (db CE Campaign Descrip. Edit Box) (provisional name)
    MultiLineEditBox = 7,
    /// CreateEditBox: UIEditBox single line (db Chat Text Edit Box) (provisional name)
    EditBox = 8,
    /// CreateListBox: UILBString (provisional name)
    ListBox = 9,
    /// CreateListBox: UILBString with inAutoSelect (select on mouse over) (provisional name)
    AutoSelectListBox = 10,
    /// CreateRadioButton (provisional name)
    RadioButton = 11,
    /// CreateRadioButton with inIsPushButton (db: GS Video Tab, MPS Join By IP Tab) (provisional name)
    RadioTab = 12,
    /// CreateStatusBar (provisional name)
    StatusBar = 13,
    /// CreateScrollBar style 0 (provisional name)
    HorizontalScrollBar = 14,
    /// CreateTextLabel: label type 0 (single line) (provisional name)
    TextLabel = 15,
    /// CreateTextLabel: label type 1 (multi-line with scroll bar) (provisional name)
    MultiLineTextLabel = 16,
    /// CreateSlider style 0 (provisional name)
    HorizontalSlider = 0x11,
    /// CreateSlider style 1 (provisional name)
    VerticalSlider = 0x12,
    /// CreateScrollBar style 1 (provisional name)
    VerticalScrollBar = 0x13,
    /// CreateTextLabel single line, text = the number in the string-table field (db CB Civ Pts Left (#)) (provisional name)
    NumberTextLabel = 0x14,
    /// CreateTextLabel multi-line, number text (provisional name)
    NumberMultiLineTextLabel = 0x15,
    /// CreateFileListBox (provisional name)
    FileListBox = 0x16,
    /// UIForm::Open takes it as mHelpTextLabel; single line (db Main Screen Tool Tips) (provisional name)
    HelpTextLabel = 0x18,
    /// UIForm::Open help text label, multi-line (db GS Help Roll Over Text Display) (provisional name)
    MultiLineHelpTextLabel = 0x19,
    /// CreateScrollingTextLabel: UITLScrolling (provisional name)
    ScrollingTextLabel = 0x1a,
    /// CreateButton: new UIBlinkingButton (provisional name)
    BlinkingButton = 0x1b,
    /// CreateButton: new UIScalableButton (provisional name)
    ScalableButton = 0x1c,
    /// no control (the original's CreateMovie: UIMovie; movies left the game) (provisional name)
    Movie = 0x1d,
    /// CreateGraph: new UILineGraph (provisional name)
    LineGraph = 0x1e,
    /// CreateButton: new UIDualButton (provisional name)
    DualButton = 0x1f,
    /// CreateFileComboBox: UIFileComboBox (provisional name)
    FileComboBox = 0x20,
    /// CreateUserDefinedControl: new EEUIFMGStatusButton (RTTI)
    StatusButton = 0x3e8,
    /// CreateUserDefinedControl: new EEUIMiniMap (RTTI)
    MiniMap = 0x3e9,
    /// CreateUserDefinedControl: new EEUIFMGErrorLog (RTTI)
    ErrorLog = 0x3eb,
    /// CreateUserDefinedControl: new EEUIFMGAttribute (RTTI)
    Attribute = 0x3ed,
    /// CreateUserDefinedControl: new EEUIFMGStatusBar (RTTI)
    MainGameStatusBar = 0x3ee,
    /// CreateUserDefinedControl: new EEUICSelectUnits (RTTI)
    SelectUnits = 0x3ef,
    /// CreateUserDefinedControl: new EEUICCommandUnits (RTTI)
    CommandUnits = 0x3f0,
    /// CreateUserDefinedControl: new EEUICPortrait (RTTI)
    Portrait = 0x3f1,
    /// CreateUserDefinedControl: new EEUICChatLine (RTTI)
    ChatLine = 0x3f2,
    /// CreateUserDefinedControl: new EECBUIListBox (RTTI)
    CBListBox = 0x3f3,
    /// CreateUserDefinedControl: new EEUICWonNetStatBox (RTTI)
    WonNetStatBox = 0x3f5,
    /// CreateUserDefinedControl: new EEUICUnitIconBar (RTTI)
    UnitIconBar = 0x3f6,
    /// CreateUserDefinedControl: new EEUIBSavedGroup (RTTI)
    SavedGroup = 0x3f7,
    /// CreateUserDefinedControl: new EEUIPGSLineGraph (RTTI)
    PGSLineGraph = 0x3f8,
    /// CreateUserDefinedControl: new EEUICPing (RTTI)
    Ping = 0x3f9,
    /// CreateUserDefinedControl: new EEUICWonNetRoomsBox (RTTI)
    WonNetRoomsBox = 0x3fa,
    /// CreateUserDefinedControl: new EEUICWonNetGamesBox (RTTI)
    WonNetGamesBox = 0x3fb,
}

use DbControlType as T;

const EDITABLE_COMBO_BOX: u32 = T::EditableComboBox as u32;
const COMBO_BOX: u32 = T::ComboBox as u32;
const NUMBER_MULTI_LINE_EDIT_BOX: u32 = T::NumberMultiLineEditBox as u32;
const MULTI_LINE_EDIT_BOX: u32 = T::MultiLineEditBox as u32;
const LIST_BOX: u32 = T::ListBox as u32;
const AUTO_SELECT_LIST_BOX: u32 = T::AutoSelectListBox as u32;
const MULTI_LINE_TEXT_LABEL: u32 = T::MultiLineTextLabel as u32;
const NUMBER_MULTI_LINE_TEXT_LABEL: u32 = T::NumberMultiLineTextLabel as u32;
const FILE_LIST_BOX: u32 = T::FileListBox as u32;
const MULTI_LINE_HELP_TEXT_LABEL: u32 = T::MultiLineHelpTextLabel as u32;
const SCROLLING_TEXT_LABEL: u32 = T::ScrollingTextLabel as u32;

/// `SetupFont`: a scaled font's size follows the window (not the control) when asked, and always for the controls
/// with lines of text (combo boxes, multi-line edit boxes and labels, list boxes, the scrolling label).
pub fn font_scales_to_window(control_type: u32, scale_to_window: bool) -> bool {
    scale_to_window
        || matches!(
            control_type,
            EDITABLE_COMBO_BOX
                | COMBO_BOX
                | NUMBER_MULTI_LINE_EDIT_BOX
                | MULTI_LINE_EDIT_BOX
                | LIST_BOX
                | AUTO_SELECT_LIST_BOX
                | MULTI_LINE_TEXT_LABEL
                | NUMBER_MULTI_LINE_TEXT_LABEL
                | FILE_LIST_BOX
                | MULTI_LINE_HELP_TEXT_LABEL
                | SCROLLING_TEXT_LABEL
        )
}
