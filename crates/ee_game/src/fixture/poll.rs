//! The fixture's switches, its thread and its poll (TEST ONLY): the ui-state file, the frame request, the commands.

use std::sync::atomic::{AtomicBool, AtomicI64, AtomicU64, Ordering};
use std::sync::{Mutex, OnceLock};
use std::thread::JoinHandle;
use std::time::Instant;

use ee_base::plat_ui::event::{Event, KeyEvent, Modifiers};
use ee_sim::world::Header;

use super::host::{self, Call, EeFixtureOp as Op};
use super::text;
use crate::iced_ui::ScreenId;
use crate::sim_driver::sed_run::EditorScript;

// the renderer's TEST ONLY frame hook and read-back
use ee_render::renderer::settings::{FrameImage, PresentedFrame};

static DIRECTORY: OnceLock<String> = OnceLock::new();

/// The fixture runs.
#[cfg(not(test))]
pub(super) fn is_on() -> bool {
    DIRECTORY.get().is_some()
}

static FRAME_WANTED: AtomicBool = AtomicBool::new(false);
static FRAMES_WRITTEN: AtomicU64 = AtomicU64::new(0);

/// The test switches (EETestFixtureConfigure): the harness clock, the seed, the idle human, the port offset; the
/// debug output to stderr. A malformed one stops the game.
pub fn configure(owner: &crate::sim_world::WorldCell, sim_world: &mut ee_sim::World) {
    let Some(dir) = std::env::var_os("EE_TEST_UI") else { return };
    if dir.is_empty() {
        return;
    }
    Call::new(Op::Install).i(&[0]).go(owner, sim_world);
    let var = |name: &str| std::env::var(name).ok();
    if let Some(factor) = var("EE_TEST_TIME_FACTOR") {
        let parsed = text::time_factor(&factor);
        let (num, den) = parsed.unwrap_or((0, 1));
        // `as _`: C unsigned longs (u32 on Windows, u64 on LP64)
        if parsed.is_none() || !ee_base::plat_core::time::set_time_factor(num as _, den as _) {
            host::stderr(&format!("TEST UI EE_TEST_TIME_FACTOR={factor} is not a factor in 1/1000..4096\n"));
            host::exit(3);
        }
        host::stderr(&format!("TEST UI clock factor {num}/{den}\n"));
    }
    if let Some(seed) = var("EE_TEST_SEED") {
        let (value, whole) = text::strtoull0(&seed);
        if seed.is_empty() || !whole || value > 0xffff_ffff {
            host::stderr(&format!("TEST UI EE_TEST_SEED={seed} is not a 32-bit number\n"));
            host::exit(3);
        }
        Call::new(Op::SetSwitch).i(&[0, value as i64]).go(owner, sim_world);
        host::stderr(&format!("TEST UI seed {}\n", value as u32));
    }
    if let Some(flag) = var("EE_TEST_NO_HUMAN_DEFEAT") {
        let on = i64::from(crate::sim_driver::options::c_atol(&flag) != 0);
        crate::sim_driver::sim_host::configure_defeat_guard(owner, on != 0, None, sim_world);
        host::stderr(&format!("TEST UI no human defeat {on}\n"));
    }
    if let Some(path) = var("EE_TEST_CHECKSUMS") {
        let every = var("EE_TEST_CHECKSUMS_EVERY").map_or(Some(1), |n| n.parse().ok().filter(|&n| n > 0));
        let written = every.ok_or_else(|| std::io::Error::other("EE_TEST_CHECKSUMS_EVERY is not a number above 0"));
        if let Err(error) = written.and_then(|every| write_checksums(&path, every, owner)) {
            host::stderr(&format!("TEST UI EE_TEST_CHECKSUMS={path}: {error}\n"));
            host::exit(3);
        }
        host::stderr(&format!("TEST UI checksums {path}\n"));
    }
    if let Some(offset) = var("EE_TEST_PORT_OFFSET") {
        let (value, whole) = text::strtol10(&offset);
        if offset.is_empty() || !whole || !(0..=4095).contains(&value) {
            host::stderr(&format!("TEST UI EE_TEST_PORT_OFFSET={offset} is not a port offset in 0..4095\n"));
            host::exit(3);
        }
        Call::new(Op::SetSwitch).i(&[2, value]).go(owner, sim_world);
        host::stderr(&format!(
            "TEST UI port offset {value} (game {}, LAN broadcast {}, lobby {})\n",
            33334 + value,
            8585 + value,
            8888 + value
        ));
    }
}

