//! Complex doppelgangers and first-tick contact restoration.
//! The saved tail follows the base record and transform; pre-0xe6 saves omit the foundation byte.

use crate::ids::{DoppelgangerId, GraphicObjectHandle, PlayerHandle, UnitHandle};
use crate::units::dop_records::{Appearance, ImageEdit, Observation, RecordUpdate};
use crate::units::obj_fields::{EeUnitsComplexDopFields, ImageLink};
use crate::units::rec;

use ee_base::fs::field_io::FieldIo;

/// Decoded with the terrain, before the target units and viewers exist.
/// The saved model slot belongs to the input archive, never to a live media pool.
pub(super) struct NativeImage {
    pub(super) tile: u32,
    pub(super) unit: crate::ids::SavedUnitId,
    pub(super) viewer: crate::ids::PlayerId,
    pub(super) appearance: Option<(u32, EeUnitsComplexDopFields)>,
    pub(super) installed: Option<DoppelgangerId>,
}

pub(super) fn read_image(input: &mut &[u8], tile: u32) -> Result<NativeImage, &'static str> {
    use super::save_prim::NativeFields;
    let mut file = NativeFields(input);
    let complex = file.flag()?;
    let unit = crate::ids::SavedUnitId::new(file.number()?);
    let viewer = crate::ids::PlayerId::from_index(file.number()? as usize).ok_or("invalid native image viewer")?;
    let appearance = if complex {
        // Sixteen transformation floats, seven model words and one foundation flag.
        let bytes = file.take::<{ 16 * 4 + 7 * 4 + 1 }>().ok_or("truncated native image")?;
        if bytes.last().is_none_or(|&flag| flag > 1) {
            return Err("invalid native image foundation");
        }
        let mut fields = ee_base::fs::field_io::BufferIo::reader(bytes.to_vec());
        let mut state = EeUnitsComplexDopFields {
            mTransformation: ee_data::value_codecs::transform_read(&mut fields)
                .map_err(|_| "invalid native image transform")?,
            ..Default::default()
        };
        let (major, minor) = crate::save_versions::CURRENT;
        read_fixed_tail(&mut fields, &mut state, major, minor).map_err(|_| "invalid native image tail")?;
        for angles in part_lists(&mut state) {
            for _ in 0..file.number()? {
                angles.push(f32::from_bits(file.number()?));
            }
        }
        let model = std::mem::take(&mut state.mModel).saved();
        Some((model, state))
    } else {
        None
    };
    *input = file.0;
    Ok(NativeImage { tile, unit, viewer, appearance, installed: None })
}

impl NativeImage {
    pub(super) fn install(&mut self, world: &mut crate::World) -> Result<(), &'static str> {
        if self.installed.is_some() {
            return Err("duplicate native image installation");
        }
        self.installed = super::dop_more::install_native(
            world,
            self.tile,
            self.unit,
            self.viewer,
            self.appearance.take().map(|(_, fields)| fields),
        )?;
        Ok(())
    }
}

/// Read the base and optional complex fields under the tile loader's borrow.
/// The manager still registers the image for repair after a short read.
pub(super) fn load(
    world: &mut crate::World,
    image: DoppelgangerId,
    file: &mut impl FieldIo,
    (major, minor): (u32, u32),
) {
    let (status, tail) = super::dm_dop::load(world, image, file);
    if status.is_err() {
        return;
    }
    let Some(mut fields) = tail else {
        return;
    };
    if let Ok(t) = ee_data::value_codecs::transform_read(file) {
        fields.mTransformation = t;
    }
    let _ = read_tail(file, &mut fields, major, minor);
    ImageEdit::Model(fields).apply(world, image);
}

/// The parts' angles in file order.
fn part_lists(r: &mut EeUnitsComplexDopFields) -> [&mut Vec<f32>; 3] {
    let parts = &mut r.parts;
    [&mut parts.orbitals, &mut parts.wheels, &mut parts.turrets]
}

fn read_tail(
    file: &mut impl FieldIo,
    r: &mut EeUnitsComplexDopFields,
    major: u32,
    minor: u32,
) -> ee_base::fs::Result<()> {
    read_fixed_tail(file, r, major, minor)?;
    if crate::save_versions::EESaveHasRememberedParts(major, minor) {
        for angles in part_lists(r) {
            for _ in 0..file.read_u32()? {
                angles.push(file.read_f32()?);
            }
        }
    }
    Ok(())
}

/// Read in file order, keeping every partial read. Even a failed model read
/// replaces the saved media index, as the original initialized its local to zero.
fn read_fixed_tail(
    file: &mut impl FieldIo,
    r: &mut EeUnitsComplexDopFields,
    major: u32,
    minor: u32,
) -> ee_base::fs::Result<()> {
    let model = file.read_i32();
    r.mModel = ImageLink::Saved(*model.as_ref().unwrap_or(&0) as u32);
    model?;
    r.mPackedHitPoints = file.read_i32()?;
    r.mFrame = file.read_u32()?;
    r.mAnimation = file.read_u32()?;
    r.mScale = file.read_f32()?;
    r.mTileX = file.read_i32()?;
    r.mTileY = file.read_i32()?;
    if major == 0 && minor < 0xe6 {
        return Ok(());
    }
    r.mIsFoundation = file.read_u8()? != 0;
    Ok(())
}

