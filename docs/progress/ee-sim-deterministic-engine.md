# One authoritative simulation tick

Decision on 2026-12-17, following the [borrowed World pivot](ee-sim-ownership-pivot.md).
This broadens the work after round 125. Keep the borrowed phases. Prioritize
complete gameplay decisions and proof that a standalone runner can execute them.
See the [handoff](ee-sim-handoff.md) for checkpoints and the [input audit](sim-inputs.md)
for existing contracts. This document describes the target and migration order.

## Current implementation through round 282

| Work | Implemented | Remaining |
| --- | --- | --- |
| Session ownership | Production scans report zero mutable globals and zero implicit World access. Unit steps borrow the caller’s World. World owns the continent manager, active casts, storms, area records, path queues, repair queues and defeat policy. | Remove internal arena reacquisitions, shared gameplay locks and required callbacks. |
| Tick and input | Game and standalone use the same sequencing. World owns the authoritative clock. Retained readers sample a published copy. | Complete the live command, AI and scenario paths without game services. |
| Restoration | The [native runner](ee-sim-native-replay.md) can save after advancing a loaded match, rebuild a fresh world and continue from the same input tape. The first Learning save exercises a dormant computer and a nonzero starting clock. | Expand coverage to more seeds, later checkpoint positions, additional campaigns and ordered events. Unsupported state must fail explicitly. |
| Output | Scenario scripts use concrete simulation code. The game consumes ordered camera, cinematic, weather, graphics and player notices. | Separate remaining presentation work and validate headless campaign execution. |
| Verification | Three standalone comparisons and release checks exercise different paths. | Run the full merge checks on the final tree, including native Windows x64 when available. |

Count static acquisition sites by family. A change to a helper can affect
many callers. Neither a zero global scan nor a smaller helper count proves
that a session can advance from a single mutable borrow.

Observed random draws can commit in the requesting edit. The observer
runs after release. Earlier pending outputs may reseed the stream, so an
edit that publishes them waits for delivery first. The next borrow checks
the session identity before applying the result. The draw driver is still
an owner boundary until the remaining observers are ordinary outputs.

The game and [standalone runner](../../crates/ee_sim/examples/standalone_physics.rs)
use the [shared tick driver](../../crates/ee_sim/src/units/driver/tick_driver.rs).
Run `cargo run -p ee_sim --example standalone_physics` to exercise three
4,096-tick comparisons. They use constructed content. Keep the live game,
campaign and retail save checks in the release run.

| Comparison | Independent inputs | Assertions |
| --- | --- | --- |
| Physics fixture | Collision settings, purchase and refund requests, fire initiation | Compare the ledger, fire spread, clock, physics draws and ordered events every tick. Consume presentation immediately, up to 13 ticks late or never. Resume in fresh processes. |
| Two-seat scenario | Serialized command batches plus scripted purchases and active-list changes | Compare lower-level advance with a fresh server process. Check worker motion, AI, weather, delayed scenario actions and victory. Compare full saves at process boundaries. |
| Two interleaved servers | Identical recorded batches only, after setup | Compare every byte of both match archives after every tick. Restore one session five times from its own bytes. Reject unexpected presentation and diagnostic records. |

Both two-seat comparisons require `MatchUnits::All`. Only the independent
physics fixture constructs detached fire actors. The server comparison
checks transient outcomes and ordered storm changes including expiry.
Two dialogs span the saves at ticks 8 and 12. Completions at ticks 9
and 13 carry the posted IDs. Replaying the first receipt at tick 10
must leave the second dialog intact. EEIB version 2 carries the optional
receipt before frame processing, including paused batches. EERN version 2
saves the dialog sequence and outstanding ID. Sessions that never post
a dialog retain the original encoding.
Archive mismatch reports include the tick, section, byte and both RNG seeds.

The server comparison exercises matching script catalogs, roster definitions
and a fixed terrain setup. It does not prove that every live field is captured.
The independent expectations for unit arrival, trade and victory catch
failures shared by both sides. New gameplay features need independent
assertions as well as a comparison across restoration.

The [two-seat replay](../../crates/ee_sim/examples/support/match_replay.rs)
uses the [standalone tick](../../crates/ee_sim/src/units/driver/tick_offline.rs)
after applying the ordered commands. The parent supplies the initial map, roster and Lua
catalog. At restore, the child decodes the map and roster from the archive. Physics, unit order, strategy, reply state,
rain and snow, pathfinding and the scenario manager use their simulation
codecs. Fresh processes resume after ticks 8, 12, 24, 1,027 and 3,072. The
first save has a temporarily inactive unit. The opponent gains wood on tick
16 and buys food on tick 17, then every 256 ticks. The scenario awards the
human victory on tick 4,096. Check these outcomes independently in addition
to comparing the selected state and saved bytes with uninterrupted play.
Each child saves its own match and the scripted refund count. Compare
every byte, including terminal saves in both replays, before handing
that child's checkpoint to the next process. Supplying the reference save
at every boundary could conceal accumulated restore errors.

