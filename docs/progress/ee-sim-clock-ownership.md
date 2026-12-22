# Physics clock ownership

Updated at `eef2e6d97b`. Paths are relative to `crates/ee_sim/src` unless
marked game (`crates/ee_game/src`) or base (`crates/ee_base/src`).

**World owns the clock.** `World::timing` holds the authoritative
`EeUnitsPhysicsSaved` and the exact `Option<f32>` standalone multiplier.
Changes require a mutable World borrow. Neither the renderer nor a
retained session can edit this record. See [the clock API and cutover
sequence](ee-sim-clock.md) for the external operations.

**Readers hold immutable observations.** World also owns the live flag
and the cursor of its last applied daylight input. The live worker calls
`World::publish_clock` under the receiving World borrow after registration.
The clock stays private until this point. Normal retirement cancels the
receiving World's pending seed and clears visibility in the same edit.
Shutdown of a detached worker can retire only that worker's observations.

Each committed edit publishes a complete copy via `arc_swap::ArcSwap`.
There are no observation mutex sites left in `units/physics_save.rs`.
World reuses the previous buffer if all its readers have finished. If
one is still reading when its buffer is due for reuse, the next
publication uses a private copy. The edit never borrows the published
record as its starting point.

## Game worker and network ordering

The physics queue originally had three timer commands. The UI's stop poll waits
for `0x402`, which does not change the rate. No production sender of
physics `0x403` was found. Graphics resume and editor messages with
the same number go to different queues.

| Physics message | Production sources | Worker responsibility |
|---|---|---|
| Stop `0x402` | Game `screens/ui_game.rs::stop_physics`, the Return to Editor posts in `screens/game_calls*.rs`, and `gamecpp/startup.rs::stop_physics_timer` | Stop and clear the timer, clear worker counters, then acknowledge |
| Retired stop and reset `0x403` | No production sender found | Handler removed. The default frequency remains in the save format. |
| Start `0x404` | Game `screens/ui_game.rs::start_game` and `gamecpp/server.rs::start_physics` | Submit the wall-time sample, clear worker debt, start the timer and publish running |

The running-to-stopped release store now follows timer shutdown, event
reset and the worker debt clear. An acquire
poll that observes this transition can proceed with replacement. An
already stopped timer gives no guarantee about later queued work.
Do not use this flag as a fence for a separate init or rate command.

The constructor installs an event target. In base `time/mod.rs`,
`Timer::stop_elapsed` takes the system timer out of the timer lock.
`plat_core/time.rs::SystemTimer::stop` signals its own waiter without
joining the timer thread. `ts/sync.rs::Event::reset` clears the event's
own bit. None of those operations needs the frame gate.

**Network start.** Game `gamecpp/server.rs::start_physics` posts
`0x404` and waits for running. It serves both server and client. In sim
`netmsg/session.rs::communications_tick`, a lobby tick (`0xff`) releases
`Lock::PhysicsQueue` before dispatching `lobby_input` and `start_game`.
The server can reach that wait synchronously from
`ee_net/src/net/server.rs::send_communications_tick` through
`msgmgr.rs::handle_sent` while it still holds `sct_lock` and `s2aw_lock`.
The client can also enter the wait through
`ee_net/src/net/client.rs::process_message` before sending its start
response. Adding a blocking frame acquisition to `restart_timer` would
make those callers depend on the frame owner. A test covering only a
local UI stop cannot establish that this is safe.

**Restart input at `e4a74c36d0`.** The game now samples
wall time and submits it to the receiving physics object's `TimerRestart`
before acknowledging start. This takes neither a frame guard nor a
clock lock. One atomic slot stores the latest sample, including zero
and `u32::MAX`. Starts before a consumer overwrite the same two saved
timestamps, so the last sample suffices. Timing averages, tick debt,
randomness and the simulation's game clock are unaffected by submission.

Only tick accounting and the legacy physics transfer consume these
timestamps in the live game. Their first timing snapshot takes the
pending sample under the same World borrow as the saved fields. This
also covers a save with no tick debt. A load uses the effective snapshot
as its initial record after checking session identity. The legacy load
commits even a partial record on error, superseding starts during its
RTS read. Init discards older input before resetting the match. A start
submitted after either discard is the next independent input. The
standalone EECL format has no worker and needs no pending input field.

