# Path manager ownership

Inventory at `54d3148e29`. All counts are static Rust call sites. File paths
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
`astar/pm.rs`. Two remain. Machine storage and request release each have one more,
for four direct production edits across the three files.

| File and line | Purpose |
|---|---|
| `astar/pm.rs:2965` | Resolve inputs, reserve or reclaim the queues, and grow the next search budget after capture |
| `astar/pm.rs:2427` | Complete the command, release a walker, or publish queues for nested work |
| `astar/search_pool.rs:102` | Borrow a machine or return detached storage, including after an ASRN or ASGR writer |
| `astar/request.rs:137` | Release requests after capture or restore and apply the post-writer consumer |

**Installed managers have zero unconditional suspensions.** Five production
calls to `during_callback` remain, down from 27. They handle uninstalled
managers that have no live queues to publish. Synthetic hosts also use these
fallbacks. The extra graph start at line 1023 is test-only.

| Lines in `astar/pm.rs` | Calls | Uninstalled fallback |
|---|---:|---|
| 760 | 1 | Release or discard a search |
| 955, 972 | 2 | Deliver tile and graph results |
| 1062, 1089 | 2 | Start short and full tile searches |

Eleven sites can publish the installed queues if work in a World edit
requires reentry. Each can finish without a suspension. Line 2449
implements the common suspension used by the fallbacks above.

| Lines in `astar/pm.rs` | Calls | Conditional publication |
|---|---:|---|
| 564, 647, 738 | 3 | A final walker release for a node, pool or machine |
| 962, 980 | 2 | Tile path delivery or a pending graph goal |
| 1030 | 1 | The first ASGR writer |
| 1069, 1094 | 2 | Short and full tile starts |
| 1271 | 1 | Forced or resumed expansion |
| 1330 | 1 | Bounded walker destruction |
| 1996 | 1 | Destruction of a waiting group |

## Starting and restoring searches

Uncaptured group requests allocate, expand and enqueue or complete in the
opening edit. They can reuse a free node without a unit destructor because
the previous reference was already released.

A fresh unit graph binds its endpoints, checks the latest request history and
runs its initial expansion together after cancellation. Only an active
ASGR writer causes publication. The writer sees the live queues without
the machine. The edit reclaiming the queues checks the installation before
returning that machine, even if a replacement reused the same handle.

Full starts at `astar/path_search.rs:1086` share grid preparation,
walker binding, contact footprints and expansion in one edit when capture
is inactive. Short starts at line 1414 also keep a request without a unit
borrowed through result handling and reset. A live unit needs delivery
after expansion. An incompatible bounded machine or old walker still goes
through the release driver. The recording path at `astar/pm_bounded.rs:267`
preserves PMSP before ASRN and the unit footprint records in between.

`ArenaOrigin` checks the original installation before restoring storage
in `astar/search_pool.rs:138`. Reset and clear preserve the installation
but remove its bounded slot, so outstanding short callbacks also observe
a weak reference to a lazily allocated, data-free token at
`astar/path_search.rs:818`. A reset during PMSP releases the goal's
walker. A reset during ASRN finds the machine detached, so the returning
callback discards that machine first. In both cases the implicit node
holder is released last, leaving a nested bounded replacement untouched.

`SavedPart::capture` snapshots each complete section in the game driver's
World edit. Tile and graph records resolve the walker, machine and request
together in queue order. The writer runs outside the borrow while
`PathSave` keeps a reservation so a nested save cannot reuse the queues.

`GraphClaim::Saved` and `TileClaim::Saved` resolve unit IDs before
taking a spare, in the same edit that decodes storage and restores the
goal. A missing walker, missing goal unit or invalid topology leaves
the spare queue untouched. A valid walker can retry after a rejected
graph. Invalid storage returns an unbound handle for retirement.
Request owners receive their paths in file order.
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
group completions retire in that same edit. Restored tiles that still need
setup and ASRN or ASGR writers use the detached driver. During the writer, the live queues are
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
retire the original spares, then drain the nodes in reverse order in
one borrow until a final walker release. A destructor sees the current
node's request still held. A nested reset can reuse node zero safely
because the outer release validates the pool epoch before resuming.

## Next steps

1. **Batch quiet expansions after delivery.** The resumed pass borrows
   once per expansion. Continue the borrowed loop with the remaining
   budget after revalidating the installation, pool and current queue.
   Keep ASRN and ASGR outside the borrow and preserve their order relative
   to PMRQ.
2. **Restore queued nodes alongside their machines.** A successful machine
   claim still precedes a separate edit to retain the node's walker and
   request. Preserve the order of request releases and waiter notifications,
   including registrations made by a callback for the next tick.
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
