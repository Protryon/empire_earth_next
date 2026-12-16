//! Ownership of image links, unit references and media during load and repair.
use super::dm_body::{free, DmHost, Records};
use ee_base::fs::field_io::FieldIo;

/// Only supplied links are changed. A supplied zero clears a link.
#[derive(Default, Debug, Clone, Copy, PartialEq, Eq)]
pub struct Links {
    pub unit: Option<u64>,
    pub player: Option<u64>,
    pub tile: Option<u64>,
}
/// The fields needed immediately after updating links. A simple image has no
/// model tail; a complex one carries the transform and any pre-existing values
/// required by partial file reads.
#[derive(Default)]
pub struct LinkedImage {
    pub unit: u64,
    pub complex: Option<super::obj_fields::EeUnitsComplexDopFields>,
}

/// Snapshot a simple image's model in the same phase that resolves its unit.
/// Keep the session alive through media delivery, never the arena borrow.
pub struct ImageMedia {
    pub unit: u64,
    pub(super) model: Option<(std::sync::Arc<crate::world::game_hooks::SharedWorld>, usize)>,
}

impl ImageMedia {
    pub(super) fn read(world: &crate::World, unit: u64, complex: bool) -> Self {
        let model = if complex {
            None
        } else {
            super::rec::unit_in(world, unit)
                .and_then(|u| world.upgrade(crate::ids::StatsHandle::opt_u64(u.unit.mStats)))
                .map(|stats| (world.shared.clone(), stats.model_handle() as usize))
        };
        Self { unit, model }
    }
}

pub(super) struct BindSource(pub Links);
impl super::dop_records::RecordUpdate for BindSource {
    type Output = (bool, ImageMedia);
    fn apply(self, world: &mut crate::World, target: u64) -> Self::Output {
        let linked = self.0.apply(world, target);
        let complex = linked.complex.is_some();
        (complex, ImageMedia::read(world, linked.unit, complex))
    }
}

pub trait ImageRecord: DmHost {
    fn bind_source(&mut self, image: u64, links: Links) -> (bool, ImageMedia);
    fn update(&mut self, image: u64, links: Links) -> LinkedImage;
    fn reference(&mut self, unit: u64);
    fn release(&mut self, unit: u64);
    fn media(&mut self, media: ImageMedia, load: bool);
    fn restore_source(&mut self, image: u64, id: u32) -> u64;
    fn restore_viewer(
        &mut self,
        image: u64,
        index: i32,
        source_found: bool,
    ) -> (bool, super::dm_body::Image, ImageMedia);
}

pub(super) fn release_references<H: ImageRecord + ?Sized>(h: &mut H, media: ImageMedia, complex: bool) {
    let unit = media.unit;
    if unit != 0 {
        if !complex {
            h.media(media, false);
        }
        h.release(unit);
    }
}

impl Links {
    pub(super) const CLEAR: Self = Self { unit: Some(0), player: Some(0), tile: Some(0) };
}

pub(super) fn clear<H: ImageRecord + ?Sized>(
    h: &mut H,
    d: u64,
    media: ImageMedia,
    complex: bool,
) -> Option<crate::world::unit_class_fields::GraphicObjectHandle> {
    release_references(h, media, complex);
    h.update(d, Links::CLEAR).complex.map(|c| c.mModel)
}

/// Link the image and return whether its complex tail needs initialization.
pub fn initialize<H: ImageRecord + ?Sized>(h: &mut H, d: u64, unit: u64, player: u64, tile: u64) -> bool {
    let (complex, media) = h.bind_source(d, Links { unit: Some(unit), player: Some(player), tile: None });
    if !complex {
        h.media(media, true)
    }
    h.reference(unit);
    h.update(d, Links { tile: Some(tile), ..Default::default() });
    complex
}

/// Bind the viewer before retaining the source. Only the target's original
/// kind survives that callback; both source links must be resolved again.
pub(super) struct BeginCopy {
    pub other: u64,
    pub player: u64,
}

impl super::dop_records::RecordUpdate for BeginCopy {
    type Output = (bool, u64);
    fn apply(self, world: &mut crate::World, target: u64) -> Self::Output {
        let linked = Links { player: Some(self.player), ..Default::default() }.apply(world, target);
        (linked.complex.is_some(), world.image(self.other).unit)
    }
}

pub(super) struct CopyLinks(pub u64);
impl super::dop_records::RecordUpdate for CopyLinks {
    type Output = (bool, ImageMedia);
    fn apply(self, world: &mut crate::World, target: u64) -> Self::Output {
        let source = world.image(self.0);
        BindSource(Links { unit: Some(source.unit), tile: Some(source.tile), player: None }).apply(world, target)
    }
}

/// The saved unit ID is transferred even on a short read. Only the
/// viewer index status controls whether a complex tail follows.
pub(super) fn load(world: &mut crate::World, image: u64, file: &mut impl FieldIo) -> (i32, LinkedImage) {
    use super::dop_records::RecordUpdate;
    let mut id = 0;
    file.read_u32(&mut id);
    Links { unit: Some(u64::from(id)), ..Default::default() }.apply(world, image);
    let mut index = 0;
    let status = file.read_i32(&mut index);
    let linked = Links { player: Some(index as u64), ..Default::default() }.apply(world, image);
    (status, linked)
}

#[derive(Default, Clone, Copy)]
pub(super) struct SavedImage {
    pub unit: u32,
    pub player: i32,
    pub model: Option<u32>,
}

pub(super) fn repair_pointers<H: ImageRecord + ?Sized>(h: &mut H, d: u64, saved: SavedImage) -> i64 {
    let unit = h.restore_source(d, saved.unit);
    if unit != 0 {
        h.reference(unit)
    }
    let (linked, image, media) = h.restore_viewer(d, saved.player, unit != 0);
    if !linked {
        if image.complex {
            return 9;
        }
        // A surviving unit's media must balance the unload performed by clear.
        if image.unit != 0 {
            h.media(media, true)
        }
        free(h, d);
    } else if !image.complex {
        h.media(media, true);
    }
    0
}

#[derive(Default)]
pub(super) struct SaveRecord<T> {
    pub ids: Option<(u32, u32)>,
    pub tail: Option<T>,
}

pub(super) trait SaveView {
    type Tail;
    fn save_record(&self, handle: u64) -> SaveRecord<Self::Tail>;
}

/// The scalar file writes go directly to disk or memory. Copy all fields
/// before starting I/O, and stop at the first failed write. A missing live
/// ID skips the base only, leaving a complex image's tail intact.
pub(super) fn save<T>(image: SaveRecord<T>, file: &mut impl FieldIo) -> Result<Option<T>, i32> {
    if let Some((unit, viewer)) = image.ids {
        let status = file.write_u8(u8::from(image.tail.is_some()));
        if status != 0 {
            return Err(status);
        }
        for id in [unit, viewer] {
            let status = file.write_u32(id);
            if status != 0 {
                return Err(status);
            }
        }
    }
    Ok(image.tail)
}

#[cfg(test)]
#[path = "dm_dop_tests.rs"]
mod tests;