/// A line in `path` after every `every`th physics tick, with the fields of EE-SIM's --checksum-trace. Two ends of a
/// network game write the same lines while they are in step. Each line is written at once: the harness kills the game.
fn write_checksums(path: &str, every: u32, owner: &crate::sim_world::WorldCell) -> std::io::Result<()> {
    let file = Mutex::new(std::fs::File::create(path)?);
    let hook = move |owner: &crate::sim_world::WorldCell, world: &mut ee_sim::World| {
        if !world.saved_physics().num_ticks_done.is_multiple_of(every) {
            return;
        }
        if let Some(sums) = crate::sim_driver::dump::checksum(owner, world) {
            use std::io::Write;
            let written = file.lock().unwrap().write_all(sums.text.as_bytes());
            written.expect("the checksum file");
        }
    };
    owner.set_tick_hook(Box::new(hook));
    Ok(())
}

/// The fixture's start (EETestFixtureStart): the frame hook, the game's test hooks, the poll thread.
pub fn start(worker: &'static crate::sim_world::WorldCell, sim_world: &mut ee_sim::World) {
    let Some(dir) = std::env::var("EE_TEST_UI").ok().filter(|d| !d.is_empty()) else { return };
    let _ = DIRECTORY.set(dir.clone());
    worker.graphics().settings().set_capture_hook(Some(present_hook));
    Call::new(Op::Install).i(&[1]).go(worker, sim_world);
    host::stderr(&format!("TEST UI fixture on {dir}\n"));
    let poll_loop = move || {
        let mut done = Done::default();
        loop {
            let pump = pass(&dir, worker, |command, sim_world| poll(command, &mut done, worker, sim_world));
            if pump && !crate::iced_ui::await_pump(PUMP_WAIT) {
                host::stderr("TEST UI the UI thread did not pump the iced screens in time\n");
            }
            host::sleep_ms(250);
        }
    };
    std::thread::Builder::new().name("fixture".into()).spawn(poll_loop).expect("the fixture's thread");
}

/// One pass of the poll: the newest command read, `poll` with the World, the state it returns written. The UI thread waits
/// for the World before it takes the next input, so no file is touched while this thread has it.
fn pass(
    dir: &str,
    worker: &crate::sim_world::WorldCell,
    poll: impl FnOnce(&[u8], &mut ee_sim::World) -> (Option<String>, bool),
) -> bool {
    let command = std::fs::read(format!("{dir}/test.command")).unwrap_or_default();
    let (state, pump) = worker.command(|sim_world| poll(&command, sim_world));
    if let Some(state) = state {
        write_state(dir, &state);
    }
    pump
}

/// The state file (atomically: .tmp + rename), and the driver's request for the next presented frame.
fn write_state(dir: &str, state: &str) {
    let temporary = format!("{dir}/ui-state.tmp");
    if std::fs::write(&temporary, text::text_mode(state)).is_err() {
        return;
    }
    if std::fs::remove_file(format!("{dir}/frame.request")).is_ok() {
        FRAME_WANTED.store(true, Ordering::SeqCst); // the driver asks for the next presented frame
    }
    text::replace_with(&temporary, &format!("{dir}/ui-state.txt"));
}

/// Before every presented frame (the render thread): when a frame was asked for, writes it to <dir>/frame.bmp
/// (atomically: .tmp + rename), a top-down 32-bit BMP.
fn present_hook(frame: PresentedFrame<'_>) {
    if !FRAME_WANTED.swap(false, Ordering::SeqCst) {
        return;
    }
    let Some(dir) = DIRECTORY.get() else { return };
    let Some(FrameImage { width, height, bgra: pixels }) = frame.read() else { return };
    let temporary = format!("{dir}/frame.tmp");
    let mut bytes = text::bmp_header(u64::from(width), u64::from(height)).to_vec();
    bytes.extend_from_slice(&pixels);
    if std::fs::write(&temporary, &bytes).is_ok() && text::replace_with(&temporary, &format!("{dir}/frame.bmp")) {
        FRAMES_WRITTEN.fetch_add(1, Ordering::SeqCst);
    }
}

// ---- the pointer hold: "pointer ... <ms>" keeps the game's pointer at the commanded position for ms milliseconds
// (the game moves its pointer on its own events too: a thread puts it back every 2 ms while the hold lasts); any
// later pointer, lclick, boxselect or order command ends it. Its end: "TEST UI pointer hold seq N done: K corrections".

static HOLD_UNTIL: AtomicI64 = AtomicI64::new(0);
static HOLD_SEQ: AtomicU64 = AtomicU64::new(0);
static HOLD_THREAD: AtomicBool = AtomicBool::new(false);
static HOLD_AT: Mutex<(f32, f32)> = Mutex::new((0.0, 0.0));

fn now_ms() -> i64 {
    static START: OnceLock<Instant> = OnceLock::new();
    START.get_or_init(Instant::now).elapsed().as_millis() as i64 + 1
}

