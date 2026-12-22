# HUD selection, cargo and unit portraits

The iced HUD owns layout, hit testing and display. The game owns selection, cargo, audio feedback and orders. The live icon bar now calls named methods for these operations instead of dispatching an integer opcode, two integers and a mutable float array through several fallback handlers.

## From a click to a command

1. [The iced bridge](../../crates/ee_game/src/iced_ui/bridge/hud.rs) passes the resolved slot, button and modifiers to [IconSelection](../../crates/ee_game/src/hud/icon_bar.rs). A slot outside the current count or the 35 visible icons is ignored.
2. [The live adapter](../../crates/ee_game/src/hud/icon_bar_ffi.rs) borrows the supplied world. [HUD views](../../crates/ee_game/src/hud/hud_views.rs) resolve selected units and cargo. The refresh reads each unit's button and health together. Only the atlas index, health and display state reach iced.
3. [Class and goal queries](../../crates/ee_game/src/hud/icon_bar_ops.rs) determine transport unloading and aircraft availability. Typed class fields replace the packed family and flag word.
4. Single-unit selection, removal, unloading and scrambling use an exhaustive order enum. Each order carries saved unit IDs. Scrambling carries signed tile coordinates. [The message builder](../../crates/ee_game/src/hud/hud_sends.rs) performs the wire conversions, including the historical signed 32-bit conversion for IDs.

Ctrl-click still scans the complete selection. Shift-click accumulates IDs until Shift is released. A left click plays its sound before sending the order. A right click sends first. The replay checks that ordering.

## Selected unit portrait

The [portrait controller](../../crates/ee_game/src/hud/portrait.rs) now requests production, technology nodes, progress and improvement costs through named methods. Its [live adapter](../../crates/ee_game/src/hud/portrait_ffi.rs) holds the borrowed simulation world for one refresh or mouse event. The state stores a level and two visibility flags directly. Technology nodes and build scales can be absent. A missing research node leaves the improvement timer independent.

The controller distinguishes training from improvement bars and research from improvement cancellations. The latter two decisions become a `Cancellation` and a `SavedUnitId` before the network record is built. The research record includes two extra flags. The improvement record contains only the unit ID and the attribute. Both preserve the full unsigned unit ID. The host sends the message before playing the sound.

The [portrait replay adapter](../../crates/ee_game/src/hud/portrait/replay.rs) owns the former numeric opcodes, packed flags and drawing hooks. Its unchanged [trace](../../crates/ee_game/src/hud/golden_portrait.txt) covers 1,200 cases and 3,313 calls. The isolated controller tests cover the full trace, the split between the two bars and the missing-node case. The message tests cover both cancellation shapes, including a high-bit ID.

## Verification

The [historical trace](../../crates/ee_game/src/hud/golden_icon_bar.txt) is unchanged. It covers 400 cases and 3,357 recorded calls. [The replay adapter](../../crates/ee_game/src/hud/icon_bar/replay.rs) is compiled only for tests and translates typed methods to the historical record format. It also keeps the retired toolkit's mouse capture and drawing checks out of the live adapter.

Run the game tests from the repository root with the following filters.

```sh
cargo test -p ee_game --lib hud::icon_bar
cargo test -p ee_game --lib hud::portrait
cargo test -p ee_game --lib hud::hud_views
cargo test -p ee_game --lib hud::hud_sends
```

The view fixture checks cargo, coordinates, health, identity and missing selection. The message tests check all four order kinds, including negative tile coordinates and a high-bit unit ID.

## Remaining work

The local `IconUnit` wraps an existing transient numeric handle. Class and goal reads still call the shared game host. Bulk selection still uses the existing ID-list recorder. Replace these boundaries with simulation-owned queries and a typed batch command when their remaining callers migrate. The portrait still uses transient unit and node handles inside its live adapter. The command panel and status controls have separate dispatch paths and are outside this change.

## Selected-unit goal markers and effect visibility

Selection orders are also drawn in the world as lines, flags and waypoint icons. [The renderer](../../crates/ee_render/src/gfx/goal_markers.rs) now requests a `MarkerSelection` from the game's [goal queries](../../crates/ee_game/src/gamecpp/effect_host.rs). The projection holds the player index, an optional group ID and display facts. Subsequent queries require a group ID and borrow the current tick's world directly. Each query resolves the unit at the requested selection index afresh because creating a marker can change the group.

[The effect renderer](../../crates/ee_render/src/gfx/effect_obj.rs) distinguishes an off-map position (`None`) from a hidden tile (`Some(false)`). The free camera can bypass the visibility check for a hidden tile but cannot draw outside the map. The renderer requests a unit or complex-unit silhouette explicitly. Terrain queries resolve borrowed tile views. The damage controller reads the length of the borrowed tag list directly.

