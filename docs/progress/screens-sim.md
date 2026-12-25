# Simulation ownership during the screen migration

Baseline `fdd72fbdd4`, December 18, 2026. This work covers simulation data used by players, editor actions and scenario scripts.

## Unit store

*December 22, 2026: the copies described below are gone. The store holds only which units are in the players' lists ([store.rs](../../crates/ee_sim/src/units/unit/store.rs)), and every reader takes a unit's state from the arena.*

[Unit snapshots](../../crates/ee_sim/src/units/saving/us_fill.rs) now record an optional arena `UnitId` alongside the existing object identity. [Store refresh](../../crates/ee_sim/src/units/unit/store.rs) resolves the ID in the supplied world's arena, checks that the object matches, then borrows the typed RTS, unit and complex fields appropriate for its kind. Detached records retain their supplied values. Location and map linkage still update separately. Class, goal and command lookups use the same world's tables.

This removes three stored subobject addresses and the volatile pointer dereference macro. A regression test removes a unit, reinserts the very same box under a fresh generation, and checks that the stale record cannot read its replacement. The public `EeUnitRecord` fields `rts_fields`, `unit_fields` and `complex_fields` were replaced by `source`. External Rust callers constructing records should migrate those fields.

## Region influence

The [live influence table](../../crates/ee_sim/src/cp/influence.rs) belongs to `World`. Game start and editor map changes create an empty table using the published player count and the installed map. Teardown clears it. A reserved word in the legacy header preserves offsets. The former host allocation, manual destruction, raw table header and deferred write through an integer address are gone.

Region changes read the final player, class and tile after any ambient deaths, then update the table under that same world borrow. Route planning, unit searches and AI read the typed table. Standalone maps retain their lazy placement cache, including the existing reset and reconstruction behavior.

## Scenario header

[Scenario code](../../crates/ee_sim/src/scenario/world_views.rs) sends typed, synchronous changes to the connected [game owner](../../crates/ee_game/src/sim_world.rs). The owner updates the cinematic flag, saved speed, speed or daylight under its existing record locks. Publication identity is checked against the connected clock. The next script instruction must see the new value immediately, so these writes do not join deferred presentation output. A connected host providing live scenario headers must implement `OutputSink::scenario_header`. Standalone hosts with an explicit legacy publication must keep the published header writable and unaliased during edits.

## Remaining boundary

Production unsafe blocks outside AI dropped from five to two. Both are in [world/view.rs](../../crates/ee_sim/src/world/view.rs). One reads records using an address. The other updates a caller-supplied standalone replay header with no game callback. The latter verifies session identity and store ownership before projecting only the scenario's fields. Several host records still arrive by address and require the host to keep them live and synchronized. Moving those records to typed owners or scoped read callbacks would remove that dependency. The generic `unit_arrays::mut_at` helper is gone. The AI interpreter still borrows its own boxed state through a typed raw pointer and relies on exclusive access until the next VM callback.

## Verification

Run from the repository root.

```sh
cargo test -p ee_sim --lib --tests --no-fail-fast
cargo test -p ee_game --lib scenario_header_changes_are_immediate_and_session_local
python3 -I tools/port/unsafe_census.py --ratchet fdd72fbdd4
```

The unit-store and influence tests cover generation reuse, current field reads, checksums, detached records, player movement, cache replacement and reset. The game test checks that the four header writes affect only their target session. For integrated validation, compare fixed-seed game traces across a save and reload and exercise live editor map replacement and cinematic transitions.

## Unit command host migration from `91c1c9c002`

[Unit orders](../../crates/ee_sim/src/units/goals/host/mod.rs), the [dry host](../../crates/ee_sim/src/units/captures/dry.rs), the mock host and their callers use distinct roles for command references. Handles still cross callback boundaries by value. Decisions resolve them against the host each time, so a command can replace a group or goal without retaining a Rust reference into the old one.

| Previous representation | Current representation |
|---|---|
| One untyped `HostRef(*mut c_void)` for five roles | `PlayerRef`, `GroupRef`, `PatrolRef`, `CalamityRef`, `LoadGoalRef` |
| Newly constructed goal stored as a pointer | A move-only `GoalHandle` holding a generational `GoalId` or a simulated index |
| Two independent integer coordinates | A signed `[i64; 2]` tile for formation spreading, placement and order warnings |
| Numeric event code in the command API | `OrderWarning::Garrison` or `OrderWarning::Unload` |

The live event boundary maps warning variants to the original message IDs. The dry host still emits the original two distinct trace formats. The order of goal allocation, cloning and release is observable in replay, so those operations stay explicit. Dry goals live in a local vector. Their first index is zero, while a simulated load reference is one-based so zero can still mean a missing carrier goal.

