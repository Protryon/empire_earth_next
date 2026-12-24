//! Pure-Cargo entry point for `ee-aoc` (`cargo build --release --bin ee-aoc`).
#![cfg_attr(windows, windows_subsystem = "windows")]

// A sixth of a crowded frame went into the Windows process heap (tools/frame_bench.py --profile), and the simulation's
// share is that of ee_sim.rs.
#[cfg(windows)]
#[global_allocator]
static HEAP: mimalloc::MiMalloc = mimalloc::MiMalloc;

fn main() {
    let args: Vec<String> = std::env::args().collect();
    let code = ee_game::run_aoc(&args);
    ee_game::restart::start_again();
    std::process::exit(code);
}
