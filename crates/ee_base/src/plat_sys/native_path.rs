//! POSIX: the game's paths on the native file system, through PlatPath (`plat_core::path`). Isolated here so that
//! the unit tests can substitute a stand-in for it.

use std::ffi::{CStr, CString};

/// Records a path conversion's failure as the last error (`ERROR_PATH_NOT_FOUND`, `ERROR_FILENAME_EXCED_RANGE`).
#[cfg(not(test))]
fn record(error: &std::io::Error) {
    use crate::plat_sys::last_error;
    last_error::set(match error.raw_os_error() {
        Some(errno) => last_error::from_errno(errno),
        None if error.kind() == std::io::ErrorKind::InvalidInput => last_error::ERROR_FILENAME_EXCED_RANGE,
        None => last_error::ERROR_PATH_NOT_FOUND,
    });
}

/// Resolves a game-path byte slice to a native `CString`.
pub fn to_native_bytes(path: &[u8]) -> Option<CString> {
    #[cfg(not(test))]
    {
        use std::os::unix::ffi::OsStringExt;
        let native = crate::plat_core::path::native_path(path).map_err(|e| record(&e)).ok()?;
        CString::new(native.into_os_string().into_vec()).ok()
    }
    #[cfg(test)]
    {
        stand_in::to_native_bytes(path)
    }
}

/// `PlatPosix::GameForm`: the game form of a native absolute path -> `None` (with the last error set) when no volume
/// contains it.
pub fn to_game_form(native: &CStr) -> Option<Vec<u8>> {
    #[cfg(not(test))]
    {
        use std::os::unix::ffi::OsStrExt;
        let native = std::path::Path::new(std::ffi::OsStr::from_bytes(native.to_bytes()));
        crate::plat_core::path::game_path(native).map_err(|e| record(&e)).ok()
    }
    #[cfg(test)]
    {
        Some(stand_in::to_game_form_bytes(native.to_bytes()))
    }
}

/// A stand-in for PlatPath in `cargo test`: volumes map to the root, separators become '/', no case lookup (that is
/// PlatPath's job and its own tests'), the tail as written.
#[cfg(test)]
mod stand_in {
    use std::ffi::CString;

    pub fn to_native_bytes(path: &[u8]) -> Option<CString> {
        if path.is_empty() {
            crate::plat_sys::last_error::set(crate::plat_sys::last_error::ERROR_PATH_NOT_FOUND);
            return None;
        }
        let mut text = path.to_vec();
        if text.len() >= 2 && text[0].is_ascii_alphabetic() && text[1] == b':' {
            text.drain(..2);
        }
        let mut out: Vec<u8> = text.iter().map(|&c| if c == b'\\' { b'/' } else { c }).collect();
        while out.len() > 1 && out.last() == Some(&b'/') {
            out.pop();
        }
        if out.first() != Some(&b'/') {
            let mut full = std::env::current_dir().expect("cwd").into_os_string().into_encoded_bytes();
            full.push(b'/');
            full.extend_from_slice(&out);
            out = full;
        }
        CString::new(out).ok()
    }

    pub fn to_game_form_bytes(bytes: &[u8]) -> Vec<u8> {
        let mut out = b"C:".to_vec();
        out.extend(bytes.iter().map(|&c| if c == b'/' { b'\\' } else { c }));
        out
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn stubs_map_a_game_path_both_ways() {
        let native = stand_in::to_native_bytes(b"C:\\tmp\\x\\").unwrap();
        assert_eq!(native.as_bytes(), b"/tmp/x");
        let game = to_game_form(&native).unwrap();
        assert_eq!(game, b"C:\\tmp\\x");
    }

    #[test]
    fn empty_path_fails_with_the_error_set() {
        assert!(stand_in::to_native_bytes(b"").is_none());
        assert_eq!(crate::plat_sys::last_error::get(), crate::plat_sys::last_error::ERROR_PATH_NOT_FOUND);
    }
}