fn hold_loop(worker: &crate::sim_world::WorldCell) {
    let (mut reported, mut fixes, mut seq) = (0u64, 0u64, 0u64);
    let report = |reported: &mut u64, fixes: u64, seq: u64| {
        if seq != 0 && *reported != seq {
            host::stderr(&format!("TEST UI pointer hold seq {seq} done: {fixes} corrections\n"));
        }
        *reported = seq;
    };
    loop {
        let until = HOLD_UNTIL.load(Ordering::SeqCst);
        let now_seq = HOLD_SEQ.load(Ordering::SeqCst);
        if now_seq != seq {
            report(&mut reported, fixes, seq);
            seq = now_seq;
            fixes = 0;
        }
        let at = *HOLD_AT.lock().unwrap_or_else(|e| e.into_inner());
        let fixed = if until == 0 || now_ms() >= until {
            -1
        } else {
            worker.command(|sim_world| Call::new(Op::MouseFix).f(&[at.0, at.1]).go(worker, sim_world))
        };
        if fixed < 0 {
            report(&mut reported, fixes, seq);
            host::sleep_ms(10);
            continue;
        }
        fixes += fixed as u64;
        host::sleep_ms(2);
    }
}

/// Ends a hold (a command that moves the pointer itself); the hold thread reports it.
pub fn hold_release() {
    HOLD_UNTIL.store(0, Ordering::SeqCst);
}

/// The pointer at (x, y) (clamped as the game clamps it), held for `ms` milliseconds when `ms` > 0.
fn hold_pointer(
    seq: u64,
    x: f32,
    y: f32,
    ms: u64,
    worker: &'static crate::sim_world::WorldCell,
    sim_world: &mut ee_sim::World,
) {
    hold_release();
    let Some(at) = host::mouse_set(worker, x, y, sim_world) else { return };
    if ms == 0 {
        return;
    }
    *HOLD_AT.lock().unwrap_or_else(|e| e.into_inner()) = at;
    HOLD_UNTIL.store(now_ms() + ms as i64, Ordering::SeqCst); // before the sequence: the thread reads it first
    HOLD_SEQ.store(seq, Ordering::SeqCst);
    if !HOLD_THREAD.swap(true, Ordering::SeqCst) {
        std::thread::spawn(move || hold_loop(worker));
    }
}

/// The key with this DirectInput scan code, as the window tells of it.
fn window_key(scan_code: u64) -> Option<KeyEvent> {
    let key = ee_base::plat_ui::keys::KEYS.iter().find(|key| u64::from(key.dik) == scan_code)?;
    let (scan_code, virtual_key) = (key.dik.into(), key.vk.into());
    Some(KeyEvent { scan_code, virtual_key, modifiers: Modifiers::empty(), repeat: false })
}

// ---- the poll

/// The game's telemetry lines (plain reads: the scroll check compares polls a second apart).
fn telemetry(
    fixture_owner: &crate::sim_world::WorldCell,
    header: Option<Header>,
    out: &mut String,
    sim_world: &mut ee_sim::World,
) {
    let world = header.map(|h| h.of(sim_world));
    let players = world.map_or(0, |w| w.num_players());
    let (map, local) = (world.and_then(|w| w.map_handle()).is_some(), world.map_or(0, |w| w.current_player_index()));
    let physics = Call::new(Op::Physics).run(fixture_owner, sim_world);
    let (ms, ticks, over) = if physics.result != 0 { (physics.i(0), physics.i(1), physics.i(2)) } else { (-1, 0, 0) };
    out.push_str(&format!(
        "game ms {ms} ticks {ticks} over {over} players {players} map {} local {}\n",
        i32::from(map),
        local
    ));
    let comms = Call::new(Op::Comms).run(fixture_owner, sim_world);
    if comms.result != 0 {
        out.push_str(&format!(
            "comm ct {} last {} paused {} multiplayer {}\n",
            comms.i(0),
            comms.i(1),
            comms.i(2),
            comms.i(3)
        ));
    }
    // the pace (the harness's PT milestones depend on it): the physics' average tick work (ms) and PTs a second, the
    // local server's physics tick and PTs a communications tick (-1 on a client)
    if physics.result != 0 && comms.result != 0 {
        out.push_str(&format!(
            "pace tick_ms {} rate {} server_pt {} per_ct {}\n",
            physics.i(3),
            physics.i(4),
            comms.i(4),
            comms.i(5)
        ));
    }
    for i in 0..players.min(17) as usize {
        let Some(p) = header.and_then(|h| h.of(sim_world).in_arena(sim_world).player(i)) else { continue };
        let saved = &p.player().saved;
        let s: [i32; 7] = saved.resource_caps;
        out.push_str(&format!(
            "player {i} observer {} result {} population {} victory {} civ {} {} stock {}/{}/{}/{}/{}\n",
            i32::from(p.observer()),
            saved.game_result,
            saved.population_count,
            saved.end_of_game_count,
            i32::from(saved.civilization_locked),
            i32::from(saved.civilization_chosen),
            s[2],
            s[3],
            s[4],
            s[5],
            s[6]
        ));
    }
    let clock = Call::new(Op::Clock).run(fixture_owner, sim_world);
    out.push_str(&format!(
        "clock {}/{} ms {} frames {}\n",
        clock.i(0),
        clock.i(1),
        clock.i(2),
        FRAMES_WRITTEN.load(Ordering::SeqCst)
    ));
    let camera = Call::new(Op::Camera).run(fixture_owner, sim_world);
    if camera.result != 0 {
        out.push_str(&format!(
            "camera {:.3} {:.3} {:.3} target {:.3} {:.3} zoom {:.4} mode {} valid {} {} size {}\n",
            camera.f(0),
            camera.f(1),
            camera.f(2),
            camera.f(3),
            camera.f(4),
            camera.f(5),
            camera.i(0),
            camera.i(2),
            camera.i(3),
            camera.i(1)
        ));
        #[cfg(not(test))]
        out.push_str(&mouse_line(fixture_owner, sim_world));
    }
}

