//! Search-path lookups for glTF models and PNG textures. The shared
//! decoder lives in `ee_models`; this layer provides file resolution.

pub mod find;
pub mod layers;
pub mod model_info;
pub mod screenshot;

pub use ee_base::png::{png_to_picture, png_to_texture, Picture, PngFrame, PngTexture};
pub use ee_models::{gltf_to_model, Resolver};
