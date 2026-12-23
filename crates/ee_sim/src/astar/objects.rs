//! The continent manager's objects (areas, path sectors and sub sectors) owned by [`AreaTable`]
//! (`Arena<AreaId, Area>` inside [`World`](crate::world::World); Phase 3 WP-C).
//!
//! The table issues each area, herd and town a key when it is filed. An [`AreaRef`] names one of
//! any owner; `cp/herd.rs` and `cp/town.rs` share [`EeAStarAreaObj`] and still pass the numbers of
//! their handles. Allocation order is tracked by [`AreaId`] slot index, which the continent
//! passes (`assign_kind_ids`, H2) follow.

use crate::ids::{AreaHandle, AreaRef, HandleKey, HerdHandle, KeyIssuer, PlayerHandle, PlayerKey, TownHandle};

use crate::arena::Arena;
use crate::astar::area::EeAStarAreaRecord;
use crate::astar::area_kinds::{
    EeAStarChokeRecord, EeAStarForestRecord, EeAStarHillRecord, EeAStarPathAreaRecord, EeAStarRectRecord,
};
use crate::astar::cm::EeAStarCmTable;
use crate::astar::continent::EeAStarContinentRecord;
use crate::astar::ffi::SparsePoints;
use crate::astar::sector_rec::{EeAStarSectorRecord, EeAStarSubSectorRecord};
use crate::cp::herd::{EeCpHerdObj, EeHerdFields};
use crate::cp::town::{EeCpTownObj, EeTownFields};
use crate::ids::AreaId;
use crate::world::handle_map::HandleMap;

/// `EEAIArea`: the record, then `mTiles` (`U2DSparseArrayPointContainer`).
#[derive(Debug, Default)]
pub struct EeAStarAreaObj {
    pub area: EeAStarAreaRecord,
    pub tiles: SparsePoints,
}

/// `EEAIContinent`.
#[derive(Debug, Default)]
pub struct EeAStarContinentObj {
    pub base: EeAStarAreaObj,
    pub rec: EeAStarContinentRecord,
}

/// `EEAIPathArea`.
#[derive(Debug, Default)]
pub struct EeAStarPathAreaObj {
    pub base: EeAStarAreaObj,
    pub rec: EeAStarPathAreaRecord,
}

/// `EEAIForest`.
#[derive(Debug, Default)]
pub struct EeAStarForestObj {
    pub base: EeAStarAreaObj,
    pub rec: EeAStarForestRecord,
}

/// `EEAIHill`.
#[derive(Debug, Default)]
pub struct EeAStarHillObj {
    pub base: EeAStarAreaObj,
    pub rec: EeAStarHillRecord,
}

/// `EEAIChokePoint`.
#[derive(Debug, Default)]
pub struct EeAStarChokeObj {
    pub base: EeAStarAreaObj,
    pub rec: EeAStarChokeRecord,
}

/// `EEAIRectangleArea`.
#[derive(Debug, Default)]
pub struct EeAStarRectObj {
    pub base: EeAStarAreaObj,
    pub rec: EeAStarRectRecord,
}

/// `EEAIPathSector`.
#[derive(Debug, Default)]
pub struct EeAStarSectorObj {
    pub rec: EeAStarSectorRecord,
}

/// `EEAIPathSubSector`: the record, then `mTiles`.
#[derive(Debug, Default)]
pub struct EeAStarSubSectorObj {
    pub rec: EeAStarSubSectorRecord,
    pub tiles: SparsePoints,
}

#[derive(Debug)]
pub(super) enum AreaPayload {
    Continent(Box<EeAStarContinentObj>),
    PathArea(Box<EeAStarPathAreaObj>),
    Forest(Box<EeAStarForestObj>),
    Hill(Box<EeAStarHillObj>),
    Choke(Box<EeAStarChokeObj>),
    Rect(Box<EeAStarRectObj>),
    Sector(Box<EeAStarSectorObj>),
    SubSector(Box<EeAStarSubSectorObj>),
}

impl AreaPayload {
    fn new(table: EeAStarCmTable) -> Self {
        use EeAStarCmTable as T;
        match table {
            T::Continents => AreaPayload::Continent(Box::default()),
            T::PathAreas => AreaPayload::PathArea(Box::default()),
            T::Forests => AreaPayload::Forest(Box::default()),
            T::Hills => AreaPayload::Hill(Box::default()),
            T::ChokePoints => AreaPayload::Choke(Box::default()),
            T::RectangleAreas => AreaPayload::Rect(Box::default()),
            T::PathSectors => AreaPayload::Sector(Box::default()),
            T::PathSubSectors => AreaPayload::SubSector(Box::default()),
        }
    }

    fn kind(&self) -> EeAStarCmTable {
        match self {
            Self::Continent(_) => EeAStarCmTable::Continents,
            Self::PathArea(_) => EeAStarCmTable::PathAreas,
            Self::Forest(_) => EeAStarCmTable::Forests,
            Self::Hill(_) => EeAStarCmTable::Hills,
            Self::Choke(_) => EeAStarCmTable::ChokePoints,
            Self::Rect(_) => EeAStarCmTable::RectangleAreas,
            Self::Sector(_) => EeAStarCmTable::PathSectors,
            Self::SubSector(_) => EeAStarCmTable::PathSubSectors,
        }
    }

    pub(super) fn area_base(&self) -> Option<&EeAStarAreaObj> {
        match self {
            Self::Continent(b) => Some(&b.base),
            Self::PathArea(b) => Some(&b.base),
            Self::Forest(b) => Some(&b.base),
            Self::Hill(b) => Some(&b.base),
            Self::Choke(b) => Some(&b.base),
            Self::Rect(b) => Some(&b.base),
            Self::Sector(_) | Self::SubSector(_) => None,
        }
    }

    pub(super) fn area_base_mut(&mut self) -> Option<&mut EeAStarAreaObj> {
        match self {
            Self::Continent(b) => Some(&mut b.base),
            Self::PathArea(b) => Some(&mut b.base),
            Self::Forest(b) => Some(&mut b.base),
            Self::Hill(b) => Some(&mut b.base),
            Self::Choke(b) => Some(&mut b.base),
            Self::Rect(b) => Some(&mut b.base),
            Self::Sector(_) | Self::SubSector(_) => None,
        }
    }
}

/// An owned continent-manager area, sector, or sub-sector stored in [`AreaTable`].
#[derive(Debug)]
pub struct Area {
    payload: AreaPayload,
    handle: AreaHandle,
}

impl Area {
    /// Table kind of this area.
    #[inline]
    pub fn kind(&self) -> EeAStarCmTable {
        self.payload.kind()
    }

    /// The key this area's table gave it.
    #[inline]
    pub fn as_handle(&self) -> AreaHandle {
        self.handle
    }

    /// If this is a `PathSectors` entry, drains and returns its owned sub-sector handles.
    fn take_sub_sector_handles(&mut self) -> Vec<AreaHandle> {
        let AreaPayload::Sector(o) = &mut self.payload else {
            return Vec::new();
        };
        std::mem::take(&mut o.rec.lists.sub_sectors).into_iter().filter_map(|s| s.sub).collect()
    }
}

/// Owned arena of continent-manager areas (`Arena<AreaId, Area>`), plus CP herds,
/// stored in [`World`](crate::world::World).
///
/// Herds use a separate arena so continent-manager `AreaId` slot ordering (H2) is
/// completely unaffected by herd allocation and deallocation. CP towns are stored in
/// [`TownTable`] alongside [`AreaTable`] on [`World`](crate::world::World).
#[derive(Debug, Default)]
pub struct AreaTable {
    arena: Arena<AreaId, Area>,
    by_handle: HandleMap<AreaId>,
    herds: Arena<AreaId, Box<EeCpHerdObj>>,
    herd_by_handle: HandleMap<AreaId>,
    pub(crate) keys: KeyIssuer<AreaHandle>,
    pub(crate) herd_keys: KeyIssuer<HerdHandle>,
}

/// Owned arena of CP towns (`EeCpTownObj`), stored in [`World`](crate::world::World).
#[derive(Debug, Default)]
pub struct TownTable {
    towns: Arena<AreaId, Box<EeCpTownObj>>,
    town_by_handle: HandleMap<AreaId>,
    pub(crate) keys: KeyIssuer<TownHandle>,
}

impl TownTable {
    pub fn new() -> Self {
        Self::default()
    }

    pub fn alloc_town(&mut self, player: impl PlayerKey) -> (AreaId, TownHandle) {
        let town = EeTownFields {
            mPlayer: crate::units::player_objects::HumanPlayerHandle::from_raw(PlayerHandle::opt_raw(player.key())),
            ..EeTownFields::default()
        };
        let obj = Box::new(EeCpTownObj { area: EeAStarAreaObj::default(), town });
        let handle = self.keys.issue();
        let id = self.towns.insert(obj);
        self.town_by_handle.insert(handle.raw_u64(), id);
        (id, handle)
    }

    pub fn remove_town(&mut self, handle: impl HandleKey<TownHandle>) -> Option<Box<EeCpTownObj>> {
        let id = self.town_by_handle.remove(handle.key()?.raw_u64())?;
        self.towns.remove(id)
    }

