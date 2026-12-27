# Idiomatic Rust across the workspace

On 2026-12-26 at `27eb5628fc`, the 26 crates contain 2,844 Rust files and 1,090,965 lines,
including tests and generated code. See [the progress index](progress/README.md) and
[the record of the passes](progress/modernization-passes.md) for what changed.

The simulation owns a `World` of typed arenas. The game, simulation, rendering, networking,
audio and data crates have no explicit unsafe blocks. Many interfaces still pass coordinates,
recorded IDs and commands as plain integers.

## The counts

| Source pattern | Dec 6, 4444de19ab | Dec 16, 57eba22f6a | Dec 24, 251231af5f | 2026-12-26, 27eb5628fc |
| --- | ---: | ---: | ---: | ---: |
| Explicit `unsafe {}` blocks | 15,275 | 2,392 | 50 | 40 |
| Raw pointer type matches | 26,796 | 7,001 | 140 | 138 |
| Unconstrained mutable return candidates | 210 | 137 | 0 | 0 |
| Function signatures mentioning `u64` | 7,720 | 12,843 | 707 | 631 |
| `fn ee_*` names | 4,611 | 1,885 | 241 | 0 |
| `repr(C` matches | 1,299 | 442 | 150 | 141 |
| `thread_local!` | 264 | 101 | 47 | 29 |
| `static mut` | 6 | 3 | 0 | 0 |

