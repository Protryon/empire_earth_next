//! Simple and complex doppelgangers share a base record. Read its kind
//! before each operation and release the view before any nested call.
#![cfg(not(test))]

use super::{dm_body::game::Game, dm_dop, dop_file::game as complex, obj_fields::with_doppelganger};
use ee_base::fs::CppFile;

pub fn is_complex(dop: u64) -> bool {
    with_doppelganger(dop, |record| record.base.mIsComplex).unwrap_or(false)
}

pub(crate) fn load(dop: u64, file: CppFile, major: i64, minor: i64) -> i64 {
    if is_complex(dop) {
        complex::load(dop, file, major, minor)
    } else {
        dm_dop::load(&mut Game::default(), dop, file.0 as u64).0
    }
}

pub fn save(dop: u64, file: CppFile) -> i64 {
    if is_complex(dop) {
        complex::save(dop, file)
    } else {
        dm_dop::save(&mut Game::default(), dop, file.0 as u64)
    }
}

pub fn repair_pointers(dop: u64) {
    if is_complex(dop) {
        super::dop_more::game::repair_pointers(dop);
    } else {
        dm_dop::repair_pointers(&mut Game::default(), dop);
    }
}

pub(crate) fn initialize(dop: u64, unit: u64, player: u64, tile: u64) {
    if is_complex(dop) {
        complex::initialize(dop, unit, player, tile);
    } else {
        dm_dop::initialize(&mut Game::default(), dop, unit, player, tile);
    }
}

pub fn initialize_copy(dop: u64, other: u64, player: u64) {
    if is_complex(dop) {
        complex::initialize_copy(dop, other, player);
    } else {
        dm_dop::initialize_copy(&mut Game::default(), dop, other, player);
    }
}

pub(crate) fn clear(dop: u64) {
    if let Some(model) = dm_dop::clear(&mut Game::default(), dop) {
        super::dop_more::release_model(dop, model, |model| {
            crate::units::upgrade_media::object_media(model.raw(), false);
        });
    }
}
