# Random map setup after the screen split

The single-player Random Map screen now sends typed commands from iced to the lobby. The multiplayer staging screen retains its existing protocol. Both live in the game crate.

## Ownership

| Module | Responsibility |
| --- | --- |
| [iced_ui/random_map.rs](../../crates/ee_game/src/iced_ui/random_map.rs) | Layout, fonts, open dropdown, snapshot, widget messages and optimistic display updates |
| [lobby/setup.rs](../../crates/ee_game/src/lobby/setup.rs) | Commands, available choices, flags and bounded player seats |
| [lobby/setup_model.rs](../../crates/ee_game/src/lobby/setup_model.rs) | Current lines, selections and checked state in the UI mailbox |
| [lobby/options.rs](../../crates/ee_game/src/lobby/options.rs) | Rules for changing options, starting a game and displaying options |
| [lobby/lobby_form.rs](../../crates/ee_game/src/lobby/lobby_form.rs) | Apply commands to players, game settings and the server, preserving option lock and message order |
| [lobby/lobby_form_ffi.rs](../../crates/ee_game/src/lobby/lobby_form_ffi.rs) | Bind the command to the active model and game host and drain dependent changes |

## Command flow

1. A widget emits `Message::SelectCombo`, `ToggleCheck`, `CycleColor`, `StartGame` or `Cancel`. Opening a dropdown stays local to the view.
2. The view resolves a layout index to a named choice or flag. A seat must be one of the eight visible rows. The action queue carries a single `SetupAction::RandomMap(Command)` with no event or control numbers. Only Start, Cancel and color changes play the button click.
3. On the UI thread, `run_setup` calls `LobbyControls::accept` while holding the mailbox. It mirrors a selection or check without firing a trigger. A line that has disappeared since the snapshot is rejected. A valid selection of the same line still runs its handler.
4. After releasing the mailbox, `apply_setup` invokes the handler with the current world. For example, selecting a starting epoch goes through the lobby option rules, which can also advance the ending epoch. The host drains any dependent changes after the handler returns.

## Compatibility still in use

The controller selects read or write access through `OptionsLock`. Its acquisition and release run through the existing host guard. The model and the controller now use the same `Fire` enum for trigger bindings, including secondary clicks and double clicks.

The host still uses control indices to store selections and to answer fixture queries. Font lookups also use the UI database's indices. The compatibility event dispatcher remains for fixture and headless actions, programmatic changes, posted navigation and the load screens. Iced setup commands bypass it. Removing the remaining trigger table requires migrating those producers and preserving the order of any changes they generate.

## Verification

Run the two focused test groups from the repository root.

```sh
cargo test -p ee_game --lib iced_ui::random_map
cargo test -p ee_game --lib lobby::
```

- The iced tests cover message translation, seat bounds, click sounds, probe order, geometry and pixel snapshots.
- The model tests check rejection of stale lines and ensure the initiating command cannot enqueue a second copy of itself.
- `typed_setup_commands_match_legacy_lobby_effects` compares host output order, option values, seat changes, server state and difficulty for all 23 actions across the typed and compatibility paths. The original 1,917-case lobby recording remains a separate reference for the compatibility path.

On 2026-12-18 the focused run of `iced_ui::random_map::`, `lobby::lobby_form::`, `lobby::setup_model::` and `lobby::options::` passed all 41 tests on Linux. This includes the typed command comparison, the original recordings and pixel tests. The wider `lobby::` filter above also exercises multiplayer code.

## Typed lobby host

The second pass replaces the lobby's numeric call and text signatures with `LobbyCall`, `LobbyText` and `TextTarget`. These types carry the inputs for each operation. A type menu carries an optional line, a checkbox carries a Boolean and a trigger carries a `Fire` value. The live host translates model operations directly to `ControlOp`. Closing the form calls the UI runtime directly. Labels, list insertions and appends update the model without packing a control and a line together.

The shared menu host still consumes numeric codes for controls outside the model, navigation, view reads and text. The controller still uses numeric form IDs, option indices, rule table IDs and legacy posted events. The original four-word decoder now serves as a test reference. `typed_model_operations_match_the_original_host_words` compares every model operation with that reference and verifies that a server query stays outside the model.

### Direct lobby game calls

