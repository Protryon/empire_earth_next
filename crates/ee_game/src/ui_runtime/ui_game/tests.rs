use std::cell::Cell;

use super::*;
use crate::ui_runtime::world_form::FormKey;

/// The numbers the replays were recorded with. The hosts are asked by name; only the records keep these.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Op {
    Graphics = 1,
    WorldLock = 2,
    ScreenActive = 3,
    Continents = 4,
    NumPlayers = 5,
    Player = 6,
    PathReset = 7,
    SightOn = 8,
    RestartUnits = 9,
    LandContinents = 10,
    ResizeGame = 11,
    SwapMain = 12,
    MiniMap = 13,
    GameView = 14,
    Ambient = 15,
    PhysicsPost = 16,
    Music = 17,
    PrepareSave = 18,
    SaveScenario = 19,
    SaveError = 20,
    ScenarioOptions = 21,
    MaxPlayers = 22,
    CollectComputers = 23,
    LoadHeader = 24,
    TimerRunning = 25,
    Sleep = 26,
    NewServer = 27,
    B13dOff = 28,
    StateClear = 29,
    StopSounds = 30,
    SwapSplash = 31,
    ServerLoad = 32,
    OptionsDefaults = 34,
    FileIsScenario = 35,
    LoadOptions = 36,
    PostLoad = 37,
    InvalidSave = 38,
    InputResume = 40,
    Locale = 42,
    CreateRenderObject = 43,
    GraphicsStart = 45,
    Fpu = 46,
    Quitting = 47,
    Receive = 49,
    Handle = 50,
    Updating = 51,
    UpdateInterface = 52,
    FreeCamera = 53,
    Time = 54,
    UpdateCamera = 55,
    SimRun = 56,
    ReleaseScene = 57,
    ActionsClear = 58,
    WaitPreload = 59,
    WorldClear = 60,
    PhysicsInit = 61,
    ScreenInactive = 62,
    ResizeMenu = 63,
    NotMain = 64,
    Pop = 65,
    Swap = 66,
    Form = 67,
    OnlyGaia = 68,
    Push = 69,
    ServerLost = 70,
    UnloadMedia = 71,
    NewClient = 72,
    LobbyOpen = 73,
    QuitFlag = 74,
    BootClient = 75,
    CreateEditor = 76,
    LoadScenDefault = 77,
    StopOneShots = 78,
    SwapEditor = 79,
    LoadError = 80,
    EditorPauses = 81,
    GraphicsPaused = 82,
    BuilderMusic = 83,
    CopyLock = 84,
    CanBuyCiv = 85,
    CustomCivs = 86,
    CivChosen = 87,
    CivChoose = 88,
    EditCiv = 89,
    CreateCiv = 90,
    ApplyEngines = 91,
    PushId = 92,
    SwapId = 93,
    OwedTicks = 94,
    /// Not an op of the original's.
    TakeCapture = 1000,
    LeaveMatch = 1001,
    LeaveRoom = 1002,
    InRoom = 1003,
    End = 1004,
}

/// The recorded posts to the retired pointer thread, the thread's name, which nothing set, and the lock of the queue
/// around the messages' receipt: a signal is taken under the queue's own lock. 33 is the lock
/// of the lobby's options, which the World guards now.
const RETIRED: [i64; 5] = [44, 41, 48, 39, 33];
/// The two screens the records name by their forms' ids.
const SPLASH: i64 = 23;
const SUMMARY: i64 = 25;
/// The builder's music, which the records do not have.
const MUSIC: &[u8] = b"menu.mp3";

/// The recorded number of a file, which the replays give it as its name.
fn number(file: &DataFile) -> i64 {
    std::str::from_utf8(file.name()).unwrap().parse().unwrap()
}

/// A host that knows the calls by the records' numbers.
trait Record {
    fn record(&mut self, op: Op, args: [i64; 3]) -> i64;
    /// The tests' signals are `LoadPercent`s, told apart by their number.
    fn next_signal(&mut self) -> Option<UiSignal> {
        None
    }
    fn handled(&mut self, signal: u32) {
        self.ask(Op::Handle, &[signal.into()]);
    }
    /// Whether a window event was handled.
    fn pumped(&mut self) -> bool {
        false
    }
    fn only_gaia(&mut self, world: &mut World) -> bool;
    fn reset_physics(&mut self, _: &mut World) {
        self.ask(Op::PhysicsInit, &[1]);
    }

    /// `record` with the arguments the call has, the others 0.
    fn ask(&mut self, op: Op, args: &[i64]) -> i64 {
        let mut all = [0; 3];
        all[..args.len()].copy_from_slice(args);
        self.record(op, all)
    }
}

impl<R: Record> CivilizationRules for R {
    fn can_buy_civilization(&mut self, _: &mut World) -> bool {
        self.ask(Op::CanBuyCiv, &[]) != 0
    }
    fn custom_civilizations(&mut self, _: &mut World) -> bool {
        self.ask(Op::CustomCivs, &[]) != 0
    }
    fn civilization_chosen(&mut self, _: &mut World) -> bool {
        self.ask(Op::CivChosen, &[]) != 0
    }
}

