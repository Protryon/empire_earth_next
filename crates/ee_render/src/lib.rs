//! The renderer: the wgpu renderer (`renderer`), the scene recorded for it (`gfx`), the game window, the loaded models'
//! cache and the open formats (glTF, PNG).

#![forbid(unsafe_code)]
#![recursion_limit = "256"]

/// The game's camera: its record, and the view the frames and the simulation read.
pub mod camera;
/// The C library's number parsing and formatting, as the environment switches and the editor's texts use them.
pub mod cformat;
pub mod frame;
/// The render states' names.
pub mod gestate;
/// The graphics thread: the scene's draw lists, effects, picking.
pub mod gfx;
mod holder;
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
pub mod view;
pub mod window;
