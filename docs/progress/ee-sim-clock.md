# Moving the physics clock into World

The simulation owns `World::timing` at `0fe0635fc2`. The saved words and
exact standalone multiplier move together. A caller with a World borrow
can read `saved_physics()` without acquiring a lock. Most simulation
queries now follow this path, including the ordinary unit clock when
there is no published header. A retained header still reads the session
it was issued for.

At `eef2e6d97b`, World also owns whether the installed clock is live.
`SessionClock::observation` publishes an immutable copy after each
successful edit. An uncontended session alternates between two buffers.
A reader can keep the previous buffer while the worker publishes another
sample. The saved clock, standalone speed, visibility and consumed daylight
cursor travel together. No operation imports that copy as authoritative
state. The four observation mutex sites are gone.

Paths below are relative to `crates/ee_sim/src`, with game paths in
`crates/ee_game/src`. See [the worker audit](ee-sim-clock-ownership.md)
for the lock chains.

## Current external writes

| Access | Entry points and source |
|---|---|
| Live input | `SessionClock::deliver_daylight` records an ordered input per session. The shared clock exposes no general saved-state editor. |
| Exclusive World | Replay uses `World::apply_daylight` in `netmsg/bodies.rs`. Direct `PhysicsTick::begin` in `units/physics_tick.rs` requires a mutable World. |
| Shared observations | `SessionClock::set_presentation_ms` keeps the presentation timestamp outside saved physics. After a detached worker has stopped, `SessionClock::retire_detached` clears its trace and capture visibility. |
| Exclusive World | `units/physics_save.rs` exposes `publish_clock`, `mark_game_started`, `admit_live_batch`, `physics_snapshot` (applies a restart), `install_legacy_physics`, `set_loaded_seed`, `restore_loaded_seed`, `abandon_load` and `retire_clock`. |
| Exclusive World | `units/physics_tick.rs` exposes `set_physics_rate`, `set_standalone_rate`, `admit_timer_rate`, `reset_physics`, `finish_physics_tick` and `take_autosave`. `units/clock_checkpoint.rs` exposes `restore_clock` and `restore_native_clock`. |

## Cutover sequence

1. **Preserve split tick admission.** `units/tick_driver.rs::TickDriver::admit`
   uses `app/active.rs::activate_for_turn`. It advances and publishes game
   time before the random draw, then consumes debt using current fields.
   Quiet draws run in the same edit. Pending outputs, draw observers and
   file tracing require release before the draw and a session check on return.
   Idle ticks draw nothing. An owed terminal tick consumes one draw and
   skips active units. The five timer checks in the driver now borrow
   World and verify the receiving clock on every continuation. Count all
   five calls to the private timer helper when auditing acquisitions.
   Civilization precedes its notice, resources follow it, weather precedes
   the wind draw, area follows paths and shift follows area callbacks.
   Direct and server replays combine the first three checks with the end
   of activation, since no external notice can interrupt those phases.
2. **Keep daylight delivery separate from projection.** Replay applies
   the previous turn's commands after validation and before new input in
   `units/offline_server.rs`. Live game `physics.rs::handle_message`
   submits without taking the frame or clock lock, so toggle (`0x502`)
   cannot block a later network start. Each snap (`0x503`) disables
   daylight before waiting for the writer to project hour 0.35. A scenario
   can restart the cycle during that wait.

   The input cursor advances its generation on a snap and flips the low
   bit on each toggle. Readers apply the difference since the sampled
   cursor to a copy, including paused saves and EECL. A World edit takes
   the current cursor before changing timing. Later commands apply to
   the result. Legacy loading still commits a partial prefix even after
   a failed read. Neither archive format needs the live input cursor.
3. **Preserve worker boundaries.** Game `gamecpp/server.rs::start_physics`
   waits for running. Keep `TimerRestart::submit` independent of World and
   frame locks before acknowledging `0x404`. Take the last sample after
   identity validation in `timing_snapshot_in`. Reset and load commit
   supersede prior samples, including on partial legacy reads. Later samples
   survive. Keep live debt admission before `physics.rs::program_rate`,
   callback and speed sampling outside World, then admit the returned
   frequency only on the receiving session.
