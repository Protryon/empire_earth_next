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
