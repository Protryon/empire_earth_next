# The locks and statics of ee_game (lane rust-game1)

Goal: fewer process-wide locks in `ee_game`, because every lock is a chance of a deadlock. Read on `d4fec742cd`.
Everything about hangs below was found by reading. None of them was reproduced.

## Counts

`python3 -I tools/port/game_statics.py` (test code left out; "lock" includes our own types around one):

| | lock | atomic | set once | thread local |
|---|---|---|---|---|
| All of ee_game | 116 | 48 | 25 | 55 |
| This lane's directories | 10 | 11 | 6 | 26 |

This lane's directories: `commands`, `sim_driver`, `rts`, `app`, `lobby` (not `launch.rs`), `iced_ui`, `ui_host`.

## The big locks

| Name | What | Where |
|---|---|---|
| gate | the World's read/write gate; `WorldCell::command` takes it to write, then the store | `sim_world.rs` |
| store | the mutex around the World's data; `inspect` and `update` take only this one | `ee_sim` `WorldStore` |
| frame | the UI's and the renderer's shared frame lock, recursive | `frame.rs` |
| graphics system | the renderer, for a whole rendered frame | `Graphics::access` |
| tick lock | the server's `sct_lock`: one communications tick | `ee_net` `server.rs` |

"Holds the World" below means the gate to write, and the store.

## Where a thread waits, or takes a second lock

### Can hang

| # | Who holds what | Waits for | Why it hangs |
|---|---|---|---|
| 1 | UI thread, the World: message 0x41b, `EE_SCREENS_UI_OP_SCREEN_CAPTURE` | the graphics thread to save the screenshot (`ScreenCapture::wait`, no time limit) | the graphics thread takes the World to handle 0x505 (`gamecpp/graphics.rs`). No race is needed: every screenshot request of the UI thread goes this way |
| 2 | **Fixed.** UI thread, the World: `comm_delete` in `clear_game`, `delete_communications`, `delete_session`, `become_client`, `saved_games.rs`, `entry.rs`, and `session::abandon` in `lobby_launch.rs` | the network threads to end (`stop_threads`, no time limit) | their callbacks take the World: `handle_message`, `handle_connection_lost`, `handle_start_game`, `process_system_message`, `filter_player_input`. One message in work at that moment was enough. Leaving a game was safe already: `cancel_game` does it with the World released. For the other callers the network thread now gives up: closing a session wakes the threads that wait for the World in its callbacks (`SessionWorld` in `session_objs.rs`, `WorldScope::guard_unless`), and their edit does not run |
| 3 | **Fixed.** The physics thread, the World: `server_remove` of a player who left without being booted (`ee_sim` `netmsg/session.rs`) | the tick lock | the server's send thread, which holds the tick lock for a whole tick and takes the World to deliver the tick to the host itself (`send_communications_tick`, `mm().send`, `process_system_message`); also a disconnection notice. One player leaving a host's game while a tick is delivered was enough. The removal runs inside a physics tick, so it cannot take the tick lock first: it takes none now, and the message manager's own lock guards the slot |
| 4 | UI thread, the World: `pause_graphics` (`ui_calls.rs`, `startup.rs`), `resume_graphics` (`server.rs`, `ui_objects_ffi.rs`), `load_main_screen` (`message.rs`), the queue barrier in `clear_game` and `EE_SCREENS_UG_OP_RELEASE_SCENE`; `editor_whole_ffi.rs` `pause` lets go of the gate but not of the store | the graphics thread to answer a message | it handles its queue in order, and 0x504 (release the scene, posted by the loader) and 0x505 (screenshot) take the World. If one is queued ahead, the answer never comes. `sim-no-locks.md` says these waits end by themselves: only without such a message |
| 5 | Quit (`startup.rs` `stop_workers`), the World | the loader, the graphics thread and the music thread to end | the loader runs `owner.command`; the graphics thread as in 4; the music thread reads the epoch with `owner.inspect` when it starts a song |
| 6 | UI thread, the World: `stop_physics`, `clear_game` | the physics thread to stop its timer | in `sim-no-locks.md`; the branch `rust-load-hang` fixes the UI's part |
| 7 | UI thread, the store: `ee_preload_wait_for_queue` | the loader's queue | in `sim-no-locks.md` |
| 8 | `persist_save.rs` `unmute`, the World | one rendered frame | in `sim-no-locks.md` |
| 9 | `ActionBorrow::take` (`game_actions_cpp_host.rs`), perhaps the World | another thread to give an action back | only if two threads run one action; no such case found |
| 10 | A scripted editor step (EE-SIM), the World: `drain_editor_queue` | the editor's loader | its jobs run `owner.command`. Test driver only |
| 11 | **Fixed.** UI thread, the session's selection lock (`SessionLock::Fast`): `prepare_input` of a unit selection. The UI sends its inputs after it has released the World | the World | the physics thread holds the World for a tick and takes the selection lock for each order and selection of any player in it (`msg_host.rs` `Network::execute`). Selecting a unit while a tick executed an order was enough. The selection now enters the World first |

