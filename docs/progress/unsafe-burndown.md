# Unsafe burndown

The leftover C interface of the all-Rust game (main e0ed109bb): `#[no_mangle]` exports no C++ calls any more, extern
blocks importing our own crates' symbols, `repr(C)` records and objects reached by address. Shared rules: the round's
brief (phases 1 and 2 this round; the object model is phase 3). One section per lane.

## Game and render lane, round 1 (`us-game1`, 2026-12-05)

Crates: ee_game (minus the sim lane's files), ee_ui, ee_render, ee_audio. Base: rust 9580c48dc; merged rust once
more at a4169bd61 (the ee_ui list handle fix, the crust census).

### Done

- **Phase 1, the exports**: every export of the lane's crates that only Rust calls lost `#[no_mangle]` and the C ABI
  (1,500+); those passed as C function pointers keep `extern "C"`; dead ones deleted with the chains they alone
  reached (scenario intro's Clear, the server's Post 0x12, the WON glue's never-set C++ host, World's destroy, ...).
  `no_mangle` 1,744 -> 228. What is left: the harness's `EETestUI*`, the exports ee_sim's extern blocks import (the
  sim lane's phase 2), the ones the sim lane's own files define, and the `ee_screenscpp_*` shims named by symbol.
- **Phase 2 in the lane's files**: extern-block declarations of our own crates' exports became `use` of their paths
  (screens, gamecpp, rts, sim_driver, fixture, posix main); ee_ui imports nothing from ee_game any more (two hooks on
  `ee_ui::lle_hosts::ManagerHooks`, registered with the UI manager); the shim macros' symbol entries that named Rust
  fns name paths. Left: ee_base's `Plat*` (behind its private `exports` module: the base lane), ee_sim fns behind
  its private `game` modules, libc, and the sim lane's files.
- **ee_ui's `no_cpp` feature is gone**: it hid ee_ui's game-side code from `--all-targets` checks and clippy.
- **Handle tables**: ee_ui's never reuse a handle (a stale one finds nothing); ee_game's screens table already
  counted up.
- **One subsystem made idiomatic**: the main game form's unit hack (a `Box<UnitHack>` the form owns, a typed
  `UnitHackHost` trait instead of a handle table, u32 method codes and a 19-op integer host).

### Not reached, and why

`unsafe_total` fell 10,319 -> about 10,150, not the 25% asked. Both forks (ee_render; ee_ui + screens) found the
rest is the object model: ee_render's objects are `*mut Self` on purpose (host calls re-enter them), the screens reach
C-layout records by address and accessors that may return null. Making those fns safe in their current shape would
be unsound; they go with phase 3 or with subsystem rewrites like the unit hack's.

### Second part (after the owner's 2026-12-05 evening goal: phases 1 and 2 done everywhere)

- Merged us-sim1 and then rust b4d38c314 (fix-won-lan, gemini-review, fix-gr-won-handles).
- **Phase 2 done for ee_game, ee_render and ee_ui**: no extern block imports a symbol of our crates any more (the
  ones left are libc and the C runtime); ee_sim's 29 `game` modules, ee_base's `plat_sdl::exports`,
  `plat_sys::file` and `ustring::fileio` were made public for it. The direct calls exposed declarations that had
  drifted from their definitions (i32 passed where i64 is read, u8 kinds declared i32, another layout's
  PlatFontMetrics), and four declared symbols no longer existed (resolved only by /FORCE:UNRESOLVED).
- **`/FORCE:UNRESOLVED` is gone** from `crates/ee_game/build.rs`: `cargo test --workspace --no-run` links.
- **Phase 1 leftovers**: the last exports nothing imports by symbol lost `#[no_mangle]`/`export_name` (ee_sim's
  included, attribute and ABI only). Left in the lane's crates: the harness's `EETestUI*`, `EETestCommsRefresh`,
  `gEETestComms`, `WinMain`, `ee_sim_exe_main`, and the MSVC-mangled names the debugger harness reads.
- Census vs a4169bd61: ee_game no_mangle 1,102 -> 7, extern blocks 85 -> 29 (libc only), unsafe_total 6,550 ->
  6,422; ee_render no_mangle 562 -> 0, extern blocks 9 -> 3, unsafe 3,011 -> 2,926; ee_ui no_mangle 80 -> 7,
  extern blocks 7 -> 2, unsafe 758 -> 731. The unsafe_total target was waived (phase 3).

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
