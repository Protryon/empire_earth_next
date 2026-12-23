//! Record operations used when loading or repairing a complex unit and its
//! doppelganger. File I/O, saved-ID callbacks and action dispatch stay with
//! the caller. Each edit uses the supplied unit or World for its whole lifetime.

use crate::ids::{BehaviorId, HerdHandle, PatrolGroupId, PlayerHandle, UnitHandle};
use crate::save_versions::LoadSource;
use crate::units::obj_fields::{doppelganger_id, EeUnitsComplexDopFields};
use crate::units::rec;
use crate::units::waypoints::EeUnitsWaypoints;
use crate::world::unit_class_fields::GraphicObjectHandle;
use crate::world::unit_fields::EeUnitsProductionEntry;
use crate::world::Unit;
use crate::World;
use ee_base::math::types::GeTransformation;

/// Completed entries from the first four variable-length sections.
/// The counts start independent reads, so a short section can be followed
/// by a successful one. Install the prefixes together before any callback.
#[derive(Default)]
pub(super) struct SavedOrders {
    pub behavior: Option<BehaviorId>,
    pub build: Vec<EeUnitsProductionEntry>,
    pub citizens: Vec<u32>,
    pub cargo: Vec<u32>,
    pub waypoints: EeUnitsWaypoints,
}

pub(super) enum UnitEdit {
    SavedLink(crate::units::unit_load::Link, u32),
    Location(GeTransformation),
    Scale(f32),
    Orders(SavedOrders),
    ClearCitizens,
    ClearCargo,
    RestoreCargo(Vec<Option<crate::ids::UnitId>>),
    ClearClassless,
    ResizeTurrets(usize),
    Patrol(Option<PatrolGroupId>),
    CurrentResearch(i32),
    Behavior(Option<BehaviorId>),
    Herd(Option<HerdHandle>),
    EraseHeld(usize),
    PhysicsAction(u32),
    #[cfg(test)]
    ProductionTime(i32),
    WeaponTag(u32),
    ClearReleasedEffects,
    AreaEffects(u32),
    RottingTime(i32),
    Resource(i32),
    ResizeHeld(usize),
    Held(usize, u32),
    Variable(usize, i32),
    ClearLastAttacker,
    ClearOwner,
}

impl UnitEdit {
    pub(super) fn apply(self, u: &mut Unit) {
        let x = &mut u.complex;
        match self {
            Self::SavedLink(link, id) => link.save_id(u, id),
            Self::Location(t) => u.physical_model.location = t,
            Self::Scale(v) => u.physical_model.scale = v,
            Self::Orders(orders) => {
                x.mBehavior = orders.behavior;
                x.mBuildQueue = orders.build;
                x.mCitizenBuildQueue.clear();
                x.mCitizenBuildQueue.resize(orders.citizens.len(), None);
                x.mCargo.clear();
                if u.pending_load_refs.is_some() || !orders.citizens.is_empty() || !orders.cargo.is_empty() {
                    let pending = u.pending_load_refs_mut();
                    pending.citizen_build_queue = orders.citizens;
                    pending.cargo = orders.cargo;
                }
                if let Some(waypoints) = u.waypoints.as_deref_mut() {
                    *waypoints = orders.waypoints;
                }
            }
            Self::ClearCitizens => {
                x.mCitizenBuildQueue.clear();
                if let Some(p) = u.pending_load_refs.as_deref_mut() {
                    p.citizen_build_queue.clear();
                }
            }
            Self::ClearCargo => {
                x.mCargo.clear();
                if let Some(p) = u.pending_load_refs.as_deref_mut() {
                    p.cargo.clear();
                }
            }
            Self::RestoreCargo(cargo) => {
                x.mCargo = cargo;
                if let Some(p) = u.pending_load_refs.as_deref_mut() {
                    p.cargo.clear();
                }
            }
            Self::ClearClassless => crate::units::dop_repair::clear_classless(u),
            Self::ResizeTurrets(parts) => crate::units::dop_repair::resize_turrets(x, parts),
            Self::Patrol(id) => x.mPatrolGroup = id,
            Self::CurrentResearch(v) => x.mCurrentResearch = v,
            Self::Behavior(id) => x.mBehavior = id,
            Self::Herd(id) => x.mHerd = id,
            Self::EraseHeld(i) => {
                x.mHeldUnits.remove(i);
            }
            Self::PhysicsAction(v) => x.mCurrentPhysicsAction = v,
            #[cfg(test)]
            Self::ProductionTime(v) => x.mProductionTime = v,
            Self::WeaponTag(v) => x.mWeaponTagPoint = v,
            Self::ClearReleasedEffects => x.mAreaEffects.clear(),
            Self::AreaEffects(v) => x.mNumAreaEffects = v,
            Self::RottingTime(v) => x.mRottingAwayTime = v,
            Self::Resource(v) => u.unit.mResourceAmount = v,
            Self::ResizeHeld(n) => {
                x.mHeldUnits.resize(n, None);
                u.pending_load_refs_mut().held_units.resize(n, 0);
            }
            Self::Held(i, id) => u.pending_load_refs_mut().held_units[i] = id,
            Self::Variable(i, value) => x.mUnitVariables[i] = value,
            Self::ClearLastAttacker => x.mLastAttacker = None,
            Self::ClearOwner => x.mOwner = None,
        }
    }
}

