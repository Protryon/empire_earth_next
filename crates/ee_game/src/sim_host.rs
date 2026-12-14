//! The table of the game's functions the simulation calls (ee_sim::host::GameHost), registered at startup.

use std::ffi::c_void;

use ee_sim::host::GameHost;

/// The table (crates/ee_sim/src/host.rs).
pub(crate) static GAME_HOST: GameHost = GameHost {
    ee_game_log_on: crate::game_log::ee_game_log_on,
    ee_game_log_tick: crate::game_log::ee_game_log_tick,
    ee_ai_game_seed: || crate::gamecpp::records::user_interface().seed(),
    ee_ai_physics_counters: crate::ai_host::physics_counters,
    ee_game_log_line: crate::game_log::log_line_bytes,
    ee_ai_engine_log: crate::cp_engine::log,
    ee_ai_next_catalog: crate::cp_engine::ais,
    ee_ai_execute: crate::ai_host::exec,
    ee_ai_stance: |player, other, ally| {
        crate::gamecpp::world::ee_gamecpp_world_set_stance(
            crate::gamecpp::records::g_world() as *mut c_void,
            player,
            other,
            i32::from(!ally),
        )
    },
    ee_ai_tribute: |player, received, resource, amount| {
        crate::gamecpp::msg_direct::add_tribute(player, i32::from(received), resource, amount)
    },
    apply_computer_civilization: crate::gamecpp::player_hosts::hosts::apply_computer_civilization,
    defer_computer_restore: || crate::gamecpp::globals::get!(gDeferComputerPlayerRestore),
    base_player_load: crate::gamecpp::player_hosts::hosts::player_load,
    base_player_save: crate::gamecpp::player_hosts::hosts::player_save,
    explore_unseen: crate::gamecpp::player_hosts::hosts::explore_unseen,
    ee_screens_civm_has_power: crate::screens::civ_manager_ffi::ee_screens_civm_has_power,
    ee_screens_ae_recount: crate::screens::area_effect_ffi::ee_screens_ae_recount,
    ee_gamecpp_tech_tree_player: crate::tech_tree::host::ee_gamecpp_tech_tree_player,
    ee_scenariocpp_host_read: crate::gamecpp::scenario_host::host_read,
    ee_scenariocpp_host_world: crate::gamecpp::scenario_host::host_world,
    ee_scenariocpp_world_y: crate::gamecpp::scenario_host::world_y,
    ee_scenariocpp_world_object: crate::gamecpp::scenario_host::world_object,
    ee_scenariocpp_world_create: crate::gamecpp::scenario_host::world_create,
    ee_scenariocpp_world_atom: crate::gamecpp::scenario_host::world_atom,
    ee_scenariocpp_list_op: crate::gamecpp::scenario_host::list_op,
    ee_scenariocpp_round_op: crate::gamecpp::scenario_host::round_op,
    ee_scenariocpp_text_op: crate::gamecpp::scenario_host::text_op,
    ee_screenscpp_aec_media_at: crate::screens::ae_direct::ee_screenscpp_aec_media_at,
    ee_screenscpp_civh_variant_factor: crate::screens::civ_direct2::ee_screenscpp_civh_variant_factor,
    ee_screenscpp_civl_open: crate::screens::civ_direct2::ee_screenscpp_civl_open,
    ee_screenscpp_civl_length: crate::screens::civ_direct2::ee_screenscpp_civl_length,
    ee_gamecpp_tech_node_set_button: crate::tech_tree::load::ee_gamecpp_tech_node_set_button,
    ui_post_saved_group: |group| crate::screens::ui_objects::UiSignal::SavedGroup(group).post(),
    ui_post_background_media: || crate::screens::ui_objects::UiSignal::BackgroundMedia.post(),
    scenario_capture_physics: crate::gamecpp::scenario_host::capture_physics,
    ee_contagion_world: crate::gamecpp::calamity_io::world::ee_contagion_world,
    load_unit_script: crate::gamecpp::unit_ai_host::load_unit_script,
    ee_units_ghost_host: crate::gamecpp::unit_ai_host::ghost_host,
    ee_units_g_calamity_active: crate::gamecpp::unit_map::ee_units_g_calamity_active,
    calamity_class: crate::gamecpp::calamity_objects::class_snapshot,
    ee_units_g_calamity_media: crate::gamecpp::unit_map::ee_units_g_calamity_media,
    ee_units_g_calamity_create: crate::gamecpp::unit_map::ee_units_g_calamity_create,
    ee_gamecpp_play_for_local: crate::gamecpp::utilities::ee_gamecpp_play_for_local,
    ee_gamecpp_civ_add_upgrades: crate::civilization::ee_gamecpp_civ_add_upgrades,
    ee_gamecpp_tech_resource_costs: crate::tech_tree::host::resource_costs,
    ee_gamecpp_tech_obj_cost: crate::tech_tree::objects::ee_gamecpp_tech_obj_cost,
    ee_units_g_in_storm: crate::gamecpp::unit_map::ee_units_g_in_storm,
    ee_gamecpp_fx_place_impact_decal: crate::gamecpp::effect_host::ee_gamecpp_fx_place_impact_decal,
    ee_gamecpp_fx_place_track_decal: crate::gamecpp::effect_host::ee_gamecpp_fx_place_track_decal,
    ee_gamecpp_mx_sight: crate::gamecpp::map_more::ee_gamecpp_mx_sight,
    ee_screens_ae_dereference: crate::screens::area_effect_ffi::ee_screens_ae_dereference,
    goal_dump: crate::gamecpp::unit_ai_host::goal_dump,
    ee_screens_ae_removed_from: crate::screens::area_effect_ffi::ee_screens_ae_removed_from,
    ee_screens_ael_keep_strongest: crate::screens::area_effect_ffi::ee_screens_ael_keep_strongest,
    ee_gamecpp_world_resort: crate::gamecpp::world::ee_gamecpp_world_resort,
    ee_gamecpp_world_clear_ghosts: crate::gamecpp::world::ee_gamecpp_world_clear_ghosts,
    ee_gamecpp_state_doppelganger_push: crate::gamecpp::state::ee_gamecpp_state_doppelganger_push,
    ee_gamecpp_find_loaded_ghost_unit: crate::gamecpp::persist_world::ee_gamecpp_find_loaded_ghost_unit,
    ee_physics_unit_swap_kind: crate::physics::ee_physics_unit_swap_kind,
    ee_app_camera_unit: crate::app::camera_ffi::ee_app_camera_unit,
    ee_rts_unit_invalidate: crate::rts::units::ffi::ee_rts_unit_invalidate,
    ee_gamecpp_minimap_move_unit: crate::gamecpp::minimap::ee_gamecpp_minimap_move_unit,
    ee_gamecpp_minimap_count_cell: crate::gamecpp::minimap::count_cell,
    ee_screens_ael_apply_modifiers: crate::screens::civ_whole_ffi::ee_screens_ael_apply_modifiers,
    ee_screens_aem_create: crate::screens::area_effect_ffi::ee_screens_aem_create,
    ee_screenscpp_camera_clear_unit_a: crate::gamecpp::camera_io::ee_screenscpp_camera_clear_unit_a,
    ee_screenscpp_camera_clear_unit_b: crate::gamecpp::camera_io::ee_screenscpp_camera_clear_unit_b,
    ee_gamecpp_minimap_doppelganger: crate::gamecpp::minimap::ee_gamecpp_minimap_doppelganger,
    ee_screens_ui_post_icon_bar_once: crate::screens::ui_objects::post_icon_bar_once,
    ee_physics_queue_unit_swap: crate::physics::ee_physics_queue_unit_swap,
    ee_rts_world_flush_queued_placements: world_flush_queued_placements,
    ee_rts_world_unit: world_unit,
    ee_ge_pm_set_model: ee_render::model_cache::set_placed_model,
    ee_rts_minimap_ping: minimap_ping,
    ee_screens_aem_find: crate::screens::civ_whole_ffi::ee_screens_aem_find,
    ee_units_snd_get: crate::gamecpp::unit_media::ee_units_snd_get,
    ee_units_snd_media: crate::gamecpp::unit_media::ee_units_snd_media,
    ee_units_snd_play: crate::gamecpp::unit_media::ee_units_snd_play,
    ee_units_snd_volume: crate::gamecpp::unit_media::ee_units_snd_volume,
    ee_units_snd_play_sample: crate::gamecpp::unit_media::ee_units_snd_play_sample,
    ee_units_snd_play_node: crate::gamecpp::unit_media::ee_units_snd_play_node,
    ee_units_snd_node_op: crate::gamecpp::unit_media::ee_units_snd_node_op,
    ee_units_fx_media: crate::gamecpp::unit_media::ee_units_fx_media,
    ee_units_media_get: crate::gamecpp::unit_media::ee_units_media_get,
    ee_units_media_load: crate::gamecpp::unit_media::ee_units_media_load,
    ee_units_btn_get: crate::gamecpp::unit_media::ee_units_btn_get,
    ee_units_btn_acquire: crate::gamecpp::unit_media::ee_units_btn_acquire,
    graphic_part: crate::preload_media::graphic_part,
    graphic_turret: crate::preload_media::graphic_turret,
    ee_units_gobj_fields: crate::preload_media::graphic_object_fields_by_handle,
    player_chat_result: crate::gamecpp::player_hosts::hosts::player_chat_result,
    player_dump_text: |file, text| crate::preload_media::print(file as usize, text),
    execute_player_message: crate::lle::nemsg::execute,
    player_effect_media: crate::gamecpp::player_hosts::hosts::effect_media,
    dock_shortcut: crate::screens::hud_shortcuts::live::dock,
    move_unit_to: crate::gamecpp::player_hosts::hosts::move_unit_to,
    remove_share_bonus: || crate::gamecpp::player_hosts::share_bonus(true),
    ee_game_log_income: crate::game_log::ee_game_log_income,
    ee_gamecpp_civ_reapply: crate::civilization::ee_gamecpp_civ_reapply,
    ee_screens_cb_set_blinking: crate::screens::civ_whole_ffi::ee_screens_cb_set_blinking,
    ee_gamecpp_db_button_release: crate::gamecpp::db_media::ee_gamecpp_db_button_release,
    ee_gamecpp_db_button_acquire: crate::gamecpp::db_media::ee_gamecpp_db_button_acquire,
    ee_rts_player_add_unit: crate::rts::units::ffi::ee_rts_player_add_unit,
    ee_game_log_unit_lost: crate::game_log::ee_game_log_unit_lost,
    ee_gamecpp_civ_load: crate::civilization::ee_gamecpp_civ_load,
    ee_gamecpp_civ_save: crate::civilization::ee_gamecpp_civ_save,
    EEPlayerUnitOperation: crate::gamecpp::player_hosts::hosts::EEPlayerUnitOperation,
    ee_rts_player_save_units: crate::rts::units::ffi::ee_rts_player_save_units,
    ee_screens_ui_in_scenario_editor: crate::screens::ui_objects::ee_screens_ui_in_scenario_editor,
    ee_units_pm_host_effect: crate::gamecpp::pm_host::ee_units_pm_host_effect,
    ee_gamecpp_tech_obj_media: crate::tech_tree::objects::ee_gamecpp_tech_obj_media,
    ee_gamecpp_tech_obj_build_time: crate::tech_tree::objects::ee_gamecpp_tech_obj_build_time,
    ee_app_sight_open_tile: crate::sight_capture::ee_app_sight_open_tile,
    ee_app_sight_open_circle: crate::sight_capture::ee_app_sight_open_circle,
    ee_app_sight_close: crate::sight_capture::ee_app_sight_close,
    ee_rts_player_remove_killed_units: crate::rts::units::ffi::ee_rts_player_remove_killed_units,
    ee_rts_world_add_unit_entry: world_add_unit_entry,
    upgrade_database: std::sync::LazyLock::new(Default::default),
    upgrade_buttons: std::sync::LazyLock::new(Default::default),
    ee_screens_aem_template_media: crate::screens::area_effect_ffi::ee_screens_aem_template_media,
    editor_unit_under_mouse: crate::gamecpp::unit_ai_host::editor_unit_under_mouse,
    insurance_notice: crate::gamecpp::unit_complex_host::insurance_notice,
    graphic_orbital: crate::preload_media::graphic_orbital,
    graphic_wheel: crate::preload_media::graphic_wheel,
    ee_units_cu_host: crate::gamecpp::unit_complex_host::cu_host,
    ee_gamecpp_calamity_class_can_cast: crate::gamecpp::calamity_objects::ee_gamecpp_calamity_class_can_cast,
    ee_units_uu_host_sound_view: crate::gamecpp::unit_ai_host::uu_host_sound_view,
    model_frame: crate::gamecpp::unit_gfx::model_frame,
    tag_chain: crate::gamecpp::unit_gfx::tag_chain,
    world_line: || crate::gamecpp::records::g_rts().mLine,
    ee_units_uc_host: crate::gamecpp::unit_class_host::uc_host,
    ee_units_ub_host: crate::gamecpp::unit_ai_host::ub_host,
    g_free_camera: || crate::gamecpp::globals::get!(gFreeCamera),
    g_sight_updates_enabled: || crate::gamecpp::globals::get!(gSightUpdatesEnabled),
    g_set_ghost_units_changed: |v| crate::gamecpp::globals::set!(gGhostUnitsChanged, v),
    g_ghost_lock: crate::gamecpp::ghost_lock,
    stop_camera_following: || crate::gamecpp::globals::set!(gCameraFollowing, false),
    preload_post: crate::gamecpp::msg_direct::preload_post,
    ui_exists: || crate::gamecpp::globals::have!(gUserInterface),
};

/// Registers the tables with the simulation (before any simulation call).
pub fn register() {
    ee_sim::host::register(&GAME_HOST);
}

fn minimap_ping(point: &[f32; 2]) {
    let at = ee_base::math::types::Ge2DPoint { x: point[0], y: point[1] };
    crate::rts::minimap::with_map_mut(|map| crate::rts::minimap::ping(map, at));
}

fn world_flush_queued_placements() {
    crate::rts::world::ffi::ee_rts_world_flush_queued_placements(crate::gamecpp::records::g_world() as *mut c_void)
}

fn world_unit(id: u32) -> *mut c_void {
    crate::rts::world::g_world_unit(id) as *mut c_void
}

fn world_add_unit_entry(unit: u64, after: u64) {
    crate::rts::world::add_unit_entry(&mut ee_base::shim::ShimFfi, 0, unit as usize, after as usize)
}
