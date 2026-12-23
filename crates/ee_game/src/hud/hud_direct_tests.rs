use super::*;

/// The `n`th string of the language table: its id and text.
fn present(n: usize) -> (u16, &'static str) {
    (0..=u16::MAX).filter_map(|i| ee_base::util::strings::resource_string(i).map(|t| (i, t))).nth(n).unwrap()
}

#[test]
fn atoi_is_the_crt_s() {
    assert_eq!(atoi(b"42"), 42);
    assert_eq!(atoi(b"  -17x"), -17);
    assert_eq!(atoi(b"+8"), 8);
    assert_eq!(atoi(b"\t\n 3 4"), 3);
    assert_eq!(atoi(b""), 0);
    assert_eq!(atoi(b"abc"), 0);
    assert_eq!(atoi(b"2147483648"), i32::MIN);
    assert_eq!(atoi(b"-"), 0);
}

#[test]
fn strings_differ_as_platmbscmp() {
    let differs = |a: &[u8], b: &[u8]| ee_base::ustring::compare(a, b).is_ne();
    assert!(!differs(b"abc", b"abc"));
    assert!(differs(b"abc", b"abd"));
    assert!(differs(b"", b"a"));
    // the comparison stops at a NUL, as the C strings did
    assert!(!differs(b"ab\0c", b"ab"));
}

#[test]
fn resource_strings_are_the_table_s() {
    let (id, text) = present(0);
    assert_eq!(resource_string(id as i64), Some(text.as_bytes()));
    // the id is cut to 16 bits, as GetString's (uint16_t) cast
    assert_eq!(resource_string(id as i64 + 0x10000), resource_string(id as i64));
    let missing = (0..=u16::MAX).find(|&i| ee_base::util::strings::resource_string(i).is_none()).unwrap();
    assert_eq!(resource_string(missing as i64), None);
}

#[test]
fn wide_strings_read_and_assign_in_place() {
    let mut text = CallText::default();
    assert!(text.bytes().is_empty());
    text.assign_bytes(b"hello");
    assert_eq!(text.bytes(), b"hello");
    text.with_wide(|wide| {
        wide.assign_bytes(b"bye\0rest");
        assert_eq!(wide.char_count(), 3);
    });
    assert_eq!(text.bytes(), b"bye");
}

fn head<'a>(scope: &'a crate::sim_world::WorldScope, text: &str) -> FormCallHead<'a> {
    let mut call = FormCallHead::new(scope);
    call.text.assign_bytes(text.as_bytes());
    call
}

#[test]
fn call_text_is_copied_before_the_next_operation() {
    let scope = crate::sim_world::WorldScope::read();
    let mut h = head(&scope, "first");
    let line = h.text.bytes().to_vec();
    h.text.assign_bytes(b"second\0ignored");
    assert_eq!(line, b"first");
    assert_eq!(h.text.bytes(), b"second");
}

#[test]
fn cursor_snapshot_preserves_the_previous_target() {
    let token = ee_sim::world::WorldRead::unpublished_for(crate::sim_world::cell());
    let mut read = EeScreensCursorRead::empty(&token);
    let previous = read.target;
    let target = Some(ee_sim::ids::UnitId::from_parts(1, 1));
    read.target = target;
    assert!(previous.is_none());
    assert_eq!(read.target, target);
}

#[test]
fn nested_form_actions_own_independent_buffers() {
    let scope = crate::sim_world::WorldScope::read();
    let mut outer = head(&scope, "first");
    {
        let scope = crate::sim_world::WorldScope::read();
        let mut inner = head(&scope, "second");
        let replacement = "abc".repeat(512);
        inner.text.with_wide(|text| text.assign_bytes(replacement.as_bytes()));
        assert_eq!(outer.text.bytes(), b"first");
        assert_eq!(inner.text.bytes(), replacement.as_bytes());
    }
    outer.text.assign_bytes(b"new text");
    assert_eq!(outer.text.bytes(), b"new text");
}

#[test]
fn a_missing_string_keeps_the_held_text() {
    let scope = crate::sim_world::WorldScope::read();
    let mut h = head(&scope, "kept");
    let missing = (0..=u16::MAX).find(|&i| ee_base::util::strings::resource_string(i).is_none()).unwrap();
    hold_string(&mut h, missing.into());
    assert_eq!(h.text.bytes(), b"kept");
    let (id, text) = present(1);
    hold_string(&mut h, id.into());
    assert_eq!(h.text.bytes(), text.as_bytes());
}

#[test]
fn the_controls_answer_nothing_without_a_form() {
    let world = &mut ee_sim::World::new();
    let scope = crate::sim_world::WorldScope::read();
    let mut call = head(&scope, "");
    let mut fake = crate::ui_host::game_cpp::Fake::default();
    use crate::hud::main_form::{FormHost, HudControl};
    use crate::input::mouse_modes::MouseHost;
    let h = &mut crate::hud::main_form_calls::Host { c: &mut fake, rec: &mut call };
    assert_eq!(h.label_number(HudControl::Resource(crate::hud::resource::Resource::Food)), 0);
    assert!(!h.label_differs(HudControl::Population));
    assert!(!h.has_message_text() && !h.has_message_portrait());
    assert!(!h.mouse_captured() && !h.mode_captured());
    assert!(!h.is_visible());
    assert_eq!(h.base_copy_data(), 0);
    assert!(!h.has_player(world));
    assert!(fake.log.is_empty());
}

