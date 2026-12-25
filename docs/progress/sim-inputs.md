# Simulation input audit

See [One authoritative simulation tick](ee-sim-deterministic-engine.md) for the current migration order and completion criteria.

For the latest baseline, World access counts and verification commands, start with the [ee_sim handoff](ee-sim-handoff.md).

This audit tracks production `ee_sim` inputs through round 282. Recheck with `python3 -I tools/port/sim_globals.py --list`. Replay checks are separate.

[Calamity inputs](ee-sim-calamity-boundary.md) include the issuing class
snapshot, player, caster and target generations, location and elapsed tick.
The simulation samples the caster's player and technology tree at spell
start. It samples the target part again for special attack on update.
Line of sight uses the loaded bonus and lifetime and the caster's live
health at stop. An already repaired cast resumes without repeating payment
or applying a second sight bonus. Morale uses the saved delay, duration, sign and applied flag.
Logic bomb uses independent unsigned mark and disable thresholds and saved
completion flags. Its placement reads the terrain height at the cast point
and the live target position and model radius at disable. Restore must
preserve the disabled state without replaying a completed action. Cloak, drop, teleport and
time warp need terrain, region membership, unit occupancy and stored
positions. Area updates consume loaded templates. The six contagion
orders use saved infection links, tile order and immunity flags. Disasters
need the live variant, class delays and speeds, ordered victims and the
same session RNG as weather. Camera motion and asset setup are local.
AI startup obtains the map seed from the world. Legacy capture addresses
are meaningful only inside one live session.

## Intended boundary

Given the same initial state and ordered inputs, two independent `ee_sim` worlds should produce the same gameplay state and ordered events after each tick. A standalone runner should be able to drive either world without installing `ee_game`, a renderer or a process-wide service. This is the target. The current game still supplies published records, an output sink and the outer simulation loop.

| Concern | Game or standalone runner | Simulation |
| --- | --- | --- |
| Setup | Resolve rules, map inputs, scripts, content versions, options and seeds | Build world-owned records and initialize deterministic random streams |
| Tick | Supply a tick index, elapsed simulation time, and the ordered commands and external responses for that tick | Apply rules and advance the world in a stable order |
| Presentation | Consume events, manage media and decide when to draw or play sounds | Describe what happened using stable IDs and values |
| Persistence and checks | Choose files, sinks, retry policy and exit status | Encode and restore state, emit records and report mismatches |

Keep a decision in the simulation when it affects a future gameplay tick. Move device access, file discovery and application policy to the caller. When a game callback supplies a gameplay value, make that value a replayable input or compute it from world data. Replacing a global with a callback that reads the same global still leaves an implicit input.

Unit steps resolve saved and retained identities within the caller's edit.
Preserve the ordering of capture, release and callback delivery. A callback
can replace a unit before the continuation resumes. A standalone runner
can buffer events until tick end. Every continuation must make progress
with an undrained output queue.

## Match inputs through round 282

For observed gameplay draws, preserve the order of earlier outputs, seed
advancement, observation and resumption. A read-only probe leaves queued
outputs alone. A callback can replace the session even when the next unit
has the same key. Reject a stale draw before applying its result. A goal
location callback instead resumes against the current goal.

The startup path supplies the archive source. A campaign save still has
scenario options, so the options alone cannot decide whether to start a
fresh strategy. Restore the stored script for a saved game. Preserve the
absence of a unit controller for an inactive computer that has never
started. Seek the input tape by the saved count of completed physics ticks.
The campaign clock can start at a nonzero offset.

A portable save carries the selected model for each player upgrade. The
catalog supplies animation timings. Idle transitions consume gameplay
randomness, so the selected timing data is a simulation input even in a
headless run.

The [native runner](ee-sim-native-replay.md) takes matching game data,
a save and its ordered input tape. The saved local seat determines which
player receives local actions. Batches with no physics still carry commands.
The standalone replay consumes them without advancing the physics clock.

Pass table snapshots with the admitted turn and controller. Preserve
the manufacturing delay if an RNG trace replaces the database. Install
the native multiplayer clock before player setup queues fixups. Stage
all owner chains and actions before resolving references. Keep pending
fixups private until the rest of the archive can be installed.

Stage roster records with the compiled class, research, civilization,
behavior and script inputs. Preserve initial upgrade level one and retain
pending goal IDs for the link pass. Sample unit timing during the initial
sweep and read the completion clock only for capture. Keep icon lifetime
and counter changes at the corresponding simulation list position.

