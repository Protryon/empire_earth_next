//! Constructor traces for controls absent from the retail HUD. Only the frozen table replay uses these.
use super::*;

mod ty {
    use crate::ids::UIDbControlType as T;
    pub(crate) const BUTTON: u32 = T::kDbControlButton as u32;
    pub(crate) const CHECK_BOX: u32 = T::kDbControlCheckBox as u32;
    pub(crate) const EDITABLE_COMBO_BOX: u32 = T::kDbControlEditableComboBox as u32;
    pub(crate) const COMBO_BOX: u32 = T::kDbControlComboBox as u32;
    pub(crate) const NUMBER_MULTI_LINE_EDIT_BOX: u32 = T::kDbControlNumberMultiLineEditBox as u32;
    pub(crate) const NUMBER_EDIT_BOX: u32 = T::kDbControlNumberEditBox as u32;
    pub(crate) const MULTI_LINE_EDIT_BOX: u32 = T::kDbControlMultiLineEditBox as u32;
    pub(crate) const EDIT_BOX: u32 = T::kDbControlEditBox as u32;
    pub(crate) const LIST_BOX: u32 = T::kDbControlListBox as u32;
    pub(crate) const AUTO_SELECT_LIST_BOX: u32 = T::kDbControlAutoSelectListBox as u32;
    pub(crate) const RADIO_BUTTON: u32 = T::kDbControlRadioButton as u32;
    pub(crate) const RADIO_TAB: u32 = T::kDbControlRadioTab as u32;
    pub(crate) const STATUS_BAR: u32 = T::kDbControlStatusBar as u32;
    pub(crate) const HORIZONTAL_SCROLL_BAR: u32 = T::kDbControlHorizontalScrollBar as u32;
    pub(crate) const TEXT_LABEL: u32 = T::kDbControlTextLabel as u32;
    pub(crate) const MULTI_LINE_TEXT_LABEL: u32 = T::kDbControlMultiLineTextLabel as u32;
    pub(crate) const HORIZONTAL_SLIDER: u32 = T::kDbControlHorizontalSlider as u32;
    pub(crate) const VERTICAL_SLIDER: u32 = T::kDbControlVerticalSlider as u32;
    pub(crate) const VERTICAL_SCROLL_BAR: u32 = T::kDbControlVerticalScrollBar as u32;
    pub(crate) const NUMBER_TEXT_LABEL: u32 = T::kDbControlNumberTextLabel as u32;
    pub(crate) const NUMBER_MULTI_LINE_TEXT_LABEL: u32 = T::kDbControlNumberMultiLineTextLabel as u32;
    pub(crate) const FILE_LIST_BOX: u32 = T::kDbControlFileListBox as u32;
    pub(crate) const HELP_TEXT_LABEL: u32 = T::kDbControlHelpTextLabel as u32;
    pub(crate) const MULTI_LINE_HELP_TEXT_LABEL: u32 = T::kDbControlMultiLineHelpTextLabel as u32;
    pub(crate) const BLINKING_BUTTON: u32 = T::kDbControlBlinkingButton as u32;
    pub(crate) const SCALABLE_BUTTON: u32 = T::kDbControlScalableButton as u32;
    pub(crate) const LINE_GRAPH: u32 = T::kDbControlLineGraph as u32;
    pub(crate) const DUAL_BUTTON: u32 = T::kDbControlDualButton as u32;
    pub(crate) const FILE_COMBO_BOX: u32 = T::kDbControlFileComboBox as u32;
}
const PRESSED: usize = 1;
const FOCUSED: usize = 2;
const DOWN_SOUND: usize = 3;
const UP_SOUND: usize = 4;

/// [`EeUiTableSet::SetupText`]'s classes.
const TEXT_BUTTON: isize = 0;
const TEXT_CHECK: isize = 1;
const TEXT_COMBO: isize = 2;
const TEXT_EDIT: isize = 3;
const TEXT_LIST: isize = 4;
const TEXT_RADIO: isize = 5;
const TEXT_STATUS: isize = 7;

impl EeUiControlsTable {
    fn string(&self, id: i32, m: isize) -> isize {
        self.op(Op::TblStringNew, id as isize, 0, 0, m)
    }

    fn bitmap(&self, which: isize, r: UiRect, m: isize) -> isize {
        self.op_f(Op::TblBitmapNew, which, 0, 0, m, rect_buf(r))
    }

    fn release_bitmap(&self, b: isize) {
        self.op(Op::TblBitmapRelease, b, 0, 0, 0);
    }

