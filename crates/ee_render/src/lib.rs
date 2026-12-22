//! The renderer: the wgpu renderer (`renderer`), the scene recorded for it (`gfx`, and what is left of the original's
//! Graphics Engine in `ge`), the game window, the loaded models' cache and the open formats (glTF, PNG).

// `c_long`/`c_ulong` are `i32`/`u32` on Windows and `i64`/`u64` on Linux and macOS: a cast or `from` that one data
// model needs is to the same type on the other. The Windows gate keeps both lints; off Windows they would flag
// only those.
#![forbid(unsafe_code)]
#![recursion_limit = "256"]
#![cfg_attr(not(windows), allow(clippy::unnecessary_cast, clippy::useless_conversion))]

/// The game's camera: its record, and the view the frames and the simulation read.
pub mod camera;
/// The C library's number parsing and formatting, as the environment switches and the editor's texts use them.
pub mod cformat;
/// What is left of the original's Graphics Engine: the light, the built models' geometry, the pixel formats.
pub mod ge;
/// The Graphics Engine's named render-state, pixel-format and surface constants.
pub mod gestate;
/// The vertex arrays and the viewport's old path.
pub mod geval;
/// The graphics thread: the scene's draw lists, effects, picking.
pub mod gfx;
/// The game's media (the model cache and the texture library), owned by the session.
pub mod media;
/// The loaded models' cache (R4.5b step 6: `GEModelManager` and `GEModel` whole): models by typed handle.
pub mod model_cache;

mod model_table;
/// The game's models and textures: glTF and PNG import, the search-path lookups, the surfaces' image files.
pub mod openformats;
/// The new renderer (docs/progress/renderer-simplification-plan.md R2): the frame description, the passes on wgpu.
pub mod renderer;
/// The game window and its size.
pub mod window;