    pub fn contains(&self, handle: impl HandleKey<TownHandle>) -> bool {
        handle.key().is_some_and(|town| self.town_by_handle.contains(town.raw_u64()))
    }

    pub fn get(&self, handle: impl HandleKey<TownHandle>) -> Option<&EeCpTownObj> {
        let id = *self.town_by_handle.get(handle.key()?.raw_u64())?;
        self.towns.get(id).map(Box::as_ref)
    }

    /// A point callback can retire a town. Only the original one
    /// receives the new group, keeping nested field edits.
    pub(crate) fn assign_patrol(&mut self, id: AreaId, group: crate::ids::PatrolGroupId) {
        if let Some(town) = self.towns.get_mut(id) {
            town.town.mPatrolGroup = Some(group);
        }
    }

    pub fn get_mut(&mut self, handle: impl HandleKey<TownHandle>) -> Option<&mut EeCpTownObj> {
        let id = *self.town_by_handle.get(handle.key()?.raw_u64())?;
        self.towns.get_mut(id).map(Box::as_mut)
    }
}

impl AreaTable {
    /// Creates an empty area table.
    pub fn new() -> Self {
        Self::default()
    }

    /// Allocates a new area of table `table`'s kind, returning its generational [`AreaId`] and handle.
    pub fn alloc(&mut self, table: EeAStarCmTable) -> (AreaId, AreaHandle) {
        self.insert(AreaPayload::new(table))
    }

    fn insert(&mut self, payload: AreaPayload) -> (AreaId, AreaHandle) {
        let handle = self.keys.issue();
        let id = self.arena.insert(Area { payload, handle });
        self.by_handle.insert(handle.raw_u64(), id);
        (id, handle)
    }

    /// Frees the area with key `id` (and any owned sub-sectors for `PathSectors`).
    pub fn free(&mut self, id: AreaId) -> bool {
        let Some(mut area) = self.arena.remove(id) else {
            return false;
        };
        self.by_handle.remove(area.as_handle().raw_u64());
        let subs = area.take_sub_sector_handles();
        drop(area);
        for sub in subs {
            self.free_by_handle(sub);
        }
        true
    }

    /// Frees the area `handle` (none is a no-op).
    pub fn free_by_handle(&mut self, handle: impl HandleKey<AreaHandle>) -> bool {
        let Some(id) = handle.key().and_then(|area| self.by_handle.remove(area.raw_u64())) else {
            return false;
        };
        if let Some(mut area) = self.arena.remove(id) {
            let subs = area.take_sub_sector_handles();
            drop(area);
            for sub in subs {
                self.free_by_handle(sub);
            }
            true
        } else {
            false
        }
    }

    /// Looks up the [`AreaId`] of `handle`.
    #[inline]
    pub fn id_of(&self, handle: impl HandleKey<AreaHandle>) -> Option<AreaId> {
        self.by_handle.get(handle.key()?.raw_u64()).copied()
    }

    /// Looks up the handle for `id`.
    #[inline]
    pub fn handle_of(&self, id: AreaId) -> Option<AreaHandle> {
        self.arena.get(id).map(Area::as_handle)
    }

    /// Looks up an area by [`AreaId`].
    #[inline]
    pub fn get(&self, id: AreaId) -> Option<&Area> {
        self.arena.get(id)
    }

    pub(super) fn payload(&self, handle: impl HandleKey<AreaHandle>) -> Option<&AreaPayload> {
        Some(&self.get(self.id_of(handle)?)?.payload)
    }

    pub(super) fn payload_mut(&mut self, handle: impl HandleKey<AreaHandle>) -> Option<&mut AreaPayload> {
        let id = self.id_of(handle)?;
        Some(&mut self.arena.get_mut(id)?.payload)
    }

    pub(crate) fn path_area_mut(&mut self, id: AreaId) -> Option<&mut EeAStarPathAreaObj> {
        match &mut self.arena.get_mut(id)?.payload {
            AreaPayload::PathArea(area) => Some(area),
            _ => None,
        }
    }

    /// Resolve a path area only inside the current edit of its owning table.
    pub(super) fn path_record_mut(&mut self, handle: impl HandleKey<AreaHandle>) -> Option<&mut EeAStarPathAreaRecord> {
        let id = self.id_of(handle)?;
        self.path_area_mut(id).map(|a| &mut a.rec)
    }

    pub(crate) fn continent(&self, handle: impl HandleKey<AreaHandle>) -> Option<&EeAStarContinentObj> {
        match &self.get(self.id_of(handle)?)?.payload {
            AreaPayload::Continent(area) => Some(area),
            _ => None,
        }
    }

    pub(crate) fn continent_mut(&mut self, handle: impl HandleKey<AreaHandle>) -> Option<&mut EeAStarContinentObj> {
        let id = self.id_of(handle)?;
        match &mut self.arena.get_mut(id)?.payload {
            AreaPayload::Continent(area) => Some(area),
            _ => None,
        }
    }

    pub(crate) fn path_area(&self, handle: impl HandleKey<AreaHandle>) -> Option<&EeAStarPathAreaObj> {
        match &self.get(self.id_of(handle)?)?.payload {
            AreaPayload::PathArea(area) => Some(area),
            _ => None,
        }
    }

    pub(crate) fn forest(&self, handle: impl HandleKey<AreaHandle>) -> Option<&EeAStarForestObj> {
        match &self.get(self.id_of(handle)?)?.payload {
            AreaPayload::Forest(area) => Some(area),
            _ => None,
        }
    }

    pub(crate) fn forest_mut(&mut self, handle: impl HandleKey<AreaHandle>) -> Option<&mut EeAStarForestObj> {
        let id = self.id_of(handle)?;
        match &mut self.arena.get_mut(id)?.payload {
            AreaPayload::Forest(area) => Some(area),
            _ => None,
        }
    }

    pub(crate) fn sector(&self, handle: impl HandleKey<AreaHandle>) -> Option<&EeAStarSectorRecord> {
        match &self.get(self.id_of(handle)?)?.payload {
            AreaPayload::Sector(area) => Some(&area.rec),
            _ => None,
        }
    }

    pub(crate) fn sub(&self, handle: impl HandleKey<AreaHandle>) -> Option<&EeAStarSubSectorRecord> {
        self.sub_object(handle).map(|area| &area.rec)
    }

    pub(super) fn sub_object(&self, handle: impl HandleKey<AreaHandle>) -> Option<&EeAStarSubSectorObj> {
        match &self.get(self.id_of(handle)?)?.payload {
            AreaPayload::SubSector(area) => Some(area),
            _ => None,
        }
    }

    pub(crate) fn sector_mut(&mut self, handle: impl HandleKey<AreaHandle>) -> Option<&mut EeAStarSectorRecord> {
        let id = self.id_of(handle)?;
        match &mut self.arena.get_mut(id)?.payload {
            AreaPayload::Sector(area) => Some(&mut area.rec),
            _ => None,
        }
    }

    pub(crate) fn sub_mut(&mut self, handle: impl HandleKey<AreaHandle>) -> Option<&mut EeAStarSubSectorObj> {
        let id = self.id_of(handle)?;
        match &mut self.arena.get_mut(id)?.payload {
            AreaPayload::SubSector(area) => Some(area),
            _ => None,
        }
    }

    pub(crate) fn serial(&self, handle: impl HandleKey<AreaHandle>) -> Option<u32> {
        Some(self.get(self.id_of(handle)?)?.payload.area_base()?.area.serial)
    }

    /// Number of live areas in this table.
    #[inline]
    pub fn len(&self) -> usize {
        self.arena.len()
    }

    /// True if no areas are currently allocated.
    #[inline]
    pub fn is_empty(&self) -> bool {
        self.arena.is_empty()
    }

    /// Frees every area in this table.
    pub fn clear(&mut self) {
        self.by_handle.clear();
        self.arena.clear();
    }

    /// Allocates a new CP herd in this table, returning its [`AreaId`] and handle.
    pub fn alloc_herd(&mut self, area_type: i32) -> (AreaId, HerdHandle) {
        let mut area = EeAStarAreaObj::default();
        area.area.area_type = area_type;
        let herd = EeHerdFields::default();
        let obj = Box::new(EeCpHerdObj { area, herd });
        let handle = self.herd_keys.issue();
        let id = self.herds.insert(obj);
        self.herd_by_handle.insert(handle.raw_u64(), id);
        (id, handle)
    }

    /// Removes a CP herd from this table and returns its owned box for teardown.
    pub fn remove_herd(&mut self, handle: impl HandleKey<HerdHandle>) -> Option<Box<EeCpHerdObj>> {
        let id = self.herd_by_handle.remove(handle.key()?.raw_u64())?;
        self.herds.remove(id)
    }

    /// The table that lists areas of this one's kind.
    pub fn table_of(&self, handle: impl HandleKey<AreaHandle>) -> Option<EeAStarCmTable> {
        Some(self.get(self.id_of(handle)?)?.kind())
    }

    /// Every portable herd must be listed by exactly one player.
    pub fn herd_count(&self) -> usize {
        self.herds.len()
    }