    /// A constructor's record with the arguments every control takes.
    fn make_args(&self, kind: EeUiTableKind, form: isize, r: UiRect) -> EeUiTableMake {
        let f = self.fields();
        let zero = UiRect::new(0.0, 0.0, 0.0, 0.0);
        EeUiTableMake {
            kind,
            id: f.id as u32,
            form,
            index: f.form_index as u32,
            border: f.border_thickness as u32,
            font: self.font(),
            text: 0,
            strings: 0,
            normal: 0,
            focused: 0,
            pressed: 0,
            style: 0,
            max_chars: f.max_chars,
            blink_rate: f.blink_rate,
            list_height: 0,
            flag_a: false,
            flag_b: false,
            flag_c: false,
            rect: r,
            normal_rect: zero,
            focused_rect: zero,
            pressed_rect: zero,
            length: 0.0,
            chars: core::ptr::null(),
        }
    }

    fn construct(&self, args: &EeUiTableMake) -> isize {
        self.op(Op::TblMake, args as *const EeUiTableMake as isize, 0, 0, 0)
    }

    // ---- the factories (CreateControl's switch)

    fn create_bitmap(&self, m: isize, r: UiRect) -> isize {
        let form = self.form(m);
        let normal = if self.has_name(NORMAL) { self.bitmap(0, r, m) } else { 0 };
        let mut a = self.make_args(EeUiTableKind::Bitmap, form, r);
        a.normal = normal;
        let ctl = self.construct(&a);
        if normal != 0 {
            self.release_bitmap(normal);
        }
        ctl
    }

    fn create_scrolling_label(&self, m: isize, r: UiRect) -> isize {
        let form = self.form(m);
        let text = self.string(self.fields().string_table_begin.max(0), m);
        let mut a = self.make_args(EeUiTableKind::ScrollingLabel, form, r);
        a.text = text;
        let ctl = self.construct(&a);
        self.set(ctl, EeUiTableSet::SetupText, TEXT_LABEL, 0);
        self.op(Op::TblStringDelete, text, 0, 0, 0);
        ctl
    }

    fn name_ptr(&self, i: usize) -> isize {
        self.with(|s| s.names[i].as_ptr() as isize)
    }

    fn sounds(&self, ctl: isize) {
        if self.has_name(DOWN_SOUND) {
            self.set(ctl, EeUiTableSet::ButtonDownSound, self.name_ptr(DOWN_SOUND), 0);
        }
        // Fixed (kept): the up sound used to be the down sound
        if self.has_name(UP_SOUND) {
            self.set(ctl, EeUiTableSet::ButtonUpSound, self.name_ptr(UP_SOUND), 0);
        }
    }

    fn create_button(&self, m: isize, r: UiRect) -> isize {
        let form = self.form(m);
        let normal = if self.has_name(NORMAL) { self.bitmap(0, r, m) } else { 0 };
        let pressed = if self.has_name(PRESSED) { self.bitmap(1, r, m) } else { 0 };
        let focused = if self.has_name(FOCUSED) { self.bitmap(2, r, m) } else { 0 };
        let d = self.data();
        let kind = match d.fields.control_type {
            ty::BUTTON => EeUiTableKind::Button,
            ty::BLINKING_BUTTON => EeUiTableKind::BlinkingButton,
            ty::SCALABLE_BUTTON => EeUiTableKind::ScalableButton,
            _ => EeUiTableKind::DualButton,
        };
        let mut a = self.make_args(kind, form, r);
        a.normal = normal;
        a.focused = focused;
        a.pressed = pressed;
        a.normal_rect = d.normal_rect;
        a.focused_rect = d.focused_rect;
        a.pressed_rect = d.pressed_rect;
        let ctl = self.construct(&a);
        for b in [normal, pressed, focused] {
            if b != 0 {
                self.release_bitmap(b);
            }
        }
        let font = self.font();
        if d.fields.string_table_begin > 0 || font != 0 {
            let id = if d.fields.string_table_begin > 0 { d.fields.string_table_begin } else { 0 };
            let text = self.string(id, m);
            self.set(ctl, EeUiTableSet::ButtonText, text, font);
            self.set_color(ctl, EeUiTableSet::ButtonFocusedColor, d.focused_line);
            self.set(ctl, EeUiTableSet::SetupText, TEXT_BUTTON, 0);
            self.sounds(ctl);
            self.op(Op::TblStringDelete, text, 0, 0, 0);
        } else {
            self.sounds(ctl);
        }
        ctl
    }

