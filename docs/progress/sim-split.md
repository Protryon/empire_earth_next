# Splitting `ee_sim`

The [unit folders](#folders-inside-units) are in place as of batch 70. All still compile in
`ee_sim`. The rest of this study records the dependency graph and build times at
`d4e878410b` (2026-12-23). To reproduce the graph, use the following commands.

```
python -I tools/port/sim_graph.py lines | edges | items FROM TO | world | cycles
```

The counts of calls alone, of the top layer's ties and of movable tests come from throwaway scripts over the same parser.

## The answer

**A split is not worth it now.** The rules are one cycle of 510 files, 79% of the crate. The two pieces that come off easily are 3% and 6% of the code: taking either away saves at most 0.2 GB of the 2.4 GB that a check of the library needs, and no time that the measurements can see. A change in `units` would still recompile everything above it.

Two changes without any move save more:

1. `cargo test -p ee_sim --lib` compiled the crate twice, because `ee_sim` was its own dev-dependency. That is done: the library build is gone, 51 of 161 seconds of processor time.
2. Incremental builds in the lanes: after a one-line change in `units`, a check costs 29 s of processor time instead of 76, and a test build 72 instead of 167. The price is 5.4 GB of disk a worktree, too much for the dozen worktrees of December 2026, so it stays off.

Moving tests out of the crate is no better half: almost none can go. Folders inside `units/` are worth it, for finding things, not for the compiler.

If memory is what decides later, the one cut that pays is the top layer (proposal 4).

## What the lines are

| Module | Files | Code | Tests in files of their own | Tests beside the code | Test functions | Golden text |
|---|---:|---:|---:|---:|---:|---:|
| units | 432 | 164,254 | 57,743 | 42,165 | 2,653 | 0 |
| astar | 73 | 28,056 | 7,235 | 7,985 | 435 | 0 |
| scenario | 70 | 26,207 | 5,176 | 9,703 | 439 | 16,464 |
| tech | 76 | 23,161 | 6,978 | 7,416 | 397 | 0 |
| combat | 54 | 14,942 | 8,761 | 3,514 | 297 | 0 |
| ai | 48 | 21,228 | 608 | 4,415 | 182 | 11,451 |
| cp | 43 | 15,654 | 3,562 | 2,380 | 190 | 0 |
| world | 53 | 14,832 | 1,299 | 4,087 | 185 | 0 |
| netmsg | 27 | 9,429 | 0 | 4,127 | 142 | 0 |
| app | 33 | 7,354 | 1,094 | 2,091 | 120 | 0 |
| rmap | 15 | 7,553 | 1,101 | 1,679 | 127 | 0 |
| geom | 23 | 3,630 | 778 | 898 | 47 | 22 |
| terrain | 11 | 2,179 | 1,242 | 513 | 47 | 45 |
| formations | 5 | 1,106 | 322 | 320 | 25 | 0 |
| unit_ids | 1 | 1,542 | 0 | 0 | 0 | 0 |
| the 13 smaller ones | 15 | 3,623 | 270 | 605 | 41 | 0 |
| all | 979 | 344,750 | 96,169 | 91,898 | 5,327 | 27,982 |

- "Tests beside the code" are `#[cfg(test)]` items in a file that also has code. The test build compiles code and tests together, up to 530,000 lines, after it has compiled the code alone.
- The test build is not the game's code plus tests: `cfg(not(test))` stands 1,679 times in 234 files, and hosts are replaced by recorders.
- Generated tables are not a cost here: the constants (`*_ids`, `tech_consts`, `save_versions`) are about 3,000 lines, and the db tables are in `ee_data`.
- The golden text is read as one string each. It costs the compiler nothing worth naming.

### Tests that could move to `crates/ee_sim/tests`

Almost none. Of the 96,169 lines of tests in files of their own, about 1,600 name only public items. The rest use private functions, fields or test helpers of the module they test. This was found by names, not by compiling, so read it as "one to three percent". The 91,898 lines beside the code were not looked at one by one; they are there because they test private functions.

Moving also costs: every file in `tests/` is a program to link, and there are 43.

## The graph

Counted by paths in the code without tests, a name that a module re-exports counted for the module that declares it. A method call has no path, and `Type::function` counts as naming the type, so real ties are closer than these numbers say.

- **One cycle holds 510 files and 272,103 lines** (79% of the code), from 15 of the 27 modules. `ids`, `arena`, `order`, `wide_text` and the constants are free of it.
- Below it (it uses them, they don't use it): 99 files, 23,371 lines. Above it: 163 files, 42,390 lines. Beside it: 6,886 lines, most of them the map generator's.
- Files that name the `World` or a view of it hold 83% of the code. Those that don't are the map generator (4,884 lines), most of `terrain` and `geom`, the constants, and leaves all over the other modules.

### What holds it together

1. **The `World` owns every module's state.** `world/state.rs`, `world/player.rs`, `world/environment.rs` and `world/heads.rs` name types of `astar`, `tech`, `ai`, `cp`, `scenario`, `app`, `units` and `combat`, and all of these take a `&World`. These are few edges and all of them are types.
2. **Calls inside the rules.** Leave all types out and count calls alone: 226 files with 171,871 lines still form one cycle.
3. **The top layer.** The computer players (`ai`, `cp`), `scenario`, `netmsg`, the map's objects and the standalone driver are 94,733 lines of code and 32,264 of tests. The rules call into them through 47 functions and modules from 35 files, and name 80 of their types. Cut those 47 and the calls still hold `units` (126 files), `astar` (19), `combat` (19) and nine others in one cycle of 173 files and 135,688 lines.
4. **`units` and `combat` are one thing in two folders**: 61 functions one way, 78 the other.

The 47 functions, by module: `cp` 29, `scenario` 8, `ai` 9, `netmsg` 1. Most are events ("a unit was completed", "a flare arrived", "a town goes") or one question ("the production limit").

## Measurements

One `rustc` each, dev profile, `CARGO_INCREMENTAL=0` as in `heavy.sh`, read with `getrusage`. The machine was full and the memory guard paused compilers, so wall time says nothing: compare processor time, which still differs by up to 15% between equal runs, and peak memory, which differs by about 3%.

| What | Library: processor, peak | Library with tests: processor, peak |
|---|---:|---:|
| Check, today (two runs) | 29 and 25 s, 2.39 and 2.46 GB | 56 and 51 s, 3.68 and 3.57 GB |
| Check, ids, constants and map generation in a crate below (8,862 lines, 2.6% of the code, moved for real) | 32 s, 2.30 GB, and 1 s, 0.24 GB for the new crate | 55 s, 3.54 GB |
| Check, without the standalone driver and its archives (20,258 lines, 5.9%, cut out) | 28 s, 2.27 GB | 58 s, 3.55 GB |
| Test build, today | 56 s, 3.09 GB | 111 s, 5.53 GB |
| Incremental: first check | 33 s, 2.58 GB | 66 s, 3.83 GB |
| Incremental: check after one line in `units/uc_body.rs` | 11 s, 1.86 GB | 18 s, 2.66 GB |
| Incremental: first test build | 70 s, 3.12 GB | 137 s, 5.10 GB |
| Incremental: test build after that line | 22 s, 2.56 GB | 50 s, 4.14 GB |

- Without incremental builds, a rebuild after one line costs the same as the first build: 76 s for a check, 167 s for a test build.
- The driver is `cfg(not(test))`, so cutting it could not make the test crate smaller. Its real crate was not built: the driver was taken out and three uses of it were replaced by stand-ins, to see what is left.
- Not measured: a test build of either candidate, and any build of proposal 4.

## Proposals

| # | What | Gains | Costs |
|---|---|---|---|
| 1 | Done: `ee_sim` no longer depends on itself. Four integration tests watch draws and require the feature `test-rng`, which the gate passes | `cargo test -p ee_sim --lib` compiles one crate: 115 s of processor time instead of 161, and one compiler of 3.1 GB less in the queue | `cargo test -p ee_sim` alone leaves the four out (125 of 5,875 tests); an ignored test in `standalone_world` names them. With the feature the same 5,875 run as before |
| 2 | Incremental builds for the lanes (`heavy.sh` turns them off) | A check after a small change at 40% of the time and 1 GB less | 5.4 GB a worktree for checks and test builds, so only where the disk allows. Large merges gain little |
| 3 | A crate below for ids, constants and map generation | Nothing to feel (table). It is the first step of any other split | 21 files. The trial needed three fixes: `ee_data` as a dependency, a feature for test handles, one blanket `From` written out |
| 4 | The top layer as a crate above: `ai`, `cp`, `scenario`, `netmsg`, the map's objects, the standalone driver | Estimated from the two cuts above: 0.8 GB less for a check of the library and 1 GB or more less for its tests. Changes in the top layer no longer recompile the rules | 47 calls upwards become a trait that the `World`'s owner supplies, and the 80 types go down with the `World`. After a change in `units` both crates compile, so that case gets no faster. Weeks, in files that every lane touches |
| 5 | `combat` or `astar` as crates of their own | None: they call `units` as much as `units` calls them | Not proposed |

The folders are in place. Proposal 3 would be useful only as a step toward 4 if build memory becomes the deciding factor.

## Folders inside `units/`

Batch 70 grouped the unit files by subject in 13 commits. A module keeps its Rust path,
visibility and test configuration. For example, `crate::units::patrol` names the same module
after the move. Start at the [module index](../../crates/ee_sim/src/units/mod.rs) to find
the file behind an import. The C++ initials in file names remain useful for tracing a port.

These figures cover 235 top-level modules and all their children. Run
`python3 -I tools/port/sim_graph.py folders` for the current counts. It counts each file once
and leaves out the module index and the name table pulled in by `include!`.

| Folder | What | Modules | Module files | Code lines | Test lines |
|---|---|---:|---:|---:|---:|
| [`goals/`](../../crates/ee_sim/src/units/goals/) | Orders that a unit carries out: the goal classes, their queue and searches | 24 | 56 | 21,041 | 14,435 |
| [`groups/`](../../crates/ee_sim/src/units/groups/) | Groups, formations, the active group | 11 | 33 | 10,283 | 7,258 |
| [`players/`](../../crates/ee_sim/src/units/players/) | A player: economy, diplomacy, upgrades, statistics | 29 | 61 | 18,664 | 13,163 |
| [`classes/`](../../crates/ee_sim/src/units/classes/) | What a unit class does: creation, buildings, aircraft, ships, conditions, updates | 45 | 79 | 27,465 | 20,592 |
| [`orders/`](../../crates/ee_sim/src/units/orders/) | Orders as they come in: selection, commands, rally points, unit AI | 12 | 14 | 4,159 | 3,229 |
| [`saving/`](../../crates/ee_sim/src/units/saving/) | Saves, archives and roster restoration | 14 | 88 | 20,361 | 6,449 |
| [`unit/`](../../crates/ee_sim/src/units/unit/) | One unit: its life, cargo, hits, actions, records | 33 | 80 | 21,500 | 18,685 |
| [`movement/`](../../crates/ee_sim/src/units/movement/) | Physics models, the physics tick, air traffic | 14 | 22 | 9,517 | 4,393 |
| [`sight/`](../../crates/ee_sim/src/units/sight/) | Line of sight and tile visibility | 4 | 5 | 1,354 | 822 |
| [`images/`](../../crates/ee_sim/src/units/images/) | Doppelgangers and placement ghosts | 15 | 29 | 4,458 | 3,737 |
| [`searches/`](../../crates/ee_sim/src/units/searches/) | Searches over units and tiles | 22 | 42 | 14,812 | 7,301 |
| [`captures/`](../../crates/ee_sim/src/units/captures/) | Records and sweeps for comparison runs | 11 | 17 | 4,581 | 2,210 |
| [`driver/`](../../crates/ee_sim/src/units/driver/) | The tick driver and the standalone game | 1 | 20 | 5,969 | 49 |

Rust resolves a child such as `mod flight;` relative to the directory of a parent loaded with
`#[path]`. A parent with implicit children now uses its own `mod.rs`. Explicit test files move
alongside it. Two town codecs in `driver/` also compile in the player tests. The comparison
tools can still inspect commits from before the move.

A later change to the module names would affect imports and the meaning of `super`. Coordinate
it with work on the affected files. The directory changes here leave those paths intact.

The modules of each folder:

- `goals/`: build, calamity, citizen, citizen_host, explore, gather, gather_spot, gather_world, goal_calls, goal_obj, goal_spec, goal_split, goal_view, goals, host, host_fwd, load, location, patrol, rust_goal, uh_body, unload, waypoints, world
- `groups/`: ag, ag_destinations, ag_fields, ag_host, group, group_host, group_obj, group_obj_tests, grp_fwd_view, patrol_group, shared_formations
- `players/`: game_over, improve, improvement, player, player_areas, player_body, player_civ, player_diplomacy, player_econ, player_events, player_kind, player_lists, player_native, player_objects, player_rest, player_roster, player_save, player_save_members, player_stats, player_tick, player_units, player_upgrades, player_views, players, rts_player_save, stats, tech_cases, town_split, upgrade_media
- `classes/`: animate, cls_air, cls_answers, cls_building, cls_carrier, cls_carrier_host, cls_condition, cls_dispatch, cls_host, cls_level, cls_level_host, cls_move, cls_move_host, cls_status, cls_status_host, cls_transport, kinds, script, uc_anim, uc_body, uc_class, uc_create, uc_host_fwd, uc_is, uc_mock, uc_produce, uc_rest, uc_view, uca_air, ucb_gate, ucb_release, ucg_ground, ucg_sea, uck_dispatch, uck_kinds, ucn_noted, ucp_people, ucs_impact, ucs_shots, ucx_transports, unit_class_fields, upd_entry, update, update_steps, update_views
- `orders/`: ai, boarding, commands, ffi, hack, order_log, rally, research, select, selection, uai_cond, uai_fwd_view
- `saving/`: atc_save, map_save, offline_units, physics_save, save_prim, sync_checksum, town_save, unit_file, unit_load, unit_save, unit_save_views, us_check, us_fill, world_save
- `unit/`: actions, audio, cu_body, cu_cargo, cu_dump, cu_fwd_view, cu_inline, cu_life, cu_misc, cu_more, cu_records, cu_small, cu_transition, cu_view, cu_wheel, cu_world, eu_body, eu_describe, eu_hit, eu_more, graphics_needed, hidden, obj_fields, rec, step, store, turret, u12a_small, unit_bulk, unit_calls, unit_fields, unit_geom, unit_queries
- `movement/`: atc, atc_views, landing, motion, order, physics, physics_tick, pm, pm_air, pm_flight, pm_ground, pm_host, pm_tests, tick
- `sight/`: sight, sight_host, tile_sight, tile_sight_host
- `images/`: dm_body, dm_dop, dm_group_view, dop_calls, dop_contacts, dop_file, dop_load, dop_more, dop_records, dop_repair, dop_save, ghost_body, ghost_make, ghost_more, ghost_view
- `searches/`: msvc_sort, placement, uu, uu_adapt, uu_body, uu_cases, uu_cloak, uu_direct, uu_ffi, uu_fill, uu_gather_tree, uu_host, uu_line, uu_place, uu_reads, uu_search, uu_spots, uu_tests, uu_tiles, uu_world, uu_world_ops, uu_world_tests
- `captures/`: ag_sweep, dry, group_sweep, header_consts, notes, pick_sweep, pm_note, sweep_game, ucbd_note, unit_sweep, uu_note
- `driver/`: tick_driver

## Rules a new crate would keep

- `sim-deps`: every crate that comes out of `ee_sim` goes into `SIM_LAYERS` in `tools/rust_build.py`.
- Its own copy of `clippy.toml`: clippy reads the one beside the crate's `Cargo.toml`, so a copy that drifts stops guarding the lockstep. A check that all copies are equal belongs into `sim-deps`.
- `unsafe_code = "forbid"`, and `sim_locks.py` and `sim_globals.py` look at one `src` folder today: they need the list of crates.
- `cfg(test)` ends at a crate's border: test handles (`UnitHandle::fixture`) need a feature in a lower crate.
- An `impl World` cannot stand outside the crate that declares `World`, and a blanket `impl<K: UnitHandleKey> From<K>` conflicts once the trait is another crate's (`cp::UnitKey` did in the trial).
