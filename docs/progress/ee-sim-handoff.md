# Taking over the ee_sim World migration

Round 58, 2026-12-15. The verified code checkpoint is `77477c92c` on
`origin/rust`. The preceding checkpoint was `3af16b73a` (round 57; round 56
was `56bcfc886`). Fetch before working.
If the tip has moved, measure it again. This handoff records a checkpoint on
`rust`. The main merge belongs to the coordinator.

## What the owner wants

Keep working autonomously toward **zero implicit access to mutable state in
production ee_sim**. The primary progress measure is the number of static
World access sites. Report runtime frequency and unsafe counts separately
when useful. The owner has asked for six parallel workers where useful, up
to ten. Use separate worktrees from one baseline, assign disjoint files,
integrate centrally, test the combined tree and push verified checkpoints to
`origin/rust`. Leave unrelated local files alone. Never force-push.

Given the same initial state, content, seeds and ordered inputs, independent
worlds should produce the same gameplay state and ordered events each tick.
The game owns the session. A standalone runner should also be able to drive
the simulation without registering a game. Move code across the crate
boundary when necessary. Keep gameplay decisions in the simulation. Supply
external answers as ordered inputs and consume presentation events outside
it. The owner plans immutable render snapshots of a subset of World later.
Keep reads short and defer that redesign.

