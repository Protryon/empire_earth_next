# Taking over the ee_sim World migration

Round 60, 2026-12-15. The verified code checkpoint is `afba55544` on
`origin/rust`. The preceding checkpoint was `2a5696491` (round 59; round 58
was `77477c92c`, round 57 was `3af16b73a`). Fetch before working.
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

| Production source measure at round 60 | ee_sim | ee_game |
| --- | ---: | ---: |
| Direct World hooks | 11 | 2 |
| World tokens | 0 | 0 |
| Calls to detected World wrappers | 2 | 0 |
| **World total** | **13** | **2** |
| Separate shared-session count | — | 18 direct + 40 wrapped |
| Explicitly spelled ambient UnitLookup calls above | 0 | 0 |

Across rounds 57–60, the simulation total fell from 38 to 35 to 29 to 21 to 13,
and the game total fell from 10 to 8 to 4 to 3 to 2 (`shared_direct` 35 to 18,
`shared_wrapped` 52 to 40). The 13 simulation sites split into units 10,
scenario 2 and world 1 (`cp/`, `ai/`, `tech/` and `astar/` all reached zero
static World sites, and `ee_game` now holds only `sim_world.rs`'s two
`GameHooks` registration lines). Round 60 deleted `cp::Selection::read` and
`cp::read_unit` (`cp/mod.rs`), gated `tech::store::{with, with_mut}` to tests
after threading `tech::store::{with_in, with_mut_in}` across `tech/` and
`world/tech_view.rs`, deleted `astar::objects::{with_area_object, with_area,
with_continent, with_path_area, with_forest, with_sub, with_sub_in,
with_town_fields_mut}` after migrating callers to `inspect_*_in` and
`with_*_in`, threaded `GameWorld` through `UnitQueries::{inspect_target_for,
inspect_link_for}`, `RecordQuery::live_in`, `eu_more::Game::for_owner`, and
`UnitStep::{for_owner, for_optional_owner}`, and deleted
`gamecpp::records::{read_unit, try_with_unit, with_unit}` in `ee_game`.
Unmigrated `UnitStep::live`, `RecordQuery::live`, `UnitQueries::inspect_target`,
`eu_more::Game`, `GameGroups`, `EeUnitsPlayerRefs`, `RecordUpdate::commit`,
`uu_cases::read_records`, and `GoalOrder` / `GoalMutation` `None`-owner
fallbacks still reach `scenario/world_views.rs` via
`astar/world_view.rs::RegisteredWorld`, while `rec::with_world_unit`
(`with_unit`, `with_unit_and_class`), `rec::{MapSource::read, MapWrite::edit}`,
`player::{with_player, with_player_mut, PlayerQuery::query,
PlayerMutation::apply}`, `player_units::UnitQuery::read`, and
`world::view::RecordRead::inspect` retain their direct `with_world*` hooks until
their remaining callers migrate.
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

## Start round 61

Round 60 eliminated all static World hooks in `cp/`, `ai/`, `tech/`, `astar/`,
and non-registration `ee_game`, and added `GameWorld`-scoped entry points on
`tech::store`, `astar::objects`, `UnitQueries`, `RecordQuery`, `eu_more::Game`,
`UnitStep`, and `gamecpp::records`. Some callers still reach fallbacks. Inspect
the actual changes with `git diff 2a5696491 afba55544 -- crates/ee_sim crates/ee_game`.

Start with the first row. The other rows are independent starting points for
parallel work. Paths are relative to `crates/ee_sim/src` unless indicated.