/// Where the game's own pointer is in the window, and the map's tile under it.
#[cfg(not(test))]
fn mouse_line(owner: &crate::sim_world::WorldCell, sim_world: &ee_sim::World) -> String {
    let at = owner.mouse.position();
    let ground =
        crate::gamecpp::utilities::point_unit_or_tile(&crate::ui_host::obj_direct::game_camera(), at, true, sim_world)
            .position;
    format!("mouse {:.1} {:.1} tile {} {}\n", at.x, at.y, ground.x as i32, ground.y as i32)
}

/// How long a UI-changing command's poll waits for the UI thread's next pump of the iced screens.
const PUMP_WAIT: std::time::Duration = std::time::Duration::from_secs(2);

/// Only a HUD at the top of the published stack may report a HUD hit.
fn mouseover(top: Option<ScreenId>, hit: impl FnOnce() -> Option<i64>) -> i64 {
    if top == Some(ScreenId::Hud) {
        hit().unwrap_or(-1)
    } else {
        -1
    }
}

/// Translate fixture values into typed actions for the visible model.
fn model_action(op: &str, value: u64) -> Option<crate::iced_ui::FixtureAct> {
    use crate::iced_ui::FixtureAct;
    match op {
        "mselect" => Some(FixtureAct::Pick(u32::try_from(value).ok()?)),
        "mcheck" => Some(FixtureAct::Check(value != 0)),
        "mclick" => Some(FixtureAct::Click),
        "mrange" => Some(FixtureAct::Range(value as i32)),
        "medit" => Some(FixtureAct::Number(u32::try_from(value).ok()?)),
        _ => None,
    }
}

/// What the driver's commands have done so far.
#[derive(Default)]
struct Done {
    /// The number of the last one.
    last: u64,
    /// The thread of the last `editorstep`, which ends with the script's state.
    editor: Option<JoinHandle<EditorScript>>,
}

