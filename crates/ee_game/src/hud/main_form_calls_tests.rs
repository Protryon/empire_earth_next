//! main_form_calls.rs over the recording fake: each call's shims, in the original's order.

use super::*;
use crate::input::camera::CameraEvent;
use crate::sim_world::WorldScope;
use crate::ui_host::game_cpp::Fake;
use ee_sim::game_ids::EESoundID;
use ee_sim::ids::FamilyId;
use ee_sim::ids::{CalamityId, TechnologyId};

const AT: [f32; 2] = [1.0, 2.0];

/// Runs `test` with a host over `fake` and a call that has a session.
fn run<R>(fake: &mut Fake, test: impl FnOnce(&mut Host<'_, '_, Fake>, &mut World) -> R) -> R {
    let scope = WorldScope::read();
    let mut rec = FormCallHead::new(&scope);
    rec.owner = Some(crate::sim_world::cell());
    rec.session = Some(Default::default());
    test(&mut Host { c: fake, rec: &mut rec }, &mut World::new())
}

/// The shims one call runs.
fn calls<R>(test: impl FnOnce(&mut Host<'_, '_, Fake>, &mut World) -> R) -> String {
    let mut fake = Fake::default();
    run(&mut fake, test);
    fake.calls()
}

/// A call whose form is gone has no session. The camera's targets, the ghosts and the previews belong to one.
#[test]
fn a_stale_form_leaves_another_sessions_targets_and_ghosts_alone() {
    let scope = WorldScope::read();
    let mut rec = FormCallHead::new(&scope);
    let mut fake = Fake::default();
    let h = &mut Host { c: &mut fake, rec: &mut rec };
    let world = &mut World::new();
    h.clear_camera_targets(world);
    h.stop_following(world);
    h.preview_placement(world);
    h.preview_ghosts(world);
    h.ghost_of_node(world);
    h.ghost_of_calamity(world);
    h.clear_ghosts(world);
    // the gate's direction stays the caller's
    assert_eq!(h.preview_gate(AT, 5, world), 5);
    assert_eq!(h.preview_gate_at_mouse(6, world), 6);
    assert!(fake.log.is_empty());
}

#[test]
fn the_mouse_and_the_keys() {
    let mut f = Fake::default();
    f.answer("mouse_left_down", &[1]).answer("mouse_right_just_unpressed", &[1]);
    let buttons = run(&mut f, |h, _| h.buttons());
    assert_eq!(buttons.left, ButtonState { held: true, ..Default::default() });
    assert_eq!(buttons.right, ButtonState { released: true, ..Default::default() });
    assert_eq!(f.log.len(), 6);
    let mut f = Fake::default();
    f.answer("key_state", &[5, 0, 3, 7]);
    assert_eq!(run(&mut f, |h, _| h.key(KeyCode::F1)), Some(KeyState { held: false, just_pressed: true }));
    assert_eq!(run(&mut f, |h, _| h.key(KeyCode::F1)), None);
    assert_eq!(run(&mut f, |h, _| h.key(KeyCode::F1)), Some(KeyState { held: true, just_pressed: false }));
    assert_eq!(run(&mut f, |h, _| h.key(KeyCode::F1)), Some(KeyState { held: true, just_pressed: true }));
    assert_eq!(f.log.len(), 4);
    let mut f = Fake::default();
    f.answer("mf_mouse_x", &[5]);
    // (a form that is gone has the normal mode)
    assert_eq!(run(&mut f, |h, _| h.mouse_and_mode()), ([5.0, 0.0], MouseMode::Normal));
    assert_eq!(
        calls(|h, _| h.reset_mouse([1.0, 2.0, 3.0, 4.0])),
        "mouse_shift_off()\nsc_mg_pointer(Normal)\nmouse_set_bounds(1.0, 2.0, 3.0, 4.0)"
    );
}

