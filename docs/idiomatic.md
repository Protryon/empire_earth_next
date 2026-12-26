# Idiomatic Rust across the workspace

On 2026-12-26 at `76e2d1236a`, the 26 crates contain 2,832 Rust files and 1,088,151 lines,
including tests and generated code. See [the progress index](progress/README.md) and
[the record of the passes](progress/modernization-passes.md) for what changed.

The simulation owns a `World` of typed arenas. The game, simulation, rendering, networking,
audio and data crates have no explicit unsafe blocks. Many interfaces still pass coordinates,
recorded IDs and commands as plain integers.

## The counts

| Source pattern | Dec 6, 4444de19ab | Dec 16, 57eba22f6a | Dec 24, 251231af5f | 2026-12-26, 76e2d1236a |
| --- | ---: | ---: | ---: | ---: |
| Explicit `unsafe {}` blocks | 15,275 | 2,392 | 50 | 40 |
| Raw pointer type matches | 26,796 | 7,001 | 140 | 138 |
| Unconstrained mutable return candidates | 210 | 137 | 0 | 0 |
| Function signatures mentioning `u64` | 7,720 | 12,843 | 707 | 631 |
| `fn ee_*` names | 4,611 | 1,885 | 241 | 0 |
| `repr(C` matches | 1,299 | 442 | 150 | 141 |
| `thread_local!` | 264 | 101 | 47 | 28 |
| `static mut` | 6 | 3 | 0 | 0 |

These text searches include tests and generated code. A signature can mention `u64` for
a clock or counter. The [script below](#reproducing-the-counts) defines each pattern.

The interface counts below use `python3 -I tools/port/unsafe_census.py`. They omit separate
test files. A function can appear in both of the first two columns.

| Crate | At least 3 integer parameters | Dispatch by number | C type mentions |
| --- | ---: | ---: | ---: |
| `ee_sim` | 59 | 46 | 41 |
| `ee_game` | 33 | 59 | 11 |
| `ee_base` | 10 | 5 | 6 |
| `ee_lua` | 5 | 1 | 36 |
| `ee_render` | 5 | 0 | 0 |
| `ee_audio` | 4 | 1 | 0 |
| `ee_net` | 2 | 2 | 0 |
| `ee_data` | 1 | 2 | 0 |
| `ee_game_platform` | 1 | 3 | 9 |
| `ee_web_probe` | 1 | 0 | 0 |
| `ee_web` | 0 | 1 | 0 |
| **Total** | 121 | 120 | 103 |

The remaining crates had no matches in these columns. The pull request check with `--ratchet`
compares each crate to the base branch.

## Comparing modernization passes

To compare the first survey, the handoff at batch 33 and batch 214, run the following from
the repository root. Any local commits, including `HEAD`, can be compared without switching branches.

```sh
python3 -I tools/port/modernization_counts.py --interfaces 5ddfb5eebf 138db18df0 76e2d1236a
```

| Measure | First survey | Batch 33 | Batch 214 |
| --- | ---: | ---: | ---: |
| Numeric constants | 10,713 | 1,701 | 1,674 |
| Global locks | 221 | 65 | 65 |
| Global atomics | 82 | 31 | 30 |
| Thread locals | 41 | 31 | 23 |
| Unsafe mentions | 83 | 59 | 59 |
| Raw conversions | 297 | 127 | 129 |
| `mFoo` fields | 4,683 | 0 | 0 |
| Files over 1,500 lines | 97 | 25 | 24 |
| Unsafe blocks | 62 | 40 | 40 |
| Functions with at least three integer parameters | 982 | 357 | 121 |
| Numeric dispatch | 755 | 175 | 120 |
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

| Crate | Lines | State |
| --- | ---: | --- |
| `ee_sim` | 582,000 | Typed arenas, saved identities and live handles. A tick borrows its world. |
| `ee_game` | 280,270 | Screen models, UI hosts, editor, simulation driver and lobby. |
| `ee_render` | 78,511 | The renderer owns the scene, draw state and effects. |
| `ee_base` | 37,674 | OS calls and shared utilities. 16 explicit unsafe blocks. |
| `ee_data` | 18,453 | Record layouts and conversion to Rust values. |
| `ee_net` | 15,146 | Typed connections, events and errors. |
| `ee_mods` | 15,439 | The mod loader and its data model. |
| `ee_audio` | 14,018 | Mixer, music, sound effects and the playback engine. |
| `ee_iced` | 10,043 | Widgets, text layout and drawing. |
| `ee_lobby_*` (six crates) | 18,716 | Lobby API, server, clients and room management. |
| `ee_web_probe` | 802 | Browser checks for graphics, UI and asset loading. |
| `ee_hud` | 802 | Command panels, selection shortcuts and hotkeys shared by desktop and browser. |
| `ee_web` | 2,326 | The browser client, its controls and rendering backends. |
| `ee_web_api`, `ee_web_sim` | 1,040 | The browser skirmish worker and the messages it exchanges with the page. |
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

1. **Integer arguments.** The simulation still has matches in `units` (25), `astar` (0), `rmap` (0), `ai` (0).
   Start with calls that mix different coordinate systems, signed records and live slots.
   See [typed handles](progress/typed-handles.md) and [typed interfaces](progress/typed-interfaces.md).
2. **Dispatch by number.** Inspect the HUD, scenario commands, menus and replay drivers.
   The survey also matches ordinary parameters named `kind` or `code`.
3. **Shared game state.** `python3 -I tools/port/game_statics.py` found 9 locks,
   25 atomics, 26 values set once and 13 thread locals in `ee_game`.
   This scan follows fields inside wrappers, which can include atomics hidden from the
   workspace text search. See [who owns each value](progress/rust-game1.md).
4. **Fixed layouts.** Of 141 `repr(C` matches, 81 are in `ee_data`.
   Keep the layouts read by files and data tools. See [the layout notes](progress/sim-layouts.md).
5. **Comments and names.** Explain the behavior a legacy name preserves. The [forwarding
   functions](progress/modernization-passes.md#one-line-forwards) have already been reviewed.

When a number becomes a type, keep raw conversions at the edges (saves, messages, Lua, the database), use `Option` for
absence, and keep a saved id and a live handle apart. Check deleted and reused slots, old saves, the order of iteration
and the oracle ([PORTING.md](PORTING.md) "The checks").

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
for rev in ("4444de19ab", "57eba22f6a", "251231af5f", "76e2d1236a"):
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
