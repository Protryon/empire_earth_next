//! The UI thread's game starts and its loop (`EEUserInterface`, `User Interface Thread/EEUserInterface.cpp`):
//! `TestScenario` and `SaveAndTestScenario` (the edited scenario restarted as a game: its continents, herds, towns,
//! AI centres and units, then the main game form), `LoadSavedGame` (a saved game's header checked, a local server
//! started and the load posted) and `Run` (the thread's loop: its messages collected under the queue's lock, then
//! handled, the interface updated, the free camera moved).
//!
//! The queue and loader retain their UI session. Replays check each host call and its order.

use crate::sim_world::ReleasedWorld;
use crate::ui_runtime::ui_thread::UiHost;
use ee_base::fs::FileHandle;

// ---- the host's ops (EE_SCREENS_UG_OP_*): a, b and c are the op's arguments

/// `PauseGraphics()` (a 1) or `ResumeGraphics()` (a 0).
pub const EE_SCREENS_UG_OP_GRAPHICS: u32 = 1;
/// The world's `mLock->WriteLock()` (a 1) or `WriteUnlock()` (a 0).
pub const EE_SCREENS_UG_OP_WORLD_LOCK: u32 = 2;
/// `gGameScreenActive = true`.
pub const EE_SCREENS_UG_OP_SCREEN_ACTIVE: u32 = 3;
/// `gContinentManager.Clear(map)`, `BuildRegions(map)`.
pub const EE_SCREENS_UG_OP_CONTINENTS: u32 = 4;
/// `gWorld.mNumPlayers`.
pub const EE_SCREENS_UG_OP_NUM_PLAYERS: u32 = 5;
/// Player a's call b (`EE_SCREENS_UG_PLAYER_*`).
pub const EE_SCREENS_UG_OP_PLAYER: u32 = 6;
/// `gPathManager.Reset()`.
pub const EE_SCREENS_UG_OP_PATH_RESET: u32 = 7;
/// `gSightUpdatesEnabled = true`.
pub const EE_SCREENS_UG_OP_SIGHT_ON: u32 = 8;
/// `gWorld.RestartUnits()`.
pub const EE_SCREENS_UG_OP_RESTART_UNITS: u32 = 9;
/// `EEUpdateLandContinents()`.
pub const EE_SCREENS_UG_OP_LAND_CONTINENTS: u32 = 10;
/// `ResizeGameScreen(gGameWindowWidth, gGameWindowHeight, a != 0, b != 0)`.
pub const EE_SCREENS_UG_OP_RESIZE_GAME: u32 = 11;
/// `gUIManager->SwapForm(gUIManager->mMainGameForm)`.
pub const EE_SCREENS_UG_OP_SWAP_MAIN: u32 = 12;
/// `gMiniMap->Redraw()`, `Refresh()`.
pub const EE_SCREENS_UG_OP_MINI_MAP: u32 = 13;
/// `EESetGameViewRectangle` of the game view (`kGameViewLeft`, `kGameViewTop`, `kGameViewRight`, `kGameViewBottom`).
pub const EE_SCREENS_UG_OP_GAME_VIEW: u32 = 14;
/// `gAmbientSoundManager.SetEnabled(the ambient sounds setting)`, `Restart()`.
pub const EE_SCREENS_UG_OP_AMBIENT: u32 = 15;
/// Send a control message to the session worker.
pub const EE_SCREENS_UG_OP_PHYSICS_POST: u32 = 16;
/// `gMusicManager->Start()`.
pub const EE_SCREENS_UG_OP_MUSIC: u32 = 17;
/// `gWorld.mMap->PrepareSave()`.
pub const EE_SCREENS_UG_OP_PREPARE_SAVE: u32 = 18;
/// `SaveGame("ScenDefault" + gScenarioExtension, TMGetTime(), true, "data\\Scenarios\\")`: its result.
pub const EE_SCREENS_UG_OP_SAVE_SCENARIO: u32 = 19;
/// `gUIManager->DisplayMessage(gLoadSaveErrorMessage, true, NULL, NULL, true)`.
pub const EE_SCREENS_UG_OP_SAVE_ERROR: u32 = 20;
/// The world's game options: load type 1, map type "ScenDefault" + `gScenarioExtension`.
pub const EE_SCREENS_UG_OP_SCENARIO_OPTIONS: u32 = 21;
/// `gWorld.SetNumPlayers(gWorld.mMaxPlayers)`.
pub const EE_SCREENS_UG_OP_MAX_PLAYERS: u32 = 22;
/// `gArtificialIntelligence->CollectComputerPlayers()`.
pub const EE_SCREENS_UG_OP_COLLECT_COMPUTERS: u32 = 23;
/// The saved game header's `LoadFromFile(*file a)` (the save version's) == `kErrorOK`.
pub const EE_SCREENS_UG_OP_LOAD_HEADER: u32 = 24;
/// Is the session timer still running?
pub const EE_SCREENS_UG_OP_TIMER_RUNNING: u32 = 25;
/// `PlatSleep(a)`.
pub const EE_SCREENS_UG_OP_SLEEP: u32 = 26;
/// The old communications deleted, a local `EEServer` made and its threads started.
pub const EE_SCREENS_UG_OP_NEW_SERVER: u32 = 27;
/// `gUIManager->mB13D = false`.
pub const EE_SCREENS_UG_OP_B13D_OFF: u32 = 28;
/// `gGameState.Clear()`.
pub const EE_SCREENS_UG_OP_STATE_CLEAR: u32 = 29;
/// `EEStopAllSounds()`.
pub const EE_SCREENS_UG_OP_STOP_SOUNDS: u32 = 30;
/// `gUIManager->SwapForm(gUIManager->GetFormByID(kFormSplash))`.
pub const EE_SCREENS_UG_OP_SWAP_SPLASH: u32 = 31;
/// The server's load setup: no new players, no load responses, load state 1, game state 2, one human, not
/// multiplayer.
pub const EE_SCREENS_UG_OP_SERVER_LOAD: u32 = 32;
/// `gGameOptions.mLock->WriteLock()` (a 1) or `WriteUnlock()` (a 0).
pub const EE_SCREENS_UG_OP_OPTIONS_LOCK: u32 = 33;
/// `gGameOptions.SetDefaults()`.
pub const EE_SCREENS_UG_OP_OPTIONS_DEFAULTS: u32 = 34;
/// File a's name has `gScenarioExtension` (`Find(extension, 0) < GetLength()`).
pub const EE_SCREENS_UG_OP_FILE_IS_SCENARIO: u32 = 35;
/// `gGameOptions`' load type b and map type file a's name.
pub const EE_SCREENS_UG_OP_LOAD_OPTIONS: u32 = 36;
/// Queue work on the session that received the load or restart request.
pub trait GameLoader: UiHost {
    fn post_load(&mut self, skip_media: bool, clear_world: bool);
    /// A saved game's file op (`EE_SCREENS_UG_OP_LOAD_HEADER`, `_FILE_IS_SCENARIO`, `_LOAD_OPTIONS` with the load
    /// type `b`, `_DELETE_FILE`) on `file`: its answer.
    fn file_op(&mut self, op: u32, file: FileHandle, b: i64, sim_world: &mut ee_sim::World) -> i64;
    /// The file of the oldest load request (message 0x408).
    fn take_saved_game(&mut self) -> Option<FileHandle>;
}
/// `IDS_SAVE_GAME_ISNT_VALID` shown by `gUIManager->DisplayMessage(text, true, NULL, NULL, true)`.
pub const EE_SCREENS_UG_OP_INVALID_SAVE: u32 = 38;
/// `delete` file a (an `FSFile*`; none for 0).
pub const EE_SCREENS_UG_OP_DELETE_FILE: u32 = 39;
/// `gISMouse->Resume()`, `gISKeyboard->Resume()`.
pub const EE_SCREENS_UG_OP_INPUT_RESUME: u32 = 40;
/// `TSThread::SetThreadName(PlatCurrentThreadId(), gUserInterfaceThreadName)`.
pub const EE_SCREENS_UG_OP_THREAD_NAME: u32 = 41;
/// The locales: `IDS_ENGLISH` for all, "English" numbers, the "C" character classes (decision D6).
pub const EE_SCREENS_UG_OP_LOCALE: u32 = 42;
/// `CreateRenderObject()`: its result.
pub const EE_SCREENS_UG_OP_CREATE_RENDER_OBJECT: u32 = 43;
/// Invalidate the first frame before resuming graphics.
pub const EE_SCREENS_UG_OP_GRAPHICS_START: u32 = 45;
/// The FPU: a 0 `UMSetFloatingPointPrecision(kFPPrecision53)`; a 1 the precision and rounding put back when they
/// changed.
pub const EE_SCREENS_UG_OP_FPU: u32 = 46;
/// `mIsQuitting`.
pub const EE_SCREENS_UG_OP_QUITTING: u32 = 47;
/// `mThread->LockMessageQueue()` (a 1) or `UnlockMessageQueue()` (a 0).
pub const EE_SCREENS_UG_OP_QUEUE_LOCK: u32 = 48;
/// Recorded queue operation used by the golden replay.
#[cfg(test)]
pub const EE_SCREENS_UG_OP_RECEIVE: u32 = 49;
/// Recorded dispatch operation used by the golden replay.
#[cfg(test)]
pub const EE_SCREENS_UG_OP_HANDLE: u32 = 50;
/// `mIsUpdating != 0`.
pub const EE_SCREENS_UG_OP_UPDATING: u32 = 51;
/// `UpdateInterface()`.
#[cfg(test)]
pub const EE_SCREENS_UG_OP_UPDATE_INTERFACE: u32 = 52;
/// `gFreeCamera`.
#[cfg(test)]
pub const EE_SCREENS_UG_OP_FREE_CAMERA: u32 = 53;
/// `TMGetTime()`.
pub const EE_SCREENS_UG_OP_TIME: u32 = 54;
/// `SIM_RUN`.
pub const EE_SCREENS_UG_OP_SIM_RUN: u32 = 56;