[Server::step](../../crates/ee_sim/src/units/driver/offline_server.rs) drains first-tick
repairs, reports skipped diagnostic dumps, delivers previously queued daylight
actions, accepts a remote batch and runs at most one tick. Keep the server
with its own store. Supply no new batch until the previous tick debt reaches
zero. Read the ordered outputs even when the tick fails. The two-seat reference
uses the lower-level advance entry point. The restored child uses Server::step
and compares every selected field against that reference. Both complete
first-tick repairs before the fixture queues an active-list change. At tick
nine a late repair would otherwise overwrite a unit restart and change the
collision period. A failed turn can have committed earlier
phases. Restore a checkpoint before retrying. This executable does not load
arbitrary retail saves. Initial lobby setup and the complete live command
and effect set remain outside its coverage.

### Standalone turn boundary

At a drained output boundary, save the exact admitted batch, including
supplemental command fields. A batch may still have ticks to run. The
[turn section](../../crates/ee_sim/src/units/driver/offline_checkpoint.rs)
stores the cursor, delayed daylight, clock and random streams, flight state,
active casts, area effects, land requests and installed weather routes.
Version 2 also saves the collision flags, selected unit and sampled period.
A version 1 turn leaves the destination collision configuration in place.
The installed weather section owns the shared path queue. Saving that queue
again would duplicate pending requests. External graph requests require
the keyed weather API.

Restore into a fresh unpublished session. Supply matching content, roster,
terrain and any units referenced by saved effects before restoring the turn.
Supply the destination weather manager and the matching storm limit. New
turns check that limit before changing the clock. Legacy weather tag 2
uses the limit supplied by the caller. Queue
first-tick repairs after restoring time and seeds. Install AI danger fields
only after the destination terrain exists. Discard the destination on any
restore error because an earlier section may already have committed.

The turn section alone cannot restore a match. The caller still supplies
player state, unit archives, scripts, strategy, scenario state and future
inputs. A full match groups these sections under one archive header except
for the external script catalog and future commands.
Use the same input order for connected play and the standalone driver.

The [output audit](ee-sim-output-audit.md) records where game delivery can
still change the next tick. [All 20 calamity classes](ee-sim-calamity-boundary.md)
now run through retirement in simulation. Capture observes the lifecycle.
Legacy saves and synchronous media still use session-local addresses.

Keep accepted farm commands separate from outgoing proposals. Record the
tick and logical ID of a dialog completion. Rendering never decides when
the simulation leaves cinematic mode. The game can continue drawing its
letterbox while the simulation resumes. Preserve the existing trigger delay.

### Standalone restoration through round 252

The native terrain probe restores the multiplayer clock and current RNG,
the storm schedule and the path manager's running history. It replays a
path on the saved diamond map. The eight oracle fixtures include a repair
at 1,924,875 ms that crosses a small forest patch. Preserve a patch only
if the entire patch belongs to the repaired subsector. Diagonal links
retain their corner IDs. The native player probe
decodes every seat in the eight saves, including class upgrades, groups,
herds, events and computer controllers. It accepts installed object and
technology catalogs and an explicit AI manifest. Test malformed counts,
unknown engine IDs, truncation and trailing bytes. The probe builds the class
database in a fresh World from explicit object, family, unit set, script,
upgrade, behavior and technology data. Validate expansion limits and cycles
before publishing the class graph. The [native save check](ee-sim-native-replay.md) also stages
players, upgrades, technology, civilizations, controller records, unit IDs,
resource centers and ordered goals in a private World. Saved improvement
levels start at one. One legal purchase with cap one produces level two.
Native archives now restore the scheduled players, terrain, air traffic,
orders, combat models, civilization powers, effects and clock in a private
candidate. First-tick repairs and the saved checksum must succeed before
the caller can start a NativeSession. Standalone playback uses the game's
frame mappings and collision geometry. The renderer and test data loader
share the glTF feature of ee_models. Production ee_sim uses its model
records without the decoder. Retain weapon damage factors and firing
markers even when presentation is disabled.