The content provider supplies named unit scripts, family and unit-set
tables, behaviors, upgrades and world constants. Reject unresolved or
cyclic links and enforce the same expansion limits in either row order.
A scripted command borrows only from its original session. Preserve
the position of each observed random draw relative to gameplay edits.

Validate the saved player chunk with the exact compiled object and
technology catalogs and AI manifest. Reject trailing records and unknown
controllers. Validate batch fields before consuming pending daylight.
Outstanding debt after repairs takes precedence over incoming batch errors.
Sample installed strategy time with the current session before each Lua
dispatch.

Daylight commands arrive as ordered session inputs without waiting for
the frame lock. Read the latest committed clock with pending commands
applied. Only World consumes them. Preserve the point of delivery of each
snap even when a later toggle changes the flag. For tick admission reject
a replacement session after a random observer returns.

Use the receiving World to set physics rates. Keep the random stream
from the admitting session across callbacks. Native path replay requires
the saved manager history, terrain repairs, clock and weather schedule.
Only retain forest patches wholly within the repaired subsector.

Only the session owner can admit a tick. Supply the recording from that
same session to unit updates. The standalone patrol case checkpoints both
directions after movement begins. Continue to reject gate-dependent routes
when the saved inputs cannot establish the gate owner.

The game submits the timer sample before acknowledging start. Keep that
sample local to its session. Draw storm, herd and quake randomness from
the admitting stream. Drawing a selected unit must leave the saved icon
phase and region unchanged.

Preserve diamond terrain gaps and the order of the native routing cells.
A farm preview must leave serialized geometry alone. Decode cinematic exit
before game dispatch and resolve the manager on the admitting session.

Restore the land physics and registered script before advancing a patrol.
Keep route point order, current goal, direction and both group and member
links. Preserve the initial angle, growth and color motion of scenario units
without rerolling. Drain outstanding placement and registration work before
saving. Select editor terrain by session identity. Aircraft departure needs
the script and class data, and the simulation applies the ownership change.

Tick admission and the one-shot start notification use shared saved-state
operations. Compare the clock bytes across restore before and after the
first completed tick. The map includes live sight references. Parent and
child transport manifests must agree in both directions and form an acyclic
graph. Volcano jitter, impact and wall draws leave saved effect state alone.
Earthquake growth samples space on the step even when hidden.

Replay command admission, daylight edits and clock resets now use simulation
operations. Shared map dimensions and edge calculations also apply to the
standalone terrain fixture. Recoil and aircraft choices no longer store RNG
streams. Icon frames reuse their texture, but fallback media selection during
setup still consumes physics randomness and remains a boundary to audit.

* Restore AI home placement, danger fields, active attack orders and the
  last-attacker hold together. Check component digests on each tick.
* Use terrain edges from the loaded mesh. Preserve holes in path IDs and
  the distinction between straight neighbors and diagonal corner links.
  Transport landing also needs the continent grid.
* A replay header installs speed and debt in one clock edit. A live timer
  change can run callbacks between debt installation and input reads.
  Follow [clock ownership](ee-sim-clock-ownership.md) for publication and
  reset ordering.

* Keep the received multiplayer seed on the destination World until
  the first repair. Retiring the clock or abandoning a load clears it.
  Install a complete path section and register its repair together.
* Set the standalone rate and install the map and seats before applying
  gameplay orders. Published roster slots take precedence when present.
  Replay scripts must use the same permissions, catalog and controller
  records. Test spawning requires explicit opt-in.

* Supply weather, cinematic state, roster and accepted commands in order.
  Restore the pending shift, unit arena, group path phases and production
  clocks with the match. Restored paid orders must not charge again.
* Check both complete match bytes and the live lockstep checksum each
  turn and immediately across restores. Compare ordered effects separately
  from when the presentation consumer drains them. Group recall must
  resolve the restored worker even when receiver handles differ.
* Decode saved groups and area effects before borrowing the destination.
  Queue complete records on its first-tick repair list. Discard both
  repair phases on aborted loads.

* EERS version 3 preserves player modifiers separately from technology
  definitions. Do not apply a saved technology bonus twice on installation.
  Seats without modifiers retain their previous encoding.
* EERN version 4 preserves consumed timer flags across pending cinematic
  exit. Only use the extra section when a consumed timer is still present.
  Restore exploration progress and booked unload tiles before the next
  order runs. A fresh search could choose another destination.
* Each supplied message field must identify a command in the admitted
  batch. Reject additional fields before consuming daylight or tick debt.

* Save the outstanding dialog ID and sequence with the scenario manager.
  Record a completion with its pause bit before the batch. Keep the ID
  stable across restoration. An old receipt cannot consume a new message.
