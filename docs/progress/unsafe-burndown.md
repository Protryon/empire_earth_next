# The unsafe burndown

Round 1 (2026-12-05): three lanes (sim; game and render; WON and base), phases 1 (the leftover C interface) and 2
(the link-time cycle). Measure: `python -I tools/port/unsafe_census.py`. One section per lane.

## WON and base (us-won1)

Crates: ee_base, ee_won_net, ee_won_gui, ee_won_lobby, ee_net, ee_net_tcp.

| crate | unsafe_total | no_mangle | extern_c_blocks | repr_c |
|---|---|---|---|---|
| ee_base | 1576 -> 1570 | 642 -> 118 | 22 -> 17 | 86 -> 86 |
| ee_won_net | 2359 -> 2116 | 485 -> 0 | 9 -> 7 | 97 -> 94 |
| ee_won_gui | 1481 -> 1229 | 259 -> 0 | 2 -> 2 | 146 -> 146 |
| ee_won_lobby | 834 -> 756 | 201 -> 1 | 4 -> 4 | 60 -> 60 |
| ee_net, ee_net_tcp | 0 -> 0 | 0 -> 0 | 0 -> 0 | 7 -> 7 |
| total | 6250 -> 5671 (-9%) | 1587 -> 119 (-92%) | 37 -> 30 | 389 -> 386 |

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
- ee_base: plat_core <-> plat_sys/plat_sdl/input calls that went through link-time imports (two crates before the
  restructure) are direct calls; the POSIX build compiles again (`terminated` was test-only).

What is left:
- The remaining unsafe is phase 3 shape: C-layout component memory read through `isize` addresses (ee_won_gui
  compmade, compmem, cfggame, gamewin), `*mut c_void` RefCount objects with per-class hook tables (ee_won_net
  cppcore, opobj, qsock, servconn, udp*), FSFileSpec's C records (ee_base fs). They need typed objects
  (`Rc`/`Weak` widget refs, owned ops), not signature edits.
- ee_base's exports other lanes import (`PlatFOpen`, `PlatFile*`, `PlatWindow*`, `ee_ge_*` math) keep their C
  signatures until those callers move; ee_won_gui's gamehost.rs still imports the SDL window/cursor exports (their
  types are `PlatWindow`, the import says `c_void`).
- `handles::insert` still returns `*mut T` for ~30 widget types (each needs a whole conversion to `Handle<T>` or an
  `Rc` newtype, per the 2026-12-05 object-reference rule).
- `tools/won_host_coverage.py` reads `include/rust/won_lobby/lobbyctl.h`, which no longer exists: it fails at the
  round's base already.