Load every seed-2 archive and compare multiple resumed communications
ticks with the continued source. The standalone clock schedules herd
growth, and newly placed animals join the player's live lists. Use
`--input-tape` at capture and `--require-tape` for playback to check actual
orders and zero-tick batches. A passive trace alone cannot reconstruct
commands. Keep comparing beyond the first construction and combat events.

See [clock ownership](ee-sim-clock.md) for the timing handoff. The
World publishes an immutable observation after a successful edit. Readers
can retain an older copy without blocking the next tick. A separate
cursor preserves daylight inputs received while the World is editing
the clock. No reader can replace World timing with its copy.
Count the five driver timer call sites separately from the direct edit in
their shared helper.

Short path searches may invoke a recorder before requesting a longer
route. Save the original pool number before publishing the manager. A
published manager leaves a default value in its old location. Reading
the pool there silently cancels valid continuations after the first reset.
Check the reset case with both capture and ordinary gameplay.

All four patrol legs now advance under physics, with checkpoint restores
after departure in both directions. Point patrols resume the registered GetNextPatrolPoint (8020) action
on the current patrol goal and advance to PrepareToMove (8000). Validate
the script hash and land physics before resuming. Keep town references,
empty routes and unsupported script frames out of accepted archives until
they have continuation tests.

The [match archive](../../crates/ee_sim/src/units/driver/offline_match.rs) groups
the roster, optional terrain, units, turn, scenario and controller state.
The [child process](../../crates/ee_sim/examples/support/process.rs)
installs identities before restoring casts and shots. The archive carries
both players' registered units, active order, pending activation and removal
queues, and their references. The child installs compatible definitions.
Only the physics fixture operates on the detached fire targets. The
two-seat scenario reads the weather deadline from the match and adds one
word for the scripted refund count. The interleaved server comparison
uses the match archive alone. Keep future commands and credentials out of
checkpoint bytes.

The [ordered server comparison](../../crates/ee_sim/examples/support/match_replay.rs)
checks full archive bytes, live lockstep checksums and ordered outcomes
for two interleaved matches. It repeats the checksum immediately after
each of five restores. Accepted commands exercise the selection list,
a stored group, shift mode, formation and trade. The short route regression
continues through a second save after the recalled worker starts walking.
This covers a specific roster and map. It does not exercise every controller,
legal command or terrain configuration.

[Production tests](../../crates/ee_sim/tests/standalone_production.rs)
restore paid orders, checkpoints and research progress. Use the live
production tick to compare spawned identity, tile membership and random
state. Preserve the payment ledger even if later costs change. Separate
AI scripts exercise cancellation and refunds. Keep unsupported unit and
path states explicit at archive admission.

The [projectile tests](../../crates/ee_sim/tests/standalone_projectiles.rs)
check endpoint holders against the turn when saving a match. A moving
target can survive a restore in mid-flight. Check impact positions, random
state and the exact recoil bits after another save. A unit-only archive
cannot recreate the projectile. Worker orders can also preserve ground
attacks and healing without live effects.

A [two-seat occupied map test](../../crates/ee_sim/tests/standalone_occupied.rs)
restores the terrain and full unit archive together. The terrain owns the
grid and region dimensions. Units own x chain, tile and region order.
Rebind live IDs after building the lists. Validate the installed placement
before restoring RNG and clock values. Standalone unit tests also cover
ambient script actions, completed waypoint paths and empty goal queue timers.
Full unit archives also support independent location goal queues,
including current and active aliases and the goal ID counter. They reject
foreign links. Only a full match can restore unfinished group searches.
EETR version 3 restores their request keys in manager order together
with any land and weather requests. Validate the group owner and bind
each result to the restored group before resuming the search. Attack orders
between saved complex units use the EEU7 format. Verify target holds
and both player and target combat counts across replacement and repeated
restoration. [Order tests](../../crates/ee_sim/tests/standalone_unit_routes.rs)
include mixed queues and an animal target.

[Worker orders](../../crates/ee_sim/tests/standalone_unit_routes.rs)
rebind active gather claims, site references and building technology. The
installed definitions must match before resuming construction. Boarding
orders preserve passenger order before pickup. The optional EEU8 block
retains occupied slots and the off-map list after pickup. Check reciprocal
links, capacity and holder counts before release. Nested carriers retain
their own passengers through outer release and relocation. Reject cycles,
broken reciprocal links and empty slots. The [activity test](../../crates/ee_sim/tests/standalone_activity.rs)
boards a registered unit and restores its pending deactivation.

EETM version 3 stores live terrain sight references in diamond mesh order
after the continent regions. Mesh dimensions determine the count. A map
without references retains version 1 or 2. The terrain regression continues
increment and decrement operations after restore and compares the entire
resulting archive, including the 16-bit wrap case.

