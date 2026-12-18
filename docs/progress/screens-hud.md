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
