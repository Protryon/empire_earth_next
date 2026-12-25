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

Of the 52 functions that had an `ee_` name and only call another function, 16 were pure forwards; their callers use the
other function directly now. The others have a reason to stay, so there is no further pass over them:

- They make the object that the other function needs, such as a private host over the World (`class_find_path`,
  `airplane_circle_side`, `player_units_swapped`, `rts_player_save`).
- They fix an argument and give that case its name (`log_chat`, `reset_graphics_values`, `improve_can_upgrade_class`).
- They stand at the crate's border in front of a private type (`media_strings_io`).

Replays (H3 in the [modernization plan](../MODERNIZATION_PLAN.md)) are a feature, not a cleanup, and need the owner's
decisions on format and scope first.

## Checks

Lanes run the Rust gate and the unsafe census ratchet. The coordinator merges the finished lanes on one integration
branch and runs both game builds, the oracle, render comparison and `tools/gates.sh` there before pushing `rust`.
Simulation results, save bytes and network bytes must not change in any of these passes.
