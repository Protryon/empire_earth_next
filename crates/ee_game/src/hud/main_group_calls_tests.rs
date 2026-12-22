//! main_group_calls.rs over the recording fake: the host's cases, the hot keys and ShowCommands' calls.

use super::*;
use crate::ui_host::game_cpp::Fake;
use ee_data::keys::IssuedKey as _;

const GROUP: usize = 0x80;

#[derive(Default)]
struct Panel(Vec<(u32, i64, i64, i64)>);
impl CommandPanel for Panel {
    fn node_kind(&self, node: usize, _sim_world: &ee_sim::World) -> i64 {
        panic!("unexpected research node {node}");
    }
}
impl crate::hud::main_group::golden::Trace for Panel {
    fn record(&mut self, op: u32, a: i64, b: i64, c: i64) -> i64 {
        self.0.push((op, a, b, c));
        0
    }
}

#[test]
fn the_host_cases() {
    let sim_world = &mut ee_sim::World::new();
    let mut f = Fake::default();
    call(&mut f, GROUP, EE_SCREENS_MGR_OP_ICON_BAR, 0, 0, 0, sim_world);
    call(&mut f, GROUP, EE_SCREENS_MGR_OP_ICON_BAR, 0, 0, 0, sim_world);
    call(&mut f, GROUP, EE_SCREENS_MGR_OP_BOX, EE_SCREENS_MGR_BOX_QUEUE, 9, 0, sim_world);
    call(&mut f, GROUP, EE_SCREENS_MGR_OP_CLOAK, 0, 9, 0, sim_world);
    assert_eq!(f.calls(), "hud_icon_bar_update()\nhud_icon_bar_update()\nmg_box_queued(128, 9)\nmg_remove_cloak(9)");
    let mut f = Fake::default();
    f.answer("mg_unit_behavior_is", &[0, 0, 1]);
    assert_eq!(call(&mut f, GROUP, EE_SCREENS_MGR_OP_BEHAVIOR, 9, 0, 0, sim_world), 2);
    assert_eq!(call(&mut Fake::default(), GROUP, EE_SCREENS_MGR_OP_BEHAVIOR, 9, 0, 0, sim_world), -1);
    let mut f = Fake::default();
    f.out("mg_minutes_seconds", 3).out("mg_minutes_seconds", 7);
    call(&mut f, GROUP, EE_SCREENS_MGR_OP_TIMER_TEXT, 208, 1000, 0, sim_world);
    assert_eq!(f.calls(), "mg_minutes_seconds(1000, out, out)\nmg_show(128, 208)\nmg_timer_text(128, 208, \"3:07\")");
}

#[test]
fn the_hot_keys() {
    let sim_world = &mut ee_sim::World::new();
    let mut f = Fake::default();
    f.answer("mg_hot_key_copy", &[50]).answer("mg_hot_key_event_new", &[61, 62]);
    let key = crate::input::hotkeyobj::HotKey::from_issued(std::num::NonZeroUsize::new(40).unwrap());
    hot_key(&mut f, GROUP, key, 30, 2);
    assert_eq!(
        f.calls(),
        "mg_hot_key_copy(128, HotKey(40))\nmg_hot_key_shift(HotKey(50))\nmg_hot_key_event_new(30, true)\n\
         mg_hot_key_pressed_event(HotKey(50), Some(EventKey(61)))\nevent_dereference(EventKey(61))\nmg_hot_key_event_new(30, false)\n\
         mg_hot_key_unpressed_event(HotKey(50), Some(EventKey(62)))\nevent_dereference(EventKey(62))\nmg_add_hot_key(128, HotKey(50))\nmg_hot_key_delete(HotKey(50))"
    );
    let mut f = Fake::default();
    hot_key_event(&mut f, 30, true, sim_world);
    hot_key_event(&mut f, 30, false, sim_world);
    assert_eq!(f.calls(), "mg_saved_groups_reset()");
}

#[test]
fn show_commands_hides_everything_without_a_unit() {
    let sim_world = &mut ee_sim::World::new();
    let mut f = Fake::default();
    let mut members = Panel::default();
    show_commands(&mut f, GROUP, 0, &mut members, sim_world);
    // 96 + 9 command bindings hidden, the three rallies hidden, then the gate fails
    assert_eq!(f.log.iter().filter(|l| l.starts_with("mg_hide(")).count(), 96 + 9 + 3);
    assert!(!f.log.iter().any(|l| l.starts_with("mg_button(")));
    assert!(f.calls().ends_with("mg_current_player()\nmg_player_observer(0)\nmg_cancel_hidden(128)"));
    assert!(members.0.is_empty());
}

#[test]
fn show_commands_lays_out_a_unit() {
    let sim_world = &mut ee_sim::World::new();
    let mut f = Fake::default();
    f.answer("mg_unit_complex", &[7]).answer("mg_current_player", &[3]).answer("mg_unit_player", &[3]);
    f.answer("mg_complex_built", &[1]).answer("mg_unit_alive", &[1]).answer("mg_complex_commandable", &[1]);
    f.answer("mg_cancel_hidden", &[1]).answer("mg_player_human", &[1]).answer("mg_mode", &[0]);
    f.answer("mg_complex_airport", &[1]);
    let mut members = Panel::default();
    show_commands(&mut f, GROUP, 9, &mut members, sim_world);
    assert!(f.log.contains(&"mg_class_command(9, 8)".to_string()));
    assert_eq!(members.0.last(), Some(&(EE_SCREENS_MGR_OP_AIRPORT, 9, 0, 0)));
}

#[test]
fn rally_buttons_share_the_player_power_snapshot() {
    let sim_world = &mut ee_sim::World::new();
    for (powers, fanaticism, manufacturing) in [(1, true, None), (6, false, Some(0x29)), (2, false, Some(0x2a))] {
        let mut f = Fake::default();
        f.answer("mg_unit_complex", &[7]).answer("mg_current_player", &[3]).answer("mg_unit_player", &[3]);
        f.answer("mg_complex_built", &[1]).answer("mg_unit_alive", &[1]).answer("mg_complex_commandable", &[1]);
        f.answer("mg_cancel_hidden", &[1]).answer("mg_player_human", &[1]).answer("mg_mode", &[1]);
        f.answer("mg_rally_powers", &[powers]);
        let mut panel = Panel::default();
        show_commands(&mut f, GROUP, 9, &mut panel, sim_world);
        assert_eq!(f.log.iter().filter(|op| *op == "mg_rally_powers(3, 9)").count(), 1);
        let shown = |button| panel.0.contains(&(EE_SCREENS_MGR_OP_BUTTON_OBJECT, button, 0, 0));
        assert_eq!(shown(0x28), fanaticism);
        assert_eq!(shown(0x29), manufacturing == Some(0x29));
        assert_eq!(shown(0x2a), manufacturing == Some(0x2a));
    }
}
