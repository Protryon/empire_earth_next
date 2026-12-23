//! game_calls.rs over the recording fake: each moved case's C++ calls, in the C++ case's order.

use super::*;
use crate::ui_host::game_cpp::Fake;

const FORM: usize = 0x100;

fn run(fake: &mut Fake, op: u32, a: u32, b: u32, c: u32, sim_world: &mut ee_sim::World) -> Option<u32> {
    call(fake, FormKey::from_word(FORM), op, a, b, c, 0, sim_world, crate::sim_world::cell())
}

#[test]
fn an_op_that_is_not_here_goes_on() {
    let sim_world = &mut ee_sim::World::new();
    let mut f = Fake::default();
    assert_eq!(run(&mut f, 0xdead_beef, 0, 0, 0, sim_world), None);
    assert!(f.log.is_empty());
}

#[test]
fn the_window_mode() {
    let sim_world = &mut ee_sim::World::new();
    // no window: nothing
    let mut f = Fake::default();
    run(&mut f, EE_SCREENS_GAME_WINDOW_MODE, 0, 0, 0, sim_world);
    assert_eq!(f.calls(), "game_window()");
    // full screen
    let mut f = Fake::default();
    f.answer("game_window", &[9]);
    run(&mut f, EE_SCREENS_GAME_WINDOW_MODE, 0, 0, 0, sim_world);
    assert_eq!(
        f.calls(),
        "game_window()\nsettings_window_mode()\nwindow_set_fixed_size(GameWindow(9), 0)\nwindow_set_fullscreen(GameWindow(9), 1)"
    );
    // windowed: four fifths of the display, then fixed
    let mut f = Fake::default();
    f.answer("game_window", &[9]).answer("settings_window_mode", &[1]).answer("display_logical_size", &[1]);
    f.out("display_logical_size", 1920).out("display_logical_size", 1080);
    run(&mut f, EE_SCREENS_GAME_WINDOW_MODE, 0, 0, 0, sim_world);
    assert_eq!(
        f.log[2..],
        [
            "window_set_fullscreen(GameWindow(9), 0)",
            "window_set_fixed_size(GameWindow(9), 0)",
            "display_logical_size(out, out)",
            "window_set_size(GameWindow(9), [1536, 864])",
            "window_set_fixed_size(GameWindow(9), 1)"
        ]
    );
}

#[test]
fn the_sounds() {
    let sim_world = &mut ee_sim::World::new();
    let mut f = Fake::default();
    run(&mut f, EE_SCREENS_GAME_TEST_SOUND, 3, 0, 0, sim_world);
    assert_eq!(f.calls(), "sound_object(3)");
    let mut f = Fake::default();
    f.answer("sound_object", &[40]);
    run(&mut f, EE_SCREENS_GAME_TEST_SOUND, 3, 0, 0, sim_world);
    assert_eq!(
        f.calls(),
        "sound_object(3)\nsound_load_media(SoundObjectHandle(40))\nsound_play(SoundObjectHandle(40))"
    );
}

#[test]
fn the_folders() {
    assert!(names_folder(b"Sounds\\intro.mp3", b"sounds\\"));
    assert!(names_folder(b"x\\SOUNDS\\intro", b"sounds\\"));
    assert!(!names_folder(b"intro", b"sounds\\"));
    assert_eq!(in_folder(b"intro".to_vec(), b"Sounds\\"), b"Sounds\\intro");
    assert_eq!(in_folder(b"sounds\\intro".to_vec(), b"Sounds\\"), b"sounds\\intro");
}

#[test]
fn the_briefing_sound() {
    let sim_world = &mut ee_sim::World::new();
    let mut f = Fake::default();
    f.answer("spec_new", &[70]).text("spec_file", b"brief");
    f.out("load_sound", 12).out("load_sound", 77);
    assert_eq!(run(&mut f, EE_SCREENS_GAME_SI_PLAY_SOUND, 5, 0, 0, sim_world), Some(77));
    assert_eq!(
        f.calls(),
        "spec_new()\nintro_get_sound(FileHandle(70))\nspec_file(FileHandle(70), out)\nspec_delete(FileHandle(70))\nsound_set_latency(500)\n\
         load_sound(\"Sounds\\\\brief\", out, out)\nsound_register_one_shot(12, 77)"
    );
}

