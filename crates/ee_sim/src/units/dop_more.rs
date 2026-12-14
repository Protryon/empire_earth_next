//! Complex doppelganger media and the pre-0.201 foundation fix.

use crate::units::obj_fields::{with_doppelganger, with_doppelganger_mut, EeUnitsComplexDopFields};
use crate::world::unit_class_fields::GraphicObjectHandle;

pub(crate) fn reset(dop: u64) {
    with_doppelganger_mut(dop, |d| {
        d.complex = EeUnitsComplexDopFields {
            mTileX: -10000,
            mTileY: -10000,
            mTransformation: d.complex.mTransformation,
            ..Default::default()
        };
    });
}

fn release_model(dop: u64, unload: impl FnOnce(GraphicObjectHandle)) {
    let model = with_doppelganger(dop, |d| d.complex.mModel).unwrap_or(GraphicObjectHandle::NONE);
    if !model.is_null() {
        unload(model);
    }
    reset(dop);
}

/// Clear the saved index before repairing references. A failed repair must
/// never unload an integer index as if it were a live model.
fn restore_model(
    dop: u64,
    repair: impl FnOnce() -> bool,
    load: impl FnOnce(u32) -> Option<GraphicObjectHandle>,
    frames: impl FnOnce(GraphicObjectHandle) -> u32,
) -> Option<(u64, i32, i32)> {
    let index = with_doppelganger_mut(dop, |d| {
        std::mem::replace(&mut d.complex.mModel, GraphicObjectHandle::NONE).raw() as u32
    })?;
    if !repair() {
        return None;
    }
    let model = load(index)?;
    let last = frames(model).wrapping_sub(1);
    with_doppelganger_mut(dop, |d| {
        d.complex.mModel = model;
        d.complex.mFrame = d.complex.mFrame.min(last);
        (d.base.mUnit.raw() as u64, d.complex.mTileX, d.complex.mTileY)
    })
}

fn old_foundation(unit: &mut crate::world::Unit, land: bool, kind: u32) -> bool {
    unit.complex.mIsFoundation = land
        && kind != crate::unit_ids::EEUnitTypeID::kUnitTypeFarm as u32
        && !unit.complex.mIsBuilt
        && unit.unit.mHitPoints == 1;
    unit.complex.mIsFoundation
}

#[cfg(not(test))]
pub(crate) mod game {
    use super::*;
    use crate::units::dop_records::RecordEdit;
    use crate::units::{dm_body, dm_body::game::Game, dm_dop, host_fwd, rec, upgrade_media};

    pub(crate) fn clear(dop: u64) {
        dm_dop::clear(&mut Game::default(), dop);
        release_model(dop, |model| {
            upgrade_media::object_media(model.raw(), false);
        });
    }

    pub(crate) fn repair_pointers(dop: u64) {
        let mut host = Game::default();
        let placed = restore_model(
            dop,
            || dm_dop::repair_pointers(&mut host, dop) == 0,
            |index| {
                let model = GraphicObjectHandle::from_media_index(index);
                (!model.is_null() && upgrade_media::object_media(model.raw(), true) == 0).then_some(model)
            },
            |model| {
                let assets = crate::world::game_hooks::shared();
                assets.models.frame(assets.graphics.main(model.raw() as u64), 0).count
            },
        );
        if let Some((seen, x, y)) = placed {
            let airport = rec::with_unit_class(seen, |_, cls| {
                cls.fields.mUnitType == crate::unit_ids::EEUnitTypeID::kUnitTypeAirport as u32
            })
            .unwrap_or(false);
            dm_body::tiles(&mut host, dop, i64::from(x), i64::from(y), airport, true);
        } else {
            dm_body::free(&mut host, dop);
        }
    }

    pub(crate) fn finish_load(unit: u64, major: u32, minor: u32) {
        RecordEdit::FinishFractions.commit(unit);
        if major != 0 || minor > 200 {
            return;
        }
        let class = rec::unit_class_handle(unit);
        let land =
            crate::units::cu_fwd_view::class_test(crate::units::cls_dispatch::EE_UNITS_BODY_IS_LAND_BUILDING, class)
                != 0;
        let kind = || rec::with_unit_class(unit, |_, cls| cls.fields.mUnitType).unwrap_or_default();
        let unit_type = kind();
        if rec::with_unit_mut(unit, |u| old_foundation(u, land, unit_type)).unwrap_or(false) {
            host_fwd::player_class_media(
                rec::unit_player_handle(unit),
                unit_type as i32,
                upgrade_media::Request::Unload,
            );
            host_fwd::preload_post(
                crate::world::preload::MediaPost::LoadClass,
                rec::unit_player_handle(unit),
                kind() as i32,
            );
        }
    }
}
#[cfg(test)]
#[path = "dop_more_tests.rs"]
mod tests;