    fn create_check_box(&self, m: isize, r: UiRect) -> isize {
        let form = self.form(m);
        let f = self.fields();
        let text = self.string(if f.string_table_begin > 0 { f.string_table_begin } else { 0 }, m);
        let mut a = self.make_args(EeUiTableKind::CheckBox, form, r);
        a.text = text;
        a.flag_a = f.scale_to_control;
        let ctl = self.construct(&a);
        self.set(ctl, EeUiTableSet::SetupText, TEXT_CHECK, 0);
        if f.start_checked {
            self.set(ctl, EeUiTableSet::CheckSetChecked, 1, 0);
        }
        self.sounds(ctl);
        self.op(Op::TblStringDelete, text, 0, 0, 0);
        ctl
    }

    /// The combo boxes' setters after the constructor.
    fn combo_setup(&self, ctl: isize) {
        let d = self.data();
        self.set(ctl, EeUiTableSet::SetupText, TEXT_COMBO, 0);
        self.set_color(ctl, EeUiTableSet::ComboFocusedRect, d.focused_line);
        self.set_color(ctl, EeUiTableSet::ComboSelectedBg, d.selected_list_box);
        if d.fields.start_current_selection > 0 {
            self.set(ctl, EeUiTableSet::ComboSelection, d.fields.start_current_selection as isize, 0);
        }
        self.set_float(ctl, EeUiTableSet::ComboTextBoxOpacity, d.fields.text_box_opacity);
        self.set_color(ctl, EeUiTableSet::ComboTextBoxColor, d.background);
        self.set(ctl, EeUiTableSet::ComboListAlwaysDirty, d.fields.list_box_always_dirty as isize, 0);
    }

    fn create_combo_box(&self, m: isize, r: UiRect) -> isize {
        let form = self.form(m);
        let strings = self.op(Op::TblStringsNew, 0, 0, 0, m);
        let f = self.fields();
        let font_height = if f.scale_to_control { self.op(Op::TblFontHeight, self.font(), 0, 0, 0) as i32 } else { 0 };
        let (list, height) = ct::combo_list(&r, f.scale_to_control, font_height, f.border_thickness);
        let mut a = self.make_args(EeUiTableKind::ComboBox, form, list);
        a.style = if f.control_type == ty::EDITABLE_COMBO_BOX { 0 } else { 1 };
        a.strings = strings;
        a.list_height = height;
        let ctl = self.construct(&a);
        self.combo_setup(ctl);
        self.op(Op::TblStringsDelete, strings, 0, 0, 0);
        ctl
    }

    fn create_file_combo_box(&self, m: isize, r: UiRect) -> isize {
        let form = self.form(m);
        let strings = self.op(Op::TblStringsNew, 0, 0, 0, m);
        let (width, height) = ct::file_combo_size(&r);
        let mut a = self.make_args(EeUiTableKind::FileComboBox, form, r);
        a.style = 1;
        a.strings = strings;
        a.length = width;
        a.list_height = height;
        let ctl = self.construct(&a);
        self.combo_setup(ctl);
        self.op(Op::TblStringsDelete, strings, 0, 0, 0);
        ctl
    }

    fn create_edit_box(&self, m: isize, r: UiRect) -> isize {
        let form = self.form(m);
        let d = self.data();
        let t = d.fields.control_type;
        let numbers = t == ty::NUMBER_MULTI_LINE_EDIT_BOX || t == ty::NUMBER_EDIT_BOX;
        let mut a = self.make_args(EeUiTableKind::EditBox, form, r);
        a.flag_a = numbers;
        a.flag_b = t == ty::NUMBER_MULTI_LINE_EDIT_BOX || t == ty::MULTI_LINE_EDIT_BOX;
        a.flag_c = d.fields.start_checked;
        let ctl = self.construct(&a);
        self.set(ctl, EeUiTableSet::SetupText, TEXT_EDIT, 0);
        let mut text = 0;
        if numbers {
            self.set(ctl, EeUiTableSet::EditNumber, d.fields.string_table_begin as isize, 0);
        } else if d.fields.string_table_begin > 0 {
            text = self.string(d.fields.string_table_begin, m);
            self.set(ctl, EeUiTableSet::EditText, text, 0);
        }
        self.set_color(ctl, EeUiTableSet::EditSelectedBg, d.selected_list_box);
        if text != 0 {
            self.op(Op::TblStringDelete, text, 0, 0, 0);
        }
        ctl
    }

    /// The list boxes' colours and scroll bar after the constructor.
    fn list_setup(&self, ctl: isize) {
        let d = self.data();
        self.set(ctl, EeUiTableSet::SetupText, TEXT_LIST, 0);
        self.set_color(ctl, EeUiTableSet::ListFocusedRect, d.focused_line);
        self.set_color(ctl, EeUiTableSet::ListSelectedBg, d.selected_list_box);
        self.set_float(ctl, EeUiTableSet::ListScrollOpacity, d.fields.scroll_bar_bg_opacity);
    }

