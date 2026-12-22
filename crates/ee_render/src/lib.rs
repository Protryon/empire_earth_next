//! The renderer: the new wgpu renderer (`renderer`) and, until R4 deletes them, the old layers around it (the
//! Graphics Engine `ge`, the graphics thread `gfx`, GX, the DX7 plug-in), the loaded models' cache and the open
//! formats (glTF, PNG).

// `c_long`/`c_ulong` are `i32`/`u32` on Windows and `i64`/`u64` on Linux and macOS: a cast or `from` that one data
// model needs is to the same type on the other. The Windows gate keeps both lints; off Windows they would flag
// only those.
#![forbid(unsafe_code)]
#![recursion_limit = "256"]
#![cfg_attr(not(windows), allow(clippy::unnecessary_cast, clippy::useless_conversion))]

/// The DX7 plug-in's emulation (R4 deletes it).
pub mod camera;

pub mod dx7;
/// The Graphics Engine's objects (R4 deletes its draw objects).
pub mod ge;
/// The Graphics Engine's named render-state, pixel-format and surface constants.
pub mod gestate;
/// The vertex arrays and the viewport's old path.
pub mod geval;
/// The graphics thread: the scene's draw lists, effects, picking.
pub mod gfx;
/// GX: the wgpu device, the adapter and the switches the renderer keeps.
pub mod gx;
/// The game's media (the model cache and the texture library), owned by the session.
pub mod media;
/// The loaded models' cache (R4.5b step 6: `GEModelManager` and `GEModel` whole): models by typed handle.
pub mod model_cache;

mod model_table;
/// The game's models and textures: glTF and PNG import, the search-path lookups, the surfaces' image files.
pub mod openformats;
/// The new renderer (docs/progress/renderer-simplification-plan.md R2): the frame description, the passes on wgpu.
pub mod renderer;
