//! `extern "C"` for the improvement button (`upgrade.rs`): `EEUIBUpgrade`'s members forward here with their call
//! record (`EEUIBUpgradeCall`); the host is Rust's (`upgrade_calls.rs`, `upgrade_ops.rs` over `User Interface Thread/EEUIBUpgrade.cpp`'s shims).
#![allow(clippy::missing_safety_doc)]

use core::ffi::c_void;

use crate::iced_ui::hud_model::Improvement;
use crate::screens::upgrade::{self, UpgradeHost};
use ee_base::ustring::{EeUWideString, EeUWideStringObj};

enum Call<'a> {
    Control(*mut c_void),
    Hud { improvement: &'a mut Improvement, reason: EeUWideString, text: String, help: String },
}

impl Drop for Call<'_> {
    fn drop(&mut self) {
        if let Self::Hud { reason, .. } = self {
            reason.free_buffer();
        }
    }
}

impl UpgradeHost for Call<'_> {
    fn help_buffer(&mut self) -> Option<&mut String> {
        match self {
            Self::Hud { help, .. } => Some(help),
            Self::Control(_) => None,
        }
    }

    fn op(&mut self, op: u32, a: i64, b: i64, c: i64) -> i64 {
        use super::upgrade::*;
        if let Some(r) = super::hud_views::upgrade(op) {
            return r;
        }
        match self {
            Self::Control(call) => {
                let ffi = &mut super::game_cpp::Ffi;
                super::upgrade_calls::call(ffi, *call as usize, op, a, b, c)
                    .or_else(|| super::upgrade_ops::op(ffi, *call as usize, op, a, b))
                    .unwrap_or(0)
            }
            Self::Hud { improvement, reason, text, help } => {
                let attribute = i64::from(improvement.attribute);
                match op {
                    EE_SCREENS_UP_OP_FIELD if a == EE_SCREENS_UP_FIELD_EDITOR => 0,
                    EE_SCREENS_UP_OP_FIELD if a == EE_SCREENS_UP_FIELD_ATTRIBUTE => attribute,
                    EE_SCREENS_UP_OP_FIELD if a == EE_SCREENS_UP_FIELD_LAST_MESSAGE => {
                        i64::from(improvement.last_message)
                    }
                    EE_SCREENS_UP_OP_SET_FIELD if a == EE_SCREENS_UP_FIELD_LAST_MESSAGE => {
                        improvement.last_message = b as u32;
                        0
                    }
                    EE_SCREENS_UP_OP_ALLOWED => super::uit_world::upx_allowed(0, 0, 0),
                    EE_SCREENS_UP_OP_CAN_BUY => {
                        // The economy call borrows a UWideString for the refusal reason.
                        let mut out = EeUWideStringObj { rec: reason };
                        super::ui14a_direct::can_buy_improvement(a, attribute, &mut out)
                    }
                    EE_SCREENS_UP_OP_MAXED => super::ui14a_direct::improvement_maxed(a, attribute),
                    EE_SCREENS_UP_OP_STEP => {
                        super::uit_direct::improvement_step(a as usize, attribute).to_bits() as i64
                    }
                    EE_SCREENS_UP_OP_SOUND => {
                        super::uit_sound::up_sound((a == 1) as u32);
                        0
                    }
                    EE_SCREENS_UP_OP_UPGRADE => {
                        super::ui15a_direct::begin_improvement(a, improvement.attribute, b != 0, true);
                        0
                    }
                    EE_SCREENS_UP_OP_OUT_LENGTH => i64::from(reason.length),
                    EE_SCREENS_UP_OP_REFUSAL_INTERVAL => super::uit_lobby::upx_refusal_interval(0, 0, 0),
                    EE_SCREENS_UP_OP_TIME => ee_base::time::ee_time_get() as i64,
                    EE_SCREENS_UP_OP_CHAT => {
                        super::tk_direct::chat_line(reason.as_bytes());
                        0
                    }
                    // Hover help is refreshed from the active selection at snapshot time.
                    EE_SCREENS_UP_OP_UPDATE_HELP | EE_SCREENS_UP_OP_BASE_HELP => 0,
                    EE_SCREENS_UP_OP_LEVEL => super::ui14a_direct::improvement_level(a, attribute),
                    EE_SCREENS_UP_OP_NODE => {
                        super::upgrade_calls::call(&mut super::game_cpp::Ffi, 0, op, a, b, c).unwrap_or(0)
                    }
                    EE_SCREENS_UP_OP_COST_FACTOR => {
                        super::uit_direct::improvement_cost_factor(a as usize, attribute).to_bits() as i64
                    }
                    EE_SCREENS_UP_OP_TEXT_COST => {
                        let mut out = EeUWideStringObj { rec: reason };
                        super::ui14a_direct::improvement_cost(
                            a as usize,
                            b as usize,
                            f32::from_bits(c as u32),
                            &mut out,
                        );
                        *text = String::from_utf8_lossy(reason.as_bytes()).into_owned();
                        0
                    }
                    EE_SCREENS_UP_OP_TEXT_NAME => {
                        let name = super::ui15a_direct::improvement_name(a, improvement.attribute).unwrap_or_default();
                        *text = String::from_utf8_lossy(&name).trim_end_matches('\0').into();
                        0
                    }
                    EE_SCREENS_UP_OP_TEXT_GAIN => {
                        *text = super::ui15a_direct::improvement_gain(
                            super::ui15a_direct::improvement_stats(a),
                            b as i32,
                            improvement.attribute,
                        );
                        0
                    }
                    EE_SCREENS_UP_OP_TEXT_STRING => {
                        *text = String::from_utf8_lossy(super::hud_direct::resource_string(a).unwrap_or_default())
                            .into_owned();
                        0
                    }
                    EE_SCREENS_UP_OP_OUT_APPEND => {
                        help.push_str(text);
                        0
                    }
                    EE_SCREENS_UP_OP_OUT_SET => {
                        help.clone_from(text);
                        0
                    }
                    _ => unreachable!("unexpected improvement input op {op}"),
                }
            }
        }
    }
}

