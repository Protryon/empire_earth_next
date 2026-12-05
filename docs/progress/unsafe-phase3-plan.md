# Unsafe burndown phase 3: the object model (plan for lanes)

Status: 2026-12-05, written after round 1 (phases 1 and 2: the C interface and the link-time cycle are gone; test builds link without /FORCE:UNRESOLVED).
Audience: the agents who do the work. Read CLAUDE.md, docs/PORTING.md ("The checks", "Lessons that cost the most")
and docs/progress/unsafe-burndown.md first. CLAUDE.md's rules bind you.

## Why

What is left of `unsafe` (about 5,800 in ee_sim, 6,500 in ee_game, 3,000 in ee_render) is mostly the C++-era object
model. Units, players, tiles, goals and the other game objects are `#[repr(C)]` records with the C++ shapes, reached
through `u64` addresses and byte offsets:
- `world/layout.rs EeWorldLayout`, about 80 offsets, used about 485 times;
- `world_field!`, about 1,200 uses;
- `fields_of(x: u64)`;
- lifetimes kept by refcounts.

Most `unsafe` sits where code reads or writes such a record, and the address model is also why host calls cannot hold
`&mut`. Phase 3 replaces it with typed ids into storage a `World` owns and passes `&mut`.

## The owner's rules (2026-12-05)

- **Idiomatic Rust, not C written in Rust:**
  - enums with data instead of integer op codes;
  - `Option`/`Result` instead of 0/null sentinels, status ints and out-parameters;
  - methods and traits instead of `ee_x_call(obj, op, a, b, c)`;
  - std types and iterators;
  - no global mutable state where an owner can hold it;
  - Rust names (drop the `ee_<crate>_` prefixes).
- **Sim objects:** typed generational ids (slotmap-style keys) into storage owned by a `World` passed `&mut`. No
  `Arc<RwLock>` handle tables, no lock per access. No integer handle cast to `*mut T`, ever.
- **UI and WON objects:** typed newtypes over `Rc<T>`/`Arc<T>`, with `Weak` for back-references (track U below).
- **Byte-identical oracle and captures are NOT required.** Every difference must be explained in the report: what
  changed, why it is not a bug. A difference is a bug until shown otherwise. The live gates (AI game alive, LAN game,
  tours) must pass.
- **`repr(C)` goes** wherever no ABI or file byte layout needs it.

## Design decisions (fixed for every package)

1. **Ids.** One module, `ee_sim/src/ids.rs`, with one newtype per family:
   - `ClassId(u16)`: the unit type index, fixed after load, no generation;
   - `PlayerId(u8)`: 0..16, fixed slots, no generation;
   - `TilePos { x: u16, y: u16 }`: fixed array;
   - `UnitId`, `GoalId`, `GroupId`, `AreaId`, `EffectId`: generational `{ index: u32, gen: u32 }`.
   
   The saved/network unit id (`player<<24 | n`, never reused) stays as the serialized identity. The arena key is
   in-memory only, mapped by a `BTreeMap<SavedUnitId, UnitId>` that is rebuilt on load. Ids are `Copy`, `Eq`, `Ord`,
   `Hash` and `Debug`, and never convert to or from pointers.
2. **Arena.** One generic `ee_sim/src/arena.rs` (`Arena<K, T>`):
   - a slot `Vec`, a generation per slot, a LIFO free list;
   - iteration in slot order;
   - `get`/`get_mut` returning `Option`; `get2_mut` for two disjoint entries.
   
   The LIFO free list mirrors `ee_base/src/util/pool.rs`, so allocation order, and therefore the two orders that
   depend on addresses today (hazards H1 and H2 below), can be kept exactly. Write it in-house (about 200 lines)
   rather than adding a crate, unless `slotmap` fits without changing order.
3. **World.** `ee_sim::World` owns every family's arena and the sim's managers:
   - the path manager, continent manager, tech tree, area effects, calamities and contagion, groups and goals;
   - the state now in sim `static Mutex`/`thread_local!` tables (the goal-kind tables BUILDS, GATHERS, ...;
     `STORE`, `ORDER`, `GOAL_COUNTER`, `cp/timers`).
   
   ee_game owns the one `World` and passes `&mut World` into the tick and the command entry points. The `g*` byte
   `Storage` statics in `ee_game/src/gamecpp/global_objects.rs` go. Readers that are not the sim (render, HUD, editor)
   get `&World`.
