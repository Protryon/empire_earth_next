# The locks and statics of ee_game (lane rust-game1)

Goal: fewer process-wide locks in `ee_game`, because every lock is a chance of a deadlock. First read on `d4fec742cd`.
The hangs in the table were found by reading, and none of them was reproduced. The one under "A hang this lane made" was.

## Counts

`python3 -I tools/port/game_statics.py` (test code left out; "lock" includes our own types with one in them):

| | lock | atomic | set once | thread local |
|---|---|---|---|---|
| All of ee_game | 13 | 34 | 28 | 21 |
| `gamecpp` | 5 | 0 | 4 | 1 |
| The first seven directories below | 2 | 4 | 6 | 6 |

Until 2026-12-23 the script called a type it did not know a lock (a table of functions, the allocator, a struct of
atomics). The old way it called eight more of them locks.

The first seven directories: `commands`, `sim_driver`, `rts`, `app`, `lobby` (not `launch.rs`), `iced_ui`, `ui_host`.

## The big locks

| Name | What | Where |
|---|---|---|
| gate | the World's read/write gate; `WorldCell::command` takes it to write, then the store | `sim_world.rs` |
| store | the mutex around the World's data; `inspect` and `update` take only this one | `ee_sim` `WorldStore` |
| graphics system | the renderer, for a whole rendered frame | `Graphics::access` |
| tick lock | the server's `sct_lock`: one communications tick | `ee_net` `server.rs` |

"Holds the World" below means the gate to write, and the store.

## Where a thread waits, or takes a second lock

### Can hang

| # | Who holds what | Waits for | Why it hangs |
|---|---|---|---|
| 1 | **Fixed.** UI thread, the World: the screenshot request | the graphics thread to save the picture | the graphics thread takes the World for the scene. The wait holds no World now, and the picture's request travels in its message: no table of requests, no lock |
| 2 | **Fixed** (rust-ops3: a network thread that waits for the World gives up when its session closes). UI thread, the World: `comm_delete` in `clear_game`, `delete_communications`, `delete_session`, `become_client`, `saved_games.rs`, `entry.rs`, and `session::abandon` in `lobby_launch.rs` | the network threads to end (`stop_threads`, no time limit) | their callbacks take the World: `handle_message`, `handle_connection_lost`, `handle_start_game`, `process_system_message`, `filter_player_input`. One message in work at that moment is enough |
| 3 | **Fixed.** The physics thread, the World: `server_remove` of a player who left without being booted (`ee_sim` `netmsg/session.rs`) | the tick lock | the server's send thread, which holds the tick lock for a whole tick and takes the World to deliver the tick to the host itself (`send_communications_tick`, `mm().send`, `process_system_message`); also a disconnection notice. One player leaving a host's game while a tick is delivered was enough. The removal runs inside a physics tick, so it cannot take the tick lock first: it takes none now, and the message manager's own lock guards the slot |
| 4 | **Fixed.** UI thread, the World: `pause_graphics` (`ui_calls.rs`, `startup.rs`), `resume_graphics` (`server.rs`, `ui_objects_ffi.rs`), `load_main_screen` (`message.rs`), the queue barrier in `clear_game` and `EE_SCREENS_UG_OP_RELEASE_SCENE` | the graphics thread to answer a message | it handles its queue in order, and 0x504 (release the scene, posted by the loader) and the screenshot took the World: with one of them queued ahead, the answer never came. Both go behind the later messages now while another thread has the World, and the screenshot's asker waits for the screenshot, not for the queue |
| 5 | **Fixed.** Quit (`startup.rs` `stop_workers`), the World | the loader, the graphics thread and the music thread to end | the loader runs `owner.command`; the graphics thread as in 4; the music thread reads the epoch with `owner.inspect` when it starts a song |
| 6 | **Fixed.** UI thread, the World: `stop_physics`, `clear_game` | the physics thread to stop its timer | in `sim-no-locks.md`. Both take a `ReleasedWorld` now, so they can't be called inside an edit |
| 7 | **Fixed.** UI thread, the store: `wait_for_queue` | the loader's queue | in `sim-no-locks.md` |
| 8 | **Fixed.** `persist_save.rs` `unmute`, the World | one rendered frame | in `sim-no-locks.md` |
| 9 | **Fixed.** `ActionBorrow::take` (`game_actions_cpp_host.rs`), perhaps the World | another thread to give an action back | only if two threads ran one action; no such case found. It is refused at once now |
| 10 | **Fixed.** A scripted editor step (EE-SIM), the World: `drain_load_thread` | the editor's loader | its jobs run `owner.command`. The UI thread only finds the loader now; the driver's own thread waits, without the World |
| 11 | **Fixed.** UI thread, the lobby's options to write: `start_scenario_editor` | the old session's network threads to end (`comms_delete`) | they take the options for a player's ping, slot or connection, and only a wait for the World gives up when a session closes. The old server ends before the options are locked now |
| 12 | **Fixed.** The network thread that starts the game (`server.rs` `start_physics`), the World | the physics thread to read the start | the physics thread reads its messages in their order, and the end of a scenario's message (`WorkerMessage::Dialog`) needs the World. Such a message can outlast its game, as its voice does. Nobody waits for a start now: `timer_on` is true from the moment it is posted, and only whoever stops the timer waits |

One cure fits most of these: the wait takes a `ReleasedWorld` (branch `rust-load-hang`), so that a wait inside an edit
does not compile. For 1 there should be no wait at all: the graphics thread can finish and drop the request itself.
For 6 there is a second cure on the physics side: a thread waiting for the gate that also sees its stop request.

### A hang this lane made, and what it teaches

411a9adb91 put the frame's render lists and its pools under one lock. The fill of a render unit has the pools, and from
there it reports a selected unit and the unit under the mouse to the lists. The graphics thread waited for itself with
the World in hand, and every other thread waited for the World. All windowed games stopped at their first frame; no
unit test and no headless game fills a render unit, so all of them passed. It never left the lane's branch.

- Before two locks become one, look for a call from inside the first to the second: through a host or callback trait too.
- A lock that lends its data to a closure belongs in a `Record` (`gamecpp/record.rs`): a thread that comes back to it
  panics with the record's name instead of waiting.
- Better still, lock once and hand the value down. The frame's lists did so first, and need no lock since
  (`FillState::lists`): the compiler refuses the second access. Their pictures are
  the same as with the lock: 45 of 45 (`render_compare.py`: effects, the revealed map, the editor; no pixel differs).
- A slice that touches drawing needs a windowed game (`posix_game.py --exercise random-game`) before it is sent.

### A wait that did not wait

