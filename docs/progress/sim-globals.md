# Removing simulation globals

The target is zero mutable global state in `ee_sim`, including static locks, atomics and thread-local storage. Give persistent game state to the world and temporary buffers to the operation that uses them. Pass those owners explicitly through the call chain. Release any borrow before a callback that can re-enter the simulation.

## Tracking

Run `python3 -I tools/port/sim_globals.py --list` to locate declarations and `python3 -I tools/port/sim_globals.py --ratchet origin/rust` to compare changes. Pull requests check for growth in either mutable or unclassified production storage. The source scan does not expand macros or resolve arbitrary Rust types. Review opaque types, callback registrations and storage hidden behind helpers manually. Tests and examples have a separate count.

Keep tracking indirect access with `python3 -I tools/port/unsafe_census.py --ratchet origin/rust`. Moving state into a world still leaves work wherever the caller looks up the current world. The [world threading plan](world-threading-plan.md) describes how to pass references through callers.

| Checkpoint | Mutable production | TLS | Mutex or indirect mutex | Atomic | Ambiguous | Test and example mutable | Indirect world sites in sim |
| --- | ---: | ---: | ---: | ---: | ---: | ---: | ---: |
| Baseline at e9dfe114d | 143 | 95 | 20 | 28 | 1 | 31 | 1,683 |
| 15 at bd27b0bd7 | 108 | 88 | 8 | 12 | 1 | 29 | 1,651 |
| 16 at 9426f6bd0 | 47 | 35 | 3 | 9 | 1 | 27 | 1,651 |
| 18 at 88feacf38 | 3 | 1 | 2 | 0 | 0 | 26 | 1,610 |
| 19 at d92823f75 | 0 | 0 | 0 | 0 | 0 | 27 | 1,610 |
| 20 at e48b1b92e | 0 | 0 | 0 | 0 | 0 | 1 | 1,610 |
| 21 at 34c71a95e | 0 | 0 | 0 | 0 | 0 | 1 | 1,532 |
| 22 at eca2c6970 | 0 | 0 | 0 | 0 | 0 | 1 | 1,494 |
| 23 at b233f5260 | 0 | 0 | 0 | 0 | 0 | 1 | 1,421 |
| 24 at 11258bee1 | 0 | 0 | 0 | 0 | 0 | 1 | 1,023 |

Counts use the checkpoint 19 scanner on each revision. It now follows local struct fields. The earlier scan missed the static combat capture array containing six mutexes. This increases the historical count by one declaration.

## Checkpoint 15

World ownership now covers patrol IDs, sound alternation, AI session data, scenario controls, technology epochs, path waiters, terrain fallback and unit diagnostics. Combat and network messages read simulation facts without the previous StoreHost and UnitOrders dispatch tables. The AI registration still exposes a weak session reference for reentrant callers. It counts as mutable until those paths receive the session explicitly. The effects trait registration remains unclassified.

Linux ran 7,587 tests with eight ignored. Both release configurations built and Windows cross-Clippy passed in both configurations. The live tour, AI game, LAN, editor and campaign reopen passed. The iced tour covered 26 forms and 70 milestones. Editor output matched all 9,358 lines. Seed 2 matched 106 simulation and three effects digests, with four additional simulation digests lacking a reference.

## Checkpoint 16

Lua allocator state owns the AI host. Each operation owns temporary unit lists, class buffers, geometry records, load cursors and preview data. A recording now owns its file, per-thread filters, placement scopes and economy tick ownership. It survives game resets. AI and recording callbacks still reach these owners through the weak registration.

Linux ran 7,601 tests with eight ignored. Both release builds, Windows cross-Clippy, live gameplay, LAN, editor, campaign reopen and all 70 UI milestones passed. The editor matched 9,358 reference lines and seed 2 matched 106 simulation digests with four lacking a reference. Effects replay exposed an early hold applied to the fallback recording. Applying the hold after world registration restored all three effects digests and byte-for-byte equality with checkpoint 15. The startup fix was checked with a release simulator rebuild and strict Linux Clippy.

## Checkpoint 18

Worlds own the path manager, search state, unit IDs and clearing state. Tile walks and contact callbacks take local snapshots. Each WorldAccess checks its own borrows. The game synchronizes its existing WorldCell and retains the outer frame and tick guards. A live replay caught a nested lookup when resolving gather goals. Planning now uses the already borrowed world for both IDs. A regression test covers that path.

## Checkpoint 19

