//! The plain members of the placement ghost and the complex doppelganger as Rust records the C++ classes derive from
//! (units round 10): `class EEGhostUnit : public EeUnitsGhostFields` (ee/EEGhostUnit.h) and `class
//! EEComplexDoppelganger : public EEDoppelganger, public EeUnitsComplexDopFields` (ee/EEComplexDoppelganger.h). The
//! fields keep their C++ names, types (`c_long`/`c_ulong` are the C++ `long`/`unsigned long`) and order, so no C++
//! reader changed; the transformations stay C++ members. The pointers are typed `class X*` in C++ (rust/cbindgen.toml's
//! renames, as for the unit records: ee_sim world unit_fields.rs).

#![allow(non_snake_case)]

use crate::ids::{ClassId, DoppelgangerId, GhostId, GraphicObjectHandle, PlayerHandle, TileHandle, UnitHandle};

/// `EEGhostUnit`'s plain members (first field of [`GhostObj`], followed by `transformation`).
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct EeUnitsGhostFields {
    /// the footprint's ground heights (Reset zeroes them)
    pub mHeights: [f32; 144],
    pub mTileX: i32,
    pub mTileY: i32,
    pub mFrame: i32,
    /// 7 after Reset
    pub mAnimation: i32,
    pub mPlayer: Option<PlayerHandle>,
    /// `gUnitClassTable[inUnitClass]`
    pub mUnitClass: Option<ClassId>,
    pub mUnitSet: i32,
    /// per footprint tile: placeable (UpdateFootprint fills it with mCanPlace; Reset clears it)
    pub mFootprint: [[bool; 12]; 12],
    pub mCanPlace: bool,
    pub mU332: i16,
}

/// Whom an image shows, with what model, or who sees it; the player of a herd; a unit off the map. A loaded record has the number of its
/// file until the first tick's repair.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum ImageLink<H> {
    #[default]
    None,
    /// The unit's saved id, or the place of the player or the model in the save's list.
    Saved(u32),
    Live(H),
}

impl<H: Copy> ImageLink<H> {
    pub fn to(handle: Option<H>) -> Self {
        handle.map_or(Self::None, Self::Live)
    }

    pub fn live(self) -> Option<H> {
        match self {
            Self::Live(handle) => Some(handle),
            Self::None | Self::Saved(_) => None,
        }
    }

    /// The number read from the file, 0 for a link that has none.
    pub(crate) fn saved(self) -> u32 {
        match self {
            Self::Saved(number) => number,
            Self::None | Self::Live(_) => 0,
        }
    }
}

/// `EEDoppelganger`'s members (first field of [`DoppelgangerObj`], followed by [`EeUnitsComplexDopFields`]).
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct EeUnitsDopFields {
    /// the tile it stands on (dense index in `Map::tiles`)
    pub mTile: Option<u32>,
    /// referenced
    pub mUnit: ImageLink<UnitHandle>,
    /// the player who sees it
    pub mPlayer: ImageLink<PlayerHandle>,
    /// the kind tag (units round 19: was the vtable): an `EEComplexDoppelganger` (its constructor sets it, its
    /// destructor clears it before `~EEDoppelganger`); dop_calls.rs matches it
    pub mIsComplex: bool,
}

/// How far the parts of a unit were turned when it was remembered, each list in the order of its graphic's parts.
/// Empty: as the model has them (a save before 0.303 did not keep them).
#[derive(Clone, Debug, Default, PartialEq)]
pub struct PartAngles {
    pub orbitals: Vec<f32>,
    pub wheels: Vec<f32>,
    pub turrets: Vec<f32>,
}

impl PartAngles {
    pub fn of(unit: &crate::world::Unit) -> Self {
        let unit = &unit.complex;
        Self {
            orbitals: unit.mOrbitals.iter().map(|part| part.angle).collect(),
            wheels: unit.mWheels.iter().map(|part| part.angle).collect(),
            turrets: unit.mTurretAngles.clone(),
        }
    }

    pub fn lists(&self) -> [&Vec<f32>; 3] {
        [&self.orbitals, &self.wheels, &self.turrets]
    }
}

/// `EEComplexDoppelganger`'s plain members and its `mTransformation`, the unit's location.
#[repr(C)]
#[derive(Clone, Debug, PartialEq)]
pub struct EeUnitsComplexDopFields {
    pub mModel: ImageLink<GraphicObjectHandle>,
    /// the unit's animation
    pub mAnimation: u32,
    /// the unit's model scale
    pub mScale: f32,
    /// the hit points, bit 31 the built flag
    pub mPackedHitPoints: i32,
    pub mTileX: i32,
    pub mTileY: i32,
    /// the unit's model frame
    pub mFrame: u32,
    pub mIsFoundation: bool,
    /// the unit's location (units round 18: was the class's C++ member; Initialize, GetTransformation)
    pub mTransformation: ee_base::math::types::GeTransformation,
    pub parts: PartAngles,
}

