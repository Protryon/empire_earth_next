# Phase H1b Step 1: `extern "C" fn` Classification & Burn-Down List

Verified by `python3 -I tools/port/extern_c_classify.py --check` (uses the same non-test file filter and
regex as `tools/port/unsafe_census.py`, so totals match `extern_c_fn` 1-to-1).

- **Total `extern "C" fn` definitions:** 260
- **(a) Foreign callbacks (keep):** 13
- **(b) Rust-only seams (burn down):** 247
  - Active core crates (`ee_game` non-screens, `ee_base`, `ee_data`, `ee_sim`, `ee_net`): 116
  - Legacy UI / WON / render (`ee_game/src/screens/`, `ee_ui`, `ee_won_gui`, `ee_won_lobby`, `ee_won_net`, `ee_render`): 131

> Note: Win32 `extern "system" fn` callbacks (e.g. `WndProc`, VEH, `timeSetEvent`, `CreateThread` thunk) and
> C Lua `extern "C-unwind" fn` callbacks are real foreign ABI callbacks not counted under `extern "C" fn`.

## (a) Foreign callbacks (keep)

| File | Function | Reason |
| --- | --- | --- |
| `ee_game/src/fixture/comms.rs` | `EETestCommsRefresh` | TestPresentation.dll presentation bridge (`test_profile`, until bridge retired) |
| `ee_game/src/sim_driver/fault.rs` | `fault` | POSIX `sigaction` signal handler (`libc::siginfo_t`) |
| `ee_sim/src/ai/lua_host.rs` | `lua_allocate` | C Lua `lua_newstate` custom allocator (`lua_Alloc`) |
| `ee_sim/src/ai/lua_sort.rs` | `alloc` | C Lua `lua_newstate` allocator in `#[cfg(test)]` (`lua_Alloc`) |
| `ee_sim/src/ai/units_lua.rs` | `alloc` | C Lua `lua_newstate` allocator in `#[cfg(test)]` (`lua_Alloc`) |
| `ee_ui/src/direct.rs` | `EETestUILock` | TestPresentation.dll presentation bridge (until bridge / iced Phase 3 retires it) |
| `ee_ui/src/direct.rs` | `EETestUIFormCount` | TestPresentation.dll presentation bridge (until bridge / iced Phase 3 retires it) |
| `ee_ui/src/direct.rs` | `EETestUIForm` | TestPresentation.dll presentation bridge (until bridge / iced Phase 3 retires it) |
| `ee_ui/src/direct.rs` | `EETestUIFormID` | TestPresentation.dll presentation bridge (until bridge / iced Phase 3 retires it) |
| `ee_ui/src/direct.rs` | `EETestUIFormControlCount` | TestPresentation.dll presentation bridge (until bridge / iced Phase 3 retires it) |
| `ee_ui/src/direct.rs` | `EETestUIFormControl` | TestPresentation.dll presentation bridge (until bridge / iced Phase 3 retires it) |
| `ee_ui/src/direct.rs` | `EETestUIControlIs` | TestPresentation.dll presentation bridge (until bridge / iced Phase 3 retires it) |
| `ee_won_net/src/httpcache.rs` | `release_global_at_exit` | CRT `atexit` callback |

## (b) Rust-only seams (burn down)

### Active core crates

#### `ee_game` (84)

