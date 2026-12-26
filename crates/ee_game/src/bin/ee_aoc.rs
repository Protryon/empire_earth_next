//! Pure-Cargo entry point for `ee-aoc` (`cargo build --release --bin ee-aoc`).
#![cfg_attr(windows, windows_subsystem = "windows")]

// A sixth of a crowded frame went into the Windows process heap (tools/frame_bench.py --profile), and the simulation's
// share is that of ee_sim.rs.
#[cfg(windows)]
#[global_allocator]
static HEAP: mimalloc::MiMalloc = mimalloc::MiMalloc;

#[cfg(target_os = "emscripten")]
fn main() -> Result<(), String> {
    ee_game::match_worker::browser()
}

#[cfg(not(target_arch = "wasm32"))]
fn main() {
    let args: Vec<String> = std::env::args().collect();
    if let Some(mode @ ("--match-worker" | "--match-replay")) = args.get(1).map(String::as_str) {
        if let Err(e) = ee_game::match_worker::native(mode == "--match-worker") {
            eprintln!("{e}");
            std::process::exit(1);
        }
        return;
    }
    let code = ee_game::run_aoc(&args);
    ee_game::restart::start_again();
    std::process::exit(code);
}
