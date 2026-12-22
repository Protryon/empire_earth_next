//! game_texts.rs over the recording fake: each function's calls, in the original's order.

use super::*;
use crate::ui_host::game_cpp::Fake;

#[test]
fn the_parts() {
    assert_eq!(parts(b"a\0b"), [&b"a"[..], b"b", b""]);
    assert_eq!(parts(b""), [&b""[..], b"", b""]);
    assert_eq!(parts(b"a\0b\0c\0d").len(), 4);
}

#[test]
fn a_device_past_its_list_has_no_name() {
    let mut f = Fake::default();
    assert!(display_screen_name(&mut f, 1, 2).is_empty());
    assert_eq!(f.calls(), "display_rasterizer_count()");
    let mut f = Fake::default();
    f.answer("display_rasterizer_count", &[2]).answer("display_screen_count", &[2]);
    assert!(display_screen_name(&mut f, 1, 2).is_empty());
    assert_eq!(f.calls(), "display_rasterizer_count()\ndisplay_screen_count(1)");
    let mut f = Fake::default();
    f.answer("display_rasterizer_count", &[2]).answer("display_screen_count", &[3]).text("display_screen_name", b"S");
    assert_eq!(display_screen_name(&mut f, 1, 2), b"S");
    assert_eq!(f.calls(), "display_rasterizer_count()\ndisplay_screen_count(1)\ndisplay_screen_name(1, 2, out)");
    let mut f = Fake::default();
    f.answer("rasterizer_count", &[1]).text("rasterizer_name", b"GX");
    assert_eq!(rasterizer_name(&mut f, 0), b"GX");
    assert!(rasterizer_name(&mut f, 1).is_empty());
    let mut f = Fake::default();
    f.answer("display_rasterizer_count", &[1, 1]).text("display_rasterizer_name", b"D");
    assert_eq!(display_rasterizer_name(&mut f, 0), b"D");
    assert!(display_rasterizer_name(&mut f, 1).is_empty());
}

#[test]
fn the_campaign_archive_and_header() {
    let sim_world = &mut ee_sim::World::new();
    let mut f = Fake::default();
    f.answer("archive_new", &[9]).out("data_find_file", 30);
    assert!(add_campaign_archive(&mut f, true, b"c.eec", sim_world));
    assert_eq!(
        f.calls(),
        "archive_new()\ndata_find_file(\"c.eec\", out)\narchive_set(ArchiveKey(9), FileHandle(30))\ndata_add_archive(ArchiveKey(9))\nset_data_paths()\n\
         spec_delete(FileHandle(30))\narchive_delete(ArchiveKey(9))"
    );
    // a file that is not the built-in campaign's: found, not added
    let mut f = Fake::default();
    f.answer("archive_new", &[9]).out("data_find_file", 30);
    assert!(!add_campaign_archive(&mut f, false, b"c.eec", sim_world));
    assert_eq!(
        f.calls(),
        "archive_new()\ndata_find_file(\"c.eec\", out)\nspec_delete(FileHandle(30))\narchive_delete(ArchiveKey(9))"
    );
    // the start: the media into the intro's manager, the file handed to it
    let mut f = Fake::default();
    f.answer("header_new", &[5]).text("scenario_prefix", b"P_").text("scenario_extension", b".scn");
    f.out("data_find_file", 31);
    assert!(prepare_campaign_intro(&mut f, b"one", sim_world));
    assert_eq!(
        f.calls(),
        "header_new()\nscenario_prefix(out)\nscenario_extension(out)\ndata_find_file(\"Scenarios\\\\P_one.scn\", out)\n\
         header_load(5, FileHandle(31))\ncampaign_update_checksum()\nintro_media_from_header(5)\nintro_prefix_media()\n\
         intro_set_file(FileHandle(31))\nintro_set_flag(Campaign, true)\nheader_delete(5)"
    );
    // a header that does not load
    for load in [prepare_campaign_intro::<Fake>, campaign_scenario_loads] {
        let mut f = Fake::default();
        f.out("data_find_file", 31).answer("header_load", &[3]);
        assert!(!load(&mut f, b"one", sim_world));
        assert!(f.calls().ends_with("header_load(0, FileHandle(31))\nspec_delete(FileHandle(31))\nheader_delete(0)"));
    }
    let mut f = Fake::default();
    f.out("data_find_file", 31);
    assert!(campaign_scenario_loads(&mut f, b"one", sim_world));
    assert!(f.calls().ends_with("spec_delete(FileHandle(31))\nheader_delete(0)"));
}

#[test]
fn the_cheats() {
    let sim_world = &mut ee_sim::World::new();
    let mut f = Fake::default();
    send_cheat(&mut f, b"nothing", sim_world, crate::sim_world::cell());
    assert_eq!(f.calls(), "parse_cheat(\"nothing\", out, out)");
    let mut f = Fake::default();
    f.out("parse_cheat", 12).out("parse_cheat", -3);
    send_cheat(&mut f, b"code", sim_world, crate::sim_world::cell());
    assert_eq!(f.log[1], "send_cheat(12, -3)");
}