| Area | Next change and behavior to preserve |
| --- | --- |
| Players and `UnitQuery` | Add `player::{with_player_for, with_player_mut_for}`, `PlayerQuery::query_for`, `PlayerMutation::apply_for`, and `UnitQuery::read_for` (`units/player.rs`, `units/player_units.rs`), and migrate `player*.rs` callers. |
| Map sources and `pm_host` | Add `MapSource::{read_in, read_for, edit_for}`, `MapWrite::edit_for`, and `with_tile*_for` in `units/rec.rs`, and migrate `pm_host.rs`, `rmap/`, `terrain/`, and `cls_*_host.rs`. |
| `uc*` unit record callers | Migrate all remaining `rec::{with_unit, with_unit_and_class, with_unit_class, unit_class_handle, complex_handle}` and `player::with_player*` callers across `units/uc*.rs` so `rec::with_world_unit` can be deleted. |
| `cu*`, `eu_hit`, sight and repair | Migrate all remaining `rec::with_unit*` and `player::with_player*` callers across `units/{cu_*, eu_hit, sight_host, dop_repair, host_fwd, ucb_release, ucp_people, uu_gather_tree, waypoints}.rs`. |
| Combat, CP, app and `RecordRead` | Migrate remaining `rec::with_unit*` and `player::with_player*` callers in `app/`, `combat/`, `cp/`, `tech/tree_objects.rs`, and `world/player_fields.rs`, and add `RecordRead::inspect_for` in `world/view.rs`. |
| Game player lookups and shared session | In `ee_game/src`, migrate all `ee_sim::units::player::{with_player, with_player_mut}` and `ee_sim::units::rec::*` callers to explicit `&WorldCell` owners (allowing central deletion of `player::{with_player, with_player_mut}` and `rec::{with_world_unit, with_unit, with_unit_and_class}`) and cut `shared_direct` / `shared_wrapped` further. |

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
python3 -I tools/scenario_check.py --name r60sc --data "$EE_GATES_TREE" --jobs 2
python3 -I tools/sim_editor.py --data "$EE_GATES_TREE" --exe "$PWD/build/game/ee-sim"
python3 -I tools/sim_oracle.py saveload r60sl --seeds 2 --at 2100 --jobs 1 --clean --data "$EE_GATES_TREE"
```

Run each capture before checking it. A successful simulation exit can still
produce different digests. These commands cover the previous tech-cost regression.

```sh
python3 -I tools/sim_capture.py run r60units --profile units --seeds 2-7 --jobs 2 --data "$EE_GATES_TREE" --exe "$PWD/build/game/ee-sim"
python3 -I tools/sim_capture.py check r60units --profile units --seeds 2-7
```

For nested World panics use `RUST_BACKTRACE=1` and one job. The historical
units crash occurred around game second 300. The Meat Grinder failed at
startup and Carrier Strike also reproduced the scenario bug. Preserve the
first failing log and compare with the starting revision. Do not change
goldens without the owner's approval.

**Round 60 evidence.** Linux release and test builds, Rust gate, nine
standalone tests (extended with two-world `tech::store::{with_in, with_mut_in}`
isolation without global hooks), 3,699 passing ee_sim tests with one ignored,
17 Python guard tests, `won_host_coverage.py`, the unsafe and globals ratchets,
28/28 scenarios (after evaluating `attack_of(goal).target` before locking
`World` in `cls_move_host::attack_target`), editor (9,358 lines),
rendering/input tour, two-AI Hard game (`classic_lua` / `classic_lua`, time-cap
PT 14,788, alive_computers `[2, 3]`) and LAN (`host=2655 joiner=2655`) passed.
Seed 2 save/load matched identically for 686 ticks after loading at 2,100
seconds. Units seeds 2–7 matched all 505 available goldens, including TCST (147
digests without a golden). Groups, scenario (21 digests), oracle (106 digests),
effects (3 digests), calamity (111 digests) and placement (2 digests) passed on
seed 2. Native Windows execution was not tested.

**Before main.** This was a focused checkpoint. Follow the full matrix in
[The checks](../PORTING.md#the-checks) on the new tip, including late,
transport, the other capture profiles, both save/load runs, data checks and
UI tours. Report exact coverage and any missing checks to the coordinator.
Fetch again before publishing, confirm `origin/rust` is an ancestor of the
tested commit, push that commit to `refs/heads/rust` and verify the remote
SHA. If the remote advanced, integrate the new changes and retest.
