//! The app and world lane's Rust (docs/progress/r6-app-and-world.md).
//!
//! - [`game_options`]: `EEGameOptions` and `EEGameOptionsPlayer` as records, their defaults, validating copy, lobby
//!   defaults and saved game.
//! - [`settings`]: `EEGameSettings`' plain members as a record, their defaults, and config.yaml's rows read and written
//!   (the preferences' `Load` and `Save`; [`settings_ffi`]: the settings store).
//! - [`camera`]: `EECameraControl` whole: its plain members as a record, every body over a host.
//! - [`ambient`]: the ambient sounds whole (`EEAmbientSoundManager`, `EEAmbientSound`, the world analyzer's counts):
//!   records, and every decision over a host.
//! - [`map_capture`]: the capture's map records, MAPC and MAPS (TEST ONLY), over the views and the mesh.
//! - [`cheat_capture`]: the app profile's cheat sweep, CHET and CHEF (TEST ONLY).
//! - [`world_capture`]: the capture's MAPK, MAPP, MMPX, MMSN and CHLS records (TEST ONLY) of the data handed over.
//! - [`save_io`]: a saved game's primitives over a host callback (`EESavePrimitive`'s operations).

pub mod ambient;
pub mod camera;
pub mod cheat_capture;
pub mod game_options;
pub mod map_capture;
pub mod minimap;
pub mod save_io;
pub mod settings;
pub mod settings_ffi;
pub mod world_capture;

#[cfg(test)]
mod ambient_tests;
#[cfg(test)]
mod camera_tests;
#[cfg(test)]
mod game_options_tests;
#[cfg(test)]
mod settings_tests;
