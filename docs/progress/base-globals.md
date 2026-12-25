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
| `fs/handle.rs` `FILES`, `IDLE` | the files behind the `FileHandle` numbers, a mutex and a condition variable. A use from a second thread waited for the first | any | any | **removed**: every function borrows the file itself (`&mut GameFile`), so there is no number to look up and nothing to wait for |
| `plat_core/message.rs` `INSTANCE` (POSIX) | the single-instance lock file, a mutex | game | game | **removed**: the shutdown owns the claim (`InstanceClaim`). Windows keeps its static in `ee_game_platform` |
| `plat_core/config.rs` `STORE` | `config.yaml`, a mutex, held while the file is read or written | game, lobby and network threads | the same | keep: one file with several writers, and it calls nothing outside. No tick reads it |
| `plat_core/sim_clock.rs` `CURRENT`, `ACTIVE` | the harness's time factor, an `RwLock` behind an atomic | the fixture | any | keep: nobody takes the lock without a factor, so never in a player's game. Nothing is taken inside it |
| `plat_winit/mod.rs` `OWNER` | the way to the main thread, a mutex, cloned and let go | main | any | keep. A `OnceLock` needs a `Sync` value, and winit 0.30's `EventLoopProxy` is only `Send` on Windows |
| `plat_winit/mod.rs` `INPUT` | the window events' queue, a mutex | main | game | keep: the window pump. Held for one push or pop |
| `plat_winit/window.rs` `WINDOW`, `NEXT_ID` | the window's size and position as last seen, a mutex | main | any | keep: it is what lets a frame read them without waiting for the main thread. Never held across a window call |
| `plat_winit/native.rs` `WINDOW` (Windows) | the window for the message hook, a mutex | main | main | gone, with the hook: it answered a message only the old game's lobby object sent |
| `ts/mod.rs` `SCHEDULER` | the registry of the message threads and the window-event pump, two mutexes | any | any | **removed**. Whoever starts a thread keeps its `MessageThread`, and nobody looked one up. The pump belongs to the game's thread, so it is a thread local there |
| `plat_core/sim.rs` `SIM_MODE`, `SIM_RUN`, `SIM_PORT_OFFSET` | EE-SIM's switches, atomics | EE-SIM's driver, the fixture | any | keep: single flags, no lock |
| `error/mod.rs` `IN_VERIFY` | a failure is being reported, an atomic | any | any | keep: it stops a failure inside a failure, on the way to the abort |
| `plat_sys/game_file.rs` `COUNTER` | the temporary files' number, an atomic | any | any | keep: names must differ in the whole process |

Set once and then only read, all **keep**: `math/quantized.rs` `QUANT_TABLE`, `error/mod.rs` `FILTERS`, `plat_core/time.rs`
`ORIGIN`, `plat_core/sim.rs` `DRIVER_PATHS`, `plat_core/message.rs` `MIRROR` (Windows), `plat_winit/services.rs` `APP`,
`ustring/startup.rs` `STARTUP_PATHS`, `util/strings.rs` `CATALOG`, `STANDALONE` and `ADDED`, and the built-in fonts in
`plat_ui/font.rs` and `blank_glyphs.rs`.

Per thread, all **keep**: `time/mod.rs` `PINNED`, the time pinned by EE-SIM's scripted editor and the harness's pictures;
`ts/mod.rs` `PUMP`, the window-event pump of the game's thread.

## Locks inside values

A thread's messages (`ts/thread.rs`) had three locks: one for the messages, one for their ids, and a reentrant one (a mutex
and a condition variable) around the ids, which the window pump let go for each event. Nothing else ever took that one. Now
one mutex holds both queues, nothing is taken inside it, and it is not held while an event is handled. The thread's
native handle had a mutex too, for a priority that another thread gives it. Each such call came right after the start, so
a thread now gives itself its priority as its first act (`ts::set_priority`), and the mutex, an atomic and the handle are
gone. That is also the only way macOS knows.

The reentrant mutex of `ts/sync.rs` had one user left, the section around the placement ghosts
(`WorldCell::ghost_section`). The ghosts belong to the World, and everyone who took the section had the World borrowed for
all of it, so it kept nobody out. Both are gone.

The game's timer was behind three locks: `WorldCell::game_timer`, the slot in the physics object, and the mutex inside
`time/mod.rs` `Timer`. The first two only held the same object, which nothing but the physics used. `Timer` is gone:
the physics object holds the running `SystemTimer` under one lock, and starts it with the interval and the event that
it has anyway. One lock stays, since the physics thread is not the only one that starts and stops the timer: a load and
a change of speed do too, from the thread that holds the World.

