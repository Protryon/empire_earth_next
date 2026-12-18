# Game controllers after the iced migration

December 18, 2026. The comparison revision is `fdd72fbdd4` on `rust`.

Iced owns rendering and widget events. Game controllers own the decisions that also apply to the simulation driver, editor, hotkeys and networking. The former `ee_game::screens` module has been removed. This changes public Rust import paths. [The module index](screens-modules.md) maps 274 old modules to their current source files, including private modules and replay support. There is no compatibility re-export.

## Where to make a change

| Responsibility | Current owner | What changed |
| --- | --- | --- |
| Widgets, local display state and the UI mailbox | [iced_ui](../../crates/ee_game/src/iced_ui/mod.rs) | Menu, lobby and editor buttons produce typed actions. |
| Navigation and session setup | [menu](screens-menus.md) | Four front-end menus share typed commands, effects and campaign selection. Numeric control probes remain available. |
| Random map settings, player rows and launch | [lobby](screens-lobby.md) | 23 setup actions have a typed path with a differential test against the original events. |
| Mouse, keyboard, gestures and camera | [input](screens-input.md) | Gameplay shortcuts and airport targeting invoke typed behavior. |
| Queued gameplay actions and undo history | [commands](screens-commands.md) | 27 action kinds are explicit. A scoped guard releases batch locks on unwind. |
| Unit presentation and panel behavior | [hud](screens-hud.md) | The icon bar reads units and issues orders directly. Its old operation codes survive in the trace reader. |
| Editor tabs, tools, viewport events and triggers | [editor](screens-editor.md) | Typed commands carry their payload through the UI queue. |
| Civilization builder, selection and files | [civilization](../../crates/ee_game/src/civilization.rs) | Builder controllers moved alongside the civilization model. |
| Window messages, device updates and world form lifecycle | [ui_runtime](../../crates/ee_game/src/ui_runtime/mod.rs) | The navigation stack retains the actual form owners. |
| Shared compatibility calls and replay support | [ui_host](../../crates/ee_game/src/ui_host/mod.rs) | Remaining game service adapters are grouped here. Many still use integer operations. |
| Simulation data and scenario headers | [ee_sim and the game session](screens-sim.md) | Unit refresh checks arena generations. World owns the region influence table. Connected scenario edits use the game's record locks. |

The directory split relocates behavior. The measurable reductions below come from replacing dispatch, raw storage and conversions. In particular, a file ending in `_ffi.rs` can be a Rust adapter with no C ABI.

## Ownership and synchronization

- [World navigation](../../crates/ee_game/src/ui_runtime/world_stack.rs) holds `Arc<WorldForm>` in the stacked and visible lists. Equality compares allocation identity. One snapshot keeps the owners alive, even when a callback unregisters a later form. A dispatch checks the current registration before running. A replacement at the same address cannot inherit an old callback. The stack mutex is released before invoking game code.
- The input pass checks the active form again between keyboard and mouse events. Drawing takes the visible list under the frame guard. The remaining pointer-based UI bridges and the form registry still use addresses at their boundaries.
- [Scripted editor commands](../../crates/ee_game/src/sim_driver/sed_steps.rs) parse words without borrowing a world. The simulation driver and the live fixture enqueue a request and wait outside the world gate. The UI thread supplies the session and mutable world when executing the command. Previously, the waiting driver held the writer, preventing the UI from processing the very first `tab 0` command.
- The game still uses a process-wide frame lock and world gate. Neither this migration nor the zero global-access census implies independent windows or isolated application runtimes.

## Measurements at 1f1647c564

These are source matches from `tools/port/unsafe_census.py`. It excludes separate test files but counts inline tests, comments and some strings. The six C-style measures overlap. A plain integer parameter can be appropriate, and a compatibility helper can hide many callers.

| Indicator | ee_game before | ee_game after | ee_sim before | ee_sim after |
| --- | ---: | ---: | ---: | ---: |
| Functions with at least three plain integer parameters | 444 | 433 | 621 | 621 |
| Integer dispatch signatures | 786 | 735 | 195 | 195 |
| Raw pointer parameters | 139 | 138 | 103 | 103 |
| Names starting with `ee_` | 409 | 386 | 154 | 154 |
| Raw pointer casts | 196 | 193 | 42 | 37 |
| C primitive type mentions | 559 | 556 | 396 | 396 |
| **Sum of indicators** | **2,533** | **2,441** | **1,511** | **1,506** |
| Unsafe blocks in the census | 39 | 39 | 16 | 13 |
| Unsafe blocks after also filtering inline tests | 39 | 39 | 14 | 11 |

Across the two crates the sum fell from 4,044 to 3,947. The production simulation has nine blocks in AI and two in legacy record access. The remaining two handle shared reads and custom standalone header writes. The game still has 39 blocks. Global World and shared session lookup counts remain zero under the repository scan.

