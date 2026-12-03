# The game core lane (was the game's leaves): src/Empire Earth/Empire Earth, Persistent, Database, Player, Tech Tree, Civilization Builder, Calamities, Communications, Graphics Thread, Map (src/Low-Level Engine, include/lle, gx, dx7 and src/RTS Engine went to the LLE lane on 2026-11-20)

The lane's state. Each round rewrites this file to the current state; each round's story goes in PORT_LEARNINGS.md
("The game's leaves, round 1/2", "The game core lane, round 3/4/5/6/7/8/9/10/11/12"). The census is `python -I tools/cpp_deps.py report`
(after a build: it reads the objects): `leaves.txt`, `near_leaves.txt`, `waves.txt`; `cpp_deps.py unit FILE` names
one unit's edges. Since batch 6 (agent rules "Lane scopes") the lane owns the directories above and nothing else.

## Moved

| C++ (deleted or shrunk) | Rust home | What callers keep |
|---|---|---|
| **Round 15** (branch `rust-core15`) | | |
| EEWorld::mResourceUsers (std::map), RTSWorld::mQueuedPlacements (RTSWorldUnitEntry gone), EEWorld::mGhostUnits, EECameraControl::mKeys: four of gWorld's standard containers, their 17 host cases and RTSWorld's four queue shims | gamecpp `world.rs` RESOURCE_USERS, rts `world.rs` QUEUED, ee_sim app `ghosts.rs` (ee_app_ghost_*), gamecpp `camera_io.rs` KEYS | EEWorld::GetGhostUnit / GetNumGhostUnits read the Rust list; the world layout's world_ghost_units is gone (WorldView reads the list); EEScenarioCapture's key count calls `ee_gamecpp_camera_key_count` |
| EERandomMap's LoadProgress case; the mini map's Redraw, RedrawAll, Refresh, MoveUnit and gMiniMap reset cases | ee_sim rmap `object.rs` `register_load_progress` (registered by `ee_rust_init`); gamecpp `minimap.rs` by path | |
| fork C: the network engine's handles and the server's and client's tails (57 + 31 cases), EESessionFrame and EESessionRegister, EESession and EESessionAccess, the selection members, the save's chunk list, 40 one-call members of the messages and the save; gU4E6058 | gamecpp `net.rs`, `session_objs.rs` Frame, `message.rs`, `server.rs` | EESimEditor's ChunksBuild still fills a std::vector through PsListPush |
| fork B: EE-SIM's and the editor driver's host cases (platform CVars, the dump's file, constants, 37 duplicate cases, the unit records and world table, physics reads), EE-SIM's POSIX fault handler, the fixture's lasso hook, FixtureAction and PostAction, EESETestSaveTriggersOnly | sim_driver `fault.rs`, `dump.rs`, `sim_host.rs`, `sed_run.rs`; fixture `boxsel.rs`, `compound.rs` | RequestSaveNew, EESimEditorAction/EESimEditorDone stay |
| fork A: the include census: 852 `#include` lines no unit needed (byte-identical objects, the same system headers) in 87 lane files | (none: C++ only) | two came back for batch 26 (GEText.h now includes GEColor.h; EESEInstructions.cpp ee/EmpireEarth.h) |
| **Round 14** (branch `rust-core14`) | | |
| EEFormation.cpp whole (Place, Arrange, the capture record and sweep) | ee_sim formations `units.rs` | EEFormation.cpp keeps Create and the two vector-resizing wrappers over `ee_formation_arrange_group` / `ee_formation_place_units`; the sweep is called from sim_driver sim_host.rs |
| EEWorld.cpp's unborn and active lists; EEPhysics::UpdateUnits' tick host; gCollisionPeriod, gCollisionDetectionUnit | ee_game gamecpp `world.rs`, `physics.rs` (UnitTick over ee_sim `update_ordered_units`), `globals.rs` | |
| EE-SIM's host table (lock, dump after load, extensions, cancel, wonders), the rules overrides and their problems, EEDifficultyAILevel, EERules::Epoch's clamp | sim_driver `sim_host.rs`; ee_data `ee_data_rules_ai_level`, `ee_data_rules_epoch_index` | EeSimDriverHost gone; ee_sim_driver_main(argc, argv) |
| the fixture's stderr, exit, clock, input, state, world lock, presence checks; gEETestComms and EETestCommsRefresh; the fault install and lobby work | fixture `host.rs`, `comms.rs` | EETestFixture.cpp keeps the /include pragmas |
| Empire Earth.cpp's fonts, campaign checksums, user and network folders, timer, start-up video mode, gU530BE0's decryption; 20 unused wrappers, 10 unused strings; EERust.cpp | gamecpp `startup.rs`, `entry.rs` | EECore9OpE, EECore10OpE -> EEStartupOp; EECore10OpE2 -> EECommandLineOp; EEStartupOpF -> EEGameStateOpF |
| EEIsValidName's loop, EEAJoinOrHostAGameRestartClient, EEARust's and EEAUpgradeImprovement's constructors | screens `single_player_ffi.rs`, `game_actions_ffi.rs` | |
| EERenderSnapshot (class, header, .cpp); gUIViewport, gGridRuns, the brush colour, the area-effect textures; the render flags, grid phase, letterbox zoom, gLocalPlayerOut, the default colours; the mini map's light | gamecpp `ro_views.rs`, `rast.rs`, `globals.rs`, `minimap.rs` | ee_render `dx7::draw_ffi` pub: the terrain, water, highlight and grid draws, the light mesh and the viewport setters called from Rust |
| EEMap::GetGroundPoint, DeleteSaveTextTwin, the mouse pointer loads, the rmap scripts' text read; LoadProgress, ResumeGraphics, PostStartLoading, SetLoadingText | gamecpp `map.rs`, `persist_save.rs`, rts `mouse.rs`, ee_sim rmap `object.rs`, screens `ui_objects.rs` | |
| EECore10OpE3(F) (the statistics' cases) | (in EEWorldOp(F)) | |
| **Round 13** (branch `rust-core13`; the shim collapse starts: four forks, A the entry, globals and actions, B the world, physics, map and campaign, C EE-SIM and the graphics and pre-loading threads, D communications, persistence, database and tech tree; C++ logic lines -439, shim lines -653, all C++ lines -1,551, .cpp files 367 -> 365, classes unchanged) | | |
| the EeGameCpp chain's 20 pass-through links (lead) | (gone: each predecessor's default calls the next real switch) | the chain stays linear (build/core13/chain.py) |
| EEGlobals.cpp's 52 global objects' storage, 46 member references and the save version; the settings' and options' member addresses (25 Ep*/Eo* cases); EEARust.cpp's five statics and ten cases; the shutdown routines (EEGraphicsShutdown, EEShutdownThreads, EEDeleteSoundManager, EEDeleteGameObjects, EEDeleteDatabase, EEEmptyShutdown, EEInitializeNetwork, EEEnumerateDisplayDevices); the three thread Shutdown inlines; 67 more pass-through cases (fork A) | ee_game gamecpp `global_objects.rs` (offsets from `#[repr(C)]` mirrors, pinned against layout.json), `globals.rs` (`get!`, `have!`, `set!`), `startup.rs` (`ee_gamecpp_startup_quit_thread`), `preferences.rs`, `options.rs`; screens `game_actions_host.rs` | `EE_CONSTRUCT_GLOBAL` in ee/EEGlobalStorage.h (static_asserts the storage size); the headers' `extern`s unchanged; EEGlobals.cpp keeps 21 reference aliases into gWorld/gGameState (std containers' offsets) |
| EEWorld's destructor, 27 forwarding members and 18 world host cases; the physics host's 15 pass-through cases; 15 more of the world, physics, campaign, random map and map hosts (fork B) | ee_game gamecpp `world.rs` (`ee_gamecpp_world_destroy`), `physics.rs`, `map.rs`, `campaign.rs` | RebuildActiveUnits, RefreshUnits and MovePlayerToSlot as one-line forwarders (the editor's host and EEScreens.cpp call them) |
| EE-SIM's and the scripted editor's pass-through cases (the captures, sweeps, patrol groups, the AI checksum, 50 editor cases that repeated an EeGameCpp case, the trigger setters); EEEffectCaptureSweep; the pre-loading thread's ten and the graphics thread's 43 forwarding cases; EEInitialiseScene, EEReleaseScene, the four EEStart* forwarders, EELoadGameMedia (fork C) | ee_game sim_driver (`sim_host.rs`, `sed_*.rs`, `dump.rs`), gamecpp `rast.rs` (the rasterizer's states, the textures' stages, the terrain mesh's reads), `preload.rs` | |
| EEMessageID, EETechTreeTechID, EETechPrerequisiteFlag; EESaveGameFiles.h's 20 save-version predicates; EEServer::mSendToSlots; the three host sleeps; the `kDb*File` names (EEDbObject.cpp gone); EEMessageCapture.cpp (gone); 48 more pass-through cases of the persistent, message, server, tech and db hosts (fork D) | ee_sim `message_ids.rs`, `tech_tree_ids.rs`, `save_versions.rs` (generated back as rust/sim/*.h under the C++ names); ee_game gamecpp `session_objs.rs` (SEND_TO_SLOTS), `db_text.rs` (DB_TABLE_FILES), `persist_world.rs`, `msg_objs.rs` | the C++ headers include the generated ones; `EEServer::GetSendToSlot` one line; `kDbObjectsFile` a C string in ee/EEDbObject.h (the units lane's EEUnitClass.cpp) |
| **Round 12** (branch `rust-core12`; four forks: A EECore11OpA (Actions, Graphics Thread, Map, the screen events), B EECore11OpE at the end of EEPhysics.cpp (the world lane's Player, Physics Thread, Data Pre-Loading, Campaign, Random Map), C EECore11OpC (Database, Communications, Tech Tree, Persistent, Calamities), D EECore11OpB and the directory's switches (Empire Earth)) | | |
| EEARust.cpp's host: UnitOp, ClassOp, GroupOp, MapOp, NetOp, EditorOp, the player, tile, tech, calamity, camera, mini-map and scroll sub-switches, QuickSaveSpec; the constant static_asserts of EEARust, EERenderObject, EEEffectHost, EEMiniMap, EEMap, EETile (fork A) | ee_game screens `game_actions_host.rs`, `game_actions_cpp_consts_tests.rs`; gamecpp `cpp_consts_tests.rs` | `ee_screenscpp_ga` one flat switch keyed `op << 8 \| field` of one-statement cases; game_actions.rs's protocol unchanged |
| the media tables' loads (sounds, graphics, effects, music), EEDataPreLoading's ctor and dtor, the graphic object's and sound's dtors; EEPhysics' Load, Save, ctor body and the loaded game's fixups; EERMGenerator and the generator list; EECampaignFormManager::Get; EEPlayerStatistics' clears and the result chat line (fork B) | ee_game `preload_media.rs`, `preload.rs`, `physics.rs`, `campaign.rs`; ee_sim rmap `object.rs`; units `player_stats.rs`, `player_rest.rs` | the generator lookups return names by value; UFloatBits/UBitsFloat for the float bits |
| EERulesGenDecode.h and the rules snapshot (Rust writes ee/EERulesGen.h's structs in place: `EERuleList<T>`/`EERuleText` views into the Rust rules' store; sizes asserted by `ee_data_rules_mirror`); EEDataTextSpecs.h's unused names; 25 chained switches folded into 6, EECalamityUpdate.cpp (fork C) | ee_data `generated/rules_gen.rs` (tools/eedata/rulesgen.py) | the views live until the next EERules::Refresh |
| 83 plain globals' storage (subsystems, fonts, render objects, hooks, checksums) under their C++ symbols; EESim.cpp's stdio hosts, --rng-trace hook, run/tick hooks, the screens' event table, EESimEditor's step classes; the fixture's debug output and message hook; the POSIX main's arguments, data root and smoke test, EEMenuWidth, the window pump and native hook, EESimPreferences; EEWorld's teams and mirror, TeamsChanged (fork D) | gamecpp `globals.rs`, `posix_main.rs`, `window_pump.rs`, `teams.rs`, `entry.rs`; sim_driver `stdio.rs`, `sed_run.rs`; fixture `compound.rs` | the headers keep their `extern`s (MSVC mangled names on Windows from the link map); EEGlobals.cpp keeps the objects and reference aliases |
| **Round 11** (branch `rust-core11`; four lanes: EECore10OpE3 -> EECore11OpA (EEUnitPicker.cpp: a plain link, lane A's cases sit in the existing switches, folded: EEMiniMap's and EETile's into EEMap.cpp's EECore9OpB2, EEMouseOp into EERoViewsOp) -> B (EEGameLog.cpp: round 10's D3..D6 folded in) -> C (EEMRecord.cpp -> C2 EEServer.cpp .. C8 EEGameStateLoader.cpp) -> E (EEWorld.cpp: the end)) | | |
| EEEffectHost.cpp's object layout (one case per offsetof), the effects' world and manager world tables (one case per lambda), EEEffectFile, CreateWeatherEffect, EEEffect::SetLocalTo; EEEffectManager.h's Load, Save and Create entries (declarations, .cpp forwarders); EEMap.cpp's constructors, UpdateWater, CreateMap, PaintTerrain, UpdateCliffs, RemoveFlatCliffs, AddSight, RemoveSight, SetCliffTexture, PickScreenTile, GetLocationAt, Load, Save, EEMapSaveOperation; EESightScope's stack; the render lists' six multimaps and EERenderListsView, MakeLayout; EEUnitPicker's FindUnit, PickBox, ctor, dtor; gEERustRaster and EEGetUnitOpacity; EEOrbital::Init, EEROEffects::SceneStarting (lane A) | gamecpp `fx_world.rs`, `map_more.rs`, `ro_lists.rs`, `ro_raster.rs`, `ro_misc.rs`, `picker.rs`; `sight_capture.rs` | the multimaps are Rust vectors stable-sorted by texture when viewed (the multimap's order); EESightRecord deleted |
| EEPreferences.cpp (Load but its full-screen line, Save, the game options' load and save, EEApplyPortSettings, the texture resolution, the defaults); EEGameOptions.cpp (both ctors, operator=, SetDefaults, Load, Save, the map dimensions, the campaign map name, the limits); EEAmbientHost whole and the analyzer's counts; EECameraHost and EECameraUnit whole, AddKey; EEMusicManager's ctor, dtor and thread; ee_game_log_host whole; WSTA's statistics sweep; EEEnvironmentManager's ctor (lane B) | gamecpp `preferences.rs`, `options.rs`, `ambient_io.rs`, `camera_io.rs`, `music_io.rs`, `stats_capture.rs`; game_log.rs | member layouts unchanged; settings_ffi.rs's read/write entries gone; the options' save is ee_app's SaveHost in Rust |
| EEServer's and EEClient's ctors, dtors, ResetFastSelection, the session frame, TakeConnectionRequest, SendConnectionResponse, RefuseClient, SendFullPlayerInformation, SendPingStat, GetFreePlayerSlot, HandleXferStatus; BuildEEMessage, EENewSelectUnits, EESelectUnitsIDs, the farm sorts' bodies; EENetMsgHost whole; EECalamityIoCall, EECalamityRunStart/Stop/Update, ee_contagion_world; EETechCapture's node/epoch/tree records, EVUN's step; GetSaveTextName, GetDateText, EEIsScenarioFile; the Database's gate-only C++ (to tools/eedata/cppgate/eedata_gate_text.h) and the rules' unused lookups and name tables (deleted) (lane C) | gamecpp `session_objs.rs`, `msg_objs.rs`, `msg_host.rs`, `calamity_io.rs`, `tech_hooks.rs`, `persist_text.rs` | tail mirrors (EeGamecppServerTail, EeGamecppClientTail) static_asserted in the .cpp; rules_schema.json's dead `methods` dropped |
| EESim.cpp's ChecksumText and DumpState; EESim.cpp's and EETestFixture.cpp's Windows fault handlers (lane E) | sim_driver `dump.rs`, `fault.rs` | the host table lost checksum_fields and dump_state; EESim.cpp's Dm cases (one statement each) |
| **Round 10** (branch `rust-core10`; five lanes again, chained: EECommandLineOp -> EECore10OpA (EEGraphics.cpp -> EEROUnits.cpp -> EERenderSnapshot.cpp -> EEMouse.cpp) -> B (EEDbObject.cpp -> B2..B9 over the Database and Tech Tree units, EEPCalamityHelper.cpp) -> C (EEMessageCapture.cpp) -> D (EEGameUtilities.cpp -> EEEMStorm.cpp, EEEnvironmentManager.cpp, EECheatCodes.cpp, EECivilization.cpp, EEVCWonder.cpp, EECameraControl.cpp) -> E (Empire Earth.cpp -> EECommandLine.cpp -> EEWorld.cpp: the end)) | | |
| EEGraphics::RenderTo whole, the graphics object's ctor and dtor; EEROUnits' media, draws and three raster entries; EEROUserInterface, EEROWater::RenderScene, EEROGroundShadows, EEROTerrain; EERenderSnapshot.cpp; EEMouse's pointers; RFIL's fill (EERenderCapture.cpp); EEEffect::Move and GetBounds; gRenderEnvironment (lane A) | gamecpp `render_to.rs`, `ro_units.rs`, `ro_views.rs`, `render_object.rs` | EERenderUnit derives from ee_gfx's EeGfxFillUnit, EERenderShadow is EeGfxFillObject (the mirror asserts gone) |
| EETerrainTable, EECliffTerrainTable, EEButtonObject, EEAnimal (all but Find), EETerrainColorTable; EEDataTextFile.cpp (EEDbFindFile, the row ids, the rules' load and dump); the tech tree's ctor, loads, operator=s, the saved game's walk host, TSUM, TNMT, TSWP, EVAT's parts; EEPCalamityHelper's ctor, dtor, Reset, operator= (lane B) | gamecpp `db_media.rs`, `db_text.rs`, `tech_load.rs`, `tech_capture.rs`, `persist_more.rs` | EERules::Refresh public; NULL ctor stores became member initializers |
| EEMessageCapture.cpp (NMIM, NMEX, NMSW, NMCU, NMNE); EEMessage's ExportMessage, ExportSize, ImportMessage; EEMRecord's ctors, Field, the wait id, IsResponse, GetCodecSlots, ImportMessage (lane C) | gamecpp `msg_capture.rs`, `mrecord.rs` | the hooks forward; EEMRecordValue static_asserted against `EeGamecppMrValue` |
| EEEMStorm (all but the ctor/dtor/virtual forwarders), EEEnvironmentManager (all but the ctor), STRM and the storm sweep; EECheatCodes' host and actions, the cheat sweep's host; EECivilization; EEVCWonder; EEGameUtilities.cpp whole; EECameraControl's GetUnitPoint and Update's tail, CAMU (lane D) | gamecpp `weather.rs`, `cheats.rs`, `civilization.rs`, `utilities.rs`, `camera_host.rs` | ee_sim's StormHost and CheatHost implemented in Rust over cases (the C++ host functions gone); the storm's route is paths 2's Rust request |
| EECommandLine.cpp's EEUpdateSavedGames and EEConvertGameFile; Empire Earth.cpp's EEStartScreen (the class, its Win32 window and thread); EEWorld::RecordStatistics; EETestFixture.cpp's WON lobby walk, commands and snapshot (lane E) | gamecpp `saved_games.rs`, `start_screen.rs` (windows-sys 0.59 Gdi in ee_game), `world_stats.rs`; fixture `lobby.rs` | the lobby's UserEvent is a C++ trampoline to `ee_fixture_lobby_work`; world_stats.rs is `cbindgen:ignore` (its statistics imports name a generic) and its export is declared by hand in EEWorld.cpp |
| **Round 9** (branch `rust-core9`; five lanes in parallel worktrees, each a chained switch: EEGraphicsOpNext -> EECore9OpA (EERenderObject.cpp, EEUnitPicker.cpp) -> B (EEEffectHost.cpp, EEMap.cpp, EEMiniMap.cpp, EETile.cpp, EEContagionManager.cpp) -> C (EESaveLoad.cpp and the Persistent helpers) -> D (EEServer.cpp, EEClient.cpp, EEAEManager.cpp, EEAreaEffect.cpp, EETechTree.cpp, EETechTreeNode.cpp) -> E (Empire Earth.cpp, EECommandLine.cpp: the end)) | | |
| EERenderObject.cpp: FillRenderLists, IsUnitDrawn, FillUnit, FillObject, the doppelgangers' fills, FillGhostRecords, the Unload helpers, DrawGroundCircle, QueueEffects, Fn10C036, Fn10E8D1, LoadCliffTextures, EEInitialiseScene, EEReleaseScene, the fades and letterbox, ApplyLighting, the raster table's compound entries, RFIL's world key; EEUnitPicker.cpp: Contains, the pickers, Clear, Reset, AddUnit, GetFogFactor, the walks' host | ee_game gamecpp `render_object.rs`, `picker.rs` (a Rust `GameFill` implements ee_gfx's `FillHost`: the C++ fill table is gone) | the functions forward; GetUnitOpacity a static C++ helper through one case; FindUnit and PickBox C++ over `ee_gamecpp_picker_host` |
| EEEffectHost.cpp's compound answers (the storm, the volcano's build, the rain's sounds, the goal markers, the damaged tick, the quad batches, the decals); EEMap.cpp (the tile array, the screen line, pitch and roll, the terrain sets, the save operation's compound cases, the map host whole); EEMiniMap.cpp (the dots, the host whole, the redraws); EETile.cpp (checksum, load, dump, save, terrain type); the contagion world host's and EECalamityIoCall's compound cases | gamecpp `effect_host.rs`, `map.rs`, `minimap.rs`, `tile.rs`, `calamity_hosts.rs` | the host tables name Rust `extern "C"` functions directly |
| Persistent: EEPWorldHelper (and world_save.rs's host, now `ee_gamecpp_pworld_host`), EESaveLoad, EEGameStateLoader, EEPPlayerHelper, EEPSaveGameHeader, EEPMultiplayerHelper, EEPCalamityHelper's Load/Repair/Save, EEPChecksum | gamecpp `persist_world.rs`, `persist_save.rs`, `persist_parts.rs` over `persistent.rs` (each FSFile Read/Write overload one case) | the methods forward; RestorePersistents, ReadPersistent, RestorePlayers gone from ee/EEGameStateLoader.h |
| EEServer.cpp's session host; EEClient's CreateXferFile, HandleSlotUpdate, HandleConnectionTimeoutWarning; EETechHost, EETechTree's Load, UnloadAll, the node ids, UpdateInterface, SumCostsUncaptured; EETechTreeEpoch's DeleteNodes, Unload, node ids, media; EETechTreeNode::GetCostUncaptured | gamecpp `server.rs`, `tech.rs` (round 9's `civ.rs`, the area effects, dropped at the merge with UI round 11, which owns them) | EETechHost a one-statement forwarder (EEWorldLayout takes its address); EETechMedia deleted |
| Empire Earth.cpp: EEGetFileChecksum, EEInitializeNetwork, EERun; EECommandLine.cpp: EEParseCommandLine, loadgame, hostgame, joinbyip, EEIsCommand | gamecpp `entry.rs` | WinMain, main, EECreateInstanceMutex stay C++ (the test profile's patch, the harness hook) |
| EETestFixture.cpp's EEFixtureHost: 30 compound cases | ee_game fixture `compound.rs` over finer `Fx` operations (callers unchanged: `Call::run` answers a compound operation) | the WON lobby walk, Input, State, the lobby post and snapshot stay C++ |
| the sweep: 21 host cases whose callee was a C++ forwarder to Rust (the calamity's sounds and target, the class's location and target checks, the scene's release, the game view, the sounds' stop, the data paths, the map's player count, the restorables, the world's counts and time of day, the tile's checksum and dump, the deferred managers, the epoch count, the attack on a player) | the Rust calls the Rust | the cases and their EeGameCpp variants deleted |
| **Round 8** (branch `rust-core8`; the same host, its cases chained by file: EEGameOps.cpp -> EEWorld.cpp -> EEGameState.cpp -> EEMessage.cpp -> Empire Earth.cpp -> EEGraphics.cpp) | | |
| EEGameState.cpp: Create (the saved game's, the scenario's and the campaign's loads, a new game's players, teams, managers and random map), Init, Clear, Reset, RepairRestorables, SetCalamityHelper, SetEnvironmentManager | ee_game gamecpp `state.rs` (`EeGameStateTail`: the members mMap..mRevealMap read in place) | the methods forward; `EEGameStateOp` (EEGameState.cpp) |
| EEMessage.cpp: the Execute bodies the C++ kept (kNetMsgBodies: the civilization's upgrades, the cargo unload, the improvement, the main screen, the load or save, the cheat unit, the host migration's slots, the saved group, the flare, the stance, the loading's start, the formation), the host's world, unit and player actions, the fast selection, the select lists, the resources, the disband and delete refunds, the placement test, EESendGroupCommand's markers, EELoadOrSave | ee_game gamecpp `message.rs` | EENetMsgHost's cases are one call each; EEStartLoading stays a C++ symbol (the legacy harness's seed pin); `EEMessageOp` |
| Empire Earth.cpp: the start-up (EEInitializePart1/2, the display, the graphics and its 38 fonts, the sounds, the database's 26 tables, the game objects, the threads, the persistents, the data paths, the menus' screen, the video mode, a new screen size, the game view), the shutdown routines (the graphics, the threads, the sound manager, the game objects, the database), EEClearGame, EEAttackPlayers, EELoadNetworkSettings, EELoadSound, the media loads | ee_game gamecpp `startup.rs` | the functions forward (one statement); `EEStartupOp` (the font and table names as two C++ tables) |
| EEGraphics.cpp: FrameStarting, FrameDone, HandleMessage, RestoreSurfaces, SaveScreenShot | ee_game gamecpp `graphics.rs` | the methods forward; `EEGraphicsOp` |
| **Round 7** (branch `rust-core7`; the game's own bodies over one host, EEGameOps.cpp's `ee_gamecpp`, `EeGameCpp`) | | |
| EECalamityUpdate.cpp's host (the calls every class shares, each class's world steps: the quake's cracks, the storm, the volcano and its cleared footprint, the time warp, the teleport, the logic bomb, the cloak and its capitols, the meteors, the area effects, the leprosy) | ee_game gamecpp `calamity.rs` | EECalamityUpdate.cpp: the run's C++ objects (`EECalamityUpdateHost`, its state in and out); `EeCalamityHostFfi::call` is `ee_gamecpp_calamity_call` |
| EECalamity, EECalamityManager, EECalamityClass (all but the ctor, GetCost, GetUnitSet, GetContagionFunctor and the save Io host), the contagion functors' ctor, Update, Infect, Cure, Apply; EECalamityCast.cpp (deleted) | ee_game gamecpp `calamity_objects.rs` | the methods forward (one statement each); `DestroyCalamity(iterator)` gone (Update erases by index) |
| EECalamityCapture.cpp (CALI, CALK), EETechCapture.cpp's calamity part (CALW, CCAS and its sweep, CALT, CONT, the calamities' game) | ee_game gamecpp `calamity_capture.rs` | the hooks are one-line C++ wrappers over the Rust; the event lists are Rust statics |
| EEWorld.cpp: the ctor's members, StartGame, CreatePlayers, AddComputerPlayers, Clear, RemoveAllUnits, Reset, ReplacePlayer, PlaceQueuedUnits, ResortUnit, the active queues, the resource users, the stances and RebuildTeams' stances, the slot moves, LoadMedia, UnloadMedia, DumpMedia, the pauses, SetTimeOfDay, SetPopulationLimit, SetNumPlayers, MarkPlayerOut, ScreenToWorld, GetPlayerIndex, GetPlayerBySlot | ee_game gamecpp `world.rs` | EEWorld's methods forward; its C++ calls and members are `EEWorldOp`'s cases (in EEWorld.cpp, beside the file statics they read) |
| **Round 6** (branch `rust-core6`; the owner's rule of 2026-11-20: a C++ call from Rust is a one-statement shim) | | |
| EESimEditor.cpp's steps (EESimEditorStep's 70 commands) and digests (the save's and a file's chunks, the world, the scenario lists and texts, the area screen, the trigger screens' controls, the form's controls, the players, the terrain tab, the tech lists, the form state, the trigger-only report, the open trigger and object) | ee_game sim_driver `sed_steps.rs`, `sed_digest.rs` | EESimEditor.cpp: the step's run on the UI thread (the step action, the marker, the clock pin) and one host case per C++ call or member (`ee_simcpp_sed`, `_text`, `_float`; `EeSimDriverSed`) |
| EESimCivBuilder.cpp (the "cb" steps, deleted), ee/EESimEditor.h (deleted) | ee_game sim_driver `sed_civ.rs` | the same host |
| EESim.cpp's host bodies: the form on top and its class, a click, the lobby's combos, the screens' lists, the control of a screen event, the physics' clock, the editor's presence, the idle human, the save request, the platform switches, --flare, --volcano and the boulders, the rules' overrides, the AI ids, a unit class's value; HostSweep, the combat sweep's host, the unit-list search sweep, the missile sweep, EESightCaptureSweep | ee_game sim_driver `sim_host.rs` over `sim_ops.rs` | EESim.cpp: the shorter host table and one case per C++ call (`ee_simcpp_sim`, `_text`, `_float`; `EeSimDriverSim`) |
| **Round 5** (branch `rust-core5`) | | |
| EEPlayer's private lists (mStrandedUnits, mUnitsToRepatrol, mLoadedUnitIDs, mConstructionSiteIDs, mWonderIDs, mSoundLoadedClasses, mLoadedMedia, mUnitsOffMap) | ee_sim units `player_lists.rs` (EeUnitsPlayerLists, EEPlayer::mLists) | the methods over them are one-line calls; the units' reference counts and ids through `ee_units_lists_host` (EEPlayer.cpp) |
| EEWUnitsOffMapInfo (the class, its Load, Save, RepairPointers, SetUnit, ReleaseUnit) | ee_sim units `player_lists.rs` (EeUnitsOffMapInfo) | ee/EEWUnitsOffMapInfo.h: `typedef EeUnitsOffMapInfo EEWUnitsOffMapInfo`; the callers set `mReason` through GetOffMapInfo as before |
| EEPlayer::mTownsByID (written, never read), mL9B4 (made, never used), RemoveTownID | (gone) | |
| 88 dead class-static save keys (EEPlayer, RTSPlayer, RTSUnit, EETechTree, EETechTreeEpoch, RTSMap, RTSTile, RTSVisibleMap, EEMap, EECivilization, the persistent helpers) | (gone: dead code, not a move) | |
| **Round 4** (branch `rust-core4`) | | |
| EETechTree.cpp's gEpochCount, sNodeEpochs, EETechTreeEpochOf, EERegisterTechNode | ee_sim tech `tech_ids.rs` | EEEpochCount, EEIsEpochID, EETechTreeEpochOf inline in ee/EETechTreeTechID.h over two hand-declared Rust calls |
| the tech tree's captured entry points (TNRS, TNPR, TSOL, TTRS), TEPO, TRTE, the TNWK walk records (EETechTree/Epoch/Node.cpp, EETechCapture.cpp) | ee_sim tech `nodes_capture.rs` (the FfiHost answers the wrapped host operations) | the methods are walk forwarders; NeedsUnitMedia and GetBuildTime call ee_tech_capture_node_walk |
| EETechTreeNode::LoadMedia, UnloadMedia, GetCostString; EETechTreeEpoch::LoadMediaOfKind, UnloadMediaOfKind | ee_sim tech `node_media.rs` | EETechHost's MEDIA_EFFECT and MEDIA operations (EETechMedia) |
| EETechTreeEpoch::Get | (inline in ee/EEPlayer.h) | the epoch's std::map |
| EEAppCaptureWorld.cpp's cheat sweep (CHET, CHEF, the 42 lines), MAPK, MAPP, MMPX, MMSN, CHLS; EEMiniMap::GetCell | ee_game app `cheat_capture.rs`, `world_capture.rs` | a five-call host (parse, apply, the switch, the upgrades' levels, the camera); the map, mini map and cheat units call the records directly |
| GEWindow's getters and Resize (GEBitmap.cpp); the GE objects' hosted constructors in the LLE headers | (inline in GEWindow.h); ee_render ge `game_hosts.rs` | GEVertexHost, GEObjectHost have C linkage and are named by Rust only |
| **Round 3** (branch `rust-core3`) | | |
| FSMemoryFile.cpp, FSChunk.cpp, FSArchive.cpp, FSRustOps.h | (ee_base fs memfile.rs, chunk.rs, archive_obj.rs already) | lle/FSMemoryFile.h, FSChunk.h, FSArchive.h inline; `FSMemoryFile::Ops` the FSFile table; Close/Copy/FOpen (stdio) in File System.cpp |
| SESoundManager.cpp, SEMixer.cpp, SEScore.cpp | (ee_audio sound already) | lle/SESoundManager.h, SESample.h, SESMInstanceNode.h, SEMixer.h, SEScore.h inline; `ee_soundcpp_*` in Sound Engine.cpp |
| ESChecksum.cpp | (ee_base error checksum.rs) | lle/ESChecksum.h inline |
| NESynchronousClient.cpp, NESynchronousServer.cpp (the forwarders) | (ee_net client.rs, server.rs) | inline in their headers; the units keep the constructors and hosts |
| GX/GX.cpp | (ee_render gx ffi.rs) | gx/GX.h inline with the extern "C" declarations, the ABI checks, the harness /include pragmas; GXGameSize in EEPreferences.cpp |
| Map/EESightCapture.cpp (TSGT) | ee_game `sight_capture.rs` (rust/game/sight_capture.h) | ee/EESightCapture.h: `EESightScope` inline; `EESightRecord` (EEMap.cpp); the end sweep in EESim.cpp |
| EETechCapture.cpp's node/epoch/tree states, TCST, EVHP, CALC, TRTE, EVUN, TNWK; EECivCapture.cpp's CVMG head | ee_sim tech `capture_rec.rs` | the hooks (EVHP's and CALC's point at Rust); C++ wrappers pass the Rust records and the C++ members |
| 1,527 #include lines of 71 units (Empire Earth 591, Graphics Thread 244, Civilization Builder 221, Communications 193, Persistent 150, the rest 128) | | each unit's object symbol for symbol HEAD's (llvm-nm); EEWorld, EEPlayer, EEGlobals and five LLE emission units untouched |
| **Round 17** (branch `rust-core17`; two forks, two passes each) | | |
| EECalamityManager.cpp, EESMArea.cpp (whole); EERandomMap.cpp's 25 read cases; the scenario host's, objects', events', round's and effects' world reads and plain writes; the map's, players' and units' pass-through cases; the physics' world, player and unit reads | ee_sim scenario `world_views.rs` (read, event, round, answer), rmap `views.rs`; gamecpp `map.rs` (world_map, map_tile, Mp*/Tl* helpers) | only calls on C++ objects stay in the hosts |
| EESMEffectRun's points and transformations (mPoint ... mCreateTransform) and their 19 cases | ee_sim scenario `run_state.rs` EeScenarioRunState (the class's second base) | C++ statements read it in place through `SMEGe<T>`; a static_assert pins its offset |
| the effect and event tables (sEvents, gEventEffects); the trigger entries' first/second/operator cases | ee_sim scenario `event.rs` EvTable, `trigger_members.rs` entry_field | EEEvent is the record's class |
| the contagion functor's CanInfect/Update/Infect/Cure/Apply members; EEContagionHelperUpdate, EEContagionHelperAddUnit (dead) | gamecpp `calamity_capture.rs` helper_update; by path | |
| the scenario's camera statements and EEChangeUnit | the hook gamecpp `camera_io.rs` registers into ee_sim (`world_views::register_camera`), `Lookups::change_unit` | |
| about 200 duplicate host cases (game actions, messages, session, save, physics, Empire Earth, database) | their identical twins (Rust callers renamed) | |
| the game actions' record reads, group calls, camera and mini map cases; the message bodies' unit and player members; the session's member addresses, header versions and checksum; GetPlayerBySlot; the physics' communications facts | gamecpp `game_actions*`, `message.rs`, `net.rs`, `session_objs.rs`, `physics.rs` | |
| EEPhysics' SendAutoSave case | gamecpp `mrecord.rs` new_record + ee_net `ee_net_sv_send_to_all_and_wait` | |
| the seven EEGameOps record casts (UnRts, UnFields, CxFields, UcFields, PlRts, PlSaved, PlFields) | gamecpp `records.rs` | |
| EELoadOrSave, EESelectUnitsIDs, RandomMapInitialize, SaveGameToFile, EEFamilyCount, EEDeleteMediaTable, EEParseCommandLine, EEDumpRules, EEClearRandomMapGenerators | callers call Rust directly (msg_objs.rs selection_ids) or none (dead) | the generator list's five shims are inlines in ee/EERandomMapGenerators.h (callers in WON/UI) |
| **Round 16** (branch `rust-core16`) | | |
| EETeam, EEVCWonder, EEVictoryCondition, EEVCWonder.cpp; gWorld/gGameState/EEPWorldHelper mTeams | ee_sim app teams_ffi.rs (the only store); ee_game gamecpp teams.rs (state and helper teams, load/save), civilization.rs (wonder victory by team index) | the mirror, C12TeamsResize/SetPlayers gone |
| EEStatisticsHistory, EEStatisticsRecord (gWorld.mStatistics) | ee_game gamecpp stats_history.rs | the post-game summary's and game view's shims are Rust exports |
| EEGameState mPlayers, mLoadedPlayers, mRestorables | ee_game gamecpp state.rs | the restorable pushes keep the FSRestorable upcast in C++ |
| EECameraControl mUnitA/mUnitB; the world's camera calls | ee_game app camera_ffi.rs UNITS, gamecpp camera_io.rs | the hosts' camera cases gone |
| EEGlobals.cpp (19 aliases) | | users read gWorld.mX |
| RequestSaveNew, ChunksBuild, the fixed EEMRecord constructions | ee_game gamecpp mrecord.rs, persist_save.rs build_chunks | |
| **Rounds 1-2** (branches `rust-leaves1`, `rust-leaves2`) | | |
| EECPPlaceCapture, EEAIArea, EEColorTable, EECPBehaviorTable, EEUnitBehavior, EEDatabase, EEUnitSet(Manager), EEGameVariant, EETeam, EEHumanPlayer, EECDKeyStrings; EESimCapture, EEAIAStarCapture, EEAIContinentCapture, EEWorldViewCheck, EEVoting, EECPCombatManager, EEStartingResources, EEUCUpgradeTable, EEAIUnitTargetingTable, EECPEngine | PORT_LEARNINGS "The game's leaves, round 1" / "round 2" | |
| **Round 18** (branch `rust-core18`; the data records pass: three forks, one at a time after the disk alert) | | |
| phase 1: about 330 field-only host cases on members already in records (EESimEditor 47, EESEARust 26, EESERBUnitTypes 22, EESETSObject's SeobField/SeobFlag whole, EESim 30, the graphics, map, physics, message, preload and random map hosts 86, EEWorld/EEGameOps/EEPWorldHelper 26) | the Rust callers read the records: gamecpp `records.rs` (un, cx, uc_links, stats, ghost, physics, ...), editor `record()` answers, ee_sim `entry::element_record` | the chain-end assert names UnGetComplex (EETechTree.cpp) |
| RTSWorld's and EEWorld's plain members; RTSWorld.cpp's nine member shims; the world layout's 15 member offsets; EEWorld.cpp's 41 member and raw setter cases | ee_sim `records.rs` EeRtsWorldFields (first base), EeWorldFields (second base) -> rust/sim/records.h; layout `rts_world_fields`, `world_fields`; gamecpp records.rs world, world_rts, g_player | the game options, voting, camera control and GE members stay C++ |
| EEGameState's plain members (gamecpp state.rs' EeGameStateTail mirror) and EEWorld.cpp's 19 game state cases | ee_sim `records.rs` EeGameStateFields (second base) | StTail is its cast |
| EEServer's and EEClient's plain tails (session_objs.rs mirrors + static_asserts), EEEnvironmentManager's numbers (11 cases), EECalamity's pointer members and effect handle (11 cases) | ee_sim `records.rs` EeServerFields, EeClientFields, EeEnvironmentFields; ee_sim tech `calamity_record.rs` EeCalamityLinks | one cast case each (C11SvTail, C11ClTail, DeFields, CalLinks) |
| second pass: 73 host cases reading the new records (editor world options, save helper, camera, flags, network load state, statistics, scenario) | the records through the layout (gamecpp records.rs g_world, g_rts, g_fields) | |

| **Round 19** (branch `rust-core19`; the data records pass continued, one fork) | | |
| phase 1 leftovers: about 60 field-only host cases (EEARust's mouse, options and physics fields; EEGameState's UI seed and replace-on-load; the calamity class flags; the scenario capture's goal kind, weather and camera; the scenario manager's messages; EESMEffect's gate lock and effect kind; EESETSEffect, EEUIFSETerrain, EESEUnit (17 gate and wall cases -> 2 casts), EESEARust's quick save (a GA_FIELDS cast), EESimEditor's SeaAction, the random map's TileSetHeight; the preload host's media count and effect id) | gamecpp records.rs `user_interface()`, weather.rs; ee_sim scenario world_views (`register_environment`); screens editor_seax `ga_fields`; ee_render geffect_table `media_count`, effect_reads `GraphicEffect::fields` | |
| EEWorld::DumpMedia's five Rust dumps (EEGraphicEffect::DumpIDs, EEDumpGraphicObjectTable, EESoundObject::Dump, the buttons' and terrains' DumpAllLoadedMedia) | gamecpp world.rs calls preload_media.rs and db_media.rs by path | |
| 37 units -> 9: the Graphics Thread (7), Database (4 originals), Data Pre-Loading Thread (5), Persistent (6 originals), Physics Thread (4 originals), Map (3), Campaign (3 with EECampaign.cpp), Scenario Editor (17 with EESEIAExport.cpp), Scenario Manager (4 originals) one unit each; EEAppCapture.cpp, EERenderCapture.cpp, EEROTerrain.cpp, EEROUserInterface.cpp (empty) gone; ee/EEDeleteVectorContents.h gone | build/c19/merge_units.py (sections in link order, one include list), inc_trim.py (project includes only) | Communications stays apart (the WON drivers compile EEServer.cpp and EEClient.cpp alone) |
| **Round 20** (branch `rust-core20`; batch 33 merged, one fork) | | |
| the record casts: CalFields, CalLinks, DeFields, StTail, WOptions, OptFields, C11PlayerFields, C11SvTail, C11ClTail (fork A) | `ee_base::record_head!` heads in ee_sim world heads.rs (calamity, environment manager, game state, the options and their players, the terrain table, server, client; new base heads FSPersistentHead, TSLockableHead, NESynchronousCommunicationsHead), checked at start-up through EEWorldLayout.cpp's EE_RECORD_BASE list; gamecpp records.rs cal_fields .. client_fields | MmTail (a member deep in EEMiniMap, not a base) |
| the options records EeAppOptionsFields/EeAppOptionsPlayerFields moved to ee_sim (app options_fields.rs); GAME_OVER_SCENARIO, the random map's StartEpoch and TerrainAmbientChance read the records | ee_sim world view `game_options()`; `ee_rmap_create_random_map` takes the options | |
| the GE-typed members: RTSWorld's mTransformation and mLine, EEWorld's six vectors and transformation (sun, moon, wind), EECalamity's rectangle and points, the weather colours, EEGameState's map centre; 16 host cases | EeRtsWorldFields, EeWorldFields, EeCalamityLinks, EeEnvironmentFields, EeGameStateFields (C++ by name: the records headers declare them with the GE classes) | EEMiniMap's corners and transformations, the calamity's U2DPoint<unsigned long> tile (no mirror type) |
| the Empire Earth folder's 12 original units -> 1 (Empire Earth.cpp; include list trimmed by 104) | tools/build.py's windowed-software rules and the folder's three harness hooks keyed by Empire Earth.cpp; layout_gen compiles Empire Earth.cpp alone | EEGameOps, EEGameLog, EESim*, EETestFixture, EEAppCaptureWorld stay apart (extra units) |
| the POSIX census runs again (every unit failed in LLVM 23's mmintrin.h): glibc's cdefs.h defined `__attribute__` away without `__GNUC__` | include/compat/glibc_attribute.h, forced first on Linux (tools/xbuild.py, census and game) | 112/114 compile; 2 fail for other lanes (below) |

| **Round 21** (branch `rust-core21`; the entry points in Rust, two forks) | | |
| WinMain, the POSIX main, EERun's wrapper, EESimMain (EESimMain.cpp deleted), the `#pragma optimize` pair | gamecpp `entry.rs` WinMain (#[no_mangle]), `posix_main.rs` ee_game_main (tools/xbuild.py links it as `main`: `--defsym` on Linux, `-e` on macOS), sim_driver `ffi.rs` sim_main and ee_sim_exe_main (EE-SIM.exe: `/ALTERNATENAME:main=ee_sim_exe_main`) | a C `main` in the library would clash with the test programs that link it |
| the test profile's TestPresentation.dll load and its display rules (windowed, 32-bit) | ee_game's `test_profile` cargo feature (tools/build.py RUST_FEATURES; linked as ee_game-test_profile.lib) | build.py's Empire Earth.cpp overlay entries are gone; HARNESS_HOOKS stays |
| EECreateInstanceMutex, EEReleaseInstanceMutex, CoInitialize/CoUninitialize, EEInitializeDisplay, EEInitializeSounds, EELoadSound, EEGamePreferences::Load, EEMenuWidth/Height | gamecpp `entry.rs` (the mutex #[no_mangle] and out of line: the legacy harness's bypass), `startup.rs` (EELoadSound and the menu sizes under their C++ symbols: MSVC's on Windows, Itanium's elsewhere) | game_session.py names EECreateInstanceMutex and ee_gamecpp_startup_sounds |
| about 130 host cases of EEStartupOp, EEWorldOp, EEGameStateOp and EECore10Op* that forwarded to Rust or read a global or record field (forks A and B): the rasterizer's setters (GERasterizer's mRust/mDX7 read in place), the db tables, the options (LobbyOptions/StOptions by address), gInstance and five more globals' storage | gamecpp `rast.rs`, `startup.rs`, `world.rs` `direct`, `globals.rs`, `records.rs` | what is left calls C++ methods, containers, UStrings or new/delete |

| **Round 22** (branch `rust-core22`; whole units, two forks one at a time) | | |
| EEAppCaptureWorld.cpp and ee/EEAppCapture.h (the map captures' hook pointers and EEAppMapScope) | gamecpp map_more.rs calls ee_app_capture_map_enter/leave and ee_app_capture_sight itself (the world map's mesh, the player's record id); EEMap.cpp's MxScopeEnter/Leave/CaptureSight cases gone | |
| EESim.cpp (fork A): 54 of its 107 EeSimDriverSim cases | sim_driver sim_ops.rs answers them before the host: ee_ui::direct (forms, controls, combos, lists), the records, the Rust bodies the C++ forwarded to, existing gamecpp ops | the other 53 (dynamic_cast/typeid, std containers, members in no record) moved unchanged into EETestFixture.cpp |
| EESimEditor.cpp (fork B): 63 EeSimDriverSed cases and the float host; 17 EEFixtureHost cases | sim_driver sed_host.rs, fixture compound.rs (ee_ui::direct, the scenario manager's lists, the records) | the step classes (EEAction/UIEvent vtables), the *Access structs and the C++-only cases moved into EETestFixture.cpp (842 lines: the one TEST ONLY host) |
| the music manager's trampolines ee_musiccpp_* (but the songs' random pick and score id) | gamecpp music_io.rs (#[no_mangle]): the members' record, the Rust conductor, the settings record, PlatSleep | |
| EEMusicManager and EECheatCodes devirtualized (destructor-only families) | music_io.rs reads the members at the manager's address (EmMembers gone); cheats.rs `game_cheats()` reads gCheatCodes' first member (DcParse, DcApply, CheatApply gone) | |
| DvApplyUpgrade, DwWonderTime, DcEndGame, EoDifficultyLevel, EoPrimitive; the unused UnGetClass, PphCopyPlayers, RunSqrtTable | the callers call ee_screens_civm_apply_upgrade, ee_units_player_rest, ee_physics_end_game, ee_units_save_primitive and read the settings record | |
| the legacy harness's keys (gates.sh --legacy reaches a game again) | tools/harness/hbuild.py: the renderer checkpoints ee_dx7r_activate_screen / ee_dx7r_show_scene, the native-error guard ee_error_record_native, the RNG trace's entries 0 when absent; game_session.py's seed pin ee_gamecpp_msg_start_loading (#[inline(never)]); EEStartLoading gone | |

| **Round 23** (branch `rust-core23`; the class families, two forks one at a time) | | |
| seven destructor-only classes devirtualized: EEAmbientSoundManager, EEAmbientWorldAnalyzer, EEAmbientSound, EECivilizationManager, EECivPowersManager, EECameraControl, EEDataPreLoading | ambient_io.rs reads the manager's record and the analyzer's counts in place (AmbientHead, asserted), a sound's record at the sound; the five Ambient* cases, EaSoundFields, DbLoadCivPowers/DbLoadCivilization (startup.rs loads through ee_screens_civm_load) gone | EEUIManager (UIManager overrides), EEEffectManager/EEEnvironmentManager (FSRestorable/FSPersistent dispatch) and the four UIFormManager subclasses (a form deletes its manager through the base) are real dispatch: not this round |
| the server family NESynchronousCommunications -> NESynchronousServer/Client -> EEServer/EEClient without a vtable (fork A) | gamecpp session_objs.rs: ee_gamecpp_server_game_host, ee_gamecpp_server_mm_host, ee_gamecpp_client_game_host replace GameHost<EEServer>, GameMessageManagerHost<EEServer>, EEClient::Host; EEDeleteCommunications deletes by kind; ExecuteRemovePlayer is session_objs::remove_player; EEServerCast/EEClientCast; 30 host cases in Rust (the locks, the engine record's values, the tick, the checksum) | EEServer.cpp 521 -> 286: 65 cases on C++ objects (UWideString registers, the UI posts, EEWonNetGameInfo, FSFileSpec, sounds, actions) |
| the message family NEMessage -> NEMRecord, EEMessage -> EEMRecord without a vtable (fork B) | nemsg.rs `ee_ne_msg_*` by kind (engine record, game record, a registered stand-in), deletion by registered deleters; EEMRecord's members in place (mrecord.rs FAST_ID_AT, RECORD_AT, STRING_AT, LIST_AT; mList a Rust Vec); 41 Lc/Msg/Str host cases and 7 execute/release shims gone | EEMessage.cpp 562 -> 475: about 120 EEMessageOp cases on C++ objects |
| EEAction's two slots (run, undo) | screens actions_ffi.rs matches the action's class byte (EEARust's record, the lobby's function, EE-SIM's editor step); the undo was empty everywhere; three action shims and SEAX_GA_FIELDS gone; EEARust's Execute/SelectInRectangle not virtual | UReferenceCounter's destructor slot stays (the family's base: GEBitmap, RTSUnit, ...) |
| the screens' camera shims; EECameraControl's Revolve, Rotate, Scroll, ResetZoom | scr_rec.rs over gamecpp camera_io.rs | the other camera forwarders' callers are other crates' hosts (ee_sim units, scenario) |
| **Round 24** (branch `rust-core24`; three units deleted and four families, five forks one at a time) | | |
| measure (port_metrics origin/rust c738ce1bc -> tip) | C++ lines -1,099 (54,894 -> 53,795), compiled files 43 -> 40; code -660, shim -571, logic -89; extern_c -5, unsafe +171, layout +4, Rust +1,899 | short of the brief's -1,500 |
| EEMessage.cpp deleted (fork A) | 85 of its 126 cases Rust (gamecpp wstr.rs, msg_direct.rs; the chat lines through c_format, byte-identical), EEMRecord's ctors and EENewSelectUnits inline in ee/EEMessage.h, the message registration in Empire Earth.cpp's entry, the farm sort a lambda in EEGroup.cpp, GetGroundPoint and CanAttackClass to EEMap.cpp/EEComplexUnit.cpp | 41 cases on C++ objects moved to Empire Earth.cpp's EEGameStateOp: saved-game C++ functions, `new`s of NEMRecord/actions/events, std::vectors of C++ types, the units lane's goal/gate/placement C++, MainFormGroup0 |
| EEServer.cpp deleted (fork B) | 82 of its 88 cases Rust (gamecpp server_direct.rs: the lobby registers, the slot info, the UI posts and the message box with a Rust cancel callback, the sprintfs, the WON info, sSample, the transfer files on EeFsSpec, mBehindFirewall a Rust map); EEServer/EEClient ctors and dtors inline in their headers | 6 cases to EEGameStateOp: `new EEMRecord`, the physics' message deque, three action `new`s, the human player's name |
| Empire Earth.cpp's class forwarders (fork C) | 55 members gone, callers call Rust: EECameraControl 14, EEWorld 23, EEAmbientSoundManager 7, EEGamePreferences 2, EEGameOptions 2, EEEnvironmentManager::Tick, 5 non-members | kept: ctors/dtors, EEEMStorm's Load/Restore/Save, the camera's MoveTo, EEWorld::GetUnit (hot header), RemovePlayerFromGame (harness hook), EEPointUnitOrTile(XY) |
| EEGameLog.cpp deleted (fork E) | about 100 cases Rust: the preferences (the settings defaults a Rust record), the game options (the Rust rules), the game log (EEGameLogIncome exported under its C++ name), music, statistics, cheats (EECheatCodes inline in its header), the ambient host over a mirrored layout | 10 cases to EEGameStateOp: the ambient sounds' std::vector, the 9 storm cases (`new EEEMStorm`, mStorms) |
| FSFile, FSFileSpec, FSMemoryFile without a vtable (fork D) | one `ee_fs_file_*` export per former slot matches mKind (ee_base fs cppfile.rs); FSMemoryFile's 26 overrides gone; the vtable word kept as `mReserved` (no offset moved); FSDeleteFile deletes by kind, FSFile's operator delete deleted so a plain delete does not compile (20 sites, 4 found only by the compiler; FSPath's kCalls really relied on the virtual dtor) | census: FSFile 3 classes / 30 virtuals -> gone |
| UIFormManager's 4 subclasses (lead) | the vptr slot holds the kind (pointer-sized: EEUISCIFormManager's record keeps its offset); User Interface.cpp's form_manager_delete calls gUIFormManagerDelete, EEScreens.cpp's match on the kind; the base destructor protected | census: UIFormManager 5 classes -> gone |
| EEEffectManager, EEEnvironmentManager without FSRestorable/FSPersistent (lead) | EEPTPRestorable (player/tech 9) calls Load/Save by type; state.rs repairs the two managers by their own kinds (ee_gfx_manager_repair, ee_gamecpp_env_repair); EnvironmentManagerHead without a head | FSRestorable 17 classes -> 2 with scenario/RTS 4 merged (EEMap, EEScenarioManager without it): only the bases FSRestorable and FSPersistent are left, nothing overrides their 6 virtuals |
| **Round 25** (branch `rust-core25`; EEGameOps.cpp deleted, the parked cases, 20 single-class vtables; three forks in parallel) | | |
| measure (port_metrics origin/rust 172fac7e2 -> tip) | C++ lines -792 (50,933 -> 50,141), compiled files 37 -> 36; code -571, shim -461, logic -110; classes -5; extern_c -8, unsafe +49, layout +1, Rust +1,747 | short of the brief's -1,500 |
| EEGameOps.cpp deleted (forks A, B; lead) | fork A: 138 cases answered in Rust (gamecpp gameops_direct.rs: hf/hd ask it before the C++; each arm the C++ statement over the records or the Rust the member forwarded to); fork B: 77 calamity cases (EEContagionFunctor a Rust struct, EECalamity and EECalamityClass Rust-made with EeCalamityTail, EECalamityManager's two vectors Rust arrays, EECalamityUpdateHost a Rust CalHost; ee/EECalamityUpdate.h, ee/EEContagionFunctor.h gone); lead: PickUnitAtMouse (gMouse's record + the picker's Rust), PlSetClassMedia (the pre-loader's own SetUnitClassMedia case); the entry `ee_gamecpp`/`ee_gamecpp_f` is Empire Earth.cpp's world op | VecUnitsNew/Delete moved with the entry (the units lane's wall gate test fills a C++ vector) |
| the parked cases (fork C, lead) | 39 of the 59 answered: the player/upgrade/gate forwards, the picker's and tech tree's id vectors, the storms (EEEMStorm.h gone, a Rust list), the ambient sounds' list, the physics server queue (EEPhysics' deque), the civilization upgrades, the human name, ReplaceUnit/PlaceUnit/CanPlace/BuildGate, the formations, TrimAutoSaves, CxQueueGoal | 20 left (Next) |
| single-class vtables (lead) | dropped: EEToHitTable, EETerrainTable (its record head), EECliffTerrainTable, EETerrainColorTable, EEArtificialIntelligence, EEOrbital, EEWheel, EEAnimal, EEPathManager, EEUnitClassImprovement, UReferenceContainer, UIBackgroundTable, UIFontTable, UIControlsTable, UResourceFile, FSArchive (EeFsArchiveObj lost its vtable word), FSChunk, GETerrainMesh; EEComputerPlayerBehaviorTable deleted with its global; EEEMStorm gone (fork C). Census: 32 hierarchies, 24 of one class -> 12 and 4 | EEButtonObject (3 virtuals), GEVertexArray/GEPolygonArray (LLE/UI), WriteBuffer (WON) |
| the UI controls' dynamic_casts (lead) | `UIControlAs<T>(control, kind)` (lle/UIControl.h) in EETestFixture.cpp, EEGraphics.cpp, EECivilizationBuilder.cpp; the fixture's FxAsCheck, FxAsStatusButton, ListOf, IsCheck, IsList, IsCivList answered in Rust (ee_ui direct.rs `control_is`) | the screen events' casts (UIEvent has no kind yet) |
| **Round 26** (branch `rust-core26`; five whole units, EEMRecord Rust-made, the parked cases; forks A-E, D and E resumed by a second lead) | | |
| measure (port_metrics origin/rust 191a299a7 -> tip) | C++ lines -1,105 (47,403 -> 46,298), compiled files 36 -> 32; code -614, shim -459, logic -155; extern_c -5, unsafe +230, layout +8, Rust +3,288 | short of the brief's -1,500 |
| EERules.cpp, EETerrainTable.cpp, EEContagionManager.cpp deleted (fork A) | the epoch lookup ee_data_rules_epoch; the db object tables Rust's, GetAttackFactor and the animal lookup Rust; the contagion world's and calamity record's cases Rust | EEDataTextFile.cpp kept: about 70 cases on EETerrainTable's UStrings/vectors/textures, EEAnimal's vectors, EEButtonObject's table and texture, FSFile, gMediaTable |
| EEMRecord/NEMRecord made in Rust (fork B) | allocation and deletion in Rust; 73 sites call EENewMRecord/EENewNEMRecord; NewStartGameRecord, C11MsgNewRecord, SsNewRecord0 answered | the EEAction family: EEARust is a C++ object behind UReferenceCounter's virtual destructor (LLE/UI 12 owns that slot) |
| the parked cases (forks B, C) | 17 of round 25's 22 answered (B: the three record `new`s; C: the civilization request without EECBRequestUpgrades, PlAddEvent, MainFormGroup0 in the main form's record, WRemovePlayerFromGame (the legacy hook re-keyed), the saved games, the units' goal cases, VecUnitsNew/Delete); gameops_direct.rs' arms are functions their callers call (131 EeGameCpp variants gone) | 5 left: NewChatAction, SsNewRemovePlayer, SsNewBootClient, SsNewServerMigration (EEAction), NewTimerExpiredEvent (UIEvent still `new`ed in C++) |
| EEPhysicsSweep.cpp deleted (fork E) | the capture sweeps' host is ee_sim units sweep_game.rs | |
| EEDataPreLoading's members a record (fork E) | EePreloadFields; its thread, events, game state, world lock and comms in Rust (24 EePreloadCpp cases gone) | 489 -> 441 lines: the media classes' bodies (EEGraphicEffect, EEGraphicObject, EESoundObject, gMediaTable) stay |
| EEPhysics.cpp (fork D, lead) | 858 -> 486: the air traffic host Rust (EEAirTrafficControl.h gone), 42 EePhysCpp cases, 22 physics model and 8 patrol group host functions, EEComplexUnit::Step, the PMST blocking id | left: mRandom (URandom), mLoadSaveRequests/mUnitSwaps (std::vector), the save and server locks, the UI posts, the physics model host's C++ calls (goals' virtuals, the map and mesh, effects, tag points) |
| EEButtonObject (lead) | devirtualized: the destructor not virtual, LoadMedia/UnloadMedia gone (callers call the Rust acquire/release) | census: EEButtonObject off the single-class list |
| **Round 27** (branch `rust-core27`; EEPhysics.cpp and EEDataTextFile.cpp deleted, the media classes, Empire Earth.cpp's cases; forks DTF, PRE, PM, EC) | | |
| measure (port_metrics origin/rust b198438c3 -> the final tip) | C++ lines -1,160 (40,187 -> 39,027), compiled files 32 -> 30; code -647, shim -495, logic -152; extern_c +17, unsafe +150, layout +6, Rust +1,507 | short of the brief's -1,500 |
| EEDataTextFile.cpp deleted (fork DTF) | EETerrainTable, EECliffTerrainTable, EEButtonObject, EEAnimal, EETerrainColorTable are views of Rust allocations (gamecpp db_media.rs EeGame*); every EECore10OpB5 case answered (ee_base fs, ee_render's textures and bitmaps, a Rust lock); EEDbFindFile's callers call Rust; EEButtonObject::sTable is ee_data's ee_db_buttons | -250 |
| the media classes (fork PRE) | gMediaTable and gSoundObjects Rust tables; EESoundObject a Rust-made record; the songs' random pick, ReadNewMusic, the music and effect kinds' loads Rust; 55 EePreloadCpp cases gone | EEDataPreLoading.cpp 441 -> 281: EEGraphicObject's C++ vectors, EEMusicObject/EEGraphicEffect (UReferenceCounter), the player class media; -166 |
| EEPhysics.cpp deleted (fork PM, lead) | PM: the physics models' host Rust (ee_sim pm_host.rs, ee_game gamecpp pm_host.rs), the twelve singletons a Rust static, EEPhysicsModel::Step and EEPGSetPatrolPoints gone. Lead: EEPhysics a view of physics.rs EePhysicsObject (ee_physics_new/delete), every ee_physcpp case answered in Rust, the rts shims Rust, EEAfterLoad's std::function -> ee_physics_after_load_call, the swaps an EePhysicsSwapList | -252 (PM), about -300 (lead) |
| Empire Earth.cpp's cases (fork EC) | 60 host cases answered in Rust (gamecpp sim_calls.rs; net.rs is_server); one-line forwarders of EEWorld and free functions deleted; EEE2DBattlefieldAmbient.h gone | -207 |
| tests and tools | tcp_test's stand-ins dropped (xbuild tcptest builds and passes; its link named an undefined variable); rmap_stubs.cpp's URandom and startup paths dropped (the rmap gate builds); rmap_dump's CSV unit reader spells a quoted name as the golden digests do and reads the tables from the checkout's data/db (the gate is 2088/2088 again: it was 0/2088 since dbobjects went to CSV) | |
| final tip (origin/rust b198438c3 merged: units round 21) | both builds 0/0, headers, resurrect_check, rust gate, oracle 2-7, units capture 505, saveload matrix, scenario_check 28/28, won_host_coverage, both tours, gates.sh, gates.sh --legacy: all pass (PORT_LEARNINGS "The game core lane, round 27", last paragraph) | wontest: see there |
| the parked cases | not taken: NewTimerExpiredEvent and the four EEAction `new`s (LLE/UI 12's UReferenceCounter by kind reached origin/rust only at the round's last merge) | next round |

## Left, and why

- **What round 11 left** (the forks' reports, PORT_LEARNINGS "The game core lane, round 11"): lane A: EETile's pool
  (AddUnit, FreeUnitNode: a hot path), EEMiniMap.cpp's layout asserts (they guard minimap.rs' mirror), EERenderObject.cpp's
  global storage (other lanes read it), EEMouse's ctor (protected members), the switches that need friend access or
  file statics (EEPickOps, EERoUnitsOp, EECore9OpB); lane B: the camera's MoveTo and EECameraID, EEGameUtilities'
  and EEEMStorm's switches, EEGameLog.cpp's declarations and asserts; lane C: EERulesGenDecode.h (205, generated;
  20 units read its structs), the hot lookups (EEToHitTable, EEAnimal::Find, GetGroundPoint, CanAttackClass,
  EESortFarms' sort), the server's and client's members (about 12 other lanes' files write them), EEMessageID.h, the
  overlay-parsed headers (EETechTreeRecord.h, EECalamityData, EEWorldTableEntry), EEDbObject's file names,
  DeleteSaveTextTwin, GetLobbySlot, ServerSlot54; lane E: EESim.cpp's RngTraceHook, its stdio and descriptor hosts
  and the POSIX fault handler, Empire Earth.cpp's globals' storage (48 EE_CONSTRUCT_GLOBALs), the window pump,
  EESimPreferences and the POSIX smoke test, EETestFixture.cpp's hooks and Input case, EESimEditor.cpp's step
  classes, EEWorld.cpp's multi-statement cases.
- **What round 10 left** (the forks' reports, PORT_LEARNINGS "The game core lane, round 10"): EEEffectHost.cpp's
  layout table and world tables (142: offsetof over C++ classes, C++ lambdas); EERenderListsView and MakeLayout
  (EEROUnits.cpp, 76: C++ multimaps, offsetof); EEUnitPicker.cpp (52) and EERenderObject.cpp's globals and raster table
  (54); EERules.cpp, EERulesGenDecode.h, EEDataText.h, EEDataTextSpecs.h (cppgate compiles them standalone; the decoder
  is generated); the hot lookups (EETerrainTable::Get, EEAnimal::Find, the tech nodes' GetCost, EEToHitTable); the
  Persistent text names (GetSaveTextName, GetDateText: UString lengths and asctime); EEServer.cpp (150) and EEClient.cpp
  (30) (LAN-only); EEMessage.cpp's rest (the sort comparators, EENewSelectUnits); the calamity I/O switches and
  EECalamityRun; EEMap's TEST ONLY scopes and context, EETile's pool; EECameraHost's compound cases; EEAmbientSoundManager,
  EEMusicManager, EEPreferences, EEGameOptions, EEGameLog, WSTA; EESim.cpp's DumpState (157, --dump-at only),
  ChecksumText, RngTraceHook and the fault handlers; EESimEditor.cpp's step classes (EEAction/UIEvent vtables); the
  fixture's Input case; Empire Earth.cpp's globals' storage, EESimPreferences, the window pump, the POSIX smoke test.
- **Taken by other lanes this round**: the area effects (EEAEManager, EEAreaEffect, EEAreaEffectTemplate) and the
  civilization captures (EECivCapture.cpp) are the UI lane's (rounds 11 and 12); round 10's lane C versions were
  dropped at the merge.
- **What round 9 left in its files** (each fork's report, PORT_LEARNINGS "The game core lane, round 9"):
  the Graphics Thread's other units (EEROUnits.cpp 157, EEROTerrain 50, EEROUserInterface 47, EEROGroundShadows 39,
  EEMouse 32, EERenderSnapshot 30, EEROWater::RenderScene); EERenderObject.cpp's globals, layout asserts and raster
  table entries (about 113); EEEffectHost.cpp's layout registration and world table fills (159: they name C++
  lambdas); EEMap.cpp's TEST ONLY scopes, Load/Save's context, SetCliffTexture, the constructors; EETile's AddUnit and
  FreeUnitNode (a hot path); EEContagionManager's FILE switch and EECalamity.cpp (about 30 each); the Persistent
  helpers' rest (EEPCalamityHelper's constructors, destructor, Reset, operator=; EESaveLoad's GetSaveTextName,
  GetDateText, the .txt twin's delete; EEIsScenarioFile); EECivilizationManager's EECivHostCall (100: it needs the
  upgrade's and unit class's Rust record field names), EECivilizationBuilder, EECBCivilizationFiles, EECBUIListBox,
  EEMRecord, the tech tree's epoch and node Load and operator=, SumCosts' TSUM capture; the Database directory;
  EEGraphics::RenderTo (the post-game map capture: no gate reaches it); the start screen's Win32 window
  (EEStartScreen::ThreadMain, WindowProc), EESimPreferences, EEUpdateSavedGames and EEConvertGameFile; the POSIX
  main's smoke test (EESmokeTest: no Windows build compiles it).
- **What round 7 left in the moved files**: EEWorld::RecordStatistics (the records' strings and the Rust statistics'
  host callbacks), the teams' mirror (EEMirrorTeams) and the setters that delete and replace a manager; EECalamity's
  save Io host (EECalamityIoCall) and the contagion world host (ee_contagion_world: the Rust contagion manager's C++
  calls, 60 lines); EECalamityClass's ctor and EEGameVariant::GetGameVariant.
- **EEPlayer** (round 5's brief: the player whole in Rust): EEPlayer.cpp is 3,100 lines of hosts and orchestration
  over other lanes' classes; every decision is Rust already (ee_sim units player*.rs, 7,900 lines). The parts, by
  size: EEPlayerHost 340 (a case per C++ call of the Rust bodies: tech nodes, unit classes, the towns and herds, the
  groups, the patrol groups, the UI), the save operations 160 (a C++ sub-object's Load or Save each), the towns' save
  host 98, the tick's operations 69, the selection methods 180 (EESelectedGroup), ClearFootprint 69, the TEST ONLY
  PLST/PLEC capture 80, the constructors, destructor, Reset and Clear 150, the class media forwarders (EEUnitStats).
  The member containers of C++ objects are read in place by 13-38 files each and by the world views. What moves
  next, in order: the groups as Rust objects (Units lane), then the selection methods and the groups' parts of
  Reset, the destructor, Clear, the tick and the save; the towns' and herds' host cases straight into ee_sim::cp's
  town and herd bodies (Rust already; needs EeTownFields' and EeHerdFields' base offsets in the world layout,
  EEWorldLayout.cpp: Units lane); EEUnitClassUpgrade as a Rust record (Units lane) for the improvement cases,
  RefreshUpgrades and the media forwarders.
- **The tech tree's containers** (EETechTreeEpochList, each epoch's node map): the walks are Rust already over
  EETechHost; the containers hold C++ nodes (virtual GetCost, GetIsAvailable) the trees deep-copy (operator=), so a
  Rust map of them saves the four container cases of EETechHost and the epoch's map code (about 60 lines); not done.
- **The round's census** (tools/cpp_deps.py, the UI's units: User Interface Thread, UI Events, LLE User Interface,
  the scenario editor; EEFOFindNewTargetNearOldTarget aside): 325 edges (950 symbols) into this lane at the start,
  287 (859) after the GE constructors and the window's getters; GEBitmap.cpp 37 UI units -> 3, the tech ids 13 -> 9.
  The rest: EEGlobals.cpp (45 units: the globals' storage), the tech tree's EEEpochTitleID and EETechTreeEpoch::Get,
  EEPlayer's class media calls (they forward to the Units lane's EEUnitStats), EERenderObject's globals, the camera's
  forwarders (their host is EECameraControl.cpp's), the GE texture's stage setters, RTSMouse::ClampPosition.
- **What the lane's C++ is now**: forwarders that need another class complete or a Rust header too big for their
  header's includers, and hosts: the Rust objects' calls on C++ objects (the calamity classes' world steps,
  EECalamityUpdate.cpp; the players' and world's walks, EEPlayer.cpp, EEWorld.cpp; the render objects' fills,
  EERenderObject.cpp, EEEffectHost.cpp; the network's message ops). A host goes when its callees are Rust.
- **EERules** (208): the converter's cppgate compiles EERules.cpp (tools/eedata/cppgate.py line 45). Its eight
  lookups and the rules' load are 100 lines; the C++ structs are decoded from the Rust's bytes (EERulesGenDecode.h)
  and read as members by 20 units, so the lookups could only become inline readers (EECivBuilderRules::FindID and
  FindCategory have no caller, but EERulesGen.h is generated: tools/eedata/rules.py).
- **RTSWorld, RTSPlayer, RTSPhysics, RTSGraphics, RTSMouse** (1,600; the LLE lane's since 2026-11-20): C++ virtuals of the game's classes and their
  lists; the same.
- **GERasterizer's setters** (the LLE lane's since 2026-11-20; 130 lines of forwarders): rust/render/ge.h is 3,300 lines and GERasterizer.h has 100
  includers; they need a header of their own (a module of ee_render's ge split for them). **DX7Rasterizer's
  forwarders** (130): two of the draws use a .cpp helper and DX7Surface; DX7Rasterizer.h would include dx7.h.
- **AEFX** (EEAECapture.cpp), **the app sweeps** (EEAppCaptureWorld.cpp), **the message capture**
  (EEMessageCapture.cpp): they read C++ members (the area effects' C++ lists, the messages) or call C++ methods
  (GetCost, Modify, the cheats); round 7's calamity_capture.rs shows the shape (a Rust `Record` over the
  EEGameOps.cpp reads).
- **EEWorldLayout** (Units lane), **EEUnitStore** (Units lane), the media objects (EESoundObject, EEAnimal,
  EEButtonObject, the terrain tables: C++ media and texture objects), **EEVCWonder** (the wonders are not in the
  views), the message classes (their vtables are the network engine's).

## Next

Round 27's "Left" (PORT_LEARNINGS "The game core lane, round 27"): EEDataPreLoading.cpp's last 281 lines
(EEGraphicObject's turret, orbital and wheel std::vectors, which EEUnitClass.cpp, EEComplexUnit.cpp and EEGraphics.cpp
read; EEMusicObject and EEGraphicEffect, C++-made because they derive from UReferenceCounter; the player class media
through EEUnitClassUpgrade::Media); the 5 parked `new`s (the four EEAction subclasses and NewTimerExpiredEvent:
now unblocked: LLE/UI 12 made UReferenceCounter a kind, merged at the round's end); Empire Earth.cpp's remaining cases (about 440: the command-line
client and server `new`s, the storm paths over gPathManager, CreateMiniMap and CreateInfluenceTable, the world and state
`new`/`delete`s, the media dumps); EEGraphics.cpp's game core chains (the model calls need GEModel's Rust object);
EETestFixture.cpp. The rmap gate is 2088/2088 again (its CSV unit reader, fixed at the round's end).

Older: Round 26's "Left" (PORT_LEARNINGS "The game core lane, round 26"): 5 parked cases in Empire Earth.cpp, all `new`s of C++
objects: the EEAction subclasses (NewChatAction, SsNewRemovePlayer, SsNewBootClient, SsNewServerMigration: EEARust's
delete goes through UReferenceCounter's virtual destructor, which LLE/UI round 12 owns, and its members are C++) and
NewTimerExpiredEvent (UIEvent has a kind since LLE/UI 11 but is still made by C++ `new`). The whole units left:
EEDataTextFile.cpp (about 70 cases on EETerrainTable, EECliffTerrainTable, EEAnimal and EEButtonObject's C++ members:
make them Rust-made records with Rust strings and arrays), EEDataPreLoading.cpp (the media classes' bodies and
gMediaTable), EEPhysics.cpp (486: URandom, the two std::vectors, the locks, the physics model host's C++ calls).

Older: Round 25's "Left" (PORT_LEARNINGS "The game core lane, round 25"): 22 parked cases in Empire Earth.cpp, each with its
blocker. The `new`s of EEMRecord/NEMRecord (NewStartGameRecord, C11MsgNewRecord, SsNewRecord0: 77 C++ `new EEMRecord`
sites, so a Rust-made record needs every site and the registered deleter changed at once), the EEAction subclasses
(NewChatAction, SsNewRemovePlayer, SsNewBootClient, SsNewServerMigration: EEAction's family), EEScreenEvent
(NewTimerExpiredEvent: UIEvent's kind, LLE/UI 11); the saved games (MsgLoadSavedGame, MsgSaveGame: player/tech's
EESaveLoad.cpp); the civilization request (VecCivUpgradesOfMsg/Delete, CivRequestUpgrades: EECBRequestUpgrades takes
C++ vectors and strings); PlAddEvent (EEPPlayerEventList's C++ host callback); WRemovePlayerFromGame (a harness hook);
MainFormGroup0 (the main game form's group in no record); the units lane's CxQueueAddTime, NewLocationGoal2D, GoalClone,
UnloadGoalTransport and VecUnitsNew/Delete (units 21). Then UReferenceCounter's destructor slot once UIEvent has a kind,
EEButtonObject's three virtuals, and gameops_direct.rs' arms into their callers (the EeGameCpp variants it answers).

Older: Round 24's "Left" (PORT_LEARNINGS "The game core lane, round 24"): the 57 host cases forks A, B and E parked in Empire
Earth.cpp's EEGameStateOp (C++ `new`s of NEMRecord, actions and events; std::vectors of C++ types; EEPhysics' message
deque; the storms' vector and `new EEEMStorm`; the units lane's goal, gate and placement C++; the saved-game functions)
go as their classes become Rust records or kinds. EEGameOps.cpp (375) is the lane's next whole unit. UReferenceCounter's
destructor slot is still a vtable: its 53 classes include UIEvent's family, whose ProcessEvent is real dispatch (LLE/UI):
with UIEvent still polymorphic, removing the base's vptr would put UIEvent's own vptr first and move every event record by
8. Do it after LLE/UI gives UIEvent a kind (or together with them): the kind word in the base's slot, deleters registered
by kind (as NEMessage's). FSRestorable/FSPersistent: what is left is EEMap and EEScenarioManager (scenario/RTS 4) and the
two bases themselves (FSPersistentList's prototypes, player/tech's EEPersistentCall).

Older: Round 23's "Left" (PORT_LEARNINGS "The game core lane, round 23"): EEServer.cpp (286 lines) and EEMessage.cpp (475) are
host cases on C++ objects: the lobby players' UWideString registers and the client's transfer name (EeUWideStringObj
calls), the UI posts (gUserInterface, gUIManager), the actions' and events' constructions, EEWonNetGameInfo,
FSFileSpec, gPhysics' members, EEMRecord's UWideString mString (with an EeUWideStringObj mirror EEMRecord becomes a
cbindgen record). The families left in the lane: EEUIManager (fold into UIManager with LLE/UI), the UIFormManager
subclasses (a kind byte and a delete by kind), EEEffectManager and EEEnvironmentManager (FSRestorable: the persistence
lane's dispatch), UReferenceCounter's destructor slot (every subclass at once). EETestFixture.cpp's dynamic_casts are on
UI controls, which have no C++ kind tag yet (LLE/UI).

Older: Round 22's "Left" (PORT_LEARNINGS "The game core lane, round 22"): EETestFixture.cpp (842 lines) is now the one TEST
ONLY host: the WON GUI walk (no Rust readers), the dynamic_casts with no Rust kind test, the units', goals' and
calamities' C++ methods and containers, the EEMRecord/EEAction constructions and the sim/editor residue. Empire
Earth.cpp (about 2,180 lines) and EEGameLog.cpp, EEGameOps.cpp are host cases on C++ objects (the surfaces, the
managers' new/delete, the db tables, UStrings, std containers, the sound objects and ambient sounds' vector). The
class families (common.md): EEMusicManager and EECheatCodes devirtualized; next the other destructor-only managers
(EEAmbientSoundManager, EEAmbientWorldAnalyzer, EECivilizationManager, EECivPowersManager, EEDoppelgangerManager,
EEPathManager, EECameraControl) with their record heads, then EEAction and EEMessage/EEMRecord. POSIX: the Linux
census compiles the C++; the link of ee_game_main is not verified here (alsa-sys); the owner checks it on macOS
(`xbuild.py game`, the app starts and reaches the menu).

Older: Round 21's "Left" (PORT_LEARNINGS "The game core lane, round 21"): Empire Earth.cpp (about 2,240 lines) is now host
cases on C++ objects (the rasterizer's surfaces, the managers' new/delete, the db tables the C++ reads, UStrings,
std containers), the class forwarders of EEWorld, EEGameState, EEGameOptions, EECameraControl, EEEnvironmentManager,
EEMusicManager and EEAmbientSoundManager, and the globals' storage: it goes class by class as those classes move.
Smaller: the thread shutdowns (mThread/mThreadDone in no record), the world's and player's unit list heads, the
player's mCivilization offset, the cases whose Rust target is absent in test builds (split by cfg(test) as world.rs
`direct` does), EESim.cpp's host (ee_simcpp_sim: C++ calls only). A Linux and macOS link of ee_game_main is not
verified here (no Linux link on this machine: alsa-sys; macOS is the owner's).

Older: Round 20's "Left" (PORT_LEARNINGS "The game core lane, round 20"): EEMiniMap's corners, transformations and tail as a
record (its C++ members sit after RTSMiniMap's and the mRust pointer: a record base, then a head); the calamity's tile
(U2DPoint<unsigned long>: no mirror type yet) and the GE classes' own Load/Save cases (C11CalRect/Target/ShakeLoad,
DeColorLoad/Save: a Rust GE file format); the lane's last field-only cases (census of the tip): EEGameStateOp's four
constructors (`ST->mX = new Y`), PrefSet*BitDepth16 (the test profile patches them), the scenario capture's civilization
points (EEPlayer's mCivilization: player/tech), EEPhysics' projectile start bridge (units); LobbyOptions/StOptions member
addresses; the POSIX census' remaining failures (GERasterizer.cpp's fog record size and WONGUI Button.cpp's ListItem
offset on LP64: the LLE/UI and WON GUI lanes'). A Linux link is still not possible here (alsa-sys).

Older: Round 19's "Left" (PORT_LEARNINGS "The game core lane, round 19"): the GE-typed members (EEWorld's directions and
transformation, EECalamity's rectangle and points, the weather colours, EEGameState's map centre, EEMiniMap's corners,
transformations and tail) and the record casts (WOptions, StTail, the C11 tails, CalLinks, CalFields, DeFields) with
batch 33's records headers, C++ math types in records and `record_head!` offsets (rust-headers5: not merged into this
round by the coordinator's decision); the Empire Earth folder's twelve original units one (build/c19/merge_units.py
`ee`, with tools/build.py's test-profile patches and harness hooks re-keyed); RTSTile's five plain members as a record
(the six tile layout entries: the units lane's readers); the cases left for want of a cross-crate record path
(GAME_OVER_SCENARIO and the random map's StartEpoch: EeAppOptionsFields is ee_game's, the callers ee_sim's;
TerrainAmbientChance; the capture's civilization points, an EEPlayer member); PrefSet*BitDepth16 (the test profile
patches those statements).

Older: Round 18's "Left" (PORT_LEARNINGS "The game core lane, round 18"): the GE-typed members (EEWorld's directions and
transformation, EECalamity's rectangle and points, EEEnvironmentManager's colours, EEGameState's map centre, EEMiniMap's
corners and transformations) wait for the records headers' math-type renames (game headers lane); the record casts
themselves (WOptions, StTail, the C11 tails, CalLinks, CalFields, DeFields) go when Rust reaches the records by layout
or a static offset check; EEMiniMap's tail; the WON, units and player/tech lanes' cases on the new records
(EELobbyGlueHost's load state, EEComplexUnit/EEUnit/EEGroup clearing and selection flags, EEPlayer's local selection);
EECalamity's EffectGeneration vector; EE_SCENARIO_CAP_WEATHER (ee_sim has no route to the weather record).

Older: Round 17's "Left" (PORT_LEARNINGS "The game core lane, round 17"): the scenario round's camera cases that read the
manager's key (the key record in Rust first); EECampaignProgress's wrappers and the campaign constructors (callers in
other lanes' files); EEFormation's vector-resizing Arrange and Place wrappers; EESMEffect.cpp's statements on C++
objects (goals, groups, calamities, sounds, UI); EEGameOps' method cases (units, classes, calamities: their bodies
first); shims whose callers are other lanes' (EEPointUnitOrTile*, EEGetFirstSelectedUnit, EEOrderAtCursor,
EEReportLoadFailure, the save-file functions of the UI and campaign); GetRandom (the AI Thread's hosts call it); the
include trim of Empire Earth.cpp, EESim.cpp and EETestFixture.cpp (POSIX `#if` branches); the generic Rust-callback
EEAction/UIEvent class for EESimEditorAction/EESimEditorDone (not reached).

Older: Round 16's "Left": EESimEditorAction/EESimEditorDone (no generic Rust-callback EEAction or UIEvent class); the mini
map cases ee_sim reaches (units and player hosts: a hook ee_game registers into ee_sim, units lane) and the scenario
editor's (behind goldened screens host traits); MiniMapSetViewer/Snapshot (RTSMiniMap's pixels have no Rust
accessor); EEPhysics' SendAutoSave (a SendToAllAndWait op on the physics host); the player's host prologues (the
player/tech lane's round 2 landed in batch 28); GetRandom, GetPlayerBySlot and the patrol group (they need C++
members).

Older: Round 15's "Left": EEGlobals.cpp's 21 reference aliases still sit past standard containers: gWorld keeps
EEStatisticsHistory::mRecords (a vector of C++ records with UWideStrings: EEWorld.cpp, EEGameLog.cpp, EEScreens.cpp,
EEPlayerStatistics.cpp) and mTeams (vector<EETeam>, each with a vector<unsigned long>: nine files), gGameState its
four vectors (mPlayers, mLoadedPlayers, mTeams, mRestorables); when those are Rust's, the aliases become
global_objects.rs refs over #[repr(C)] mirrors and EEGlobals.cpp goes. EESim.cpp's RequestSaveNew (a Rust EEMRecord
constructor); the fixture's ~25 duplicate UI cases (fork B mapped them to sim/sed/gamecpp ops, not applied);
EESimEditorAction/EESimEditorDone; EESimEditor's ChunksBuild over the Rust chunk Vec; the camera's
ClearUnitA/B, ResetPath, SetChanged cases (they need the camera's address from Rust); other lanes' gMiniMap->Redraw
and MoveUnit cases (player, scenario, units, area effects) can call the Rust by path the same way; EEPWorldHelper's
C++-filled vectors (PvLongs, PphStr, PsSpecs); EEMessage's C11Nm unit facts not in the record views; the server's
and client's fast-selection lock cases; the session frame's per-call registers. Round 14's other leftovers stand
(EECreateInstanceMutex, EEInitializeSounds, EEInitializeDisplay; the global constructions and the POSIX main; the
other EEARust.h constructors; gCollisionSphereMode; the cross-file switch merges; the civ builder cases).

Older: Round 14's "Left" (each needs the C++ object's data in Rust first): EEGlobals.cpp's 21 reference aliases into gWorld/gGameState (they sit past standard containers, so the offsets depend on the standard library: EEWorld and EEGameState themselves must move); EESim.cpp's POSIX fault handler (needs a libc dependency and a Linux build to check), RequestSaveNew (a Rust EEMRecord constructor), the fixture's EEAction subclass (FixtureAction, PostAction), LassoHook (a std::vector<long>), EESimEditor's action and event classes; EECreateInstanceMutex, EEInitializeSounds and EEInitializeDisplay (the legacy harness looks them up by name); the remaining global constructions and the POSIX main; the other EEARust.h constructors (chat, save, join: UWideString members); the session frame (EESessionFrame and its registers) and the other C++-owned cases in EEPWorldHelper, EEMessage and EEServer; EERandomMap's LoadProgress (ee_sim cannot call ee_game); gCollisionSphereMode to globals.rs; the dead gU4E6058 (EEClient.cpp); the cross-file switch merges (EECore10OpD, D2, D7); the civ builder cases (player/tech lane).
