//! Native services for the game executable and its headless driver.
//! No dependencies on game, rendering or simulation state.

pub mod crash_report;
pub mod fault;
pub mod locale;
pub mod stdio;

#[cfg(windows)]
mod windows;
#[cfg(windows)]
pub use windows::*;
#[cfg(windows)]
pub mod splash;
