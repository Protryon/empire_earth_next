# Path manager ownership

Inventory at `3cadbb1fe9`. All counts are static Rust call sites. File paths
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
`Detached::run_then` detaches the queues during host work and explicitly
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

The first slot-free implementation had five direct World edits in
`astar/pm.rs`. Two remain. The separate search pool also has one edit
for ownership of machine storage.

| File and line | Purpose |
|---|---|
| `astar/pm.rs:2967` | Resolve inputs, reserve or reclaim the queues, and grow the next search budget after capture |
| `astar/pm.rs:2429` | Complete the command, release a walker, or publish queues for nested work |
| `astar/search_pool.rs:79` | Borrow a machine or return detached storage, including after an ASRN or ASGR writer |

Five production sites call `during_callback`, down from 27. Two suspend
installed queues. The three uninstalled fallback paths have no live queues
to publish. The extra call at line 1017 is test-only.

| Lines | Calls | Action |
|---|---:|---|
| 754 | 1 | Release or discard a search outside an installation |
| 949 | 1 | Deliver a tile path outside an installation |
| 966 | 1 | Deliver a graph route outside an installation |
| 1135, 1159 | 2 | Start a short or full tile path |

Eight sites publish only when a World edit encounters work requiring
reentry. These cover a node holder at line 589, machine and node retirement
at line 732, tile delivery at line 956, graph delivery at line 974,
the first ASGR writer at line 1024, forced or resumed expansion at line
1215, bounded search retirement at line 1274 and destruction of a waiting
group at line 1979. The call at line 2451 implements the common suspension
operation above.

## Starting and restoring searches

Uncaptured group requests allocate, expand and enqueue or complete in the
opening edit. They can reuse a free node without a unit destructor because
the previous reference was already released.

A fresh unit graph binds its endpoints, checks the latest request history and
runs its initial expansion together after cancellation. Only an active
ASGR writer causes publication. The writer sees the live queues without
the machine. The edit reclaiming the queues checks the installation before
returning that machine, even if a replacement reused the same handle.

Claiming a saved graph or tile machine now decodes its storage, restores
the goal and retains the walker in the same edit. Only unbound machines
are eligible for reuse. Invalid storage returns a handle to retire without
retaining the walker. Request owners receive their paths in file order.
Restored searches go to the front in original order before unmatched
owners are processed in key order. Only destruction on a final group release
can interrupt this work, including during duplicate registration.

## Queued expansion

`PathUpdate::run_work` starts a pass inside its scheduling edit. Graph
searches and continuing tile searches can expand, grow their limits and
rotate there. If the pass ends without a callback, the queues remain
installed and reserved when that edit returns. Graph and tile passes have
separate 32-step budgets. The final search can overshoot the threshold.

A completed quiet group route with no walkers updates the request, retires
the machine and recycles its node in the scheduling edit. If a unit must
receive a path or a saved graph has a separate goal walker, `QueuePass`
carries the spent budget and the completed node into delivery. The driver
pins the node and applies its result without expanding it again. A forced
completion or a search after delivery can expand in a single edit. Quiet
group completions retire in that same edit. Fresh tile setup, ASRN and ASGR
still use the detached driver. During the writer, the live queues are
available for reentry but the active machine is absent. After a writer
returns, the manager checks the installation, pool, queued node and machine
handle before growing the limit. This avoids a second machine edit. A reset
or replacement invalidates the old node before rotation or delivery. PMRQ
observes the final queue order after the search writers return.

Tile delivery collects the search points and resolves the retained walker
in one edit. A missing walker leaves the queues private. A failed search
sets the unit's completion flag before a detour can reenter. A found path
sets the flag only when the unit installs the route.

Graph delivery prepares the first waypoint in the edit that checks whether
the unit can accept its path. Only a pending goal or movement notification
needs the queues published. After each notification, the original
installation must still own the arena before the delivery can read the
next sector or return the search. Replacing the manager stops delivery
even if the old manager is alive and both use the same machine handle.

## Retirement order

The manager unlinks the node, releases the machine's walker, caches a
compatible spare, then releases the node holder. Ordinary holders share one
edit. On a final walker release, the search stays detached while the
destructor runs with live queues. The reclaim edit restores a spare only
when the installation and pool epoch still match. An expansion invalidated
by a reset discards its old search without touching the reused node or
adding a spare to the new pool. Reset and clear empty the bounded
slot before releasing its walker and preserve a nested replacement. They
retire already-released spares with the first batch of request references.

## Next steps

1. **Batch quiet expansions after delivery.** The resumed pass borrows
   once per expansion. Continue the borrowed loop with the remaining
   budget after revalidating the installation, pool and current queue. Keep ASRN and ASGR outside the borrow and preserve their
   order relative to PMRQ.
2. **Combine saved bindings and setup.** Resolve saved handles in the edit
   that decodes each machine. Waiters registered during resolution belong to
   the next tick. Preserve the original unit release and request binding order.
3. **Remove the detached host driver** once the last such call is gone. Keep
   the reservation through PMRQ emission and retire its references before
   consuming a reply. Continue sampling the clock after search callbacks and
   resolving a stranded unit's controller after cancellation.

## Verification

Run the `astar::pm::tests` suite, standalone route and weather checkpoints,
occupied-map tests and physics replay. Include cancellation, reset during
release or application, reuse of request and machine IDs, abandoned ticks
and loads, panic recovery, and reinstall between sector output and completion.
Compare PMRQ and sector capture streams and save/load against the previous tip.

Recount with `rg -n '\.lock\(|\.update\(|\.inspect\(' crates/ee_sim/src/astar/{pm,pm_land,search_pool}.rs`
and `rg -n 'during_callback\(|guard\.0\.suspend\(|publish\(host\.session\(' crates/ee_sim/src/astar/pm.rs`.