The optional EEU9 selection section preserves fixed groups, selection order
and shared formations. EEUA also records pending, running and finished
movement groups, location goals, member links and reserved destinations.
During promotion the same group may appear in two lists without a second
hold. Finishing takes an additional reference until removal. Restore the
aliases and reference counts before resuming list traversal.

MatchArchive::resume restores the server, scenario and AI controllers.
EEAI version 2 restores the archived AI seed before Lua module startup.
Older archives use the configured destination seed.
Install content and unit identities first. The loader checks the ledger,
seats and recaptured units before replacing the clock or RNG. A failure
in a later section can still leave a partial match. Discard that destination.
See the [campaign action audit](ee-sim-scenario-coverage.md) for the
difference between supported selectors and runnable scenario effects.

The match saver reads turn, weather, route, roster and controller information
under one borrow. It releases the borrow before calling the Lua interpreters
to save their memory. The installed AI tests issue formation and movement
orders without a game. They check admission, deferred routes and physical
movement across a tile boundary. Without a region table, moving between
tiles must skip the region shortcut. Use the installed clock and update
both the old and new tile lists even without a published map header.
The scripted worker reaches its second waypoint and returns to idle.
The two-seat fixture issues an independent location order. The worker
requests its own route once, crosses three checkpoints, reaches the
destination and goes idle. The parent compares the route length, tile,
velocity, active goal and final empty queue with independent expectations.

### Remaining feature work in the live tick

Follow [advance_tick, finish_tick and drain_input](../../crates/ee_game/src/physics.rs).
Several calls already delegate calculations to simulation. The missing
piece is the ability to complete the same work from saved state and inputs.

* **Spells and area effects.** The shared driver now runs all six
  [area manager passes](../../crates/ee_sim/src/tech/area_manager.rs).
  Templates load from explicit records. The game resolves optional media
  and records the result. The standalone area test compares
  placement through retirement and final release after repeated restores
  with graphics enabled and disabled. The hurricane test restores before
  placement and after registration and checks expiry on the original
  deadline. Extend coverage to interacting retail casts.
* **Weather.** The shared driver samples the deadline with daylight and
  yaw. After the caller publishes those values, the driver advances due
  storms and wind before pathfinding. Callers carry the returned schedule
  into the next tick. The [standalone weather test](../../crates/ee_sim/tests/standalone_weather.rs)
  runs an enabled manager without a renderer. The synthetic physics replay
  checks deadlines alone. The [game adapter](../../crates/ee_game/src/gamecpp/weather.rs)
  still owns the legacy effects container. Standalone sessions share the
  manager, storm and footprint codecs with the game and renderer.
  A 96-tick standalone match restores during a search and again during
  movement, comparing turn bytes and ordered output. Existing storms can
  advance on an installed map with an explicit standalone clock rate.
  Standalone route choice uses the installed roster, last player slot
  and borrowed continent data. Standalone weather can install the path graph from terrain and
  route rain and snow through their first movement.
* **AI and civilizations.** The [offline turn](../../crates/ee_sim/src/units/driver/tick_ai.rs)
  uses a supplied script catalog, resolved civilization choices and replies
  for this tick. The Lua binding holds a weak reference to the owning store.
  Capture the same catalog and file outcomes at the match boundary. Test a
  longer sequence beyond the [scripted restore test](../../crates/ee_sim/tests/standalone_ai.rs).
  Fresh seats initialize from installed difficulty, civilization and
  population data. Keep admission separate from restoring an already
  started seat so initial exploration and bonuses run only once.
  Replay validates the turn, catalog, roster and Lua session before it
  consumes a reply. Restored players can run micro and scheduled strategy
  with an installed roster and tech tree. The reply checkpoint stores
  validated script and sequence data. Client credentials stay external.
* **Scenarios and results.** The [simulation runner](../../crates/ee_sim/src/scenario/entry.rs)
  applies pending effects and advances the round. Supply difficulty,
  speed, step duration and logical dialog completions. The offline path
  omits UI and camera work, advances weather toggles and resolves results.
  The same player transition handles live and standalone departures.
  The scenario entry points no longer accept a game implementation.
  Read the graphic definition from the session before deciding placement.
  Resolve each unit after the preceding presentation has returned. The
  connected output sink consumes session handles synchronously. A standalone
  owner retains no such handles and must make the same random draws. The
  game adds camera path progress to the diagnostic record after the
  simulation produces its portion. No camera state is a gameplay input
  to that record. A live dialog can still change the manager mid-round.
  The live driver yields for presentation and rechecks the manager on return.
  [Area queries](../../crates/ee_sim/tests/standalone_scenario.rs) can
  use the installed roster, terrain and clock directly. The headerless runner handles
  triggers, delayed player and selected object effects, dialog completion,
  cinematic exit and victory. The [coverage audit](ee-sim-scenario-coverage.md)
  distinguishes linked records from playable missions. Chat, flares and
  fades can run without a graphics device. Unsupported cases produce errors. Keep the
  distinction between a missing live header and an explicit offline roster. Keep transport
  admission and local options mirrors outside the engine.
