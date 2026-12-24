//! EE-SIM's driver (TEST ONLY): the menus and the lobby driven as the harness drives them, the game's run on the
//! physics thread's after-tick, the samples, the end of the run, the report, and `--games`' batch of games in one
//! process. The game is reached only through [`Game`] (host.rs); the world's reads are its views.

mod games;
mod menus;
mod samples;
mod ticks;

use ee_sim::app::capture::TraceWriter;
use ee_sim::ids::{FamilyId, PlayerId};
use ee_sim::unit_ids::EEUnitCategory;
use std::fs::File;
use std::io::{BufRead, BufWriter, Write};
use std::sync::{Condvar, Mutex, MutexGuard, OnceLock, Weak};
use std::time::{Duration, Instant};

use super::host::*;
use super::lobby::{self, PLAYER_TYPE, VISIBLE_SLOTS};
use super::options::{self, Options, Process};
use super::report::{self, Chosen, Defeat, PlayerSample, ReportInput, Sample};
use crate::menu::menu_event::MenuEvent;
use crate::menu::menus::{BuiltInCampaign, MenuCommand};
use crate::menu::post_game::PostGameEvent;
use crate::menu::save_load::{PickerEvent, SaveLoadEvent};
use crate::menu::scenario_screens::{CampaignEvent, IntroEvent};
use crate::sim_world::ReleasedWorld;

use samples::sample_player;
pub use samples::{count_unit, is_building_category, SampleUnit};

/// The forms the driver goes through (their ids) and the screen events of their buttons (ee_screens' codes).
pub const FORM_MAIN: u32 = 12;
pub const FORM_SINGLE: u32 = 6;
pub const FORM_LOBBY: u32 = 26;
pub const FORM_GAME: u32 = 11;
pub const FORM_LOAD: u32 = 13;
pub const FORM_LOAD_SCENARIO: u32 = 4;
pub const FORM_PLAY_CAMPAIGN: u32 = 8;
pub const FORM_CAMPAIGN_SELECT: u32 = 33;
pub const FORM_SCENARIO_INTRO: u32 = 19;
pub const FORM_EDITORS: u32 = 9;

/// The screen events the driver clicks (EE_SCREENS_*; the codes are ee_screens' own).
#[derive(Clone, Copy, Debug, Default)]
pub struct EeSimDriverEvents {
    /// the post-game summary's form id
    pub form_post_game_summary: u32,
    /// the play scenario screen's Load button (kLoadGameLoadButton)
    pub load_scenario_button: u32,
}

impl EeSimDriverEvents {
    /// The game's screen events and ids (ee_game screens; were EESim.cpp's table).
    pub fn game() -> Self {
        use crate::ui_runtime::ui_ids;
        EeSimDriverEvents {
            form_post_game_summary: ui_ids::EEFormID::kFormPostGameSummary as u32,
            load_scenario_button: ui_ids::EELoadGameControl::kLoadGameLoadButton as u32,
        }
    }
}

const LOAD_NAME: &str = "EE-SIM load";
const SCENARIO_NAME: &str = "EE-SIM scenario";

#[derive(PartialEq, Clone, Copy)]
enum OutState {
    Preamble,
    Game,
    Between,
}

/// The Back button of a screen between a game that was left and the single player menu.
pub(super) fn way_back(form: u32) -> Option<MenuEvent> {
    match form {
        FORM_CAMPAIGN_SELECT => Some(CampaignEvent::Back.into()),
        FORM_PLAY_CAMPAIGN => Some(MenuCommand::LeaveCampaign.into()),
        _ => None,
    }
}

/// Preserve an existing game failure while rejecting a partial trace on success.
fn trace_status(exit_status: i32, stream: &str, result: std::io::Result<()>) -> i32 {
    if let Err(err) = result {
        eprintln!("Could not write {stream}: {err}");
        if exit_status == 0 {
            return 2;
        }
    }
    exit_status
}

/// A file in the C library's text mode (`fopen(.., "w")`, the C++ driver's): each new line written as CR LF on
/// Windows.
pub struct TextFile(TraceWriter<BufWriter<File>>);

impl TextFile {
    /// The file made (emptied) for writing.
    pub fn create(path: &str) -> std::io::Result<TextFile> {
        File::create(path).map(|f| TextFile(TraceWriter::new(BufWriter::new(f))))
    }
    /// The bytes, each new line as CR LF on Windows.
    pub fn write_all(&mut self, bytes: &[u8]) -> std::io::Result<()> {
        if cfg!(windows) {
            for part in bytes.split_inclusive(|&b| b == b'\n') {
                match part.strip_suffix(b"\n") {
                    Some(line) => {
                        self.0.write_all(line)?;
                        self.0.write_all(b"\r\n")?;
                    }
                    None => self.0.write_all(part)?,
                }
            }
            Ok(())
        } else {
            self.0.write_all(bytes)
        }
    }
    pub fn flush(&mut self) -> std::io::Result<()> {
        self.0.flush()
    }
}

