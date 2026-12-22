//! The volume and directory the game started from (`gStartupVolume`, `gStartupDirectory`): found once, at the start.

use std::sync::OnceLock;

use super::ByteText;

/// The volume and the directory.
static STARTUP_PATHS: OnceLock<[ByteText; 2]> = OnceLock::new();

/// The startup volume (`directory` false) or directory (true); empty until [`set_startup_paths`].
pub fn startup_path(directory: bool) -> &'static ByteText {
    static UNSET: ByteText = ByteText::new();
    STARTUP_PATHS.get().map_or(&UNSET, |paths| &paths[usize::from(directory)])
}

/// Sets both for the rest of the process (a second start keeps the first's).
pub fn set_startup_paths(volume: ByteText, directory: ByteText) {
    let _ = STARTUP_PATHS.set([volume, directory]);
}