**Retired physics command at `034d263ec5`.** The
`0x50c` handler only wrote `mLD4` and `mBE7`. A repository-wide search for
`0x50c`, `0x050c`, decimal `1292`, both field names and the physics
post/handler names found no live sender or gameplay reader. Tracing
`O::ThreadPost`, `ee_physics_post`, `msg_direct::physics_post`, screen
forwarders and direct worker-thread posts confirmed their inputs.
The matching music-volume ID and editor output belong to UI controls.
Keep both saved fields in EECL v1. The standalone clock restore test
round-trips non-default values for both.

**Retired timer reset at `cd4de582b8`.** A second audit
checked `0x403` with leading zeroes, decimal `1027`, and offsets from
`0x400`, `WM_USER` and `WM_APP` across Rust, C/C++ and Python sources.
The graphics queue resumes rendering. UI posts, editor technology reload
and the save screen use unrelated dispatchers. The decimal matches are
fixture checkpoints and a language ID. The UI game operation passes only
`PHYSICS_START` and `PHYSICS_STOP`. Return to Editor sends stop. Startup
and server posts, `O::ThreadPost`, raw worker thread posts and the
`ee_physics_post` and `msg_direct::physics_post` forwarders supply no
reset. There is no external physics message API. The unposted reset
handler has been removed. The constructor's `mDefaultTicksPerSecond`
remains part of the RTS save record. The two active commands are tested
with and without debt while a UI writer is held. A failed event reset
leaves the timer running flag and worker debt unchanged.

**Gate constraint.** The UI editor and startup stop polls precede
their explicit world replacement locks. Keep those waits outside the
gate. Keep the held-writer regression for both stop and start.

**Ordered rate input at `b57abe1fe2`.** The RTS timer
returns its actual frequency after any callbacks. An unchanged interval
returns the stored frequency, including values from legacy saves. No RTS
timing callback can edit the simulation. Live admission commits debt and
samples averages before programming the timer. After that call the frame
samples game speed and admits the resulting pair to its borrowed World.
This precedes the input count read even for an idle or empty batch. A
replacement session rejects a delayed rate. There is no timer callback,
network access or frame acquisition inside the edit.

The RecordFrames message checks the receiving session before changing
slow playback. It uses the same frame admission as a live batch. All
three production routes hold the gate. The batch driver already holds
the frame. Game `gamecpp/server.rs::execute` and `execute_selection`
both acquire `WorldScope::read` before dispatch. Local playback already
reads the current player's slot through this owner before running the
action. The lock order against graphics and client notifications is
unchanged.

Accepted speed changes and world setup check the live worker before
taking its frequency, then check the receiving World before changing
either the header or saved fields. Setup runs between the existing
frame edits in `ee_gamecpp_world_start_game`. Network inputs have the
same frame scopes as RecordFrames. Neither operation retains a writable
clock handle.

Init keeps its existing `WorldReadGuard` through the rate edit. A
queued Init starts outside the tick but already takes this guard for
the saved-state reset. The reset rejects a stale worker before clearing
its restart or any replacement seed. The simulation edit ends before
clearing the input and save queues. Both queue locks drop before timer
programming and the final edit. This adds no frame wait or new lock
order. Live `drain_input` and `serve_load_save_requests` already take the
frame before their respective queue locks. The reverse direction is
absent. In sim `netmsg/session.rs::communications_tick`, queue producers
release the physics queue before any lobby dispatch. Game `queue_message`
only pushes and references a message while holding the save lock.

There are no direct `clock.set_rate` calls left under `ee_game/src`.
The three timer callers admit through one borrowed simulation operation.
Each admission updates the World record and publishes its observation.
Neither stop nor start waits on this operation.

## Saved clock writers

Live batch debt and game start now belong to the receiving World. Batch
admission still precedes the timing averages, timer callbacks, rate
commit and input-count read. The game-start notice is armed after
resource center creation. Neither operation spans a game callback.

The game submits the latest timer restart without waiting. A tick or
transfer takes that input and snapshots the saved record under one
World borrow. A transfer checks the destination before consuming a
restart. Legacy loading uses a copy across file and RTS operations.
The resulting prefix commits even on a failed read and supersedes
restarts submitted during I/O. The separate seed commit still follows
all eight counter reads. These rules do not apply to EECL, where a
failed restore never commits any clock fields.

Scenario cycle and cinematic speed edits now borrow the World selected
by the retained scenario view. Both the scenario session and the
view's clock observation must match. Cycle edits check the live flag on the
borrowed World. A zero admitted frequency still changes the
header multiplier without modifying saved timing.