Startup passes the AI session directly to callers. Combat capture belongs to the recording. The weak registrations and implicit production fallback world are gone. Legacy recording producers can still request the active stream through the game callback. This copies the recording handle independently of a state borrow. Mine depletion and waypoint insertion also avoid borrowing the same world twice.

The production scan finds 20 write-once declarations for configuration, immutable tables and callback registration. The game still owns synchronized state. Calls through its registered functions can reach that state. The 1,610 indirect sites are a separate measure of remaining work to pass explicit world references.

## Checkpoint 20

AI, pathfinding, combat, unit, scenario, terrain and technology tests now own their fixtures or use a test world. The only mutable test declaration is the thread-local `TEST_WORLD` in `world/game_hooks.rs`. The absolute check in `python3 -I tools/port/test_sim_globals.py` rejects all other mutable or unclassified declarations. The ordinary game dependency graph excludes `test-world`. Explicitly enabling that feature, including via `--all-features`, brings in the fixture.

Disabling the fixture at checkpoint 19 caused at least 262 library tests to fail before a second panic during cleanup aborted the run. Start with unit stores, technology and scenario tests when converting the remaining callers. Pass local owners to setup, operations and cleanup together. Keep the fixture visible in the census until the downstream game and renderer tests also work without it.

The zero count applies to mutable global storage in the simulation crate. For example, individual AI sessions, recordings and path modifiers still use their own locks to communicate across threads.

### Verification

Linux passed 7,655 workspace tests with eight ignored, plus the four standalone tests without the fixture feature. Both release builds, strict Linux Clippy and Windows cross-Clippy in both configurations passed. The live tour, AI, LAN, editor, campaign reopen and all 70 UI milestones passed. Editor output matched 9,358 lines. The seed 2 simulation and effects recordings matched checkpoint 16 byte for byte. All 106 simulation and three effects reference digests matched, with four additional simulation digests lacking references.

The renderer and GX tests now share one test-only GPU guard through device teardown. A previous native Linux job crashed during concurrent initialization. The cause remains unconfirmed. Three additional eight-thread runs of all 919 renderer tests passed locally.

## Checkpoint 21

Simulation access fell by 78 sites across unit initialization, host dispatch,
players and AI. The remaining 1,532 comprise 322 direct hooks, 289 token
lookups and 921 wrapper calls. These are source counts. One lookup in a
loop can run many times. The game has 222 sites and the renderer has 12.

Unit lookups inside an existing World borrow now use the supplied arena.
The path manager detaches cancelled searches before calling the release
handler. It defers recycling an active machine until its callback finishes.
Regression tests cover the next queued unit surviving same-unit cancellation
and the machine being released only once.

## Checkpoint 22

The simulation has 312 direct hooks, 278 token lookups and 904 wrapper
calls. Game code has 214 indirect accesses and rendering has 12. Across
the three crates, the count fell by 46 to 1,720.

Load ordering now borrows the unit arena once for the sort. A regression
test supplies a separate arena to catch accidental global lookups. The
computer player reads or edits fields within a limited scope and takes a
snapshot before callbacks. Camera, minimap and editor queries reuse the
World supplied by the caller.

## Checkpoint 23

The simulation has 307 direct hooks, 238 token lookups and 876 wrapper
calls. The game and renderer remain at 214 and 12. The total fell by 73
to 1,647 across the three crates.

AI, pathfinding, player upgrades and placement now reuse the caller's
views or take scoped snapshots before callbacks. The unit class host
applies typed edits to a supplied World. Group validation reads all 22
slots together. Saving still preserves duplicate slots and the last
matching hot key.

Goal construction, scenario state and queries pass the generational key
directly. The goal arena reads kind and ID together and restores the
counter and provisional ID in one borrow when loading an empty goal.

## Checkpoint 24

The primary measure is the number of indirect World access sites. Across
the three crates it fell from 1,647 to 1,213, a reduction of 434 (26.4%).

| Crate | Direct hooks | Token lookups | Wrapped calls | Total |
| --- | ---: | ---: | ---: | ---: |
| ee_sim | 307 → 306 | 238 → 164 | 876 → 553 | 1,421 → 1,023 |
| ee_game | 32 → 32 | 56 → 41 | 126 → 105 | 214 → 178 |
| ee_render | 10 → 10 | 0 → 0 | 2 → 2 | 12 → 12 |
| All | 349 → 348 | 294 → 205 | 1,004 → 660 | 1,647 → 1,213 |

