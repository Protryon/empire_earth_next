use super::*;

/// The numbers the replays were recorded with. The host is asked by name; only the records keep these.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum Op {
    Pause = 1,
    Resume = 2,
    Lock = 3,
    Unlock = 4,
    HasManager = 5,
    MainForm = 6,
    EditorForm = 7,
    CurrentForm = 8,
    FormById = 9,
    Swap = 10,
    Push = 11,
    Pop = 12,
    PopTo = 13,
    OnStack = 14,
    Visible = 15,
    Redraw = 16,
    StatusValue = 17,
    ResizeGame = 18,
    ResizeMenu = 19,
    ScreenActive = 20,
    PostLoadGame = 21,
    ShowEpochName = 22,
    BackgroundMedia = 23,
    SetQuitting = 25,
    ProcessEvent = 27,
    GfxPostPause = 28,
    GfxPaused = 29,
    Sleep = 30,
    GfxPostResume = 31,
    QuickLoad = 32,
    LoadingText = 33,
    SaveAndTest = 34,
    LoadFromEditor = 41,
    TestScenario = 42,
    RefreshGroup = 43,
    ErrorHasCallback = 44,
    ErrorCallback = 45,
    DeleteForm = 46,
    DeleteErrorData = 47,
    ShowChat = 48,
    ChatType = 49,
    LogChat = 50,
    DeleteChat = 51,
    ShowInformation = 59,
    DialogLog = 60,
    DeleteDialog = 61,
    HostGone = 62,
    UpdateIconBar = 63,
    ChangeRasterizer = 64,
    Information = 65,
    CivBuilder = 66,
    HideMessages = 68,
    SelectTab = 69,
    SavedGroup = 71,
    Lobby = 75,
    Lag = 76,
    QueueDone = 77,
    ScreenRequest = 78,
    CurrentFormIs = 79,
    SwapId = 80,
    PushId = 81,
    VisibleId = 82,
    StatusValueId = 83,
}

/// A host that knows the calls by the records' numbers.
pub(crate) trait RecordHost {
    fn record(&mut self, op: Op, args: [i64; 3]) -> i64;
    fn chat(&mut self, _key: usize) -> Option<ChatLogEntry> {
        None
    }
    fn shown(&mut self, _line: &ChatLogEntry) {}
    fn logged(&mut self, _line: ChatLogEntry) {}

    /// `record` with the arguments the call has, the others 0.
    fn ask(&mut self, op: Op, args: &[i64]) -> i64 {
        let mut all = [0; 3];
        all[..args.len()].copy_from_slice(args);
        self.record(op, all)
    }
}

fn word(form: Option<FormKey>) -> i64 {
    FormKey::word(form) as i64
}

