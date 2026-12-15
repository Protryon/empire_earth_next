//! Ownership of image links, unit references and media during load and repair.
use super::dm_body::{free, DmHost, Records};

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
    fn resolve_unit(&self, id: u32) -> u64;
    fn write_flag(&mut self, flag: bool) -> i64;
    fn write_id(&mut self, id: u32) -> i64;
}

pub fn clear<H: ImageRecord + ?Sized>(
    h: &mut H,
    d: u64,
) -> Option<crate::world::unit_class_fields::GraphicObjectHandle> {
    let image = h.read(|v| v.image(d));
    if image.unit != 0 {
        if !image.complex {
            h.media(image.unit, false)
        }
        h.release(image.unit);
    }
    h.update(d, Links { unit: Some(0), player: Some(0), tile: Some(0) }).complex.map(|c| c.mModel)
}

pub fn initialize<H: ImageRecord + ?Sized>(h: &mut H, d: u64, unit: u64, player: u64, tile: u64) {
    let image = h.update(d, Links { unit: Some(unit), player: Some(player), tile: None });
    if image.complex.is_none() {
        h.media(image.unit, true)
    }
    h.reference(unit);
    h.update(d, Links { tile: Some(tile), ..Default::default() });
}

pub fn initialize_copy<H: ImageRecord + ?Sized>(h: &mut H, d: u64, other: u64, player: u64) {
    h.update(d, Links { player: Some(player), ..Default::default() });
    let unit = h.read(|v| v.image(other).unit);
    h.reference(unit);
    let source = h.read(|v| v.image(other));
    let image = h.update(d, Links { unit: Some(source.unit), tile: Some(source.tile), player: None });
    if image.complex.is_none() {
        h.media(image.unit, true)
    }
}

pub fn load<H: ImageRecord + ?Sized>(h: &mut H, d: u64, file: u64) -> (i64, LinkedImage) {
    let status = h.set_file(file);
    if status != 0 {
        return (status, LinkedImage::default());
    }
    let id = h.read_value();
    h.update(d, Links { unit: Some(u64::from(id)), ..Default::default() });
    let (status, index) = h.read_coordinate();
    let image = h.update(d, Links { player: Some(index as u64), ..Default::default() });
    (status, image)
}

pub fn repair_pointers<H: ImageRecord + ?Sized>(h: &mut H, d: u64) -> i64 {
    let saved = h.read(|v| v.image(d));
    let unit = h.resolve_unit(saved.unit as u32);
    h.update(d, Links { unit: Some(unit), ..Default::default() });
    if unit != 0 {
        h.reference(unit)
    }
    let player = h.read(|v| v.player_at(i64::from(saved.player as i32)));
    h.update(d, Links { player: Some(player), ..Default::default() });
    let image = h.read(|v| v.image(d));
    if unit == 0 || player == 0 {
        if image.complex {
            return 9;
        }
        // A surviving unit's media must balance the unload performed by clear.
        if image.unit != 0 {
            h.media(image.unit, true)
        }
        free(h, d);
    } else if !image.complex {
        h.link(image.tile, d, true);
        let unit = h.read(|v| v.image(d).unit);
        h.media(unit, true);
    }
    0
}

pub fn save<H: ImageRecord + ?Sized>(h: &mut H, d: u64, file: u64) -> i64 {
    let status = h.set_file(file);
    if status != 0 {
        return status;
    }
    let image = h.read(|v| v.image(d));
    let Some(id) = image.valid_id else { return 0 };
    let status = h.write_flag(image.complex);
    if status != 0 {
        return status;
    }
    let status = h.write_id(id);
    if status != 0 {
        return status;
    }
    let viewer = h.read(|v| v.viewer(v.image(d).player));
    h.write_id(viewer.id as u32)
}

#[cfg(test)]
#[path = "dm_dop_tests.rs"]
mod tests;
