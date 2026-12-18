//! ui_calls.rs over the recording fake: each moved member's and case's C++ calls, in the C++ order.

use super::*;
use crate::ui_host::game_cpp::Fake;
use crate::ui_runtime::ui_thread::EE_SCREENS_UI_EV_MUSIC_VOLUME;

#[test]
fn graphics_start_requests_redraw_before_resuming() {
    let sim_world = &mut ee_sim::World::new();
    let mut f = Fake::default();
    assert_eq!(ui_game(&mut f, 1, EE_SCREENS_UG_OP_GRAPHICS_START, 0, 0, sim_world, crate::sim_world::cell()), Some(0));
    assert_eq!(f.calls(), "request_redraw()\ngfx_post_resume()");
}

#[test]
fn pause_graphics_waits() {
    let mut f = Fake::default();
    f.answer("gfx_paused", &[0, 0, 1]);
    pause_graphics(&mut f);
    assert_eq!(f.calls(), "gfx_post_pause()\ngfx_paused()\nsleep(1)\ngfx_paused()\nsleep(1)\ngfx_paused()");
}

#[test]
fn resizes_the_game_screen() {
    let sim_world = &mut ee_sim::World::new();
    // unchanged and not forced: nothing but the reads
    let mut f = Fake::default();
    f.answer("game_window_width", &[800]).answer("game_window_height", &[600]);
    resize_game_screen(&mut f, 800, 600, false, false, sim_world);
    assert_eq!(f.calls(), "game_window_width()\ngame_window_height()");
    let mut f = Fake::default();
    f.answer("mini_map", &[5]);
    resize_game_screen(&mut f, 1024, 768, true, true, sim_world);
    assert_eq!(
        f.calls(),
        "game_window_width()\nchange_game_screen(1024, 768, true)\nmanager_relayout_all()\nmini_map()\n\
         world_write_lock()\nmini_map_redraw_all()\nworld_write_unlock()"
    );
}

#[test]
fn changes_the_rasterizer() {
    let sim_world = &mut ee_sim::World::new();
    let mut f = Fake::default();
    f.answer("rasterizer_screen_count", &[2, 2, 2]).answer("rasterizer_deactivate", &[0]);
    f.answer("menu_width", &[1024]).answer("menu_height", &[768]);
    change_rasterizer(&mut f, &crate::sim_world::WorldCell::isolated(), 1, 0, sim_world);
    let calls = f.calls();
    assert!(calls.starts_with(
        "game_window_client_origin()\nrasterizer_screen_count()\n\
         rasterizer_release_screen(WorldCell { lock_ready: false, .. }, 0)\nrasterizer_screen_count()\nrasterizer_release_screen(WorldCell { lock_ready: false, .. }, 1)\nrasterizer_screen_count()\n\
         delete_effect_batch_buffers()\nrasterizer_deactivate(WorldCell { lock_ready: false, .. })\nverify_rasterizer_deactivated(0)\nrasterizer_select(1)\n\
         gfx_post_set_rasterizer(0)\nmenu_width()\nmenu_height()\ngame_window_width()"
    ));
    assert!(calls.ends_with("change_game_screen(1024, 768, false)\nmanager_relayout_all()\nmini_map()"));
}

#[test]
fn updates_the_interface() {
    let sim_world = &mut ee_sim::World::new();
    let mut f = Fake::default();
    update_interface(&mut f, |f, _| f.actions_process(), sim_world);
    assert_eq!(
        f.calls(),
        "keyboard_refresh()\nmouse_input_lock_enter()\nmouse_refresh()\nmouse_update()\nmouse_input_lock_leave()\n\
         world_read_lock()\nlobby_shown()\nmanager_update_ui()\nworld_read_unlock()\nactions_process()"
    );
    let mut f = Fake::default();
    f.answer("lobby_shown", &[1]);
    update_interface(&mut f, |f, _| f.actions_process(), sim_world);
    assert!(!f.calls().contains("manager_update_ui"));
}

