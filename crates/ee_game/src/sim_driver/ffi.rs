//! The driver's C ABI (rust/game/sim_driver.h, TEST ONLY) and EE-SIM's entry ([`sim_main`], [`ee_sim_exe_main`]).

use std::ffi::CStr;
use std::io::BufReader;
use std::os::raw::{c_char, c_int};
use std::time::Instant;

use super::driver::{self, EeSimDriverEvents};
use super::host::{CppGame, Game};
use super::options::{self, Command, Options, Process};

/// The driver's answer to [`ee_sim_driver_main`] when the game goes on (the game's own entry next).
pub const EE_SIM_DRIVER_CONTINUE: c_int = -1;

/// EE-SIM's entry: the command line parsed, the driver made over the host, the output files opened, the switches
/// and the environment set -> [`EE_SIM_DRIVER_CONTINUE`], or the exit code (0 after --help, 64 a bad command
/// line, 66 a file that cannot be opened).
///
/// # Safety
/// `argv` holds `argc` NUL-ended texts.
#[no_mangle]
pub unsafe extern "C" fn ee_sim_driver_main(argc: c_int, argv: *const *const c_char) -> c_int {
    let start = Instant::now();
    let (game, events) = (CppGame, EeSimDriverEvents::game());
    let args: Vec<String> = (1..argc.max(1) as usize)
        // SAFETY: argv's entries are NUL-ended texts
        .map(|i| unsafe { CStr::from_ptr(*argv.add(i)) }.to_string_lossy().into_owned())
        .collect();
    let mut o = Options::default();
    let mut p = Process::default();
    let error = |text: String| game.write(2, format!("EE-SIM: {text}\n").as_bytes(), true);
    match options::parse_command_line(&args, &mut o, &mut p, &mut |v| game.rules_add(v), &mut |d| {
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
    let (data, config, ai_trace, games_name) = (p.data.clone(), p.config.clone(), p.ai_trace, p.games.clone());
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
    d.start_process(&data, &config, ai_trace, &games_name);
    // the game's debug strings to the driver; on Windows the fault report (POSIX: EESim.cpp's signal handler)
    ee_base::plat_core::sim::PlatDebugSetHandler(Some(ee_sim_driver_debug));
    #[cfg(windows)]
    // SAFETY: a NUL-ended text
    unsafe {
        super::fault::ee_sim_driver_fault_install(c"EE-SIM".as_ptr())
    };
    // Linux, where a bench machine has no display: SDL's dummy video driver (the hidden window needs none, and
    // nothing is presented; macOS keeps Cocoa: its windows are Metal windows, which the dummy driver refuses). The
    // GPU device the renderer still creates is any Vulkan adapter, on a machine without a GPU Mesa's lavapipe, kept
    // to one rasterizer thread (it starts one per core, and a bench runs one simulation per core). The environment
    // wins over both.
    #[cfg(all(unix, not(target_os = "macos")))]
    for (name, value) in [("SDL_VIDEO_DRIVER", "dummy"), ("LP_NUM_THREADS", "1")] {
        if std::env::var_os(name).is_none() {
            super::stdio::set_env(name, value);
        }
    }
    EE_SIM_DRIVER_CONTINUE
}

/// EESimMain (was EESim.cpp's): EE-SIM's run. The driver's options and switches ([`ee_sim_driver_main`]: the screens'
/// events, the debug output, the Windows fault report and Linux's dummy video); then on Windows the game's own
/// WinMain (hidden, no command line), whose return ends the run; on POSIX the fault report (not under a sanitizer:
/// its own report is better) and -1: the POSIX main goes on with the game (gamecpp posix_main.rs, `ee-aoc --sim`).
///
/// # Safety
/// `argv` holds `argc` NUL-ended arguments.
pub unsafe fn sim_main(argc: c_int, argv: *const *const c_char) -> c_int {
    // SAFETY: the caller's arguments
    let code = unsafe { ee_sim_driver_main(argc, argv) };
    if code != EE_SIM_DRIVER_CONTINUE {
        return code;
    }
    #[cfg(windows)]
    {
        use windows_sys::Win32::System::LibraryLoader::GetModuleHandleA;
        const SW_HIDE: i32 = 0;
        let empty: [c_char; 1] = [0];
        // SAFETY: this module's handle; an empty command line
        let result = unsafe {
            crate::gamecpp::entry::WinMain(
                GetModuleHandleA(std::ptr::null()),
                std::ptr::null_mut(),
                empty.as_ptr(),
                SW_HIDE,
            )
        };
        ee_sim_driver_game_ended(result); // (does not return)
        4
    }
    #[cfg(unix)]
    {
        if !sanitized() {
            super::fault::install_posix();
        }
        EE_SIM_DRIVER_CONTINUE
    }
}

/// A sanitizer's runtime is in the process (an `--sanitize address` or `thread` build: its own fault report).
#[cfg(unix)]
fn sanitized() -> bool {
    // SAFETY: lookups of the runtimes' entry symbols in the process
    unsafe {
        !libc::dlsym(libc::RTLD_DEFAULT, c"__asan_init".as_ptr()).is_null()
            || !libc::dlsym(libc::RTLD_DEFAULT, c"__tsan_init".as_ptr()).is_null()
    }
}

/// EE-SIM.exe's entry (Windows; was EESimMain.cpp's `main`): tools/build.py --sim links EE-SIM.exe as a console
/// program whose `main` is this (`/ALTERNATENAME:main=ee_sim_exe_main`).
///
/// # Safety
/// `argv` holds `argc` NUL-ended arguments.
#[cfg(windows)]
#[no_mangle]
pub unsafe extern "C" fn ee_sim_exe_main(argc: c_int, argv: *const *const c_char) -> c_int {
    // SAFETY: the caller's arguments
    unsafe { sim_main(argc, argv) }
}

/// The driver's thread started (EERun, after the engine and the threads are up, before the UI loop).
#[no_mangle]
pub extern "C" fn ee_sim_driver_start() {
    if let Some(d) = driver::driver() {
        std::thread::spawn(move || d.drive());
    }
}

/// After every communications tick (gPlatSimAfterTick: the physics thread, under the world's write lock).
#[no_mangle]
pub extern "C" fn ee_sim_driver_after_tick() {
    if let Some(d) = driver::driver() {
        // the sounds' mixer and scavenger run on the game's clock, so a channel is free at the same game time in
        // every run
        let physics = super::sim_host::physics();
        if physics.present {
            ee_audio::sound::managerobj::advance_game_clock(i64::from(physics.game_ms));
        }
        d.after_tick();
    }
}

/// After every physics tick of the headless loop (--dump-tick; gPhysicsAfterTickHook).
#[no_mangle]
pub extern "C" fn ee_sim_driver_tick_dump() {
    if let Some(d) = driver::driver() {
        d.tick_dump();
    }
}

/// A debug string of the game (PlatDebugSetHandler).
///
/// # Safety
/// `text` is NULL or NUL ended.
#[no_mangle]
pub unsafe extern "C" fn ee_sim_driver_debug(text: *const c_char) {
    if text.is_null() {
        return;
    }
    if let Some(d) = driver::driver() {
        // SAFETY: the caller's contract
        d.debug(unsafe { CStr::from_ptr(text) }.to_bytes());
    }
}

/// The game's own start-up returned before the driver ended the run (it was quit, or failed to start): the report
/// and the exit.
#[no_mangle]
pub extern "C" fn ee_sim_driver_game_ended(result: c_int) {
    if let Some(d) = driver::driver() {
        d.write_report(4, "the game ended before the simulation (start-up failed?)");
        d.quit(if result != 0 { result } else { 4 });
    }
}