#[test]
fn the_mouse_modes_reads() {
    let mut f = Fake::default();
    f.answer("picked_owner_hostile", &[1]).answer("picked_seen_by_current", &[1]);
    assert!(run(&mut f, |h, world| h.picked_hostile_seen(world)));
    assert_eq!(run(&mut Fake::default(), |h, world| h.picked_id(world)), None);
    let mut f = Fake::default();
    f.answer("mf_first_selected", &[1]).answer("mf_has_first", &[1]);
    assert_eq!(run(&mut f, |h, world| h.hold_first(world)), FirstSelected { found: true, present: true });
    assert_eq!(f.calls(), "mf_first_clear(form)\nmf_first_selected(form)\nmf_has_first(form)");
    let mut f = Fake::default();
    f.answer("first_distance_squared", &[16]).answer("first_min_range", &[4]);
    assert!(run(&mut f, |h, world| h.first_in_range([1.0, 2.0, 3.0], world)));
    assert_eq!(f.log[0], "first_distance_squared(form, 1.0, 2.0, 3.0)");
    let mut f = Fake::default();
    f.answer("ghost_count", &[3]).answer("ghost_tile", &[9, -2]);
    assert_eq!(run(&mut f, |h, world| h.ghost_count(world)), 3);
    assert_eq!(run(&mut f, |h, world| h.ghost_tile(1, world)), [9, -2]);
    assert_eq!(f.calls(), "ghost_count(form)\nghost_tile(form, 1)");
    // The map point and the closest tile returned on a miss.
    let mut f = Fake::default();
    f.answer("md_point", &[1, 5, 0, 2]);
    assert_eq!(run(&mut f, |h, world| h.point(AT, world)), (true, [5.0, 0.0, 2.0]));
    assert_eq!(f.calls(), "md_point(form, 1.0, 2.0)");
    let mut f = Fake::default();
    f.answer("md_point_xy", &[0, -7, 8, 1, 12, 34]);
    let miss = run(&mut f, |h, world| h.point_tile(AT, world));
    assert_eq!(miss.direct(), None);
    assert_eq!(miss.at, [-7, 8]);
    assert_eq!(f.calls(), "md_point_xy(form, 1.0, 2.0)");
    assert_eq!(run(&mut f, |h, world| h.point_tile(AT, world)).direct(), Some([12, 34]));
    let mut f = Fake::default();
    f.answer("md_can_convert", &[1, 0, 0, 1]);
    // (the flag keeps its value when the conversion never asks for the range)
    let check = run(&mut f, |h, world| h.can_convert(2, true, world));
    assert_eq!(check, ConversionCheck { converts: true, in_range: true });
    let check = run(&mut f, |h, world| h.can_convert(2, true, world));
    assert_eq!(check, ConversionCheck { converts: false, in_range: false });
    let mut f = Fake::default();
    f.answer("md_damage", &[2]);
    assert_eq!(run(&mut f, |h, world| h.damage_factor(FamilyId::new(1), 2, world)), 2.0);
    assert_eq!(f.calls(), "md_damage(form, 1, 2)");
}

#[test]
fn the_mouse_modes_actions() {
    assert_eq!(calls(|h, world| h.switch_ui_state(MouseMode::Unload, world)), "mf_set_ui_state(form, Unload)");
    assert_eq!(calls(|h, world| h.cancel_placement(world)), "mf_has_wall(form)\nmf_gate_cancel(form)");
    assert_eq!(calls(|h, world| h.add_event([7, 8], 5, world)), "player_add_event([7, 8], 5)");
    assert_eq!(
        calls(|h, world| h.show_order(AT, OrderTarget::PickedComplex, world)),
        "md_has_picked(form)\nmd_order_at_none(1.0, 2.0)"
    );
    assert_eq!(
        calls(|h, world| h.show_calamity_effect([1.0, 2.0, 3.0], world)),
        "md_calamity_effect(form, 1.0, 2.0, 3.0)"
    );
    let mut f = Fake::default();
    f.answer("screen_event_new", &[9]);
    run(&mut f, |h, _| h.end_cinematic());
    assert_eq!(f.calls(), "screen_event_new(EndCinematic)\npost_event(Numbered(9))");
    let mut f = Fake::default();
    f.out("gate_preview", 3);
    assert_eq!(run(&mut f, |h, world| h.preview_gate(AT, 7, world)), 3);
    assert_eq!(f.calls(), "mf_gate_create_ghost(form)\ngate_preview(form, 1.0, 2.0, out)");
}

