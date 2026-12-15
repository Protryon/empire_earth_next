//! Renderer view of the session's retained graphic effect records.
#[cfg(test)]
use ee_data::tables::EeDataGraphicEffectFields;
use ee_sim::world::game_hooks::shared;
#[cfg(test)]
use ee_sim::world::graphic_effects::GraphicKind;
use std::ffi::c_void;

#[cfg(test)]
pub(crate) struct TestEffect(pub usize);
#[cfg(test)]
impl TestEffect {
    pub(crate) fn new(fields: EeDataGraphicEffectFields, object: usize) -> Self {
        Self(shared().graphic_effects.fixture(fields, object))
    }
}
#[cfg(test)]
impl Drop for TestEffect {
    fn drop(&mut self) {
        shared().graphic_effects.release(self.0);
    }
}

pub fn ee_gfx_geffect_get(index: u32) -> *mut c_void {
    std::ptr::with_exposed_provenance_mut(shared().graphic_effects.get(index))
}
pub fn ee_gfx_geffect_index_of(effect: *const c_void) -> u32 {
    shared().graphic_effects.index_of(effect as usize)
}
pub fn ee_gfx_geffect_sort_media(media: &[(usize, Option<u32>)]) {
    shared().graphic_effects.file_media(media)
}
#[cfg(test)]
#[path = "geffect_table_tests.rs"]
mod tests;