These text searches include tests and generated code. A signature can mention `u64` for
a clock or counter. The [script below](#reproducing-the-counts) defines each pattern.

The interface counts below use `python3 -I tools/port/unsafe_census.py`. They omit separate
test files. A function can appear in both of the first two columns.

| Crate | At least 3 integer parameters | Dispatch by number | C type mentions |
| --- | ---: | ---: | ---: |
| `ee_game` | 33 | 59 | 11 |
| `ee_sim` | 26 | 35 | 41 |
| `ee_base` | 9 | 5 | 6 |
| `ee_lua` | 5 | 1 | 36 |
| `ee_render` | 5 | 0 | 0 |
| `ee_audio` | 4 | 1 | 0 |
| `ee_net` | 2 | 2 | 0 |
| `ee_game_platform` | 1 | 3 | 9 |
| `ee_web` | 1 | 1 | 0 |
| `ee_web_probe` | 1 | 0 | 0 |
| `ee_data` | 0 | 2 | 0 |
| **Total** | 87 | 109 | 103 |

The remaining crates had no matches in these columns. The pull request check with `--ratchet`
compares each crate to the base branch.

## Comparing modernization passes

To compare the first survey, the handoff at batch 33 and batch 275, run the following from
the repository root. Any local commits, including `HEAD`, can be compared without switching branches.

```sh
python3 -I tools/port/modernization_counts.py --interfaces 5ddfb5eebf 138db18df0 27eb5628fc
```

| Measure | First survey | Batch 33 | Batch 275 |
| --- | ---: | ---: | ---: |
| Numeric constants | 10,713 | 1,701 | 1,667 |
| Global locks | 221 | 65 | 65 |
| Global atomics | 82 | 31 | 30 |
| Thread locals | 41 | 31 | 24 |
| Unsafe mentions | 83 | 59 | 59 |
| Raw conversions | 297 | 127 | 129 |
| `mFoo` fields | 4,683 | 0 | 0 |
| Files over 1,500 lines | 97 | 25 | 25 |
| Unsafe blocks | 62 | 40 | 40 |
| Functions with at least three integer parameters | 982 | 357 | 87 |
| Numeric dispatch | 755 | 175 | 109 |
| C type mentions | 578 | 366 | 103 |
| Signatures with u64 (including tests) | 10,458 | 581 | 631 |

The first eight rows use the original survey. It excludes test files, fixtures, examples, benchmarks and generated files by name.
It counts large files in full. For the other rows it stops at the first ordinary inline test module.
Locks include `OnceLock`, `LazyLock` and condition variables. Unsafe mentions include comments and
declarations. Raw conversions count calls to `from_raw`, `from_u64` and `to_u64` across all types.
For specific handle constructors use `tools/port/handle_numbers.py`.

The last five rows use `--interfaces` for the counts from `unsafe_census.py` and the signature survey below.
The census skips separate test files. It counts a signature for numeric dispatch when a plain integer
parameter is called `op`, `call`, `kind`, `which` or `code`. The `u64` pattern covers parameters and
return types in all Rust files, including tests, and counts each matching signature once.

## Crate map

This table records the crates at `27eb5628fc`. See the [current crate map](../CLAUDE.md#crates-lowest-layer-first) for the merged networking and match code.

| Crate | Lines | State |
| --- | ---: | --- |
| `ee_sim` | 583,038 | Typed arenas, saved identities and live handles. A tick borrows its world. |
| `ee_game` | 280,539 | Screen models, UI hosts, editor, simulation driver and lobby. |
| `ee_render` | 78,498 | The renderer owns the scene, draw state and effects. |
| `ee_base` | 37,769 | OS calls and shared utilities. 16 explicit unsafe blocks. |
| `ee_data` | 18,525 | Record layouts and conversion to Rust values. |
| `ee_net` | 15,146 | Typed connections, events and errors. |
| `ee_mods` | 15,439 | The mod loader and its data model. |
| `ee_audio` | 14,018 | Mixer, music, sound effects and the playback engine. |
| `ee_iced` | 10,037 | Widgets, text layout and drawing. |
| `ee_lobby_*` (six crates) | 18,716 | Lobby API, server, clients and room management. |
| `ee_web_probe` | 802 | Browser checks for graphics, UI and asset loading. |
| `ee_hud` | 892 | Command panels, selection shortcuts and hotkeys shared by desktop and browser. |
| `ee_web` | 3,335 | The browser client, its controls and rendering backends. |
| `ee_web_api`, `ee_web_sim` | 1,300 | The browser skirmish worker and the messages it exchanges with the page. |
| `ee_models`, `ee_fuzz`, `ee_lua`, `ee_net_tcp`, `ee_game_platform`, `xtask` | 12,911 | Models, test tools, transport, platform and Lua interfaces. |

The full scan finds 40 explicit unsafe blocks. Of these, 16 are in
`ee_base`, 19 in `ee_game_platform` and 5 in `ee_lua`. See [workspace
lint policy](progress/rust-base1.md#workspace-lints-batch-42) for how the rules cover each target.

## What to reuse

- **Objects of the simulation:** [`Arena`](../crates/ee_sim/src/arena.rs) with typed keys and generations refuses a stale
  id. [`ids.rs`](../crates/ee_sim/src/ids.rs) has the ids and handles, [`Groups`](../crates/ee_sim/src/world/group.rs) is a
  small example of a store.
- **Access to the `World` from outside the simulation:** [`sim_world`](../crates/ee_game/src/sim_world.rs). A tick writes
  under its gate, the interface and the frame read under it. Who holds what, and where a thread may wait, is in
  [progress/rust-game1.md](progress/rust-game1.md).
- **A record that several threads need:** [`Record`](../crates/ee_game/src/gamecpp/record.rs) lends its data to a closure
  and panics with its name when a thread comes back to it, instead of waiting for itself.
- **Numbered operations:** one named method each, on a trait of the caller's domain (`TriggerHost`, `UnitHost`, ...:
  [progress/typed-operations.md](progress/typed-operations.md)), or an enum whose variants carry their own data, as the
  [lobby's events](../crates/ee_lobby_api/src/event.rs).
- **Status codes:** `Result` with an error type that keeps each distinct code as a variant, as
  [`NetError`](../crates/ee_net/src/net/handles.rs) and [`ConductorError`](../crates/ee_audio/src/sound/conductor.rs). A
  call on something that is gone answers `None` or an error, never 0.
- **State of a screen:** enums, as [the Internet page](../crates/ee_game/src/iced_ui/lobby_internet.rs) has for its
  connection, its page and its dialog.

## What is left

Stop the numbered passes at batch 275. Of the 87 functions with three or more plain integer
parameters, 35 also occur among the 109 numeric dispatch matches. That leaves **161 signature
locations**. A review of the source locations assigned 92 to tests, fixtures, captures and
replay code. The other 69 include pixel arithmetic, file formats and calls to platform
libraries. A match alone is a poor reason to change a signature.
The [handoff](handoff/2026-12-26/HANDOFF.md#the-combined-desktop-build)
accounts for the two resize methods and adapter cache added since this measurement.

- When working on [handles](progress/typed-handles.md) or [interfaces](progress/typed-interfaces.md),
  check for mixed coordinate systems, signed values used as indices and saved IDs used as live
  slots. Cover deletion, slot reuse and iteration order. Keep the conversion at the file, Lua or
  network boundary and use `Option` for absence.
- For [shared state](progress/rust-game1.md), first identify who owns the value and where each
  thread can wait. The `game_statics.py` scan of `ee_game` finds 9 locks, 25 atomics, 26 values
  set once and 14 thread locals. It follows fields in wrappers that a text search misses.
- Keep the [fixed layouts](progress/sim-layouts.md) used by files and tools. Of the 141
  `repr(C` matches, 81 are in `ee_data`. The [one-line forwards](progress/modernization-passes.md#one-line-forwards)
  have also been reviewed.

See the [batch 275 handoff](handoff/2026-12-26/HANDOFF.md) for the remaining playtests and
reproducible faults. Use the [porting checks](PORTING.md) with the same scripts on both builds.

## Reproducing the counts

Run the following from the repository root with Python 3 and Git. The scan reads committed Rust files under `crates/`
without switching branches; add a revision to compare another one. It strips line comments approximately and uses text
patterns, so strings, macros, formatting and unusual signatures can produce missed or extra matches. The lifetime pattern
looks for a safe function returning `&'a mut` without a reference in the matched parameter list.

```sh
python3 - <<'PY'
import collections
import re
import subprocess
import tarfile

patterns = {
    "blocks": rb"\bunsafe\s*\{",
    "raw": rb"\*(?:const|mut)\s",
    "lifetimes": rb"(?m)^\s*(?:pub(?:\([^)]*\))? )?fn \w+<'a[^>]*>\([^&()]*\) -> &'a mut ",
    "signatures": rb"\bfn\s+\w+[^;{}]*(?=[;{])",
    "u64": rb"\bfn\s+\w+[^;{}]*?\bu64\b[^;{}]*(?=[;{])",
    "prefix": rb"\bfn ee_",
    "layout": rb"repr\(C",
    "tls": rb"thread_local!",
    "static_mut": rb"\bstatic mut\b",
}
for rev in ("4444de19ab", "57eba22f6a", "251231af5f", "27eb5628fc"):
    counts = collections.defaultdict(collections.Counter)
    with subprocess.Popen(["git", "archive", rev, "crates"], stdout=subprocess.PIPE) as git:
        with tarfile.open(fileobj=git.stdout, mode="r|") as archive:
            for entry in archive:
                if not entry.name.endswith(".rs"):
                    continue
                data = archive.extractfile(entry).read()
                code = re.sub(rb"//[^\n]*", b"", data)
                row = {k: len(re.findall(p, code)) for k, p in patterns.items()}
                row.update(files=1, lines=data.count(b"\n"))
                parts = entry.name.split("/")
                for key in ("all", parts[1], "/".join(parts[1:4])):
                    counts[key].update(row)
        if git.wait():
            raise SystemExit("git archive failed")
    for key in sorted(counts):
        if "/" not in key or key.endswith(("/units", "/gamecpp", "/iced_ui", "/renderer")):
            print(rev, key, dict(counts[key]))
PY
```

Neither the scan nor Clippy can decide whether an integer should be a domain type. For the design constraints, see the
[object model plan](progress/unsafe-phase3-plan.md) and the [modernization plan](MODERNIZATION_PLAN.md).