4. **Separate publication from writer progress.** A reader holds a
   reference to its original observation while sampling the input cursor,
   then checks that the same observation is current. If a commit crossed
   this interval, the reader retries. Holding the original reference
   prevents its address being reused while checking the observation. Preserve staged visibility,
   standalone capture after retirement and live trace timestamps.
   Reject malformed EECL restores before changing fields, seeds or
   observers.

Exercise `standalone_clock`, `standalone_daylight`, the restart contention
and partial-load tests in game `physics.rs`, and the reentrant draw tests in
`units/physics_tick.rs`. Compare capture order and checkpoint bytes across restores.

## Gameplay RNG ownership

**Done 2026-12-22**: the generator is a private field of World and `SharedWorld.random` is gone
(sim-no-locks.md, "The random stream"). What follows is the plan and its state before that.

The gameplay generator still lives behind `SharedWorld.random`, an
`Arc<RandomStream>` with a mutex in `ee_base/src/random/mod.rs`. A retained
session, a path query or a media setup can still advance the canonical
physics sequence. Removing `GameWorld::gameplay_random` closed one lending
API. The remaining boundary is the field itself and the stream references
passed on by its readers.

### Static audit

These are source expressions across both crates' `src` directories on
this branch. Count each access to the `SharedWorld.random` field once,
including checks, clones, trace setup and reads through named sessions
such as `recipient` and `ctx.assets`. Include debug assertions and capture
paths compiled in normal builds. To repeat the audit, start with
`rg -n -U '\.\s*random\b' crates/ee_{sim,game}/src`, exclude test modules,
test functions and method calls, then classify each receiver by type.
Exclude independent map, music, effects and netmsg generators and
non-RNG fields such as AI flags. A single access can supply many draws.

| Direct field sites | b92e6a3157 | After c113e2ebbc and 17d861abe5 |
|---|---:|---:|
| Simulation seed reads and restores outside game_hooks | 11 | 0 |
| Simulation game_hooks, physics_tick and player_tick | 7 | 8 |
| CP herds (11), controller construction and AI placement | 13 | 13 |
| Unit movement, landing, load, collapse, sea depth, heading helpers and group capture | 8 | 8 |
| Forest regrowth (4) and path search | 5 | 5 |
| Storm creation (3), environment and tick driver | 5 | 5 |
| Scenario execution and offline effects | 4 | 4 |
| Calamities (2), scoring (2) and effect media | 5 | 5 |
| **ee_sim** | **58** | **48** |
| Game checksum dump and civilization requests | 4 | 0 |
| Game physics and RTS seed reads, stats capture (2), world scoring and weather | 6 | 6 |
| **ee_game** | **10** | **6** |

At `d140759095`, the 11 herd and eight unit sites in this table have
moved behind World, leaving 29 simulation and six game sites by the
same definition. This still includes the seed helpers and live game
observers. Collapse no longer retains a separate stream handle.

At the earlier checkpoint above, track 11 additional downstream `.random` field expressions separately.
Six belong to CP placement, player events and AI commands, two to scoring
and one each to collapse, tick dispatch and media setup. This second
measure misses stream parameters and local variables. Also search for
`RandomStream`, `generate`, `generate_int`, `begin_draw`, `set_seed` and
`try_unobserved_draw` before deleting the field.

The two commits centralized raw seed access in `World::gameplay_seed`
and `World::restore_gameplay_seed`. Native samples reuse the exact seed
taken by `ChecksumParts`. The game dump samples the seed with physics and
AI under one borrow. A refused civilization request now carries one
`PendingDraw` across chat delivery. Its original owner performs the draw
after both messages, even if chat already drew. A different owner cannot
consume the draw. These changes still use the shared backing generator.

### Order of migration