The biggest change was in `units/cu_view.rs`, down from 310 to 75 sites.
The dispatcher decodes plain record operations before borrowing the World.
The operation then reads or edits the supplied records. Unit-class edits
can share an exclusive borrow across related fields. The fallback
`apply_unit_edit` is a free function so the census also counts callers
that still need a borrow. The earlier method escaped that check.

AI bindings reuse a read token. Herd checks, placement ghosts, unit save
and restore, player utilities and game order lookups use scoped views or
snapshots. Unit-set loading finishes file reads before replacing and
linking the records together. Callbacks that can re-enter the simulation
run outside the borrow.

### Runtime measurements

Consolidating dispatch can remove many source sites while still taking
one borrow per operation. To measure the effect separately, run the
Linux release `ee-sim` with `ee_game/test_profile`, Hard difficulty,
no cheats or capture, one process per seed and a 600-second game limit.
In a separate build, count calls to the production `with_world_at` and
`with_world_mut_at` functions in `ee_game/src/sim_world.rs` from startup
through the final sample in `sim_driver/driver.rs`. Exclude recording
probes. The temporary counters are absent from the shipping code.

| Seed | Reads before | Reads after | Writes before | Writes after | Fewer calls |
| --- | ---: | ---: | ---: | ---: | ---: |
| 2 | 160,775,742 | 159,757,549 | 27,910,933 | 26,912,145 | 2,016,981 |
| 3 | 152,566,212 | 151,583,953 | 26,520,546 | 25,568,825 | 1,933,980 |

The two runs fell from 367,773,433 to 363,822,472 calls, down 1.07%.
Both revisions reached PT 9,604 and 600,250 game milliseconds on
each seed. The reports matched on all 21 samples per seed and all
other fields excluding wall-clock timings. These counts measure
access frequency. They do not establish a speedup.

A second pass sampled every 997th read and write independently, grouped
by the caller location recorded by the game. The two reads in
`units/rec.rs` together accounted for about 41% of all sampled accesses
on each seed. Start with callers of `unit_view` and `with_unit` that can
reuse a World via `unit_view_in` and `unit_in`. The next largest read
was `world::unit_class::class_handle_at` at roughly 7%. These percentages
describe where to investigate. Some callers still need an initial borrow.

### Verification

Linux passed 7,722 workspace tests with eight ignored, strict Clippy,
formatting and both release builds. Windows cross-Clippy passed for all
eight crates and all targets with and without the test profile using
the existing Lua override. Production simulation globals remain at zero.

The 2,700-second simulation matched all 106 available C++ digests.
Four lacked a reference. Against checkpoint 23, all 10,714,614 records
outside TNMT matched byte for byte in order. All 34 TNMT records also
matched in their own order, with 26 appearing at different positions
among the other records. The effects capture and the 9,358-line editor
output matched checkpoint 23 byte for byte. All three effects digests
matched the C++ reference.

The tour, editor and LAN exercises passed. Host and joiner finished at
PT 2,662. The first graphical AI exercise exited with SIGSEGV during
early play. It passed on the same binary in the original slot, in
another slot and under GDB. One additional run timed out waiting for
form 7 to close while the game log advanced beyond 960 game seconds.
The next run in that slot passed. Neither the crash nor the timeout
has a confirmed cause. The iced exercise passed all 70 milestones
across 26 forms and 90 clicks.

## Standalone world access

Standalone drivers own a `World` and pass references to simulation functions. When callbacks need checked access, construct `ee_sim::world::game_hooks::WorldAccess::new(World::new())` once per simulation. Use `owner.update(World::note_tick)` to advance that world and `owner.inspect(World::tick_count)` to read it. Multiple owners can coexist on one thread. Reentering a borrowed owner still fails at the nested call.

The implicit `with_world*` functions and game AI services require game registration in production. Use `try_with_world` for an optional probe before startup. It returns `None` without invoking the callback if no game is registered. It propagates borrow errors. Capture is inactive until a recording is available. The game and simulation binaries register their host in `ee_rust_init`. The three capture replay examples use pure replay functions.

Unit tests share a per-thread fixture. The `ee_game` and `ee_render` dev-dependencies enable `ee_sim/test-world` because dependencies compile without the caller's unit-test configuration. The census reports this fixture under tests and verifies its feature wiring in the workspace manifests. Run `cargo test -p ee_sim --test standalone_world` to exercise the production dependency configuration and add `--features test-world` to check the downstream fixture.
