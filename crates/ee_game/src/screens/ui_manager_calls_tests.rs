//! ui_manager_calls.rs over the recording fake: each moved case's and member's C++ calls, in the C++ order.

use super::*;
use crate::screens::game_cpp::Fake;

const CALL: usize = 0x30;

#[test]
fn not_moved_ops_go_to_the_host() {
    assert_eq!(call(&mut Fake::default(), CALL, EE_SCREENS_UM_OP_CITIZENS, 0, 0), None);
}

#[test]
fn the_editor_start_cases() {
    let mut f = Fake::default();
    f.answer("comms_present", &[1, 0]);
    call(&mut f, CALL, EE_SCREENS_UM_OP_NEW_SERVER, 0, 0);
    call(&mut f, CALL, EE_SCREENS_UM_OP_NEW_SERVER, 0, 0);
    assert_eq!(
        f.calls(),
        "comms_present()\ncomms_delete()\num_new_server()\nserver_start_threads()\nserver_clear_load_responses()\n\
         comms_present()\num_new_server()\nserver_start_threads()\nserver_clear_load_responses()"
    );
    let mut f = Fake::default();
    call(&mut f, CALL, EE_SCREENS_UM_OP_LOBBY_LOCK, 1, 0);
    call(&mut f, CALL, EE_SCREENS_UM_OP_LOBBY_LOCK, 0, 0);
    call(&mut f, CALL, EE_SCREENS_UM_OP_LOBBY_DEFAULTS, 0, 0);
    call(&mut f, CALL, EE_SCREENS_UM_OP_NAME, 1, 0);
    call(&mut f, CALL, EE_SCREENS_UM_OP_SERVER_LOAD, 0, 0);
    assert_eq!(
        f.calls(),
        "lobby_options_write_lock()\nlobby_options_write_unlock()\nlobby_set_map_size(1)\nlobby_set_load_type(3)\n\
         lobby_set_epoch_prehistoric()\nlobby_set_variant(0)\num_name_computer(48)\nserver_stop_ping()\n\
         server_set_load_state(true)\ncomms_start_loading()"
    );
    let p = EeScreensManagerPlayer {
        slot: 3,
        color: 4,
        kind: 0,
        starting_citizens: 5,
        is_local: 0,
        is_ready: 1,
        name: 1,
        reserved: 0,
    };
    let mut f = Fake::default();
    call(&mut f, CALL, EE_SCREENS_UM_OP_SET_PLAYER, 0, &p as *const EeScreensManagerPlayer as i64);
    assert_eq!(
        f.calls(),
        "lobby_player_reset(3)\nlobby_player_set_type(3, 0)\num_lobby_player_set_name(48, 3, 1)\n\
         lobby_player_set_slot(3, 3)\nlobby_player_set_color(3, 4)\nlobby_player_set_citizens(3, 5)\n\
         lobby_player_set_local(3, false)\nlobby_player_set_ready(3, true)"
    );
}

#[test]
fn the_event_factories() {
    let mut f = Fake::default();
    for id in [15, 0xffff_ff00] {
        assert_eq!(game_event(&mut f, id), 0);
    }
    assert_eq!(game_event(&mut f, EE_SCREENS_UMC_WNS_CANCEL), 0);
    assert!(f.log.is_empty());
    f.answer("um_new_load_unit", &[6]);
    assert_eq!(game_event(&mut f, 27), 6);
}

#[test]
fn toolkit_events_match_remaining_database_controls() {
    use crate::screens::factories::{control_event_for, toolkit_control_event_for};

    let db = crate::iced_ui::ui_db::UiDb::repo();
    for control in db.controls() {
        let form = control.form;
        for event in db.control_events_at(form, control.form_index) {
            let id = event.event_id;
            let expected =
                if crate::iced_ui::creates_toolkit_form(form) { control_event_for(id, false, false) } else { 0 };
            assert_eq!(toolkit_control_event_for(id), expected, "form {form}, event {id}");
        }
    }
}

#[test]
fn the_editor_shell_is_created_on_demand_outside_the_database() {
    let mut f = Fake::default();
    f.answer("um_editor_form", &[0, 8]);
    create_editor(&mut f, 1);
    create_editor(&mut f, 1);
    delete_editor(&mut f, 1);
    assert_eq!(
        f.calls(),
        "um_editor_form(1)\num_new_editor(1)\num_editor_form(1)\num_delete_editor(1)\num_clear_editor(1)"
    );
}

// The former base-factory test used a synthetic extension form (900). No such form
// is constructed by the game. Only the gameplay HUD consumes a database record.
#[test]
fn only_the_hud_uses_a_database_layout() {
    assert_eq!(EE_SCREENS_UMC_FORM_MAIN_GAME, crate::iced_ui::FORM_MAIN_GAME);
    assert!(crate::iced_ui::creates_toolkit_form(EE_SCREENS_UMC_FORM_MAIN_GAME));
    assert!(crate::iced_ui::creates_toolkit_form(crate::iced_ui::FORM_SCENARIO_EDITOR));
    assert!(!crate::iced_ui::creates_toolkit_form(900));
    assert!(!crate::iced_ui::creates_toolkit_control(900, 0));
}

#[test]
fn retired_test_campaign_and_demo_forms_have_no_runtime_owner() {
    let db = crate::iced_ui::ui_db::UiDb::repo();
    for id in [2, 10, 14, 39] {
        assert!(!crate::iced_ui::creates_toolkit_form(id));
        assert!(crate::iced_ui::nav::model_backed(id).is_none());
        for control in db.controls_of(id) {
            assert!(db.control_events_at(id, control.form_index).next().is_none());
        }
    }
}

