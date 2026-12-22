use super::*;
use ee_base::fs::FileHandle;

// Operation 55 records elapsed seconds as the original float bits in UI replays.
const UPDATE_CAMERA: u32 = 55;
/// `take_capture`, not an op of the original's.
const TAKE_CAPTURE: u32 = 1000;

// Operation 37 is the original driver's PostLoadGame record.
// The file ops are recorded as ops on the file's number.
impl GameLoader for Replay {
    fn post_load(&mut self, skip_media: bool, clear_world: bool) {
        let sim_world = &mut ee_sim::World::new();
        self.op(37, i64::from(skip_media), i64::from(clear_world), 0, sim_world);
    }
    fn file_op(&mut self, op: u32, file: FileHandle, b: i64, sim_world: &mut ee_sim::World) -> i64 {
        self.op(op, file.raw() as i64, b, 0, sim_world)
    }
    fn take_saved_game(&mut self) -> Option<FileHandle> {
        None
    }
}

impl<F: FnMut(u32, i64, i64, i64) -> i64> GameLoader for Log<F> {
    fn post_load(&mut self, skip_media: bool, clear_world: bool) {
        let sim_world = &mut ee_sim::World::new();
        self.op(37, i64::from(skip_media), i64::from(clear_world), 0, sim_world);
    }
    fn file_op(&mut self, op: u32, file: FileHandle, b: i64, sim_world: &mut ee_sim::World) -> i64 {
        self.op(op, file.raw() as i64, b, 0, sim_world)
    }
    fn take_saved_game(&mut self) -> Option<FileHandle> {
        None
    }
}

// Operations 89 and 90 are the original edit and create calls in the UI replay, and operation 83 its music: 0 kept, 1
// turned off, 2 put back.
impl CivilizationBuilder for Replay {
    fn edit_civilization(&mut self, sim_world: &mut ee_sim::World) {
        self.op(89, 0, 0, 0, sim_world);
    }
    fn create_civilization(&mut self, civ: usize, reload: bool, sim_world: &mut ee_sim::World) {
        self.op(90, civ as i64, i64::from(reload), 0, sim_world);
    }
    fn builder_music(&mut self) -> Vec<u8> {
        self.op(83, 0, 0, 0, &mut ee_sim::World::new());
        b"menu.mp3".to_vec()
    }
    fn set_builder_music(&mut self, music: &[u8]) {
        assert!(music.is_empty() || music == b"menu.mp3");
        self.op(83, if music.is_empty() { 1 } else { 2 }, 0, 0, &mut ee_sim::World::new());
    }
}

fn released() -> ReleasedWorld<'static> {
    ReleasedWorld::new(crate::sim_world::cell())
}

/// The original waited for the media loader under the World's lock. It is waited for before the lock now, because the
/// loader's last media take the World.
fn loader_before_lock(mut ops: Vec<Vec<i64>>) -> Vec<Vec<i64>> {
    let lock = [i64::from(EE_SCREENS_UG_OP_WORLD_LOCK), 1];
    let wait = i64::from(EE_SCREENS_UG_OP_WAIT_PRELOAD);
    let at = ops.windows(2).position(|pair| pair[0][..2] == lock && pair[1][0] == wait).expect("the loader's wait");
    ops.swap(at, at + 1);
    ops
}

/// The loop itself takes the messages that wait for another thread: those that stop the game and the screen capture.
/// The recorded loop handed them on like any other message, so they are replayed as another one.
fn plain_message(op: &mut [i64]) {
    const OTHER: i64 = 0x401;
    let message = match op[0] as u32 {
        EE_SCREENS_UG_OP_RECEIVE if op[3] == 0 => &mut op[4],
        EE_SCREENS_UG_OP_HANDLE => &mut op[1],
        _ => return,
    };
    if [0x408, 0x410, 0x411, 0x412, 0x41b, 0x428].contains(message) {
        *message = OTHER;
    }
}

fn posted([message, first, second]: [i64; 3]) -> Posted {
    Posted { message: message as u32, first: first as _, second: second as _ }
}

/// Every op and an answer from a closure.
struct Log<F: FnMut(u32, i64, i64, i64) -> i64> {
    ops: Vec<(u32, i64, i64)>,
    queue: std::collections::VecDeque<[i64; 3]>,
    answer: F,
}

