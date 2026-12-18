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