The live lobby adapter sends 19 game operations directly to the typed helpers in `ui_host/game_calls.rs`. These cover option locks and changes, rules, player information, file transfers, random number generation, server startup and exit. A helper returning zero still handles the operation. The adapter handles boot answers, visibility and model-backed controls locally. Only the remaining form requests reach `Form::op`. Lobby opening posts its event directly and releases the caller’s reference.

The original operation IDs and four-word game call encoder are compiled only for tests. Run `cargo test -p ee_game --lib lobby::lobby_calls::` to compare each direct operation with the recorded host path, including argument widths, return values and call order. The tests also check the lobby opening event and verify that the game helpers leave controls, view reads and boot answers alone.

## Lobby save checks and game loading

The start and load checks now read each options record into a 16-slot `Roster`. Human and computer slots own their names. The reader uses the options accessor for names so the lobby no longer computes offsets into player records. The comparison retains slot order, the scenario occupancy rules and the existing localized missing-player list.

Save validation returns a typed failure for file access, incompatible versions, invalid tags, missing or duplicate required chunks, and unreadable chunk data. The UI adapter selects the original localized message and fallback. The writer uses a single file handle for the header and chunks. Both call sites already wrote both parts to the same file.

Preload and multiplayer reload pass a `StagedGame` through restoration and startup. Startup obtains the destination from the supplied simulation world. The staging handle still identifies the process-wide game-state record. The legacy record storage, manager and chunk addresses, error string and shared missing-player list remain. The changes leave the save format and locking protocol intact.

Run `cargo test -p ee_game --lib gamecpp::persist_save::` for the focused checks. The tag test covers reordered chunks, extension tags, duplicates, missing entries and the priority of a zero tag over a duplicate.

## Save chunk registration and ownership

A single table in `gamecpp/persistent.rs` defines the eleven chunk tags accepted by startup. A registered constructor returns a `ChunkKind`. Only the load path allocates the new chunk, using the receiving session. Load and save have separate methods. Loads always receive a destination, while saves use the source recorded when the chunk was created.

Map, scenario, effects and weather chunks carry an `ObjectKind` and a required owner. A save borrows its live objects from construction. A load owns its staged objects until transfer into game state or cleanup on failure. Effect manager construction returns an owning box until the game record takes it. Object and chunk handles still use addresses internally. The first word of each allocation is still the file tag, and the existing file layout and world locking remain in use.

Run `cargo test -p ee_game --lib gamecpp::persistent::` for registry and ownership checks, load failure cleanup, seed bytes, file lifetime and concurrent chunk access. The registry test checks all eleven tag values and the borrowed flag on all four object kinds.

## Header ownership and player loading

Game saves, campaign media lookup, lobby previews, server file transfer and the simulation digest now borrow an owned `Header`. Its fields, media strings and tag list live in Rust storage protected by a mutex. The header owns a separate game options allocation so moving the header preserves the address used by the options APIs. The menu's recorded create and delete calls still need a numeric header handle. Only `ui_host/fs_direct.rs` creates and resolves those handles.

The player loader now sends the computer handle directly to the simulation's AI assignment function. Player and calamity chunks still use address handles, and multiplayer persistence still uses the physics service handle. Run `cargo test -p ee_game --lib gamecpp::persist_parts::` for the header move, isolation, concurrent access and text decoding checks as well as the player and calamity tests.

## World chunks and staged teams

Each world chunk now owns a `SavedWorld` containing its fields and a shared snapshot of team membership. Changes to the live roster use copy-on-write. Previously the game kept only eight snapshots in a global table keyed by chunk address. A ninth live chunk could evict another save's teams.

A successful load returns a `Launch` with the source and the loaded teams. Preload and multiplayer reload pass it through world teardown to startup. Startup installs the teams after installing players and rebuilds them when the list is empty. A failed load drops its own staged teams. Both the address table mutex and the separate global mutex for pending teams are gone. Other staged game records still use the existing game-state storage and locking. The world chunk keeps a local mutex and releases it before file I/O and callbacks.

Run the following focused tests for team encoding, partial reads, simultaneous snapshots and world load behavior.

```sh
cargo test -p ee_game --lib gamecpp::teams::
cargo test -p ee_game --lib gamecpp::persistent::
cargo test -p ee_game --lib gamecpp::persist_world::
```
