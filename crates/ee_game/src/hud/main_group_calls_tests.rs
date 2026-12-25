//! main_group_calls.rs over the recording fake: the host's cases, the hot keys and ShowCommands' calls.

use super::*;
use crate::hud::main_group::golden;
use crate::ui_host::game_cpp::Fake;
use ee_data::keys::IssuedKey as _;

fn panel_key() -> PanelKey {
    PanelKey::numbered(0x80)
}

#[derive(Default)]
struct Panel(Vec<(u32, i64, i64, i64)>);
impl CommandPanel for Panel {
    fn node_kind(&self, node: TechNodeId, _sim_world: &ee_sim::World) -> Option<EETechKind> {
        panic!("unexpected research node {node:?}");
    }
}
impl golden::Numbered for Panel {
    fn record(&mut self, op: u32, a: i64, b: i64, c: i64) -> i64 {
        self.0.push((op, a, b, c));
        0
    }
}

fn unit(handle: usize) -> Option<PanelUnit> {
    ee_sim::ids::UnitHandle::from_raw(handle).map(PanelUnit)
}

#[test]
fn a_behavior_is_the_first_one_that_matches() {
    let world = &ee_sim::World::new();
    let mut f = Fake::default();
    f.answer("mg_unit_behavior_is", &[0, 0, 1]);
    assert_eq!(behavior(&mut f, unit(9).unwrap(), world), Some(Behavior::Guard));
    let mut f = Fake::default();
    assert_eq!(behavior(&mut f, unit(9).unwrap(), world), None);
    assert_eq!(
        f.calls(),
        "mg_unit_behavior_is(UnitHandle(9), 0)\nmg_unit_behavior_is(UnitHandle(9), 1)\n\
         mg_unit_behavior_is(UnitHandle(9), 2)\nmg_unit_behavior_is(UnitHandle(9), 5)"
    );
}

#[test]
fn a_timer_reads_minutes_and_seconds() {
    let mut f = Fake::default();
    f.out("mg_minutes_seconds", 3).out("mg_minutes_seconds", 7);
    show_timer(&mut f, Control::Rally(RallyTimer::Fighter), 1000, &ee_sim::World::new());
    assert_eq!(
        f.calls(),
        "mg_minutes_seconds(1000, out, out)\nmg_show(Rally(Fighter))\nmg_timer_text(Rally(Fighter), \"3:07\")"
    );
}

#[test]
fn the_hot_keys() {
    let sim_world = &mut ee_sim::World::new();
    let mut f = Fake::default();
    f.answer("mg_hot_key_copy", &[50]).answer("screen_event_new", &[61, 62]);
    let key = crate::input::hotkeyobj::HotKey::from_issued(std::num::NonZeroUsize::new(40).unwrap());
    hot_key(&mut f, panel_key(), key, Control::Action(2), HotKeyStep::AddShifted);
    assert_eq!(
        f.calls(),
        "mg_hot_key_copy(PanelKey(128), HotKey(40))\nmg_hot_key_shift(HotKey(50))\nscreen_event_new(Command { button: Action(2), pressed: true })\n\
         mg_hot_key_pressed_event(HotKey(50), Some(Numbered(61)))\nscreen_event_new(Command { button: Action(2), pressed: false })\n\
         mg_hot_key_unpressed_event(HotKey(50), Some(Numbered(62)))\nmg_add_hot_key(PanelKey(128), HotKey(50))\nmg_hot_key_delete(HotKey(50))"
    );
    let mut f = Fake::default();
    hot_key_event(&mut f, Control::Action(2), true, sim_world);
    hot_key_event(&mut f, Control::Action(2), false, sim_world);
    assert_eq!(f.calls(), "mg_saved_groups_reset()");
}

#[test]
fn show_commands_hides_everything_without_a_unit() {
    let sim_world = &mut ee_sim::World::new();
    let mut f = Fake::default();
    f.answer("mg_current_player", &[3]);
    let mut members = Panel::default();
    show_commands(&mut f, panel_key(), None, &mut members, sim_world);
    // 96 + 9 command bindings hidden, the three rallies hidden, then the gate fails
    assert_eq!(f.log.iter().filter(|l| l.starts_with("mg_hide(")).count(), 96 + 9 + 3);
    assert!(!f.log.iter().any(|l| l.starts_with("mg_button(")));
    assert!(f.calls().ends_with("mg_current_player()\nmg_player_observer(PlayerHandle(3))\nmg_cancel_hidden()"));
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
    show_commands(&mut f, panel_key(), unit(9), &mut members, sim_world);
    assert!(f.log.contains(&"mg_class_command(UnitHandle(9), 8)".to_string()));
    assert_eq!(members.0.last(), Some(&(golden::op::AIRPORT, 9, 0, 0)));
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
        show_commands(&mut f, panel_key(), unit(9), &mut panel, sim_world);
        assert_eq!(f.log.iter().filter(|op| *op == "mg_rally_powers(PlayerHandle(3), UnitHandle(9))").count(), 1);
        let shown = |button| panel.0.contains(&(golden::op::BUTTON_OBJECT, button, 0, 0));
        assert_eq!(shown(0x28), fanaticism);
        assert_eq!(shown(0x29), manufacturing == Some(0x29));
        assert_eq!(shown(0x2a), manufacturing == Some(0x2a));
    }
}