/// HUD clicks use the bound improvement and the live selection without a toolkit button.
pub(crate) fn dispatch_hud(improvement: &mut Improvement, right_button: bool) {
    upgrade::hud_click(
        &mut Call::Hud { improvement, reason: EeUWideString::new(), text: String::new(), help: String::new() },
        right_button,
    );
}

/// Empty help falls back to the database string on a help-only control.
pub(crate) fn hud_help(mut improvement: Improvement) -> Option<String> {
    let mut host = Call::Hud {
        improvement: &mut improvement,
        reason: EeUWideString::new(),
        text: String::new(),
        help: String::new(),
    };
    if !upgrade::help(&mut host) {
        return None;
    }
    match &mut host {
        Call::Hud { help, .. } if !help.is_empty() => Some(core::mem::take(help)),
        _ => None,
    }
}

/// `EEUIBUpgrade::ButtonUp` (the call's out text is the reason's).
pub fn ee_screens_upgrade_button_up(call: *mut c_void) {
    upgrade::button_up(&mut Call::Control(call));
}

/// `EEUIBUpgrade::GetCanUpgrade`: `unit` gets the unit it stores (left alone when none).
pub unsafe fn ee_screens_upgrade_can_upgrade(call: *mut c_void, unit: *mut i64) -> bool {
    let (can, stored) = upgrade::can_upgrade(&mut Call::Control(call));
    if let Some(u) = stored {
        *unit = u;
    }
    can
}

/// `EEUIBUpgrade::GetDisabled`.
pub fn ee_screens_upgrade_disabled(call: *mut c_void) -> bool {
    upgrade::disabled(&mut Call::Control(call))
}

/// `EEUIBUpgrade::GetHelpString` (appending to the call's out text).
pub fn ee_screens_upgrade_help(call: *mut c_void) -> bool {
    upgrade::help(&mut Call::Control(call))
}

/// `EEUIBUpgrade::MouseMove` (the call's location).
pub fn ee_screens_upgrade_mouse_move(call: *mut c_void) -> i64 {
    upgrade::mouse_move(&mut Call::Control(call))
}

/// `EEUIBUpgrade::MouseRButtonUp`.
pub fn ee_screens_upgrade_mouse_r_up(call: *mut c_void) -> i64 {
    upgrade::mouse_r_up(&mut Call::Control(call))
}

/// `EEUIBUpgrade::UpdateCost` (the call's out text is the new cost).
pub fn ee_screens_upgrade_update_cost(call: *mut c_void) {
    upgrade::update_cost(&mut Call::Control(call));
}

/// `EEUIFMGStatusBar`'s mouse handler `which` (`EE_SCREENS_UP_BAR_*`; the call's location is `MouseMove`'s).
pub fn ee_screens_upgrade_bar_mouse(call: *mut c_void, which: u32) -> i64 {
    upgrade::bar_mouse(&mut Call::Control(call), which)
}

/// `EEUIBUpgrade`'s overrides for its subclass kinds (LLE/UI round 8): the virtual `which` (`EE_SCREENS_UPV_*`, one
/// the kind's mask has) on the button `button` of kind `kind`; `call` (an `EEUIBUpgradeCall`) and `bar` (an
/// `EE_SCREENS_UP_BAR_*`) for the status bar's mouse; its result.
pub(crate) fn ee_screens_upk_virtual(button: usize, kind: u32, which: u32, call: *mut c_void, bar: u32) -> i64 {
    use crate::screens::hud_more_ffi as att;
    use crate::screens::status_bar_calls::ffi as sba;
    use crate::screens::upgrade::*;
    match (kind, which) {
        (EE_SCREENS_UPK_ATTRIBUTE, EE_SCREENS_UPV_COPY_DATA) => att::ee_screens_att_copy_data(button),
        (EE_SCREENS_UPK_ATTRIBUTE, EE_SCREENS_UPV_DRAW_TEXT) => att::ee_screens_att_draw_text(button),
        (EE_SCREENS_UPK_STATUS_BAR, EE_SCREENS_UPV_COPY_DATA) => sba::ee_screens_sba_copy_data(button),
        (EE_SCREENS_UPK_STATUS_BAR, EE_SCREENS_UPV_DRAW_POLYGONS) => sba::ee_screens_sba_draw_polygons(button),
        (EE_SCREENS_UPK_STATUS_BAR, EE_SCREENS_UPV_DRAW_TEXT) => sba::ee_screens_sba_draw_text(button),
        (EE_SCREENS_UPK_STATUS_BAR, EE_SCREENS_UPV_MOUSE) => ee_screens_upgrade_bar_mouse(call, bar),
        // the attribute button's tab slots and keyboard: nothing, 0
        _ => 0,
    }
}
