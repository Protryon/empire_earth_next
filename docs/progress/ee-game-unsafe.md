# Unsafe code in `ee_game` after iced Phase 3

## Winit update

At `0988b9297`, the same Linux audit found **1,366 distinct locations**
across 197 files. The only file whose compiler counts changed was
[`screens/es_direct.rs`](../../crates/ee_game/src/screens/es_direct.rs).
Setting window size, fixed sizing and fullscreen now uses safe platform
calls. The fourth textual removal was the unsafe signature of the Windows
message hook, excluded from the Linux build.

| Measure | Phase 3 | After winit |
|---|---:|---:|
| Textual occurrences | 1,429 | 1,425 |
| Compiler reports | 3,157 | 3,154 |
| Distinct locations | 1,369 | 1,366 |
| Locations in `screens/` | 1,058 | 1,055 |
| Locations and reports in `screens/es_direct.rs` | 101 | 98 |

The [per-file CSV](ee-game-unsafe-by-file.csv) compares both snapshots.
The detailed breakdown below preserves the Phase 3 baseline.

## Phase 3 baseline

Snapshot taken on 2026-12-12 at `2e40b6b4c`, after removal of `ee_ui` and before
the winit migration. The compiler run used Linux x86-64, rustc 1.99.1, the
default feature set and the dev profile. See the [full per-file counts](ee-game-unsafe-by-file.csv)
and the [object model plan](unsafe-phase3-plan.md).

**1,058 of 1,369 distinct compiler-reported locations (77.3%) are in
`screens/`.** The bulk of the work there connects screen actions to engine
records, thread messaging and shared state. The Linux build reported zero
locations in `iced_ui/` and zero in either executable entry point. Both
executables call the shared library.

## Three ways to count

| Measure | Result | Interpretation |
|---|---:|---|
| Repository census | 1,429 | Textual occurrences of the word `unsafe` outside files classified as tests |
| Rust compiler reports | 3,157 | All `unsafe_code` diagnostics, including expanded macros |
| Distinct source locations | 1,369 | Unique primary spans by file, starting line and column across 197 files |

The census includes comments, strings, inline test code and target-specific
source. It separately counted 112 occurrences in test files. The compiler
only sees enabled code and also reports unsafe attributes. A location may
cover several operations. These counts measure maintenance work and cannot
establish soundness or count defects.

| Compiler diagnostic | Distinct locations |
|---|---:|
| Unsafe blocks | 1,114 |
| Unsafe functions and methods | 248 |
| Unsafe trait implementations | 5 |
| Unsafe export attributes | 2 |

The five trait implementations cover `Send` and `Sync` for `EeCpAiEntry`,
and `Sync` for `Storage<N>`, `EeRef` and `SceneCell`. Review synchronization
and object lifetime invariants independently of the high-volume adapters.

## Where the compiler reports originate

| Under `crates/ee_game/src/` | Distinct locations | Reports |
|---|---:|---:|
| `screens/` | 1,058 | 2,840 |
| `gamecpp/` | 122 | 122 |
| Top-level source files | 74 | 74 |
| `rts/` | 45 | 45 |
| `lle/` | 30 | 30 |
| `sim_driver/` | 22 | 28 |
| `app/` | 14 | 14 |
| `fixture/` | 3 | 3 |
| `tech_tree/` | 1 | 1 |
| `iced_ui/` | 0 | 0 |
| **Total** | **1,369** | **3,157** |