/// Player calls (EE_SCREENS_UG_OP_PLAYER's b): there is player a; its `RegisterHerds()`, `AssignHerds()`; its
/// `RegisterTowns()`, `AssignTowns()`; it has a computer player; that one's `RefreshResourceCenters()`; its
/// `RefreshTownGroups()`.
pub const EE_SCREENS_UG_PLAYER_EXISTS: i64 = 0;
pub const EE_SCREENS_UG_PLAYER_HERDS: i64 = 1;
pub const EE_SCREENS_UG_PLAYER_TOWNS: i64 = 2;
pub const EE_SCREENS_UG_PLAYER_COMPUTER: i64 = 3;
pub const EE_SCREENS_UG_PLAYER_CENTRES: i64 = 4;
pub const EE_SCREENS_UG_PLAYER_TOWN_GROUPS: i64 = 5;

/// The physics thread's start message (0x404) and its stop of the timer (0x402); the mouse pointer thread's surface
/// (0x405) and start (0x404) messages.
const PHYSICS_START: i64 = 0x404;
const PHYSICS_STOP: i64 = 0x402;

fn op(h: &mut impl UiHost, op: u32, a: i64, sim_world: &mut ee_sim::World) -> i64 {
    h.op(op, a, 0, 0, sim_world)
}

fn player(h: &mut impl UiHost, i: u32, call: i64, sim_world: &mut ee_sim::World) -> bool {
    h.op(EE_SCREENS_UG_OP_PLAYER, i as i64, call, 0, sim_world) != 0
}