Game `physics.rs::apply_daylight` submits a per-session input through
`SessionClock::deliver_daylight`. Toggle (`0x502`) must allow a following
start acknowledgement while network send locks are held. Snap (`0x503`)
stops the cycle before acquiring the frame writer to project hour 0.35.
The worker returns the hour for each snap, even if a scenario restarts
the cycle before projection. Neither submission needs a frame or
observation lock.

Only the last snap and the parity of subsequent toggles affect the
running flag. Reads include that input without consuming it. An edit
takes earlier commands before changing the saved fields. Commands
arriving after the edit samples its cursor apply to the resulting
record. A reader holds an immutable observation, samples the cursor,
and retries if the publication changed between the two reads. This order covers paused saves and commands during legacy I/O.
Replay applies the prior turn's commands directly to World after turn
validation and before new input.

## Other ownership boundaries

* EECL samples the World clock between steps. It rejects pending repairs
  and loaded seeds. Restore validates timing and publication before
  committing. Rejection leaves the input cursor, saved state, seeds,
  trace time and capture step untouched.
* Live admission and replay install debt through the same saved-state
  operation. Live networking receives both timing averages before the
  speed timer runs. Completion consumes the one-shot start flag alongside
  the tick counter in both live and standalone sessions. Reset also
  cancels the destination's pending seed.
* Plain saved fields implement tick arithmetic, daylight changes and
  game reset. Reset preserves autosave and takes two timer samples. A
  replay header installs debt and multiplier together. The live queue
  keeps its timer callback between debt and input-count reads.
* The effect queue freezes viewer and timing for a pass. Creation samples
  the owning session. Retained views can only observe that publication.
  The game no longer has a general global saved-clock accessor.
* Recording holds a read-only unit step. Publication, retirement, restore
  and clock edits update that stamp. A pending capture can outlive its
  session without keeping a clock alive. RNG tracing still observes the
  weak millisecond publication.
* The former RTS timing callback has been removed. See the ordered
  rate input update above for frame ownership across all callers.
* PhysicsTick keeps only HUD time. Its driver remains bound to the
  admitting session. Forest regrowth samples the borrowed World again
  after the last creation. The five live calls to `TickDriver::timer`
  take separate World borrows for civilization, resources, weather, area and
  shift. Each checks the admitting clock again before changing state.
  Standalone activation incorporates the first three decisions in one
  saved-state edit before the wind draw.

## Static site counts

At `5c329429ea`, production game source contains **nine** literal
`clock.saved(` sites including one `get!` macro body. Expanding only that
macro's eleven local calls gives **19** read sites. This excludes indirect
users of `PhysicsStatus`, tests and view accessors. Game has zero direct
`clock.update`, `clock.set_rate` or `clock.set_standalone_rate` calls.
At `eef2e6d97b` the driver in `units/tick_driver.rs` retains four
`clock.saved()` observations across phases. Count them separately from the five timer edit callers above.
All counts describe source sites, independent of runtime frequency.

### Historical baseline at `cf881234a9`

The earlier implementation stored gameplay state in the shared clock.
It had eight direct clock-state lock sites. The original spelling counts
below include local variables named `clock` and exclude macro expansions,
tests, comments and receivers named `self`.

| Method | ee_sim | ee_game |
|---|---:|---:|
| `saved` | 25 | 10 |
| `simulation_snapshot` | 18 | 0 |
| `standalone_snapshot` | 3 | 0 |
| `standalone_time_and_speed` | 3 | 0 |
| `standalone_speed` | 10 | 0 |
| `restored_tick_rate` | 2 | 0 |
| `update` | 12 | 5 |
| `set_rate` | 3 | 1 |
| `set_standalone_rate` | 2 | 0 |
| `presentation_ms` | 4 | 0 |
| `set_presentation_ms` | 0 | 3 |

At that baseline game `physics.rs` contained 24 local `get!` and 38
`set!` invocations, including 31 initialization writes. The two macro
bodies were included in the historical table.

To recheck the current source, exclude test blocks and unrelated types
from these matches.

```sh
rg -n 'observation\.lock\(' crates/ee_sim/src/units/physics_save.rs
rg -n -P '(?<![:\w])(?:get|set)!\(' crates/ee_game/src/physics.rs
rg -n -U '\bclock\s*\.\s*(saved|update|set_rate|set_standalone_rate)\s*\(' crates/ee_game/src -g '*.rs'
rg -n '\.timer\(|clock\.saved\(' crates/ee_sim/src/units/tick_driver.rs
```