The read/write lock of `ts/sync.rs` had one user left, the lock of the lobby's options (below). Both are gone.

`plat_core/time.rs` `SystemTimer` shared a mutex and a condition variable with its thread, for whether it still runs. The
thread waits on a channel instead, which nobody sends to: it ends when the timer goes.

Kept: `ts/sync.rs`'s event, which is the primitive itself.
`plat_ui/font.rs` `extra` caches the glyphs past the prepared ones, a leaf. `fs/path_obj.rs` `SharedPath` is an `Arc` of a
path that never changes, no lock.

## The lock of the lobby's options

`WorldCell::lobby_lock` held a change of the options in several steps together. Everyone but two took it with the World
held already, which does the same. Those two enter the World now:

- the loader, when it names the scenario editor's default file (`state::set_default_scenario`);
- the server's threads, when they boot a player who stopped answering in the open lobby (`GameServer::boot_player`). The
  order of the locks there, tick lock, World, tick lock again, then the session's own, stands at `GameServer::edit`.

The options themselves were in a table of the process, found by a number that had been an address (`global_objects::OPTIONS`),
and each access took its lock. It is gone. `GameOptions` (`ee_sim::app::options`) is a value with named fields: the plain
members, the sixteen slots with their names, the four texts.

| Options | Where they are | Who changes them |
|---|---|---|
| the running game's | `World::game_options` | whoever has the World |
| the lobby's | `World::lobby_options` | the same; the network's threads enter the World for it |
| those of a game being loaded | `StagedGame::options`, `persist_parts::Header` | the load |
| the last game's | a field of the settings' value (`global_objects::Settings`), under the settings' lock | the UI thread |
| the lobby screen's copy for a new random map | `LobbyForm` | the UI thread |

A lobby screen says which options it means with a `LobbySource`, not with an address. Three things to keep:

- `logic::boot` gets the World only from an open lobby, whose options it changes. While a game loads it runs on a server's
  thread without the World.
- The answer that a player has joined enters the World in every game. It has one sender, `connection_request`, inside the
  request's own edit of the World; it waits until that edit is over and is filtered by the same thread, which still holds the
  tick lock. So the order stays tick lock, World.
- A client starts its connection from inside an edit of the World too. What it learns of the connection goes to the UI thread
  (`LobbyUpdate::Client`), which looks up whether the lobby is a multiplayer one.

The lines and numbers of the lock's calls were taken out of the recordings from the C++ that the screens' tests replay
(`golden_lobby*.txt`, `golden_menus.txt`, `golden_save_load.txt`, `golden_scenario_screens.txt`, `golden_single_player.txt`,
`golden_splash.txt`), or are passed over (`ui_game`, `ui_manager`).

## The values each thread has of its own

`thread_local!` stands in 39 places (24 December). Eleven are of tests alone: the three in `ee_sim`, the one in
`fs/spec.rs`, both in `ee_net`, `golden_objects.rs`, `golden.rs`, `hotkeyobj_tests.rs`, `picker.rs` and `hud_views.rs`.
So the simulation has none. The others:

| Value | Where | Who reads it | Verdict |
|---|---|---|---|
| `PUMP` | `ee_base` `ts/mod.rs` | the UI thread: a wait dispatches window events | stays: an `Rc`, and which thread has it is the question that `on_pump_thread` answers |
| `PINNED` | `ee_base` `time/mod.rs` | `current_time`, on every call | stays for now: two test drivers pin the time of one thread. It goes when the script's steps and the frame are given their time |
| `TICKING`, `TOLD` | `ee_render` `media.rs` | the renderer's tables: a tick must not wait for one | stays: a check of what this thread is doing |
| `COUNTS`, `GATED_EDITS`, `IN_RENDER_DRAW_PASS` | `sim_world.rs` | the World's gate | stay as long as the gate: what this thread holds |
| `PENDING_INPUTS` | `gamecpp/net.rs` | `before_local_delivery` | stays: the inputs that this thread sends once its edit of the World is over |
| `SIMULATING` | `mods/running.rs` | the mods' handlers: does the simulation ask, or the interface | stays until the question carries it as an argument, through every price and limit. A field of the World would be wrong: a tick releases the World between its parts, and the interface may ask then |
| `TECHS` | `editor/editor_seplx.rs` | the editor's players form | goes: a copy of what the World knows. It waits for the split of `editor_players.rs` |
| the random numbers of the menus | `native_runtime.rs`, once for each platform | the UI thread | stay: the game's results never depend on them |
| `RUNTIME` | `iced_ui/runtime.rs` | the graphics thread | stays: the overlay, which must be dropped on that thread |
| `THREAD` | `ui_host/sgvw.rs` | a trace, off by default | stays: the number of the thread |
| `PANIC` | `ee_fuzz` `runner.rs` | the fuzzer's runs | stays: a test tool |
| `EDITORS`, `FORMS`, `HOT_KEYS`, `GRABS`, `LOBBY`, `SHELL`, `MODEL`, `MENUS`, `SAVE_LOAD`, `SCENARIO_SCREENS`, `SETTINGS`, `MAIN_GAME_OPTIONS`, `LAUNCH`, `LIVE`, `SERVICE` | `editor`, `ui_runtime`, `input`, `lobby`, `menu`, `iced_ui` | the UI thread | stay: the state of the screens. No other thread can reach it, so nothing waits. See below why they are not one value |

