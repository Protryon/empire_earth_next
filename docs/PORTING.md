# The working guide

This is the one page to read before starting work. It covers:
- where the code stands;
- how work flows between branches, for one agent or several;
- the checks a round must pass;
- the lessons that cost the most to learn.

The C++ is all ported ([PORT.md](../PORT.md)). The work since is on the Rust itself, so the page keeps its old name but
not the old goal. The long background is in [RUST_PLAN.md](RUST_PLAN.md).

## The goal

**Rust that is written as Rust.** Every round moves a part of the code from the C++'s shape to its own: typed ids and
handles in place of integers, methods in place of numbered operations, `Option` and `Result` in place of 0 and -1, owned
values in place of process globals and locks. [idiomatic.md](idiomatic.md) says what is left, and
[MODERNIZATION_PLAN.md](MODERNIZATION_PLAN.md) holds the larger tracks. Mods have a guide of their own:
[MODS.md](MODS.md).

**Behaviour must not change in such a round.** The oracle and the captures (below) compare every round's
simulation with the reference bit for bit.
- A sim-visible change waits for a re-baseline window, which the owner opens, usually right after a `main` merge.
  Examples: a sort's tie order, a pool's order, a container's iteration order.
- Prepare such a change on a side branch, together with its measured oracle difference.

## Where it stands

| Measure | Tool |
|---|---|
| Unsafe code, and Rust with the shape of C (functions with three or more plain integers, dispatch by number, `ee_*` names, C types), by crate | `python -I tools/port/unsafe_census.py`; `--ratchet BASE` fails when a count rises |
| Locks, atomics, statics and thread locals of `ee_game` | `python3 -I tools/port/game_statics.py` |
| Locks in `ee_sim` (none may be there) | `python3 -I tools/port/sim_locks.py` |
| Global state of `ee_sim` | `python3 -I tools/port/sim_globals.py`; `--ratchet BASE` |

`tools/port_metrics.py` measured the port. Its C++ columns are 0 now; `rust_lines`, `unsafe` and `layout` still count.

A lane's own figures are in its progress file (below).

## Branches and the flow of work

| Branch | Role |
|---|---|
| `rust` | Staging. Every round merges here and is pushed as soon as it passes the staging check: both builds link without errors, the Rust gate and rustfmt pass. |
| `main` | Gated. It takes a `rust` tip only after the **full check**, gates included, passes on that tip. Then `main` is merged back into `rust`. |
| `rust-<lane><N>` | One round, in its own worktree: `git worktree add -b rust-units22 ../empire_earth_next-units22 origin/rust`. |

- **Merge, never rebase.** Fetch before you push; the owner also pushes from a Mac.
- Never push to `upstream`.
- One concern per commit. Commit messages end with the session's co-author line.
- **Merge `origin/rust` into your round whenever it moves, and once more before you report.** Rounds stage one at
  a time, so a tip based on an older `origin/rust` usually conflicts with a round staged since.
- **Conflicts:**

| File | How to resolve it |
|---|---|
| `PORT_LEARNINGS.md` | The union: `python -I tools/port/pl_union.py PORT_LEARNINGS.md`. |
| A file one side converted CRLF↔LF | It conflicts as a whole file. **Never take one side.** Do a three-way merge on normalized line endings, then check no binding or case was lost; the link catches only some losses. |
| Code | Keep both sides' intent. A file the other side deleted stays deleted: look for one that came back with `git diff --stat` against both parents. |

## The fields' new names

The records' fields had the C++ names (`mPlayerID`). They have Rust's now (`player_id`), given in one commit for each
crate that defines them: `ee_render`, `ee_game`, `ee_data`, `ee_sim`. Each commit changes hundreds of files. A branch
from before them has two ways over. Both start from a clean work tree, and neither loses the branch's history.

**First see whether an ordinary merge conflicts.** This changes nothing in your files:

```
git fetch origin
git merge-tree --write-tree --name-only HEAD origin/rust
```

