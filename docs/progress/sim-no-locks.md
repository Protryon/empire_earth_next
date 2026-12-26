# No locks in ee_sim

`ee_sim` is single-threaded and its caller owns it. Whatever the game's threads share, `ee_game` synchronizes. The
goal is no `Mutex`, `RwLock`, `Condvar` or reentrant mutex in `ee_sim` outside `#[cfg(test)]`, and none hidden behind
an alias, a trait, `arc_swap` or an atomic used as a lock.

Reached on 2026-12-23: none is left, and none through a type of a lower crate. At the start there were 124 names in 32
files, and three such types. `tools/port/sim_locks.py` keeps it so and allows no exception. `tools/rust_build.py gate`
runs it.

## Done

| Lock | What it guarded | Now |
|---|---|---|
| map coloured rectangles | editor rectangles, touched under the World borrow | a field of the map |
| gather search's last spot | a diagnostic | `World::unit_diagnostics` |
| path search samples, profile | counters of one search | cells of the search |
| abandoned path requests | requests dropped by their owner | a ledger in the path manager |
| `ai/names_db.rs` | name tables, built once | `OnceLock` tables |
| `ai/trace_line.rs` | the current manager and the trace counters | `World::ai_traces` (cells) |
| `ai/next_state.rs` | one AI seat's state, shared with its Lua host | owned by the seat (`EeCpObjects::strategy`) |
| `terrain/field.rs` | visibility counters | cells |
| `world/effects.rs` | two effect seeds in `SharedWorld` | one atomic word each |
| `world/game_log.rs` | file, schedule, last selections | below |
| `app/ghosts.rs` | a section around walks over the placement ghosts | `WorldCell::ghost_section` in `ee_game`, its only user |
| `tech/calamity_record.rs` classes | the calamity classes, replaced at a db load | `World::calamity_classes`, which `World::clear` keeps |
| `app/capture.rs` stream | the capture's file, filters and folded batches | `Recording` sends each record in order through a bounded channel. `capture::Writer` applies the filters, folds the batches and writes, on a thread `ee_game` starts (`sim_world::write_capture`). `Recording::flush` waits for it before a divergence or the end of a run exits |
| `app/capture.rs` scopes, `app/sight_capture.rs` | which outermost sight, placement and economy operations are open, by thread | `World::capture_scopes`, closed with the World in hand. One World runs one operation at a time, so only the threads that own a tick are still told apart |
| `units/players/upgrade_media.rs` | two recursive sections, and a wait for a load another thread began | nothing. A request holds `&mut World` until it is done, so only a callback of the same thread could meet a load in progress, and it would have waited for itself. Two flags say that a load has begun |
| `world/preload.rs` | the background media loader's worker slot | `ee_game::preload_queue`, owned by `WorldCell`: the simulation, the UI and the loader share it. The simulation's posts are world outputs (`Output::Preload`). A caller that drains the queue while it holds the World delivers the pending outputs first |
| `world/ui_posts.rs` | the UI's queue endpoint, pending chat, the main group's panel flag, the editor's mode and its unit under the mouse | `ee_game::ui_runtime::ui_posts`, owned by `WorldCell`: the UI and the game's threads share it. The simulation's posts are world outputs (`Output::Ui`), so they reach the UI after the edit instead of during it. The editor writes its two values to `World::editor` when they change |
| `world/camera_targets.rs` | the camera's record, path, viewports and last committed values | `ee_render::camera::GameCamera`, shared by the renderer and `WorldCell`. The simulation uses only the two viewports and the zoom, to place sounds: `WorldCell::update` copies them into `World::camera` when they changed. The followed units and the modes (free, following) are single atomic values that both sides set, still in `SharedWorld` |
| `world/graphic_effects.rs`, `units/unit/audio.rs` | effect and sound tables, their rows' use counts | a db load appends its rows (`world/appended.rs`, a chain of `OnceLock`s) and nothing changes them later. The db is loaded once in a session, so an effect row now lives as long as its table and the counts are gone. Three single values stay atomic: a sound's volume (the debug page), the kind the graphics sweep lends a row, and the mark of a row used before its media was loaded |
| `app/minimap_state.rs`, `app/minimap.rs` | the minimap's layers, taken out by one visitor at a time | published snapshots, decided by the user: "The minimap" below |
| `tech/calamity_record.rs` cast heads | one cast's record, published to `ee_game` under an opaque key | `World::active_casts` owns the active and the starting casts. A handle names one cast in its World, and `ee_game` finds the record in the World it is passed. A load's repaired casts stay in `RepairedCasts` until they are installed |
| `ee_base::random::RandomStream` (`SharedWorld::random`) | the gameplay random state, and the callback of its trace | `World::random`: "The random stream" below |
| `app/capture.rs` `unit_notes`, `units/captures/notes/stream.rs`, `units/captures/uu_note.rs` | the unit step's digests, and the outermost utility call of each thread | `World::unit_diagnostics`: "The unit notes" below |

