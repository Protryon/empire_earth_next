//! The sound manager, the mixer and the music engine.

#![forbid(unsafe_code)]

/// The music engine: a DirectMusic performance on rustysynth (the port of dmusic). No C interface.
pub mod dmusic;
/// The crate ee_mixer before the restructure.
pub mod mixer;
/// The crate ee_sound before the restructure.
pub mod sound;
