//! Pure-Cargo entry point for `ee-sim` (`cargo build --release --bin ee-sim`).

mod launch;
fn main() {
    let args: Vec<String> = std::env::args().collect();
    #[cfg(all(unix, not(target_os = "macos")))]
    launch::configure_headless(&args);
    std::process::exit(ee_game::run_sim(&args));
}
