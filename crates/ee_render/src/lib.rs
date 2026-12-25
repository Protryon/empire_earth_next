//! The renderer: the wgpu renderer (`renderer`), the scene recorded for it (`scene`, `effects`), the game window, the
//! loaded models' cache and the open formats (glTF, PNG).

#![forbid(unsafe_code)]
#![recursion_limit = "256"]

/// The game's camera: its record, and the view the frames and the simulation read.
pub mod camera;
/// The C library's number parsing and formatting, as the environment switches and the editor's texts use them.
pub mod cformat;
/// The effects: smoke, fire, tracers, weather, decals, the icons over units.
pub mod effects;
/// A frame of the game: what it shows, reckoned before anything is drawn.
pub mod frame;
/// The render states' names.
pub mod gestate;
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
/// The 3D scene as draws: units, map objects, shadows, sky, and the draw list they go into.
pub mod scene;
/// The game window and its size.
pub mod view;
pub mod window;