impl<R: Record> StartHost for R {
    fn only_gaia_recorded(&mut self, world: &mut World) -> bool {
        self.only_gaia(world)
    }
    fn pause_graphics(&mut self) {
        self.ask(Op::Graphics, &[1]);
    }
    fn resume_graphics(&mut self) {
        self.ask(Op::Graphics, &[]);
    }
    fn graphics_paused(&mut self) -> bool {
        self.ask(Op::GraphicsPaused, &[]) != 0
    }
    fn set_screen_active(&mut self, active: bool, _: &mut World) {
        self.ask(if active { Op::ScreenActive } else { Op::ScreenInactive }, &[]);
    }
    fn resize_to_game(&mut self, force: bool, full_screen: bool, _: &mut World) {
        self.ask(Op::ResizeGame, &[i64::from(force), i64::from(full_screen)]);
    }
    fn resize_to_menu(&mut self, force: bool, full_screen: bool, _: &mut World) {
        self.ask(Op::ResizeMenu, &[i64::from(force), i64::from(full_screen)]);
    }
    fn swap_in_main_form(&mut self, _: &mut World) {
        self.ask(Op::SwapMain, &[]);
    }
    fn swap_in_editor(&mut self, _: &mut World) {
        self.ask(Op::SwapEditor, &[]);
    }
    fn swap_in_loading_screen(&mut self, _: &mut World) {
        self.ask(Op::SwapSplash, &[]);
    }
    fn replace_game_with_loading_screen(&mut self, _: &mut World) {
        self.ask(Op::SwapId, &[SPLASH]);
    }
    fn push_loading_screen(&mut self, _: &mut World) {
        self.ask(Op::PushId, &[SPLASH]);
    }
    fn swap_in_summary(&mut self, _: &mut World) {
        self.ask(Op::SwapId, &[SUMMARY]);
    }
    fn pop_form(&mut self, _: &mut World) {
        self.ask(Op::Pop, &[]);
    }
    fn over_main_form(&mut self) -> bool {
        self.ask(Op::NotMain, &[]) != 0
    }
    fn create_editor(&mut self, _: &mut World) {
        self.ask(Op::CreateEditor, &[]);
    }
    fn clear_b13d(&mut self) {
        self.ask(Op::B13dOff, &[]);
    }
    fn redraw_mini_map(&mut self, _: &mut World) {
        self.ask(Op::MiniMap, &[]);
    }
    fn set_game_view(&mut self) {
        self.ask(Op::GameView, &[]);
    }
    fn rebuild_continents(&mut self, _: &mut World) {
        self.ask(Op::Continents, &[]);
    }
    fn update_land_continents(&mut self, _: &mut World) {
        self.ask(Op::LandContinents, &[]);
    }
    fn apply_engines(&mut self, _: &mut World) {
        self.ask(Op::ApplyEngines, &[]);
    }
    fn player_count(&mut self, _: &mut World) -> u32 {
        self.ask(Op::NumPlayers, &[]) as u32
    }
    fn player_exists(&mut self, player: PlayerId, _: &mut World) -> bool {
        self.ask(Op::Player, &[i64::from(player.raw()), 0]) != 0
    }
    fn is_computer(&mut self, player: PlayerId, _: &mut World) -> bool {
        self.ask(Op::Player, &[i64::from(player.raw()), 3]) != 0
    }
    fn assign_herds(&mut self, player: PlayerId, _: &mut World) {
        self.ask(Op::Player, &[i64::from(player.raw()), 1]);
    }
    fn assign_towns(&mut self, player: PlayerId, _: &mut World) {
        self.ask(Op::Player, &[i64::from(player.raw()), 2]);
    }
    fn refresh_centres(&mut self, player: PlayerId, _: &mut World) {
        self.ask(Op::Player, &[i64::from(player.raw()), 4]);
    }
    fn refresh_town_groups(&mut self, player: PlayerId, _: &mut World) {
        self.ask(Op::Player, &[i64::from(player.raw()), 5]);
    }
    fn reset_paths(&mut self, _: &mut World) {
        self.ask(Op::PathReset, &[]);
    }
    fn enable_sight(&mut self, _: &mut World) {
        self.ask(Op::SightOn, &[]);
    }
    fn restart_units(&mut self, _: &mut World) {
        self.ask(Op::RestartUnits, &[]);
    }
    fn open_every_seat(&mut self, _: &mut World) {
        self.ask(Op::MaxPlayers, &[]);
    }
    fn collect_computer_players(&mut self, _: &mut World) {
        self.ask(Op::CollectComputers, &[]);
    }
    fn clear_world(&mut self, _: &mut World) {
        self.ask(Op::WorldClear, &[]);
    }
    fn clear_game_state(&mut self, _: &mut World) {
        self.ask(Op::StateClear, &[]);
    }
    fn start_physics(&mut self) {
        self.ask(Op::PhysicsPost, &[0x404]);
    }
    fn stop_physics(&mut self) {
        self.ask(Op::PhysicsPost, &[0x402]);
    }
    fn physics_running(&mut self) -> bool {
        self.ask(Op::TimerRunning, &[]) != 0
    }
    fn run_owed_ticks(&mut self, _: &mut ReleasedWorld<'_>) {
        self.ask(Op::OwedTicks, &[]);
    }
    fn init_physics(&mut self, world: &mut World) {
        self.reset_physics(world);
    }
    fn sleep(&mut self, milliseconds: u32) {
        self.ask(Op::Sleep, &[i64::from(milliseconds)]);
    }
    fn post_load(&mut self, skip_media: bool, clear_world: bool) {
        self.ask(Op::PostLoad, &[i64::from(skip_media), i64::from(clear_world)]);
    }
    fn wait_for_preload(&mut self, _: &mut ReleasedWorld<'_>) {
        self.ask(Op::WaitPreload, &[]);
    }
    fn release_scene(&mut self, _: &mut World) {
        self.ask(Op::ReleaseScene, &[]);
    }
    fn clear_actions(&mut self, _: &mut World) {
        self.ask(Op::ActionsClear, &[]);
    }
    fn restart_ambient_sounds(&mut self) {
        self.ask(Op::Ambient, &[]);
    }
    fn start_music(&mut self) {
        self.ask(Op::Music, &[]);
    }
    fn stop_sounds(&mut self) {
        self.ask(Op::StopSounds, &[]);
    }
    fn stop_one_shot_sounds(&mut self) {
        self.ask(Op::StopOneShots, &[]);
    }
    fn unload_media(&mut self) {
        self.ask(Op::UnloadMedia, &[]);
    }
    fn prepare_map_save(&mut self, _: &mut World) {
        self.ask(Op::PrepareSave, &[]);
    }
    fn save_default_scenario(&mut self, _: &mut World) -> Result<(), Vec<u8>> {
        (self.ask(Op::SaveScenario, &[]) == 0).then_some(()).ok_or_else(Vec::new)
    }
    fn show_save_error(&mut self, _: &[u8]) {
        self.ask(Op::SaveError, &[]);
    }
    fn select_default_scenario(&mut self, _: &mut World) {
        self.ask(Op::ScenarioOptions, &[]);
    }
    fn load_default_scenario(&mut self, _: &mut ReleasedWorld<'_>) -> bool {
        self.ask(Op::LoadScenDefault, &[]) == 0
    }
    fn show_load_error(&mut self) {
        self.ask(Op::LoadError, &[]);
    }
    fn header_loads(&mut self, file: &mut DataFile, _: &mut World) -> bool {
        self.ask(Op::LoadHeader, &[number(file)]) != 0
    }
    fn file_is_scenario(&mut self, file: &DataFile) -> bool {
        self.ask(Op::FileIsScenario, &[number(file)]) != 0
    }
    fn show_invalid_save(&mut self) {
        self.ask(Op::InvalidSave, &[]);
    }
    fn set_default_options(&mut self, _: &mut World) {
        self.ask(Op::OptionsDefaults, &[]);
    }
    fn set_load_options(&mut self, file: &DataFile, load_type: LoadType, _: &mut World) {
        let load_type = match load_type {
            LoadType::Scenario => 1,
            LoadType::SavedGame => 2,
        };
        self.ask(Op::LoadOptions, &[number(file), load_type]);
    }
    fn new_server(&mut self) {
        self.ask(Op::NewServer, &[]);
    }
    fn prepare_server_load(&mut self) {
        self.ask(Op::ServerLoad, &[]);
    }
    fn new_client(&mut self) {
        self.ask(Op::NewClient, &[]);
    }
    fn server_lost(&mut self) -> bool {
        self.ask(Op::ServerLost, &[]) != 0
    }
    fn lobby_open(&mut self) -> bool {
        self.ask(Op::LobbyOpen, &[]) != 0
    }
    fn set_quit_flag(&mut self) {
        self.ask(Op::QuitFlag, &[]);
    }
    fn boot_client(&mut self, message: Option<u32>, _: &mut World) {
        self.ask(Op::BootClient, &[message.map_or(0, i64::from)]);
    }
    fn pause_for_editor(&mut self) {
        self.ask(Op::EditorPauses, &[]);
    }
    fn builder_music(&mut self) -> Vec<u8> {
        self.ask(Op::BuilderMusic, &[0]);
        MUSIC.to_vec()
    }
    fn set_builder_music(&mut self, file: &[u8]) {
        assert!(file.is_empty() || file == MUSIC);
        self.ask(Op::BuilderMusic, &[if file.is_empty() { 1 } else { 2 }]);
    }
    fn choose_civilization(&mut self, _: &mut World) {
        self.ask(Op::CivChoose, &[]);
    }
    fn edit_civilization(&mut self, _: &mut World) {
        self.ask(Op::EditCiv, &[]);
    }
    fn create_civilization(&mut self, civ: CivSource, _: &mut World) {
        let args = match civ {
            CivSource::Editor(form) => [form.get() as i64, 1],
            _ => [0, 0],
        };
        self.ask(Op::CreateCiv, &args);
    }
}

