//! Complex doppelgangers and first-tick contact restoration.
//! The saved tail follows the base record and transform; pre-0xe6 saves omit the foundation byte.

use crate::units::dop_records::{Appearance, Observation, RecordEdit, RecordUpdate};
use crate::units::obj_fields::EeUnitsComplexDopFields;
use crate::units::rec;
use crate::world::unit_class_fields::GraphicObjectHandle;

use ee_base::fs::field_io::FieldIo;
use ee_base::fs::ResultCode as _;

/// Read the base and optional complex fields under the tile loader's borrow.
/// The manager still registers the image for repair after a short read.
pub(super) fn load(world: &mut crate::World, image: u64, file: &mut impl FieldIo, (major, minor): (u32, u32)) {
    let (status, linked) = super::dm_dop::load(world, image, file);
    if status != 0 {
        return;
    }
    let Some(mut fields) = linked.complex else {
        return;
    };
    let _ = ee_data::value_codecs::transform_io(&mut fields.mTransformation, file, false);
    read_tail(file, &mut fields, major, minor);
    RecordEdit::Model(super::dop_records::ModelView::Decoded(fields)).apply(world, image);
}

/// Read in file order, keeping every partial read. Even a failed model read
/// replaces the saved media index, as the original initialized its local to zero.
fn read_tail(file: &mut impl FieldIo, r: &mut EeUnitsComplexDopFields, major: u32, minor: u32) -> i32 {
    let mut model = 0;
    let status = file.read_i32().store_in(&mut model);
    r.mModel = GraphicObjectHandle::from_raw(model as usize);
    if status != 0 {
        return status;
    }
    macro_rules! read {
        ($read:expr) => {{
            let result = $read;
            if result != 0 {
                return result;
            }
        }};
    }
    read!(file.read_i32().store_in(&mut r.mPackedHitPoints));
    read!(file.read_u32().store_in(&mut r.mFrame));
    read!(file.read_u32().store_in(&mut r.mAnimation));
    read!(file.read_f32().store_in(&mut r.mScale));
    read!(file.read_i32().store_in(&mut r.mTileX));
    read!(file.read_i32().store_in(&mut r.mTileY));
    if major == 0 && minor < 0xe6 {
        return 0;
    }
    let mut flag = u8::from(r.mIsFoundation);
    let status = file.read_u8().store_in(&mut flag);
    r.mIsFoundation = flag != 0;
    status
}

fn write_tail(file: &mut impl FieldIo, r: &EeUnitsComplexDopFields, media_id: i32) -> i32 {
    macro_rules! write {
        ($write:expr) => {{
            let result = $write;
            if result != Ok(()) {
                return result.code();
            }
        }};
    }
    write!(file.write_i32(media_id));
    write!(file.write_i32(r.mPackedHitPoints));
    write!(file.write_u32(r.mFrame));
    write!(file.write_u32(r.mAnimation));
    write!(file.write_f32(r.mScale));
    write!(file.write_i32(r.mTileX));
    write!(file.write_i32(r.mTileY));
    file.write_u8(u8::from(r.mIsFoundation)).code()
}

pub(super) fn place_simple(r: &mut EeUnitsComplexDopFields, scale: f32) {
    r.mFrame = 0;
    r.mAnimation = 0;
    r.mScale = scale;
    r.mPackedHitPoints |= i32::MIN;
    r.mIsFoundation = false;
    r.mTransformation = ee_base::math::types::GeTransformation::IDENTITY;
}

fn tile_center(tile: [i32; 2], half: f32, height: impl FnOnce(f32, f32) -> f32) -> [f32; 3] {
    let [x, y] = tile.map(|v| v as f32 + half);
    [x, y, height(x, y)]
}

/// The add pass cannot reenter. Revalidate saved identities after every
/// unit's contacts have been cleared, then prepend peers in reverse order.
pub(crate) fn restore_loaded_contacts(world: &mut crate::World, saved: Vec<(u64, u32, Vec<u32>)>) {
    use super::player_units::UnitQuery;
    for (unit, id, ids) in saved {
        if UnitQuery::WorldId(id).resolve(world) != Some(unit) {
            continue;
        }
        for id in ids.into_iter().rev() {
            if let Some(peer) = UnitQuery::WorldComplex(id).resolve(world) {
                super::cu_cargo::add_contact_in(world, unit, peer);
            }
        }
    }
}

/// Resolve the image, including terrain placement, before delivering media.
struct ObserveUnit {
    unit: u64,
    complex: u64,
}

