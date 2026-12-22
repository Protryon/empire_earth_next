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

## HUD updates and portrait help

The game host, graphics updates and queued icon-bar refresh now pass a `HudUpdate` value to the active form. Its variants describe the background, pause, chat, message and icon-bar operations with their own arguments. The main-form member replay uses the same variants and calls lifecycle methods directly. The recorded traces are unchanged. The lower-level form host still dispatches control operations by number.

The live shortcut owner now lives in `input::hud_shortcuts`. It keeps the form registry key and borrows the group list only during a lookup or edit. Dispatch can synchronously change the selection and replace the command group. Event handles and the form registry still use numeric keys.

Portrait help now resolves the unit class, technology or improvement name for each request and formats owned text. This removes the two shared portrait string slots and the fabricated static mutable string reference. A missing name can no longer reuse a previous portrait name.

Run `cargo test -p ee_game --lib hud::main_form`, `cargo test -p ee_game --lib ui_runtime::ui_message_calls`, and `cargo test -p ee_game --lib portrait_help_does_not_reuse_the_previous_name`. Include `cargo check -p ee_game --lib` to compile the live shortcut and form adapters.

## Form calls and scalar UI messages

HUD actions, mouse gestures and nested form calls share the registry key from the originating call. The owner is resolved through `world_form::get_by_key` and callbacks still run outside the form registry lock. An absent tile, media row or calamity class is represented by `None`. The remaining numeric handles refer to the existing registries and database rows. Media loads still check table membership before use.

The UI queue now accepts typed `OpenForm` and `SelectTab` signals. The message IDs and signed page encoding are covered by `scalar_ui_signals_preserve_message_ids_and_parameter_width`, including page -1. The cost formatter takes a borrowed wide string for both research and improvements and retains the 511-byte limit. These changes eliminate explicit raw pointer types from `ui14a_direct.rs`. The surrounding toolkit and database APIs still expose pointers at some boundaries.

## UI queue and conversion queries

The UI queue passes both parameters as machine words through dispatch. Opening the civilization builder, closing a form and loading a saved game use typed signals. Menu and editor civilization requests keep their separate source flag. The saved-game FIFO now belongs to the UI instance that received the request. It owns each copied file specification until dispatch, so shutting down releases abandoned requests and a replacement UI cannot take them. The loader receives its file handle only when the matching UI processes the message.

The cursor and mouse conversion checks now read the simulation's conversion result directly. Each applies the optional shield or range update only when present. This preserves the prior value when a query leaves that flag unchanged. Form teardown and shortcut copying use registry keys. No explicit raw pointer types remain in `ui15a_direct.rs`. Legacy numeric handles and the lobby options allocation still remain.

Focused tests include `pending_saved_games_belong_to_the_posting_ui`, `scalar_ui_signals_preserve_message_ids_and_parameter_width`, and the existing UI thread and simulation conversion replays.

## Typed UI notifications

`ui_runtime/ui_objects/signal.rs` owns the encoding of UI notifications from the game host, editor, HUD, network and menu adapters. Producers choose a `UiSignal` variant. The scheduler still carries the original message ID and two machine words, and the UI thread still interprets those IDs. Thread quit bypasses the ordinary ID queue. Menu quit uses the queued game message.

For payloads tied to a UI instance, `post_to` targets the retained owner. Dialog answers, capture requests, modal wakeups and editor quick loads first require an attached message thread. This prevents allocating or retaining a payload for a missing destination. The message thread accepts posts without a return code. Legacy host methods that return a status keep their zero success result.

The encoding test covers every variant, including signed values, booleans and the argument slot used for dialog answers. `queued_signals_stay_with_the_selected_ui_in_order` exercises two scheduler queues without changing the game's global UI. Run `cargo test -p ee_game --lib ui_runtime::ui_objects` and `cargo test -p ee_game --lib ui_runtime::ui_thread`.

## Physics ownership in the UI

The game and editor pass their world owner to worker initialization, stop requests, timer polling and pending tick operations. The HUD button clock and shift timestamps read the supplied simulation's shared clock. A HUD timer with a zero argument uses that same session's elapsed game time. Positive timer values are split directly.

A scenario dialog carries a weak reference to the worker that posted it. The receiving UI resolves its own queued message and hands the key and weak reference to the HUD timer together. Completion runs after releasing the mailbox. A retired worker can disappear while the message remains visible, and a late dismissal cannot reach its replacement. The UI queue and HUD timer tests cover message lifetime, replacement and worker release. The existing numeric stop and initialization messages remain at the worker queue boundary.

## Chat, loading screen and tribute controls

Chat sends pause, unpause and event requests directly through the game host. Its mouse check uses the originating event form, including zero. Posting retains the event until the UI queue has acquired its reference. The existing game view still answers player and session queries.

The loading controller uses named lobby lock, slot, label and progress bar methods. The guard covers the initial text reads and the entire slot traversal. Observers get a white progress bar, and their rows count when computing the local player's index. The diplomacy controller reads Shift before the clicked control and uses a step of 500 only for a positive key value. The old lock, mouse, unpause and Shift operation numbers remain in the test replay.

Run the chat, splash and diplomacy golden tests and the iced diplomacy tests. The extra loading screen test places an observer before a local human with empty slots between them, and checks the row, colour and lock boundaries.
