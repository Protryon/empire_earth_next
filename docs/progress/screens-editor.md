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

Across the 13 changed map, elevation, terrain, group and statement-host files, the six source indicators fell from 63 to 32, including a reduction from 34 to 18 integer dispatch signatures. Tests cover projection bounds and direction, terrain resource order, invalid picker entries, callback reentry and seed sequencing.

## Scripted editor and trigger dispatch

The pass against `91c1c9c002` removed all 28 `ee_screens_*` functions from `sim_driver/sed_host.rs`. This includes the unused civilization adapters. Script commands resolve an action handle to a shared Rust action before invoking placement, rotation or movement. Wall and gate tools use the live unit tab. The placement registry still checks the owning group before delivering callbacks.

The unit report takes a single snapshot of list and placement state. Only the report encodes placement flags as bits. The test `unit_summary_keeps_replay_flag_order_and_precision` checks their ordering, spacing and angle precision. Terrain reports iterate terrain and colour IDs in palette order. An absent tab retains the original empty report.

The trigger group, editor controls and script runner now share `TriggerCommand`. Tab IDs, list rows, visibility and mouse coordinates travel with their respective command variants. The effects and trigger statement hosts still send five numeric messages, decoded in `editor_calls.rs`. Detail pages retain their own operation codes. Selection reads return a pair and default to zero and false for a missing page.

## Shared UI operations in es_direct

Settings now read all listed video modes for the first matching device and screen under one display-list lock. A separate call retrieves the current video mode once. This replaces thirteen scalar host methods. Tests cover duplicate screen IDs, missing devices, mode order and the current mode.

The UI queue accepts a word directly for the three single-value messages. Pause commands resolve the supplied session handle through the registry. Campaign comparisons borrow the named storage, and sound selection keeps the typed handle until the scratch slot. Intro flags and lobby player information carry named fields. A formation command borrows the formation that the menu later transfers to the selected group. Trace tests check that the send precedes menu closure and handoff.

## Shared editor actions

The editor, script runner and command queue construct a `SewKind` directly. This retires the 15 action ID constants, the four integer argument slots and the fixture's `SeaNew` operation. Script syntax stays unchanged. The constructor retains a quick-save target before publishing the payload. Actions that post themselves begin only after their game action has been registered.

UI gestures and replay share the same methods on `SewActionRef`. Wall, gate and unit placement pass complete records. Move actions retain the preview session across pickup, release and queued execution. A reentrant request while the action is busy sees no payload. The move query and placement results then return false. Tests exercise ordering, references, map creation, terrain, wall and gate inputs, and an unchanged area corner that must avoid a second post.

## Paint and selection

The paint host exposes typed methods for its 16 former operations. `SeaRect` names all four bounds. The elevation host returns the rectangle after raising the terrain. The caller uses that result for cliffs, minimap and effects. Only the last processed region reaches the effects system. Tests check terrain and elevation order, ambient draws, clipping, widened bounds and the path-point-first bulldozer order.

Replays and editor gestures both queue rectangles on `PaintRef`. Selection uses the message handle directly without a pointer conversion. Lower-level mesh and planting statements, selection operations and the temporary elevation bounds in the map host still use numbered calls.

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

## Campaign editor and scenario entry

The campaign editor posts its save continuation and launches the scenario editor through named methods on `CampaignEditorHost`. The adapter in `menu/campaign_editor_ffi.rs` creates the editor before starting it. The controller still defers the save so the event queue can process the request after the current input handler returns. Campaign model operations and text routing remain separate.

Campaign selection, briefing playback and game startup in `menu/scenario_screens.rs` use `ScenarioHost` methods. The iced intro snapshot reads map and sound availability through the same methods as the controller. The live adapter uses `IntroFlag` for individual flag changes. Saved games post their load and clear the loading flag. A fresh scenario starts only outside an existing game, with the campaign bit passed as a boolean.

The scenario and campaign editor golden drivers record the former game operation IDs through test-only host methods. The iced intro tests use the same replay methods for media availability. Control IDs, queued event IDs and the remaining game view queries still have live consumers.
