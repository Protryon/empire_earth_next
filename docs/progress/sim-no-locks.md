# No locks in ee_sim

`ee_sim` is single-threaded and its caller owns it. Whatever the game's threads share, `ee_game` synchronizes. The
goal is no `Mutex`, `RwLock`, `Condvar` or reentrant mutex in `ee_sim` outside `#[cfg(test)]`, and none hidden behind
an alias, a trait, `arc_swap` or an atomic used as a lock.

`tools/port/sim_locks.py` keeps it so. `tools/rust_build.py gate` runs it. Its `ALLOWED` table lists the files that
still name a lock, and its numbers only go down. `--list` prints every site. At the start: 32 files, 124 names. Now:
10 files, 45 names.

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
| `app/minimap.rs` | terrain pixels of a map already taken out by its visitor | a cell of the map |
| `app/ghosts.rs` | a section around walks over the placement ghosts | `WorldCell::ghost_section` in `ee_game`, its only user |
| `tech/calamity_record.rs` classes | the calamity classes, replaced at a db load | `World::calamity_classes`, which `World::clear` keeps |
| `app/capture.rs` stream | the capture's file, filters and folded batches | `Recording` sends each record in order through a bounded channel. `capture::Writer` applies the filters, folds the batches and writes, on a thread `ee_game` starts (`sim_world::write_capture`). `Recording::flush` waits for it before a divergence or the end of a run exits |
| `app/capture.rs` scopes, `app/sight_capture.rs` | which outermost sight, placement and economy operations are open, by thread | `World::capture_scopes`, closed with the World in hand. One World runs one operation at a time, so only the threads that own a tick are still told apart |
| `units/upgrade_media.rs` | two recursive sections, and a wait for a load another thread began | nothing. A request holds `&mut World` until it is done, so only a callback of the same thread could meet a load in progress, and it would have waited for itself. Two flags say that a load has begun |
| `world/preload.rs` | the background media loader's worker slot | `ee_game::preload_queue`, owned by `WorldCell`: the simulation, the UI and the loader share it. The simulation's posts are world outputs (`Output::Preload`). A caller that drains the queue while it holds the World delivers the pending outputs first |
| `world/ui_posts.rs` | the UI's queue endpoint, pending chat, the main group's panel flag, the editor's mode and its unit under the mouse | `ee_game::ui_runtime::ui_posts`, owned by `WorldCell`: the UI and the game's threads share it. The simulation's posts are world outputs (`Output::Ui`), so they reach the UI after the edit instead of during it. The editor writes its two values to `World::editor` when they change |
| `world/camera_targets.rs` | the camera's record, path, viewports and last committed values | `ee_render::camera::GameCamera`, shared by the renderer and `WorldCell`. The simulation uses only the two viewports and the zoom, to place sounds: `WorldCell::update` copies them into `World::camera` when they changed. The followed units and the modes (free, following) are single atomic values that both sides set, still in `SharedWorld` |
| `world/graphic_effects.rs`, `units/audio.rs` | effect and sound tables, their rows' use counts | a db load appends its rows (`world/appended.rs`, a chain of `OnceLock`s) and nothing changes them later. The db is loaded once in a session, so an effect row now lives as long as its table and the counts are gone. Three single values stay atomic: a sound's volume (the debug page), the kind the graphics sweep lends a row, and the mark of a row used before its media was loaded |
| `tech/calamity_record.rs` cast heads | one cast's record, published to `ee_game` under an opaque key | `World::active_casts` owns the active and the starting casts. A handle names one cast in its World, and `ee_game` finds the record in the World it is passed. A load's repaired casts stay in `RepairedCasts` until they are installed |

The effect seeds are atomics because `SharedWorld` is behind an `Arc`. Each is one value stepped in one operation and
nothing waits on it. They should become fields of `World` when the effect host takes the World.

The game log: `World::game_log` holds the sample schedule and `World::logged_selections` the last selections. Lines go
through a channel to a thread in `ee_game` (`game_log::write_records`) that owns the file. A tick sends its header or
samples as one block, so no other line can land inside it. The file is now written shortly after the line instead of
during it: `game_log::finish` waits for it before the process exits, and the panic hook does too. A process killed from
outside can lose the last few lines.

## Remaining

Ordered by what to take next. "Threads" is who really touches it.