* Restore the original AI seed before opening Lua modules. Preserve keyed
  group search results and their queue positions with land and weather
  work. A unit archive alone cannot carry these requests.

* Begin fresh AI seats with installed match options, civilization choices and difficulty. Do not apply first-turn bonuses during restore.
* Keep active selection order and group membership, including pending promotion aliases and final release holds. Save the order of each list independently.
* Supply scenario tick rate and processed commands explicitly. Camera progress belongs to the presentation side of the diagnostic record. Graphic placement still evaluates objects and draws from the session random stream even when presentation is absent.

* Use the admitted simulation clock for effects and repair the first tick before consuming orders. Save the full unit roster in the two-seat replay. Compare transient storm changes separately from the archive.
* Resume passenger and carrier links together, including occupied slots and off-map lists. A pending boarding order still needs its live target. Transfers, build, repair and gathering resume from saved state.
* Chat, fades and local flares leave the simulation as ordered presentation data. Keep the captured media definitions and storm creation inputs in the issuing session.

* Install the appropriate class, placement and player tables for land creation and transfer. Restoring a gatherer requires consistent claim counts and separate resource and storage links.

* The two interleaved servers receive identical ordered input batches. Compare
  complete archives after each tick, including the final victory. Reload
  one server from its own saves at ticks 8, 12, 24, 1,027 and 3,072.

* Restore matching content, roster, map and units before resuming the turn. An issued location order can request its own route. For attacks, keep the target identity, queue aliases and attacker counts together. Sound device availability cannot change a saved upgrade link.

* Route destinations, pending waypoints, worker commands and motion belong to the unit archive. Supply the matching unit definitions when installing it. Verify the complete archive after each fresh process, including the final tick.

* Preserve the collision settings and sampled period with the server turn. Restore the player lists, active order and pending holds before loading effects. A destination with no region grid can still walk its installed terrain.

* Save the complete placed roster alongside an occupied map. Bind the player lists before the turn. Run the Lua memory callbacks after releasing the world borrow.

* Preserve spatial traversal order independently of arena handles. Install player identities and terrain before the unit archive. Bind live effects only after their target units exist.

* Restore roster and unit identities before the server turn, then the scenario and AI schedule. Keep future input and reply tapes and credentials outside saved state.

* Save a turn only at a drained output boundary. Installed weather owns the shared route queue. Rebind the destination manager and install targets before restoring casts and flights.

* Install terrain before validating sampled danger fields. Save the exact command batch, shift timer, speed and random streams. Restore the clock before queueing first-tick repairs.

* Supply approved civilization grants and per-message local fields with
  the batch. Install the exact animation frame mapping, mount chains and
  targeting bounds. Restore projectiles against the new unit generations.

* Install the match terrain and unit groups before advancing a standalone
  player sweep. Restore units before resolving projectile and class links.
  Keep camera state local when saving earthquake effects.

* Advance the server once per admitted turn. Pass no new batch while it owes
  ticks. Save the cursor with pending daylight commands and retain time of
  day, yaw, weather, scenario state and the remaining input tape.

* Supply the tick rate and install the simulation clock before playing a batch.
  Carry the replay cursor alongside the physics checkpoint. It tracks processed
  messages and fast selections per seat, even when no live header is published.

* Set the standalone rate before the first path or timer query. Reapply
  the exact multiplier after loading. A rounded tick interval cannot recover
  the original multiplier. Keep the normal live clock unpublished during
  staging.

* Declare the variant row, including zero, when installing standalone game
  data. A published header takes precedence while a new roster is staged.
* Supply the weather deadline, manager, installed terrain and path graph.
  Carry Outcome::next_weather forward after a successful offline tick.
* Pass explicit population rules and continent data for the conditions
  that require them. Advance AI before processing due scenario effects.
  A resource grant affects the next strategy turn.

* Supply scenario manager bytes with the load source. Saved games keep
  pending effects. Scenario starts discard them. Keep the local seat,
  difficulty, speed and cinematic state with the restored session.
* Restore AI script state and accepted reply bytes together. Install the
  same epoch limits, game variant data, map and players before strategy
  decisions. Polling time and profiling durations are diagnostic only.

* Finish queued world, area and terrain repairs before consuming commands.
  Abandoning a load discards the destination clock's pending RNG seed too.
  The fixture passes saved words and collision inputs to a fresh process.
  Its fixed setup supplies the same data and class definitions on both sides.
* Restore AI turn, sequence, catalog and accepted answers from the session
  checkpoint. Supply client configuration separately.