impl RecordUpdate for ObserveUnit {
    type Output = (std::sync::Arc<crate::world::game_hooks::SharedWorld>, Option<GraphicObjectHandle>);
    fn apply(self, world: &mut crate::World, dop: u64) -> Self::Output {
        let Self { unit, complex } = self;
        RecordEdit::PackAmount(unit).apply(world, dop);
        let source = rec::unit_in(world, unit);
        let class = source.and_then(|u| u.unit.mUnitClass).and_then(|id| world.class(id));
        // A linked foundation uses its own player and the source's class.
        let foundation = rec::unit_in(world, complex).filter(|u| {
            u.rts.mObjectKind.mValue == crate::units::kinds::EE_OBJECT_COMPLEX_UNIT && u.complex.mIsFoundation
        });
        let model = match foundation {
            Some(u) => crate::units::uu_body::foundation_graphic(world, u.rts.mPlayer, class),
            None => {
                source.map_or(GraphicObjectHandle::NONE, |u| crate::units::uu_body::linked_graphic(world, u, class))
            }
        };
        let appearance = if complex != 0 {
            Appearance::Complex(complex)
        } else {
            let (scale, half) = class.map(|c| (c.fields.mScale, c.fields.mTileSize as f32 * 0.5)).unwrap_or_default();
            let tile = source.map(|u| [u.rts.mTileX, u.rts.mTileY]).unwrap_or_default();
            let map = rec::MapSource::Published.select(world).expect("terrain map");
            let position = tile_center(tile, half, |x, y| map.terrain.mesh_z(x, y));
            Appearance::Simple { scale, position }
        };
        (world.shared.clone(), Observation { unit, model, appearance }.apply(world, dop))
    }
}

/// A simple image delivers its source media before retaining and setting the
/// tile. Complex images have no such callback before the observation.
pub(super) struct CreateImage {
    pub player: u64,
}

pub(super) struct LiveImage {
    id: u64,
    prepared: PreparedImage,
}

impl RecordUpdate for CreateImage {
    type Output = LiveImage;
    fn apply(self, world: &mut crate::World, unit: u64) -> LiveImage {
        let image = super::dop_records::NewImage::Live.apply(world, unit);
        LiveImage { id: image.id, prepared: image.initialize(world, unit, self.player) }
    }
}

struct PlaceImage {
    unit: u64,
    tile: u64,
}

impl RecordUpdate for PlaceImage {
    type Output = ();
    fn apply(self, world: &mut crate::World, image: u64) {
        let _ = super::step::UnitStep::for_tick(world, self.unit).retain();
        super::dm_dop::Links { tile: Some(self.tile), ..Default::default() }.apply(world, image);
    }
}

enum PreparedImage {
    Simple(super::dm_dop::ImageMedia, PlaceImage),
    Complex(<ObserveUnit as RecordUpdate>::Output),
}

impl super::dop_records::CreatedImage {
    fn initialize(self, world: &mut crate::World, unit: u64, player: u64) -> PreparedImage {
        let image = self.id;
        let bound = super::dm_dop::Links { unit: Some(unit), player: Some(player), tile: None }.apply(world, image);
        let place = PlaceImage { unit, tile: self.tile };
        if bound.complex.is_none() {
            return PreparedImage::Simple(super::dm_dop::ImageMedia::read(world, bound.unit, false), place);
        }
        place.apply(world, image);
        PreparedImage::Complex(ObserveUnit { unit, complex: self.complex }.apply(world, image))
    }
}

pub(crate) mod game {
    use super::*;
    use crate::units::{dm_body::game::Game, dm_dop};
    use crate::world::game_hooks::GameWorld;
    #[cfg(not(test))]
    use ee_base::fs::{field_io::FileFieldIo, FileHandle};

    /// The save owns the image fields and graphics library until the tail is written.
    #[cfg(not(test))]
    pub struct ImageSave(dm_dop::SaveRecord<<crate::World as dm_dop::SaveView>::Tail>);

    #[cfg(not(test))]
    impl ImageSave {
        pub fn capture(world: &crate::World, id: crate::ids::DoppelgangerId, tile: u64) -> Option<Self> {
            use dm_dop::SaveView;
            let image = crate::units::obj_fields::DoppelgangerView::new(world, id)?;
            image.saved_on(tile).then(|| Self(world.save_record(id.to_raw())))
        }
        pub fn write(self, file: FileHandle) -> i32 {
            if file.is_null() {
                return ee_base::fs::Error::Failed.code();
            }
            let mut file = FileFieldIo(file);
            let (mut fields, graphics) = match dm_dop::save(self.0, &mut file) {
                Err(status) => return status,
                Ok(None) => return 0,
                Ok(Some(fields)) => fields,
            };
            let _ = ee_data::value_codecs::transform_io(&mut fields.mTransformation, &mut file, true);
            let media = graphics.fields(fields.mModel.raw() as u64).map_or(0, |g| g.mMediaIndex);
            write_tail(&mut file, &fields, media)
        }
    }

    #[cfg(not(test))]
    pub fn initialize_copy_in(owner: &dyn GameWorld, dop: u64, (other, player): (u64, u64)) {
        use dm_dop::ImageRecord;
        if let Some(media) = (dm_dop::CopyImage { other, player }).commit_in(owner, dop) {
            Game::for_owner(owner).media(media, true);
        }
    }

    impl LiveImage {
        pub(in crate::units) fn finish(self, owner: &dyn GameWorld) -> u64 {
            use dm_dop::ImageRecord;
            match self.prepared {
                PreparedImage::Simple(media, place) => {
                    Game::for_owner(owner).media(media, true);
                    place.commit_in(owner, self.id);
                }
                PreparedImage::Complex((assets, Some(graphic))) => {
                    #[cfg(not(test))]
                    assets.object_media(owner, graphic.raw(), true);
                    #[cfg(test)]
                    let _ = (assets, graphic);
                }
                PreparedImage::Complex((_, None)) => {}
            }
            self.id
        }
    }
}

#[cfg(test)]
#[path = "dop_file_tests.rs"]
mod tests;
