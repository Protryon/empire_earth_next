# Taking over the ee_sim World migration

Round 67, 2026-12-16. Code checkpoint `424b8f3f21`. Fetch `origin/rust`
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

Use the round 67 or newer scanner for both revisions. The earlier scanner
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
| 66 (`f24e9a4090`) | 6 | 2 | 27 | 8 | 43 |
| 67 (`bbd870f692`) | 0 | 0 | 0 | 0 | 0 |

The same scanner produced every row. World token counts were zero throughout.
The round 67 scanner recognizes simple test-only constants and modules behind
`cfg(any(test, feature = "test-world"))`. That excludes the mock goal owner and
two fixture calls. The round 66 baseline is still 43. CI now rejects any
production World access site or mutable or service static in `ee_sim` via
[test_sim_globals.py](../../tools/port/test_sim_globals.py).

## What changed

The production `GameHooks` registry, free World lookup functions and
`RegisteredWorld` fallback are gone. The game publishes records once per
`WorldCell` and supplies the session to the simulation. Start with
[sim_world.rs](../../crates/ee_game/src/sim_world.rs) and
[game_hooks.rs](../../crates/ee_sim/src/world/game_hooks.rs).
The two remaining measured `ee_game` sites are game-side cell reads and
writes. The shared-session census there reports 18 direct and 40 wrapped
sites. These numbers omit many other `sim_world::cell()` callers.

Live [read tokens](../../crates/ee_sim/src/world/view.rs) carry the owner
that resolves their unit and group links. Publication metadata alone cannot
resolve those links. Probes before installation still return no object.
AI reads must work for a staged player before it has a roster slot, and must
reject the same handle in another world. Render effects keep their original
unit owner through replacement and release. Keep the isolation tests for
these cases, including `ai_reads_follow_the_staged_and_installed_player_across_owners`
and `repair_replacement_and_teardown_use_the_effects_original_units`.

The source inventory reports 15 immutable production statics and zero
mutable statics, ambiguous statics, global services or thread-local slots
in `ee_sim`. There is one thread-local test arena. Run standalone tests
without the `test-world` feature as well as the workspace gate to ensure
production compiles without the fixture.

## Remaining inputs to audit

A zero source count cannot establish replay determinism. The scan follows
one level of short free-function wrappers and cannot resolve arbitrary
aliases, callbacks or macros. It also stops at the crate boundary.
[ee_data rules](../../crates/ee_data/src/ffi.rs) and
[database tables](../../crates/ee_data/src/tables.rs) still use shared
mutable storage. Here are 58 identified calls from `ee_sim/src` at round 67.
Count direct calls to the named table accessors, including the two imported
calls in `scenario/sm_capture_game.rs`. Exclude tests, pure data parsing,
constant lookups and downstream wrappers such as `civ::rules()`.

| Shared data | Sites | Examples |
| --- | ---: | --- |
| World entries | 22 | Pricing, population limits, AI and timing |
| List tables | 22 | Variants, upgrades, unit behaviors and colors |
| Rules | 4 | Civilization defaults, difficulty scaling and epoch media |
| Computer player behaviors | 4 | Placement and AI choices |
| Object staging | 4 | Class loading reads the rows and clears the staging table |
| Targeting and hit factors | 2 | Combat inputs |

The first follow-up should separate data loading from gameplay. Have the
game hand each session an immutable set of loaded rows. Start with the
world entries used by pricing and player logic. Keep loading order, missing
row defaults, rules overrides and address-backed references intact. Test
two sessions with different values for the same row, then interleave ticks.
Move cleanup of the temporary object table to the loader that owns it.
Review other dependencies, callbacks and published record addresses too.
A render snapshot remains separate work.

Prefer a borrowed World or the fields needed by a leaf. Where a callback can
re-enter, use the supplied owner for a short read, release the borrow, make
the callback, then re-resolve any affected IDs before writing. Never acquire
the World again inside an active borrow. Keep the nested-access guard.
Do not stash the owner in World, a static mutex, TLS, a registry or a hidden
callback. Delete obsolete wrappers once their last callers migrate.

Add a regression with two independent worlds using the same IDs. Exercise
reload, retirement or re-entry when applicable. Compare ordered events and
future ticks for interleaved worlds, including after save/load.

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

**Round 67 evidence.** Linux release and test builds passed. The Rust
workspace gate passed after formatting three argument lists. It reported
8,591 passes, eight ignored and no failures. The standalone run without
`test-world` passed nine tests. The Windows x64 MSVC cross-target Clippy
check passed. Native Windows execution and resource packaging remain untested.
The unsafe and globals ratchets, 18 simulation guard tests, WON host coverage,
28/28 scenarios plus corrupt-file checks and the 9,358-line editor comparison
passed. So did the rendering and input tour, two-AI game and LAN game.
Seed 2 save/load matched for 686 ticks after the 2,100-second save.

Linux runtime checks used `bbd870f692`. The Rust changes through `424b8f3f21`
were whitespace only. Units and scenario seeds 2–7 matched all available
goldens, including all six TCST digests. Groups, oracle, effects, calamity,
missile, app and placement passed on seed 2. Across these runs 865 digests
matched and 986 had no golden. No reference files changed.

**Before main.** This was a focused checkpoint. Follow the full matrix in
[The checks](../PORTING.md#the-checks) on the new tip, including late,
transport, the other capture profiles, both save/load runs, data checks and
UI tours. Report exact coverage and any missing checks to the coordinator.
Fetch again before publishing, confirm `origin/rust` is an ancestor of the
tested commit, push that commit to `refs/heads/rust` and verify the remote
SHA. If the remote advanced, integrate the new changes and retest.