4. **Host re-entry.** Today `host::game().x(...)` calls into ee_game re-enter objects the caller is changing, so
   nothing can hold `&mut` across them.
   - Rule: **move the object bodies into ee_sim** (`gamecpp/unit_objs.rs`, `player_alloc.rs`, `player_hosts.rs`,
     `map.rs`, `tile.rs`, `calamity_*.rs`, `unit_*_host.rs`) as methods on `World`. The host table then keeps only
     true outward calls (render, sound, UI notification, media), and those take ids, not objects.
   - A host call that must stay gets `&mut World` (or the ids it needs) passed explicitly. Never a pointer.
5. **Views.** `world/view.rs` (`UnitView`, `PlayerView`, `ClassView`, `TileView`, `WorldRead`; about 1,200 uses) is
   the seam. Re-implement each family's view over the arena first, keeping its interface, so callers keep compiling.
   Then migrate callers to direct `&World` methods and delete the view.
6. **Lifetime (H6).** A killed unit stays readable today while goals, effects, calamities or the path manager hold a
   reference, and code reads it (hp <= 0).
   - Keep that behaviour first: the unit's arena entry gets a `Dying` state. The entry is removed when its last
     holder lets go (a holder count in the entry; no `Rc`).
   - Only after the family is converted may a separate, explained change drop dying units earlier.
7. **Saves.** The binary save format already writes ids and indices. Only the after-load fixups change: they become
   id-map rebuilds (`persist_world.rs`, `persist_parts.rs`, `world_save.rs`, `RestorePointers`). A serde save is
   MODERNIZATION_PLAN B1 and not part of this phase.
8. **Captures.**
   - Audit records that may dump raw addresses before changing storage: the CB** combat records dump
     `EeCombatStoredUnit.object`, a `u64` address.
   - VWCK/USCK (`world/check.rs`, `units/us_check.rs`) compare views and the store against the objects each tick.
     Keep them while views and objects coexist, and retire them in the commit that removes the duplicate.

## Determinism hazards (keep these orders explicit)

- **H1 Combat regions** (`combat/regions.rs` `collect`): target candidates are sorted by unit address. Sort by arena
  slot order, which equals today's order only if the arena mirrors the pool's allocation order.
- **H2 Continent passes** (`astar/cm_passes.rs` `assign_kind_ids`): walks a `BTreeSet<u64>` of area addresses. Use
  `AreaId` in allocation order.
- **H3 The pool's reuse order** (`ee_base/src/util/pool.rs`). If the arena's free policy differs, H1 and H2 change.
  Allowed, but explain it, and land it alone.
- **H4 Maps keyed by address that are only used for lookup**: rekey freely (the goal tables, `players.rs`,
  `player_lists.rs`, `store.rs by_object`).
- **H5 Linked lists** (tile unit lists, the world unit chain sorted by x, contacts, `mNext`/`mPrevious`) and
  `units/order.rs UpdateOrder`, walked last to first with one random stream: keep insertion order exactly; use a `Vec`
  of ids with the same order.
- **H6 Refcount lifetimes**: see decision 6.
- **H7 Counters**: per-player unit ids, `GOAL_COUNTER`, contagion `next_id` and effect handles keep their values.

A package that hits H1 to H3 or H6 lands the order change on its own commit, with its oracle and capture difference
explained.

## Work packages

**Shared hot files.** Each has one owner per round; others ask the owner for a line:
- `world/view.rs`, `world/layout.rs`, `world/heads.rs`, `world/unit_fields.rs`
- `records.rs`, `host.rs`
- `ee_game/src/sim_host.rs`, `gamecpp/global_objects.rs`, `gamecpp/unit_objs.rs`