    /// The herd's record, borrowed from the table that owns the handle.
    pub fn herd_fields(&self, handle: impl HandleKey<HerdHandle>) -> Option<&EeHerdFields> {
        let id = *self.herd_by_handle.get(handle.key()?.raw_u64())?;
        Some(&self.herds.get(id)?.herd)
    }

    /// Mutable fields of a live herd in this table.
    pub fn herd_fields_mut(&mut self, handle: impl HandleKey<HerdHandle>) -> Option<&mut EeHerdFields> {
        let id = *self.herd_by_handle.get(handle.key()?.raw_u64())?;
        Some(&mut self.herds.get_mut(id)?.herd)
    }

    #[cfg(test)]
    pub(crate) fn insert_continent_for_test(&mut self, handle: AreaHandle, obj: Box<EeAStarContinentObj>) -> AreaId {
        self.insert_payload_for_test(handle, AreaPayload::Continent(obj))
    }

    #[cfg(test)]
    pub(super) fn insert_payload_for_test(&mut self, handle: AreaHandle, payload: AreaPayload) -> AreaId {
        let id = self.arena.insert(Area { payload, handle });
        self.by_handle.insert(handle.raw_u64(), id);
        id
    }

    #[cfg(test)]
    pub(crate) fn insert_herd_for_test(&mut self, handle: HerdHandle, area_type: i32) -> AreaId {
        let mut area = EeAStarAreaObj::default();
        area.area.area_type = area_type;
        let id = self.herds.insert(Box::new(EeCpHerdObj { area, herd: EeHerdFields::default() }));
        self.herd_by_handle.insert(handle.raw_u64(), id);
        id
    }
}

#[cfg(test)]
impl TownTable {
    pub(crate) fn insert_town_for_test(&mut self, handle: TownHandle, player: impl PlayerKey) -> AreaId {
        let town = EeTownFields {
            mPlayer: crate::units::player_objects::HumanPlayerHandle::from_raw(PlayerHandle::opt_raw(player.key())),
            ..EeTownFields::default()
        };
        let mut area = EeAStarAreaObj::default();
        area.area.area_type = 5;
        let id = self.towns.insert(Box::new(EeCpTownObj { area, town }));
        self.town_by_handle.insert(handle.raw_u64(), id);
        id
    }
}

const _: fn() = || {
    fn assert_send<T: Send>() {}
    assert_send::<AreaTable>();
    assert_send::<TownTable>();
    assert_send::<Area>();
    assert_send::<EeAStarAreaObj>();
    assert_send::<EeAStarSubSectorObj>();
};

/// Region fixtures need a standalone edit. Production fills publish
/// directly in the scan's existing world borrow.
#[cfg(test)]
pub(super) fn publish(
    session: super::cm_passes::RegionOwner<'_>,
    payload: AreaPayload,
    sim_world: &mut crate::World,
) -> AreaHandle {
    session.update(|world| publish_in(world, payload), sim_world)
}

/// Publish the completed fill together with its parent link.
pub(super) fn publish_in(world: &mut crate::World, payload: AreaPayload) -> AreaHandle {
    let parent = match &payload {
        AreaPayload::SubSector(sub) => Some((sub.rec.sector, sub.rec.id)),
        _ => None,
    };
    let (_, handle) = world.areas_mut().insert(payload);
    if let Some((sector, id)) = parent {
        with_sector_in(world, sector, |record| record.insert_sub(id, Some(handle)));
    }
    handle
}

/// Publish a fixture with the same defaults as a region load.
#[cfg(test)]
pub fn new_object(
    owner: &dyn crate::world::game_hooks::GameWorld,
    t: EeAStarCmTable,
    sim_world: &mut crate::World,
) -> AreaHandle {
    publish(crate::astar::cm_passes::RegionOwner(owner), AreaPayload::new(t), sim_world)
}

/// Releases a fixture object. Production teardown frees complete CM tables.
#[cfg(test)]
pub fn free_object(owner: &dyn crate::world::game_hooks::GameWorld, h: AreaHandle) {
    owner.update(|w| w.areas_mut().free_by_handle(h));
}

/// What a lookup of a record that all three owners share takes: an area of a known owner, or the integer that code not
/// yet converted passes on, whose owner is the table that lists it.
pub trait AreaKey: Copy {
    fn find(self, areas: &AreaTable, towns: &TownTable) -> Option<AreaRef>;
}

macro_rules! area_keys {
    ($($name:ident)*) => {
        $(
            impl AreaKey for $name {
                fn find(self, _: &AreaTable, _: &TownTable) -> Option<AreaRef> {
                    Some(self.into())
                }
            }

            impl AreaKey for Option<$name> {
                fn find(self, _: &AreaTable, _: &TownTable) -> Option<AreaRef> {
                    self.map(Into::into)
                }
            }
        )*
    };
}

area_keys! { AreaRef AreaHandle HerdHandle TownHandle }

impl AreaKey for u64 {
    fn find(self, areas: &AreaTable, towns: &TownTable) -> Option<AreaRef> {
        let (town, area, herd) =
            (TownHandle::from_u64(self)?, AreaHandle::from_u64(self)?, HerdHandle::from_u64(self)?);
        if towns.contains(town) {
            Some(town.into())
        } else if areas.id_of(area).is_some() {
            Some(area.into())
        } else {
            areas.herd_by_handle.contains(herd.raw_u64()).then_some(herd.into())
        }
    }
}

/// An area handle can name one of three independently owned record types.
/// Resolve it once, then project the requested fields within the same borrow.
enum AreaMut<'a> {
    Cm(&'a mut AreaPayload),
    Herd(&'a mut EeCpHerdObj),
    Town(&'a mut EeCpTownObj),
}

impl<'a> AreaMut<'a> {
    fn resolve(world: &'a mut crate::World, area: impl AreaKey) -> Option<Self> {
        Some(match area.find(world.areas(), world.towns())? {
            AreaRef::Town(town) => AreaMut::Town(world.towns_mut().get_mut(town)?),
            AreaRef::Pathing(area) => AreaMut::Cm(world.areas_mut().payload_mut(area)?),
            AreaRef::Herd(herd) => {
                let store = world.areas_mut();
                let id = *store.herd_by_handle.get(herd.raw_u64())?;
                AreaMut::Herd(store.herds.get_mut(id)?)
            }
        })
    }

    fn base(self) -> Option<&'a mut EeAStarAreaObj> {
        match self {
            AreaMut::Cm(payload) => payload.area_base_mut(),
            AreaMut::Herd(herd) => Some(&mut herd.area),
            AreaMut::Town(town) => Some(&mut town.area),
        }
    }
}

pub(super) fn restore_serial(world: &mut crate::World, handle: impl AreaKey, saved: Option<u32>) -> Option<u32> {
    let area = &mut AreaMut::resolve(world, handle)?.base()?.area;
    if let Some(serial) = saved {
        area.serial = serial;
    }
    Some(area.serial)
}

/// Boundary shim for unmigrated external callers until they pass an explicit [`crate::World`].
/// Capture the region size from the same world that owns the area.
pub(crate) fn rebuild_hull_in(
    world: &mut crate::World,
    h: impl AreaKey,
    points: Option<&[crate::astar::continent_grid::TilePoint]>,
) {
    let region = crate::cp::influence::EeCpInfluence::region_size_in(world);
    let recording = world.shared.recording.clone();
    let Some(base) = AreaMut::resolve(world, h).and_then(AreaMut::base) else { return };
    if let Some(points) = points {
        base.tiles.set.create(points);
    }
    crate::astar::area_ops::update_hull_captured(&recording, &mut base.area, &base.tiles, region);
}

pub(crate) fn set_hull_in(world: &mut crate::World, h: impl AreaKey, points: &[crate::astar::hull::EeHullPoint]) {
    let recording = world.shared.recording.clone();
    if let Some(base) = AreaMut::resolve(world, h).and_then(AreaMut::base) {
        super::area_ops::set_hull_points(&recording, &mut base.area, points);
    }
}

/// Return the affected area kind so that forest bookkeeping runs after the edit.
pub(crate) fn remove_tile_in(
    world: &mut crate::World,
    h: impl AreaKey,
    p: crate::astar::hull::EeHullPoint,
) -> Option<i32> {
    let recording = world.shared.recording.clone();
    let base = AreaMut::resolve(world, h)?.base()?;
    super::area_ops::remove_tile_captured(&recording, &mut base.area, &mut base.tiles, p).then_some(base.area.area_type)
}

fn inspect_payload_in<R>(
    world: &crate::World,
    handle: impl HandleKey<AreaHandle>,
    f: impl FnOnce(&AreaPayload) -> Option<R>,
) -> Option<R> {
    f(world.areas().payload(handle)?)
}

fn with_payload_in<R>(
    world: &mut crate::World,
    handle: impl HandleKey<AreaHandle>,
    f: impl FnOnce(&mut AreaPayload) -> Option<R>,
) -> Option<R> {
    f(world.areas_mut().payload_mut(handle)?)
}

/// Runs `f` on the shared `EeAStarAreaRecord` and `SparsePoints` of a live CM area, herd, or town handle in `world`.
pub(crate) fn inspect_area_in<R>(
    world: &crate::World,
    handle: impl AreaKey,
    f: impl FnOnce(&EeAStarAreaRecord, &SparsePoints) -> R,
) -> Option<R> {
    let base = area_ref_in(world.areas(), world.towns(), handle)?;
    Some(f(&base.area, &base.tiles))
}

/// Runs `f` on the `EeAStarAreaRecord` and `SparsePoints` of a live CM area, herd, or town handle in `world`.
pub(crate) fn with_area_in<R>(
    world: &mut crate::World,
    handle: impl AreaKey,
    f: impl FnOnce(&mut EeAStarAreaRecord, &mut SparsePoints) -> R,
) -> Option<R> {
    let base = AreaMut::resolve(world, handle)?.base()?;
    Some(f(&mut base.area, &mut base.tiles))
}

pub(crate) fn area_ref_in<'a>(
    store: &'a AreaTable,
    towns: &'a TownTable,
    handle: impl AreaKey,
) -> Option<&'a EeAStarAreaObj> {
    match handle.find(store, towns)? {
        AreaRef::Town(town) => Some(&towns.get(town)?.area),
        AreaRef::Pathing(area) => store.payload(area)?.area_base(),
        AreaRef::Herd(herd) => Some(&store.herds.get(*store.herd_by_handle.get(herd.raw_u64())?)?.area),
    }
}