impl<F: FnMut(u32, i64, i64, i64) -> i64> UiHost for Log<F> {
    fn op(&mut self, op: u32, a: i64, b: i64, c: i64, _sim_world: &mut ee_sim::World) -> i64 {
        self.ops.push((op, a, b));
        (self.answer)(op, a, b, c)
    }
}

impl<F: FnMut(u32, i64, i64, i64) -> i64> UiQueue for Log<F> {
    fn queue_op(&mut self, op: QueueOp, a: i64) -> i64 {
        let op = op as u32;
        self.ops.push((op, a, 0));
        (self.answer)(op, a, 0, 0)
    }
    fn update_camera(&mut self, seconds: f32, sim_world: &mut ee_sim::World) {
        self.op(UPDATE_CAMERA, i64::from(seconds.to_bits()), 0, 0, sim_world);
    }
    fn free_camera(&mut self) -> bool {
        let sim_world = &mut ee_sim::World::new();
        self.op(EE_SCREENS_UG_OP_FREE_CAMERA, 0, 0, 0, sim_world) != 0
    }
    fn update_interface(&mut self, sim_world: &mut ee_sim::World) {
        self.op(EE_SCREENS_UG_OP_UPDATE_INTERFACE, 0, 0, 0, sim_world);
    }
    fn take_capture(&mut self, capture: usize, plain: bool, _: &mut ReleasedWorld<'_>) {
        // as the graphics thread does for the capture's frame: an outer borrow here would panic
        crate::sim_world::cell().command(|_| ());
        self.ops.push((TAKE_CAPTURE, capture as i64, i64::from(plain)));
    }
    fn dispatch(&mut self, m: Posted, sim_world: &mut ee_sim::World) {
        self.op(EE_SCREENS_UG_OP_HANDLE, i64::from(m.message), m.first as i64, m.second as i64, sim_world);
    }
    fn receive(&mut self) -> Option<Posted> {
        self.ops.push((EE_SCREENS_UG_OP_RECEIVE, 0, 0));
        self.queue.pop_front().map(posted)
    }
}

/// Two queued messages handled in order after the queue's unlock; the free camera moved by the elapsed seconds.
#[test]
fn run_handles_the_queue_then_quits() {
    let mut quitting = 0;
    let mut time = 1000;
    let mut h = Log {
        ops: Vec::new(),
        queue: [[0x401, 7, 8], [0x402, 9, 10]].into(),
        answer: move |op, _a, _b, _c| match op {
            EE_SCREENS_UG_OP_QUITTING => {
                quitting += 1;
                (quitting > 2) as i64
            }
            EE_SCREENS_UG_OP_FREE_CAMERA => 1,
            EE_SCREENS_UG_OP_UPDATING => 1,
            EE_SCREENS_UG_OP_TIME => {
                time += 250;
                time
            }
            _ => 0,
        },
    };
    assert_eq!(run(&mut h, crate::sim_world::cell()), 0);
    let handled: Vec<_> = h.ops.iter().filter(|o| o.0 == EE_SCREENS_UG_OP_HANDLE).collect();
    assert_eq!(handled, [&(EE_SCREENS_UG_OP_HANDLE, 0x401, 7), &(EE_SCREENS_UG_OP_HANDLE, 0x402, 9)]);
    let camera = h.ops.iter().find(|o| o.0 == UPDATE_CAMERA).unwrap();
    assert_eq!(f32::from_bits(camera.1 as u32), 0.25);
}

/// An invalid header: only the message, then the file deleted.
#[test]
fn invalid_save_is_reported_and_deleted() {
    let mut h = Log { ops: Vec::new(), queue: Default::default(), answer: |_, _, _, _| 0 };
    load_saved_game(&mut h, FileHandle::from_raw(42), &mut released());
    let ops: Vec<u32> = h.ops.iter().map(|o| o.0).collect();
    assert_eq!(ops, [EE_SCREENS_UG_OP_LOAD_HEADER, EE_SCREENS_UG_OP_INVALID_SAVE, EE_SCREENS_UG_OP_DELETE_FILE]);
}

const GOLDEN: &str = include_str!("../golden_ui_game.txt");
/// The recorded op that posted to the retired pointer thread.
const RETIRED_POINTER_POST: i64 = 44;

/// One golden call's recorded host ops: `(op, a, b, result, c or the received message)`.
struct Replay {
    ops: Vec<Vec<i64>>,
    at: usize,
    line: usize,
}

