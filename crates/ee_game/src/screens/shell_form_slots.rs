/// Live form slots, their shell virtuals and whether the arguments are a rectangle.
/// Retired draw slots have no mapping in either direction.
fn shell_form_slots() -> &'static [(ee_ui::formobj::EeUiFormSlot, u32, bool)] {
    use crate::screens::shells as sh;
    use ee_ui::formobj::EeUiFormSlot as S;
    &[
        (S::Activate, sh::EE_SCREENS_SV_ACTIVATE, false),
        (S::Deactivate, sh::EE_SCREENS_SV_DEACTIVATE, false),
        (S::RelayoutForm, sh::EE_SCREENS_SV_RELAYOUT, true),
        (S::SetHelpTextPopupLocation, sh::EE_SCREENS_SV_HELP_POPUP, false),
        (S::UpdateKeyboard, sh::EE_SCREENS_SV_UPDATE_KEYBOARD, false),
        (S::UpdateMouse, sh::EE_SCREENS_SV_UPDATE_MOUSE, false),
        (S::UpdateTranslatedKey, sh::EE_SCREENS_SV_TRANSLATED_KEY, false),
        (S::Close, sh::EE_SCREENS_SV_CLOSE, false),
        (S::CopyData, sh::EE_SCREENS_SV_COPY_DATA, false),
        (S::Open, sh::EE_SCREENS_SV_OPEN, false),
        (S::SetRectangle, sh::EE_SCREENS_SV_SET_RECTANGLE, true),
    ]
}

pub(super) fn shell_form_virtual(slot: ee_ui::formobj::EeUiFormSlot) -> Option<(u32, bool)> {
    shell_form_slots().iter().find(|&&(s, _, _)| s == slot).map(|&(_, v, rect)| (v, rect))
}

/// The form slot of a shell virtual.
pub(super) fn shell_form_slot_of(v: u32) -> Option<(ee_ui::formobj::EeUiFormSlot, bool)> {
    shell_form_slots().iter().find(|&&(_, id, _)| id == v).map(|&(slot, _, rect)| (slot, rect))
}

#[test]
fn shell_form_slots_round_trip_without_the_retired_draw_slots() {
    use crate::screens::shells::{EE_SCREENS_SV_DRAW_POLYGONS, EE_SCREENS_SV_DRAW_TEXT};
    for &(slot, id, rect) in shell_form_slots() {
        assert_eq!(shell_form_virtual(slot), Some((id, rect)));
        assert_eq!(shell_form_slot_of(id), Some((slot, rect)));
    }
    // The old shell form background slot was 26.
    for id in [EE_SCREENS_SV_DRAW_POLYGONS, EE_SCREENS_SV_DRAW_TEXT, 26] {
        assert_eq!(shell_form_slot_of(id), None);
    }
}
