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

/// A retain only increments the holder count. Resolve both saved links and
/// the tile together, then deliver media after releasing the world.
struct RestoreImage;
impl RecordUpdate for RestoreImage {
    type Output = (Option<u32>, super::dm_dop::RestoredImage);
    fn apply(self, world: &mut crate::World, d: u64) -> Self::Output {
        use super::dm_body::Records;
        let saved = TakeImage.apply(world, d);
        let unit = super::player_units::UnitQuery::WorldId(saved.unit).resolve(world).unwrap_or_default();
        super::dm_dop::Links { unit: Some(unit), ..Default::default() }.apply(world, d);
        if unit != 0 {
            let _ = super::step::UnitStep::for_tick(world, unit).retain();
        }
        let player = world.player_at(i64::from(saved.player));
        super::dm_dop::Links { player: Some(player), ..Default::default() }.apply(world, d);
        let image = world.image(d);
        let linked = unit != 0 && player != 0;
        if linked && !image.complex && image.tile != 0 {
            if let (Some(id), Some(map)) = (super::obj_fields::doppelganger_id(d), world.map_mut()) {
                if let Some(tile) =
                    map.array_index_of_handle(image.tile).and_then(|i| map.tile_by_array_index_mut(i as usize))
                {
                    tile.add_doppelganger(id);
                }
            }
        }
        let media = super::dm_dop::ImageMedia::read(world, image.unit, image.complex);
        (saved.model, super::dm_dop::RestoredImage { linked, complex: image.complex, media })
    }
}

struct ResetReleased;
impl RecordUpdate for ResetReleased {
    type Output = (super::dm_dop::ImageMedia, bool);
    fn apply(self, world: &mut crate::World, target: u64) -> Self::Output {
        use super::dm_body::Records;
        RecordEdit::Model(ModelView::Unloaded).apply(world, target);
        let image = world.image(target);
        (super::dm_dop::ImageMedia::read(world, image.unit, image.complex), image.complex)
    }
}

pub(super) fn release_model_in(
    owner: &dyn crate::world::game_hooks::GameWorld,
    dop: u64,
    model: GraphicObjectHandle,
    unload: impl FnOnce(GraphicObjectHandle),
) -> (super::dm_dop::ImageMedia, bool) {
    if !model.is_null() {
        unload(model);
    }
    ResetReleased.commit_in(owner, dop)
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

/// A complex image cannot be placed until its saved model has been
/// reloaded. The caller supplies the actual frame count or a load failure.
#[must_use]
pub struct ModelRepair {
    dop: u64,
    model: GraphicObjectHandle,
}

impl ModelRepair {
    pub fn handle(&self) -> usize {
        self.model.raw()
    }

    fn place(&self, owner: &dyn crate::world::game_hooks::GameWorld, frames: Option<u32>) -> Option<(bool, i32, i32)> {
        let last = frames?.wrapping_sub(1);
        PlaceModel { model: self.model, last }.commit_in(owner, self.dop)
    }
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
    use crate::units::{dm_body, dm_body::game::Game, dm_dop};

    pub fn repair_pointers_in(
        owner: &dyn crate::world::game_hooks::GameWorld,
        dop: u64,
        assets: &crate::world::game_hooks::SharedWorld,
    ) -> Option<ModelRepair> {
        let mut host = Game::for_owner(owner);
        let (index, restored) = RestoreImage.commit_in(owner, dop);
        let repaired = dm_dop::repair_pointers(&mut host, dop, restored) == 0;
        let index = index?;
        if repaired {
            let model = GraphicObjectHandle::from_media_index(&assets.data(), index);
            if !model.is_null() {
                return Some(ModelRepair { dop, model });
            }
        }
        dm_body::free(&mut host, dop);
        None
    }

    impl ModelRepair {
        pub fn finish(self, owner: &dyn crate::world::game_hooks::GameWorld, frames: Option<u32>) {
            let mut host = Game::for_owner(owner);
            if let Some((airport, x, y)) = self.place(owner, frames) {
                dm_body::tiles(&mut host, self.dop, i64::from(x), i64::from(y), airport, true);
            } else {
                dm_body::free(&mut host, self.dop);
            }
        }
    }
}
#[cfg(test)]
#[path = "dop_more_tests.rs"]
mod tests;
