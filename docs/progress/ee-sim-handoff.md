# Taking over the ee_sim World migration

Round 56, 2026-12-15. The verified code checkpoint is `56bcfc886` on
`origin/rust`. The preceding checkpoint was `12d06c101`. Fetch before working.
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

| Production source measure at round 56 | ee_sim | ee_game |
| --- | ---: | ---: |
| Direct World hooks | 35 | 10 |
| World tokens | 0 | 0 |
| Calls to detected World wrappers | 3 | 0 |
| **World total** | **38** | **10** |
| Separate shared-session count | — | 35 direct + 52 wrapped |
| Explicitly spelled ambient UnitLookup calls above | 3 | 8 |

The simulation total fell from 39 to 38. The 38 sites split into units 26,
astar 4, cp 2, scenario 2, tech 2 and world 2. The UnitLookup search fell from
5 to 3 in the simulation and 16 to 8 in the game. It is a secondary search,
not an addition to the census. The census follows one level of short,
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

## Start round 57

Round 56 removed the last placement resort hook. Orders, AI kill lists,
active-list dumps, town saves, scenario processing, civilization pricing,
camera swaps and selected UI actions now use supplied owners in more paths.
Some still reach fallbacks. Inspect the actual changes with
`git diff 12d06c101 56bcfc886 -- crates/ee_sim crates/ee_game`.

Start with the first row. Its hook can disappear once **both crates** have
migrated their callers. The other rows are independent starting points for
parallel work. Paths are relative to `crates/ee_sim/src` unless indicated.

| Area | Next change and behavior to preserve |
| --- | --- |
| Unit IDs | Replace the remaining `UnitLookup::resolve` calls with `resolve_in(world, id)` in `astar/pm_host.rs`, `cp/place_game.rs` and `units/cu_fwd_view.rs`. Coordinate with the game worker before deleting the fallback in `units/ffi.rs`. Preserve Live versus Held, reload shadowing, invalid IDs and deferred release. |
| Game callers | In `ee_game/src`, trace `gamecpp/camera_io.rs`, `gamecpp/editor_actions_host.rs` and the remaining editor and portrait screens. Pass the existing session from the caller. Verify camera references are released once, even if a callback changes the target. |
| Unit records and actions | Start at `units/rec.rs` with `with_world_unit` and its three counted callers. Use existing `unit_in` and `unit_mut_in` where appropriate. Trace `PendingStore::commit` and `combat/shot_view.rs` for actions still arriving without an owner. |
| Pathfinding | Trace exploration goals into `astar/cm_inline.rs::continent_point` and callbacks into `astar/objects.rs`. Preserve random draw order. Snapshot the tile set before an observer can change or delete the area. |
| Scenario and combat | Trace remaining callers of `scenario/world_views.rs` through combat and scenario callbacks. Pass the caller's owner or borrowed data. Recheck the Pacific scenarios below. |
| Tech and players | Trace `tech/store.rs` and `cp/mod.rs` reads and edits. Keep staged players, live players and reloaded catalogs isolated. Compare the units capture's TCST tech costs on all six seeds. |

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
python3 -I tools/scenario_check.py --name r57sc --data "$EE_GATES_TREE" --jobs 2
python3 -I tools/sim_editor.py --data "$EE_GATES_TREE" --exe "$PWD/build/game/ee-sim"
python3 -I tools/sim_oracle.py saveload r57sl --seeds 2 --at 2100 --jobs 1 --clean --data "$EE_GATES_TREE"
```

Run each capture before checking it. A successful simulation exit can still
produce different digests. These commands cover the previous tech-cost regression.

```sh
python3 -I tools/sim_capture.py run r57units --profile units --seeds 2-7 --jobs 2 --data "$EE_GATES_TREE" --exe "$PWD/build/game/ee-sim"
python3 -I tools/sim_capture.py check r57units --profile units --seeds 2-7
```

For nested World panics use `RUST_BACKTRACE=1` and one job. The historical
units crash occurred around game second 300. The Meat Grinder failed at
startup and Carrier Strike also reproduced the scenario bug. Preserve the
first failing log and compare with the starting revision. Do not change
goldens without the owner's approval.

**Round 56 evidence.** Linux release and test builds, Rust gate, seven
standalone tests, 3,667 passing ee_sim tests with one ignored, 17 Python
guard tests, the ratchet, 28/28 scenarios, editor, rendering/input tour,
two-AI game and LAN passed. Seed 2 save/load matched for 686 ticks after
loading at 2,100 seconds. Units seeds 2–7 matched all 505 available goldens,
including TCST. Another 147 digests had no golden. Groups, scenario, oracle,
effects, calamity and placement passed on seed 2. Windows x64 MSVC Clippy
passed by cross-compilation. Native Windows execution was not tested.

**Before main.** This was a focused checkpoint. Follow the full matrix in
[The checks](../PORTING.md#the-checks) on the new tip, including late,
transport, the other capture profiles, both save/load runs, data checks and
UI tours. Report exact coverage and any missing checks to the coordinator.
Fetch again before publishing, confirm `origin/rust` is an ancestor of the
tested commit, push that commit to `refs/heads/rust` and verify the remote
SHA. If the remote advanced, integrate the new changes and retest.
