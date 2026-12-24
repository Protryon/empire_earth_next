//! EE-SIM's driver (TEST ONLY): the menus and the lobby driven as the harness drives them, the game's run on the
//! physics thread's after-tick, the samples, the end of the run, the report, and `--games`' batch of games in one
//! process. The game is reached only through [`Game`] (host.rs); the world's reads are its views.

use ee_sim::app::capture::TraceWriter;
use ee_sim::ids::PlayerId;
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

    // ------------------------------------------------------------------------------------------------ the samples

    /// The world's sample (under the world lock: the physics thread's, or the driver's read lock).
    fn take_sample(&self, owner: &crate::sim_world::WorldCell, sim_world: &ee_sim::World) -> Sample {
        let p = self.game.physics(owner, sim_world);
        let wall = lock(&self.times).game.map_or(0.0, |g| g.elapsed().as_secs_f64());
        let mut s = Sample { game_ms: p.game_ms, pt: p.pt, wall, players: Vec::new() };
        let Some(w) = ee_sim::world::WorldView::from_world(sim_world) else { return s };
        let count = w.num_players() as usize;
        for (i, epoch) in crate::game_log::player_epochs(&w, count, sim_world).into_iter().enumerate().skip(1) {
            let Some(player) = w.player(i) else { continue };
            s.players.push(sample_player(&*self.game, &player, i, player.player().is_human(), epoch, sim_world));
        }
        s
    }

    // ------------------------------------------------------------------------------------------------ the tick

    fn finish(&self, outcome: &str) {
        self.game.set_run(false);
        let mut run = lock(&self.run);
        if run.finished {
            return;
        }
        run.outcome = outcome.to_string();
        run.finished = true;
        self.done.notify_all();
    }

    /// Whether the run is an `--editor-script`'s.
    #[cfg(not(test))]
    pub(crate) fn edits_scenario(&self) -> bool {
        !self.opt().editor_script.is_empty()
    }

    #[cfg(not(test))]
    pub(crate) fn observes_ticks(&self) -> bool {
        self.observe_ticks.load(std::sync::atomic::Ordering::Acquire)
    }

    /// The end of a game in the tick hook (the physics thread): the capture's end sweeps first, once.
    fn finish_game(
        &self,
        owner: &crate::sim_world::WorldCell,
        token: &ee_sim::world::WorldRead,
        shared: &ee_sim::world::game_hooks::SharedWorld,
        outcome: &str,
        sim_world: &mut ee_sim::World,
    ) {
        let sweep = {
            let mut ticks = lock(&self.ticks);
            let sweep = shared.recording.active() && !ticks.swept;
            ticks.swept |= sweep;
            sweep
        };
        let arg = if sweep {
            let o = self.opt();
            1 + 2 * i32::from(o.effect_sweep)
                + 4 * i32::from(o.group_sweep)
                + 8 * i32::from(o.app_sweep)
                + 16 * i32::from(o.missile_sweep)
        } else {
            0
        };
        self.game.end_sweep(owner, arg, token, shared, sim_world);
        self.finish(outcome);
    }

    /// --checksum-trace: one line per communications tick that ran physics ticks.
    fn checksum_line(&self, owner: &crate::sim_world::WorldCell, pt: u32, sim_world: &mut ee_sim::World) {
        let mut ticks = lock(&self.ticks);
        if lock(&self.out).checksum.is_none() || (ticks.checksum_lines > 0 && pt == ticks.checksum_last_pt) {
            return;
        }
        ticks.checksum_last_pt = pt;
        ticks.checksum_lines += 1;
        let line = format!("CT {} {}", ticks.checksum_lines, self.game.checksum_fields(owner, sim_world));
        if let Some(f) = lock(&self.out).checksum.as_mut() {
            let _ = f.write_all(line.as_bytes());
        }
    }

    fn save_name(k: usize) -> String {
        format!("EE-SIM save {k}")
    }

    fn game_path_to_native(path: &str) -> String {
        #[cfg(unix)]
        {
            if let Ok(native) = ee_base::plat_core::path::native_path(path.as_bytes()) {
                return native.to_string_lossy().into_owned();
            }
        }
        path.to_owned()
    }

    fn save_path(&self, name: &str) -> String {
        Self::game_path_to_native(&format!("data\\Saved Games\\{name}{}", self.game.extension(0)))
    }

    /// --assert-finite, or a debug build (MODERNIZATION_PLAN G3).
    fn assert_finite(&self) -> bool {
        self.process.assert_finite || cfg!(debug_assertions)
    }

    /// --dump-tick: the state dumps after the first physics tick at or after their game ms; --assert-finite's check.
    pub fn tick_dump(&self, owner: &crate::sim_world::WorldCell, sim_world: &mut ee_sim::World) {
        let p = self.game.physics(owner, sim_world);
        let ms = p.game_ms;
        if self.assert_finite() {
            if !std::mem::replace(&mut lock(&self.ticks).finite_noted, true) {
                self.note(&format!("FINITE checking every physics tick from game ms {ms}"));
            }
            if let Some(what) = self.game.first_non_finite(sim_world) {
                let text = format!("EE-SIM FINITE: a non-finite sim value after PT {} (game ms {ms}): {what}", p.pt);
                eprintln!("{text}");
                self.note(&text);
                panic!("{text}");
            }
        }
        loop {
            let path = {
                let mut ticks = lock(&self.ticks);
                match self.process.tick_dumps.get(ticks.next_tick_dump) {
                    Some((at, path)) if ms >= *at => {
                        ticks.next_tick_dump += 1;
                        path.clone()
                    }
                    _ => return,
                }
            };
            self.game.dump_state(owner, &path, sim_world);
        }
    }

    /// After every communications tick, on the physics thread, under the world's write lock.
    pub fn after_tick(
        &self,
        owner: &crate::sim_world::WorldCell,
        shared: &ee_sim::world::game_hooks::SharedWorld,
        map: &mut crate::rts::minimap::WorkingMap,
        sim_world: &mut ee_sim::World,
    ) {
        self.game.close_scenario_dialog(owner, sim_world);
        let physics = self.game.physics(owner, sim_world);
        self.checksum_line(owner, physics.pt, sim_world);
        let time = physics.game_ms;
        let options = self.opt().clone();
        if let Some(trace) = &self.path_trace {
            lock(trace).sample(time, sim_world);
        }
        loop {
            let path = {
                let mut run = lock(&self.run);
                match self.process.dumps.get(run.next_dump) {
                    Some((at, path)) if time >= *at => {
                        run.next_dump += 1;
                        path.clone()
                    }
                    _ => break,
                }
            };
            self.game.dump_state(owner, &path, sim_world);
        }
        let scope = crate::sim_world::WorldScope::outputs(sim_world);
        let world = scope.view_in(sim_world);
        let count = world.as_ref().map_or(0, |w| w.num_players() as usize);
        let current = world.as_ref().map_or(-1, |w| w.current_player_index());
        let epochs = world.as_ref().map(|w| crate::game_log::player_epochs(w, count, sim_world)).unwrap_or_default();
        let save_ready = !options.save_copper
            || epochs.iter().enumerate().skip(1).any(|(i, &epoch)| {
                i as i64 != current && sim_world.tech().era(epoch) >= Some(ee_data::era::Era::Copper)
            });
        // --save-at: the save requests, as EEPhysics::AutoSave sends one (quiet, no autosave trimmed)
        loop {
            let k = {
                let mut run = lock(&self.run);
                if !save_ready || run.next_save >= options.saves.len() || time < options.saves[run.next_save].0 {
                    break;
                }
                run.next_save += 1;
                run.next_save - 1
            };
            self.game.request_save(&format!("{}{}", Self::save_name(k), self.game.extension(0)));
            self.note(&format!("SAVE {k} requested at game ms {time} PT {}", physics.pt));
        }

        {
            let mut notes = Vec::new();
            let mut run = lock(&self.run);
            if run.results.len() < count {
                run.results.resize(count, 0);
            }
            for (i, epoch) in epochs.into_iter().enumerate().skip(1) {
                let p = scope.view_in(sim_world).and_then(|w| w.in_arena(sim_world).player(i));
                let result: u32 = p.as_ref().map_or(0, |p| p.player().saved.game_result);
                let epoch = i64::from(epoch);
                if epoch >= 0 {
                    if run.epoch_ms.len() < count {
                        run.epoch_ms.resize(count, Vec::new());
                    }
                    let times = &mut run.epoch_ms[i];
                    if (times.len() as i64) <= epoch {
                        times.resize(epoch as usize + 1, -1);
                    }
                    // an advance reaches every epoch up to it (a skip counts for each)
                    for e in times.iter_mut().take(epoch as usize + 1) {
                        if *e < 0 {
                            *e = time;
                        }
                    }
                }
                if result != run.results[i] {
                    run.results[i] = result;
                    if let Some(player) = PlayerId::from_index(i).filter(|_| result == 2) {
                        run.defeats.push(Defeat { player, game_ms: time, pt: physics.pt });
                    }
                    let what = match result {
                        1 => "victorious",
                        2 => "defeated",
                        _ => "?",
                    };
                    notes.push(format!("RESULT player {i} {what} at game ms {time} PT {}", physics.pt));
                }
            }
            drop(run);
            for n in notes {
                self.note(&n);
            }
        }
        let capture = shared.recording.active();
        {
            let mut ticks = lock(&self.ticks);
            // the formation, combat and other sweeps of the simulation capture, every five game minutes
            if capture && time >= ticks.next_sweep_ms {
                ticks.next_sweep_ms += 300000;
                self.game.capture_five_minutes(owner, scope.token(), shared, sim_world);
                if !ticks.message_sweep_done {
                    ticks.message_sweep_done = true;
                    self.game.capture_messages(&shared.recording);
                }
            }
            // --calamities: every calamity class in turn, every five game minutes (a loaded game on the continued
            // game's schedule)
            if !ticks.casts_aligned {
                ticks.casts_aligned = true;
                if !options.load_save.is_empty() {
                    ticks.casts = time / 300000;
                    ticks.next_cast_ms = (ticks.casts + 1) * 300000;
                }
            }
            if options.calamities && time >= ticks.next_cast_ms {
                ticks.next_cast_ms += 300000;
                let n = ticks.casts;
                ticks.casts += 1;
                self.game.cast_calamities(owner, scope.header(), n, sim_world);
            }
            if options.unit_sweep && time >= ticks.next_unit_sweep_ms {
                ticks.next_unit_sweep_ms += 300000;
                self.game.unit_sweep(&mut ticks.unit_sweep, owner, scope.header(), sim_world);
            }
            // the mini map's cells and the tile sight every game minute; --app-sweep's cheat lines at five game
            // minutes and storms at ten
            if capture && time >= ticks.next_minimap_ms {
                ticks.next_minimap_ms += 60000;
                self.game.capture_minute(owner, map, sim_world, shared);
            }
            if options.app_sweep && ticks.app_sweeps == 0 && time >= 300000 {
                ticks.app_sweeps = 1;
                self.game.capture_cheats(owner, scope.header(), &shared.recording, sim_world);
            }
            if options.app_sweep && ticks.app_sweeps == 1 && time >= 600000 {
                ticks.app_sweeps = 2;
                self.game.capture_storms(owner, shared, sim_world);
            }
        }
        let due = time >= lock(&self.run).next_sample_ms;
        if due {
            let s = self.take_sample(owner, sim_world);
            let line = report::sample_line(&s);
            let pt = s.pt;
            {
                let mut run = lock(&self.run);
                run.samples.push(s);
                run.next_sample_ms += (options.sample_seconds * 1000.0) as i32;
            }
            if !options.quiet {
                self.note(&format!("game s {} PT {pt}:{line}", time / 1000));
            }
        }
        // --flare: once, the idle human's flare at the player's first building, told to its allies
        if options.flare_ms >= 0 && time >= options.flare_ms {
            self.opt().flare_ms = -1;
            let player = PlayerId::from_index(options.flare_player as usize).filter(|player| player.index() < count);
            let s = player.map_or_else(EeSimDriverSpot::default, |player| self.game.flare(owner, player, sim_world));
            if s.found {
                self.note(&format!(
                    "FLARE at {},{} (player {}) to {} allies at game ms {time}",
                    s.x, s.y, options.flare_player, s.count
                ));
            } else {
                self.note(&format!("FLARE: no building of player {}", options.flare_player));
            }
        }
        // --volcano: once, a volcano 6 tiles off the player's first building; then every game second the boulders
        if options.volcano_ms >= 0 && time >= options.volcano_ms {
            self.opt().volcano_ms = -1;
            let player = PlayerId::from_index(options.volcano_player as usize).filter(|player| player.index() < count);
            let s = player.map_or_else(EeSimDriverSpot::default, |player| self.game.volcano(owner, player, sim_world));
            if s.found {
                self.note(&format!(
                    "VOLCANO cast {} at {},{} (player {}) at game ms {time}",
                    s.count, s.x, s.y, options.volcano_player
                ));
                let mut run = lock(&self.run);
                run.volcano_cast_ms = time;
                run.volcano_second = time / 1000;
            } else {
                self.note(&format!("VOLCANO: no building of player {}", options.volcano_player));
            }
        }
        let cast = lock(&self.run).volcano_cast_ms >= 0;
        if cast {
            let boulders = self.game.volcano_boulders(sim_world);
            let mut run = lock(&self.run);
            for id in boulders {
                if !run.volcano_seen.contains(&id) {
                    run.volcano_seen.push(id);
                    run.volcano_shots += 1;
                    run.volcano_total += 1;
                }
            }
            if time / 1000 > run.volcano_second {
                let line = format!(
                    "VOLCANO s {}: {} boulders launched (total {})",
                    run.volcano_second - run.volcano_cast_ms / 1000,
                    run.volcano_shots,
                    run.volcano_total
                );
                run.volcano_second = time / 1000;
                run.volcano_shots = 0;
                if run.volcano_seen.len() > 100000 {
                    run.volcano_seen.clear();
                }
                drop(run);
                self.note(&line);
            }
        }
        // the end of the run (tools/harness/ai_game.py's rules)
        if self.game.physics(owner, sim_world).game_over {
            self.finish_game(owner, scope.token(), shared, "game-end", sim_world);
            return;
        }
        if options.no_human_defeat {
            let mut alive = 0;
            let mut others_done = true;
            for i in 1..count {
                let Some(p) = scope.view_in(sim_world).and_then(|w| w.in_arena(sim_world).player(i)) else { continue };
                if i as i64 == current {
                    continue;
                }
                let end_count: i32 = p.player().saved.end_of_game_count;
                let result: u32 = p.player().saved.game_result;
                if end_count > 0 {
                    alive += 1;
                } else if result == 0 {
                    others_done = false;
                }
            }
            let mut run = lock(&self.run);
            if alive <= 1 && others_done {
                if run.standing_since < 0 {
                    run.standing_since = time;
                } else if time - run.standing_since >= 1000 {
                    // two harness samples apart
                    drop(run);
                    self.finish_game(owner, scope.token(), shared, "last-computer-standing", sim_world);
                    return;
                }
            } else {
                run.standing_since = -1;
            }
        } else {
            let mut all = count > 1;
            for i in 1..count {
                if let Some(p) = scope.view_in(sim_world).and_then(|w| w.in_arena(sim_world).player(i)) {
                    let result: u32 = p.player().saved.game_result;
                    if result == 0 {
                        all = false;
                    }
                }
            }
            if all {
                self.finish_game(owner, scope.token(), shared, "game-end", sim_world);
                return;
            }
        }
        if time >= (options.game_seconds * 1000.0) as i32 {
            self.finish_game(owner, scope.token(), shared, "time-cap", sim_world);
        }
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

    fn wait_form(&self, form: u32, seconds: f64) {
        self.wait_for(&format!("form {form}"), seconds, || self.game.top_form() == form);
    }

    fn click(&self, form: u32, control: u32, session_cell: &crate::sim_world::WorldCell) {
        match self.game.click(form, control, &mut ReleasedWorld::new(session_cell)) {
            Some(0) => {}
            None => self.fail(&format!("click: the UI thread did not take control {control} of form {form}")),
            Some(1) => self.fail(&format!("click: form {form} control {control} is not on top")),
            _ => self.fail(&format!("click: control {control} has no trigger event")),
        }
    }

    /// The lobby combo's line picked; `gone` is the failure when the lobby is not on top.
    fn pick(&self, control: i32, line: u32, gone: &str, session_cell: &crate::sim_world::WorldCell) {
        match self.game.combo_select(control, line, &mut ReleasedWorld::new(session_cell)) {
            Some(true) => {}
            Some(false) => self.fail(gone),
            None => self.fail(&format!("the UI thread did not take line {line} of control {control}")),
        }
    }

    fn select(&self, control: i32, value: &str, label: &str, session_cell: &crate::sim_world::WorldCell) {
        let Some((mut lines, mut selection)) = self.game.combo_lines(control) else {
            self.fail(&format!("{label}: control {control} is not a combo on the lobby"))
        };
        if lines.is_empty() {
            // a combo the lobby has not filled yet (or is filling again from a lobby update)
            self.wait_for(&format!("{label}'s lines"), 60.0, || match self.game.combo_lines(control) {
                Some((l, s)) if !l.is_empty() => {
                    (lines, selection) = (l, s);
                    true
                }
                _ => false,
            });
        }
        let index = match lobby::resolve(value, &lines, label) {
            Ok(k) => k,
            Err(e) => self.fail(&e),
        };
        if selection != index as i32 {
            self.pick(control, index as u32, &format!("{label}: the lobby went away"), session_cell);
            self.wait_for(&format!("{label} to stick"), 20.0, || {
                self.game.combo_lines(control).is_some_and(|(_, s)| s == index as i32)
            });
        }
        lock(&self.run).chosen.push(Chosen {
            control,
            label: label.to_string(),
            value: value.to_string(),
            line: lines[index].clone(),
            index: index as i32,
        });
        self.note(&format!("LOBBY {label}: control {control} = {index} '{}'", lines[index]));
    }

    pub(crate) fn game_log(&self) -> Option<&str> {
        (!self.process.game_log.is_empty()).then_some(&self.process.game_log)
    }

    /// Keep the local slot in the lobby and in map generation. Only its controller changes.
    pub(crate) fn local_engine(&self) -> Option<i32> {
        let name = self.opt().local_ai.clone();
        (!name.is_empty()).then(|| self.game.engine_choice(&name))
    }

    fn set_up_lobby(&self, session_cell: &crate::sim_world::WorldCell) {
        let options = self.opt().clone();
        let n = options.computers;
        let filled = |c: i32| self.game.combo_lines(c).is_some_and(|(l, _)| !l.is_empty());
        self.wait_for("the lobby's combos", 60.0, || {
            // set up by the local server's updates, each combo there and filled
            self.game.lobby_ready()
                && (0..VISIBLE_SLOTS).all(|k| filled(PLAYER_TYPE + k))
                && [177, 179, 207].iter().all(|&c| filled(c))
        });
        let mut choice = |name: &str| {
            let k = self.game.engine_choice(name);
            if k >= 0 {
                return Ok(k);
            }
            let ids = self.game.engine_ids();
            let mut known = String::from("classic, random");
            for id in &ids {
                known += ", ";
                known += id;
            }
            Err(format!("--engine: '{name}' is no engine ({known}{})", if ids.is_empty() { "" } else { ", next" }))
        };
        if !options.local_ai.is_empty() {
            if let Err(e) = choice(&options.local_ai) {
                self.fail(&e);
            }
        }
        let list = match lobby::lobby_options(&options, &mut choice) {
            Ok(l) => l,
            Err(e) => self.fail(&e),
        };
        self.select(PLAYER_TYPE, "#0", "slot 0 human", session_cell);
        for s in 1..VISIBLE_SLOTS {
            self.select(PLAYER_TYPE + s, if s <= n { "Computer" } else { "Open" }, &format!("slot {s}"), session_cell);
        }
        for (control, value) in &list {
            self.select(*control, value, &format!("control {control}"), session_cell);
        }
        let chosen = lock(&self.run).chosen.clone();
        for c in &chosen {
            if !self.game.combo_lines(c.control).is_some_and(|(_, s)| s == c.index) {
                self.fail(&format!("lobby selection of control {} changed after setting it", c.control));
            }
        }
    }

    /// The line of `name` in a screen's list (None: not listed or not on top) and the list's selection.
    fn list_line(&self, which: i32, name: &str) -> (Option<usize>, u32) {
        match self.game.list_lines(which) {
            Some((lines, selection)) => (lines.iter().position(|l| l == name), selection),
            None => (None, u32::MAX),
        }
    }

    /// The screen's list's line of `name` selected, as its keys select one.
    fn select_listed(&self, which: i32, name: &str, listed: &str, stick: &str, gone: &str) {
        self.wait_for(listed, 60.0, || self.list_line(which, name).0.is_some());
        let line = self.list_line(which, name).0.unwrap_or(0);
        if !self.game.list_select(which, line as u32) {
            self.fail(gone);
        }
        self.wait_for(stick, 20.0, || {
            let (l, s) = self.list_line(which, name);
            l == Some(line) && s == line as u32
        });
        sleep_ms(200);
    }

    fn copy_file(from: &str, to: &str) -> bool {
        if let Some(parent) = std::path::Path::new(to).parent() {
            if !parent.as_os_str().is_empty() {
                let _ = std::fs::create_dir_all(parent);
            }
        }
        std::fs::copy(from, to).is_ok()
    }

    /// --load-save: the file staged as data\Saved Games\EE-SIM load, then the single-player form's Load Game, the
    /// file selected in the load screen's list, Load.
    fn load_from_menu(&self, session_cell: &crate::sim_world::WorldCell) {
        let load = self.opt().load_save.clone();
        let staged = self.save_path(LOAD_NAME);
        let _ = std::fs::remove_file(&staged);
        if !Self::copy_file(&load, &staged) {
            self.fail(&format!("--load-save: cannot copy {load} to {staged}"));
        }
        let button = session_cell
            .command(|sim_world| self.game.control_with_event(FORM_SINGLE, MenuCommand::LoadGame.into(), sim_world));
        if button < 0 {
            self.fail("--load-save: no Load Game button on the single-player form");
        }
        self.click(FORM_SINGLE, button as u32, session_cell);
        self.wait_form(FORM_LOAD, 120.0);
        self.select_listed(
            EE_SIM_DRIVER_LIST_LOAD,
            LOAD_NAME,
            "the load screen to list the file",
            "the load selection to stick",
            "--load-save: the load screen went away",
        );
        let load_button = SaveLoadEvent::SavedGames(PickerEvent::Load);
        let button =
            session_cell.command(|sim_world| self.game.control_with_event(FORM_LOAD, load_button.into(), sim_world));
        if button < 0 {
            self.fail("--load-save: no Load button on the load screen");
        }
        self.note(&format!("UI load {load}"));
        self.click(FORM_LOAD, button as u32, session_cell);
    }

    /// --scenario: the file staged as data\Scenarios\EE-SIM scenario, the lobby's game type Scenario, the file
    /// selected on the Play Scenario screen, Load, Start.
    fn scenario_from_lobby(&self, session_cell: &crate::sim_world::WorldCell) {
        let scenario = self.opt().scenario.clone();
        let staged = Self::game_path_to_native(&format!("data\\Scenarios\\{SCENARIO_NAME}{}", self.game.extension(1)));
        let _ = std::fs::remove_file(&staged);
        if !Self::copy_file(&scenario, &staged) {
            self.fail(&format!("--scenario: cannot copy {scenario} to {staged}"));
        }
        self.click(FORM_SINGLE, 1, session_cell);
        self.wait_form(FORM_LOBBY, 120.0);
        self.note("UI lobby (scenario)");
        self.wait_for("the lobby's game type box", 60.0, || {
            self.game.lobby_ready()
                && self.game.combo_lines(175).is_some_and(|(l, _)| l.len() > 2)
                && self.game.combo_lines(207).is_some_and(|(l, _)| !l.is_empty())
        });
        self.pick(175, 2, "--scenario: no game type box on the lobby", session_cell);
        self.wait_form(FORM_LOAD_SCENARIO, 120.0);
        self.select_listed(
            EE_SIM_DRIVER_LIST_SCENARIO,
            SCENARIO_NAME,
            "the play scenario screen to list the file",
            "the scenario selection to stick",
            "--scenario: the play scenario screen went away",
        );
        self.note(&format!("UI load scenario {scenario}"));
        self.click(FORM_LOAD_SCENARIO, self.events.load_scenario_button, session_cell);
        self.wait_form(FORM_LOBBY, 120.0);
        sleep_ms(3000); // the scenario's options and players through the local server
        self.click(FORM_LOBBY, 10, session_cell);
        self.note("UI start (scenario)");
    }

    fn click_screen_event(
        &self,
        form: u32,
        event: impl Into<MenuEvent>,
        what: &str,
        session_cell: &crate::sim_world::WorldCell,
    ) {
        let event = event.into();
        let mut button = -1;
        self.wait_for(what, 60.0, || {
            button = session_cell.command(|sim_world| self.game.control_with_event(form, event, sim_world));
            button >= 0
        });
        self.click(form, button as u32, session_cell);
    }

    /// --campaign NAME [--scenario-index K]: a shipped campaign's scenario through the campaign screens.
    fn campaign_from_menu(&self, session_cell: &crate::sim_world::WorldCell) {
        let (name, index) = {
            let o = self.opt();
            (o.campaign.clone(), o.scenario_index)
        };
        if name == "learning" {
            self.click_screen_event(
                FORM_SINGLE,
                MenuCommand::Play(BuiltInCampaign::Tutorial),
                "the Learn to Play button",
                session_cell,
            );
        } else {
            self.click_screen_event(FORM_SINGLE, MenuCommand::CampaignPicker, "the Campaign button", session_cell);
            self.wait_form(FORM_PLAY_CAMPAIGN, 120.0);
            let campaign = match name.as_str() {
                "roman" => BuiltInCampaign::Roman,
                "pacific" => BuiltInCampaign::Pacific,
                _ => BuiltInCampaign::Asian,
            };
            self.click_screen_event(
                FORM_PLAY_CAMPAIGN,
                MenuCommand::Play(campaign),
                "the campaign's button",
                session_cell,
            );
        }
        self.wait_form(FORM_CAMPAIGN_SELECT, 120.0);
        let mut count = 0;
        self.wait_for("the campaign's scenario list", 60.0, || {
            match self.game.list_lines(EE_SIM_DRIVER_LIST_CAMPAIGN) {
                Some((l, _)) => {
                    count = l.len();
                    count > 0
                }
                None => false,
            }
        });
        sleep_ms(1000);
        if index >= 0 {
            if index as usize >= count {
                self.fail(&format!("--scenario-index {index} outside the campaign's {count} scenarios"));
            }
            if !self.game.list_select(EE_SIM_DRIVER_LIST_CAMPAIGN, index as u32) {
                self.fail("--campaign: the scenario select form went away");
            }
            self.wait_for("the campaign scenario selection to stick", 20.0, || {
                self.game.list_lines(EE_SIM_DRIVER_LIST_CAMPAIGN).is_some_and(|(_, s)| s == index as u32)
            });
            sleep_ms(500);
        }
        let (selection, text) = match self.game.list_lines(EE_SIM_DRIVER_LIST_CAMPAIGN) {
            Some((l, s)) => (s, l.get(s as usize).cloned().unwrap_or_else(|| "?".into())),
            None => (u32::MAX, "?".into()),
        };
        self.note(&format!("UI campaign {name} scenario {selection} of {count}: {text}"));
        self.click_screen_event(
            FORM_CAMPAIGN_SELECT,
            CampaignEvent::Start,
            "the scenario select form's Start",
            session_cell,
        );
        self.wait_form(FORM_SCENARIO_INTRO, 120.0);
        sleep_ms(1000);
        self.click_screen_event(FORM_SCENARIO_INTRO, IntroEvent::Start, "the scenario intro's Start", session_cell);
        self.note("UI start (campaign scenario)");
    }

    /// --editor-script: Editors, Scenario Editor, the editor form over its default map, the script, the exit.
    fn run_editor(&self, session_cell: &crate::sim_world::WorldCell) -> ! {
        let button = session_cell
            .command(|sim_world| self.game.control_with_event(FORM_MAIN, MenuCommand::GameTools.into(), sim_world));
        if button < 0 {
            self.fail("--editor-script: no Editors button on the main menu");
        }
        self.click(FORM_MAIN, button as u32, session_cell);
        self.wait_form(FORM_EDITORS, 120.0);
        let button = session_cell.command(|sim_world| {
            self.game.control_with_event(FORM_EDITORS, MenuCommand::ScenarioEditor.into(), sim_world)
        });
        if button < 0 {
            self.fail("--editor-script: no Scenario Editor button on the editors' menu");
        }
        self.click(FORM_EDITORS, button as u32, session_cell);
        self.note("UI scenario editor");
        // the physics runs until the editor form is up (it enters once a communications tick has run), then stops
        let mut last = 0;
        self.wait_for("the scenario editor", 600.0, || {
            let top = self.game.top_form();
            if top != last {
                self.note(&format!("UI form {top}"));
            }
            last = top;
            let p = self.game.physics_seen(session_cell);
            if top == FORM_GAME && p.present && p.timer_running {
                self.game.set_run(true);
            }
            self.game.editor_up(session_cell)
        });
        self.game.set_run(false);
        sleep_ms(2000); // the editor's own posted work before the script's first step
        let (script, out) = {
            let o = self.opt();
            (o.editor_script.clone(), o.editor_out.clone())
        };
        let mut file = if out.is_empty() {
            None
        } else {
            match File::create(&out) {
                Ok(f) => Some(f),
                Err(_) => self.fail(&format!("--editor-out: cannot write {out}")),
            }
        };
        let mut steps = super::sed_run::EditorScript::default();
        let result = super::editor::run(&script, &mut |w| steps.step(w), &mut |bytes| match file.as_mut() {
            Some(f) => {
                let _ = f.write_all(bytes);
                let _ = f.flush();
            }
            None => self.game.write(1, bytes, true),
        });
        drop(file);
        if let Err((_, e)) = result {
            self.fail(&format!("--editor-script: {e}"));
        }
        self.note("EDITOR script done");
        lock(&self.run).outcome = "editor-script".into();
        self.quit(self.report_outcome(0))
    }

    // ------------------------------------------------------------------------------------------------ the driver

    /// The driver's state of one game, cleared before each game of a batch.
    fn reset_run(&self) {
        *lock(&self.run) = new_run();
        lock(&self.out).load_failure.clear();
        self.observe_ticks.store(false, std::sync::atomic::Ordering::Release);
        lock(&self.times).game = None;
    }

    /// --games: the next game's options, files and stderr in place.
    fn begin_game(&self, index: usize, game: &Options, after_game: bool, session_cell: &crate::sim_world::WorldCell) {
        lock(&self.out).game = index;
        *self.opt() = game.clone();
        self.reset_run();
        session_cell.command(|sim_world| {
            super::sim_host::configure_defeat_guard(
                session_cell,
                game.no_human_defeat,
                Some(&self.defeat_report),
                sim_world,
            )
        });
        self.game.set_switches(session_cell, &self.switches());
        if after_game {
            // (the first game's wall time and phases count from the process's start)
            let mut t = lock(&self.times);
            let now = Instant::now();
            t.start = now;
            t.phase = now;
            t.phases.clear();
        }
        self.marker(&format!("EE-SIM GAME {index} BEGIN {}", game.id));
        let out = lock(&self.out);
        if !game.err.is_empty() {
            if let Some(saved) = &out.process_stderr {
                saved.redirect(Some(&game.err));
            }
        }
    }

    /// --games: the game's trace and log from here, headed by the start-up's lines.
    fn start_game_output(&self) {
        let o = self.opt().clone();
        let mut out = lock(&self.out);
        if !o.trace.is_empty() {
            out.trace = TextFile::create(&o.trace).ok();
        }
        if !o.log.is_empty() {
            out.log = TextFile::create(&o.log).ok();
        }
        let head = out.preamble_trace.clone();
        match out.trace.as_mut() {
            Some(f) => {
                let _ = f.write_all(&head);
            }
            None => self.game.write(1, &head, false),
        }
        let head = out.preamble_log.clone();
        if let Some(f) = out.log.as_mut() {
            let _ = f.write_all(&head);
        }
        out.state = OutState::Game;
    }

    /// --games: the game's files closed and the process's stderr back, then the end marker.
    fn end_game_output(&self, mut code: i32) -> i32 {
        if !self.batch {
            return code;
        }
        {
            let mut out = lock(&self.out);
            out.state = OutState::Between;
            self.game.write(1, b"", true);
            for mut f in [out.trace.take(), out.log.take()].into_iter().flatten() {
                code = trace_status(code, "batch trace", f.flush());
            }
            if !self.opt().err.is_empty() {
                if let Some(saved) = &out.process_stderr {
                    saved.redirect(None);
                }
            }
        }
        let outcome = lock(&self.run).outcome.clone();
        let index = lock(&self.out).game;
        let what = if code == 2 {
            "error".to_string()
        } else if outcome.is_empty() {
            "-".to_string()
        } else {
            outcome
        };
        self.marker(&format!("EE-SIM GAME {index} END {code} {what}"));
        code
    }

    // (c_long and c_ulong are 64-bit off Windows)
    #[allow(clippy::unnecessary_cast)]
    fn switches(&self) -> EeSimDriverSwitches {
        let o = self.opt();
        EeSimDriverSwitches {
            seed: o.load_save.is_empty().then_some(o.seed as u32),
            port_offset: if o.port_offset >= 0 { o.port_offset as i32 } else { -1 },
            scenario_dialogs: !o.scenario.is_empty() || !o.campaign.is_empty(),
        }
    }

    /// The world's player count and map (under a scoped shared World read guard).
    fn world_ready(&self, session_cell: &'static crate::sim_world::WorldCell, loaded: bool, expected: usize) -> bool {
        let scope = crate::sim_world::WorldScope::read_session(session_cell);
        let Some(header) = scope.header() else { return false };
        session_cell.inspect(std::panic::Location::caller(), |world| {
            let w = header.of(world);
            let n = w.num_players() as usize;
            (if loaded { n > 1 } else { n == expected }) && w.map_handle().is_some()
        })
    }

    /// The main menu to the end of the game, then the report -> the exit code (0, 3 at the wall timeout, 5 a save
    /// not copied). `left`: another game was left for this one.
    fn play_game(&self, left: bool, session_cell: &'static crate::sim_world::WorldCell) -> i32 {
        let mut code = 0;
        self.phase(if left { "leave" } else { "startup" });
        let options = self.opt().clone();
        for k in 0..options.saves.len() {
            let _ = std::fs::remove_file(self.save_path(&Self::save_name(k))); // a stage is reused
        }
        if self.game.top_form() == FORM_MAIN {
            // (a game left returns to the single player menu)
            self.note("UI main menu");
            if !options.editor_script.is_empty() {
                self.run_editor(session_cell);
            }
            self.click(FORM_MAIN, 0, session_cell);
        }
        self.wait_form(FORM_SINGLE, 120.0);
        let scenario = !options.scenario.is_empty() || !options.campaign.is_empty();
        let loaded = !options.load_save.is_empty() || scenario;
        if !options.campaign.is_empty() {
            self.campaign_from_menu(session_cell);
        } else if scenario {
            self.scenario_from_lobby(session_cell);
        } else if loaded {
            self.load_from_menu(session_cell);
        } else {
            self.click(FORM_SINGLE, 1, session_cell);
            self.wait_form(FORM_LOBBY, 120.0);
            self.note("UI lobby");
            self.phase("menus");
            self.set_up_lobby(session_cell);
            self.click(FORM_LOBBY, 10, session_cell);
            self.note("UI start");
            self.phase("lobby");
        }
        let expected = (options.computers + 2) as usize;
        self.wait_for("the game", 600.0, || {
            let failure = lock(&self.out).load_failure.clone();
            if !failure.is_empty() {
                self.fail(&format!("load failed: {failure}"));
            }
            let p = self.game.physics_seen(session_cell);
            self.game.top_form() == FORM_GAME
                && p.present
                && p.timer_running
                && self.world_ready(session_cell, loaded, expected)
        });
        if loaded {
            sleep_ms(500);
        } else {
            self.wait_for("the loading's threads", 60.0, || self.game.loading_settled(session_cell));
        }
        let scope = crate::sim_world::WorldScope::write_session(session_cell);
        let (count, current) = {
            let header = scope.header();
            let (count, current) = session_cell.inspect(std::panic::Location::caller(), |world| {
                header.map(|h| h.of(world)).map_or((0, -1), |w| (w.num_players() as usize, w.current_player_index()))
            });
            if loaded {
                // the saved players carry their flags (the harness's loaded game: no civilization pre-empt)
                let mut results = vec![0; count];
                session_cell.inspect(std::panic::Location::caller(), |world| {
                    if let Some(roster) = header.map(|h| h.of(world).in_arena(world)) {
                        for (i, r) in results.iter_mut().enumerate().skip(1) {
                            if let Some(p) = roster.player(i) {
                                *r = p.player().saved.game_result;
                            }
                        }
                    }
                });
                lock(&self.run).results = results;
            }
            (count, current)
        };
        let start_ms = if loaded {
            if !options.load_save.is_empty() {
                let local = session_cell.inspect(std::panic::Location::caller(), |world| {
                    scope.view_in(world).and_then(|v| v.current_player_key())
                });
                if local.is_some() {
                    session_cell.command(|world| super::sim_host::restore_local_seat(local, &mut self.opt(), world));
                }
            }
            let p = self.game.physics_seen(session_cell);
            let what = if !options.campaign.is_empty() {
                &options.campaign
            } else if scenario {
                &options.scenario
            } else {
                &options.load_save
            };
            self.note(&format!("LOADED {what}: game ms {} PT {}", p.game_ms, p.pt));
            let has_checksum = lock(&self.out).checksum.is_some();
            if has_checksum {
                // the loaded state (not a "CT" line: the comparisons skip it)
                let line = format!(
                    "LOADED {}",
                    session_cell.command(|sim_world| self.game.checksum_fields(session_cell, sim_world))
                );
                if let Some(f) = lock(&self.out).checksum.as_mut() {
                    let _ = f.write_all(line.as_bytes());
                }
            }
            if p.present && !self.process.dump_load.is_empty() {
                if let Some(owner) = scope.owner {
                    let path = self.process.dump_load.clone();
                    owner.update(std::panic::Location::caller(), |world| {
                        world.fixups.restore(ee_sim::world::game_hooks::RestoreRecord::Dump(path))
                    });
                }
            }
            p.game_ms
        } else {
            // the idle human as the harness's civilization pre-empt leaves it, out of the fighting unless
            // --keep-human
            if let Some((owner, view)) = scope.owner.zip(scope.header()) {
                if !options.local_ai.is_empty() {
                    let result = session_cell.command(|world| self.game.prepare_local_ai(owner, view, &options, world));
                    match result {
                        Ok(description) => self.note(&description),
                        Err(error) => self.fail(&error),
                    }
                } else {
                    session_cell
                        .command(|sim_world| self.game.prepare_human(owner, view, options.human_out, sim_world));
                }
            }
            lock(&self.run).results = vec![0; count];
            0
        };
        drop(scope);
        self.note(&format!("GAME players {count} local {current}: running"));
        self.phase("loading");
        lock(&self.times).game = Some(Instant::now());
        self.observe_ticks.store(true, std::sync::atomic::Ordering::Release);
        self.game.set_run(true);
        {
            let run = lock(&self.run);
            let timeout = Duration::from_secs_f64(options.wall_timeout.max(0.0));
            let (mut run, result) =
                self.done.wait_timeout_while(run, timeout, |r| !r.finished).unwrap_or_else(|e| e.into_inner());
            if result.timed_out() && !run.finished {
                self.game.set_run(false);
                run.outcome = "wall-timeout".into();
                code = 3;
            }
        }
        self.game.set_run(false);
        if !self.game.wait_stopped(session_cell, STOP_LIMIT) {
            let outcome = lock(&self.run).outcome.clone();
            self.fail(&format!("the simulation did not stop within {} s ({outcome})", STOP_LIMIT.as_secs()));
        }
        if self.game.physics_seen(session_cell).present {
            // the final state (the physics thread has stopped between two communications ticks)
            let s = session_cell.command(|sim_world| self.take_sample(session_cell, sim_world));
            let mut run = lock(&self.run);
            if run.samples.last().is_none_or(|l| l.game_ms != s.game_ms) {
                run.samples.push(s);
            }
        }
        let line = {
            let run = lock(&self.run);
            let last = run.samples.last();
            let mut units = String::new();
            for p in last.map_or(&[][..], |s| &s.players[..]) {
                units += &format!(" {}:{}/{}", p.index, p.population, p.victory_units);
            }
            let game = lock(&self.times).game.map_or(0.0, |g| g.elapsed().as_secs_f64());
            let (pt, ms) = last.map_or((0, 0), |s| (s.pt, s.game_ms));
            format!(
                "SIM {}: PT {pt} game s {} units{units}; {game:.1} wall s in game ({:.0}x real time)",
                run.outcome,
                ms / 1000,
                realtime_factor(start_ms, ms, game)
            )
        };
        self.note(&line);
        let next_save = lock(&self.run).next_save;
        for (k, (ms, to)) in options.saves.iter().enumerate() {
            let from = self.save_path(&Self::save_name(k));
            if k >= next_save {
                self.note(&format!("SAVE {k} (game ms {ms}) not requested: the run ended before"));
            } else if !Self::copy_file(&from, to) {
                self.note(&format!("SAVE {k}: {from} not written or not copied to {to}"));
                if code == 0 {
                    code = 5;
                }
            }
        }
        self.phase("game");
        self.report_outcome(code)
    }

    /// --games: the game left as a player leaves it, then the post-game summary's exit, back to the single player
    /// menu, settled. A campaign's game returns to the campaign's scenario list first.
    fn leave_game(&self, session_cell: &crate::sim_world::WorldCell) {
        // The game takes its scenario's message along when it is left.
        let standing = StandingMessage::after(self.game.message());
        self.game.cancel_game();
        let mut last = 0;
        let mut exited = false; // (the summary's exit once: a second close, still queued, would close the next form)
        let mut backed = 0;
        let summary = self.events.form_post_game_summary;
        self.wait_past(standing, "the single player menu after the game", 120.0, || {
            let top = self.game.top_form();
            if top != last {
                self.note(&format!("UI form {top}"));
                last = top;
            }
            if top == summary && !exited {
                let exit = session_cell
                    .command(|sim_world| self.game.control_with_event(summary, PostGameEvent::Exit.into(), sim_world));
                if exit >= 0 {
                    exited = true;
                    self.click(summary, exit as u32, session_cell);
                }
            }
            // (one Back for each screen: a second, still queued, would press into the next one)
            let settled = || self.game.interface_idle() && self.game.top_form() == top;
            if let Some(back) = way_back(top).filter(|_| exited && top != backed && settled()) {
                let button = session_cell.command(|sim_world| self.game.control_with_event(top, back, sim_world));
                if button >= 0 {
                    backed = top;
                    self.click(top, button as u32, session_cell);
                }
            }
            (top == FORM_SINGLE || top == FORM_MAIN) && exited
        });
        // (what leaving posted to the interface handled; a click into a form still opening was lost)
        self.wait_for("the single player menu to settle", 30.0, || {
            self.game.interface_idle() && matches!(self.game.top_form(), FORM_SINGLE | FORM_MAIN)
        });
    }

    /// --games: the next game's line -> `Some(Ok)` a game, `Some(Err)` a bad line, None the end of the file.
    fn next_game(&self, index: usize) -> Option<Result<Options, String>> {
        let mut games = lock(&self.games);
        let file = games.as_mut()?;
        loop {
            let mut row = Vec::new();
            let n = file.read_until(b'\n', &mut row).unwrap_or(0);
            if n == 0 {
                return None;
            }
            if row.last() == Some(&b'\n') {
                row.pop();
            }
            let line = String::from_utf8_lossy(&row).into_owned();
            match options::game_of_line(&line, index, &self.base, &mut |d| {
                let _ = std::fs::create_dir(d);
            }) {
                Ok(None) => continue,
                Ok(Some(g)) => return Some(Ok(g)),
                Err(e) => return Some(Err(e)),
            }
        }
    }

    /// The driver's thread: the rules' overrides checked, the main menu awaited, then one game or the batch.
    pub fn drive(&self, session_cell: &'static crate::sim_world::WorldCell) -> ! {
        let problems = self.game.rules_problems();
        if !problems.is_empty() {
            if self.batch {
                let o = self.opt().clone();
                self.begin_game(0, &o, false, session_cell);
            }
            self.fail(&format!("--set did not apply: {}", problems.join("; ")));
        }
        self.wait_form(FORM_MAIN, 300.0);
        if !self.batch {
            let code = self.play_game(false, session_cell);
            self.quit(code);
        }
        let mut played = false; // a game ran and was not left yet
        let mut k = 0;
        while let Some(next) = self.next_game(k) {
            match next {
                Err(e) => self.marker(&format!("EE-SIM GAME {k} END 64 bad-options {e}")),
                Ok(game) => {
                    self.begin_game(k, &game, played, session_cell);
                    let left = std::mem::replace(&mut played, true);
                    if left {
                        self.leave_game(session_cell); // (a failure here is this game's: its report has the error)
                    }
                    self.start_game_output();
                    let code = self.play_game(left, session_cell);
                    let code = self.end_game_output(code);
                    if code != 0 {
                        self.quit(code); // a wall timeout leaves a game running: the rest in a new process
                    }
                }
            }
            k += 1;
        }
        self.marker(&format!("EE-SIM BATCH END {k}"));
        self.quit(0)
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

/// The unit families a sample counts (ee/EEUnitClassIDs.h).
mod kinds {
    pub const FAMILY_TOWERS: u64 = 0x25;
    pub const FAMILY_SPACE_TURRET: u64 = 0x3b;
}

/// The categories a sample counts as buildings.
pub fn is_building_category(category: EEUnitCategory) -> bool {
    use EEUnitCategory as C;
    matches!(
        category,
        C::kUnitCategoryBuilding
            | C::kUnitCategoryNavalBuilding
            | C::kUnitCategoryMiningBuilding
            | C::kUnitCategoryGate
            | C::kUnitCategoryFortress
            | C::kUnitCategoryBuildingPriest
            | C::kUnitCategorySpaceBuilding
    )
}

/// One unit's part of a sample: its category, family, wall and tower flags, hit points and attack (None: no stats).
pub struct SampleUnit {
    pub category: EEUnitCategory,
    pub family: u64,
    pub wall: bool,
    pub tower: bool,
    pub hit_points: i32,
    pub attack: Option<f32>,
}

/// A living unit counted into a player's sample (`value` its class's cost).
pub fn count_unit(p: &mut PlayerSample, u: &SampleUnit, value: i32) -> bool {
    use kinds::*;
    use EEUnitCategory as C;
    if matches!(u.category, C::kUnitCategoryAmbient | C::kUnitCategoryResource | C::kUnitCategoryProjectile) {
        return false; // the AI's path points (ambient units), resources, shots
    }
    if matches!(u.category, C::kUnitCategoryLandCitizen | C::kUnitCategoryNavalCitizen) {
        p.citizens += 1;
    } else if is_building_category(u.category) {
        p.buildings += 1;
        if u.family == FAMILY_TOWERS || u.family == FAMILY_SPACE_TURRET {
            p.towers += 1;
        }
        if u.wall && !u.tower {
            p.walls += 1;
        }
    } else {
        p.army += 1;
        if matches!(u.category, C::kUnitCategoryNaval | C::kUnitCategorySubmergedNaval | C::kUnitCategoryNavalTransport)
        {
            p.naval += 1;
        } else if matches!(
            u.category,
            C::kUnitCategoryAirplane | C::kUnitCategoryHelicopter | C::kUnitCategoryHelicopterTransport
        ) {
            p.air += 1;
        }
        if let Some(attack) = u.attack {
            p.strength = p.strength.wrapping_add(ee_sim::units::player::trunc_long(u.hit_points as f32 * attack));
        }
    }
    p.value = p.value.wrapping_add(value);
    true
}

fn sample_player(
    game: &dyn Game,
    player: &ee_sim::world::PlayerView,
    i: usize,
    human: bool,
    epoch: i32,
    sim_world: &ee_sim::World,
) -> PlayerSample {
    let saved = &player.player().saved;
    let tree = player.tech_tree_id();
    let caps: [i32; 7] = saved.resource_caps;
    let mut p = PlayerSample {
        index: i as u32,
        human,
        epoch,
        population: saved.population_count,
        victory_units: saved.end_of_game_count,
        result: saved.game_result,
        wonders: player.wonders().len() as i32,
        resources: [caps[2], caps[3], caps[4], caps[5], caps[6]],
        ..PlayerSample::default()
    };
    let mut live = Vec::new();
    crate::gamecpp::records::visit_player_units(
        player,
        |_, unit| {
            if unit.complex_key().is_none() || unit.hit_points() <= 0 {
                return;
            }
            let Some(class) = unit.class() else { return };
            let fields = &class.unit_class().fields;
            let u = SampleUnit {
                category: class.category(),
                family: class.family(),
                wall: fields.is_wall,
                tower: fields.is_tower,
                hit_points: unit.hit_points() as i32,
                attack: unit.stats().map(|s| s.upgrade().fields.attack),
            };
            live.push((u, class.technology(), class.unit_type() as u32));
        },
        sim_world,
    );
    // Pricing calls into the technology tree, after releasing the arena.
    for (u, technology, kind) in live {
        let value = if tree.is_some() { game.unit_value(player.key(), technology, kind, sim_world) } else { 0 };
        count_unit(&mut p, &u, value);
    }
    p
}
