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
    f.answer("data_find_file", &[30]);
    assert!(add_campaign_archive(&mut f, true, b"c.eec", sim_world));
    assert_eq!(f.calls(), "data_find_file(\"c.eec\")\ndata_add_archive(DataFile(\"30\"))\nset_data_paths()");
    // a file that is not the built-in campaign's: found, not added
    let mut f = Fake::default();
    f.answer("data_find_file", &[30]);
    assert!(!add_campaign_archive(&mut f, false, b"c.eec", sim_world));
    assert_eq!(f.calls(), "data_find_file(\"c.eec\")");
    // the start: the media into the intro's manager, the file handed to it
    let mut f = Fake::default();
    f.text("scenario_prefix", b"P_").text("scenario_extension", b".scn");
    f.answer("data_find_file", &[31]);
    assert!(prepare_campaign_intro(&mut f, b"one", sim_world));
    assert_eq!(
        f.calls(),
        "header_new()\nscenario_prefix(out)\nscenario_extension(out)\ndata_find_file(\"Scenarios\\\\P_one.scn\")\n\
         header_load(header, DataFile(\"31\"))\ncampaign_update_checksum()\nintro_media_from_header(header)\nintro_prefix_media()\n\
         intro_set_scenario(\"31\")\nintro_set_flag(Campaign, true)"
    );
    // a header that does not load
    for load in [prepare_campaign_intro::<Fake>, campaign_scenario_loads] {
        let mut f = Fake::default();
        f.answer("data_find_file", &[31]).answer("header_load", &[3]);
        assert!(!load(&mut f, b"one", sim_world));
        assert!(f.calls().ends_with("header_load(header, DataFile(\"31\"))"));
    }
    let mut f = Fake::default();
    f.answer("data_find_file", &[31]);
    assert!(campaign_scenario_loads(&mut f, b"one", sim_world));
    assert!(f.calls().ends_with("header_load(header, DataFile(\"31\"))"));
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
    f.text("last_quick_save", b"QuickSave 1").answer("open_save_game_file", &[-3]);
    quick_load(&mut f, QuickSave::Last, b"none");
    assert_eq!(
        f.calls(),
        "last_quick_save(out)\nopen_save_game_file(\"QuickSave 1\", \"Saved Games\\\\\")\ndisplay_message(\"none\", true)"
    );
    // found: its file posted
    let mut f = Fake::default();
    f.text("last_auto_save", b"Auto").answer("open_save_game_file", &[9]);
    quick_load(&mut f, QuickSave::Auto, b"none");
    assert_eq!(f.log[2..], ["post_load_saved_game(DataFile(\"Auto\"))"]);
    // the single player load
    let mut f = Fake::default();
    f.answer("open_save_game_file", &[9]).answer("validate_save_game", &[1]);
    assert!(load_saved_game(&mut f, b"g.sav", b"Saved Games\\", sim_world, crate::sim_world::cell()));
    assert_eq!(
        f.calls(),
        "open_save_game_file(\"g.sav\", \"Saved Games\\\\\")\ndata_file_open(DataFile(\"9\"))\nshim_message_reset()\n\
         validate_save_game(DataFile(\"9\"))\nlobby_options_write_lock()\nlobby_options_set_defaults()\n\
         lobby_options_set_load_type(2)\nlobby_options_set_map_type(\"9\")\nlobby_options_write_unlock()\n\
         load_saved_game_name_from_file(\"9\")\ngame_state_single()\ndelete_communications()\n\
         new_local_server()\nserver_start_threads()\nserver_set_load_responses(false)\nset_game_state_load_type(2)\n\
         server_stop_ping()\nserver_set_load_state(true)\nsend_scenario_start_loading()"
    );
    // an invalid one: its reason shown
    let mut f = Fake::default();
    f.answer("open_save_game_file", &[9]);
    assert!(!load_saved_game(&mut f, b"g.sav", b"d", sim_world, crate::sim_world::cell()));
    assert_eq!(f.log[3..], ["validate_save_game(DataFile(\"9\"))", "display_shim_message()"]);
    // not opened
    let mut f = Fake::default();
    f.answer("open_save_game_file", &[9]).answer("data_file_open", &[1]);
    assert!(!load_saved_game(&mut f, b"g.sav", b"d", sim_world, crate::sim_world::cell()));
    assert_eq!(f.log.len(), 2);
}

#[test]
fn the_scenario_intro() {
    let sim_world = &mut ee_sim::World::new();
    let mut f = Fake::default();
    f.answer("open_save_game_file", &[9]);
    assert!(load_intro(&mut f, b"s.scn", b"Scenarios\\", sim_world));
    assert_eq!(
        f.calls(),
        "header_new()\nopen_save_game_file(\"s.scn\", \"Scenarios\\\\\")\nheader_set_versions(header)\n\
         header_load(header, DataFile(\"9\"))\nintro_media_from_header(header)\n\
         intro_set_scenario(\"9\")\nintro_set_flag(Campaign, false)\n\
         load_scenario_name_from_file(\"9\")"
    );
    let mut f = Fake::default();
    f.answer("open_save_game_file", &[-3]);
    assert!(!load_intro(&mut f, b"s", b"", sim_world));
}

#[test]
fn the_file_checks() {
    let mut f = Fake::default();
    f.answer("open_save_game_file", &[-3]);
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
    f.answer("open_save_game_file", &[-3]);
    assert_eq!(open_lobby_header(&mut f, 4, b"a\0b", sim_world), 3);
    assert!(f.calls().starts_with("header_new()\nopen_save_game_file(\"a\", \"b\")"));
    assert!(f.calls().contains("lobby_keep_save"));
    // the start's check keeps the lobby's header
    let mut f = Fake::default();
    check_load(&mut f, b"a\0b", sim_world);
    assert!(!f.calls().contains("lobby_keep_save"));
    let mut f = Fake::default();
    f.text("le_map_display", b"Large Islands");
    assert_eq!(map_display(&mut f, 0, sim_world), b"Large Islands");
    let mut f = Fake::default();
    start_local_server(&mut f, b"Me", crate::sim_world::cell());
    assert_eq!(f.log[4], "send_connection_request(\"Me\")");
}
