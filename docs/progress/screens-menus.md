# Front-end menu commands

The main menu, single player, game tools and campaign picker send typed commands from their iced buttons. The same controller handles opening the main menu, single player and the picker. The direct multiplayer startup path in `gamecpp/entry.rs` issues the same command as the Multiplayer button.

## Ownership

| Owner under `crates/ee_game/src` | Responsibility |
| --- | --- |
| `iced_ui/{main_menu,single_player,game_tools,campaign}.rs` | Button layout, help, local input and the command associated with each button |
| `iced_ui/actions/menus.rs` and `iced_ui/bridge/menus.rs` | Queue a `MenuAction::Command` and execute it on the UI thread with a borrowed world |
| `menu/menus.rs` | Interpret `MenuCommand`, select a `BuiltInCampaign`, validate player names, sequence game effects and cache campaign details |
| `menu/menus_ffi.rs` | Apply `MenuEffect` variants through named game calls, update `CampaignField` values and retrieve `MenuText` from the shared view |
| `ui_host/game_calls.rs` | Shared implementations for starting civilization creation and preparing random-map options |

A normal button press goes from `Message::Press(MenuCommand)` through the action queue to `menu::menus::execute`. Quit and leaving editor mode no longer have a generic operation handler in `ui_runtime/ui_objects_ffi.rs`. The UI thread still owns its native quit message.

The campaign picker preloads Roman, Pacific and Asian metadata. The tutorial loads when selected and unlocks all scenarios. The selected campaign determines both the cache slot and the unlock behavior. The campaign cache lock ends before any host operation. Random-map option acquisition still releases on validation failure and hands off to the slot writer on success.

## Compatibility and remaining work

The fixture, simulation driver and recorded events continue to use numeric IDs. `MenuCommand::event` serves control probes and `dispatch` decodes posted IDs before calling the same executor. Unsupported IDs return false without changing state. The shared game view keeps its existing text identifiers for trace comparison.

Navigation still uses form numbers, and some opening and closing hooks use the generic form adapter. Settings, load/save, modal dialogs and other controllers still have independent legacy event paths. These can be migrated separately while preserving queued navigation and the screen stack.

## Verification

Run `cargo test -p ee_game --lib menu::menus::` for command conversion, direct versus posted action sequences, invalid name cleanup, campaign behavior and both legacy replay suites. Run `cargo test -p ee_game --lib iced_ui::` for button messages, interaction tests and snapshots. Run `cargo check -p ee_game --bins` to compile the live host adapters that the test build replaces.

## Navigation after 1f1647c564

The main menu, HUD, editor, lobby, civilization choice, campaign editor, custom campaign, scenario, settings, diplomacy, in-game options, save/load and postgame controllers now request navigation directly. The live host methods call [the UI runtime](../../crates/ee_game/src/ui_runtime/ui_objects_ffi.rs). Form numbers still identify destinations. The four former switch, open, close and open-main-game operation numbers compile only in tests. Replay hosts can still observe the original sequences. External implementations of these Rust host traits must implement the new methods.

Switching replaces the current screen. Opening pushes a screen and returns the posting result where the in-game options menu consumes it. Model-backed requests enter the iced queue before the wakeup message. Opening the lobby still posts its dedicated reset and open event. World forms use the form registry. Closing remains asynchronous so pending modal work finishes in order. The main game form is opened by its registered handle.

## Round 1 — Custom campaign picker

The picker now routes iced Open, Accept and Cancel actions to `menu::custom_campaign::execute`. Selection uses the navigation model's existing change notification so clicking the same row twice loads it only once. Numeric identifiers remain for queued model notifications, probes and the legacy replay boundary.

The custom campaign host exposes named file, list, metadata and navigation methods. The live implementation reads the selected row in one model access and queues the initial selection only after releasing the model lock. It publishes a complete campaign record on success. A failed load clears the previous name, first scenario and description together before displaying the error. The tutorial and built-in campaigns remain excluded by the game's existing predicate.

The scenario picker still uses the shared list op constants. The custom picker no longer packs form, control and row IDs into a single integer. File queries and localization still use shared game services. The replay host retains historical trigger registration lines for its 2,000 cases. The live buttons have direct commands, and scenario open and close behavior already belongs to navigation. Run `cargo test -p ee_game --lib custom_campaign` for the controller, replay and iced cases.

## Round 2 — Chat and message history

`menu/chat.rs` now issues `ChatOp`, `ChatText` and `ChatOutput` requests. The live host handles radio checks, shortcuts, selection triggers, chat text and the log label through the iced model. The historical replay host still records focus and keyboard activity. Iced owns that focus in the live game. The shared form adapter no longer dispatches the chat-specific keyboard and history display codes.

The world, network and localized text queries still reach shared game services through the live adapter. Posted screen event IDs and recipient wire values are preserved. The new recipient test verifies all four values in network order. Run `cargo test -p ee_game --lib chat` for observer behavior, tab cycling, message formatting, the 2,000-case controller replay and the iced interaction tests.

## Round 3 — Debug sound panel

The ten sliders and close button now issue typed commands. A drag carries its own range, and the same slider identifies both the selected sound and its value label. The adapter calls the sound methods with a native float and closes the top panel directly. This removes both debug sound operations from the shared dispatcher. The game still keeps the selected sound in its existing scratch storage.

Queued events and the 2,000-case replay use the numeric decoder. A queued adjustment without a slider keeps its failure result and leaves the volume unchanged. The legacy label IDs now live only in the replay. The adapter emits the original SGVW lookup line for trace comparisons. Run `cargo test -p ee_game --lib debug_sound` to check the replay, all ten host sound lookups, missing selections and iced controls.

## Milestone 3 — Settings engine actions

The settings controller uses named methods for all 51 former numeric calls. The iced controls and text readers implement `SettingsHost`. The controller also requires `SettingsActions`, which covers preview, cancellation, display changes, sound tests and saving preferences. The live session calls 17 typed `ui_host::game_calls` helpers directly. Music volume and mouse sensitivity travel as floats. Resizing uses the current event's world. Random seeding and drawing remain separate operations.

The controller no longer packs argument words. The existing game-view adapter still converts mixer and conductor levels to and from bits for traced audio calls. Display and rasterizer notifications still use the UI signal handler. Text queries and queued control event IDs remain shared. The session retains the graphics and effects handles captured when the event began.

Only the test driver reconstructs the former settings engine calls for comparison with the historical trace. The replay covers 2,000 cases across all 19 event codes. Run `cargo test -p ee_game --lib settings` for controller replay, control tables, visibility, tab interaction and layout checks.
