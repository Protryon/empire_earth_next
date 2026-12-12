//! `extern "C"` for the screens that are Rust's whole (`menus.rs`, `settings_form.rs`): `EEScreenEvent::ProcessEvent`'s
//! dispatch, the control-event table, the menus' state, and the host over the C++ calls (`ee_screenscpp_*`,
//! `UI Events/EEScreens.cpp`).
#![allow(clippy::missing_safety_doc)]

use core::ffi::c_void;
use std::sync::Mutex;

use crate::screens::menus::*;
use crate::screens::single_player::EeScreensSinglePlayerSlot;

/// The menus' state (the UI thread's; locked only around its own reads and writes).
pub(crate) static MENUS: Mutex<Menus> = Mutex::new(Menus {
    descriptions: [Vec::new(), Vec::new(), Vec::new(), Vec::new()],
    first_scenarios: [Vec::new(), Vec::new(), Vec::new(), Vec::new()],
});

/// The event's form and entity (`UIForm*`, `UIEntity*`).
pub(crate) struct Form(pub(crate) *mut c_void, pub(crate) *mut c_void);

/// The toolkit's list trigger that fires when the selection changes (`kListSelectionChanged`).
const TRIGGER_SELECTION_CHANGED: u32 = 0x3eb;

/// A model-backed screen's form (`iced_ui::nav`): never created; its controls are its screen's model's.
fn model_backed(form: u32) -> bool {
    !crate::iced_ui::creates_toolkit_form(form)
}

