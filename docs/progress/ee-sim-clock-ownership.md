# Physics clock ownership

Source audit at `cf881234a9`. Paths are relative to `crates/ee_sim/src` unless
marked game (`crates/ee_game/src`) or base (`crates/ee_base/src`).

**Goal** — One plain `EeUnitsPhysicsSaved` and `Option<f32>` standalone speed
per `World`. Only a mutable borrow of that world can change them. The game
supplies ordered inputs and observes committed values. A renderer, capture
sink or retained world view must have no way to mutate physics.

## Worker gate audit at `b3bc4c772b`

The physics queue originally had three timer commands. The UI's stop poll waits
for `0x402`, which does not change the rate. No production sender of
physics `0x403` was found. Graphics resume and editor messages with
the same number go to different queues.

| Physics message | Production sources | Worker responsibility |
|---|---|---|
| Stop `0x402` | Game `screens/ui_game.rs::stop_physics`, the Return to Editor posts in `screens/game_calls*.rs`, and `gamecpp/startup.rs::stop_physics_timer` | Stop and clear the timer, clear worker counters, then acknowledge |
| Stop and reset `0x403` | Handler and tests only in the audited tree | Same stop sequence with the default rate delivered before acknowledgement and no timer restart |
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

**Restart input at `e4a74c36d0` plus this change.** The game now samples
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

**Retired physics command at `034d263ec5` plus this change.** The
`0x50c` handler only wrote `mLD4` and `mBE7`. A repository-wide search for
`0x50c`, `0x050c`, decimal `1292`, both field names and the physics
post/handler names found no live sender or gameplay reader. Tracing
`O::ThreadPost`, `ee_physics_post`, `msg_direct::physics_post`, screen
forwarders and direct worker-thread posts confirmed their inputs.
The matching music-volume ID and editor output belong to UI controls.
Keep both saved fields in EECL v1. The standalone clock restore test
round-trips non-default values for both.

**Retired timer reset at `cd4de582b8` plus this change.** A second audit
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

**Remaining cutover work.** The UI editor and startup stop polls precede
their explicit world replacement locks. Keep those waits outside the
gate. Keep the held-writer regression for both stop and start.

**Ordered rate input at `b57abe1fe2` plus this change.** The RTS timer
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
The saved record itself remains inside the simulation's shared clock.
Neither stop nor start waits on this operation.

## Saved clock writers after `5e7de41e92`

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
view's clock observation must match. Cycle edits still check publication
inside the clock guard. A zero admitted frequency still changes the
header multiplier without modifying saved timing.

There are no production calls to the general saved-clock edit closure
in `ee_game/src`. **Daylight remains a synchronous shared mutation.**
Game `physics.rs::apply_daylight` supplies a typed command to the same
simulation transition as offline replay. Toggle (`0x502`) must take
effect before a later load, scenario command or timer acknowledgement.
A communications tick can dispatch a lobby input followed by StartGame
while the network caller holds send locks. Waiting on the frame gate
for toggle can therefore block the subsequent start acknowledgement.
Snap (`0x503`) first disables the cycle, then acquires the frame writer
to project hour 0.35. Concurrent scenario startup can restart the cycle
between these events. Moving the flag edit inside the writer would
erase that restart. A future handoff must serialize commands with
startup effects and their captures, saves and partial loads, in addition
to normal tick entry. A parity flag consumed only at tick time cannot
preserve these observations.

## Cutover status at round 222

The saved record still lives in `SessionClock`. Eight direct clock-state
mutex acquisitions remain in `physics_save.rs`. The EECL codec reads
plain clock fields under the existing guard and validates timing before
publishing a restored state. Rejection leaves both the clock and capture
step unchanged.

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
  after the last creation. The saved-state writers in the driver, game,
  scenario, commands and checkpoint paths remain to migrate together.

## Original ownership audit

`app/capture.rs:121` gives `Recording` an `Arc<SessionClock>`.
`world/game_hooks.rs:78–85` clones the environment's calamity recording
and its clock into `SharedWorld`. The live physics object stores this
session. `PublishedWorld` and `WorldView` retain or borrow its clock
(`world/view.rs:1497–1509`). The session also gives a clock to
`PhysicsTick` and forest `Regrowth`. Consequently a recording, a view and
a gameplay continuation can all reach the same mutable record.

There are **eight direct clock-state mutex acquisitions**. Seven are in
`units/physics_save.rs` at 91, 99, 105, 115, 134, 145 and 159 for publication,
retirement, raw reads, simulation reads, standalone reads, paired time and
speed reads, and edits. The eighth is in `units/clock_checkpoint.rs:26` for
both snapshot and restore. Most reads fan into these sites. The pending
multiplayer seed already belongs to `World` and is consumed inside the
first repair edit (`world/load_queue.rs`). Keep that ownership.

### Static baseline