#[test]
fn the_pick_and_the_panel_groups() {
    let mut f = Fake::default();
    f.answer("mf_pick", &[5]).answer("mf_picked_is_wall", &[1]);
    assert_eq!(run(&mut f, |h, world| h.pick_under_mouse(world)), Picked::Wall);
    assert_eq!(run(&mut Fake::default(), |h, world| h.pick_under_mouse(world)), Picked::Nothing);
    assert_eq!(
        calls(|h, world| {
            assert!(!h.group_wants_refresh(world));
            h.select_group(world);
        }),
        "mf_current_group(form)\nmf_group_wants_refresh(form)\nmf_current_group(form)"
    );
    // the statistics group: refresh and select are its own, reset and wants-refresh nothing
    let mut f = Fake::default();
    f.answer("mf_current_group", &[1, 1, 1, 1]);
    run(&mut f, |h, world| {
        assert!(!h.group_wants_refresh(world));
        h.reset_group(world);
        h.refresh_group(world);
        h.select_group(world);
    });
    assert_eq!(
        f.calls(),
        "mf_current_group(form)\nmf_current_group(form)\nmf_current_group(form)\nrefresh_statistics()\nmf_current_group(form)\nselect_statistics()"
    );
}

#[test]
fn the_dialog_message() {
    let mut f = Fake::default();
    f.answer("mf_info_has_button", &[0, 1]);
    run(&mut f, |h, world| {
        assert!(!h.message_has_button(world));
        assert!(h.message_has_button(world));
    });
    assert_eq!(f.calls(), "mf_info_has_button(form)\nmf_info_has_button(form)");
    let mut f = Fake::default();
    f.answer("mf_info_portrait_id", &[31]);
    run(&mut f, |h, world| h.show_message_portrait(world));
    assert_eq!(f.calls(), "mf_info_portrait_id(form)");
}

#[test]
fn a_hot_key_makes_an_event_for_each_code() {
    let mut f = Fake::default();
    f.answer("screen_event_new", &[50, 51]);
    let [first, second] = [ScreenEvent::Screen(3.into()), ScreenEvent::Camera(CameraEvent::Rotate)];
    let key = FormHotKey {
        key: KeyCode::Escape,
        modifiers: [Some(KeyCode::Digit1), None],
        events: [None, Some(first), Some(second), None],
        always: true,
    };
    run(&mut f, |h, _| h.add_hot_key(&key));
    assert_eq!(
        f.calls(),
        "screen_event_new(Screen(Numbered(3)))\nscreen_event_new(Camera(Rotate))\nmf_add_hot_key(form, \
         Chord { key: Escape, modifiers: [Some(Digit1), None, None] }, \
         [None, Some(Numbered(50)), Some(Numbered(51)), None], true)"
    );
}

#[test]
fn the_held_units_nodes_and_media() {
    let mut f = Fake::default();
    f.answer("mf_unit", &[5]).answer("unit_has_complex", &[1]);
    assert_eq!(run(&mut f, |h, world| h.hold_unit(3, world)), HeldUnit::Complex);
    assert_eq!(f.calls(), "mf_unit_load(form, 3)\nmf_unit(form)\nunit_has_complex(UnitHandle(5))");
    let mut f = Fake::default();
    f.answer("selected_count", &[2]).answer("mf_has_caster", &[1]);
    assert!(run(&mut f, |h, world| h.hold_caster(world)));
    assert_eq!(f.calls(), "selected_count()\nmf_caster_first(form)\nmf_has_caster(form)");
    let mut f = Fake::default();
    f.answer("mf_has_node", &[1, 1]).answer("mf_node_class_exists", &[1]);
    assert!(run(&mut f, |h, world| h.hold_node(TechnologyId::new(5), world)));
    assert!(run(&mut f, |h, world| h.node_has_class(world)));
    assert_eq!(
        f.calls(),
        "mf_node_load(form, TechnologyId(5))\nmf_has_node(form)\nmf_has_node(form)\nmf_node_class_exists(form)"
    );
    let mut f = Fake::default();
    f.answer("current_player", &[1]);
    run(&mut f, |h, world| h.refresh_saved_group(3, world));
    assert_eq!(f.calls(), "current_player()\nsaved_group_first_unit(3)");
}