It prints one line (a tree's id) when there is no conflict, and otherwise the files that conflict, too.

| Result | What to do |
|---|---|
| No conflict | Merge `origin/rust` as usual, then compile (below). If the compiler finds old names, see "After an ordinary merge". |
| Conflicts | `git merge` would conflict wherever the branch changed a line beside a renamed one. Use `follow`. |

### `follow`: the tool brings the branch over

In bash, in the branch's worktree (`python3` where there is no `python`):

```
mkdir -p build
git show origin/rust:tools/port/snake_fields.py > build/snake_fields.py
python -I build/snake_fields.py follow --trailer "Co-Authored-By: ..." origin/rust
```

- `git show` is there because an older branch does not have the tool, or not the newest one.
- `--trailer` is the last line of the commit messages it writes. Without it they have no co-author line. `--jobs N`
  limits the compiler.

For each rename listed in `tools/port/snake_fields.txt` on `origin/rust` it:

1. merges the commit before the rename, still with the old names, and commits that merge;
2. gives the branch's own code the new names, by compiling again and again until no old name is left. The compiler has
   to name the uses of a field name that several crates have. `here, round 1: 42 errors, 27 uses in 7 files` is this
   work and no failure;
3. compiles the code for Windows and macOS too, where the target is installed
   (`rustup target add x86_64-pc-windows-msvc aarch64-apple-darwin`). It says which it left out;
4. commits the new names and merges the rename.

One call does all renames in a row and leaves out those that the branch has. A rename is done at `ee_render: FOLLOWED`,
the whole run when the last line is `DONE`. A `DONE` before that ends only a step.

**It takes long**: two renames took 90 minutes on a busy machine with 12 cores, nearly all of it some 30 compiler runs.
Start it in the background with its output in a file. The compiler's output goes to the worktree's `build/` (2.3 GB).
Don't edit, switch branches or build in that worktree meanwhile.

**Afterwards**, merge what came to `rust` after the last rename, and check:

```
git merge origin/rust
cargo check --workspace --all-targets --features ee_sim/test-rng
```

The tool only compiles. The tests and the rest of the branch's checks are still yours to run.

**What was tried with the functions' names** (2026-12-24, on an older branch): `ee_audio` went through by itself. In
`ee_game` (118 functions, 95 files) the first pass was done and compiled on all three systems, but the job reached its
limit of two hours during the second, confirming pass. The rest of `ee_game` was done by hand: the comparison that only
names differ, the commit and the merge. `ee_sim`'s functions were not tried. On a busy machine allow more than two hours,
or start the command again after each crate.

It stops, with the reason (`NOT DONE: ...`), when:

- the work tree has changes: commit them, since the tool writes to the same files. A merge still open counts too;
- the commit before the rename conflicts with the branch: the merge is left open. Solve it as usual, commit it, and run
  the command again;
- the compiler finds an error that is no old name: the merge before it left the branch broken; repair and commit that;
- the branch has a field with the new name beside the old one, in the same struct: rename one of them by hand;
- a rename has anything in it but names, or the tool changed anything but names on the branch.

**To go on after a stop, or after you stopped it yourself:** `git checkout -f` puts back the files it was changing (not
while you are solving a conflict: it would throw that away). Then run the same command again. The merges and renames it
has committed stay, and it goes on from there. To undo everything, note `git rev-parse HEAD` before the first run and
`git reset --hard` to it.

### After an ordinary merge

Code that only the branch has keeps the old names, and the branch does not compile:

```
error[E0609]: no field `mGameWindowWidth` on type `&EeAppSettingsFields`
error[E0560]: struct `LoadedGraphic` has no field named `mModel`
```

- With the merge still open, because it conflicts: `git merge --abort`, then `follow` as above.
- With the merge committed, all four renames in it: one run for all crates, about 6 to 10 minutes. Then look at
  `git diff` and commit it:

  ```
  python -I tools/port/snake_fields.py rename ee_sim --target x86_64-pc-windows-msvc --target aarch64-apple-darwin
  ```

  It may end with `NOT DONE: these errors name no old field`. The names are changed all the same; the errors it prints
  are what else the merge broke, such as a function with another name or a field with another type. Repair those by
  hand and run it once more.

  Give both targets. The tool also takes away each `allow(non_snake_case)` that nothing needs any more. Without the
  targets it does not see the names in code for other systems and takes away some that are still needed.
  It says `0 names` when the crate's own fields are all renamed; it still repairs the uses.

### The functions' new names

Functions such as `ee_units_map_load` lose the `ee_` and the old crate's word: `map_load`. The names are in
`tools/port/ee_functions.txt`, and each crate's commit is listed in `snake_fields.txt` like the fields', so `follow` takes
a branch over both. After an ordinary merge run `snake_fields.py functions CRATE`, with the two targets as above, for each
crate whose functions the merge renamed. It stops when a file of the branch has something else with the new name:
rename that by hand.

### Rules

- **Don't merge a rename by hand with `-s ours`.** It drops whatever else is in the merged commit, without a word.
- New fields get Rust's names. Texts keep the old ones, because others read them: the columns of `data/db`, what Lua and
  mods see, saves and dumps.

## How a round works

A round is one lane's unit of work. It takes about a day, in one worktree, with up to three helper agents ("forks")
in their own worktrees, merged back with `--no-ff`.

**What counts:** patterns that are gone, by the measures above, with no other count up. Moving a pattern to another file
or renaming it scores nothing. A round never raises the unsafe count and never adds a lock or a global to `ee_sim`.

**What to write at the end of a round:**
- A section in the lane's `docs/progress/<area>.md`: what moved, measures, what's left.
- A `PORT_LEARNINGS.md` section for anything that cost time.
- A report: tip sha, measures, every check's result line, edits outside the lane, behaviour changes, what's left.

**Lanes and their areas:** [progress/README.md](progress/README.md) lists the current ones and the finished steps. A
lane's progress file is its memory between rounds: read its latest round first.

Stay off other lanes' files, except for the few lines a move needs, and list those edits in your report.

## Running the work with several agents

This is how the work has run since November 2026: one coordinator and six or seven lane agents at once, each lane
in its own worktree. It works as well for one agent working alone. Skip the coordinator parts.

### The roles

- **The owner** decides scope, approves any change to a rule, behaviour or format, and opens re-baseline windows.
- **The coordinator** writes each round's brief and starts the lane. When a lane reports, the coordinator stages
  its tip onto `rust` and starts its next round at once, so no area sits idle. It also runs the full check and the
  `main` merges, and passes messages between lanes. It doesn't write lane code, and it doesn't resolve a lane's code
  conflicts.
- **A lane lead** runs one round: it plans the round, runs forks, merges `origin/rust`, runs the check set and
  reports.
- **A fork** does one narrow piece of a round in its own worktree and hands back to its lead.

### A round's brief

Every round starts from a short brief. A lane resumed after a stop gets the same brief back. It has these parts:
1. **Where you work:** the worktree, and the new branch `rust-<lane><N+1>` made from the previous round's tip. Merge
   the current `origin/rust` first.
2. **The last round in one line:** its counts against the target.
3. **The order of work:** the previous round's "what's left", sorted and with one target each. Typical targets:
   "no numbered operation in this module", "family F off the census".
4. **Checks:** the lane set from "The checks", plus anything particular to the round. Name known failures that
   come from elsewhere, so the lane reports them instead of chasing them.
5. **Before you report:** merge the current `origin/rust`, build, and rerun the checks that merge touches.

**Step 0.** When a lane's tip can't be staged because it conflicts with a round staged since, the coordinator aborts
the merge and gives the conflict to that lane's next round as step 0:
- merge `origin/rust` and resolve the conflict, keeping both sides' intent;
- run the builds, the rust gate, the oracle and `gates.sh`;
- write the merged sha to `build/<lane><N>/STAGE_ME.txt`.

The coordinator watches for that file and stages the sha while the lane carries on with the rest of its round.

### Forks

- A lead runs up to three forks at once, in the background, each in its own worktree on a branch
  `rust-<lane><N>-<letter>`.
- Give a fork a narrow list of steps, about two hours of work. Fork sessions end after about three hours.
- Tell each fork what the other forks are deleting, so two forks don't edit the same lines.
- **Commit often.** A usage stop or a session restart loses uncommitted work.
- A fork writes its report to `<its worktree>/build/FORK_<X>_REPORT.md`, ending with `FORK <X> DONE`, before its
  final message. A lead that has to hand back early can then point at the reports still to come.
- The lead merges each fork with `--no-ff`, one at a time. After each merge: build, then the rust gate. Then the lead
  removes the fork's worktree.

### Resuming after a stop

Sessions stop: usage limits, restarts, context. Nothing is lost, as long as the work was committed or is still in
the worktree. To resume:
1. In the lead worktree and every fork worktree, run `git status`, `git log --oneline <base>..HEAD` and
   `git diff --stat`.
2. Uncommitted edits: finish them if the intent is clear and they build. Otherwise
   `git stash push -m "<lane> stopped work"` and say so. Never discard work silently.
3. Keep `build/<lane><N>/NOTES.md` in the lead worktree: the brief's key points and progress so far. A resumed lead
   reads it first.

### Staging a reported round (the coordinator)

In the main checkout, on `rust`:
1. Fetch, then fast-forward to `origin/rust`.
2. `git merge --no-ff <tip>`. A conflict in `PORT_LEARNINGS.md` alone: resolve it with `tools/port/pl_union.py` and
   commit. Any other conflict: `git merge --abort`, and the conflict goes back to the lane (step 0 above).
3. Run `cargo fmt --all --check`.
4. Run `tools/build_game.py` and `tools/build_game.py --test-profile`. All the exes must link without errors.
5. Fetch again and confirm `origin/rust` is still an ancestor, then push.

Look for files that the merge brought back with `git diff --stat` against both parents. (`resurrect_check` looks only at
C and C++ files.)

With many lanes at once, the coordinator gathers their tips in one **landing batch**: a branch from `origin/rust` into
which the tips are merged one after the other. The lanes merge the newest batch before they hand in, each runs the tests
of what it changed, and the full suites and live gates run once, on the finished batch.

A docs-only change can be fast-forwarded onto `origin/rust` without the builds.

Stage one round at a time. Each staging moves `origin/rust`, and the lanes merge it.

### Between lanes

- **When one lane's change breaks another lane's test,** tell the lane that owns the test. Fix it there, not in the
  other lane's files.
- **When two lanes need the same class,** one lane owns it for the round and the brief says so. The other lane
  touches only the lines it needs, such as a kind or deleter line, and lists them.
- **A sim-visible change** goes on a side branch together with its oracle difference, and waits for a re-baseline
  window. An example is a sort's tie order. A lane never re-baselines the shared oracle reference itself.

### The full check and a `main` merge

Every few rounds, the coordinator does the following on a `rust` tip:
1. Run the full check set (see "The checks"): every capture profile, both saveload runs, every tour, the data
   gate. (`gates.sh --legacy` was retired from it on 2026-12-03.)
2. If it passes, merge that tip into `main`.
3. Merge `main` back into `rust`, and take a new oracle reference on that tip.

Media releases are published only at a `main` merge (CLAUDE.md, "Data and release rules").

### Disk

Every worktree's `build/` grows to 10–30 GB, and capture runs reach 18 GB. Seven lanes share one disk.
- Delete each capture run as soon as its result is read.
- Delete `build/rust/debug/incremental` after a rust gate.
- Remove each fork's worktree after its merge, and each merged lane worktree.
- Check `df -h` before captures, workspace tests or `gates.sh`. Under about 15 GB free, wait or clean rather than start one.
- Never delete outside your own worktrees. Use literal absolute paths in `rm -rf`.

## Two rules for replacing numbered operations

- **Every case has its place in the new code.** When an operation's constant disappears, watch the build for
  `unreachable_patterns` warnings: a `match` arm that named the deleted constant compiles as a catch-all and swallows
  every later operation. One round found one only that way.
- **Replay tests supply recorded host responses.** When an operation moves to a typed interface, keep any replay-only
  variant under `#[cfg(test)]` and preserve the numbers of the recorded operations.

How the C++ itself was moved (records, kind tags, shims, host operations) is in this file's history
(`git log -p -- docs/PORTING.md`) and in PORT_LEARNINGS.md.

## The checks

Gates are listed in [CLAUDE.md](../CLAUDE.md) "Gates"; the harness is in
[tools/harness/README.md](../tools/harness/README.md). A **round** runs the lane set below on its final merged tip.
The **full check** before a `main` merge runs all of them.

| Check | Command | Pass |
|---|---|---|
| Builds | `python -I tools/build_game.py` (both programs) and `python -I tools/build_game.py --test-profile` | `build/game/{EE-AOC,EE-SIM}.exe` and `build/game-test/EE-AOC.exe` built cleanly |
| Rust gate | `python -I tools/rust_build.py gate` (language catalogs, simulation dependencies and locks, the iced views' coverage, tests, the standalone replay, clippy, rustfmt) | `rust gate: PASS` |
| Oracle | `python -I tools/sim_oracle.py run NAME --seeds 2-7 --jobs 2`, then `python -I tools/sim_oracle.py compare ref NAME` | all six seeds `identical`. `ref` is the shared reference in the main checkout's `build/rust_oracle`, taken on a `rust` tip: merge `origin/rust` before comparing. |
| Captures | `python -I tools/sim_capture.py run NAME --profile P --jobs 2`, then `... check NAME --profile P` | `sim capture: PASS`. Rounds run `oracle` and `late`, plus the profiles whose tags cover the code they changed: units → `units`, `transport`; effects → `effects`, `calamity`; scenario → `scenario`; groups → `groups`. The profiles and their tags are in `tools/sim_capture.py` `PROFILES`. A capture run is large (transport about 18 GB): delete it once read. |
| Saveload matrix | `python -I tools/sim_oracle.py saveload NAME --settings oracle,calamity,late,space,next,plains-medium-3ai --seeds 2 --at 1000,1900 --jobs 2 --clean --expect tools/saveload_expect.txt` | `saveload expect: PASS` |
| Plain saveload (full check only) | `python -I tools/sim_oracle.py saveload NAME --seeds 2-7 --at 600,1350,2100 --jobs 2 --clean` | `saveload: PASS`, all 18 `identical` (since save 0.299) |
| Many saves of one game (when saved state or an AI's Lua changed) | `python -I tools/sim_oracle.py saveload NAME --settings S --seeds N --at 270-2670:150 --play 45 --clean` | `saveload: PASS`. For a failure add `--dump-tick MS` at the tick it names (`--world` for every field, to compare with `cargo run -p xtask -- world-diff A B`). |
| AI scripts | `python -I tools/sim_oracle.py reload NAME --seeds 2-4` (a new script host every turn), `... scripts NAME OLD NEW` (two `data/ai` folders with one program) | `PASS`. For `scripts`, a declared change of play may part the games. |
| Crossings | `python -I tools/sim_oracle.py crossings NAME --base-exe OLD_EE_SIM` (transports of space, sea and air loading and unloading, big ships' battles, 20 powers: no other game reaches them; under a minute) | `crossings: PASS`: everything on its list was reached, and every checksum line equals the old program's. For a deliberate change of play leave `--base-exe` out. |
| A game without weather | `python -I tools/sim_oracle.py noweather NAME` (loads a save that holds none, saves that game and loads it again; under a minute) | `noweather: PASS` |
| Scenarios | `python -I tools/scenario_check.py --jobs 2` | all pass (currently 28/28) |
| Editor (when editor code changed) | `python -I tools/sim_editor.py` | PASS |
| Lobby | `cargo test -p ee_lobby_api -p ee_lobby_client -p ee_lobby_rooms -p ee_lobby_server -p ee_lobby_edge` (the server's, client's and bot's with `EE_LOBBY_TEST_DATABASE_URL`) | all tests pass |
| Network | `cargo test -p ee_net` | Includes the TCP transport and in-process LAN lobby. Check `RESULT PASS lan-game` in the live gate too. |
| Data (when tables, rules or the text compiler changed) | `python -I tools/eedata/eedata.py check` and `cppgate` | PASS |
| Live gates | `bash tools/gates.sh` | `GATES PASS` (its head lists the runs: the tour, orders and building, the screens, both editors, a 2-AI game, a LAN game) |
| UI tours alone (when UI input, selection, orders or the editor UI changed) | `fixture_game.py --exercise editor` and `--exercise random-game --box-select --orders --build --scroll-check --seed 7`, through `tools/harness/slot.py run` | `RESULT PASS`. The live gates have both. |
| LAN pictures (when the lobby's screens changed) | `python -I tools/lan_capture_compare.py A B` with the baseline and candidate `lan_game.py --out` directories | Inspect any reported lobby differences. Only the blinking caret and the slot digit in the game name should vary. |

The Rust gate starts with `python -I tools/rust_build.py sim-deps`. Run it separately to check the
[simulation boundary](progress/ee-sim-deterministic-engine.md) without compiling. Cargo resolves
`ee_sim` with its default features for all targets, including normal and build dependencies and
excluding dev dependencies. Only `ee_base`, `ee_data`, `ee_lua` and `ee_models` may appear as other workspace
packages, even indirectly. Production uses the model records alone. The renderer and simulation
tests enable the `ee_models/gltf` feature to decode assets. The guard excludes `gltf`, `serde_json`,
`tokio` and `reqwest` from production. A failure prints a dependency path. Keep the lockfile current.

The separate platform report lists known third-party windowing, desktop and network utilities
still pulled in by `ee_base`. They remain cleanup work. A pass only verifies the Cargo package
boundary. Run `python -I tools/sim_deps_tests.py` for the guard's offline regression tests.

After workspace tests the gate runs `cargo run --locked -p ee_sim --example standalone_physics`.
This fixture advances independent sessions for 4,096 ticks and checks three in-memory restores.
It compares ordered events and individual state fields alongside the lockstep checksum.
It exercises a subset of gameplay. Keep running integrated scenario, capture and save/load checks.

The editor gate uses the simulation staged by `tools/build_game.py` in `build/game/`. The expected digest follows
the current editor model. It retains the modeled controls and drops the old toolkit controls. The map list includes
Age of AI after the 12 script maps. The player rows gained an engine selector, so the script addresses player 2's
food cap by its current ID and uses distinct logical IDs for hints and history. Only trigger report line endings
and the negative NaN spelling on the hidden effect label are normalized in the comparison. Review the raw
`build/sim_editor/out.txt` before updating the reference.

**Known flakes:** rerun alone once before calling one a failure.
- `gates.sh`: the tour's read-back time-out or blank capture.
- Under load, rerun the Network Engine socket tests with `cargo test -p ee_net -- --test-threads=1`.
- `scenario_check`'s corrupt case under load.
- The `space` capture.

**Machine sharing:**
- Run every live session through `tools/harness/slot.py run --owner <branch> -- ...` (CLAUDE.md, "Harness slots").
- Check `df -h` before captures, workspace tests or `gates.sh`.
- Keep Cargo output local to the worktree. The Rust gate uses `build/rust`. Reclaim incremental build space only
  after the gate finishes.

## Lessons that cost the most

The full record is [PORT_LEARNINGS.md](../PORT_LEARNINGS.md): one `##` section per problem or round, too long to read
whole. Search its headings for your area or symptom: `grep -n "^## " PORT_LEARNINGS.md | grep -i <word>`.

These are the ones that keep coming back:
- **Bit-exact floats.** Writing a value a C++ setter would have compared first can store −0.0 where C++ kept 0.0.
  Port the compare too (units round 21, the transport capture).
- **Line endings.** Git Bash `sed -i` turns CRLF files into LF; edit CRLF sources with Python byte replaces. A file
  converted on one side conflicts as a whole file (see "Conflicts").
- **Build reports.** A build proves only that the programs link. Always run the rust gate.
- **C types differ between systems.** `c_long` has 32 bits on Windows and 64 on Linux and macOS. A cast that clippy calls
  needless on one is needed on the other.
- **Tests that count.** Two rounds that each add a row to a counted list merge without a conflict and are both wrong
  after it. After a merge, rerun the rust gate rather than trusting the link.
- **Sorts.** MSVC's `std::sort` is not stable above 32 elements. A sort moved to Rust must reproduce today's order,
  ties included, until a re-baseline window.
- **Text formats.** A change such as config.yaml's `%YAML 1.2` header can change recorded output.
  Inspect each difference and establish its cause before proposing a new reference.
- **Reading the notes.** `C:\EEX\...` and `build/eex` in older notes are the C++ build's staged sources. Cargo
  compiles the sources where they are.

## Tools

| Tool | What it does |
|---|---|
| `tools/port_metrics.py` | The port's measures (above). |
| `tools/port/resurrect_check.py MERGE` | C and C++ files a merge brought back after one side deleted them: for a merge of upstream. |
| `tools/port/game_statics.py` | The locks, atomics and statics of `ee_game`, by directory ([progress/rust-game1.md](progress/rust-game1.md)). |
| `tools/port/gemini_sweep.py handles\|hoist\|release\|ops\|tls\|all` | The bug patterns of the fast end of the port (2026-12-01..05): handle-table values dereferenced as pointers, an op's argument read before its `match`, a member released by a free fn and the type's `Drop`, op variants sent that no arm matches, object tables made `thread_local`. Candidates only: each hit needs a verdict. `hoist` and `tls` compare with d1e58522c (`--base`). |
| `tools/port/unsafe_census.py` | The per-crate census and ratchet: unsafe forms, "crust" forms and global World access (`[world]`: `world_hook`, `world_token`, `world_wrapped`; `--world-sites [CRATE]` lists them; docs/progress/world-threading-plan.md). `--selftest` checks the tool. |
| `tools/port/sim_globals.py --ratchet BASE` | The simulation's global state; pull requests run it (ci.yml). `test_sim_globals.py` allows none at all; the Rust gate runs it. |
| `tools/port/sim_locks.py` | No lock in `ee_sim` outside tests ([progress/sim-no-locks.md](progress/sim-no-locks.md)). Part of the gate. |
| `tools/port/silent_tests.py` | Every `#[test]` is compiled by some test build: none under `#[cfg(not(test))]`, in an example or bench without `test = true`, or in a file of no target. Every `.rs` file belongs to a target. `--list` prints the tests under other conditions. Part of the gate. |
| `tools/port/pl_union.py FILE` | A PORT_LEARNINGS conflict, resolved by union. |
| `tools/rust_build.py` | `gate` (language catalogs, `sim-deps`, `sim_locks.py`, `silent_tests.py`, `iced_view_coverage.py --check`, workspace tests, the standalone replay, clippy `-D warnings`, rustfmt `--check`); `sim-deps` alone. |
| `tools/build_game.py`, `tools/xbuild.py` | Cargo build wrappers (`build/game/`, `build/game-test/`, and macOS `.app` bundling). |