impl Default for EeUnitsGhostFields {
    fn default() -> Self {
        Self {
            mHeights: [0.0; 144],
            mTileX: 0,
            mTileY: 0,
            mFrame: 0,
            mAnimation: 0,
            mPlayer: None,
            mUnitClass: None,
            mUnitSet: 0,
            mFootprint: [[false; 12]; 12],
            mCanPlace: false,
            mU332: 0,
        }
    }
}

impl Default for EeUnitsComplexDopFields {
    fn default() -> Self {
        Self {
            mModel: ImageLink::None,
            mAnimation: 0,
            mScale: 0.0,
            mPackedHitPoints: 0,
            mTileX: 0,
            mTileY: 0,
            mFrame: 0,
            mIsFoundation: false,
            mTransformation: ee_base::math::types::GeTransformation { m: [[0.0; 4]; 4] },
            parts: PartAngles::default(),
        }
    }
}

impl Default for EeUnitsDopFields {
    fn default() -> Self {
        Self { mTile: None, mUnit: ImageLink::None, mPlayer: ImageLink::None, mIsComplex: false }
    }
}

/// Rust-owned `EEDoppelganger` / `EEComplexDoppelganger` (its base record, then the complex one's).
#[derive(Clone, Debug, Default, PartialEq)]
pub struct DoppelgangerObj {
    pub base: EeUnitsDopFields,
    pub complex: EeUnitsComplexDopFields,
}

/// Read an image and its links from one arena generation. Do not retain
/// the borrow while writing a save or querying the renderer.
pub struct DoppelgangerView<'a> {
    pub object: &'a DoppelgangerObj,
    world: &'a crate::World,
}

impl<'a> DoppelgangerView<'a> {
    pub fn new(world: &'a crate::World, id: DoppelgangerId) -> Option<Self> {
        Some(Self { object: world.doppelganger(id)?, world })
    }

    fn tile(&self) -> Option<TileHandle> {
        let index = self.object.base.mTile?;
        self.world.map()?.tile_by_array_index(index as usize)?.key()
    }

    pub fn unit(&self) -> Option<&'a crate::world::Unit> {
        self.world.units().get_by_handle(self.object.base.mUnit.live())
    }

    /// Saves retain valid images assigned to this tile or no tile.
    pub fn saved_on(&self, tile: TileHandle) -> bool {
        self.unit().is_some_and(|u| u.rts.mIsValid) && self.tile().is_none_or(|t| t == tile)
    }

    /// Simple images may span tiles. A complex image draws at its anchor only.
    pub fn minimap_unit(&self, tile: TileHandle, viewer: PlayerHandle) -> Option<UnitHandle> {
        let fields = &self.object.base;
        let shown = fields.mPlayer.live() == Some(viewer) && (!fields.mIsComplex || self.tile() == Some(tile));
        fields.mUnit.live().filter(|_| shown)
    }
}

impl DoppelgangerObj {
    pub fn complex_fields(&self) -> Option<&EeUnitsComplexDopFields> {
        self.base.mIsComplex.then_some(&self.complex)
    }

    pub fn hit_points(&self) -> i32 {
        self.complex_fields().map_or(-1, |c| c.mPackedHitPoints & i32::MAX)
    }

    /// Simple images are always built. Complex images store the flag in bit 31.
    pub fn is_built(&self) -> bool {
        self.complex_fields().is_none_or(|c| c.mPackedHitPoints < 0)
    }
}

/// Rust-owned `EEGhostUnit` (its record, then its transformation).
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct GhostObj {
    /// Created by the placement preview. A fixture can lend an independent
    /// ghost to the draw list without transferring its media or lifetime.
    pub(crate) preview_owned: bool,
    pub fields: EeUnitsGhostFields,
    pub transformation: ee_base::math::types::GeTransformation,
}

impl Default for GhostObj {
    fn default() -> Self {
        Self {
            preview_owned: false,
            fields: EeUnitsGhostFields::default(),
            transformation: ee_base::math::types::GeTransformation::IDENTITY,
        }
    }
}

/// A drawing slot follows placement order. An id must still name
/// the same arena generation, even if its old slot has been reused.
pub enum GhostKey {
    Index(usize),
    Id(GhostId),
}

/// Copy the display fields and class facts together before game callbacks.
#[derive(Clone, Copy, Debug, Default)]
pub struct GhostSnapshot {
    pub fields: EeUnitsGhostFields,
    pub transformation: ee_base::math::types::GeTransformation,
    pub class: super::ghost_body::Class,
    /// The displayed player's upgrade at the time this ghost was read.
    pub upgrade: Option<crate::ids::StatsHandle>,
}