#[test]
fn the_game_starts() {
    let sim_world = &mut ee_sim::World::new();
    let mut f = Fake::default();
    assert_eq!(ui_game(&mut f, 1, 0xffff_ffff, 0, 0, sim_world, crate::sim_world::cell()), None);
    let mut f = Fake::default();
    ui_game(&mut f, 1, EE_SCREENS_UG_OP_PLAYER, 2, EE_SCREENS_UG_PLAYER_HERDS, sim_world, crate::sim_world::cell());
    assert_eq!(f.calls(), "player_register_herds(2)\nplayer_assign_herds(2)");
    let mut f = Fake::default();
    assert_eq!(
        ui_game(
            &mut f,
            1,
            EE_SCREENS_UG_OP_PLAYER,
            2,
            EE_SCREENS_UG_PLAYER_EXISTS,
            sim_world,
            crate::sim_world::cell()
        ),
        None
    );
    let mut f = Fake::default();
    f.text("scenario_extension", b".scn");
    ui_game(&mut f, 1, EE_SCREENS_UG_OP_SCENARIO_OPTIONS, 0, 0, sim_world, crate::sim_world::cell());
    assert_eq!(f.calls(), "scenario_extension(out)\nselect_default_scenario(\"ScenDefault.scn\")");
    let mut f = Fake::default();
    f.answer("header_new", &[3]);
    let file = ee_base::fs::FileHandle::from_raw(9);
    assert_eq!(crate::ui_runtime::ui_game_calls::file_op(&mut f, EE_SCREENS_UG_OP_LOAD_HEADER, file, 0, sim_world), 1);
    assert_eq!(
        f.calls(),
        "header_new()\nheader_set_major(3)\nheader_set_minor(3)\nheader_load_file(3, FileHandle(9))\nheader_delete(3)"
    );
    let mut f = Fake::default();
    ui_game(&mut f, 1, EE_SCREENS_UG_OP_FPU, 1, 0, sim_world, crate::sim_world::cell());
    assert_eq!(f.calls(), "fpu_precision_is_53()\nfpu_set_precision_53()\nfpu_rounding_mode()");
    let mut f = Fake::default();
    ui_game(&mut f, 1, EE_SCREENS_UG_OP_FPU, 0, 0, sim_world, crate::sim_world::cell());
    assert_eq!(f.calls(), "fpu_set_precision_53()");
    let mut f = Fake::default();
    f.answer("communications", &[1]);
    ui_game(&mut f, 1, EE_SCREENS_UG_OP_NEW_CLIENT, 0, 0, sim_world, crate::sim_world::cell());
    assert_eq!(f.calls(), "communications()\ndelete_communications()\nnew_client()\nclient_start_threads()");
    let mut f = Fake::default();
    ui_game(&mut f, 1, EE_SCREENS_UG_OP_NEW_CLIENT, 0, 0, sim_world, crate::sim_world::cell());
    assert_eq!(f.calls(), "communications()");
    let mut f = Fake::default();
    ui_game(&mut f, 1, EE_SCREENS_UG_OP_SERVER_LOAD, 0, 0, sim_world, crate::sim_world::cell());
    assert_eq!(
        f.calls(),
        "server_allow_new_players(false)\nserver_set_load_responses(false)\nserver_set_load_state(true)\n\
         server_set_game_state(2)\nserver_set_humans(1)\nserver_set_multiplayer(false)"
    );
    let mut f = Fake::default();
    ui_game(&mut f, 1, EE_SCREENS_UG_OP_GRAPHICS, 0, 0, sim_world, crate::sim_world::cell());
    assert_eq!(f.calls(), "ui_resume_graphics(1)");
}

#[test]
fn the_builder_music_and_choice() {
    let sim_world = &mut ee_sim::World::new();
    let mut f = Fake::default();
    f.text("form_music", b"menu.mp3");
    ui_game(&mut f, 1, EE_SCREENS_UG_OP_CB_MUSIC, 0, 0, sim_world, crate::sim_world::cell());
    ui_game(&mut f, 1, EE_SCREENS_UG_OP_CB_MUSIC, 1, 0, sim_world, crate::sim_world::cell());
    ui_game(&mut f, 1, EE_SCREENS_UG_OP_CB_MUSIC, 2, 0, sim_world, crate::sim_world::cell());
    assert_eq!(
        f.calls(),
        "form_music(7, out)\nform_set_music(7, \"\")\n\
         form_set_music(7, \"menu.mp3\")"
    );
    let mut f = Fake::default();
    ui_game(&mut f, 1, EE_SCREENS_UG_OP_CIV_CHOOSE, 0, 0, sim_world, crate::sim_world::cell());
    assert_eq!(
        f.calls(),
        "civ_builder_button_blinking(false)\ncbh_set_civ_chosen(true)\ncbh_set_civ_locked(true)\nciv_choice_push()"
    );
}

