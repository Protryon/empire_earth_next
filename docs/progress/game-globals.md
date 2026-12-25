# Game globals

`gamecpp/globals.rs` held the original game's global variables as relaxed atomics behind `get!` and `set!`. The file is gone: 9 of its 36 names were deleted or made constants, 5 are computed when asked, and 22 moved to an owner or its lookup. 19 other statics went too. The baseline is `5ddfb5eebf`. [Game record ownership](game-ownership.md) covers the settings, options and session records, which this work left alone.

## Counts

Production statics that can change (or are filled once at run time), `*_tests.rs` files excluded. The first number is declarations, the second the entries of the `ee_globals!` list.

| Tree | `5ddfb5eebf` | `4a1d1db655` (with ptr1) | After |
| --- | ---: | ---: | ---: |
| `crates/ee_game/src/gamecpp` | 88 + 34 = 122 | 88 + 31 = 119 | 69 |
| `crates/ee_game/src` | 247 + 34 = 281 | 247 + 31 = 278 | 228 |
| `crates` | 388 + 34 = 422 | 388 + 31 = 419 | 369 |

```
P='^\s*(pub(\([a-z:]+\))?\s+)?static\s+\w+\s*:.*\b(Atomic\w+|Mutex|ReentrantMutex|RwLock|Slots|OwnedRecords|RecordLock|Messages|Condvar|OnceLock|LazyLock|Redraw|PersistentList|ReadWriteLock)\b'
git grep -nP "$P" <commit> -- 'crates/ee_game/src/gamecpp/*.rs' ':!*_tests.rs' | wc -l
git grep -hP '^    (ptr|val) \w+' <commit> -- crates/ee_game/src/gamecpp/globals.rs | wc -l
```

A later pass (base `6fbcf56c75`) took `gamecpp` from 69 to 66, `crates/ee_game/src` from 223 to 220 and `crates` from 365 to 362. The volumes to restore after a save or a load are passed from `mute` to `unmute`, and the server's warning sound is loaded and played in one call. `DEBUG_SOUND` in `ui_host/scratch/values.rs` is not new, but the pattern can now see it. The UI manager's registry is still a static, but its type name hides it from the pattern.

The pattern also counts locks, id counters and tables whose type name it knows. It misses a static whose type starts on the next line. No new static was added in another crate to take a value: the audio crate's manager and mixer tables gained a field each.

## Inventory of `globals.rs`

"UI" is the interface thread, "graphics" the drawing thread, "physics" the simulation thread, "net" the network callbacks. Startup and shutdown run on the main thread.

### Deleted or constant

| Global | What it was | Now |
| --- | --- | --- |
| `gInstance` | The program's module handle. Written at startup, never read. | Deleted |
| `gHerdUnreadValue` | A herd value written by the world, never read. | Deleted |
| `gEETestFixtureConfigure`, `gEERenderCaptureFill` | Test hooks nothing set or read. | Deleted |
| `gEmptyString` | A shared empty string nothing used. | Deleted |
| `gSpaceTurretHeight`, `gSpaceStationHeight` | Heights of the space units, 0.7 and 1.5. Never written. | Constants |
| `gDefaultPlayerColors` | The colour of each lobby slot. Never written. | Constant in `app/game_options.rs` |
| `gCollisionSphereMode` | A debug drawing mode, always 0. | Constant |

### Process lifetime

| Global | Meaning | Written, read | Now |
| --- | --- | --- | --- |
| `gAOCRomanChecksum`, `gAOCPacificChecksum`, `gAOCAsianChecksum`, `gEEDemoChecksum`, `gEELearningChecksum` | The checksum each built-in campaign's file must have | Main at startup; campaign loading | `campaign_host::built_in_checksum` parses the string resource when asked. The catalog does not change after startup. |
| `gConductor` | The active music mixer | Main; UI, physics, preloader | `ee_audio::sound::mixerobj::active()`, a typed id in the audio crate's own table |
| `gSoundManager` | The sound manager | Main; UI, physics, preloader | `ee_audio::sound::managerobj::current()`. Creation sets it and destruction clears it first. |
| `gMouse` | The mouse object | Main; UI, graphics | One owned slot in `rts/ge_direct.rs`, reached by `rts::mouse::present()` and `with()` |
| `gGameWindow` | The game window | Main; UI, main | `gamecpp::game_window()`, from the slot that already owned the window |
| `gGraphics` | The graphics worker | Main; all | `rts::graphics::THREAD`, set once: other threads send it a `Request` |
| `gDefaultTerrain` | The terrain id a new map is filled with | Main at load; physics, UI (editor) | A field of the terrain table in `db_media.rs` |
| `gFirstCliffTerrain` | The first cliff row that has a terrain | Main at load; physics | Looked up in the cliff table |

### Session lifetime