impl<R: RecordHost> MessageHost for R {
    fn lock(&mut self, lock: UiLock) {
        self.ask(Op::Lock, &[lock as i64]);
    }
    fn unlock(&mut self, lock: UiLock) {
        self.ask(Op::Unlock, &[lock as i64]);
    }
    fn pause_graphics(&mut self) {
        self.ask(Op::Pause, &[]);
    }
    fn resume_graphics(&mut self) {
        self.ask(Op::Resume, &[]);
    }
    fn post_graphics_pause(&mut self) -> bool {
        self.ask(Op::GfxPostPause, &[]) != 0
    }
    fn post_graphics_resume(&mut self) {
        self.ask(Op::GfxPostResume, &[]);
    }
    fn graphics_paused(&mut self) -> bool {
        self.ask(Op::GfxPaused, &[]) != 0
    }
    fn sleep(&mut self) {
        self.ask(Op::Sleep, &[]);
    }
    fn change_rasterizer(&mut self, rasterizer: i32, screen: i32, _: &mut World) {
        self.ask(Op::ChangeRasterizer, &[rasterizer.into(), screen.into()]);
    }
    fn has_manager(&mut self) -> bool {
        self.ask(Op::HasManager, &[]) != 0
    }
    fn has_main_form(&mut self) -> bool {
        self.ask(Op::MainForm, &[]) != 0
    }
    fn has_editor_form(&mut self) -> bool {
        self.ask(Op::EditorForm, &[]) != 0
    }
    /// Recorded as the form's lookup, then its visibility.
    fn main_form_visible(&mut self) -> bool {
        let main = self.ask(Op::MainForm, &[]);
        self.ask(Op::Visible, &[main]) != 0
    }
    fn current_form_is(&mut self, id: u32) -> bool {
        self.ask(Op::CurrentFormIs, &[id.into()]) != 0
    }
    fn screen_visible(&mut self, id: u32) -> bool {
        self.ask(Op::VisibleId, &[id.into()]) != 0
    }
    fn swap_screen(&mut self, id: u32, _: &mut World) {
        self.ask(Op::SwapId, &[id.into()]);
    }
    fn push_screen(&mut self, id: u32, _: &mut World) {
        self.ask(Op::PushId, &[id.into()]);
    }
    fn run_screen_request(&mut self, _: &mut World) {
        self.ask(Op::ScreenRequest, &[]);
    }
    fn swap_form(&mut self, form: Option<FormKey>, _: &mut World) {
        self.ask(Op::Swap, &[word(form)]);
    }
    fn push_form(&mut self, form: Option<FormKey>, _: &mut World) {
        self.ask(Op::Push, &[word(form)]);
    }
    fn pop(&mut self, _: &mut World) {
        self.ask(Op::Pop, &[]);
    }
    fn pop_to(&mut self, form: FormKey, _: &mut World) {
        self.ask(Op::PopTo, &[word(Some(form))]);
    }
    fn on_stack(&mut self, form: Option<FormKey>) -> bool {
        self.ask(Op::OnStack, &[word(form)]) != 0
    }
    fn delete_form(&mut self, form: FormKey, _: &mut World) {
        self.ask(Op::DeleteForm, &[word(Some(form))]);
    }
    fn redraw(&mut self) {
        self.ask(Op::Redraw, &[]);
    }
    fn resize_to_game(&mut self, _: &mut World) {
        self.ask(Op::ResizeGame, &[]);
    }
    fn resize_to_menu(&mut self, _: &mut World) {
        self.ask(Op::ResizeMenu, &[]);
    }
    fn activate_game_screen(&mut self, _: &mut World) {
        self.ask(Op::ScreenActive, &[]);
    }
    fn set_bar(&mut self, id: u32, bar: u32, value: i32) {
        self.ask(Op::StatusValueId, &[id.into(), bar.into(), value.into()]);
    }
    fn show_loading_text(&mut self, text: i64) {
        self.ask(Op::LoadingText, &[text]);
    }
    fn select_editor_tab(&mut self, tab: u8, page: i64, _: &mut World) {
        self.ask(Op::SelectTab, &[tab.into(), page]);
    }
    fn show_epoch_name(&mut self, _: &mut World) {
        self.ask(Op::ShowEpochName, &[]);
    }
    fn update_background_media(&mut self, _: &mut World) {
        self.ask(Op::BackgroundMedia, &[]);
    }
    fn refresh_group(&mut self) {
        self.ask(Op::RefreshGroup, &[]);
    }
    fn update_icon_bar(&mut self, _: &mut World) {
        self.ask(Op::UpdateIconBar, &[]);
    }
    fn hide_messages(&mut self, _: &mut World) {
        self.ask(Op::HideMessages, &[]);
    }
    fn pause_information(&mut self, paused: bool, _: &mut World) {
        self.ask(Op::Information, &[paused.into()]);
    }
    fn refresh_saved_group(&mut self, control: u32, _: &mut World) {
        self.ask(Op::SavedGroup, &[control.into()]);
    }
    fn show_information(&mut self, key: usize, _: &mut World) {
        self.ask(Op::ShowInformation, &[key as i64]);
    }
    fn log_dialog(&mut self, key: usize) {
        self.ask(Op::DialogLog, &[key as i64]);
    }
    fn delete_dialog(&mut self, key: usize) {
        self.ask(Op::DeleteDialog, &[key as i64]);
    }
    fn has_error_callback(&mut self, key: usize) -> bool {
        self.ask(Op::ErrorHasCallback, &[key as i64]) != 0
    }
    fn call_error_callback(&mut self, key: usize, _: &mut World) {
        self.ask(Op::ErrorCallback, &[key as i64]);
    }
    fn delete_error_data(&mut self, key: usize) {
        self.ask(Op::DeleteErrorData, &[key as i64]);
    }
    fn take_chat(&mut self, key: usize) -> Option<ChatLogEntry> {
        self.chat(key)
    }
    fn show_chat(&mut self, line: &ChatLogEntry) {
        self.shown(line);
    }
    fn log_chat(&mut self, line: ChatLogEntry) {
        self.logged(line);
    }
    fn process_event(&mut self, key: usize, _: &mut World) {
        self.ask(Op::ProcessEvent, &[key as i64]);
    }
    fn quick_load(&mut self, key: usize, _: &mut World) {
        self.ask(Op::QuickLoad, &[key as i64]);
    }
    fn quit(&mut self) {
        self.ask(Op::SetQuitting, &[]);
    }
    fn queue_done(&mut self) {
        self.ask(Op::QueueDone, &[]);
    }
    fn post_load(&mut self) {
        self.ask(Op::PostLoadGame, &[]);
    }
    fn save_and_test_scenario(&mut self, _: &mut World) {
        self.ask(Op::SaveAndTest, &[]);
    }
    fn test_scenario(&mut self, _: &mut World) {
        self.ask(Op::TestScenario, &[]);
    }
    fn load_from_editor(&mut self, _: &mut World) {
        self.ask(Op::LoadFromEditor, &[]);
    }
    fn host_gone(&mut self, _: &mut World) {
        self.ask(Op::HostGone, &[]);
    }
    fn show_civilization_builder(&mut self, request: BuilderRequest, _: &mut World) {
        let args = match request {
            BuilderRequest::Player => [0, 0, 1],
            BuilderRequest::Civilization { civ, editor } => [civ as i64, editor.into(), 0],
        };
        self.ask(Op::CivBuilder, &args);
    }
    fn update_lobby(&mut self, update: LobbyUpdate, _: &mut World) {
        let args = match update {
            LobbyUpdate::Player { slot, flags } => [0, slot.into(), flags.into()],
            LobbyUpdate::Options => [1, 0, 0],
            LobbyUpdate::TransferProgress { slot, progress } => [2, slot.into(), progress.into()],
            LobbyUpdate::Form => [3, 0, 0],
        };
        self.ask(Op::Lobby, &args);
    }
    fn show_lag_status(&mut self, player: u32, lagging: bool, _: &mut World) {
        self.ask(Op::Lag, &[player.into(), lagging.into()]);
    }
}