| Package | Order | Scope | Checks beyond the standard set |
|---|---|---|---|
| **WP0 Foundation** | first, one agent, blocks A to E | `ids.rs`, `arena.rs` (with unit tests, including order tests mirroring `pool.rs`), the `World` skeleton owned by ee_game and passed `&mut` into the tick (`units/tick.rs`, `upd_entry.rs`) and command entry points. It holds the existing globals at first and doesn't move any family yet. It owns `view.rs`/`layout.rs` for the round and hands each family's half to its package. | arena tests; oracle identical (pure plumbing) |
| **WP-A Unit classes and stats** | after WP0 | `world/unit_class_fields.rs`, `stats_fields.rs`, `units/uc_*`, `cls_*`, `uc?_*`, `stats.rs`, `tech/nodes.rs UNIT_CLASS_INFO`, `ee_game/gamecpp/unit_class_host.rs`, the class half of `unit_objs.rs`. `gUnitClassTable` → `Vec<UnitClass>` indexed by `ClassId`; the refcount goes (classes live for the game). | captures `units`, `missile`; ee_render `ClassView` callers |
| **WP-B Players and computer players** | parallel with A | `world/player_fields.rs`, `units/player_*`, `players.rs`, `player_lists.rs`, `cp/*`, `ee_game/gamecpp/player_alloc.rs`, `player_hosts.rs`. `mPlayers[17]` → `[Option<Player>; 17]` indexed by `PlayerId`; `ComputerPlayerHead` → an `Option<ComputerPlayer>` field. | PLST/PLEC in `oracle`, `late`, `space`, `calamity`; the saveload matrix; `scenario_check` |
| **WP-C Map, tiles and areas** | parallel with A and B | `world/map_fields.rs`, `gamecpp/map.rs`, `tile.rs`, `rts/map.rs`, `rts/tile.rs`, `units/uu_tiles.rs`, `tile_sight*`, `astar/objects.rs` (area handle → `AreaId`, H2). Tile unit lists become `Vec<UnitId>` per tile, keeping order (H5). | CNTB/CNTR/CNTQ/ASRN/ASGR; `scenario_check`; `sim_editor` both modes |
| **WP-D Goals and groups** | after WP0, parallel | `units/goal_obj.rs`, `rust_goal.rs`, `goals.rs`, the goal-kind files (their `Mutex<BTreeMap<u64, State>>` tables become one `Goals` arena of `enum GoalKind { Build(..), Gather(..), .. }` in `World`), `combat/goal_objects.rs`, `group_obj.rs`, `group_*`, `ag*`, `patrol*.rs`. | `groups` capture, CBGS/CBTC; saveload |
| **WP-E Units** | last, after A to D; one agent for storage, then callers split by directory | `gamecpp/unit_objs.rs`, `units/store.rs`, `registry.rs`, `us_fill.rs`, `cu_fwd_view.rs` (refcount → `Dying`, decision 6), the unit half of `view.rs`, the ee_base pool (retired when nothing allocates from it). Then the callers in parallel: `combat/`, `ai/`, `scenario/`, `units/` by prefix, ee_render `gfx/` effects (unit `u64`s with refcount callbacks → `UnitId`). | `units`, `transport`, `effects` captures; `gates.sh` |

**Parallel tracks in the other lanes' crates** (they can start with WP0, since they don't touch the sim's objects):
- **U: ee_ui object references.** The integer `HandleTable` in `ee_ui/src/handles.rs` → typed `Rc<T>` newtypes (`ListRef`,
  ...) with `Weak` back-references; the isize op dispatchers → typed methods. Also ee_game's screen `HandleTable`
  (`ee_game/src/screens/handle_table.rs`).
- **W: WON GUI and lobby object references.** The same for `ee_won_gui/src/handles.rs` and the lobby's `SharedTable`s.
  Threads may need `Arc`; a plain `Mutex` per object is fine, not per table access.
- **P (phase 4, may start):** contain the real platform FFI (Win32, SDL, GPU, sockets) in small audited modules, each
  with a `// SAFETY` per block, `#![deny(unsafe_op_in_unsafe_fn)]` and a module doc of its invariants.

Suggested staffing: WP0 alone first (hours, not days). Then A, B, C and D in four lanes with U and W in two more,
at most 6 Opus lanes and at most 2 forks each, capped by the 3 harness slots. Then E with its caller split.

## How each package works

1. Branch from the current `rust` in its own worktree (`git worktree add -b p3-<pkg> ../empire_earth_next-p3-<pkg> rust`).
   Keep `build/p3-<pkg>/NOTES.md` current: what moved, what is left, decisions.
2. **Per family:**
   1. Define the Rust type: plain struct, owned fields, `Option`s, enums, no `repr(C)`, no offsets.
   2. Put its storage in `World`.
   3. Re-implement the view over it.
   4. Move its alloc and free bodies from ee_game into ee_sim as `World` methods.
   5. Convert its fns from `u64`/`*mut` to the id plus `&World`/`&mut World`, or to methods on the type.
   6. Delete `fields_of`, its layout offsets, its `world_field!` uses and its record type.
   
   **A representation change is whole or not at all**: constructor, every lookup (all crates, tests included),
   free and Drop in the same commit.
