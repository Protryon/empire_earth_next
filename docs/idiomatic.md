# Idiomatic Rust across the workspace

The state of the code, measured on 2026-12-24 at `251231af5f`: 21 crates, 2,470 Rust files, 1,077,818 lines (tests
and generated code included). The first review was made on 2026-12-16; its findings and what became of each are in this
file's history (`git log -p -- docs/idiomatic.md`) and in [progress/](progress/README.md).

**The ownership is settled, the interfaces are not.** The simulation is an owned `World` of typed arenas, without
process globals, locks or unsafe code. The game crate has no unsafe block and no raw pointer type left. What still reads like C
is the shape of many functions: plain integers side by side and dispatch by number.

## The counts

| Source pattern | Dec 6, `4444de19ab` | Dec 16, `57eba22f6a` | Dec 24, `251231af5f` |
| --- | ---: | ---: | ---: |
| Explicit `unsafe {}` blocks | 15,275 | 2,392 | 50 |
| Raw pointer type matches | 26,796 | 7,001 | 140 |
| Potentially unconstrained mutable return lifetimes | 210 | 137 | 0 |
| Function signatures mentioning `u64` | 7,720 | 12,843 | 707 |
| `fn ee_*` names | | 1,885 | 241, now 0 |
| `repr(C` matches | | 442 | 150 |
| `thread_local!` | | 101 | 47 |
| `static mut` | | 3 | 0 |

A count can fall because code went, moved or changed its form, and ordinary counters and timestamps match `u64` too. Use
the counts to find places, not as a grade.

`python -I tools/port/unsafe_census.py` counts what is left of C's shape. Its rows with anything in them:

| Crate | Functions with 3 or more plain integers | Dispatch by number | C type mentions |
| --- | ---: | ---: | ---: |
| `ee_sim` | 297 | 150 | 236 |
| `ee_game` | 88 | 130 | 81 |
| `ee_render` | 28 | 5 | 14 |
| `ee_base` | 11 | 5 | 11 |
| `ee_audio` | 5 | 1 | 2 |
| `ee_net` | 3 | 11 | 2 |
| `ee_lua` | 5 | 1 | 36 |
| `ee_game_platform`, `ee_data`, `ee_net_tcp` | 2 | 5 | 13 |

The other crates have none. Pull requests run `--ratchet`: no count of a crate may rise.

## Comparing modernization passes

Run `python3 -I tools/port/modernization_counts.py 5ddfb5eebf 138db18df0 9ce75f1c7f HEAD` to compare
the first survey, batch 33, batch 38 and the current commit. The command reads committed files directly
from Git. It can compare any local revisions without changing the checkout.

| Measure | First survey | Batch 33 | Batch 38 |
| --- | ---: | ---: | ---: |
| Numeric constants | 10,713 | 1,701 | 1,672 |
| Global locks | 221 | 65 | 65 |
| Global atomics | 82 | 31 | 31 |
| Thread locals | 41 | 31 | 31 |
| Unsafe mentions | 83 | 59 | 59 |
| Raw conversions | 297 | 127 | 127 |
| `mFoo` fields | 4,683 | 0 | 0 |
| Files over 1,500 lines | 97 | 25 | 25 |

The original survey excludes test files, fixtures, examples, benchmarks and generated files by name.
It counts large files in full. For the other rows it stops at the first ordinary inline test module.
Locks include `OnceLock`, `LazyLock` and condition variables. Unsafe mentions include comments and
declarations. Raw conversions count calls to `from_raw`, `from_u64` and `to_u64` across all types.
For specific handle constructors use `tools/port/handle_numbers.py`.

Add `--interfaces` to include the counts from `unsafe_census.py` and the signature survey below.
The census skips separate test files. It counts a signature for numeric dispatch when a plain integer
parameter is called `op`, `call`, `kind`, `which` or `code`. The `u64` pattern covers parameters and
return types in all Rust files, including tests, and counts each matching signature once.

## Crate map

| Crate | Lines | State |
| --- | ---: | --- |
| `ee_sim` | 569,912 | Typed arenas and handles, a borrowed `World` passed down. Field names are the C++'s in many records |
| `ee_game` | 289,114 | Typed hosts for the screens. Numbers are left in the HUD, the menus and the test drivers |
| `ee_render` | 76,416 | One renderer that owns its state (`renderer/`), the draws of the 3D scene (`scene/`), and the effects (`effects/`), which still have the old structure |
| `ee_base` | 38,169 | Mostly idiomatic. Half of the workspace's unsafe blocks: calls of the operating system |
| `ee_data` | 17,902 | Records with a fixed layout beside Rust conversion code |
| `ee_net` | 15,915 | Typed handles and hosts, `Result` for every status |
| `ee_mods` | 15,358 | Written in Rust from the start |
| `ee_audio` | 13,988 | Typed handles with `Option` and `Result` calls |
| `ee_iced` | 9,939 | Written in Rust from the start |
| `ee_lobby_*` (six crates) | 18,650 | Written in Rust from the start: typed events and errors |
| `ee_models`, `ee_fuzz`, `ee_lua`, `ee_net_tcp`, `ee_game_platform`, `xtask` | 12,455 | Small. `ee_lua` and `ee_game_platform` hold the C interfaces of Lua and the systems |

Unsafe code is allowed in `ee_base`, `ee_game_platform` and `ee_lua` only.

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

1. **Forwards.** The fields and functions have Rust's names in every crate; a branch from before takes them over as
   [PORTING.md](PORTING.md) says ("The fields' new names", "The functions' new names"). The renamed
   functions that only called another one are gone, or have a reason to stay:
   [progress/modernization-passes.md](progress/modernization-passes.md).
2. **Plain integers side by side**, first in `ee_sim` (`units` 107 functions, `astar` 54, `rmap` 31, `ai` 26) and the
   HUD. Tile positions, sizes and player numbers have types already; a function that takes three numbers mostly wants
   one of them. What remains of numbers for objects is in [progress/typed-handles.md](progress/typed-handles.md).
3. **Dispatch by number**, first in `units`, `scenario` and `astar` of `ee_sim`, and in the HUD, the menus and the
   test drivers of `ee_game`.
4. **Locks and statics of `ee_game`**: 21 locks, 40 atomics, 32 values set once and 30 thread locals
   (`python3 -I tools/port/game_statics.py`). Each one's owner and way out is in
   [progress/rust-game1.md](progress/rust-game1.md).
5. **Fixed layouts** (`repr(C)`), half of them in `ee_data`. Keep the ones that a file or the data tools read
   ([progress/sim-layouts.md](progress/sim-layouts.md)).
6. **Comments** that describe the C++ instead of the code beside them. Keep where a thing came from when it explains
   the behaviour.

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
for rev in ("4444de19ab", "251231af5f"):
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