pub(super) enum Appearance {
    Complex(Option<UnitHandle>),
    Simple { scale: f32, position: [f32; 3] },
}

/// Resolve the observed unit and the destination generation again after the model
/// lookup. Only a surviving image acquires a reference to the returned graphic.
pub(super) struct Observation {
    pub unit: Option<UnitHandle>,
    pub model: GraphicObjectHandle,
    pub appearance: Appearance,
}

impl RecordUpdate<u64> for Observation {
    type Output = Option<GraphicObjectHandle>;
    fn apply(self, world: &mut World, target: u64) -> Self::Output {
        let Self { unit, model, appearance } = self;
        let id = doppelganger_id(target)?;
        let mut view = world.doppelganger(id)?.complex;
        view.mModel = model;
        match appearance {
            Appearance::Complex(source) => {
                let u = rec::unit_in(world, source);
                view.mFrame = u.map_or(0, |u| u.physical_model.frame);
                view.mAnimation = u.map_or(0, |u| u.complex.mAnimation);
                if u.is_some_and(|u| u.complex.mIsBuilt) {
                    view.mPackedHitPoints |= i32::MIN;
                }
                view.mTransformation = u.map(|u| u.physical_model.location).unwrap_or_default();
                view.mScale = u.map_or(0., |u| u.physical_model.scale);
                view.mIsFoundation = u.is_some_and(|u| {
                    u.rts.mObjectKind.mValue == crate::units::kinds::EE_OBJECT_COMPLEX_UNIT && u.complex.mIsFoundation
                });
            }
            Appearance::Simple { scale, position } => {
                crate::units::dop_file::place_simple(&mut view, scale);
                for (row, v) in view.mTransformation.m.iter_mut().zip(position) {
                    row[3] = v;
                }
            }
        }
        (view.mTileX, view.mTileY) =
            rec::unit_in(world, unit).map(|u| (u.rts.mTileX, u.rts.mTileY)).unwrap_or_default();
        world.doppelganger_mut(id)?.complex = view;
        Some(view.mModel)
    }
}

/// A legacy foundation's media must be unloaded after releasing the arena.
#[derive(Debug, PartialEq)]
pub(super) struct FoundationMedia {
    pub player: u64,
    pub kind: u32,
}

fn finish_fractions(world: &mut World, unit: UnitHandle, legacy: bool) -> Option<FoundationMedia> {
    let u = rec::unit_in(world, unit)?;
    let stats = world.upgrade(crate::ids::StatsHandle::opt_u64(u.unit.mStats));
    let class = u.unit.mUnitClass.and_then(|id| world.class(id));
    let input = crate::units::unit_load::EeUnitsFinishLoadIn {
        max_hit_points: stats.map_or(0, |s| s.fields.mMaxHitPoints),
        flight_time: stats.map_or(0, |s| s.fields.mFlightTime),
        power: stats.map_or(0, |s| s.fields.mPower),
        garrison_capacity: class.map_or(0, |c| c.fields.mGarrisonCapacity),
    };
    let kind = class.map_or(0, |c| c.fields.mUnitType);
    let land =
        legacy && class.is_some_and(|c| crate::units::cls_dispatch::is_land_building(c.fields.mCategory as usize));
    let u = rec::unit_mut_in(world, unit)?;
    crate::units::unit_load::finish_fractions(&mut u.complex, &input);
    if !legacy || !crate::units::dop_more::old_foundation(u, land, kind) {
        return None;
    }
    let owner = u.rts.mPlayer;
    Some(FoundationMedia { player: rec::player_handle_in(world, owner), kind })
}