impl<R: Record> LoopHost for R {
    fn resume_input(&mut self) {
        self.ask(Op::InputResume, &[]);
    }
    fn set_locale(&mut self) {
        self.ask(Op::Locale, &[]);
    }
    fn create_render_object(&mut self) -> bool {
        self.ask(Op::CreateRenderObject, &[]) == 0
    }
    fn start_graphics(&mut self) {
        self.ask(Op::GraphicsStart, &[]);
    }
    fn round_to_nearest(&mut self) {
        self.ask(Op::Fpu, &[1]);
    }
    fn time(&mut self) -> u32 {
        self.ask(Op::Time, &[]) as u32
    }
    fn quitting(&mut self) -> bool {
        self.ask(Op::Quitting, &[]) != 0
    }
    fn updating(&mut self) -> bool {
        self.ask(Op::Updating, &[]) != 0
    }
    fn pause_after_signal(&mut self) {
        self.sleep(1);
    }
    fn pause_after_pass(&mut self) {
        let headless = self.ask(Op::SimRun, &[]) != 0;
        self.sleep(if headless { 20 } else { 1 });
    }
    fn receive(&mut self) -> Option<UiSignal> {
        self.next_signal()
    }
    fn pump_window(&mut self) -> bool {
        self.pumped()
    }
    fn begin_message(&mut self) {}
    fn take_capture(&mut self, width: i32, plain: bool, _: &mut ReleasedWorld<'_>) {
        self.ask(Op::TakeCapture, &[i64::from(width), i64::from(plain)]);
    }
    fn dispatch(&mut self, signal: UiSignal, _: &mut World) {
        let UiSignal::LoadPercent(signal) = signal else { panic!("a signal that waits for another thread") };
        self.handled(signal);
    }
    fn update_interface(&mut self, _: &mut ReleasedWorld<'_>) {
        self.ask(Op::UpdateInterface, &[]);
    }
    fn free_camera(&mut self) -> bool {
        self.ask(Op::FreeCamera, &[]) != 0
    }
    /// Recorded as the elapsed seconds' float bits.
    fn update_camera(&mut self, seconds: f32, _: &mut World) {
        self.ask(Op::UpdateCamera, &[i64::from(seconds.to_bits())]);
    }
    fn leave_match(&mut self, _: &mut World) -> bool {
        self.ask(Op::LeaveMatch, &[]) != 0
    }
    fn leave_room(&mut self) {
        self.ask(Op::LeaveRoom, &[]);
    }
    fn in_room(&mut self) -> bool {
        self.ask(Op::InRoom, &[]) != 0
    }
    fn end(&mut self) {
        self.ask(Op::End, &[]);
    }
}

