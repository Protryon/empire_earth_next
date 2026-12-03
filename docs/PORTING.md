# Porting the C++ to Rust: the working guide

This is the one page to read before porting. It covers:
- where the port stands;
- how work flows between branches;
- the patterns a round uses, and how it is scored;
- the checks a round must pass;
- the lessons that cost the most to learn.

It links out for detail. The long background is in [RUST_PLAN.md](RUST_PLAN.md); later work is in
[MODERNIZATION_PLAN.md](MODERNIZATION_PLAN.md).

## The goal

**Zero C++ in the game.** Every round moves whole classes into Rust and deletes whole units.
- What C++ is left is a library Rust calls, shrinking to nothing.
- `build.py` and `xbuild.py` stay until the last C++ line is gone. Then the game builds with plain cargo, with no
  clang-cl, MSVC or generated FFI headers.

**After the last C++ line:**
1. `extern "C"` and `unsafe` collapse into ordinary Rust.
2. The deferred dependency swaps (MODERNIZATION_PLAN).
3. Modding ([MODDING_PLAN.md](MODDING_PLAN.md)).

**Behaviour must not change while the port runs.** The oracle and the captures (below) compare every round's
simulation with the reference bit for bit.
- A sim-visible change waits for a re-baseline window, which the owner opens, usually right after a `main` merge.
  Examples: a sort's tie order, a pool's order, a container's iteration order.
- Prepare such a change on a side branch, together with its measured oracle difference.

## Where it stands

Measure it with `tools/port_metrics.py`. The progress table in RUST_PLAN.md is history.

```
python -I tools/port_metrics.py origin/rust                 # one revision
python -I tools/port_metrics.py BASE HEAD                    # a round: BASE..HEAD, with the change
```

| Column | What it counts |
|---|---|
| `cpp_lines` | All C/C++ game lines, headers included, tests/ excluded. **The main measure.** |
| `cpp_files` | Compiled C/C++ units. |
| `code`, `shim`, `logic` | `logic = code - shim`. A one-statement forwarder counts as a shim. Logic is the second measure and must not go up in a round. |
| `classes` | C++ classes. |
| `extern_c`, `rust_hdrs`, `unsafe`, `layout` | The bridge's size. Report these; they are not targets. |

The current figures per area are in each lane's progress file (below).

## Branches and the flow of work

| Branch | Role |
|---|---|
| `rust` | Staging. Every port round merges here and is pushed as soon as it passes the staging check: both builds link `0 unresolved, 0 duplicates`, the headers are current, `resurrect_check` and rustfmt pass. |
| `main` | Gated. It takes a `rust` tip only after the **full check**, gates included, passes on that tip. Then `main` is merged back into `rust`. |
| `rust-<lane><N>` | One port round, in its own worktree: `git worktree add -b rust-units22 ../empire_earth_next-units22 origin/rust`. |

- **Merge, never rebase.** Fetch before you push; the owner also pushes from a Mac.
- Never push to `upstream`.
- One concern per commit. Commit messages end with the session's co-author line.
- **Merge `origin/rust` into your round whenever it moves, and once more before you report.** Rounds stage one at
  a time, so a tip based on an older `origin/rust` usually conflicts with a round staged since. Run
  `resurrect_check` on every merge (below).
- **Conflicts:**

| File | How to resolve it |
|---|---|
| `PORT_LEARNINGS.md` | The union: `python -I tools/port/pl_union.py PORT_LEARNINGS.md`. |
| `rust/cbindgen.toml` | The union of list entries: `python -I tools/port/cbindgen_union.py rust/cbindgen.toml` (it checks the file still parses). |
| `include/rust/*` | Take either side, then regenerate: `python -I tools/rust_build.py header`. |
| A file one side converted CRLF↔LF | It conflicts as a whole file. **Never take one side.** Do a three-way merge on normalized line endings, then check no binding or case was lost; the link catches only some losses. |
| Code | Keep both sides' intent. A file the other side deleted stays deleted (resurrect_check). |

## How a round works

A round is one lane's unit of work. It takes about a day, in one worktree, with up to three helper agents ("forks")
in their own worktrees, merged back with `--no-ff`.