| Where | What it guards | Threads | Replacement |
|---|---|---|---|
| `ee_base::random::RandomStream` (`SharedWorld::random`) | the gameplay random state and its trace. The mutex is in `ee_base`; the check counts it with the types `ee_sim` takes from lower crates (`LOWER` in `sim_locks.py`). Every gameplay draw takes it | simulation only | the generator as a field of `World`, draws through `&mut World`. About 140 sites, many in `units/`. The trace becomes an output |
| `app/capture.rs` `unit_notes`, `units/notes/stream.rs`, `units/uu_note.rs` | the unit step's digests, and the outermost utility call of each thread | simulation | `Notes` and the open utility call in the World, the utility digest on the capture's writer. The callers are all over `units/`, so after the unit lanes |
| `world/game_hooks.rs` `WorldStore::arena` | the World between its host's threads | all | below |
| `world/game_hooks.rs` `rts_record`, `world_record`; `world/view/header.rs` | plain copies of world settings | simulation, UI, network, graphics | World fields, published to `ee_game` once a tick: "The world records and the clock" below |
| `units/physics_save.rs` `SessionClock` | the published clock (`arc_swap`) | the simulation writes, others read outside the World | with the records, below. The daylight input arrives with the tick |
| `app/minimap_state.rs` | the map's layers, taken out by one visitor at a time | physics, graphics, UI | published snapshots: "The minimap" below |
| `geom/collision.rs`, `geom/graphic_store.rs`, `geom/model_library.rs` | models loaded on demand | the graphics thread and loaders write, the simulation reads | the libraries in `ee_render`. The World holds an immutable snapshot, replaced at a tick boundary. A load has to reach the simulation at the same tick as now |

Defaults for the shared state in this table (the coordinator's suggestion, not a decision of the user's; a lock that
needs a real trade-off is reported first):

- The simulation produces and others display (the clock, the world records): a published snapshot.
- Others produce and the simulation uses (camera, input): copied in at the start of a tick.
- Loaded once (sound and effect tables): immutable shared tables.
- Models loaded on demand: the lock in `ee_game` or `ee_render`. New models reach the simulation at a fixed tick.

## The world records and the clock

These go with the `WorldStore`, after the lanes that edit `ai/lua_host.rs`, `ai/next_*.rs` and `units/` are merged. A
retained `WorldPublication` reads the records with no World at hand (`publication.read().view()`), in 42 files of
which many are theirs.

- The records become plain fields of the World. The accessors in `ee_game::gamecpp::global_objects`
  (`with_world_rts`, `with_world_fields` and their `_mut` forms) take the World instead of its `SharedWorld`: about 130
  mostly mechanical call sites.
- `WorldPublication` keeps only which session it belongs to, and `view` takes the World.
- About 20 callers have no World: `physics.rs`, `server.rs`, `preload.rs`, `world.rs`, the ghost preview, the camera's
  save and load, `sim_host.rs` and the graphics loop's session record. Each gets the World passed in or reads a copy
  that `ee_game` publishes.
- The clock is published the same way: `ee_game` copies it after each edit.
- The game's options records are still callbacks to the host, not fields.

## The minimap

Decided by the user (2026-12-22): published snapshots, not the same lock moved to `ee_game`. Not started.

- `ee_sim` keeps no minimap owner. The simulation emits pings and redraw requests as world outputs, in their present
  order.
- `ee_game`'s physics thread owns the working map (layers, battle flags) as plain state, without a lock.
- When a redraw or another visible change finishes, that thread publishes a complete, immutable snapshot (an `Arc`). A
  small mutex in `ee_game` may guard only the swap of the `Arc`, never drawing, copying pixels or a call out.
- Graphics (`rts/frame.rs`) and the UI (`iced_ui/bridge`) read the latest snapshot. They never wait for a tick or make
  one wait. A map one redraw old is acceptable.
- What the UI and the editor change through `visit` today (corners, flare, `has_map`, `mB12185`, recolour, install and
  remove) goes to the owner as requests, or stays UI state if only the UI uses it. Check each caller of `visit`: a
  nested visit on one thread returns None today, and a caller may depend on it.
- The layers are copied no more often than the map changes. Report how large a snapshot is and how often a real game
  publishes one.
- The map must also update where no ticks run: the scenario editor, a paused game, loading and world replacement. A
  snapshot of a closed world must not appear in the next one.
- Checks: the windowed tour and an editor check, besides the usual ones.

## WorldStore

`WorldStore` becomes a plain owner: `{ session, access }` with no lock and not `Sync`. The steps:

1. **The Lua hosts first.** They live in the World and hold a `Weak<WorldStore>` (`ai/lua_host.rs`,
   `BindingOwner::Standalone`). Once `WorldStore` is not `Sync`, that makes the World not `Send`. Pass the binding to
   each call instead; `pcall_with` already takes it that way. The entry, load and memory calls, the replay check and the
   finalizers do not.
2. `Access::Connected` keeps only the host's sink. The sink gains `session()` and `lend(&mut dyn FnMut(&WorldStore))`.
3. `ee_game::sim_world::WorldCell` holds the `ReentrantMutex<WorldStore>` beside its frame gate, and locks it in
   `lend`, `update`, `inspect`, for a whole tick, and around the delivery of outputs.
4. `OutputBatch` loses its guard, `borrowed_on_current_thread` asks the host's mutex, and `GameWorld` drops `Sync`.
   About 15 test fixtures build `Access::Connected` by hand and change with it.
