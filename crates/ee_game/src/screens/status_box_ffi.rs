//! `extern "C"` for the status box (`status_box.rs`). The host's ops are Rust's over its
//! shims (`status_box_calls.rs`; `User Interface Thread/EEUIFMGStatusBox.cpp`): `call` is its record of one call (the box, the unit, the held
//! text).

use core::ffi::c_void;

use crate::screens::hud::EeScreensHudUnit;
use crate::screens::status_box::{self, BoxHost};

struct Host(*mut c_void);

impl BoxHost for Host {
    fn op(&mut self, op: u32, a: i64, b: i64, c: i64) -> i64 {
        // SAFETY: the host's live call record (its head asserted in EEUIFMGStatusBox.cpp)
        if let Some(r) = unsafe { crate::screens::hud_direct::status_box(self.0.cast(), op, a, b, c) } {
            return r;
        }
        // the rest: Rust over the C++ shims (status_box_calls.rs)
        let result =
            crate::screens::status_box_calls::call(&mut crate::screens::game_cpp::Ffi, self.0 as usize, op, a, b, c);
        if op == status_box::EE_SCREENS_BOX_OP_SET_ATTRIBUTE && (0..status_box::EE_SCREENS_BOX_CTL_LABEL).contains(&a) {
            let ctl = crate::screens::uit_direct::box_control_ptr(self.0, a);
            crate::iced_ui::hud_model::record_improvement(ctl, a, b as i32);
        }
        if let Some(index) = crate::screens::status_box_calls::written_bar(op, a) {
            crate::iced_ui::record_hud_bar(index, crate::screens::uit_direct::box_control_ptr(self.0, a));
        }
        result
    }
    fn view(&mut self, fill: bool) -> EeScreensHudUnit {
        // the host's live call record: its unit, and its box's third and fourth bars (uit_direct.rs)
        let (unit, two_bars) = (
            crate::screens::uit_direct::status_box_unit(self.0),
            crate::screens::uit_direct::status_box_two_bars(self.0),
        );
        crate::screens::hud_views::status_box_view(unit, two_bars, fill)
    }
}

/// `EEUIFMGStatusBox::Fill` (`unit`: the call's unit is set).
pub fn ee_screens_status_box_fill(call: *mut c_void, unit: bool) {
    status_box::fill(&mut Host(call), unit);
}

/// `EEUIFMGStatusBox::Refresh`.
pub fn ee_screens_status_box_refresh(call: *mut c_void) {
    status_box::refresh(&mut Host(call));
}

/// `EEUIFMGStatusBox::UpdateQueuedCounts`.
pub fn ee_screens_status_box_update_queued(call: *mut c_void) {
    status_box::update_queued_counts(&mut Host(call));
}

/// `EEUIFMGStatusBox::HideBackgrounds`.
pub fn ee_screens_status_box_hide_backgrounds(call: *mut c_void) {
    status_box::hide_backgrounds(&mut Host(call));
}

/// `EEUIFMGStatusBox::LoadIcons`.
pub fn ee_screens_status_box_load_icons(call: *mut c_void) {
    status_box::load_icons(&mut Host(call));
}
