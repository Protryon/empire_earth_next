//! Pure-Cargo entry point for `ee-aoc` (`cargo build --release --bin ee-aoc`).
#![cfg_attr(windows, windows_subsystem = "windows")]

mod launch;
fn main() {
    let args: Vec<String> = std::env::args().collect();
    #[cfg(all(unix, not(target_os = "macos")))]
    launch::configure_headless(&args);
    std::process::exit(ee_game::run_aoc(&args));
}
