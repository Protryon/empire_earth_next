//! Pure-Cargo entry point for `ee-aoc` (`cargo build --release --bin ee-aoc`).
#![cfg_attr(windows, windows_subsystem = "windows")]

use std::ffi::CString;

#[cfg(windows)]
fn main() {
    let args: Vec<String> = std::env::args().skip(1).collect();
    let cmd = CString::new(args.join(" ")).unwrap_or_default();
    // SAFETY: GetModuleHandleW(null) returns the current exe's HINSTANCE; `cmd` is NUL-terminated.
    let code = unsafe {
        let inst = windows_sys::Win32::System::LibraryLoader::GetModuleHandleW(core::ptr::null());
        ee_game::gamecpp::entry::ee_gamecpp_entry_run(inst, cmd.as_ptr())
    };
    std::process::exit(code);
}

#[cfg(not(windows))]
fn main() {
    let c_args: Vec<CString> = std::env::args().map(|s| CString::new(s).unwrap_or_default()).collect();
    let ptrs: Vec<*const std::ffi::c_char> = c_args.iter().map(|s| s.as_ptr()).collect();
    // SAFETY: `ptrs` holds `ptrs.len()` valid NUL-terminated C strings.
    let code = unsafe { ee_game::gamecpp::posix_main::ee_game_main(ptrs.len() as std::ffi::c_int, ptrs.as_ptr()) };
    std::process::exit(code);
}