/// The replacement for a complex image's model record. A copy may name
/// the destination itself, so snapshot the source before mutating the target.
pub(super) enum ModelView {
    Copy(u64),
    Decoded(EeUnitsComplexDopFields),
    Unloaded,
}

/// An edit of a complex image, whose handle is the target.
pub(super) enum ImageEdit {
    PackAmount(Option<UnitHandle>),
    Model(ModelView),
}

pub(super) enum RecordEdit {
    Unit(UnitEdit),
    FinishFractions { legacy: bool },
    LauncherClass(u32),
    Scale { saved: f32, source: LoadSource },
    ClassDeletability,
}

/// Ordinary edits target a handle. Sight updates use the published map
/// view so an editor map remains distinct from the active map. Return
/// only owned work for callbacks after releasing the arena.
pub(super) trait RecordUpdate<Target = UnitHandle>: Sized {
    type Output;
    fn apply(self, world: &mut World, target: Target) -> Self::Output;
    fn commit_in(
        self,
        owner: &dyn crate::world::game_hooks::GameWorld,
        target: Target,
        sim_world: &mut crate::World,
    ) -> Self::Output {
        owner.update_in(sim_world, |world| self.apply(world, target))
    }
}

/// Read the pending ID, find its owning player's route and transfer the
/// unit reference without exposing an unretained group between operations.
pub(super) struct RestorePatrol(pub i32);

impl RecordUpdate for RestorePatrol {
    type Output = i32;

    fn apply(self, world: &mut World, target: UnitHandle) -> i32 {
        use super::player::PlayerQuery;
        use super::player_body::PatrolById;
        let Some(unit) = rec::unit_in(world, target) else { return 3 };
        let saved = unit.pending_load_refs().map_or(0, |p| p.patrol_group);
        let id = if saved == u32::MAX {
            None
        } else {
            let player = rec::player_handle_in(world, unit.rts.mPlayer);
            PatrolById(saved).read(world, PlayerHandle::from_u64(player))
        };
        UnitEdit::Patrol(id).apply(rec::unit_mut_in(world, target).expect("live patrol unit"));
        if let Some(group) = id {
            world.patrol_groups_mut().get_mut(group).expect("live patrol group handle").retain();
        } else if saved != u32::MAX {
            return 3;
        }
        self.0
    }
}

/// A live image inherits its owner's footprint and tile. Save records
/// supply their own kind before the links are read from disk.
pub(super) enum NewImage {
    Live,
    Saved(bool),
}
pub(super) struct CreatedImage {
    pub id: u64,
    pub tile: u64,
    pub complex: Option<UnitHandle>,
}
impl RecordUpdate<Option<UnitHandle>> for NewImage {
    type Output = CreatedImage;
    fn apply(self, world: &mut World, unit: Option<UnitHandle>) -> CreatedImage {
        let (large, tile, complex) = match self {
            Self::Saved(large) => (large, 0, None),
            Self::Live => {
                let raw = rec::unit_in(world, unit);
                let tile = rec::tile_handle_in(world, raw.and_then(|u| u.rts.mTile));
                let complex = raw.and_then(|u| world.units().key_of(u.unit.mComplexUnit?));
                let large = raw.is_some_and(|u| {
                    u.rts.mObjectKind.mValue >= crate::units::kinds::EE_OBJECT_UNIT
                        && (complex.is_some()
                            || u.unit.mUnitClass.and_then(|id| world.class(id)).is_some_and(|c| c.fields.mTileSize > 1))
                });
                (large, tile, complex)
            }
        };
        let mut obj = super::obj_fields::DoppelgangerObj::default();
        obj.base.mIsComplex = large;
        if large {
            obj.complex.reset();
        }
        CreatedImage { id: world.register_doppelganger(obj).to_raw(), tile, complex }
    }
}