The effect seeds are atomics because `SharedWorld` is behind an `Arc`. Each is one value stepped in one operation and
nothing waits on it. They should become fields of `World` when the effect host takes the World.

The game log: `World::game_log` holds the sample schedule and `World::logged_selections` the last selections. Lines go
through a channel to a thread in `ee_game` (`game_log::write_records`) that owns the file. A tick sends its header or
samples as one block, so no other line can land inside it. The file is now written shortly after the line instead of
during it: `game_log::finish` waits for it before the process exits, and the panic hook does too. A process killed from
outside can lose the last few lines.

The random stream:

- The generator is a plain field of the World (`world/random.rs`). A draw is `World::draw` or `draw_int`, through
  `&mut World`. The draws and their order are the same.
- A path search reads the World while its storm modifiers draw for each tile. It draws from a copy (`SearchDraws`) and
  commits it to the World after each expansion, when the borrow of the map ends. Nothing else can draw in between.
- The trace is an output: `World::trace_draws` takes a boxed function that gets each `Draw` (the new seed, the game
  time, the unit) and answers whether it wants more. EE-SIM's writer (`EE_RNG_TRACE`) is
  `ee_game::sim_driver::draw_trace`, with the file, the format and the limit.
- The unit label of the trace is a field too. A sweep of units saves the outer label and restores it at its end, also
  when it resumes after an output.
- A score sheet draws from the World passed to `calculate`; it used to keep the stream it was captured with.
  `FinalScores::publish` refuses a World of another session than the one that drew.
- A game that replaces its `SharedWorld` keeps the World's generator. The replacement used to bring its own. Only tests
  did that with draws pending.
- The draw observers of the tests are behind `ee_sim`'s `test-rng` feature, which only test commands and dev-dependencies enable.

The unit notes (records `USTM`, `USST`, `UUTL` and `UCBD` of a simulation capture):

- `World::unit_diagnostics` holds the digests and the open call, in `RefCell`s, because most noted functions only read
  the World. No borrow of them outlives one word or one record.
- One World runs one utility call at a time, so the outermost call is found per World and no longer per thread. A call
  (`notes::Call`) is a token: it borrows nothing, and one that is dropped without its end is left out of the digest.
- `uu_note::Note` borrows the World and ends when dropped. A noted call that edits the World pauses its note
  (`Note::pause`) and resumes it for its results. `ucbd_note::Note::commit` takes the World.
- Functions that took a `Recording` only to note themselves take the World.
- The sound parameters' note (kind 82) never recorded anything and is gone.

## The models

The last three files (`geom/collision.rs`, `geom/graphic_store.rs`, `geom/model_library.rs`) went in the lane
`sim-models-no-locks`: [sim-models-no-locks.md](sim-models-no-locks.md).

## The world records and the clock

`World::rts_record` and `World::world_record` are plain fields. Nothing reads them without the World: every reader the
port had with no World at hand turned out to run where one can be passed in or borrowed for the read, so no copy of the
records is published.

