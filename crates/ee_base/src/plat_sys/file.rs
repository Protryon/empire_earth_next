//! The file layer `fs` (FSFile, FSFileSpec, the archives) still calls: handles, directory searches and mappings
//! with Win32's results and last error. New code uses [`game_file`](crate::plat_sys::game_file) (std::fs, Result);
//! this module goes once `fs` is on std::fs. Paths are byte strings in the game's form: Win32 hands them to the ANSI
//! file functions unchanged, POSIX resolves them first (`native_path`).
//!
//! - `platform` (`file_win32.rs` / `file_posix.rs`) holds the OS file-system calls (`CreateFileA`, `FindFirstFileA`,
//!   `CreateFileMappingA` on Windows; std::fs, `mmap` on POSIX).
//! - Handles: on Win32 a `PlatFile*` is the file `HANDLE`, a `PlatFind*` the search `HANDLE` and a `PlatFileMapping*`
//!   the mapping `HANDLE`; on POSIX each is an id in a table, never dereferenced.
//! - `fopen` returns a C runtime `FILE*` (the text mode's CR LF read as LF on POSIX too).

#[cfg(unix)]
#[path = "file_posix.rs"]
mod platform;
#[cfg(windows)]
#[path = "file_win32.rs"]
mod platform;

/// The handle-based operations (`fs`'s FSFileSpec and archives).
pub mod imp {
    pub use super::platform::*;
}

/// The path operations over `&CStr` / slices (`fs`'s FSFileSpec).
pub mod safe {
    pub use super::platform::{
        copy_file, create_directory, create_temp_file, delete_file, file_create_new, file_exists, file_open,
        find_first, fopen, get_current_directory, get_temp_directory, path_get_attributes, path_set_attributes,
        read_bytes, read_text, remove_directory,
    };
}

#[cfg(test)]
#[path = "file_tests.rs"]
mod tests;