/// A single generation check and class lookup serve both drawing and placement.
/// Keep the large footprint borrowed unless the caller needs the display fields.
pub(super) struct GhostView<'w> {
    pub world: &'w crate::World,
    pub ghost: &'w GhostObj,
    pub class: Option<super::ghost_body::Class>,
}

impl GhostView<'_> {
    pub(super) fn snapshot(self) -> GhostSnapshot {
        let class = self.class.unwrap_or_default();
        let upgrade = super::player_upgrades::at(self.world, self.ghost.fields.mPlayer, class.kind as u32 as usize);
        GhostSnapshot { upgrade, fields: self.ghost.fields, transformation: self.ghost.transformation, class }
    }
}

impl GhostKey {
    pub(super) fn read(self, world: &crate::World) -> Option<GhostView<'_>> {
        let id = match self {
            Self::Index(index) => crate::app::ghosts::at_in(world, index)?,
            Self::Id(id) => id,
        };
        let ghost = world.ghost(id)?;
        let class = ghost
            .fields
            .mUnitClass
            .and_then(|id| world.class(id))
            .map(|c| super::ghost_body::Class::from_fields(c.as_handle(), &c.fields));
        Some(GhostView { world, ghost, class })
    }

    pub fn snapshot_in(self, world: &crate::World) -> Option<GhostSnapshot> {
        self.read(world).map(GhostView::snapshot)
    }
}

/// Publishing appends the placement after its final edit. An orientation
/// callback can remove the original ghost, leaving a stale list entry
/// that clear() must skip without editing the replacement generation.
#[derive(Clone, Copy)]
pub enum GhostEdit {
    Update(GhostId),
    Publish(GhostId),
}

impl From<GhostId> for GhostEdit {
    fn from(id: GhostId) -> Self {
        Self::Update(id)
    }
}