| File | Function | Note |
| --- | --- | --- |
| `ee_game/src/continent_host.rs` | `host` | former C++ callback / host seam (only called by Rust) |
| `ee_game/src/fixture/compound.rs` | `message_hook` | former C++ callback / host seam (only called by Rust) |
| `ee_game/src/fixture/ffi.rs` | `ee_fixture_lobby_work` | former C++ callback / host seam (only called by Rust) |
| `ee_game/src/fixture/poll.rs` | `present_hook` | former C++ callback / host seam (only called by Rust) |
| `ee_game/src/gamecpp/app_direct_ops.rs` | `build_ee_msg` | former C++ callback / host seam (only called by Rust) |
| `ee_game/src/gamecpp/app_direct_ops.rs` | `shutdown_persistents` | former C++ callback / host seam (only called by Rust) |
| `ee_game/src/gamecpp/calamity.rs` | `ee_gamecpp_calamity_call` | former C++ callback / host seam (only called by Rust) |
| `ee_game/src/gamecpp/calamity_io.rs` | `calamity_io_call` | former C++ callback / host seam (only called by Rust) |
| `ee_game/src/gamecpp/calamity_objects.rs` | `cast_call` | former C++ callback / host seam (only called by Rust) |
| `ee_game/src/gamecpp/cheats.rs` | `sweep_parse` | former C++ callback / host seam (only called by Rust) |
| `ee_game/src/gamecpp/cheats.rs` | `sweep_apply` | former C++ callback / host seam (only called by Rust) |
| `ee_game/src/gamecpp/cheats.rs` | `sweep_set_enabled` | former C++ callback / host seam (only called by Rust) |
| `ee_game/src/gamecpp/cheats.rs` | `sweep_levels` | former C++ callback / host seam (only called by Rust) |
| `ee_game/src/gamecpp/cheats.rs` | `sweep_camera` | former C++ callback / host seam (only called by Rust) |
| `ee_game/src/gamecpp/db_media.rs` | `lock_enter` | former C++ callback / host seam (only called by Rust) |
| `ee_game/src/gamecpp/db_media.rs` | `lock_leave` | former C++ callback / host seam (only called by Rust) |
| `ee_game/src/gamecpp/db_media.rs` | `lock_sleep` | former C++ callback / host seam (only called by Rust) |
| `ee_game/src/gamecpp/entry.rs` | `sink` | former C++ callback / host seam (only called by Rust) |
| `ee_game/src/gamecpp/entry.rs` | `empty_shutdown` | former C++ callback / host seam (only called by Rust) |
| `ee_game/src/gamecpp/entry.rs` | `noop_fixture_cb` | former C++ callback / host seam (only called by Rust) |
| `ee_game/src/gamecpp/entry.rs` | `release_instance_mutex` | former C++ callback / host seam (only called by Rust) |
| `ee_game/src/gamecpp/game_actions_cpp_host.rs` | `ga_delete` | former C++ callback / host seam (only called by Rust) |
| `ee_game/src/gamecpp/game_actions_cpp_host.rs` | `ga` | former C++ callback / host seam (only called by Rust) |
| `ee_game/src/gamecpp/msg_host.rs` | `ee_gamecpp_netmsg_host` | former C++ callback / host seam (only called by Rust) |
| `ee_game/src/gamecpp/music_io.rs` | `ee_gamecpp_music_main` | `PlatThreadMain` callback (wrapped by Rust `PlatThreadCreate`) |
| `ee_game/src/gamecpp/persist_world.rs` | `towns_clear` | former C++ callback / host seam (only called by Rust) |
| `ee_game/src/gamecpp/persist_world.rs` | `restore_at_first_tick` | former C++ callback / host seam (only called by Rust) |
| `ee_game/src/gamecpp/persist_world.rs` | `ee_gamecpp_pworld_host` | former C++ callback / host seam (only called by Rust) |
| `ee_game/src/gamecpp/persist_world.rs` | `apply_tech_allowed` | former C++ callback / host seam (only called by Rust) |
| `ee_game/src/gamecpp/persist_world.rs` | `apply_tile_types_at_first_tick` | former C++ callback / host seam (only called by Rust) |
| `ee_game/src/gamecpp/player_hosts.rs` | `ee_plcpp_host` | former C++ callback / host seam (only called by Rust) |
| `ee_game/src/gamecpp/posix_main.rs` | `menu_height` | former C++ `EEMenuHeight` export seam (only called by Rust) |
| `ee_game/src/gamecpp/server_direct.rs` | `cancel_game_callback` | former C++ callback / host seam (only called by Rust) |
| `ee_game/src/gamecpp/startup.rs` | `graphics_shutdown` | former C++ callback / host seam (only called by Rust) |
| `ee_game/src/gamecpp/startup.rs` | `shutdown_threads` | former C++ callback / host seam (only called by Rust) |
| `ee_game/src/gamecpp/startup.rs` | `delete_sound_manager` | former C++ callback / host seam (only called by Rust) |
| `ee_game/src/gamecpp/startup.rs` | `delete_game_objects` | former C++ callback / host seam (only called by Rust) |
| `ee_game/src/gamecpp/startup.rs` | `ee_gamecpp_startup_delete_database` | former C++ callback / host seam (only called by Rust) |
| `ee_game/src/gamecpp/unit_ai_host.rs` | `goal_host_op` | former C++ callback / host seam (only called by Rust) |
| `ee_game/src/gamecpp/unit_objs.rs` | `ee_point_unit_or_tile_hook` | former C++ callback / host seam (only called by Rust) |
| `ee_game/src/gamecpp/window_pump.rs` | `native_hook` | Rust `PlatWindowSetNativeMessageHook` callback (called from Rust `ee_base::plat_sdl`) |
| `ee_game/src/gamecpp/wstr.rs` | `assign_resource` | former C++ callback / host seam (only called by Rust) |
| `ee_game/src/lle/netrecord.rs` | `ee_ne_record_build` | former C++ callback / host seam (only called by Rust) |
| `ee_game/src/path_host.rs` | `ee_game_path_host` | former C++ callback / host seam (only called by Rust) |
| `ee_game/src/preload.rs` | `load_game_error_done` | former C++ callback / host seam (only called by Rust) |
| `ee_game/src/preload.rs` | `ee_preload_main` | `PlatThreadMain` callback (wrapped by Rust `PlatThreadCreate`) |
| `ee_game/src/preload_media.rs` | `effect_free` | former C++ callback / host seam (only called by Rust) |
| `ee_game/src/preload_media.rs` | `music_free` | former C++ callback / host seam (only called by Rust) |
| `ee_game/src/preload_media.rs` | `song_deref` | former C++ callback / host seam (only called by Rust) |
| `ee_game/src/preload_media.rs` | `graphic_load_step` | former C++ callback / host seam (only called by Rust) |
| `ee_game/src/preload_media.rs` | `graphic_unload_step` | former C++ callback / host seam (only called by Rust) |
| `ee_game/src/preload_media.rs` | `rust_lock_enter` | former C++ callback / host seam (only called by Rust) |
| `ee_game/src/preload_media.rs` | `rust_lock_leave` | former C++ callback / host seam (only called by Rust) |
| `ee_game/src/preload_media.rs` | `lock_sleep` | former C++ callback / host seam (only called by Rust) |
| `ee_game/src/preload_media.rs` | `sound_load_step` | former C++ callback / host seam (only called by Rust) |
| `ee_game/src/preload_media.rs` | `sound_unload_step` | former C++ callback / host seam (only called by Rust) |
| `ee_game/src/preload_media.rs` | `music_load_step` | former C++ callback / host seam (only called by Rust) |
| `ee_game/src/preload_media.rs` | `music_unload_step` | former C++ callback / host seam (only called by Rust) |
| `ee_game/src/preload_media.rs` | `music_draw` | former C++ callback / host seam (only called by Rust) |
| `ee_game/src/rts/graphics.rs` | `ee_rtsgcpp_main` | `PlatThreadMain` callback (wrapped by Rust `PlatThreadCreate`) |
| `ee_game/src/rts/mouse_pointer.rs` | `ee_rts_mouse_pointer_main` | `PlatThreadMain` callback (wrapped by Rust `PlatThreadCreate`) |
| `ee_game/src/rts/physics.rs` | `ee_rts_physics_main` | `PlatThreadMain` callback (wrapped by Rust `PlatThreadCreate`) |
| `ee_game/src/sim_driver/ffi.rs` | `ee_sim_driver_after_tick` | former C++ callback / host seam (only called by Rust) |
| `ee_game/src/sim_driver/ffi.rs` | `ee_sim_driver_tick_dump` | former C++ callback / host seam (only called by Rust) |
| `ee_game/src/sim_driver/sim_host.rs` | `run` | former C++ callback / host seam (only called by Rust) |
| `ee_game/src/tech_tree/host.rs` | `ee_gamecpp_tech_host` | former C++ callback / host seam (only called by Rust) |
| `ee_game/src/tech_tree/load.rs` | `tb_save_host` | former C++ callback / host seam (only called by Rust) |
| `ee_game/src/won_front.rs` | `on_game_password` | former C++ callback / host seam (only called by Rust) |
| `ee_game/src/won_front.rs` | `collect` | former C++ callback / host seam (only called by Rust) |
| `ee_game/src/won_front.rs` | `collect` | former C++ callback / host seam (only called by Rust) |
| `ee_game/src/won_front.rs` | `front_host` | former C++ callback / host seam (only called by Rust) |
| `ee_game/src/won_glue.rs` | `free_rust_simple_action` | former C++ callback / host seam (only called by Rust) |
| `ee_game/src/won_glue.rs` | `pack_shift_host` | former C++ callback / host seam (only called by Rust) |
| `ee_game/src/won_glue.rs` | `won_gui_ref` | former C++ callback / host seam (only called by Rust) |
| `ee_game/src/won_glue.rs` | `img_text_browse` | former C++ callback / host seam (only called by Rust) |
| `ee_game/src/won_glue.rs` | `won_rc_free` | former C++ callback / host seam (only called by Rust) |
| `ee_game/src/won_glue.rs` | `open` | former C++ callback / host seam (only called by Rust) |
| `ee_game/src/won_glue.rs` | `forward_event` | former C++ callback / host seam (only called by Rust) |
| `ee_game/src/won_glue.rs` | `glue_host` | former C++ callback / host seam (only called by Rust) |
| `ee_game/src/won_glue.rs` | `send_connect_status` | former C++ callback / host seam (only called by Rust) |
| `ee_game/src/won_glue.rs` | `return_from_game` | former C++ callback / host seam (only called by Rust) |
| `ee_game/src/won_glue.rs` | `start_hosted_game` | former C++ callback / host seam (only called by Rust) |
| `ee_game/src/won_glue.rs` | `sink` | former C++ callback / host seam (only called by Rust) |
| `ee_game/src/won_glue.rs` | `sound_host` | former C++ callback / host seam (only called by Rust) |

