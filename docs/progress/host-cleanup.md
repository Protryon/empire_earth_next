# Readability work after GameHost

The 2026-12-14 integration snapshot `df23c008f` has two remaining entries in
`ee_sim::host::GameHost` and four static references. These cover calamity
creation and player commands. Removing that table still leaves integer
dispatch inside Rust and independent hooks in `world/game_hooks.rs`.

## What to count

Measure source sites on the same revision before and after a change.
Runtime frequencies depend on the scenario and seed.

| Static measure | ca63b5786 | df23c008f |
| --- | ---: | ---: |
| GameHost callable fields | 104 | 2 |
| References to those fields in ee_sim | 238 | 4 |
| Arena hooks, unscoped tokens and thin wrapper calls across crates | 978 | 956 |
| Direct session owner lookups across crates | 0 | 216 |

The last row counts explicit calls to the new `shared()` accessors.
They return independently owned records without locking the unit arena.
They still recover context implicitly. The older revision accessed some of
those records through globals or callbacks, which makes a combined total
misleading. Track how often callers pass the owner directly.

Run these from the repository root.

```sh
python3 -I tools/port/unsafe_census.py --world-sites ee_sim
python3 -I tools/port/unsafe_census.py --shared-sites
python3 -I tools/port/unsafe_census.py --ratchet ca63b5786
```

The shared listing finds qualified calls, direct imports and calls inside
the owner modules. It excludes methods on an explicit receiver. Review
aliases and forwarding functions separately. The ratchet's integer-dispatch
metric counts signatures with integer parameters named `op`, `call`,
`kind`, `which` or `code`. A single such signature can serve hundreds of
operations. Record removed match arms and call sites as well.

## First three changes

1. **Repair saved build queues.** In `units/dop_repair.rs`, follow the loop
   from `EE_UNITS_DOP_BUILD_QUEUE_COUNT` to `EE_UNITS_DOP_BUILD_QUEUE_ASSIGN`.
   Keep a typed list of production entries local to the repair. Check each
   technology in order, preserving the missing-class disallow operation,
   flags and duplicate entries. Commit the repaired queue once. Remove the
   corresponding integer arguments, scratch list and branches from
   `cu_view.rs`. Exercise empty queues, invalid IDs, missing classes and
   nested repairs. Compare save/load traces against the same seed and tick.
2. **Separate record edits from effects.** In `units/cu_records.rs` and
   `units/cu_view.rs`, replace one operation family at a time with methods
   on borrowed records. Use typed IDs for cross-record links. End the
   borrow before any command, goal or effect can re-enter the simulation.
   After a callback, resolve IDs again before writing to the arena.
3. **Pass the specific resource owner.** Start with repeated graphics and
   sound accesses in `units/host_fwd.rs`. Pass a borrowed catalog to the
   operation that needs it. Verify that sample selection, random draws,
   notification order and final resource release stay in the same order.
   Delete obsolete forwarding functions and the mock dispatch arms.

Run the units and scenario profiles alongside the focused tests. For
ownership changes, exercise live shutdown with pooled and heap-backed
units. For a full comparison use the checks in [PORTING](../PORTING.md).