Read [CLAUDE.md](../../CLAUDE.md) for repository conventions and
[PORTING.md](../PORTING.md#the-checks) for the current Cargo builds and
checks. Older build examples refer to the former C++ build. See
[the input audit](sim-inputs.md) for replay constraints and
[the original threading plan](world-threading-plan.md) for background.

## Establish the baseline

Run from the repository root. Save the starting revision before making edits.

```sh
git fetch origin rust
base=$(git rev-parse origin/rust)
git status -sb
git worktree list
python3 -I tools/port/unsafe_census.py --world-sites ee_sim
python3 -I tools/port/unsafe_census.py --world-sites ee_game
python3 -I tools/port/sim_globals.py --list
rg 'UnitLookup::(Live|Held)\.resolve\(' crates/{ee_sim,ee_game}/src | grep -v assert
```

| Production source measure at round 58 | ee_sim | ee_game |
| --- | ---: | ---: |
| Direct World hooks | 27 | 4 |
| World tokens | 0 | 0 |
| Calls to detected World wrappers | 2 | 0 |
| **World total** | **29** | **4** |
| Separate shared-session count | — | 33 direct + 52 wrapped |
| Explicitly spelled ambient UnitLookup calls above | 0 | 0 |

Across rounds 57 and 58, the simulation total fell from 38 to 35 to 29, and the
game total fell from 10 to 8 to 4 (`shared_direct` 35 to 33). The 29 simulation
sites split into units 21, cp 2, scenario 2, tech 2, astar 1 and world 1. Round
57 retired `UnitLookup::resolve` in `units/ffi.rs` (zero ambient calls remain in
either crate), `astar/cm_inline.rs::continent_point`,
`units/citizen_host.rs::class_tile_size`, `physics.rs::run_after_load`, and
`gamecpp/state.rs` ambient state creation. Round 58 retired `AreaEdit::run` and
`AreaEdit::run_with` (`astar/objects.rs`), `UnitEdit::apply` (`units/eu_records.rs`),
`ClassQuery::query` (`world/unit_class.rs`) and `rec::with_class_ref`,
`rec::unit_player_handle` (`units/rec.rs`), `GameGroups::inspect`'s separate
`with_world` hook (`units/group_host.rs`, adding `GameGroups::for_owner`), and
four game hooks (`gamecpp/map_more.rs` map create/delete and `sim_world.rs`
test-only helpers). Unmigrated `GameGroups` and `EeUnitsPlayerRefs` callers
still reach `scenario/world_views.rs` via `astar/world_view.rs::RegisteredWorld`.
The census follows one level of short,
unambiguous free-function wrappers. Methods, aliases, macros and deeper
call chains can escape it. Trace callers before declaring an access gone.
Moving a hook behind a method or into a new global leaves the problem in place.

The globals scan reports zero ordinary mutable statics, 15 immutable statics
and **one production service**. In
[game_hooks.rs](../../crates/ee_sim/src/world/game_hooks.rs), the process-wide
`HOOKS: OnceLock<GameHooks>` gives callers a registered `GameWorld`. The
registration stays fixed while the World it exposes can change. Follow the
game side in [sim_world.rs](../../crates/ee_game/src/sim_world.rs). The
test-only thread-local World can mask missing dependencies. Run the standalone
test separately without enabling `test-world`.

## Start round 59

Round 58 threaded explicit `GameWorld` owners across all eight Rust goal kinds,
scenario tech walks, `ClassRef::resolve`, `AreaEdit::*_in`, `OwnedGroups`
(`GameGroups::for_owner`), `town_save::{load_file, repair}`, `dm_body` / `dop_*`,
`Shot::action_changed`, `PlayerView::from_world*` tech trees, `cm_queries::area_at_in`
and `region_id_in`, and `ee_game` map lifecycle. Some callers still reach
fallbacks. Inspect the actual changes with
`git diff 3af16b73a 77477c92c -- crates/ee_sim crates/ee_game`.

Start with the first row. The other rows are independent starting points for
parallel work. Paths are relative to `crates/ee_sim/src` unless indicated.

| Area | Next change and behavior to preserve |
| --- | --- |
| Computer players | Migrate the 13 remaining `cp::Change::apply` callers in `cp/player_game.rs`, `ai/next_game.rs` and `ai/units_bind.rs` to `apply_in`, remove the keepalive in `cp/herd_world.rs`, and delete `Change::apply` in `cp/mod.rs`. Thread owners into `cp::Selection::read` callers across `cp/player_game.rs`, `cp/place_game.rs` and `cp/place_capture.rs`. |
| Game unit records | In `ee_game/src`, migrate the 8 remaining callers of `gamecpp/records.rs::{edit_unit, with_unit_mut}` to `edit_unit_in` / `with_unit_mut_in` and delete `edit_unit` and `with_unit_mut`. Migrate `GameGroups` and `read_unit` callers that already hold `&WorldCell`. |
| Unit actions and stores | Thread `&dyn GameWorld` into `ActionReads` (`units/actions.rs`, `uck_kinds.rs`, `upd_entry.rs`, `combat/shot_view.rs`) so `PendingStore::commit` in `units/update_views.rs` drops its `None => with_world_mut` hook and `actions/stores.rs` calls `herd_game::unit_herd_act_in` directly. |
| Doppelganger and sight | Finish threading `GameWorld` into `units/dop_more.rs`, `dop_file.rs`, `tile_sight_host.rs`, `uu_cases.rs` and `dm_body.rs` so `RecordUpdate::commit` (`units/dop_records.rs`) and `DmHost::read`'s `None` hook (`units/dm_body.rs`) retire from production code. |
| Unit geometry and goals | Add `unit_geom::*_in` (`units/unit_geom.rs`) and migrate owned callers (`rust_goal.rs`, `goal_split.rs`, `ucb_gate.rs`, `ucs_impact.rs`, `ucp_people.rs`, `landing.rs`, `citizen_host.rs`, `uc_produce.rs`) plus remaining `goal_obj::{invoke, invoke_io, delete_goal}` callers (`scenario/transport_orders.rs`, `goals.rs`, `uca_flight.rs`). |
| Unit records and groups | Migrate `rec::with_unit` and `rec::with_unit_and_class` (`units/rec.rs`, the last two `world_wrapped` sites) toward `rec::unit_in` / `unit_and_class_in`, and route `units/group_obj.rs` mutations through `GroupHost` so `OwnedGroups` mutates without `PlayerMutation::apply`. |

Prefer a borrowed World or the fields needed by a leaf. Where a callback can
re-enter, use the supplied owner for a short read, release the borrow, make
the callback, then re-resolve any affected IDs before writing. Never acquire
the World again inside an active borrow. Keep the nested-access guard.
Do not stash the owner in World, a static mutex, TLS, a registry or a hidden
callback. Delete obsolete wrappers once their last callers migrate.

Add a regression with two independent worlds using the same IDs. Exercise
reload, retirement or re-entry when applicable. Before declaring the boundary
complete, remove the global registration dependency and compare ordered
events and future ticks for interleaved worlds, including after save/load.
Audit remaining game callbacks and published addresses for implicit inputs.
Zero counted sites alone cannot demonstrate determinism.

## Verify the combined tree

The following Linux examples assume an existing data tree. On the handoff
host the main working directory has `build/data-root`. In a fresh worktree
point `EE_GATES_TREE` at that existing absolute path. Check free space before
starting captures. Use unique run names and remove only your own capture
directories after inspecting results. Transport alone can take about 18 GB.

```sh
export EE_GATES_TREE="$PWD/build/data-root"
export CARGO_TARGET_DIR="$PWD/build/rust"
export PYTHON=python3 SDL_AUDIODRIVER=dummy
python3 -I tools/port/unsafe_census.py --ratchet "$base"
python3 -I tools/port/sim_globals.py
python3 -I tools/port/test_sim_globals.py
cargo test -p ee_sim --test standalone_world
xvfb-run -a python3 -I tools/rust_build.py gate
python3 -I tools/build_game.py -j 5
python3 -I tools/build_game.py --test-profile -j 4
EE_GATES_EXE="$PWD/build/game-test/ee-aoc" bash tools/gates.sh
python3 -I tools/scenario_check.py --name r59sc --data "$EE_GATES_TREE" --jobs 2
python3 -I tools/sim_editor.py --data "$EE_GATES_TREE" --exe "$PWD/build/game/ee-sim"
python3 -I tools/sim_oracle.py saveload r59sl --seeds 2 --at 2100 --jobs 1 --clean --data "$EE_GATES_TREE"
```

Run each capture before checking it. A successful simulation exit can still
produce different digests. These commands cover the previous tech-cost regression.

```sh
python3 -I tools/sim_capture.py run r59units --profile units --seeds 2-7 --jobs 2 --data "$EE_GATES_TREE" --exe "$PWD/build/game/ee-sim"
python3 -I tools/sim_capture.py check r59units --profile units --seeds 2-7
```

For nested World panics use `RUST_BACKTRACE=1` and one job. The historical
units crash occurred around game second 300. The Meat Grinder failed at
startup and Carrier Strike also reproduced the scenario bug. Preserve the
first failing log and compare with the starting revision. Do not change
goldens without the owner's approval.

**Round 58 evidence.** Linux release and test builds, Rust gate, nine
standalone tests, 3,685 passing ee_sim tests with one ignored, 17 Python
guard tests, `won_host_coverage.py`, the unsafe and globals ratchets, 28/28
scenarios, editor (9,358 lines), rendering/input tour, two-AI Hard game
(`classic_lua` / `classic_lua`, time-cap PT 12,625, alive_computers `[2, 3]`)
and LAN (`host=2660 joiner=2660`) passed. Seed 2 save/load matched identically
for 686 ticks after loading at 2,100 seconds. Units seeds 2–7 matched all 505
available goldens, including TCST (147 digests without a golden). Groups,
scenario, oracle (106 digests), effects (3 digests), calamity (111 digests) and
placement (2 digests) passed on seed 2. Native Windows execution was not tested.

**Before main.** This was a focused checkpoint. Follow the full matrix in
[The checks](../PORTING.md#the-checks) on the new tip, including late,
transport, the other capture profiles, both save/load runs, data checks and
UI tours. Report exact coverage and any missing checks to the coordinator.
Fetch again before publishing, confirm `origin/rust` is an ancestor of the
tested commit, push that commit to `refs/heads/rust` and verify the remote
SHA. If the remote advanced, integrate the new changes and retest.