#### `ee_base` (15)

| File | Function | Note |
| --- | --- | --- |
| `ee_base/src/codec/ffi.rs` | `collect` | former C++ callback / host seam (only called by Rust) |
| `ee_base/src/fs/path_obj.rs` | `delete` | former C++ callback / host seam (only called by Rust) |
| `ee_base/src/plat_core/string.rs` | `PlatMbsNInc` | former C++ `Plat*` seam (only called by Rust) |
| `ee_base/src/plat_core/string.rs` | `PlatUtf8Decode` | former C++ `Plat*` seam (only called by Rust) |
| `ee_base/src/plat_core/string.rs` | `PlatCp1252ByteOf` | former C++ `Plat*` seam (only called by Rust) |
| `ee_base/src/plat_core/time.rs` | `PlatTimeMilliseconds64` | former C++ `Plat*` seam (only called by Rust) |
| `ee_base/src/plat_core/time.rs` | `PlatSleep` | former C++ `Plat*` seam (only called by Rust) |
| `ee_base/src/plat_sdl/exports.rs` | `PlatCursorShow` | former C++ `Plat*` seam (only called by Rust) |
| `ee_base/src/plat_sdl/exports.rs` | `PlatClipboardSetText` | former C++ `Plat*` seam (only called by Rust) |
| `ee_base/src/plat_sdl/exports.rs` | `PlatClipboardGetText` | former C++ `Plat*` seam (only called by Rust) |
| `ee_base/src/plat_sys/thread.rs` | `mark_started` | `#[cfg(test)]` `PlatThreadMain` callback (wrapped by Rust `PlatThreadCreate`) |
| `ee_base/src/plat_sys/thread.rs` | `return_argument` | `#[cfg(test)]` `PlatThreadMain` callback (wrapped by Rust `PlatThreadCreate`) |
| `ee_base/src/plat_sys/thread.rs` | `second_init` | `#[cfg(test)]` `PlatThreadMain` callback (wrapped by Rust `PlatThreadCreate`) |
| `ee_base/src/ts/golden.rs` | `thread_function` | `PlatThreadMain` callback (wrapped by Rust `PlatThreadCreate`) |
| `ee_base/src/ts/mod.rs` | `ee_ts_thread_main` | `PlatThreadMain` callback (wrapped by Rust `PlatThreadCreate`) |

