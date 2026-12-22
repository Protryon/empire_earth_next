//! Runtime systems for the RTS engine.

// `c_long`/`c_ulong` are the build's `long`: 32 bits on Windows, 64 on LP64, so their casts are needed on one of
// them; the platform objects' trait implementations hand raw pointers to the C ABI
#![allow(clippy::unnecessary_cast, clippy::not_unsafe_ptr_arg_deref)]

pub mod frame;
#[cfg(not(test))]
pub(crate) mod ge_direct;
pub mod graphics;
pub mod map;
pub mod minimap;
pub mod mouse;
pub mod physics;
pub mod render_objects;
pub mod roster;
pub mod tile;
pub mod units;
pub mod world;