Source sites, independent of runtime frequency. The table counts explicit
`clock.method(` tokens in production Rust under each crate's `src`, including
local bindings named `clock`, with whitespace allowed around dots. It excludes
tests, comments, `self.method`, macro expansions, optional chaining and
other receiver names. Recheck matches for test-only blocks and unrelated
types before comparing revisions. These are selected spelling counts,
not a whole-program call graph.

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

Count game `physics.rs` separately for its two macro bodies at 455–465.
There are **24** local `get!` and **38** local `set!` invocations, including
31 initialization writes. The two bodies are already in the table. In
`units/physics_tick.rs` four `self.update` calls and one `self.update_rate`
also bypass the spelling filter. In `world/view.rs` the optional clock in
`physics()` feeds `game_time()`, `tick_ms()` and many indirect consumers.
Six direct `unit_clock()` calls in simulation use another path. Count those
callers separately when prioritizing work.

```sh
rg -n 'state\.lock\(' crates/ee_sim/src/units/{physics_save,clock_checkpoint}.rs
rg -n -P '(?<![:\w])(?:get|set)!\(' crates/ee_game/src/physics.rs
rg -n -U '\bclock\s*\.\s*(saved|simulation_snapshot|standalone_snapshot|standalone_speed|standalone_time_and_speed|restored_tick_rate|update|set_rate|set_standalone_rate|presentation_ms|set_presentation_ms)\s*\(' crates/{ee_sim,ee_game}/src -g '*.rs'
```

## Preserve the read contracts

| Current source | What the caller is entitled to observe |
|---|---|
| `saved()` | Raw saved fields even before publication. Used by setup, load/save, tick admission, checksums, AI, statistics, game-over and standalone scheduling. |
| `snapshot()` via `WorldView::physics` | Only a published live clock. A retained view follows its original session until retirement, even after another header has been installed. |
| `simulation_snapshot()` | Published or explicitly standalone. Includes unit animation, production work, conversion, goal timers, class updates, forest renewal and capture. |
| `standalone_snapshot()`, `standalone_time_and_speed()` | Only an explicitly installed standalone rate. Preserve the paired sample for deadlines and wonder timers. |
| `World::unit_clock`, `World::game_time_ms` | An installed header wins, even when its clock is unavailable. Only a missing header permits the standalone fallback. |
| `presentation_ms` | Supplied wall time for sound and media. Keep separate from game time, the saved bytes and RNG. |

A staged game can have valid saved fields and no published clock. Ordinary
`set_rate` updates the multiplier only if standalone mode is already installed.
`set_standalone_rate` opts in. Keep this distinction even after removing the
mutex. `combat/captured.rs:515`, `astar/world_view.rs:305`, `units/rec.rs:265`
and `ai/next_scan.rs:73` use standalone availability to decide which roster
or map is valid. `app/storm_state.rs:45` needs the speed after a draw.
`scenario/round.rs:133` needs the speed after an immediate cinematic
instruction. Reconstructing the original speed from rounded tick length
would change checkpoint continuation.

### Reader migration targets

- Start with readers already holding World. Examples include
  `units/sync_checksum.rs:62` (mCurrentTick), `units/ucp_people.rs:180,248,510,869`
  (work and conversion), `units/uc_anim.rs:364,492` (animation) and
  `combat/goal_heal.rs:245` (healing). These require no additional acquisition.
- Audit AI and scenario sampling at `ai/next_game.rs:481`,
  `ai/next_scan.rs:73,103`, `ai/next_trace.rs:821`, `ai/units_bind.rs:231`,
  `scenario/area.rs:251`, `scenario/round.rs:133,187` and
  `scenario/world_views.rs:139,1752–1753`. The latter deliberately uses
  the retained view's clock for live attack timing.
- Game `sim_driver/ffi.rs:127` advances audio from game time.
  `sim_driver/dump.rs:95,358` and `sim_driver/sim_host.rs:135,411` need
  copies at their specific diagnostic boundaries. `rts/physics.rs:181`
  reads debt via `gamecpp/records.rs` to decide whether to step again.
  These consumers cannot all use a delayed HUD sample.

## Writers and ordering

