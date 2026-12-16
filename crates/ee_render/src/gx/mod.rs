//! GX: the subset of DirectDraw 7 and Direct3D 7 the old UI's 2D, the present and the last D3D draws (the effects'
//! screen lines) still go through, on wgpu, until R4 deletes it (docs/progress/renderer-simplification-plan.md).
//!
//! Layout: `abi` (the descriptions and constants), `format`/`keys`/`uniform`/`modes`/`surface`/`stats`/`shaders` (pure
//! logic, unit tested against golden values from the C++), `gx`/`device`/`directdraw` (the object model over a `Backend`
//! and a `Platform`, tested against fakes), `gpu` (the wgpu `Backend`, thin, on the device `renderer::gpu` chooses;
//! device tests skip when no adapter is reachable), `plat` (the real `Platform`) and `ffi` (the objects by typed id
//! behind `renderer::system`'s lock; compiled out of `cargo test`).

// `c_ulong` is `u32` on Windows and `u64` elsewhere: the casts that are no-ops on one platform are needed on the other
#![allow(clippy::unnecessary_cast)]

pub mod abi;
/// cbindgen:ignore
pub mod cformat;
/// cbindgen:ignore
pub mod consts;
/// cbindgen:ignore
pub mod device;
/// cbindgen:ignore
pub mod directdraw;
/// cbindgen:ignore
pub mod format;
/// cbindgen:ignore
pub mod gpu;
/// cbindgen:ignore
#[allow(clippy::module_inception)] // the module was the crate ee_gx
pub mod gx;
/// cbindgen:ignore
pub mod keys;
/// cbindgen:ignore
pub mod modes;
/// cbindgen:ignore
pub mod plat;
/// cbindgen:ignore
pub mod shaders;
/// cbindgen:ignore
pub mod stats;
/// cbindgen:ignore
pub mod surface;
/// cbindgen:ignore
pub mod uniform;

#[cfg(not(test))]
pub mod ffi;

#[cfg(test)]
mod fake;
#[cfg(test)]
mod gx_tests;