struct Out {
    /// The same recording spans a whole batch. Do not keep its session alive.
    recording: Weak<ee_sim::app::capture::Recording>,
    trace: Option<TextFile>,
    log: Option<TextFile>,
    checksum: Option<TextFile>,
    state: OutState,
    preamble_trace: Vec<u8>,
    preamble_log: Vec<u8>,
    /// the game's load failure message ("" none)
    load_failure: String,
    /// --games: the process's stderr while a game's own is in place
    process_stderr: Option<super::stdio::SavedStderr>,
    /// --games: the game's number in the batch.
    game: usize,
}

#[derive(Default)]
struct Run {
    finished: bool,
    /// The lobby's settings as set.
    chosen: Vec<Chosen>,
    outcome: String,
    samples: Vec<Sample>,
    defeats: Vec<Defeat>,
    results: Vec<u32>,
    epoch_ms: Vec<Vec<i32>>,
    next_sample_ms: i32,
    standing_since: i32,
    next_save: usize,
    next_dump: usize,
    volcano_cast_ms: i32,
    volcano_second: i32,
    volcano_shots: u32,
    volcano_total: u32,
    volcano_seen: Vec<u32>,
}

/// The after-tick's schedules, kept over a batch's games (the C++ driver's function statics).
struct Ticks {
    next_sweep_ms: i32,
    message_sweep_done: bool,
    next_cast_ms: i32,
    casts: i32,
    casts_aligned: bool,
    next_unit_sweep_ms: i32,
    unit_sweep: super::unit_sweep::UnitSweep,
    next_minimap_ms: i32,
    app_sweeps: i32,
    swept: bool,
    checksum_lines: u32,
    checksum_last_pt: u32,
    next_tick_dump: usize,
    /// The log has the line that every tick is checked for non-finite values.
    finite_noted: bool,
}

struct Times {
    start: Instant,
    phase: Instant,
    game: Option<Instant>,
    phases: Vec<(String, f64)>,
}

/// The driver's state.
pub struct Driver {
    path_trace: Option<Mutex<super::path_trace::Trace>>,
    pub(super) input_tape: Option<super::input_tape::Tape>,
    game: Box<dyn Game>,
    events: EeSimDriverEvents,
    options: Mutex<Options>,
    base: Options,
    process: Process,
    batch: bool,
    games: Mutex<Option<Box<dyn BufRead + Send>>>,
    out: Mutex<Out>,
    defeat_report: ee_sim::units::player_rest::DefeatReport,
    run: Mutex<Run>,
    done: Condvar,
    /// the interface's passes so far, for [`Self::wait_for`]
    passes: Mutex<u64>,
    passed: Condvar,
    observe_ticks: std::sync::atomic::AtomicBool,
    ticks: Mutex<Ticks>,
    times: Mutex<Times>,
}

static DRIVER: OnceLock<Driver> = OnceLock::new();

/// The driver (after [`install`]).
pub fn driver() -> Option<&'static Driver> {
    DRIVER.get()
}

fn lock<T>(m: &Mutex<T>) -> MutexGuard<'_, T> {
    m.lock().unwrap_or_else(|e| e.into_inner())
}

/// How long the end of a game waits for the simulation to finish the communications tick it is in.
const STOP_LIMIT: Duration = Duration::from_secs(60);

fn sleep_ms(ms: u64) {
    std::thread::sleep(Duration::from_millis(ms));
}

/// The simulation clock is absolute. Wall time only covers play since loading.
pub(super) fn realtime_factor(start_ms: i32, end_ms: i32, wall_seconds: f64) -> f64 {
    if end_ms > start_ms && wall_seconds > 0.0 {
        (f64::from(end_ms) - f64::from(start_ms)) / 1000.0 / wall_seconds
    } else {
        0.0
    }
}

fn new_run() -> Run {
    Run { standing_since: -1, volcano_cast_ms: -1, ..Run::default() }
}

