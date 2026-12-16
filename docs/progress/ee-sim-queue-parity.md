# Unit goal queue parity

## Baseline at 4d5cb17dec

Three reachable queries in `crates/ee_sim/src/units/rust_goal.rs` go through
`OpHost::call`. Neither `goal_view::goal_view_in` (including
`goal_fwd_view::goal_fwd`) nor `goal_split::split` handles them. The fallback
`ScopedFfiSplit::raw` returns zero. This applies even when the unit owns
nonempty queues. The gathering migration leaves these decisions alone.

The historical source is available with
`git show '00ea20b6cb^:src/Empire Earth/Units/EEUGRust.cpp'`.
The following line numbers refer to that version of the reconstructed C++
host. Rust paths below are relative to `crates/ee_sim/src/units`.

| Query and caller | Rust baseline | Historical host |
| --- | --- | --- |
| `GoalQueueLen` in `location.rs`, `evaluate_at` | `cls_condition.rs` prepares evaluation, then `LocationRead::run` evaluates `TRIGGER_UNIT_FACING_NOT_REQUIRED`. When `should_face` is true the length comparison always fails. When false it short-circuits to true. | Lines 914–915 return the full size of queue 0. A length above one also satisfies the trigger. |
| `OtherGoalQueued` in `build.rs`, `shift_queue_next` | `GoalAction::Step` reaches `build::step` for a human citizen in `ACTION_TASK_SMART_CITIZEN`. The query always returns false, so the shift-build flag and farm exception decide whether the citizen can take a smart task. | Lines 748–759 scan queue 0, skipping the current goal and automatic location waypoints. Any other goal makes the query true immediately. |
| `QueuedGoalKind` in `load.rs`, `replace_unit` | Replacement from `host_fwd.rs` or `uu_body.rs` reaches `load::body`. When the old container matches a garrison and owner differs from replacement, kind zero never matches `GOAL_LOAD_GARRISON` (12). The early clear of queue 1 is skipped and ordinary replacement logic runs. | Lines 649–652 return the kind of the front goal in the requested queue, or −1 when absent. A queued garrison therefore clears queue 1 and returns before replacing the container. |

## Origin and repair

Commit `00ea20b6cb` removed all three C++ cases. Its new
`rust/crates/ee_sim/src/units/goal_obj.rs` function `base_host_op` delegates
unknown requests to the old table. The remaining default in
`EEUGRust.cpp` at lines 895–896 delegates to `EECombatGoalHostOp` in
`EEUGRustCombat.cpp`. Its combat cases begin at 1000 and the final return
at line 123 is zero. The three request numbers were 121, 428 and 494.
The next change to those request names in the goal sources was
`52feecc003`, which gave them Rust enum variants without adding handlers.

The separate queue correction removes those variants. The host reads the
requested queue and resolves its goal records within the same world borrow.
The caller still controls any subsequent clear, replacement or new order.

## Validation for the behavior change

1. Exercise the live host with records in the owning world. Check queue 0 at lengths zero, one and two. Cover the current goal alone, automatic and ordinary location waypoints, and another non-location goal. Check queue 1 absent, empty, garrison first and garrison behind another goal. Verify the queries leave both queues unchanged.
2. Run the location, build and load tests and `cargo test -p ee_sim`. Tests with mocked goal hosts can exercise the decision branches even if production dispatch is missing. Use the real queue records to cover the wiring too.
3. Rebuild EE-SIM for each candidate. Run and check the units and scenario profiles first, then the full capture and save/load matrix in `docs/PORTING.md`. Compare the first differing tick and records against the C++ goldens and the baseline build. Preserve the existing goldens. A changed outcome needs a review of the triggering queue contents and resulting orders before integration.

## Resolution in Round 99

Commit `90c527e0b8` handles the three queries against the current World.
It also removes the last four `GoalOp` variants. The live-record tests
`shift_queue_skips_current_and_automatic_waypoints_but_facing_counts_every_slot`
and `replacement_reads_only_the_front_of_the_requested_queue` check the
different interpretations of the same queue and verify the queue is unchanged.

The isolated correction at `d48f08e932` matched all 2,462 checked-in
digests. All 1,204 additional records matched Round 80, including stream,
seed, record count and digest. No reference files changed. Coverage included
seeds 2–7 for units, scenario, effects, calamity and space, seeds 2, 4 and 6
for late, seeds 2 and 3 for transport, and seed 2 for app, oracle, missile,
placement and groups. All 16 save/load cases continued identically, as did
the 686 ticks following the 2,100-second reload.

These captures establish parity on the tested inputs. The unit tests
exercise the nonempty queue cases that give different answers from the
old fallback. Future changes should preserve the distinct rules for facing,
shift-building and garrison replacement.
