//! The driver's hooks (TEST ONLY) and EE-SIM's entry ([`sim_main`]).

use std::ffi::CStr;
use std::io::BufReader;
use std::time::Instant;

use super::driver::{self, EeSimDriverEvents};
use super::host::{CppGame, Game};
use super::options::{self, Command, Options, Process};

/// The driver's answer to [`sim_driver_main`] when the game goes on (the game's own entry next).
pub const EE_SIM_DRIVER_CONTINUE: i32 = -1;

/// EE-SIM's entry: the command line parsed, the driver made over the host, the output files opened, the switches
/// and the environment set -> [`EE_SIM_DRIVER_CONTINUE`], or the exit code (0 after --help, 64 a bad command
/// line, 66 a file that cannot be opened).
pub fn sim_driver_main(owner: &crate::sim_world::WorldCell, args: &[String]) -> i32 {
    let start = Instant::now();
    let (game, events) = (CppGame, EeSimDriverEvents::game());
    let mut o = Options::default();
    let mut p = Process::default();
    let error = |text: String| game.write(2, format!("EE-SIM: {text}\n").as_bytes(), true);
    match options::parse_command_line(args, &mut o, &mut p, &mut |v| game.rules_add(v), &mut |d| {
        let _ = std::fs::create_dir(d);
    }) {
        Command::Run => {}
        Command::Help => {
            game.write(1, options::USAGE.as_bytes(), true);
            return 0;
        }
        Command::Bad(e, code) => {
            error(e);
            return code;
        }
    }
    let games: Option<Box<dyn std::io::BufRead + Send>> = if p.games.is_empty() {
        None
    } else if p.games == "-" {
        Some(Box::new(BufReader::new(std::io::stdin())))
    } else {
        match std::fs::File::open(&p.games) {
            Ok(f) => Some(Box::new(BufReader::new(f))),
            Err(_) => {
                error(format!("cannot read --games {}", p.games));
                return 66;
            }
        }
    };
    let d = match driver::install(Box::new(game), events, o, p, games, start) {
        Ok(d) => d,
        Err(e) => {
            CppGame.write(
                2,
                format!(
                    "EE-SIM: {e}
"
                )
                .as_bytes(),
                true,
            );
            return 66;
        }
    };
    d.start_process(owner);
    // the game's debug strings to the driver; on Windows the fault report (POSIX: EESim.cpp's signal handler)
    ee_base::plat_core::sim::set_debug_handler(ee_sim_driver_debug);
    #[cfg(windows)]
    super::fault::install("EE-SIM");
    EE_SIM_DRIVER_CONTINUE
}

/// EESimMain (was EESim.cpp's): EE-SIM's run. The driver's options and switches ([`sim_driver_main`]: the screens'
/// events, the debug output, the Windows fault report and Linux's dummy video); then on Windows the game's own
/// [`crate::gamecpp::entry::run`] (no command line), whose return ends the run; on POSIX the fault report (not under
/// a sanitizer: its own report is better) and -1: the POSIX main goes on with the game (gamecpp posix_main.rs,
/// `ee-aoc --sim`).
pub fn sim_main(owner: &'static crate::sim_world::WorldCell, args: &[String]) -> i32 {
    let cli = if args.len() > 1 { &args[1..] } else { &[] };
    let code = sim_driver_main(owner, cli);
    if code != EE_SIM_DRIVER_CONTINUE {
        return code;
    }
    #[cfg(windows)]
    {
        let result = crate::gamecpp::entry::run(owner, "");
        ee_sim_driver_game_ended(result); // (does not return)
        4
    }
    #[cfg(unix)]
    {
        if !super::fault::sanitized() {
            super::fault::install_posix();
        }
        EE_SIM_DRIVER_CONTINUE
    }
}

/// The driver's thread started (EERun, after the engine and the threads are up, before the UI loop).
pub fn ee_sim_driver_start(owner: &'static crate::sim_world::WorldCell) {
    if let Some(d) = driver::driver() {
        let driver = std::thread::Builder::new().name("driver".into());
        driver.spawn(move || d.drive(owner)).expect("the driver's thread");
    }
}

/// What the mods hear as a frame's time without frames.
const TICK_MILLISECONDS: f32 = 50.0;

/// The physics thread advances audio and driver state on the same session clock.
pub fn ee_sim_driver_after_tick(
    d: &driver::Driver,
    owner: &crate::sim_world::WorldCell,
    shared: &ee_sim::world::game_hooks::SharedWorld,
    map: &mut crate::rts::minimap::WorkingMap,
    sim_world: &mut ee_sim::World,
) {
    ee_audio::sound::managerobj::advance_game_clock(i64::from(sim_world.saved_physics().mGameTime));
    // (no frame is drawn, but what the mods do at one must change nothing here either)
    crate::mods::presentation::frame(sim_world, TICK_MILLISECONDS);
    d.after_tick(owner, shared, map, sim_world);
}

/// After every physics tick (--dump-tick).
pub fn ee_sim_driver_tick_dump(owner: &crate::sim_world::WorldCell, sim_world: &mut ee_sim::World) {
    if let Some(d) = driver::driver() {
        d.tick_dump(owner, sim_world);
    }
}

/// A debug string of the game (set_debug_handler).
pub fn ee_sim_driver_debug(text: &CStr) {
    if let Some(d) = driver::driver() {
        d.debug(text.to_bytes());
    }
}

/// The game's own start-up returned before the driver ended the run (it was quit, or failed to start): the report
/// and the exit.
pub fn ee_sim_driver_game_ended(result: i32) {
    if let Some(d) = driver::driver() {
        d.write_report(4, "the game ended before the simulation (start-up failed?)");
        d.quit(if result != 0 { result } else { 4 });
    }
}
