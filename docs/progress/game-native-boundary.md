# Game safety and remaining pointers

For the follow-up on typed identities, dispatch, regions and layouts, see [Typed interfaces](typed-interfaces.md).

## What changed

The baseline is `2f6451b6e6`. The [previous ownership report](game-ownership.md) describes the earlier map, settings and session changes.

In `2e5f9c64ff`, [the simulation](../../crates/ee_sim/src/tech/calamity_record.rs) gives each pending, restored or active cast one shared record. The game registers it under a fresh key before the first synchronous presentation callback. Moving it from pending to active preserves the key. Dropping the order retires the key even on failed admission or an abandoned restore. A standalone simulation uses the allocation's identity locally and never converts that identity back to a reference.

The [game storage module](../../crates/ee_game/src/gamecpp/global_objects.rs) now requires a registered record on every path. It cannot construct a reference from a caller's integer. Invalid keys fail a lookup. Class, sound and capture callbacks still carry keys. The [file codec](../../crates/ee_game/src/gamecpp/calamity_io.rs) borrows a typed record. Loading a file can fill a local record directly. Saving an active record copies it under a read guard, then releases the guard before class lookups or file callbacks. The tests cover class lookup, old contagion saves, preserving checksums, key continuity through restore, and rejection after retirement.

In `d641a050eb`, [ee_game](../../crates/ee_game/Cargo.toml) denies unsafe Rust. The only lint exceptions are on the two test communication exports, menu height, game result and graphics loop. Rust classifies their linker symbol attributes as unsafe. These five items use conditional lint expectations and contain no unsafe blocks. The game therefore has a weaker lint than the unconditional forbid in ee_sim. Keep the census enabled alongside the lint.

## Native operations

[ee_game_platform](../../crates/ee_game_platform/src/lib.rs) has no simulation or game dependency. There are 19 explicit unsafe blocks across targets. Seven handle native streams, descriptor redirection and immediate process exit. Four handle fault reporting and sanitizer detection. Six cover Windows COM, instance ownership, module access, the test bridge and frame timing. One handles the Windows splash and one applies startup locale settings. The two Windows system callbacks are separate unsafe function declarations. The locale operation runs once and still requires startup ordering. POSIX crash symbolication remains best effort. The direct frame sleep must inline into the loop identified by the timing harness.

The game plus platform count went from 21 blocks to 19. The two live calamity dereferences were eliminated. Native block counts stayed level because the separate Windows operations have smaller unsafe scopes. The new platform crate is visible in the workspace census. A comparison with the pre-split revision flags a new crate starting from zero.

Menu and lobby random draws now use [Rust streams](../../crates/ee_game/src/native_runtime.rs) initialized independently of other libraries. The GNU sequence test folds 4,096 native draws for each of five seeds, including zero and high unsigned values. This stream is separate from simulation random state.

The driver passes data and config overrides to the path readers and AI switches into AI initialization. It no longer mutates those process environment variables. They no longer propagate to child processes. On Unix outside macOS, the headless command-line launcher sets the default Mesa worker limit by executing the same image once with `LP_NUM_THREADS=1` when unset. An explicit value bypasses that step. The library entry points do not restart their caller.

## Why pointers remain

Rust permits a raw pointer as an opaque value. Constructing an arbitrary reference through it requires unsafe code. Several older interfaces still pass pointer-shaped identities, return null on misses or use output parameters. Some also use integers for entirely unrelated object families. Safe lookup rules address memory access. They do not prevent passing the wrong kind of key or reusing a stale address when an allocator recycles it.

The [source census](../../tools/port/unsafe_census.py) compares these patterns across the split. Inline test helpers count when they live in a production file. The totals overlap.

| Metric | Game before | Game after | New platform | Combined after |
| --- | ---: | ---: | ---: | ---: |
| Unsafe blocks | 21 | 0 | 19 | 19 |
| Explicit raw pointer parameters, counted by function | 40 | 33 | 2 | 35 |
| Pointer casts written with `as` | 44 | 31 | 7 | 38 |
| C types | 281 | 251 | 9 | 260 |
| Untyped functions | 319 | 318 | 1 | 319 |
| Integer dispatch | 575 | 573 | 3 | 576 |
| C-style function names | 159 | 159 | 0 | 159 |
| Six C-style patterns | 1,418 | 1,365 | 22 | 1,387 |

The game census finds 33 signatures with explicit raw pointer parameters. The largest groups are UI runtime (11), game adapters (9) and editor (3). The others are preloading (2), AI (2), menus (2), HUD (2), tech tree (1) and RTS (1). The simulation has 15 including inline tests. The signature metric misses pointer returns, aliases and numeric keys. For example, `ui_runtime/world_stack.rs` defines `Handle` as a void pointer and `gamecpp/mod.rs` defines `P` as a machine-sized integer.

Recommended next deletions, in order of dependency:

1. Return a typed pick result from [ground picking](../../crates/ee_game/src/gamecpp/utilities.rs). Carry hit status separately from the fallback tile. [Screen input](../../crates/ee_game/src/ui_runtime/uit_pick.rs) currently converts the tile pointer back into an integer to get its height. Test a miss, a valid tile and a replacement map.
2. Pass the existing [CpHandle](../../crates/ee_sim/src/ai/mod.rs) through [AI selection](../../crates/ee_game/src/ai_host.rs) from the player lookup. Remove the intermediate void pointer and check both staged and live players.
3. Replace form pointer aliases and null sentinels with typed form IDs or owned form references. Test replacement, teardown and the editor and UI traces. Track numeric dispatch separately. Replacing a void pointer with an untyped integer would leave the identity problem in place.

## Validation on December 19

The test run for ee_base, ee_game_platform, ee_game, ee_net, ee_lua, ee_sim, ee_data and ee_render passed 9,831 tests with seven ignored. The 207 focused calamity tests passed. The Windows GNU target with the test profile compiled under Cargo check, including the native crate. This is a cross-check on Linux. Windows execution, the timing shim, Apple and musl were not exercised.

Formatting, the simulation globals checks, classification of C callbacks, the source census self-test and generated record checks passed. Running `python3 -I tools/port/unsafe_census.py --ratchet 2f6451b6e6` flags only the new ee_game_platform entries shown above. The original ratchet and its source filters are unchanged.

The Linux release executable carried revision `d641a050eb`. Editor playback matched all 9,358 reference output lines and 25,315 ordered view trace lines.

The 45-minute simulation matched all 3,086 reference checksums byte for byte. The minute-ten reload matched all 2,400 remaining ticks. The live UI tour passed input and view checks and matched all 54 distinct trace records. Both same-build LAN clients completed staging, chat, launch and play at tick 801. Workspace checks for tests and examples passed with warnings.
