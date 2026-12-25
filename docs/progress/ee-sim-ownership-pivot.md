# Borrow the World at simulation phase boundaries

See [One authoritative simulation tick](ee-sim-deterministic-engine.md) for the current migration order and completion criteria.

Decision adopted after round 80 on `rust`, 2026-12-16. This supersedes
the migration strategy in [World threading](world-threading-plan.md).
The [handoff](ee-sim-handoff.md) tracks checkpoints and verification.

## Compiler-driven migration trial, rounds 277–278

At `bd1516a786` we required a borrowed World at the unit step entry in a
disposable branch. Checking the production library found 115 callers in 64
files. Successive checks reported 115, 103, 94, 80, 75, 45, 36, 26, 16, 10,
4, 1 and zero errors in about 14 minutes. The library build alone missed a
game fixture and a bounded-search test that read a slot after consuming its
result. Run the workspace tests before accepting the changes.

At `5852c3fccb`, `UnitStep::for_owner` is gone. The caller supplies the
edit. `UnitStep::resolve` handles retained generations, saved IDs and
complex links within that edit. Its 14 calls already have a World.
Direct acquisitions rose from 62 to 114, including 4 prepared edits and
10 draw phases in the new total. Explicit owner type mentions rose from
1,107 to 1,115. Other helpers changed too, including seven new calls to
the lifecycle driver. These counts overlap. The 115 deleted calls measure
the reach of the API change. They cannot establish 115 fewer acquisitions.

For the next trial, force each helper to take a World on a separate branch.
Use compiler errors to find whole decisions that can share a borrow. When
a release, gameplay callback or event can re-enter, finish the edit first
and resolve the IDs again afterwards. Keep an existing boundary when it
still serves a real entry point. Count replacements as well as deletions
with `python3 -I tools/port/sim_owner_calls.py --all REV`. Check imports,
macro invocations and newly introduced helpers when interpreting the diff.

### Ten parallel trials, rounds 279–280

The same compiler probe at `d8a2614997` and `77dad2ec20` gives these
production library counts. Run the latest scanner against **both** revisions.
It excludes Rust imports and test-only references and counts each expansion
of the physics write macro at its invocation. Earlier counts included five
goal imports, one tech import and two imports of unit record helpers.

| Forced parameter | Before | After | What changed |
| --- | ---: | ---: | --- |
| CP select | 22 | 0 | Placement uses the borrowed game. Save, load and final releases still require edits. |
| Scenario records | 33 | 23 | Area, placement and capture decisions share reads. |
| Stored combat reads | 10 | 6 | Trample and line checks reuse combat records. |
| Goal reads | 17 | 12 | Prepare decisions from snapshots. Read again after base archive callbacks. |
| Class map_records | 37 | 30 | Share aircraft setup, queues and ripple work. |
| Group inspect | 18 | 0 | Use the session at the remaining save and selection boundaries. |
| Physics write_cx | 27 | 16 | Combine retry and blocker phases. Five action entry points still permit callbacks. |
| Utility read_records_in | 47 | 39 | Placement, gate and transport searches share terrain queries. |
| Player read | 24 | 0 | Fourteen direct reads and a reservation edit remain in these paths. |
| Tech with_in and edit_in | 21 | 0 | Sixteen direct reads and edits remain across tree, media, civ and contagion work. |
| **Targeted helper sites** | **256** | **126** | **130 fewer calls through these APIs** |

Direct sites grew by 45 (27 reads and 18 updates). Other measured changes
were CP notify −4, media submit −1, scenario edit +1, scenario edit_unit −1,
player edit +1 and unit transition +1. Report each layer separately. A
direct call inside one helper can serve many callers. The owner type census
fell by 11. None of these figures estimates elapsed gameplay time.

The initial library checks took about 5–10 minutes per lane including
editing and a cold build, with the lanes running concurrently. Integration
and verification take longer. Keep using the compiler to enumerate callers
and find repeated decisions. Prefer a single borrowed decision for these
paths. Stop at reentrant boundaries and audit any new owner API. A failed
build is useful on an isolated worktree. Avoid publishing that state as
the branch tip.

### Second parallel pass, round 282

The [full comparison](ee-sim-burndown.md) tracks the original ten families
from 256 to 123 to 106. Direct sites went from 114 to 189 to 195. Use the
same compiler technique to force callers to supply a borrow where one
already exists. Record any new outer openings and callback boundaries.