/// The driver made from its parsed options, its output files opened.
pub fn install(
    game: Box<dyn Game>,
    events: EeSimDriverEvents,
    options: Options,
    process: Process,
    games: Option<Box<dyn BufRead + Send>>,
    start: Instant,
) -> Result<&'static Driver, String> {
    let batch = games.is_some();
    let open = TextFile::create;
    let mut out = Out {
        recording: Weak::new(),
        trace: None,
        log: None,
        checksum: None,
        state: OutState::Preamble,
        preamble_trace: Vec::new(),
        preamble_log: Vec::new(),
        load_failure: String::new(),
        process_stderr: None,
        game: 0,
    };
    if !batch && !options.trace.is_empty() {
        out.trace = Some(open(&options.trace).map_err(|_| format!("cannot write {}", options.trace))?);
    }
    if !batch && !options.log.is_empty() {
        out.log = open(&options.log).ok();
    }
    if !options.checksum_trace.is_empty() {
        out.checksum =
            Some(open(&options.checksum_trace).map_err(|_| format!("cannot write {}", options.checksum_trace))?);
    }
    if batch {
        out.process_stderr = game.dup_stderr();
    }
    let input_tape = if process.input_tape.is_empty() {
        None
    } else {
        Some(
            super::input_tape::Tape::create(&process.input_tape)
                .map_err(|e| format!("cannot write {}: {e}", process.input_tape))?,
        )
    };
    let d = Driver {
        path_trace: super::path_trace::Trace::open(batch)?.map(Mutex::new),
        input_tape,
        game,
        events,
        base: options.clone(),
        options: Mutex::new(options),
        process,
        batch,
        games: Mutex::new(games),
        out: Mutex::new(out),
        defeat_report: Default::default(),
        run: Mutex::new(new_run()),
        done: Condvar::new(),
        passes: Mutex::new(0),
        passed: Condvar::new(),
        observe_ticks: Default::default(),
        ticks: Mutex::new(Ticks {
            next_sweep_ms: 300000,
            message_sweep_done: false,
            next_cast_ms: 300000,
            casts: 0,
            casts_aligned: false,
            next_unit_sweep_ms: 300000,
            unit_sweep: Default::default(),
            next_minimap_ms: 60000,
            app_sweeps: 0,
            swept: false,
            checksum_lines: 0,
            checksum_last_pt: 0,
            next_tick_dump: 0,
            finite_noted: false,
        }),
        times: Mutex::new(Times { start, phase: start, game: None, phases: Vec::new() }),
    };
    DRIVER.set(d).map_err(|_| "the driver is installed twice".to_string())?;
    Ok(DRIVER.get().expect("set"))
}

/// A line's bytes with a new line after it unless it ends in one.
fn with_new_line(text: &[u8]) -> Vec<u8> {
    let mut v = text.to_vec();
    if v.last() != Some(&b'\n') {
        v.push(b'\n');
    }
    v
}

/// A message box that a wait of the driver runs into.
#[derive(Default)]
pub struct StandingMessage {
    since: Option<(Instant, String)>,
    /// The one that was there before what the wait is for began.
    before: Option<String>,
}

impl StandingMessage {
    /// One that stays this long is there for a player.
    const STANDS: Duration = Duration::from_secs(1);

    /// Without `before`: a message of the scenario, which stands until its game is left.
    pub fn after(before: Option<String>) -> Self {
        Self { since: None, before }
    }

    /// The message `now`, once the same one has stood long enough.
    pub fn seen(&mut self, message: Option<String>, now: Instant) -> Option<&str> {
        let message = message.filter(|text| self.before.as_ref() != Some(text));
        let since = match (&self.since, &message) {
            (Some((since, before)), Some(text)) if before == text => *since,
            _ => now,
        };
        self.since = message.map(|text| (since, text));
        self.since.as_ref().filter(|(since, _)| now - *since >= Self::STANDS).map(|(_, text)| text.as_str())
    }
}

/// The screens that pause a running game until a player has chosen. A new game's idle human has its civilization, but a
/// loaded one's may have none yet (a map saved in the scenario editor): after five minutes the choice opens.
pub fn screen_for_a_player(form: u32) -> Option<&'static str> {
    match form {
        crate::iced_ui::FORM_CIV_CHOICE => Some("the choice of a civilization"),
        crate::iced_ui::FORM_CIV_BUILDER => Some("the civilization builder"),
        _ => None,
    }
}

