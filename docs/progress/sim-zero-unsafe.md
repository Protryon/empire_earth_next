# Removing unsafe code from ee_sim

## Scope and acceptance

At `2682e029c3`, the census reports 13 production blocks. That count misses callback signatures, foreign declarations and some tests. The finish line is a Cargo package lint forbidding unsafe code in the library, tests, integration tests and examples. Keep the deterministic replay and save fixtures unchanged. Audit native dependencies separately. A safe simulation crate does not make the native Lua runtime memory-safe.

## Removal order

1. Give the unit class fixture a typed zero value. Require the compiler to verify each field supports zero initialization.
2. Replace the AI's copied address and manual drop with owned player state. Release access before reentrant Lua callbacks, preserve save/load and test replacement and teardown.
3. Borrow arena records from their owners. Publish typed world headers and options, keep standalone scenario writes observable and reject stale publications. Do not expose a safe function that accepts an arbitrary address to dereference.
4. Isolate the vendored Lua 5.5 interface in a runtime crate independent of the game. Keep simulation policy, scripts, bindings, budget decisions and ordering in ee_sim. The runtime owns allocation, callback entry, library loading, stack access, string storage and close. Never expose a raw state constructor. Check callback ownership, allocation failure, nested execution, sorting, script errors and golden replays. Report all remaining native code in this dependency.
5. Enforce the lint and run the full package and downstream checks, release checksums, reload, editor, LAN and live UI checks. Compare the workspace census including the native runtime. Document any difference before pushing the merged rust branch.

## Implementation

The package lint in [Cargo.toml](../../crates/ee_sim/Cargo.toml) covers Rust targets built by Cargo, including test-only code. The raw word count includes the AI name `c"unsafe"` and two uses in script fixture data. None is Rust syntax for unsafe code.

- [Views](sim-safe-views.md) borrow players, classes, units, and maps from an arena. [Headers](sim-safe-headers.md) provide copied fields. An arena must be supplied before following a live link. Standalone clients now publish owned records and explicitly replace them when changing the source. A few host adapters still carry numeric identities.
- [AI state](sim-safe-next.md) follows the player. The strategy mutex protects short edits. The scheduler takes the VM out before invoking it. A protected call pins the standalone store, creates a thread-bound read from the transferable publication and lends it to callbacks until the call returns. No script can borrow another VM's job.
- [ee_lua](../../crates/ee_lua/src/lib.rs) is the accepted native boundary. It owns Lua 5.5, allocator state, stack checks, callbacks and string copies. The VM may move between threads while idle. Its stack contexts cannot. The VM is closed before its allocator storage is freed. The [runtime tests](../../crates/ee_lua/src/tests.rs) cover failure, teardown, thread transfer and copied strings. This component still relies on native code, including Lua's nonlocal error handling. The runtime is outside the simulation lint.
- Unit class fixtures use typed defaults backed by derived zero initialization. The generator and generated record changed together. The layout and binary fixtures are unchanged.

## Measurement and next targets

Across the full branch update from the previous remote tip `974273c1e4`, these crates dropped from 3,974 to 2,916 source matches, a reduction of 1,058 (26.6%). This includes 885 removed from the game (2,369 to 1,484), 173 removed from simulation including Lua (1,506 to 1,333) and no change in rendering (99). Unsafe blocks fell from 59 to 49. Most of the reduction in C-style code came from the [earlier ownership and controller work](ownership-plan.md).

For the simulation safety work alone, compare to the merged baseline `2682e029c3` so the concurrent render and game changes are excluded. The [census](../../tools/port/unsafe_census.py) counts overlapping source patterns. The first two numeric columns count unsafe blocks. The remaining columns show the current source.

| Crate | Blocks before | Blocks now | Three or more integer arguments | Integer dispatch | Raw pointer signatures | C names | Pointer casts | C types |
| --- | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: |
| ee_sim | 13 | 0 | 567 | 191 | 15 | 128 | 11 | 300 |
| ee_lua | 0 | 5 | 5 | 1 | 75 | 0 | 0 | 40 |
| ee_game | 35 | 35 | 320 | 575 | 52 | 160 | 83 | 294 |
| ee_render | 9 | 9 | 61 | 6 | 1 | 0 | 0 | 31 |

The four crates went from 57 to 49 unsafe blocks. Simulation and Lua together went from 97 to 90 raw pointer signatures. The six overlapping C-style metrics across the four crates fell from 2,933 to 2,916. Treat the move of the native interface separately from reductions in code. The original per-crate ratchet flags the new Lua crate because there is no previous entry. Keep the five blocks and one explicit VM transfer implementation visible in the report.

Excluding the accepted Lua boundary leaves 2,795 matches and 44 unsafe blocks. The count includes the test-only `fixture_command` parameter in `units/script.rs`. The census scans inline test helpers in production files, so this adds one integer signature without adding a runtime dispatch path.

### Next work

1. Remove [unbounded record references](../../crates/ee_game/src/gamecpp/records.rs). The starting inventory is 39 calls to `at_head_mut`, 20 to `ref_of` and 12 to `ref_mut`. Classify by allocation owner, starting with the unit and class adapters. Return values for reads and scope mutations to a borrow of the relevant store. Check replacement, save and teardown. Finish when all three helpers and their forwarding methods are gone.
2. Replace [global record storage](../../crates/ee_game/src/gamecpp/global_objects.rs) by family. The seven blocks cover settings, world members, other records and network names. Preserve callback lock ordering and isolate two sessions in tests. Verify that releasing an old session cannot modify the new one.
3. Start with [editor effects](../../crates/ee_game/src/editor/editor_effects.rs) for numeric dispatch. The census finds 175 signatures under editor, 106 under menu and 91 under HUD. Inventory emitted operations and retire each entire producer-to-handler path. Verify editor replay and live input before deleting its numeric fallback.
4. For simulation, trace [unit operations](../../crates/ee_sim/src/units) first. The 74 unit, 31 scenario and 29 pathfinding matches include legitimate data fields. Separate persisted codes and protocol values from internal dispatch. Require an actual interface deletion and matching save bytes for each change.

## Validation on December 18

The final code at `510b066e1b` passed 9,208 tests with four ignored across ee_sim, ee_lua, ee_data, ee_render and ee_game. All four ee_sim documentation tests passed. Workspace checks covering tests and examples completed with warnings. Formatting, generated records, dependency checks, simulation globals and C interface classification passed. The unmodified per-crate census against `2682e029c3` flags only the new ee_lua crate. Against the intermediate extraction commit `31e029b64b` it flags the inline test helper described above (190 to 191).

The standalone server, scenario and physics runs each passed 4,096 ticks. The [release checks](screens.md#reproducing-the-checks) matched all 3,086 checksums for 45 game minutes and all 2,400 after reloading the minute-ten save. Editor output matched all 9,358 lines of the version 287 reference. The editor and tour matched the earlier Rust traces on 25,315 ordered lines and 54 distinct records respectively. The live tour passed input and view checks. Both LAN clients finished at tick 831. The renderer replay uses registered upgrades and commands with the original golden data.
