//! Renderer view of the session's retained graphic effect records.
use ee_data::tables::EeDataGraphicEffectFields;
use ee_sim::world::{
    game_hooks::shared,
    graphic_effects::{GraphicEffectRecord, GraphicKind},
};
use std::ffi::c_void;

pub(super) fn read_effect<T>(handle: usize, read: impl FnOnce(&GraphicEffectRecord) -> T) -> Option<T> {
    shared().graphic_effects.read(handle, read)
}
pub(super) fn set_kind(handle: usize, kind: i32) {
    shared().graphic_effects.set_kind(handle, GraphicKind(kind));
}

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
pub fn geffect_fields(index: u32) -> Option<EeDataGraphicEffectFields> {
    shared().graphic_effects.fields(index)
}
pub fn geffect_fields_by_handle(handle: u64) -> Option<EeDataGraphicEffectFields> {
    shared().graphic_effects.active_fields(handle)
}
pub fn ee_gfx_geffect_count() -> u32 {
    shared().graphic_effects.count()
}
pub fn ee_gfx_geffect_index_of(effect: *const c_void) -> u32 {
    shared().graphic_effects.index_of(effect as usize)
}
pub fn ee_gfx_geffect_sort_media(media: &[(usize, Option<u32>)]) {
    shared().graphic_effects.file_media(media)
}
pub fn ee_gfx_geffect_kind_count(kind: i32) -> u32 {
    shared().graphic_effects.kind_list(GraphicKind(kind)).len() as u32
}
pub fn ee_gfx_geffect_kind_at(kind: i32, index: i32) -> *mut c_void {
    let list = shared().graphic_effects.kind_list(GraphicKind(kind));
    std::ptr::with_exposed_provenance_mut(list.get(index as usize).copied().unwrap_or(0))
}

#[cfg(test)]
#[path = "geffect_table_tests.rs"]
mod tests;
