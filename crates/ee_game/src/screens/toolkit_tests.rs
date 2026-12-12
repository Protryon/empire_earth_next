use super::*;
use crate::screens::save_load::EE_SCREENS_OP_POST_EVENT;
use core::ptr::null_mut;
use ee_ui::formobj::{ee_ui_form_free, ee_ui_form_new};

thread_local! {
    /// The events the tests' helper made and the reference changes it saw: (op, event, code).
    pub(super) static EVENTS: core::cell::RefCell<Vec<(u32, usize, u32)>> = const { core::cell::RefCell::new(Vec::new()) };
}

/// The host's event helper in the tests: events numbered from 0x9000 by code, every op recorded.
pub(super) fn event_op(o: u32, event: *mut c_void, code: u32) -> *mut c_void {
    let made = if o == 0 && code != 0 { (0x9000 + code as usize) as *mut c_void } else { core::ptr::null_mut() };
    EVENTS.with(|e| e.borrow_mut().push((o, if o == 0 { made as usize } else { event as usize }, code)));
    made
}

fn op(form: *mut c_void, entity: *mut c_void, o: u32, a: u32, b: u32, c: u32) -> Option<u32> {
    super::op(form, entity, o, a, b, c, 0)
}

fn p(v: usize) -> *mut c_void {
    v as *mut c_void
}

#[test]
fn retired_settings_operations_stay_out_of_the_toolkit() {
    // Range get/set, list selection, mouse release, entity id and the slider label.
    for o in [0x126, 0x127, 0x12a, 0x12c, 0x12d, 0x12f, 0x132] {
        assert_eq!(op(null_mut(), null_mut(), o, 1, 2, 3), None, "{o:#x}");
    }
}

#[test]
fn debug_sound_has_no_toolkit_slider_or_label_operations() {
    for o in [0x2bb, 0x128] {
        assert_eq!(op(null_mut(), null_mut(), o, 0, 0, 0), None, "{o:#x}");
    }
}

#[test]
fn the_game_ops_go_to_the_host() {
    for o in [EE_SCREENS_OP_POST_EVENT, 0, 0xffff_ffff] {
        assert_eq!(op(p(0x6100), p(0x6200), o, 1, 2, 3), None, "{o:#x}");
    }
    // The model-backed lobby checks its screen stack without consulting the toolkit.
    let visible = crate::screens::lobby_form::EE_SCREENS_OP_LE_FORM_VISIBLE;
    assert_eq!(op(null_mut(), null_mut(), visible, crate::iced_ui::FORM_RANDOM_MAP, 0, 0), None);
}

#[test]
fn checkbox_and_radio_operations_are_model_only() {
    for o in [EE_SCREENS_OP_CHECKBOX, EE_SCREENS_OP_SET_CHECKBOX, EE_SCREENS_OP_RADIO, EE_SCREENS_OP_CHECK_RADIO] {
        assert_eq!(op(p(0x6300), p(0x6400), o, 1, 1, 1), None, "{o:#x}");
    }
}

#[test]
fn unknown_controls_answer_as_missing_ones() {
    let f = p(0x6300);
    assert_eq!(op(f, p(0x6400), EE_SCREENS_OP_PUSH, 1, 1, 1), Some(0));
    for o in [0x182, 0x183, 0x184] {
        assert_eq!(op(f, null_mut(), o, 1, 0, 0), None);
    }
    // no current form and no such form: equal, as the C++'s two NULLs
    assert_eq!(op(f, null_mut(), EE_SCREENS_OP_CURRENT_FORM_IS, crate::iced_ui::FORM_MAIN_GAME, 0, 0), Some(1));
    // A model-backed screen never has a toolkit handle. An empty manager must not make it current.
    assert_eq!(op(f, null_mut(), EE_SCREENS_OP_CURRENT_FORM_IS, crate::iced_ui::FORM_PAUSE_MENU, 0, 0), Some(0));
}