fn released() -> ReleasedWorld<'static> {
    ReleasedWorld::new(crate::sim_world::cell())
}

/// The original took the World's lock for a part of each member. The caller's edit holds the World here, and the waits
/// for other threads, which may need it, take a `ReleasedWorld`. Its lock over the interface's picture is gone: the
/// forms belong to the UI thread.
fn unlocked(op: &[i64]) -> bool {
    ![Op::WorldLock as i64, Op::CopyLock as i64].contains(&op[0])
}

/// The original posted the reset of the physics to their thread, where it could run after the next game's load.
fn physics_reset_at_once(ops: &mut [Vec<i64>]) {
    let reset = ops.iter_mut().find(|op| op[0] == Op::PhysicsInit as i64).expect("the physics' reset");
    assert_eq!(reset[1], 0);
    reset[1] = 1;
}

/// Every call and an answer from a closure.
struct Log<F: FnMut(Op) -> i64> {
    ops: Vec<(Op, i64, i64)>,
    queue: std::collections::VecDeque<UiSignal>,
    answer: F,
    /// The window events handled, each as the number of calls before it.
    pumps: Vec<usize>,
    /// The signals the next window event posts.
    window_posts: Vec<UiSignal>,
}

impl<F: FnMut(Op) -> i64> Log<F> {
    fn new(answer: F) -> Self {
        Self { ops: Vec::new(), queue: Default::default(), answer, pumps: Vec::new(), window_posts: Vec::new() }
    }
    fn has(&self, op: Op) -> bool {
        self.ops.iter().any(|o| o.0 == op)
    }
}

impl<F: FnMut(Op) -> i64> Record for Log<F> {
    fn record(&mut self, op: Op, [a, b, _]: [i64; 3]) -> i64 {
        if op == Op::TakeCapture {
            // as the graphics thread does for the capture's frame: an outer borrow here would panic
            crate::sim_world::cell().command(|_| ());
        }
        self.ops.push((op, a, b));
        (self.answer)(op)
    }
    fn next_signal(&mut self) -> Option<UiSignal> {
        self.ops.push((Op::Receive, 0, 0));
        self.queue.pop_front()
    }
    fn pumped(&mut self) -> bool {
        self.pumps.push(self.ops.len());
        self.queue.extend(self.window_posts.drain(..));
        true
    }
    fn only_gaia(&mut self, world: &mut World) -> bool {
        world.stats_history.records.len() == 1
    }
}

/// Two queued signals handled in order; the free camera moved by the elapsed seconds.
#[test]
fn run_handles_the_queue_then_quits() {
    let mut quitting = 0;
    let mut time = 1000;
    let mut h = Log::new(move |op| match op {
        Op::Quitting => {
            quitting += 1;
            i64::from(quitting > 2)
        }
        Op::FreeCamera | Op::Updating => 1,
        Op::Time => {
            time += 250;
            time
        }
        _ => 0,
    });
    h.queue = [UiSignal::LoadPercent(7), UiSignal::LoadPercent(9)].into();
    assert_eq!(run(&mut h, crate::sim_world::cell()), 0);
    let handled: Vec<_> = h.ops.iter().filter(|o| o.0 == Op::Handle).collect();
    assert_eq!(handled, [&(Op::Handle, 7, 0), &(Op::Handle, 9, 0)]);
    let camera = h.ops.iter().find(|o| o.0 == Op::UpdateCamera).unwrap();
    assert_eq!(f32::from_bits(camera.1 as u32), 0.25);
    // Every pass handles one window event, after the receipt that found the queue empty: the menus live from it.
    let passes = h.ops.iter().filter(|o| o.0 == Op::Updating).count();
    assert!(passes > 0);
    assert_eq!(h.pumps.len(), passes);
    assert!(h.pumps.iter().all(|&at| h.ops[at - 1].0 == Op::Receive));
}

/// A window event asks for a form by a signal. The original took it in the same pass, before it updated the interface.
#[test]
fn a_window_events_signal_is_handled_before_the_update() {
    let mut quitting = 0;
    let mut h = Log::new(move |op| {
        quitting += i64::from(op == Op::Quitting);
        i64::from(op == Op::Updating || quitting > 2)
    });
    h.window_posts = vec![UiSignal::LoadPercent(3)];
    assert_eq!(run(&mut h, crate::sim_world::cell()), 0);
    let at = |wanted| h.ops.iter().position(|o| o.0 == wanted).unwrap();
    assert!(at(Op::Handle) < at(Op::UpdateInterface));
}

/// The loop from the window's close to its end, 100 ms a pass: its ops, and how long it took. `answered`: the match's
/// removal of this player comes back; the room is there for `room` questions.
fn closed_window(answered: bool, room: i64) -> (Vec<Op>, i64) {
    let (time, end, asked) = (Cell::new(5000), Cell::new(0), Cell::new(0));
    let mut h = Log::new(|op| match op {
        Op::Time => time.get(),
        // once a pass
        Op::FreeCamera => {
            time.set(time.get() + 100);
            0
        }
        Op::LeaveMatch => 1,
        Op::InRoom => {
            asked.set(asked.get() + 1);
            i64::from(asked.get() <= room)
        }
        Op::End => {
            end.set(time.get());
            0
        }
        Op::Quitting => i64::from(end.get() != 0),
        _ => 0,
    });
    h.queue = [UiSignal::QuitAfterGoodbye].into();
    if answered {
        h.window_posts = vec![UiSignal::CancelGame, UiSignal::QuitAfterGoodbye];
    }
    assert_eq!(run(&mut h, crate::sim_world::cell()), 0);
    let ops = h.ops.iter().map(|o| o.0).filter(|op| *op as i64 > Op::TakeCapture as i64 || *op == Op::NewClient);
    (ops.collect(), end.get() - 5000)
}