#### `ee_data` (8)

| File | Function | Note |
| --- | --- | --- |
| `ee_data/src/media.rs` | `enter` | Rust-only media loader / lock callback (`#[cfg(test)]`) |
| `ee_data/src/media.rs` | `leave` | Rust-only media loader / lock callback (`#[cfg(test)]`) |
| `ee_data/src/media.rs` | `sleep` | Rust-only media loader / lock callback (`#[cfg(test)]`) |
| `ee_data/src/media.rs` | `ok` | Rust-only media loader / lock callback (`#[cfg(test)]`) |
| `ee_data/src/media.rs` | `fail` | Rust-only media loader / lock callback (`#[cfg(test)]`) |
| `ee_data/src/media.rs` | `after` | Rust-only media loader / lock callback (`#[cfg(test)]`) |
| `ee_data/src/media.rs` | `unload` | Rust-only media loader / lock callback (`#[cfg(test)]`) |
| `ee_data/src/media.rs` | `keep` | Rust-only media loader / lock callback (`#[cfg(test)]`) |

#### `ee_sim` (8)

| File | Function | Note |
| --- | --- | --- |
| `ee_sim/src/astar/pm.rs` | `after_load_running` | former C++ callback / host seam (only called by Rust) |
| `ee_sim/src/astar/pm.rs` | `after_load_searches` | former C++ callback / host seam (only called by Rust) |
| `ee_sim/src/astar/request.rs` | `ee_path_resolve_graph_searches` | former C++ callback / host seam (only called by Rust) |
| `ee_sim/src/netmsg/ne_records.rs` | `build_one` | former C++ callback / host seam (only called by Rust) |
| `ee_sim/src/units/goal_obj.rs` | `base_host_op` | former C++ callback / host seam (only called by Rust) |
| `ee_sim/src/units/goal_obj.rs` | `inner_op` | former C++ callback / host seam (only called by Rust) |
| `ee_sim/src/units/player_native.rs` | `assign_wide` | former C++ callback / host seam (only called by Rust) |
| `ee_sim/src/units/player_rest.rs` | `ee_player_set_game_result` | former C++ callback / host seam (only called by Rust) |