## Preserve the read contracts

| Current source | What the caller is entitled to observe |
|---|---|
| `World::saved_physics()`, `SessionClock::saved()` | Current borrowed state or its last committed observation, including ordered daylight even before publication. |
| `snapshot()` via `WorldView::physics` | Only a published live clock. A retained view follows its original session until retirement, even after another header has been installed. |
| `World::simulation_clock()` | Published or explicitly standalone. Includes unit animation, production work, conversion, goal timers, class updates, forest renewal and capture. |
| `World::standalone_physics()`, `World::standalone_time_and_speed()` | Only an explicitly installed standalone rate. Preserve the paired sample for deadlines and wonder timers. |
| `World::unit_clock`, `World::game_time_ms` | An installed header wins, even when its clock is unavailable. Only a missing header permits the standalone fallback. |
| `presentation_ms` | Supplied wall time for sound and media. Keep separate from game time, the saved bytes and RNG. |

A staged game can have valid saved fields and no published clock. Ordinary
`set_physics_rate` updates the standalone multiplier only if standalone mode is already installed.
`set_standalone_rate` opts in. Preserve this distinction across publication changes. `combat/captured.rs:515`, `astar/world_view.rs:303`, `units/rec.rs:265`
and `ai/next_scan.rs:73` use standalone availability to decide which roster
or map is valid. `app/storm_state.rs:45` needs the speed after a draw.
`scenario/round.rs:134` needs the speed after an immediate cinematic
instruction. Reconstructing the original speed from rounded tick length
would change checkpoint continuation.

### Game readers

- Player departure takes time from its existing World edit when physics
  exists. The out-of-sync dump reads both counters and debt alongside
  the continent checksum. The simulation driver's checksum trace reads
  units, timing and AI under one borrow after the game checksum returns.
- Game `rts/physics.rs` checks worker debt outside a simulation edit.
  Game `physics.rs::tick` reads again after input and transfer, and after
  camera callbacks. A stale HUD sample cannot answer those checks.
- Game `sim_driver/ffi.rs` advances audio from game time. Combat and
  projectile capture in `sim_driver/sim_host.rs` and scenario scheduling
  in `gamecpp/scenario_host.rs` need the current step at their own
  boundaries. `gamecpp/records.rs::PhysicsStatus` also supports startup
  and shutdown before or after clock publication.

### Tick boundaries that need fresh samples

1. `TickDriver::admit` retains the data table before the first draw.
   In `World::start_physics_tick`, zero debt returns without drawing.
   Otherwise advance the f32 clock, derive integer game time, publish it,
   and remember the pre-draw game-over flag. Take the draw in this edit
   if `World::draw_before_delivery` succeeds. Otherwise release the borrow,
   deliver pending outputs and retry through `GameWorld::draw_after_delivery`.
   Check the session again after the observer runs. Write mTickRandom, shift
   start times and subtract one from **current** debt. A terminal tick
   consumes the draw and debt but skips active units and completion.
2. Active-unit updates precede the civilization timer. Its notice can
   change the resource check. Preserve the strict warning and expiry
   thresholds and the separate one-shot manufacturing check.
3. Sample daylight and wind inputs together. Commit daylight before the
   wind draw. Wind always draws once, even when weather and daylight are
   disabled. Use the sampled tick time and game time for that wind and
   deadline check. Later storm scheduling can see a new speed.
4. After storm and path callbacks, add the current tick duration to the
   area timer. Dispatch at most one 2000 ms interval. Resample after area
   effects for the 4000 ms shift timer. Keep excess debt. Sample
   `PlayerTick` once at the start of the player sweep after shift work.
5. Sample `EffectTick` after deferred unit notifications, then sample cast
   elapsed time after effects. Finish casts before sampling log time.
   Game logging precedes AI, scenario and victory. Flush pending unit changes
   before updating timing sums and mNumTicksDone. Utility capture at
   `units/uu_note.rs:322` and step capture at `units/player_tick.rs:623`
   must still see the correct pre-completion tick.

## Remaining verification