#[test]
fn the_status_box_starts_with_no_assigned_attribute_slots() {
    let fields = crate::hud::main_form_fields::EeScreensStatusBoxFields::default();
    assert_eq!(fields.icons, [None; 14]);
    assert_eq!((fields.armor_icon_count, fields.icon_count), (0, 0));
    assert!(!fields.resource_shown);
}

#[test]
fn replacing_a_group_preserves_only_in_flight_status_updates() {
    use crate::hud::main_form_fields::EEUIFMGMainGroup;
    let owner = crate::ui_runtime::world_form::FormKey::from_word(1).unwrap();
    let make_group = || Box::new(EEUIFMGMainGroup { fields: Default::default(), owner, status: Default::default() });
    let mut group = make_group();
    let previous = std::rc::Rc::downgrade(&group.status);
    let mut fill = BoxCallHead::default();
    fill.o.mBox = group.status.clone();
    fill.edit_fields(|fields| fields.icons[2] = Some(4));
    let mut refresh = BoxCallHead::default();
    refresh.o.mBox = group.status.clone();
    drop(fill);
    group = make_group();
    assert_eq!(refresh.fields().icons[2], Some(4));
    assert_eq!(group.status.borrow().icons[2], None);
    drop(refresh);
    assert!(previous.upgrade().is_none());
}

#[test]
fn the_status_box_keeps_its_two_counts() {
    use crate::hud::status_box::IconCount;
    let mut call = BoxCallHead::default();
    call.text.assign_bytes(b"x\0ignored");
    assert_eq!(call.text.bytes(), b"x");
    call.set_count(IconCount::All, 5);
    call.set_count(IconCount::Armor, 7);
    assert_eq!((call.count(IconCount::All), call.count(IconCount::Armor)), (5, 7));
    assert_eq!((call.fields().icon_count, call.fields().armor_icon_count), (5, 7));
}

#[test]
fn the_main_game_events_use_the_form_record() {
    use crate::hud::main_form::MainPanel;
    use crate::hud::main_form_fields::*;
    let form = crate::ui_runtime::world_form::register_hud(
        crate::ui_runtime::world_form::FormSpec { form_id: crate::iced_ui::FORM_MAIN_GAME, ..Default::default() },
        crate::sim_world::cell(),
        Default::default(),
    );
    let key = Some(form);
    with_fields(key, |fields| fields.mUIState = MouseMode::Wall);
    assert_eq!(ui_state(key), MouseMode::Wall);
    lock_cursor(key, true);
    set_main_panel(key, MainPanel::Statistics);
    assert_eq!(with_fields(key, |f| (f.mIsCursorLocked, f.mCurrentGroup)), Some((true, MainPanel::Statistics)));
    lock_cursor(key, false);
    assert_eq!(with_fields(key, |f| f.mIsCursorLocked), Some(false));
    // no form: nothing is read or written
    assert_eq!(ui_state(None), MouseMode::Normal);
    lock_cursor(None, true);
    set_main_panel(None, MainPanel::Unit);
    assert_eq!(with_fields(key, |f| (f.mIsCursorLocked, f.mCurrentGroup)), Some((false, MainPanel::Statistics)));
    crate::ui_runtime::world_form::get(form).unwrap().unregister();
    assert_eq!(ui_state(key), MouseMode::Normal);
}

/// One pass of the mouse in `mode` on the main form `form`, with a building selected: whether the mode ended.
fn mode_ends(form: crate::ui_runtime::world_form::FormKey, mode: MouseMode, shift: bool, click: bool) -> bool {
    let scope = crate::sim_world::WorldScope::read();
    let mut call = head(&scope, "");
    call.o.mForm = Some(form);
    let mut fake = crate::ui_host::game_cpp::Fake::default();
    fake.answer("view_contains", &[1])
        .answer("map_shift_value", &[shift.into()])
        .answer("mouse_left_just_pressed", &[click.into()])
        .answer("mf_first_selected", &[1]);
    let h = &mut crate::hud::main_form_calls::Host { c: &mut fake, rec: &mut call };
    crate::input::mouse_modes::mouse(h, mode, [100.0, 80.0], &mut ee_sim::World::new());
    fake.calls().contains("mf_set_ui_state")
}

#[test]
fn an_order_with_shift_held_does_not_reach_the_next_game() {
    let game = || {
        crate::ui_runtime::world_form::register_hud(
            crate::ui_runtime::world_form::FormSpec { form_id: crate::iced_ui::FORM_MAIN_GAME, ..Default::default() },
            crate::sim_world::cell(),
            Default::default(),
        )
    };
    let end = |form| crate::ui_runtime::world_form::get(form).unwrap().unregister();
    for mode in [MouseMode::FighterRally, MouseMode::Rally] {
        // within a game: the order with Shift keeps the mode, letting go of Shift ends it, once
        let first = game();
        assert!(!mode_ends(first, mode, true, true), "{mode:?}: an order with Shift held");
        assert!(mode_ends(first, mode, false, false), "{mode:?}: Shift let go");
        assert!(!mode_ends(first, mode, false, false), "{mode:?}: chosen again");
        // the game ends while Shift is still held
        assert!(!mode_ends(first, mode, true, true));
        end(first);
        let next = game();
        assert!(!mode_ends(next, mode, false, false), "{mode:?}: the next game's first");
        end(next);
    }
}