#### `ee_net` (1)

| File | Function | Note |
| --- | --- | --- |
| `ee_net/src/net/ffi_protocol.rs` | `shutdown` | former C++ callback / host seam (only called by Rust) |

### Legacy UI / WON / render crates

#### `ee_game/screens` (49)

| File | Function | Note |
| --- | --- | --- |
| `ee_game/src/screens/ae_direct.rs` | `run` | former C++ screen / UI callback seam (slated for iced Phase 3) |
| `ee_game/src/screens/area_effect_running.rs` | `buf_io` | former C++ screen / UI callback seam (slated for iced Phase 3) |
| `ee_game/src/screens/civ_direct2.rs` | `cb_answer_write` | former C++ screen / UI callback seam (slated for iced Phase 3) |
| `ee_game/src/screens/civ_direct2.rs` | `cb_answer_delete` | former C++ screen / UI callback seam (slated for iced Phase 3) |
| `ee_game/src/screens/civ_direct2.rs` | `cb_answer_accept` | former C++ screen / UI callback seam (slated for iced Phase 3) |
| `ee_game/src/screens/civ_whole_ffi.rs` | `aes_io_call` | former C++ screen / UI callback seam (slated for iced Phase 3) |
| `ee_game/src/screens/editor_selt_direct.rs` | `main` | `PlatThreadMain` callback (wrapped by Rust `PlatThreadCreate`) |
| `ee_game/src/screens/editor_setlb_direct.rs` | `terrain_line_make` | former C++ screen / UI callback seam (slated for iced Phase 3) |
| `ee_game/src/screens/editor_setlb_direct.rs` | `terrain_line_clone` | former C++ screen / UI callback seam (slated for iced Phase 3) |
| `ee_game/src/screens/editor_setlb_direct.rs` | `terrain_line_free` | former C++ screen / UI callback seam (slated for iced Phase 3) |
| `ee_game/src/screens/editor_setlb_direct.rs` | `terrain_line_assign` | former C++ screen / UI callback seam (slated for iced Phase 3) |
| `ee_game/src/screens/editor_setlb_direct.rs` | `null_line_text` | former C++ screen / UI callback seam (slated for iced Phase 3) |
| `ee_game/src/screens/editor_setlb_direct.rs` | `null_line_from_text` | former C++ screen / UI callback seam (slated for iced Phase 3) |
| `ee_game/src/screens/editor_setlb_direct.rs` | `color_line_make` | former C++ screen / UI callback seam (slated for iced Phase 3) |
| `ee_game/src/screens/editor_setlb_direct.rs` | `color_line_clone` | former C++ screen / UI callback seam (slated for iced Phase 3) |
| `ee_game/src/screens/editor_setlb_direct.rs` | `color_line_free` | former C++ screen / UI callback seam (slated for iced Phase 3) |
| `ee_game/src/screens/editor_setlb_direct.rs` | `color_line_assign` | former C++ screen / UI callback seam (slated for iced Phase 3) |
| `ee_game/src/screens/post_game_ffi.rs` | `ee_screens_pgs_format` | former C++ screen / UI callback seam (slated for iced Phase 3) |
| `ee_game/src/screens/question_answers_ffi.rs` | `seia_export` | former C++ screen / UI callback seam (slated for iced Phase 3) |
| `ee_game/src/screens/question_answers_ffi.rs` | `seia_import` | former C++ screen / UI callback seam (slated for iced Phase 3) |
| `ee_game/src/screens/question_answers_ffi.rs` | `ee_screens_save_send` | former C++ screen / UI callback seam (slated for iced Phase 3) |
| `ee_game/src/screens/question_answers_ffi.rs` | `ee_screens_save_post` | former C++ screen / UI callback seam (slated for iced Phase 3) |
| `ee_game/src/screens/question_answers_ffi.rs` | `boot_yes` | former C++ screen / UI callback seam (slated for iced Phase 3) |
| `ee_game/src/screens/question_answers_ffi.rs` | `boot_no` | former C++ screen / UI callback seam (slated for iced Phase 3) |
| `ee_game/src/screens/scr_direct.rs` | `delete_selected_file` | former C++ screen / UI callback seam (slated for iced Phase 3) |
| `ee_game/src/screens/scr_direct.rs` | `no_custom_campaigns` | former C++ screen / UI callback seam (slated for iced Phase 3) |
| `ee_game/src/screens/scr_direct.rs` | `close_campaign` | former C++ screen / UI callback seam (slated for iced Phase 3) |
| `ee_game/src/screens/scr_direct.rs` | `restore_default_yes` | former C++ screen / UI callback seam (slated for iced Phase 3) |
| `ee_game/src/screens/scr_direct.rs` | `drop_save` | former C++ screen / UI callback seam (slated for iced Phase 3) |
| `ee_game/src/screens/single_player_ffi.rs` | `ee_screens_join_restart_client` | former C++ screen / UI callback seam (slated for iced Phase 3) |
| `ee_game/src/screens/str_direct.rs` | `assign_text` | former C++ screen / UI callback seam (slated for iced Phase 3) |
| `ee_game/src/screens/texts_calls.rs` | `sink` | former C++ screen / UI callback seam (slated for iced Phase 3) |
| `ee_game/src/screens/ui15a_direct.rs` | `cb` | former C++ screen / UI callback seam (slated for iced Phase 3) |
| `ee_game/src/screens/ui15a_direct.rs` | `cb` | former C++ screen / UI callback seam (slated for iced Phase 3) |
| `ee_game/src/screens/ui15a_direct.rs` | `cb` | former C++ screen / UI callback seam (slated for iced Phase 3) |
| `ee_game/src/screens/ui_make.rs` | `won_null_text` | former C++ screen / UI callback seam (slated for iced Phase 3) |
| `ee_game/src/screens/ui_make.rs` | `won_null_from_text` | former C++ screen / UI callback seam (slated for iced Phase 3) |
| `ee_game/src/screens/ui_make.rs` | `won_rooms_make` | former C++ screen / UI callback seam (slated for iced Phase 3) |
| `ee_game/src/screens/ui_make.rs` | `won_rooms_clone` | former C++ screen / UI callback seam (slated for iced Phase 3) |
| `ee_game/src/screens/ui_make.rs` | `won_rooms_free` | former C++ screen / UI callback seam (slated for iced Phase 3) |
| `ee_game/src/screens/ui_make.rs` | `won_rooms_assign` | former C++ screen / UI callback seam (slated for iced Phase 3) |
| `ee_game/src/screens/ui_make.rs` | `won_games_make` | former C++ screen / UI callback seam (slated for iced Phase 3) |
| `ee_game/src/screens/ui_make.rs` | `won_games_clone` | former C++ screen / UI callback seam (slated for iced Phase 3) |
| `ee_game/src/screens/ui_make.rs` | `won_games_free` | former C++ screen / UI callback seam (slated for iced Phase 3) |
| `ee_game/src/screens/ui_make.rs` | `won_games_assign` | former C++ screen / UI callback seam (slated for iced Phase 3) |
| `ee_game/src/screens/ui_make.rs` | `won_stat_make` | former C++ screen / UI callback seam (slated for iced Phase 3) |
| `ee_game/src/screens/ui_make.rs` | `won_stat_clone` | former C++ screen / UI callback seam (slated for iced Phase 3) |
| `ee_game/src/screens/ui_make.rs` | `won_stat_free` | former C++ screen / UI callback seam (slated for iced Phase 3) |
| `ee_game/src/screens/ui_make.rs` | `won_stat_assign` | former C++ screen / UI callback seam (slated for iced Phase 3) |

