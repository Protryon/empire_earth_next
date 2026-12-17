# Path manager ownership

Inventory at `3e62790f34`. All counts are static Rust call sites. File paths
below are relative to `crates/ee_sim/src`.

## Current ownership

The World owns one `Option<astar::pm::Installed>`. Its manager is a plain
`Option<PathManager>`. The old shared manager slot, cyclic construction,
publication guards and manager locks are gone. The earlier audit at
`5377eb05e1` counted 16 production lock sites across `astar/pm.rs` and
`astar/pm_land.rs`. Both files now have zero.

An installation owns its generation token. An operation owns an empty
reservation token. The installation can observe that reservation through a
weak reference, so abandoning a tick or load releases its claim even inside
an existing World edit. Neither token carries manager data.
`Running::edit` borrows the manager and remaining World together.
`Running::run_then` detaches the queues during host work and explicitly
restores them on success or unwind. No reservation destructor borrows World.

- The five synchronous answers in `QueueOp` run in the opening edit. Captured
  answers retain the reservation through the PMRQ writer. Uncaptured waypoint
  probes use their current unit step. Land checkpoints, graph snapshots,
  dumps and cursor repair use the caller's borrow.
- `QueuePass` yields an `Expansion` for each machine. Queue updates, forced
  completion and graph replay share the same application rules. Cancellation
  unlinks immediately. The active search owns the node until application ends.
  A pool epoch protects reused indices on reset. After reinstallation even a
  numerically identical machine or request handle belongs to another session.
- `PathUpdate` keeps only its reservation between phases. Sector repair leaves
  the live queues available during ASRN, CNTQ and CNTR writes. The driver in
  `units/tick_driver.rs` advances the final repair step in a fresh World edit.
  PMRQ command closure shares the edit returning the manager. Captures in
  `astar/pm_capture.rs` skip retired request references after teardown.

## Remaining World access

Removing the slot introduced four direct World edits. Count them explicitly
alongside the opening edit. The files contain five direct owner sites total.

| File and lines | Calls | Purpose |
|---|---:|---|
| `astar/pm.rs:1934,1936` | 2 | Detach queues for host execution, then restore and apply the completion |
| `astar/pm.rs:1954,1967` | 2 | Publish queues for nested work, then reclaim them and restore the reservation |
| `astar/pm.rs:2431` | 1 | Resolve inputs and prepare the operation |

The two publication edits still serve 27 calls to `during_callback` in
`astar/pm.rs`. Each may run many times per tick.

| Lines | Calls | Action |
|---|---:|---|
| 291, 317, 884 | 3 | Retire invalidated expansion, apply queued graph, run tile or graph |
| 409, 491–550 | 11 | Release walker, reset or retire pooled machines |
| 726–847 | 7 | Start, run or apply a new graph, short or full tile path |
| 909, 922 | 2 | Free bounded machine on reset or clear |
| 1548, 1606, 1632, 1641 | 4 | Load tile or graph and notify matched or unmatched request owners |

## Next steps

1. **Retire machines with the node.** Borrow the machine arenas and queues in
   one World edit. Unlink first. Return a typed release only for a walker whose
   last reference needs a destructor. Revalidate generation and pool epoch
   before caching a spare. A nested cancellation must never release it twice.
2. **Keep the manager installed during expansion.** Prepare the pinned
   `Expansion` in the driver's borrow. Run just that machine outside the borrow,
   then apply or rotate under the next borrow. A typed continuation should
   carry the graph or tile budget and application decision. Preserve the
   32-step threshold, including the final search's overshoot. Recheck queue
   membership after delivery. Graph and tile passes have separate budgets.
3. **Convert starts and load notifications.** Keep request IDs, machine
   allocation and bindings in the opening edit. Yield only to an actual search,
   writer or owner notification. Resolve saved owners in file order, prepend
   restored searches in original order, then resolve unmatched owners. Waiters
   registered during resolution belong to the next tick.
4. **Remove the detached host driver** once the last such call is gone. Keep
   the reservation through PMRQ emission and retire its references before
   consuming a reply. Continue sampling the clock after search callbacks and
   resolving a stranded unit's controller after cancellation.

## Verification

Run the `astar::pm::tests` suite, standalone route and weather checkpoints,
occupied-map tests and physics replay. Include cancellation, reset during
release or application, reuse of request and machine IDs, abandoned ticks
and loads, panic recovery, and reinstall between sector output and completion.
Compare PMRQ and sector capture streams and save/load against the previous tip.

Recount with `rg -n '\.lock\(|\.update\(|\.inspect\(' crates/ee_sim/src/astar/{pm,pm_land}.rs`
and `rg -n 'during_callback\(' crates/ee_sim/src/astar/pm.rs`.