/// Register an image after its nested load and before attaching its tile.
/// The queue only appends an ID here. Actual repair runs later, outside
/// the arena borrow.
pub(super) fn queue_loaded_image(world: &mut World, target: u64, tile: u64) -> Option<crate::ids::DoppelgangerId> {
    let id = doppelganger_id(target)?;
    world.restorables.push(crate::world::restore::Restorable::Doppelganger(id));
    super::dm_dop::Links { tile: Some(tile), ..Default::default() }.apply(world, target);
    Some(id)
}

impl RecordUpdate<u64> for super::dm_dop::Links {
    type Output = super::dm_dop::LinkedImage;
    fn apply(self, w: &mut World, target: u64) -> Self::Output {
        use crate::units::player_objects::{HumanPlayerHandle, UnitPtrHandle};
        let tile = self.tile.map(|t| if t == 0 { None } else { w.map()?.array_index_of_handle(t) });
        let Some(d) = doppelganger_id(target).and_then(|id| w.doppelganger_mut(id)) else {
            return Self::Output::default();
        };
        if let Some(unit) = self.unit {
            d.base.mUnit = UnitPtrHandle::from_raw(unit as usize);
        }
        if let Some(player) = self.player {
            d.base.mPlayer = HumanPlayerHandle::from_raw(player as usize);
        }
        if let Some(tile) = tile {
            d.base.mTile = tile;
        }
        super::dm_dop::LinkedImage { unit: d.base.mUnit.raw() as u64, complex: d.base.mIsComplex.then_some(d.complex) }
    }
}

/// On destruction the second clear normally finds no model. Unlink
/// and retire the generation together unless a callback installed media.
pub(super) enum RetireImage {
    Unlink,
    AfterUnload,
}
impl RecordUpdate<u64> for RetireImage {
    type Output = Option<GraphicObjectHandle>;
    fn apply(self, world: &mut World, target: u64) -> Self::Output {
        if let Self::Unlink = self {
            let image = super::dm_dop::Links::CLEAR.apply(world, target);
            if let Some(model) = image.complex.map(|c| c.mModel).filter(|m| !m.is_null()) {
                return Some(model);
            }
        }
        world.remove_doppelganger(doppelganger_id(target)?);
        None
    }
}

impl RecordUpdate<u64> for ImageEdit {
    type Output = ();
    fn apply(self, world: &mut World, target: u64) {
        match self {
            Self::PackAmount(source) => {
                let amount = rec::unit_in(world, source).map_or(0, |u| {
                    let class = u.unit.mUnitClass.and_then(|id| world.class(id));
                    if class.is_some_and(|c| {
                        c.fields.mCategory == crate::unit_ids::EEUnitCategory::kUnitCategoryResource as u32
                    }) {
                        u.unit.mResourceAmount | i32::MIN
                    } else {
                        u.unit.mHitPoints
                    }
                });
                if let Some(d) = doppelganger_id(target).and_then(|id| world.doppelganger_mut(id)) {
                    d.complex.mPackedHitPoints = amount;
                }
            }
            Self::Model(source) => {
                let view = match source {
                    ModelView::Copy(other) => {
                        doppelganger_id(other).and_then(|id| world.doppelganger(id)).map(|d| d.complex)
                    }
                    ModelView::Decoded(fields) => Some(fields),
                    ModelView::Unloaded => None,
                };
                let Some(image) = doppelganger_id(target).and_then(|id| world.doppelganger_mut(id)) else { return };
                let target = &mut image.complex;
                if let Some(view) = view {
                    *target = view;
                } else if matches!(source, ModelView::Unloaded) {
                    target.reset();
                } else {
                    *target = EeUnitsComplexDopFields { mTransformation: target.mTransformation, ..Default::default() };
                }
            }
        }
    }
}

