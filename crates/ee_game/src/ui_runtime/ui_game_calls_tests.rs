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
    let second = PlayerId::new(2).unwrap();
    assert_eq!(
        calls(|h, w| h.assign_herds(second, w)),
        "player_register_herds(PlayerId(2))\nplayer_assign_herds(PlayerId(2))"
    );
    assert_eq!(
        calls(|h, w| h.assign_towns(second, w)),
        "player_register_towns(PlayerId(2))\nplayer_assign_towns(PlayerId(2))"
    );
    assert_eq!(calls(|h, w| h.rebuild_continents(w)), "ug_continents_clear()\nug_continents_build()");
    // an empty world has no player
    assert_eq!(asked(Fake::default(), |h, w| (h.player_exists(second, w), h.is_computer(second, w))).0, (false, false));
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
        f.answer("ug_save_scenario", &[error]).text("ug_save_scenario", if ok { b"" } else { b"disk full" });
        f.answer("ug_load_scendefault", &[error]);
        let mut released = crate::sim_world::ReleasedWorld::new(crate::sim_world::cell());
        let answers = asked(f, |h, w| (h.save_default_scenario(w), h.load_default_scenario(&mut released))).0;
        assert_eq!(answers, (if ok { Ok(()) } else { Err(b"disk full".to_vec()) }, ok));
    }
}

#[test]
fn a_saved_games_header_and_options() {
    let mut file = DataFile::named(b"9");
    for (error, ok) in [(0, true), (1, false)] {
        let mut f = Fake::default();
        f.answer("header_load", &[error]);
        assert_eq!(
            asked(f, |h, w| h.header_loads(&mut file, w)),
            (ok, "header_new()\nheader_set_versions(header)\nheader_load(header, DataFile(\"9\"))".to_string())
        );
    }
    for scenario in [true, false] {
        let mut f = Fake::default();
        f.answer("ug_file_is_scenario", &[scenario.into()]);
        assert_eq!(asked(f, |h, _| h.file_is_scenario(&file)).0, scenario);
    }
    assert_eq!(
        calls(|h, w| h.set_load_options(&file, LoadType::SavedGame, w)),
        "options_set_load_type(2)\nlobby_options_set_map_type(\"9\")"
    );
}

#[test]
fn the_physics_and_the_graphics() {
    assert_eq!(calls(|h, _| h.start_physics()), "physics_timer(Start)");
    assert_eq!(calls(|h, _| h.stop_physics()), "physics_timer(Stop)");
    assert_eq!(calls(|h, w| h.init_physics(w)), "physics_init()");
    assert_eq!(calls(|h, _| h.resume_graphics()), "ui_resume_graphics()");
    assert_eq!(calls(|h, w| h.set_screen_active(false, w)), "ug_screen_active(false)");
    assert_eq!(calls(|h, w| h.resize_to_game(true, false, w)), "ug_resize_game(true, false)");
    assert_eq!(calls(|h, w| h.resize_to_menu(true, false, w)), "ug_resize_menu(true, false)");
    assert_eq!(calls(|h, w| h.clear_actions(w)), "ug_actions_clear()");
}

/// The graphics are paused around the scene's release, unless they stand already.
#[test]
fn the_scene_is_released() {
    let mut f = Fake::default();
    f.answer("gfx_paused", &[1]);
    assert_eq!(asked(f, |h, w| h.release_scene(w)).1, "gfx_paused()\ngfx_wait_for_queue()\ngfx_release_scene()");
    let mut f = Fake::default();
    f.answer("gfx_paused", &[0]);
    assert_eq!(
        asked(f, |h, w| h.release_scene(w)).1,
        "gfx_paused()\ngfx_post_pause()\ngfx_wait_paused(true)\ngfx_wait_for_queue()\ngfx_release_scene()\ngfx_post_resume()"
    );
}

#[test]
fn the_network() {
    let mut f = Fake::default();
    f.answer("ug_has_communications", &[1]);
    assert_eq!(
        asked(f, |h, _| h.new_client()).1,
        "ug_has_communications()\ndelete_communications()\nnew_client()\nclient_start_threads()"
    );
    assert_eq!(calls(|h, _| h.new_client()), "ug_has_communications()");
    assert_eq!(
        calls(|h, _| h.prepare_server_load()),
        "server_allow_new_players(false)\nserver_set_load_responses(false)\nserver_set_load_state(true)\n\
         server_set_loading()\nserver_set_humans(1)\nserver_set_multiplayer(false)"
    );
    for (message, posted) in [(None, "None"), (Some(10011), "Some(10011)")] {
        assert_eq!(calls(|h, w| h.boot_client(message, w)), format!("post_boot_client({posted})"));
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
    assert_eq!(
        calls_made,
        "form_music(CivBuilder, out)\nform_set_music(CivBuilder, \"\")\nform_set_music(CivBuilder, \"menu.mp3\")"
    );
    assert_eq!(
        calls(|h, w| h.choose_civilization(w)),
        "civ_builder_button_blinking(false)\ncbh_set_civ_chosen(true)\ncbh_set_civ_locked(true)\nciv_choice_push()"
    );
    assert_eq!(calls(|h, w| h.create_civilization(CivSource::Menu, w)), "ug_create_civilization(Menu)");
}
