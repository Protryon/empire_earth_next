//! status_button_calls.rs over the recording fake: each op's and member's C++ calls, in the C++ order.

use super::*;
use crate::screens::command_panel::EE_SCREENS_BUTTON_ICON_PRESSED;
use crate::screens::game_cpp::Fake;

const REC: usize = 0x60;
const BUTTON: usize = 0x70;

#[test]
fn the_node_ops_skip_a_command_button() {
    let mut f = Fake::default();
    f.answer("sbt_is_command", &[1, 0]).answer("sbt_node", &[9]).answer("sbt_node_kind", &[0, 4]);
    assert_eq!(call(&mut f, REC, EE_SCREENS_SB_OP_NODE_KIND, 0, 0, 0), 0);
    assert_eq!(call(&mut f, REC, EE_SCREENS_SB_OP_NODE_KIND, 0, 0, 0), 4);
    assert_eq!(f.calls(), "sbt_is_command(96)\nsbt_node_kind(0)\nsbt_is_command(96)\nsbt_node(96)\nsbt_node_kind(9)");
    let mut f = Fake::default();
    f.answer("sbt_is_command", &[1]);
    assert_eq!(call(&mut f, REC, EE_SCREENS_SB_OP_NODE_PRESENT, 0, 0, 0), 0);
}

#[test]
fn the_sends_and_the_calamity_cost() {
    let mut f = Fake::default();
    call(&mut f, REC, EE_SCREENS_SB_OP_SEND, EE_SCREENS_SB_SEND_UNLOAD, 0, 0);
    call(&mut f, REC, EE_SCREENS_SB_OP_SEND, EE_SCREENS_SB_SEND_RESEARCH, 1, 0);
    call(&mut f, REC, EE_SCREENS_SB_OP_SEND, EE_SCREENS_SB_SEND_EXCHANGE, 0, 0);
    assert_eq!(f.calls(), "sbt_send_unload(96)\nsbt_send_research(96, true)\nsbt_send_remove(96, false)");
    let mut f = Fake::default();
    f.answer("sbt_node", &[9]).answer("sbt_node_calamity_class", &[0, 3]).answer("sbt_calamity_cost", &[250]);
    assert_eq!(call(&mut f, REC, EE_SCREENS_SB_OP_CALAMITY_COST, 0, 0, 0), 0);
    assert_eq!(call(&mut f, REC, EE_SCREENS_SB_OP_CALAMITY_COST, 0, 0, 0), 250);
}

#[test]
fn the_texts() {
    let mut f = Fake::default();
    call(&mut f, REC, EE_SCREENS_SB_OP_CHAT_STRING, 33, 0, 0);
    assert_eq!(f.calls(), "sbt_string_clear()\nsbt_string_load(33)\nsbt_chat_add_string()");
    let mut f = Fake::default();
    f.answer("sbt_button_object_of", &[0, 4]).answer("sbt_object_hot_key", &[7]).answer("sbt_text_length", &[2]);
    assert_eq!(call(&mut f, REC, EE_SCREENS_SB_OP_HELP_TEXT, EE_SCREENS_SB_TEXT_OBJECT_HOT_KEY, 0, 0), -1);
    assert_eq!(call(&mut f, REC, EE_SCREENS_SB_OP_HELP_TEXT, EE_SCREENS_SB_TEXT_OBJECT_HOT_KEY, 0, 0), 2);
    assert_eq!(
        f.calls(),
        "sbt_button_object_of(96)\nsbt_button_object_of(96)\nsbt_object_hot_key(4)\nsbt_hot_key_name(96, 7)\n\
         sbt_text_length(96)"
    );
}

#[test]
fn the_icon_and_the_units() {
    let mut f = Fake::default();
    call(&mut f, REC, EE_SCREENS_SB_OP_ICON, EE_SCREENS_BUTTON_ICON_NONE as i64, 0, 0);
    call(&mut f, REC, EE_SCREENS_SB_OP_ICON, EE_SCREENS_BUTTON_ICON_PRESSED as i64, 0, 0);
    assert_eq!(f.calls(), "sbt_set_draw_icon(96, false)\nsbt_set_draw_icon(96, true)");
    let mut f = Fake::default();
    f.answer("sbt_unit", &[0, 5]).answer("sbt_unit_is_priest", &[1]);
    assert_eq!(call(&mut f, REC, EE_SCREENS_SB_OP_UNIT_PRIEST, 2, 0, 0), 0);
    assert_eq!(call(&mut f, REC, EE_SCREENS_SB_OP_UNIT_PRIEST, 2, 0, 0), 1);
    let mut f = Fake::default();
    f.answer("sbt_class_is_land_building", &[1, 1]).answer("sbt_class_naval_building", &[1, 0]);
    assert_eq!(call(&mut f, REC, EE_SCREENS_SB_OP_CLASS_LAND_BUILDING, 1, 0, 0), 0);
    assert_eq!(call(&mut f, REC, EE_SCREENS_SB_OP_CLASS_LAND_BUILDING, 1, 0, 0), 1);
    let mut f = Fake::default();
    call(&mut f, REC, EE_SCREENS_SB_OP_MAIN_GROUP, 0, 0, 0);
    assert_eq!(f.calls(), "sbt_main_group_l1c(1)\nsbt_main_group_reset()");
}

#[test]
fn constructor_initializes_command_state() {
    let mut f = Fake::default();
    construct(&mut f, BUTTON);
    assert_eq!(f.calls(), "sbt_object_clear(112)\nsbt_set_f13x(112, 40.0)");
}

#[test]
fn the_members() {
    let mut f = Fake::default();
    f.answer("sbt_object", &[1]);
    release(&mut f, BUTTON);
    assert_eq!(f.calls(), "sbt_object(112)\nsbt_object_release(112)\nsbt_object_clear(112)");
    let mut f = Fake::default();
    hot_key_up(&mut f, BUTTON);
    set_location(&mut f, BUTTON, 10.0, 20.0);
    assert_eq!(f.calls(), "sbt_pressed(112)\nsbt_base_set_location(112, 10.0, 20.0)");
    let mut f = Fake::default();
    set_command(&mut f, BUTTON, 4);
    set_tech(&mut f, BUTTON, 7, 2, 9);
    assert_eq!(
        f.calls(),
        "sbt_object(112)\nsbt_set_count(112, 0)\nsbt_set_command(112, true)\nsbt_set_button(112, 4)\n\
         sbt_set_object(112, 4)\nsbt_object_acquire(112)\nsbt_object(112)\nsbt_set_command(112, false)\n\
         sbt_set_count(112, 0)\nsbt_set_technology(112, 7)\nsbt_set_unit_type(112, 2)\nsbt_set_unit_id(112, 9)\n\
         sbt_set_node_object(112, 7)\nsbt_object_acquire(112)"
    );
}