/// The match first, then its room; the match's end shows no summary, and a second close asks nobody again.
#[test]
fn a_closed_window_says_goodbye_to_the_match_and_then_to_the_room() {
    let (ops, took) = closed_window(true, 2);
    assert_eq!(ops, [Op::LeaveMatch, Op::LeaveRoom, Op::InRoom, Op::InRoom, Op::InRoom, Op::End]);
    assert_eq!(took, 300);
}

#[test]
fn a_closed_window_does_not_wait_for_those_who_do_not_answer() {
    for (answered, room) in [(false, 0), (true, i64::MAX)] {
        let (ops, took) = closed_window(answered, room);
        assert_eq!((ops[0], ops.last()), (Op::LeaveMatch, Some(&Op::End)));
        assert_eq!(took, i64::from(GOODBYE_WAIT), "answered: {answered}");
    }
}

/// An invalid header: only the message.
#[test]
fn an_invalid_save_is_reported() {
    let mut h = Log::new(|_| 0);
    load_saved_game(&mut h, DataFile::named(b"42"), &mut released());
    let ops: Vec<Op> = h.ops.iter().map(|o| o.0).collect();
    assert_eq!(ops, [Op::LoadHeader, Op::InvalidSave]);
}

const GOLDEN: &str = include_str!("../golden_ui_game.txt");

/// One golden call's recorded host ops: `(op, a, b, result, c or the received message)`.
struct Replay {
    ops: Vec<Vec<i64>>,
    at: usize,
    line: usize,
    /// The words of the messages received so far.
    received: Vec<[i64; 3]>,
}

impl Replay {
    fn next(&mut self, asked: [i64; 3]) -> &[i64] {
        let (line, at) = (self.line, self.at);
        let want = self.ops.get(at).unwrap_or_else(|| panic!("line {line}: extra op {asked:?}"));
        assert_eq!(asked, want[..3], "line {line}: op {at}");
        self.at += 1;
        want
    }
}

impl Record for Replay {
    fn record(&mut self, op: Op, [a, b, c]: [i64; 3]) -> i64 {
        let (line, at) = (self.line, self.at);
        let want = self.next([op as i64, a, b]);
        assert_eq!(c, want[4], "line {line}: op {at}'s c");
        want[3]
    }
    fn next_signal(&mut self) -> Option<UiSignal> {
        let want = self.next([Op::Receive as i64, 0, 0]);
        if want[3] != 0 {
            return None;
        }
        let words = [want[4], want[5], want[6]];
        self.received.push(words);
        Some(UiSignal::LoadPercent(self.received.len() as u32 - 1))
    }
    fn handled(&mut self, signal: u32) {
        let words = self.received[signal as usize];
        self.ask(Op::Handle, &words);
    }
    fn only_gaia(&mut self, _: &mut World) -> bool {
        self.ask(Op::OnlyGaia, &[]) != 0
    }
}

/// `build/sc25/ui/driver.cpp`: per call (T `TestScenario`, S `SaveAndTestScenario`, L `LoadSavedGame` of the recorded file,
/// R `Run`), the new host's ops and answers; the driver checked them against the original's calls (cut from 7f5a8b0a).
#[test]
fn golden_ui_game() {
    let world = &mut World::new();
    let mut kinds = std::collections::BTreeMap::new();
    for (k, line) in GOLDEN.lines().enumerate() {
        let (kind, rest) = line.split_at(1);
        // `Run`'s two posts to the pointer thread (its surface, then show) are gone with the thread
        // (the renderer draws the pointer: docs/progress/renderer-simplification-plan.md R4)
        let ops: Vec<Vec<i64>> = rest
            .split('|')
            .skip(1)
            .map(|f| f.split(' ').map(|x| x.parse().unwrap()).collect::<Vec<i64>>())
            .filter(|op| !RETIRED.contains(&op[0]) && unlocked(op))
            .collect();
        let mut h = Replay { ops, at: 0, line: k + 1, received: Vec::new() };
        match kind {
            "T" => test_scenario(&mut h, world),
            "S" => save_and_test_scenario(&mut h, world),
            "L" => {
                let file = DataFile::named(h.ops[0][1].to_string().as_bytes());
                load_saved_game(&mut h, file, &mut released())
            }
            _ => assert_eq!(run(&mut h, crate::sim_world::cell()), 0),
        }
        assert_eq!(h.at, h.ops.len(), "line {}: ops missing", k + 1);
        *kinds.entry(kind.to_string()).or_insert(0) += 1;
    }
    for kind in ["T", "S", "L", "R"] {
        assert!(kinds.get(kind).copied().unwrap_or(0) >= 30, "{kinds:?}");
    }
}

/// The form the recorded lookup of `id` answered.
fn form(ops: &[Vec<i64>], id: i64) -> Option<i64> {
    ops.iter().find(|o| o[0] == Op::Form as i64 && o[1] == id).map(|o| o[3])
}

/// The recorded lookups of the two screens' forms dropped (the screens are asked for by name now), and the push or
/// the swap of `shown`, the form of the screen `id`, as that screen's.
fn by_id(ops: &mut Vec<Vec<i64>>, shown: i64, id: i64) {
    ops.retain(|o| o[0] != Op::Form as i64);
    for o in ops {
        let now = match o[0] {
            x if x == Op::Push as i64 => Op::PushId,
            x if x == Op::Swap as i64 => Op::SwapId,
            _ => continue,
        };
        assert_eq!(o[1], shown);
        (o[0], o[1]) = (now as i64, id);
    }
}

