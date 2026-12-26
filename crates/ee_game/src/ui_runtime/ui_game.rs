//! The UI thread's game starts and its loop (`EEUserInterface`, `User Interface Thread/EEUserInterface.cpp`):
//! `TestScenario` and `SaveAndTestScenario` (the edited scenario restarted as a game: its continents, herds, towns,
//! AI centres and units, then the main game form), `LoadSavedGame` (a saved game's header checked, a local server
//! started and the load posted), the ways out of a map, the editor's entry and exit, and `Run` (the thread's loop: its
//! messages collected under the queue's lock, then handled, the interface updated, the free camera moved).
//!
//! The live hosts are in `ui_game_calls.rs` and `ui_game_ffi.rs`. The replays check each host call and its order.

use crate::civilization::CivSource;
use crate::sim_world::ReleasedWorld;
use crate::ui_host::data_file::DataFile;
use crate::ui_runtime::ui_objects::UiSignal;
use ee_base::string_ids;
use ee_sim::ids::PlayerId;
use ee_sim::World;

/// What a loaded file is, as the game options' load type.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum LoadType {
    Scenario = 1,
    SavedGame = 2,
}

/// What the game starts and the ways out of a map ask of the game. The calls that wait for another thread take no
/// World and are made with the World released, because that thread may need it to finish.
pub(crate) trait StartHost: CivilizationRules {
    /// Leaving a match with only Gaia recorded skips the post-game summary.
    fn only_gaia_recorded(&mut self, world: &mut World) -> bool {
        world.stats_history.records.len() == 1
    }

    // ---- the graphics thread, the locks

    /// Pause the graphics thread and wait until it stands.
    fn pause_graphics(&mut self);
    fn resume_graphics(&mut self);
    fn graphics_paused(&mut self) -> bool;

    // ---- the screens

    /// `gGameScreenActive`.
    fn set_screen_active(&mut self, active: bool, world: &mut World);
    /// The game screen at the game window's size, even when it has it already if `force`.
    fn resize_to_game(&mut self, force: bool, full_screen: bool, world: &mut World);
    /// The game screen at the menus' size.
    fn resize_to_menu(&mut self, force: bool, full_screen: bool, world: &mut World);
    fn swap_in_main_form(&mut self, world: &mut World);
    fn swap_in_editor(&mut self, world: &mut World);
    fn swap_in_loading_screen(&mut self, world: &mut World);
    /// The loading screen in the main game form's place, with the screens over it.
    fn replace_game_with_loading_screen(&mut self, world: &mut World);
    fn push_loading_screen(&mut self, world: &mut World);
    /// The post-game summary in the main game form's place.
    fn swap_in_summary(&mut self, world: &mut World);
    fn pop_form(&mut self, world: &mut World);
    /// Another form than the main game form is the current one.
    fn over_main_form(&mut self) -> bool;
    fn create_editor(&mut self, world: &mut World);
    /// `gUIManager->mB13D = false`.
    fn clear_b13d(&mut self);
    fn redraw_mini_map(&mut self, world: &mut World);
    /// The game view's rectangle.
    fn set_game_view(&mut self);

    // ---- the world

    /// The continents cleared, their regions built.
    fn rebuild_continents(&mut self, world: &mut World);
    fn update_land_continents(&mut self, world: &mut World);
    /// The computer players' AI from the world's game options' engine choices (a scenario's or the editor's seats).
    fn apply_engines(&mut self, world: &mut World);
    fn player_count(&mut self, world: &mut World) -> u32;
    fn player_exists(&mut self, player: PlayerId, world: &mut World) -> bool;
    fn is_computer(&mut self, player: PlayerId, world: &mut World) -> bool;
    /// The player's herds registered, then assigned.
    fn assign_herds(&mut self, player: PlayerId, world: &mut World);
    /// The player's towns registered, then assigned.
    fn assign_towns(&mut self, player: PlayerId, world: &mut World);
    /// The computer player's resource centres.
    fn refresh_centres(&mut self, player: PlayerId, world: &mut World);
    fn refresh_town_groups(&mut self, player: PlayerId, world: &mut World);
    fn reset_paths(&mut self, world: &mut World);
    fn enable_sight(&mut self, world: &mut World);
    fn restart_units(&mut self, world: &mut World);
    /// The number of players set to the most the world holds.
    fn open_every_seat(&mut self, world: &mut World);
    fn collect_computer_players(&mut self, world: &mut World);
    fn clear_world(&mut self, world: &mut World);
    fn clear_game_state(&mut self, world: &mut World);