#### `ee_ui` (10)

| File | Function | Note |
| --- | --- | --- |
| `ee_ui/src/bgtableobj.rs` | `ui_shutdown` | former C++ UI callback seam (slated for iced Phase 3) |
| `ee_ui/src/eventobj.rs` | `drop_rust_event` | former C++ UI callback seam (slated for iced Phase 3) |
| `ee_ui/src/listobj.rs` | `less` | former C++ UI callback seam (slated for iced Phase 3) |
| `ee_ui/src/lle_cpp.rs` | `assign_text` | former C++ UI callback seam (slated for iced Phase 3) |
| `ee_ui/src/lle_make.rs` | `wline_make` | former C++ UI callback seam (slated for iced Phase 3) |
| `ee_ui/src/lle_make.rs` | `wline_clone` | former C++ UI callback seam (slated for iced Phase 3) |
| `ee_ui/src/lle_make.rs` | `wline_free` | former C++ UI callback seam (slated for iced Phase 3) |
| `ee_ui/src/lle_make.rs` | `wline_assign` | former C++ UI callback seam (slated for iced Phase 3) |
| `ee_ui/src/lle_make.rs` | `wline_text` | former C++ UI callback seam (slated for iced Phase 3) |
| `ee_ui/src/lle_make.rs` | `wline_from_text` | former C++ UI callback seam (slated for iced Phase 3) |

#### `ee_won_gui` (8)

