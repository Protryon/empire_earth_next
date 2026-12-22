# No locks in ee_sim

`ee_sim` is single-threaded and its caller owns it. Whatever the game's threads share, `ee_game` synchronizes. The
goal is no `Mutex`, `RwLock`, `Condvar` or reentrant mutex in `ee_sim` outside `#[cfg(test)]`, and none hidden behind
an alias, a trait, `arc_swap` or an atomic used as a lock.

`tools/port/sim_locks.py` keeps it so. `tools/rust_build.py gate` runs it. Its `ALLOWED` table lists the files that
still name a lock, and its numbers only go down. `--list` prints every site. At the start: 32 files, 124 names. Now:
18 files, 90 names.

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
| `ee_base::random::RandomStream` (`SharedWorld::random`) | the gameplay random state and its trace. **The check does not see it**: the mutex is in `ee_base`. Every gameplay draw takes it | simulation only | the generator as a field of `World`, draws through `&mut World`. About 140 sites, many in `units/`. The trace becomes an output |
| `tech/calamity_record.rs` `Calamities::classes` | the calamity classes, replaced at a db load | simulation; the UI reads them through `session.environment` | a World field. Lookups take the World. UI callers go through `WorldCell::inspect` |
| `tech/calamity_record.rs` `SharedCast` | one cast's head, published to `ee_game` under an opaque key | simulation, and `ee_game` callbacks inside its calls | `ActiveCasts` owns the heads. `records::with_calamity` and `edit_calamity` find them by key in the World they are passed (about 60 sites) |
| `app/capture.rs`, `app/sight_capture.rs`, `units/notes/stream.rs`, `units/uu_note.rs` | the capture stream, per-thread scopes and digests | simulation | digests and scopes in World cells, whole records to a writer in `ee_game` through a channel, as the game log does. `unit_notes()` is used all over `units/` |
| `world/game_hooks.rs` `WorldStore::arena` | the World between its host's threads | all | below |
| `units/upgrade_media.rs` | two recursive sections, and a wait for a load another thread began | simulation, preloader, editor load | the sections and the wait in `ee_game`. The World keeps the pending flags |
| `world/game_hooks.rs` `rts_record`, `world_record`; `world/view/header.rs` | plain copies of world settings | simulation, UI, network, graphics | World fields, published to `ee_game` once a tick |
| `units/physics_save.rs` `SessionClock` | the published clock (`arc_swap`) | the simulation writes, others read outside the World | `ee_game` publishes the clock after each edit. The daylight input arrives with the tick |
| `app/minimap_state.rs` | the map's layers, taken out by one visitor at a time | physics, graphics, UI | the owner in `ee_game`. Pings and redraw requests become world outputs |
| `world/preload.rs` | the preloader's worker slot | simulation posts, UI posts, the worker | the queue in `ee_game`, posts as world outputs in their present order |
| `world/ui_posts.rs` | the UI's queue endpoints and pending chat | simulation posts, UI | as above |
| `world/camera_targets.rs` | camera records and projections | UI, graphics, physics | `ee_game` owns them. The tick gets an input snapshot and returns camera commands |
| `world/graphic_effects.rs`, `units/audio.rs` | effect and sound tables | loaders write, simulation and graphics read | immutable tables per db load, handed to the World |
| `geom/collision.rs`, `geom/graphic_store.rs`, `geom/model_library.rs` | models loaded on demand | the graphics thread and loaders write, the simulation reads | the libraries in `ee_render`. The World holds an immutable snapshot, replaced at a tick boundary. A load has to reach the simulation at the same tick as now |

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
