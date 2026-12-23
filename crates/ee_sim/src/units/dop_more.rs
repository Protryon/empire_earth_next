//! Complex doppelganger media and the pre-0.201 foundation fix.

use crate::ids::{PlayerHandle, UnitHandle};
use crate::units::dm_dop::SavedImage;
#[cfg(test)]
use crate::units::dop_records::RecordEdit;
use crate::units::dop_records::RecordUpdate;
use crate::units::obj_fields::{doppelganger_id, EeUnitsComplexDopFields};
use crate::world::restore::Restorable;
use crate::world::unit_class_fields::GraphicObjectHandle;

impl EeUnitsComplexDopFields {
    pub(super) fn reset(&mut self) {
        *self = Self { mTileX: -10000, mTileY: -10000, mTransformation: self.mTransformation, ..Default::default() };
    }
}

/// A retain only increments the holder count. Resolve both saved links and
/// the tile together, then deliver media after releasing the world.
struct RestoreImage;
impl RecordUpdate<u64> for RestoreImage {
    type Output = (Option<GraphicObjectHandle>, super::dm_dop::RestoredImage);
    fn apply(self, world: &mut crate::World, d: u64) -> Self::Output {
        use super::dm_body::Records;
        let saved = TakeImage.apply(world, d);
        let unit = super::player_units::UnitQuery::WorldId(saved.unit).resolve(world);
        bind_source(world, d, unit);
        let player = world.player_at(i64::from(saved.player));
        let (linked, image) = bind_viewer(world, d, PlayerHandle::from_u64(player));
        let media = super::dm_dop::ImageMedia::read(world, image.unit, image.complex);
        let model = saved.model.map(|index| GraphicObjectHandle::from_media_index(world.data(), index));
        (model, super::dm_dop::RestoredImage { linked, complex: image.complex, media })
    }
}

fn bind_source(world: &mut crate::World, d: u64, unit: Option<UnitHandle>) {
    super::dm_dop::Links { unit: Some(UnitHandle::opt_u64(unit)), ..Default::default() }.apply(world, d);
    if unit.is_some() {
        let _ = super::step::UnitStep::for_tick(world, unit).retain();
    }
}

fn bind_viewer(world: &mut crate::World, d: u64, player: Option<PlayerHandle>) -> (bool, super::dm_body::Image) {
    use super::dm_body::Records;
    super::dm_dop::Links { player: Some(PlayerHandle::opt_u64(player)), ..Default::default() }.apply(world, d);
    let image = world.image(d);
    let linked = image.unit != 0 && player.is_some();
    if linked && !image.complex && image.tile != 0 {
        if let (Some(id), Some(map)) = (super::obj_fields::doppelganger_id(d), world.map_mut()) {
            if let Some(tile) =
                map.array_index_of_handle(image.tile).and_then(|i| map.tile_by_array_index_mut(i as usize))
            {
                tile.add_doppelganger(id);
            }
        }
    }
    (linked, image)
}

/// Native staging has no renderer. A missing source would be freed during
/// live repair, so skip it before allocation. The saved frame remains intact
/// until presentation has a model with an actual frame count.
pub(super) fn install_native(
    world: &mut crate::World,
    tile: u32,
    source: crate::ids::SavedUnitId,
    viewer: crate::ids::PlayerId,
    appearance: Option<EeUnitsComplexDopFields>,
) -> Result<Option<crate::ids::DoppelgangerId>, &'static str> {
    use super::dop_records::{ImageEdit, ModelView, NewImage};
    let map = world.map().ok_or("missing native image map")?;
    let anchor = map.tile_by_array_index(tile as usize).ok_or("missing native image tile")?.as_handle();
    let player = world.player(viewer).ok_or("missing native image viewer")?.handle();
    let Some(record) = world.units().get_by_saved(source) else { return Ok(None) };
    let unit = record.key();
    if let Some(state) = appearance {
        let class = record.unit.mUnitClass.and_then(|id| world.class(id)).ok_or("missing native image class")?;
        if !(1..=map.size()).contains(&i64::from(class.fields.mTileSize))
            || map.tile(i64::from(state.mTileX), i64::from(state.mTileY)).is_none()
        {
            return Err("invalid native image footprint");
        }
    }
    let d = NewImage::Saved(appearance.is_some()).apply(world, None).id;
    super::dm_dop::Links { tile: Some(anchor), ..Default::default() }.apply(world, d);
    bind_source(world, d, unit);
    bind_viewer(world, d, Some(player));
    if let Some(state) = appearance {
        ImageEdit::Model(ModelView::Decoded(state)).apply(world, d);
        PlaceModel { model: GraphicObjectHandle::NONE, last: u32::MAX }
            .apply(world, d)
            .ok_or("missing native image")?;
    }
    Ok(doppelganger_id(d))
}