* Weather consumes the installed manager, enabled state, deadline, wind
  and retained storms in reverse order. Carry the returned schedule to
  the next tick. Restore the geometry and archive identity even when
  visual effects are absent. The game still reads legacy effect chunks.
  For standalone weather without game publication, explicitly provide
  the clock rate and speed on initial setup and after restoration.
* Supply the AI script catalog, resolved civilization files, map seed
  and accepted replies with the correct turn. Lua unit bindings depend on
  a live store. A closed or replaced session cannot resume another turn.
* Supply scenario difficulty, speed, clock and logical dialog completions.
  Offline cinematic speed recovery derives the base rate from the saved
  tick frequency and previous speed. Audio, camera progress and game-only
  diagnostic checksums do not form part of the offline gameplay oracle.
* Preserve tick count, speed divisor, input count, directed slot, sender,
  message type, selection ID and ordered payloads. Selection logging comes
  after execution. Normal command logging precedes execution. Replay must
  distinguish a decoded removal request from an accepted player departure.
  Re-read membership after adding each unit. A selection callback can
  change the saved group or the current selection ID before the next edit.
* Record stance sender slot and target player ID separately. For upgrades
  resolve the live unit owner at execution. A dead target cannot charge the
  player. For cargo keep the addressed part ID across placement and ignore
  stale failure output if that part has since been replaced. For a deletion
  apply any quoted refund before killing the unit.
* For storm routing supply the last player slot and continent record.
  Preserve the random draw order for missing towns and snow terrain.
  The scenario area cache uses the session tick and installed terrain.
* Gate construction uses the record player even when the sender differs.
  Epoch progression resolves the sender's current tree. Timer expiry locks
  the eligible roster after notification. Improvement cancellation counts
  waiting entries again for each matching live selected unit, so it can
  remove a waiting entry before stopping a running one.
* Apply the restored seed and pending terrain before the first command.
  The live host consumes its saved seed before draining deferred edits.
  A standalone replay uses the queue's clock and seed edit. Do not apply
  both to a single restore. Drain both phases before advancing the clock.

## Rendering plan

Keep renderer reads short while separating gameplay decisions from presentation. Measure lock wait times and identify the fields each render pass needs before choosing the snapshot layout. The proposed next step is to publish an immutable subset at a completed tick, keyed by stable IDs. Keep interpolation and frame pacing in the renderer. A skipped or delayed frame must leave the next simulation tick unchanged. Compare state and events with rendering disabled and with frames consumed at different rates. This snapshot path is planned work.

## Immediate answers in round 76

All six immediate reply reads identified in round 75 have been removed.
This count covers explicit reply slots in the output path. It does not
count the effects of a game callback that reenters the simulation.

| Former reply | Current contract |
| --- | --- |
| [AI submission](../../crates/ee_sim/src/ai/llm.rs) | Session availability gates submission. The host supplies an answer or cancellation on an AI turn. |
| [Retained effect](../../crates/ee_sim/src/world/effects.rs) | Admission and handle reservation precede presentation. |
| [Graphic media](../../crates/ee_sim/src/geom/graphic_store.rs) | Queue media changes. For a saved model, the host supplies the frame count or failure explicitly. |
| [Sound media](../../crates/ee_sim/src/units/players/upgrade_media.rs) | Queue media changes. Apply a load failure to its originating upgrade slot only. |
| [Referenced sound](../../crates/ee_sim/src/units/unit/audio.rs) | The simulation assigns a logical voice ID and tracks holders. |
| [Voice state](../../crates/ee_sim/src/units/unit/audio.rs) | Read sample identity and looping intent from the session. The game tracks actual playback. |

The [Age of AI settings](../../data/ai/ageofai/settings.lua) disable the
language model by default. Its Lua code supports dialogue and optional
gameplay decisions. A live HTTP response and its arrival time are external
inputs. Keep this option off for independent lockstep peers unless the
same replies and delivery ticks are distributed to all participants.
Match submissions by request ID and keep credentials out of traces.

Record activation and cancellation order and remap session-local handles.
Presentation still consumes effect IDs, and the game still schedules steps.
The simulation computes particle and tracer motion, smoke generation,
damage child scheduling, emitter bursts and energy wall scans. A headless
driver still needs the same terrain, timing and random inputs. The renderer
retains the backing records and applies events. The shared
physics step takes daylight, wind yaw and the next enabled storm deadline.
The game still advances the storm manager when the deadline is due.
Trace both when comparing a standalone run. Asset loading, frame access and
the backing records used by contagion sessions are further inputs to audit.

## Changes in round 53