/// The restart of the world shared by the two scenario tests: the herds, the towns, the paths, the AI centres
/// (or town groups), sight, the units, the land continents.
fn restart_world(h: &mut impl UiHost, sim_world: &mut ee_sim::World) {
    if player(h, 0, EE_SCREENS_UG_PLAYER_EXISTS, sim_world) {
        player(h, 0, EE_SCREENS_UG_PLAYER_HERDS, sim_world);
    }
    let mut i = 1u32;
    while i < op(h, EE_SCREENS_UG_OP_NUM_PLAYERS, 0, sim_world) as u32 {
        if player(h, i, EE_SCREENS_UG_PLAYER_EXISTS, sim_world) {
            player(h, i, EE_SCREENS_UG_PLAYER_TOWNS, sim_world);
        }
        i += 1;
    }
    op(h, EE_SCREENS_UG_OP_PATH_RESET, 0, sim_world);
    let mut j = 1u32;
    while j < op(h, EE_SCREENS_UG_OP_NUM_PLAYERS, 0, sim_world) as u32 {
        if player(h, j, EE_SCREENS_UG_PLAYER_EXISTS, sim_world) {
            if player(h, j, EE_SCREENS_UG_PLAYER_COMPUTER, sim_world) {
                player(h, j, EE_SCREENS_UG_PLAYER_CENTRES, sim_world);
            } else {
                player(h, j, EE_SCREENS_UG_PLAYER_TOWN_GROUPS, sim_world);
            }
        }
        j += 1;
    }
    op(h, EE_SCREENS_UG_OP_SIGHT_ON, 0, sim_world);
    op(h, EE_SCREENS_UG_OP_RESTART_UNITS, 0, sim_world);
    op(h, EE_SCREENS_UG_OP_LAND_CONTINENTS, 0, sim_world);
}

/// The game's sounds and threads after a scenario test's start: the ambient sounds, the graphics, the physics, the
/// music.
fn start_game(h: &mut impl UiHost, sim_world: &mut ee_sim::World) {
    op(h, EE_SCREENS_UG_OP_AMBIENT, 0, sim_world);
    op(h, EE_SCREENS_UG_OP_GRAPHICS, 0, sim_world);
    op(h, EE_SCREENS_UG_OP_PHYSICS_POST, PHYSICS_START, sim_world);
    op(h, EE_SCREENS_UG_OP_MUSIC, 0, sim_world);
}

/// `EEUserInterface::TestScenario` (0x276ab0): the edited scenario's world restarted, the main game form shown.
pub fn test_scenario(h: &mut impl UiHost, sim_world: &mut ee_sim::World) {
    op(h, EE_SCREENS_UG_OP_GRAPHICS, 1, sim_world);
    op(h, EE_SCREENS_UG_OP_WORLD_LOCK, 1, sim_world);
    op(h, EE_SCREENS_UG_OP_SCREEN_ACTIVE, 0, sim_world);
    op(h, EE_SCREENS_UG_OP_CONTINENTS, 0, sim_world);
    // the options' AI for the seats (the editor's player tab writes the game options)
    op(h, EE_SCREENS_UG_OP_APPLY_ENGINES, 0, sim_world);
    restart_world(h, sim_world);
    op(h, EE_SCREENS_UG_OP_WORLD_LOCK, 0, sim_world);
    h.op(EE_SCREENS_UG_OP_RESIZE_GAME, 1, 1, 0, sim_world);
    op(h, EE_SCREENS_UG_OP_SWAP_MAIN, 0, sim_world);
    op(h, EE_SCREENS_UG_OP_WORLD_LOCK, 1, sim_world);
    op(h, EE_SCREENS_UG_OP_MINI_MAP, 0, sim_world);
    op(h, EE_SCREENS_UG_OP_WORLD_LOCK, 0, sim_world);
    op(h, EE_SCREENS_UG_OP_GAME_VIEW, 0, sim_world);
    start_game(h, sim_world);
}

/// `EEUserInterface::SaveAndTestScenario` (0x276cbc): the edited scenario saved as ScenDefault (a failed save
/// reported) and started as a game like `TestScenario`.
pub fn save_and_test_scenario(h: &mut impl UiHost, sim_world: &mut ee_sim::World) {
    op(h, EE_SCREENS_UG_OP_GRAPHICS, 1, sim_world);
    op(h, EE_SCREENS_UG_OP_WORLD_LOCK, 1, sim_world);
    op(h, EE_SCREENS_UG_OP_SCREEN_ACTIVE, 0, sim_world);
    op(h, EE_SCREENS_UG_OP_PREPARE_SAVE, 0, sim_world);
    op(h, EE_SCREENS_UG_OP_CONTINENTS, 0, sim_world);
    // the seats' AI applied before the save, so the scenario's computer players name the choices
    op(h, EE_SCREENS_UG_OP_APPLY_ENGINES, 0, sim_world);
    if op(h, EE_SCREENS_UG_OP_SAVE_SCENARIO, 0, sim_world) as i32 != 0 {
        op(h, EE_SCREENS_UG_OP_SAVE_ERROR, 0, sim_world);
    }
    op(h, EE_SCREENS_UG_OP_SCENARIO_OPTIONS, 0, sim_world);
    op(h, EE_SCREENS_UG_OP_MAX_PLAYERS, 0, sim_world);
    op(h, EE_SCREENS_UG_OP_COLLECT_COMPUTERS, 0, sim_world);
    restart_world(h, sim_world);
    op(h, EE_SCREENS_UG_OP_WORLD_LOCK, 0, sim_world);
    h.op(EE_SCREENS_UG_OP_RESIZE_GAME, 0, 1, 0, sim_world);
    op(h, EE_SCREENS_UG_OP_WORLD_LOCK, 1, sim_world);
    op(h, EE_SCREENS_UG_OP_SWAP_MAIN, 0, sim_world);
    op(h, EE_SCREENS_UG_OP_GAME_VIEW, 0, sim_world);
    op(h, EE_SCREENS_UG_OP_MINI_MAP, 0, sim_world);
    op(h, EE_SCREENS_UG_OP_WORLD_LOCK, 0, sim_world);
    start_game(h, sim_world);
}

