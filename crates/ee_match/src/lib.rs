//! Installed game data and the match session shared by desktop and browser workers.
#![forbid(unsafe_code)]

pub mod catalog;

#[cfg(feature = "session")]
mod session;
#[cfg(feature = "session")]
pub use session::*;