/// Every 250 ms: the state for the driver (inside a World command, so between two passes of the UI thread), then the newest
/// command run -> the state, None without a UI, and whether the command wants the screens pumped.
fn poll(
    command: &[u8],
    done: &mut Done,
    worker: &'static crate::sim_world::WorldCell,
    sim_world: &mut ee_sim::World,
) -> (Option<String>, bool) {
    if host::state(worker, sim_world) & host::EE_FIXTURE_STATE_UI_MANAGER == 0 {
        return (None, false);
    }
    let mut telem = String::new();
    if host::world_ready() {
        telemetry(worker, sim_world.published(), &mut telem, sim_world);
    }
    let mut selection = super::boxsel::snapshot(worker, sim_world);
    selection.push_str(&super::orders::snapshot());
    let stack = crate::iced_ui::fixture_navigation();
    let top = stack.last().copied();
    let form_id = top.map_or(0, ScreenId::number);
    let mouseover = mouseover(top, || crate::iced_ui::fixture_mouseover(worker));
    let mut out = format!("form {form_id}\ncommand {}\npid {}\nstack", done.last, std::process::id());
    for screen in stack {
        out.push_str(&format!(" {}", screen.number()));
    }
    out.push_str(&format!("\nmouseover {mouseover}\n"));
    let window = Call::new(Op::Window).run(worker, sim_world);
    if window.result != 0 {
        out.push_str(&format!("window {} {}\n", window.i(0), window.i(1)));
    }
    // Publish only the visible screen's own model. HUD controls are exposed by widget probes.
    if let Some((combos, checks)) = crate::iced_ui::fixture_lobby_view() {
        for (i, sel, lines) in combos {
            out.push_str(&format!("combo {i} sel {} lines {}", sel.map_or(-1, i64::from), lines.len()));
            out.push_str(&text::lines(&lines));
        }
        for (i, checked) in checks {
            out.push_str(&format!("check {i} {}\n", checked as u32));
        }
    }
    // Publish the campaign and file picker lists in the fixture's original wire format.
    for (i, sel, lines) in crate::iced_ui::fixture_nav_lists().unwrap_or_default() {
        out.push_str(&format!("list {i} sel {} lines {}", sel.map_or(-1, i64::from), lines.len()));
        out.push_str(&text::lines(&lines));
    }
    // the settings form's too (iced_ui::fixture_settings_view), and its sliders' values
    if let Some(view) = crate::iced_ui::fixture_settings_view() {
        for (i, sel, lines) in view.combos {
            out.push_str(&format!("combo {i} sel {} lines {}", sel.map_or(-1, i64::from), lines.len()));
            out.push_str(&text::lines(&lines));
        }
        for (i, checked) in view.checks {
            out.push_str(&format!("check {i} {}\n", checked as u32));
        }
        for (i, value) in view.ranges {
            out.push_str(&format!("range {i} {value}\n"));
        }
    }
    #[cfg(not(test))]
    if top == Some(ScreenId::ScenarioEditor) {
        let state = crate::iced_ui::editor_view().unwrap_or_default();
        let tab = state.tab.index();
        let sub = state.trigger_screen.map_or(-1, |page| page as i32);
        let players_page = if tab == 5 { state.player_page as i32 } else { -1 };
        let ui_hidden = i32::from(state.ui_hidden);
        out.push_str(&format!(
            "editor tab {tab} trigger_sub {sub} players_page {players_page} ui_hidden {ui_hidden}
"
        ));
    }
    #[cfg(not(test))]
    if top == Some(ScreenId::ModalDialog) {
        if let Some(mode) = crate::iced_ui::fixture_modal_dialog_mode() {
            out.push_str(&super::force::modal_dialog_line(mode));
        }
        if let Some(text) = crate::iced_ui::fixture_modal_dialog_text() {
            out.push_str(&super::force::modal_dialog_text_line(&text));
        }
    }
    #[cfg(not(test))]
    if top == Some(ScreenId::Splash) {
        out.push_str(&crate::iced_ui::fixture_splash_line());
    }
    #[cfg(not(test))]
    if let Some(line) = crate::iced_ui::fixture_chat_input_line() {
        out.push_str(&line);
    }
    out.push_str(&super::scene::load_hold_line(super::scene::LoadPoint::Loaded));
    out.push_str(&super::scene::load_hold_line(super::scene::LoadPoint::Start));
    out.push_str(&super::scene::comm_hold_line());
    out.push_str(&crate::iced_ui::fixture_lines());
    // the Internet's and the LAN lobby's state, also once the lobby is hidden for its launched game
    #[cfg(not(test))]
    out.push_str(&super::lobby::services());
    out.push_str(&telem);
    out.push_str(&selection);
    let lobby = Call::new(Op::LobbySnapshot).run(worker, sim_world);
    if lobby.result != 0 {
        out.push_str("lobbyopen 1\n");
        for t in &lobby.sink.texts {
            out.push_str(&String::from_utf8_lossy(t));
        }
    }
    let pump = top.is_some_and(|screen| execute(command, screen, done, worker, sim_world));
    (Some(out), pump)
}

fn verdict(verdict: &str, op: &str, control: u64, value: u64, form: u64, seq: u64, top: u64) {
    host::stderr(&format!(
        "TEST UI {verdict} {op} control {control} value {value} on form {form} (seq {seq}, top form {top})\n"
    ));
}

/// `<seq> editorstep <form> 0 <words>` (the 0: a command reads at least four fields): one line of the scripted
/// editor's language (tools/sim_editor, `sed_steps.rs`: `place`, `tab`, `blank`, ...) run in the live game's
/// scenario editor, on a thread of its own (the step waits for the UI thread, and this poll has the World), which goes
/// on with the script that the thread before it, `editor`, ended with. Its end goes to stderr:
/// `TEST UI editor-step <done|unknown|unfinished> (seq N)`, then the step's output lines.
fn editor_step(seq: u64, line: &[u8], editor: &mut Option<JoinHandle<EditorScript>>) -> &'static str {
    let words: Vec<String> = String::from_utf8_lossy(line).split_whitespace().skip(4).map(str::to_owned).collect();
    if words.is_empty() {
        return "rejected";
    }
    let before = editor.take();
    *editor = Some(std::thread::spawn(move || {
        use crate::sim_driver::editor::Step;
        let mut script = before.and_then(|before| before.join().ok()).unwrap_or_default();
        let (end, out) = match script.step(&words) {
            Step::Done(out) => ("done", out),
            Step::Unknown => ("unknown", Vec::new()),
            Step::Unfinished => ("unfinished", Vec::new()),
        };
        let mut text = format!("TEST UI editor-step {end} (seq {seq})\n");
        for l in out {
            text.push_str(&l);
            text.push('\n');
        }
        host::stderr(&text);
        script
    }));
    "editor-step"
}