pub(crate) fn inspect_continent_in<R>(
    world: &crate::World,
    handle: impl HandleKey<AreaHandle>,
    f: impl FnOnce(&EeAStarContinentRecord) -> R,
) -> Option<R> {
    inspect_payload_in(world, handle, |p| match p {
        AreaPayload::Continent(o) => Some(f(&o.rec)),
        _ => None,
    })
}

#[cfg(test)]
pub(crate) fn with_continent_in<R>(
    world: &mut crate::World,
    handle: impl HandleKey<AreaHandle>,
    f: impl FnOnce(&mut EeAStarContinentRecord) -> R,
) -> Option<R> {
    with_payload_in(world, handle, |p| match p {
        AreaPayload::Continent(o) => Some(f(&mut o.rec)),
        _ => None,
    })
}

pub(crate) fn inspect_path_area_in<R>(
    world: &crate::World,
    handle: impl HandleKey<AreaHandle>,
    f: impl FnOnce(&EeAStarPathAreaRecord) -> R,
) -> Option<R> {
    inspect_payload_in(world, handle, |p| match p {
        AreaPayload::PathArea(o) => Some(f(&o.rec)),
        _ => None,
    })
}

#[allow(dead_code)]
pub(crate) fn with_path_area_in<R>(
    world: &mut crate::World,
    handle: impl HandleKey<AreaHandle>,
    f: impl FnOnce(&mut EeAStarPathAreaRecord) -> R,
) -> Option<R> {
    with_payload_in(world, handle, |p| match p {
        AreaPayload::PathArea(o) => Some(f(&mut o.rec)),
        _ => None,
    })
}

pub(crate) fn inspect_forest_in<R>(
    world: &crate::World,
    handle: impl HandleKey<AreaHandle>,
    f: impl FnOnce(&EeAStarForestRecord) -> R,
) -> Option<R> {
    inspect_payload_in(world, handle, |p| match p {
        AreaPayload::Forest(o) => Some(f(&o.rec)),
        _ => None,
    })
}

pub(crate) fn with_forest_in<R>(
    world: &mut crate::World,
    handle: impl HandleKey<AreaHandle>,
    f: impl FnOnce(&mut EeAStarForestRecord) -> R,
) -> Option<R> {
    with_payload_in(world, handle, |p| match p {
        AreaPayload::Forest(o) => Some(f(&mut o.rec)),
        _ => None,
    })
}

pub(crate) fn inspect_hill_in<R>(
    world: &crate::World,
    handle: impl HandleKey<AreaHandle>,
    f: impl FnOnce(&EeAStarHillRecord) -> R,
) -> Option<R> {
    inspect_payload_in(world, handle, |p| match p {
        AreaPayload::Hill(o) => Some(f(&o.rec)),
        _ => None,
    })
}

pub(crate) fn inspect_choke_in<R>(
    world: &crate::World,
    handle: impl HandleKey<AreaHandle>,
    f: impl FnOnce(&EeAStarChokeRecord) -> R,
) -> Option<R> {
    inspect_payload_in(world, handle, |p| match p {
        AreaPayload::Choke(o) => Some(f(&o.rec)),
        _ => None,
    })
}

pub(crate) fn with_rect_in<R>(
    world: &mut crate::World,
    handle: impl HandleKey<AreaHandle>,
    f: impl FnOnce(&mut EeAStarRectRecord) -> R,
) -> Option<R> {
    with_payload_in(world, handle, |p| match p {
        AreaPayload::Rect(o) => Some(f(&mut o.rec)),
        _ => None,
    })
}

pub(crate) fn inspect_sector_in<R>(
    world: &crate::World,
    handle: impl HandleKey<AreaHandle>,
    f: impl FnOnce(&EeAStarSectorRecord) -> R,
) -> Option<R> {
    inspect_payload_in(world, handle, |p| match p {
        AreaPayload::Sector(o) => Some(f(&o.rec)),
        _ => None,
    })
}

pub(crate) fn with_sector_in<R>(
    world: &mut crate::World,
    handle: impl HandleKey<AreaHandle>,
    f: impl FnOnce(&mut EeAStarSectorRecord) -> R,
) -> Option<R> {
    with_payload_in(world, handle, |p| match p {
        AreaPayload::Sector(o) => Some(f(&mut o.rec)),
        _ => None,
    })
}

pub(crate) fn inspect_sub_in<R>(
    world: &crate::World,
    handle: impl HandleKey<AreaHandle>,
    f: impl FnOnce(&EeAStarSubSectorRecord, &SparsePoints) -> R,
) -> Option<R> {
    inspect_payload_in(world, handle, |p| match p {
        AreaPayload::SubSector(o) => Some(f(&o.rec, &o.tiles)),
        _ => None,
    })
}

/// Player areas may call the simulation while changing their membership.
/// Read the initial fields and transition flags together, then merge only
/// the changed fields back into the original generation.
pub(crate) trait PlayerArea: Clone + Default + PartialEq {
    type Init;
    type Object;
    type Handle: Copy;
    fn allocate(world: &mut crate::World, init: Self::Init) -> Self::Handle;
    fn lookup(world: &crate::World, handle: Option<Self::Handle>) -> Option<(AreaId, &Self)>;
    fn merge(world: &mut crate::World, id: AreaId, before: &Self, after: Self);
    fn remove(world: &mut crate::World, handle: Option<Self::Handle>) -> Option<Box<Self::Object>>;
}

impl PlayerArea for EeTownFields {
    type Init = Option<PlayerHandle>;
    type Object = EeCpTownObj;
    type Handle = TownHandle;

    fn allocate(world: &mut crate::World, player: Option<PlayerHandle>) -> TownHandle {
        let towns = world.towns_mut();
        let (id, handle) = towns.alloc_town(player);
        towns.towns.get_mut(id).unwrap().area.area.area_type = 5; // kAIAreaTown
        handle
    }
    fn lookup(world: &crate::World, handle: Option<TownHandle>) -> Option<(AreaId, &Self)> {
        let towns = world.towns();
        let id = *towns.town_by_handle.get(handle?.raw_u64())?;
        Some((id, &towns.towns.get(id)?.town))
    }
    fn merge(world: &mut crate::World, id: AreaId, before: &Self, after: Self) {
        if let Some(obj) = world.towns_mut().towns.get_mut(id) {
            obj.town.merge_changed(before, after);
        }
    }
    fn remove(world: &mut crate::World, handle: Option<TownHandle>) -> Option<Box<Self::Object>> {
        world.towns_mut().remove_town(handle)
    }
}

impl PlayerArea for EeHerdFields {
    type Init = i32;
    type Object = EeCpHerdObj;
    type Handle = HerdHandle;

    fn allocate(world: &mut crate::World, area_type: i32) -> HerdHandle {
        world.areas_mut().alloc_herd(area_type).1
    }
    fn lookup(world: &crate::World, handle: Option<HerdHandle>) -> Option<(AreaId, &Self)> {
        let store = world.areas();
        let id = *store.herd_by_handle.get(handle?.raw_u64())?;
        Some((id, &store.herds.get(id)?.herd))
    }
    fn merge(world: &mut crate::World, id: AreaId, before: &Self, after: Self) {
        if let Some(obj) = world.areas_mut().herds.get_mut(id) {
            obj.herd.merge_changed(before, after);
        }
    }
    fn remove(world: &mut crate::World, handle: Option<HerdHandle>) -> Option<Box<Self::Object>> {
        world.areas_mut().remove_herd(handle)
    }
}

/// A herd may enter the simulation several times during an edit, but
/// physics cannot advance until that edit returns. Keep an absent clock
/// distinct from a signed tick that wrapped below zero.
#[derive(Clone, Copy, Default)]
pub(crate) struct AreaRuntime {
    pub(crate) transition: (bool, bool),
    pub(crate) time: Option<i32>,
}

