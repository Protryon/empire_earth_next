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

pub trait ImageRecord: DmHost {
    fn update(&mut self, image: u64, links: Links) -> LinkedImage;
    fn release(&mut self, unit: u64);
    fn media(&mut self, media: ImageMedia, load: bool);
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

/// The target receives the viewer before retaining the source. Retention
/// only increments the arena count, so the copy remains one borrowed edit.
pub(super) struct CopyImage {
    pub other: u64,
    pub player: u64,
}

impl super::dop_records::RecordUpdate for CopyImage {
    type Output = Option<ImageMedia>;
    fn apply(self, world: &mut crate::World, target: u64) -> Self::Output {
        use super::dop_records::{ModelView, RecordEdit};
        let linked = Links { player: Some(self.player), ..Default::default() }.apply(world, target);
        let source = world.image(self.other);
        let _ = super::step::UnitStep::for_tick(world, source.unit).retain();
        let bound = Links { unit: Some(source.unit), tile: Some(source.tile), player: None }.apply(world, target);
        if linked.complex.is_some() {
            RecordEdit::Model(ModelView::Copy(self.other)).apply(world, target);
            None
        } else {
            Some(ImageMedia::read(world, bound.unit, false))
        }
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

pub(super) struct RestoredImage {
    pub linked: bool,
    pub complex: bool,
    pub media: ImageMedia,
}

pub(super) fn repair_pointers<H: ImageRecord + ?Sized>(h: &mut H, d: u64, restored: RestoredImage) -> i64 {
    let RestoredImage { linked, complex, media } = restored;
    if !linked {
        if complex {
            return 9;
        }
        // A surviving unit's media must balance the unload performed by clear.
        if media.unit != 0 {
            h.media(media, true)
        }
        free(h, d);
    } else if !complex {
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
