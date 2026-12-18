# Moving the physics clock into World

The simulation owns `World::timing` at `0fe0635fc2`. The saved words and
exact standalone multiplier move together. A caller with a World borrow
can read `saved_physics()` without acquiring a lock. Most simulation
queries now follow this path, including the ordinary unit clock when
there is no published header. A retained header still reads the session
it was issued for.

`SessionClock::observation` holds the last committed copy. Its four lock
sites serialize publication, retirement, retained reads and the commit
that folds pending daylight. An edit begins from the World record. No
operation imports the copy as authoritative state. The remaining lock
can still delay a writer while a retained reader takes its sample.

Paths below are relative to `crates/ee_sim/src`, with game paths in
`crates/ee_game/src`. See [the worker audit](ee-sim-clock-ownership.md)
for the lock chains.

## Current external writes

| Access | Entry points and source |
|---|---|
| Live input | `SessionClock::deliver_daylight` records an ordered input per session. The shared clock exposes no general saved-state editor. |
| Exclusive World | Replay uses `World::apply_daylight` in `netmsg/bodies.rs`. Direct `PhysicsTick::begin` in `units/physics_tick.rs` requires a mutable World. |
| Shared observations | `SessionClock::{publish, retire, set_presentation_ms}` in `units/physics_save.rs`. These control visibility and media time. The presentation timestamp stays outside saved physics. |
| Exclusive World | `units/physics_save.rs` exposes `mark_game_started`, `admit_live_batch`, `physics_snapshot` (applies a restart), `install_legacy_physics`, `set_loaded_seed`, `restore_loaded_seed`, `abandon_load` and `retire_clock`. |
| Exclusive World | `units/physics_tick.rs` exposes `set_physics_rate`, `set_standalone_rate`, `admit_timer_rate`, `reset_physics`, `finish_physics_tick` and `take_autosave`. `units/clock_checkpoint.rs` exposes `restore_clock` and `restore_native_clock`. |

## Cutover sequence

1. **Preserve split tick admission.** `units/tick_driver.rs::TickDriver::admit`
   uses `app/active.rs::activate_for_turn`. It advances and publishes game
   time in one World edit, releases it for the random draw, then consumes
   debt on the same session using the current fields. A draw observer can reenter.
   Idle ticks draw nothing. An owed terminal tick consumes one draw and
   skips active units. The five timer checks in the driver now borrow
   World and verify the receiving clock on every continuation. Count all
   five calls to the private timer helper when auditing acquisitions.
   Civilization precedes its notice, resources follow it, weather precedes
   the wind draw, area follows paths and shift follows area callbacks.
2. **Keep daylight delivery separate from projection.** Replay applies
   the previous turn's commands after validation and before new input in
   `units/offline_server.rs`. Live game `physics.rs::handle_message`
   submits without taking the frame or clock lock, so toggle (`0x502`)
   cannot block a later network start. Each snap (`0x503`) disables
   daylight before waiting for the writer to project hour 0.35. A scenario
   can restart the cycle during that wait.

   The session records whether a snap occurred and the parity of toggles
   since the last snap. A read applies those bits to a copy under the
   existing clock guard, including paused saves and EECL. An edit takes
   prior commands at its empty read or atomic swap. Later inputs apply to
   the result. A partial legacy install replaces the earlier flag with
   the transferred value, even if it came from the pre-I/O sample. No
   extra field enters either archive. When removing the guard, keep
   snapshot publication and input consumption coherent so readers cannot
   pair a pre-edit snapshot with already consumed input.
3. **Preserve worker boundaries.** Game `gamecpp/server.rs::start_physics`
   waits for running. Keep `TimerRestart::submit` independent of World and
   frame locks before acknowledging `0x404`. Take the last sample after
   identity validation in `timing_snapshot_in`. Reset and load commit
   supersede prior samples, including on partial legacy reads. Later samples
   survive. Keep live debt admission before `physics.rs::program_rate`,
   callback and speed sampling outside World, then admit the returned
   frequency only on the receiving session.
4. **Separate publication from writer progress.** Before removing the
   observation mutex, verify that a retained reader cannot combine an
   older clock with a consumed daylight command. The same rule applies
   to capture observers running during a draw. Preserve staged visibility,
   standalone capture after retirement and live trace timestamps.
   Reject malformed EECL restores before changing fields, seeds or
   observers.

Exercise `standalone_clock`, `standalone_daylight`, the restart contention
and partial-load tests in game `physics.rs`, and the reentrant draw tests in
`units/physics_tick.rs`. Compare capture order and checkpoint bytes before
removing the old path.