/// A call on a control of a model-backed screen's form: what the toolkit's list, label and trigger calls did, now on
/// the screen's model (`iced_ui::nav::Model`).
pub(crate) enum ControlCall<'a> {
    ListClear,
    ListCount,
    /// `ChangeSelectionIndex(line, true, false)`: the selection-changed trigger's event fires
    ListSelect(u32),
    ListSelection,
    ListLine(u32),
    ListAppend(&'a [u8]),
    /// a text label's `DeleteArray` and `AppendText`, and its text read back
    SetLabel(&'a [u8]),
    Label,
    /// `SetTriggerEvent(kListSelectionChanged, event)` on a list or a combo box (a button's trigger is the iced
    /// screen's own press)
    SetSelectionEvent(u32),
    /// a combo box's `DeleteAllEntries`
    ComboClear,
    ComboAppend(&'a [u8]),
    /// `SetCurrentSelection(line)`: the selection-changed trigger's event fires
    ComboSelect(u32),
    ComboSelection,
    /// a text label's `AppendText`
    AppendLabel(&'a [u8]),
    /// a text label's `SetAlignment`: centred (true) or left aligned
    CenterLabel(bool),
    /// `SetDisplayMode(mode)`
    DisplayMode(u32),
    /// `SetTriggerEvent(trigger, event)` on a control
    Trigger(crate::iced_ui::nav::Trigger, u32),
    /// `SetStringTableID(id)`: the control's help string
    StringId(u32),
    /// the form's `AddHotKey` and `RemoveAllHotKeys`
    HotKey(crate::iced_ui::nav::HotKey),
    ClearHotKeys,
    /// a radio button's `Check` (the event hung on its check fires when it was not checked) and `GetIsChecked`
    CheckRadio,
    RadioChecked,
    /// an edit box's text (`GetText`)
    EditText,
    /// a check box's `SetChecked` (the event hung on its check or uncheck fires) and `GetIsChecked`
    SetChecked(bool),
    Checked,
    /// a text label's text as a number (`GetTextAsInt(0)`)
    LabelNumber,
    /// diplomacy's tribute buttons: the pending tribute set (what their texts held) and read
    SetTribute(i32),
    Tribute,
    /// the control whose trigger fired the running event (its index; 0 for none)
    Entity,
    /// the form's map backdrop's `RemoveBackground` (background -2; the control is unused)
    RemoveBackdrop,
    /// a background's `SetVisibility` (the control is the background's id)
    BackgroundVisible(bool),
    /// an entity group's `Enable` / `Disable` (the control is the group)
    GroupEnabled(bool),
    /// the form's `SetTabStop(stop)` (the control is unused)
    TabStop(u32),
    /// a text label's `DeleteArray`, `GetLineCount` and `SetStartingDisplayLine(line)`
    LabelClear,
    LabelLineCount,
    LabelStartLine(u32),
    /// `GetCurrentSelection` as the load and save screens read it: the selection, `u32::MAX` without one
    ListSelected,
    /// a file list's `CreateEntries` (its lines found by [`crate::screens::save_load_ffi::file_lines`]) and the line
    /// equal to `select` chosen (`ChangeSelectionIndex(line, true, false)`: its selection event fires)
    FillFiles {
        lines: Vec<Vec<u8>>,
        source: crate::iced_ui::nav::FileSource,
        select: &'a [u8],
    },
    /// an edit box's `SetText`
    SetEdit(&'a [u8]),
    /// a status bar's `SetCurrentRangeValue(value)` and `SetStatusBarColor(colour)`
    BarValue(i32),
    BarColour([f32; 3]),
}

/// The answer of a [`ControlCall`].
pub(crate) enum ControlAnswer {
    Value(u32),
    Text(Vec<u8>),
}

/// A call on control `control` of the model-backed screen of form `form`; a list's selection fires the event hung on
/// its trigger as the toolkit list did (queued for the UI thread).
pub(crate) fn control_call(form: u32, control: u32, call: ControlCall<'_>) -> ControlAnswer {
    let (answer, fired) =
        crate::iced_ui::with_nav_model(form, |m| apply(m, control, call)).unwrap_or((ControlAnswer::Value(0), None));
    if let Some(event) = fired {
        crate::iced_ui::queue_nav_event(event);
    }
    answer
}

/// A [`ControlCall`] on control `control` of the screen model `m` -> its answer and the event it fired, if any.
fn apply(m: &mut crate::iced_ui::nav::Model, control: u32, call: ControlCall<'_>) -> (ControlAnswer, Option<u32>) {
    use ControlAnswer::{Text, Value};
    match call {
        ControlCall::ListClear => {
            m.list_clear(control);
            (Value(0), None)
        }
        ControlCall::ListCount => (Value(m.list_count(control)), None),
        ControlCall::ListSelect(line) => (Value(0), m.list_select(control, line, true)),
        ControlCall::ListSelection => (Value(m.list_selection(control)), None),
        ControlCall::ListLine(line) => (Text(m.list_line(control, line)), None),
        ControlCall::ListAppend(text) => {
            m.list_append(control, text);
            (Value(0), None)
        }
        ControlCall::SetLabel(text) => {
            m.set_label(control, text);
            (Value(0), None)
        }
        ControlCall::Label => (Text(m.label(control)), None),
        ControlCall::AppendLabel(text) => {
            m.label_append(control, text);
            (Value(0), None)
        }
        ControlCall::CenterLabel(centered) => {
            m.set_label_centered(control, centered);
            (Value(0), None)
        }
        ControlCall::SetSelectionEvent(event) => {
            m.set_selection_event(control, event);
            (Value(0), None)
        }
        ControlCall::ComboClear => {
            m.combo_clear(control);
            (Value(0), None)
        }
        ControlCall::ComboAppend(text) => {
            m.combo_append(control, text);
            (Value(0), None)
        }
        ControlCall::ComboSelect(line) => (Value(0), m.combo_select(control, line)),
        ControlCall::ComboSelection => (Value(m.combo_selection(control)), None),
        ControlCall::DisplayMode(mode) => {
            m.set_display_mode(control, mode);
            (Value(0), None)
        }
        ControlCall::Trigger(trigger, event) => {
            m.set_trigger(control, trigger, event);
            (Value(0), None)
        }
        ControlCall::StringId(id) => {
            m.set_string_id(control, id);
            (Value(0), None)
        }
        ControlCall::HotKey(hot_key) => {
            m.add_hot_key(hot_key);
            (Value(0), None)
        }
        ControlCall::ClearHotKeys => {
            m.clear_hot_keys();
            (Value(0), None)
        }
        ControlCall::CheckRadio => (Value(0), m.check_radio(control)),
        ControlCall::RadioChecked => (Value(m.radio_checked(control) as u32), None),
        ControlCall::EditText => (Text(m.edit_text(control)), None),
        ControlCall::SetChecked(checked) => (Value(0), m.set_checked(control, checked)),
        ControlCall::Checked => (Value(m.checked(control) as u32), None),
        ControlCall::LabelNumber => (Value(crate::campaign::atoi(&m.label(control)) as u32), None),
        ControlCall::SetTribute(amount) => {
            m.set_tribute(control, amount);
            (Value(0), None)
        }
        ControlCall::Tribute => (Value(m.tribute(control) as u32), None),
        ControlCall::Entity => (Value(m.entity()), None),
        ControlCall::RemoveBackdrop => {
            m.remove_backdrop();
            (Value(0), None)
        }
        ControlCall::BackgroundVisible(visible) => {
            m.set_background_visible(control, visible);
            (Value(0), None)
        }
        ControlCall::GroupEnabled(enabled) => {
            m.set_group_enabled(control, enabled);
            (Value(0), None)
        }
        ControlCall::TabStop(stop) => {
            m.set_tab_stop(stop);
            (Value(0), None)
        }
        ControlCall::LabelClear => {
            m.label_clear(control);
            (Value(0), None)
        }
        ControlCall::LabelLineCount => (Value(m.label_line_count(control)), None),
        ControlCall::LabelStartLine(line) => {
            m.set_label_start_line(control, line);
            (Value(0), None)
        }
        ControlCall::ListSelected => (Value(m.list_selection_checked(control).unwrap_or(u32::MAX)), None),
        ControlCall::FillFiles { lines, source, select } => {
            m.fill_files(control, lines, source);
            let fired = m.list_find(control, select).and_then(|line| m.list_select(control, line, true));
            (Value(0), fired)
        }
        ControlCall::SetEdit(text) => {
            m.set_edit_text(control, text);
            (Value(0), None)
        }
        ControlCall::BarValue(value) => {
            m.set_bar_value(control, value);
            (Value(0), None)
        }
        ControlCall::BarColour(colour) => {
            m.set_bar_colour(control, colour);
            (Value(0), None)
        }
    }
}

/// The form of a model-backed screen that a call on "the event's form" names when the host has no form: the screen
/// pushed last (its open's, its controls' events'), if there is one.
fn event_form(host: &Form) -> Option<u32> {
    if host.0.is_null() {
        crate::iced_ui::nav_event_form()
    } else {
        None
    }
}

/// The map picture of file `file` as the backdrop of the model-backed screen of form `form` (the picture found and
/// decoded as the toolkit's map background finds and decodes its own).
pub(crate) fn model_set_backdrop(form: u32, file: &[u8]) {
    let picture = crate::screens::tk_direct::map_picture(file);
    crate::iced_ui::with_nav_model(form, |m| m.set_backdrop(file, picture));
}

/// The file of the map backdrop of the model-backed screen of form `form`, if it has one.
pub(crate) fn model_backdrop_file(form: u32) -> Option<Vec<u8>> {
    crate::iced_ui::with_nav_model(form, |m| m.backdrop_file().map(<[u8]>::to_vec)).flatten()
}

impl ControlAnswer {
    pub(crate) fn value(self) -> u32 {
        match self {
            ControlAnswer::Value(v) => v,
            ControlAnswer::Text(_) => 0,
        }
    }
    pub(crate) fn text(self) -> Vec<u8> {
        match self {
            ControlAnswer::Text(t) => t,
            ControlAnswer::Value(_) => Vec::new(),
        }
    }
}

impl Form {
    pub(crate) fn op(&mut self, op: u32, a: u32, b: u32, c: u32, d: u32) -> u32 {
        // no form: a model-backed screen's open or event. The chat log's label ops name its form; the others are
        // the top screen's controls' and hot keys' (the in-game options menu's open)
        if self.0.is_null() {
            use crate::screens::chat::{
                EE_SCREENS_OP_CH_HOT_KEY, EE_SCREENS_OP_CH_KEYBOARD_CAPTURED, EE_SCREENS_OP_CH_KEYBOARD_EVENT,
                EE_SCREENS_OP_CH_SEND_KEYS, EE_SCREENS_OP_CH_TABBED_TO, EE_SCREENS_OP_CH_TAB_STOP,
                EE_SCREENS_OP_CL_BEGIN, EE_SCREENS_OP_CL_CENTER, EE_SCREENS_OP_CL_END,
            };
            use crate::screens::diplomacy::{
                EE_SCREENS_OP_DS_BG, EE_SCREENS_OP_DS_BUTTON_NUMBER, EE_SCREENS_OP_DS_DISABLE, EE_SCREENS_OP_DS_FG,
                EE_SCREENS_OP_DS_LABEL_NUMBER, EE_SCREENS_OP_DS_UV,
            };
            use crate::screens::main_game_options::{
                EE_SCREENS_OP_GO_HOT_KEY, EE_SCREENS_OP_GO_REMOVE_HOT_KEYS, EE_SCREENS_OP_GO_STRING_ID,
            };
            use crate::screens::settings_form::EE_SCREENS_OP_TRIGGER_HERE;
            use crate::screens::settings_form::{
                EE_SCREENS_OP_CHECKBOX, EE_SCREENS_OP_CHECK_RADIO, EE_SCREENS_OP_LABEL_NUMBER, EE_SCREENS_OP_RADIO,
                EE_SCREENS_OP_SET_CHECKBOX,
            };
            const LOG: (u32, u32) = (crate::iced_ui::FORM_CHAT_LOG, crate::iced_ui::chat_log::CTL_LOG);
            let top = || crate::iced_ui::nav_top_form();
            let call = match op {
                EE_SCREENS_OP_CL_BEGIN => {
                    control_call(LOG.0, LOG.1, ControlCall::LabelClear);
                    Some((LOG.0, LOG.1, ControlCall::CenterLabel(false)))
                }
                EE_SCREENS_OP_CL_CENTER => Some((LOG.0, LOG.1, ControlCall::CenterLabel(true))),
                // the label shows its last line
                EE_SCREENS_OP_CL_END => {
                    let lines = control_call(LOG.0, LOG.1, ControlCall::LabelLineCount).value();
                    Some((LOG.0, LOG.1, ControlCall::LabelStartLine(lines.wrapping_sub(1))))
                }
                EE_SCREENS_OP_SHOW => top().map(|f| (f, a, ControlCall::DisplayMode(b))),
                // (control, the trigger, event)
                EE_SCREENS_OP_TRIGGER_HERE => {
                    let trigger = crate::iced_ui::nav::Trigger::of(b);
                    top().zip(trigger).map(|(f, t)| (f, a, ControlCall::Trigger(t, c)))
                }
                EE_SCREENS_OP_GO_STRING_ID => top().map(|f| (f, a, ControlCall::StringId(b))),
                EE_SCREENS_OP_GO_HOT_KEY => {
                    let hot_key = crate::iced_ui::nav::HotKey {
                        key: a,
                        modifier: crate::iced_ui::nav::HotKey::NO_MODIFIER,
                        event: b,
                    };
                    top().map(|f| (f, 0, ControlCall::HotKey(hot_key)))
                }
                EE_SCREENS_OP_GO_REMOVE_HOT_KEYS => top().map(|f| (f, 0, ControlCall::ClearHotKeys)),
                // the chat input's: Enter, its other hot keys (Escape, Tab, Shift+Tab) and its recipients' radios
                EE_SCREENS_OP_CH_SEND_KEYS => {
                    let hot_key = crate::iced_ui::nav::HotKey {
                        key: crate::iced_ui::nav::HotKey::KEY_RETURN,
                        modifier: crate::iced_ui::nav::HotKey::NO_MODIFIER,
                        event: a,
                    };
                    top().map(|f| (f, 0, ControlCall::HotKey(hot_key)))
                }
                EE_SCREENS_OP_CH_HOT_KEY => {
                    let hot_key = crate::iced_ui::nav::HotKey { key: a, modifier: b, event: c };
                    top().map(|f| (f, 0, ControlCall::HotKey(hot_key)))
                }
                EE_SCREENS_OP_CHECK_RADIO => top().map(|f| (f, a, ControlCall::CheckRadio)),
                EE_SCREENS_OP_RADIO => top().map(|f| (f, a, ControlCall::RadioChecked)),
                // diplomacy's: its check boxes, labels as numbers, the pending tributes and the clicked button
                EE_SCREENS_OP_SET_CHECKBOX => top().map(|f| (f, a, ControlCall::SetChecked(b != 0))),
                EE_SCREENS_OP_CHECKBOX => top().map(|f| (f, a, ControlCall::Checked)),
                EE_SCREENS_OP_LABEL_NUMBER => {
                    if let Some(f) = top() {
                        let text = (b as i32).to_string();
                        return control_call(f, a, ControlCall::SetLabel(text.as_bytes())).value();
                    }
                    None
                }
                EE_SCREENS_OP_DS_LABEL_NUMBER => top().map(|f| (f, a, ControlCall::LabelNumber)),
                EE_SCREENS_OP_DS_BUTTON_NUMBER => top().map(|f| (f, a, ControlCall::Tribute)),
                EE_SCREENS_OP_ENTITY_INDEX => top().map(|f| (f, 0, ControlCall::Entity)),
                // the status icons' pictures, the rows' colours and the locked teams' disabled boxes: the iced dialog
                // draws them from the players' records
                EE_SCREENS_OP_DS_UV | EE_SCREENS_OP_DS_BG | EE_SCREENS_OP_DS_FG | EE_SCREENS_OP_DS_DISABLE
                    if top().is_some() =>
                {
                    return 0
                }
                // the keyboard's focus: the iced screen's text input keeps it
                EE_SCREENS_OP_CH_TABBED_TO
                | EE_SCREENS_OP_CH_KEYBOARD_EVENT
                | EE_SCREENS_OP_CH_KEYBOARD_CAPTURED
                | EE_SCREENS_OP_CH_TAB_STOP
                    if top().is_some() =>
                {
                    return 0
                }
                _ => None,
            };
            if let Some((form, control, call)) = call {
                return control_call(form, control, call).value();
            }
        }
        // a model-backed screen's form (`a`): its controls are its model's
        if model_backed(a) {
            use crate::screens::custom_campaign::*;
            let call = match op {
                EE_SCREENS_OP_FORM_LIST_CLEAR => Some(ControlCall::ListClear),
                EE_SCREENS_OP_FORM_LIST_COUNT => Some(ControlCall::ListCount),
                EE_SCREENS_OP_FORM_LIST_SELECT => Some(ControlCall::ListSelect(c)),
                EE_SCREENS_OP_FORM_LIST_SELECTION => Some(ControlCall::ListSelection),
                EE_SCREENS_OP_TRIGGER if c == TRIGGER_SELECTION_CHANGED => Some(ControlCall::SetSelectionEvent(d)),
                // a button's trigger: nothing to hang (its press is the iced screen's)
                EE_SCREENS_OP_TRIGGER => return 0,
                _ => None,
            };
            if let Some(call) = call {
                return control_call(a, b, call).value();
            }
        }
        {
            use crate::screens::post_game::{
                EE_SCREENS_OP_PGS_BAR_COLOUR, EE_SCREENS_OP_PGS_BAR_OPACITY, EE_SCREENS_OP_PGS_RECT,
            };
            use crate::screens::save_load::EE_SCREENS_OP_FORM_LIST_SELECTED;
            use crate::screens::settings_form::EE_SCREENS_OP_BACKGROUND;
            use crate::screens::splash::{EE_SCREENS_OP_SS_BACKGROUND, EE_SCREENS_OP_SS_BAR_VALUE};
            let splash = || event_form(self).filter(|&f| f == crate::iced_ui::FORM_SPLASH);
            // the loading screen's bars and its rows' backdrop (iced draws the backdrop under its rows; a control's
            // rectangle is the iced screen's layout's)
            if matches!(
                op,
                EE_SCREENS_OP_PGS_BAR_OPACITY
                    | EE_SCREENS_OP_PGS_RECT
                    | EE_SCREENS_OP_SS_BACKGROUND
                    | EE_SCREENS_OP_BACKGROUND
            ) && splash().is_some()
            {
                return 0;
            }
            // the load and save screens' lists (the form + 1, or 0: the event's form), on a model-backed screen's model
            let call = match op {
                EE_SCREENS_OP_FORM_LIST_SELECTED if a != 0 => Some((a - 1, b, ControlCall::ListSelected)),
                EE_SCREENS_OP_FORM_LIST_SELECTED => event_form(self).map(|f| (f, b, ControlCall::ListSelected)),
                EE_SCREENS_OP_SS_BAR_VALUE => splash().map(|f| (f, a, ControlCall::BarValue(b as i32))),
                EE_SCREENS_OP_PGS_BAR_COLOUR => {
                    let colour = [b, c, d].map(f32::from_bits);
                    splash().map(|f| (f, a, ControlCall::BarColour(colour)))
                }
                _ => None,
            };
            if let Some((form, control, call)) = call.filter(|(form, _, _)| model_backed(*form)) {
                return control_call(form, control, call).value();
            }
        }
        if let Some(r) = crate::screens::ui_objects_ffi::screens(op, a, b) {
            return r;
        }
        if let Some(r) = crate::screens::ui_direct::screens(op, a, b) {
            return r;
        }
        if let Some(r) = crate::screens::toolkit::op(self.0, self.1, op, a, b, c, d) {
            return r;
        }
        let begun = crate::screens::sgvw::begin();
        if let Some(r) = crate::screens::game_view::op(self, op, a, b) {
            if let Some(g) = begun {
                crate::screens::sgvw::record(g, &format!("V {op} {a} {b} -> {r}"));
            }
            return r;
        }
        if op == crate::screens::main_game::EE_SCREENS_GAME_MG_CLOCK
            || op == crate::screens::main_game::EE_SCREENS_GAME_MG_SET_CLOCK
        {
            // the main game form's mClockMode (its record: main_form_fields)
            if let Some(rec) = crate::screens::main_form_fields::record(self.0) {
                // SAFETY: the main game form's events run on its live form
                let rec = unsafe { &mut *rec };
                if op == crate::screens::main_game::EE_SCREENS_GAME_MG_SET_CLOCK {
                    rec.mClockMode = a as i32;
                    return 0;
                }
                return rec.mClockMode as u32;
            }
        }
        if let Some(m) =
            crate::screens::hud_sends::screens(op, a, b, c, d, crate::screens::hud_views::current_player_index)
        {
            let r = crate::screens::hud_sends::send(&m);
            return if crate::screens::hud_sends::screens_answers(op) { r as u32 } else { 0 };
        }
        // the cases that are Rust's over the C++ shims (game_calls.rs), else the C++ host
        let moved =
            crate::screens::game_calls::call(&mut crate::screens::game_cpp::Ffi, self.0 as usize, op, a, b, c, d);
        // (the original C++ host's cases are screens_calls.rs'; an op that is none of them answers 0)
        let r = moved.unwrap_or(0);
        if let Some(g) = begun.filter(|_| crate::screens::sgvw::HOST_WORLD_OPS.contains(&op)) {
            crate::screens::sgvw::record(g, &format!("C {op} {a} {b} {c} {d} -> {r}"));
        }
        r
    }
    /// A text, `None` when the host says it is missing (`usize::MAX`).
    pub(crate) fn get_checked(&mut self, which: u32, arg: u32) -> Option<Vec<u8>> {
        // no form: a model-backed screen's edit box (the chat input's line)
        if self.0.is_null() && which == EE_SCREENS_TEXT_EDIT {
            if let Some(form) = crate::iced_ui::nav_top_form() {
                return Some(control_call(form, arg, ControlCall::EditText).text());
            }
        }
        {
            use crate::screens::custom_campaign::{EE_SCREENS_TEXT_FORM_LABEL, EE_SCREENS_TEXT_FORM_LIST_DATA};
            let call = match which {
                EE_SCREENS_TEXT_FORM_LIST_DATA if model_backed(arg >> 24) => {
                    Some((arg >> 24, arg >> 16 & 0xff, ControlCall::ListLine(arg & 0xffff)))
                }
                EE_SCREENS_TEXT_FORM_LABEL => Some((arg >> 16, arg & 0xffff, ControlCall::Label)),
                // the event's form's list line and edit box (the load and save screens')
                crate::screens::settings_form::EE_SCREENS_TEXT_LIST_DATA => {
                    event_form(self).map(|f| (f, arg >> 16, ControlCall::ListLine(arg & 0xffff)))
                }
                _ => None,
            };
            if let Some((form, control, call)) = call {
                return Some(control_call(form, control, call).text());
            }
        }
        if let Some(t) = crate::screens::toolkit::text(self.0, which, arg) {
            return Some(t);
        }
        let begun = crate::screens::sgvw::begin();
        if let Some(t) = crate::screens::game_view::text(self, which, arg) {
            if let Some(g) = begun {
                crate::screens::sgvw::record(g, &format!("T {which} {arg} -> {}", crate::screens::sgvw::quote(&t)));
            }
            return Some(t);
        }
        if let Some(t) =
            crate::screens::game_texts::text(&mut crate::screens::game_cpp::Ffi, self.0 as usize, which, arg)
        {
            return t;
        }
        // (the original C++ host's cases are texts_calls.rs'; a text that is none of them is empty)
        crate::screens::texts_calls::text(&mut crate::screens::game_cpp::Ffi, self.0 as usize, which, arg)
            .unwrap_or(Some(Vec::new()))
    }
    pub(crate) fn get(&mut self, which: u32, arg: u32) -> Vec<u8> {
        self.get_checked(which, arg).unwrap_or_default()
    }
    pub(crate) fn put(&mut self, which: u32, arg: u32, text: &[u8]) -> u32 {
        use crate::screens::save_load::{
            EE_SCREENS_TEXT_FILE_LIST, EE_SCREENS_TEXT_FORM_EDIT, EE_SCREENS_TEXT_QUESTION_DELETE,
        };
        // no form: the chat log's label, or the top screen's button texts (the in-game options menu's open)
        if self.0.is_null() {
            let call = match which {
                crate::screens::chat::EE_SCREENS_TEXT_CL_APPEND => Some((
                    crate::iced_ui::FORM_CHAT_LOG,
                    crate::iced_ui::chat_log::CTL_LOG,
                    ControlCall::AppendLabel(text),
                )),
                crate::screens::main_game_options::EE_SCREENS_TEXT_GO_BUTTON | EE_SCREENS_TEXT_LABEL => {
                    crate::iced_ui::nav_top_form().map(|f| (f, arg, ControlCall::SetLabel(text)))
                }
                // a tribute button's text: its pending tribute (diplomacy's ledger, typed on the model)
                crate::screens::diplomacy::EE_SCREENS_TEXT_DS_BUTTON => crate::iced_ui::nav_top_form()
                    .map(|f| (f, arg, ControlCall::SetTribute(crate::campaign::atoi(text)))),
                _ => None,
            };
            if let Some((form, control, call)) = call {
                return control_call(form, control, call).value();
            }
        }
        if model_backed(arg >> 16) {
            let call = match which {
                crate::screens::custom_campaign::EE_SCREENS_TEXT_FORM_LIST_APPEND => {
                    Some(ControlCall::ListAppend(text))
                }
                EE_SCREENS_TEXT_LABEL_LINES => Some(ControlCall::SetLabel(text)),
                EE_SCREENS_TEXT_FORM_EDIT => Some(ControlCall::SetEdit(text)),
                // (extension\0directory\0name: the files listed, the name chosen)
                EE_SCREENS_TEXT_FILE_LIST => {
                    let mut parts = text.split(|&b| b == 0);
                    let (extension, directory) = (parts.next().unwrap_or_default(), parts.next().unwrap_or_default());
                    let source = crate::iced_ui::nav::FileSource {
                        directory: directory.to_vec(),
                        extension: extension.to_vec(),
                    };
                    let lines = crate::screens::save_load_ffi::file_lines(&source);
                    Some(ControlCall::FillFiles { lines, source, select: parts.next().unwrap_or_default() })
                }
                _ => None,
            };
            if let Some(call) = call {
                return control_call(arg >> 16, arg & 0xffff, call).value();
            }
        }
        if let Some(form) = event_form(self).filter(|&f| model_backed(f)) {
            // the event's form's label (the lobby's load screen titles form 4) and its file list's delete question
            match which {
                EE_SCREENS_TEXT_LABEL => return control_call(form, arg, ControlCall::SetLabel(text)).value(),
                EE_SCREENS_TEXT_QUESTION_DELETE => {
                    crate::screens::save_load_ffi::ask_delete(form, arg, text);
                    return 0;
                }
                _ => {}
            }
        }
        if let Some(r) = crate::screens::toolkit::put_text(self.0, which, arg, text) {
            return r;
        }
        if let Some(r) =
            crate::screens::game_texts::put(&mut crate::screens::game_cpp::Ffi, self.0 as usize, which, arg, text)
        {
            return r;
        }
        crate::screens::texts_calls::put(&mut crate::screens::game_cpp::Ffi, self.0 as usize, which, arg, text)
            .unwrap_or(0)
    }
}

impl crate::screens::custom_campaign::CustomCampaignHost for Form {
    fn set_trigger(&mut self, form: u32, control: u32, trigger: u32, event: u32) {
        self.op(EE_SCREENS_OP_TRIGGER, form, control, trigger, event);
    }
    fn set_open_event(&mut self, form: u32, event: u32) {
        self.op(EE_SCREENS_OP_OPEN_EVENT, form, event, 0, 0);
    }
    fn set_close_event(&mut self, form: u32, event: u32) {
        self.op(EE_SCREENS_OP_CLOSE_EVENT, form, event, 0, 0);
    }
    fn call(&mut self, op: u32, a: u32, b: u32, c: u32) -> u32 {
        self.op(op, a, b, c, 0)
    }
    fn text(&mut self, which: u32, arg: u32) -> Vec<u8> {
        self.get(which, arg)
    }
    fn put_text(&mut self, which: u32, arg: u32, text: &[u8]) -> u32 {
        self.put(which, arg, text)
    }
    fn string(&mut self, id: u32) -> Vec<u8> {
        self.get(EE_SCREENS_TEXT_STRING, id)
    }
    fn string_checked(&mut self, id: u32) -> Option<Vec<u8>> {
        self.get_checked(EE_SCREENS_TEXT_STRING_CHECKED, id)
    }
}

impl MenuHost for Form {
    fn push(&mut self, form: u32) {
        self.op(EE_SCREENS_OP_PUSH, form, 0, 0, 0);
    }
    fn pop(&mut self) {
        self.op(EE_SCREENS_OP_POP, 0, 0, 0, 0);
    }
    fn switch_to(&mut self, form: u32) {
        self.op(EE_SCREENS_OP_SWITCH, form, 0, 0, 0);
    }
    fn set_open_event(&mut self, form: u32, event: u32) {
        self.op(EE_SCREENS_OP_OPEN_EVENT, form, event, 0, 0);
    }
    fn edit_text(&mut self, control: u32) -> Vec<u8> {
        // no form: a model-backed screen's, whose edit boxes are its model's (iced_ui::nav)
        if self.0.is_null() {
            return crate::iced_ui::nav_edit_text(control);
        }
        self.get(EE_SCREENS_TEXT_EDIT, control)
    }
    fn set_edit_text(&mut self, control: u32, text: &[u8]) {
        if self.0.is_null() {
            return crate::iced_ui::nav_set_edit_text(control, text);
        }
        self.put(EE_SCREENS_TEXT_EDIT, control, text);
    }
    fn set_close_event(&mut self, form: u32, event: u32) {
        self.op(EE_SCREENS_OP_CLOSE_EVENT, form, event, 0, 0);
    }
    fn open_form(&mut self, form: u32) {
        self.op(EE_SCREENS_OP_OPEN_FORM, form, 0, 0, 0);
    }
    fn string(&mut self, id: u32) -> Vec<u8> {
        self.get(EE_SCREENS_TEXT_STRING, id)
    }
    fn string_checked(&mut self, id: u32) -> Option<Vec<u8>> {
        self.get_checked(EE_SCREENS_TEXT_STRING_CHECKED, id)
    }
    fn message(&mut self, text: &[u8], last: bool) {
        self.put(EE_SCREENS_TEXT_MESSAGE, last as u32, text);
    }
    fn text(&mut self, which: u32, arg: u32) -> Vec<u8> {
        self.get(which, arg)
    }
    fn set_campaign(&mut self, which: u32, text: &[u8]) {
        self.put(which, 0, text);
    }
    fn campaign_info(&mut self, name: &[u8]) -> Option<(Vec<u8>, Vec<u8>)> {
        if self.put(EE_SCREENS_TEXT_CAMPAIGN_LOAD, 0, name) == 0 {
            return None;
        }
        Some((self.get(EE_SCREENS_TEXT_CAMPAIGN_LOADED, 0), self.get(EE_SCREENS_TEXT_CAMPAIGN_CIV, 0)))
    }
    fn set_player_name(&mut self, name: &[u8]) {
        self.put(EE_SCREENS_TEXT_PLAYER, 0, name);
    }
    fn call_with(&mut self, op: u32, arg: u32) {
        self.op(op, arg, 0, 0, 0);
    }
    fn lobby_fill(&mut self, slots: &[EeScreensSinglePlayerSlot; 16], human: &[u8], computer: &[u8]) {
        crate::screens::lobby_calls::fill(&mut crate::screens::game_cpp::Ffi, slots, human, computer)
    }
    fn start_local_server(&mut self, human: &[u8]) {
        self.put(EE_SCREENS_TEXT_SERVER, 0, human);
    }
}

/// `EEScreenEvent::ProcessEvent`: the screen event `event` on `form` (`UIForm*`) from `entity`; `kErrorOK` (0).
pub unsafe fn ee_screens_event(event: u32, form: *mut c_void, entity: *mut c_void) -> i32 {
    let mut host = Form(form, entity);
    // (first: its posted loads' codes carry a slot in bits 16..23)
    if let Some(result) = crate::screens::civ_choice_ffi::dispatch(&mut host, event) {
        return result;
    }
    if let Some(result) = crate::screens::campaign_editor::dispatch(&mut host, event) {
        return result;
    }
    if let Some(result) = crate::screens::scenario_editor_ffi::dispatch(&mut host, event) {
        return result;
    }
    if let Some(result) = crate::screens::splash_ffi::dispatch(&mut host, event) {
        return result;
    }
    if let Some(result) = crate::screens::post_game_ffi::dispatch(&mut host, event) {
        return result;
    }
    if let Some(result) = crate::screens::settings_form_ffi::dispatch(&mut host, event) {
        return result;
    }
    if crate::screens::custom_campaign::dispatch(&mut host, event) {
        return 0;
    }
    if crate::screens::save_load_ffi::dispatch(&mut host, event) {
        return 0;
    }
    if crate::screens::scenario_screens_ffi::dispatch(&mut host, event) {
        return 0;
    }
    if crate::screens::lobby_form_ffi::dispatch(&mut host, event) {
        return 0;
    }
    if let Some(result) = crate::screens::main_game_options_ffi::dispatch(&mut host, event) {
        return result;
    }
    if let Some(result) = crate::screens::main_game_ffi::dispatch(&mut host, event) {
        return result;
    }
    if let Some(result) = crate::screens::chat_ffi::dispatch(&mut host, event) {
        return result;
    }
    if let Some(result) = crate::screens::hot_keys_ffi::dispatch(&mut host, event) {
        return result;
    }
    if let Some(result) = crate::screens::diplomacy_ffi::dispatch(&mut host, event) {
        return result;
    }
    if let Some(result) = crate::screens::camera_ffi::dispatch(&mut host, event) {
        return result;
    }
    if let Some(result) = crate::screens::civ_builder_ffi::dispatch(&mut host, event) {
        return result;
    }
    if let Some(result) = crate::screens::debug_sound_ffi::dispatch(&mut host, event) {
        return result;
    }
    dispatch(&mut host, &MENUS, event);
    0
}

#[cfg(test)]
#[path = "menus_ffi_tests.rs"]
mod tests;