#[test]
fn the_scenario_backdrop() {
    let mut f = Fake::default();
    f.answer("spec_new", &[70]).text("spec_file", b"map1");
    assert_eq!(intro_map_file(&mut f), b"Scenarios\\map1");
}

#[test]
fn the_scenario_start() {
    let sim_world = &mut ee_sim::World::new();
    let mut f = Fake::default();
    run(&mut f, EE_SCREENS_GAME_SI_START_GAME, 0, 0, 0, sim_world);
    assert_eq!(
        f.calls(),
        "options_write_lock()\noptions_set_defaults()\noptions_set_load_type(1)\nload_scenario_name_from_intro()\n\
         options_map_type_from_intro()\noptions_set_multiplayer(false)\noptions_write_unlock()\n\
         delete_communications()\nnew_local_server()\nserver_start_threads()\nserver_set_load_responses(false)\n\
         server_stop_ping()\nserver_set_load_state(true)\nset_local_player_out(false)\nsend_scenario_start_loading()"
    );
    let mut f = Fake::default();
    run(&mut f, EE_SCREENS_GAME_SI_START_GAME, 1, 0, 0, sim_world);
    assert_eq!(
        f.log[2..8],
        [
            "options_set_load_type(4)",
            "options_campaign_difficulty()",
            "options_campaign_name()",
            "options_campaign_checksum()",
            "options_campaign_scenario()",
            "options_campaign_first_map()"
        ]
    );
}

#[test]
fn the_campaign_backdrop() {
    let mut f = Fake::default();
    f.text("campaign_background_image", b"bg.jpg").text("scenario_prefix", b"P\\");
    f.answer("data_find_file", &[1]);
    campaign_backdrop(&mut f, |_, _| panic!("missing file was shown"));
    assert_eq!(f.log[2], "data_find_file(\"Scenarios\\\\P\\\\bg.jpg\", out)");
    assert_eq!(f.log.len(), 3);
    let mut f = Fake::default();
    f.text("campaign_background_image", b"bg.jpg").out("data_find_file", 66);
    let mut selected = Vec::new();
    campaign_backdrop(&mut f, |_, file| selected = file.to_vec());
    assert_eq!(selected, b"Scenarios\\bg.jpg");
    assert_eq!(f.log[3], "spec_delete(FileHandle(66))");
}

#[test]
fn the_lobby() {
    let sim_world = &mut ee_sim::World::new();
    // WON's rejoin: closes unless the room says no
    let mut f = Fake::default();
    assert_eq!(run(&mut f, EE_SCREENS_GAME_LE_LOBBY_REJOIN, 0, 0, 0, sim_world), Some(1));
    let mut f = Fake::default();
    f.answer("lobby_net", &[1]).answer("lobby_rejoin_room", &[0]);
    assert_eq!(run(&mut f, EE_SCREENS_GAME_LE_LOBBY_REJOIN, 0, 0, 0, sim_world), Some(0));
    assert_eq!(f.calls(), "lobby_net()\nlobby_clear_game_list()\nlobby_rejoin_room(true)");
    // the generator's line, bit 31 for none
    let mut f = Fake::default();
    f.out("find_generator", 0x8000_0005u32 as i64);
    assert_eq!(run(&mut f, EE_SCREENS_GAME_LE_FIND_GENERATOR, 2, 0, 0, sim_world), Some(5));
    let mut f = Fake::default();
    f.answer("find_generator", &[3]).out("find_generator", 6);
    assert_eq!(run(&mut f, EE_SCREENS_GAME_LE_FIND_GENERATOR, 2, 0, 0, sim_world), Some(0x8000_0006));
}