* **Orders and replay.** [Tick batches](../../crates/ee_sim/src/netmsg/batch.rs)
  carry clock inputs and order selection, logging and execution. Several
  commands share a typed execution path. [Selection edits](../../crates/ee_sim/src/netmsg/membership.rs)
  include saved-group recall. The same replay sequence handles stale IDs
  and group changes during callbacks. The simulation also resolves
  [diplomatic stance](../../crates/ee_sim/src/netmsg/stance.rs),
  [direct unload](../../crates/ee_sim/src/netmsg/unload.rs) and
  [improvements](../../crates/ee_sim/src/netmsg/improvement.rs) when the
  record executes. Unit commands now execute inside the simulation. AI and
  network deletions share refund order. Group orders and gate construction
  now use the simulation dispatcher directly. Keep checksum negotiation
  and packet storage in the network layer.
* **Restoration.** First-tick repairs run inside simulation. Provide a portable save
  interface for the state that feeds those repairs. Compare an entire restored match with
  uninterrupted play at each tick. Include commands, selection IDs,
  weather, AI state, scenario triggers and active spell references.
  The [spell checkpoint](ee-sim-calamity-boundary.md) resolves class slots,
  unit links and contagion membership without loading any media.

### Command ownership after round 169

The [network bodies](../../crates/ee_sim/src/netmsg/bodies.rs) still ask the
[game adapter](../../crates/ee_game/src/gamecpp/msg_host.rs) for some inputs.
These are static enum variant counts. One variant can serve multiple records.

| Route | Round 157 | Round 159 | Round 164 | Round 166 | Round 168 | Responsibility |
| --- | ---: | ---: | ---: | ---: | ---: | --- |
| UnitCommand through the game | 12 | 0 | 0 | 0 | 0 | All 12 current variants run in simulation. |
| Order through the game | 23 | 0 | 0 | 0 | 0 | All 24 current variants run in simulation, including gates. |
| GameMessage | 11 | 8 | 8 | 8 | 8 | Civilization exchanges, loading, migration and flares. |
| PlayerCommand | 9 | 6 | 6 | 5 | 4 | Acknowledgement, shift-mode mouse feedback, minimap and JIT UI. |
| WorldCommand | 23 | 22 | 20 | 20 | 19 | Includes cinematic, session and display actions. |

[Server replay](../../crates/ee_sim/src/netmsg/replay.rs) accepts an ordered slice
of validated records. The caller restores the selection cursor with the match.
Broadcast accounting includes rejected commands. A departed sender is skipped.
The live and standalone queues share the decoder for immediate edits, including
cheats, resignation and daylight. Deliver pending daylight at the recorded
physics boundary. The two-seat proof runs a selection on tick 7, restores
after tick 8 and checks the ID through the remaining commands. It runs with
an unpublished clock. The [cursor checkpoint](../../crates/ee_sim/src/netmsg/replay_checkpoint.rs)
includes unconsumed daylight edits. The snap issued on tick 8 takes effect
on tick 9 and the toggle restores daylight cycling on tick 10. Group
orders share all 24 variants and the live record writebacks. Ten selected-unit
messages share the live member traversal. JIT manufacturing visits living
complex units before toggling the sender. Adjacent replay edits, including
departures, keep one borrow until a callback can change the next command. Tribute is already paid when the
message executes. It uses the recipient seat even if the network slot changes.
An unsupported input reports its position. Dispatch coverage alone does
not establish parity for every order on a populated map.

Use the accepted civilization data and logical departure as recorded inputs.
The game can own packet exchange, chat and loading. The simulation applies accepted cheats and resignations. Audit
placement with free camera, sender resolution and cinematic
completion before relying on a headless replay. Keep the two log positions
and the path and created-class values written back to the executing record.
The test adapter observes order dispatch with a script. Production uses
the simulation directly. Moving the dispatch does not remove every owner
borrow inside the order.

### First tick after load

The [game](../../crates/ee_game/src/physics.rs) and the [standalone
driver](../../crates/ee_sim/examples/support/physics.rs) both drain
[LoadQueue::records_for](../../crates/ee_sim/src/world/load_queue.rs)
before commands. The simulation runs each edit and its resumptions before
yielding the next host record. The standalone fixture rejects unexpected
host records and now routes its saved RNG seed through this queue.

