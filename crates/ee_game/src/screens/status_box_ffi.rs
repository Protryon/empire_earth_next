//! `extern "C"` for the status box (`status_box.rs`). The host's ops are Rust's over its
//! shims (`status_box_calls.rs`; `User Interface Thread/EEUIFMGStatusBox.cpp`): `call` is its record of one call (the box, the unit, the held
//! text).

use core::ffi::c_void;

use crate::screens::hud::EeScreensHudUnit;
use crate::screens::status_box::{self, BoxHost};

struct Host {
    call: *mut c_void,
    form: Option<u32>,
}

impl Host {
    fn owner(&mut self) -> u32 {
        // A box belongs either to the main form or to the editor. Resolve the owner once per
        // operation, including all nested refreshes, without looking up individual controls.
        *self.form.get_or_insert_with(|| {
            let owner = crate::screens::uit_direct::status_box_form(self.call);
            ee_ui::direct::form_call(owner, ee_ui::formobj::EeUiFormCall::FormId, 0, 0) as u32
        })
    }
}

impl BoxHost for Host {
    fn op(&mut self, op: u32, a: i64, b: i64, c: i64) -> i64 {
        use crate::iced_ui::hud_model::{record_box, BarWrite, BoxWrite};
        use status_box::*;
        let call = self.call as usize;
        let form = self.owner();
        if op == EE_SCREENS_BOX_OP_BACKGROUND {
            if form == crate::iced_ui::hud::FORM_MAIN_GAME {
                crate::iced_ui::hud_model::record_background(a as u32, b != 0);
            }
            return 0;
        }
        if form == crate::iced_ui::hud::FORM_MAIN_GAME && op == EE_SCREENS_BOX_OP_COST_LABEL {
            record_box(form, a, BoxWrite::CostLabel(b));
            return 0;
        }
        if let Some(index) = crate::iced_ui::hud_model::box_label_index(form, a) {
            match op {
                EE_SCREENS_BOX_OP_PRESENT => return 1,
                EE_SCREENS_BOX_OP_TEXT_DIFFERS => {
                    let text = crate::screens::tk_direct::box_text(call);
                    return crate::iced_ui::hud_model::label_changed(index, &text) as i64;
                }
                EE_SCREENS_BOX_OP_SET_TEXT => {
                    let text = crate::screens::tk_direct::box_text(call);
                    crate::iced_ui::hud_model::record_label(index, &text);
                    return 0;
                }
                EE_SCREENS_BOX_OP_SET_MODE => {
                    record_box(form, a, BoxWrite::Visible(b == 1));
                    return 0;
                }
                _ => {}
            }
        }
        if form == crate::iced_ui::hud::FORM_MAIN_GAME {
            match op {
                EE_SCREENS_BOX_OP_SET_MODE if a == EE_SCREENS_BOX_CTL_PORTRAIT => {
                    record_box(form, a, BoxWrite::Visible(b == 1));
                    return 0;
                }
                EE_SCREENS_BOX_OP_PORTRAIT | EE_SCREENS_BOX_OP_PORTRAIT_UPDATE => {
                    let clear = op == EE_SCREENS_BOX_OP_PORTRAIT && a == 0;
                    if clear {
                        record_box(form, a, BoxWrite::Reset);
                    }
                    let unit = if clear { 0 } else { crate::screens::uit_direct::status_box_unit(self.call) as usize };
                    crate::iced_ui::hud_model::record_portrait(crate::screens::portrait_ffi::hud_portrait(unit));
                    return 0;
                }
                _ => {}
            }
        }
        // Bar slots also occur as numeric data in unrelated ops (e.g. a unit type). Only
        // control operations belong to the HUD. The editor retains its separate bindings.
        if form == crate::iced_ui::hud::FORM_MAIN_GAME {
            if let Some(index) = crate::screens::status_box_calls::bar_control_index(a) {
                use crate::iced_ui::hud_model as hud;
                let write = match op {
                    EE_SCREENS_BOX_OP_PRESENT => return 1,
                    EE_SCREENS_BOX_OP_MODE => return hud::bar_shown(index) as i64,
                    EE_SCREENS_BOX_OP_SET_MODE => Some(BoxWrite::Visible(b == 1)),
                    EE_SCREENS_BOX_OP_VALUE_DIFFERS => {
                        let text = crate::screens::tk_direct::box_text(call);
                        return hud::bar_line_changed(index, b != 0, &text) as i64;
                    }
                    EE_SCREENS_BOX_OP_SET_ATTRIBUTE => Some(BoxWrite::Improvement(b as i32)),
                    // The HUD draws the two value lines directly and never displays the
                    // toolkit's separate queue counter, cost label or dirty flag.
                    EE_SCREENS_BOX_OP_DIRTY | EE_SCREENS_BOX_OP_UPDATE_COST | EE_SCREENS_BOX_OP_QUEUED => return 0,
                    EE_SCREENS_BOX_OP_ATTRIBUTE => return hud::bar_attribute(index),
                    EE_SCREENS_BOX_OP_BAR_ICON => (0..50).contains(&b).then_some(BoxWrite::BarIcon(b as usize)),
                    EE_SCREENS_BOX_OP_BAR_COLOR => {
                        Some(BoxWrite::BarColor(if matches!(b, 1 | 2) { b as u8 } else { 3 }))
                    }
                    EE_SCREENS_BOX_OP_STRING_ID => Some(BoxWrite::Help(b as u32)),
                    _ if crate::screens::status_box_calls::written_bar(op, a).is_some() => {
                        Some(BoxWrite::Bar(match op {
                            EE_SCREENS_BOX_OP_BAR_RANGE => BarWrite::Range(b as i32),
                            EE_SCREENS_BOX_OP_BAR_VALUE => BarWrite::Value(b as i32),
                            EE_SCREENS_BOX_OP_BAR_ENABLED => BarWrite::Enabled(b != 0),
                            EE_SCREENS_BOX_OP_SET_VALUE => {
                                let bytes = crate::screens::tk_direct::box_text(call);
                                BarWrite::Line { top: b != 0, text: String::from_utf8_lossy(&bytes).into_owned() }
                            }
                            _ => unreachable!(),
                        }))
                    }
                    _ => None,
                };
                if let Some(write) = write {
                    record_box(form, a, write);
                    return 0;
                }
            }
        }
        // SAFETY: the host's live call record (its head asserted in EEUIFMGStatusBox.cpp)
        let result =
            unsafe { crate::screens::hud_direct::status_box(self.call.cast(), op, a, b, c) }.unwrap_or_else(|| {
                crate::screens::status_box_calls::call(&mut crate::screens::game_cpp::Ffi, call, op, a, b, c)
            });
        if form != crate::iced_ui::hud::FORM_MAIN_GAME {
            return result;
        }
        let update = match op {
            EE_SCREENS_BOX_OP_NAME if a == 0 => BoxWrite::Reset,
            EE_SCREENS_BOX_OP_SET_MODE => BoxWrite::Visible(b == 1),
            // The status bars have their own value lines. Only icons carry a separate cost label.
            EE_SCREENS_BOX_OP_UPDATE_COST if (0..EE_SCREENS_BOX_CTL_LABEL).contains(&a) => {
                let bytes = crate::screens::tk_direct::box_text(call);
                BoxWrite::Cost(String::from_utf8_lossy(&bytes).into_owned())
            }
            EE_SCREENS_BOX_OP_SET_ATTRIBUTE if (0..EE_SCREENS_BOX_CTL_LABEL).contains(&a) => {
                BoxWrite::Improvement(b as i32)
            }
            EE_SCREENS_BOX_OP_SET_BITMAP if (0..9).contains(&a) && (0..50).contains(&c) => {
                BoxWrite::Icon { pressed: b != 0, cell: c as usize }
            }
            _ => return result,
        };
        record_box(form, a, update);
        result
    }
    fn view(&mut self, fill: bool) -> EeScreensHudUnit {
        // the host's live call record: its unit, and its box's third and fourth bars (uit_direct.rs)
        let (unit, two_bars) = (
            crate::screens::uit_direct::status_box_unit(self.call),
            self.owner() == crate::iced_ui::hud::FORM_MAIN_GAME
                || crate::screens::uit_direct::status_box_two_bars(self.call),
        );
        crate::screens::hud_views::status_box_view(unit, two_bars, fill)
    }
}

/// `EEUIFMGStatusBox::Fill` (`unit`: the call's unit is set).
pub fn ee_screens_status_box_fill(call: *mut c_void, unit: bool) {
    status_box::fill(&mut Host { call, form: None }, unit);
}

/// `EEUIFMGStatusBox::Refresh`.
pub fn ee_screens_status_box_refresh(call: *mut c_void) {
    status_box::refresh(&mut Host { call, form: None });
}

/// `EEUIFMGStatusBox::UpdateQueuedCounts`.
pub fn ee_screens_status_box_update_queued(call: *mut c_void) {
    status_box::update_queued_counts(&mut Host { call, form: None });
}

/// `EEUIFMGStatusBox::HideBackgrounds`.
pub fn ee_screens_status_box_hide_backgrounds(call: *mut c_void) {
    status_box::hide_backgrounds(&mut Host { call, form: None });
}

/// `EEUIFMGStatusBox::LoadIcons`.
pub fn ee_screens_status_box_load_icons(call: *mut c_void) {
    status_box::load_icons(&mut Host { call, form: None });
}