#[test]
fn the_gate_and_the_wall() {
    // the gate's wall search answers the wall's direction
    let mut f = Fake::default();
    f.answer("mf_picked_tile", &[-5, 9]).answer("mouse_tile", &[8, -4]);
    assert_eq!(run(&mut f, |h, world| h.picked_tile(world)), [-5, 9]);
    assert_eq!(run(&mut f, |h, world| h.mouse_tile(world)), [8, -4]);
    assert_eq!(f.calls(), "mf_picked_tile(form)\nmouse_tile()");
    let mut f = Fake::default();
    f.answer("mf_find_gate_wall", &[1, 3, 0, 1, 0]);
    assert_eq!(run(&mut f, |h, world| h.find_gate_wall([10, 11], 2, world)), Some(3));
    assert_eq!(f.calls(), "mf_find_gate_wall([10, 11])");
    assert_eq!(run(&mut f, |h, world| h.find_gate_wall([10, 11], 2, world)), None);
    assert_eq!(run(&mut f, |h, world| h.find_gate_wall([-4, 11], 2, world)), Some(0));
    // the wall's preview: each tile, then the running placement's wall or the form's
    assert_eq!(
        calls(|h, world| h.preview_wall(&[[1, 2], [3, 4]], world)),
        "mf_has_wall(form)\nmf_preview_wall_form(form, [[1, 2], [3, 4]])"
    );
    let mut f = Fake::default();
    f.answer("mf_has_wall", &[1]);
    run(&mut f, |h, world| h.preview_wall(&[], world));
    assert_eq!(f.calls(), "mf_has_wall(form)\nmf_preview_wall_call(form, [])");
    assert_eq!(calls(|h, world| h.end_gate(world)), "mf_gate_terminate(form)");
    assert_eq!(calls(|h, world| h.end_wall(world)), "mf_wall_terminate(form)");
}

#[test]
fn the_rest_of_the_form() {
    let player = |raw| PlayerHandle::from_raw(raw).unwrap();
    let mut f = Fake::default();
    f.answer("has_graphics", &[1]);
    run(&mut f, |h, _| h.post_ui_render_object());
    assert_eq!(f.calls(), "has_graphics()\ngfx_clear_render_objects()\ngfx_push_ui_render_object()");
    assert_eq!(
        calls(|h, world| h.hold_wonder_countdown(player(9), 30, world)),
        "mf_wonder_print(form, PlayerHandle(9), 30)"
    );
    // (the shims that take one call with the arguments passed on)
    for (name, seen) in [
        ("sc_mg_pointer(Attack)", calls(|h, _| h.set_pointer(PointerShape::Attack))),
        ("md_tile_seen(form)", calls(|h, world| h.tile_seen(world))),
        ("md_pick(form, 1.0, 2.0)", calls(|h, world| h.pick(AT, world))),
        ("md_preview(form)", calls(|h, world| h.preview_ghosts(world))),
        ("md_calamity_check(form, 1.0, 2.0)", calls(|h, world| h.check_calamity(AT, world))),
        ("md_in_game_view(form, 1.0, 2.0)", calls(|h, _| h.in_game_view(AT))),
        ("md_entity_enabled(form, Unit)", calls(|h, _| h.entity_group_enabled(ControlGroup::Unit))),
        ("md_set_entity_group(form, Unit)", calls(|h, world| h.select_entity_group(ControlGroup::Unit, world))),
        ("md_gate_clear(form)", calls(|h, world| h.clear_gate_ghosts(world))),
        ("mf_poll(form)", calls(|h, _| h.poll())),
        ("mf_scroll(form)", calls(|h, world| h.scroll_at_edges(world))),
        ("mf_population()", calls(|h, world| h.population(world))),
        (
            "mf_lag_color(form, LagIcon(0), PlayerId(2))",
            calls(|h, world| h.color_lag_icon(Control::LagIcon(0), PlayerId::new(2).unwrap(), world)),
        ),
        (
            "mf_label_player_color(form, WonderCountdown(0), PlayerHandle(2))",
            calls(|h, world| h.color_label(Control::WonderCountdown(0), player(2), world)),
        ),
        ("mf_play_sound(kSoundButton1)", calls(|h, _| h.play_sound(EESoundID::kSoundButton1))),
        (
            "mf_calamity_load(form, CalamityId(1))\nmf_has_calamity(form)",
            calls(|h, world| h.hold_calamity(CalamityId::new(1), world)),
        ),
        ("sc_mg_show_dialog()", calls(|h, _| h.post_show_dialog())),
        ("hud_icon_bar_update()", calls(|h, world| h.update_icon_bar(world))),
    ] {
        assert_eq!(seen, name);
    }
}

