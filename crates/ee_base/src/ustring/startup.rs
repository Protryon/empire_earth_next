//! The volume and directory the game started from (`gStartupVolume`, `gStartupDirectory`), for the whole process.

use std::sync::RwLock;

use super::ByteText;

/// The volume (`directory` false) and the directory (true).
static STARTUP_PATHS: [RwLock<ByteText>; 2] = [const { RwLock::new(ByteText::new()) }; 2];

/// A copy of the startup volume (`false`) or directory (`true`).
pub fn startup_path(directory: bool) -> ByteText {
    STARTUP_PATHS[usize::from(directory)].read().unwrap_or_else(|e| e.into_inner()).clone()
}

/// Replaces the startup volume (`false`) or directory (`true`).
pub fn set_startup_path(directory: bool, value: ByteText) {
    *STARTUP_PATHS[usize::from(directory)].write().unwrap_or_else(|e| e.into_inner()) = value;
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_startup_paths_are_copies() {
        let mut copy = startup_path(true);
        let before = copy.bytes().to_vec();
        copy.append_bytes(b"\\ELSEWHERE\\");
        assert_eq!(startup_path(true).bytes(), before);
    }
}
