//! Driver streams use the same native descriptors as the batch log.
pub use ee_game_platform::stdio::SavedStderr;
#[cfg(not(test))]
pub use ee_game_platform::stdio::{quit, write};

#[cfg(test)]
pub fn write(_: i32, _: &[u8], _: bool) {}
#[cfg(test)]
pub fn quit(code: i32) -> ! {
    std::process::exit(code)
}