#[test]
fn hud_gestures_do_not_query_toolkit_controls() {
    assert_eq!(calls(|h, _| h.mode_captured()), "");
}

#[test]
fn the_messages_the_host_builds() {
    use crate::hud::hud_sends::{airport, attack_ground, flare};
    let sent = |message| format!("hud_send({message:?})");
    assert_eq!(
        calls(|h, _| h.send_airport(AirportCommand::Bomber, AT, Some(SavedUnitId::new(3)), true)),
        sent(airport(AirportCommand::Bomber, AT, Some(SavedUnitId::new(3)), true))
    );
    assert_eq!(calls(|h, _| h.send_attack_ground(AT)), sent(attack_ground(AT)));
    assert_eq!(calls(|h, _| h.send_flare([4, -5])), sent(flare([4, -5])));
}

#[test]
fn rally_uses_the_first_complex_unit_and_rejects_a_reused_slot() {
    let mut f = Fake::default();
    let target = Some(SavedUnitId::new(7));
    run(&mut f, |h, world| {
        let (first, building) = unit_and_parent(world, 1, 25);
        h.rec.o.first = Some(first);
        h.send_rally(AT, target, true, world);
        world.units_mut().remove(building).unwrap();
        let (_, replacement) = unit_and_parent(world, 2, 91);
        assert_ne!(replacement, building);
        h.send_rally(AT, None, false, world);
    });
    let order = hud_sends::rally(SavedUnitId::new(25), AT, target, true);
    assert_eq!(f.calls(), format!("hud_send({order:?})"));
}

fn unit_and_parent(world: &mut World, part: u32, parent: u32) -> (ee_sim::ids::UnitId, ee_sim::ids::UnitId) {
    use ee_sim::units::kinds::ObjectKind;
    use ee_sim::world::Unit;
    let mut root = Box::new(Unit::new(true));
    root.rts.object_kind = ObjectKind::ComplexUnit;
    root.rts.unit_id = parent;
    let (complex, _) = world.units_mut().insert(root, false);
    let mut child = Box::new(Unit::new(false));
    child.rts.object_kind = ObjectKind::Unit;
    child.rts.unit_id = part;
    child.unit.complex_unit = Some(complex);
    let (unit, _) = world.units_mut().insert(child, false);
    (unit, complex)
}

#[test]
fn garrison_uses_the_part_but_heal_and_conversion_follow_its_parent() {
    let mut f = Fake::default();
    run(&mut f, |h, world| {
        let (first, _) = unit_and_parent(world, 1, 25);
        let (picked, parent) = unit_and_parent(world, 0, 91);
        h.rec.o.first = Some(first);
        h.rec.o.picked = Some(picked);
        h.send_load_garrison(world);
        h.send_unload([7, -8], world);
        h.send_heal(world);
        h.send_convert(true, world);
        world.units_mut().remove(parent).unwrap();
        h.send_heal(world);
        h.send_convert(false, world);
        h.rec.o.first = None;
        h.send_load_garrison(world);
        h.send_unload([7, 8], world);
    });
    let unit = SavedUnitId::new;
    let orders = [
        hud_sends::load_garrison(unit(0), unit(25)),
        hud_sends::unload(unit(25), [7, -8]),
        hud_sends::heal(unit(91)),
        hud_sends::convert(unit(91), true),
    ];
    assert_eq!(f.calls(), orders.map(|order| format!("hud_send({order:?})")).join("\n"));
}