One block in [`shim_call!`](../../crates/ee_game/src/screens/game_cpp.rs#L362)
expands 1,755 times. It wraps calls to Rust paths, some of which accept raw
pointers. The macro allows `unused_unsafe`, so an expansion can wrap a safe
call. The entire file accounts for 1,758 reports at four locations. Removing
a redundant wrapper can reduce the report count sharply while leaving the
underlying pointer and ownership contracts unchanged.

### Largest files by distinct locations

| File | Sites | Operations to review |
|---|---:|---|
| `screens/ui15a_direct.rs` | 147 | Campaign scratch records, viewport reads, audio, networking and game state |
| `screens/es_direct.rs` | 101 | Option locks, global state, session operations and event posting |
| `screens/civ_direct2.rs` | 53 | Upgrade and class pointers, player and technology records |
| `screens/game_actions_ffi.rs` | 40 | Action dispatch, selection, physics and click handling |
| `screens/fs_direct.rs` | 36 | File paths, byte slices and string lifetimes |
| `screens/str_direct.rs` | 35 | String allocation, conversion and destruction |
| `screens/ui14a_direct.rs` | 34 | Mutable form records and dispatch |
| `screens/uit_direct.rs` | 27 | Typed access to records stored by address |
| `screens/civ_direct.rs` | 24 | Civilization and player data |
| `screens/ui_objects_ffi.rs` | 24 | UI thread construction and message delivery |

## Related repository metrics

The census found 1,162 unsafe blocks, 257 unsafe functions, five unsafe
implementations, 151 `repr(C)` declarations, 18 C import blocks, zero
`static mut` declarations and zero `no_mangle` attributes. The
[callback inventory](h1b-extern-c-list.md) classified 28 of the 30 C ABI
functions as Rust-only. The two foreign callbacks were the Windows test
presentation bridge and the POSIX fault handler.

| Other source patterns | Count |
|---|---:|
| C type references | 3,153 |
| Casts to raw pointers | 1,961 |
| Functions with raw pointer parameters | 1,155 |
| Integer dispatch functions | 1,080 |
| C-style `ee_` function names | 973 |
| Functions with at least three plain integer parameters | 654 |
| Global World access sites | 262 |

These categories overlap. World access includes 34 direct hooks, 67 token
reads and 161 calls through wrappers.

## Suggested cleanup order

1. Split safe calls out of `shim_call!`. Document the preconditions at the
   remaining unsafe boundaries. Check each call for lifetime and aliasing.
2. Replace the two largest screen adapters' raw record lookups and manual
   lock pairs with typed accessors and scoped guards. Check cancellation,
   reentrant callbacks and teardown before removing the old paths.
3. Move string and path conversions to borrowed slices or owned values,
   then migrate civilization, editor and HUD actions to typed domain APIs.
4. Review the 28 Rust-only callbacks and the five thread-safety implementations.
   Keep actual platform integrations isolated and verify them on their targets.

Compare both census and compiler counts after each change. Exercise the
affected screens, gameplay, LAN and deterministic replay. Track macro
expansion counts separately so they cannot obscure changes in distinct sites.

## Reproduce

Run in a checkout of the measured commit with the same toolchain and features.
The compiler flags below apply to the named target only.

```sh
python3 -I tools/port/unsafe_census.py
python3 -I tools/port/extern_c_classify.py --strict
cargo rustc --locked -p ee_game --lib --message-format=json -- -Wunsafe-code > /tmp/ee-game.jsonl
cargo rustc --locked -p ee_game --bin ee-aoc -- -Wunsafe-code
cargo rustc --locked -p ee_game --bin ee-sim -- -Wunsafe-code
```

To recover the two compiler columns from the library output, run this Python
snippet. Use the diagnostic's primary source span before following expansion
links.

```python
import collections
import json

reports = collections.Counter()
sites = collections.defaultdict(set)
with open("/tmp/ee-game.jsonl") as stream:
    for line in stream:
        item = json.loads(line)
        if item["reason"] != "compiler-message" or item["target"]["name"] != "ee_game":
            continue
        message = item["message"]
        if (message["code"] or {}).get("code") != "unsafe_code":
            continue
        span = next(s for s in message["spans"] if s["is_primary"])
        path = span["file_name"]
        reports[path] += 1
        sites[path].add((span["line_start"], span["column_start"]))
for path in sorted(sites, key=lambda p: (-len(sites[p]), p)):
    print(path, len(sites[path]), reports[path])
print("Total", sum(map(len, sites.values())), sum(reports.values()))
```
