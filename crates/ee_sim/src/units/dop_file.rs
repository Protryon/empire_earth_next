//! Complex doppelgangers and first-tick contact restoration.
//! The saved tail follows the base record and transform; pre-0xe6 saves omit the foundation byte.

use crate::units::obj_fields::EeUnitsComplexDopFields;
use crate::world::unit_class_fields::GraphicObjectHandle;

/// The typed calls of a C++ `FSFile` the fields make ([`ee_base::fs::cppfile::CppFile`]; a byte file in the tests):
/// `Read`/`Write` of a `long` (an `int32_t` in the file), an `unsigned long` (a `uint32_t`), a `float` and a `bool`
/// (one byte).
pub trait DopFile {
    fn read_i32(&mut self, v: &mut i32) -> i32;
    fn read_u32(&mut self, v: &mut u32) -> i32;
    fn read_f32(&mut self, v: &mut f32) -> i32;
    fn read_u8(&mut self, v: &mut u8) -> i32;
    fn write_i32(&mut self, v: i32) -> i32;
    fn write_u32(&mut self, v: u32) -> i32;
    fn write_f32(&mut self, v: f32) -> i32;
    fn write_u8(&mut self, v: u8) -> i32;
}

/// Read in file order, keeping every partial read. Even a failed model read
/// replaces the saved media index, as the original initialized its local to zero.
fn read_tail(file: &mut impl DopFile, r: &mut EeUnitsComplexDopFields, major: i64, minor: i64) -> i32 {
    let mut model = 0;
    let status = file.read_i32(&mut model);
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
    read!(file.read_i32(&mut r.mPackedHitPoints));
    read!(file.read_u32(&mut r.mFrame));
    read!(file.read_u32(&mut r.mAnimation));
    read!(file.read_f32(&mut r.mScale));
    read!(file.read_i32(&mut r.mTileX));
    read!(file.read_i32(&mut r.mTileY));
    if major == 0 && minor < 0xe6 {
        return 0;
    }
    let mut flag = u8::from(r.mIsFoundation);
    let status = file.read_u8(&mut flag);
    r.mIsFoundation = flag != 0;
    status
}

