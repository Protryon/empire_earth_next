# The unsafe burndown

Round 1 (2026-12-05): three lanes (sim, game and render, WON and base) over the leftover C interface (phase 1) and
the link-time cycle (phase 2); the sim lane may start the object model (phase 3). One section per lane.

## Sim lane (us-sim1: crates/ee_sim, crates/ee_data)

### Phase 1: the leftover C interface

- 1,003 of ee_sim's 1,145 `#[no_mangle] extern "C"` exports had only Rust callers: plain Rust fns now (the Lua C
  functions keep `extern "C-unwind"`, the two stored in C-ABI fn pointers keep `extern "C"`). 13 had no caller:
  deleted. What keeps a symbol: the exports ee_game's `extern "C"` blocks and `cpp_shims!` lines still import (about
  125; the game lane can turn those into direct calls, then they go too).
- Subsystems made Rust types (methods over `&`/`&mut`, owned storage, enums in place of op codes, Option in place
  of 0/null):
  - the continent manager (`EeAStarCmRecord` owns its grids and tables; ~51 raw-pointer fns are methods; the build
    passes keep a `NonNull` form, see below);
  - the contagion manager (owns its helpers; typed save I/O through traits), a unit's waypoint list and goal queue;
  - the path manager (`PathCall`/`PathReply` enums), the path modifiers (`Rc`), patrol groups and the off-map lists;
  - the computer player's lists (`Option<Box<EeCpLists>>` in its record), the tech tree's saved lists and epochs,
    the capture records, the area effects' running state, the unit sets (an iterator).

### Phase 2: the link-time cycle

- ee_sim imported 200 functions and 9 globals of ee_game and ee_render through 48 `extern "C" {}` blocks. They are
  the fields of `ee_sim::host::GameHost` (crates/ee_sim/src/host.rs), filled by path in
  crates/ee_game/src/sim_host.rs and registered by `ee_rust_init`; the combat store's three bridges are a table of
  their own (`combat::store::StoreHost`). ee_sim's imports of its own exports are direct calls.
- ee_sim's build script (its /FORCE:UNRESOLVED) is gone: its tests link strictly. ee_game's stays: its test
  programs still leave ee_ui's imports (`ee_ui_*`, imported by ee_game's extern blocks) unresolved.
- Left: the Lua C API (mlua-sys), the C runtime's stdio (`fopen`, `fread`, ...) and ee_base's `PlatFOpen` (a lower
  crate: it always links).

### What phase 3 has to do

The unsafe left in ee_sim is mostly the object model: units, players, tiles and goals are C-layout records read
through `u64` addresses and layout offsets (`fields_of`, `records.rs`, `EeWorldLayout`), and the host calls into
ee_game re-enter the objects being changed, so a `&mut` cannot be held across them (the continent passes, the path
manager, the computer player's save, the tech walks, patrol groups keep raw-pointer forms for that reason). Typed
generational ids into World-owned storage (passed `&mut`) remove both.
