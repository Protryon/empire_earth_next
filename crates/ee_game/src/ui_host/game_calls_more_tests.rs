//! game_calls_more.rs over the recording fake: each moved case's C++ calls, in the C++ case's order.

use super::*;
use crate::ui_host::game_cpp::Fake;

const FORM: usize = 0x100;

fn run(f: &mut Fake, op: u32, a: u32, b: u32, c: u32, d: u32, sim_world: &mut ee_sim::World) -> Option<u32> {
    call(f, FormKey::from_word(FORM), op, a, b, c, d, sim_world, crate::sim_world::cell())
}

#[test]
fn not_here() {
    let sim_world = &mut ee_sim::World::new();
    let mut f = Fake::default();
    assert_eq!(run(&mut f, 0xdead_beef, 0, 0, 0, 0, sim_world), None);
}

#[test]
fn the_hot_keys_and_chat() {
    let sim_world = &mut ee_sim::World::new();
    let mut f = Fake::default();
    let camera = ee_render::camera::GameCamera::default();
    camera.set_following(true);
    center(&mut f, &camera, [0., 2., 3.], sim_world, crate::sim_world::cell());
    assert_eq!(f.calls(), "camera_set_changed()\ncamera_set_location(0.0, 2.0, 3.0, false, true)");
    assert!(!camera.following());
    let mut f = Fake::default();
    f.answer("hot_key_new", &[7]).answer("screen_event_new", &[8]);
    replay_chat_keys(&mut f, FormKey::from_word(FORM), 0x33);
    assert_eq!(
        f.calls(),
        "hot_key_new()\nscreen_event_new(Screen(Numbered(51)))\nhot_key_set_key(7, 28)\nhot_key_set_just_pressed(7, Some(Numbered(8)))\n\
         chat_set_enter_trigger(Some(FormKey(256)), Some(Numbered(8)))\nform_add_hot_key(Some(FormKey(256)), 7)\nhot_key_delete(7)"
    );
}

#[test]
fn the_main_game() {
    let sim_world = &mut ee_sim::World::new();
    let mut f = Fake::default();
    f.answer("spec_new", &[9]).answer("spec_fopen_append", &[0]);
    assert_eq!(run(&mut f, EE_SCREENS_GAME_MG_DUMP_MEDIA, 1, 1, 0, 0, sim_world), Some(0));
    assert_eq!(
        f.calls(),
        "spec_new()\nspec_set_volume_startup(FileHandle(9))\nspec_set_directory_startup(FileHandle(9), \"\")\n\
         spec_set_file(FileHandle(9), \"Media Dump.txt\")\nspec_delete_file(FileHandle(9))\nspec_create(FileHandle(9))\nspec_fopen_append(FileHandle(9))\n\
         add_chat_log(\"Dumped Media Information.\", 0)\nworld_dump_media(FileHandle(9), true)\nspec_close(FileHandle(9))\nspec_delete(FileHandle(9))"
    );
    let mut f = Fake::default();
    f.answer("spec_fopen_append", &[5]);
    assert_eq!(run(&mut f, EE_SCREENS_GAME_MG_DUMP_MEDIA, 0, 0, 0, 0, sim_world), Some(5));
    assert!(f.calls().ends_with("spec_fopen_append(FileHandle(0))\nspec_delete(FileHandle(0))"));
    let mut f = Fake::default();
    f.answer("post_enter_scenario_editor", &[6]);
    assert_eq!(run(&mut f, EE_SCREENS_GAME_MG_TO_EDITOR, 0, 0, 0, 0, sim_world), Some(6));
    assert_eq!(
        f.calls(),
        "sc_mg_clear_ghosts(Some(FormKey(256)))\n\
         world_move_player_to_editor()\nphysics_post(1026)\npost_enter_scenario_editor()\npost_pause_information(true)"
    );
    let mut f = Fake::default();
    f.text("saved_game_extension", b".sav");
    run(&mut f, EE_SCREENS_GAME_MG_QUICK_SAVE, 0, 0, 0, 0, sim_world);
    assert_eq!(
        f.log[2..],
        [
            "settings_set_last_quick_save(\"QuickSave    0.01.00 - 00h.00m.00s.sav\")",
            "preferences_save()",
            "send_save_to_all(\"QuickSave    0.01.00 - 00h.00m.00s.sav\")"
        ]
    );
    let mut f = Fake::default();
    f.answer("current_lead_unit", &[55]);
    run(&mut f, EE_SCREENS_GAME_MG_FOLLOW_LEAD, 0, 0, 0, 0, sim_world);
    assert_eq!(f.calls(), "current_lead_unit()\ncamera_follow(Some(UnitHandle(55)), false)\ncamera_set_changed()");
    let mut f = Fake::default();
    f.answer("main_group_selected_unit", &[5]).answer("unit_has_complex", &[1]);
    f.answer("unit_class_command", &[12]);
    assert_eq!(run(&mut f, EE_SCREENS_GAME_MG_SELECTED_COMMAND, 2, 0, 0, 0, sim_world), Some(12));
    let mut f = Fake::default();
    f.answer("main_group_selected_unit", &[5]);
    assert_eq!(run(&mut f, EE_SCREENS_GAME_MG_SELECTED_COMMAND, 2, 0, 0, 0, sim_world), Some(0));
    assert_eq!(f.calls(), "main_group_selected_unit()\nunit_has_complex(UnitHandle(5))");
    let mut f = Fake::default();
    run(&mut f, EE_SCREENS_GAME_MG_SET_FORMATION, 3, 0, 0, 0, sim_world);
    let calls = f.calls();
    let (sent, pending) = calls
        .split_once(
            "\nmain_form_group_disable(8)\nmain_form_background_visible(152, false)\nselected_group_take_formation(",
        )
        .expect("post before closing the menu and handing off the formation");
    assert_eq!(sent.strip_prefix("send_change_formation("), Some(pending));
    assert!(pending.contains("mType: 3,"));
    assert!(pending.contains("references: 1"));
    let mut f = Fake::default();
    run(&mut f, EE_SCREENS_GAME_MG_SHIFT, 1, 0, 0, 0, sim_world);
    run(&mut f, EE_SCREENS_GAME_MG_SHIFT, 0, 0, 0, 0, sim_world);
    assert_eq!(f.calls(), "send_enter_shift()\nsend_exit_shift()");
}

