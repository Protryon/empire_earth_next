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