[World registration](../../crates/ee_game/src/gamecpp/fx_world.rs) still installs the renderer's shared 2D and 3D services. Their implementations are private to the effect host. Rain and thunder now share playback logic. Missing sound media preserves the current slot, while failed playback clears it. Handles for media, units and retained sound nodes still exist at these service boundaries.

Run these checks to exercise marker reordering, map visibility, goal geometry, effect creation and teardown.

```sh
cargo test -p ee_game --lib gamecpp::effect_host
cargo test -p ee_render --lib gfx::goal_markers
cargo test -p ee_render --lib gfx::effect_obj
cargo test -p ee_render --lib gfx::manager_obj
```

## Cursor identity across callbacks

[Cursor selection](../../crates/ee_game/src/hud/hud_views.rs) captures the player slot, selected group ID and first unit ID before the pick can re-enter the HUD. The picker records the target's unit ID. [Cursor reads](../../crates/ee_game/src/hud/hud_direct.rs) resolve these IDs against the supplied world. Releasing a retired target now skips the dereference even if a new unit occupies its former address. Legacy combat and model queries still take transient handles.

Main game events use the same registry key as the main form fields. The toolkit still accepts a form pointer at its boundary. The cursor tests cover empty selection and the picked target, and the HUD view fixture checks selection against a registered group and live unit.

```sh
cargo test -p ee_game --lib hud::hud_direct
cargo test -p ee_game --lib hud::hud_views
cargo test -p ee_game --lib input::cursor
```

## Improvement purchases, refunds and hover help

The [improvement controller](../../crates/ee_game/src/hud/upgrade.rs) calls typed selection, economy, feedback and text methods. A purchase and a refund are distinct variants of `Change`. The [live host](../../crates/ee_game/src/hud/upgrade_ffi.rs) borrows the world for one action, uses the shared selection queries and builds help directly. The refusal timer still uses wrapping subtraction and a strict greater-than comparison. The step and cost factor stay floating point throughout.

All 44 operation codes and five field codes are confined to the [recorded trace test](../../crates/ee_game/src/hud/upgrade/golden.rs). It replays 4,063 calls across 1,200 scenarios, including the old toolkit and editor behavior. The redundant fake dispatch tables were removed. The live host still uses transient unit handles and the shared technology lookup. Iced handles hit testing and refreshes the tooltip from the next snapshot.

Run `cargo test -p ee_game --lib hud::upgrade` for replay, click behavior, refusal timing and missing technology coverage.

## Statistics and main panel state

[Statistics](../../crates/ee_game/src/hud/statistics.rs) now has separate selection and refresh functions. Selection writes the victory conditions and then refreshes conversions. Refresh skips an absent player and avoids rewriting an unchanged label. The other four secondary panels have no callbacks here. The fixed-width labels preserve the original byte encoding, padding, truncation and signed number precision. The general format parser moved to [scenario text](../../crates/ee_game/src/gamecpp/scenario_text.rs), where the scenario and editor string paths still need it.

The [main panel](../../crates/ee_game/src/hud/main_group.rs) now reads and writes its eight state fields through typed methods. Each access resolves the registered group key again and releases the lock before a callback. The simulation can still signal a panel reset through its weak registration. Numeric field codes only occur in the archived replay adapter. Other main panel operations still use numeric dispatch for selection queries, commands, hotkeys, queues and status controls.

The main panel replay contains 2,687 calls across 1,200 scenarios. These checks also cover the statistics panel routing and scenario text formatting.

```sh
cargo test -p ee_game --lib hud::main_group
cargo test -p ee_game --lib hud::main_form_calls
cargo test -p ee_game --lib hud::statistics
cargo test -p ee_game --lib gamecpp::scenario_text
```

## Main game event actions

The [event controller](../../crates/ee_game/src/hud/main_game.rs) now requests 18 actions through named methods. The [live adapter](../../crates/ee_game/src/hud/main_game_ffi.rs) calls the shared helpers directly. It passes the original form key, including zero, for ghost cleanup, UI mode changes, entity group changes and the return to the editor. Media dumps, returning to the editor and the two camera actions resolve the active session owner at the call site. Actions reuse the event's world borrow.

Behavior and formation changes read all nine selected commands before sending the action. Each read starts SGVW tracing before lookup and preserves the historical record, for example `C 566 2 0 0 0 -> 30`. A formation change sends the new formation, closes its menu, then hands the formation to the selected group. The first matching command button takes the new face.

The [replay adapter](../../crates/ee_game/src/hud/main_game/replay.rs) keeps the historical operation numbers for recorded tests. Toolkit controls, game views and HUD messages still use their existing routes. The main event replay covers 2,000 cases. The camera replay covers formation selection. A focused test checks all nine reads, duplicate command slots and the SGVW record format.

```sh
cargo test -p ee_game --lib hud::main_game
cargo test -p ee_game --lib input::camera
```