| File | Function | Note |
| --- | --- | --- |
| `ee_won_gui/src/clipobj.rs` | `get_text` | former C++ WON GUI callback seam (slated for iced Phase 3) |
| `ee_won_gui/src/clipobj.rs` | `set_text` | former C++ WON GUI callback seam (slated for iced Phase 3) |
| `ee_won_gui/src/clipobj.rs` | `free_text` | former C++ WON GUI callback seam (slated for iced Phase 3) |
| `ee_won_gui/src/compcfg.rs` | `ee_won_cc_append` | former C++ WON GUI callback seam (slated for iced Phase 3) |
| `ee_won_gui/src/compcfg.rs` | `byte_sink` | former C++ WON GUI callback seam (slated for iced Phase 3) |
| `ee_won_gui/src/compcfg.rs` | `unit_sink` | former C++ WON GUI callback seam (slated for iced Phase 3) |
| `ee_won_gui/src/compmade.rs` | `number_sort` | former C++ WON GUI callback seam (slated for iced Phase 3) |
| `ee_won_gui/src/listenobj.rs` | `seen` | former C++ WON GUI callback seam (slated for iced Phase 3) |

#### `ee_won_lobby` (22)

| File | Function | Note |
| --- | --- | --- |
| `ee_won_lobby/src/dlgsplit.rs` | `sink` | former C++ WON lobby callback / host seam |
| `ee_won_lobby/src/eegamefn.rs` | `host` | former C++ WON lobby callback / host seam |
| `ee_won_lobby/src/eeresource.rs` | `ee_won_eeresource_destroy` | former C++ WON lobby callback / host seam |
| `ee_won_lobby/src/eewindow.rs` | `host` | former C++ WON lobby callback / host seam |
| `ee_won_lobby/src/gamelogic.rs` | `u16_to_u32_sink` | former C++ WON lobby callback / host seam |
| `ee_won_lobby/src/gamelogic.rs` | `vec_u8_sink` | former C++ WON lobby callback / host seam |
| `ee_won_lobby/src/gameprv.rs` | `vec_sink` | former C++ WON lobby callback / host seam |
| `ee_won_lobby/src/gameprv.rs` | `lobby_timer_callback` | former C++ WON lobby callback / host seam |
| `ee_won_lobby/src/gameprv.rs` | `lobby_logic_event_hook` | former C++ WON lobby callback / host seam |
| `ee_won_lobby/src/gameprv.rs` | `wide_u32_sink` | former C++ WON lobby callback / host seam |
| `ee_won_lobby/src/lobbyconf.rs` | `sink_vec` | former C++ WON lobby callback / host seam |
| `ee_won_lobby/src/logics.rs` | `ping_body_run` | former C++ WON lobby callback / host seam |
| `ee_won_lobby/src/logics.rs` | `ping_body_check` | former C++ WON lobby callback / host seam |
| `ee_won_lobby/src/logics.rs` | `ping_body_free` | former C++ WON lobby callback / host seam |
| `ee_won_lobby/src/logicshell.rs` | `made_untrack` | former C++ WON lobby callback / host seam |
| `ee_won_lobby/src/modelobj.rs` | `lan_client_add_ref` | former C++ WON lobby callback / host seam |
| `ee_won_lobby/src/modelobj.rs` | `lan_client_release` | former C++ WON lobby callback / host seam |
| `ee_won_lobby/src/modelobj.rs` | `lan_client_set_socket` | former C++ WON lobby callback / host seam |
| `ee_won_lobby/src/netlogicops.rs` | `sink` | former C++ WON lobby callback / host seam |
| `ee_won_lobby/src/netlogicops.rs` | `sink` | former C++ WON lobby callback / host seam |
| `ee_won_lobby/src/netlogicops.rs` | `take` | former C++ WON lobby callback / host seam |
| `ee_won_lobby/src/wonnet.rs` | `ee_won_wonnet_call` | former C++ WON lobby callback / host seam |

#### `ee_won_net` (30)