## Removing legacy dispatch after 1f1647c564

The next pass changed [navigation](screens-menus.md#navigation-after-1f1647c564), [camera input](screens-input.md#camera-input), [camera and minimap commands](screens-commands.md), [lobby requests](screens-lobby.md), [portrait actions](screens-hud.md) and [editor map and terrain tools](screens-editor.md). It removed the shared mouse-axis cache and the global editor pick mutex. Numeric form IDs still identify destinations. Existing controller traits changed, so Rust callers implementing their own hosts need to migrate.

| Game source matches | At 1f1647c564 | After |
| --- | ---: | ---: |
| Functions with at least three plain integer parameters | 433 | 415 |
| Integer dispatch signatures | 735 | 698 |
| Raw pointer parameters | 138 | 135 |
| Names starting with `ee_` | 386 | 380 |
| Raw pointer casts | 193 | 193 |
| C primitive type mentions | 556 | 550 |
| **Sum** | **2,441** | **2,371** |

This pass removes 70 more matches. Game and simulation together have 3,877, down 167 from the original 4,044. Unsafe counts are unchanged from the first pass. Run `python3 -I tools/port/unsafe_census.py --ratchet 1f1647c564` to compare.

## Remaining work

1. Replace the integer calls shared by the editor, menu and HUD with domain operations. At the first checkpoint the editor had 208 integer dispatch signatures, the menu 145, the HUD 104 and the shared UI adapters 87. Keep the reference traces at the test boundary.
2. Remove the raw form and control handles at the game service boundary. Continue with the unchecked reference constructors in `gamecpp/records.rs` and the live header projections in `world/view.rs`. Their lifetime contracts still require manual review.
3. Migrate the remaining game service shims as their callers move to typed operations. Remove an adapter when its last production caller is gone and its replay exercises the replacement.
4. Move the remaining controller decisions that express simulation rules into the simulation crate. Retain host-specific audio, windowing and connection effects in the game.

## Reproducing the checks

Run from the repository root with the game data installed for the runtime tests.

```sh
cargo check --workspace --tests --examples
cargo test -p ee_sim --lib --tests --no-fail-fast
cargo test -p ee_game -p ee_render --lib --tests --no-fail-fast -- --test-threads=5
python3 -I tools/port/unsafe_census.py --ratchet fdd72fbdd4
cargo build --release -p ee_game --bins
```

The 65 text fixtures from the old directory were checked by Git blob ID. All originals are present byte for byte. The simulation, editor and LAN checks exercise the actual release executables. See [the simulation driver](../../tools/sim_oracle.py), [editor script](../../tools/sim_editor/script.txt) and [LAN harness](../../tools/harness/lan_game.py).

## Runtime verification at 1f1647c564

The workspace check covered tests and examples. The simulation suite passed 5,801 tests with one ignored. Game and renderer suites passed 3,217 with three ignored. Formatting and the unsafe census ratchet passed. Compiler warnings remain.

- The 45-minute simulation with seed 2 produced 3,086 trace records, byte-identical to the run on `fdd72fbdd4`. Reloading the ten-minute save matched all 2,400 remaining records starting at offset 686.
- Two LAN clients connected, exchanged staging chat and started the game. Both reached tick 801. This was a short two-client run.
- The [editor replay notes](screens-editor.md#thread-ownership-during-replay) explain six fixes found by exercising the full game. The reference for same-format comparisons is `24e0368695`, before the world access rewrite. Use seed 2, `--cheats all`, `--editor-script tools/sim_editor/script.txt` and a separate `--editor-out` path per build. Compare the two output files with `cmp`.
- The isolated form replay completed, then the full release replay finished at step 1557. All 9,358 output lines matched the same-format build byte for byte. The older checked-in reference still differs on 154 chunk hashes after the harness's standard normalization. All chunk sizes, result codes and other lines match. The reference was left unchanged. See [the save header example](screens-editor.md#save-format-and-the-checked-in-reference).

## LAN loading and the graphics queue

During repeated two-client launches a peer sometimes stopped updating on the splash screen after generating its map. Either the host or the joiner could be affected. A successful launch did not rule this out. A thread dump showed the network worker inside [load_main_screen](../../crates/ee_game/src/gamecpp/message.rs), holding the world writer while waiting for the graphics pause request. The [graphics worker](../../crates/ee_game/src/gamecpp/graphics.rs) was processing an earlier scene message and waiting for that writer. The UI and physics threads also waited for the writer.

[World startup](../../crates/ee_game/src/gamecpp/world.rs) now releases the previous scene and initializes the new one directly with the world it owns. The preload worker requests graphics resume only after that edit completes. The [clear-game path](../../crates/ee_game/src/gamecpp/startup.rs) also performs its release before waiting for the graphics queue. The graphics worker no longer accepts an initialization message. Graphics release messages still exist for callers outside the edit, including the [preloader](../../crates/ee_game/src/preload.rs) before it takes the writer to clear the world.

For regression testing, repeat two-client launches with both staging chat and gameplay enabled. Check that each side leaves the splash screen and advances its physics tick. The launch notification alone arrives too early to prove either of those conditions.

## Verification after the dispatch and loading changes

The game and renderer suites passed 3,221 tests with three ignored. The simulation crate was unchanged in this pass. The workspace check including tests and examples, formatting, unsafe ratchet and C interface classification passed. Compiler warnings remain.

Three concurrent two-client LAN runs passed after the scene fix. Both clients exchanged staging chat and advanced through 15 seconds of play in each run. Final host and joiner ticks were 802 and 808, 808 and 800, and 800 and 800. The third pair ran under a diagnostic launcher. These are short launch checks.

The 45-minute simulation again matched all 3,086 trace records. The ten-minute save matched all 2,400 subsequent records after reload. All 9,358 editor replay lines matched the same-format reference. No historical fixtures changed.

## Cleanup after 91c1c9c002

The [simulation unit host](screens-sim.md) now separates references for players, groups, patrols, calamities and loading goals. The [post-game archive](screens-commands.md) belongs to each world. [Save validation](screens-lobby.md) reports typed errors and compares rosters. [The editor replay](screens-editor.md) uses the controller's typed operations, [HUD updates](screens-input.md) no longer use the shared portrait string buffers, and [goal markers](screens-hud.md) read the world through typed queries.

### Terrain and picking

[Map operations](../../crates/ee_game/src/gamecpp/map_more.rs) call the terrain functions through a map host bound to that map's dimensions. The numeric capture kinds and six-element arrays are still written to the MAPC trace. They no longer select the edit to execute. The paint path retains its left, right, top, bottom order and converts it to the capture rectangle's left, right, bottom, top order.

Terrain brushes now implement [the simulation terrain interface](../../crates/ee_sim/src/terrain/raise.rs) directly. A brush reads or writes the terrain for one operation at a time. Settlement looks up the installed map through the world and copies the tile's occupant list before moving units. This keeps the terrain borrow out of nested water updates and settlement. Each brush stroke owns its two spread counters and publishes them after the operation.

Screen picks return both the tile handle and an optional intersection. A ray can hit the terrain outside the playable grid. The editor can retain those coordinates while [gameplay picking](../../crates/ee_game/src/gamecpp/utilities.rs) falls back to the closest tile. Callers no longer pass pointers to separate coordinate outputs. The old map edit dispatcher, screen-line output wrapper and intermediate `MapTiles` and `raise_terrain` APIs were removed. The game still uses address-based map handles and the legacy map registry.

### Source measurements

Run `python3 -I tools/port/unsafe_census.py --ratchet 91c1c9c002` to compare these overlapping source patterns. The renderer stayed at 100. The game and simulation total dropped from 3,877 to 3,453, a reduction of 424 in this pass and 591 from the original 4,044. The repository's unsafe block counts remained at 39 for the game and 13 for the simulation, including inline tests.

| Source matches | Game before | Game after | Simulation before | Simulation after |
| --- | ---: | ---: | ---: | ---: |
| Functions with at least three plain integer parameters | 415 | 398 | 621 | 601 |
| Integer dispatch signatures | 698 | 693 | 195 | 191 |
| Raw pointer parameters | 135 | 100 | 103 | 98 |
| Names starting with `ee_` | 380 | 250 | 154 | 154 |
| Raw pointer casts | 193 | 147 | 37 | 14 |
| C primitive type mentions | 550 | 452 | 396 | 355 |
| **Sum** | **2,371** | **2,040** | **1,506** | **1,413** |

These changes affect Rust APIs. The save format, trace files and Lua C ABI remain unchanged. The largest remaining areas include the UI host's integer dispatch, raw game record access, process-wide staging state and the simulation's group keys.

### Verification of the cleanup

The simulation suite passed 5,802 tests with one ignored. The game and renderer passed 3,224 with three ignored, including the post-game recording after correcting the test decoder's field offsets. No golden files changed. Workspace checks with tests and examples, formatting, the unsafe ratchet and C interface classification passed. Compiler warnings remain.

The release simulation matched 3,086 records over 45 game minutes. Reloading the ten-minute save matched all 2,400 remaining records. The editor matched all 9,358 lines of the same-format reference. The two-client LAN exercise passed with staging chat and 15 seconds of play, reaching ticks 790 and 798. The release run preceded the removal of unused civilization-builder probes, an unnecessary mutable binding and the test decoder fix. The final source passed the workspace checks and test rerun.

## Three follow-up rounds on December 18

These rounds start with the 3,453 matches measured above. The intermediate counts come from formatted working-tree snapshots. Run `python3 -I tools/port/unsafe_census.py --ratchet 91c1c9c002` to compare the combined work against the committed baseline.

| Snapshot | Game | Simulation | Combined | Removed in round |
| --- | ---: | ---: | ---: | ---: |
| Starting tree | 2,040 | 1,413 | 3,453 | |
| Round 1 | 1,792 | 1,389 | 3,181 | 272 |
| Round 2 | 1,569 | 1,355 | 2,924 | 257 |
| Round 3 | 1,517 | 1,350 | 2,867 | 57 |

The reduction across the three rounds is 586 matches (17.0%) and 1,010 since `91c1c9c002`. These patterns overlap. They measure source structure and give no estimate of how many runtime bugs remain. The renderer stayed at 100 matches. Unsafe blocks went from 39 to 38 in the game and stayed at 13 in the simulation.

| Source matches | Game before | Game after | Simulation before | Simulation after |
| --- | ---: | ---: | ---: | ---: |
| Functions with at least three plain integer parameters | 398 | 329 | 601 | 571 |
| Integer dispatch signatures | 693 | 593 | 191 | 191 |
| Raw pointer parameters | 100 | 53 | 98 | 97 |
| Names starting with `ee_` | 250 | 162 | 154 | 130 |
| Raw pointer casts | 147 | 84 | 14 | 12 |
| C primitive type mentions | 452 | 296 | 355 | 349 |

### World and startup

1. [World setup](../../crates/ee_game/src/gamecpp/world.rs) has separate operations for roster size and population limit. Callers pass the world once. The AI path derives its handle from that world. Slot transfers use owned name bytes so replacing a player cannot invalidate the saved name. The remove-player entry point remains available to the defeat harness.
2. [Startup](../../crates/ee_game/src/gamecpp/startup.rs) gets graphics, shared state and camera access from the session or world. The mode selector preserves enumeration order for ties and the first mode if it is below 60 Hz. A first mode of 60 Hz yields to a higher refresh rate, after which the lowest rate above 60 wins. The sound startup entry point remains a harness target.
3. [Game operations](../../crates/ee_game/src/gamecpp/gameops_direct.rs) no longer pad integer and float slices to eight elements. The simulation driver reads positions by value, sets projectile placement through a world borrow and passes the target unit or ground coordinates directly to the goal constructor. Sound calls take a fixed volume, pan and pitch triple. This removed the position output pointer and physical model offset calculation.

### Ownership and controller changes

- [Physics](screens-commands.md) shares the worker with the scheduler and shutdown callback. A queued save or load owns a message reference until processing finishes. Nested requests can enter the queue during a callback.
- [Persistence](screens-lobby.md) keeps settings and teams with the saved world. A successful load moves the teams into the launch. This removes two global mutexes and the eight-entry helper limit.
- [UI notifications](screens-input.md) belong to a particular UI. Typed signals still encode the original message IDs and machine words at the scheduler boundary.
- [HUD](screens-hud.md), [menus](screens-menus.md) and [editor](screens-editor.md) cover statistics, upgrades, chat, sound controls, placement and terrain painting. The [module index](screens-modules.md) points to the replacement controllers.
- [Simulation](screens-sim.md) covers unit queries, group actions and gate construction. Gate orders share one request type across editor, network and survey paths.

Remaining work includes integer dispatch in the UI host and simulation, address-based record access, and handles carried by queued signals. These rounds changed internal Rust APIs. They preserved the Lua C interface, save format and recorded fixture data.

### Validation of the three rounds

The simulation passed 5,803 tests with one ignored. The game and renderer passed 3,227 with three ignored. Two overlapping Cargo invocations replaced the first run's test executable while two child-process tests and one symbol lookup still needed it. All three passed in the final full run. Keep builds of the same test target separate until the tests finish. Workspace checks including tests and examples, formatting, the unsafe ratchet, C interface classification and whitespace checks passed. Compiler warnings remain.

The release run matched all 3,086 checksum records across 45 game minutes. Loading the ten-minute save matched all 2,400 remaining records. The editor replay matched all 9,358 lines from the version 287 comparison build. The [older fixture](screens-editor.md#thread-ownership-during-replay) still uses save version 285. The two-client LAN run passed staging chat both ways and 15 seconds of play at host tick 799 and joiner tick 798. The release run preceded removal of an unused UI pointer alias and an unused lobby helper. The final test run and workspace check include both deletions.

## Retiring shared interfaces

See the [ownership plan and results](ownership-plan.md#implementation-results) for the session worker, group identity, screen dispatch and remaining boundaries. The [operation inventory](screens-dispatch.md) maps the original calls to the controllers that emitted them.