The tests in `units/physics_save.rs` check reading during an edit,
commands on both sides of the input sample and reuse of two observation
buffers over 64 uncontended edits. Preserve
the pre-draw timestamp seen by RNG observers, retirement visibility and
the staged clock rules. Keep publication and snapshot acquisition out of
worker stop and start acknowledgements.

Run `standalone_clock`, `standalone_daylight`, `standalone_round`,
`physics_replay` and the game physics, trace and RTS message tests.
Compare uninterrupted and restored checkpoint bytes and captures,
including deferred restart, terminal tick debt, unit step numbers,
RNG times, storm scheduling and scenario speed changes.

## Moving the gameplay random stream into World

**Done 2026-12-22**: the generator is a private field of World and `SharedWorld.random` is gone
(sim-no-locks.md, "The random stream"). What follows is the plan and its state before that.

The tick and wind draws now run during their respective World edits when
nothing can observe the boundary. Both still advance the one generator in
`SharedWorld.random`. Its `Arc<RandomStream>` and state mutex remain until
the last caller outside World has migrated. Copying the seed into a second
generator between edits would lose draws or resets made by reentrant code.

A pending output can reseed the generator **before** the next draw. An
observer receives the advanced seed **after** the draw and can draw again.
`World::draw_before_delivery` checks pending outputs first. The stream then
checks for tracing or a test observer while holding the same guard used to
advance the generator. A refusal consumes nothing. The driver releases
World before retrying. `GameWorld::draw_after_delivery` verifies the session
in a new edit, advances the generator there, and delivers diagnostics after
release. A replacement during output delivery cancels the draw. Tests include
`pending_output_can_reseed_before_both_tick_and_wind_draws` in
`ee_sim/tests/physics_replay.rs` and
`a_borrowed_draw_defers_traced_steps_without_changing_the_series` in
`ee_base/src/random/mod.rs`.

Construction, RTS restore and the loading message install their raw seed
through `World::install_gameplay_seed`. This happens as soon as the RTS
seed word arrives, preserving partial loads. The transport holds only a
weak session identity for the startup draw. `World::advance_start_draw`
checks the recipient and advances once. `DrawNotice::deliver` runs after
releasing World and the transport table, before protocol startup. Tests in
`gamecpp/session_objs.rs` cover disconnect from the observer and stale
transport rejection. Tests in `gamecpp/message.rs` cover raw zero and
stale seed delivery.

Direct hits and both live and standalone tracer impacts share
`Recoil::try_apply`. Quiet impacts draw direction and magnitude in the same
edit. If delivery is necessary, retain only the unit key, weak session
identity and any direction already drawn. The first observer may change
the seed for the magnitude. The second observer can replace the world or
reuse the unit address. Tests in `units/cls_status.rs` cover both cases.

Projectile ignition, reload timers, free-unit production, herd ties and
obstacle waits now attempt the draw in the active edit. An interrupted draw
returns a single-use `PendingDraw` containing a weak session identity.
Worker searches, naval waits and conversion attempts also use this when a
capture or facing change has to run first. Committing this draw dispatches
no additional outputs. Existing notices keep their original delivery point.
A reentrant observer requires a session check before resuming.

Heading resets, idle animation and eruption draws use the same ordering.
`GameplayShuffle` keeps only the candidate session's weak identity. Step
aside, resource and exploration searches, and conversion upgrades commit
consecutive quiet swaps in one World edit. A trace splits the sequence
at the observed draw so a seed reset takes effect before the next swap.
The rejected-mine fallback tracks only the first shuffled slot.

The eight remaining callers of `GameWorld::gameplay_random` now commit
draws through World and the stream accessor is gone. Aircraft routing and
citizen production take the quiet path during the decision. Action sequences,
group acknowledgements and construction orders check the original session
when resuming after callbacks. Exploration stops interrupted sparse tile
sampling. Air exploration first chooses a continent and then resolves its
current tiles and session, even if the choice observer replaced the arena.
Direct users of `SharedWorld.random` still need migration.

Remaining ownership work

1. Move gameplay draws into the phases that use their results. Where an
   output can run first, drain it and revalidate the session before the
   edit. Use the split draw and delivery path so tracing and test callbacks
   can run after release.
2. Once no caller can advance a retained handle, put the generator directly
   in World. Publish the seed only where an external reader needs it.
   Preserve raw seed zero on restore and `RandomStream::generate_int`'s
   wrapping bounds and `lrintf` conversion. The low-level generator's
   integer conversion differs near the signed upper limit. Keep independent
   effect streams separate.
