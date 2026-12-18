# Simulation ownership during the screen migration

Baseline `fdd72fbdd4`, December 18, 2026. This work covers simulation data used by players, editor actions and scenario scripts.

## Unit store

[Unit snapshots](../../crates/ee_sim/src/units/us_fill.rs) now record an optional arena `UnitId` alongside the existing object identity. [Store refresh](../../crates/ee_sim/src/units/store.rs) resolves the ID in the supplied world's arena, checks that the object matches, then borrows the typed RTS, unit and complex fields appropriate for its kind. Detached records retain their supplied values. Location and map linkage still update separately. Class, goal and command lookups use the same world's tables.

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
