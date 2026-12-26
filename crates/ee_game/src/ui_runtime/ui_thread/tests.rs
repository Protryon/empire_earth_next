use super::*;
use crate::civilization::CivSource;
use crate::ui_runtime::game_event::{self, UiEvent};

/// The numbers the replays were recorded with. The host is asked by name; only the records keep these.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum Op {
    Pause = 1,
    Resume = 2,
    HasManager = 5,
    MainForm = 6,
    EditorForm = 7,
    CurrentForm = 8,
    FormById = 9,
    Swap = 10,
    Push = 11,
    Pop = 12,
    PopTo = 13,
    Visible = 15,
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
    ErrorCallback = 45,
    DeleteErrorData = 47,
    ShowChat = 48,
    ChatType = 49,
    LogChat = 50,
    DeleteChat = 51,
    ShowInformation = 59,
    DialogLog = 60,
    DeleteDialog = 61,
    UpdateIconBar = 63,
    ChangeRasterizer = 64,
    Information = 65,
    CivBuilder = 66,
    HideMessages = 68,
    SelectTab = 69,
    SavedGroup = 71,
    Lobby = 75,
    Lag = 76,
    ScreenRequest = 78,
    CurrentFormIs = 79,
    SwapId = 80,
    PushId = 81,
    VisibleId = 82,
    StatusValueId = 83,
    MainScreen = 84,
    HudMode = 85,
    ShowSelection = 86,
    BindDock = 87,
    ShowBackgrounds = 88,
    ClearEditorSelection = 89,
}