const GOLDEN_MEMBERS: &str = include_str!("../golden_ui_members.txt");

/// `build/sc28/ui/driver.cpp 1 700 golden`: per call (M `LeaveMap`, C `CancelGame`, X `CloseScenarioEditor`, E
/// `EnterScenarioEditor`, L `StartLoadingFromEditor`, B `ShowCivilizationBuilder`, R `RestartGame`) with its arguments,
/// the new host's ops and answers; the driver checked them against the original's calls (cut from 2cac466f).
#[test]
fn golden_ui_members() {
    let world = &mut World::new();
    let mut kinds = std::collections::BTreeMap::new();
    for (k, line) in GOLDEN_MEMBERS.lines().enumerate() {
        let mut fields = line.split('|');
        let head: Vec<&str> = fields.next().unwrap().split(' ').collect();
        let args: Vec<i64> = head[1..4].iter().map(|x| x.parse().unwrap()).collect();
        let mut ops: Vec<Vec<i64>> = fields
            .map(|f| f.split(' ').map(|x| x.parse().unwrap()).collect::<Vec<_>>())
            .filter(|op| unlocked(op))
            .collect();
        let (splash, summary) = (form(&ops, SPLASH), form(&ops, SUMMARY));
        match head[0] {
            // `LeaveMap` took any form: the summary has its own way back, every other form is swapped in as it is
            "M" if args[0] != 0 => {
                let id = if Some(args[0]) == summary { SUMMARY } else { SPLASH };
                by_id(&mut ops, args[0], id);
            }
            "C" => by_id(&mut ops, summary.unwrap_or(0), SUMMARY),
            "L" | "R" => by_id(&mut ops, splash.expect("the loading screen's form"), SPLASH),
            _ => {}
        }
        if matches!(head[0], "M" | "C" | "X" | "R") {
            physics_reset_at_once(&mut ops);
        }
        let mut h = Replay { ops, at: 0, line: k + 1, received: Vec::new() };
        match head[0] {
            "M" => {
                let back = match args[0] {
                    0 => None,
                    form if Some(form) == summary => Some(Back::PostGame),
                    _ => Some(Back::Splash),
                };
                leave_map(&mut h, back, args[1] != 0, &mut released())
            }
            "C" => cancel_game(&mut h, &mut released()),
            "X" => close_scenario_editor(&mut h, &mut released()),
            "E" => enter_scenario_editor(&mut h, args[0] != 0, &mut released()),
            "L" => start_loading_from_editor(&mut h, world),
            "B" => {
                let request = if args[2] != 0 {
                    BuilderRequest::Player
                } else if args[1] != 0 {
                    // the editor always gives its form; where the record has none, form 1 stands in for it
                    let form = FormKey::from_word(args[0].max(1) as usize).unwrap();
                    for op in h.ops.iter_mut().filter(|op| op[0] == Op::CreateCiv as i64) {
                        op[1] = form.get() as i64;
                    }
                    BuilderRequest::Create(CivSource::Editor(form))
                } else {
                    // without the editor the original was always given the menu's own civilization
                    for op in h.ops.iter_mut().filter(|op| op[0] == Op::CreateCiv as i64) {
                        op[1] = 0;
                    }
                    BuilderRequest::Create(CivSource::Menu)
                };
                show_civilization_builder(&mut h, request, world)
            }
            "R" => restart_game(&mut h, &mut released()),
            kind => panic!("unknown UI replay member {kind}"),
        }
        assert_eq!(h.at, h.ops.len(), "line {}: ops missing", k + 1);
        *kinds.entry(head[0].to_string()).or_insert(0) += 1;
    }
    for kind in ["M", "C", "X", "E", "L", "B", "R"] {
        assert!(kinds.get(kind).copied().unwrap_or(0) >= 50, "{kinds:?}");
    }
}

#[test]
fn cancel_game_swaps_to_the_summary_by_id_unless_only_gaia_was_recorded() {
    let mut world = released();
    for records in [0, 1, 2] {
        world.command(|world| {
            std::sync::Arc::make_mut(&mut world.stats_history).records.resize(records, Default::default());
        });
        let one = records == 1;
        let mut h = Log::new(|_| 0);
        cancel_game(&mut h, &mut world);
        assert_eq!(h.ops.contains(&(Op::SwapId, SUMMARY, 0)), !one);
        assert_eq!(h.ops.contains(&(Op::Pop, 0, 0)), one);
    }
}

/// A lost server's client is booted with the host's message (none with a lobby open, which is quit).
#[test]
fn a_lost_server_boots_the_client() {
    for lobby in [0, 1] {
        let mut h = Log::new(move |op| match op {
            Op::ServerLost => 1,
            Op::LobbyOpen => lobby,
            _ => 0,
        });
        cancel_game(&mut h, &mut released());
        let boot = h.ops.iter().find(|o| o.0 == Op::BootClient).unwrap();
        assert_eq!(boot.1, if lobby == 1 { 0 } else { 10011 });
        assert_eq!(h.has(Op::QuitFlag), lobby == 1);
    }
}

/// `ShowLagStatus`: the main game form's message only while lagging (the lobby's test comes second, as the C++'s
/// else-if); the lobby's button by the player; nothing on another form.
#[test]
fn lag_status_by_form() {
    use crate::ui_runtime::ui_game::{lag_status, LagStatus};
    assert_eq!(lag_status(true, false, 3, true), LagStatus::WaitingMessage);
    assert_eq!(lag_status(true, false, 3, false), LagStatus::Nothing);
    assert_eq!(lag_status(true, true, 0, false), LagStatus::Nothing);
    assert_eq!(lag_status(false, true, 0, true), LagStatus::HideButton);
    assert_eq!(lag_status(false, true, 2, false), LagStatus::BlinkButton);
    assert_eq!(lag_status(false, false, 2, true), LagStatus::Nothing);
}