impl GhostEdit {
    pub(super) fn id(self) -> GhostId {
        match self {
            Self::Update(g) | Self::Publish(g) => g,
        }
    }
    pub(crate) fn apply<R>(self, world: &mut crate::World, edit: impl FnOnce(&mut GhostObj) -> R) -> Option<R> {
        let id = self.id();
        let result = world.ghost_mut(id).map(edit);
        if matches!(self, Self::Publish(_)) {
            crate::app::ghosts::push_in(world, id);
        }
        result
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::mem::{offset_of, size_of};

    #[test]
    fn the_records_have_the_c_layout_of_their_members() {
        assert_eq!(offset_of!(EeUnitsComplexDopFields, mAnimation), size_of::<ImageLink<GraphicObjectHandle>>());
        assert!(offset_of!(EeUnitsComplexDopFields, mIsFoundation) > offset_of!(EeUnitsComplexDopFields, mFrame));
    }

    #[test]
    fn the_defaults_are_zero_and_null() {
        let (g, d) = (EeUnitsGhostFields::default(), EeUnitsComplexDopFields::default());
        assert!(g.mPlayer.is_none() && g.mUnitClass.is_none() && d.mModel == ImageLink::None);
        assert!(g.mHeights.iter().all(|h| *h == 0.0) && !g.mFootprint[11][11] && d.mPackedHitPoints == 0);
    }

    #[test]
    fn remembered_build_state_is_a_copy_and_ignores_the_tail_on_simple_images() {
        let mut world = crate::World::new();
        let id = world.register_doppelganger(DoppelgangerObj::default());
        let saved = world.doppelganger_mut(id).unwrap();
        saved.complex.mPackedHitPoints = 18;
        assert!(saved.is_built());
        assert_eq!(saved.hit_points(), -1);
        saved.base.mIsComplex = true;
        let initial = DoppelgangerView::new(&world, id).unwrap().object.clone();
        world.doppelganger_mut(id).unwrap().complex.mPackedHitPoints |= i32::MIN;
        let refreshed = DoppelgangerView::new(&world, id).unwrap();
        assert!(!initial.is_built());
        assert_eq!(initial.hit_points(), 18);
        assert!(refreshed.object.is_built());
        assert_eq!(refreshed.object.hit_points(), 18);
    }

    #[test]
    fn tile_lookup_checks_both_the_owner_and_dense_slot() {
        let mut world = crate::World::new();
        let mut map = Box::new(crate::world::map::Map::new(1.0));
        world.name_map(&mut map);
        map.reserve_tiles(1);
        let (index, tile) = map.take_next_tile(0.0).unwrap();
        let (tile, other) = (tile.unwrap(), TileHandle::from_u64(tile.unwrap().raw_u64() + 1).unwrap());
        world.install_map(map);
        let id = world.register_doppelganger(DoppelgangerObj::default());
        let mut unit = Box::new(crate::world::Unit::new(true));
        unit.rts.mIsValid = true;
        let (unit_id, handle) = world.units_mut().insert(unit, false);
        let [viewer, stranger] = [9, 8].map(PlayerHandle::fixture);
        let base = &mut world.doppelganger_mut(id).unwrap().base;
        base.mUnit = ImageLink::Live(handle);
        base.mPlayer = ImageLink::Live(viewer);
        let view = DoppelgangerView::new(&world, id).unwrap();
        assert_eq!(view.tile(), None);
        assert!(view.saved_on(tile));
        assert_eq!(view.minimap_unit(tile, viewer), Some(handle));
        assert_eq!(view.minimap_unit(tile, stranger), None);
        // Until the repair a loaded image has the numbers of the save. They name nobody, whatever handles exist.
        let saved = (ImageLink::Saved(handle.raw_u64() as u32), ImageLink::Saved(viewer.raw_u64() as u32));
        let base = &mut world.doppelganger_mut(id).unwrap().base;
        (base.mUnit, base.mPlayer) = saved;
        let view = DoppelgangerView::new(&world, id).unwrap();
        assert_eq!(view.minimap_unit(tile, viewer), None);
        assert!(!view.saved_on(tile));
        let base = &mut world.doppelganger_mut(id).unwrap().base;
        (base.mUnit, base.mPlayer) = (ImageLink::Live(handle), ImageLink::Live(viewer));
        let base = &mut world.doppelganger_mut(id).unwrap().base;
        base.mTile = Some(index);
        base.mIsComplex = true;
        let view = DoppelgangerView::new(&world, id).unwrap();
        assert_eq!(view.tile(), Some(tile));
        assert!(view.saved_on(tile));
        assert!(!view.saved_on(other));
        assert_eq!(view.minimap_unit(other, viewer), None);
        assert_eq!(view.minimap_unit(tile, viewer), Some(handle));
        world.doppelganger_mut(id).unwrap().base.mTile = Some(index + 1);
        assert_eq!(DoppelgangerView::new(&world, id).unwrap().tile(), None);
        world.units_mut().remove(unit_id);
        assert!(!DoppelgangerView::new(&world, id).unwrap().saved_on(tile));
        world.remove_doppelganger(id);
        assert!(DoppelgangerView::new(&world, id).is_none());
    }

    #[test]
    fn each_ghost_snapshot_uses_the_current_player_upgrade_for_its_class() {
        let mut w = crate::World::new();
        let slot = crate::ids::ClassId::new(2);
        let mut class = crate::world::UnitClass::new();
        class.fields.mUnitType = 1;
        w.unit_classes_mut().insert(slot, class);
        let mut player = Box::new(crate::world::Player::new());
        player.objects.upgrades = vec![None, crate::ids::StatsHandle::from_raw(41)];
        let owner = w.register_unplaced_player(player);
        let mut ghost = GhostObj::default();
        ghost.fields.mPlayer = Some(owner);
        ghost.fields.mUnitClass = Some(slot);
        let id = w.register_ghost(ghost);
        let first = GhostKey::Id(id).snapshot_in(&w).unwrap();
        w.player_by_handle_mut(owner).unwrap().objects.upgrades[1] = crate::ids::StatsHandle::from_raw(42);
        assert_eq!(first.upgrade, crate::ids::StatsHandle::from_raw(41));
        assert_eq!(GhostKey::Id(id).snapshot_in(&w).unwrap().upgrade, crate::ids::StatsHandle::from_raw(42));
    }

    #[test]
    fn world_owns_doppelgangers_and_ghosts() {
        let mut w = crate::world::World::new();
        let mut dop = DoppelgangerObj::default();
        dop.base.mIsComplex = true;
        let dh = w.register_doppelganger(dop);
        assert_eq!(w.doppelganger(dh).map(|d| d.base.mIsComplex), Some(true));
        w.doppelganger_mut(dh).unwrap().complex.mTileX = 12;
        assert_eq!(w.doppelganger(dh).map(|d| d.complex.mTileX), Some(12));
        assert!(w.remove_doppelganger(dh).is_some());
        assert!(w.doppelganger(dh).is_none());

        let gh = w.register_ghost(GhostObj::default());
        w.ghost_mut(gh).unwrap().fields.mCanPlace = true;
        assert_eq!(w.ghost(gh).map(|g| g.fields.mCanPlace), Some(true));
        assert!(w.remove_ghost(gh).is_some());
        assert!(w.ghost(gh).is_none());
    }
}