/// The host's recorded ops of one golden line: each `(op, a, b, c)` must come in order, answered with its result.
struct Replay {
    ops: Vec<[i64; 5]>,
    at: usize,
    line: usize,
    chat_key: Option<i64>,
}

/// A recorded call's words as wide as the original read them, which its typed call is now. An event's entity was
/// never read and is not carried.
fn typed([op, a, b, c]: [i64; 4]) -> [i64; 4] {
    let is = |of: Op| op == of as i64;
    let [a, b, c] = if is(Op::ChangeRasterizer) {
        [i64::from(a as i32), i64::from(b as i32), c]
    } else if is(Op::StatusValueId) {
        [a, i64::from(b as u32), i64::from(c as i32)]
    } else if is(Op::SelectTab) {
        [i64::from(a as u8), b, c]
    } else if is(Op::SavedGroup) {
        [i64::from(a as u32), b, c]
    } else if is(Op::CivBuilder) {
        [a, i64::from(b as u8 != 0), c]
    } else if is(Op::Lobby) && a == 0 {
        [a, i64::from(b as i32), i64::from(c as i32)]
    } else if is(Op::ProcessEvent) {
        [a, 0, c]
    } else {
        [a, b, c]
    };
    [op, a, b, c]
}

impl RecordHost for Replay {
    fn record(&mut self, op: Op, [a, b, c]: [i64; 3]) -> i64 {
        let [o, x, y, z, answer] =
            self.ops.get(self.at).copied().unwrap_or_else(|| panic!("line {}: extra op {op:?}", self.line));
        assert_eq!([op as i64, a, b, c], typed([o, x, y, z]), "line {}: op {}", self.line, self.at);
        self.at += 1;
        answer
    }

