//! Driver streams use the same native descriptors as the batch log.
#[cfg(not(test))]
pub use ee_game_platform::stdio::{quit, write};
pub use ee_game_platform::stdio::{Output, SavedStderr};

#[cfg(test)]
pub fn write(_: Output, _: &[u8]) {}
#[cfg(test)]
pub fn quit(code: i32) -> ! {
    std::process::exit(code)
}