One cure fits most of these: the wait takes a `ReleasedWorld` (branch `rust-load-hang`), so that a wait inside an edit
does not compile. For 1 there should be no wait at all: the graphics thread can finish and drop the request itself.
For 6 there is a second cure on the physics side: a thread waiting for the gate that also sees its stop request.

### Holds up others, but ends

| Who holds what | For how long |
|---|---|
| `game_actions_ffi.rs` `reconnect`, the World | 7 s asleep, then a connect. **Stays.** Not a hang: the connect waits for no thread that needs the World, so the game freezes and goes on. Changing it is not safe without a test: with the World released, the old host's late messages would run in the middle of the migration, and the LAN driver plays two machines while this needs three |
| `persist_save.rs` `mute`, the World | 642 ms asleep |
| `editor_selt_ffi.rs` `LoadHost::sleep`, the World | 1 ms in each pass |
| `lobby_launch.rs` `pump`, `PHASE` | nothing now: the UI thread owns the launch, the `lobby-launch` thread answers by a channel |
| `protocol_live.rs` and `lan_protocol_live.rs` `with` | nothing now: only the UI thread has the lobby services |
| `lobby/shell.rs` `help_state`, `SHELL` | nothing now: the shell is the UI thread's |
| the renderer, the graphics system | a frame, with the store (`frame_starting`), the lobby lock and `MAILBOX` taken inside. Nothing that holds the store or the lobby lock may ask for the graphics system |

### Nested, in one order everywhere it was read

| Order | Where |
|---|---|
| frame, then the World | the renderer. It only tries for both (`try_lock_frame`), so the UI may take them the other way round (every `FrameGuard` inside a command) |
| gate, then server queue or save queue | `physics.rs` `drain_input`, `init`, `serve_load_save_requests`. `filter_input` and `client_message` take the queue inside the World too |
| tick lock, then the World | the server's connect and disconnect paths. Nothing takes them the other way since hang 3 was fixed |
| the World, then the session's locks (selection, slot search, removal) and the lobby options' lock | everywhere since hang 11 was fixed. An order's stamp takes the selection lock alone |
| the server's inputs lock, then the selection lock | the send thread, for the orders a save brought back. Nobody asks for the inputs lock with the selection lock in hand |
| gate, then `SENDER` | `rts/physics.rs` posts to the renderer. `SENDER` is held for the post only |
| `MEDIA_LOCK` or `TABLES_LOCK`, last | held for counters and unloading, not for loading. `wait_loaded` waits for another thread's load, which does not need the World |
| record locks (`global_objects.rs`), last | a second use on one thread panics instead of hanging |

## The statics of this lane

UI = the UI thread, G = the graphics thread, P = the physics thread, F = the fixture's thread (tests), L = `lobby-launch`.