Why the screens' state is not one value that the UI thread hands down: one event starts another inside it. A menu pushes a
screen, and the screen's opening event runs while the first event still has its own state. So the value would have to
go through every host function that takes the World today, some hundred of them. It would free no lock and end no wait,
because there is none.

Gone too: the time of the editor's scripted steps and the actions they keep (`CLOCK`, `KEPT`). They are the script's
(`sed_run.rs` `EditorScript`), which its thread owns: a step takes them to the UI thread, and its answer brings them back.

Gone: the depth of the nested map edits (`map_capture.rs`), which is with the capture's other open scopes in the World
(`World::map_edit_scope`).

The compiler of the db tables (`TEXT_DIRECTORY`, `CONTENT` in `db_text.rs`) is a value of the start, `DbText`, which ends
with it. Before, the texts of all tables stayed in memory for the whole run.

`NESTED_WRITES`, with `world_write_lock` and `world_read_lock`: the paired calls of the UI thread (`UiLock`, the queue's
`with_batch`), of a player's slot information, of the editor's text files and of the scene's release, and 15
`WorldReadGuard`s. All of them had the World in hand as an argument. It is lent only to a thread that holds the gate, so
each could only count a level of nesting.

What the mods' handlers ask of the scenario editor (`WAITING` in `mods/editor.rs`) belongs to the editor it is asked of.
Its form has the list (`editor_mods.rs` `Requests`), and the other threads get it with the view of the editor.

## Atomics and values made once

The atomics that belong to the process, outside tests (24 December):

| Value | Where | Verdict |
|---|---|---|
| `NEXT` in `PanelKey`, `FormKey`, `post_dialog`; `NEXT_ID` of the windows; `LAST` in `enter_catalog`; `COUNTER` of the temporary files; `THREADS` in `sgvw.rs` | `ee_game`, `ee_base` | stay: numbers that nothing else in the process may have. They hold no state of a game or a window |
| `OPEN`, `SHOWN` | `lobby/shell.rs` | stay: the lobby tells them to the graphics thread, which asks at each frame. They go to the owner of the screens when there is one |
| `LOCK_READY` | `sim_world.rs` | stays with the gate, which the process has once |
| `ASKED`, `STARTED_IN` | `restart.rs` | stay: the program starts itself again after everything else has ended |
| `ACTIVE`, `CURRENT` | `plat_core/sim_clock.rs` | stay: the test drivers' time scale, which every clock of the process follows |
| `IN_VERIFY` | `error/mod.rs` | stays: a failure inside the report of a failure |
| `ONCE`, `BEGUN`, `WRITTEN`, `RECENT`, `NOTED` | `ee_game_platform` `fault.rs`, `crash_report.rs` | stay: the handlers of a crash, which can take no lock and get no argument |
| `PAINTED`, `BITMAP_HANDLE`, `MEMORY_DC`, `SIZE` | `ee_game_platform` `splash.rs` | stay: Windows calls the window procedure, and hands it nothing of ours without unsafe code |
| the 13 counters of `ee_data_startup` | `ee_data` | stay: a measuring program's allocator |
| the 19 of the UI fixture | `fixture/{boxsel,force,host,lobby,orders,poll,scene}.rs` | a test driver's; they are looked at when its operations have their types |

Gone:

- `SCROLL_VELOCITY_X`, `_Y`: an edge scroll and the copies of it that it posts share their speed (`ScrollVelocity`). The game's
  and the editor's scroll have one each.
