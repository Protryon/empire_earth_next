//! status_box_calls.rs over the recording fake: each op's C++ calls, in the C++ case's order.

use super::*;
use crate::screens::game_cpp::Fake;

const CALL: usize = 0x50;

#[test]
fn queued_marks_a_change_dirty() {
    let mut f = Fake::default();
    f.answer("sb_upgrade_queued", &[2, 3]);
    call(&mut f, CALL, EE_SCREENS_BOX_OP_QUEUED, 4, 3, 0);
    call(&mut f, CALL, EE_SCREENS_BOX_OP_QUEUED, 4, 3, 0);
    assert_eq!(
        f.calls(),
        "sb_upgrade_queued(80, 4)\nsb_control_set_dirty(80, 4)\nsb_upgrade_set_queued(80, 4, 3)\n\
         sb_upgrade_queued(80, 4)\nsb_upgrade_set_queued(80, 4, 3)"
    );
}

#[test]
fn the_name_of_a_locked_gate() {
    let mut f = Fake::default();
    f.answer("sb_name_empty_fill", &[1]).answer("sb_is_gate_fill", &[1]).answer("sb_gate_locked", &[1]);
    call(&mut f, CALL, EE_SCREENS_BOX_OP_NAME, 0, 0, 0);
    assert_eq!(
        f.calls(),
        "sb_suffix_clear()\nsb_name_empty_fill(80)\nsb_text_class_name(80)\nsb_is_gate_fill(80)\nsb_gate_locked(80)\n\
         sb_suffix_locked()\nsb_text_append_suffix(80)"
    );
    let mut f = Fake::default();
    call(&mut f, CALL, EE_SCREENS_BOX_OP_NAME, 1, 0, 0);
    assert_eq!(f.calls(), "sb_suffix_clear()\nsb_name_empty(80)\nsb_text_stats_name(80)\nsb_is_gate(80)");
}

#[test]
fn the_choices() {
    let mut f = Fake::default();
    call(&mut f, CALL, EE_SCREENS_BOX_OP_COST_LABEL, 1, -1, 0);
    call(&mut f, CALL, EE_SCREENS_BOX_OP_COST_LABEL, 1, 5, 0);
    call(&mut f, CALL, EE_SCREENS_BOX_OP_BAR_COLOR, 1, 2, 0);
    call(&mut f, CALL, EE_SCREENS_BOX_OP_BAR_COLOR, 1, 7, 0);
    call(&mut f, CALL, EE_SCREENS_BOX_OP_PORTRAIT, 0, 0, 0);
    call(&mut f, CALL, EE_SCREENS_BOX_OP_VERIFY, 367, 0, 0);
    call(&mut f, CALL, EE_SCREENS_BOX_OP_VERIFY, 708, 0, 0);
    call(&mut f, CALL, EE_SCREENS_BOX_OP_SET_VALUE, 2, 1, 0);
    assert_eq!(
        f.calls(),
        "sb_upgrade_cost_label_clear(80, 1)\nsb_upgrade_cost_label(80, 1, 5)\nsb_bar_color(80, 1, 2)\n\
         sb_bar_color(80, 1, 0)\nsb_portrait_clear(80)\nsb_verify_armor_count()\n\
         sb_verify_count()\nsb_set_value2(80, 2)"
    );
}

#[test]
fn the_answers() {
    let mut f = Fake::default();
    f.answer("sb_class_armor", &[7]).answer("sb_stats_armor", &[0]);
    assert_eq!(call(&mut f, CALL, EE_SCREENS_BOX_OP_ARMOR, 2, 1, 0), 7);
    assert_eq!(call(&mut f, CALL, EE_SCREENS_BOX_OP_ARMOR, 2, 0, 0), 0);
    assert_eq!(call(&mut f, CALL, 0xffff, 0, 0, 0), 0);
}