/// A host that knows the calls by the records' numbers.
pub(crate) trait RecordHost {
    fn record(&mut self, op: Op, args: [i64; 3]) -> i64;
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
    /// The original asked and slept a millisecond in turns.
    fn wait_graphics_paused(&mut self, paused: bool) {
        while (self.ask(Op::GfxPaused, &[]) != 0) != paused {
            self.ask(Op::Sleep, &[]);
        }
    }
    fn change_rasterizer(&mut self, _: &mut World) {
        self.ask(Op::ChangeRasterizer, &[]);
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
    fn current_form_is(&mut self, screen: ScreenId) -> bool {
        self.ask(Op::CurrentFormIs, &[screen.number().into()]) != 0
    }
    fn screen_visible(&mut self, screen: ScreenId) -> bool {
        self.ask(Op::VisibleId, &[screen.number().into()]) != 0
    }
    fn swap_screen(&mut self, screen: ScreenId, _: &mut World) {
        self.ask(Op::SwapId, &[screen.number().into()]);
    }
    fn push_screen(&mut self, screen: ScreenId, _: &mut World) {
        self.ask(Op::PushId, &[screen.number().into()]);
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
    fn show_main_screen(&mut self, game: bool, _: &mut World) {
        self.ask(Op::MainScreen, &[game.into()]);
    }
    fn set_hud_mode(&mut self, mode: MouseMode, cursor_locked: Option<bool>, _: &mut World) {
        self.ask(Op::HudMode, &[mode as i64, cursor_locked.map_or(-1, i64::from)]);
    }
    fn show_backgrounds(&mut self, show: bool, _: &mut World) {
        self.ask(Op::ShowBackgrounds, &[show.into()]);
    }
    fn clear_editor_selection(&mut self, _: &mut World) {
        self.ask(Op::ClearEditorSelection, &[]);
    }
    fn show_selection(&mut self, _: &mut World) {
        self.ask(Op::ShowSelection, &[]);
    }
    fn bind_dock(&mut self, dock: Option<ee_sim::ids::ClassId>) {
        self.ask(Op::BindDock, &[dock.map_or(-1, |class| class.raw().into())]);
    }
    fn pop(&mut self, _: &mut World) {
        self.ask(Op::Pop, &[]);
    }
    fn pop_to(&mut self, form: FormKey, _: &mut World) {
        self.ask(Op::PopTo, &[word(Some(form))]);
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
    fn set_bar(&mut self, bar: Control, value: i32) {
        self.ask(Op::StatusValueId, &[ScreenId::Splash.number().into(), bar.number().into(), value.into()]);
    }
    fn show_loading_text(&mut self, text: u32) {
        self.ask(Op::LoadingText, &[text.into()]);
    }
    fn select_editor_tab(&mut self, tab: u8, page: i32, _: &mut World) {
        self.ask(Op::SelectTab, &[tab.into(), page.into()]);
    }
    fn show_epoch_name(&mut self, _: &mut World) {
        self.ask(Op::ShowEpochName, &[]);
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
    fn refresh_saved_group(&mut self, group: i64, _: &mut World) {
        self.ask(Op::SavedGroup, &[(group.wrapping_add(0xd3) as u32).into()]);
    }
    fn show_information(&mut self, key: usize, _: &QueuedDialog, _: &mut World) {
        self.ask(Op::ShowInformation, &[key as i64]);
    }
    fn log_dialog(&mut self, _: &QueuedDialog) {
        self.ask(Op::DialogLog, &[]);
    }
    fn run_answer(&mut self, _: Answer, _: &mut World) {
        self.ask(Op::ErrorCallback, &[]);
    }
    fn show_chat(&mut self, line: &ChatLogEntry) {
        self.shown(line);
    }
    fn log_chat(&mut self, line: ChatLogEntry) {
        self.logged(line);
    }
    fn process_event(&mut self, _: &UiEvent, _: &mut World) {
        self.ask(Op::ProcessEvent, &[]);
    }
    fn quick_load(&mut self, _: &mut World) {
        self.ask(Op::QuickLoad, &[]);
    }
    fn quit(&mut self) {
        self.ask(Op::SetQuitting, &[]);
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
    fn show_civilization_builder(&mut self, request: BuilderRequest, _: &mut World) {
        let args = match request {
            BuilderRequest::Player => [0, 0, 1],
            BuilderRequest::Create(CivSource::Editor(form)) => [form.get() as i64, 1, 0],
            BuilderRequest::Create(_) => [0, 0, 0],
        };
        self.ask(Op::CivBuilder, &args);
    }
    fn update_lobby(&mut self, update: LobbyUpdate, _: &mut World) {
        let args = match update {
            LobbyUpdate::Player { seat, field } => {
                [0, seat.raw().into(), field.map_or(WHOLE_ROW, |field| field as i64)]
            }
            LobbyUpdate::Options => [1, 0, 0],
            LobbyUpdate::Form => [3, 0, 0],
            LobbyUpdate::Client(..) => unreachable!("no recorded signal is a client's"),
        };
        self.ask(Op::Lobby, &args);
    }
    fn show_lag_status(&mut self, player: u32, lagging: bool, _: &mut World) {
        self.ask(Op::Lag, &[player.into(), lagging.into()]);
    }
}

/// The seat for a recorded lobby slot. The driver made up most of the numbers; their low bits tell the messages apart.
fn seat_of(recorded: i64) -> ee_sim::ids::LobbySeat {
    ee_sim::ids::LobbySeat::from_index((recorded & 15) as usize).expect("four bits")
}

/// The recorded number of a lobby slot's whole row (the original posted no other number past the values').
const WHOLE_ROW: i64 = 8;

/// The host's recorded ops of one golden line: each `(op, a, b, c)` must come in order, answered with its result.
struct Replay {
    ops: Vec<[i64; 5]>,
    at: usize,
    line: usize,
}

/// A recorded call's words as its typed call has them now: as wide as the poster of the signal gave them, and none
/// for what the signal carries itself.
fn typed([op, a, b, c]: [i64; 4]) -> [i64; 4] {
    let is = |of: Op| op == of as i64;
    let carried = [
        Op::ChangeRasterizer,
        Op::DialogLog,
        Op::ErrorCallback,
        Op::ProcessEvent,
        Op::QuickLoad,
        Op::ShowChat,
        Op::LogChat,
    ];
    let [a, b, c] = if carried.into_iter().any(is) {
        [0; 3]
    } else if is(Op::StatusValueId) {
        [a, i64::from(b as u32), i64::from(c as i32)]
    } else if is(Op::LoadingText) {
        [i64::from(a as u32), b, c]
    } else if is(Op::SelectTab) {
        [i64::from(a as u8), i64::from(b as i32), c]
    } else if is(Op::SavedGroup) {
        [i64::from(a as u32), b, c]
    } else if is(Op::CivBuilder) {
        // without the editor it was always the menu's own civilization
        let editor = b as u8 != 0;
        [if editor { a } else { 0 }, editor.into(), c]
    } else if is(Op::Lobby) && a == 0 {
        [a, seat_of(b).raw().into(), SlotField::from_number(c).map_or(WHOLE_ROW, |field| field as i64)]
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

    fn shown(&mut self, _: &ChatLogEntry) {
        self.ask(Op::ShowChat, &[]);
    }

    fn logged(&mut self, _: ChatLogEntry) {
        self.ask(Op::LogChat, &[]);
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

/// The recorded message as the signal it is now. None: nothing posts it (the updating flag, the message of the day,
/// the server picker, the movies, the lobby's transfer progress, the epoch's
/// background), or the loop takes it.
fn signal(message: u32, p1: i64, p2: i64, recorded: &[[i64; 5]]) -> Option<UiSignal> {
    let form = FormKey::from_word(p1 as usize);
    let key = p1 as usize;
    Some(match message {
        0x12 | 0x401 => UiSignal::Quit,
        0x404 => UiSignal::ShowEpochName,
        0x407 => UiSignal::StartLoading,
        0x40a => UiSignal::LoadPercent(p1 as u32),
        0x40b => UiSignal::LoadingText(p1 as u32),
        0x40c => UiSignal::QuickLoad,
        0x40d => UiSignal::OpenForm(form),
        0x40e => UiSignal::Event(UiEvent::new(Nothing)),
        0x40f => UiSignal::SaveAndTest,
        0x413 => UiSignal::LoadFromEditor,
        0x414 => UiSignal::PushForm(form),
        0x415 => UiSignal::TestScenario,
        0x416 => UiSignal::RefreshGroup,
        0x417 => UiSignal::Answer(Answer::Handler(|_| {}, Vec::new())),
        0x418 => {
            let kind = recorded.iter().find(|op| op[0] == CHAT_KIND).map_or(0, |op| op[4]);
            UiSignal::Chat(ChatLogEntry { kind: ChatKind::from_number(kind as u32), ..Default::default() })
        }
        0x419 => UiSignal::CloseForm(form),
        0x41e => UiSignal::ChangeRasterizer,
        0x41f => UiSignal::CivilizationBuilder(BuilderRequest::Player),
        0x420 => UiSignal::CivilizationBuilder(BuilderRequest::Create(if p2 as u8 != 0 {
            CivSource::Editor(form?)
        } else {
            CivSource::Menu
        })),
        0x421 => UiSignal::SelectTab { tab: p1 as u8, page: p2 as i32 },
        0x422 => {
            let message = std::sync::Arc::new(ee_sim::scenario::elements::EESMDialogMessage::new());
            UiSignal::Dialog { key, dialog: QueuedDialog { message, worker: Default::default() } }
        }
        0x424 => UiSignal::IconBar,
        0x426 => UiSignal::HostMigrated,
        0x427 => UiSignal::PauseInformation(p1 as u32 != 0),
        0x429 => UiSignal::DisplayChanged,
        0x430 => UiSignal::LoadErrorDismissed,
        0x431 => UiSignal::QueueDone(std::sync::mpsc::channel().0),
        0x432 => UiSignal::HideMessages,
        0x435 => UiSignal::SavedGroup(p1),
        0x436 => UiSignal::Lobby(LobbyUpdate::Player { seat: seat_of(p1), field: SlotField::from_number(p2) }),
        0x437 => UiSignal::Lobby(LobbyUpdate::Options),
        0x438 => UiSignal::Lobby(LobbyUpdate::Form),
        0x442 => UiSignal::LagStatus { lag: p1 as u16, active: p2 as u32 != 0 },
        0x443 => UiSignal::PlayerLoadPercent { player: p1 as u32, percent: p2 as u32 },
        _ => return None,
    })
}

#[derive(Debug)]
struct Nothing;

impl game_event::Event for Nothing {
    fn process(&self, _: Option<FormKey>, _: Option<crate::input::hotkeyobj::HotKey>, _: &mut World) {}
}

/// The recorded ops that read a chat line's kind and freed the line, a dialog and an answer: the signal has them.
const CHAT_KIND: i64 = 49;
const FREED: [i64; 4] = [CHAT_KIND, 51, 61, 47];
/// The recorded ops of a message box's closing: whether it was still on the stack (then nothing else was done),
/// whether it had an answer, and the form deleted. Its form is gone, and it posts only an answer it has.
const BOX_ON_STACK: i64 = 14;
const BOX_ANSWERED: i64 = 44;
const BOX_DELETED: i64 = 46;
/// The host that had gone (a 0x430 with a second word) was never told by any poster of the original either.
const HOST_GONE: i64 = 62;

/// The recorded op that woke whoever waited for the queue's end. The signal answers its poster itself now; a lag or a
/// percentage, which woke it too, no longer does.
const QUEUE_DONE: i64 = 77;

/// Whether the recorded ops are of a message that is still posted.
fn still_posted(message: u32, recorded: &[[i64; 5]]) -> bool {
    match message {
        0x417 => {
            let answered = |op: i64, answer: bool| recorded.iter().any(|o| o[0] == op && (o[4] != 0) == answer);
            answered(BOX_ON_STACK, false) && answered(BOX_ANSWERED, true)
        }
        0x430 => !recorded.iter().any(|o| o[0] == HOST_GONE),
        _ => true,
    }
}

/// The lag's bar as wide as the lag: its poster has 16 bits, and an on or off for the value.
fn lag_as_posted(recorded: &mut [[i64; 5]]) {
    for op in recorded.iter_mut().filter(|op| op[0] == Op::StatusValueId as i64) {
        let splash = i64::from(Control::PlayerBar(0).number());
        op[2] = i64::from((op[2] - splash) as u16) + splash;
        op[3] = i64::from(op[3] as u32 != 0);
    }
}

/// The screen capture's recorded ops (35 the graphics values reset, 36 the capture itself, 37 the values posted again)
/// as `take_capture` makes them now, without the redraw (16).
fn capture_as_recorded(recorded: &[[i64; 5]], capture: i64, plain: bool) {
    let mut fake = crate::ui_host::game_cpp::Fake::default();
    crate::ui_runtime::ui_message_calls::take_capture(&mut fake, capture as i32, plain, crate::sim_world::cell());
    let calls = fake.calls();
    let made: Vec<[i64; 5]> = calls
        .lines()
        .filter_map(|call| match call.split_once('(').unwrap().0 {
            "uim_reset_gfx_values" => Some([35, 0, 0, 0, 0]),
            "uim_save_screenshot" => Some([36, capture, 0, 0, 0]),
            "uim_post_gfx_all" => Some([37, 0, 0, 0, 0]),
            _ => None,
        })
        .collect();
    let recorded: Vec<[i64; 5]> = recorded.iter().copied().filter(|op| op[0] != 16).collect();
    assert_eq!(made, recorded);
}

/// `build/sc22/ui/driver.cpp 1 3000 golden`: per message, the new host's ops and answers; the driver checked them
/// against the original's calls. The play-movie (0x41c) and movie-done (0x41d) messages' ops were taken out when movies
/// left the game (2026-11-17), and the lobby's transfer progress (0x439) with the engine's file transfer: nothing posts
/// them. The 60 recorded messages for the epoch's background (0x403) are passed over: the HUD draws its own, and nothing
/// posts the message, which was never saved or sent. The window
/// events, the `E` lines, are `window_events/tests.rs`'.
#[test]
fn golden_ui_thread() {
    let sim_world = &mut ee_sim::World::new();
    let mut messages = 0;
    let mut handled = std::collections::BTreeSet::new();
    for (k, line) in GOLDEN.lines().enumerate().filter(|(_, line)| line.starts_with("M ")) {
        let mut parts = line.split('|');
        let head: Vec<&str> = parts.next().unwrap().split(' ').collect();
        let rest: Vec<&str> = parts.collect();
        // The loop takes these five itself, with the World released (ui_game's replays).
        if matches!(head[1], "1032" | "1040" | "1041" | "1042" | "1064") {
            continue;
        }
        let message: u32 = head[1].parse().unwrap();
        let [p1, p2] = [2, 3].map(|at| head[at].parse::<i64>().unwrap());
        let mut recorded = ops(&rest);
        if head[1] == "1031" {
            recorded = current_form_compares(recorded);
        }
        if matches!(head[1], "1031" | "1034" | "1090" | "1091") {
            recorded = splash_by_id(recorded);
        }
        if message == 0x41b {
            capture_as_recorded(&recorded, p1, p2 > 0);
            messages += 1;
            continue;
        }
        if !still_posted(message, &recorded) {
            continue;
        }
        let Some(signal) = signal(message, p1, p2, &recorded) else { continue };
        recorded.retain(|op| !FREED.contains(&op[0]) && ![BOX_ON_STACK, BOX_ANSWERED, BOX_DELETED].contains(&op[0]));
        // The locks are gone (3 and 4): the forms belong to one thread, and a signal is handled with the World in
        // hand. So is the request for a redraw (16): every frame draws the whole interface.
        recorded.retain(|op| !matches!(op[0], 3 | 4 | 16));
        if message == 0x442 {
            lag_as_posted(&mut recorded);
        }
        if matches!(message, 0x431 | 0x442 | 0x443) {
            assert_eq!(recorded.pop().map(|op| op[0]), Some(QUEUE_DONE), "line {}", k + 1);
        }
        let mut h = Replay { ops: recorded, at: 0, line: k + 1 };
        handle_signal(&mut h, signal, sim_world);
        handled.insert(message);
        assert_eq!(h.at, h.ops.len(), "line {}: ops missing", k + 1);
        messages += 1;
    }
    assert!(messages >= 1700, "{messages}");
    for m in [
        0x12, 0x401, 0x404, 0x407, 0x40a, 0x40b, 0x40c, 0x40d, 0x40e, 0x40f, 0x413, 0x414, 0x415, 0x416, 0x417, 0x418,
        0x419, 0x41e, 0x41f, 0x420, 0x421, 0x422, 0x424, 0x426, 0x427, 0x429, 0x430, 0x431, 0x432, 0x435, 0x436, 0x437,
        0x438, 0x442, 0x443,
    ] {
        assert!(handled.contains(&m), "message {m:#x} never in the golden");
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
fn lag_status_falls_through_to_the_splash_bar() {
    let sim_world = &mut ee_sim::World::new();
    // LAG, VISIBLE_ID (1), STATUS_VALUE_ID (the loading screen by its id)
    let mut h = Log(Vec::new(), vec![0, 1]);
    handle_signal(&mut h, UiSignal::LagStatus { lag: 3, active: false }, sim_world);
    assert_eq!(h.0[0], (Op::Lag, 3, 0, 0));
    assert_eq!(h.0[1], (Op::VisibleId, 23, 0, 0));
    assert_eq!(h.0[2], (Op::StatusValueId, 23, 0x17, 0));
    assert_eq!(h.0.len(), 3);
}

/// One signal answers one wait for the queue's end; the end of the interface, which drops the signal, answers it too.
#[test]
fn only_its_own_signal_answers_a_wait_for_the_queue() {
    use std::sync::mpsc::{channel, TryRecvError};
    let sim_world = &mut ee_sim::World::new();
    let mut h = Log::default();
    let ((first, one), (second, two)) = (channel(), channel());
    handle_signal(&mut h, UiSignal::PlayerLoadPercent { player: 1, percent: 100 }, sim_world);
    handle_signal(&mut h, UiSignal::QueueDone(first), sim_world);
    assert_eq!(one.try_recv(), Ok(()));
    assert_eq!(two.try_recv(), Err(TryRecvError::Empty));
    drop(UiSignal::QueueDone(second));
    assert_eq!(two.try_recv(), Err(TryRecvError::Disconnected));
}

#[test]
fn a_model_backed_screens_request_runs_as_the_form_messages_did() {
    let sim_world = &mut ee_sim::World::new();
    // paused, as a form's push and swap
    let mut h = Log::default();
    handle_signal(&mut h, UiSignal::ScreenRequest, sim_world);
    let ops: Vec<(Op, i64)> = h.0.iter().map(|&(op, a, _, _)| (op, a)).collect();
    assert_eq!(ops, [(Op::Pause, 0), (Op::ScreenRequest, 0), (Op::Resume, 0)]);
}

#[test]
fn the_loaded_map_takes_the_screen_without_waking_the_graphics() {
    let sim_world = &mut ee_sim::World::new();
    let mut h = Log::default();
    handle_signal(&mut h, UiSignal::ShowMainScreen { game: true }, sim_world);
    assert_eq!(h.0, [(Op::MainScreen, 1, 0, 0)]);
}

#[test]
fn a_mode_for_the_hud_needs_a_hud() {
    let sim_world = &mut ee_sim::World::new();
    let signal = || UiSignal::HudMode { mode: MouseMode::Normal, cursor_locked: Some(false) };
    let mut without = Log(Vec::new(), vec![1, 0]);
    handle_signal(&mut without, signal(), sim_world);
    assert_eq!(without.0.len(), 2, "only the questions");
    let mut with = Log(Vec::new(), vec![1, 1]);
    handle_signal(&mut with, signal(), sim_world);
    assert_eq!(with.0[2..], [(Op::HudMode, 0, 0, 0)]);
}

/// The loop takes these itself, with the World released.
#[test]
fn the_loops_own_signals_do_nothing_inside_the_world() {
    let sim_world = &mut ee_sim::World::new();
    for signal in [
        UiSignal::LoadSavedGame(Default::default()),
        UiSignal::CloseEditor,
        UiSignal::EnterEditor { already_open: true },
        UiSignal::CancelGame,
        UiSignal::Capture { width: 1024, plain: true },
        UiSignal::Restart,
    ] {
        let mut h = Log::default();
        handle_signal(&mut h, signal, sim_world);
        assert!(h.0.is_empty());
    }
}