3. **Hard rules** (each cost a fix before):
   - Never strip `unsafe` from a fn that still dereferences a raw pointer it is given (clippy
     `not_unsafe_ptr_arg_deref`; the gate runs `-D warnings`).
   - No double release (free fn plus Drop).
   - A deleted op arm or method that a caller still sends: grep the callers.
   - Never hoist argument decoding out of a `match` on the op.
   - State that other threads need is not `thread_local!`.
   - Macro parameter order: check every call when you edit a macro.
   - After renames, `cargo check --workspace --all-targets`.
   - Commit often, LF endings (keep CRLF files CRLF), `cargo fmt --all`. One concern per commit; messages end with
     the co-author line.
   - Never push, merge never rebase, never touch `upstream`, don't edit CLAUDE.md.
4. **Rerun the sweep:** `python -I tools/port/gemini_sweep.py` (handles, hoists, double release, dropped ops, tls).
   A new hit is yours to fix.

## Checks (on each package's tip; live sessions through `python -I tools/harness/slot.py run --owner <branch> -- ...`)

- `python -I tools/rust_build.py gate`: PASS.
- `python -I build.py -j 10 --sim` and `--test-profile windowed-software`: 0 unresolved, 0 duplicates.
- `cargo build --release --bin ee-aoc --bin ee-sim`.
- `python -I tools/port/unsafe_census.py --ratchet <the rust sha you branched from>`: PASS (no form, unsafe or crust,
  goes up in any crate). Report the before/after for your crates.
- The oracle, seeds 2-7 vs `ref` (`tools/sim_oracle.py`). Captures `oracle`, `late` and your package's profiles. The
  saveload matrix (`--expect tools/saveload_expect.txt`). `tools/scenario_check.py --jobs 2`. `tools/sim_editor.py` and
  `--civbuilder`.
- `bash tools/gates.sh`: GATES PASS. Plus the editor and random-game tours for packages touching UI-read state.
- `python -I tools/eedata/eedata.py check` if data or rules code moved.
- `df -h /c` before captures; delete each capture run once read.

## Differences and re-baselining

- WP0, and the first step of each family (the views over the arena), should be oracle-identical; a difference there
  is a bug.
- Order changes (H1 to H3) and lifetime changes (H6) land alone, each with its oracle and capture diff explained:
  which records, which seeds, why.
- The integrator re-baselines `ref` and the capture goldens once per integrated round, from the explained
  differences only.

## Target and done

Per family, done means:
- no `fields_of`, layout offsets, `world_field!` or `repr(C)` for the family;
- its fns take ids or references;
- its storage is in `World`;
- its view is gone or a thin `&World` method set;
- no `unsafe` left in its files except what a real FFI needs.

Phase 3 is done when `EeWorldLayout`, `world_field!`, `records.rs` and the ee_base pool are deleted, ee_sim has no
`u64` object parameters, and `static mut` is zero in ee_sim and ee_game. The census measures it: expect ee_sim's
`unsafe_total` under 500 and its `crust_ptr_casts` and `crust_raw_ptr_fns` near zero.

## Report (each package)

- Tip sha and its base.
- Census before and after for the touched crates.
- Every check's result line.
- Every oracle and capture difference with its explanation.
- Files outside the package's scope that it changed.
- What is left and what blocks it.
- Append a section to docs/progress/unsafe-burndown.md and PORT_LEARNINGS.md (CRLF: append with Python bytes).

## Follow-ups left by round 1 (any lane may take one; each is small and self-contained)

- **ee_base exports for the C++ test drivers.** About 67 `#[no_mangle]` exports in ee_base stay, because the C++
  test drivers under `tools/` (`sdl_test`, `tcp_test`, `gx_test`, `rmap_gate`, `crate_move.py`) call them. They
  stay until each driver's class goes: move the driver's checks into Rust tests (a golden first), then delete the
  driver and its exports together.
- **`tools/gx_test` no longer builds.** Port its checks to Rust tests or delete it with its exports (above).
- **`tools/port/gemini_sweep.py` ops pass.** It runs in about 17 s but reports about 600 hits, mostly ops whose
  arm is reached another way (a range, a wildcard, a forwarder). Cut the noise, and add a pass for swapped macro
  parameters (the `comp_layer_safe` (me, obj) bug of round 1).
- **`ee_game/src/gamecpp/scenario_host.rs` (about line 1403), `world_y`**: decoded outside the op's `match` arm (a
  hoist). Dead in the game today; fix it when the file is touched.
- **Hotkey labels**: a key with no name shows as "(D + )". Find where the modifier+key text is built.
- **The test fixture's null checks** (`ee_game` test fixture): some commands assume an object exists; return an
  error line instead.
