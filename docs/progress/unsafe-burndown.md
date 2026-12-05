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

## WON and base (us-won1)

Crates: ee_base, ee_won_net, ee_won_gui, ee_won_lobby, ee_net, ee_net_tcp.

| crate | unsafe_total | no_mangle | extern_c_blocks | repr_c |
|---|---|---|---|---|
| ee_base | 1576 -> 1570 | 642 -> 82 | 22 -> 15 | 86 -> 86 |
| ee_won_net | 2359 -> 2117 | 485 -> 0 | 9 -> 5 | 97 -> 94 |
| ee_won_gui | 1481 -> 1227 | 259 -> 0 | 2 -> 2 | 146 -> 146 |
| ee_won_lobby | 834 -> 748 | 201 -> 1 | 4 -> 2 | 60 -> 60 |
| ee_net, ee_net_tcp | 0 -> 0 | 0 -> 0 | 0 -> 0 | 7 -> 7 |
| total | 6250 -> 5662 (-9%) | 1587 -> 83 (-95%) | 37 -> 24 | 389 -> 386 |

No crust count went up (ratchet vs a4169bd61). The 83 exports left: what another lane's `extern "C"` block imports
(ee_base's platform layer for ee_game, ee_render, ee_ui, ee_sim; one ee_won_lobby fn for ee_game) and eight the
tools' C++ test drivers link (PlatFont*, PlatSocketLastError, gPlatSimPortOffset, PlatTimeMilliseconds,
ee_ustring_startup_path, ee_error_record_native). The 24 import blocks left are the C runtime, SDL3 and the OS.

What was done:
- 1,466 `#[no_mangle]` exports no C side calls became plain Rust fns (the ones still handed out as C callbacks keep
  `extern "C"` without the export). None was deleted: the "dead" ones are mostly WON Internet code, which is kept
  (port, not delete). Kept as exports: what another crate's `extern "C"` block imports (the ee_base platform layer
  for ee_game, ee_render, ee_ui, ee_sim), the harness symbols, and the few the tools' C++ test drivers link
  (PlatFont*, PlatSocketLastError, gPlatSimPortOffset, PlatTimeMilliseconds, ee_ustring_startup_path,
  ee_error_record_native).
- ee_won_net: one owned `CFile` for every stdio stream the WON code opens, one `PlatLock`/`Held`/`PlatSignal` for
  the seven copies of mutex guards and events, the auth, peer-auth and GameSpy C ABI as references, slices, `Vec`
  and `Option`; the Sync impls nothing needed are gone.
- ee_won_gui/ee_won_lobby: the registry's lookups are typed (`Registered::KIND`, the kind comes from the type), the
  Box-pointer kinds (Button, Text, Shell) are handle-table objects with a typed `Handle<T>` like the rest, and the
  unsafe `registry::get` is gone; handles carry a generation, so a stale one finds nothing. The widget host and
  layer fn types are safe Rust fns. Fixed: the handle families' layer overrides never ran (the macro's parameters
  were swapped).
- The LAN game crashed on the round's base (the earlier unsafe pass, f3404f600 / 507411e88); fixed here and on
  `fix-won-lan` for `rust`: the game window's handle dereferenced as a pointer (now a typed `Handle<EeWonWindow>` in
  `gamewin::Parts`), a transfer lookup hoisted out of its match (every op read its argument as a RefCount), twelve
  lobby object tables made `thread_local!` (the game thread saw none: now `ee_won_net::shared::SharedTable`), and
  the layer macro's swapped parameters.
- Phase 2 in the lane: every import of ee_base's Plat* exports from ee_base itself, ee_won_net, ee_won_gui and
  ee_won_lobby is a direct call (plat_sys::file::imp, plat_sys::thread::imp, plat_sdl::exports), with the typed
  handles (PlatFile, PlatFind, PlatFileResult, PlatInputEvent) instead of c_void/int.
- ee_base: plat_core <-> plat_sys/plat_sdl/input calls that went through link-time imports (two crates before the
  restructure) are direct calls; the POSIX build compiles again (`terminated` was test-only).

What is left:
- The remaining unsafe is phase 3 shape: C-layout component memory read through `isize` addresses (ee_won_gui
  compmade, compmem, cfggame, gamewin), `*mut c_void` RefCount objects with per-class hook tables (ee_won_net
  cppcore, opobj, qsock, servconn, udp*), FSFileSpec's C records (ee_base fs). They need typed objects
  (`Rc`/`Weak` widget refs, owned ops), not signature edits.
- ee_base's exports other lanes import (`PlatFOpen`, `PlatFile*`, `PlatWindow*`, `ee_ge_*` math) keep their C
  signatures until those lanes' import blocks become direct calls.
- `handles::insert` still returns `*mut T` for ~30 widget types (each needs a whole conversion to `Handle<T>` or an
  `Rc` newtype, per the 2026-12-05 object-reference rule).
- `tools/won_host_coverage.py` reads `include/rust/won_lobby/lobbyctl.h`, which no longer exists: it fails at the
  round's base already (the review lane is repairing it).
||||||| 6a841526c
