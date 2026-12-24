use super::*;
use crate::hud::hud_views::with_test_world;
use crate::lobby::lobby_form::{EeScreensLobbyPlayerRecord, LobbyPlayer};
use crate::ui_host::game_cpp::Fake;
use ee_sim::app::options_fields::PlayerKind;
use ee_sim::ids::{LobbySeat, PlayerId};

fn rasterizers() -> Fake {
    let mut f = Fake::default();
    f.answer("gv_rasterizer_count", &[3]).answer("gv_rasterizer_is_current", &[0, 1]);
    f
}

#[test]
fn the_search_for_the_current_rasterizer_ends_at_it() {
    let mut f = rasterizers();
    assert_eq!(current_rasterizer(&mut f), 1);
    assert_eq!(f.calls(), "gv_rasterizer_count()\ngv_rasterizer_is_current(0)\ngv_rasterizer_is_current(1)");
    // none of them is: the first
    let mut f = Fake::default();
    assert_eq!(current_rasterizer(f.answer("gv_rasterizer_count", &[2])), 0);
}

#[test]
fn the_session_is_asked_only_when_there_is_one() {
    let mut f = Fake::default();
    assert!(!is_server(&mut f) && !is_client(&mut f) && !is_multiplayer(&mut f) && !cannot_exit(&mut f));
    assert_eq!((ticks_processed(&mut f), human_count(&mut f)), (0, 0));
    assert!(f.log.iter().all(|call| call == "gv_comms()"), "{}", f.calls());
}

#[test]
fn a_migrating_server_or_a_playback_client_cannot_exit() {
    let mut f = Fake::default();
    f.answer("gv_comms", &[1]).answer("gv_is_server", &[1]).answer("gv_server_migrating", &[1]);
    assert!(cannot_exit(&mut f));
    assert!(!f.calls().contains("gv_client_playback"));
    let mut f = Fake::default();
    f.answer("gv_comms", &[1]).answer("gv_client_playback", &[1]);
    assert!(cannot_exit(&mut f));
    assert!(!f.calls().contains("gv_server_migrating"));
}

#[test]
fn the_main_form_may_be_missing() {
    let mut f = Fake::default();
    assert_eq!(hot_key_mode(&mut f), HotKeyMode::First);
    assert_eq!(f.calls(), "gv_main_form()");
    f.answer("gv_header_players", &[4]);
    f.answer("gv_main_form", &[1]).answer("gv_hot_key_mode", &[2]);
    assert_eq!((header_players(&mut f), hot_key_mode(&mut f)), (4, HotKeyMode::Both));
}

#[test]
fn each_speed_entry_is_its_own() {
    let mut f = Fake::default();
    f.answer("gv_speed_step", &[1]).answer("gv_speed_low", &[2]).answer("gv_speed_high", &[3]);
    let read = [SpeedEntry::Step, SpeedEntry::Lowest, SpeedEntry::Highest].map(|entry| speed_entry(&mut f, entry));
    assert_eq!(read, [1., 2., 3.]);
}

#[test]
fn a_world_without_players_has_no_current_one() {
    let world = &World::new();
    let fields = ee_sim::records::EeWorldFields { current_player: 3, ..Default::default() };
    let _world = with_test_world(&Default::default(), &fields);
    assert_eq!((current_player(world), has_player(world)), (3, false));
    assert!(!current_airport_selected(world) && !chat_observer(world));
    assert_eq!(chat_type(world), 0);
    // a scenario's player has no Resign either
    let mut f = Fake::default();
    assert!(!resign_hidden(&mut f, world));
    assert!(resign_hidden(f.answer("gv_scenario_game", &[1]), world));
}

#[test]
fn the_sounds_do_nothing_without_their_objects() {
    let mut f = Fake::default();
    assert_eq!((set_conductor_volume(&mut f, 0.5), set_master_volume(&mut f, 0.5)), (0, 0));
    assert_eq!((conductor_volume(&mut f), master_volume(&mut f), max_channels(&mut f)), (0., 0., 0));
    set_reverb(&mut f, true);
    set_conductor_enabled(&mut f, true);
    set_max_channels(&mut f, 8);
    stop_sound(&mut f, ee_audio::sound::managerobj::InstanceId::from_raw(1).unwrap());
    set_sound_latency(&mut f, 20);
    assert!(!conductor_enabled(&mut f));
    assert!(f.log.iter().all(|call| ["gv_has_conductor()", "sound_manager()"].contains(&call.as_str())));
}

#[test]
fn a_slot_shows_its_own_colour() {
    let world = &World::new();
    let mut f = Fake::default();
    f.answer("options_player", &[9]);
    let r = EeScreensLobbyPlayerRecord { color: 5, ..Default::default() };
    f.players.push_back(LobbyPlayer { r, ..Default::default() });
    f.answer("gv_red", &[1]).answer("gv_green", &[2]).answer("gv_blue", &[3]);
    assert_eq!(slot_colour(&mut f, LobbySeat::HOST, world), [1., 2., 3.]);
    let calls = f.calls();
    assert!(calls.ends_with("gv_red(5)\ngv_green(5)\ngv_blue(5)"), "{calls}");
    // an empty slot is a slot of kind 0, not the local player's, without a name
    let mut f = Fake::default();
    assert_eq!(loading_slot(&mut f, LobbySeat::HOST, world), SplashSlot { kind: PlayerKind::Computer, local: false });
    assert!(slot_name(&mut f, LobbySeat::HOST, world).is_empty());
}

#[test]
fn a_missing_player_has_no_name() {
    let world = &World::new();
    let player = |number| PlayerId::new(number).unwrap();
    let mut f = Fake::default();
    assert!(player_name(&mut f, player(3), world).is_empty() && civilization_name(&mut f, player(4), world).is_empty());
    assert!(current_player_name(&mut f, world).is_empty());
    assert_eq!(f.calls(), "gt_player(PlayerId(3))\ngt_player(PlayerId(4))\ncurrent_player()");
}

#[test]
fn a_text_ends_at_its_first_zero() {
    let mut f = Fake::default();
    f.text("gt_game_version", b"v1\0rest");
    assert_eq!(game_version(&mut f), b"v1");
}