#[test]
fn the_loads() {
    let sim_world = &mut ee_sim::World::new();
    // the quick save not found: the message
    let mut f = Fake::default();
    f.text("last_quick_save", b"QuickSave 1").answer("spec_new", &[8]).answer("open_save_game_file", &[2]);
    f.out("open_save_game_file", 8);
    quick_load(&mut f, QuickSave::Last, b"none");
    assert_eq!(
        f.calls(),
        "last_quick_save(out)\nspec_new()\nopen_save_game_file(\"QuickSave 1\", \"Saved Games\\\\\", out)\n\
         display_message(\"none\", true)\nspec_delete(FileHandle(8))"
    );
    // found: its file posted
    let mut f = Fake::default();
    f.text("last_auto_save", b"Auto").out("open_save_game_file", 9);
    quick_load(&mut f, QuickSave::Auto, b"none");
    assert_eq!(
        f.log[3..],
        ["spec_set_file(FileHandle(9), \"Auto\")", "post_load_saved_game(FileHandle(9))", "spec_delete(FileHandle(9))"]
    );
    // the single player load
    let mut f = Fake::default();
    f.out("open_save_game_file", 9).answer("validate_save_game", &[1]);
    assert!(load_saved_game(&mut f, b"g.sav", b"Saved Games\\", sim_world, crate::sim_world::cell()));
    assert_eq!(
        f.calls(),
        "open_save_game_file(\"g.sav\", \"Saved Games\\\\\", out)\nspec_open_read(FileHandle(9))\nshim_message_reset()\n\
         validate_save_game(FileHandle(9))\nlobby_options_write_lock()\nlobby_options_set_defaults()\n\
         lobby_options_set_load_type(2)\nlobby_options_map_type_from_spec(FileHandle(9))\nlobby_options_write_unlock()\n\
         load_saved_game_name_from_spec(FileHandle(9))\nspec_delete(FileHandle(9))\ngame_state_single()\ndelete_communications()\n\
         new_local_server()\nserver_start_threads()\nserver_set_load_responses(false)\nset_game_state_load_type(2)\n\
         server_stop_ping()\nserver_set_load_state(true)\nsend_scenario_start_loading()"
    );
    // an invalid one: its reason shown
    let mut f = Fake::default();
    f.out("open_save_game_file", 9);
    assert!(!load_saved_game(&mut f, b"g.sav", b"d", sim_world, crate::sim_world::cell()));
    assert_eq!(
        f.log[3..],
        ["validate_save_game(FileHandle(9))", "display_shim_message()", "spec_delete(FileHandle(9))"]
    );
    // not opened
    let mut f = Fake::default();
    f.out("open_save_game_file", 9).answer("spec_open_read", &[1]);
    assert!(!load_saved_game(&mut f, b"g.sav", b"d", sim_world, crate::sim_world::cell()));
    assert_eq!(f.log[2], "spec_delete(FileHandle(9))");
}

#[test]
fn the_scenario_intro() {
    let sim_world = &mut ee_sim::World::new();
    let mut f = Fake::default();
    f.answer("header_new", &[5]).out("open_save_game_file", 9);
    assert!(load_intro(&mut f, b"s.scn", b"Scenarios\\", sim_world));
    assert_eq!(
        f.calls(),
        "header_new()\nopen_save_game_file(\"s.scn\", \"Scenarios\\\\\", out)\nheader_set_major(5)\nheader_set_minor(5)\n\
         header_load(5, FileHandle(9))\nintro_media_from_header(5)\nintro_set_file(FileHandle(9))\nintro_set_flag(Campaign, false)\n\
         load_scenario_name_from_spec(FileHandle(9))\nheader_delete(5)"
    );
    let mut f = Fake::default();
    f.answer("open_save_game_file", &[1]);
    assert!(!load_intro(&mut f, b"s", b"", sim_world));
}

#[test]
fn the_file_checks() {
    let mut f = Fake::default();
    f.answer("spec_new", &[61]);
    assert!(file_exists(&mut f, b"a", b"b"));
    assert_eq!(
        f.calls(),
        "spec_new()\nspec_set_file(FileHandle(61), \"a\")\nspec_set_directory_startup(FileHandle(61), \"b\")\nspec_open_read(FileHandle(61))\n\
         spec_close(FileHandle(61))\nspec_delete(FileHandle(61))"
    );
    let mut f = Fake::default();
    f.answer("open_save_game_file", &[1]);
    assert!(!post_load(&mut f, b"a", b"b"));
}

#[test]
fn the_rest() {
    let sim_world = &mut ee_sim::World::new();
    let mut f = Fake::default();
    f.text("campaign_extension", b".eec").answer("campaign_load", &[1]);
    assert!(load_campaign(&mut f, b"Mine", sim_world));
    assert_eq!(f.log[1..], ["campaign_error_reset()", "campaign_load(\"Campaigns\\\\Mine.eec\")"]);
    let mut f = Fake::default();
    f.answer("pdcs_load", &[4]);
    assert_eq!(load_civilization(&mut f, b"civ", sim_world), Err(4));
    assert_eq!(f.calls(), "pdcs_name_reset()\npdcs_upgrades_clear()\npdcs_load(\"civ\")");
    assert_eq!(load_civilization(&mut f, b"civ", sim_world), Ok(()));
    let mut f = Fake::default();
    f.answer("ll_check_load", &[1]);
    assert_eq!(open_lobby_header(&mut f, 4, b"a\0b", sim_world), 3);
    assert!(f
        .calls()
        .starts_with("lobby_header_delete()\nlobby_header_new()\nlobby_file_clear()\nll_open_lobby(\"a\", \"b\")"));
    // the start's check keeps the lobby's header
    let mut f = Fake::default();
    check_load(&mut f, b"a\0b", sim_world);
    assert!(!f.calls().contains("lobby_header_delete"));
    let mut f = Fake::default();
    f.text("le_map_display", b"Large Islands");
    assert_eq!(map_display(&mut f, 0, sim_world), b"Large Islands");
    let mut f = Fake::default();
    start_local_server(&mut f, b"Me", crate::sim_world::cell());
    assert_eq!(f.log[4], "send_connection_request(\"Me\")");
}