impl AreaRuntime {
    fn read(world: &crate::World, timed: bool) -> Self {
        let Some(view) = crate::world::WorldView::from_world(world) else {
            // Standalone herds schedule the next growth from their own
            // simulation clock, even without a published world header.
            return Self {
                time: if timed { world.standalone_physics().map(|clock| clock.mGameTime) } else { None },
                ..Self::default()
            };
        };
        let fields = *view.fields().get();
        Self {
            transition: (fields.mLoadingSavedGame, fields.mClearing),
            time: if timed { view.physics().map(|clock| clock.mGameTime) } else { None },
        }
    }
}

/// Pin the simulation tables with the roster. Animal indices and media
/// must come from the same database generation throughout the operation.
pub(crate) struct HerdInputs {
    pub(crate) assets: std::sync::Arc<crate::world::game_hooks::SharedWorld>,
    pub(crate) data: std::sync::Arc<ee_data::tables::SimulationData>,
}

impl HerdInputs {
    pub(crate) fn read(world: &crate::World) -> Self {
        Self { assets: world.shared.clone(), data: world.data().clone() }
    }
}

/// Player ticks and archives already own the roster read. Keep that generation through
/// the callback and merge only the fields that the update itself changed.
pub struct HerdSnapshot {
    id: Option<AreaId>,
    handle: Option<HerdHandle>,
    before: EeHerdFields,
    runtime: AreaRuntime,
    inputs: HerdInputs,
    growth: Option<crate::cp::herd_world::Growth>,
}

impl HerdSnapshot {
    /// Missing handles still consume a record, without committing it to the roster.
    pub(crate) fn archive(world: &crate::World, handle: Option<HerdHandle>) -> Self {
        let current = EeHerdFields::lookup(world, handle);
        Self {
            id: current.map(|(id, _)| id),
            handle,
            before: current.map(|(_, f)| f.clone()).unwrap_or_default(),
            runtime: AreaRuntime::read(world, false),
            inputs: HerdInputs::read(world),
            growth: None,
        }
    }

    pub(crate) fn inspect(
        world: &crate::World,
        handle: Option<HerdHandle>,
        time: Option<u32>,
    ) -> Option<crate::units::player_tick::HerdTick<Self>> {
        let (id, fields) = EeHerdFields::lookup(world, handle)?;
        let due = time.is_some_and(|time| fields.mNextUpdateTime <= time && fields.mIsActive);
        Some(crate::units::player_tick::HerdTick {
            due: due.then(|| Self {
                id: Some(id),
                handle,
                before: fields.clone(),
                runtime: AreaRuntime::read(world, true),
                inputs: HerdInputs::read(world),
                growth: crate::cp::herd_world::Growth::new(fields),
            }),
            ended_members: (!due && fields.mState == 0xb).then(|| {
                fields
                    .mLists
                    .units
                    .iter()
                    .filter_map(|&id| world.unit_ids.resolve(id, crate::units::ffi::UnitLookup::Live))
                    .collect()
            }),
        })
    }

    pub(crate) fn grow(&mut self, world: &mut crate::World, time: u32) -> Option<crate::units::FinalRelease> {
        let growth = self.growth.as_mut()?;
        let animal = self.inputs.data.animal_fields(self.before.mAnimal).unwrap_or_default();
        growth.advance(world, &self.before, animal, time, self.runtime.time)
    }

    fn edit<R>(
        self,
        body: impl FnOnce(Option<HerdHandle>, &mut EeHerdFields, AreaRuntime, HerdInputs) -> R,
    ) -> (R, AreaWrite<EeHerdFields>) {
        let mut fields = self.before.clone();
        if let Some(growth) = self.growth {
            fields.mNumYoung = growth.young;
        }
        let result = body(self.handle, &mut fields, self.runtime, self.inputs);
        let write =
            AreaWrite { handle: self.handle, original: self.id.map(|id| (id, self.before)), fields, deleting: false };
        (result, write)
    }

    /// The next player sweep owns the roster borrow. Publish there, before
    /// checking the current occupant of the slot for terminal members.
    pub(crate) fn tick(
        self,
        body: impl FnOnce(Option<HerdHandle>, &mut EeHerdFields, AreaRuntime, HerdInputs),
    ) -> Option<Box<HerdWrite>> {
        let ((), write) = self.edit(body);
        write.changed().then(|| Box::new(HerdWrite(write)))
    }

    /// Archives have no guaranteed next roster read, even on error. Publish
    /// any partially loaded fields before returning the stream result.
    pub(crate) fn run<R>(
        self,
        owner: &dyn crate::world::game_hooks::GameWorld,
        body: impl FnOnce(Option<HerdHandle>, &mut EeHerdFields, AreaRuntime, HerdInputs, &mut crate::World) -> R,
        sim_world: &mut crate::World,
    ) -> R {
        let (result, write) = self.edit(|a, b, c, d| body(a, b, c, d, sim_world));
        write.finish(super::cm_passes::RegionOwner(owner), sim_world);
        result
    }
}

pub(crate) struct HerdWrite(AreaWrite<EeHerdFields>);

impl HerdWrite {
    pub(crate) fn publish(self, world: &mut crate::World) {
        drop(self.0.publish(world));
    }
}

pub(crate) enum AreaEdit<F: PlayerArea> {
    Create(F::Init),
    Update(Option<F::Handle>),
    /// A herd operation that schedules growth, birth or grazing.
    TimedUpdate(Option<F::Handle>),
    Delete(Option<F::Handle>),
}

/// Changes stay private while a nested operation may still edit or retire
/// this area. The generation also guards against a recycled handle on delete.
struct AreaWrite<F: PlayerArea> {
    handle: Option<F::Handle>,
    original: Option<(AreaId, F)>,
    fields: F,
    deleting: bool,
}

impl<F: PlayerArea> AreaWrite<F> {
    fn changed(&self) -> bool {
        self.original.as_ref().is_some_and(|(_, before)| self.deleting || *before != self.fields)
    }

    fn finish(self, session: super::cm_passes::RegionOwner<'_>, sim_world: &mut crate::World) {
        if self.changed() {
            drop(session.update(|world| self.publish(world), sim_world));
        }
    }

    fn publish(self, world: &mut crate::World) -> Option<Box<F::Object>> {
        let (id, before) = self.original?;
        if self.deleting {
            if F::lookup(world, self.handle)?.0 == id {
                return F::remove(world, self.handle);
            }
        } else if self.fields != before {
            F::merge(world, id, &before, self.fields);
        }
        None
    }
}

impl<F: PlayerArea> AreaEdit<F> {
    #[cfg(test)]
    pub(crate) fn run_in<R>(
        self,
        owner: &dyn crate::world::game_hooks::GameWorld,
        body: impl FnOnce(Option<F::Handle>, &mut F, AreaRuntime, &mut crate::World) -> R,
        sim_world: &mut crate::World,
    ) -> R {
        self.run_with_in(
            owner,
            |_| (),
            |h, fields, runtime, (), sim_world| body(h, fields, runtime, sim_world),
            sim_world,
        )
    }

    /// Project companion fields in the same generation as the destination, using
    /// the supplied simulation owner across callbacks and nested deletions.
    #[cfg(test)]
    pub(crate) fn run_with_in<T, R>(
        self,
        owner: &dyn crate::world::game_hooks::GameWorld,
        inputs: impl FnOnce(&crate::World) -> T,
        body: impl FnOnce(Option<F::Handle>, &mut F, AreaRuntime, T, &mut crate::World) -> R,
        sim_world: &mut crate::World,
    ) -> R {
        Self::run_phase(
            owner,
            |_| self,
            |world, handle, _, runtime| std::ops::ControlFlow::Continue((handle, runtime, inputs(world))),
            |fields, (handle, runtime, companion), sim_world| body(handle, fields, runtime, companion, sim_world),
            sim_world,
        )
    }

    /// Complete pure area work under one borrow. If a route or herd needs
    /// game callbacks, release the borrow first and publish the changes last.
    pub(crate) fn run_phase<T, R>(
        owner: &dyn crate::world::game_hooks::GameWorld,
        select: impl FnOnce(&crate::World) -> Self,
        prepare: impl FnOnce(&mut crate::World, Option<F::Handle>, &mut F, AreaRuntime) -> std::ops::ControlFlow<R, T>,
        resume: impl FnOnce(&mut F, T, &mut crate::World) -> R,
        sim_world: &mut crate::World,
    ) -> R {
        use std::ops::ControlFlow::{Break, Continue};
        let session = super::cm_passes::RegionOwner(owner);
        let pending = session.update(
            |world| {
                let edit = select(world);
                let deleting = matches!(edit, Self::Delete(_));
                let timed = matches!(edit, Self::TimedUpdate(_));
                let handle = match edit {
                    Self::Create(init) => Some(F::allocate(world, init)),
                    Self::Update(h) | Self::TimedUpdate(h) | Self::Delete(h) => h,
                };
                let original = F::lookup(world, handle).map(|(id, fields)| (id, fields.clone()));
                let fields = original.as_ref().map(|(_, before)| before.clone()).unwrap_or_default();
                let mut write = AreaWrite { handle, original, fields, deleting };
                let runtime = AreaRuntime::read(world, timed);
                match prepare(world, handle, &mut write.fields, runtime) {
                    Break(result) => Break((result, write.publish(world))),
                    Continue(work) => Continue((write, work)),
                }
            },
            sim_world,
        );
        match pending {
            Break((result, removed)) => {
                drop(removed);
                result
            }
            Continue((mut write, work)) => {
                let result = resume(&mut write.fields, work, sim_world);
                write.finish(session, sim_world);
                result
            }
        }
    }
}