    fn chat(&mut self, key: usize) -> Option<ChatLogEntry> {
        // Delivery now owns one line. Recover its type and verify the
        // matching delete. Keep lock, display, unlock and log in order.
        let key = key as i64;
        assert!(self.chat_key.replace(key).is_none());
        if self.at == self.ops.len() {
            return None;
        }
        let [op, entry, b, c, kind] = self.ops.remove(self.at + 3);
        assert_eq!([op, entry, b, c], [Op::ChatType as i64, key, 0, 0], "line {}", self.line);
        assert_eq!(self.ops.pop(), Some([Op::DeleteChat as i64, key, 0, 0, 0]), "line {}", self.line);
        Some(ChatLogEntry { kind: kind.try_into().unwrap(), ..Default::default() })
    }

    fn shown(&mut self, _: &ChatLogEntry) {
        self.ask(Op::ShowChat, &[self.chat_key.unwrap()]);
    }

    fn logged(&mut self, _: ChatLogEntry) {
        self.ask(Op::LogChat, &[self.chat_key.unwrap()]);
    }
}

fn ops(fields: &[&str]) -> Vec<[i64; 5]> {
    fields
        .iter()
        .map(|f| {
            let v: Vec<i64> = f.split(' ').map(|x| x.parse().unwrap()).collect();
            [v[0], v[1], v[2], v[3], v[4]]
        })
        .collect()
}

const GOLDEN: &str = include_str!("../golden_ui_thread.txt");

/// 0x407's recorded compares of the current form with the lobby's, the single player load screen's and the scenario
/// intro's forms (`CURRENT_FORM`, then `FORM_BY_ID` of each until one matched) as the switch asks them now: each form
/// by its id (`CURRENT_FORM_IS`, answered with the recorded comparison), the scenario intro being a screen of the
/// screen stack, no form.
fn current_form_compares(recorded: Vec<[i64; 5]>) -> Vec<[i64; 5]> {
    let mut current = None;
    recorded
        .into_iter()
        .filter_map(|o| match o {
            [op, ..] if op == Op::CurrentForm as i64 && current.is_none() => {
                current = Some(o[4]);
                None
            }
            [op, id, _, _, form] if op == Op::FormById as i64 && matches!(id, 26 | 13 | 19) => {
                Some([Op::CurrentFormIs as i64, id, 0, 0, (current == Some(form)) as i64])
            }
            o => Some(o),
        })
        .collect()
}

