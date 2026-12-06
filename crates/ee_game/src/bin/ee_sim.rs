//! Pure-Cargo entry point for `ee-sim` (`cargo build --release --bin ee-sim`).

#[cfg(windows)]
fn main() {
    use std::ffi::{c_char, c_int, CString};

    let c_args: Vec<CString> = std::env::args().map(|s| CString::new(s).unwrap_or_default()).collect();
    let ptrs: Vec<*const c_char> = c_args.iter().map(|s| s.as_ptr()).collect();
    // SAFETY: `ptrs` holds `ptrs.len()` valid NUL-terminated C strings.
    #[cfg(windows)]
    let code = unsafe { ee_game::sim_driver::ffi::ee_sim_exe_main(ptrs.len() as c_int, ptrs.as_ptr()) };
    #[cfg(not(windows))]
    let code = unsafe { ee_game::gamecpp::posix_main::ee_game_main(ptrs.len() as c_int, ptrs.as_ptr()) };
    std::process::exit(code);
}

/// `ee_sim_exe_main` is the Windows console entry; on POSIX the game's own `ee-aoc --sim` path runs the sim.
#[cfg(not(windows))]
fn main() {
    eprintln!("ee-sim is built for Windows; use `ee-aoc --sim` on this platform.");
    std::process::exit(1);
}