| Actor | Edit and callback boundary |
|---|---|
| Game startup, reset and teardown | Game `physics.rs` initializes the record and HUD, clears queues and calls RTS speed setup. Game `gamecpp/startup.rs:566` publishes after installing the worker. `gamecpp/world.rs:990` sets game-started and resets autosave. Retire only after worker drain. `World::clear` currently cancels pending load work without replacing the session clock. |
| Worker messages and control | Game `physics.rs:949–986,1394` handles daylight, start times, init and delayed fields. Game `rts/physics.rs:490–524` reprograms the host timer on change and always updates timing, even for unchanged speed. Keep timer state and communication debt distinct from saved tick debt. |
| Loading and checkpoints | Game `physics.rs:590–620` validates identity, cancels any old seed, copies the saved record, releases access for RTS I/O, then applies even a partially read record and updates the HUD. Only a complete counter block arms the seed. `world/load_queue.rs:137` can subsequently repair tick and seed together. `tech/area_checkpoint.rs:275` restores the area accumulator. EECL restore validates before any edit and rejects publication, repairs or a pending seed. |
| Input | Live `physics.rs:1212–1284` computes requested checksums before installing tick debt and applying speed, then executes commands. `units/offline_server.rs` repairs before validating a batch and drains prior daylight commands before accepting new inputs. `netmsg/replay.rs:113–116` installs debt and rate even for an empty batch. `netmsg/accepted.rs:111` clears mF84. |
| Daylight and speed | `netmsg/bodies.rs:110–127,1231–1240` applies toggles, snaps and speed commands. Snap stops daylight and returns hour 0.35 without resetting the accumulator. Game `gamecpp/app_direct.rs:121` also updates header speed. `scenario/player_effects.rs:102–108,214–220` can write through a retained session or view. `scenario/offline_effect.rs:836` and `scenario/cinematic.rs:204–207` change standalone state. |
| Completion | `units/game_over.rs:537` sets game-over. `units/tick_driver.rs:305–311` flushes pending active changes before completing the tick. Game `physics.rs:1157–1183` then clears game-started, handles blinking, and increments server autosave by the RTS timer interval. Cinematic and dialog state can postpone autosave. |

### Tick boundaries that need fresh samples

1. `TickDriver::admit` retains the data table before the first draw.
   In `units/physics_tick.rs:47–65`, zero debt returns without drawing.
   Otherwise advance the f32 clock, derive integer game time, publish it,
   and remember the pre-draw game-over flag. Release the borrow for
   `random.generate()`. Resume on the same owner to write mTickRandom,
   shift start times and subtract one from **current** debt. A terminal
   tick consumes the draw and debt but skips active units and completion.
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

## Migration sequence

1. **Separate readers by purpose.** Extract plain clock operations with
   explicit saved fields and mode. Move calculations out of lock closures,
   preserving f32 operation order, `lrintf`, wrapping counters and strict
   cutoffs. Add tests of raw, staged, retired, published and installed
   standalone reads. Keep one authoritative store during this preparation.
2. **Provide read-only observations.** Build a game-owned render sample
   from an admitted `EffectTick`, wind, viewer and both speeds, matching
   game `gamecpp/fx_world.rs:69`. Supply a fresh sample to effect creation
   outside the tick. Keep frame consumers on a frozen copy. Keep retained
   live views bound to their session's publication, with retirement
   invalidating that publication. An end-of-frame snapshot alone cannot
   serve simulation callbacks. Replace game `gamecpp/records.rs:700–705`
   readers by purpose, including RTS debt, game logs, UI, scenario timing
   and dumps. UI `HUD_CLOCK` is already a separate f32 observation.
3. **Detach recording and trace.** Pass the sampled step number into
   recording calls that run without an arena borrow. Remove the clock
   from `Recording`. Keep base `random/trace.rs` observing a weak
   `PublishedTime` with the same publish, retire and strict threshold
   behavior. Publish game milliseconds before the RNG draw. Neither the
   observer nor the renderer should acquire World or write saved state.
4. **Resolve the worker gate before changing writers.** Game
   `rts/physics.rs:564–635` dispatches messages outside the tick's writer
   scope. The unused StopAndReset command was retired after the
   worker gate audit above. `sim_world.rs::WorldScope::with_current` explicitly
   permits a records-only view there. Taking a new World lock synchronously
   in that path risks deadlock. Separate host timer acknowledgement from
   the ordered rate input. Apply the captured rate and speed at the next
   safe ownership boundary before any dependent read, including save,
   checksum, idle control processing and another command. Test reset
   while the UI holds the gate, with and without an owed tick.
5. **Thread borrows and switch ownership together.** Have existing
   borrowed command, area, scenario, victory and setup phases edit
   `&mut World`. Pass small copied timing inputs to gameplay readers.
   `astar/cm_world.rs::Regrowth` can read the world in begin and again after
   the last creation. Replace the retained clock in `PhysicsTick` with
   copied phase results. Keep admission and wind draws between borrows.
   Combine edits with adjacent work only when no callback or publication
   separates them. Move the saved record and multiplier into World, remove
   the shared write API and update EECL, EEMA and legacy callers in this
   cutover. Keep the byte formats and partial-read behavior unchanged.
6. **Verify and recount.** Check `standalone_clock`, `standalone_round`,
   `physics_replay` and the game physics, trace and RTS message tests.
   Exercise two owners, a staged replacement, a retained view, reentrant
   rate changes at both draws, terminal debt, and a save during an idle
   batch. Compare uninterrupted and restored checkpoints and captures,
   including unit step ticks, RNG times, storms and scenario speed changes.
   Recount direct and indirect sites. Success requires zero shared writes
   to saved state and zero gameplay reads from render or trace snapshots.