/// `<seq> modcommand <form> 0 <mod's id> <name> <values>`: a mod's command (`ee.command`) sent as this machine's
/// player. A value is `true`, `false`, a whole number, a number with a point, or a text without blanks; `x*255` is a
/// text of so many of that letter, since a line has 199 bytes at most.
fn mod_command(line: &[u8], sim_world: &ee_sim::World) -> &'static str {
    use ee_data::mod_commands::CommandValue;
    let line = String::from_utf8_lossy(line);
    let mut words = line.split_whitespace().skip(4);
    let (Some(owner), Some(name)) = (words.next(), words.next()) else { return "rejected" };
    let value = |word: &str| {
        if let Ok(yes) = word.parse() {
            return CommandValue::YesNo(yes);
        }
        if let Some((letter, count)) = word.split_once('*').and_then(|(l, n)| Some((l, n.parse().ok()?))) {
            return CommandValue::Text(letter.repeat(count).into());
        }
        let whole = word.parse().map(CommandValue::Whole);
        whole.or_else(|_| word.parse().map(CommandValue::Number)).unwrap_or_else(|_| CommandValue::Text(word.into()))
    };
    match crate::mods::running::send_command(owner, name, words.map(value).collect(), sim_world) {
        Ok(true) => "command-sent",
        Ok(false) => "command-dropped",
        Err(why) => {
            host::stderr(&format!("TEST UI modcommand: {why}\n"));
            "rejected"
        }
    }
}