/// The recorded ops on the loading screen's form (`FORM_BY_ID 23`, then the op on the form it answered: 0x407's swap or
/// push, 0x443's visible test and bar value, 0x40a's compare with the current form and bar value) as the switch asks
/// them now: by the form's id (`SWAP_ID`, `PUSH_ID`, `VISIBLE_ID`, `STATUS_VALUE_ID`, `CURRENT_FORM_IS`), answered as
/// recorded; the loading screen is a screen of the screen stack, no form.
fn splash_by_id(recorded: Vec<[i64; 5]>) -> Vec<[i64; 5]> {
    const SPLASH: i64 = 23;
    let by_id = |op: i64| {
        [
            (Op::Swap, Op::SwapId),
            (Op::Push, Op::PushId),
            (Op::Visible, Op::VisibleId),
            (Op::StatusValue, Op::StatusValueId),
        ]
        .into_iter()
        .find_map(|(form, id)| (form as i64 == op).then_some(id))
    };
    let is_splash = |o: &[i64; 5]| o[0] == Op::FormById as i64 && o[1] == SPLASH;
    let mut out: Vec<[i64; 5]> = Vec::new();
    let mut splash = None;
    for o in recorded {
        if is_splash(&o) {
            // 0x40a: the current form compared with the loading screen's
            if let Some(&[op, .., current]) = out.last() {
                if op == Op::CurrentForm as i64 {
                    out.pop();
                    out.push([Op::CurrentFormIs as i64, SPLASH, 0, 0, (current == o[4]) as i64]);
                    continue;
                }
            }
            splash = Some(o[4]);
            continue;
        }
        match (splash.take(), by_id(o[0])) {
            (Some(form), Some(op)) if o[1] == form => out.push([op as i64, SPLASH, o[2], o[3], o[4]]),
            (Some(form), _) => panic!("the loading screen's form {form} not used by {o:?}"),
            (None, _) => out.push(o),
        }
    }
    out
}

/// Messages the original answered and nothing posts: the updating flag, the queue's end alone, the message of the day,
/// the server picker.
const RETIRED: [u32; 4] = [0x402, 0x431, 0x440, 0x441];

/// The screen capture's recorded ops (35 the graphics values reset, 36 the capture itself, 37 the values posted again,
/// 16 the redraw) as `take_capture` makes them now.
fn capture_as_recorded(recorded: &[[i64; 5]], capture: i64, plain: bool) {
    let mut fake = crate::ui_host::game_cpp::Fake::default();
    fake.answer("uim_capture_event", &[1]).answer("uim_capture_width", &[-1]);
    crate::ui_runtime::ui_message_calls::take_capture(&mut fake, capture as usize, plain);
    let calls = fake.calls();
    let made: Vec<[i64; 5]> = calls
        .lines()
        .filter_map(|call| match call.split_once('(').unwrap().0 {
            "uim_reset_gfx_values" => Some([35, 0, 0, 0, 0]),
            "uim_capture_post" => Some([36, capture, 0, 0, 0]),
            "uim_post_gfx_all" => Some([37, 0, 0, 0, 0]),
            "request_redraw" => Some([16, 0, 0, 0, 0]),
            _ => None,
        })
        .collect();
    assert_eq!(made, recorded);
}

/// `build/sc22/ui/driver.cpp 1 3000 golden`: per message, the new host's ops and answers; the driver checked them
/// against the original's calls. The play-movie (0x41c) and movie-done (0x41d) messages' ops were taken out when movies
/// left the game (2026-11-17): nothing posts them, and the thread ignores them. The window events, the `E` lines, are
/// `window_events/tests.rs`'.
#[test]
fn golden_ui_thread() {
    let sim_world = &mut ee_sim::World::new();
    let mut messages = 0;
    for (k, line) in GOLDEN.lines().enumerate().filter(|(_, line)| line.starts_with("M ")) {
        let mut parts = line.split('|');
        let head: Vec<&str> = parts.next().unwrap().split(' ').collect();
        let rest: Vec<&str> = parts.collect();
        // The loop takes these five itself, with the World released (ui_game's replays).
        if matches!(head[1], "1032" | "1040" | "1041" | "1042" | "1064") {
            continue;
        }
        let message: u32 = head[1].parse().unwrap();
        let mut recorded = if RETIRED.contains(&message) { Vec::new() } else { ops(&rest) };
        if head[1] == "1031" {
            recorded = current_form_compares(recorded);
        }
        if matches!(head[1], "1031" | "1034" | "1090" | "1091") {
            recorded = splash_by_id(recorded);
        }
        if message == 0x41b {
            capture_as_recorded(&recorded, head[2].parse().unwrap(), head[3].parse::<i64>().unwrap() > 0);
            messages += 1;
            continue;
        }
        let mut h = Replay { ops: recorded, at: 0, line: k + 1, chat_key: None };
        handle_message(&mut h, message, head[2].parse().unwrap(), head[3].parse().unwrap(), sim_world);
        if head[1] == "1048" {
            assert_eq!(h.chat_key, Some(head[2].parse().unwrap()));
        }
        assert_eq!(h.at, h.ops.len(), "line {}: ops missing", k + 1);
        messages += 1;
    }
    assert!(messages >= 2000);
}