| Global | Meaning | Written, read | Now |
| --- | --- | --- | --- |
| `gCommunications` | The current network session | Main and UI; UI, physics, net, preloader | `session_objs::current()`, a `SessionId` kept in the session table |
| `gUserInterface`, `gUIManager` | The interface thread's record and the UI manager | Main; UI, physics, preloader | `ui_objects::ui()` and `ready_manager()` (lane ptr1's design) |
| `gDataPreLoading` | The preloader's worker | Main; UI, physics | `WorldCell::preload`, its `current()` (lane ptr1's design) |
| `gCheatCodes` | The cheat codes | Main; UI parses, physics applies | `WorldCell::cheats` |
| `gBinaryChecksum` | The sum of the build and its data that the LAN and the lobby compare | Main at the network's start; net, UI | `WorldCell::build_identity()`, written once, together with the game version |
| `gCameraMaxZoom` | The farthest zoom | Settings; UI, physics | `CameraTargets::max_zoom()` |
| `gLocalPlayerOut` | The local player is out or only watches, so its orders are held back | Physics, net, UI; net | `SharedWorld::local_player_out` |
| `gB4C3220` | The editor's trigger tab writes its controls back (false while it fills them) | UI; test fixture | `WorldCell::ui.showing_trigger`, with the sense turned round |

### Frame and drawing

| Global | Meaning | Written, read | Now |
| --- | --- | --- | --- |
| `gB529066` | The graphics thread has applied the clocks, camera and lights for this frame | UI, physics, graphics; graphics | `CameraTargets::scene_current()` |
| `gB529068` | The same for the frame's render lists | UI, physics, graphics; graphics | `CameraTargets::lists_current()` |
| `gB529065` | Frames are numbered by counting them, not from the physics ticks (editor, end of game, screenshots) | UI, physics; graphics | `CameraTargets::counts_own_frames()` |
| `gU4E9330` | The scroll of the grid's and the area rings' texture | Graphics | `GameScene::grid_phase()` |
| `gF4BE374` | How far the view is closed to the letterbox's band | Graphics | `GameScene::letterbox_zoom()` |

### Test hook

`gScenarioSimDialogs` says that the simulation driver answers the scenario dialogs, so none is shown. It is `WorldCell::ui.dialogs_answered`. The fixture writes it, physics and the simulation driver read it.

## Other statics that moved

- The 3D scene's state is one `GameScene` in the session's `GameMedia` ([game_scene.rs](../../crates/ee_render/src/frame/game_scene.rs)): the environment and its light, the sway, music, scene and terrain clocks, the frame counter, the cliff and area textures and the initialised mark. Only the graphics thread steps them. The loading and UI threads reset them.
- `GAME_VERSION` joined the checksum in `BuildIdentity`. The network answers use their own session's identity, the settings screen its interface's.
- The lobby slots' network slots and the firewall flags are `Seats`, part of a server's entry in the session table. A client's session or a closed one has none.
- The session locks (selection, search, removal) are in the same entry instead of a second table.
- `MINI_MAP_TRANSFORMATION` is `MiniMap::pixel_to_map()`. It is kept outside the installed map because a click may be queued before the map changes.
- `GAME_TIMER` is the physics object's own timer (`EeRtsPhysicsFields::timer`).

## Handles

The pointer globals were compared as addresses or used as table keys. Each lookup now goes to the table that owns the object:

- `SessionId`s are never reused. After a session closes, the current id still names it, and its lookups find nothing until it is cleared. A test covers this.
- Sound manager, mixer and graphics ids fail their lookup once their object is destroyed.
- Holding a mouse, cheat code or UI reference keeps that object alive, not registered.

The screens and the fixture still carry a session as a number. `net::for_session` turns it back and gives an empty session for an unknown one.

## Threads and locks

All the globals were relaxed atomics. Values behind a mutex are now ordered more strongly. `local_player_out` uses release and acquire. The camera's marks and zoom limit stay relaxed, as they were.

Every added lock is a leaf. Its closure copies or edits fields and calls nothing that locks. The session table is released before a session lock is waited for, before a network callback and before the engine is called. No world or `LOCK_UI` order changed.

## What is left

66 matches remain in `gamecpp`. The larger groups:

- `global_objects.rs`: the live and staged settings, the names, the legacy record tables and their family guards. The guards order callbacks across threads, so they need the design in [game ownership](game-ownership.md) before they can go.
- The database tables in `db_media.rs`. They have process lifetime, but could join the installed game data.
- `rast.rs` `CURRENT` and `GAME_VIEWPORT`, `ro_lists.rs`, `ro_views.rs` `SNAPSHOT` and `ro_units.rs` `RU_UNIT_PANEL_ACTIVE`: drawing state that could join `GameScene`.
- `startup.rs`: the layout heights, the first video mode and the data path. `persist_save.rs`: the last error text and the list of missing files the lobby shows.
- Id counters, debug switches read once and the capture events of the test builds.

## Paths that need a live run

No unit test covers these. They changed owner, not logic.

- Startup and shutdown order: the window, mouse, graphics, sound, network, game objects and their deletion.
- The tour: day and night light, fog, tree sway, water, letterboxed cinematics, space map cliffs, the grid and area rings, screenshots.
- LAN: host, join, leave, a refused client (version and checksum), a removed player, a file sent to a client, the host leaving, and play after the local player is out.
- The lobby shell's mouse and window, and the game version sent to the lobby server.
- The scenario editor: open, close, the trigger tab and a new map's ground.
- Clicks and orders on the minimap, also just after a load.
- The settings' zoom limit and version text, a cheat typed in chat, sound during save and load.
- EE-SIM: scenario dialogs and `--app-sweep`.