| Static | File | Threads | Held across | Verdict |
|---|---|---|---|---|
| `PHASE`, `PLAYING` | `iced_ui/lobby_screens/lobby_launch.rs` | UI (thread local) | - | done: no lock |
| `CONNECTION` | same | UI, network | - | stays: one flag from the network |
| `SERVICE` | `iced_ui/lobby_screens/protocol_live.rs` | thread local, UI | - | done: no lock. F reads the lines the UI thread leaves at the end of each pump (`fixture/lobby.rs`) |
| `LIVE` | `iced_ui/lobby_screens/lan_protocol_live.rs` | thread local, UI | - | done: the same |
| (gone) `CURRENT` | `iced_ui/lobby_screens/banner.rs` | - | - | done: the old lobby's downloaded banner. Nothing could set one any more, so the skin's own is drawn |
| `MAILBOX` | `iced_ui/mailbox.rs` | UI, G, F | nothing | stays: it is the message box between UI and G |
| `SPRITE` | `iced_ui/minimap_flare.rs` | G | nothing | a field of G's UI runtime |
| `RUNTIME` | `iced_ui/runtime.rs` | G (thread local) | - | stays |
| `THEME`, `ONCE` | `iced_ui/theme.rs` | any | - | stay: set once |
| `SENDER` | `rts/graphics.rs` | all | one post | stays until the renderer has an owner every caller can reach |
| `RECORDS` | `rts/graphics.rs` | G, few reads by UI | nothing | next: the graphics thread owns its state, the UI's new surface comes by message. Waits for rust-dx1-land and rust-ops2's screenshot flag, which change the same functions |
| `REDRAW` | `rts/graphics.rs` | main, G | - | stays: one flag |
| `ON_GRAPHICS_THREAD` | `rts/graphics.rs` | thread local | - | stays: guards a wait of G for itself |
| `GRID_MODE` | `rts/render_objects.rs` | UI, G | - | stays: one flag from the editor to the renderer |
| `MOUSE` | `rts/ge_direct.rs` | UI, G | nothing (the `Arc` is cloned out) | set once |
| `MIN_X`, `MIN_Y`, `TILE_SIZE` | `rts/mouse.rs`, `rts/map.rs` | - | - | done: fields of the mouse and of the map |
| `REPORTED` | `rts/units.rs` | P | - | stays: one log line |
| `AFTER_TICK` | `rts/physics.rs` | P | - | stays: set once by EE-SIM |
| `ACTIONS` | `commands/runtime.rs` | all | one push or pop | the posted queue stays (a message queue). Its undo and redo lists, two locks inside it, are always empty: no action is undoable, and nothing posts `EditorUndo` or `EditorRedo`. Whether the editor gets an undo is the owner's decision; without one they can go, with their recorded test |
| `SCROLL_VELOCITY_X`, `_Y` | `commands/game_actions.rs` | UI | - | stay: two numbers, no lock |
| `OPEN`, `SHOWN` | `lobby/shell.rs` | UI, G | - | stay |
| `SHELL` | `lobby/shell.rs` | thread local, UI | - | done: no lock. It has `WIDTH` and `HEIGHT` now |
| `LOCK` | `lobby/shell.rs` | UI, G | the game's scene, or its showing | keeps the lobby from opening in the middle of a scene; G can read `SHOWN` once a frame instead. Goes with `RECORDS`: both are in `render()` |
| `LOBBY` | `lobby/lobby_form_ffi.rs` | thread local, UI | - | done: no lock |
| `STRINGS` | `lobby/strings.rs` | any | - | stays: set once |
| `DRIVER` | `sim_driver` | driver, UI, P | - | stays: set once. `FIRST` is a field of it now, and it has three locks fewer (`chosen`, `game_index`, `left_game`) |
| `CLOCK` | `sim_driver/sed_run.rs` | thread local, UI | - | done: the scripted editor's clock, no atomic |
| `ROTATE`, `MOVE`, `PLACE` | `sim_driver/sed_steps.rs` | UI | - | stay: numbers of the test driver, no lock |
| `DEPTH` | `app/map_capture.rs` | thread local | - | stays |
| `BUILDER_CIV` | `ui_host/ui15a_direct.rs` | thread local, UI | - | a field of the civilization builder later |
| (gone) `MF_TILES`, `PLACEMENT`, `SH_KEY`, the saved-game check's options and problems, the campaign editor's lists and files | `ui_host` | - | - | done: arguments and results |
| `KEPT` | `ui_host/scratch/values.rs` | thread local, UI | - | done: no lock and no atomics. It took the place of `DEBUG_SOUND` and of three atomic handles that the census does not see (a macro made them) |
| the 8 cells; `EDITOR_PATHS`, `PICKER_PATH` | `ui_host/scratch` | thread local | - | return values |
| `STRINGS`, `SPECS` | `ui_host/str_direct.rs`, `fs_direct.rs` | any | - | stay: set once |
| `LOBBY_SAVE` | `ui_host/fs_direct.rs` | thread local, UI | - | the lobby's chosen save, which took the place of `HEADERS`, `LOBBY_HEADER` and `LOBBY_FILE`; a field of the lobby's form later |
| `SINK`, `THREADS`, `THREAD` | `ui_host/sgvw.rs` | any | one line written | stay: a trace that is off unless asked for |