#[cfg(test)]
pub fn new_herd(
    owner: &dyn crate::world::game_hooks::GameWorld,
    area_type: i32,
    sim_world: &mut crate::World,
) -> HerdHandle {
    AreaEdit::<EeHerdFields>::Create(area_type).run_in(owner, |h, _, _, _sim_world| h, sim_world).expect("a new herd")
}
#[cfg(test)]
pub fn delete_herd_storage(
    owner: &dyn crate::world::game_hooks::GameWorld,
    h: HerdHandle,
    sim_world: &mut crate::World,
) {
    AreaEdit::<EeHerdFields>::Delete(Some(h)).run_in(owner, |_, _, _, _sim_world| (), sim_world);
}
#[cfg(test)]
pub fn new_town_storage(
    owner: &dyn crate::world::game_hooks::GameWorld,
    player: Option<PlayerHandle>,
    sim_world: &mut crate::World,
) -> TownHandle {
    AreaEdit::<EeTownFields>::Create(player).run_in(owner, |h, _, _, _sim_world| h, sim_world).expect("a new town")
}
#[cfg(test)]
pub fn delete_town_storage(
    owner: &dyn crate::world::game_hooks::GameWorld,
    h: TownHandle,
    sim_world: &mut crate::World,
) {
    AreaEdit::<EeTownFields>::Delete(Some(h)).run_in(owner, |_, _, _, _sim_world| (), sim_world);
}

/// Runs `f` mutably on the `EeTownFields` of a live town handle in `world`.
pub(crate) fn with_town_fields_mut_in<R>(
    world: &mut crate::World,
    handle: impl HandleKey<TownHandle>,
    f: impl FnOnce(&mut EeTownFields) -> R,
) -> Option<R> {
    world.towns_mut().get_mut(handle).map(|town| f(&mut town.town))
}

#[cfg(test)]
mod tests {
    use super::*;

    fn with_herd_fields<R>(
        owner: &dyn crate::world::game_hooks::GameWorld,
        h: HerdHandle,
        f: impl FnOnce(&EeHerdFields) -> R,
    ) -> Option<R> {
        owner.inspect(|world| world.areas().herd_fields(h).map(f))
    }

    fn with_town_fields<R>(
        owner: &dyn crate::world::game_hooks::GameWorld,
        h: TownHandle,
        f: impl FnOnce(&EeTownFields) -> R,
    ) -> Option<R> {
        owner.inspect(|w| w.towns().get(h).map(|obj| f(&obj.town)))
    }

    #[test]
    fn no_local_changes_keep_nested_updates_but_deletion_still_retires_the_object() {
        let owner: &dyn crate::world::game_hooks::GameWorld = &crate::world::game_hooks::TestOwner::default();
        let town = owner.update(|sim_world| new_town_storage(owner, None, sim_world));
        owner.update(|sim_world| {
            AreaEdit::<EeTownFields>::Update(Some(town)).run_in(
                owner,
                |_, _, _, sim_world| {
                    AreaEdit::<EeTownFields>::Update(Some(town)).run_in(
                        owner,
                        |_, inner, _, _sim_world| inner.mValue = 42,
                        sim_world,
                    );
                },
                sim_world,
            )
        });
        assert_eq!(with_town_fields(owner, town, |t| t.mValue), Some(42));
        owner.update(|sim_world| delete_town_storage(owner, town, sim_world));
        assert_eq!(with_town_fields(owner, town, |t| t.mValue), None);
    }

    #[test]
    fn companion_town_can_be_retired_during_the_edit() {
        let owner: &dyn crate::world::game_hooks::GameWorld = &crate::world::game_hooks::TestOwner::default();
        let source = owner.update(|sim_world| {
            AreaEdit::<EeTownFields>::Create(None).run_in(
                owner,
                |h, fields, _, _sim_world| {
                    fields.mValue = 23;
                    h.expect("a new town")
                },
                sim_world,
            )
        });
        let dest = owner.update(|sim_world| new_town_storage(owner, None, sim_world));
        owner.update(|sim_world| {
            AreaEdit::<EeTownFields>::Update(Some(dest)).run_with_in(
                owner,
                |world| world.towns().get(source).map(|obj| obj.town),
                |_, fields, _, before, sim_world| {
                    delete_town_storage(owner, source, sim_world);
                    fields.mValue = before.unwrap().mValue;
                },
                sim_world,
            )
        });
        assert_eq!(with_town_fields(owner, dest, |t| t.mValue), Some(23));
        assert!(with_town_fields(owner, source, |_| ()).is_none());
        owner.update(|sim_world| delete_town_storage(owner, dest, sim_world));
    }

    const ALL: [EeAStarCmTable; 8] = [
        EeAStarCmTable::Continents,
        EeAStarCmTable::PathSectors,
        EeAStarCmTable::PathSubSectors,
        EeAStarCmTable::Forests,
        EeAStarCmTable::PathAreas,
        EeAStarCmTable::Hills,
        EeAStarCmTable::ChokePoints,
        EeAStarCmTable::RectangleAreas,
    ];

    #[test]
    fn objects_are_made_as_the_constructors_made_them_and_freed() {
        let owner: &dyn crate::world::game_hooks::GameWorld = &crate::world::game_hooks::TestOwner::default();
        for t in ALL {
            let h = owner.update(|sim_world| new_object(owner, t, sim_world));
            let id = owner.inspect(|world| {
                let table = world.areas();
                let id = table.id_of(h).expect("allocated handle has AreaId");
                assert_eq!(table.handle_of(id), Some(h));
                id
            });
            if !matches!(t, EeAStarCmTable::PathSectors | EeAStarCmTable::PathSubSectors) {
                let area_type =
                    owner.inspect(|world| inspect_area_in(world, h, |a, _| a.area_type)).expect("area record");
                assert_eq!(area_type, 0);
            }
            if t == EeAStarCmTable::PathAreas {
                assert_eq!(owner.inspect(|world| inspect_path_area_in(world, h, |r| r.unit_id)), Some(-1));
            }
            free_object(owner, h);
            owner.inspect(|world| {
                assert_eq!(world.areas().id_of(h), None);
                assert_eq!(world.areas().handle_of(id), None);
            });
        }
    }

    #[test]
    fn scheduled_herd_uses_the_supplied_owner_and_rejects_recycled_slots() {
        struct Owner(std::sync::Mutex<crate::World>);
        impl crate::world::game_hooks::GameWorld for Owner {
            fn read(&self, _: &'static std::panic::Location<'static>, f: &mut dyn FnMut(&crate::World)) {
                f(&self.0.try_lock().expect("no outstanding herd borrow"));
            }
            fn write(&self, _: &'static std::panic::Location<'static>, f: &mut dyn FnMut(&mut crate::World)) {
                f(&mut self.0.try_lock().expect("no outstanding herd borrow"));
            }
        }
        let cell = Owner(std::sync::Mutex::new(crate::World::new()));
        let owner: &dyn crate::world::game_hooks::GameWorld = &cell;
        let h = owner.update(|world| {
            let (_, h) = world.areas_mut().alloc_herd(9);
            let herd = world.areas_mut().herd_fields_mut(h).unwrap();
            herd.mNextUpdateTime = 15;
            herd.mIsActive = true;
            h
        });
        let pending = |time| owner.inspect(|w| HerdSnapshot::inspect(w, Some(h), time).unwrap().due);
        assert!(pending(Some(14)).is_none());
        assert!(pending(None).is_none());
        let due = pending(Some(15)).unwrap();
        owner.update(|sim_world| {
            due.run(
                owner,
                |handle, fields, runtime, inputs, world| {
                    assert_eq!(handle, Some(h));
                    assert_eq!(runtime.time, None);
                    fields.mBirthTimer = 4000;
                    {
                        assert!(std::sync::Arc::ptr_eq(&inputs.assets, &world.shared));
                        assert!(std::sync::Arc::ptr_eq(&inputs.data, world.data()));
                        world.areas_mut().herd_fields_mut(h).unwrap().mNumYoung = 1;
                    }
                },
                sim_world,
            )
        });
        let read = |handle| {
            owner.inspect(|w| {
                let fields = w.areas().herd_fields(handle).unwrap();
                (fields.mBirthTimer, fields.mNumYoung)
            })
        };
        assert_eq!(read(h), (4000, 1));
        let missing = owner.inspect(|w| HerdSnapshot::archive(w, None));
        assert_eq!(
            owner.update(|sim_world| missing.run(
                owner,
                |handle, fields, _, _, w| {
                    assert_eq!(handle, None);
                    fields.mBirthTimer = 77;
                    let old = w.areas().herd_fields(h).unwrap();
                    assert_eq!((old.mBirthTimer, old.mNumYoung), (4000, 1));
                    -10
                },
                sim_world
            )),
            -10
        );
        let load = owner.inspect(|w| HerdSnapshot::archive(w, Some(h)));
        assert_eq!(
            owner.update(|sim_world| load.run(
                owner,
                |_, fields, _, _, w| {
                    fields.mBirthTimer = 111;
                    let old = w.areas().herd_fields(h).unwrap();
                    assert_eq!((old.mBirthTimer, old.mNumYoung), (4000, 1));
                    -1
                },
                sim_world
            )),
            -1
        );
        assert_eq!(read(h), (111, 1));
        let mut replacement = None;
        let due = pending(Some(15)).unwrap();
        owner.update(|sim_world| {
            due.run(
                owner,
                |_, fields, _, _, w| {
                    fields.mBirthTimer = 999;
                    replacement = {
                        w.areas_mut().remove_herd(h).unwrap();
                        let (_, next) = w.areas_mut().alloc_herd(9);
                        w.areas_mut().herd_fields_mut(next).unwrap().mBirthTimer = 55;
                        Some(next)
                    }
                },
                sim_world,
            )
        });
        assert_eq!(read(replacement.unwrap()).0, 55);
    }

