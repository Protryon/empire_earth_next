# Path manager ownership

Audit of `5377eb05e1`. All counts are static Rust call sites. Paths below are relative to
`crates/ee_sim/src` unless marked game (`crates/ee_game/src`).

**Target.** Keep one plain `PathManager` per installed World. Detach only the work that
must run outside a borrow. The main obstacle is preserving exactly when a nested call
can see and change the live queues. The existing mutex is per installation.

## Inventory

`world/state.rs:179,327,396` owns, initializes and clears `Option<Installed>`.
`astar/pm.rs:1713–1744` installs the first game service (game
`gamecpp/global_objects.rs:675`) or standalone terrain (`app/storm/terrain.rs:111`,
`units/offline_terrain.rs:330`). The installation owns an
`Arc<Mutex<Option<PathManager>>>` and the manager holds its weak backlink at line 207.
Cloning the installation shares the slot, recording and terrain. Its identity keeps a
retired operation from overwriting a replacement installation.

**16 production slot locks** across two files, including the multiline lock at 2007.

| File | Lines | Operation |
|---|---|---|
| `astar/pm.rs` | 1623, 1628, 1646 | Read and restore group request cursor, snapshot graph queue |
| | 1754, 1765, 1772 | Return `Running` on drop, publish before callback, reclaim on drop |
| | 1806, 1815 | Apply running state, detach searches for first-tick repair |
| | 2007 | Finish a published sector repair after its final capture |
| | 2196 | Take queues in `prepare_path_with_input` |
| | 2541, 2572, 2592 | Stage loaded records and fixups, simulation dump, OOS dump |
| `astar/pm_land.rs` | 142, 218, 288 | Snapshot, validate restore, install validated land searches |

**28 explicit callback publications** through `during_callback` in `astar/pm.rs`.

| Sites | Lines | What can reenter |
|---:|---|---|
| 11 | 279, 358, 371, 379, 382, 389, 393, 400, 402, 405, 407 | Walker release and machine pool deletion, release and reset |
| 8 | 576, 586, 588, 597, 669, 690, 697, 709 | Delivery, graph start/run/apply, short path, tile start/reset |
| 2 | 752, 753 | Queued tile and graph expansion |
| 2 | 819, 832 | Free bounded machine during reset or clear |
| 4 | 1458, 1516, 1542, 1551 | Load tile/graph machine, resolve matched and unmatched owners |
| 1 | 2068 | Report a stranded unit inside an existing World edit |

Two additional `Published::new` calls at 2081 and 2126 keep the queues visible over
sector repair and capture. The third at 1781 implements the 28 sites above.

### Production callers

- Nine `pm::call` sites at `astar/request.rs:290`, `astar/cm_unit.rs:342`,
  `app/storm/checkpoint_requests.rs:119`, `app/storm_creation.rs:323`,
  `units/waypoints.rs:743,749,793`, `units/unit_file.rs:192` and game
  `gamecpp/app_direct.rs:105`. Six `pm::call_then` sites at `astar/request.rs:308,322`,
  `astar/cm_unit.rs:332`, `units/waypoints.rs:750,795` and `units/group_host.rs:283`.
  `issue_order` at `units/cls_move_host.rs:345` and `restore_pending` at
  `units/unit_file.rs:320` also enter `run_call`.
- The two fresh queue takes are normal preparation and `SavedSearches::take`.
  `prepare_path_with_input` has three callers at `astar/pm.rs:2175,2434` and
  `astar/pm_capture.rs:343`. The first wraps five `prepare_path` sites at
  `astar/pm.rs:1682,1791,2095,2447` and `astar/pm_capture.rs:361`.
  Line 2447 resumes retained queues. Bounded searches enter at `astar/pm_entry.rs:120,192`.
- Tick driver `units/tick_driver.rs:226` runs after weather and releases queues before
  area effects. `with_manager` serves graph replay and file save at `astar/pm.rs:1695,2502`.
  Graph replay callers are `app/storm/checkpoint.rs:533` and
  `app/storm/checkpoint_requests.rs:133`. Completed requests restore at line 116.
- Game `gamecpp/persist_world.rs:401,404` reads/writes the three saved parts.
  `world/load_queue.rs:154–156` applies running state and detaches tile and graph searches.
  Game `sim_driver/dump.rs:368` and `physics.rs:828` request dumps.
- Group cursor callers are `units/offline_group_routes.rs:49,139`. Graph checkpoint
  readers are `app/storm/checkpoint.rs:375,446`. Land checkpoint and restore run from
  `app/storm/checkpoint.rs:127,316,323,326` and `units/offline_checkpoint.rs:69,173`.

## Migration order

1. **Make writes exclusive first.** Change `restore_request_cursor` to `&mut self` and
   its caller to `as_mut()`. Change `apply_saved_running` and `SavedSearches::take` to
   `&mut World`. Their production callers already have that borrow. Split land install
   into walker retention and machine insertion in file order, then append the prepared
   nodes to the manager and restore waypoints. Preserve the two holder increments per
   search. Keep validation read-only. These signature changes alone remove zero locks.
2. **Convert the five synchronous answers** in `prepare_call` first. Resolve
   `HasAutoPath`, `IsPathDone`, `PathGoal`, `SetRegionUpdates` and `AddPending` in
   the opening edit. Separate the reply, missing-unit diagnostic and owned capture
   data from `Completed.running`. Preserve the single edit for uncaptured answers.
   Resolve order inputs even when busy or absent. Cleanup still runs on failure.
3. **Detach execution by phase.** Keep queue/node mutation in the World. A search
   continuation carries the installation generation, node ID, machine handle,
   budget and next action. Release the World for the action, then resume against
   the same installation. Convert queued expansion first, then start, completion,
   cancellation, pool retirement and restore. Keep the active node marked until
   application returns. Nested cancellation unlinks immediately. Recheck membership
   before applying or rotating and recycle exactly once. Preserve graph then tile
   budgets, fresh clock reads after callbacks, reverse pending order, and cancellation
   before resampling the stranded unit's controller.
4. **Preserve visibility explicitly.** A private per-installation busy state can hide
   queues through the PMRQ writer and release of retained requests. Bounded searches
   return the queues before searching. Sector repair exposes them through every
   capture and finishes against nested edits. Resolve load owners in file order,
   prepend restored searches in original order, then resolve unmatched owners.
   Waiters registered during resolution belong to the next tick.
5. **Remove the slot as one cutover.** Replace `Running`, `Published`, the weak
   backlink and cyclic construction with the World-owned manager and typed phases.
   Reject stale resumptions after reset or reinstall. Keep active/busy cleanup in
   the driver on normal return and unwind. Never reacquire the World from a drop
   that can run inside `owner.update`. Both stranded reporting at 2068 and
   `retire_call` inside `request::release_then` already hold that borrow.

## Verification

Exercise `astar/pm_tests.rs:328–517,607–869,931–1177` for nested cancellation,
unwind, idle and busy queues, sector capture reentry, graph waiters, bounded
searches and PMRQ reference lifetime. Replace slot-identity assertions with
observable session isolation. Add a reset/reinstall during a callback test.
Run standalone route, weather, occupied-map and checkpoint tests, then compare
PMRQ and sector capture streams and save/load against the pre-change build.

Recount with `rg -n '\.lock\(' crates/ee_sim/src/astar/{pm,pm_land}.rs` and
`rg -n 'during_callback\(|Published::new\(' crates/ee_sim/src/astar/pm.rs`.
Track direct World acquisitions too so the migration does not trade every
queue lock for another World lookup.
