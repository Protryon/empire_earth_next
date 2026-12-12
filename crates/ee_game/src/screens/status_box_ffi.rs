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
        if form == crate::iced_ui::hud::FORM_MAIN_GAME {
            use crate::iced_ui::hud_model as hud;
            match op {
                EE_SCREENS_BOX_OP_PORTRAIT | EE_SCREENS_BOX_OP_PORTRAIT_UPDATE => {
                    let clear = op == EE_SCREENS_BOX_OP_PORTRAIT && a == 0;
                    if clear {
                        record_box(form, a, BoxWrite::Reset);
                    }
                    let unit = if clear { 0 } else { crate::screens::uit_direct::status_box_unit(self.call) as usize };
                    hud::record_portrait(crate::screens::portrait_ffi::hud_portrait(unit));
                    return 0;
                }
                EE_SCREENS_BOX_OP_NAME if a == 0 => record_box(form, a, BoxWrite::Reset),
                // Sprite layout and invalidation are handled at snapshot time.
                EE_SCREENS_BOX_OP_STRETCH | EE_SCREENS_BOX_OP_DIRTY => return 0,
                _ => {}
            }
            // Slot numbers can also be data (e.g. a unit type) in unrelated operations.
            // Only handle control reads and writes here, leaving the shared unit reads below.
            if let Some(index) = hud::box_index(a) {
                let bytes = || crate::screens::tk_direct::box_text(call);
                let text = || String::from_utf8_lossy(&bytes()).into_owned();
                let write = match op {
                    EE_SCREENS_BOX_OP_PRESENT => return 1,
                    EE_SCREENS_BOX_OP_MODE => return hud::box_shown(index) as i64,
                    EE_SCREENS_BOX_OP_SET_MODE => Some(BoxWrite::Visible(b == 1)),
                    EE_SCREENS_BOX_OP_TEXT_DIFFERS => return hud::label_changed(index, &bytes()) as i64,
                    EE_SCREENS_BOX_OP_SET_TEXT => {
                        hud::record_label(index, &bytes());
                        return 0;
                    }
                    EE_SCREENS_BOX_OP_COST_LABEL => Some(BoxWrite::CostLabel(b)),
                    EE_SCREENS_BOX_OP_UPDATE_COST => {
                        if a >= EE_SCREENS_BOX_CTL_LABEL {
                            return 0;
                        }
                        Some(BoxWrite::Cost(text()))
                    }
                    EE_SCREENS_BOX_OP_ATTRIBUTE => return hud::box_attribute(index),
                    EE_SCREENS_BOX_OP_SET_ATTRIBUTE => Some(BoxWrite::Improvement(b as i32)),
                    EE_SCREENS_BOX_OP_BITMAP_IS => return hud::box_icon_is(index, b != 0, c as usize) as i64,
                    EE_SCREENS_BOX_OP_SET_BITMAP => Some(BoxWrite::Icon { pressed: b != 0, cell: c as usize }),
                    EE_SCREENS_BOX_OP_QUEUED => return 0,
                    EE_SCREENS_BOX_OP_VALUE_DIFFERS => return hud::bar_line_changed(index, b != 0, &bytes()) as i64,
                    EE_SCREENS_BOX_OP_BAR_ICON => Some(BoxWrite::BarIcon(b as usize)),
                    EE_SCREENS_BOX_OP_BAR_COLOR => {
                        Some(BoxWrite::BarColor(if matches!(b, 1 | 2) { b as u8 } else { 3 }))
                    }
                    EE_SCREENS_BOX_OP_STRING_ID => Some(BoxWrite::Help(b as u32)),
                    _ if crate::screens::status_box_calls::written_bar(op, a).is_some() => {
                        Some(BoxWrite::Bar(match op {
                            EE_SCREENS_BOX_OP_BAR_RANGE => BarWrite::Range(b as i32),
                            EE_SCREENS_BOX_OP_BAR_VALUE => BarWrite::Value(b as i32),
                            EE_SCREENS_BOX_OP_BAR_ENABLED => BarWrite::Enabled(b != 0),
                            EE_SCREENS_BOX_OP_SET_VALUE => BarWrite::Line { top: b != 0, text: text() },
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
        // SAFETY: the host owns the live call record for shared unit data and editor controls.
        unsafe { crate::screens::hud_direct::status_box(self.call.cast(), op, a, b, c) }.unwrap_or_else(|| {
            crate::screens::status_box_calls::call(&mut crate::screens::game_cpp::Ffi, call, op, a, b, c)
        })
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