    #[test]
    fn timed_herd_update_without_physics_keeps_reentrant_membership_changes() {
        let owner: &dyn crate::world::game_hooks::GameWorld = &crate::world::game_hooks::TestOwner::default();
        let h = owner.update(|sim_world| new_herd(owner, 9, sim_world));
        owner.update(|sim_world| {
            AreaEdit::<EeHerdFields>::TimedUpdate(Some(h)).run_in(
                owner,
                |_, fields, runtime, sim_world| {
                    assert_eq!(runtime.transition, (false, false));
                    assert_eq!(runtime.time, None);
                    fields.mBirthTimer = 4000;
                    AreaEdit::<EeHerdFields>::Update(Some(h)).run_in(
                        owner,
                        |_, nested, _, _sim_world| nested.mNumYoung = 1,
                        sim_world,
                    );
                },
                sim_world,
            )
        });
        assert_eq!(with_herd_fields(owner, h, |f| (f.mBirthTimer, f.mNumYoung)), Some((4000, 1)));
        owner.update(|sim_world| delete_herd_storage(owner, h, sim_world));
    }

    #[test]
    fn nested_area_updates_merge_and_a_recycled_slot_rejects_the_outer_edit() {
        let owner: &dyn crate::world::game_hooks::GameWorld = &crate::world::game_hooks::TestOwner::default();
        let h = owner.update(|sim_world| new_town_storage(owner, None, sim_world));
        owner.update(|sim_world| {
            AreaEdit::<EeTownFields>::Update(Some(h)).run_in(
                owner,
                |_, outer, _, sim_world| {
                    outer.mTownID = 42;
                    AreaEdit::<EeTownFields>::Update(Some(h)).run_in(
                        owner,
                        |_, inner, _, _sim_world| {
                            inner.mValue = 9;
                        },
                        sim_world,
                    );
                },
                sim_world,
            )
        });
        assert_eq!(with_town_fields(owner, h, |t| (t.mTownID, t.mValue)), Some((42, 9)));
        let replacement = owner.update(|sim_world| {
            AreaEdit::<EeTownFields>::Update(Some(h)).run_in(
                owner,
                |_, outer, _, sim_world| {
                    outer.mTownID = 99;
                    delete_town_storage(owner, h, sim_world);
                    AreaEdit::<EeTownFields>::Create(None).run_in(
                        owner,
                        |new, t, _, _sim_world| {
                            t.mTownID = 77;
                            new.expect("a new town")
                        },
                        sim_world,
                    )
                },
                sim_world,
            )
        });
        assert_eq!(with_town_fields(owner, replacement, |t| t.mTownID), Some(77));
        owner.update(|sim_world| delete_town_storage(owner, replacement, sim_world));
    }

    #[test]
    fn shared_area_access_rejects_cross_kind_and_released_handles() {
        let owner: &dyn crate::world::game_hooks::GameWorld = &crate::world::game_hooks::TestOwner::default();
        let town = owner.update(|sim_world| new_town_storage(owner, None, sim_world));
        let herd = owner.update(|sim_world| new_herd(owner, 9, sim_world));
        for (h, serial) in [(AreaRef::Town(town), 17), (AreaRef::Herd(herd), 23)] {
            owner.update(|w| with_area_in(w, h, |a, _| a.serial = serial)).expect("area base");
            assert!(owner.inspect(|w| inspect_continent_in(w, h.raw_u64(), |_| ())).is_none());
            assert_eq!(owner.inspect(|w| inspect_area_in(w, h, |a, _| a.serial)), Some(serial));
        }
        assert!(owner.inspect(|w| w.towns().get(herd.raw_u64()).is_none()));
        assert!(owner.inspect(|w| w.areas().herd_fields(town.raw_u64()).is_none()));
        owner.update(|sim_world| delete_town_storage(owner, town, sim_world));
        owner.update(|sim_world| delete_herd_storage(owner, herd, sim_world));
        for h in [0, town.raw_u64(), herd.raw_u64()] {
            assert!(owner.inspect(|w| inspect_area_in(w, h, |_, _| ())).is_none());
            assert!(owner.inspect(|w| w.towns().get(h).is_none()));
            assert!(owner.inspect(|w| w.areas().herd_fields(h).is_none()));
        }
    }

    #[test]
    fn a_sector_frees_its_sub_sectors() {
        let owner: &dyn crate::world::game_hooks::GameWorld = &crate::world::game_hooks::TestOwner::default();
        let s = owner.update(|sim_world| new_object(owner, EeAStarCmTable::PathSectors, sim_world));
        let mut child = Box::<EeAStarSubSectorObj>::default();
        child.rec.sector = Some(s);
        child.rec.id = 3;
        let sub = owner.update(|sim_world| {
            publish(crate::astar::cm_passes::RegionOwner(owner), AreaPayload::SubSector(child), sim_world)
        });
        let sub_id = owner
            .inspect(|world| {
                assert_eq!(inspect_sector_in(world, s, |sec| sec.lists.sub_sectors[0].sub), Some(Some(sub)));
                world.areas().id_of(sub)
            })
            .unwrap();
        free_object(owner, s);
        assert_eq!(owner.inspect(|world| world.areas().handle_of(sub_id)), None);
    }

    #[test]
    fn area_table_assigns_deterministic_slot_order() {
        let mut table = AreaTable::new();
        let (a, ha) = table.alloc(EeAStarCmTable::PathAreas);
        let (b, hb) = table.alloc(EeAStarCmTable::PathAreas);
        let (c, hc) = table.alloc(EeAStarCmTable::PathAreas);
        assert!(a < b && b < c);
        assert_eq!(table.id_of(ha), Some(a));
        assert_eq!(table.id_of(hb), Some(b));
        assert_eq!(table.id_of(hc), Some(c));
        assert!(table.free(b));
        let (d, _) = table.alloc(EeAStarCmTable::PathAreas);
        assert_eq!(d.index(), b.index());
        assert_ne!(d.gen(), b.gen());
        table.clear();
        assert!(table.is_empty());
    }

    #[test]
    fn area_table_tracks_herds_and_towns_without_affecting_cm_slot_order() {
        let mut world = crate::world::World::new();
        let (cm0, h_cm0) = world.areas_mut().alloc(EeAStarCmTable::PathAreas);
        let (_, h_herd) = world.areas_mut().alloc_herd(9);
        let (_, h_town) = world.towns_mut().alloc_town(PlayerHandle::fixture(0x1234));
        let (cm1, _) = world.areas_mut().alloc(EeAStarCmTable::PathAreas);

        assert_eq!(cm0.index() + 1, cm1.index());
        assert_eq!(world.areas().table_of(h_cm0), Some(EeAStarCmTable::PathAreas));
        assert!(world.areas().herd_fields(h_herd).is_some());
        assert!(world.towns().contains(h_town));
        world.areas_mut().herd_fields_mut(h_herd).unwrap().mID = 432;
        let fields = world.areas().herd_fields(h_herd).unwrap();
        assert_eq!(fields.mID, 432);
        assert!(world.areas().herd_fields(h_town.raw_u64()).is_none());
        assert!(world.towns().get(h_town).is_some());
        assert!(area_ref_in(world.areas(), world.towns(), h_herd).is_some());
        assert!(area_ref_in(world.areas(), world.towns(), h_town).is_some());

        let herd = world.areas_mut().remove_herd(h_herd).expect("herd removed");
        assert!(world.areas().herd_fields(h_herd).is_none());
        drop(herd);

        let town = world.towns_mut().remove_town(h_town).expect("town removed");
        assert!(!world.towns().contains(h_town));
        assert!(world.areas().herd_fields(h_herd).is_none());
        drop(town);
    }