| File | Function | Note |
| --- | --- | --- |
| `ee_won_net/src/buffer.rs` | `ee_won_bytes_made_adopt` | former C++ WON net callback / factory / virtual seam |
| `ee_won_net/src/buffer.rs` | `ee_won_bytes_made_of` | former C++ WON net callback / factory / virtual seam |
| `ee_won_net/src/cfgobject.rs` | `sink_vec` | former C++ WON net callback / factory / virtual seam |
| `ee_won_net/src/cppcore.rs` | `ee_won_cpp_socket_thread_add` | former C++ WON net callback / factory / virtual seam |
| `ee_won_net/src/debug.rs` | `sink` | former C++ WON net callback / factory / virtual seam |
| `ee_won_net/src/ffi.rs` | `collect` | former C++ WON net callback / factory / virtual seam |
| `ee_won_net/src/ffi_parse.rs` | `collect_wide` | former C++ WON net callback / factory / virtual seam |
| `ee_won_net/src/hostop.rs` | `collect` | former C++ WON net callback / factory / virtual seam |
| `ee_won_net/src/netmade.rs` | `ee_won_netmade_op` | former C++ WON net callback / factory / virtual seam |
| `ee_won_net/src/netmade.rs` | `ee_won_netmade_socketop` | former C++ WON net callback / factory / virtual seam |
| `ee_won_net/src/netmade.rs` | `ee_won_netmade_udp_recvop` | former C++ WON net callback / factory / virtual seam |
| `ee_won_net/src/netmade.rs` | `ee_won_netmade_route_op` | former C++ WON net callback / factory / virtual seam |
| `ee_won_net/src/netmade.rs` | `ee_won_netmade_queue_socket` | former C++ WON net callback / factory / virtual seam |
| `ee_won_net/src/netmade.rs` | `ee_won_netmade_duplicate` | former C++ WON net callback / factory / virtual seam |
| `ee_won_net/src/netmade.rs` | `ee_won_netmade_bind_local` | former C++ WON net callback / factory / virtual seam |
| `ee_won_net/src/opobj.rs` | `ee_won_completion_new_rc` | former C++ WON net callback / factory / virtual seam |
| `ee_won_net/src/rc.rs` | `ee_won_rc_add` | former C++ WON net callback / factory / virtual seam |
| `ee_won_net/src/rc.rs` | `ee_won_rc_release` | former C++ WON net callback / factory / virtual seam |
| `ee_won_net/src/rc.rs` | `fake_free` | former C++ WON net callback / factory / virtual seam |
| `ee_won_net/src/reqhost.rs` | `cpp_host` | former C++ WON net callback / factory / virtual seam |
| `ee_won_net/src/rustref.rs` | `ee_won_rustref_new_conn` | former C++ WON net callback / factory / virtual seam |
| `ee_won_net/src/thread.rs` | `thread_main` | `PlatThreadMain` callback (wrapped by Rust `PlatThreadCreate`) |
| `ee_won_net/src/userstatus.rs` | `body_run` | former C++ WON net callback / factory / virtual seam |
| `ee_won_net/src/userstatus.rs` | `body_check` | former C++ WON net callback / factory / virtual seam |
| `ee_won_net/src/userstatus.rs` | `body_free` | former C++ WON net callback / factory / virtual seam |
| `ee_won_net/src/virt.rs` | `ee_won_virt_socketop_start` | former C++ WON net callback / factory / virtual seam |
| `ee_won_net/src/virt.rs` | `ee_won_virt_socketop_continue` | former C++ WON net callback / factory / virtual seam |
| `ee_won_net/src/virt.rs` | `ee_won_virt_socketop_duplicate` | former C++ WON net callback / factory / virtual seam |
| `ee_won_net/src/virt.rs` | `ee_won_virt_socket_hook` | former C++ WON net callback / factory / virtual seam |
| `ee_won_net/src/virt.rs` | `ee_won_virt_route` | former C++ WON net callback / factory / virtual seam |

#### `ee_render` (12)

| File | Function | Note |
| --- | --- | --- |
| `ee_render/src/dx7/draw_ffi.rs` | `text_job_draw` | former C++ renderer callback / destructor seam |
| `ee_render/src/dx7/rastobj.rs` | `device_enumerated` | former C++ renderer callback / destructor seam |
| `ee_render/src/ge/cppobj.rs` | `bitmap_free` | former C++ renderer callback / destructor seam |
| `ee_render/src/ge/cppobj.rs` | `font_free` | former C++ renderer callback / destructor seam |
| `ee_render/src/ge/cppobj.rs` | `font_bitmap_free` | former C++ renderer callback / destructor seam |
| `ee_render/src/ge/cppobj.rs` | `material_free` | former C++ renderer callback / destructor seam |
| `ee_render/src/ge/cppobj.rs` | `model_free` | former C++ renderer callback / destructor seam |
| `ee_render/src/ge/cppobj.rs` | `texture_free` | former C++ renderer callback / destructor seam |
| `ee_render/src/ge/cppobj.rs` | `surface_free` | former C++ renderer callback / destructor seam |
| `ee_render/src/ge/font_ffi.rs` | `measure` | former C++ renderer callback / destructor seam |
| `ee_render/src/ge/font_ffi.rs` | `measure` | former C++ renderer callback / destructor seam |
| `ee_render/src/ge/startup.rs` | `shutdown` | former C++ renderer callback / destructor seam |