/// `EEUserInterface::LoadSavedGame` (0x27757c) of a file (an `FSFile*`, deleted at the end): with a valid header,
/// the physics' timer stopped, a local server made for the load, the splash form shown, the options' load type
/// (1 a scenario, 2 a saved game) and map, the load posted; else the invalid file's message.
pub fn load_saved_game(h: &mut (impl GameLoader + UiQueue), file: FileHandle, world: &mut ReleasedWorld<'_>) {
    // The header is read while the game still runs: an invalid file changes nothing.
    if world.command(|world| h.file_op(EE_SCREENS_UG_OP_LOAD_HEADER, file, 0, world)) != 0 {
        h.queue_op(QueueOp::Graphics, 1);
        stop_physics(h, world);
        h.queue_op(QueueOp::NewServer, 0);
        world.command(|world| start_saved_game(h, file, world));
    } else {
        world.command(|world| op(h, EE_SCREENS_UG_OP_INVALID_SAVE, 0, world));
    }
    if !file.is_null() {
        world.command(|world| h.file_op(EE_SCREENS_UG_OP_DELETE_FILE, file, 0, world));
    }
}

/// The checked file's load, with the physics stopped and the new server made.
fn start_saved_game(h: &mut impl GameLoader, file: FileHandle, sim_world: &mut ee_sim::World) {
    op(h, EE_SCREENS_UG_OP_B13D_OFF, 0, sim_world);
    op(h, EE_SCREENS_UG_OP_STATE_CLEAR, 0, sim_world);
    op(h, EE_SCREENS_UG_OP_STOP_SOUNDS, 0, sim_world);
    op(h, EE_SCREENS_UG_OP_SWAP_SPLASH, 0, sim_world);
    op(h, EE_SCREENS_UG_OP_SERVER_LOAD, 0, sim_world);
    crate::ui_host::game_calls::with_lobby_options(
        h,
        |h, sim_world| {
            op(h, EE_SCREENS_UG_OP_OPTIONS_LOCK, 1, sim_world);
        },
        |h, sim_world| {
            op(h, EE_SCREENS_UG_OP_OPTIONS_LOCK, 0, sim_world);
        },
        |h, sim_world| {
            op(h, EE_SCREENS_UG_OP_OPTIONS_DEFAULTS, 0, sim_world);
            let load_type = if h.file_op(EE_SCREENS_UG_OP_FILE_IS_SCENARIO, file, 0, sim_world) != 0 { 1 } else { 2 };
            h.file_op(EE_SCREENS_UG_OP_LOAD_OPTIONS, file, load_type, sim_world);
        },
        sim_world,
    );
    h.post_load(true, true);
    op(h, EE_SCREENS_UG_OP_GRAPHICS, 0, sim_world);
}

use ee_base::ts::Posted;

/// UI thread operations that run without borrowing a simulation world. Those that wait for another thread are here
/// because that thread may need the World to finish.
#[derive(Clone, Copy, Debug)]
pub enum QueueOp {
    Time = EE_SCREENS_UG_OP_TIME as isize,
    ThreadName = EE_SCREENS_UG_OP_THREAD_NAME as isize,
    Fpu = EE_SCREENS_UG_OP_FPU as isize,
    Quitting = EE_SCREENS_UG_OP_QUITTING as isize,
    QueueLock = EE_SCREENS_UG_OP_QUEUE_LOCK as isize,
    Sleep = EE_SCREENS_UG_OP_SLEEP as isize,
    Updating = EE_SCREENS_UG_OP_UPDATING as isize,
    SimRun = EE_SCREENS_UG_OP_SIM_RUN as isize,
    Graphics = EE_SCREENS_UG_OP_GRAPHICS as isize,
    PhysicsPost = EE_SCREENS_UG_OP_PHYSICS_POST as isize,
    TimerRunning = EE_SCREENS_UG_OP_TIMER_RUNNING as isize,
    OwedTicks = EE_SCREENS_UG_OP_OWED_TICKS as isize,
    NewServer = EE_SCREENS_UG_OP_NEW_SERVER as isize,
    NewClient = EE_SCREENS_UG_OP_NEW_CLIENT as isize,
    ServerLost = EE_SCREENS_UG_OP_SERVER_LOST as isize,
    UnloadMedia = EE_SCREENS_UG_OP_UNLOAD_MEDIA as isize,
    WaitPreload = EE_SCREENS_UG_OP_WAIT_PRELOAD as isize,
    LoadScenDefault = EE_SCREENS_UG_OP_LOAD_SCENDEFAULT as isize,
}