    #[test]
    fn area_edits_isolate_equal_handles_across_worlds_and_handle_reentrant_deletion() {
        struct Owner(std::sync::Mutex<crate::World>);
        impl crate::world::game_hooks::GameWorld for Owner {
            fn read(&self, _: &'static std::panic::Location<'static>, f: &mut dyn FnMut(&crate::World)) {
                f(&self.0.try_lock().expect("no outstanding area borrow"));
            }
            fn write(&self, _: &'static std::panic::Location<'static>, f: &mut dyn FnMut(&mut crate::World)) {
                f(&mut self.0.try_lock().expect("no outstanding area borrow"));
            }
        }
        const TOWN: TownHandle = TownHandle::issued(0x7100);
        const COMPANION: TownHandle = TownHandle::issued(0x7101);
        const HERD: HerdHandle = HerdHandle::issued(0x8100);
        let make_owner = |town_id: i32, value: u32, birth_timer: u32| {
            let cell = Owner(std::sync::Mutex::new(crate::World::new()));
            let owner: &dyn crate::world::game_hooks::GameWorld = &cell;
            owner.update(|w| {
                let tid = w.towns_mut().insert_town_for_test(TOWN, None::<crate::ids::PlayerHandle>);
                let cid = w.towns_mut().insert_town_for_test(COMPANION, None::<crate::ids::PlayerHandle>);
                let hid = w.areas_mut().insert_herd_for_test(HERD, 9);
                assert_eq!((tid.index(), cid.index(), hid.index()), (0, 1, 0));
                let main = w.towns_mut().get_mut(TOWN).unwrap();
                main.town.mTownID = town_id;
                main.town.mValue = value;
                w.towns_mut().get_mut(COMPANION).unwrap().town.mValue = value + 5;
                w.areas_mut().herd_fields_mut(HERD).unwrap().mBirthTimer = birth_timer;
            });
            cell
        };
        let first_cell = make_owner(1, 10, 100);
        let second_cell = make_owner(2, 90, 900);
        let first: &dyn crate::world::game_hooks::GameWorld = &first_cell;
        let second: &dyn crate::world::game_hooks::GameWorld = &second_cell;

        // Nested re-entrant town updates merge only into `first`, leaving `second` untouched.
        first.update(|sim_world| {
            AreaEdit::<EeTownFields>::Update(Some(TOWN)).run_in(
                first,
                |_, outer, _, sim_world| {
                    outer.mTownID = 11;
                    AreaEdit::<EeTownFields>::Update(Some(TOWN)).run_in(
                        first,
                        |_, inner, _, _sim_world| {
                            inner.mValue = 42;
                        },
                        sim_world,
                    );
                },
                sim_world,
            )
        });
        assert_eq!(first.inspect(|w| w.towns().get(TOWN).map(|t| (t.town.mTownID, t.town.mValue))), Some((11, 42)));
        assert_eq!(second.inspect(|w| w.towns().get(TOWN).map(|t| (t.town.mTownID, t.town.mValue))), Some((2, 90)));

        // Retiring the companion town during `run_with_in` only retires `first`'s companion.
        first.update(|sim_world| {
            AreaEdit::<EeTownFields>::Update(Some(TOWN)).run_with_in(
                first,
                |w| w.towns().get(COMPANION).map(|t| t.town),
                |_, fields, _, companion, sim_world| {
                    AreaEdit::<EeTownFields>::Delete(Some(COMPANION)).run_in(
                        first,
                        |_, _, _, _sim_world| (),
                        sim_world,
                    );
                    fields.mValue = companion.unwrap().mValue;
                },
                sim_world,
            )
        });
        assert_eq!(first.inspect(|w| w.towns().get(TOWN).map(|t| t.town.mValue)), Some(15));
        assert!(first.inspect(|w| w.towns().get(COMPANION).is_none()));
        assert_eq!(second.inspect(|w| w.towns().get(COMPANION).map(|t| t.town.mValue)), Some(95));

        // Nested deletion + slot recycling on `first`'s herd rejects the outer merge and keeps `second` intact.
        let replacement = first.update(|sim_world| {
            AreaEdit::<EeHerdFields>::TimedUpdate(Some(HERD)).run_in(
                first,
                |_, outer, _, sim_world| {
                    outer.mBirthTimer = 777;
                    AreaEdit::<EeHerdFields>::Delete(Some(HERD)).run_in(first, |_, _, _, _sim_world| (), sim_world);
                    AreaEdit::<EeHerdFields>::Create(9).run_in(
                        first,
                        |new_h, inner, _, _sim_world| {
                            inner.mBirthTimer = 333;
                            new_h
                        },
                        sim_world,
                    )
                },
                sim_world,
            )
        });
        assert_eq!(first.inspect(|w| w.areas().herd_fields(replacement).map(|h| h.mBirthTimer)), Some(333));
        assert_eq!(second.inspect(|w| w.areas().herd_fields(HERD).map(|h| h.mBirthTimer)), Some(900));
    }

    #[test]
    fn explicit_area_inspectors_and_mutators_isolate_equal_handles_across_worlds() {
        use crate::astar::continent_grid::TilePoint;

        const CONT: AreaHandle = AreaHandle::issued(0x9100);
        const SEC: AreaHandle = AreaHandle::issued(0x9101);
        const TOWN: TownHandle = TownHandle::issued(0x9102);
        const HERD: HerdHandle = HerdHandle::issued(0x9103);

        let make_world = |cont_id: u16, cat: u8, sec_id: u16, serial_base: u32| {
            let mut world = crate::World::new();
            let mut cont = Box::<EeAStarContinentObj>::default();
            cont.base.area.serial = serial_base;
            cont.base.area.area_type = 1;
            cont.rec.id = cont_id;
            cont.rec.category = cat;
            world.areas_mut().insert_continent_for_test(CONT, cont);

            let mut sec = Box::<EeAStarSectorObj>::default();
            sec.rec.id = sec_id;
            world.areas_mut().insert_payload_for_test(SEC, AreaPayload::Sector(sec));

            world.towns_mut().insert_town_for_test(TOWN, None::<crate::ids::PlayerHandle>);
            world.areas_mut().insert_herd_for_test(HERD, 9);
            with_area_in(&mut world, TOWN, |a, _| a.serial = serial_base + 1).unwrap();
            with_area_in(&mut world, HERD, |a, _| a.serial = serial_base + 2).unwrap();
            world
        };

        let mut first = make_world(3, 1, 10, 100);
        let second = make_world(7, 2, 20, 200);

        // Mutate `first` through explicit `&mut World` helpers.
        with_area_in(&mut first, CONT, |a, tiles| {
            a.serial = 150;
            tiles.set.insert(TilePoint { x: 4, y: 5 });
        })
        .unwrap();
        with_area_in(&mut first, TOWN, |a, tiles| {
            a.serial = 151;
            tiles.set.insert(TilePoint { x: 1, y: 2 });
        })
        .unwrap();
        with_area_in(&mut first, HERD, |a, _| a.serial = 152).unwrap();
        with_continent_in(&mut first, CONT, |c| {
            c.id = 33;
            c.category = 4;
        })
        .unwrap();
        with_sector_in(&mut first, SEC, |s| s.id = 99).unwrap();

        // `first` observes all updates via `&World` inspectors without global hooks.
        assert_eq!(inspect_area_in(&first, CONT, |a, t| (a.serial, t.set.size())), Some((150, 1)));
        assert_eq!(inspect_area_in(&first, TOWN, |a, t| (a.serial, t.set.size())), Some((151, 1)));
        assert_eq!(inspect_area_in(&first, HERD, |a, t| (a.serial, t.set.size())), Some((152, 0)));
        assert_eq!(inspect_continent_in(&first, CONT, |c| (c.id, c.category)), Some((33, 4)));
        assert_eq!(inspect_sector_in(&first, SEC, |s| s.id), Some(99));

        // `second` holds identical handles and remains completely untouched.
        assert_eq!(inspect_area_in(&second, CONT, |a, t| (a.serial, t.set.size())), Some((200, 0)));
        assert_eq!(inspect_area_in(&second, TOWN, |a, t| (a.serial, t.set.size())), Some((201, 0)));
        assert_eq!(inspect_area_in(&second, HERD, |a, t| (a.serial, t.set.size())), Some((202, 0)));
        assert_eq!(inspect_continent_in(&second, CONT, |c| (c.id, c.category)), Some((7, 2)));
        assert_eq!(inspect_sector_in(&second, SEC, |s| s.id), Some(20));

        // Cross-kind and zero handles return None in both worlds.
        for w in [&first, &second] {
            assert!(inspect_area_in(w, None::<AreaRef>, |_, _| ()).is_none());
            assert!(inspect_area_in(w, SEC, |_, _| ()).is_none());
            assert!(inspect_continent_in(w, SEC, |_| ()).is_none());
            assert!(inspect_continent_in(w, TOWN.raw_u64(), |_| ()).is_none());
            assert!(inspect_continent_in(w, HERD.raw_u64(), |_| ()).is_none());
            assert!(inspect_sector_in(w, CONT, |_| ()).is_none());
            assert!(inspect_sector_in(w, TOWN.raw_u64(), |_| ()).is_none());
        }
        assert!(with_area_in(&mut first, None::<AreaRef>, |_, _| ()).is_none());
        assert!(with_area_in(&mut first, SEC, |_, _| ()).is_none());
    }
}