impl UiHost for Replay {
    fn only_gaia_recorded(&mut self, world: &mut ee_sim::World) -> bool {
        self.op(68, 0, 0, 0, world) != 0
    }

    fn op(&mut self, op: u32, a: i64, b: i64, c: i64, _sim_world: &mut ee_sim::World) -> i64 {
        let (line, at) = (self.line, self.at);
        let want = self.ops.get(at).unwrap_or_else(|| panic!("line {line}: extra op {op}"));
        assert_eq!([op as i64, a, b], want[..3], "line {line}: op {at}");
        assert_eq!(c, want[4], "line {line}: op {at}'s c");
        self.at += 1;
        want[3]
    }
}

impl UiQueue for Replay {
    fn queue_op(&mut self, op: QueueOp, a: i64) -> i64 {
        let op = op as u32;
        self.op(op, a, 0, 0, &mut ee_sim::World::new())
    }
    fn update_camera(&mut self, seconds: f32, sim_world: &mut ee_sim::World) {
        self.op(UPDATE_CAMERA, i64::from(seconds.to_bits()), 0, 0, sim_world);
    }
    fn free_camera(&mut self) -> bool {
        let sim_world = &mut ee_sim::World::new();
        self.op(EE_SCREENS_UG_OP_FREE_CAMERA, 0, 0, 0, sim_world) != 0
    }
    fn update_interface(&mut self, sim_world: &mut ee_sim::World) {
        self.op(EE_SCREENS_UG_OP_UPDATE_INTERFACE, 0, 0, 0, sim_world);
    }
    fn take_capture(&mut self, _: usize, _: bool, _: &mut ReleasedWorld<'_>) {
        unreachable!("no capture in the golden")
    }
    fn dispatch(&mut self, m: Posted, sim_world: &mut ee_sim::World) {
        self.op(EE_SCREENS_UG_OP_HANDLE, i64::from(m.message), m.first as i64, m.second as i64, sim_world);
    }
    fn receive(&mut self) -> Option<Posted> {
        let want = &self.ops[self.at];
        assert_eq!(want[..3], [i64::from(EE_SCREENS_UG_OP_RECEIVE), 0, 0], "line {}: op {}", self.line, self.at);
        self.at += 1;
        (want[3] == 0).then(|| posted([want[4], want[5], want[6]]))
    }
}

/// F9 and the cinematic screenshot: the UI thread waits for the graphics thread, which needs the World to draw.
#[test]
fn a_capture_is_waited_for_outside_the_world() {
    let mut passes = 0;
    let mut h = Log {
        ops: Vec::new(),
        queue: [[0x41b, 7, 1], [0x401, 1, 2], [0x41b, 8, 0]].into(),
        answer: move |op, _a, _b, _c| {
            passes += i64::from(op == EE_SCREENS_UG_OP_QUITTING);
            i64::from(op == EE_SCREENS_UG_OP_QUITTING && passes > 2)
        },
    };
    assert_eq!(run(&mut h, crate::sim_world::cell()), 0);
    let handled: Vec<_> = h.ops.iter().filter(|o| matches!(o.0, TAKE_CAPTURE | EE_SCREENS_UG_OP_HANDLE)).collect();
    assert_eq!(handled, [&(TAKE_CAPTURE, 7, 1), &(EE_SCREENS_UG_OP_HANDLE, 0x401, 1), &(TAKE_CAPTURE, 8, 0)]);
}

