//! Renderer resources for the shared model tag reader.
use crate::model_cache::ModelCache;
use ee_sim::geom::model_handle::ModelHandle;
use ee_sim::geom::model_library::ModelReader;
pub use ee_sim::geom::tags::*;

pub struct CacheModels<'a>(pub &'a ModelCache);

impl RegistryTags for CacheModels<'_> {
    fn registry(&self) -> &ModelReader {
        self.0.tag_models()
    }

    /// The player colour in the model's root's draw state (R4.5b step 2: not on the GE material).
    fn color_material(&self, model: ModelHandle, i: usize, color: [f32; 3]) {
        self.0.with_root_draw(model, |d, path| d.set_material_color(path, i, color));
    }
    fn retain_tag(&self, model: ModelHandle) {
        self.0.reference(model)
    }
    fn release_tag(&self, model: ModelHandle) {
        self.0.dereference(model)
    }
}
