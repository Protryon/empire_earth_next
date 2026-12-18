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