- `CONNECTION`, the answer of the host to a client of a launched game: a field of the client's session (`accepted`). An
  answer that comes late from a session given up cannot reach the next one any more.
- `REPORTED`, with `rts/units.rs`: a check that a living unit has a number.

What `OnceLock` and `LazyLock` hold in `ee_game` and `ee_render`:

| Value | Where | Verdict |
|---|---|---|
| `OWNER`, twice | `lib.rs` | stays: the root, from which everything else is passed down |
| `ACTIVE`, `NONE`, `LIMITS` | `mods.rs` | stay: the mods of this run of the program, which nothing changes |
| `PRESENTATION` | `mods/presentation.rs` | stays: the handlers of the mods in `ACTIVE`, made once from them and alive in the menus and through every game |
| `DIR`, `AIS`, `MENU`, `HASH`, `CHOICES` | `cp_engine.rs` | stay: read once from the computer players' files |
| `STRINGS`, `MOD_EPOCHS`, `MOD_MAP_SIZES`, `THEME`, `HEIGHTS` | `lobby/strings.rs`, `iced_ui/theme.rs`, `startup.rs` | stay: texts, colours and font sizes, the same for the whole run |
| `DATABASE`, `SETTINGS` | `database.rs`, `global_objects.rs` | not values made once: a table and the settings behind their locks, see above |
| `GATE` | `sim_world.rs` | stays as long as other threads than the physics thread enter the World |
| `PLAYED` | `game_log.rs` | stays: what every exit of the program waits for, also one from a failed check |
| `DRIVER` | `sim_driver/driver.rs` | stays: EE-SIM's own, which its program makes once |
| `LOG`, `SINK`, `LEVEL`, `DIRECTORY`, `START` | `window_pump.rs`, `sgvw.rs`, `texture_pack_log.rs`, `fixture/poll.rs` | stay: read once from the environment, for diagnostics and the test driver |

Gone: the fixture's `MESSAGE_HOOK` (a field of the `WorldCell`, beside the tick's), the minimap's `LIGHT` (computed when the
terrain is drawn), the mods' `ANY` (asked of the mods at each frame), the graphics thread's `THREAD`
(`WorldCell::graphics_thread`, beside the graphics system it draws with; `rts/graphics.rs` `GraphicsLink`), the
game's `MOUSE` (`WorldCell::mouse`; `rts/mouse.rs` `GameMouse`), its `GAME_WINDOW` (`WorldCell::window`; `ee_render`
`window.rs` `GameWindow`) and the window's `REDRAW` (with the graphics thread's state). The window was behind a mutex, and a
second one inside held it through each of the platform's calls. It is opened once and never replaced, so the value needs
no lock: the window's number is set once, and the size stands beside it in one atomic.

Stays: `DATA_PATH` (`startup.rs`), the folders and archives that this run of the program reads. The loaders ask for it on
their own threads, before there is a game. Its lock is held while one `Arc` is copied.

## The locks of `ee_render`

Read on 24 December on `b72c058319`, for one question: can two threads each wait for a lock the other has? By reading,
not by a run. I found no such pair.

| Lock | Where | Who, and in what order | Verdict |
|---|---|---|---|
| the graphics system | `renderer/system.rs` | the graphics thread for a whole frame; the UI thread at the start, the end, a display change and for a picture | stays. A second use on one thread, or one in a tick, stops the game with a message instead of hanging |
| the textures | `renderer/textures.rs` | the graphics thread inside the system; a loader alone. Files are read and pictures made outside it | stays, with the same two checks |
| the models: `loading`, `table`, `draws`, `released_entries` | `model_cache.rs` | always in this order | stay. `loading` is held while a file is read, so that two threads don't read one model twice; it can make a loader wait, not hang |
| a graphic's `loader`, `loaded` | `gfx/gobj_media.rs` | the loader puts the media in, a drawing looks at it. The load runs outside both | stay |
| the effects' `arena`, `managers`, `regions`, `queues`, a manager's `containers` | `gfx/effect_arena.rs`, `effect_obj.rs`, `manager_obj.rs` | the physics and the graphics thread, one at a time: whoever runs or draws the effects has the World | stay. Each is held for one look into a table. Only the test capture holds one (`containers`) while it takes another |
| one effect's own lock | `gfx/effect_arena.rs` | as above | stays: it is what lends an effect out once at a time. An effect changes the World and makes other effects while it runs, so it cannot be a plain field of the World |
| the camera's record | `camera.rs` | all; held for one copy or one change | stays |
| the pointer's motion, the window, the screen's settings, the capture hook, the counts of the built models, the pack that is in use, the messages already given | `view/cursor.rs`, `window.rs`, `renderer/settings.rs`, `renderer/built_models.rs`, `renderer/texture_pack_log.rs` | two or more threads; held for one copy or one change | stay |