The role types prevent accidental substitution at call sites. The underlying player and calamity keys can still be legacy identifiers. The later group ownership pass below removed the pointer adapter and its callers together. This change does not alter the AI ABI or wire format.

The repository's six C-style indicators for `units/goals/host/mod.rs` fell from 50 to 6, and for `units/captures/dry.rs` from 25 to 4. These are overlapping source patterns, including in-file mocks. Neither module now has a raw pointer parameter, a pointer cast or C primitive type counted by the census. The checks above exercise the host, dry traces and command tests, including the new test for a real generation and a simulated goal with the same numeric index.

## Unit action dispatch and capture

The first follow-up pass retired all 17 public `ee_units_ucn_*` functions in [unit action dispatch](../../crates/ee_sim/src/units/classes/ucn_noted.rs). Simulation callers pass `UnitQueries` to keep the dispatch class paired with the unit. Both fields still use numeric handles because a callback can invalidate world records and the dispatch class can differ from the current class. Storage requests now go directly through `StorageRequest`. Combat already uses `AimAt`, so the two unused facing wrappers and their unused lookup were removed.

Boarding, rendezvous and unload queries return coordinates by value. They accept the original coordinates as input because an unsuccessful search can leave all or part of the caller's result unchanged. A failed unload plan discards provisional writes. The gate effect passes borrowed unit and class records to one request that queries pieces 0 and 4 in order. The UCBD capture discriminants, field order and placement of callbacks remain unchanged.

## Active group orders

The second pass replaced six active group entry points with [GroupAction](../../crates/ee_sim/src/units/groups/ag_host.rs). Scenario orders and the sweep now distinguish an ordinary tile spread from an unload spread by variant. Filtering attackers or mobile units remains silent. The planner passes paired tile coordinates and `QueueEntry` values through the live and mock hosts. Priest conversion uses the eligibility result directly. The planner never consumed the optional shield update.

[PlannerMarker](../../crates/ee_sim/src/units/groups/ag/mod.rs) keeps each command with its target until publication. A failed heal still sends a move marker to the patient. A caster split can issue an attack goal while sending an untargeted move marker. The existing mock trace expectations are unchanged, and `planner_markers_encode_targets_and_command_ids` covers the four command IDs and both move forms. The goal dispatcher still uses its legacy integer slots for explore coordinates, and the group store still accepts a packed key.

## Gate orders and pieces

The third pass carries a single [GateOrder](../../crates/ee_sim/src/units/classes/ucb_gate.rs) from either the network decoder or the editor through the construction survey. The network module re-exports the same type. The editor still reads tile, player, technology and direction in editor order. The network decoder still reads technology and direction before the player. No message fields changed.

A gate has five indexed pieces. `GatePart` identifies the two posts, two doors and head, and `GatePieces` reserves a slot for each. Construction rotates pieces in tile order (0, 1, 2, 3, 4). Linking and activation follow the chain (4, 0, 3, 1, 2). Missing pieces skip their adjacent links during replacement. The existing tests check exact link, rotation, action and replacement sequences, including broken chains. Creation and replacement carry the dispatch class and unit together as `UnitQueries`. Animation and capture still use the original numeric indices.

## World-owned group IDs

[Group storage](../../crates/ee_sim/src/world/group.rs), [orders](../../crates/ee_sim/src/units/groups/group_obj/mod.rs), formations, path requests, markers and the running, pending and finished lists now take `GroupId`. Player selection slots, hot keys and scenario state use `Option<GroupId>`. The old pointer alias and casts are gone. The [order host](../../crates/ee_sim/src/units/goals/host/mod.rs) distinguishes a live ID from a missing selection and a dry run's local index. Resolving a live ID requires the owning world. Two worlds can issue identical IDs.

`SelectionPair`, `PlayerGroupSlots`, network selection transactions and view replacements keep optional IDs through callbacks. A missing selection skips its membership change. View updates and any pending release still run. The missing-selection test checks this behavior and an invalid hot-key index.

A `GroupUnit` snapshot carries an optional active ID. Admission, replacement, teardown and restoration preserve that type across releases. A unit without a previous group skips the release. Packed integers remain in numeric view, game and save adapters. A saved selection's `saved_group` field also carries the saved hot-key index or the absent sentinel until pointer repair. These values preserve the existing save and protocol encodings. The group operations use generational lookups. No new lock, world lookup service or AI ABI change is involved.

The arena regression test reuses a slot, tries to read, mutate and delete through the stale ID, and checks a separate world holding an equal key. The [marker regression](../../crates/ee_sim/src/units/groups/ag/ag_marker.rs) issues identical requests against an expired ID and its replacement. Only the replacement may publish a marker. Existing group and save tests exercise member order, goal ownership, selection repair and archived bytes.
