//! ui_manager_calls.rs over the recording fake: each moved case's and member's C++ calls, in the C++ order.

use super::*;
use crate::ui_host::game_cpp::Fake;

fn manager(value: usize) -> ManagerKey {
    ee_data::keys::IssuedKey::from_issued(core::num::NonZeroUsize::new(value).unwrap())
}

/// The shims' calls of one host method.
fn calls(f: &mut Fake, act: impl FnOnce(&mut ManagerCall<Fake>, &mut World)) -> String {
    act(&mut ManagerCall::new(f, manager(0x30), crate::sim_world::cell()), &mut World::new());
    f.calls()
}

#[test]
fn the_constructors_calls() {
    assert_eq!(
        calls(&mut Fake::default(), |call, world| construct(call, world)),
        "um_load_database(ManagerKey(48))\num_attach_forms()\num_music()"
    );
}

#[test]
fn the_editor_start() {
    let mut f = Fake::default();
    f.answer("comms_present", &[1, 0]);
    assert_eq!(
        calls(&mut f, |call, _| {
            call.replace_server();
            call.replace_server();
        }),
        "comms_present()\ncomms_delete()\num_new_server()\nserver_start_threads()\nserver_clear_load_responses()\n\
         comms_present()\num_new_server()\nserver_start_threads()\nserver_clear_load_responses()"
    );
    let mut f = Fake::default();
    f.text("um_player_name", b"Computer").answer("sbt_world_long", &[5]);
    let player =
        EditorPlayer { seat: ee_sim::ids::LobbySeat::from_index(3).unwrap(), human: false, starting_citizens: 5 };
    assert_eq!(
        calls(&mut f, |call, world| {
            call.enter_editor(world);
            call.set_default_options(world);
            call.load_name(EditorName::Computer);
            call.start_loading();
            assert_eq!(call.starting_citizens(), 5);
            call.set_player(player, world);
        }),
        format!(
            "um_set_in_editor(ManagerKey(48))\n\
             um_clear_multiplayer()\nlobby_set_map_size(1)\nlobby_set_load_type(3)\nlobby_set_epoch_prehistoric()\n\
             lobby_set_variant(0)\num_player_name(30241, out)\nserver_stop_ping()\nserver_set_load_state(true)\n\
             comms_start_loading()\nsbt_world_long({})\nlobby_player_reset(LobbySeat(3))\nlobby_player_set_type(LobbySeat(3), Computer)\n\
             lobby_player_set_name(LobbySeat(3), \"Computer\")\nlobby_player_set_slot(LobbySeat(3), 3)\nlobby_player_set_color(LobbySeat(3), 3)\n\
             lobby_player_set_citizens(LobbySeat(3), 5)\nlobby_player_set_local(LobbySeat(3), false)\nlobby_player_set_ready(LobbySeat(3), true)",
            EEWorldConstant::kWorldStartingCitizensDefault as i64
        )
    );
}

#[test]
fn manager_names_are_local_to_one_editor_start() {
    let mut f = Fake::default();
    f.text("um_player_name", b"Human").text("um_player_name", b"AI");
    let mut call = ManagerCall::new(&mut f, manager(0x30), crate::sim_world::cell());
    call.load_name(EditorName::Human);
    call.load_name(EditorName::Computer);
    assert_eq!(call.names, [b"Human".to_vec(), b"AI".to_vec()]);
    let fresh = ManagerCall::new(&mut f, manager(0x30), crate::sim_world::cell());
    assert!(fresh.names.iter().all(Vec::is_empty));
}

#[test]
fn the_editor_shell_is_created_on_demand_outside_the_database() {
    let sim_world = &mut ee_sim::World::new();
    let mut f = Fake::default();
    f.answer("um_editor_form", &[0, 8]);
    create_editor(&mut f, manager(1), sim_world);
    create_editor(&mut f, manager(1), sim_world);
    delete_editor(&mut f, manager(1), sim_world);
    assert_eq!(
        f.calls(),
        "um_editor_form(ManagerKey(1))\num_new_editor(ManagerKey(1))\num_editor_form(ManagerKey(1))\num_delete_editor(ManagerKey(1))\num_clear_editor(ManagerKey(1))"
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
fn lobby_forms_are_skipped_including_the_game_return_form() {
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
fn every_retail_hud_slot_is_owned_by_the_model() {
    let db = crate::iced_ui::ui_db::UiDb::repo();
    let mut count = 0;
    for control in db.controls_of(crate::iced_ui::FORM_MAIN_GAME) {
        assert!(crate::iced_ui::hud_model::owns_control(control.form_index), "unmapped HUD slot {control:?}");
        count += 1;
    }
    assert!(count > 0);
}