### Group writes and utility follow-up, round 281

At `119b1654e8`, the ten original target families have 123 calls left.
Utility reads fell from 39 to 36 and a separate World unit lookup fell
from 19 to 18. A second forced parameter pass on the group write method
produced 66 diagnostics for 42 production callers. It removed the method
and added 30 direct updates. Group mutation calls rose from six to nine.
Use the group mutation probe on both revisions when reviewing this change.

| Measure | Before ten lanes | Ten lanes | With follow-up |
| --- | ---: | ---: | ---: |
| Original ten target families | 256 | 126 | 123 |
| Group update_world | 42 | 42 | 0 |
| Group apply_group_mutation | 6 | 6 | 9 |
| Direct World access | 114 | 159 | 189 |
| Explicit owner type mentions | 1,115 | 1,104 | 1,100 |

The trial works best for finding callers and sharing an edit between
adjacent decisions. It gives smaller gains where the caller still has to
begin a fresh edit after a callback. For the latter, first move the
decision into the caller's phase or split the callback from the update.
Keep direct and indirect counts visible together. The next three largest
remaining targets in this trial are utility, class and scenario reads.

### Replay failure exposed by the trial

The portable `next` save at 1,900 seconds reached a gather order with
pending outputs. The original trial waited for an empty output queue
before checking reachability. Standalone runners can keep events until
tick end, so that check retried indefinitely. The fix at `0fa7f220ba`
defers once, keeps the chosen worker and tile, and checks them on reentry
even when events remain buffered. It leaves the queue intact. When adding
an output check, test that each retry advances its cursor, consumes an item
or completes with outputs still present.

## Why change direction

Production `ee_sim` has zero detected implicit World accesses and zero
detected mutable globals. It still asks an explicit owner for access
throughout gameplay. On Linux the round 80 library has 1,113 calls to
`dyn GameWorld::inspect` and 473 to `update`. Of those 1,586 sites, 906
are in units, 223 in scenarios and 115 in pathfinding.

Removing a helper can spread the same acquisition across its callers.
In round 79, 45 trait-object mentions disappeared but direct access fell
by only two sites. In round 80, moving related work under one borrow
removed 81 sites. The next step is to change who can acquire the World.

## Ownership contract

The game or standalone driver owns the simulation session. At a phase
boundary it obtains exclusive access, supplies ordered inputs and runs
simulation code against an ordinary mutable borrow. Read-only code gets
a shared borrow. Prefer narrower fields when possible. A phase cannot
reach a store, sink or function that reacquires the World through its
arguments or through hidden state.

The target interface below is a sketch. Existing unconverted phases
still have an owner and can deliver outputs during a tick.

```rust
fn step(world: &mut World, inputs: &TickInputs, outputs: &mut SimOutputs) {
    update_players(world, inputs, outputs);
    update_units(world, inputs, outputs);
    update_scenarios(world, inputs, outputs);
}
```

Preserve the actual phase order in the driver, including timers, paths,
weather, pending lists and capture points. Do not take a tick-wide lock
around the current call graph. A nested access would panic or deadlock.
Keep the nested-access guard enabled.

* The driver samples time and supplies commands, network role, content
  and external AI replies with their delivery ticks. Replay supplies
  the same values. See the [input audit](sim-inputs.md).
* The simulation owns decisions, random draw order, timers, collision,
  unit lifetimes and all other state affecting later gameplay. Apply
  gameplay consequences before the next dependent read.
* The host consumes ordered presentation and network outputs outside
  the borrow. Bind destinations and retain live resources for as long
  as required. A callback that changes the next decision requires an
  explicit phase break until its gameplay work has moved inside.
* Only publish immutable render data for the subset the renderer needs.
  Introduce snapshots when a longer exclusive phase would block a live
  reader. Keep pointers into the arena out of snapshots. Measure lock
  waits before deciding how much data to publish.

## Migration sequence

1. Start with the physics driver. Separate the tick's timing and
   scheduling state from the capability to acquire a World. Place
   remaining owner calls at visible driver boundaries. Convert one
   complete phase and exercise it directly with a borrowed World.
2. Move player and unit operations down their full call chains.
   Replace host getters and setters with functions over borrowed
   records. Preserve activation order, retained generations, scripted
   actions and capture timing. Delete obsolete trait methods and mocks.