#[test]
fn diplomacy_controls_do_not_reach_the_game_shims() {
    let sim_world = &mut ee_sim::World::new();
    let mut f = Fake::default();
    // Former diplomacy paint, disable and number reads.
    for op in (0x273..=0x278).chain([0x12e]) {
        assert_eq!(run(&mut f, op, 2, 3, 1, 0, sim_world), None);
    }
    assert!(f.log.is_empty());
}

#[test]
fn the_post_game() {
    let sim_world = &mut ee_sim::World::new();
    let mut f = Fake::default();
    f.answer("pgs_campaign_is_demo", &[1]);
    run(&mut f, EE_SCREENS_GAME_PGS_CAMPAIGN_SETUP, 0, 0, 0, 0, sim_world);
    assert_eq!(
        f.calls(),
        "pgs_campaign_first_from_civ()\npgs_campaign_description()\npgs_campaign_is_demo()\npgs_campaign_set_all_open(true)"
    );
    let mut f = Fake::default();
    f.answer("lobby_net", &[0, 1]);
    run(&mut f, EE_SCREENS_GAME_PGS_REJOIN, 0, 0, 0, 0, sim_world);
    run(&mut f, EE_SCREENS_GAME_PGS_REJOIN, 0, 0, 0, 0, sim_world);
    assert_eq!(f.calls(), "lobby_net()\nlobby_net()\nlobby_rejoin_room(false)");
}

#[test]
fn the_civ_choice() {
    let sim_world = &mut ee_sim::World::new();
    let mut f = Fake::default();
    f.answer("civ_request_new", &[5]);
    run(&mut f, EE_SCREENS_GAME_PDCS_REQUEST, 0, 0, 0, 0, sim_world);
    assert_eq!(
        f.calls(),
        "civ_request_new(\"\", [])\ncomms_multiplayer()\nciv_request_execute(5)\nmessage_dereference(5)"
    );
    let mut f = Fake::default();
    f.answer("civ_request_new", &[5]).answer("comms_multiplayer", &[1]);
    run(&mut f, EE_SCREENS_GAME_PDCS_REQUEST, 0, 0, 0, 0, sim_world);
    assert_eq!(f.calls(), "civ_request_new(\"\", [])\ncomms_multiplayer()\nsend_to_server(5)");
}

#[test]
fn the_lobby_copy() {
    let sim_world = &mut ee_sim::World::new();
    let mut f = Fake::default();
    run(&mut f, EE_SCREENS_GAME_LE_RANDOM_MAP_OPTIONS, 0, 0, 0, 0, sim_world);
    assert_eq!(
        f.calls(),
        "lobby_copy_exists()\nlobby_copy_new()\nlobby_copy_from_options()\nlobby_copy_clear_load_type()\n\
         options_from_lobby_copy()"
    );
}

#[test]
fn the_briefing_blinks_with_its_alert() {
    for blinking in [true, false] {
        let mut f = Fake::default();
        f.answer("sci_main_form", &[96]);
        blink_briefing(&mut f, blinking);
        assert_eq!(
            f.calls(),
            format!(
                "sci_main_form()\nsci_set_info_blinking(Some(FormKey(96)), {blinking})\nhud_blink(109, {blinking})\n\
                 hud_visible(235, {blinking})\nhud_blink(235, {blinking})"
            )
        );
    }
    let mut f = Fake::default();
    blink_briefing(&mut f, true);
    assert_eq!(f.calls(), "sci_main_form()\nsci_set_info_blinking(None, true)");
}
