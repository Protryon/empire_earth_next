# Game record ownership

This follows the [unbounded reference cleanup](record-ownership.md). The baseline is `16abbee90c` on rust. The accepted Lua boundary is unchanged.

## What owns each record

- `ae91c8d979` replaced the 16 raw global storage objects. The [game storage module](../../crates/ee_game/src/gamecpp/global_objects.rs) keeps typed settings, defaults, game state, names and staged records. [SharedWorld](../../crates/ee_sim/src/world/game_hooks.rs) owns the two world headers. Game and lobby options have distinct keys for each session. The last owner releases both entries. A test keeps a second session alive, retires the first and checks that its keys fail while the second session retains its values.
- `1b45c53143` moved scratch strings, captures, class data and functors to owned entries. The game still passes numeric keys through older interfaces. Each allocation gets a range of 16,384 values so an old member offset can identify the field. String lookup checks the registered owner and member. An unknown key fails before a memory access. Picking obtains alliance information from the supplied world and visibility uses a captured viewer.
- `0a5ee2d34a` threaded world borrows through map loading, terrain generation, editor changes, camera queries, minimap clicks and tile callbacks. The [world](../../crates/ee_sim/src/world/state.rs) checks membership across all installed maps. A test holds the old map through replacement, edits its tile, rejects it in another world and rejects it after removal. Map and tile handles still derive from addresses. Do not cache one beyond removal because the allocator can reuse the address.
- [Render snapshots](../../crates/ee_game/src/gamecpp/ro_views.rs) copy the water byte and row bounds for shadow queries while the world is held. The snapshot reuses row buffers. This adds a pass over the terrain per frame. Frame preparation still needs world access. The graphics phase can read shadow water after releasing the world. No frame time improvement was measured.

## Locking and remaining risks

The [game native boundary report](game-native-boundary.md) covers subsequent removal of the live calamity accesses and separation of the platform calls.

Settings and staged storage still have process scope. The game retains the record family guards for callback ordering and reentry checks. A family guard can serialize writes across sessions even when each session owns its data. The old map and tile guard is gone. Rust borrows now enforce exclusive edits.

Two unsafe blocks in the game storage module still borrow live calamity heads. The generic address, offset and type accessors are gone. Synchronous media callbacks and file operations still have to supply a live, correctly aligned record and suspend conflicting accesses. A lock cannot prove those preconditions. The next change should pass a borrowed record for file operations and resolve each media request against the active or pending cast that issued it. Cover pending casts, sound release, restore, capture and save checksums before removing the address path.

The other 19 blocks handle native calls. Eight are in driver standard I/O and environment setup, three in fault handling, one in driver startup, three in the native runtime, three in window startup and one in graphics timing. The Windows exception and window callbacks are also unsafe functions. These source counts include platform-specific code. Linux validation does not exercise Windows callbacks.

## Source census

Run `python3 -I tools/port/unsafe_census.py --ratchet 16abbee90c` from the repository root. The six C-style patterns overlap and miss numeric handles. Their sum measures source matches, not independent defects.

| Production metric | Game before | Game after | Simulation before | Simulation after |
| --- | ---: | ---: | ---: | ---: |
| Unsafe blocks | 30 | 21 | 0 | 0 |
| Unsafe Rust functions (excluding external callbacks) | 2 | 0 | 0 | 0 |
| Unsafe implementations | 1 | 0 | 0 | 0 |
| Untyped functions | 320 | 319 | 567 | 567 |
| Integer dispatch | 575 | 575 | 191 | 191 |
| Raw pointer signatures | 49 | 40 | 15 | 15 |
| C-style function names | 159 | 159 | 128 | 128 |
| Pointer casts | 79 | 44 | 11 | 10 |
| C types | 292 | 281 | 300 | 300 |
| C-style total | 1,474 | 1,418 | 1,212 | 1,211 |

The integer dispatch count is unchanged. The [next work list](sim-zero-unsafe.md#next-work) tracks the separate editor and unit dispatch tasks.

## Validation

Formatting, simulation global checks, C interface classification, the census self-test and ratchet, and generated record checks passed.

The first test run rejected two unregistered stack addresses in the storm and pre-0.30 contagion fixtures. `45922f910e` and `838ac60bfd` register typed class records with isolated owners in those tests and two sound tests. All 12 persistence tests passed on the targeted rerun. These two commits changed test code only.

The [release checks](screens.md#reproducing-the-checks) matched all 3,086 checksums over 45 game minutes and all 2,400 checksums after reloading the minute-ten save. The live UI tour passed its input and view checks and matched all 54 distinct records. LAN staging, chat, launch and play passed at physics ticks 731 and 733. Both clients used the same executable. The build script reported an unavailable Git revision and initialized the lobby checksum from `unknown`. This does not establish compatibility across builds.

Editor output matched all 9,358 reference lines from version 287. The first diagnostic trace recorded a view query before the version string, splitting a repeat count and swapping the labels assigned to the first two threads. After accounting for those labels, every line after the startup queries matched.

A repeat with the same binary matched both the editor output and all 25,315 ordered diagnostic lines without normalization. On `838ac60bfd`, the ee_net, ee_lua, ee_sim, ee_data, ee_game and ee_render library and integration suite passed 9,316 tests with five ignored and zero failures. Workspace checks covering tests and examples completed with warnings.