#[test]
fn the_messages_events_and_actions() {
    let sim_world = &mut ee_sim::World::new();
    let mut f = Fake::default();
    ui_message(&mut f, EE_SCREENS_UI_OP_LOCK, 1, sim_world, crate::sim_world::cell());
    ui_message(&mut f, EE_SCREENS_UI_OP_LOCK, 2, sim_world, crate::sim_world::cell());
    ui_message(&mut f, EE_SCREENS_UI_OP_UNLOCK, 1, sim_world, crate::sim_world::cell());
    assert_eq!(f.calls(), "world_read_lock()\nworld_write_lock()\nworld_read_unlock()");
    let mut f = Fake::default();
    ui_message(&mut f, EE_SCREENS_UI_OP_HOST_GONE, 0, sim_world, crate::sim_world::cell());
    assert_eq!(f.calls(), "set_quit_flag()\nboot_client_host_gone_new()\npost_action(0)\naction_dereference(0)\nclient_disconnect()\ncommunications()\nnew_client()\nclient_start_threads()");
    let mut f = Fake::default();
    ui_message(&mut f, EE_SCREENS_UI_OP_DIALOG_LOG, 8, sim_world, crate::sim_world::cell());
    assert_eq!(f.calls(), "chat_log_dialog(8)");
    let mut f = Fake::default();
    assert_eq!(ui_event(&mut f, EE_SCREENS_UI_EV_MUSIC_VOLUME, 0), Some(0));
    assert_eq!(f.calls(), "conductor()");
    let mut f = Fake::default();
    f.answer("conductor", &[1]).answer("conductor_volume", &[1]);
    assert_eq!(ui_event(&mut f, EE_SCREENS_UI_EV_MUSIC_VOLUME, 0), Some(1.0f32.to_bits() as i64));
    let mut f = Fake::default();
    with_action_batch(&mut f, || {});
    assert_eq!(
        f.calls(),
        "manager_lock_for_copy()\nworld_write_lock()\nworld_write_unlock()\nmanager_unlock_for_copy()"
    );
}

#[test]
fn unwinding_an_action_releases_both_locks_in_reverse_order() {
    let mut f = Fake::default();
    let result = std::panic::catch_unwind(std::panic::AssertUnwindSafe(|| {
        with_action_batch(&mut f, || panic!("cancel command"));
    }));
    assert!(result.is_err());
    assert_eq!(
        f.calls(),
        "manager_lock_for_copy()\nworld_write_lock()\nworld_write_unlock()\nmanager_unlock_for_copy()"
    );
}

#[test]
fn window_events_one_call_ops() {
    use crate::ui_runtime::ui_thread::{
        EE_SCREENS_UI_EV_HAS, EE_SCREENS_UI_EV_SET_MASTER_VOLUME, EE_SCREENS_UI_GLOBAL_CONDUCTOR,
        EE_SCREENS_UI_GLOBAL_WINDOW,
    };
    let mut f = Fake::default();
    f.answer("conductor", &[5]).answer("ui_has_window", &[1]);
    assert_eq!(ui_event(&mut f, EE_SCREENS_UI_EV_HAS, EE_SCREENS_UI_GLOBAL_CONDUCTOR), Some(1));
    assert_eq!(ui_event(&mut f, EE_SCREENS_UI_EV_HAS, EE_SCREENS_UI_GLOBAL_WINDOW), Some(1));
    let bits = 0.5f32.to_bits() as i64;
    assert_eq!(ui_event(&mut f, EE_SCREENS_UI_EV_SET_MASTER_VOLUME, bits), Some(0));
    assert_eq!(f.calls(), "conductor()\nui_has_window()\nui_set_master_volume(0.5)");
}

/// The master volume and the sound question ask for the sound manager: no manager reads 0.0 and false.
#[test]
fn master_volume_and_sound_question_need_the_sound_manager() {
    use crate::ui_runtime::ui_thread::{
        EE_SCREENS_UI_EV_HAS, EE_SCREENS_UI_EV_MASTER_VOLUME, EE_SCREENS_UI_GLOBAL_SOUND,
    };
    let mut f = Fake::default();
    assert_eq!(ui_event(&mut f, EE_SCREENS_UI_EV_MASTER_VOLUME, 0), Some(0));
    assert_eq!(ui_event(&mut f, EE_SCREENS_UI_EV_HAS, EE_SCREENS_UI_GLOBAL_SOUND), Some(0));
    assert_eq!(f.calls(), "sound_manager()\nsound_manager()");
    let mut f = Fake::default();
    f.answer("sound_manager", &[3, 3]).answer("master_volume", &[1]);
    assert_eq!(ui_event(&mut f, EE_SCREENS_UI_EV_MASTER_VOLUME, 0), Some(1.0f32.to_bits() as i64));
    assert_eq!(ui_event(&mut f, EE_SCREENS_UI_EV_HAS, EE_SCREENS_UI_GLOBAL_SOUND), Some(1));
    assert_eq!(f.calls(), "sound_manager()\nmaster_volume()\nsound_manager()");
}

#[test]
fn quick_load_posts_a_distinct_action_and_releases_both_references() {
    let sim_world = &mut ee_sim::World::new();
    let mut f = Fake::default();
    f.answer("new_editor_quick_load", &[73]);
    assert_eq!(ui_message(&mut f, EE_SCREENS_UI_OP_QUICK_LOAD, 91, sim_world, crate::sim_world::cell()), Some(0));
    assert_eq!(f.calls(), "new_editor_quick_load()\npost_action(73)\naction_dereference(73)\naction_dereference(91)");
}
