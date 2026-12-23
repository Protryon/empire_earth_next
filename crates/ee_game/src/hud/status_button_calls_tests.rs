//! status_button_calls.rs over the recording fake: the calls in the original's order.

use super::*;
use crate::ui_host::game_cpp::Fake;

#[test]
fn a_string_goes_into_the_chat() {
    let mut f = Fake::default();
    chat_string(&mut f, 33);
    assert_eq!(f.calls(), "sbt_chat_add_string(33)");
}

#[test]
fn the_units() {
    let world = &World::new();
    let mut f = Fake::default();
    f.answer("sbt_unit", &[0, 5]).answer("sbt_unit_is_priest", &[1]);
    assert!(!is_priest(&mut f, 2, world));
    assert!(is_priest(&mut f, 2, world));
    let mut f = Fake::default();
    f.answer("sbt_class", &[7, 7])
        .answer("sbt_class_is_land_building", &[1, 1])
        .answer("sbt_class_naval_building", &[1, 0]);
    let scope = crate::sim_world::WorldScope::read();
    let form = FormCallHead::new(&scope);
    assert!(!class_is_land_building(&mut f, &form, ClassId::new(1), world));
    assert!(class_is_land_building(&mut f, &form, ClassId::new(1), world));
}

#[test]
fn the_main_panel_refills() {
    let mut f = Fake::default();
    refill_main_group(&mut f, true);
    assert_eq!(f.calls(), "sbt_main_group_l1c(1)\nsbt_main_group_reset()");
}
