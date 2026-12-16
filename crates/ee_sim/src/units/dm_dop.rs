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

pub trait ImageRecord: DmHost {
    fn update(&mut self, image: u64, links: Links) -> LinkedImage;
    fn reference(&mut self, unit: u64);
    fn release(&mut self, unit: u64);
    fn media(&mut self, unit: u64, load: bool);
    fn restore_source(&mut self, image: u64, id: u32) -> u64;
    fn restore_viewer(&mut self, image: u64, index: i32, source_found: bool) -> (bool, super::dm_body::Image);
}

/// Retain the image's media owner before invoking any release callbacks.
pub(super) fn release_references<H: ImageRecord + ?Sized, R>(
    h: &mut H,
    d: u64,
    retain: impl FnOnce(&H::View) -> R,
) -> R {
    let (image, owner) = h.read(|v| (v.image(d), retain(v)));
    if image.unit != 0 {
        if !image.complex {
            h.media(image.unit, false)
        }
        h.release(image.unit);
    }
    owner
}

impl Links {
    pub(super) const CLEAR: Self = Self { unit: Some(0), player: Some(0), tile: Some(0) };
}

pub fn clear<H: ImageRecord + ?Sized, R>(
    h: &mut H,
    d: u64,
    retain: impl FnOnce(&H::View) -> R,
) -> (R, Option<crate::world::unit_class_fields::GraphicObjectHandle>) {
    let owner = release_references(h, d, retain);
    (owner, h.update(d, Links::CLEAR).complex.map(|c| c.mModel))
}

/// Link the image and return whether its complex tail needs initialization.
pub fn initialize<H: ImageRecord + ?Sized>(h: &mut H, d: u64, unit: u64, player: u64, tile: u64) -> bool {
    let image = h.update(d, Links { unit: Some(unit), player: Some(player), tile: None });
    if image.complex.is_none() {
        h.media(image.unit, true)
    }
    h.reference(unit);
    h.update(d, Links { tile: Some(tile), ..Default::default() });
    image.complex.is_some()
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
    type Output = LinkedImage;
    fn apply(self, world: &mut crate::World, target: u64) -> LinkedImage {
        let source = world.image(self.0);
        Links { unit: Some(source.unit), tile: Some(source.tile), player: None }.apply(world, target)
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
    let (linked, image) = h.restore_viewer(d, saved.player, unit != 0);
    if !linked {
        if image.complex {
            return 9;
        }
        // A surviving unit's media must balance the unload performed by clear.
        if image.unit != 0 {
            h.media(image.unit, true)
        }
        free(h, d);
    } else if !image.complex {
        h.media(image.unit, true);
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