impl RecordUpdate for RecordEdit {
    type Output = Option<FoundationMedia>;
    fn apply(self, world: &mut World, target: UnitHandle) -> Self::Output {
        match self {
            Self::Unit(edit) => {
                if let Some(u) = rec::unit_mut_in(world, target) {
                    edit.apply(u);
                }
            }
            Self::FinishFractions { legacy } => return finish_fractions(world, target, legacy),
            Self::LauncherClass(index) => {
                if let Some(id) = world.units().id_of_handle(target) {
                    crate::units::unit_load::restore_launcher_class(world, id, index);
                }
            }
            Self::Scale { saved, source } => {
                let scale = crate::units::unit_load::saved_scale(saved, source == LoadSource::Scenario, || {
                    let class = rec::unit_in(world, target)?.unit.mUnitClass?;
                    Some(world.class(class)?.fields.mScale)
                });
                if let Some(u) = rec::unit_mut_in(world, target) {
                    UnitEdit::Scale(scale).apply(u);
                }
            }
            Self::ClassDeletability => {
                let deletable = rec::unit_in(world, target)
                    .and_then(|u| world.class(u.unit.mUnitClass?))
                    .is_some_and(|c| c.fields.mIsDeletable);
                if let Some(u) = rec::unit_mut_in(world, target) {
                    u.complex.mIsDeletable = deletable;
                }
            }
        }
        None
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    use crate::world::unit_fields::EeUnitsIgnoredTarget;

    #[test]
    fn repair_queue_and_tile_are_owned_by_the_loading_world() {
        use crate::world::restore::Restorable;
        let mut w = World::new();
        let mut map = Box::new(crate::world::Map::new(1.));
        w.name_map(&mut map);
        map.reserve_tiles(2);
        map.take_next_tile(0.).unwrap();
        let (index, tile) = map.take_next_tile(0.).unwrap();
        w.install_map(map);
        let image = NewImage::Saved(true).apply(&mut w, None);
        let id = doppelganger_id(image.id).unwrap();
        w.restorables.push(Restorable::Effects(3));
        assert_eq!(queue_loaded_image(&mut w, 0, tile), None);
        assert_eq!(queue_loaded_image(&mut w, image.id, tile), Some(id));
        assert_eq!(w.doppelganger(id).unwrap().base.mTile, Some(index));
        assert_eq!(w.restorables.at(0), Some(Restorable::Effects(3)));
        assert_eq!(w.restorables.at(1), Some(Restorable::Doppelganger(id)));
        assert_eq!(w.restorables.at(2), None);
        assert_eq!(World::new().restorables.at(0), None);
    }

    #[test]
    fn retirement_waits_for_a_reentrant_model_and_cannot_release_a_reused_slot() {
        let mut w = World::new();
        let mut unit = Box::new(Unit::new(true));
        unit.rts.mIsValid = true;
        unit.rts.mObjectKind.mValue = crate::units::kinds::EE_OBJECT_COMPLEX_UNIT;
        let (uid, handle) = w.units_mut().insert_unit(unit, false);
        w.units_mut().get_mut(uid).unwrap().unit.mComplexUnit = Some(uid);
        let live = NewImage::Live.apply(&mut w, Some(handle));
        assert_eq!((live.tile, live.complex), (0, Some(handle)));
        assert!(w.doppelganger(doppelganger_id(live.id).unwrap()).unwrap().base.mIsComplex);
        let empty = NewImage::Saved(false).apply(&mut w, None);
        assert_eq!(RetireImage::Unlink.apply(&mut w, empty.id), None);
        assert!(w.doppelganger(doppelganger_id(empty.id).unwrap()).is_none());
        let saved = NewImage::Saved(true).apply(&mut w, None);
        let id = doppelganger_id(saved.id).unwrap();
        let obj = w.doppelganger_mut(id).unwrap();
        assert_eq!(obj.complex.mTileX, -10000);
        let model = GraphicObjectHandle::from_raw(53);
        obj.complex.mModel = model;
        obj.base.mUnit = crate::units::player_objects::UnitPtrHandle::from_raw(handle.raw());
        assert_eq!(RetireImage::Unlink.apply(&mut w, saved.id), Some(model));
        assert_eq!(w.remove_doppelganger(id).unwrap().base.mUnit.raw(), 0);
        let other = NewImage::Saved(false).apply(&mut w, None);
        assert!(RetireImage::AfterUnload.apply(&mut w, saved.id).is_none());
        assert!(w.doppelganger(doppelganger_id(other.id).unwrap()).is_some());
    }
    #[test]
    fn load_resolves_the_class_and_only_reconstructs_old_foundations() {
        let mut world = World::new();
        let mut class = crate::world::UnitClass::new();
        class.fields.mUnitType = 43;
        class.fields.mCategory = 2;
        class.fields.mScale = 1.25;
        let id = crate::ids::ClassId::new(3);
        world.unit_classes_mut().insert(id, class);
        let mut unit = Box::new(Unit::new(true));
        unit.unit.mUnitClass = Some(id);
        unit.unit.mHitPoints = 1;
        unit.complex.mIsBuilt = false;
        unit.complex.mIsFoundation = false;
        let (_, handle) = world.units_mut().insert_unit(unit, false);
        RecordEdit::Scale { saved: 2.0, source: LoadSource::Scenario }.apply(&mut world, handle);
        RecordEdit::LauncherClass(3).apply(&mut world, handle);
        let result = RecordEdit::FinishFractions { legacy: false }.apply(&mut world, handle);
        assert_eq!(result, None);
        let u = rec::unit_in(&world, handle).unwrap();
        assert!(!u.complex.mIsFoundation);
        assert_eq!(u.physical_model.scale, 1.25);
        assert_eq!(u.complex.mLauncherClass, Some(id));
        RecordEdit::Scale { saved: 2.0, source: LoadSource::SavedGame }.apply(&mut world, handle);
        let result = RecordEdit::FinishFractions { legacy: true }.apply(&mut world, handle);
        assert_eq!(result, Some(FoundationMedia { player: 0, kind: 43 }));
        let u = rec::unit_in(&world, handle).unwrap();
        assert!(u.complex.mIsFoundation);
        assert_eq!(u.physical_model.scale, 2.0);
    }

    #[test]
    fn loaded_ids_remain_pending_until_repair_and_clears_reset_both_lists() {
        use UnitEdit::*;
        let mut unit = Unit::new(true);
        unit.complex.mUnitVariables = vec![0; 2];
        let entry = EeUnitsProductionEntry { mTechnology: 42, mFlag: -1 };
        Orders(SavedOrders { build: vec![entry], citizens: vec![91], cargo: vec![45], ..Default::default() })
            .apply(&mut unit);
        for edit in [ResizeHeld(2), Held(1, 23), Variable(1, -42)] {
            edit.apply(&mut unit);
        }
        let pending = unit.pending_load_refs().unwrap();
        assert_eq!(pending.citizen_build_queue, [91]);
        assert_eq!(pending.cargo, [45]);
        assert_eq!(pending.held_units, [0, 23]);
        assert_eq!(unit.complex.mHeldUnits, [None, None]);
        assert_eq!(unit.complex.mCitizenBuildQueue, [None]);
        assert_eq!(unit.complex.mUnitVariables, [0, -42]);
        assert_eq!(unit.complex.mBuildQueue, [entry]);
        for edit in [ClearCitizens, ClearCargo, EraseHeld(0)] {
            edit.apply(&mut unit);
        }
        assert!(unit.complex.mCitizenBuildQueue.is_empty());
        let pending = unit.pending_load_refs().unwrap();
        assert!(pending.citizen_build_queue.is_empty() && pending.cargo.is_empty());
        assert_eq!(unit.complex.mHeldUnits, [None]);
        Orders(SavedOrders::default()).apply(&mut unit);
        assert!(unit.complex.mBuildQueue.is_empty());
        Orders(SavedOrders { build: vec![entry], ..Default::default() }).apply(&mut unit);
        RestoreCargo(vec![None]).apply(&mut unit);
        assert_eq!(unit.complex.mBuildQueue, [entry]);
        assert_eq!(unit.complex.mCargo, [None]);
    }

    #[test]
    fn save_queries_resolve_citizens_in_the_supplied_world_and_preserve_scalar_widths() {
        let mut w = World::new();
        let mut target = Box::new(Unit::new(true));
        target.rts.mIsValid = true;
        target.rts.mUnitID = u32::MAX - 1;
        let (id, _) = w.units_mut().insert_unit(target, false);
        let mut u = Box::new(Unit::new(true));
        u.complex.mCitizenBuildQueue = vec![Some(id), None];
        u.complex.mNumTurretAngles = 2;
        u.complex.mIgnoredTargets.push(EeUnitsIgnoredTarget {
            mTileX: -3,
            mTileY: 5,
            mFromX: 71,
            mFromY: -1,
            mUnitID: u32::MAX,
            mTime: 33,
        });
        u.complex.mTurretAngles = vec![1.0, -3.25];
        let (_, h) = w.units_mut().insert_unit(u, false);
        let saved = rec::unit_in(&w, h).unwrap();
        assert_eq!(saved.complex.mTurretAngles[1], -3.25);
        assert_eq!(crate::units::dop_save::citizen_id(&w, saved.complex.mCitizenBuildQueue[0]), Some(u32::MAX - 1));
        assert_eq!(crate::units::dop_save::citizen_id(&w, saved.complex.mCitizenBuildQueue[1]), None);
        assert_eq!(crate::units::dop_save::citizen_id(&World::new(), saved.complex.mCitizenBuildQueue[0]), None);
        RecordEdit::Unit(UnitEdit::ResizeTurrets(0)).apply(&mut w, h);
        assert!(rec::unit_in(&w, h).unwrap().complex.mTurretAngles.is_empty());
    }

    #[test]
    fn live_fields_stay_on_the_target_and_fraction_repair_uses_class_defaults() {
        use UnitEdit::*;
        let mut w = World::new();
        let (_, h) = w.units_mut().insert_unit(Box::new(Unit::new(true)), false);
        let half = 0.5_f32.to_bits() as i32;
        for e in [
            Patrol(None),
            CurrentResearch(-2),
            Behavior(None),
            Herd(None),
            ClearOwner,
            ClearLastAttacker,
            PhysicsAction(u32::MAX),
            ProductionTime(3),
            WeaponTag(84),
            ClearReleasedEffects,
            AreaEffects(3),
            RottingTime(-3),
            Resource(50),
        ] {
            RecordEdit::Unit(e).apply(&mut w, h);
        }
        let x = &mut rec::unit_mut_in(&mut w, h).unwrap().complex;
        x.mFlightTime = half;
        x.mGarrisonCount = half;
        x.mLastHitPoints = 0;
        x.mPower = 0;
        RecordEdit::ClassDeletability.apply(&mut w, h);
        assert_eq!((RecordEdit::FinishFractions { legacy: false }).apply(&mut w, h), None);
        let u = rec::unit_in(&w, h).unwrap();
        let x = &u.complex;
        assert!(!x.mIsDeletable);
        assert_eq!((x.mLastHitPoints, x.mFlightTime, x.mGarrisonCount, x.mPower), (0, 1, 1, 0));
        assert_eq!((x.mCurrentPhysicsAction, x.mCurrentResearch, x.mProductionTime), (u32::MAX, -2, 3));
        assert_eq!((x.mWeaponTagPoint, x.mNumAreaEffects, x.mRottingAwayTime, u.unit.mResourceAmount), (84, 3, -3, 50));
    }

    #[test]
    fn loaded_model_tail_and_late_unload_respect_the_image_generation() {
        let mut world = World::new();
        let image = world.register_doppelganger(Default::default());
        let mut tail = EeUnitsComplexDopFields { mFrame: 9, mTileX: 42, ..Default::default() };
        tail.mTransformation.m[0][3] = 4.5;
        ImageEdit::Model(ModelView::Decoded(tail)).apply(&mut world, image.to_raw());
        assert_eq!(world.doppelganger(image).unwrap().complex, tail);
        ImageEdit::Model(ModelView::Unloaded).apply(&mut world, image.to_raw());
        let reset = &world.doppelganger(image).unwrap().complex;
        assert_eq!((reset.mTileX, reset.mFrame), (-10000, 0));
        assert_eq!(reset.mTransformation, tail.mTransformation);
        world.remove_doppelganger(image).unwrap();
        let replacement = world.register_doppelganger(Default::default());
        let original = world.doppelganger(replacement).unwrap().complex;
        for source in [ModelView::Decoded(tail), ModelView::Unloaded] {
            ImageEdit::Model(source).apply(&mut world, image.to_raw());
            assert_eq!(world.doppelganger(replacement).unwrap().complex, original);
        }
    }

    #[test]
    fn doppelganger_copies_the_seen_unit_and_can_copy_its_own_transform() {
        let mut w = World::new();
        let mut u = Box::new(Unit::new(true));
        u.rts.mObjectKind.mValue = crate::units::kinds::EE_OBJECT_COMPLEX_UNIT;
        u.complex.mIsFoundation = true;
        u.unit.mResourceAmount = 55;
        u.unit.mHitPoints = 9;
        u.physical_model.frame = 11;
        u.physical_model.scale = 1.25;
        u.complex.mAnimation = 48;
        let (_, source) = w.units_mut().insert_unit(u, false);
        let id = w.register_doppelganger(Default::default());
        let h = id.to_raw();
        let cid = crate::ids::ClassId::new(3);
        let mut cls = crate::world::unit_class::UnitClass::new();
        cls.fields.mCategory = crate::unit_ids::EEUnitCategory::kUnitCategoryResource as u32;
        w.unit_classes_mut().insert(cid, cls);
        rec::unit_mut_in(&mut w, source).unwrap().unit.mUnitClass = Some(cid);
        ImageEdit::PackAmount(Some(source)).apply(&mut w, h);
        let model = GraphicObjectHandle::from_raw(37);
        assert_eq!(
            Observation { unit: Some(source), model, appearance: Appearance::Complex(Some(source)) }.apply(&mut w, h),
            Some(model)
        );
        let d = &w.doppelganger(id).unwrap().complex;
        assert!(d.mIsFoundation);
        assert_eq!(d.mModel.raw(), 37);
        assert_eq!((d.mPackedHitPoints, d.mFrame, d.mAnimation, d.mScale), (i32::MIN | 55, 11, 48, 1.25));
        rec::unit_mut_in(&mut w, source).unwrap().unit.mUnitClass = None;
        ImageEdit::PackAmount(Some(source)).apply(&mut w, h);
        let rts = &mut rec::unit_mut_in(&mut w, source).unwrap().rts;
        (rts.mTileX, rts.mTileY) = (-10000, 8);
        let simple = Appearance::Simple { scale: 0., position: [1., 2., 3.] };
        assert_eq!(Observation { unit: Some(source), model, appearance: simple }.apply(&mut w, h), Some(model));
        ImageEdit::Model(ModelView::Copy(h)).apply(&mut w, h);
        let other = w.register_doppelganger(Default::default());
        ImageEdit::Model(ModelView::Copy(h)).apply(&mut w, other.to_raw());
        assert_eq!(w.doppelganger(other).unwrap().complex, w.doppelganger(id).unwrap().complex);
        ImageEdit::Model(ModelView::Copy(0)).apply(&mut w, other.to_raw());
        assert_eq!(
            w.doppelganger(other).unwrap().complex.mTransformation,
            w.doppelganger(id).unwrap().complex.mTransformation
        );
        let d = &w.doppelganger(id).unwrap().complex;
        assert_eq!((d.mTileX, d.mTileY, d.mScale, d.mPackedHitPoints), (-10000, 8, 0.0, i32::MIN | 9));
        let m = &d.mTransformation.m;
        assert_eq!([m[0][3], m[1][3], m[2][3]], [1.0, 2.0, 3.0]);
        w.remove_doppelganger(id).unwrap();
        let replacement = w.register_doppelganger(Default::default());
        assert_eq!(
            Observation { unit: Some(source), model, appearance: Appearance::Complex(Some(source)) }.apply(&mut w, h),
            None
        );
        assert!(w.doppelganger(replacement).unwrap().complex.mModel.is_null());
    }

    #[test]
    fn loaded_waypoints_require_complex_storage_and_keep_the_model_transform() {
        use UnitEdit::*;
        let mut u = Unit::new(true);
        let mut t = GeTransformation::IDENTITY;
        t.m[1][3] = -4.0;
        Location(t).apply(&mut u);
        Scale(1.25).apply(&mut u);
        let route = || {
            let mut orders = SavedOrders::default();
            orders
                .waypoints
                .push_back(crate::units::waypoints::EeUnitsWaypoint { distance: 5.0, ..Default::default() });
            Orders(orders)
        };
        route().apply(&mut u);
        assert!(u.waypoints.is_none());
        u.waypoints = Some(Box::default());
        route().apply(&mut u);
        assert_eq!(u.waypoints.as_ref().unwrap().front().unwrap().distance, 5.0);
        Orders(SavedOrders::default()).apply(&mut u);
        assert!(u.waypoints.as_ref().unwrap().is_empty());
        assert_eq!(u.physical_model.location.m[1][3], -4.0);
        assert_eq!(u.physical_model.scale, 1.25);
    }
}