#[test]
fn the_lobby_start_and_boot() {
    let sim_world = &mut ee_sim::World::new();
    let mut f = Fake::default();
    f.answer("lobby_net", &[1]).answer("lobby_info_flags", &[7]);
    run(&mut f, EE_SCREENS_GAME_LE_START_SERVER, 3, 5, 0, sim_world);
    assert_eq!(
        f.calls(),
        "lobby_info_reset()\nserver_allow_new_players(false)\nserver_set_game_state(2)\n\
         server_set_load_responses(false)\nlobby_net()\nlobby_info_load()\nlobby_info_flags()\nlobby_info_set_flags(6)\n\
         lobby_info_set_players(5)\nlobby_info_set_humans(3)\nlobby_info_store()\nserver_stop_ping()\n\
         server_set_load_state(true)\nserver_allow_new_players(false)"
    );
    // a computer slot's boot (4): both counts down (wrapping, as the unsigned chars)
    let mut f = Fake::default();
    f.answer("server_dynamic", &[50]).answer("lobby_info_humans", &[0]).answer("lobby_info_players", &[2]);
    let mut p = crate::lobby::lobby_form::LobbyPlayer::default();
    p.r.kind = 4;
    super::boot_refuse(&mut f, &p);
    assert_eq!(
        f.calls(),
        format!(
            "server_dynamic()\nlobby_info_reset()\nlobby_net()\nlobby_info_humans()\nlobby_info_set_humans(255)\n\
         lobby_info_players()\nlobby_info_set_players(1)\nserver_refuse_boot(50, {p:?})\nlobby_net()"
        )
    );
}

#[test]
fn the_options_menu() {
    let sim_world = &mut ee_sim::World::new();
    let mut f = Fake::default();
    f.text("form_music", b"menu.mp3").answer("server_dynamic", &[50]);
    run(&mut f, EE_SCREENS_GAME_GO_TO_SCENARIO_LOAD, 0, 0, 0, sim_world);
    assert_eq!(
        f.calls(),
        "form_music(20, out)\nform_set_music(20, \"\")\nmanager_pop()\nmanager_swap(20)\n\
         form_set_music(20, \"menu.mp3\")\nserver_dynamic()\nserver_pause(50)\npost_pause_information(true)\n\
         intro_set_flag(InGame, false)\nintro_set_flag(LoadingFromGame, true)\nsave_main_game_form()"
    );
}

#[test]
fn pause_from_options_or_hud_releases_the_posters_reference() {
    let sim_world = &mut ee_sim::World::new();
    for source in [0, 1] {
        let mut f = Fake::default();
        f.answer("user_pause_new", &[8]);
        run(&mut f, EE_SCREENS_GAME_GO_USER_PAUSE, source, 0, 0, sim_world);
        assert_eq!(f.calls(), "user_pause_new()\npost_action(8)\naction_dereference(8)");
    }
}

#[test]
fn the_small_ones() {
    let sim_world = &mut ee_sim::World::new();
    let mut f = Fake::default();
    f.answer("server_dynamic", &[50, 50]).answer("server_paused", &[1]);
    run(&mut f, EE_SCREENS_GAME_PAUSE_SERVER, 0, 0, 0, sim_world);
    assert_eq!(f.calls(), "server_dynamic()\nserver_paused(50)");
    run(&mut f, EE_SCREENS_GAME_PAUSE_SERVER, 0, 0, 0, sim_world);
    assert_eq!(f.log[4..], ["server_pause(50)", "post_pause_information(true)"]);
    let mut f = Fake::default();
    run(&mut f, EE_SCREENS_GAME_SI_SET_FLAG, 4, 1, 0, sim_world);
    assert_eq!(f.calls(), "intro_set_flag(Campaign, true)");
    let mut f = Fake::default();
    f.answer("civ_builder_points", &[600]);
    run(&mut f, EE_SCREENS_GAME_CIV_BUILDER, 0, 0, 0, sim_world);
    assert_eq!(
        f.calls(),
        "civ_clear_upgrades()\nciv_reset_points()\nciv_builder_points()\nciv_set_points_and_max(600)\n\
         open_civ_builder()"
    );
    let mut f = Fake::default();
    run(&mut f, EE_SCREENS_GAME_CS_SET_DIFFICULTY, 2, 0, 0, sim_world);
    assert_eq!(
        f.calls(),
        "campaign_set_difficulty(2)\nset_difficulty_level(2)\nset_difficulty_level2(2)\noptions_write_lock()\n\
         options_set_difficulty(2)\noptions_write_unlock()"
    );
    let mut f = Fake::default();
    run(&mut f, EE_SCREENS_GAME_LE_LOCK, EE_SCREENS_LE_WRITE_UNLOCK, 0, 0, sim_world);
    assert_eq!(f.calls(), "options_write_unlock()");
    let mut f = Fake::default();
    run(&mut f, EE_SCREENS_GAME_VIEW, 0, 0, 0, sim_world);
    assert_eq!(f.calls(), "set_game_view(0.0, 35.0, 1600.0, 1085.0)");
}

