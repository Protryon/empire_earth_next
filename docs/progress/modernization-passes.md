# Modernization passes, December 2026

Surveyed on 2026-12-21 at `5ddfb5eebf`. The counts are text matches and approximate. They show where a pattern
lives, not how many defects there are.

`ee_sim`, `ee_game`, `ee_render`, `ee_net`, `ee_audio` and `ee_data` have no unsafe blocks. The 62 that remain are in
`ee_base` (38), `ee_game_platform` (19) and `ee_lua` (5, accepted). The larger remaining problem is identity:
addresses and ids passed around as plain integers.

## Wave 1 (started 2026-12-21, each branch from `5ddfb5eebf`)

| Branch | Pass | Area |
|---|---|---|
| `rust-ptr1` | Leftover raw pointers, dead pointer helpers, the pointer registry | `ee_sim`, `ee_game` outside the editor and civilization |
| `rust-goal1` | Typed handles, pilot on `GoalId` (about 830 `goal: u64`) | `ee_sim` `units/`, `combat/` |
| `rust-ops1` | Numbered operations to methods and enums | `ee_game` `civilization/`, `editor/` |
| `rust-globals1` | Process globals to owners | `ee_game` `gamecpp/` |
| `rust-safety1` | Unsafe audit, error types, panics on malformed input | `ee_base`, `ee_data`, `ee_net`, `ee_net_tcp`, `ee_models` |
| `rust-fuzz1` | Fuzz targets and a mutation runner on stable (H15) | new files, parsers read only |
| `rust-docs1` | Stale build docs, a manual cross-platform simulation check (G10) | `CLAUDE.md`, `docs/`, workflows |

## Wave 2 (after wave 1 merges: these touch the same files)

1. Typed handles for the other families, using the recipe from the pilot: class, player, then unit (about 3,900
   `unit: u64` mentions, tests included).
2. `type P = usize` in `ee_game`: about 860 functions take handle-like integers.
3. Numbered operations in `ui_host`, `commands`, `gamecpp` and the simulation's 175 sites.
4. `UString` and `UWideString` (about 600 lines) to byte strings and `WideText`.
5. Sentinels and numeric errors in `ee_sim` and `ee_game`.

## Wave 3 (last: renames conflict with everything)

1. C-style names: files such as `ui15a_direct.rs`. The fields (`mFoo`) and the functions (`ee_foo`) are done.
2. Splitting `ee_sim::units` (about 260,000 lines in 400 files, tests included) by domain.
3. Stale lint allowances (293 `unnecessary_cast`, 218 `too_many_arguments`) and one workspace lint policy.

### One-line forwards

These functions had an `ee_` name and only call another function. Callers can call that one directly, and the forward
goes:

- `ee_audio`: `sound/sys.rs` (`report_failed_check`).
- `ee_game`: `civilization.rs` (`civ_add_points`, `civ_apply_level21`, `civ_apply_deferred`);
  `civilization/civ_whole_ffi.rs` (`civ_builder_set_blinking`); `cp_engine.rs` (`cp_engine_folder_hash`);
  `fixture/ffi.rs` (`fixture_start`); `game_log.rs` (`log_chat`); `gamecpp/camera_io.rs` (`camera_set_changed`,
  `camera_set_location`, `camera_follow`); `gamecpp/graphics.rs` (`gfx_frame_done`); `hud/hud_bodies_ffi.rs`
  (`main_form_create_group`); `input/placement_ffi.rs` (`wall_terminate`); `tech_tree/objects.rs` (`tech_obj_cost`);
  `ui_host/ui_calls_ffi.rs` (`ui_resize_game_screen`, `ui_pause_graphics`); `ui_runtime/ui_manager_calls.rs`
  (`create_scenario_editor`, `delete_scenario_editor`); `ui_runtime/ui_manager_ffi.rs` (`reset_graphics_values`).
- `ee_sim`: `combat/ffi.rs` (`combat_within_range`); `netmsg/ne_records.rs` (`ne_type`, `ne_field`);
  `netmsg/records.rs` (`netmsg_record_field`, `netmsg_record_member`); `scenario/entry.rs` (`media_strings_io`);
  `scenario/object_reads.rs` (`scenario_tiles_hash`); `scenario/run_state.rs` (`run_state_new`);
  `scenario/sm_capture_game.rs` (`capture_condition`, `capture_object_end`, `capture_players`, `capture_effect`,
  `capture_player_attribute`, `capture_tokens`); `tech/civ.rs` (`civ_category_count`); `tech/ffi.rs`
  (`epoch_cost_scale`); `units/cls_carrier_host.rs` (`airplane_circle_side`, `airplane_holding_pattern`);
  `units/cls_host.rs` (`class_next_flight_state`); `units/cls_move_host.rs` (`class_find_path`, `class_next_waypoint`,
  `class_path_to_goal`, `class_flee`, `class_flee_attacker`); `units/cu_life.rs` (`complex_step_aside`);
  `units/goal_obj.rs` (`goal_counter`); `units/improve.rs` (`improve_can_upgrade_class`, `upgrade_set_range`);
  `units/player_body.rs` (`player_units_swapped`); `units/rts_player_save.rs` (`rts_player_save`); `units/stats.rs`
  (`upgrade_set_max_velocity`); `units/unit_bulk.rs` (`complex_reset`).

Replays (H3 in the [modernization plan](../MODERNIZATION_PLAN.md)) are a feature, not a cleanup, and need the owner's
decisions on format and scope first.

## Checks

Lanes run the Rust gate and the unsafe census ratchet. The coordinator merges the finished lanes on one integration
branch and runs both game builds, the oracle, render comparison and `tools/gates.sh` there before pushing `rust`.
Simulation results, save bytes and network bytes must not change in any of these passes.
