//! PlatFile (`include/platform/PlatFile.h`): files, directories, directory search. Paths are byte strings in the
//! game's form: Win32 hands them to the ANSI file functions unchanged, POSIX resolves them first (`native_path`).
//!
//! # FFI containment and invariants
//! - `imp` (`file_win32.rs` / `file_posix.rs`) isolates all OS file-system syscalls (`CreateFileA`, `FindFirstFileA`,
//!   `CreateFileMappingA` on Windows; `open`, `opendir`, `mmap` on POSIX).
//! - Handle encoding on Win32: `PlatFile*` is the Win32 file `HANDLE`, `PlatFind*` is the search `HANDLE`, and
//!   `PlatFileMapping*` is the mapping `HANDLE`. On POSIX, each is a heap-allocated record freed by its matching
//!   close/unmap call.
//! - `PlatFOpen` returns a CRT `FILE*` (used by callers needing C stdio text-mode semantics).

#[cfg(unix)]
#[path = "file_posix.rs"]
pub mod imp;
#[cfg(windows)]
#[path = "file_win32.rs"]
pub mod imp;

/// Safe Rust wrappers over `PlatFile` path operations (slice / `&CStr` inputs instead of raw pointers).
pub mod safe {
    use super::imp;
    use crate::plat_sys::constants::{PlatFileResult, PlatFindData};
    use std::ffi::{c_void, CStr};

    pub use imp::{copy_file, create_temp_file, file_create_new, get_temp_directory, remove_directory};

    pub fn path_get_attributes(path: &CStr) -> u32 {
        // SAFETY: `path` is NUL-terminated.
        unsafe { imp::PlatPathGetAttributes(path.as_ptr()) }
    }

    pub fn path_set_attributes(path: &CStr, attributes: u32) -> bool {
        // SAFETY: `path` is NUL-terminated.
        unsafe { imp::PlatPathSetAttributes(path.as_ptr(), attributes) != 0 }
    }

    pub fn delete_file(path: &CStr) -> bool {
        // SAFETY: `path` is NUL-terminated.
        unsafe { imp::PlatDeleteFile(path.as_ptr()) != 0 }
    }

    pub fn create_directory(path: &CStr) -> PlatFileResult {
        // SAFETY: `path` is NUL-terminated.
        unsafe { imp::PlatCreateDirectory(path.as_ptr()) }
    }

    pub fn get_current_directory(out: &mut [u8]) -> u32 {
        // SAFETY: `out` is writable for `out.len()` bytes.
        unsafe { imp::PlatGetCurrentDirectory(out.as_mut_ptr().cast(), out.len() as u32) }
    }

    pub fn file_open(path: &CStr, access: u32) -> *mut imp::PlatFile {
        // SAFETY: `path` is NUL-terminated.
        unsafe { imp::PlatFileOpen(path.as_ptr(), access) }
    }

    pub fn fopen(path: &CStr, mode: &CStr) -> *mut c_void {
        // SAFETY: `path` and `mode` are NUL-terminated.
        unsafe { imp::PlatFOpen(path.as_ptr(), mode.as_ptr()) }
    }

    pub fn find_first(pattern: &CStr, out: &mut PlatFindData) -> *mut imp::PlatFind {
        // SAFETY: `pattern` is NUL-terminated and `out` is writable.
        unsafe { imp::PlatFindFirst(pattern.as_ptr(), out) }
    }
}

#[cfg(test)]
#[path = "file_tests.rs"]
mod tests;
