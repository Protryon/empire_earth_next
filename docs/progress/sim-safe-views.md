# Safe simulation views

This supersedes the address and lifetime rules in [the earlier world views plan](world-views.md). The implementation lives in [view.rs](../../crates/ee_sim/src/world/view.rs) and [header.rs](../../crates/ee_sim/src/world/view/header.rs). Neither file contains unsafe code.

## Choosing the read scope

| Need | Entry point | Lifetime |
| --- | --- | --- |
| Published settings, slot identities or timing | `WorldView::header_of(world)` or `WorldRead::view()` | Each header read copies a record. Slots and map handles are numeric identities. |
| A published player or map | `WorldView::from_world(world)` or `header.in_arena(world)` | The returned `ArenaView` borrows the supplied world and resolves the published handle against its storage. |
| A live unit under an existing borrow | `UnitView::from_world_key(world, key)` | The view borrows both its unit and its arena. Linked records use that owner. |
| A live unit when only a store token is held | `read.with_unit(key, callback)` | The store lends the arena during the callback. Return a value that can outlive that borrow. |

Keep a generational key across a mutation and resolve it again afterward. For example, the fixture order picker resolves the current player again after scanning the map. A unit key may have the same bits in two games. It only identifies a unit in its own arena.

Published slots can differ from installed slots during loading. Use `player_handle(index)` to compare published identities, `ArenaView::player(index)` to read that published player, and `world.player(id)` to read the installed seat. The same distinction applies to the published map and the active terrain.

## Storage and callbacks

`Record` holds an ordinary reference. Class, upgrade, player, unit and tile lookups validate handles against owned records. Command kinds come from the world's registered scripts. The collision and drop paths sample the velocity floor from the registered upgrade before borrowing the unit mutably. Search scoring copies the relevant region window before callbacks can change the map.

Connected publications hold a weak session reference and read individual headers through the game's existing record accessors. Standalone games own their header data and project scenario changes into that storage. The four records are sampled independently. Code needing a coherent set of arena reads should perform them under one world borrow. The game still has numeric handles and host record storage at its compatibility boundary.

## Verification

[View tests](../../crates/ee_sim/src/world/view_tests.rs) exercise independent arenas with matching keys, staged seats, removed units, saved-ID lookup and invalid handles. Header tests exercise session retirement and publication identity. Compile-fail examples in the view module guard against escaping a store borrow and following player links through a header alone.

Run `cargo test -p ee_sim --lib --tests --no-fail-fast` and `cargo test -p ee_sim --doc` for these checks. Game validation also exercises HUD reads, editor queries, scenario changes and fixture orders.