#[test]
fn only_active_game_lag_posts_the_localized_waiting_message() {
    let sim_world = &mut ee_sim::World::new();
    use crate::hud::main_game::{Numbered, EE_SCREENS_TEXT_MG_CHAT_LOG};
    use crate::ui_runtime::ui_game::{lag_status, publish_lag_status};

    #[derive(Default)]
    struct Chat(Vec<Vec<u8>>);
    impl Numbered for Chat {
        fn call(&mut self, op: u32, _: u32, _: u32) -> u32 {
            panic!("unexpected control operation {op:#x}")
        }
        fn string(&mut self, id: u32) -> Vec<u8> {
            assert_eq!(id, 30606);
            b"localized waiting text".to_vec()
        }
        fn put_text(&mut self, which: u32, arg: u32, text: &[u8]) {
            assert_eq!((which, arg), (EE_SCREENS_TEXT_MG_CHAT_LOG, 0));
            self.0.push(text.to_vec());
        }
    }
    let mut chat = Chat::default();
    for (game, setup, player, lagging) in
        [(false, false, 2, true), (false, true, 0, true), (false, true, 2, true), (true, false, 2, false)]
    {
        publish_lag_status(&mut chat, lag_status(game, setup, player, lagging), sim_world);
    }
    assert!(chat.0.is_empty());
    publish_lag_status(&mut chat, lag_status(true, false, 2, true), sim_world);
    assert_eq!(chat.0, [b"localized waiting text".to_vec()]);
}

#[test]
fn returning_from_play_waits_for_the_outstanding_tick_before_the_load() {
    let mut timer = [1, 1, 0].into_iter();
    let mut h = Log::new(|op| if op == Op::TimerRunning { timer.next().unwrap() } else { 0 });
    enter_editor_request(&mut h, true, &mut released());
    let shown = [Op::TimerRunning, Op::Sleep, Op::PhysicsPost, Op::OwedTicks, Op::LoadScenDefault];
    let events: Vec<_> = h.ops.iter().filter(|o| shown.contains(&o.0)).map(|&(op, a, _)| (op, a)).collect();
    let poll = (Op::TimerRunning, 0);
    let wait = (Op::Sleep, 1);
    assert_eq!(events, [poll, wait, poll, wait, poll, (Op::OwedTicks, 0), (Op::LoadScenDefault, 0),]);
    h.ops.clear();
    enter_editor_request(&mut h, false, &mut released());
    assert!(!h.has(Op::LoadScenDefault));
}

/// F9 and the cinematic screenshot: the UI thread waits for the graphics thread, which needs the World to draw.
#[test]
fn a_capture_is_waited_for_outside_the_world() {
    let mut passes = 0;
    let mut h = Log::new(move |op| {
        passes += i64::from(op == Op::Quitting);
        i64::from(op == Op::Quitting && passes > 2)
    });
    h.queue = [
        UiSignal::Capture { width: 7, plain: true },
        UiSignal::LoadPercent(1),
        UiSignal::Capture { width: 8, plain: false },
    ]
    .into();
    assert_eq!(run(&mut h, crate::sim_world::cell()), 0);
    let handled: Vec<_> = h.ops.iter().filter(|o| matches!(o.0, Op::TakeCapture | Op::Handle)).collect();
    assert_eq!(handled, [&(Op::TakeCapture, 7, 1), &(Op::Handle, 1, 0), &(Op::TakeCapture, 8, 0)]);
}

/// A game whose physics, network and media threads each need the World once more before they are done.
struct RunningGame {
    owner: &'static crate::sim_world::WorldCell,
    ticking: std::sync::Arc<std::sync::atomic::AtomicBool>,
    joined: Vec<Op>,
}

impl RunningGame {
    fn worker(&self) -> std::thread::JoinHandle<()> {
        let owner = self.owner;
        std::thread::spawn(move || {
            let _gate = crate::sim_world::ready_on_this_thread();
            owner.command(|_| ());
        })
    }

    /// The physics thread's last tick, then its timer stops.
    fn last_tick(&self) {
        let (tick, ticking) = (self.worker(), self.ticking.clone());
        std::thread::spawn(move || {
            tick.join().unwrap();
            ticking.store(false, std::sync::atomic::Ordering::Release);
        });
    }
}

impl Record for RunningGame {
    fn record(&mut self, op: Op, [a, ..]: [i64; 3]) -> i64 {
        match op {
            Op::PhysicsPost => {
                assert_eq!(a, 0x402);
                self.last_tick();
            }
            Op::TimerRunning => {
                return i64::from(self.ticking.load(std::sync::atomic::Ordering::Acquire));
            }
            Op::Sleep => std::thread::sleep(std::time::Duration::from_millis(1)),
            Op::NewServer | Op::NewClient | Op::WaitPreload | Op::LoadScenDefault => {
                self.worker().join().unwrap();
                self.joined.push(op);
            }
            Op::LoadHeader => return 1,
            Op::TakeCapture => self.worker().join().unwrap(), // the graphics thread, which draws the World
            _ => {}
        }
        0
    }
    fn only_gaia(&mut self, _: &mut World) -> bool {
        false
    }
}