/// `build/sc25/ui/driver.cpp`: per call (T `TestScenario`, S `SaveAndTestScenario`, L `LoadSavedGame` of the recorded file,
/// R `Run`), the new host's ops and answers; the driver checked them against the original's calls (cut from 7f5a8b0a).
#[test]
fn golden_ui_game() {
    let sim_world = &mut ee_sim::World::new();
    let mut kinds = std::collections::BTreeMap::new();
    for (k, line) in GOLDEN.lines().enumerate() {
        let (kind, rest) = line.split_at(1);
        // `Run`'s two posts to the pointer thread (op 44: its surface, then show) are gone with the thread
        // (the renderer draws the pointer: docs/progress/renderer-simplification-plan.md R4)
        let mut ops: Vec<Vec<i64>> = rest
            .split('|')
            .skip(1)
            .map(|f| f.split(' ').map(|x| x.parse().unwrap()).collect::<Vec<i64>>())
            .filter(|op| op[0] != RETIRED_POINTER_POST)
            .collect();
        ops.iter_mut().for_each(|op| plain_message(op));
        let mut h = Replay { ops, at: 0, line: k + 1 };
        match kind {
            "T" => test_scenario(&mut h, sim_world),
            "S" => save_and_test_scenario(&mut h, sim_world),
            "L" => {
                let file = FileHandle::from_raw(h.ops[0][1] as usize);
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

/// `StartLoadingFromEditor`'s and `RestartGame`'s recorded ops on the loading screen's form (`FORM 23`, then the push
/// or the swap of the form it answered, `RestartGame`'s `LeaveMap` comparing it with the post-game summary's form
/// first) as they ask now: the push or swap by the form's id (`PUSH_ID`, `SWAP_ID`), no compare (the loading screen
/// is a screen of the screen stack, no form, and never the summary).
fn splash_by_id(recorded: Vec<Vec<i64>>) -> Vec<Vec<i64>> {
    const SPLASH: i64 = EE_SCREENS_UG_FORM_SPLASH;
    let form = |o: &Vec<i64>, id: i64| o[0] == EE_SCREENS_UG_OP_FORM as i64 && o[1] == id;
    let splash = recorded.iter().find(|o| form(o, SPLASH)).map(|o| o[3]).expect("the loading screen's form");
    recorded
        .into_iter()
        .filter(|o| !form(o, SPLASH) && !form(o, EE_SCREENS_UG_FORM_POST_GAME_SUMMARY))
        .map(|o| match o[0] as u32 {
            EE_SCREENS_UG_OP_PUSH if o[1] == splash => vec![EE_SCREENS_UG_OP_PUSH_ID as i64, SPLASH, o[2], o[3], o[4]],
            EE_SCREENS_UG_OP_SWAP if o[1] == splash => vec![EE_SCREENS_UG_OP_SWAP_ID as i64, SPLASH, o[2], o[3], o[4]],
            _ => o,
        })
        .collect()
}

const GOLDEN_MEMBERS: &str = include_str!("../golden_ui_members.txt");

/// `build/sc28/ui/driver.cpp 1 700 golden`: per call (M `LeaveMap`, C `CancelGame`, X `CloseScenarioEditor`, E
/// `EnterScenarioEditor`, L `StartLoadingFromEditor`, B `ShowCivilizationBuilder`, R `RestartGame`) with its arguments,
/// the new host's ops and answers; the driver checked them against the original's calls (cut from 2cac466f).
#[test]
fn golden_ui_members() {
    let sim_world = &mut ee_sim::World::new();
    let mut kinds = std::collections::BTreeMap::new();
    for (k, line) in GOLDEN_MEMBERS.lines().enumerate() {
        let mut fields = line.split('|');
        let head: Vec<&str> = fields.next().unwrap().split(' ').collect();
        let args: Vec<i64> = head[1..4].iter().map(|x| x.parse().unwrap()).collect();
        let mut ops: Vec<Vec<i64>> = fields.map(|f| f.split(' ').map(|x| x.parse().unwrap()).collect()).collect();
        if matches!(head[0], "L" | "R") {
            ops = splash_by_id(ops);
        }
        if head[0] == "C" {
            // The original CancelGame fetched form 25 and compared it with the same form before the
            // one-record test. The destination now travels by id, as the splash does.
            let lookup =
                |o: &Vec<i64>| o[0] == EE_SCREENS_UG_OP_FORM as i64 && o[1] == EE_SCREENS_UG_FORM_POST_GAME_SUMMARY;
            if let Some(summary) = ops.iter().find(|o| lookup(o)).map(|o| o[3]) {
                assert_eq!(ops.iter().filter(|o| lookup(o)).map(|o| o[3]).collect::<Vec<_>>(), [summary, summary]);
                ops.retain(|o| !lookup(o));
                for o in &mut ops {
                    if o[0] == EE_SCREENS_UG_OP_SWAP as i64 {
                        assert_eq!(o[1], summary);
                        o[0] = EE_SCREENS_UG_OP_SWAP_ID as i64;
                        o[1] = EE_SCREENS_UG_FORM_POST_GAME_SUMMARY;
                    }
                }
            }
        }
        if matches!(head[0], "M" | "C" | "X" | "R") {
            ops = loader_before_lock(ops);
        }
        let mut h = Replay { ops, at: 0, line: k + 1 };
        match head[0] {
            "M" => leave_map(&mut h, args[0], args[1] != 0, &mut released()),
            "C" => cancel_game(&mut h, &mut released()),
            "X" => close_scenario_editor(&mut h, &mut released()),
            "E" => enter_scenario_editor(&mut h, args[0] != 0, sim_world),
            "L" => start_loading_from_editor(&mut h, sim_world),
            "B" => show_civilization_builder(&mut h, args[0], args[1] != 0, args[2] != 0, sim_world),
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
        let mut h = Log { ops: Vec::new(), queue: Default::default(), answer: |_, _, _, _| 0 };
        cancel_game(&mut h, &mut world);
        assert!(!h.ops.iter().any(|o| o.0 == EE_SCREENS_UG_OP_FORM || o.0 == EE_SCREENS_UG_OP_SWAP));
        assert_eq!(h.ops.contains(&(EE_SCREENS_UG_OP_SWAP_ID, 25, 0)), !one);
        assert_eq!(h.ops.contains(&(EE_SCREENS_UG_OP_POP, 0, 0)), one);
    }
}

/// A lost server's client is booted with the host's message (none with a lobby open, which is quit).
#[test]
fn a_lost_server_boots_the_client() {
    for lobby in [0, 1] {
        let mut h = Log {
            ops: Vec::new(),
            queue: Default::default(),
            answer: move |op, _a, _b, _c| match op {
                EE_SCREENS_UG_OP_SERVER_LOST => 1,
                EE_SCREENS_UG_OP_LOBBY_OPEN => lobby,
                _ => 0,
            },
        };
        cancel_game(&mut h, &mut released());
        let boot = h.ops.iter().find(|o| o.0 == EE_SCREENS_UG_OP_BOOT_CLIENT).unwrap();
        assert_eq!(boot.1, if lobby == 1 { 0 } else { EE_SCREENS_UG_IDS_HOST_GONE });
        assert_eq!(h.ops.iter().any(|o| o.0 == EE_SCREENS_UG_OP_QUIT_FLAG), lobby == 1);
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
fn returning_from_play_waits_for_the_outstanding_tick_before_locking_the_world() {
    let mut timer = [1, 1, 0].into_iter();
    let mut h = Log {
        ops: Vec::new(),
        queue: Default::default(),
        answer: |op, _, _, _| {
            if op == EE_SCREENS_UG_OP_TIMER_RUNNING {
                timer.next().unwrap()
            } else {
                0
            }
        },
    };
    enter_editor_request(&mut h, true, &mut released());
    let events: Vec<_> = h
        .ops
        .iter()
        .filter_map(|&(op, a, _)| match op {
            EE_SCREENS_UG_OP_TIMER_RUNNING
            | EE_SCREENS_UG_OP_SLEEP
            | EE_SCREENS_UG_OP_PHYSICS_POST
            | EE_SCREENS_UG_OP_OWED_TICKS
            | EE_SCREENS_UG_OP_WORLD_LOCK
            | EE_SCREENS_UG_OP_LOAD_SCENDEFAULT => Some((op, a)),
            _ => None,
        })
        .collect();
    let poll = (EE_SCREENS_UG_OP_TIMER_RUNNING, 0);
    let wait = (EE_SCREENS_UG_OP_SLEEP, 1);
    assert_eq!(
        events,
        [
            poll,
            wait,
            poll,
            wait,
            poll,
            (EE_SCREENS_UG_OP_OWED_TICKS, 0),
            (EE_SCREENS_UG_OP_WORLD_LOCK, 1),
            (EE_SCREENS_UG_OP_LOAD_SCENDEFAULT, 0),
            (EE_SCREENS_UG_OP_WORLD_LOCK, 0)
        ]
    );
    h.ops.clear();
    enter_editor_request(&mut h, false, &mut released());
    assert!(!h.ops.iter().any(|o| o.0 == EE_SCREENS_UG_OP_LOAD_SCENDEFAULT));
}

/// A game whose physics, network and media threads each need the World once more before they are done.
struct RunningGame {
    owner: &'static crate::sim_world::WorldCell,
    ticking: std::sync::Arc<std::sync::atomic::AtomicBool>,
    joined: Vec<QueueOp>,
}

impl RunningGame {
    fn worker(&self) -> std::thread::JoinHandle<()> {
        let owner = self.owner;
        std::thread::spawn(move || owner.command(|_| ()))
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

impl UiHost for RunningGame {
    fn only_gaia_recorded(&mut self, _: &mut ee_sim::World) -> bool {
        false
    }
    fn op(&mut self, _: u32, _: i64, _: i64, _: i64, _: &mut ee_sim::World) -> i64 {
        0
    }
}

impl GameLoader for RunningGame {
    fn post_load(&mut self, _: bool, _: bool) {}
    fn file_op(&mut self, _: u32, _: FileHandle, _: i64, _: &mut ee_sim::World) -> i64 {
        1
    }
    fn take_saved_game(&mut self) -> Option<FileHandle> {
        Some(FileHandle::from_raw(42))
    }
}

impl UiQueue for RunningGame {
    fn queue_op(&mut self, op: QueueOp, a: i64) -> i64 {
        match op {
            QueueOp::PhysicsPost => {
                assert_eq!(a, PHYSICS_STOP);
                self.last_tick();
            }
            QueueOp::TimerRunning => {
                return i64::from(self.ticking.load(std::sync::atomic::Ordering::Acquire));
            }
            QueueOp::Sleep => std::thread::sleep(std::time::Duration::from_millis(1)),
            QueueOp::NewServer | QueueOp::NewClient | QueueOp::WaitPreload => {
                self.worker().join().unwrap();
                self.joined.push(op);
            }
            _ => {}
        }
        0
    }
    fn update_interface(&mut self, _: &mut ee_sim::World) {}
    fn free_camera(&mut self) -> bool {
        false
    }
    fn update_camera(&mut self, _: f32, _: &mut ee_sim::World) {}
    fn receive(&mut self) -> Option<Posted> {
        None
    }
    fn take_capture(&mut self, _: usize, _: bool, _: &mut ReleasedWorld<'_>) {
        self.worker().join().unwrap(); // the graphics thread, which draws the World
    }
    fn dispatch(&mut self, message: Posted, _: &mut ee_sim::World) {
        panic!("message {:#x} would stop the game inside a World edit", message.message);
    }
}

/// Loading a save with Shift+F4 while playing hung the game: the UI thread waited for the physics' last tick with the
/// World held, and the tick waited for the World. Each message that stops the running game must let the physics, the
/// network and the media loader finish. The time limit turns a hang into a failure.
#[test]
fn a_message_that_stops_the_game_lets_the_other_threads_finish() {
    for message in [0x408, 0x410, 0x411, 0x412, 0x428] {
        let (done, finished) = std::sync::mpsc::channel();
        std::thread::spawn(move || {
            let owner: &'static _ = Box::leak(Box::new(crate::sim_world::WorldCell::isolated()));
            let ticking = std::sync::Arc::new(std::sync::atomic::AtomicBool::new(true));
            let mut h = RunningGame { owner, ticking, joined: Vec::new() };
            if message == 0x411 {
                h.last_tick(); // the sender of this one has posted the stop already
            }
            dispatch_queued(&mut h, posted([message, 1, 0]), &mut ReleasedWorld::new(owner));
            assert!(!h.ticking.load(std::sync::atomic::Ordering::Acquire));
            done.send(h.joined.len()).unwrap();
        });
        let joined = finished
            .recv_timeout(std::time::Duration::from_secs(20))
            .unwrap_or_else(|e| panic!("message {message:#x} never finished: {e}"));
        let session_and_loader = match message {
            0x408 => 1, // the load clears the map itself, later, on the loader
            0x411 => 0,
            _ => 2,
        };
        assert_eq!(joined, session_and_loader, "message {message:#x}");
    }
}

/// F9 hung the game for good: the UI thread waited for the picture with the World held, and the graphics thread waited
/// for the World to draw it.
#[test]
fn a_screen_capture_lets_the_graphics_thread_draw_the_world() {
    let (done, finished) = std::sync::mpsc::channel();
    std::thread::spawn(move || {
        let owner: &'static _ = Box::leak(Box::new(crate::sim_world::WorldCell::isolated()));
        let ticking = std::sync::Arc::new(std::sync::atomic::AtomicBool::new(false));
        let mut h = RunningGame { owner, ticking, joined: Vec::new() };
        dispatch_queued(&mut h, posted([0x41b, 1, 1]), &mut ReleasedWorld::new(owner));
        done.send(()).unwrap();
    });
    finished.recv_timeout(std::time::Duration::from_secs(20)).expect("the capture never finished");
}