/// Every message the switch handles is in the golden with at least one op.
#[test]
fn golden_reaches_every_message() {
    let mut seen = std::collections::BTreeSet::new();
    for line in GOLDEN.lines().filter(|l| l.starts_with("M ") && l.contains('|')) {
        seen.insert(line.split(' ').nth(1).unwrap().parse::<u32>().unwrap());
    }
    for m in [
        0x12, 0x401, 0x403, 0x404, 0x407, 0x40a, 0x40b, 0x40c, 0x40d, 0x40e, 0x40f, 0x413, 0x414, 0x415, 0x416, 0x417,
        0x418, 0x419, 0x41b, 0x41e, 0x41f, 0x420, 0x421, 0x422, 0x424, 0x426, 0x427, 0x429, 0x430, 0x432, 0x435, 0x436,
        0x437, 0x438, 0x439, 0x442, 0x443,
    ] {
        assert!(seen.contains(&m), "message {m:#x} never in the golden");
    }
}

/// Every op and answer in order; answers from the queue, then 0.
#[derive(Default)]
struct Log(Vec<(Op, i64, i64, i64)>, Vec<i64>);

impl RecordHost for Log {
    fn record(&mut self, op: Op, [a, b, c]: [i64; 3]) -> i64 {
        self.0.push((op, a, b, c));
        if self.1.is_empty() {
            0
        } else {
            self.1.remove(0)
        }
    }
}

#[test]
fn lag_status_falls_through_to_the_splash_bar_and_the_queue() {
    let sim_world = &mut ee_sim::World::new();
    // LAG, LOCK, VISIBLE_ID (1), STATUS_VALUE_ID, UNLOCK, QUEUE_DONE (the loading screen by its id)
    let mut h = Log(Vec::new(), vec![0, 0, 1]);
    handle_message(&mut h, 0x442, 0x1_0003, 0x1_0000_0000, sim_world);
    // (unsigned short) player, (unsigned long) lagging > 0: the high bits are dropped
    assert_eq!(h.0[0], (Op::Lag, 3, 0, 0));
    assert_eq!(h.0[2], (Op::VisibleId, 23, 0, 0));
    assert_eq!(h.0[3], (Op::StatusValueId, 23, 0x1_0017, 0));
    assert_eq!(h.0.last().unwrap().0, Op::QueueDone);
}

#[test]
fn a_model_backed_screens_request_runs_as_the_form_messages_did() {
    let sim_world = &mut ee_sim::World::new();
    // as 0x414 and 0x40d: paused and under the UI's and the read locks; the message carries nothing (the request waits
    // on the screen stack's queue)
    let mut h = Log::default();
    handle_message(&mut h, EE_SCREENS_UI_MSG_SCREEN_REQUEST, 0, 0, sim_world);
    let ops: Vec<(Op, i64)> = h.0.iter().map(|&(op, a, _, _)| (op, a)).collect();
    assert_eq!(
        ops,
        [
            (Op::Pause, 0),
            (Op::Lock, 0),
            (Op::Lock, 1),
            (Op::ScreenRequest, 0),
            (Op::Unlock, 1),
            (Op::Unlock, 0),
            (Op::Resume, 0),
        ]
    );
}

#[test]
fn unknown_messages_do_nothing() {
    let sim_world = &mut ee_sim::World::new();
    for m in [0, 0x400, 0x405, 0x423, 0x444] {
        let mut h = Log::default();
        handle_message(&mut h, m, 1, 2, sim_world);
        assert!(h.0.is_empty(), "{m:#x}");
    }
}