1. **Remove the game-facing draw handles.** Give scoring and storm creation
   session-bound simulation operations. Keep the scoring roster snapshot,
   draw sequence and final session check around publication. Return the
   seed with the corresponding stats capture. Inspect the lock context of
   both physics seed readers before changing them. Pass an existing World
   sample to the save path when possible. If a reader must run outside
   World, publish a read-only seed with the relevant commit and verify
   visibility during partial loads. Avoid entering World again while a
   physics record or arena borrow is held. Once the game no longer needs
   the handle, narrow field visibility and migrate integration fixtures.
2. **Convert commands and unit decisions.** Use `World::try_gameplay_draw`
   in the edit that needs the value. If prior outputs or tracing interrupt
   the edit, keep the unit key, pending operation and weak session identity.
   Deliver earlier outputs, then use `PendingDraw::finish` and re-resolve
   the key. A read-only probe must leave unrelated queued outputs for the
   next ordinary dispatch. Preserve the final group-capture draw in
   `ag_sweep`. For recoil, let the direction observer reseed the magnitude
   and add the result to the live roll after the second observer.
3. **Remove long-lived aliases.** Replace the CP placement context's
   stream clone with session identity. Give Lua placement the active
   script command's authority. A weak VM reader must never perform an
   edit. Split herd, scenario and calamity loops at callback boundaries.
   For pathfinding, separate the immutable terrain inputs from the mutable
   draw state. Resume a traced search at its pending chance test without
   repeating earlier costs, captures or visits. Forest attempts draw y
   before x, retry at most eleven times and sample the renewal delay last.
4. **Preserve choices spanning callbacks.** A stale continuation normally
   stops. Air exploration explicitly chooses an area then reads its
   current tiles and recipient again. Storm routes bind each endpoint
   once. The replacement test in `app/storm_creation.rs` expects four
   draws on the original series and three on the alternate. Represent
   replacements in that fixture with two actual owning worlds so a
   selected endpoint can finish through its original owner. Swapping only
   `world.shared` cannot move a World-owned generator. For effect media,
   choose each part before loading it, after releasing catalog locks. An
   explicit object consumes no draw. A random kind consumes one even when
   its list is empty. Preserve that gameplay draw independently of particle
   and jitter streams.
5. **Move the only generator.** Store one private `LcgRandom` directly in
   World. Move the existing trace registration and test observer into
   separate diagnostics with no seed setter or draw method. Replace the
   borrowed stream inside `DrawNotice` with the post-draw seed and the
   diagnostics selected at commit. Deliver outside the edit, before the
   next dependent draw. Test observers can hold a weak store and explicitly
   reenter it. Verify the session after delivery. Never copy the seed out
   for a batch and write it back across a callback. Delete the shared
   gameplay field and its mutex once every draw requires mutable World
   authority. Independent effects, UI and map streams stay separate.

### Compatibility checks

- Preserve the generator's double-precision division before conversion to
  `f32`. Keep raw zero on restore and use the existing wrapping bounds,
  `lrintf` conversion and exclusive-upper-bound correction for gameplay
  integers. Sparse tile sampling uses truncation instead. A failed or
  malformed checkpoint must leave both seed and observers intact.
- Publish admitted game time before the tick draw. Consume the current
  debt and write `mTickRandom` after delivery. No debt means no draw.
  An owed terminal tick still consumes one. Keep the weather draw after
  daylight admission. The storm manager probes rain only below capacity.
  Success consumes a second discarded draw and creates no storm. Only
  settled wind draws a new target. Read speed for the next deadline after
  all observers return.
- Record each committed seed before invoking its observer. Keep the
  strict `game_ms > after_ms` threshold, unpublished clock behavior,
  nested unit labels and trace retirement on shutdown, file failure or
  line limit. A retiring trace can detach only itself. Compare trace
  sequence numbers, seeds, game times and unit IDs across the change.
  Stack addresses may move.
- Exercise `standalone_civ_grant`, clock and native restore tests, tracer
  recoil, storm replacement, sparse cancellation, media teardown and
  `sim_driver/stdio.rs` tracing. Then compare Windows x64 checksum traces,
  save/load continuation and the complete capture matrix across all
  golden seeds. A quiet run alone cannot exercise observer reentry.