/// Loading a save with Shift+F4 while playing hung the game: the UI thread waited for the physics' last tick with the
/// World held, and the tick waited for the World. Each message that stops the running game must let the physics, the
/// network and the media loader finish. The time limit turns a hang into a failure.
#[test]
fn a_message_that_stops_the_game_lets_the_other_threads_finish() {
    // the signals that stop the game, and how often the session and the loader are waited for
    let signals = [
        ("a saved game", UiSignal::LoadSavedGame(DataFile::named(b"1").0), 1), // the load clears the map itself, later
        ("the editor's end", UiSignal::CloseEditor, 2),
        ("the editor", UiSignal::EnterEditor { already_open: true }, 1), // its scenario is read again, on the loader
        ("the game's end", UiSignal::CancelGame, 2),
        ("a restart", UiSignal::Restart, 2),
    ];
    for (what, signal, session_and_loader) in signals {
        let (done, finished) = std::sync::mpsc::channel();
        std::thread::spawn(move || {
            let _gate = crate::sim_world::ready_on_this_thread();
            let owner: &'static _ = Box::leak(Box::new(crate::sim_world::WorldCell::isolated()));
            let ticking = std::sync::Arc::new(std::sync::atomic::AtomicBool::new(true));
            let mut h = RunningGame { owner, ticking, joined: Vec::new() };
            if matches!(signal, UiSignal::EnterEditor { .. }) {
                h.last_tick(); // the sender of this one has posted the stop already
            }
            dispatch_queued(&mut h, signal, &mut ReleasedWorld::new(owner));
            assert!(!h.ticking.load(std::sync::atomic::Ordering::Acquire));
            done.send(h.joined.len()).unwrap();
        });
        let joined = finished
            .recv_timeout(std::time::Duration::from_secs(20))
            .unwrap_or_else(|e| panic!("{what} never finished: {e}"));
        assert_eq!(joined, session_and_loader, "{what}");
    }
}

/// Returning to the editor from a scenario's test hung the game: the reload waited for the media loader inside an edit.
/// It let the gate go for the wait, so the next thread that wanted the World passed the gate and waited for the World
/// itself, the loader waited behind that thread, and the reload never got the gate back. Here another thread asks for
/// the World all the time.
#[test]
fn the_editors_reload_lets_the_loader_and_every_other_thread_have_the_world() {
    use std::sync::atomic::{AtomicBool, Ordering::*};
    let (done, finished) = std::sync::mpsc::channel();
    std::thread::spawn(move || {
        let _gate = crate::sim_world::ready_on_this_thread();
        let owner: &'static crate::sim_world::WorldCell = Box::leak(Box::new(crate::sim_world::WorldCell::isolated()));
        let stop = std::sync::Arc::new(AtomicBool::new(false));
        let busy = std::thread::spawn({
            let stop = stop.clone();
            move || {
                let _gate = crate::sim_world::ready_on_this_thread();
                while !stop.load(Acquire) {
                    owner.command(|_| ());
                }
            }
        });
        let ticking = std::sync::Arc::new(AtomicBool::new(true));
        let mut h = RunningGame { owner, ticking, joined: Vec::new() };
        h.last_tick(); // the request's sender has posted the stop already
        enter_editor_request(&mut h, true, &mut ReleasedWorld::new(owner));
        stop.store(true, Release);
        busy.join().unwrap();
        done.send(h.joined).unwrap();
    });
    let joined = finished.recv_timeout(std::time::Duration::from_secs(20)).expect("the editor's reload never finished");
    assert_eq!(joined, [Op::LoadScenDefault]);
}

/// F9 hung the game for good: the UI thread waited for the picture with the World held, and the graphics thread waited
/// for the World to draw it.
#[test]
fn a_screen_capture_lets_the_graphics_thread_draw_the_world() {
    let (done, finished) = std::sync::mpsc::channel();
    std::thread::spawn(move || {
        let _gate = crate::sim_world::ready_on_this_thread();
        let owner: &'static _ = Box::leak(Box::new(crate::sim_world::WorldCell::isolated()));
        let ticking = std::sync::Arc::new(std::sync::atomic::AtomicBool::new(false));
        let mut h = RunningGame { owner, ticking, joined: Vec::new() };
        dispatch_queued(&mut h, UiSignal::Capture { width: -1, plain: true }, &mut ReleasedWorld::new(owner));
        done.send(()).unwrap();
    });
    finished.recv_timeout(std::time::Duration::from_secs(20)).expect("the capture never finished");
}

/// A game at `CLOCK` whose loader starts as soon as it is asked and brings a save at `SAVED`.
struct Restarted {
    owner: &'static crate::sim_world::WorldCell,
    loader: Option<std::thread::JoinHandle<u32>>,
}

impl Restarted {
    const CLOCK: u32 = 407_073;
    const SAVED: u32 = 307_587;

    fn set_clock(world: &mut World, tick: u32) {
        let clock = world.saved_physics();
        world.install_legacy_physics(ee_sim::units::physics_save::EeUnitsPhysicsSaved {
            current_tick: tick as _,
            ..clock
        });
    }
}

impl Record for Restarted {
    fn record(&mut self, op: Op, _: [i64; 3]) -> i64 {
        if op == Op::PostLoad {
            let owner = self.owner;
            self.loader = Some(std::thread::spawn(move || {
                owner.command(|world| {
                    let found = world.saved_physics().current_tick;
                    Self::set_clock(world, Self::SAVED);
                    found
                })
            }));
        }
        0
    }
    fn only_gaia(&mut self, _: &mut World) -> bool {
        false
    }
    fn reset_physics(&mut self, world: &mut World) {
        world.reset_physics(0, 0);
    }
}

/// One restart in seven lost the save's clock: the reset of the physics was only posted to their thread, and when the
/// loader got the World first, the reset wiped the clock it had just loaded. The computer players, whose next actions
/// are set by that clock, then did nothing for as long as the save was old.
#[test]
fn a_restart_resets_the_clock_before_the_save_is_loaded() {
    let owner: &'static _ = Box::leak(Box::new(crate::sim_world::WorldCell::isolated()));
    owner.command(|world| Restarted::set_clock(world, Restarted::CLOCK));
    let mut h = Restarted { owner, loader: None };
    restart_game(&mut h, &mut ReleasedWorld::new(owner));
    let found = h.loader.take().expect("the save's load").join().unwrap();
    let clock = owner.command(|world| world.saved_physics().current_tick);
    assert_eq!((found, clock), (0, Restarted::SAVED));
}
