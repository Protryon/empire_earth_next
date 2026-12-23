//! Ownership of image links and unit references during load and repair.
use super::dm_body::{free, DmHost};
use super::obj_fields::ImageLink;
use crate::ids::{DoppelgangerId, PlayerHandle, TileHandle, UnitHandle};
use ee_base::fs::field_io::FieldIo;

/// Only supplied links are changed. `Some` of nothing clears a link.
#[derive(Default, Debug, Clone, Copy, PartialEq, Eq)]
pub struct Links {
    pub unit: Option<ImageLink<UnitHandle>>,
    pub player: Option<ImageLink<PlayerHandle>>,
    pub tile: Option<Option<TileHandle>>,
}
/// A complex image's model fields. They keep the values that a partial file read leaves alone.
pub type ModelTail = Option<super::obj_fields::EeUnitsComplexDopFields>;

/// The saved unit ID is transferred even on a short read. Only the
/// viewer index status controls whether a complex tail follows.
pub(super) fn load(
    world: &mut crate::World,
    image: DoppelgangerId,
    file: &mut impl FieldIo,
) -> (ee_base::fs::Result<()>, ModelTail) {
    use super::dop_records::RecordUpdate;
    let id = file.read_u32().unwrap_or(0);
    Links { unit: Some(ImageLink::Saved(id)), ..Default::default() }.apply(world, image);
    let index = file.read_i32();
    let player = *index.as_ref().unwrap_or(&0);
    let linked = Links { player: Some(ImageLink::Saved(player as u32)), ..Default::default() }.apply(world, image);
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
    d: DoppelgangerId,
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
    fn save_record(&self, id: DoppelgangerId) -> SaveRecord<Self::Tail>;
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
