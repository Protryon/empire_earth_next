//! The game starts' live host over the recording fake: each call's C++ calls, in the C++ order.

use super::*;
use crate::ui_host::game_cpp::Fake;

/// The calls `ask` makes on a host over `fake`, and its answer.
fn asked<R>(mut fake: Fake, ask: impl FnOnce(&mut GameHost<'_, Fake>, &mut World) -> R) -> (R, String) {
    let ui = EeScreensUserInterfaceFields::default();
    let answer = ask(&mut GameHost { c: &mut fake, ui: &ui }, &mut World::new());
    (answer, fake.calls())
}

fn calls(ask: impl FnOnce(&mut GameHost<'_, Fake>, &mut World)) -> String {
    asked(Fake::default(), ask).1
}

#[test]
fn a_player_is_restarted() {
    assert_eq!(calls(|h, w| h.assign_herds(2, w)), "player_register_herds(2)\nplayer_assign_herds(2)");
    assert_eq!(calls(|h, w| h.assign_towns(2, w)), "player_register_towns(2)\nplayer_assign_towns(2)");
    assert_eq!(calls(|h, w| h.rebuild_continents(w)), "ug_continents_clear()\nug_continents_build()");
    // an empty world has no player
    assert_eq!(asked(Fake::default(), |h, w| (h.player_exists(2, w), h.is_computer(2, w))).0, (false, false));
}

#[test]
fn the_default_scenario() {
    let mut f = Fake::default();
    f.text("scenario_extension", b".scn");
    assert_eq!(
        asked(f, |h, w| h.select_default_scenario(w)).1,
        "scenario_extension(out)\nselect_default_scenario(\"ScenDefault.scn\")"
    );
    for (error, ok) in [(0, true), (4, false)] {
        let mut f = Fake::default();
        f.answer("ug_save_scenario", &[error]).answer("ug_load_scendefault", &[error]);
        assert_eq!(asked(f, |h, w| (h.save_default_scenario(w), h.load_default_scenario(w))).0, (ok, ok));
    }
}

#[test]
fn a_saved_games_header_and_options() {
    let file = FileHandle::from_raw(9);
    for (error, ok) in [(0, true), (1, false)] {
        let mut f = Fake::default();
        f.answer("header_new", &[3]).answer("header_load_file", &[error]);
        assert_eq!(
            asked(f, |h, w| h.header_loads(file, w)),
            (
                ok,
                "header_new()\nheader_set_major(3)\nheader_set_minor(3)\nheader_load_file(3, FileHandle(9))\n\
                 header_delete(3)"
                    .to_string()
            )
        );
    }
    // the extension's place in the name; no place is past the name's end
    for (at, scenario) in [(4, true), (8, false), (-1, false)] {
        let mut f = Fake::default();
        f.answer("ug_file_name_length", &[8]).answer("ug_file_scenario_at", &[at]);
        assert_eq!(asked(f, |h, _| h.file_is_scenario(file)).0, scenario);
    }
    assert_eq!(
        calls(|h, w| h.set_load_options(file, LoadType::SavedGame, w)),
        "options_set_load_type(2)\noptions_map_type_from_file(FileHandle(9))"
    );
}

#[test]
fn the_physics_and_the_graphics() {
    assert_eq!(calls(|h, _| h.start_physics()), "ug_physics_post(1028)");
    assert_eq!(calls(|h, _| h.stop_physics()), "ug_physics_post(1026)");
    assert_eq!(calls(|h, _| h.post_physics_init()), "physics_post_init()");
    assert_eq!(calls(|h, w| h.init_physics(w)), "physics_init()");
    assert_eq!(calls(|h, _| h.resume_graphics()), "ui_resume_graphics()");
    assert_eq!(calls(|h, w| h.set_screen_active(false, w)), "ug_screen_active(false)");
    assert_eq!(calls(|h, w| h.resize_to_game(true, false, w)), "ug_resize_game(true, false)");
    assert_eq!(calls(|h, w| h.resize_to_menu(true, false, w)), "ug_resize_menu(true, false)");
    assert_eq!(calls(|h, w| h.clear_actions(w)), "ug_actions_clear(0)\nug_actions_clear(1)\nug_actions_clear(2)");
}

/// The graphics are paused around the scene's release, unless they stand already.
#[test]
fn the_scene_is_released() {
    let mut f = Fake::default();
    f.answer("gfx_paused", &[1]);
    assert_eq!(asked(f, |h, w| h.release_scene(w)).1, "gfx_paused()\ngfx_wait_50a()\ngfx_release_scene()");
    let mut f = Fake::default();
    f.answer("gfx_paused", &[0, 1]);
    assert_eq!(
        asked(f, |h, w| h.release_scene(w)).1,
        "gfx_paused()\ngfx_post_pause()\ngfx_paused()\ngfx_wait_50a()\ngfx_release_scene()\ngfx_post_resume()"
    );
}

#[test]
fn the_network() {
    let mut f = Fake::default();
    f.answer("communications", &[1]);
    assert_eq!(
        asked(f, |h, _| h.new_client()).1,
        "communications()\ndelete_communications()\nnew_client()\nclient_start_threads()"
    );
    assert_eq!(calls(|h, _| h.new_client()), "communications()");
    assert_eq!(
        calls(|h, _| h.prepare_server_load()),
        "server_allow_new_players(false)\nserver_set_load_responses(false)\nserver_set_load_state(true)\n\
         server_set_game_state(2)\nserver_set_humans(1)\nserver_set_multiplayer(false)"
    );
    for (message, id) in [(None, 0), (Some(10011), 10011)] {
        let mut f = Fake::default();
        f.answer("boot_client_new", &[6]);
        assert_eq!(
            asked(f, |h, w| h.boot_client(message, w)).1,
            format!("boot_client_new({id})\npost_action(6)\naction_dereference(6)")
        );
    }
    // a client that lost its server after the loading, each asked only when the one before holds
    let mut f = Fake::default();
    f.answer("ug_has_communications", &[1]).answer("ug_is_client", &[1]).answer("ug_server_lost_after_loading", &[1]);
    assert!(asked(f, |h, _| h.server_lost()).0);
    assert_eq!(calls(|h, _| assert!(!h.server_lost())), "ug_has_communications()");
    let mut f = Fake::default();
    f.answer("ug_has_communications", &[1]);
    assert_eq!(asked(f, |h, _| h.server_lost()), (false, "ug_has_communications()\nug_is_client()".to_string()));
}

#[test]
fn the_builder_music_and_choice() {
    let mut f = Fake::default();
    f.text("form_music", b"menu.mp3");
    let (music, calls_made) = asked(f, |h, _| {
        let music = h.builder_music();
        h.set_builder_music(b"");
        h.set_builder_music(&music);
        music
    });
    assert_eq!(music, b"menu.mp3");
    assert_eq!(calls_made, "form_music(7, out)\nform_set_music(7, \"\")\nform_set_music(7, \"menu.mp3\")");
    assert_eq!(
        calls(|h, w| h.choose_civilization(w)),
        "civ_builder_button_blinking(false)\ncbh_set_civ_chosen(true)\ncbh_set_civ_locked(true)\nciv_choice_push()"
    );
    assert_eq!(calls(|h, w| h.create_civilization(5, true, w)), "ug_create_civilization(5, true)");
}
