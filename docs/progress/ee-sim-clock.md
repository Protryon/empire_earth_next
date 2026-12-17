# Moving the physics clock into World

At `2b01a531a7`, `units/physics_save.rs` has eight direct
`self.state.lock()` sites around one `Mutex<ClockState>` per session. Move
`saved` and the exact `standalone_speed` together into `World`. Retained
views need a read-only observation of their original session. Paths below
are relative to `crates/ee_sim/src`, with game paths in `crates/ee_game/src`.
See [the worker audit](ee-sim-clock-ownership.md) for the lock chains.

## Current external writes

| Access | Entry points and source |
|---|---|
| Shared saved state | `SessionClock::apply_daylight` in `netmsg/bodies.rs` and `PhysicsTick::begin(&SharedWorld, …)` in `units/physics_tick.rs`. The general `SessionClock::update` is crate-private. |
| Shared observations | `SessionClock::{publish, retire, set_presentation_ms}` in `units/physics_save.rs`. These control visibility and media time. The presentation timestamp stays outside saved physics. |
| Exclusive World | `units/physics_save.rs` exposes `mark_game_started`, `admit_live_batch`, `physics_snapshot` (applies a restart), `install_legacy_physics`, `set_loaded_seed`, `restore_loaded_seed`, `abandon_load` and `retire_clock`. |
| Exclusive World | `units/physics_tick.rs` exposes `set_physics_rate`, `set_standalone_rate`, `admit_timer_rate`, `reset_physics`, `finish_physics_tick` and `take_autosave`. `units/clock_checkpoint.rs` exposes `restore_clock` and `restore_native_clock`. |

## Cutover sequence

1. **Split tick admission.** In `units/tick_driver.rs::TickDriver::admit`,
   retain the table and session identity. Advance and publish game time in
   one World edit, release it for the random draw, then consume debt on
   that same session using the current fields. A draw observer can reenter.
   Idle ticks draw nothing. An owed terminal tick consumes one draw and
   skips active units. Move the five subsequent shared edits into their
   receiving phases. Keep civilization before its notice, resources after
   it, weather before the wind draw, area after paths and shift after area
   callbacks. Recheck identity after reentry to protect a replacement.
2. **Separate daylight delivery from projection.** Start with replay.
   In `units/offline_server.rs`, after validating the turn, apply the prior
   step's ordered commands under a World borrow before playing new input.
   Live game `physics.rs::handle_message` needs a separate ordering test.
   Toggle (`0x502`) must allow a following start to run while the network
   sender holds send locks. Snap (`0x503`) disables daylight before waiting
   for the writer to project hour 0.35. A scenario can re-enable daylight
   during that wait. Before removing synchronous delivery, prove an ordered
   per-session input handoff across scenario edits, capture, save and load.
   Draining only at tick entry misses paused saves and startup.
3. **Preserve worker boundaries.** Game `gamecpp/server.rs::start_physics`
   waits for running. Keep `TimerRestart::submit` independent of World and
   frame locks before acknowledging `0x404`. Take the last sample after
   identity validation in `timing_snapshot_in`. Reset and load commit
   supersede prior samples, including on partial legacy reads. Later samples
   survive. Keep live debt admission before `physics.rs::program_rate`,
   callback and speed sampling outside World, then admit the returned
   frequency only on the receiving session.
4. **Remove the mutex.** Route simulation reads through borrowed state.
   Publish coherent snapshots for retained readers at committed phase
   boundaries, including before draws. Preserve staged visibility,
   standalone capture after retirement and live trace timestamps.
   Reject malformed EECL restores before changing fields, seeds or
   observers. Remove shared saved-state mutators and the old lock together.

Exercise `standalone_clock`, `standalone_daylight`, the restart contention
and partial-load tests in game `physics.rs`, and the reentrant draw tests in
`units/physics_tick.rs`. Compare capture order and checkpoint bytes before
removing the old path.