The barrier of the graphics queue was one event that stays set, and nobody reset it. Only the first barrier of a run
waited; each later one returned at once, with the scene's messages still queued. Every waiter now posts a mark with a
number of its own and waits until the graphics thread has reached it. (Now a waiter's request holds its answer: see "The
graphics thread's requests".)

### Holds up others, but ends

| Who holds what | For how long |
|---|---|
| `game_actions_ffi.rs` `reconnect`, the World | Seven seconds asleep, then a connection attempt. Releasing the World here would let late messages from the old host run during the transfer. See [the three-player checks](#the-change-of-host). |
| `persist_save.rs` `mute`, the World | 642 ms asleep |
| `editor_selt_ffi.rs` `LoadHost::sleep`, the World | 1 ms in each pass |
| `lobby_launch.rs` `pump`, `PHASE` | nothing now: the UI thread owns the launch, the `lobby-launch` thread answers by a channel |
| `protocol_live.rs` and `lan_protocol_live.rs` `with` | nothing now: only the UI thread has the lobby services |
| `lobby/shell.rs` `help_state`, `SHELL` | nothing now: the shell is the UI thread's |
| the renderer, the graphics system | a frame, with the store (`frame_starting`) and `MAILBOX` taken inside. Nothing that holds the store may ask for the graphics system |

### Nested, in one order everywhere it was read

| Order | Where |
|---|---|
| frame, then the World | the renderer. It only tries for both (`try_lock_frame`), so the UI may take them the other way round (every `FrameGuard` inside a command) |
| gate, then server queue or save queue | `physics.rs` `drain_input`, `init`, `serve_load_save_requests`. `filter_input` and `client_message` take the queue inside the World too |
| tick lock, then the World | the server's connect and disconnect paths. Nothing takes them the other way since hang 3 was fixed |
| the World, then the mods' handlers (`mods/presentation.rs`, `mods/running.rs`), then the small locks (the panels, the audio counts, `WAITING`) | the UI and the graphics thread, while a script runs. `shown_forms` asks the handlers without the World and takes nothing else. The simulation leaves its events in a list and never waits for these handlers |
| record locks (`global_objects.rs`), last | a second use on one thread panics instead of hanging |

## What is left, and the way out of each

Read on `47ec508f82` (batch twenty). Threads as below; Lo = the loader, N = a network thread, M = the music thread. "Copy" means the lock
is held while one `Arc` or a few numbers are copied, and nothing else is taken under it: it cannot take part in a
deadlock, only cost time.

### Locks (37 at the first count, 13 now)

| Static | File | Owner; others | Way out |
|---|---|---|---|
| (gone) `FORMS`, `STATE` | `ui_runtime/world_form.rs`, `world_stack.rs` | UI | done: thread locals of the UI thread. The ids of the open forms are published in the screens' mailbox, and what another thread wants of a form is a `UiSignal` |
| (gone) `LIVE`, `HOT_KEYS` | `input/hotkeyobj.rs` | UI | done: one registry in a thread local |
| (gone) `EDITORS` | `editor/editor_form_ffi.rs` | UI | done: a thread local. What the renderer and the fixture need of the open editor is `EditorView`, published at the end of each UI pass; its selection and the angle of the next unit are in the World's `EditorInput` |
| (gone) `MANAGER`, `UI` | `ui_runtime/ui_objects.rs` | UI; all post to it | done: a run makes each once, so they are set once and read without a lock (`OnePerRun`). The end of the UI closes its queue, which drops what nobody handled |
| `MAILBOX` | `iced_ui/mailbox.rs` | UI and G | stays: it is the message box between the two. All its uses are read (2026-12-24): each holds it for a look or a store. The one that read files under it, the first use of the main panel's layout, reads them before it now. Inside it only the signal queue (`request_modal`) is taken, and nothing takes the box while it holds that queue |
| (gone) `REGISTRY` | `gamecpp/game_actions_cpp_host.rs` | UI; P and Lo make actions | done: see "An action is a value" |
| (gone) `ACTIONS` | `commands/runtime.rs` | UI; all post | done: the queue is a field of the interface (`EeScreensUserInterfaceFields::actions`). The lock in it stays: it is held for one push or pop |
| (gone) `RECORDS` | `gamecpp/mrecord.rs`, `lle/netrecord.rs` | UI, P, N | done: see "A message is a value" |
| `SESSIONS` | `gamecpp/session_objs.rs` | UI; N, P | stays: held to copy a handle or a few numbers, with nothing under it. Sessions as values would touch about 120 calls and leave as many locks as before |
| `SETTINGS`, (gone) `OPTIONS`, `TEXTS` | `gamecpp/global_objects.rs` | UI; P, N, G | a record with a check (a second use on one thread stops the game instead of hanging). The settings' texts and the last game's options are fields of it. A text is a value now: the function that makes a message returns it, and one that fails returns why. No text is found by a number any more |
| (gone) `MANAGERS` | `gamecpp/fx_world.rs` | the World, by a number; G | done: the renderer's `LiveEffects` keeps them, one table a session, found by a typed handle that the World has. Its lock is held to copy one `Arc` |
| (gone) `MANAGER` | `gamecpp/ambient_io.rs` | G plays; UI switches it on and off | done: a field of `GraphicsWorker`, switched by the message `AMBIENT_SOUNDS`; the sounds' records are in `DATABASE` |
| (gone) `MANAGER` | `gamecpp/music_io.rs` | UI; G and M | done: the signals are `WorldCell::music`, set once; the thread is a value of the shutdown that ends it |
| (gone) `GAME_VIEWPORT` | `gamecpp/rast.rs` | G wrote each frame; UI and P read | done: the camera had the same value. It has the flat view of the whole map's picture too, and whoever asks for a view is given the camera |
| `DATABASE` | `gamecpp/database.rs` | UI and Lo; all read | copy. Stays: the published tables |
| (gone) `LAYERED`, `WANTED`, `READ` | `gamecpp/texture_layers.rs`, `mods/textures.rs` | G; the threads that read and make the mods' textures | done: fields of the graphics worker (`FillState`); see "The mods' textures" |
| `WAITING` | `mods/editor.rs` | UI; a mod's handler on any thread | stays: held for one line, with nothing under it |
| `DATA_PATH` | `gamecpp/startup.rs` | UI; all read | copy. Stays |
| (gone) `GAME_WINDOW` | `gamecpp/mod.rs` | UI; all read | `WorldCell::window`, without a lock |
| (gone) `SENDER` | `rts/graphics.rs` | all post to G | done: see "The graphics thread's requests" |
| `GATE` | `sim_world.rs` | all | stays until nobody but P reads the World |
| (gone) `COPY` | `frame.rs` | UI and G | done: see "The interface's picture" |
| `NONE` | `mods.rs` | any | no lock in use: the empty set of mods |
| `SINK` | `ui_host/sgvw.rs` | any | stays: a trace, off unless asked for |
| `SHARED`, `ORDER`, `HOLD_AT`, `STATE` | `fixture/` | UI and F | tests only; one mailbox between F and UI for the four |

Read again on `92dde033af` for one question: can two threads each wait for a lock the other has? Found by reading, not by a
run. I found no such pair among the statics above. Each one that stays says so in the code, with its reason.

A session's three locks (`session_objs.rs`) are gone, one commit for each. Why each could go:

- `Search` was taken by a connection request and by a ping's answer, both inside an edit of the World. It guarded nothing more.
- `Fast` was taken by the tick and a selection inside the World. Any other order took it without the World, but only to
  read the selection's number, one byte that is written in one step and only inside the World. The order still gets the
  old or the new number, and the UI thread no longer waits for the order that is running.
- `Attempt` kept two threads from removing the same player twice. The removal now starts by taking the player's seat
  (`take_seat`), and whoever gets the seat does the rest.

The test for the last one removes the same player from two threads, 1000 times. The leave message goes out once each time;
with the seat looked up and emptied in two steps, it goes out twice after a few rounds.

Two places are worth knowing:

- The mailbox was held while a UI sound was read from disk and played, so the graphics thread could wait for a file. It is
  held now only to look the sample up and to store it. Timed in three live sessions on the Linux machine, which has a fast
  disk and no sound card: the first click, with the file not in memory, took 1.2 to 1.3 ms, and the mailbox is held for
  2.5 to 3.8 us of that; later clicks took 9 to 12 us, now 1.1 to 1.9 us with the mailbox. "Took" is the whole step in the
  new code, which the old code did with the mailbox held; the old code itself was not timed.
- The server sends a tick under its tick lock and can wait for the World in it. The host's own connection request wants
  both too. The order is tick lock, then World, in the engine (`process_pending_player_inputs2`) and in the game
  (`filter_player_input`). It holds only because the UI delivers its messages after its edit has given the World back:
  `before_local_delivery` around the UI thread's two dispatches and around the window pump. A new place on the UI thread that
  asks for a connection inside a plain `WorldCell::command` would break it.

### Atomics (37 at the first count, 34 now)

An atomic makes nobody wait, so none of these can hang the game. One goes when it is a second copy of something, or when
one thread alone uses it and a value of that thread can have it. Read again on 24 December:

| Static | File | Threads | Stays or goes, and why |
|---|---|---|---|
| the 22 of `fixture/` | `fixture/` | UI, G, F | stay: the test driver's orders to the game's threads, 0 without `EE_TEST_UI` |
| `NEXT` (three), `LAST` | `hud/main_form_fields.rs`, `ui_runtime/world_form.rs`, `ui_runtime/ui_objects.rs`, `preload_media.rs` | any | stay: a number never given twice, so an old key can't name a new thing. (gone) The one in `global_objects.rs`: it numbered the texts |
| (gone) `NEXT` | `gamecpp/slots.rs` | P | went with `MANAGERS` |
| `THREADS` | `ui_host/sgvw.rs` | any | stays: the same, for the trace's threads |
| (gone) `SAVED_MAIN_FORM` | `editor/es_direct.rs` | UI | done: `ScenarioIntro::game_form`, beside the flag that is set with it |
| (gone) `MUTE_IN_BACKGROUND` | `gamecpp/preferences.rs` | UI | done: a second copy of a setting. The settings form no longer holds the settings while it calls the game |
| `SCROLL_VELOCITY_X`, `_Y` | `commands/game_actions.rs` | UI | stay for now: each posted scroll changes the speed for the next one, and posted actions share nothing else. The replay of the old game's log fixes that the speed is worked out when the action runs, not when it is posted |
| `CONNECTION` | `iced_ui/lobby_screens/lobby_launch.rs` | UI, N | stays: the server's answer, read once a pump. As a message, a late answer to the last try would arrive after the next try has begun |
| `WINDOW` | `lobby/shell.rs` | UI, G, F | stay: the graphics thread asks each frame whether the lobby has the window |
| `ASKED` | `restart.rs` | UI, main | stays: one flag from the Mods page to the program's last lines |
| (gone) `REDRAW` | `rts/graphics.rs` | main, G | with the graphics thread's state, in `WorldCell::graphics_thread` |
| `REPORTED` | `rts/units.rs` | P | stays: one log line, once |
| `LOCK_READY` | `sim_world.rs` | all | stays as long as `GATE`, which it speaks for |

### Locks inside values

The counts above are of statics only. A lock can also be a field of a value, and one in a value that a single thread has
guards nothing. These went:

| Lock | File | Now |
|---|---|---|
| a saved game's header | `gamecpp/persist_parts.rs` | plain fields. Whoever reads or writes a file has the header to itself |
| the scenario editor's civilization | `ui_runtime/world_form.rs` | an `Arc` without a lock: its points are set before the editor is registered, and nothing changes it after that |
| the wall and gate tools' `Placement` | `input/mouse_modes.rs` | an `Rc<Cell>`: only the UI thread has one |
| the physics thread's object and its four events | `rts/physics.rs` | five locks. The events are plain fields, there from the start; the thread is set once |

These stay, because more than one thread uses the value:

| Lock | File | Why |
|---|---|---|
| `Editable.choices` | `civilization/civ_edit.rs` | the edited civilization lies in the screens' mailbox, and the end of a game drops it there from whichever thread ends it |
| `SewActionRef`, `PaintRef` | `editor` | a posted action owns its record, and the queue takes actions from any thread |
| the terrains' `textures` | `gamecpp/db_media.rs` | the loader changes them on a published terrain |
| `TerrainViews`, `AlertChannels`, `VoicePool`, `PreloadQueue`, `FarmRoute`, `RunGraphics`, `CheatCodes`, `minimap::Published` | `gamecpp`, `rts`, `preload*.rs` | fields of the session's `WorldCell`, which every thread has. Each is held for one copy or one change of a table |
| the physics timer, its server messages, the save requests | `rts/physics.rs`, `physics.rs` | the network and the UI thread put in, the physics thread takes out |
| the mouse's smallest move | `rts/mouse.rs` | the UI and the graphics thread both move the pointer |
| the mods' handlers | `mods/presentation.rs`, `mods/running.rs` | a script runs on the UI, the graphics or the physics thread |
| `Driver`'s eight | `sim_driver/driver.rs` | EE-SIM only: the driver is watched from the UI and the physics thread |

### Thread locals (45 at the first count, 21 now)

| Static | File | Way out |
|---|---|---|
| `MENUS`, `SETTINGS`, `MODEL`, `LOBBY`, `SHELL`, `BUILDER_CIV`, `LOBBY_SAVE`, `SERVICE`, `LIVE`, `PHASE`, `PLAYING`, `KEPT` | `menu`, `lobby`, `iced_ui`, `ui_host` | stay: no other thread can reach them, so nothing waits (base-globals.md says why they are not one value) |
| `ARCHIVES` | `menu/file_archive.rs` | an archive is a value of the load that reads it |
| the 7 of `geometry.rs`, `EDITOR_PATHS`, `PICKER_PATH`, `CAMPAIGN_FILES`, `EDITOR_FILES` | `ui_host` | return values and arguments |
| (gone) `GRABS`, `AIRPORT_SHIFT`, `RALLY_SHIFT` | `input` | done: the grab scrolls are in the session's `UiRegistration` |
| (gone) `TECHS` | `editor/editor_seplx.rs` | done: a field of the World's `EditorInput` |
| `PENDING_INPUTS` | `gamecpp/net.rs` | stays: the inputs of the edit this thread is in, whose callers can be inside each other |
| (gone) `CONTENT`, `TEXT_DIRECTORY` | `gamecpp/db_text.rs` | done: the start of the game owns the compiler of the tables (`DbText`) |
| `CLOCK` | `sim_driver/sed_run.rs` | a field of the scripted editor |
| (gone) `RUNTIME` | `iced_ui/runtime.rs` | done: `GraphicsWorker::screens`. The worker is made on its own thread, since the screens may not change threads |
| `DEPTH`, `IN_RENDER_DRAW_PASS`, `COUNTS`, `GATED_EDITS`, `SIMULATING`, `THREAD` | `app`, `sim_world.rs`, `mods`, `sgvw.rs` | stay: what this thread is doing now |
| `TEST_WORLD` | `hud` | stays: tests (two more in `sim_world.rs` are under `cfg(test)`) |

### Order

1. The UI's own: the random numbers, the archives' numbers, `LOAD`, the hot keys, then the forms, the stack and the
   editors (9 locks and those inside each HUD).
2. The sound and the renderer: `ambient_io`, `music_io`, `SENDER`, `MANAGERS`, `GAME_VIEWPORT` (all five done), the loader's queue.
3. The actions as values, then the messages as values, then the sessions.
4. The settings' records; after them the screens' thread locals.

The settings' records. `SETTINGS` cannot be part of a hang: a reader gets a copy, and
every writer sets fields without asking for another record. So it is a matter of tidiness, in this order:

- Done: the texts have names (`SettingsTexts`), and the flat view of a whole map's picture is the camera's.
- `l5bc`, how hidden units are shown, stays: a key of the main game turns it, and the choice holds for every later game until
  the program ends, so it belongs neither to the editor nor to a World.
- What is left is written by the start of the program, the settings screen, the lobby and the editor. The graphics and the
  physics thread read single fields many times a frame; one copy for each frame and tick would do.
- Done: `OPTIONS` found a record by a number that was an address. The options are a value of the World and of the session,
  and the last game's options are a field of the settings.

## Does the pointer still follow the mouse? Forms against the old game (23 December)

With the open forms on the UI thread, that thread does more itself. So the time from a motion of the mouse to the picture
that shows the pointer at its new place was measured in live games, forms (8a3d702320) against the old game (c56af30c1f),
both with the repaired test driver. Lavapipe on 12 processors, `graphics.texture_filtering=1`.

The rule was set before the first pair: over all five pairs the bursts of motions later than 0.3 s are at most twice the
old game's plus two, and in each situation the 95 % value is at most 20 ms worse. Each pair ran one after the other with
the compilers paused; the order alternated. A pair with a load above 14 at the start or the end of a half was void, before
anyone looked at its result, and repeated.

**The five pairs that count** (load 7.3 to 13.8, 175 motions a situation and game, none left out): the rule holds.
Bursts 0 / 0.

| Situation | Median, old / forms | 95 %, old / forms | Longest, old / forms |
|---|---|---|---|
| menu | 10 / 10 ms | 17 / 21 ms | 29 / 28 ms |
| game | 25 / 26 ms | 43 / 45 ms | 167 / 89 ms |
| units chosen | 28 / 27 ms | 46 / 46 ms | 79 / 66 ms |
| a building's ghost | 29 / 29 ms | 48 / 50 ms | 91 / 56 ms |

**The four void pairs** (140 motions a situation and game), looked at after the fifth pair counted. Alone they would break
the rule. Bursts 2 / 0.

| Situation | Median, old / forms | 95 %, old / forms | |
|---|---|---|---|
| menu | 11 / 16 ms | 24 / 35 ms | |
| game | 32 / 47 ms | 94 / 77 ms | |
| units chosen | 37 / 57 ms | 82 / 108 ms | worse than allowed |
| a building's ghost | 38 / 65 ms | 84 / 110 ms | worse than allowed |

| Void pair | Load at the end, old / forms | What ran beside the overloaded half |
|---|---|---|
| 1, first try | 13.7 / 26.1 | two games of another worktree |
| 5, first try | 17.6 / 12.1 | not known |
| 5, second try | 12.2 / 25.4 | the test programs of the landing |
| 5, third try | 10.2 / 29.0 | this lane's own tests, then the landing's |

Three of the four overloaded halves were halves of forms, so the void pairs compare different conditions and cannot say
which game copes better with an overloaded machine. The counted pairs say only that the two are equal on a machine that is
not overloaded. A series with the same artificial load beside both was planned and not run (dropped on 24 December).

**The harness tool for it** is `tools/harness/mouse_stalls.py`: 25 motions in each of the four situations, and more than two
bursts of late pictures fail the run. Two runs of forms beside other programs (load 20 to 33) passed without a burst; the
95 % values were 42 to 49 ms in the menu, 69 to 77 in a game, 88 to 97 with units chosen and 88 to 103 with a ghost. To see it
fail, the game was stopped for one second in every three, once it ran: 11 bursts, 95 % at 902 and 792 ms, and the run failed.

## The interface's picture

The UI thread and the graphics thread had one recursive lock, the frame lock, because the renderer read the forms. It is
gone. Who draws, and from what:

- The graphics thread draws the interface with `iced_ui::draw_frame`, from its own copies of the screens
  (`iced_ui/runtime.rs`, a thread local). It never reads a form: the forms, the stack of forms, the hot keys and the
  editors are thread locals of the UI thread, with `Rc` and `RefCell` in them, so the compiler refuses to hand one to
  another thread. A use of one on the wrong thread writes `ERROR: ... was used on thread ...` to the game's log.
- The copies change only by whole snapshots, one a screen. `iced_ui::pump_pass` reads each open screen into a snapshot, and puts
  the snapshot in the mailbox when it differs from the last one. A screen that opens is put there with the stack that shows it, under one
  hold of the mailbox (`Mailbox::publish_stack`).
- While the UI thread is busy (a file list, a save, a load) there is no new snapshot. The graphics thread goes on
  drawing the last whole one, with the pointer over it. Before, a frame waited for the frame lock while the UI thread held it.
- A form may be half changed at a pass only where the UI thread receives window events inside a change. The pump refuses
  that while the World is borrowed (`WorldCell::can_pump_events`), as it is for most changes of a form. This was
  so with the lock as well: it was recursive, and the pass ran under it.

## An action is a value

What a player's input asks of the UI thread (a build order, a click, a pause, a load) was a record in a table under a
lock, with a number, a count of its uses and a refusal for a second thread. Now it is `GameAction`, one value:

- Whoever makes an action fills it in and posts it. Posting moves it into the queue, and from then on only the UI
  thread has it. It runs once and `GameAction::finish` gives back what it took: a message that was not sent, a unit's
  hold, a file.
- The HUD and the editor keep one action for each kind of order, for its settings: the technology to build, the edges
  of the scroll. A post copies the settings and takes the message along. So two posts before the queue
  runs are two orders; before, the second replaced the first one's message, and the first was lost.
- A gesture of the scenario editor (a stroke, a unit being moved) goes on after a post. Its state is shared by the
  tool and the queued run (`PaintRef`, `SewActionRef`), as before.

## A message is a value

A message was a number. `mrecord::RECORDS` had the game's messages (even numbers) and `netrecord::RECORDS` the engine's (odd
ones), each table under a lock that the UI, the physics and the network threads took for every field they read. Each owner
counted by hand, and 0 was "no message".

Now it is `lle::nemsg::NetMessage`, a shared pointer to an engine message or a game message. A clone takes the place of the
reference, a drop the place of the release, `Option` the place of 0. Both tables, their locks, the numbers and the counting
are gone. The bytes on the wire, their checks on import and the order of the messages are the same.

- `ee_net` does not know what a message is. `QHost::Msg` is any type that can be cloned and sent, and `ee_game` names its own.
- `ee_sim::netmsg::session` has the same (`SessHost::Msg`), and lost `retain` and `release`. The bodies of the messages no
  longer get the message's number: the host that runs them holds the message.
- **Who may change a message.** Its holder, through `&mut`. If others hold the same message, the writer gets a copy of its own
  (`Arc::make_mut`), so what a queue, a kept tick or a running body holds never changes. A run changes only its own copy
  of the fields, as before.
- **Who frees, on which thread.** The last holder, on its own thread. A drop frees memory and nothing else: no lock, no call
  into the session or the World, no file. An input carries no inputs (`netrecord::carries_inputs`), so it goes two deep at most.

What the original never gave back is freed now: a client's reconnection response, its responses to a connection, a pause and
an unpause, and what a server that could not publish its game was asked to send.

**Tests.** The goldens of `ee_net` have each reference and release as a numbered operation. Their replay takes those lines
out of the sequence, counts them, and compares the count with who holds the message (`tests_held.rs`). The log of the game's
actions gives back an unsent message: its replay compares that with the message the action still holds. For the
fields a run changes: `a_tick_sent_again_after_its_orders_ran_has_the_same_bytes`, for every kind of message.

## The graphics thread's requests

The graphics thread's queue had a number and a word for each message (0x401 to 0x50d), and `SENDER` was a lock around the
way to it: every post took it, and so did every question whether drawing is paused. Whoever waited had a numbered mark or
a numbered screenshot, each kind with a lock and a condition of its own, and four events more.

Now the queue is a channel of `rts::graphics::Request`, an enum. The thread is made once, so the way to it is a `OnceLock`
with no lock: `SENDER`, the marks, the worker's id and the events for its start and its end are gone.

- **An answer is a drop.** A request that somebody waits for holds an `Answer`; the waiter goes on when it is dropped. That
  is when the request is done, or when the thread has ended and drops its queue. So nobody can wait for a graphics thread
  that is gone, and no code has to say so at each place.
- **Pause and resume keep their state** (`PauseState`, one mutex of the thread's own): a pause is asked for in one place and
  waited for in another. A request that must wait for an opposite one is queued with the flags in hand, so the queue has
  the order the flags say.
- **What cannot be done yet** (the scene's release and a screenshot, while another thread has the World) goes behind the
  others, as before, with its answer.
- The World's lock over a whole frame, a mode set by a message that nothing sent, is gone.

## The mods' textures

What the mods draw units with was in two statics behind locks: the layered textures, and the pictures read for `retexture`.
The first was held while the graphics thread worked out a player's coats, and while it took the lock of the texture
library to remove old textures; the second over the settings' lock and the start of a thread. The threads that make the
textures took the same locks to hand them in.

Only the graphics thread asks for these textures, so it owns them (`mods::textures::ModTextures`, beside the ambient sounds
in `render_object::FillState`). The threads send what they made through a channel, and the graphics thread takes it in at the
start of the next frame. The thread of the layers ends with the graphics thread, not with the program, and the texture
library is let go there too.

## Locks inside the World's

Only one thread at a time has the World, and it has it for a whole edit. So a lock that every place takes with the World in
hand orders nothing: it can only be one more thing to wait for. How to tell: look at every place that takes it for a `&World`
or `&mut World` parameter.

- `WorldCell::ghost_section` (the original's `mGhostUnitsLock`), around the placement ghosts: gone, from the form, the mouse
  modes, the editor and the renderer. The editor's `with_placement` went with it, and `GhostHost::lock`. The recorded traces
  still have the original's lock calls: the replays check that they come in pairs and set them aside.
- `mServerMessageQueueLock`: gone. It framed a tick and its inputs on the physics thread's queue, over a small lock for the
  queue itself, and the physics thread kept it for the whole drain, ticks included. The queue holds `TickBatch` now, a tick
  with its inputs, so half a batch cannot be there, not even after a clear from the loader, which has no World in hand.
- `mSaveGameLock`: gone. The physics thread kept it while a save ran, and its presence said whether the worker was ready. Now
  `SaveRequests` says so itself, behind the lock that was there for its queue.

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
| (gone) `SPRITE` | `iced_ui/minimap_flare.rs` | - | - | done: a field of the screens' mailbox |
| (gone) `RUNTIME` | `iced_ui/runtime.rs` | G (thread local) | - | `GraphicsWorker::screens` |
| `THEME`, `ONCE` | `iced_ui/theme.rs` | any | - | stay: set once |
| (gone) `SENDER` | `rts/graphics.rs` | all | - | done: `THREAD` is set once and has the queue's end for sending |
| (gone) `RECORDS` | `rts/graphics.rs` | - | - | done: the graphics thread owns its `GraphicsWorker`. The others post messages and share only its signals (pause, events). The frame lock mode is a field of the worker, no atomic |
| (gone) `REDRAW` | `rts/graphics.rs` | main, G | - | done: a flag of the graphics thread's state |
| `ON_GRAPHICS_THREAD` | `rts/graphics.rs` | thread local | - | stays: guards a wait of G for itself |
| (gone) `GRID_MODE` | `rts/render_objects.rs` | UI, G | - | done: `Request::StepGrid` |
| `MOUSE` | `rts/ge_direct.rs` | UI, G | - | set once. The mouse has one lock, held for one motion: from the device's read to the pointer's move. Its input lock, owner record and two atomics are gone. A press lands on the tile under the game's own pointer: four mines of four, by the display's mouse and by the fixture |
| `MIN_X`, `MIN_Y`, `TILE_SIZE` | `rts/mouse.rs`, `rts/map.rs` | - | - | done: fields of the mouse and of the map |
| `REPORTED` | `rts/units.rs` | P | - | stays: one log line |
| `AFTER_TICK` | `rts/physics.rs` | P | - | stays: set once by EE-SIM |
| (gone) `ACTIONS` | `commands/runtime.rs` | all | one push or pop | the posted queue stays (a message queue): one lock, not three. Its undo and redo lists are gone (the owner's decision of 2026-12-22): they were always empty |
| `SCROLL_VELOCITY_X`, `_Y` | `commands/game_actions.rs` | UI | - | stay: two numbers, no lock |
| `WINDOW` | `lobby/shell.rs` | UI, G, F | - | One atomic value covers closed, hidden and shown |
| `SHELL` | `lobby/shell.rs` | thread local, UI | - | done: no lock. It has `WIDTH` and `HEIGHT` now |
| (gone) `LOCK` | `lobby/shell.rs` | - | - | done: it kept the lobby from opening in the middle of a scene. The graphics thread checks whether `WINDOW` is shown before it draws and before it shows the frame |
| `LOBBY` | `lobby/lobby_form_ffi.rs` | thread local, UI | - | done: no lock |
| `STRINGS` | `lobby/strings.rs` | any | - | stays: set once |
| `DRIVER` | `sim_driver` | driver, UI, P | - | stays: set once. `FIRST` is a field of it now, and it has three locks fewer (`chosen`, `game_index`, `left_game`) |
| `CLOCK` | `sim_driver/sed_run.rs` | thread local, UI | - | done: the scripted editor's clock, no atomic |
| `ROTATE`, `MOVE`, `PLACE` | `sim_driver/sed_steps.rs` | UI | - | stay: numbers of the test driver, no lock |
| `DEPTH` | `app/map_capture.rs` | thread local | - | stays |
| `BUILDER_CIV` | `ui_host/ui15a_direct.rs` | thread local, UI | - | a field of the civilization builder later |
| (gone) `MF_TILES`, `PLACEMENT`, `SH_KEY`, the saved-game check's options and problems, the campaign editor's lists and files | `ui_host` | - | - | done: arguments and results |
| `KEPT` | `ui_host/scratch/values.rs` | thread local, UI | - | done: no lock and no atomics. It took the place of `DEBUG_SOUND` and of two atomic handles that the census does not see (a macro made them) |
| the 8 cells; `EDITOR_PATHS`, `PICKER_PATH` | `ui_host/scratch` | thread local | - | return values |
| `STRINGS`, `SPECS` | `ui_host/str_direct.rs`, `fs_direct.rs` | any | - | stay: set once |
| `LOBBY_SAVE` | `ui_host/fs_direct.rs` | thread local, UI | - | the lobby's chosen save, which took the place of `HEADERS`, `LOBBY_HEADER` and `LOBBY_FILE`; a field of the lobby's form later |
| `SINK`, `THREADS`, `THREAD` | `ui_host/sgvw.rs` | any | one line written | stay: a trace that is off unless asked for |

`LOBBY_SAVE`, `LOBBY`, `SERVICE`, `LIVE`, `SHELL` and `KEPT` are empty on every thread but the UI's, so a use on a wrong thread would go
unseen. All go through `ui_objects::check_ui_thread`, which writes `ERROR: the lobby's save was used on thread ...` to stderr (the
harness's `game.log`) and stops a debug build.

EE-SIM's driver has a thread of its own. It used to run the lobby's code there, so when the lobby form's state moved to
the UI thread no headless game could be set up (86db3c6c2a, taken back for a day). Its clicks and picks now run as
actions of the UI thread (`sim_driver/sed_run.rs` `on_ui`). It still reads the screens' models itself: they are in
`MAILBOX`, which every thread may read. A slice that moves state to a thread needs one short EE-SIM game before it is sent.

## The statics of other lanes

Not edited here. "Set once" and test-only statics (`fixture/`) are left out.

| Statics | Where | Threads | Verdict |
|---|---|---|---|
| `GATE`, `LOCK_READY` | `sim_world.rs` | all | the gate stays until nobody but P reads the World; `COUNTS` with it |
| (gone) `COPY` (frame), `REDRAW` | `frame.rs` | - | done: the graphics thread draws the interface from the mailbox alone. Nothing read `REDRAW`: every frame draws the whole interface |
| `SETTINGS`, `TEXTS`, `OPTIONS` | `gamecpp/global_objects.rs` | UI, P, network | done: one lock for a family of records, not a lock beside a guarded table; readers get copies |
| `WORLD_RTS`, `WORLD_FIELDS` | same | UI, P, network | done (sim-no-locks): plain fields of the `World`, and `RecordLock` is gone |
| `WEATHER`, `NAMES`, `RECORDS` | same | UI, P, network | fields of the session |
| (gone) `CLASSES`, `FUNCTORS`, `CALAMITIES`, `ENVIRONMENTS` | same | - | done: `World::calamity_class_records` and `World::environments`, plain rows behind the keys of their own kind (`Keyed`). The session's lock for the owners of the classes' media is gone too: whoever takes a class out of the World releases its samples |
| (gone) `REGISTRY` | `gamecpp/game_actions_cpp_host.rs` | - | done: an action is a value of the queue. Two threads cannot reach the same one, so hang 9 cannot be written any more |
| (gone) `CAPTURES` | `gamecpp/render_to.rs` | - | done: the request is carried by its message (hang 1) |
| `SESSIONS` | `gamecpp` | UI, P, network | stays (see above). (gone) `mrecord::RECORDS`, `netrecord::RECORDS`: a message is a value |
| `MANAGER` | `gamecpp/music_io.rs` | UI, P, music | commands by a channel; the epoch sent with the song (hang 5) |
| (gone) `STATE` | `preload.rs` | - | done: nobody asked the loader to hold its messages back, and its quit ends its loop. The posts to it are in the session's `PreloadQueue` |
| (gone) `MEDIA_LOCK` | `preload_media.rs` | - | done: each sample, song and terrain has a lock of its own, for its use count alone. No load, unload or attachment runs under a lock (`ee_data::media`) |
| (gone) `MEDIA_CATALOGS` | `preload_media.rs` | - | done: a graphic is looked up in its World, not by its number among all sessions. One counter is left, which numbers the sessions' keys apart |
| (gone) `TABLE`, `MUSIC` | `preload_media.rs` | - | done: the sounds and the songs are published with the database, and a reader holds no lock. The shuffles belong to the music thread, their only user |
| (gone) `OUTPUT_NAMES`, `INFO` | `editor/es_direct.rs` | - | done: the names of the sound devices are a value; nothing read the online lobby's counters |
| (gone) `TABLES`, `MEDIA_STEP` | `gamecpp/db_media.rs` | - | - | done: the terrain tables are published with the database, and a reader holds no lock; buttons count no uses any more |
| (gone) `FRAME` | `gamecpp/ro_lists.rs` | - | done: the graphics thread's own (`FillState::lists`). Each frame empties and fills them before it draws, so the end of a scene has nothing to do there |
| `SNAPSHOT`, `RU_UNIT_PANEL_ACTIVE` | `gamecpp/ro_views.rs`, `ro_units.rs` | G | done: a field of the graphics thread's `GraphicsWorker`, handed to each pass. The frame's camera is part of the renderer's `SceneState`, so the raster table asks no callback for it |
| (gone) `LINKS` | `gamecpp/weather.rs` | - | done: a storm in the World owns its visual |
| `MANAGERS`, `GAME_VIEWPORT`, `CURRENT`, `DISPLAY` | `gamecpp` render objects, `rast.rs` | G, few by UI | owned by the render objects; the viewport published |
| (gone) `PICKER` | `gamecpp/picker.rs` | - | done: `WorldCell::picker`, one lock inside the World; later the pick from the frame's published lists |
| (gone) `LOCKS` | `gamecpp/session_objs.rs` | - | done: the lobby's options have one lock, a field of the `WorldCell`. The World comes first; under the options lock nothing asks for it. The staged game needs none: both its users have the World to write |
| (gone) `CHUNKS`, `TYPES` | `gamecpp/persistent.rs` | - | done: a save's chunks are plain values, owned by the load that reads them. The calamity helper a load leaves behind is `World::calamity_helpers` |
| (gone) `LISTS`, `STATE`, `STATE_CHECKSUMS` | `gamecpp/state.rs`, `gamecpp/global_objects.rs` | - | done: `World::staged_game`, the game that is being made or loaded |
| (gone) `UPDATE_EVENTS`, `START_EVENTS` | `gamecpp/calamity_capture.rs` | - | done: a field of the session's `OrderCapture` |
| `HEIGHTS` | `gamecpp/startup.rs` | UI | done: set once, no lock |
| (gone) `GAME_WINDOW` | `gamecpp` | mostly UI | done: `WorldCell::window`. It is opened once, and its size is read without a lock |
| `DATA_PATH` | `gamecpp` | mostly UI | stays for now: held for one copy. A search of the data path locks nothing: the path is shared read only, and a change puts a changed copy in its place |
| `FORMS`, `STATE`, `EVENTS`, `MANAGER`, `UI`, `SCREENS_UI_EVENT_STATE` | `ui_runtime` | UI; P and others post events | the forms are UI state; an event is owned by its message |
| `LIVE`, `HOT_KEYS`, `STATE` (`cu_direct.rs`), `GRABS`, `EDITOR_TOOLS` | `input` | UI | UI state |
| the forms' states (`MENUS`, `SETTINGS`, `CHAT_LOG`, `MODEL`, `INTRO_FORMS`, `SAVE`) | `menu` | UI | UI state |
| `BOUNDS`; `OBJECTS` | `hud` | UI, G; UI | published with the HUD; UI state |
| `EDITORS`, `ACTIONS`, `SAVED_MAIN_FORM` | `editor` | UI | the open editors, and which one is current. An editor has its own tabs and its loader's queue now (`TABS` and the loaders' `REGISTRY` are gone) |
| (gone) `CIV_BUILDER`, `STATE`, `EDITABLE`, `CHUNK`, `BYTES`, `PDCS_UPGRADES`, `CB_PLAYERS` | `civilization` | - | done: the builder's state is a field of its forms' model, the edited civilization of the screens' mailbox; the rest are arguments and results. The end of a campaign's scenario (the physics thread) saves the player's civilization from an edit of its own, no longer through the one the screen edits |
| (gone) `CAMPAIGNS`, `EDITOR` | `campaign.rs`, `campaign_host.rs` | - | done: a campaign is a value. The picker's and the editor's lie in the screens' mailbox; a file is read into a copy and saved from one, with the mailbox free |
| two `STATE`s of random numbers | `native_runtime.rs` | UI | stay (one per platform) |
| (gone) `RANDOM` | `preload_media.rs` | - | done: the song shuffle's generator is a field of the song catalog, no longer locked under its lock |
| `LOAD` | `lobby/launch.rs` | UI, network | the network session |

The verdicts here come from the types and the callers' names, not from every caller. Check the callers before a change.

## Order of work

(Until 2026-12-23 the script counted a function's own static as thread local when its file had a thread local above it. The
first counts are the old way; `rust` at `ffdea97a5c` has 74, 42, 26, 48 the new way.)

The first counts, on `d4fec742cd`: 143, 59, 25, 46 for all of ee_game, and 37, 22, 6, 17 for this lane.

1. Done: `lobby_launch.rs`, no lock across network calls, the launch owned by the UI.
2. Done: `protocol_live.rs`, `lan_protocol_live.rs`, `shell.rs`, no file read or second lock under theirs. `LAUNCHER` is gone.
3. Done: `rts/graphics.rs` `RECORDS`, the mouse's two, `TILE_SIZE`.
4. The UI-only ones: `ui_host/scratch`, `ui15a_direct.rs`, the scroll velocity.
5. In `gamecpp`: the record locks. The actions' table is gone.

## The change of host

When the host is gone, the first human player left becomes the host (`migrate` in `commands/game_actions.rs`), and the
others connect to it.

**The desync (repaired).** Before a player becomes the host, its UI thread plays the ticks it still has the messages for
(`Physics::run_owed_ticks`). It could start in the middle of a tick of the physics thread. The random numbers of that tick
then went to other receivers than on the other machines: the count was the same, so the checksums stayed equal, but a
unit got another idle animation, which ended at another tick, and the games went apart later (109 ticks later in the
provoked game). The UI thread now holds the gate until the last owed tick is played, and the physics thread waits.

**The waits.** All are the original's numbers:

| Wait | Where | What the player sees |
|---|---|---|
| 80 s | `ee_net` `client.rs`, `SILENCE_LOST` (75 s, looked at every 10 s) | a host that goes without a word (its machine off; a closed window says goodbye since 25 December): the game stands still, and every 10 s a chat line counts down. After Exit game the host says so and there is no such wait |
| 7 s | `reconnect` in `game_actions_ffi.rs` | the others' game is frozen before they connect once to the new host; "The host is gone", "Attempting to connect to the new host" |
| 20 s | `ee_net` `server.rs`, `wait_for_reconnects` | the new host waits this long at most for the others, then goes on without those who are missing; they are observers in its game |

The others connect once, about 8 s after the loss. If the new host is not open by then, they don't try again. Seen in
two provoked games in which the new host opened 28 and 32 s after the loss: it waited its 20 s and played on alone. The
other player's game stood still until the 80 s of silence were over. Then that player became a host too; there its game
could not go on, because on the one test machine the first new host already had the port. On a machine of its own it
should play on alone, which was not tried. Neither player is told that the other still plays.

Nothing is changed here: whether the others should try again until the 20 s are over is a question for the owner.

### Losing part of the last turn (25 December 2026)

With three players on one Linux machine, `tools/harness/lan_game.py --lost-host crash` killed its own host.
Both survivors stopped at physics tick 720 for 90.6 s. Once they could play again, a new order ran on both
and all 2,190 samples agreed. This covers a crash between broadcasts.

To distinguish a crash *during* a broadcast, a test build paused inside `MsgMgr::send` after sending
one final communications tick to just one client. The driver killed the host there. This pause is absent
from the game and from the usual test build. One communications tick was 15 physics ticks in these games.

| Who received the last turn | New host stopped at | Other client stopped at | First difference | Inputs at new host / client |
|---|---:|---:|---:|---:|
| Other client | 705 | 720 | 706 | 4 / 0 |
| New host | 735 | 720 | 721 | 0 / 4 |

Both times, the new host made the other survivor an observer just after reconnecting. The command count
differed while the random state and units still matched. The LAN driver now reports this loss of a seat
immediately. With checksums it names the first difference and the two machines that wrote it.

`ClientReconnectionRequest` carries the client's processed turn count. The new server answers with its
own next turn. The client accepts that number without recovering the missing orders. A longer wait or
a second connection attempt cannot supply them. A repair must account for either survivor being ahead,
preserve command order and keep clients from introducing orders on behalf of the former host.

## A window closed in a game with other people (the user's decision of 25 December)

Closing the window says goodbye as Exit Game does, and the program ends within 2 seconds even if nobody answers: for the
host and for a player who joined, on the LAN and over the Internet, in the room and in play. A single player game ends
at once, as before.

- The close is `Event::Close` in `ui_runtime/window_events.rs`. With other people in the game it posts
  `UiSignal::QuitAfterGoodbye`, else it quits.
- The interface's loop (`ui_game::run`) then says goodbye (`Goodbye`), and goes on with its passes meanwhile. The main
  thread and the window do not wait for it.
  1. The match is left with Exit Game's messages (`utilities::leave_network_game`). The answer is the removal in a tick,
     which posts `CancelGame`. The summary is not shown.
  2. The room is left on the lobby's service (`iced_ui::leave_lobby_game`), a host's room is dissolved. The answer is that
     the service no longer has the room. It comes second because the end of an Internet game's room can close the relay
     that carries the match.
- 1.2 seconds after the close the loop ends without an answer (`GOODBYE_WAIT`). The rest of the 2 seconds is for the end
  of the threads.
- No message is new or changed.

Measured in LAN games on a loaded machine, from the window manager's message to the end of the process:

| Who closes the window | Its program ends after | The others before | The others now |
|---|---|---|---|
| a player, in play (of four) | 0.4 s | stood still for 57 s | no pause (0.5 s at most) |
| the host, in play (of three) | 0.45 s | stood still for 80 to 91 s | 7 and 10 s, the change of host after Exit Game |
| a player, in the room | 0.2 s | kept its seat for 30.4 s | see it go after 0.25 s |
| the host, in the room | 0.1 s | kept the room for 15.3 s | see it go after 0.25 s |
| any of them, the other one does not answer | 1.35 s | | |

An Internet game takes the same way through the relay and the Internet's lobby. No run has tried it.

`tools/harness/lan_game.py --close-window`, `--lost-client leaves` and `--lost-host leaves` fail if the closed program is
there after 2 seconds.

## Who skips a cinematic (the user's decision of 25 December)

In a game with several people only the host's Escape or F1 ends a cinematic, and then for everybody at the same tick. A
client's key does nothing. If the host changes, the new host may skip. A single player skips as before.

- The host checks it before an order goes into a tick: `EndCinematic` is not one of the messages that players send
  (`players_send` in `ee_sim::netmsg::session`). It drops only that message; the others of the same packet go on. A client's
  own program does not send it (`ev_end_cinematic`).
- Before this, no machine took the message from the network, as in the original. The cinematic ended on the host alone,
  and a client stopped reading the tick there and lost the orders after it. `netrecord::build` now reads it like every
  other message.
- The bytes of the message are the old ones, but an older build would drop it. The two never play together: the
  build's commit is part of the checksum that the LAN and the lobby compare (`BuildIdentity`), so a host refuses a
  client of another build when it joins.

Proof: `tools/harness/lan_game.py --skip-cinematic` with a scenario that opens with a cinematic and has no message box, on
the LAN. The joiner's Escape changed nothing at either end for 8 seconds. After the host's Escape the cinematic was over
at both ends within 0.7 seconds, and the checksums were equal at all 2572 ticks compared.

On 25 December `--dialogue migration` closed the host during a spoken line. The second cinematic let the
new client try the skip key, then the new host. Both survivors had to see the skip at the same tick and
execute the client's move afterwards. F1 passed with 2,574 matching samples and Escape with 2,458. The
host closed in 0.59 and 0.39 seconds respectively. One earlier run took 2.53 seconds under load and
failed the unchanged two-second limit. `--dialogue notice` covers the host's keys with an OK notice open.
See [shared messages](shared-messages.md).

## Per-screen menu state (batch 43)

The save guard, the Play Scenario button's first-press flag and the playing briefing sound belong to
the screen that created them. Pushing another screen of the same kind leaves the first one intact.
A posted Play Scenario action can still run after the pause menu closes.

The UI takes the scenario intro out of its stack before running its close event. Stop the recording
and release the backdrop from that entry. Looking up the screen again could affect a different intro
underneath it. The close path and recorded events use the same cleanup order. The UI releases its
model lock before calling the game or sound manager.

The game statics report counted 21 thread locals before this pass and 18 afterwards. Run
`python3 -I tools/port/game_statics.py` to repeat the count.

## Lobby window (batch 48)

The UI thread publishes one of three states. A launched game hides the lobby while its shell
stays open. Returning shows it again. Only the closed state accepts a new open request, so a
second request leaves the page and the current visibility alone. The graphics thread and test
driver can check the state without opening the UI thread's shell.

The window lifecycle test runs on its own atomic value. The 100 Linux lobby, window and drawing
tests passed, including the LAN and Internet screen checks.

## Settings and campaigns (batches 60, 61 and 63)

The settings form and its controls live in the same screen model. The form borrows the model
for each individual operation. It releases the mailbox before applying engine changes, opening
a dialog or dispatching a control event.

The campaign menu keeps each description beside its first scenario. A failed reload still
updates the description while retaining the earlier starting scenario. A second catalog starts
empty. Preloading and reading the menu take separate, short borrows of the UI mailbox.

The campaign editor keeps the document and the editor model together across visits to the
scenario editor. During an event, the editor takes the model out of the mailbox. The file host
can still reach the document. A guard returns the changed model when the event ends, including
when a host call unwinds. The test exercises access through the file host and recovery after
a nested editor event.

The three passes took the thread-local count in `ee_game` from 18 to 15. The respective
Linux checks passed 109, 95 and 125 tests. The test sets overlap.

## Starting the lobby services (batch 80)

The Internet page, LAN page and game launch now belong to one lobby on the UI thread.
Before the workers start, an early Internet query can read the offline page. Startup installs
the two connected pages together. Starting twice cannot replace the workers that own an
active game. The two pages still borrow their own state separately, as a launch on one
page can need the other. This removes two thread locals.

The 87 focused screen, launch and lobby tests passed. With a local PostgreSQL service
the six lobby crates passed 247 tests, including the server's integration suites.

## Test orders and mouse input (batches 90 through 95)

Each game owns the test driver's orders and selection drags. A second order returns
`order-busy` until the first worker exits. Each click gets its own reply channel,
so a late answer cannot acknowledge a later click. The pointer worker checks the request again
when the command reaches the world. A release consumes the held drag once.

The driver converts a command number into one of six orders at the input boundary.
The two phases reported as 2 in the state file remain distinct in the game.
The driver uses the window's mouse button conversion. Tests cover all 256 input
combinations. Selecting, dragging a box and holding the release for a capture
share a path of twelve moves.

A [failed drag](../../PORT_LEARNINGS.md#a-fixture-event-has-to-reach-the-active-form-2026-12-25)
also exposed a threading error. Posting the action for the UI thread let the
unchanged scene finish. Its five images matched those from clicking Cancel on
the preceding build. The main fixture tests passed 98 checks, and the follow-up
ran 97 focused tests of the fixture and event paths.

The signature survey rose from 556 to 562 functions mentioning `u64`. All six
additional matches are in the fixture. They carry command numbers, sequence
numbers or time intervals.

## Shortcuts, placement and the window (batches 96 through 99)

Keys and their optional modifiers travel together from registration through
removal. A third modifier still works for editor extensions. A pointed tile keeps
its signed coordinates even when the ray missed. A wall preview can use that
position, while a command that needs a hit checks for it. A gate with no direction
is distinct from one facing zero.

The window starts with a style and a size. If the desktop is too small, the game
still remembers the requested dimensions. A comparison of 138,240 window requests
covered small desktops and fractional origins. The focused runs passed 115 HUD
and command checks and 31 window checks.
