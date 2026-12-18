# Scenario editor migration

This covers the editor changes from the `fdd72fbdd4` baseline. Paths below are relative to `crates/ee_game/src`.

## Measurement

The 107 Rust files originally under `screens/` whose relative paths start with `editor_`, `scenario_editor` or `es_direct` moved to `editor/`. The following snapshot applies the six `tools/port/unsafe_census.py` C-style Rust patterns and its test-file exclusions to just those files. It excludes the separate changes in the iced views, UI registry, command queue and replay driver.

| Source pattern | Before | After |
|---|---:|---:|
| Integer dispatch signatures | 219 | 208 |
| Signatures with at least three integer parameters | 92 | 89 |
| C primitive type occurrences | 81 | 78 |
| Functions with an `ee_` prefix | 40 | 36 |
| Pointer casts | 16 | 15 |
| Raw pointer signatures | 11 | 10 |

These counts overlap and include changes to imports and other adapters made during the same migration. Moving a file alone leaves its counts unchanged.

## Editor commands

The editor code now lives in `editor/`. The main editor, trigger panel and secondary panels in `iced_ui/` share `scenario_editor::ToolbarCommand`. Selecting a tab, toggling the panels and using Quick Load or Quick Save go through `iced_ui/bridge/editor.rs` with typed commands. This removes the round trip through synthesized button and checkbox IDs. A tab index refers to `EDITOR_TABS`, where out-of-range indices are ignored.

Keyboard shortcuts and the replay driver also send `editor_events::QuickFile`. The editor retains its quick-file action. Load suspends the form and posts the existing file action to the loader. Save creates a save action, posts it to the game command queue and releases the sender’s reference. Neither operation requires an intermediate editor event.

The live editor and scripted driver share `editor_form::FormCommand` for exit, group storage and resumption, load posting, selection and viewport changes. The dispatcher takes the active editor reference for the duration of the call. The command carries only the relevant inputs. The old `sefm_call` accepted an arbitrary operation number, an integer, an untyped handle and an optional rectangle.

## Asynchronous events

`editor_events::EditorEvent` implements the UI event queue interface directly. The two variants are viewport changes and the Ctrl+S trigger report. Each viewport event contains the finished rectangle and hidden flag before it enters the queue. The queue retains its own reference. This removes the mutable event payload, its mutex, the scenario wrapper and the `see` and `seex` statement dispatchers.

The viewport model records the requested state immediately and applies changes on delivery. Two rapid clicks can queue both states before either takes effect. Hiding the panels expands the viewport to height 606 and showing them restores height 447 after entering the trigger tab. Before the first visit, the replay can request a zero rectangle. Delivery with no current editor has no effect.

## Verification

Run `cargo check -p ee_game --lib --tests` and `cargo test -p ee_game --lib editor`. The tests exercise tab selection, typed quick commands, panel toggling, queue ownership, trigger-save identity, viewport coordinates, selection and preservation of the load event handle. The retired test-only event interpreter also simulated map and terrain controls. Those controls use the editor map and terrain model tests now. The editor replay uses the same commands as the live editor for its selection, group, view, quick-save and trigger-report steps.

## Map, terrain and elevation

The follow-up against `1f1647c564` replaced the `semp` and `sempx` operation tables with a typed map request. The picker collects terrain IDs and localized names together in database order, skipping absent, hidden and negative-ID rows. The map model releases its lock before calling the host. Blank creation captures elevation and runs before drawing the next seed. Random creation publishes the drawn seed before the world action. Seeded creation passes the entered value before running the same action.

The paint tools share a canvas host. Each mouse update reads the pointer and viewport, checks the inclusive edges, and projects either an integer tile corner or a continuous terrain point. Centering applies to the terrain brush and is disabled for bulldozing. Projection results live in the current call. This removes the global `SEELX_PICK` mutex and the `seel` and `seelx` statement tables. The form publishes visibility and highlight geometry in one model edit after projection. The terrain loader converts `TerrainChange` to its existing message numbers only when posting to the load thread.

Across the 13 changed map, elevation, terrain, group and statement-host files, the six source indicators fell from 63 to 32, including a reduction from 34 to 18 integer dispatch signatures. Tests cover projection bounds and direction, terrain resource order, invalid picker entries, callback reentry and seed sequencing. The scripted terrain digest still reads a numbered compatibility interface.

## Remaining work

The general scenario event codes, brush and map control IDs, trigger statement hosts and game action handles remain. The editor still shares the game event registry with keyboard bindings. Selection and load commands still carry numeric handles at those boundaries. Future conversions can target one live action family at a time while exercising the scripted editor and checking the resulting model and world state.

## Thread ownership during replay

The release script exposed six problems with lock scopes and world access.

- The first tab request waited on the UI queue while holding the world writer. Both the simulation driver and fixture now parse without a world. Only the UI execution closure receives the mutable world.
- During startup, changing the default scenario used to drop the gate with a store edit in progress. Another thread could then hold the gate waiting for that store. The preload worker now sets the default scenario after the edit and its gate have both ended.
- On map replacement, the paused renderer received a pair of scene messages that needed to take the writer. A new UI pause could wait for the renderer from inside the next edit. The editor now releases and initializes the scene using its current world while drawing is paused. It then requests resume. The later [LAN loading fix](screens.md#lan-loading-and-the-graphics-queue) applies the same ownership rule to ordinary game startup.
- The editor media worker needs a read scope covering both the placement class and player lookup, and a write scope around technology reload. The worker retains these guards across the corresponding group of statements. Starting a separate edit to process the lock operation itself used to release a writer with a reader still active.
- At step 550, the unit tab reporter tried to borrow the world again while measuring ghost count. It now reads the preview count directly from the world passed into the UI command.
- The first form-state read at step 1451 drained the loader twice. A queue barrier requires a worker that can acquire the world. The driver now waits once before queuing the UI read. A short regression script can be made by concatenating lines 1–6 and 1451–1557 of the original script.

The original script starts with tab selection and a blank map, then reaches placement previews during the wall and gate sequence. Checking a complete replay exercises these paths in addition to the controller unit tests.

### Save format and the checked-in reference

The [reference digest](../../tools/sim_editor/expected.txt) includes save headers in the chunk hashes. To reproduce the first mismatch, pack the five little-endian 32-bit words `[0, minor, 2, 4, 0]` of the 20-byte seed chunk. Start with 1469598103934665603. For each byte, XOR it into the accumulator, multiply by 1099511628211 and wrap to 64 bits. Minor version 285 gives `f6e89fd7e7a0e2cf` in the reference. Minor version 287 gives `8c082d7dfec37e81` on both the earlier Rust build and the current save format. See [chunk serialization](../../crates/ee_base/src/fs/chunk.rs) and [digest generation](../../crates/ee_game/src/sim_driver/sed_digest.rs).

Keep the original digest for historical comparisons. Use [the editor harness](../../tools/sim_editor.py) and its existing `digest_lines` normalization when reporting differences against that file. Compare the raw outputs directly for builds using the same save format on the same platform.