Restore runs before resolution. Each phase detaches just before it runs.
A resolution enqueued during restore belongs to this tick. Work added to
an already detached phase waits for the next tick. One session lock covers both queues. Release it before each task. The only production
producer for the resolution phase queues graph repair. Preserve these
ordering rules and load cancellation when moving to exclusive access.

Terrain is now a simulation edit. Use the published map even if a newer
staging map exists. Without a published header, use the installed map.
The multiplayer reader checks destination identity before reading the
physics block and waits for all eight network counters before arming its
first-tick seed. The earlier RTS and clock reads may still partially apply
on a short read. Reset and load cancellation clear a pending seed.

Only diagnostic dumps cross to the game. The simulation now applies
[world links](../../crates/ee_sim/src/units/saving/world_save/mod.rs) and active areas in
their original queue positions.

* World records need destination roster, map and continent lookups.
  Restore tile, region, player and forest order. For active units, reconcile
  reference counts and release retired units outside the borrow.
* Active areas need three passes. Restore owner locations and morale where
  counts match, rebuild affecting lists even on mismatch, then restore active
  order. Releasing the previous references can reenter the session.

The [map regression](../../crates/ee_sim/tests/standalone_scenario.rs)
discards one session's restore while another applies it. The full proof
still requires a portable complete save restored at different addresses.
Check RNG, clock, path queues, AI, area membership and command order before
the first tick and again after advancing.

## Why the boundary matters

At rust revision `59593393fe`, the dependency direction is correct. The
`ee_sim` library depends on base and data, and has no game or rendering crate
dependency. The current [ee-sim executable](../../crates/ee_game/src/bin/ee_sim.rs)
calls `ee_game::run_sim`. [Game physics](../../crates/ee_game/src/physics.rs)
orders the gameplay phases. The [replay fixture](../../crates/ee_sim/tests/physics_replay.rs)
drives a subset and introduces synthetic income and fire. Existing captures
exercise the integrated game. None of these alone proves independent execution.

Given the same initial state, versioned content and ordered inputs, two sessions
must produce identical authoritative state and ordered gameplay events after
each tick. Rendering, audio, logging, wall time and the order in which other
sessions run must have no influence. A value that affects tomorrow's tick
belongs to simulation state or to the recorded input contract.

The interface below is a sketch. The existing session and adapters remain
during migration.

```rust
impl Simulation {
    pub fn new(config: SimulationConfig) -> Self;
    pub fn tick(&mut self, inputs: &TickInputs, outputs: &mut TickOutputs);
    pub fn checksum(&self) -> Checksum;
    pub fn save(&self) -> SimulationSave;
    pub fn restore(save: SimulationSave) -> Self;
    pub fn snapshot(&self) -> RenderSnapshot;
}
```

The game owns the session. The simulation exclusively borrows its world,
clock, gameplay RNG, pending work and environment. It may share immutable
content. Use narrower borrows within each phase. A component that can acquire
the store or invoke arbitrary host code permits hidden state changes. Keep
those capabilities outside gameplay. Do not put a tick-wide lock around the
existing call graph. Retain nested-access checks and release borrows at real
reentry points until the dependent decisions have moved inside.

## Migration order and responsibilities

| Priority | Current code | Move into ee_sim | Keep outside |
|---|---|---|---|
| P0 | ee_game physics.rs, physics_replay.rs | One sequence for admission, clocks, fixups, active queues, timers, paths, areas, players, effects, AI, scenarios, results and flush | Network pacing, wall-clock sampling, profiling, HUD and autosave policy |
| P0 | gamecpp/weather.rs, ee_sim app/storm.rs | Storm creation, town and terrain selection, route requests, movement, intensity, lifetime, wind and RNG order | Drawing storms and playing sounds |
| P0 | gamecpp/calamity_objects.rs and sim_world.rs | Cast admission, object creation, updates, contagion, damage and retirement | Visual instances, sound and capture destinations |
| P0 | gamecpp/game_over.rs and ee_sim units/game_over.rs | Standings, recovery affordability, defeat, team removal and result transitions | Victory UI, campaign persistence and network notification |
| P1 | gamecpp/scenario_host.rs | Trigger and timed-effect progression, difficulty, cinematic and result state | Camera presentation, dialog display and recording external acknowledgments |
| P1 | physics.rs and ai/next_game | AI scheduling, script decisions, civilization application and reply consumption | Loading approved content, credentials, HTTP, logging and profiling |
| P1 | gamecpp/message.rs, msg_host.rs and mrecord.rs | Typed command application, player changes, authoritative selections and collision settings | Transport, packet framing, connection state, local selection display |
| P1 | physics.rs checksum | Stable authoritative state digest and subsystem contributions | Exchange, mismatch files, diagnostics and disconnect policy |
| P2 | gamecpp/world_stats.rs and save/load drivers | Deterministic scoring, state encoding, fixup phases, RNG and pending work restoration | File discovery, filesystem errors, UI and statistics presentation |