unsafe fn quiet(_: *mut c_void, _: ee_ui::obj::EeUiOp, _: isize, _: isize, _: isize, _: isize, _: *mut f32) -> isize {
    0
}

#[test]
fn a_registered_form_answers_its_keyboard() {
    let cpp = p(0x6500);
    let form = ee_ui_form_new(cpp, Some(quiet), 2, 1, null_mut(), 12, false);
    assert_eq!(op(cpp, null_mut(), EE_SCREENS_OP_CH_KEYBOARD_CAPTURED, 0, 0, 0), Some(0));
    assert_eq!(op(cpp, null_mut(), EE_SCREENS_OP_CONTROL_ID, 1, 0, 0), None);
    ee_ui_form_free(&form);
}

fn events() -> Vec<(u32, usize, u32)> {
    EVENTS.with(|e| core::mem::take(&mut *e.borrow_mut()))
}

#[test]
fn model_screen_lifecycle_does_not_install_toolkit_events() {
    use crate::iced_ui::{
        FORM_CAMPAIGN, FORM_CAMPAIGN_SCENARIO, FORM_CUSTOM_CAMPAIGN, FORM_PAUSE_MENU, FORM_SINGLE_PLAYER,
    };
    events();
    for id in [FORM_SINGLE_PLAYER, FORM_CAMPAIGN, FORM_CUSTOM_CAMPAIGN, FORM_CAMPAIGN_SCENARIO, FORM_PAUSE_MENU] {
        for operation in [EE_SCREENS_OP_OPEN_EVENT, EE_SCREENS_OP_CLOSE_EVENT] {
            assert_eq!(op(null_mut(), null_mut(), operation, id, 5, 0), Some(0));
        }
        assert!(events().is_empty(), "unexpected toolkit events for form {id}");
    }
}

#[test]
fn the_event_group_makes_and_releases_its_events() {
    let f = p(0x6600);
    events();
    // an open event: made, handed to the form (none here), released
    assert_eq!(op(f, null_mut(), EE_SCREENS_OP_OPEN_EVENT, crate::iced_ui::FORM_MAIN_GAME, 5, 0), Some(0));
    assert_eq!(events(), vec![(0, 0x9005, 5), (2, 0x9005, 0)]);
    // Control events belong to screen models. Even a nonzero trigger must not allocate an event.
    for operation in [
        EE_SCREENS_OP_TRIGGER_HERE,
        EE_SCREENS_OP_TRIGGER,
        EE_SCREENS_OP_CONTROL_ID,
        EE_SCREENS_OP_ENTITY_INDEX,
        EE_SCREENS_OP_SHOW,
        EE_SCREENS_OP_CH_TABBED_TO,
        EE_SCREENS_OP_HOT_KEY,
        EE_SCREENS_OP_CH_HOT_KEY,
        crate::screens::main_game_options::EE_SCREENS_OP_GO_HOT_KEY,
        crate::screens::main_game_options::EE_SCREENS_OP_GO_REMOVE_HOT_KEYS,
        crate::screens::main_game_options::EE_SCREENS_OP_GO_STRING_ID,
    ] {
        assert_eq!(super::op(f, p(0x6400), operation, 1, 2, 3, 4), None, "{operation:#x}");
        assert!(events().is_empty());
    }
    // the grab on a form with no mouse move event: none saved, the grab's made and released, nothing at its end
    assert_eq!(op(f, null_mut(), EE_SCREENS_OP_CAM_GRAB_BEGIN, 1, 0, 0), Some(0));
    assert_eq!(
        events(),
        vec![
            (0, 0x9000 + EE_SCREENS_CAM_GRAB_EDITOR as usize, EE_SCREENS_CAM_GRAB_EDITOR),
            (2, 0x9000 + EE_SCREENS_CAM_GRAB_EDITOR as usize, 0)
        ]
    );
    assert_eq!(op(f, null_mut(), EE_SCREENS_OP_CAM_GRAB_END, 1, 0, 0), Some(0));
    release_grab(1);
    assert_eq!(events(), vec![]);
}
