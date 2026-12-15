//! Complex doppelganger media and the pre-0.201 foundation fix.

use crate::units::dm_dop::SavedImage;
use crate::units::dop_records::{ModelView, RecordEdit, RecordUpdate};
use crate::units::obj_fields::{doppelganger_id, EeUnitsComplexDopFields};
use crate::world::unit_class_fields::GraphicObjectHandle;

impl EeUnitsComplexDopFields {
    pub(super) fn reset(&mut self) {
        *self = Self { mTileX: -10000, mTileY: -10000, mTransformation: self.mTransformation, ..Default::default() };
    }
}

pub(super) fn release_model(dop: u64, model: GraphicObjectHandle, unload: impl FnOnce(GraphicObjectHandle)) {
    if !model.is_null() {
        unload(model);
    }
    RecordEdit::Model(ModelView::Unloaded).commit(dop);
}

/// Read both serialized links while clearing the saved model index. A failed
/// repair must never unload an integer index as if it were a live model.
struct TakeImage;
impl RecordUpdate for TakeImage {
    type Output = SavedImage;
    fn apply(self, world: &mut crate::World, target: u64) -> SavedImage {
        let Some(d) = doppelganger_id(target).and_then(|id| world.doppelganger_mut(id)) else {
            return SavedImage::default();
        };
        SavedImage {
            unit: d.base.mUnit.raw() as u32,
            player: d.base.mPlayer.raw() as i32,
            model: d
                .base
                .mIsComplex
                .then(|| std::mem::replace(&mut d.complex.mModel, GraphicObjectHandle::NONE).raw() as u32),
        }
    }
}

struct PlaceModel {
    model: GraphicObjectHandle,
    last: u32,
}

impl RecordUpdate for PlaceModel {
    type Output = Option<(bool, i32, i32)>;
    fn apply(self, world: &mut crate::World, target: u64) -> Self::Output {
        let d = world.doppelganger_mut(doppelganger_id(target)?)?;
        d.complex.mModel = self.model;
        d.complex.mFrame = d.complex.mFrame.min(self.last);
        let (x, y) = (d.complex.mTileX, d.complex.mTileY);
        let unit = d.base.mUnit.raw() as u64;
        let airport = crate::units::rec::unit_in(world, unit)
            .and_then(|u| world.class(u.unit.mUnitClass?))
            .is_some_and(|c| c.fields.mUnitType == crate::unit_ids::EEUnitTypeID::kUnitTypeAirport as u32);
        Some((airport, x, y))
    }
}

fn restore_model(
    dop: u64,
    index: u32,
    repair: impl FnOnce() -> bool,
    load: impl FnOnce(u32) -> Option<GraphicObjectHandle>,
    frames: impl FnOnce(GraphicObjectHandle) -> u32,
) -> Option<(bool, i32, i32)> {
    if !repair() {
        return None;
    }
    let model = load(index)?;
    let last = frames(model).wrapping_sub(1);
    PlaceModel { model, last }.commit(dop)
}

pub(super) fn old_foundation(unit: &mut crate::world::Unit, land: bool, kind: u32) -> bool {
    unit.complex.mIsFoundation = land
        && kind != crate::unit_ids::EEUnitTypeID::kUnitTypeFarm as u32
        && !unit.complex.mIsBuilt
        && unit.unit.mHitPoints == 1;
    unit.complex.mIsFoundation
}

#[cfg(not(test))]
pub(crate) mod game {
    use super::*;
    use crate::units::{dm_body, dm_body::game::Game, dm_dop, host_fwd, rec, upgrade_media};

    pub fn repair_pointers(dop: u64) {
        let mut host = Game::default();
        let saved = TakeImage.commit(dop);
        let Some(index) = saved.model else {
            dm_dop::repair_pointers(&mut host, dop, saved);
            return;
        };
        let placed = restore_model(
            dop,
            index,
            || dm_dop::repair_pointers(&mut host, dop, saved) == 0,
            |index| {
                let model = GraphicObjectHandle::from_media_index(index);
                (!model.is_null() && upgrade_media::object_media(model.raw(), true) == 0).then_some(model)
            },
            |model| {
                let assets = crate::world::game_hooks::shared();
                assets.models.frame(assets.graphics.main(model.raw() as u64), 0).count
            },
        );
        if let Some((airport, x, y)) = placed {
            dm_body::tiles(&mut host, dop, i64::from(x), i64::from(y), airport, true);
        } else {
            dm_body::free(&mut host, dop);
        }
    }

    pub(crate) fn finish_load(unit: u64, major: u32, minor: u32) {
        let edit = RecordEdit::FinishFractions { legacy: major == 0 && minor <= 200 };
        if let Some(media) = edit.commit(unit) {
            host_fwd::player_class_media(media.player, media.kind as i32, upgrade_media::Request::Unload);
            // Unloading media can re-enter. Resolve the new owner and class together.
            let (player, kind) = rec::with_unit_and_class(unit, |world, u, class| {
                (rec::player_handle_in(world, u.rts.mPlayer), class.map_or(0, |c| c.fields.mUnitType))
            })
            .unwrap_or_default();
            host_fwd::preload_post(crate::world::preload::MediaPost::LoadClass, player, kind as i32);
        }
    }
}
#[cfg(test)]
#[path = "dop_more_tests.rs"]
mod tests;