fn write_tail(file: &mut impl DopFile, r: &EeUnitsComplexDopFields, media_id: i32) -> i32 {
    macro_rules! write {
        ($write:expr) => {{
            let result = $write;
            if result != 0 {
                return result;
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
    file.write_u8(u8::from(r.mIsFoundation))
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

/// `RestoreLoadedContacts()`: each loaded unit's contacts as saved, put back at the first tick in two passes (clear
/// every unit's, then add each unit's ids last first), skipping a unit that is no longer the world's of its id.
pub(crate) fn restore_loaded_contacts(
    saved: Vec<(u64, u32, Vec<u32>)>,
    mut find: impl FnMut(u32) -> u64,
    mut resolve: impl FnMut(u32) -> u64,
    mut clear: impl FnMut(u64),
    mut add: impl FnMut(u64, u64),
) {
    for &(unit, id, _) in &saved {
        if find(id) == unit {
            clear(unit);
        }
    }
    for (unit, id, ids) in saved {
        if find(id) != unit {
            continue;
        }
        // AddContact inserts at the head.
        for id in ids.into_iter().rev() {
            let peer = resolve(id);
            if peer != 0 {
                add(unit, peer);
            }
        }
    }
}

#[cfg(not(test))]
pub(crate) mod game {
    use super::*;
    use crate::units::dop_records::{DopEdit, RecordEdit};
    use crate::units::obj_fields::{with_doppelganger, with_doppelganger_mut};
    use crate::units::{dm_body::game::Game, dm_dop, rec};
    use ee_base::fs::{CppFile, FsFile, FsWrite};

    impl DopFile for CppFile {
        fn read_i32(&mut self, v: &mut i32) -> i32 {
            CppFile::read_i32(self, v)
        }
        fn read_u32(&mut self, v: &mut u32) -> i32 {
            FsFile::read_u32(self, v)
        }
        fn read_f32(&mut self, v: &mut f32) -> i32 {
            CppFile::read_f32(self, v)
        }
        // (a `bool` is one byte in the file, read and written as the byte: `Read(unsigned char&)`)
        fn read_u8(&mut self, v: &mut u8) -> i32 {
            CppFile::read_u8(self, v)
        }
        fn write_i32(&mut self, v: i32) -> i32 {
            CppFile::write_i32(self, v)
        }
        fn write_u32(&mut self, v: u32) -> i32 {
            FsWrite::write_u32(self, v)
        }
        fn write_f32(&mut self, v: f32) -> i32 {
            CppFile::write_f32(self, v)
        }
        fn write_u8(&mut self, v: u8) -> i32 {
            CppFile::write_u8(self, v)
        }
    }

    pub(crate) fn load(dop: u64, mut file: CppFile, major: i64, minor: i64) -> i64 {
        let result = dm_dop::load(&mut Game::default(), dop, file.0 as usize as u64);
        if result != 0 {
            return result;
        }
        let mut fields = with_doppelganger(dop, |d| d.complex).unwrap_or_default();
        ee_data::value_codecs::transform_load(&mut fields.mTransformation, file);
        let status = read_tail(&mut file, &mut fields, major, minor);
        with_doppelganger_mut(dop, |d| d.complex = fields);
        i64::from(status)
    }
    pub(crate) fn save(dop: u64, mut file: CppFile) -> i64 {
        let result = dm_dop::save(&mut Game::default(), dop, file.0 as usize as u64);
        if result != 0 {
            return result;
        }
        let fields = with_doppelganger(dop, |d| d.complex).unwrap_or_default();
        ee_data::value_codecs::transform_save(&fields.mTransformation, file);
        let media = rec::with_graphic_fields(fields.mModel.raw() as u64, |g| g.mMediaIndex as i32).unwrap_or(0);
        i64::from(write_tail(&mut file, &fields, media))
    }

    pub(crate) fn initialize_copy(dop: u64, other: u64, player: u64) {
        dm_dop::initialize_copy(&mut Game::default(), dop, other, player);
        RecordEdit::CopyView(other).commit(dop);
    }

    fn tile(unit: u64) -> [i32; 2] {
        rec::with_unit(unit, |u| [u.rts.mTileX, u.rts.mTileY]).unwrap_or_default()
    }

    pub(crate) fn initialize(dop: u64, unit: u64, player: u64, view_tile: u64) {
        let complex = rec::complex_handle(unit);
        dm_dop::initialize(&mut Game::default(), dop, unit, player, view_tile);
        // Publish the amount before the model lookup, which can re-enter the game.
        let resource = rec::with_unit_class(unit, |_, c| {
            c.fields.mCategory == crate::unit_ids::EEUnitCategory::kUnitCategoryResource as u32
        })
        .unwrap_or(false);
        RecordEdit::PackAmount { source: unit, resource }.commit(dop);
        let model = if complex != 0 && crate::units::cu_fwd_view::is_foundation(complex) != 0 {
            crate::units::uu_body::game::ee_units_ub_body(
                crate::units::uu_body::EE_UNITS_UB_DO_PLAYER_CLASS_GRAPHIC,
                rec::unit_player_handle(complex),
                rec::unit_class_handle(unit),
                0,
                0,
                0,
            ) as usize
        } else {
            crate::units::host_fwd::unit_model(unit) as usize
        };
        let model = GraphicObjectHandle::from_raw(model);
        if complex != 0 {
            RecordEdit::SeenComplex { source: complex, model }.commit(dop);
        } else {
            let (scale, half) = rec::with_unit_class(unit, |_, c| (c.fields.mScale, c.fields.mTileSize as f32 * 0.5))
                .unwrap_or_default();
            with_doppelganger_mut(dop, |d| {
                d.complex.mModel = model;
                place_simple(&mut d.complex, scale);
            });
            let pos = tile_center(tile(unit), half, crate::terrain::ground::mesh_z);
            RecordEdit::Doppelganger(DopEdit::Position(pos)).commit(dop);
        }
        let [x, y] = tile(unit);
        let handle = with_doppelganger_mut(dop, |d| {
            d.complex.mTileX = x;
            d.complex.mTileY = y;
            d.complex.mModel.raw()
        })
        .unwrap_or(0);
        crate::units::upgrade_media::object_media(handle, true);
    }
}

#[cfg(test)]
#[path = "dop_file_tests.rs"]
mod tests;
