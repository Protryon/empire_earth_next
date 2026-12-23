# The globals and locks of `ee_base`

The rule is the owner's: fewer locks are fewer deadlocks. This is the list of what `ee_base` keeps for the whole process,
outside tests, with a verdict for each: **remove** (one owner can hold it and pass it down), **replace** (set once at the
start), **keep** (with the reason). Taken on `27c39b4675` (2026-12-23).

Threads: *main* runs winit's event loop. *Game* is the worker that runs the UI, loading and sessions, and pumps the window's
events. *Any* includes the physics thread inside a tick, with the World held.

## Process-wide state

| Where | What | Written by | Read by | Verdict |
|---|---|---|---|---|
| `input/system.rs` `SYSTEM` | the keyboard and mouse: an `RwLock`, two mutexes in it and one in each device, up to three held at once | game | any | **replaced** by one lock, nothing taken inside it |
| `input/bindings.rs` `ORIENTATION` | which mouse button is the left one, an `RwLock` | game (settings) | any | **removed**: a value under the input's one lock |
| `plat_core/sim.rs` `DEBUG_HANDLER` | the developer lines' handler, a mutex taken for every line | main or game, once | any | **replaced** by `OnceLock` |
| `plat_core/message.rs` `HANDLER` (POSIX) | the message box, a mutex | game, once | any | **replaced** by `OnceLock` |
| `plat_core/sim.rs` `SIM_SEED` | the harness's start seed, a mutex | EE-SIM's driver, the fixture | the start of a game | **removed**: `World::start_seed` |
| `util/system.rs` `SHUTDOWN` | the shutdown closures, a mutex. Not held while one runs | game, at the start | game, at the end | **removed**: the entry owns the list (`Shutdown`) and the start-up fills it |
| `util/system.rs` `IN_PROGRESS` | the shutdown has begun, an atomic | game | game | **removed**: `SharedWorld::shutting_down` says the same, set just before |
| `fs/handle.rs` `FILES`, `IDLE` | the files behind the `FileHandle` numbers, a mutex and a condition variable. A use from a second thread waits for the first | any | any | remove: pass the file itself. 98 files outside `ee_base` name `FileHandle`. The plan is below |
| `plat_core/message.rs` `INSTANCE` (POSIX) | the single-instance lock file, a mutex | game | game | **removed**: the shutdown owns the claim (`InstanceClaim`). Windows keeps its static in `ee_game_platform` |
| `plat_core/config.rs` `STORE` | `config.yaml`, a mutex, held while the file is read or written | game, lobby and network threads | the same | keep: one file with several writers, and it calls nothing outside. No tick reads it |
| `plat_core/sim_clock.rs` `CURRENT`, `ACTIVE` | the harness's time factor, an `RwLock` behind an atomic | the fixture | any | keep: nobody takes the lock without a factor, so never in a player's game. Nothing is taken inside it |
| `plat_winit/mod.rs` `OWNER` | the way to the main thread, a mutex, cloned and let go | main | any | keep. A `OnceLock` needs a `Sync` value, and winit 0.30's `EventLoopProxy` is only `Send` on Windows |
| `plat_winit/mod.rs` `INPUT` | the window events' queue, a mutex | main | game | keep: the window pump. Held for one push or pop |
| `plat_winit/window.rs` `WINDOW`, `NEXT_ID` | the window's size and position as last seen, a mutex | main | any | keep: it is what lets a frame read them without waiting for the main thread. Never held across a window call |
| `plat_winit/native.rs` `WINDOW` (Windows) | the window for the message hook, a mutex | main | main | gone, with the hook: it answered a message only the old game's lobby object sent |
| `ts/mod.rs` `SCHEDULER` | the message threads and the pump, two mutexes | any | any | rust-base1's |
| `plat_core/sim.rs` `SIM_MODE`, `SIM_RUN`, `SIM_PORT_OFFSET` | EE-SIM's switches, atomics | EE-SIM's driver, the fixture | any | keep: single flags, no lock |
| `error/mod.rs` `IN_VERIFY` | a failure is being reported, an atomic | any | any | keep: it stops a failure inside a failure, on the way to the abort |
| `plat_sys/game_file.rs` `COUNTER` | the temporary files' number, an atomic | any | any | keep: names must differ in the whole process |

Set once and then only read, all **keep**: `math/quantized.rs` `QUANT_TABLE`, `error/mod.rs` `FILTERS`, `plat_core/time.rs`
`ORIGIN`, `plat_core/sim.rs` `DRIVER_PATHS`, `plat_core/message.rs` `MIRROR` (Windows), `plat_winit/services.rs` `APP`,
`ustring/startup.rs` `STARTUP_PATHS`, `util/strings.rs` `CATALOG`, `STANDALONE` and `ADDED`, and the built-in fonts in
`plat_ui/font.rs` and `blank_glyphs.rs`.

Per thread: `time/mod.rs` `PINNED`, the time pinned by EE-SIM's scripted editor and the harness's pictures. **Keep.**

## Locks inside values

The threads' own primitives (`ts/sync.rs`, `ts/thread.rs`), `plat_core/time.rs`'s timer and `time/mod.rs` `Timer` are
rust-base1's. `plat_ui/font.rs` `extra` caches the glyphs past the prepared ones, a leaf. `fs/path_obj.rs` `SharedPath` goes
with the file handles.

## Waiting for the main thread

`plat_winit::on_main` sends a closure to the main thread and waits for its answer. The main thread takes only `INPUT` and
`WINDOW` and never the World: a redraw request sets a flag (`rts/graphics.rs` `redraw_requested`). So a caller that holds
the World waits, but cannot deadlock there. The one long wait is a message box, which holds the main thread until the player
closes it.

`show_cursor`, `reset_cursor` and `start_text_input` need no answer and could be sent without waiting. They run when the
lobby or the window opens or closes, so little would be gained.

## The file handles

A table per thread instead of the shared one would not do:
`a_use_from_another_thread_waits_for_this_one` (`fs/handle.rs`) pins the use from a second thread. The files themselves have
to be passed, one owner at a time, and the table goes with the last one:

1. Done: `ee_net` recorded the message stream to a file and played one back (`net/recplay.rs`). Only `ee_fuzz` and tests
   started either, so it is deleted, and `ee_net` names no file handle any more.
2. Done: `ui_host/fs_direct.rs` kept four files for the whole process. Three only named a folder or a file, which each use
   says itself now. The fourth, the scenario a game starts with, belongs to the scenario's introduction
   (`menu/scenario_intro.rs`), which keeps names instead of handles. The other files the screens open (`ui_host/game_cpp.rs`,
   about 50 calls) are still handles, each opened and freed inside one call.
3. The saves: `SaveCtx` (`units/player_save.rs`) and the `file` fields of the save hosts take `&mut GameFile`. That is most
   of the 98 files outside `ee_base`, and belongs with the saves' lane.

## The shutdown list

The entry (`gamecpp/entry.rs`) owns it as a `Shutdown` and runs it, last registered first. With the `update_saved_games`
command the list never runs, as before: its closures are dropped at the end, where the process-wide list kept them until the
process was gone.