- `World::publish` makes a World a game with a header. An operation that edits the World between its reads keeps a
  `Header`, which holds no record, and `Header::of(world)` reads the World as it is now. A debug build stops if the
  World belongs to another session than the header.
- A `WorldRead` or a `WorldScope` has a `Header` and `view_in(world)`. There is no view without a World any more, and
  none can outlive an edit.
- `World::project_header` is the one way a scenario changes the records.
- The two options records are still the host's, read through `HeaderReaders`.
- The clock is `World::timing`, read with `World::saved_physics()`. The `ArcSwap` copy each edit published, its spare
  buffer and the readers' retry loop are gone. `SessionClock` keeps only what comes from outside: the host's timer, the
  presentation time, the daylight input (atomics, applied by the next edit) and the capture's step number.

Readers of the clock that had no World at hand:

- The physics loop between its ticks (the ticks it owes, the test fixture's halt) and the Shift key check borrow the
  World for the read. They run on the physics thread inside the tick's gate, so they wait for nobody new.
- An effect manager reads the clock of the World it is stepped or built with, if that is its own session's. One that
  outlives its session gets an empty tick, as before.
- An offline scenario scene carries the speed and daylight of its World from when it was made, for a capture that finds
  another World in its place.
- A worker whose World was replaced reads a zero clock: no ticks owed.

What other threads read without the World:

- The HUD's clock and the headless driver's thread: `gamecpp/status.rs`, a copy of the clock, the game speed and "there
  is a map" that each World edit leaves when it ends. For display only. Nothing that goes into a message, a save or the
  simulation may use it.
- The render passes that hold no World: the frame's snapshot (`ro_views::take_render_snapshot`), with the camera, the
  cinematic flag, the map and the collision spheres flag. It is taken under the World at the start of the frame.
- The network, which players are present: `rts/roster.rs`, one atomic bit for each slot, written by the same edit that
  changes the roster. ee_net asks while it holds its communications tick lock, which another thread can wait for with
  the World in hand, so the answer must neither wait nor be late. A debug build compares the roster and the bits at the
  end of every edit.

A tiled map capture (`gamecpp/render_to.rs`) reads the camera's transformation from the World between two frames. It
has the World's gate at that point, and its camera moves borrow the World in the same places.

## The minimap

Decided by the user (2026-12-22): published snapshots, not the same lock moved to `ee_game`. A map one redraw old is
acceptable.

- The simulation keeps no map. `World::minimap` (`ee_sim::app::minimap::Changes`) collects what happened since the
  game last looked: tiles in and out of sight, unit and building dots, battles, the flare, a new extent, the terrain to
  draw again, a full redraw. It is an output like `World::outputs`, but apart from them: a tick makes thousands, nothing
  waits for them, and the simulation asks `has_outputs` to know whether it must stop for a delivery. Without an
  installed map nothing is collected.
- The physics thread owns the working map (`ee_game::rts::minimap::WorkingMap`), a local of its loop, with no lock. It
  applies the changes after each tick under the frame gate. A full redraw reads the World when it runs, so the sight,
  dot and colour changes waiting on either side of the request are dropped: they are in that World already.
- With no ticks (loading, a pause, the editor) the loop's idle pass draws. `Published::pending` says that there may be
  something, and the pass only tries the frame gate (`WorldScope::try_write_guard`). It must not wait: the holder may be
  the UI waiting for this very thread to stop.
- A cell's pixel is picked once after all the changes of a tick, with the sight as it is then. It used to be picked in
  the middle of each change, before the tile's new visibility was stored, so a unit could keep its dot in the fog until
  something else happened in its cell.
- `Published` holds the latest `Arc<Snapshot>`. Its mutex guards only the exchange of the pointer. A snapshot is
  published after a full redraw and otherwise only if a pixel, the terrain, the transformations or the flare changed.
  Its two images are `Arc`s shared with the working map, which copies one only when it changes it while a snapshot
  still holds it: 8 KiB for the cells, 32 KiB for the terrain (loading and the editor only).
- `install` and `remove` empty the published snapshot with the World borrowed, and each installed map has a number. So
  neither a late change nor an old snapshot can show in the next world.
- Graphics composites a snapshot only when its revision or the camera's outline changed. It used to composite the map
  and hash its pixels every frame.
- The camera's outline is computed where it is drawn, from the camera's current projection. The stored corners and the
  commands that refreshed them are gone.
- The headless game draws after its ticks only, never in the idle pass, so its capture has the same order in every run.
  `MMPX` (the terrain) is therefore recorded after the first tick instead of during the load, and once instead of
  twice.
- The battle flags are written as before, and nothing reads them. They could go.
- The click transformation (`Published::pixel_to_map`) is no part of a snapshot. The interface writes it when it lays
  the minimap out, and it outlives the installed map: a click queued before a map change uses the last layout. It has
  its own small mutex, held only for the copy.

## WorldStore

`WorldStore` is a plain owner of one World, with no lock and not `Sync`. The mutex is `ee_game::sim_world::WorldCell`'s,
which takes and releases it at the same places as before: after the frame gate, for one World borrow. So the lock order
and the waits are the same. (An earlier plan held it for a whole tick. Nothing needs that, and it would add waits.) The
steps, all done:

1. **The Lua hosts.** They live in the World and held a `Weak<WorldStore>`, which would make the World not `Send`
   once `WorldStore` is not `Sync`. Every call that runs a script now gets the owner with it (`ai/lua_host.rs`,
   `BindingOwner`), and the VM keeps only which publication it belongs to. Saving the memory and closing a VM need none.
2. **The tick functions.** `weather_connected`, `after_weather_connected` and `finish_connected` took a `&WorldStore` and
   locked it several times. They get a `TickHost`, which has one operation:
   lock, edit, unlock, deliver. `WorldCell::update` does not fit, because it also refreshes the camera and finishes
   releases. `a_connected_tick_delivers_its_outputs_in_order` holds the trace of the old code and passes on both. The one
   difference: the wind draw, the end of the weather and the last check of the tick used to leave the outputs of other
   edits in the queue, and now deliver them. In the game nothing queues any there, because each handler delivers its own.
   The AI turn runs on the same host. Its outputs still wait for the end of the turn (`WorldCell::defer_outputs`).
3. **The outputs.** A batch no longer keeps the store locked. `WorldCell::locked_edit` binds the network route under the
   mutex and returns plain records, and `dispatch_free` delivers them. A debug build stops there if this thread still
   holds the mutex. What an operation delivers in the middle of its edit (`Host::present`) has the World in hand, so it
   runs with the mutex held, as before (listed below).
4. **The mutex.** `Access::Connected` holds a `Host`, which reads, edits and presents, and never lends its store.
   `WorldCell::has_teams` is an atomic that only `locked_edit` writes, at the end of each edit: nearly all writers of the
   teams are in the simulation, so the roster mask's way, a writer in `ee_game`, does not fit. `GameWorld` is not `Sync`
   any more, and an effect keeps a `SharedOwner`. A test whose World has no other thread is a `LocalHost`.

### Calls into the network

None is made with the mutex held. Farm replanting (`Output::ProposeReplant`) was the last: its callback ran at the end of
the edit, under the mutex. Now a delivery only notes the order and its route beside the World (`Locked::replants`), and
`locked_edit` calls `FarmTransport::propose_replant` after it has let the mutex go, in the same place as before: after
the edit that delivered the order and before that edit's own outputs. In a tick the physics thread still holds the frame
gate then.

### Outputs presented in the middle of an edit

These run with the mutex held, because the operation goes on with what the handler did or has yet to change the records
the output names. The handlers are `WorldCell::dispatch_in`'s.

| Where | Output |
|---|---|
| `deliver_immediate` | always `OrderMedia`, `ObserveOrder`, `ScenarioCamera` (save and restore), `ScenarioGraphic` and `ScenarioEffectTrace` |
| `flush_before_transaction`: calamity casts (`tech/calamity_record.rs`), unit upgrades (`units/players/upgrade_media.rs`) | what the phase and the edit have queued |
| `flush_outputs_in`, `publish_in`: calamities and contagion (`tech/calamity_*.rs`, `contagion_functor.rs`, `area_records.rs`), research (`tech/nodes.rs`), scenario entry (`scenario/entry.rs`), game messages (`netmsg/bodies.rs`, `replant.rs`), shots (`combat/shot_view.rs`), path requests (`astar/pm.rs`), unit sounds (`units/unit/audio.rs`), a player's events and resignation (`units/players/player_events.rs`, `ai/units_more.rs`), saves and start-up (`persist_save.rs`, `startup.rs`) | what the edit has queued |

Any kind of output can come through the last two. Two handlers do more than post to a queue: `TechMedia::Sleep` sleeps
for 1 ms, and the media handlers may load a file.

### Waits for another thread with the World borrowed

Found by reading the callers of every sleep, event, join and barrier in `ee_game`. None of the hangs was reproduced.

These can hang, because the other thread may itself need the World:

| Where | Waits for | Note |
|---|---|---|
| `ui_runtime/ui_game.rs` `stop_physics`, from `load_saved_game`, `restart_game`, `cancel_game` and `close_scenario_editor` | the physics thread to stop its timer | a tick that waits for the World never reaches the message. `dispatch_queued` stops physics outside the World for 0x410, 0x411 and 0x412 only. The lane `rust-ops3` is fixing the load |
| `gamecpp/startup.rs` `clear_game`, at the end of the program | the same | the physics thread stops only here if the UI loop ended during a game |
| `gamecpp/startup.rs` `clear_game`, `gamecpp/persist_save.rs` `reload_saved_game`, `ui_game.rs` `leave_map_to` and `finish_exit` | the preloader's queue | `ee_preload_wait_for_queue` lets go of the frame gate but not of the store's mutex, so a queued load that needs the World waits for this thread. **Fixed 2026-12-23:** the wait takes a `ReleasedWorld` |
| `gamecpp/persist_save.rs` `unmute` | one rendered frame (`wait_render_now`) | the frame needs the World's facts first. **Fixed 2026-12-23:** waited for after the reload, with the World let go |

These end by themselves, and hold up every other user of the World until then:

| Where | Waits for |
|---|---|
| `ui_host/ui_calls.rs` `pause_graphics`, `ui_objects_ffi.rs` `ee_screens_ui_resume_graphics`, `message.rs` `load_main_screen`, `startup.rs` `pause_graphics`, `editor_whole_ffi.rs` `pause` | the graphics thread to pause or go on. It only tries for the frame lock and still reads its messages |
| `ui_calls.rs` `EE_SCREENS_UG_OP_RELEASE_SCENE`, `startup.rs` `clear_game` | the graphics queue (`post_queue_barrier_and_wait`) |
| `server.rs` `start_physics` | the physics thread to start its timer. The timer is off, so no tick is running |
| `game_actions_ffi.rs` `reconnect` | 7 seconds, before it connects to the new host |
| `persist_save.rs` `mute` | 642 ms, for the sound to fade |
| `editor_selt_ffi.rs` `LoadHost::sleep` | 1 ms in each pass of the editor's loader |

`send_to_all_and_wait` only queues its message.

## Checks of the unit notes (2026-12-22)

On `8cb0bfad9d` (the unit notes on `c07361c585`): the tests of `ee_sim` and `ee_game` pass (8,295), and so do
`cargo check --workspace --all-targets`, rustfmt and `sim_locks.py` (30 names in 6 files).

## Checks of the second round (2026-12-22)

On the merge with origin/rust `2e1867c3c2`:

- `cargo clippy --workspace --all-targets`, rustfmt, the tests of every crate, `sim_locks.py`, and the `sim_globals.py`
  and `unsafe_census.py` ratchets pass. The standalone replay gives the same trace and checksum as before the merge.
- `cargo test` does not run that replay. Only `rust_build.py gate` does, or
  `cargo run -p ee_sim --example standalone_physics`.

On the merge with `183c9ea6aa`:

- the Rust gate (`rust_build.py gate`), `resurrect_check.py`, `sim_locks.py`, and the `sim_globals.py` and
  `unsafe_census.py` ratchets pass. The standalone replay in that gate gives round one's trace and checksum.

Before that merge, on the minimap's own tree:

- the oracle on seeds 2-3 is identical, checksums included. The effects capture is identical. The oracle capture
  differs only in `MMPX`, once instead of twice, and in the order of records between threads.

On `4bebbaf3e0`, before the camera, the effect tables and the minimap:

- the save and load matrix passes, 12 of 12.

Not run on either merge: the oracle, the save and load matrix, the cost comparison, `tools/gates.sh`, a windowed tour and
an editor session. The minimap's display needs the last two.

## Live runs (2026-12-22)

On `0237d13ab2` (the World's lock in `ee_game`; before the records' step 4 and the clock), a random game with two computer
players under Xvfb and lavapipe:

- Run 1, the default texture filtering: four saves, four quick loads, three restarts and two F9 pictures worked. The game
  froze for 109 s and later for good. The software driver was inside one draw, with the texture tables held, and a tick
  waited for those tables with the World held. The tick's side goes away with the models lane, the renderer's side is
  rust-dx1's.
- Run 2, `graphics.texture_filtering=1`: seven saves, quick loads, F9 pictures and restarts in 13 minutes, no freeze, and
  a normal exit from the match to the desktop.
- Run 2 also found that a restart can lose the loaded clock: `ui_game.rs` `clear_map` posts the physics' `Init` and the
  load follows on another thread, so `Init` can come second. Fixed since: the caller, which holds the World, resets the
  physics itself, and no reset is posted any more (`a_restart_resets_the_clock_before_the_save_is_loaded`).
- Run 3, on `00227cf62e` (with the records and the clock in the World), filtering at 1: a save, a quick load, F9, a restart
  and a normal exit. One gap of 2.9 s in the ticks fell in ordinary play, on a machine with a load of about 30 on 12 cores.
  Its cause is not known.

## Checks of the records' step 4 and the clock (2026-12-22)

On `00227cf62e`, against `c7c21f381d` (origin/rust): the oracle on seeds 2-3 is identical, with the same checksum at every
communications tick.

Thirteen tests failed on that commit, all in test code: a support function that read the store inside its own borrow, and
five tests that relied on a clock or a header outliving its World. The next commit ports them.

## Live runs (2026-12-23)

- **The minimap**: 42 snapshots for 2,400 drawing calls in 133 s of game time with orders, about 1 in 60. Each copied one
  cell layer of 8 KiB, never the terrain.
- **Restarts**: 20 of 20 in one run came back at the save's clock, and both computer players acted after each.
- **Loads over a running game** left units of the old game in the World and aborted the quit: PORT_LEARNINGS.md "A load
  tears the old game down while the new one is already in the World". With the fix, four quick loads, a restart and a quit
  end with exit code 0 and an empty World, and the editor exercise with its test game passes.
- **A load compared** (EE-SIM with a trial hook that is not committed; seed 2, saved at 600 s, loaded over the running
  game three times at 900 s, played to 1,500 s): with and without the fix the checksums are equal at every communications
  tick both runs have, and equal to the continued game's up to its end at 902 s. Against the save loaded in a fresh
  process only `oos` differs, by 3 at every tick, with and without the fix: it counts the inputs handled, and a load over
  a running game keeps that count. The World held 1,012, 1,219 and 1,435 units after the three loads without the fix, and
  793 each time with it.
- **A new game from the menu after a load** starts, saves and loads, and the quit ends with exit code 0.
- **The terrain's fog without a branch** (`terrain_pass.rs`): `render_compare.py`'s core set, 27 shots, tolerance 0. 26 are
  equal to the bit, `stone-fog-edge` among them. `stone-volcano-later` differs by 1 in 0.05 % of its pixels; two runs of
  the old build differ there by 2 in 0.08 %. After the same play the game held 339 MB instead of about 1,500 MB.