/// Receive a message and both parameters while the loop owns the queue lock.
pub trait UiQueue: UiHost {
    /// Queue and timer operations must run outside the world gate.
    fn queue_op(&mut self, op: QueueOp, a: i64) -> i64;
    fn update_interface(&mut self, world: &mut ReleasedWorld<'_>);
    fn free_camera(&mut self) -> bool;
    fn update_camera(&mut self, seconds: f32, sim_world: &mut ee_sim::World);
    fn receive(&mut self) -> Option<Posted>;
    /// The next message starts: the session's presentation clock moves to now.
    fn begin_message(&mut self) {}
    /// Queue lock released. Dispatch through the same owner that supplied the message.
    fn dispatch(&mut self, message: Posted, sim_world: &mut ee_sim::World);
}

/// One queued message, taken before the World: a message that stops the running game does so with the World released,
/// any other one is dispatched inside one World edit.
fn dispatch_queued(h: &mut (impl GameLoader + UiQueue), message: Posted, world: &mut ReleasedWorld<'_>) {
    h.begin_message();
    match message.message {
        0x408 => {
            if let Some(file) = h.take_saved_game() {
                load_saved_game(h, file, world);
            }
        }
        0x410 => close_scenario_editor(h, world),
        0x411 => enter_editor_request(h, message.first as i64 > 0, world),
        0x412 => cancel_game(h, world),
        0x428 => restart_game(h, world),
        _ => world.command(|world| h.dispatch(message, world)),
    }
}

/// `EEUserInterface::Run` (0x2779b8): the UI thread until it quits (its result 0). Each pass takes every queued
/// message under the queue's lock, handles them in order, updates the interface (when updating and not quitting)
/// and the free camera (by the real time since the last pass), then sleeps 1 ms (20 under the headless simulation).
pub fn run(h: &mut (impl GameLoader + UiQueue), owner: &crate::sim_world::WorldCell) -> i64 {
    // (the original's function static, set on its first call: the thread runs once)
    let mut last = h.queue_op(QueueOp::Time, 0) as u32;
    owner.command(|sim_world| op(h, EE_SCREENS_UG_OP_INPUT_RESUME, 0, sim_world));
    h.queue_op(QueueOp::ThreadName, 0);
    owner.command(|sim_world| op(h, EE_SCREENS_UG_OP_LOCALE, 0, sim_world));
    if owner.command(|sim_world| op(h, EE_SCREENS_UG_OP_CREATE_RENDER_OBJECT, 0, sim_world)) as i32 != 0 {
        return 0;
    }
    owner.command(|sim_world| op(h, EE_SCREENS_UG_OP_GRAPHICS_START, 0, sim_world));
    h.queue_op(QueueOp::Fpu, 0);
    let mut messages = Vec::new();
    while h.queue_op(QueueOp::Quitting, 0) == 0 {
        h.queue_op(QueueOp::QueueLock, 1);
        loop {
            let message = h.receive();
            h.queue_op(QueueOp::Fpu, 1);
            let Some(message) = message else { break };
            messages.push(message);
            h.queue_op(QueueOp::Sleep, 1);
        }
        h.queue_op(QueueOp::QueueLock, 0);
        for message in messages.drain(..) {
            // Hold local sends until the command has released both the world
            // borrow and the writer guarding it. The server can be waiting for
            // that writer while dispatching a communications tick.
            crate::gamecpp::net::before_local_delivery(|| {
                dispatch_queued(h, message, &mut ReleasedWorld::new(owner));
            });
        }
        h.queue_op(QueueOp::Fpu, 1);
        if h.queue_op(QueueOp::Updating, 0) != 0 && h.queue_op(QueueOp::Quitting, 0) == 0 {
            // Menu actions can also run while processing the interface update.
            crate::gamecpp::net::before_local_delivery(|| {
                h.update_interface(&mut ReleasedWorld::new(owner));
            });
        }
        if !h.free_camera() {
            last = h.queue_op(QueueOp::Time, 0) as u32;
        } else {
            let time = h.queue_op(QueueOp::Time, 0) as u32;
            let seconds = time.wrapping_sub(last) as f32 * 0.001;
            owner.command(|sim_world| h.update_camera(seconds, sim_world));
            last = time;
        }
        let pause = if h.queue_op(QueueOp::SimRun, 0) != 0 { 20 } else { 1 };
        h.queue_op(QueueOp::Sleep, pause);
    }
    0
}

// ---- leaving a map, the editor's entry and exit, the restart, the civilization builder (round 28)

/// `gGraphics->PostReleaseScene()`, `PostMessage50AAndWait()`.
pub const EE_SCREENS_UG_OP_RELEASE_SCENE: u32 = 57;
/// `commands::runtime::clear(a)` (the action queues: 0 the actions, 1 undo, 2 redo).
pub const EE_SCREENS_UG_OP_ACTIONS_CLEAR: u32 = 58;
/// `gDataPreLoading->WaitForMessageQueue()`.
pub const EE_SCREENS_UG_OP_WAIT_PRELOAD: u32 = 59;
/// `gWorld.Clear()`.
pub const EE_SCREENS_UG_OP_WORLD_CLEAR: u32 = 60;
/// A zero posts initialization. A one drains pending ticks and initializes immediately.
pub const EE_SCREENS_UG_OP_PHYSICS_INIT: u32 = 61;
/// `gGameScreenActive = false`.
pub const EE_SCREENS_UG_OP_SCREEN_INACTIVE: u32 = 62;
/// `ResizeGameScreen(EEMenuWidth(), EEMenuHeight(), a != 0, b != 0)`.
pub const EE_SCREENS_UG_OP_RESIZE_MENU: u32 = 63;
/// `gUIManager->GetCurrentForm() != gUIManager->GetMainGameForm()`.
pub const EE_SCREENS_UG_OP_NOT_MAIN: u32 = 64;
/// `gUIManager->Pop()`.
pub const EE_SCREENS_UG_OP_POP: u32 = 65;
/// `gUIManager->SwapForm(form a)` (a `UIForm*`).
pub const EE_SCREENS_UG_OP_SWAP: u32 = 66;
/// `gUIManager->GetFormByID(a)` (a `UIForm*`).
pub const EE_SCREENS_UG_OP_FORM: u32 = 67;
/// `gUIManager->Push(form a)`.
pub const EE_SCREENS_UG_OP_PUSH: u32 = 69;
/// The communications are a client's that lost its server after the loading.
pub const EE_SCREENS_UG_OP_SERVER_LOST: u32 = 70;
/// `EEUnloadGameMedia()`.
pub const EE_SCREENS_UG_OP_UNLOAD_MEDIA: u32 = 71;
/// With communications: they are deleted, a new `EEClient` made and its threads started.
pub const EE_SCREENS_UG_OP_NEW_CLIENT: u32 = 72;
/// `EEIsLobbyOpen()`.
pub const EE_SCREENS_UG_OP_LOBBY_OPEN: u32 = 73;
/// `EESetQuitFlag()`.
pub const EE_SCREENS_UG_OP_QUIT_FLAG: u32 = 74;
/// A new `EEABootClientFromCanceledGame(a, true)` posted (`PostAction`) and released.
pub const EE_SCREENS_UG_OP_BOOT_CLIENT: u32 = 75;
/// `gUIManager->CreateScenarioEditor()`.
pub const EE_SCREENS_UG_OP_CREATE_EDITOR: u32 = 76;
/// `EELoadSavedGameFile("ScenDefault" + gScenarioExtension, true, true, "data\\Scenarios\\", 0)`: its result.
pub const EE_SCREENS_UG_OP_LOAD_SCENDEFAULT: u32 = 77;
/// `gSoundManager->StopAllOneShotSounds()`.
pub const EE_SCREENS_UG_OP_STOP_ONE_SHOTS: u32 = 78;
/// `gUIManager->SwapForm(gUIManager->mScenarioEditorForm)`.
pub const EE_SCREENS_UG_OP_SWAP_EDITOR: u32 = 79;
/// `IDS_THERE_WAS_ERROR_TRYING_TO_LOAD` shown by `gUIManager->DisplayMessage(text, true, NULL, NULL, true)`.
pub const EE_SCREENS_UG_OP_LOAD_ERROR: u32 = 80;
/// The editor's pauses: the server's `PauseGame()`, the music's `Pause()`, the ambient sounds' `StopSounds()` and
/// `Pause()`, the chat log's `EEUIECLEFormManager::Clear()`.
pub const EE_SCREENS_UG_OP_EDITOR_PAUSES: u32 = 81;
/// `gGraphics->mIsPaused`.
pub const EE_SCREENS_UG_OP_GRAPHICS_PAUSED: u32 = 82;
/// The civilization builder form's music: a 0 kept (`GetMusicFileName()`), a 1 none (`SetMusicFileName("")`), a 2
/// the kept one put back.
pub const EE_SCREENS_UG_OP_CB_MUSIC: u32 = 83;
/// `gUIManager->LockUIForCopyData()` (a 1) or `UnlockUIForCopyData()` (a 0).
pub const EE_SCREENS_UG_OP_COPY_LOCK: u32 = 84;
/// `gWorld.mGameOptions.CanBuyCivilization()`.
pub const EE_SCREENS_UG_OP_CAN_BUY_CIV: u32 = 85;
/// `gWorld.mGameOptions.mAllowCustomCivs`.
pub const EE_SCREENS_UG_OP_CUSTOM_CIVS: u32 = 86;
/// The current player's (`gWorld.mPlayers[gWorld.mCurrentPlayer]`) `mCivilizationChosen`.
pub const EE_SCREENS_UG_OP_CIV_CHOSEN: u32 = 87;
/// The predefined civilization's choice: `EESetCivBuilderButtonBlinking(false)`, the player's civilization chosen
/// and locked, the predefined civilization form's open (`EE_SCREENS_PDCS_OPEN`) and close events, the form pushed.
pub const EE_SCREENS_UG_OP_CIV_CHOOSE: u32 = 88;
/// Start the builder on the same UI that received the request.
pub trait CivilizationBuilder: UiHost {
    fn edit_civilization(&mut self, sim_world: &mut ee_sim::World);
    fn create_civilization(&mut self, civ: usize, reload: bool, sim_world: &mut ee_sim::World);
}
/// The computer players' AI from the world's game options' engine choices (a scenario's or the editor's seats).
pub const EE_SCREENS_UG_OP_APPLY_ENGINES: u32 = 91;
/// The screens' `Push` / `SwapForm` of form a by its id (the loading screen: a model-backed screen, no form).
pub const EE_SCREENS_UG_OP_PUSH_ID: u32 = 92;
pub const EE_SCREENS_UG_OP_SWAP_ID: u32 = 93;
/// The ticks the physics still owes run on the calling thread.
pub const EE_SCREENS_UG_OP_OWED_TICKS: u32 = 94;

/// The forms (`kFormSplash`, `kFormPostGameSummary`).
pub const EE_SCREENS_UG_FORM_SPLASH: i64 = 23;
pub const EE_SCREENS_UG_FORM_POST_GAME_SUMMARY: i64 = 25;

/// Both Return to Editor commands already posted [`PHYSICS_STOP`]. The timer may still be finishing a tick, and the
/// ticks still owed belong to the test game: each takes the world for itself before the editor's load replaces it.
pub(crate) fn enter_editor_request(h: &mut impl UiQueue, load: bool, world: &mut ReleasedWorld<'_>) {
    if load {
        wait_for_physics_stop(h, world);
        h.queue_op(QueueOp::OwedTicks, 0);
    }
    enter_scenario_editor(h, load, world);
}

/// The physics' timer stopped (message 0x402) and waited for. Its last tick takes the World, so this thread must have
/// released it.
fn stop_physics(h: &mut impl UiQueue, world: &mut ReleasedWorld<'_>) {
    h.queue_op(QueueOp::PhysicsPost, PHYSICS_STOP);
    wait_for_physics_stop(h, world);
}

fn wait_for_physics_stop(h: &mut impl UiQueue, _: &mut ReleasedWorld<'_>) {
    while h.queue_op(QueueOp::TimerRunning, 0) != 0 {
        h.queue_op(QueueOp::Sleep, 1);
    }
}

/// `EEUserInterface::LeaveMap` (0x277023) back to a form (a `UIForm*`, 0 for none): the scene released, the action
/// queues, the world and the game state cleared under the world's lock, the physics reset, the menu's size when
/// asked; then back to the main game form and the form swapped in (the post-game summary of a one-record game only
/// popped), or one form popped.
pub fn leave_map(h: &mut impl UiQueue, form: i64, resize: bool, world: &mut ReleasedWorld<'_>) {
    leave_map_to(h, (form != 0).then_some(Back::Form(form)), resize, world);
}

/// Where [`leave_map_to`] goes back to: a form or a model-backed loading or post-game screen by id.
enum Back {
    Form(i64),
    PostGame,
    Splash,
}

/// [`leave_map`] back to `back` (`None`: one form popped).
fn leave_map_to(h: &mut impl UiQueue, back: Option<Back>, resize: bool, world: &mut ReleasedWorld<'_>) {
    world.command(|world| release_map(h, world));
    // The loader's queued media take the World, so it is waited for between the two edits.
    h.queue_op(QueueOp::WaitPreload, 0);
    world.command(|world| clear_map(h, back, resize, world));
}

fn release_map(h: &mut impl UiHost, sim_world: &mut ee_sim::World) {
    op(h, EE_SCREENS_UG_OP_RELEASE_SCENE, 0, sim_world);
    for queue in 0..3 {
        op(h, EE_SCREENS_UG_OP_ACTIONS_CLEAR, queue, sim_world);
    }
}

fn clear_map(h: &mut impl UiHost, back: Option<Back>, resize: bool, sim_world: &mut ee_sim::World) {
    op(h, EE_SCREENS_UG_OP_WORLD_LOCK, 1, sim_world);
    op(h, EE_SCREENS_UG_OP_WORLD_CLEAR, 0, sim_world);
    op(h, EE_SCREENS_UG_OP_STATE_CLEAR, 0, sim_world);
    op(h, EE_SCREENS_UG_OP_PHYSICS_INIT, 0, sim_world);
    op(h, EE_SCREENS_UG_OP_SCREEN_INACTIVE, 0, sim_world);
    op(h, EE_SCREENS_UG_OP_WORLD_LOCK, 0, sim_world);
    if resize {
        h.op(EE_SCREENS_UG_OP_RESIZE_MENU, 1, 0, 0, sim_world);
    }
    if let Some(back) = back {
        while op(h, EE_SCREENS_UG_OP_NOT_MAIN, 0, sim_world) != 0 {
            op(h, EE_SCREENS_UG_OP_POP, 0, sim_world);
        }
        match back {
            Back::PostGame => {
                if h.only_gaia_recorded(sim_world) {
                    op(h, EE_SCREENS_UG_OP_POP, 0, sim_world);
                } else {
                    op(h, EE_SCREENS_UG_OP_SWAP_ID, EE_SCREENS_UG_FORM_POST_GAME_SUMMARY, sim_world);
                }
            }
            Back::Splash => {
                op(h, EE_SCREENS_UG_OP_SWAP_ID, EE_SCREENS_UG_FORM_SPLASH, sim_world);
            }
            Back::Form(form) => {
                if form == op(h, EE_SCREENS_UG_OP_FORM, EE_SCREENS_UG_FORM_POST_GAME_SUMMARY, sim_world)
                    && h.only_gaia_recorded(sim_world)
                {
                    op(h, EE_SCREENS_UG_OP_POP, 0, sim_world);
                } else {
                    op(h, EE_SCREENS_UG_OP_SWAP, form, sim_world);
                }
            }
        }
    } else {
        op(h, EE_SCREENS_UG_OP_POP, 0, sim_world);
    }
    op(h, EE_SCREENS_UG_OP_B13D_OFF, 0, sim_world);
}

/// `EEUserInterface::CancelGame` (0x277170): the physics stopped, the game's media unloaded, a fresh client; a
/// client whose server was lost leaves to no form (quitting an open lobby) and is booted, others leave to the
/// post-game summary.
pub fn cancel_game(h: &mut impl UiQueue, world: &mut ReleasedWorld<'_>) {
    let lost = h.queue_op(QueueOp::ServerLost, 0) != 0;
    h.queue_op(QueueOp::Graphics, 1);
    stop_physics(h, world);
    h.queue_op(QueueOp::UnloadMedia, 0);
    h.queue_op(QueueOp::NewClient, 0);
    let lobby = lost && world.command(|world| quit_open_lobby(h, world));
    leave_map_to(h, (!lost).then_some(Back::PostGame), true, world);
    world.command(|world| {
        if lost {
            op(h, EE_SCREENS_UG_OP_BOOT_CLIENT, if lobby { 0 } else { EE_SCREENS_UG_IDS_HOST_GONE }, world);
        }
        op(h, EE_SCREENS_UG_OP_GRAPHICS, 0, world);
    });
}

/// Whether a lobby is open; the program quits then.
fn quit_open_lobby(h: &mut impl UiHost, world: &mut ee_sim::World) -> bool {
    let lobby = op(h, EE_SCREENS_UG_OP_LOBBY_OPEN, 0, world) != 0;
    if lobby {
        op(h, EE_SCREENS_UG_OP_QUIT_FLAG, 0, world);
    }
    lobby
}

/// `IDS_HOST_OF_THIS_GAME_HAS_GONE`.
pub const EE_SCREENS_UG_IDS_HOST_GONE: i64 = 10011;

/// `EEUserInterface::CloseScenarioEditor` (0x277290): the media unloaded, the physics stopped, a fresh client, the
/// map left.
pub fn close_scenario_editor(h: &mut impl UiQueue, world: &mut ReleasedWorld<'_>) {
    h.queue_op(QueueOp::Graphics, 1);
    h.queue_op(QueueOp::UnloadMedia, 0);
    stop_physics(h, world);
    h.queue_op(QueueOp::NewClient, 0);
    leave_map_to(h, None, true, world);
    world.command(|world| op(h, EE_SCREENS_UG_OP_GRAPHICS, 0, world));
}

/// `EEUserInterface::EnterScenarioEditor` (0x277315): the editor form made and swapped in at the menu's size
/// (ScenDefault reloaded when asked, a failed load reported; else the one-shot sounds stopped), the mini map
/// redrawn, the game, music and ambient sounds paused, the graphics resumed when paused. The reload waits for the media
/// loader, which takes the World for each media still queued, so it stands between two edits.
fn enter_scenario_editor(h: &mut impl UiQueue, load: bool, world: &mut ReleasedWorld<'_>) {
    h.queue_op(QueueOp::Graphics, 1);
    world.command(|world| open_editor(h, load, world));
    let result = if load { h.queue_op(QueueOp::LoadScenDefault, 0) as i32 } else { 0 };
    world.command(|world| show_editor(h, result, world));
}

fn open_editor(h: &mut impl UiHost, load: bool, sim_world: &mut ee_sim::World) {
    op(h, EE_SCREENS_UG_OP_CREATE_EDITOR, 0, sim_world);
    h.op(EE_SCREENS_UG_OP_RESIZE_MENU, 0, 1, 0, sim_world);
    op(h, EE_SCREENS_UG_OP_SCREEN_INACTIVE, 0, sim_world);
    if load {
        op(h, EE_SCREENS_UG_OP_PHYSICS_INIT, 1, sim_world);
    } else {
        op(h, EE_SCREENS_UG_OP_STOP_ONE_SHOTS, 0, sim_world);
    }
}

fn show_editor(h: &mut impl UiHost, result: i32, sim_world: &mut ee_sim::World) {
    if op(h, EE_SCREENS_UG_OP_NOT_MAIN, 0, sim_world) != 0 {
        op(h, EE_SCREENS_UG_OP_POP, 0, sim_world);
    }
    op(h, EE_SCREENS_UG_OP_SWAP_EDITOR, 0, sim_world);
    if result != 0 {
        op(h, EE_SCREENS_UG_OP_LOAD_ERROR, 0, sim_world);
    }
    op(h, EE_SCREENS_UG_OP_MINI_MAP, 0, sim_world);
    op(h, EE_SCREENS_UG_OP_EDITOR_PAUSES, 0, sim_world);
    if op(h, EE_SCREENS_UG_OP_GRAPHICS_PAUSED, 0, sim_world) != 0 {
        op(h, EE_SCREENS_UG_OP_GRAPHICS, 0, sim_world);
    }
}

/// `EEUserInterface::StartLoadingFromEditor` (0x2777cd): the menu's size, the splash form pushed, the game screen
/// off, the edited scenario's load posted.
pub fn start_loading_from_editor(h: &mut impl GameLoader, sim_world: &mut ee_sim::World) {
    op(h, EE_SCREENS_UG_OP_GRAPHICS, 1, sim_world);
    h.op(EE_SCREENS_UG_OP_RESIZE_MENU, 1, 1, 0, sim_world);
    op(h, EE_SCREENS_UG_OP_PUSH_ID, EE_SCREENS_UG_FORM_SPLASH, sim_world);
    op(h, EE_SCREENS_UG_OP_WORLD_LOCK, 1, sim_world);
    op(h, EE_SCREENS_UG_OP_SCREEN_INACTIVE, 0, sim_world);
    op(h, EE_SCREENS_UG_OP_WORLD_LOCK, 0, sim_world);
    h.post_load(false, false);
    op(h, EE_SCREENS_UG_OP_GRAPHICS, 0, sim_world);
}

/// `EEUserInterface::RestartGame` (0x279013): the physics stopped, a fresh local server, the map left to the splash
/// form, the server set up for the load, the game reloaded.
pub fn restart_game(h: &mut (impl GameLoader + UiQueue), world: &mut ReleasedWorld<'_>) {
    h.queue_op(QueueOp::Graphics, 1);
    stop_physics(h, world);
    h.queue_op(QueueOp::NewServer, 0);
    leave_map_to(h, Some(Back::Splash), false, world);
    world.command(|world| {
        op(h, EE_SCREENS_UG_OP_SCREEN_ACTIVE, 0, world);
        op(h, EE_SCREENS_UG_OP_SERVER_LOAD, 0, world);
        h.post_load(true, false);
        op(h, EE_SCREENS_UG_OP_GRAPHICS, 0, world);
    });
}

/// `EEUserInterface::ShowCivilizationBuilder` (0x277c1f) of a civilization (an `EECivilization*`) or the player's
/// own: under the copy and world locks, the builder's music off for either flag; the player's (`edit`) is the
/// predefined civilization's choice when one can be bought, custom ones are not allowed and none was chosen, else
/// the edit of the player's; otherwise the builder for `civ`. The music put back.
pub fn show_civilization_builder(
    h: &mut impl CivilizationBuilder,
    civ: i64,
    flag: bool,
    edit: bool,
    sim_world: &mut ee_sim::World,
) {
    op(h, EE_SCREENS_UG_OP_CB_MUSIC, 0, sim_world);
    op(h, EE_SCREENS_UG_OP_GRAPHICS, 1, sim_world);
    op(h, EE_SCREENS_UG_OP_COPY_LOCK, 1, sim_world);
    op(h, EE_SCREENS_UG_OP_WORLD_LOCK, 1, sim_world);
    if flag || edit {
        op(h, EE_SCREENS_UG_OP_CB_MUSIC, 1, sim_world);
    }
    if edit {
        if op(h, EE_SCREENS_UG_OP_CAN_BUY_CIV, 0, sim_world) != 0
            && op(h, EE_SCREENS_UG_OP_CUSTOM_CIVS, 0, sim_world) == 0
            && op(h, EE_SCREENS_UG_OP_CIV_CHOSEN, 0, sim_world) == 0
        {
            op(h, EE_SCREENS_UG_OP_CIV_CHOOSE, 0, sim_world);
        } else {
            h.edit_civilization(sim_world);
        }
    } else {
        h.create_civilization(civ as usize, flag, sim_world);
    }
    op(h, EE_SCREENS_UG_OP_CB_MUSIC, 2, sim_world);
    op(h, EE_SCREENS_UG_OP_WORLD_LOCK, 0, sim_world);
    op(h, EE_SCREENS_UG_OP_COPY_LOCK, 0, sim_world);
    op(h, EE_SCREENS_UG_OP_GRAPHICS, 0, sim_world);
}

/// What `ShowLagStatus` does on the current form.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum LagStatus {
    /// Nothing (another form, or the main game form while not lagging).
    Nothing,
    /// The main game form: the "waiting for players" string as a chat log entry.
    WaitingMessage,
    /// The lobby: its lag button (control 0x111) hidden.
    HideButton,
    /// The lobby: its lag button shown and blinking.
    BlinkButton,
}