**Scoring:**
- The target is about −1,500 `cpp_lines` against `origin/rust`, headers counted, with `logic` ≤ 0.
- Moving code from one C++ file to another scores zero.
- Test lines (tests/) don't count. Report deleted test lines separately.

**What to write at the end of a round:**
- A section in the lane's `docs/progress/<area>.md`: what moved, measures, what's left.
- A `PORT_LEARNINGS.md` section for anything that cost time.
- A report: tip sha, measures, every check's result line, edits outside the lane, behaviour changes, what's left.

**Lanes and their areas** (the progress file is the lane's memory between rounds; read its latest round first):

| Lane | Area | Progress file |
|---|---|---|
| Units | `RTSUnit`→`EEUnit`→`EEComplexUnit`, unit AI, unit classes, goals, calamities | [progress/units.md](progress/units.md) |
| Player/tech | `EEPlayer`, `EETechTree`, the civilization builder, save/load | [progress/player.md](progress/player.md) |
| Scenario/RTS | `EEMap`/`EETile`, the scenario manager and editor | [progress/scenario-rts.md](progress/scenario-rts.md) |
| LLE/UI | the Low-Level Engine, the UI toolkit, `EEGraphics`, `EEUserInterface`, `EEScreens` | [progress/ui-cluster.md](progress/ui-cluster.md) |
| Game core | `EEAction`, messages, `EEServer`/`EEClient`, the managers, the data loaders, physics | [progress/game-leaves.md](progress/game-leaves.md) |
| WON | the lobby and Internet code: WONGUI, WONLobby, WONCommon, WONRouting, Communications | [progress/r6-won-internet-code.md](progress/r6-won-internet-code.md) and PORT_LEARNINGS "R6 WON" |
| Dependencies | crate swaps from MODERNIZATION_PLAN | [progress/deps.md](progress/deps.md) |

The other files in docs/progress are finished steps. [progress/README.md](progress/README.md) sorts them.

Stay off other lanes' files, except for the few lines a move needs, and list those edits in your report.

## The patterns

### 1. Data as Rust records

A class's plain fields become a `#[repr(C)]` Rust record, which cbindgen emits into a records-only header
(`include/rust/<crate>/records.h`). The C++ class inherits or embeds it.
- C++ keeps direct field access; Rust gets typed fields. **No accessor functions.**
- The recipe is in [progress/headers.md](progress/headers.md), "How to add a record".
- Record offsets inside C++ classes are checked at start-up (`ee_base/record_head.rs`, `world/heads.rs`).
- Find candidates with `python -I tools/port/records_census/census.py`. It writes `build/records_census/census.json`:
  host field cases and field-only bridges, by file, whose field already lives in a record.
- After the fields go, the containers (vectors, deques, ULists) become Rust-owned, behind handles.
  `world/unit_arrays.rs` is the pattern.

### 2. Rust-made objects

When nothing in C++ needs the constructor any more, Rust allocates and frees the object.
- Examples: `EENewMRecord`, the post-game form manager, the WON op/socket/routing classes.
- Then the C++ constructor, destructor and the shims around them go.

### 3. Virtuals become a kind tag and a Rust match

List the polymorphic classes with `python -I tools/port/vtable_census.py OUT.json`. Each family takes one of three
routes:

| Family | What to do |
|---|---|
| **Easy:** a virtual destructor only, or virtuals no subclass overrides | Drop `virtual`, then make the class a record or delete it. Dropping the vtable moves every record offset in the class by 8 bytes: fix the record head and the layout entries in the same commit; the start-up check refuses a mismatch. |
| **Engine pair:** an abstract base with one concrete class (`RTSWorld`→`EEWorld`, `RTSMap`→`EEMap`, ...) | Fold the two into one class with no virtuals, then make it a record. |
| **Real dispatch** | The vtable word holds a kind. Each virtual becomes a Rust `match` on it, and deleters are registered by kind. Examples: `NEMessage`, `compmade.rs`, `UReferenceCounter` (`EeRefKind`, `ee_base` `util/refcount.rs`), the WON `RefCount` kind slot. |

### 4. Shims are inlined at the call site

When a body moves to Rust, delete the C++ function that only forwarded to it. C++ callers include the narrow header
`rust/<crate>/<module>.h` and call the Rust export directly.
- Never include the umbrella `rust/all.h`.
- `tools/rust_includes.py` narrows umbrella includes.
- Inline into a header only when it has many callers and the header isn't hot. `EEUnit.h`, `EEPlayer.h`,
  `EEWorld.h`, `EmpireEarth.h` and the like get no new `rust/*.h` includes.
- Keep these out of line: virtuals, functions whose address is taken, and symbols the harness hooks.

### 5. Host ops

Rust calls back into not-yet-ported C++ through "host" functions: a C++ `switch` on an op enum, one case per call.
- A case goes when its callee is Rust.
- **Every case you edit still ends in `return` or `break`.**
- When an op constant disappears, **watch the build for `unreachable_patterns` warnings.** A Rust `match` arm that
  named a deleted constant compiles as a catch-all binding and swallows every later op. Units round 21 found one
  only that way.

### 6. Test drivers

`tests/` holds about 170 C++ driver programs, most of them WON goldens.
- **A driver that compiles a production `.inl` or includes a game header:** copy what it pins into tests/ as a frozen
  copy, as the `*_orig.h` files are, and point the driver at the copy.
- **A driver whose class is deleted:** write its golden into Rust first (the first sequences, plus every new op or
  call), then delete the driver and its frozen copies.
- Otherwise drivers stay. Don't delete them for their own sake.

## The checks

Gates are listed in [CLAUDE.md](../CLAUDE.md) "Gates"; the harness is in
[tools/harness/README.md](../tools/harness/README.md). A **round** runs the lane set below on its final merged tip.
The **full check** before a `main` merge runs all of them.

| Check | Command | Pass |
|---|---|---|
| Builds | `python -I build.py -j 10 --sim` and `python -I build.py -j 10 --test-profile windowed-software` | `0 unresolved, 0 duplicates` on all three exes |
| Headers | `python -I tools/rust_build.py header` | `... are current` |
| Rust gate | `python -I tools/rust_build.py gate` (tests, clippy, rustfmt, headers) | `rust gate: PASS`. Run it: `build.py` can print `exe: ok` while `ee_game` failed to compile. |
| Merge check | `python -I tools/port/resurrect_check.py <merge commit>` | `resurrect check: PASS`. It fails when a merge brings back a file one side deleted. |
| Oracle | `python -I tools/sim_oracle.py run NAME --seeds 2-7 --jobs 2`, then `python -I tools/sim_oracle.py compare ref NAME` | all six seeds `identical`. `ref` is the shared reference in the main checkout's `build/rust_oracle`, taken on a `rust` tip: merge `origin/rust` before comparing. |
| Captures | `python -I tools/sim_capture.py run NAME --profile P --jobs 2`, then `... check NAME --profile P` | `sim capture: PASS`. Rounds run `oracle` and `late`, plus the profiles whose tags cover the code they changed: units → `units`, `transport`; effects → `effects`, `calamity`; scenario → `scenario`; groups → `groups`. The profiles and their tags are in `tools/sim_capture.py` `PROFILES`. A capture run is large (transport about 18 GB): delete it once read. |
| Saveload matrix | `python -I tools/sim_oracle.py saveload NAME --settings oracle,calamity,late,space,next,plains-medium-3ai --seeds 2 --at 1000,1900 --jobs 2 --clean --expect tools/saveload_expect.txt` | `saveload expect: PASS` |
| Plain saveload (full check only) | `python -I tools/sim_oracle.py saveload NAME --seeds 2-7 --at 600,1350,2100 --jobs 2 --clean` | 17 of 18 `identical` is normal |
| Scenarios | `python -I tools/scenario_check.py --jobs 2` | all pass (currently 28/28) |
| Editor (when editor or civ builder code changed) | `python -I tools/sim_editor.py` and `... --civbuilder` | PASS |
| WON | `python -I tools/won_host_coverage.py` and `python -I tools/xbuild.py wontest` | PASS; every driver exits 0. WON drivers include game headers, so non-WON changes can break them. |
| Network | `python -I tools/xbuild.py nettest` and `tcptest` | as the lane's progress file records |
| Data (when tables, rules or the text compiler changed) | `python -I tools/eedata/eedata.py check` and `cppgate` | PASS |
| Live gates | `bash tools/gates.sh` | `GATES PASS` (tour, a 2-AI game, a LAN game) |
| Old harness (full check) | `bash tools/gates.sh --legacy` | `STOP <windowed session complete> reached` |
| UI tours (when UI input, selection, orders or the editor UI changed) | `fixture_game.py --exercise editor` and `--exercise random-game --box-select --orders --seed 7`, through `tools/harness/slot.py run` | `RESULT PASS` |
| WON LAN pictures (WON rounds) | `python -I tools/lan_capture_compare.py` | only the known caret and game-name differences |

**Known flakes:** rerun alone once before calling one a failure.
- `gates.sh`: the tour's read-back time-out or blank capture.
- wontest under load: `won_persistobj`, `won_auth`, `won_userstatus`, `won_servconn`, and `won_gamespy` when its port is taken.
- nettest: `ne_client_test`'s transfer-name bytes.
- `scenario_check`'s corrupt case under load.
- The `space` capture.

**Machine sharing:**
- Run every live session through `tools/harness/slot.py run --owner <branch> -- ...` (CLAUDE.md, "Harness slots").
- Check `df -h /c` before captures, wontest or `gates.sh`.
- After a Rust gate or wontest run, delete your worktree's `build/rust/debug/incremental`, and `build/xbuild` too if
  you won't run wontest again soon.

## Lessons that cost the most

The full record is [PORT_LEARNINGS.md](../PORT_LEARNINGS.md): one `##` section per problem or round, too long to read
whole. Search its headings for your area or symptom: `grep -n "^## " PORT_LEARNINGS.md | grep -i <word>`.

These are the ones that keep coming back:
- **Bit-exact floats.** Writing a value a C++ setter would have compared first can store −0.0 where C++ kept 0.0.
  Port the compare too (units round 21, the transport capture).
- **Line endings.** Git Bash `sed -i` turns CRLF files into LF; edit CRLF sources with Python byte replaces. A file
  converted on one side conflicts as a whole file (see "Conflicts").
- **Build reports.** `build.py` can report `exe: ok` while a Rust crate failed. Always run the rust gate.
- **Layouts across ABIs.** The MSVC and Itanium ABIs lay out tail padding differently: clang on macOS puts a
  byte-aligned member into a base's tail padding, MSVC doesn't. Name padding that Rust uses as a field (PR #10, the
  `RefCount` kind slot). On LP64, `long` is 64 bits.
- **`__clang__` is not "not Windows".** clang-cl defines it too. Use `_MSC_VER` to separate the MSVC ABI from the
  Itanium one.
- **Tests that count names.** Tests such as `gamecpp::globals::tests::symbols_are_msvc_names` count names, so two
  rounds that each add one conflict silently. After a merge, rerun the rust gate rather than trusting the link.
- **Sorts.** MSVC's `std::sort` is not stable above 32 elements. A sort moved to Rust must reproduce today's order,
  ties included, until a re-baseline window.
- **Text formats.** A text-format change, such as config.yaml's `%YAML 1.2` header, changes WON driver goldens.
  Re-baseline them in the same round.
- **Reading the code.** `__FILE__` reads `C:\EEX\...` because sources are staged under `build/eex`. Don't set
  `EE_ORIG_SRC_ROOT`, and never stage into `C:\`.

## Tools

| Tool | What it does |
|---|---|
| `tools/port_metrics.py` | The measures above. |
| `tools/port/resurrect_check.py MERGE` | Files a merge brought back after one side deleted them. |
| `tools/port/vtable_census.py OUT.json` | The polymorphic C++ classes: family, area, virtuals, overrides, Rust mentions. |
| `tools/port/records_census/census.py` | C++ fields against Rust records: host field cases and bridges that can go. |
| `tools/port/pl_union.py FILE` | A PORT_LEARNINGS conflict, resolved by union. |
| `tools/port/cbindgen_union.py FILE` | A `rust/cbindgen.toml` conflict, resolved by union of list entries. |
| `tools/rust_build.py` | `header` (regenerate the FFI headers), `gate` (the Rust library's checks). |
| `tools/rust_includes.py` | Narrows `rust/all.h` includes to the module headers a file uses. |
| `tools/dead_census.py`, `ge_census.py`, `lp64_census.py`, `winapi_census.py` | Other censuses: dead code, the Graphics Engine, LP64 hazards, Win32 API use. |