    fn list_selection(&self, ctl: isize) {
        let sel = self.fields().start_current_selection;
        if sel > 0 {
            self.set(ctl, EeUiTableSet::ListSelection, sel as isize, 0);
        }
    }

    fn create_file_list_box(&self, m: isize, r: UiRect) -> isize {
        let form = self.form(m);
        let ctl = self.construct(&self.make_args(EeUiTableKind::FileListBox, form, r));
        self.list_setup(ctl);
        let strings = self.op(Op::TblStringsNew, 0, 0, 0, m);
        self.set(ctl, EeUiTableSet::FileListExtensions, strings, 0);
        self.list_selection(ctl);
        self.op(Op::TblStringsDelete, strings, 0, 0, 0);
        ctl
    }

    fn create_list_box(&self, m: isize, r: UiRect) -> isize {
        let form = self.form(m);
        let strings = self.op(Op::TblStringsNew, 0, 0, 0, m);
        let mut a = self.make_args(EeUiTableKind::ListBox, form, r);
        a.strings = strings;
        a.flag_a = self.fields().control_type == ty::AUTO_SELECT_LIST_BOX;
        let ctl = self.construct(&a);
        self.list_setup(ctl);
        self.list_selection(ctl);
        self.op(Op::TblStringsDelete, strings, 0, 0, 0);
        ctl
    }

    fn create_radio_button(&self, m: isize, r: UiRect) -> isize {
        let form = self.form(m);
        let f = self.fields();
        let text = self.string(if f.string_table_begin > 0 { f.string_table_begin } else { 0 }, m);
        let mut a = self.make_args(EeUiTableKind::RadioButton, form, r);
        a.text = text;
        a.flag_a = f.control_type == ty::RADIO_TAB;
        a.flag_b = f.start_checked;
        a.flag_c = f.scale_to_control;
        let ctl = self.construct(&a);
        if self.op(Op::TblStringLength, text, 0, 0, 0) > 0 {
            self.set(ctl, EeUiTableSet::SetupText, TEXT_RADIO, 0);
        }
        self.sounds(ctl);
        if self.has_name(NORMAL) {
            let b = self.bitmap(0, r, m);
            self.set(ctl, EeUiTableSet::RadioUpUnchecked, b, 0);
            self.release_bitmap(b);
        }
        if self.has_name(PRESSED) {
            let b = self.bitmap(1, r, m);
            self.set(ctl, EeUiTableSet::RadioPressed, b, 0);
            self.release_bitmap(b);
        }
        self.op(Op::TblStringDelete, text, 0, 0, 0);
        ctl
    }

    // Only the original table replay builds standalone bars and sliders.
    // The controls embedded in lists and scroll bars use the live part factory.
    fn create_scroll_bar(&self, m: isize, r: UiRect) -> isize {
        let form = self.form(m);
        let f = self.fields();
        let vertical = f.control_type == ty::VERTICAL_SCROLL_BAR;
        let mut a = self.make_args(EeUiTableKind::ScrollBar, form, r);
        a.length = ct::scroll_bar_length(&r, vertical);
        a.style = vertical as i32;
        let ctl = self.construct(&a);
        self.set(ctl, EeUiTableSet::ScrollRange, f.start_range as isize, f.end_range as isize);
        self.set(ctl, EeUiTableSet::ScrollValue, f.current_range as isize, 0);
        ctl
    }

    /// The string a label starts with: the string table's, but for the number types (they show the number).
    fn label_text(&self, m: isize) -> isize {
        let f = self.fields();
        let t = f.control_type;
        let id = if t != ty::NUMBER_TEXT_LABEL && t != ty::NUMBER_MULTI_LINE_TEXT_LABEL && f.string_table_begin > 0 {
            f.string_table_begin
        } else {
            0
        };
        self.string(id, m)
    }

    fn create_slider(&self, m: isize, r: UiRect) -> isize {
        let form = self.form(m);
        let f = self.fields();
        let mut a = self.make_args(EeUiTableKind::Slider, form, r);
        a.style = (f.control_type == ty::VERTICAL_SLIDER) as i32;
        let ctl = self.construct(&a);
        self.set(ctl, EeUiTableSet::SliderRange, f.start_range as isize, f.end_range as isize);
        self.set(ctl, EeUiTableSet::SliderValue, f.current_range as isize, 0);
        let page = ct::slider_page_size(f.start_range, f.end_range, f.page_size);
        self.set(ctl, EeUiTableSet::SliderPage, page as isize, 0);
        ctl
    }