## Waiting for the main thread

`plat_winit::on_main` sends a closure to the main thread and waits for its answer. The main thread takes only `INPUT` and
`WINDOW` and never the World: a redraw request sets a flag (`rts/graphics.rs` `redraw_requested`). So a caller that holds
the World waits, but cannot deadlock there. The one long wait is a message box, which holds the main thread until the player
closes it.

`show_cursor`, `reset_cursor` and `start_text_input` need no answer and could be sent without waiting. They run when the
lobby or the window opens or closes, so little would be gained.

## The file handles

They are gone. A `FileHandle` was a number into one table for the whole process. A file is now borrowed (`&mut GameFile`)
from whoever opened it, down to the function that reads or writes a field:

- `ee_net` no longer records its message stream to a file. Only `ee_fuzz` and tests started that.
- The screens' files belong to the call that opens them. The scenario a game starts with belongs to the scenario's
  introduction (`menu/scenario_intro.rs`), which keeps names.
- The saves: `&mut GameFile` (`gamecpp/persistent.rs`) and `SaveFile` (`units/players/player_save.rs`) are or hold a borrow. A quick save, which waits
  for its tick, owns its memory file (`MemFile`).

## The shutdown list

The entry (`gamecpp/entry.rs`) owns it as a `Shutdown` and runs it, last registered first. With the `update_saved_games`
command the list never runs, as before: its closures are dropped at the end, where the process-wide list kept them until the
process was gone.

## Open

Nothing.

## The locks of `ee_audio` and `ee_net`

Read on 24 December on `62116d0581`, for the same question. By reading, not by a run. I found no pair that waits for each
other. In `ee_net` three queues had two locks each, one inside the other; they have one each now.

`ee_audio`, in the order in which they are taken:

| Lock | Where | Under it | Verdict |
|---|---|---|---|
| the screens' music | `sound/managerobj.rs` `menu_music` | the manager | stays. The track is decoded outside it |
| the manager | `sound/managerobj.rs` `state` | the path, the nodes, the mixer's channels | stays. A sound's file was read and decoded under it, so a sound that started meanwhile waited for the disk, perhaps in a tick with the World in hand. A load asks under the lock whether the file is needed, decodes it with the lock free, and takes the lock again for the rest |
| the conductor | `sound/conductorobj.rs` `playback` | the mixer's music source, the performance | stays |
| the mixer's `sources`, then the performance; its `state`, `stats` | `mixer/mixer.rs`, `dmusic/seam.rs` | nothing else | stay: the device's thread takes them for each buffer |
| the mixers, managers and nodes of the engine; the path; the device | `sound/engine.rs`, `managerobj.rs`, `mixer/plugin.rs` | nothing | stay. The device's thread is waited for outside all of them |

A load that finishes after another load of the same sound uses the first load’s sample. A load that finishes after
shutdown finds no categories and fails. In both cases the temporary sample goes back to the mixer when the load
returns. The sound objects’ replay tests both orders by making the second call during the file lookup.

`ee_net`:

| Lock | Where | Under it | Verdict |
|---|---|---|---|
| the server's tick | `net/server.rs` `sct_lock` | the World, and all the locks below | stays: tick first, then the World (rust-game1.md, "Nested, in one order") |
| the server's inputs | `net/server.rs` `inputs` | nothing | one lock now. The second was held while the first playable tick took in a saved game's orders, and an input's filter can wait for the World. A save asks for the waiting orders with the World in hand. The orders that can wait there need no World, so nothing hung |
| the sent messages | `net/msgmgr.rs` `s` | nothing | one lock now |
| the client's incoming messages | `net/client.rs` `incoming` | nothing | one lock now. The second was held while a message was handled, with its wait for the World; the receiving thread waits for the end of that by an event anyway |
| the client's connection, answer, throttle and waiting inputs; the server's checks, reconnections, slots and waited-for messages; the tuning | `net/client.rs`, `net/server.rs`, `net/tune.rs` | nothing | stay: each for one read or one write |
| the protocol's session, the sockets, the relay's state, the clients of the TCP plug-in | `net/protocol.rs`, `net/tokio_host.rs`, `net/relay_host.rs`, `ee_net_tcp` | nothing | stay. Sockets are opened, waited for and closed outside them |
