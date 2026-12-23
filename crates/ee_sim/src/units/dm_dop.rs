//! Ownership of image links and unit references during load and repair.
use super::dm_body::{free, DmHost};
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

/// The saved unit ID is transferred even on a short read. Only the
/// viewer index status controls whether a complex tail follows.
pub(super) fn load(
    world: &mut crate::World,
    image: u64,
    file: &mut impl FieldIo,
) -> (ee_base::fs::Result<()>, LinkedImage) {
    use super::dop_records::RecordUpdate;
    let id = file.read_u32().unwrap_or(0);
    Links { unit: Some(u64::from(id)), ..Default::default() }.apply(world, image);
    let index = file.read_i32();
    let player = *index.as_ref().unwrap_or(&0);
    let linked = Links { player: Some(player as u64), ..Default::default() }.apply(world, image);
    (index.map(drop), linked)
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
}

pub(super) fn repair_pointers<H: DmHost + ?Sized>(
    h: &mut H,
    d: u64,
    restored: RestoredImage,
    sim_world: &mut crate::World,
) -> i64 {
    let RestoredImage { linked, complex } = restored;
    if !linked {
        if complex {
            return 9;
        }
        free(h, d, sim_world);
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
pub(super) fn save<T>(image: SaveRecord<T>, file: &mut impl FieldIo) -> ee_base::fs::Result<Option<T>> {
    if let Some((unit, viewer)) = image.ids {
        file.write_u8(u8::from(image.tail.is_some()))?;
        for id in [unit, viewer] {
            file.write_u32(id)?;
        }
    }
    Ok(image.tail)
}

#[cfg(test)]
#[path = "dm_dop_tests.rs"]
mod tests;
