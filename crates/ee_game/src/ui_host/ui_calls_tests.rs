//! ui_calls.rs over the recording fake: each moved member's and case's C++ calls, in the C++ order.

use super::*;
use crate::ui_host::game_cpp::Fake;

#[test]
fn graphics_start_requests_redraw_before_resuming() {
    let mut f = Fake::default();
    start_graphics(&mut f);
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
fn the_fpu_is_put_back_only_when_it_changed() {
    let mut f = Fake::default();
    f.answer("fpu_rounding_mode", &[1]);
    restore_fpu(&mut f);
    assert_eq!(f.calls(), "fpu_precision_is_53()\nfpu_set_precision_53()\nfpu_rounding_mode()\nfpu_round_to_nearest()");
    let mut f = Fake::default();
    f.answer("fpu_precision_is_53", &[1]);
    restore_fpu(&mut f);
    assert_eq!(f.calls(), "fpu_precision_is_53()\nfpu_rounding_mode()");
}

#[test]
fn the_messages_and_actions() {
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
fn quick_load_posts_a_distinct_action_and_releases_both_references() {
    let sim_world = &mut ee_sim::World::new();
    let mut f = Fake::default();
    f.answer("new_editor_quick_load", &[73]);
    assert_eq!(ui_message(&mut f, EE_SCREENS_UI_OP_QUICK_LOAD, 91, sim_world, crate::sim_world::cell()), Some(0));
    assert_eq!(f.calls(), "new_editor_quick_load()\npost_action(73)\naction_dereference(73)\naction_dereference(91)");
}