`LOBBY_SAVE`, `LOBBY`, `SERVICE`, `LIVE`, `SHELL` and `KEPT` are empty on every thread but the UI's, so a use on a wrong thread would go
unseen. All go through `ui_objects::check_ui_thread`, which writes `ERROR: the lobby's save was used on thread ...` to stderr (the
harness's `game.log`) and stops a debug build.

## The statics of other lanes

Not edited here. "Set once" and test-only statics (`fixture/`) are left out.

| Statics | Where | Threads | Verdict |
|---|---|---|---|
| `GATE`, `LOCK_READY` | `sim_world.rs` | all | the gate stays until nobody but P reads the World; `COUNTS` with it |
| `COPY` (frame), `REDRAW` | `frame.rs` | UI, G | goes when G draws only from snapshots |
| the 9 `RecordLock`s and the records they guard, `WEATHER`, `NAMES`, `RECORDS` | `gamecpp/global_objects.rs` | UI, P, network | settings: a published `Arc`; world records and options: fields of the session. The largest single gain |
| `CLASSES`, `FUNCTORS` | same | P, UI | rows of the session's calamity table |
| `ACTIONS`, `AVAILABLE`, `RETIRED` | `gamecpp/game_actions_cpp_host.rs` | UI, P, ScenEdit | an action moved into its message, so no table and no wait (hang 9) |
| `CAPTURES` | `gamecpp/render_to.rs` | UI, G | the request carried by its message (hang 1) |
| `SESSIONS`, `CHUNKS`, `mrecord::RECORDS`, `netrecord::RECORDS` | `gamecpp`, `lle` | UI, P, network | sessions stay for now; messages owned by their queues |
| `MANAGER` | `gamecpp/music_io.rs` | UI, P, music | commands by a channel; the epoch sent with the song (hang 5) |
| `STATE` | `preload.rs` | UI, loader | stays: the loader's queue |
| `MEDIA_LOCK`, `MEDIA_CATALOGS`, `TABLE`, `MUSIC` | `preload_media.rs` | UI, P, loader | the catalogs belong to the session; the lock stays with the loader |
| `TABLES_LOCK`, `TERRAINS`, `TERRAIN_AMBIENT`, `TERRAIN_COLORS`, `CLIFFS` | `gamecpp/db_media.rs` | UI, G, loader | tables published once loaded |
| `LISTS`, `POOLS`, `SNAPSHOT`, `LINKS`, `MANAGERS`, `GAME_VIEWPORT`, `CURRENT`, `DISPLAY` | `gamecpp` render objects, `rast.rs` | G, few by UI | owned by the render objects; the viewport published |
| `PICKER`, `SECTION` | `gamecpp/picker.rs` | UI, G | the pick from the frame's published lists |
| `HEIGHTS`, `DATA_PATH`, `GAME_WINDOW`, `LOCKS`, `LISTS` (`state.rs`), `MISSING`, `UPDATE_EVENTS`, `START_EVENTS` | `gamecpp` | mostly UI | owned state |
| `FORMS`, `STATE`, `EVENTS`, `MANAGER`, `UI`, `SCREENS_UI_EVENT_STATE` | `ui_runtime` | UI; P and others post events | the forms are UI state; an event is owned by its message |
| `LIVE`, `HOT_KEYS`, `STATE` (`cu_direct.rs`), `GRABS`, `EDITOR_TOOLS` | `input` | UI | UI state |
| the forms' states (`MENUS`, `SETTINGS`, `CHAT_LOG`, `SAVE_LOAD`, `SCENARIO_SCREENS`, `MAIN_GAME_OPTIONS`, `MODEL`, `INTRO_FORMS`, `SAVE`) | `menu` | UI | UI state |
| `BOUNDS`; `OBJECTS` | `hud` | UI, G; UI | published with the HUD; UI state |
| `EDITORS`, `REGISTRY`, `GROUPS`, `ACTIONS`, `OUTPUT_NAMES`, `INFO`, `SAVED_MAIN_FORM` | `editor` | UI; `REGISTRY` ScenEdit too | fields of the open editor; its loader's sender too |
| `CIV_BUILDER`, `STATE`, `EDITABLE`, `CHUNK`, `BYTES`, `PDCS_UPGRADES`, `CB_PLAYERS` | `civilization` | UI | fields of the open builder; the buffers locals |
| `CAMPAIGNS`, two `STATE`s of random numbers | `campaign.rs`, `native_runtime.rs` | UI; UI | the UI's campaign; stay |
| `LOAD` | `lobby/launch.rs` | UI, network | the network session |

The verdicts here come from the types and the callers' names, not from every caller. Check the callers before a change.

## Order of work

The first counts, on `d4fec742cd`: 143, 59, 25, 46 for all of ee_game, and 37, 22, 6, 17 for this lane.

1. Done: `lobby_launch.rs`, no lock across network calls, the launch owned by the UI.
2. Done: `protocol_live.rs`, `lan_protocol_live.rs`, `shell.rs`, no file read or second lock under theirs. `LAUNCHER` is gone.
3. `rts/graphics.rs` `RECORDS`, after rust-ops2's change to the graphics thread is in. The mouse's two and `TILE_SIZE` are done.
4. The UI-only ones: `ui_host/scratch`, `ui15a_direct.rs`, the scroll velocity.
5. In `gamecpp`, once it is free: the record locks, the actions' table.