impl Driver {
    fn opt(&self) -> MutexGuard<'_, Options> {
        lock(&self.options)
    }

    // ------------------------------------------------------------------------------------------------ output

    /// A progress line on stderr ("[sim  12.3] ..."), unless --quiet.
    pub fn note(&self, text: &str) {
        if self.opt().quiet {
            return;
        }
        let seconds = lock(&self.times).start.elapsed().as_secs_f64();
        let line = format!("[sim {seconds:7.1}] {text}\n");
        let _out = lock(&self.out);
        self.game.write(2, line.as_bytes(), true);
    }

    /// A line on the process's stderr (the batch's markers), whatever the game's stderr is.
    pub fn marker(&self, text: &str) {
        let line = format!("{text}\n");
        let out = lock(&self.out);
        if let Some(saved) = &out.process_stderr {
            saved.marker(line.as_bytes());
            return;
        }
        self.game.write(2, line.as_bytes(), true);
    }

    /// A debug string of the game: EE-AI lines to the trace (stdout without one), everything to --log; before a
    /// batch's first game kept for every game's head, between games dropped.
    pub fn debug(&self, text: &[u8]) {
        let mut out = lock(&self.out);
        if text.starts_with(b"EE load failure: ") && out.load_failure.is_empty() {
            let mut f = String::from_utf8_lossy(&text[17..]).into_owned();
            while f.ends_with('\n') || f.ends_with('\r') {
                f.pop();
            }
            out.load_failure = if f.is_empty() { "(no message)".into() } else { f };
        }
        if self.batch && out.state != OutState::Game {
            if out.state == OutState::Preamble {
                if text.starts_with(b"EE-AI") {
                    let mut line = b"debugstring ".to_vec();
                    line.extend(with_new_line(text));
                    out.preamble_trace.extend(line);
                }
                let line = with_new_line(text);
                out.preamble_log.extend(line);
            }
            return;
        }
        if text.starts_with(b"EE-AI") {
            let mut line = b"debugstring ".to_vec();
            line.extend(with_new_line(text));
            match out.trace.as_mut() {
                Some(f) => {
                    let _ = f.write_all(&line);
                }
                None => self.game.write(1, &line, false),
            }
        }
        if let Some(f) = out.log.as_mut() {
            let _ = f.write_all(&with_new_line(text));
        }
    }

    /// Flush the driver files before the recording and host streams. The
    /// recording waits for its writer, so release the output lock first.
    fn flush_outputs(&self, mut exit_status: i32) -> i32 {
        if let Some(tape) = &self.input_tape {
            exit_status = trace_status(exit_status, "input tape", tape.flush());
        }
        if let Some(trace) = &self.path_trace {
            exit_status = trace_status(exit_status, "path trace", lock(trace).flush());
        }
        let recording = {
            let mut guard = lock(&self.out);
            let out = &mut *guard;
            for f in [out.trace.as_mut(), out.log.as_mut(), out.checksum.as_mut()].into_iter().flatten() {
                exit_status = trace_status(exit_status, "simulation trace", f.flush());
            }
            out.recording.upgrade()
        };
        if let Some(recording) = recording {
            exit_status = trace_status(exit_status, "simulation capture", recording.flush());
        }
        exit_status
    }

    pub fn quit(&self, code: i32) -> ! {
        self.game.quit(self.flush_outputs(code))
    }

    /// Finalize the trace before publishing the run status to JSON.
    fn report_outcome(&self, exit_status: i32) -> i32 {
        let status = self.flush_outputs(exit_status);
        self.write_report(status, if status != exit_status { "simulation trace or capture write failed" } else { "" });
        status
    }

    fn phase(&self, name: &str) {
        let mut t = lock(&self.times);
        let now = Instant::now();
        let seconds = (now - t.phase).as_secs_f64();
        t.phases.push((name.to_string(), seconds));
        t.phase = now;
    }

    // ------------------------------------------------------------------------------------------------ the report

    /// The report to --report (through a temporary file) or stdout.
    pub fn write_report(&self, code: i32, error: &str) {
        let options = self.opt().clone();
        let (wall, wall_game, phases) = {
            let t = lock(&self.times);
            (t.start.elapsed().as_secs_f64(), t.game.map(|g| g.elapsed().as_secs_f64()), t.phases.clone())
        };
        let hits = self.defeat_report.hits();
        let text = {
            let run = lock(&self.run);
            report::report(&ReportInput {
                options: &options,
                chosen: &run.chosen,
                outcome: &run.outcome,
                error,
                wall_seconds: wall,
                wall_seconds_game: wall_game,
                phases: &phases,
                no_human_defeat_hits: hits,
                samples: &run.samples,
                defeats: &run.defeats,
                epoch_ms: &run.epoch_ms,
                exit_code: code,
            })
        };
        if options.report.is_empty() || options.report == "-" {
            let _out = lock(&self.out);
            self.game.write(1, text.as_bytes(), true);
        } else {
            let temporary = format!("{}.tmp", options.report);
            if std::fs::write(&temporary, text.as_bytes()).is_ok() {
                let _ = std::fs::remove_file(&options.report);
                let _ = std::fs::rename(&temporary, &options.report);
            }
        }
    }

    /// A failed run: the report with the error, the batch's end marker, then the exit (in a batch too: the
    /// process's state is unknown; tools/sim.py plays the rest in a new one).
    pub fn fail(&self, error: &str) -> ! {
        self.game.set_run(false);
        self.note(&format!("FAILED: {error}"));
        self.write_report(2, error);
        self.end_game_output(2);
        self.quit(2)
    }

    // ------------------------------------------------------------------------------------------------ the menus

    fn wait_for(&self, what: &str, seconds: f64, test: impl FnMut() -> bool) {
        self.wait_past(StandingMessage::default(), what, seconds, test);
    }

    fn wait_past(&self, mut standing: StandingMessage, what: &str, seconds: f64, mut test: impl FnMut() -> bool) {
        let end = Instant::now() + Duration::from_secs_f64(seconds);
        loop {
            // (read before the test: a pass during it ends the wait below at once)
            let passes = *lock(&self.passes);
            if test() {
                return;
            }
            // Nobody answers a message here, so the wait could only time out.
            if let Some(text) = standing.seen(self.game.message(), Instant::now()) {
                self.fail(&format!("a message came up while waiting for {what}: {text}"));
            }
            if Instant::now() > end {
                let top = self.game.top_form();
                let class = self.game.top_form_class();
                self.fail(&format!("timed out waiting for {what} (top form {top} {class})"));
            }
            let seen = lock(&self.passes);
            drop(self.passed.wait_timeout_while(seen, Duration::from_millis(5), |now| *now == passes));
        }
    }

    /// The interface finished a pass: what [`Self::wait_for`] waits for may be there.
    pub fn interface_passed(&self) {
        *lock(&self.passes) += 1;
        self.passed.notify_all();
    }

    pub(crate) fn game_log(&self) -> Option<&str> {
        (!self.process.game_log.is_empty()).then_some(&self.process.game_log)
    }

    /// Keep the local slot in the lobby and in map generation. Only its controller changes.
    pub(crate) fn local_engine(&self) -> Option<i32> {
        let name = self.opt().local_ai.clone();
        (!name.is_empty()).then(|| self.game.engine_choice(&name))
    }

    /// The driver starts before the game installs its World. Apply the hold to
    /// the registered recording before any startup activity can emit a record.
    #[cfg(not(test))]
    pub(crate) fn prepare_recording(
        &self,
        owner: &crate::sim_world::WorldCell,
        shared: &std::sync::Arc<ee_sim::world::game_hooks::SharedWorld>,
        sim_world: &mut ee_sim::World,
    ) {
        let enabled = self.opt().no_human_defeat;
        super::sim_host::configure_defeat_guard(owner, enabled, Some(&self.defeat_report), sim_world);
        lock(&self.out).recording = std::sync::Arc::downgrade(&shared.recording);
        if let Some((ms, path)) = &self.process.rng_trace {
            sim_world.trace_draws(Some(super::draw_trace::open(path.into(), *ms)));
        }
        let hold = {
            let o = self.opt();
            o.effect_sweep || o.group_sweep
        };
        if hold {
            shared.recording.hold(true);
        }
    }

    /// Snapshot the command line without mutating the C runtime environment.
    #[cfg(not(test))]
    pub(crate) fn configure_ai(&self, inputs: &mut ee_sim::ai::Inputs) {
        inputs.trace |= self.process.ai_trace;
        if !self.base.cheats.is_empty() {
            inputs.cheats = Some(self.base.cheats.clone());
        }
        if !self.base.personality.is_empty() {
            inputs.personalities = Some(self.base.personality.clone());
        }
    }

    pub fn start_process(&self, owner: &crate::sim_world::WorldCell) {
        let o = self.opt().clone();
        let games = self.process.games.as_str();
        self.game.set_switches(owner, &self.switches());
        ee_base::plat_core::sim::set_driver_paths(&self.process.data, &self.process.config);
        if !self.process.tick_dumps.is_empty() || self.assert_finite() {
            self.game.tick_hook(owner);
        }
        let port = if o.port_offset >= 0 { (33334 + o.port_offset).to_string() } else { "any free".into() };
        if self.batch {
            self.note(&format!("EE-SIM games from {games}, port {port}"));
        } else {
            self.note(&format!(
                "EE-SIM seed {}, {} computers, cap {:.0} game s, port {port}",
                o.seed, o.computers, o.game_seconds
            ));
        }
    }

    /// The PTs per second and the autosave period (EESimPreferences).
    pub fn preferences(&self) -> (i32, i32) {
        let o = self.opt();
        (o.pt_rate, o.autosave_ms)
    }
}