3. Migrate scenario rounds and paths using the same rule. Split at
   reentrant calls. Carry IDs and owned values across the split and
   resolve them again after the callback. For example, a timed effect
   may rearm another entry before scanning resumes.
4. Move the remaining gameplay portions of AI, storms and effect
   scheduling under simulation control. Prove connected and headless
   drivers agree without requiring live game records. Retire internal
   owner adapters as their last callers disappear.

## Acceptance and measurement

A converted phase runs on an isolated World with no game registration,
no owner or arbitrary host callback in the phase, and no implicit
reacquisition down its call chain. Its inputs and outputs have defined
order. Test interleaved worlds, reloads and reentry at the surrounding
boundary as appropriate. Preserve capture values and save semantics.

Use the same target and compiler for both committed revisions.

```sh
mkdir -p build
python3 -I tools/port/sim_owner_calls.py HEAD > build/owner-calls.txt
python3 -I tools/port/sim_owner_calls.py HEAD --boundaries > build/owner-boundaries.txt
python3 -I tools/port/unsafe_census.py --world-sites ee_sim
python3 -I tools/port/sim_globals.py
```

Report direct static sites and which phases no longer need an owner.
Track remaining boundary acquisitions separately. The compiler probe
counts calls to `inspect`, `update`, `prepare_update` and `draw_phase` on
the session. A prepared edit can stop without draining queued outputs.
A draw phase can resume after an observer runs. Count each call site once,
including read-only exits. Include both phase methods in the update column
and exclude their internal calls to `edit_phase` to avoid double counting.
Use the round 271 or newer probe for comparisons across this change.

Concrete store access, shared session state and wrapper call chains
require review. Replacing an owner with another
lock, callback registry or global would defeat the migration. Keep
type mentions and runtime frequency separate from the primary count.