pub(super) fn write_tail(
    file: &mut impl FieldIo,
    r: &EeUnitsComplexDopFields,
    media_id: i32,
) -> ee_base::fs::Result<()> {
    file.write_i32(media_id)?;
    file.write_i32(r.mPackedHitPoints)?;
    file.write_u32(r.mFrame)?;
    file.write_u32(r.mAnimation)?;
    file.write_f32(r.mScale)?;
    file.write_i32(r.mTileX)?;
    file.write_i32(r.mTileY)?;
    file.write_u8(u8::from(r.mIsFoundation))?;
    for angles in r.parts.lists() {
        file.write_u32(angles.len() as u32)?;
        for &angle in angles {
            file.write_f32(angle)?;
        }
    }
    Ok(())
}

pub(super) fn place_simple(r: &mut EeUnitsComplexDopFields, scale: f32) {
    r.mFrame = 0;
    r.mAnimation = 0;
    r.mScale = scale;
    r.mPackedHitPoints |= i32::MIN;
    r.mIsFoundation = false;
    r.parts = Default::default();
    r.mTransformation = ee_base::math::types::GeTransformation::IDENTITY;
}

fn tile_center(tile: [i32; 2], half: f32, height: impl FnOnce(f32, f32) -> f32) -> [f32; 3] {
    let [x, y] = tile.map(|v| v as f32 + half);
    [x, y, height(x, y)]
}

/// The add pass cannot reenter. Revalidate saved identities after every
/// unit's contacts have been cleared, then prepend peers in reverse order.
pub(crate) fn restore_loaded_contacts(world: &mut crate::World, saved: Vec<(UnitHandle, u32, Vec<u32>)>) {
    use super::player_units::UnitQuery;
    for (unit, id, ids) in saved {
        if UnitQuery::WorldId(id).resolve(world) != Some(unit) {
            continue;
        }
        for id in ids.into_iter().rev() {
            if let Some(peer) = UnitQuery::WorldComplex(id).resolve(world) {
                super::cu_cargo::add_contact_in(world, Some(unit), Some(peer));
            }
        }
    }
}

/// Resolve the image, including terrain placement.
struct ObserveUnit {
    unit: Option<UnitHandle>,
    complex: Option<UnitHandle>,
}

impl RecordUpdate<DoppelgangerId> for ObserveUnit {
    type Output = Option<GraphicObjectHandle>;
    fn apply(self, world: &mut crate::World, dop: DoppelgangerId) -> Self::Output {
        let Self { unit, complex } = self;
        ImageEdit::PackAmount(unit).apply(world, dop);
        let source = rec::unit_in(world, unit);
        let class = source.and_then(|u| u.unit.mUnitClass).and_then(|id| world.class(id));
        // A linked foundation uses its own player and the source's class.
        let foundation = rec::unit_in(world, complex).filter(|u| {
            u.rts.mObjectKind.mValue == crate::units::kinds::EE_OBJECT_COMPLEX_UNIT && u.complex.mIsFoundation
        });
        let model = match foundation {
            Some(u) => crate::units::uu_body::foundation_graphic(world, u.rts.mPlayer, class),
            None => source.and_then(|u| crate::units::uu_body::linked_graphic(world, u, class)),
        };
        let appearance = if complex.is_some() {
            Appearance::Complex(complex)
        } else {
            let (scale, half) = class.map(|c| (c.fields.mScale, c.fields.mTileSize as f32 * 0.5)).unwrap_or_default();
            let tile = source.map(|u| [u.rts.mTileX, u.rts.mTileY]).unwrap_or_default();
            let map = rec::MapSource::Order.select(world).expect("terrain map");
            let position = tile_center(tile, half, |x, y| map.terrain.mesh_z(x, y));
            Appearance::Simple { scale, position }
        };
        Observation { unit, model, appearance }.apply(world, dop)
    }
}

impl super::dop_records::CreatedImage {
    /// The image retains its source.
    pub(super) fn initialize(self, world: &mut crate::World, unit: UnitHandle, player: Option<PlayerHandle>) {
        let image = self.id;
        let links = super::dm_dop::Links {
            unit: Some(ImageLink::Live(unit)),
            player: Some(ImageLink::to(player)),
            tile: Some(self.tile),
        };
        let tail = links.apply(world, image);
        let _ = super::step::UnitStep::for_tick(world, unit).retain();
        if tail.is_some() {
            ObserveUnit { unit: Some(unit), complex: self.complex }.apply(world, image);
        }
    }
}

#[cfg(not(test))]
pub(crate) mod game {
    use super::*;
    use crate::units::dm_dop;
    use ee_base::fs::{field_io::FileFieldIo, GameFile};

    /// The save owns the image fields and graphics library until the tail is written.
    pub struct ImageSave(dm_dop::SaveRecord<<crate::World as dm_dop::SaveView>::Tail>);

    impl ImageSave {
        pub fn capture(world: &crate::World, id: DoppelgangerId, tile: crate::ids::TileHandle) -> Option<Self> {
            use dm_dop::SaveView;
            let image = crate::units::obj_fields::DoppelgangerView::new(world, id)?;
            image.saved_on(tile).then(|| Self(world.save_record(id)))
        }
        pub fn write(self, file: &mut GameFile) -> ee_base::fs::Result<()> {
            let mut file = FileFieldIo(file);
            let Some((fields, graphics)) = dm_dop::save(self.0, &mut file)? else {
                return Ok(());
            };
            let _ = ee_data::value_codecs::transform_write(&fields.mTransformation, &mut file);
            let media = graphics.fields(fields.mModel.live()).map_or(0, |g| g.mMediaIndex);
            write_tail(&mut file, &fields, media)
        }
    }
}

#[cfg(test)]
#[path = "dop_file_tests.rs"]
mod tests;
