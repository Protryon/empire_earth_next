# Gameplay input migration

The game owns keyboard and pointer behavior in [ee_game/src/input](../../crates/ee_game/src/input/mod.rs). Iced provides the visual controls. The HUD and editor still own their active bindings and pass the current world into input handling.

## Ownership and behavior

| Module | Responsibility |
| --- | --- |
| `input_direct` | Poll devices, route keyboard and mouse passes, and respect world visibility and screenshot handling. |
| `shortcut_table`, `hotkeyobj`, `hud_shortcuts` | Manage shortcut lifetimes, modifier matching and dispatch priority. Bindings may replace their group while processing a key. |
| `hot_keys` | Decode a binding once and decide which groups, units or aircraft to select. |
| `hot_keys_ffi` | Apply those decisions to the active game, including the camera, messages and HUD. |
| `mouse_modes` | Handle world clicks, targeting, placements and cinematic keys. |
| `camera`, `cursor`, `command_units` and their adapters | Interpret camera gestures, choose the pointer and apply orders to the active selection. |

The binding table retains its numeric event format. `Shortcut::decode` rejects unknown events so other handlers can process them. The host now receives named methods and typed `Selection` and `GroupAction` values. This removes the menu form and its integer operation dispatcher from hotkey handling. A HUD idle button passes the Shift value captured at click time directly to the selector. Camera centering resolves the original unit generation after the selection callback.

The record builder converts group numbers to one-byte values and preserves the full unsigned unit ID. Group creation also publishes the current selection's icon before the simulation processes the command. For pointer targeting, `AirportCommand` binds each queue order to its preview damage column. A timed rally skips picking a target entirely.

## Verification

All four input trace files were moved byte for byte. The hotkey replay covers 2,000 original cases. Additional checks cover invalid binding codes, idle selector equivalence, the aircraft alarm, group and unit wire values, and all eight airport order mappings.

Run `cargo test -p ee_game --lib input::` and `cargo test -p ee_game --lib shortcut_records_preserve_group_flags_and_unsigned_unit_ids`. Also run `cargo check -p ee_game --lib` because the live host is excluded from unit-test builds.

## Remaining work

World mouse modes still call the original form host for picks, cursor updates and placement operations. Shortcut registration still stores numeric event handles. A later change can move registration and pointer gestures onto typed owners while preserving dispatch order, selection callbacks, and the golden traces. The tribute dialog retains its separate Shift query.

## Camera input

Camera gestures now call typed `CameraHost` methods directly. The active camera supplies zoom and free-camera state. Wheel and keyboard zoom retain separate enable flags. Mouse queries resolve the requested axis directly, removing the shared cached axis and the clear, load and read sequence. The HUD and editor use `View` when resetting their independent grab states.

The menu dispatcher still passes original camera event IDs at the boundary. Six read codes remain test-only for replaying recorded game-view queries. The original camera golden file is unchanged. New tests cover negative normalized wheel motion, missing devices, separate key and wheel settings, clamping, and the zoom mode reset sequence. Run `cargo test -p ee_game --lib input::camera` and `cargo test -p ee_game --lib ui_host::game_view` alongside the live build check.
