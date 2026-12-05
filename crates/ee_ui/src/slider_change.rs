//! `UIESliderChange` whole in Rust (UI round 15; lle/UIESliderChange.h is its C++ shell, every member one call): the
//! slider's range event that writes the slider's value, scaled by the modifier and plus the offset, into a text
//! label, or the text added for that value.

use core::ffi::{c_char, c_long, c_void, CStr};
use std::sync::Mutex;

use crate::direct::{self, Cpp};
use crate::handles::HandleTable;
use crate::labelobj::EeUiLabelCall;
use crate::sliderobj::EeUiSliderCall;

struct SliderChangeState {
    modifier: f32,
    offset: c_long,
    /// `std::map<float, UWideString>`: a value's text (the first added for a value stays).
    strings: Vec<(f32, Vec<u8>)>,
}

/// The event's state (`mStrings`, `mLabel`, `mOffset`, `mModifier`).
pub struct EeUiSliderChange {
    /// The C++ `UITextLabel` written to.
    label: usize,
    state: Mutex<SliderChangeState>,
}

static SLIDER_CHANGES: HandleTable<EeUiSliderChange> = HandleTable::new();

impl EeUiSliderChange {
    /// The label's text for the slider value `value`: the text added for the scaled value, else the value "%g".
    pub fn text(&self, value: c_long) -> Vec<u8> {
        let s = self.state.lock().unwrap_or_else(|e| e.into_inner());
        let v = value as f32 * s.modifier + s.offset as f32;
        match s.strings.iter().find(|(k, _)| *k == v) {
            Some((_, t)) => t.clone(),
            None => ee_render::gx::cformat::format_g(v as f64).into_bytes(),
        }
    }

    /// `AddString(value, text)`: the map's insert (an existing value keeps its text).
    pub fn add(&self, value: f32, text: &[u8]) {
        let mut s = self.state.lock().unwrap_or_else(|e| e.into_inner());
        if !s.strings.iter().any(|(k, _)| *k == value) {
            s.strings.push((value, text.to_vec()));
        }
    }
}

/// `new UIESliderChange(label, modifier, offset)`.
pub extern "C" fn ee_ui_slider_change_new(label: *mut c_void, modifier: f32, offset: c_long) -> *mut EeUiSliderChange {
    let o = EeUiSliderChange {
        label: label as usize,
        state: Mutex::new(SliderChangeState { modifier, offset, strings: Vec::new() }),
    };
    SLIDER_CHANGES.insert(o)
}

/// The destructor.
pub fn ee_ui_slider_change_free(event: *mut EeUiSliderChange) {
    SLIDER_CHANGES.remove(event);
}

/// `AddString(value, text)`.
///
/// # Safety
/// `text` is NUL-terminated.
pub unsafe extern "C" fn ee_ui_slider_change_add(event: *const EeUiSliderChange, value: f32, text: *const c_char) {
    if let Some(e) = SLIDER_CHANGES.get(event) {
        // SAFETY: the contract
        e.add(value, unsafe { CStr::from_ptr(text) }.to_bytes());
    }
}

/// `SetModifier(m)` (`which` 0) or `SetOffset(o)` (1, the offset in `value`'s integer part).
///
/// # Safety
/// `event` is a handle returned by `ee_ui_slider_change_new` (or NULL).
pub unsafe extern "C" fn ee_ui_slider_change_set(
    event: *const EeUiSliderChange,
    which: u32,
    value: f32,
    offset: c_long,
) {
    if let Some(e) = SLIDER_CHANGES.get(event) {
        let mut s = e.state.lock().unwrap_or_else(|e| e.into_inner());
        if which == 0 {
            s.modifier = value;
        } else {
            s.offset = offset;
        }
    }
}

/// `ProcessEvent(form, slider)`: the label's text set from the slider's value; OK.
pub fn ee_ui_slider_change_process(event: *const EeUiSliderChange, slider: *mut c_void) -> c_long {
    let Some(e) = SLIDER_CHANGES.get(event) else {
        return 0;
    };
    let value = direct::slider_call(slider, EeUiSliderCall::CurrentRangeValue, 0, 0).unwrap_or(0) as c_long;
    let mut text = e.text(value);
    text.push(0);
    direct::label_call(e.label as Cpp, EeUiLabelCall::SetText, text.as_ptr() as isize, 1);
    0
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_value_is_scaled_and_printed_g_unless_a_text_was_added() {
        let e = ee_ui_slider_change_new(core::ptr::null_mut(), -4.0, 0x28);
        let r = SLIDER_CHANGES.get(e).expect("handle live");
        assert_eq!(r.text(3), b"28");
        r.add(28.0, b"twenty-eight");
        r.add(28.0, b"kept the first");
        assert_eq!(r.text(3), b"twenty-eight");
        // SAFETY: valid handle
        unsafe { ee_ui_slider_change_set(e, 0, 0.5, 0) };
        assert_eq!(r.text(3), b"41.5");
        // SAFETY: valid handle
        unsafe { ee_ui_slider_change_set(e, 1, 0.0, 0) };
        assert_eq!(r.text(1), b"0.5");
        ee_ui_slider_change_free(e);
    }
}
