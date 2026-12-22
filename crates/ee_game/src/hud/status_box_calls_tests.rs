//! status_box_calls.rs over the recording fake: the calls in the original's order.

use super::*;
use crate::ui_host::game_cpp::Fake;

#[test]
fn the_name_of_a_locked_gate() {
    let world = &ee_sim::World::new();
    let mut f = Fake::default();
    f.answer("sb_name_empty_fill", &[1]).answer("sb_is_gate_fill", &[1]).answer("sb_gate_locked", &[1]);
    unit_name(&mut f, &mut BoxCallHead::default(), false, world);
    assert_eq!(
        f.calls(),
        "sb_suffix_clear()\nsb_name_empty_fill(box)\nsb_text_class_name(box)\nsb_is_gate_fill(box)\nsb_gate_locked(box)\n\
         sb_suffix_locked()\nsb_text_append_suffix(box)"
    );
    let mut f = Fake::default();
    unit_name(&mut f, &mut BoxCallHead::default(), true, world);
    assert_eq!(f.calls(), "sb_suffix_clear()\nsb_name_empty(box)\nsb_text_stats_name(box)\nsb_is_gate(box)");
}