- The game loads Lua modules when setting up the session. The configured override directory takes priority over stock modules. The module root can be a link. Nested links and Windows junctions are skipped. Restart the session to pick up edits.
- Live orders and capture sweeps carry the simulation owner. Their unit views preserve the legacy saved-ID fallback. Scenario effects also receive the owner for placement and active-unit updates. Some operations still use the owner to resolve the session and its published records.
- The game handles log files, stderr and media wait policy. Standalone media waits yield to the scheduler.

## Changes in round 52

- `ee_game` resolves random-map scripts by name, including nested includes, and reads Age of AI options. A generation caches each first lookup, including missing files, across retries. The parser accepts supplied bytes. Replays must pin the contents of all requested names.
- The caller starts a `capture::Writer` on the queue `Recording::connect` returns. Tests capture into memory. Unit store, step and group sweep mismatches return `Divergence`. EE-SIM flushes its recording and exits with code 3. An embedding application can choose its own policy. Check the result of `Recording::flush` for an earlier failed write. EE-SIM reports exit status 2 on trace or capture write failure when gameplay otherwise succeeded.
- Two fatal aborts remain for unprotected Lua errors and corrupted placement chains. These require separate recovery analysis. The exit-call counter only covers `process::exit`.
- The next boundaries to separate include renderer answers that influence later updates, synchronous game dispatch, and live game data read via published addresses. Use the same input stream with two interleaved worlds and compare ordered output and future ticks after save/load. A clean source scan alone cannot prove determinism.

## Process state

- The production census reports zero mutable globals, registered services and one-time caches. The 15 immutable statics include sight offsets generated at compile time. The global `HOOKS` registration is gone. A caller passes an owner explicitly. Its `GameWorld` implementation can still run game code as a write finishes.
- The game supplies the buffered capture file, log file, optional diagnostic stream, raw path events, combat trace options and published record addresses. Tests can capture into memory. A standalone World starts without recording or a renderer. Run `cargo test -p ee_sim --test standalone_world` separately to exercise the configuration without the test-only World fallback.
- The session owns two effect random streams separate from physics. Captures observe the effect seed. Save files omit it. Some effects still consume physics randomness or affect collision state, so a host that drops all effect requests cannot assume equivalent gameplay.
- Eight environment-dependent one-time caches were removed. Game startup supplies AI settings to `ai::Session` before player creation. A standalone world defaults to its manifest and rules. Configure a new session for different scripts, permissions or overrides. The game supplies heap allocation and link diagnostics to each unit arena at creation. These persist across arena drains.
- The game supplies the visual terrain seed to `TerrainField::new`. Live maps retain their wall-clock colour variation. Captures use seed 1 whenever `EE_SIM_CAPTURE` is present, including an empty value. The seed is saved with the terrain. Supply a fixed value when comparing serialized maps or pixels.

The game signals shutdown on its own session before running the teardown callbacks. A second World can keep running. Production code no longer polls the process shutdown flag or asks whether the game is installed. The census checks these calls and direct wall-clock reads separately from mutable storage. It cannot identify every indirect call through other crates.

## Replay boundaries

Unit timers take elapsed time from the session clock even when the driver
has no game records. Install prepared unit scripts in the same World and
queue activation changes before the intended tick. Keep the active IDs in
order across reload. The physics replay checks reverse traversal of the
restored list using the USTM trace. Its checkpoint reconstructs a fixture
and does not exercise the entire game archive.

- Physics uses the session clock and shared random stream. Map generation and Lua have separate seeded generators. Lua fixes its hash seed and default sort order, and removes `math.random`. Pin script and map contents as well as seeds. Custom Lua comparators using string relations still need locale-independent keys.
- The game receives AI replies and offers them to the simulation before the next AI turn. Record the request identity, response, and delivery tick. A reply received during a turn cannot change that turn. Keep live LLM transport disabled for deterministic runs unless the harness supplies identical responses at identical ticks. Network latency and reconnect timing are host inputs too. Replay the same ordered commands at the same ticks.
- `ee_game` supplies presentation milliseconds on UI messages, interface updates and physics ticks. Selection changes and last-unit retirement use the latest session sample. Acknowledgements use that same sample for comparing and recording the delay. This can change sound timing within one input interval. Offline sessions default to zero. To compare presentation state, replay those timestamps in the original order. No production reader of `mLastUnitGoneTime` was found. Keep these timestamps out of gameplay decisions and checksums. The game sleeps during media release waits.
- The game starts and stops the random map and AI profiling timers. Elapsed time feeds diagnostics. Exclude those durations when comparing runs.