/// The newest line of <dir>/test.command, once per sequence number, only while its form is on top -> whether the iced
/// screens should be synced with it (a pump of the UI thread awaited).
fn execute(
    command: &[u8],
    screen: ScreenId,
    done: &mut Done,
    worker: &'static crate::sim_world::WorldCell,
    sim_world: &mut ee_sim::World,
) -> bool {
    let form_id = u64::from(screen.number());
    let line = text::first_line(command);
    if line.is_empty() {
        return false;
    }
    let cmd = text::command(line);
    if cmd.fields < 4 || cmd.seq <= done.last {
        return false;
    }
    done.last = cmd.seq;
    let (seq, op, a, b, c, d) = (cmd.seq, cmd.op.as_str(), cmd.a, cmd.b, cmd.c, cmd.d);
    let five = cmd.fields >= 5;
    if op.starts_with("lobby") {
        // a lobby command, run on the lobby's message loop (the verdict comes from there)
        let posted = Call::new(Op::LobbyPost).i(&[seq as i64]).s(&format!("{op} {a} {b}")).go(worker, sim_world) != 0;
        verdict(if posted { "lobby-posted" } else { "rejected" }, op, a, b, 0, seq, form_id);
        return false;
    }
    let on_form = a == form_id;
    // (a widget's screen, over the lobby another than the top one)
    let named = u32::try_from(a).ok().and_then(ScreenId::from_form);
    let mouse = host::state(worker, sim_world) & host::EE_FIXTURE_STATE_MOUSE != 0;
    let mut result = "rejected";
    if on_form && op == "click" {
        let triggered = u32::try_from(b).is_ok_and(|slot| {
            crate::iced_ui::nav_click(screen, slot, sim_world)
                .unwrap_or_else(|| crate::iced_ui::fixture_hud_click(screen, slot))
        });
        if triggered {
            result = "triggered";
        }
    } else if on_form && op == "screenevent" {
        if u32::try_from(b).is_ok_and(|event| crate::iced_ui::fixture_screen_event(screen, event, sim_world)) {
            result = "screen-event";
        }
    } else if op == "zoom" && five && on_form {
        crate::gamecpp::camera_io::set_zoom(c as f32 / 100.0, sim_world, worker); // the camera zoom (100 = the original's farthest)
        result = "zoomed";
    } else if op == "pointer" && five && on_form && mouse {
        hold_pointer(seq, b as f32, c as f32, if cmd.fields >= 6 && d <= 60000 { d } else { 0 }, worker, sim_world);
        host::ui_update();
        result = "pointer-moved";
    } else if op == "lclick" && five && on_form && mouse {
        hold_release();
        host::mouse_set(worker, b as f32, c as f32, sim_world);
        host::ui_update();
        std::thread::spawn(|| {
            // without the World: the UI thread reads the button between the two
            host::sleep_ms(300);
            // Follow the window pump's mouse routing. Sending button events directly
            // to the world would clear the selection underneath an Iced command.
            use iced_core::mouse::{Button, Event};
            if !crate::iced_ui::offer_mouse(iced_core::Event::Mouse(Event::ButtonPressed(Button::Left))) {
                host::input(host::EE_FIXTURE_MOUSE_DOWN, 1);
            }
            host::sleep_ms(200);
            if !crate::iced_ui::offer_mouse(iced_core::Event::Mouse(Event::ButtonReleased(Button::Left))) {
                host::input(host::EE_FIXTURE_MOUSE_UP, 1);
            }
        });
        result = "clicked";
    } else if op == "key" && five && on_form && c <= 10000 {
        // (into the window's queue: a screen that takes the key has it before the game)
        if let Some(key) = window_key(b) {
            std::thread::spawn(move || {
                ee_base::plat_winit::queue_event(Event::KeyDown(key));
                host::sleep_ms(c);
                ee_base::plat_winit::queue_event(Event::KeyUp(key));
            });
            result = "key-pressed";
        }
    } else if op == "wheel" && five && on_form && b <= 1 && c > 0 && c <= 20 {
        let notch = if b == 0 { 1.0f32 } else { -1.0 };
        std::thread::spawn(move || {
            for _ in 0..c {
                host::input_event(host::EE_FIXTURE_MOUSE_WHEEL, 0, notch);
                host::sleep_ms(100);
            }
        });
        result = "wheeled";
    } else if let Some(act) = (on_form && five).then(|| model_action(op, c)).flatten() {
        if crate::iced_ui::fixture_model_act(screen, b as u32, act) {
            result = "model-queued";
        }
    } else if op == "iclick" && (on_form || crate::iced_ui::lobby_covered()) {
        // Lobby windows have their own visible widget stack.
        if named.is_some_and(|screen| crate::iced_ui::fixture_click(screen, b as usize)) {
            result = "iced-clicked";
        }
    } else if op == "itype" && (on_form || crate::iced_ui::lobby_covered()) {
        // one character typed into the focused iced input (0: its text deleted)
        if named
            .is_some_and(|screen| crate::iced_ui::fixture_type(screen, char::from_u32(b as u32).filter(|&c| c != '\0')))
        {
            result = "iced-typed";
        }
    } else if op == "chat" && on_form && host::state(worker, sim_world) & host::EE_FIXTURE_STATE_UI != 0 {
        Call::new(Op::Chat).go(worker, sim_world);
        result = "chat-added";
    } else if op == "boxselect" && on_form && super::boxsel::supports(screen) {
        hold_release();
        result = super::boxsel::start(seq, line, screen, worker, sim_world);
    } else if op == "draghold" && on_form && super::boxsel::supports(screen) {
        hold_release();
        result = super::boxsel::start_hold(seq, line, screen, worker, sim_world);
    } else if op == "dragrelease" && on_form {
        result = super::boxsel::release_hold(seq);
    } else if op == "cast" && five && on_form && b > 0 && c < 1000 {
        std::thread::spawn(move || super::cast::run(worker, b as i64, c as i64));
        result = "cast-started";
    } else if op == "effect" && on_form {
        result = super::effect::run(line, worker, sim_world);
    } else if op == "unit" && on_form {
        result = super::effect::run_unit(line, worker, sim_world);
    } else if op == "remove" && five && on_form {
        result = super::effect::remove_unit(b, c, worker, sim_world);
    } else if op == "order" && on_form {
        hold_release();
        result = super::orders::start(seq, b, worker, sim_world);
    } else if op == "pickselect" && five && on_form && b <= 0xffff {
        hold_release();
        result = super::orders::pick_select(b, worker, sim_world);
    } else if op == "halt" && five && on_form {
        super::scene::halt(c, b != 0);
        result = "halted";
    } else if op == "freeze" && five && on_form && c <= u64::from(u32::MAX) {
        super::scene::freeze((b != 0).then_some(c as u32));
        result = "frozen";
    } else if cfg!(feature = "test_profile") && op == "loadhold" && five && b <= 1 && c <= 1 {
        // (any top form: it is set before the start, while the lobby has the screen; `b` 1: before the load begins)
        let at = if b == 1 { super::scene::LoadPoint::Start } else { super::scene::LoadPoint::Loaded };
        super::scene::load_hold(at, c != 0);
        result = "load-held";
    } else if cfg!(feature = "test_profile") && op == "crash" && on_form && b <= 3 {
        match b {
            0 => panic!("a crash asked for"),
            1 => super::scene::panic_on(super::scene::PanicOn::Simulation),
            2 => super::scene::panic_on(super::scene::PanicOn::Loader),
            _ => super::scene::panic_on(super::scene::PanicOn::Ui),
        }
        result = "crashing";
    } else if cfg!(feature = "test_profile") && op == "commhold" && five && on_form {
        super::scene::comm_hold(c);
        result = "comm-held";
    } else if cfg!(feature = "test_profile") && op == "chatobserver" && five && on_form && c <= 1 {
        super::force::force_chat_observer(c != 0);
        result = "chat-observer";
    } else if cfg!(feature = "test_profile") && op == "wound" && five && on_form {
        // `wound <form> <unit id> <hit points>`: this instance alone changes the unit, so a network game's ends differ
        let id = u32::try_from(b).ok().and_then(|id| sim_world.units().id_by_saved(ee_sim::ids::SavedUnitId::new(id)));
        if let Some(unit) = id.and_then(|id| sim_world.units_mut().get_mut(id)).filter(|_| c <= 1_000_000) {
            unit.unit.hit_points = c as i32;
            result = "wounded";
        }
    } else if op == "camera" && five && on_form && b <= 10_000_000 && c <= 10_000_000 {
        super::scene::camera(b as f32 / 100.0, c as f32 / 100.0, sim_world);
        result = "camera-moved";
    } else if let Some(forced) =
        (cfg!(feature = "test_profile") && op == "dialog" && on_form).then(|| super::force::forced_dialog(b)).flatten()
    {
        super::force::dialog(forced);
        result = "dialog-shown";
    } else if op == "editorstep" && on_form {
        result = editor_step(seq, line, &mut done.editor);
    } else if op == "modcommand" && on_form {
        result = mod_command(line, sim_world);
    } else if op == "lselect"
        && five
        && on_form
        && screen.is_model_backed()
        && crate::iced_ui::fixture_nav_list_select(screen, b as u32, c as u32)
    {
        // a model-backed screen's list (its model's), its selection changed as its keys change it
        result = "list-selected";
    }
    // The iced screens' stack follows a UI-changing command before the next ui-state: the poll waits for the UI
    // thread's next pump. Never pumped from this thread: the pump reads the navigation stack and the screens' shared
    // scratch (a campaign's scenario lists, ...) and runs the screens' actions, all the UI thread's, which pumps on
    // without this thread's lock (a pump from here raced it: heap corruption at the campaign scenario screen). Not
    // while an iced screen covers the lobby: the lobby's own wait filter pumps those.
    verdict(result, op, b, c, a, seq, form_id);
    result != "rejected"
        && matches!(
            op,
            "click" | "screenevent" | "iclick" | "itype" | "mselect" | "mcheck" | "mclick" | "mrange" | "medit"
        )
        && !crate::iced_ui::lobby_covered()
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::iced_ui::FixtureAct;

    #[test]
    fn model_does_not_inherit_the_covered_hud() {
        assert_eq!(mouseover(Some(ScreenId::Hud), || Some(3)), 3);
        assert_eq!(mouseover(Some(ScreenId::Settings), || panic!("queried covered HUD")), -1);
        assert!(!super::super::boxsel::supports(ScreenId::Settings));
        assert!(super::super::boxsel::supports(ScreenId::ScenarioEditor));
    }

    /// A state file that nobody reads yet stands for a slow disk: the pass hangs in it. The UI thread must get the World.
    #[cfg(unix)]
    #[test]
    fn the_world_is_free_while_the_state_is_written() {
        use std::time::Duration;
        let dir = std::env::temp_dir().join(format!("ee_fixture_state_{}", std::process::id()));
        std::fs::create_dir_all(&dir).unwrap();
        let slow = dir.join("ui-state.tmp");
        assert!(std::process::Command::new("mkfifo").arg(&slow).status().unwrap().success());
        std::fs::write(dir.join("test.command"), "7 zoom 1 2\n").unwrap();
        let world: &'static crate::sim_world::WorldCell = Box::leak(Box::new(crate::sim_world::WorldCell::isolated()));
        let (polled, wait) = std::sync::mpsc::channel();
        let path = dir.to_str().unwrap().to_owned();
        let writer = std::thread::spawn(move || {
            pass(&path, world, |command, _| {
                assert_eq!(command, b"7 zoom 1 2\n");
                polled.send(()).unwrap();
                (Some("form 3\n".into()), true)
            })
        });
        wait.recv().unwrap();
        let (entered, free) = std::sync::mpsc::channel();
        std::thread::spawn(move || {
            world.command(|_| ());
            let _ = entered.send(());
        });
        let free = free.recv_timeout(Duration::from_secs(20));
        assert!(!writer.is_finished(), "the state was written with nobody to read it");
        // Only now somebody reads it: the write ends.
        let mut state = String::new();
        std::io::Read::read_to_string(&mut std::fs::File::open(&slow).unwrap(), &mut state).unwrap();
        assert_eq!((state.as_str(), writer.join().unwrap()), ("form 3\n", true));
        std::fs::remove_dir_all(&dir).unwrap();
        assert!(free.is_ok(), "the World was held over the file");
    }

    #[test]
    fn fixture_values_go_to_the_model() {
        assert!(matches!(model_action("mselect", 4), Some(FixtureAct::Pick(4))));
        assert!(model_action("mselect", u64::MAX).is_none());
        assert!(matches!(model_action("medit", 4242), Some(FixtureAct::Number(4242))));
        assert!(matches!(model_action("mcheck", 1), Some(FixtureAct::Check(true))));
        assert!(matches!(model_action("mrange", 30), Some(FixtureAct::Range(30))));
        assert!(matches!(model_action("mclick", 0), Some(FixtureAct::Click)));
        for op in ["clickevent", "check", "editnum", "select"] {
            assert!(model_action(op, 0).is_none());
        }
    }
}