    fn create_status_bar(&self, m: isize, r: UiRect) -> isize {
        let form = self.form(m);
        let d = self.data();
        let f = d.fields;
        let ctl = self.construct(&self.make_args(EeUiTableKind::StatusBar, form, r));
        self.set(ctl, EeUiTableSet::StatusRange, f.start_range as isize, f.end_range as isize);
        self.set(ctl, EeUiTableSet::StatusValue, f.current_range as isize, 0);
        self.set_color(ctl, EeUiTableSet::StatusColor, d.text_foreground);
        self.set_float(ctl, EeUiTableSet::StatusOpacity, f.text_box_opacity);
        if f.string_table_begin > 0 {
            let text = self.string(f.string_table_begin, m);
            self.set(ctl, EeUiTableSet::StatusText, text, self.font());
            self.set_color(ctl, EeUiTableSet::StatusFocusedColor, d.focused_line);
            self.set(ctl, EeUiTableSet::SetupText, TEXT_STATUS, 0);
            self.op(Op::TblStringDelete, text, 0, 0, 0);
        }
        ctl
    }

    fn create_text_label(&self, m: isize, r: UiRect) -> isize {
        let form = self.form(m);
        let text = self.label_text(m);
        let f = self.fields();
        let t = f.control_type;
        let mut a = self.make_args(EeUiTableKind::TextLabel, form, r);
        a.text = text;
        a.style =
            matches!(t, ty::MULTI_LINE_TEXT_LABEL | ty::NUMBER_MULTI_LINE_TEXT_LABEL | ty::MULTI_LINE_HELP_TEXT_LABEL)
                as i32;
        let ctl = self.construct(&a);
        self.set(ctl, EeUiTableSet::SetupText, TEXT_LABEL, 0);
        if t != ty::TEXT_LABEL && t != ty::MULTI_LINE_TEXT_LABEL {
            self.set(ctl, EeUiTableSet::LabelNumber, f.string_table_begin as isize, 0);
        }
        self.set(ctl, EeUiTableSet::LabelAlign, f.text_alignment as isize, 0);
        self.set_float(ctl, EeUiTableSet::LabelScrollOpacity, f.scroll_bar_bg_opacity);
        self.set(ctl, EeUiTableSet::LabelFit, f.fit_rect_to_text as isize, 0);
        self.op(Op::TblStringDelete, text, 0, 0, 0);
        ctl
    }

    pub(super) fn replay_factory(&self, m: isize, r: UiRect, kind: u32) -> isize {
        match kind {
            super::ty::BITMAP => self.create_bitmap(m, r),
            super::ty::SCROLLING_TEXT_LABEL => self.create_scrolling_label(m, r),
            ty::BUTTON | ty::BLINKING_BUTTON | ty::SCALABLE_BUTTON | ty::DUAL_BUTTON => self.create_button(m, r),
            ty::CHECK_BOX => self.create_check_box(m, r),
            ty::EDITABLE_COMBO_BOX | ty::COMBO_BOX => self.create_combo_box(m, r),
            // Summary graphs are rendered from statistics by iced.
            ty::LINE_GRAPH => 0,
            ty::NUMBER_MULTI_LINE_EDIT_BOX | ty::NUMBER_EDIT_BOX | ty::MULTI_LINE_EDIT_BOX | ty::EDIT_BOX => {
                self.create_edit_box(m, r)
            }
            ty::LIST_BOX | ty::AUTO_SELECT_LIST_BOX => self.create_list_box(m, r),
            ty::RADIO_BUTTON | ty::RADIO_TAB => self.create_radio_button(m, r),
            ty::STATUS_BAR => self.create_status_bar(m, r),
            ty::HORIZONTAL_SCROLL_BAR | ty::VERTICAL_SCROLL_BAR => self.create_scroll_bar(m, r),
            ty::TEXT_LABEL
            | ty::MULTI_LINE_TEXT_LABEL
            | ty::NUMBER_TEXT_LABEL
            | ty::NUMBER_MULTI_LINE_TEXT_LABEL
            | ty::HELP_TEXT_LABEL
            | ty::MULTI_LINE_HELP_TEXT_LABEL => self.create_text_label(m, r),
            ty::HORIZONTAL_SLIDER | ty::VERTICAL_SLIDER => self.create_slider(m, r),
            ty::FILE_LIST_BOX => self.create_file_list_box(m, r),
            ty::FILE_COMBO_BOX => self.create_file_combo_box(m, r),

            _ => 0,
        }
    }
}
