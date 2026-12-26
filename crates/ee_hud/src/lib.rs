//! In-game controls shared by the desktop and browser. No window system,
//! graphics API or simulation is required to interpret a view snapshot.
pub mod cycle;
pub mod panel;
#[cfg(feature = "world")]
pub mod shortcuts;