Start with a shared driver for a complete phase. Use it in the real game
and standalone tests before expanding it. A typed continuation is appropriate
where a callback still changes subsequent reads. Keep actual state changes
inside the simulator. Avoid a new general host trait, command interpreter or
global registry. Remove obsolete wrappers when their last callers migrate.

### Ordering constraints to preserve

* Restore the saved seed and run first-tick fixups before processing commands.
  Preserve packet order, seat identity, speed changes and check boundaries.
  Keep idle, paused and terminal tick behavior, including the terminal draw.
* Admit the active lists before player updates. Weather precedes path updates.
  Sample area and shift timers in their existing positions. Preserve deferred
  output delivery around player and AI work.
* Advance gameplay effects and calamities before AI and scenarios. Preserve
  ordering between RNG draws, entity creation, damage, callbacks and retirement.
  Re-resolve live IDs after a callback. A final release can make the previous
  link observable during destruction.
* Apply defeat and team changes before checking the remaining teams. Flush
  pending unit transfers before publishing completion. Preserve save and
  capture ordering, including failed reads and partial loads.

### Explicit inputs and output audit

Pin rules, map, scripts, civilizations, relevant model data and initial seeds
at setup. Record each tick's simulation time, ordered commands, authoritative
role changes and external responses. Record AI replies, cancellations and
delivery ticks by request ID. Keep secrets and HTTP out of traces. A local UI
seed, a global difficulty field, a collision setting or a cinematic completion
signal that affects gameplay must become configuration, state or ordered input.
For example, the game currently reads gCollisionDetectionUnit while the replay
fixture supplies a constant. Replay the actual collision setting and changes.

For every [output](../../crates/ee_sim/src/world/outputs.rs), ask whether
discarding delivery changes the next gameplay decision. The old StartCalamity output
needed game code to create and register a live cast. Round 143 removes it.
Replant can cause a network command. Preserve authority and deliver the
accepted command exactly once through the input stream. Keep presentation
failures from changing gameplay unless the outcome is an explicit input.
Separate observation from delivery that can reenter the world.

Storm selection uses the same stream as gameplay. Preserve its draw order
through migration. Audit scoring and all effect paths for the same issue.
The separate EffectRandom stream is useful, but separate streams alone do
not make simulation independent of effect lifetime or visibility.

## Session services and rendering

[SharedWorld](../../crates/ee_sim/src/world/game_hooks.rs) currently mixes
session state with UI, camera, audio and resource services. Session-local
locks are distinct from mutable globals. They still allow mutation behind
shared references. Move mutable gameplay state toward exclusive ownership.
Keep collision geometry, animation timings, projectile origins and any other
rule-relevant asset facts available without a GPU, device or loading callback.
Move UI/editor registration, minimap drawing, camera, media preload, playback,
transport and capture file writing to consumers.

The move to exclusive records temporarily increased the number of
explicit owner accesses. Track those alongside locks removed. A staged
weather manager and active manager now occupy separate entries in the
owning World. A whole-match reset discards both entries and the route
arena. Save readers decode group and area records before staging work in
the receiving World. The game can consume released visuals after route
cancellation. Completion still requires a single authoritative borrow
through each uninterrupted gameplay phase. The random streams and
path manager checkout remain outstanding. Each path search now owns its
goal and tile policy. The World owns loaded rule tables. A UI reader
receives the chat interval without retaining the entire game database.

Defer the full snapshot conversion. Establish one-way ownership now. Measure
reader contention and publish only the immutable fields required by each pass
at a completed tick, using stable IDs. Keep arena pointers and mutable service
handles out of snapshots. Interpolate and pace frames outside simulation.

### Installed geometry through round 173

Use [`GraphicGeometry::from_model`](../../crates/ee_sim/src/geom/graphic.rs)
for a decoded shared model. If animation zero names its own model, supply
that model's frame-zero radius, or `None` if the model is missing. Pass the
result to [`GraphicTable::push_with_geometry`](../../crates/ee_sim/src/geom/graphic_store.rs)
before creating or restoring units. Shared mounts control braking, aiming and
angle storage. Logic bomb launch and disable heights use the animation radius.
Neither requires a consumer for `GraphicMedia`.