#[test]
fn reentrant_lobby_options_release_in_reverse_order_on_unwind() {
    let sim_world = &mut ee_sim::World::new();
    let mut f = Fake::default();
    let result = std::panic::catch_unwind(std::panic::AssertUnwindSafe(|| {
        with_lobby_options(
            &mut f,
            |c, sim_world| Cpp::options_write_lock(c, sim_world),
            |c, sim_world| Cpp::options_write_unlock(c, sim_world),
            |c, sim_world| {
                with_lobby_options(
                    c,
                    |c, sim_world| Cpp::options_read_lock(c, sim_world),
                    |c, sim_world| Cpp::options_read_unlock(c, sim_world),
                    |_, _| panic!("interrupted"),
                    sim_world,
                );
            },
            sim_world,
        );
    }));
    assert!(result.is_err());
    assert_eq!(f.calls(), "options_write_lock()\noptions_read_lock()\noptions_read_unlock()\noptions_write_unlock()");
}

#[test]
fn random_map_hands_off_one_write_lock_to_fill_or_end() {
    let sim_world = &mut ee_sim::World::new();
    for valid in [false, true] {
        let mut f = Fake::default();
        assert_eq!(run(&mut f, EE_SCREENS_GAME_LOBBY_BEGIN, 0, 0, 0, sim_world), Some(0));
        assert_eq!(f.calls(), "lobby_options_write_lock()\noptions_from_last_game()");
        if valid {
            let slots = crate::menu::single_player::random_map_slots();
            crate::lobby::lobby_calls::fill(&mut f, &slots, b"Me", b"CPU", sim_world);
        } else {
            assert_eq!(run(&mut f, EE_SCREENS_GAME_LOBBY_END, 0, 0, 0, sim_world), Some(0));
        }
        let calls = f.calls();
        assert_eq!(calls.matches("lobby_options_write_unlock()").count(), 1);
        assert!(calls.ends_with("lobby_options_write_unlock()"));
    }
}

#[test]
fn a_saved_games_options_go_to_the_lobby_and_are_sent_once() {
    let sim_world = &ee_sim::World::new();
    let mut f = Fake::default();
    crate::lobby::lobby_calls::apply_saved(&mut f, sim_world);
    assert_eq!(f.calls(), "lobby_header_options()", "nothing without a header");

    let mut f = Fake::default();
    f.answer("lobby_header_options", &[7]);
    f.options.map_size = 3;
    f.options.epoch_start = -2;
    f.options.victory = true;
    crate::lobby::lobby_calls::apply_saved(&mut f, sim_world);
    let calls = f.calls();
    assert_eq!(calls.matches("read_options(7)").count(), 1, "{calls}");
    assert_eq!(calls.matches("lobby_set_option(").count(), 16, "{calls}");
    for (option, value) in [
        (crate::lobby::options::EE_SCREENS_OPTION_MAP_SIZE, 3),
        (crate::lobby::options::EE_SCREENS_OPTION_EPOCH_START, -2),
        (17, 1),
    ] {
        assert!(calls.contains(&format!("lobby_set_option({option}, {value})")), "{calls}");
    }
    assert!(calls.ends_with("send_full_options()"), "{calls}");
}
