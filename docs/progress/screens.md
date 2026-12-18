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

## Measurements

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

## Remaining work

1. Replace the integer calls shared by the editor, menu and HUD with domain operations. The editor still has 208 integer dispatch signatures, the menu 145, the HUD 104 and the shared UI adapters 87. Keep the reference traces at the test boundary.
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

## Runtime verification

The workspace check covered tests and examples. The simulation suite passed 5,801 tests with one ignored. Game and renderer suites passed 3,217 with three ignored. Formatting and the unsafe census ratchet passed. Compiler warnings remain.

- The 45-minute simulation with seed 2 produced 3,086 trace records, byte-identical to the run on `fdd72fbdd4`. Reloading the ten-minute save matched all 2,400 remaining records starting at offset 686.
- Two LAN clients connected, exchanged staging chat and started the game. Both reached tick 801. This was a short two-client run.
- The [editor replay notes](screens-editor.md#thread-ownership-during-replay) explain six fixes found by exercising the full game. The reference for same-format comparisons is `24e0368695`, before the world access rewrite. Use seed 2, `--cheats all`, `--editor-script tools/sim_editor/script.txt` and a separate `--editor-out` path per build. Compare the two output files with `cmp`.
- The isolated form replay completed, then the full release replay finished at step 1557. All 9,358 output lines matched the same-format build byte for byte. The older checked-in reference still differs on 154 chunk hashes after the harness's standard normalization. All chunk sizes, result codes and other lines match. The reference was left unchanged. See [the save header example](screens-editor.md#save-format-and-the-checked-in-reference).