    // ---- the threads

    fn start_physics(&mut self);
    /// Ask the physics to stop its timer.
    fn stop_physics(&mut self);
    fn physics_running(&mut self) -> bool;
    /// The ticks the physics still owes run on this thread.
    fn run_owed_ticks(&mut self, world: &mut ReleasedWorld<'_>);
    /// Start the physics over. Never posted to their thread: a load that got the World first would lose its clock.
    fn init_physics(&mut self, world: &mut World);
    fn sleep(&mut self, milliseconds: u32);
    /// The game's load asked of the session that received the request.
    fn post_load(&mut self, skip_media: bool, clear_world: bool);
    fn wait_for_preload(&mut self, world: &mut ReleasedWorld<'_>);
    /// The graphics thread's scene released, waited for.
    fn release_scene(&mut self, world: &mut World);
    /// The queued actions released without running.
    fn clear_actions(&mut self, world: &mut World);

    // ---- the sounds and the media

    /// The ambient sounds as set, from their start.
    fn restart_ambient_sounds(&mut self);
    fn start_music(&mut self);
    fn stop_sounds(&mut self);
    fn stop_one_shot_sounds(&mut self);
    fn unload_media(&mut self);

    // ---- the files

    fn prepare_map_save(&mut self, world: &mut World);
    /// The edited scenario saved as ScenDefault, or what the player is told.
    fn save_default_scenario(&mut self, world: &mut World) -> Result<(), Vec<u8>>;
    fn show_save_error(&mut self, why: &[u8]);
    /// The world's game options name ScenDefault, a scenario.
    fn select_default_scenario(&mut self, world: &mut World);
    /// ScenDefault loaded in place of the running game: whether it was.
    fn load_default_scenario(&mut self, world: &mut ReleasedWorld<'_>) -> bool;
    fn show_load_error(&mut self);
    /// The saved game's header read: whether this version can load it.
    fn header_loads(&mut self, file: &mut DataFile, world: &mut World) -> bool;
    /// The file's name has the scenarios' extension.
    fn file_is_scenario(&mut self, file: &DataFile) -> bool;
    fn show_invalid_save(&mut self);
    fn set_default_options(&mut self, world: &mut World);
    /// The lobby options' load type, and their map type from the file.
    fn set_load_options(&mut self, file: &DataFile, load_type: LoadType, world: &mut World);

    // ---- the network

    /// The communications replaced by a local server's, its threads started.
    fn new_server(&mut self);
    /// The server set up for a load: no new players, no load responses, one human, no multiplayer game.
    fn prepare_server_load(&mut self);
    /// The communications, if any, replaced by a new client's, its threads started.
    fn new_client(&mut self);
    /// A client's server was lost after the loading.
    fn server_lost(&mut self) -> bool;
    fn lobby_open(&mut self) -> bool;
    fn set_quit_flag(&mut self);
    /// The client booted from the canceled game with the message, a string's id.
    fn boot_client(&mut self, message: Option<u32>, world: &mut World);
    /// The server's game, the music and the ambient sounds paused, the chat log emptied.
    fn pause_for_editor(&mut self);

    // ---- the civilization builder

    /// The builder form's music file.
    fn builder_music(&mut self) -> Vec<u8>;
    fn set_builder_music(&mut self, file: &[u8]);
    /// The predefined civilization's choice: the button no more blinking, the player's civilization chosen and
    /// locked, the choice's screen pushed.
    fn choose_civilization(&mut self, world: &mut World);
    fn edit_civilization(&mut self, world: &mut World);
    /// The builder for `civ`, a form or a civilization by its number.
    fn create_civilization(&mut self, civ: CivSource, world: &mut World);
}

/// Player 0, who owns what belongs to nobody.
const GAIA: PlayerId = PlayerId::new(0).unwrap();

/// `run` for every player of the world after player 0.
fn each_player<H: StartHost>(h: &mut H, world: &mut World, run: impl Fn(&mut H, PlayerId, &mut World)) {
    let mut slot = 1;
    while slot < h.player_count(world) as usize {
        let Some(player) = PlayerId::from_index(slot) else { break };
        if h.player_exists(player, world) {
            run(h, player, world);
        }
        slot += 1;
    }
}

/// The restart of the world shared by the two scenario tests: the herds, the towns, the paths, the AI centres
/// (or town groups), sight, the units, the land continents.
fn restart_world(h: &mut impl StartHost, world: &mut World) {
    if h.player_exists(GAIA, world) {
        h.assign_herds(GAIA, world);
    }
    each_player(h, world, |h, player, world| h.assign_towns(player, world));
    h.reset_paths(world);
    each_player(h, world, |h, player, world| {
        if h.is_computer(player, world) {
            h.refresh_centres(player, world);
        } else {
            h.refresh_town_groups(player, world);
        }
    });
    h.enable_sight(world);
    h.restart_units(world);
    h.update_land_continents(world);
}

/// The game's sounds and threads after a scenario test's start: the ambient sounds, the graphics, the physics, the
/// music.
fn start_game(h: &mut impl StartHost) {
    h.restart_ambient_sounds();
    h.resume_graphics();
    h.start_physics();
    h.start_music();
}

/// `EEUserInterface::TestScenario` (0x276ab0): the edited scenario's world restarted, the main game form shown.
pub(crate) fn test_scenario(h: &mut impl StartHost, world: &mut World) {
    h.pause_graphics();
    h.set_screen_active(true, world);
    h.rebuild_continents(world);
    // the options' AI for the seats (the editor's player tab writes the game options)
    h.apply_engines(world);
    restart_world(h, world);
    h.resize_to_game(true, true, world);
    h.swap_in_main_form(world);
    h.redraw_mini_map(world);
    h.set_game_view();
    start_game(h);
}

/// `EEUserInterface::SaveAndTestScenario` (0x276cbc): the edited scenario saved as ScenDefault (a failed save
/// reported) and started as a game like `TestScenario`.
pub(crate) fn save_and_test_scenario(h: &mut impl StartHost, world: &mut World) {
    h.pause_graphics();
    h.set_screen_active(true, world);
    h.prepare_map_save(world);
    h.rebuild_continents(world);
    // the seats' AI applied before the save, so the scenario's computer players name the choices
    h.apply_engines(world);
    if let Err(why) = h.save_default_scenario(world) {
        h.show_save_error(&why);
    }
    h.select_default_scenario(world);
    h.open_every_seat(world);
    h.collect_computer_players(world);
    restart_world(h, world);
    h.resize_to_game(false, true, world);
    h.swap_in_main_form(world);
    h.set_game_view();
    h.redraw_mini_map(world);
    start_game(h);
}

/// `EEUserInterface::LoadSavedGame` (0x27757c) of a file: with a valid header,
/// the physics' timer stopped, a local server made for the load, the splash form shown, the options' load type and
/// map, the load posted; else the invalid file's message.
pub(crate) fn load_saved_game(h: &mut impl StartHost, mut file: DataFile, world: &mut ReleasedWorld<'_>) {
    // The header is read while the game still runs: an invalid file changes nothing.
    if world.command(|world| h.header_loads(&mut file, world)) {
        h.pause_graphics();
        stop_physics(h, world);
        h.new_server();
        world.command(|world| start_saved_game(h, &file, world));
    } else {
        world.command(|_| h.show_invalid_save());
    }
}

/// The checked file's load, with the physics stopped and the new server made.
fn start_saved_game<H: StartHost>(h: &mut H, file: &DataFile, world: &mut World) {
    h.clear_b13d();
    h.clear_game_state(world);
    h.stop_sounds();
    h.swap_in_loading_screen(world);
    h.prepare_server_load();
    h.set_default_options(world);
    let load_type = if h.file_is_scenario(file) { LoadType::Scenario } else { LoadType::SavedGame };
    h.set_load_options(file, load_type, world);
    h.post_load(true, true);
    h.resume_graphics();
}

/// What the UI thread's loop asks: its queue, its clock and the interface. Only the calls with a world may take one.
pub(crate) trait LoopHost: StartHost {
    /// `gISMouse->Resume()`, `gISKeyboard->Resume()`.
    fn resume_input(&mut self);
    /// `IDS_ENGLISH`'s locale for all, the "C" character classes (decision D6).
    fn set_locale(&mut self);
    /// The UI's render object given to the graphics thread: whether it was.
    fn create_render_object(&mut self) -> bool;
    /// Invalidate the first frame before resuming graphics.
    fn start_graphics(&mut self);
    /// The thread's rounding mode put back to the nearest when a library changed it.
    fn round_to_nearest(&mut self);
    /// Milliseconds.
    fn time(&mut self) -> u32;
    fn quitting(&mut self) -> bool;
    /// `is_updating`.
    fn updating(&mut self) -> bool;
    /// The pause after a signal is taken: 1 ms, none in the headless simulation.
    fn pause_after_signal(&mut self);
    /// The pause between two passes: 1 ms. The headless simulation waits for a signal, or for the time after which the
    /// loop looks at the rest again.
    fn pause_after_pass(&mut self);
    /// The oldest signal of the queue.
    fn receive(&mut self) -> Option<UiSignal>;
    /// One window event handled. It also runs the interface's own pass, without which no screen has a widget.
    /// Whether there was an event.
    fn pump_window(&mut self) -> bool;
    /// The next signal starts: the session's presentation clock moves to now.
    fn begin_message(&mut self);
    /// The screen capture, waited for here: the graphics thread enters the World to draw it.
    fn take_capture(&mut self, width: i32, plain: bool, world: &mut ReleasedWorld<'_>);
    /// The signal handled by the interface it was posted to.
    fn dispatch(&mut self, signal: UiSignal, world: &mut World);
    fn update_interface(&mut self, world: &mut ReleasedWorld<'_>);
    fn free_camera(&mut self) -> bool;
    fn update_camera(&mut self, seconds: f32, world: &mut World);
    /// The players of the network game are told that this one leaves, as Exit Game tells them. Whether an answer comes:
    /// [`UiSignal::CancelGame`].
    fn leave_match(&mut self, world: &mut World) -> bool;
    /// The game's room in the lobby is left, if this player is in one.
    fn leave_room(&mut self);
    /// The lobby's service has not yet said that the room is left.
    fn in_room(&mut self) -> bool;
    /// The loop ends with this pass.
    fn end(&mut self);
}

/// How long the others have to answer the goodbye of a player who closes the window. What the program does after it
/// takes its part of the two seconds in which it must be gone.
const GOODBYE_WAIT: u32 = 1200;

/// The goodbye of a player who closed the window in a game with other people.
struct Goodbye {
    /// When the window was closed, in the loop's milliseconds.
    since: u32,
    to: Told,
}

/// Who is told, one after the other: the room's end could close the match's connection.
#[derive(Clone, Copy, PartialEq)]
enum Told {
    Match,
    Room,
}

impl Goodbye {
    fn begin(h: &mut impl LoopHost, owner: &crate::sim_world::WorldCell) -> Self {
        let since = h.time();
        let mut goodbye = Self { since, to: Told::Match };
        if !owner.command(|world| h.leave_match(world)) {
            goodbye.match_left(h);
        }
        goodbye
    }

    fn match_left(&mut self, h: &mut impl LoopHost) {
        if self.to == Told::Match {
            self.to = Told::Room;
            h.leave_room();
        }
    }

    /// Everybody knows, or nobody answers.
    fn is_over(&self, h: &mut impl LoopHost) -> bool {
        h.time().wrapping_sub(self.since) >= GOODBYE_WAIT || self.to == Told::Room && !h.in_room()
    }
}

/// One queued signal, taken before the World: one that stops the running game does so with the World released, any
/// other is handled inside one World edit.
fn dispatch_queued(h: &mut impl LoopHost, signal: UiSignal, world: &mut ReleasedWorld<'_>) {
    h.begin_message();
    match signal {
        UiSignal::LoadSavedGame(file) => load_saved_game(h, DataFile(file), world),
        UiSignal::CloseEditor => close_scenario_editor(h, world),
        UiSignal::EnterEditor { already_open } => enter_editor_request(h, already_open, world),
        UiSignal::CancelGame => cancel_game(h, world),
        UiSignal::Capture { width, plain } => h.take_capture(width, plain, world),
        UiSignal::Restart => restart_game(h, world),
        signal => world.command(|world| h.dispatch(signal, world)),
    }
}

/// `EEUserInterface::Run` (0x2779b8): the UI thread until it quits (its result 0). Each pass takes every queued
/// signal, handles them in order, updates the interface (when updating and not quitting)
/// and the free camera (by the real time since the last pass), then sleeps 1 ms (the headless
/// simulation waits for a signal).
pub(crate) fn run(h: &mut impl LoopHost, owner: &crate::sim_world::WorldCell) -> i64 {
    // (the original's function static, set on its first call: the thread runs once)
    let mut last = h.time();
    owner.command(|_| h.resume_input());
    owner.command(|_| h.set_locale());
    if !owner.command(|_| h.create_render_object()) {
        return 0;
    }
    owner.command(|_| h.start_graphics());
    let mut signals = Vec::new();
    let mut goodbye: Option<Goodbye> = None;
    while !h.quitting() {
        loop {
            let mut signal = h.receive();
            // what the event's handling asked for is done in this pass, before the interface's update
            if signal.is_none() && h.pump_window() {
                signal = h.receive();
            }
            h.round_to_nearest();
            let Some(signal) = signal else { break };
            signals.push(signal);
            h.pause_after_signal();
        }
        for signal in signals.drain(..) {
            // Hold local sends until the command has released both the world
            // borrow and the writer guarding it. The server can be waiting for
            // that writer while dispatching a communications tick.
            crate::gamecpp::net::before_local_delivery(|| match signal {
                UiSignal::QuitAfterGoodbye => {
                    goodbye.get_or_insert_with(|| Goodbye::begin(h, owner));
                }
                // the program ends: no summary is shown
                UiSignal::CancelGame if goodbye.is_some() => {
                    goodbye.iter_mut().for_each(|goodbye| goodbye.match_left(h));
                }
                signal => dispatch_queued(h, signal, &mut ReleasedWorld::new(owner)),
            });
        }
        h.round_to_nearest();
        if h.updating() && !h.quitting() {
            // Menu actions can also run while processing the interface update.
            crate::gamecpp::net::before_local_delivery(|| {
                h.update_interface(&mut ReleasedWorld::new(owner));
            });
        }
        if !h.free_camera() {
            last = h.time();
        } else {
            let time = h.time();
            let seconds = time.wrapping_sub(last) as f32 * 0.001;
            owner.command(|world| h.update_camera(seconds, world));
            last = time;
        }
        if goodbye.as_ref().is_some_and(|goodbye| goodbye.is_over(h)) {
            h.end();
        }
        h.pause_after_pass();
    }
    0
}

// ---- leaving a map, the editor's entry and exit, the restart, the civilization builder

/// Both Return to Editor commands already posted the physics' stop. The timer may still be finishing a tick, and the
/// ticks still owed belong to the test game: each takes the world for itself before the editor's load replaces it.
pub(crate) fn enter_editor_request(h: &mut impl StartHost, load: bool, world: &mut ReleasedWorld<'_>) {
    if load {
        wait_for_physics_stop(h, world);
        h.run_owed_ticks(world);
    }
    enter_scenario_editor(h, load, world);
}

/// The physics' timer stopped and waited for. Its last tick takes the World, so this thread must have released it.
fn stop_physics(h: &mut impl StartHost, world: &mut ReleasedWorld<'_>) {
    h.stop_physics();
    wait_for_physics_stop(h, world);
}

fn wait_for_physics_stop(h: &mut impl StartHost, _: &mut ReleasedWorld<'_>) {
    while h.physics_running() {
        h.sleep(1);
    }
}

/// The screen a map is left to, in the main game form's place.
#[derive(Clone, Copy)]
enum Back {
    /// The post-game summary (a one-record game only pops the form).
    PostGame,
    Splash,
}

/// `EEUserInterface::LeaveMap` (0x277023) back to `back` (`None`: one form popped): the scene released, the action
/// queues, the world and the game state cleared, the physics reset, the menu's size when
/// asked; then back to the main game form and the screen swapped in.
fn leave_map(h: &mut impl StartHost, back: Option<Back>, resize: bool, world: &mut ReleasedWorld<'_>) {
    world.command(|world| release_map(h, world));
    // The loader's queued media take the World, so it is waited for between the two edits.
    h.wait_for_preload(world);
    world.command(|world| clear_map(h, back, resize, world));
}

fn release_map(h: &mut impl StartHost, world: &mut World) {
    h.release_scene(world);
    h.clear_actions(world);
}

fn clear_map(h: &mut impl StartHost, back: Option<Back>, resize: bool, world: &mut World) {
    h.clear_world(world);
    h.clear_game_state(world);
    h.init_physics(world);
    h.set_screen_active(false, world);
    if resize {
        h.resize_to_menu(true, false, world);
    }
    if let Some(back) = back {
        while h.over_main_form() {
            h.pop_form(world);
        }
        match back {
            Back::PostGame if h.only_gaia_recorded(world) => h.pop_form(world),
            Back::PostGame => h.swap_in_summary(world),
            Back::Splash => h.replace_game_with_loading_screen(world),
        }
    } else {
        h.pop_form(world);
    }
    h.clear_b13d();
}

/// `EEUserInterface::CancelGame` (0x277170): the physics stopped, the game's media unloaded, a fresh client; a
/// client whose server was lost leaves to no form (quitting an open lobby) and is booted, others leave to the
/// post-game summary.
pub(crate) fn cancel_game(h: &mut impl StartHost, world: &mut ReleasedWorld<'_>) {
    let lost = h.server_lost();
    h.pause_graphics();
    stop_physics(h, world);
    h.unload_media();
    h.new_client();
    let lobby = lost && world.command(|_| quit_open_lobby(h));
    leave_map(h, (!lost).then_some(Back::PostGame), true, world);
    world.command(|world| {
        if lost {
            h.boot_client((!lobby).then_some(string_ids::IDS_HOST_OF_THIS_GAME_HAS_GONE), world);
        }
        h.resume_graphics();
    });
}

/// Whether a lobby is open; the program quits then.
fn quit_open_lobby(h: &mut impl StartHost) -> bool {
    let lobby = h.lobby_open();
    if lobby {
        h.set_quit_flag();
    }
    lobby
}

/// `EEUserInterface::CloseScenarioEditor` (0x277290): the media unloaded, the physics stopped, a fresh client, the
/// map left.
pub(crate) fn close_scenario_editor(h: &mut impl StartHost, world: &mut ReleasedWorld<'_>) {
    h.pause_graphics();
    h.unload_media();
    stop_physics(h, world);
    h.new_client();
    leave_map(h, None, true, world);
    world.command(|_| h.resume_graphics());
}

/// `EEUserInterface::EnterScenarioEditor` (0x277315): the editor form made and swapped in at the menu's size
/// (ScenDefault reloaded when asked, a failed load reported; else the one-shot sounds stopped), the mini map
/// redrawn, the game, music and ambient sounds paused, the graphics resumed when paused. The reload waits for the
/// loader, whose queued media take the World, so it stands between the two edits.
fn enter_scenario_editor(h: &mut impl StartHost, load: bool, world: &mut ReleasedWorld<'_>) {
    h.pause_graphics();
    world.command(|world| {
        h.create_editor(world);
        h.resize_to_menu(false, true, world);
        h.set_screen_active(false, world);
        if load {
            h.init_physics(world);
        } else {
            h.stop_one_shot_sounds();
        }
    });
    let loaded = !load || h.load_default_scenario(world);
    world.command(|world| show_editor(h, loaded, world));
}

fn show_editor(h: &mut impl StartHost, loaded: bool, world: &mut World) {
    if h.over_main_form() {
        h.pop_form(world);
    }
    h.swap_in_editor(world);
    if !loaded {
        h.show_load_error();
    }
    h.redraw_mini_map(world);
    h.pause_for_editor();
    if h.graphics_paused() {
        h.resume_graphics();
    }
}

/// `EEUserInterface::StartLoadingFromEditor` (0x2777cd): the menu's size, the splash form pushed, the game screen
/// off, the edited scenario's load posted.
pub(crate) fn start_loading_from_editor(h: &mut impl StartHost, world: &mut World) {
    h.pause_graphics();
    h.resize_to_menu(true, true, world);
    h.push_loading_screen(world);
    h.set_screen_active(false, world);
    h.post_load(false, false);
    h.resume_graphics();
}

/// `EEUserInterface::RestartGame` (0x279013): the physics stopped, a fresh local server, the map left to the splash
/// form, the server set up for the load, the game reloaded.
pub(crate) fn restart_game(h: &mut impl StartHost, world: &mut ReleasedWorld<'_>) {
    h.pause_graphics();
    stop_physics(h, world);
    h.new_server();
    leave_map(h, Some(Back::Splash), false, world);
    world.command(|world| {
        h.set_screen_active(true, world);
        h.prepare_server_load();
        h.post_load(true, false);
        h.resume_graphics();
    });
}

/// The original builder consults these in order, stopping as soon as
/// the player's civilization cannot be picked from the presets.
pub(crate) trait CivilizationRules {
    fn can_buy_civilization(&mut self, world: &mut World) -> bool;
    fn custom_civilizations(&mut self, world: &mut World) -> bool;
    /// The current player's civilization was chosen.
    fn civilization_chosen(&mut self, world: &mut World) -> bool;

    fn use_predefined(&mut self, world: &mut World) -> bool {
        self.can_buy_civilization(world) && !self.custom_civilizations(world) && !self.civilization_chosen(world)
    }
}

/// What the builder opens on.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum BuilderRequest {
    /// The current player's civilization.
    Player,
    /// A new one made from the menu's or an editor's.
    Create(CivSource),
}

/// `EEUserInterface::ShowCivilizationBuilder` (0x277c1f): the builder's music off for
/// the player's and the editor's; the player's is the predefined civilization's choice when one can be bought, custom
/// ones are not allowed and none was chosen, else the edit of the player's. The music put back.
pub(crate) fn show_civilization_builder(h: &mut impl StartHost, request: BuilderRequest, world: &mut World) {
    let music = h.builder_music();
    h.pause_graphics();
    if request != BuilderRequest::Create(CivSource::Menu) {
        h.set_builder_music(b"");
    }
    match request {
        BuilderRequest::Player => {
            if h.use_predefined(world) {
                h.choose_civilization(world);
            } else {
                h.edit_civilization(world);
            }
        }
        BuilderRequest::Create(civ) => h.create_civilization(civ, world),
    }
    h.set_builder_music(&music);
    h.resume_graphics();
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

/// `EEUserInterface::ShowLagStatus`'s decision: in the game a waiting message when lagging;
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
    if status == LagStatus::WaitingMessage {
        let text = host.string(string_ids::IDS_WAITING_FOR_PLAYERS, sim_world);
        host.chat_log(&text);
    }
}

#[cfg(test)]
mod tests;
