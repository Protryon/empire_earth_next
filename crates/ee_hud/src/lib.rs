//! In-game controls shared by the desktop and browser. No window system,
//! graphics API or simulation is required to interpret a view snapshot.
#[cfg(feature = "world")]
pub mod buttons;
#[cfg(feature = "world")]
pub mod cargo;
pub mod cycle;
#[cfg(feature = "world")]
pub mod economy;
pub mod minimap;
pub mod panel;
#[cfg(feature = "world")]
pub mod shortcuts;
pub mod unit_marks;
