//! Pure-Cargo entry point for `ee-sim` (`cargo build --release --bin ee-sim`).

mod launch;

// 6% of a benchmark game went into the Windows process heap, a third of that for Lua (ee_lua allocates through the
// global allocator too). The game keeps the system's heap: a tick is a small part of its frame.
#[cfg(windows)]
#[global_allocator]
static HEAP: mimalloc::MiMalloc = mimalloc::MiMalloc;

fn main() {
    let args: Vec<String> = std::env::args().collect();
    #[cfg(all(unix, not(target_os = "macos")))]
    launch::configure_headless(&args);
    std::process::exit(ee_game::run_sim(&args));
}