Run the [port checks](../PORTING.md#the-checks), the standalone and
physics replay suites, relevant capture profiles and the save/load
matrix before pushing gameplay checkpoints. Compare streams without
goldens against the preceding verified build. Never update references
to conceal a behavioral change.

## First cut at the boundary

Round 81 starts with [PhysicsTick](../../crates/ee_sim/src/units/movement/physics_tick.rs).
It receives the session at entry and keeps only borrowed references to
the clock and random stream. Its timer, weather and scheduling methods
cannot acquire the World. Clock publication still uses the session's
synchronized clock. This change removes one direct acquisition.

The [game driver](../../crates/ee_game/src/physics.rs) and
[replay driver](../../crates/ee_sim/tests/physics_replay.rs) explicitly
sequence the parts that still need an owner. Keep these ordering constraints
when moving the phases into the simulation.

| Boundary | Ordering constraint |
|---|---|
| Tick admission | An idle tick draws nothing. Consume the final draw on game over. Run active-list changes only for a playable tick. |
| Paths | Update paths before sampling the area timer. Carry any remaining interval debt into the next step. |
| Player sweep | Sample player timing after shift processing. The game keeps deferred delivery around the sweep. |
| Completion | Sample diagnostic end time, flush pending unit changes, then publish completion. |

The drivers temporarily duplicate this sequencing. Consolidate each
sequence in `ee_sim` once its operations can share a borrow.

## Resuming after a callback

[Active unit transfers](../../crates/ee_sim/src/app/active.rs) illustrate
the pattern. A queue cursor owns the remaining IDs. While it holds the
World, it transfers births, updates membership and adjusts ordinary
holder counts. If the next release would destroy a unit, the cursor
returns its handle and generation. The driver releases the borrow,
checks the generation and runs destruction. The next iteration resolves
the remaining IDs against the current World.

Queue timing is observable. A tick detaches each queue on first visit.
A destructor can enqueue a stop while starts are being processed. That
stop belongs to the current tick. A new start belongs to the next tick.
Clearing instead takes both pending queues up front. Retain these rules
when moving destruction itself inside the simulation.

The same distinction applies to [scenario rounds](../../crates/ee_sim/src/scenario/round.rs)
and [air traffic](../../crates/ee_sim/src/units/movement/atc.rs). Keep cursors and
owned actions across reentry. Keep references to records inside one
borrow. For read-only searches such as [A*](../../crates/ee_sim/src/astar/world_view.rs),
pass a shared World down the entire search and commit any effects at
the boundary. Avoid a new owner lookup at each visited tile.

## First-tick restoration

The [load queue](../../crates/ee_sim/src/world/load_queue.rs) illustrates
the boundary for deferred work. A saved unit used to enqueue a closure
that could produce a second closure, which could in turn return another
World edit. Reviewing the arguments of the queue operation did not tell
us what state the closures retained.

Starting in round 96, production queue entries describe the data to
restore. For example, a unit entry carries its saved ID, handle and
decoded state. It carries no owner. The first-tick driver supplies the
receiving World and runs three steps when restoring turret angles.

1. Look up the saved ID again. If it still identifies the expected unit,
   restore its fields and resolve the model in that borrow. Keep the
   generation with the saved angles.
2. Release the World before reading graphics metadata. Limit the saved
   angles to the number of model parts.
3. Resolve the generation again before copying angles. A replacement at
   the same address must keep its own angles.

Contact restoration follows the same pattern. Detach saved contacts,
clear the old links outside the borrow and rebuild them only after all
releases have returned. Complete each record before processing the next.
Restore groups before resolving graph searches. A callback registered
during resolution must wait for the next pass.

Round 106 moves the loop to the driver. `LoadQueue::tasks()` detaches
the restore batch on its first iteration. It detaches the resolution
batch only when the driver has finished the restore batch. A restore can
therefore schedule a resolution in the same tick. Tasks added to a batch
already being processed wait until the next tick.

For each `RestoreTask::Edit`, the driver calls `apply` with a mutable
World borrow, releases the borrow and runs any returned `RestoreAction`.
If that action returns a follow-up edit, the driver finishes it before
advancing the iterator. Only the receiving driver handles
`RestoreTask::Record`. A standalone driver still needs to process any
external work that affects gameplay.

## Who drives the unit exercise

The EE-SIM units profile creates producers and issues orders to exercise
the engine. The [driver](../../crates/ee_game/src/sim_driver/unit_sweep.rs)
owns the scan cadence, placement requests, order delivery and reporting.
The [simulation](../../crates/ee_sim/src/units/captures/unit_sweep.rs) decides which
classes qualify, what a producer can build and which target to use. Those
decisions can be tested with ordinary borrowed records.

Placement may replace a unit. The driver resolves the unit after placement,
finishes it only when it was placed, then reads the saved ID after completion.
A regression test changes that ID during completion. Returning the earlier
ID would make the driver issue the next order against the wrong record.

When counting progress, distinguish moving this boundary from combining
reads. Round 97 moved six direct reads for this exercise into the driver.
They still acquire the World. The same review applies to UI queries and
game-owned outputs. Check the game diff alongside the simulation census
and keep gameplay decisions on the simulation side.

## Gameplay impacts in the effects pass

A standalone driver must account for shot and tracer impacts even when it
draws nothing. In `ee_game/src/physics.rs`, physics runs the graphics
manager after the player and unit step and before calamity updates.
`a_shot_hit` and `a_tracer_hit` in `ee_render/src/gfx/effect_obj.rs` call
`ee_sim::units::cls_status::notify_damage` during that step. A shot places
its linked effect first. A tracer uses its target.

For a living space unit with a positive maximum linear speed, the damage
roll consumes two draws from the session's gameplay random stream. The
first chooses the direction and the second selects the amount. The result
changes the complex unit's roll, clamped to ±0.2. Skipping that call can
shift every subsequent gameplay draw. The space-unit regression in
`units/cls_status.rs` checks the resulting seed and roll.

Move impact scheduling into the simulation or supply ordered impact inputs
at this exact phase while the old driver still owns scheduling. Preserve
the generation check and interleaving with other random draws. Verify
identical per-tick seeds and unit fields with presentation enabled and
disabled, including dead targets and targets retired during the step.
Passing captures through the game driver alone leaves standalone parity
unproven. Rendering snapshots can be introduced independently once these
gameplay inputs are explicit.

## Measuring the last shared helpers

At Round 112 (`9ce976ee87`) the production Linux library has 19 direct
reads and 20 direct edits. One acquisition can serve many callers. Count
the source locations that still ask each shared helper for a borrow as
well. The new probe runs against a committed tree and excludes test code.

```sh
python3 -I tools/port/sim_owner_calls.py --boundaries 9ce976ee87 > build/boundaries.txt
```

| Selected helper | Production uses at Round 112 |
| --- | ---: |
| UnitStep::for_owner | 278 |
| rec::with_unit_in / with_world_unit_in | 88 / 38 |
| rec::with_unit_and_class_in / with_unit_class_in | 54 / 11 |
| MapSource::read / edit / edit_surface | 25 / 2 / 2 |
| Scenario records / edit | 68 / 24 |
| Computer player select / notify | 56 / 51 |
| Player read | 41 |
| Tech with_in / edit_in | 13 / 21 |
| MediaRequest::submit | 13 |

Keep the rows separate. A helper can call another measured helper.
Compare the same methods on both revisions and check the callers of
any retired method. A decline counts as progress when the initiating
phase owns the work or a previously necessary access disappears.

Review concrete access separately. The live record view uses one
`WorldStore::inspect`. Standalone upgrade media uses one `read_at` and
one `write_at` to drive the same loading sequence as the game. The
other two uses of each are in the owner and store implementations.
The connected owner also has one `commit_at` to detach ordered output.
Neither the view nor the standalone driver is a borrowed simulation
phase. Keep both visible until the driver can supply all required data.

### Clock and command boundaries on 2026-12-17

Use the probe from the measured revision when a helper has changed names.
The timer helper is private. The probe resolves all five callers and the
separate direct edit in that helper. Each row counts source sites once.

| Production calls | `1913c15af5` | `c18333627b` |
| --- | ---: | ---: |
| UnitStep::for_owner | 188 | 183 |
| SessionClock::saved | 8 | 6 |
| SessionClock::snapshot / standalone_daylight | 1 / 1 | 1 / 1 |
| TickDriver::timer | 5 | 5 |
| WorldStore::inspect / update | 5 / 8 | 5 / 8 |
| WorldStore::read_at / write_at / commit_at | 3 / 3 / 1 | 4 / 4 / 1 |

The two extra low-level calls handle [script commands](ee-sim-lua-ownership.md).
A Rust command holds its originating store only until returning to Lua.
It can borrow the gameplay RNG without permission to start another tick.
Count both access branches until the command runs on borrowed state.
The two retired clock reads move civilization admission into activation
and compare saved area timers before installing any state. The remaining
saved reads are the effect observer and five tick driver samples.

### Checking changes to shared traits

The Round 117 order conversion removed a direct read site. It also raised
`UnitQueries::inspect_target_for` callers by 35. The new callers still
need to borrow the world. Track the method receiving that work alongside
the one being removed. For shared traits the probe marks the declaration
so it sees calls through a generic bound. Only the production library is
compiled. Use the probe from the revision whose declarations it describes.

| Production sites | Round 116 | Round 117 | Round 118 |
| --- | ---: | ---: | ---: |
| Direct inspect / update | 17 / 15 | 16 / 15 | 16 / 15 |
| UnitStep::for_owner | 262 | 261 | 263 |
| UnitQueries::inspect_target_for | 96 | 131 | 123 |
| UnitQuery::read_for | 11 | 7 | 3 |
| AgHost::read_plan | 21 | 14 | 3 |
| GroupHost::inspect / update_world | 68 / 52 | 62 / 52 | 61 / 52 |
| UnitRecords::records | 80 | 80 | 80 |
| Utility read_records_in | 84 | 84 | 73 |
| RecordQuery::live_in / RecordUpdate::commit_in | 45 / 46 | 45 / 49 | 45 / 49 |

For example, a formation now carries its recording with the slots and
members. Ranking a nearby unit emits its angle to that recording without
asking the owner for another read. In contrast, the combat store read
moved to `Stored`. Removing that forwarding function alone saved no
acquisition. Preserve these distinctions in the handoff.

### The compiler probe after the split (25 December 2026)

`tools/port/sim_owner_calls.py` now checks all the inherent impls of a type. Since 94d88b2cbc the direct owner
methods and the fixture methods occupy different blocks. The remaining `World::prepare_update` already has the
borrow. It is counted as a helper. The probe follows the clock reads into `World`, the player queries and unit hosts
into their new files, and the default target of `RecordUpdate` from a number to `UnitHandle`.

On 7315e4da1a the default scan found ten direct calls, all `draw_phase`. The 625 helper locations from
`--boundaries` and the direct locations matched `--all` exactly. The same tool on 94d88b2cbc found the same ten
direct calls and 599 helper locations. Several of those methods have changed since, so compare like labels only.