#[test]
fn won_forms_are_skipped_including_the_game_return_form() {
    for id in [21, 30, 31, 32, 36, 37, 38] {
        assert!(!crate::iced_ui::creates_toolkit_form(id));
        assert!(!crate::iced_ui::creates_toolkit_control(id, 0));
    }
    let db = crate::iced_ui::ui_db::UiDb::repo();
    assert!(db.controls_of(30).any(|c| c.form_index == 29));
    assert!(db
        .controls()
        .iter()
        .all(|c| c.form == 11 || !crate::iced_ui::creates_toolkit_control(c.form, c.form_index)));
}

#[test]
fn retired_database_factories_have_no_toolkit_owners() {
    use ee_base::plat_ui::control::UIDbControlType as T;

    let db = crate::iced_ui::ui_db::UiDb::repo();
    let retired = [
        T::kDbControlCheckBox as u32,
        T::kDbControlRadioButton as u32,
        T::kDbControlRadioTab as u32,
        T::kDbControlNumberMultiLineEditBox as u32,
        T::kDbControlNumberEditBox as u32,
        T::kDbControlMultiLineEditBox as u32,
        T::kDbControlEditBox as u32,
        T::kDbControlListBox as u32,
        T::kDbControlAutoSelectListBox as u32,
        T::kDbControlFileComboBox as u32,
        T::kDbControlFileListBox as u32,
        T::kDbControlStatusBar as u32,
        T::kDbControlHorizontalScrollBar as u32,
        T::kDbControlVerticalScrollBar as u32,
        T::kDbControlHorizontalSlider as u32,
        T::kDbControlVerticalSlider as u32,
        EE_SCREENS_UMC_WON_STAT_BOX,
        EE_SCREENS_UMC_WON_ROOMS_BOX,
        EE_SCREENS_UMC_WON_GAMES_BOX,
        EE_SCREENS_UMC_PING,
        EE_SCREENS_UMC_PGS_LINE_GRAPH,
        EE_SCREENS_UMC_SAVED_GROUP,
        EE_SCREENS_UMC_MAIN_GAME_STATUS_BAR,
        EE_SCREENS_UMC_PORTRAIT,
        EE_SCREENS_UMC_ATTRIBUTE,
        EE_SCREENS_UMC_ERROR_LOG,
        EE_SCREENS_UMC_STATUS_BUTTON,
        EE_SCREENS_UMC_CHAT_LINE,
    ];
    for control in db.controls() {
        if retired.contains(&control.control_type) {
            assert!(
                !crate::iced_ui::creates_toolkit_control(control.form, control.form_index),
                "toolkit still needs {control:?}"
            );
        }
    }
}

#[test]
fn retired_and_model_backed_forms_skip_control_layout() {
    for id in [0, 2, 3, 4, 10, 14, 25, 26, 39, 900] {
        let mut f = Fake::default();
        f.answer("ct_form_id", &[id]);
        assert_eq!(create_control(&mut f, 1, 2), 0);
        assert_eq!(f.calls(), "ct_form_id(2)");
    }
    let mut f = Fake::default();
    f.answer("ct_form_id", &[11]);
    assert_eq!(create_control(&mut f, 1, 2), 0);
    assert_eq!(f.calls(), "ct_form_id(2)\num_form_by_id(1, 11)");
}

#[test]
fn the_user_defined_controls() {
    let mut f = Fake::default();
    f.answer("ct_form_id", &[11])
        .answer("um_form_by_id", &[6])
        .answer("um_window_width", &[800])
        .answer("um_window_height", &[600]);
    f.answer("ct_type", &[EE_SCREENS_UMC_MINI_MAP as i64]).answer("ct_new_mini_map", &[20]);
    assert_eq!(create_control(&mut f, 1, 2), 20);
    assert_eq!(
        f.calls(),
        "ct_form_id(2)\num_form_by_id(1, 11)\num_window_width(1)\num_window_height(1)\nform_exclusive_coords(6)\n\
         um_parent_set(0.0, 0.0, 799.0, 599.0)\nct_layout_rectangle(2, 6)\nct_strings(1, 2)\nct_type(2)\n\
         ct_new_mini_map(2, 6)\num_strings_clear()"
    );
    for kind in [
        EE_SCREENS_UMC_PGS_LINE_GRAPH,
        EE_SCREENS_UMC_PING,
        EE_SCREENS_UMC_SAVED_GROUP,
        EE_SCREENS_UMC_MAIN_GAME_STATUS_BAR,
        EE_SCREENS_UMC_PORTRAIT,
        EE_SCREENS_UMC_ATTRIBUTE,
        EE_SCREENS_UMC_ERROR_LOG,
        EE_SCREENS_UMC_STATUS_BUTTON,
        EE_SCREENS_UMC_CHAT_LINE,
    ] {
        let mut f = Fake::default();
        f.answer("ct_form_id", &[11])
            .answer("um_form_by_id", &[6])
            .answer("form_exclusive_coords", &[1])
            .answer("ct_type", &[kind as i64]);
        assert_eq!(create_control(&mut f, 1, 2), 0);
        assert!(f.calls().contains("um_parent_set(0.0, 0.0, 0.0, 0.0)\n"));
        assert!(f.calls().ends_with("ct_type(2)\num_strings_clear()"));
    }
    let mut f = Fake::default();
    f.answer("ct_form_id", &[11]).answer("um_form_by_id", &[6]);
    f.answer("ct_type", &[0]);
    assert_eq!(create_control(&mut f, 1, 2), 0);
}