The [live loader](../../crates/ee_game/src/preload_media.rs) builds a table
of [model definitions](../../crates/ee_render/src/openformats/find.rs).
The cache key includes the frame map. Standalone setup must supply matching
animation overrides, weapon chains, turret associations, attack points and
per-frame bounds. A geometry-only loader must use the corrected vertices
when computing bounds. The retail timing test checks 861 files. It does
not prove parity of all model assignments in a running match.

### Standalone checkpoints through round 173

* Restore an identical terrain and roster before resolving saved unit IDs.
  The [weather checkpoint](../../crates/ee_sim/src/app/storm/checkpoint.rs)
  carries partial searches in queue order and validates the installed terrain.
  For a mixed queue, supply stable keys for ordinary graph requests and use
  the returned handles. Unsupported search types fail explicitly.
* The [projectile store](../../crates/ee_sim/src/world/effect_store/offline.rs)
  records deadlines, completed impacts, held units and cancellation order.
  Restore the unit registry, graphic definitions, clock and random stream
  separately. Load the projectile checkpoint before advancing the match.
  Test that an early beam impact cannot repeat after restore.
* The legacy game still supplies its own effect manager and host presentation.
  Verify both drivers against the [output audit](ee-sim-output-audit.md).
  The individual checkpoint sections still need a common complete match loader.

## Completion criteria

1. A small executable depending on ee_sim and allowed dependencies loads
   a representative match, advances thousands of ticks, saves, restores and
   reproduces expected checksums without ee_game, renderer or process services.
2. Game, replay and headless execution use the same authoritative tick.
   No required gameplay callbacks, internal store reacquisitions or gameplay
   locks remain. The production mutable-global and implicit-access scans stay zero.
3. Compare state and ordered gameplay events at each tick for two independent
   interleaved sessions, continuous versus restored runs, and presentation
   disabled, delayed or sampled at different frame rates. Include storm,
   calamity, combat, scenario, AI, victory, path and command cases. Diagnose
   the first differing tick, subsystem and RNG state.
4. Keep existing captures and save/load expectations. Run the [port checks](../PORTING.md#the-checks),
   Linux gameplay, editor, AI and LAN gates and Windows x64 checks. Distinguish
   cross-compilation from native execution. Do not refresh goldens to hide drift.

Track direct compiler-resolved inspect/update calls, callers of each shared
helper, owner references, required output callbacks and independently runnable
phases separately. Nested counts overlap. At local round 125 (26066cf32a)
there were 13 direct reads, 15 writes, 994 owner references and 247 calls
to UnitStep::for_owner. These measurements precede integration with the
parallel base changes. A helper still counts once until its final caller goes.
Do not move calls behind another alias to improve these numbers.

Suggested parallel allocation for ten workers is two on the shared tick and
standalone runner, two on weather and calamities, one each on victory,
AI/scenarios and commands, two on borrowed gameplay workflows and one on
determinism tests and dependency checks. The coordinator integrates, reviews
cross-phase ordering and verifies each shared checkpoint.

## Integration notes after round 127

See the [output audit](ee-sim-output-audit.md) for the 23 production outputs
at the audited revision. The audit records the consequences of suppressing
each handler, including cases where a callback reenters simulation. Recheck
the consumer at the working revision before removing a delivery barrier.

Use `cargo run -p ee_sim --example standalone_physics` for the interleaved
session fixture. At `6701309170` it exercised admission, path and player
scheduling, and final queue flush. It used scripted income and fire. It did
not load a campaign or run an entire network match. The integrated game
remains necessary to check those paths. For a new phase, test both the
phase in isolation and the same ordering in this fixture.

In round 128 the shared driver began reading session services and pinned
rules from the same world. Round 144 moved live storm state to the
simulation. A legacy save can still supply geometry from a visual record.
Check missing visual effects as well as ordinary save repair.

Keep three acceptance checks separate.

* Verify the legacy checksum for compatibility with network peers. It is
  deliberately partial. Commands in different orders can produce the same
  value while changing future collision scheduling.
* Compare the complete ordered event trace and state needed by future ticks,
  including pending work, clock deadlines and RNG positions. Include a
  save before the transition and a restore during it.
* Vary presentation independently. A renderer-dependent cinematic deadline,
  a HUD completion or a delayed AI reply can feed back into future decisions.
  A logical deadline belongs to session state. A genuine external choice
  needs an ordered, replayable input. Changing historical timing needs a
  specific compatibility check against existing captures before integration.
