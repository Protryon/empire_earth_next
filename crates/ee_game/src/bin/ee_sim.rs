//! Pure-Cargo entry point for `ee-sim` (`cargo build --release --bin ee-sim`).

use std::ffi::{c_char, c_int, CString};

fn main() {
    let c_args: Vec<CString> = std::env::args().map(|s| CString::new(s).unwrap_or_default()).collect();
    let ptrs: Vec<*const c_char> = c_args.iter().map(|s| s.as_ptr()).collect();
    // SAFETY: `ptrs` holds `ptrs.len()` valid NUL-terminated C strings.
    let code = unsafe { sim_entry(ptrs.len() as c_int, ptrs.as_ptr()) };
    std::process::exit(code);
}

/// EE-SIM.exe's entry on Windows.
///
/// # Safety
/// `argv` holds `argc` NUL-ended arguments.
#[cfg(windows)]
unsafe fn sim_entry(argc: c_int, argv: *const *const c_char) -> c_int {
    // SAFETY: the caller's arguments
    unsafe { ee_game::sim_driver::ffi::ee_sim_exe_main(argc, argv) }
}

/// The POSIX main, which runs EE-SIM for an executable named `ee-sim*` (posix_main.rs `sim_skip`).
///
/// # Safety
/// `argv` holds `argc` NUL-ended arguments.
#[cfg(not(windows))]
unsafe fn sim_entry(argc: c_int, argv: *const *const c_char) -> c_int {
    // SAFETY: the caller's arguments
    unsafe { ee_game::gamecpp::posix_main::ee_game_main(argc, argv) }
}