/// `EEUserInterface::ShowLagStatus`'s decision (under the UI copy lock): in the game a waiting message when lagging;
/// in the lobby the lag button hidden for player 0, else shown and blinking.
pub fn lag_status(on_main_game: bool, on_lobby: bool, player: u32, lagging: bool) -> LagStatus {
    if on_main_game {
        if lagging {
            LagStatus::WaitingMessage
        } else {
            LagStatus::Nothing
        }
    } else if on_lobby {
        if player == 0 {
            LagStatus::HideButton
        } else {
            LagStatus::BlinkButton
        }
    } else {
        LagStatus::Nothing
    }
}

/// Form 26 now hosts single-player setup only. The historical lobby button
/// (index 0x111) has no counterpart in LAN or Internet staging, which use
/// separate forms. Never apply the old button index to the current game form.
pub(crate) fn publish_lag_status(
    host: &mut impl crate::hud::main_game::MainGameHost,
    status: LagStatus,
    sim_world: &mut ee_sim::World,
) {
    const IDS_WAITING_FOR_PLAYERS: u32 = 30606;
    if status == LagStatus::WaitingMessage {
        let text = host.string(IDS_WAITING_FOR_PLAYERS, sim_world);
        host.chat_log(&text);
    }
}

#[cfg(test)]
mod tests;
