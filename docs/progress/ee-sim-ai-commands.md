# Installed Lua command checklist

An installed match has a simulation roster and map but no published game
header. `BindingWorld::game()` still gates **10 normal commands** in
`crates/ee_sim/src/ai/units_bind.rs` after the patrol migration. Five
`command!` invocations cover eight commands, and two branches call
`input.game()` directly. Two special commands in `ai/units_more.rs` also
require the header. Count each command once, regardless of runtime use.

For each migration, keep the published path's refusal order and selection
restoration. Admit installed inputs through `command_seat` or
`begin_selection`. Read the roster, classes and terrain together and
release the borrow before dispatch. Verify the resulting world state in
`crates/ee_sim/tests/standalone_ai.rs`, including a refused order.

## Remaining normal commands

- [ ] `stop`, `explore` and `delete` share `plain`. Separate their
  prerequisites. Check stop against an existing goal queue, explore with
  a mobile group and path manager, and deletion with a contained unit
  and disband refund. Only deletion admits units inside a container.
- [ ] `stance` requires an installed behavior row. Check the existing
  behavior permission filter on a mixed selection.
- [ ] `garrison` and `load` use a published class lookup in `load_into`.
  Resolve capacity or transport type from the registered container,
  exclude it from the passengers, and verify the boarding goal.
- [ ] `unload` uses the published map through `xy_arg`. Validate the
  destination against installed terrain and exercise occupied cargo.
- [ ] `pack` uses the game branch of `switch`. The selection dispatcher
  already supports `PlacementMap::Active`. Check replacement class data,
  blocked footprints and retained references in both directions.
- [ ] `replant` reads class and game time from the publication. Validate
  granary placement and the farm technology before dispatch. Assert the
  new foundations and payment through `netmsg/replant.rs`.
- [ ] `cast` requires an installed technology and eligible caster. Check
  both known-unit and coordinate targets through `commands::cast_calamity`
  and assert the resulting goal or effect.

## Special commands

- [ ] `garrison_fill` requires the manifest's `fills_garrison` permission.
  Resolve capacity on the installed class and verify population accounting.
- [ ] `test_spawn` is a test-only cheat. Preserve the explicit opt-in and
  validate the destination seat, map and unit creation inputs.
