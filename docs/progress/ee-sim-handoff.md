# Taking over the ee_sim World migration

Round 65, 2026-12-16. Code checkpoint `c8cb19bb1b`. Fetch `origin/rust`
and measure again if the tip has moved. The main merge belongs to the coordinator.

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

Use the round 65 or newer scanner for both revisions. The earlier scanner
reported 13 direct and wrapped sites at round 60. It missed 361 production
references to the registry adapter and 205 calls to free functions that
bridge to it. Round 65 also excludes standalone `#[test]` functions. This
corrects the round 64 baseline from 239 to 234. Five test references were
removed from the count before measuring round 65.

| ee_sim revision | Direct | Wrapped | RegisteredWorld | Bridge calls | Total |
| --- | ---: | ---: | ---: | ---: | ---: |
| Before round 57 (`9ed54c9cc`) | 35 | 3 | 0 | 262 | 300 |
| 57 (`3af16b73a`) | 32 | 3 | 0 | 182 | 217 |
| 58 (`77477c92c`) | 27 | 2 | 6 | 185 | 220 |
| 59 (`2a5696491`) | 19 | 2 | 218 | 185 | 424 |
| 60 (`0e1f1a126`) | 11 | 2 | 361 | 205 | 579 |
| 61 (`761f71f6c`) | 11 | 2 | 210 | 203 | 426 |
| 62 (`f56686418d`) | 11 | 2 | 137 | 198 | 348 |
| 63 (`4736aafccf`) | 11 | 2 | 87 | 198 | 298 |
| 64 (`975fa3030f`) | 11 | 2 | 66 | 155 | 234 |
| 65 (`c8cb19bb1b`) | 11 | 2 | 47 | 17 | 77 |

World token counts were zero throughout this comparison. At round 65
`ee_game` has two World registration sites and a separate shared-session
count of 18 direct and 40 wrapped. These source counts exclude tests.
They do not measure runtime calls or every indirect path to a global.
For example, a single fallback can serve many callers.

Round 64 supplies the session to path manager operations and graph load
fixups. The test `loaded_owner_can_enqueue_while_the_graph_queue_resolves`
checks queue isolation when a callback adds a request during restoration.
Keep the standalone isolation tests for tech pricing, units, classes,
groups, areas and doppelgangers when replacing the remaining adapters.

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

## Next work after round 65

Round 65 removed 157 production sites. Scenario operations, technology
queries, combat captures and pathfinding now take their session from the
caller in the migrated paths. A search borrows its session on each run.
The callbacks stored between runs do not retain it. Goals pass the owner
of their initial read or mutation to their utility calls. Some initial
reads and mutations still fall back to the registry.

1. Migrate the remaining continent and combat queries. Require a borrowed
   owner from each operation through all its helper methods.
2. Thread sessions through the player, map and unit record helpers. Follow
   calls beyond the scanner's wrapper depth, including `RecordRead` and
   optional owners in goals and placement.
3. Audit game callers that still use `sim_world::cell()` directly. The two
   game hook sites count registration. They do not measure every game-side
   session lookup. Keep the session at the game boundary and pass it down.
4. Delete both the adapter and the game hook registration once all production
   callers have migrated. Audit ambient inputs from shared data separately.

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