/// Read both serialized links while clearing the saved model index. A failed
/// repair must never unload an integer index as if it were a live model.
struct TakeImage;
impl RecordUpdate<u64> for TakeImage {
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

impl RecordUpdate<u64> for PlaceModel {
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
        super::dm_body::Footprint::placed(x, y, airport).apply(world, target);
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

    fn place(&self, world: &mut crate::World, frames: Option<u32>) -> Option<(bool, i32, i32)> {
        let last = frames?.wrapping_sub(1);
        PlaceModel { model: self.model, last }.apply(world, self.dop)
    }
}

pub(super) fn old_foundation(unit: &mut crate::world::Unit, land: bool, kind: u32) -> bool {
    unit.complex.mIsFoundation = land
        && kind != crate::unit_ids::EEUnitTypeID::kUnitTypeFarm as u32
        && !unit.complex.mIsBuilt
        && unit.unit.mHitPoints == 1;
    unit.complex.mIsFoundation
}

/// Read one registration at a time. A model callback can change the live
/// image or append more restorables. Placement itself only edits the image
/// and its footprint, so it can share the next registration's borrow.
#[derive(Default)]
pub struct RepairWalk {
    index: usize,
    loaded: Option<(ModelRepair, Option<u32>)>,
}

#[must_use]
pub struct ImageRepair {
    dop: u64,
    bound: Option<(Option<GraphicObjectHandle>, super::dm_dop::RestoredImage)>,
}

impl RepairWalk {
    /// A failed load still needs to retire the complex image.
    pub fn model_loaded(&mut self, repair: ModelRepair, frames: Option<u32>) {
        self.loaded = Some((repair, frames));
    }

    pub fn advance(&mut self, world: &mut crate::World) -> Option<Restorable<ImageRepair>> {
        if let Some((repair, frames)) = self.loaded.take() {
            if repair.place(world, frames).is_none() {
                // Disposal can reenter the game. Leave the next item unread.
                return Some(Restorable::Doppelganger(ImageRepair { dop: repair.dop, bound: None }));
            }
        }
        let next = world.restorables.at(self.index)?;
        self.index += 1;
        Some(match next {
            Restorable::Effects(id) => Restorable::Effects(id),
            Restorable::Environment(id) => Restorable::Environment(id),
            Restorable::Calamities(id) => Restorable::Calamities(id),
            Restorable::Doppelganger(id) => {
                let dop = id.to_raw();
                let bound = Some(RestoreImage.apply(world, dop));
                Restorable::Doppelganger(ImageRepair { dop, bound })
            }
        })
    }
}

impl ImageRepair {
    pub fn deliver(
        self,
        owner: &dyn crate::world::game_hooks::GameWorld,
        sim_world: &mut crate::World,
    ) -> Option<ModelRepair> {
        use crate::units::{dm_body, dm_dop};
        let mut host = dm_body::game::Game::for_owner(owner);
        if let Some((model, restored)) = self.bound {
            let repaired = dm_dop::repair_pointers(&mut host, self.dop, restored, sim_world) == 0;
            let model = model?;
            if repaired && !model.is_null() {
                return Some(ModelRepair { dop: self.dop, model });
            }
        }
        dm_body::free(&mut host, self.dop, sim_world);
        None
    }
}
#[cfg(test)]
#[path = "dop_more_tests.rs"]
mod tests;
