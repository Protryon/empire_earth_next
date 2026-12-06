//! The continent manager's objects (areas, path sectors and sub sectors) owned by [`AreaTable`]
//! (`Arena<AreaId, Area>` inside [`World`](crate::world::World); Phase 3 WP-C).
//!
//! Each entry owns a heap-allocated record whose stable address serves as the transitional `u64`
//! handle for unmigrated callers (including `cp/herd.rs` and `cp/town.rs`, which share
//! [`EeAStarAreaObj`] as their base). Allocation order is tracked by [`AreaId`] slot index so
//! continent passes (`assign_kind_ids`, H2) are independent of heap addresses.

use std::collections::BTreeMap;
use std::mem::offset_of;
use std::sync::{LazyLock, Mutex};

use crate::arena::Arena;
use crate::astar::area::EeAStarAreaRecord;
use crate::astar::area_kinds::{
    EeAStarChokeRecord, EeAStarForestRecord, EeAStarHillRecord, EeAStarPathAreaRecord, EeAStarRectRecord,
};
use crate::astar::cm::EeAStarCmTable;
use crate::astar::cm_io::EeAStarCmLayout;
use crate::astar::continent::EeAStarContinentRecord;
use crate::astar::ffi::EeSparseArray;
use crate::astar::sector_rec::{EeAStarSectorRecord, EeAStarSubSectorRecord};
use crate::cp::herd::{EeCpHerdObj, EeHerdFields, HERD_FIELDS};
use crate::cp::town::{EeCpTownObj, EeTownFields, TOWN_FIELDS};
use crate::ids::AreaId;

/// Kind of area stored in [`AreaTable`]: the 8 continent-manager object tables plus CP herds and towns.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum AreaKind {
    Cm(EeAStarCmTable),
    Herd,
    Town,
}

/// `EEAIArea`: the record, then `mTiles`' handle (`U2DSparseArrayPointContainer`).
#[repr(C)]
pub struct EeAStarAreaObj {
    pub area: EeAStarAreaRecord,
    pub tiles: *mut EeSparseArray,
}

/// `EEAIContinent`.
#[repr(C)]
pub struct EeAStarContinentObj {
    pub base: EeAStarAreaObj,
    pub rec: EeAStarContinentRecord,
}

/// `EEAIPathArea`.
#[repr(C)]
pub struct EeAStarPathAreaObj {
    pub base: EeAStarAreaObj,
    pub rec: EeAStarPathAreaRecord,
}

/// `EEAIForest`.
#[repr(C)]
pub struct EeAStarForestObj {
    pub base: EeAStarAreaObj,
    pub rec: EeAStarForestRecord,
}

/// `EEAIHill`.
#[repr(C)]
pub struct EeAStarHillObj {
    pub base: EeAStarAreaObj,
    pub rec: EeAStarHillRecord,
}

/// `EEAIChokePoint`.
#[repr(C)]
pub struct EeAStarChokeObj {
    pub base: EeAStarAreaObj,
    pub rec: EeAStarChokeRecord,
}

/// `EEAIRectangleArea`.
#[repr(C)]
pub struct EeAStarRectObj {
    pub base: EeAStarAreaObj,
    pub rec: EeAStarRectRecord,
}

/// `EEAIPathSector`.
#[repr(C)]
pub struct EeAStarSectorObj {
    pub rec: EeAStarSectorRecord,
}

/// `EEAIPathSubSector`: the record, then `mTiles`' handle.
#[repr(C)]
pub struct EeAStarSubSectorObj {
    pub rec: EeAStarSubSectorRecord,
    pub tiles: *mut EeSparseArray,
}

/// Where each record is in its object (`cm_io.rs` reads the objects through it).
pub const LAYOUT: EeAStarCmLayout = EeAStarCmLayout {
    area_record: offset_of!(EeAStarAreaObj, area),
    area_tiles: offset_of!(EeAStarAreaObj, tiles),
    continent: offset_of!(EeAStarContinentObj, rec),
    path_area: offset_of!(EeAStarPathAreaObj, rec),
    forest: offset_of!(EeAStarForestObj, rec),
    hill: offset_of!(EeAStarHillObj, rec),
    choke: offset_of!(EeAStarChokeObj, rec),
    rect: offset_of!(EeAStarRectObj, rec),
    sector: offset_of!(EeAStarSectorObj, rec),
    sub_sector: offset_of!(EeAStarSubSectorObj, rec),
    sub_tiles: offset_of!(EeAStarSubSectorObj, tiles),
};

/// An `EEAIArea` as its constructor made it (also a herd/town base in `cp/`).
pub(crate) fn area_base() -> EeAStarAreaObj {
    EeAStarAreaObj { area: EeAStarAreaRecord::default(), tiles: ee_base::sparse::ee_sparse_new() }
}

fn boxed<T>(v: T) -> usize {
    Box::into_raw(Box::new(v)) as usize
}

/// An owned continent-manager area, sector, or sub-sector stored in [`AreaTable`].
#[derive(Debug)]
pub struct Area {
    kind: EeAStarCmTable,
    ptr: usize,
}

impl Area {
    /// Allocates a new area object of table `table`'s kind.
    pub fn new(table: EeAStarCmTable) -> Self {
        use EeAStarCmTable as T;
        let ptr = match table {
            T::Continents => boxed(EeAStarContinentObj { base: area_base(), rec: EeAStarContinentRecord::new() }),
            T::PathAreas => boxed(EeAStarPathAreaObj { base: area_base(), rec: EeAStarPathAreaRecord::new() }),
            T::Forests => boxed(EeAStarForestObj { base: area_base(), rec: EeAStarForestRecord::default() }),
            T::Hills => boxed(EeAStarHillObj { base: area_base(), rec: EeAStarHillRecord::default() }),
            T::ChokePoints => boxed(EeAStarChokeObj { base: area_base(), rec: EeAStarChokeRecord::new() }),
            T::RectangleAreas => boxed(EeAStarRectObj { base: area_base(), rec: EeAStarRectRecord::default() }),
            T::PathSectors => boxed(EeAStarSectorObj { rec: EeAStarSectorRecord::new() }),
            T::PathSubSectors => boxed(EeAStarSubSectorObj {
                rec: EeAStarSubSectorRecord::new(),
                tiles: ee_base::sparse::ee_sparse_new(),
            }),
        };
        Self { kind: table, ptr }
    }

    /// Table kind of this area.
    #[inline]
    pub fn kind(&self) -> EeAStarCmTable {
        self.kind
    }

    /// Stable heap address of this area's boxed payload (for transitional `u64` handle callers).
    #[inline]
    pub fn as_handle(&self) -> u64 {
        self.ptr as u64
    }

    /// If this is a `PathSectors` entry, drains and returns its owned sub-sector handles.
    fn take_sub_sector_handles(&mut self) -> Vec<u64> {
        if self.kind != EeAStarCmTable::PathSectors || self.ptr == 0 {
            return Vec::new();
        }
        // SAFETY: `self.ptr` is a live `EeAStarSectorObj` allocated by `Area::new(PathSectors)`.
        unsafe {
            let o = &mut *core::ptr::with_exposed_provenance_mut::<EeAStarSectorObj>(self.ptr);
            std::mem::take(&mut o.rec.lists.sub_sectors).into_iter().map(|s| s.sub).collect()
        }
    }
}

impl Drop for Area {
    fn drop(&mut self) {
        use EeAStarCmTable as T;
        let ptr = std::mem::replace(&mut self.ptr, 0);
        if ptr == 0 {
            return;
        }
        // SAFETY: `ptr` was allocated by `Area::new(self.kind)` and is dropped exactly once here.
        unsafe {
            match self.kind {
                T::Continents => {
                    let mut o = Box::from_raw(core::ptr::with_exposed_provenance_mut::<EeAStarContinentObj>(ptr));
                    o.rec.free();
                    free_area(&mut o.base);
                }
                T::PathAreas => {
                    let mut o = Box::from_raw(core::ptr::with_exposed_provenance_mut::<EeAStarPathAreaObj>(ptr));
                    o.rec.free();
                    free_area(&mut o.base);
                }
                T::Forests => {
                    free_area(&mut Box::from_raw(core::ptr::with_exposed_provenance_mut::<EeAStarForestObj>(ptr)).base)
                }
                T::Hills => {
                    free_area(&mut Box::from_raw(core::ptr::with_exposed_provenance_mut::<EeAStarHillObj>(ptr)).base)
                }
                T::ChokePoints => {
                    let mut o = Box::from_raw(core::ptr::with_exposed_provenance_mut::<EeAStarChokeObj>(ptr));
                    o.rec.free();
                    free_area(&mut o.base);
                }
                T::RectangleAreas => {
                    free_area(&mut Box::from_raw(core::ptr::with_exposed_provenance_mut::<EeAStarRectObj>(ptr)).base)
                }
                T::PathSectors => {
                    let mut o = Box::from_raw(core::ptr::with_exposed_provenance_mut::<EeAStarSectorObj>(ptr));
                    o.rec.free();
                }
                T::PathSubSectors => {
                    let mut o = Box::from_raw(core::ptr::with_exposed_provenance_mut::<EeAStarSubSectorObj>(ptr));
                    o.rec.free();
                    ee_base::sparse::ee_sparse_free(o.tiles);
                }
            }
        }
    }
}

/// Owned arena of continent-manager areas (`Arena<AreaId, Area>`), plus CP herds and towns,
/// stored in [`World`](crate::world::World).
///
/// Herds and towns use separate arenas so continent-manager `AreaId` slot ordering (H2) is
/// completely unaffected by herd/town allocation and deallocation.
#[derive(Default, Debug)]
pub struct AreaTable {
    arena: Arena<AreaId, Area>,
    by_handle: BTreeMap<u64, AreaId>,
    herds: Arena<AreaId, usize>,
    herd_by_handle: BTreeMap<u64, AreaId>,
    towns: Arena<AreaId, usize>,
    town_by_handle: BTreeMap<u64, AreaId>,
}

impl AreaTable {
    /// Creates an empty area table.
    pub fn new() -> Self {
        Self::default()
    }

    /// Allocates a new area of table `table`'s kind, returning its generational [`AreaId`] and handle.
    pub fn alloc(&mut self, table: EeAStarCmTable) -> (AreaId, u64) {
        let area = Area::new(table);
        let handle = area.as_handle();
        let id = self.arena.insert(area);
        self.by_handle.insert(handle, id);
        (id, handle)
    }

    /// Frees the area with key `id` (and any owned sub-sectors for `PathSectors`).
    pub fn free(&mut self, id: AreaId) -> bool {
        let Some(mut area) = self.arena.remove(id) else {
            return false;
        };
        self.by_handle.remove(&area.as_handle());
        let subs = area.take_sub_sector_handles();
        drop(area);
        for sub in subs {
            self.free_by_handle(sub);
        }
        true
    }

    /// Frees the area with transitional handle `handle` (0 is a no-op).
    pub fn free_by_handle(&mut self, handle: u64) -> bool {
        if handle == 0 {
            return false;
        }
        let Some(id) = self.by_handle.remove(&handle) else {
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

    /// Looks up the [`AreaId`] for transitional `handle`.
    #[inline]
    pub fn id_of(&self, handle: u64) -> Option<AreaId> {
        self.by_handle.get(&handle).copied()
    }

    /// Looks up the transitional `u64` handle for `id`.
    #[inline]
    pub fn handle_of(&self, id: AreaId) -> Option<u64> {
        self.arena.get(id).map(Area::as_handle)
    }

    /// Looks up an area by [`AreaId`].
    #[inline]
    pub fn get(&self, id: AreaId) -> Option<&Area> {
        self.arena.get(id)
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

    /// Allocates a new CP herd in this table, returning its [`AreaId`] and transitional handle.
    pub fn alloc_herd(&mut self, area_type: i32) -> (AreaId, u64) {
        let mut area = area_base();
        area.area.area_type = area_type;
        let herd = EeHerdFields { mLists: crate::cp::herd::new_lists(), ..EeHerdFields::default() };
        let ptr = boxed(EeCpHerdObj { area, herd });
        let handle = ptr as u64;
        let id = self.herds.insert(ptr);
        self.herd_by_handle.insert(handle, id);
        (id, handle)
    }

    /// Removes a CP herd from this table and returns its owned box for teardown.
    pub fn remove_herd(&mut self, handle: u64) -> Option<Box<EeCpHerdObj>> {
        let id = self.herd_by_handle.remove(&handle)?;
        let ptr = self.herds.remove(id)?;
        // SAFETY: `ptr` was allocated by `alloc_herd` via `Box::into_raw` and removed once here.
        Some(unsafe { Box::from_raw(std::ptr::with_exposed_provenance_mut(ptr)) })
    }

    /// Allocates a new CP town in this table, returning its [`AreaId`] and transitional handle.
    pub fn alloc_town(&mut self, player: u64) -> (AreaId, u64) {
        let town =
            EeTownFields { mPlayer: std::ptr::with_exposed_provenance_mut(player as usize), ..EeTownFields::default() };
        let ptr = boxed(EeCpTownObj { area: area_base(), town });
        let handle = ptr as u64;
        let id = self.towns.insert(ptr);
        self.town_by_handle.insert(handle, id);
        (id, handle)
    }

    /// Removes a CP town from this table and returns its owned box for teardown.
    pub fn remove_town(&mut self, handle: u64) -> Option<Box<EeCpTownObj>> {
        let id = self.town_by_handle.remove(&handle)?;
        let ptr = self.towns.remove(id)?;
        // SAFETY: `ptr` was allocated by `alloc_town` via `Box::into_raw` and removed once here.
        Some(unsafe { Box::from_raw(std::ptr::with_exposed_provenance_mut(ptr)) })
    }

    /// Resolves a transitional handle's [`AreaKind`] across CM areas, herds, and towns.
    pub fn area_kind_of(&self, handle: u64) -> Option<AreaKind> {
        if let Some(&id) = self.by_handle.get(&handle) {
            return self.arena.get(id).map(|a| AreaKind::Cm(a.kind()));
        }
        if self.herd_by_handle.contains_key(&handle) {
            return Some(AreaKind::Herd);
        }
        if self.town_by_handle.contains_key(&handle) {
            return Some(AreaKind::Town);
        }
        None
    }

    /// Returns the `EeHerdFields` pointer for a herd handle owned by this table.
    pub fn herd_fields_ptr(&self, handle: u64) -> Option<*mut EeHerdFields> {
        let id = *self.herd_by_handle.get(&handle)?;
        let ptr = *self.herds.get(id)?;
        let o = std::ptr::with_exposed_provenance_mut::<EeCpHerdObj>(ptr);
        // SAFETY: `o` is a live `EeCpHerdObj` owned by this table; only taking field address.
        Some(unsafe { std::ptr::addr_of_mut!((*o).herd) })
    }

    /// Returns the `EeTownFields` pointer for a town handle owned by this table.
    pub fn town_fields_ptr(&self, handle: u64) -> Option<*mut EeTownFields> {
        let id = *self.town_by_handle.get(&handle)?;
        let ptr = *self.towns.get(id)?;
        let o = std::ptr::with_exposed_provenance_mut::<EeCpTownObj>(ptr);
        // SAFETY: `o` is a live `EeCpTownObj` owned by this table; only taking field address.
        Some(unsafe { std::ptr::addr_of_mut!((*o).town) })
    }

    /// Returns the `mTiles` sparse-array pointer for any CM area, herd, or town in this table.
    pub fn area_tiles_ptr(&self, handle: u64) -> Option<*mut EeSparseArray> {
        if let Some(&id) = self.by_handle.get(&handle) {
            let area = self.arena.get(id)?;
            return match area.kind {
                EeAStarCmTable::PathSectors => None,
                EeAStarCmTable::PathSubSectors => {
                    let o = std::ptr::with_exposed_provenance::<EeAStarSubSectorObj>(area.ptr);
                    // SAFETY: live `EeAStarSubSectorObj` owned by this table.
                    Some(unsafe { (*o).tiles })
                }
                _ => {
                    let o = std::ptr::with_exposed_provenance::<EeAStarAreaObj>(area.ptr);
                    // SAFETY: all other CM area kinds start with `EeAStarAreaObj`.
                    Some(unsafe { (*o).tiles })
                }
            };
        }
        if let Some(&id) = self.herd_by_handle.get(&handle) {
            let ptr = *self.herds.get(id)?;
            let o = std::ptr::with_exposed_provenance::<EeCpHerdObj>(ptr);
            // SAFETY: live `EeCpHerdObj` owned by this table.
            return Some(unsafe { (*o).area.tiles });
        }
        if let Some(&id) = self.town_by_handle.get(&handle) {
            let ptr = *self.towns.get(id)?;
            let o = std::ptr::with_exposed_provenance::<EeCpTownObj>(ptr);
            // SAFETY: live `EeCpTownObj` owned by this table.
            return Some(unsafe { (*o).area.tiles });
        }
        None
    }
}

/// Process-wide transitional area store used by legacy `astar` callers that do not yet carry `&mut World`.
static AREA_STORE: LazyLock<Mutex<AreaTable>> = LazyLock::new(|| Mutex::new(AreaTable::new()));

/// Allocates a new area object of table `t`'s kind in the arena; returns its transitional handle.
pub fn new_object(t: EeAStarCmTable) -> u64 {
    AREA_STORE.lock().unwrap_or_else(|e| e.into_inner()).alloc(t).1
}

/// Resolves a transitional area handle to its [`AreaId`] (allocation/slot order).
pub fn area_id_of(handle: u64) -> Option<AreaId> {
    if handle == 0 {
        return None;
    }
    AREA_STORE.lock().unwrap_or_else(|e| e.into_inner()).id_of(handle)
}

/// Resolves an [`AreaId`] back to its transitional handle.
pub fn area_handle(id: AreaId) -> Option<u64> {
    AREA_STORE.lock().unwrap_or_else(|e| e.into_inner()).handle_of(id)
}

/// An `EEAIArea`'s destructor: its hull and its tile set.
///
/// # Safety
/// `b` is a live area from [`area_base`], not used after.
pub(crate) unsafe fn free_area(b: &mut EeAStarAreaObj) {
    b.area.free();
    ee_base::sparse::ee_sparse_free(b.tiles);
    b.tiles = std::ptr::null_mut();
}

/// Frees object `h` (0: nothing).
pub fn free_object(h: u64) {
    if h == 0 {
        return;
    }
    AREA_STORE.lock().unwrap_or_else(|e| e.into_inner()).free_by_handle(h);
}

/// Frees object `h` of table `t`'s kind (0: nothing).
///
/// # Safety
/// `h` is 0 or a live handle from [`new_object`] of the same kind, not used after.
pub unsafe fn delete_object(_t: EeAStarCmTable, h: u64) {
    free_object(h);
}

fn with_cm<T, R>(handle: u64, expected: EeAStarCmTable, f: impl FnOnce(&mut T) -> R) -> Option<R> {
    if handle == 0 {
        return None;
    }
    let mut store = AREA_STORE.lock().unwrap_or_else(|e| e.into_inner());
    let id = *store.by_handle.get(&handle)?;
    let area = store.arena.get_mut(id)?;
    if area.kind != expected {
        return None;
    }
    // SAFETY: `AREA_STORE` owns this live allocation of `expected`'s type for the lock duration.
    Some(f(unsafe { &mut *core::ptr::with_exposed_provenance_mut::<T>(area.ptr) }))
}

/// Runs `f` on the `EeAStarAreaRecord` and `EeSparseArray` of a live CM area, herd, or town handle.
pub(crate) fn with_area<R>(handle: u64, f: impl FnOnce(&mut EeAStarAreaRecord, &mut EeSparseArray) -> R) -> Option<R> {
    if handle == 0 {
        return None;
    }
    let store = AREA_STORE.lock().unwrap_or_else(|e| e.into_inner());
    let ptr = if let Some(&id) = store.by_handle.get(&handle) {
        let area = store.arena.get(id)?;
        if matches!(area.kind, EeAStarCmTable::PathSectors | EeAStarCmTable::PathSubSectors) {
            return None;
        }
        area.ptr
    } else if let Some(&id) = store.herd_by_handle.get(&handle) {
        *store.herds.get(id)?
    } else if let Some(&id) = store.town_by_handle.get(&handle) {
        *store.towns.get(id)?
    } else {
        return None;
    };
    // SAFETY: `AREA_STORE` owns this live `EeAStarAreaObj`-prefixed object and its `tiles` for the lock duration.
    let (rec, tiles) = unsafe {
        let obj = &mut *core::ptr::with_exposed_provenance_mut::<EeAStarAreaObj>(ptr);
        (&mut obj.area, &mut *obj.tiles)
    };
    Some(f(rec, tiles))
}

pub(crate) fn with_continent<R>(handle: u64, f: impl FnOnce(&mut EeAStarContinentRecord) -> R) -> Option<R> {
    with_cm::<EeAStarContinentObj, _>(handle, EeAStarCmTable::Continents, |o| f(&mut o.rec))
}

pub(crate) fn with_path_area<R>(handle: u64, f: impl FnOnce(&mut EeAStarPathAreaRecord) -> R) -> Option<R> {
    with_cm::<EeAStarPathAreaObj, _>(handle, EeAStarCmTable::PathAreas, |o| f(&mut o.rec))
}

pub(crate) fn with_forest<R>(handle: u64, f: impl FnOnce(&mut EeAStarForestRecord) -> R) -> Option<R> {
    with_cm::<EeAStarForestObj, _>(handle, EeAStarCmTable::Forests, |o| f(&mut o.rec))
}

pub(crate) fn with_hill<R>(handle: u64, f: impl FnOnce(&mut EeAStarHillRecord) -> R) -> Option<R> {
    with_cm::<EeAStarHillObj, _>(handle, EeAStarCmTable::Hills, |o| f(&mut o.rec))
}

pub(crate) fn with_choke<R>(handle: u64, f: impl FnOnce(&mut EeAStarChokeRecord) -> R) -> Option<R> {
    with_cm::<EeAStarChokeObj, _>(handle, EeAStarCmTable::ChokePoints, |o| f(&mut o.rec))
}

pub(crate) fn with_rect<R>(handle: u64, f: impl FnOnce(&mut EeAStarRectRecord) -> R) -> Option<R> {
    with_cm::<EeAStarRectObj, _>(handle, EeAStarCmTable::RectangleAreas, |o| f(&mut o.rec))
}

pub(crate) fn with_sector<R>(handle: u64, f: impl FnOnce(&mut EeAStarSectorRecord) -> R) -> Option<R> {
    with_cm::<EeAStarSectorObj, _>(handle, EeAStarCmTable::PathSectors, |o| f(&mut o.rec))
}

pub(crate) fn with_sub<R>(
    handle: u64,
    f: impl FnOnce(&mut EeAStarSubSectorRecord, &mut EeSparseArray) -> R,
) -> Option<R> {
    with_cm::<EeAStarSubSectorObj, _>(handle, EeAStarCmTable::PathSubSectors, |o| {
        // SAFETY: `o.tiles` is owned by this live `EeAStarSubSectorObj` for the lock duration.
        let tiles = unsafe { &mut *o.tiles };
        f(&mut o.rec, tiles)
    })
}

/// Allocates a new CP herd in `AREA_STORE`; returns its transitional handle.
pub fn new_herd(area_type: i32) -> u64 {
    AREA_STORE.lock().unwrap_or_else(|e| e.into_inner()).alloc_herd(area_type).1
}

/// Removes a CP herd from `AREA_STORE` and frees its area hull and tile set.
///
/// # Safety
/// `h` is 0 or a live handle from [`new_herd`] whose herd lists have already been freed, not used after.
pub unsafe fn delete_herd_storage(h: u64) {
    if h == 0 {
        return;
    }
    let removed = AREA_STORE.lock().unwrap_or_else(|e| e.into_inner()).remove_herd(h);
    if let Some(mut b) = removed {
        // SAFETY: `b` was removed from `AREA_STORE` and is dropped here.
        unsafe { free_area(&mut b.area) };
    }
}

/// Allocates a new CP town in `AREA_STORE`; returns its transitional handle.
pub fn new_town_storage(player: u64) -> u64 {
    AREA_STORE.lock().unwrap_or_else(|e| e.into_inner()).alloc_town(player).1
}

/// Removes a CP town from `AREA_STORE` and frees its area hull and tile set.
///
/// # Safety
/// `h` is 0 or a live handle from [`new_town_storage`] whose town state has already been reset, not used after.
pub unsafe fn delete_town_storage(h: u64) {
    if h == 0 {
        return;
    }
    let removed = AREA_STORE.lock().unwrap_or_else(|e| e.into_inner()).remove_town(h);
    if let Some(mut b) = removed {
        // SAFETY: `b` was removed from `AREA_STORE` and is dropped here.
        unsafe { free_area(&mut b.area) };
    }
}

/// Resolves a transitional area handle's [`AreaKind`] across CM areas, herds, and towns.
pub fn area_kind_of(handle: u64) -> Option<AreaKind> {
    if handle == 0 {
        return None;
    }
    AREA_STORE.lock().unwrap_or_else(|e| e.into_inner()).area_kind_of(handle)
}

/// Resolves a herd handle's `EeHerdFields` pointer via `AREA_STORE` (falling back to `HERD_FIELDS` for test fakes).
pub fn herd_fields_ptr(handle: u64) -> *mut EeHerdFields {
    if handle == 0 {
        return std::ptr::null_mut();
    }
    if let Some(ptr) = AREA_STORE.lock().unwrap_or_else(|e| e.into_inner()).herd_fields_ptr(handle) {
        return ptr;
    }
    std::ptr::with_exposed_provenance_mut(handle as usize + HERD_FIELDS)
}

/// Resolves a town handle's `EeTownFields` pointer via `AREA_STORE` (falling back to `TOWN_FIELDS` for test fakes).
pub fn town_fields_ptr(handle: u64) -> *mut EeTownFields {
    if handle == 0 {
        return std::ptr::null_mut();
    }
    if let Some(ptr) = AREA_STORE.lock().unwrap_or_else(|e| e.into_inner()).town_fields_ptr(handle) {
        return ptr;
    }
    std::ptr::with_exposed_provenance_mut(handle as usize + TOWN_FIELDS)
}

/// Resolves an area handle's `mTiles` sparse-array pointer via `AREA_STORE`.
///
/// # Safety
/// `handle` is a live CM area, herd, or town handle.
pub unsafe fn area_tiles_ptr(handle: u64) -> *mut EeSparseArray {
    if handle == 0 {
        return std::ptr::null_mut();
    }
    if let Some(ptr) = AREA_STORE.lock().unwrap_or_else(|e| e.into_inner()).area_tiles_ptr(handle) {
        return ptr;
    }
    // Fallback for test-constructed stack `EeAStarAreaObj`s not registered in `AREA_STORE`.
    let o = std::ptr::with_exposed_provenance::<EeAStarAreaObj>(handle as usize);
    // SAFETY: caller's contract for unregistered test objects.
    unsafe { (*o).tiles }
}

#[cfg(test)]
mod tests {
    use super::*;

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
        for t in ALL {
            let h = new_object(t);
            assert_ne!(h, 0);
            let id = area_id_of(h).expect("allocated handle has AreaId");
            assert_eq!(area_handle(id), Some(h));
            if !matches!(t, EeAStarCmTable::PathSectors | EeAStarCmTable::PathSubSectors) {
                // SAFETY: an area kind's handle starts with the area
                let b = unsafe { &*core::ptr::with_exposed_provenance::<EeAStarAreaObj>(h as usize) };
                assert_eq!(b.area.area_type, 0);
                assert!(!b.tiles.is_null());
            }
            if t == EeAStarCmTable::PathAreas {
                // SAFETY: a path area
                assert_eq!(
                    unsafe { (*core::ptr::with_exposed_provenance::<EeAStarPathAreaObj>(h as usize)).rec.unit_id },
                    -1
                );
            }
            // SAFETY: the handle just made
            unsafe { delete_object(t, h) };
            assert_eq!(area_id_of(h), None);
            assert_eq!(area_handle(id), None);
        }
    }

    #[test]
    fn a_sector_frees_its_sub_sectors() {
        let s = new_object(EeAStarCmTable::PathSectors);
        let sub = new_object(EeAStarCmTable::PathSubSectors);
        let sub_id = area_id_of(sub).unwrap();
        // SAFETY: the sector just made
        unsafe {
            (*core::ptr::with_exposed_provenance_mut::<EeAStarSectorObj>(s as usize)).rec.lists.insert_sub(3, sub)
        };
        // SAFETY: as above (the sub sector goes with it)
        unsafe { delete_object(EeAStarCmTable::PathSectors, s) };
        assert_eq!(area_handle(sub_id), None);
        assert_eq!(LAYOUT.area_record, 0);
        assert_eq!(LAYOUT.sector, 0);
        assert_eq!(LAYOUT.sub_sector, 0);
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
        let mut table = AreaTable::new();
        let (cm0, h_cm0) = table.alloc(EeAStarCmTable::PathAreas);
        let (_, h_herd) = table.alloc_herd(9);
        let (_, h_town) = table.alloc_town(0x1234);
        let (cm1, _) = table.alloc(EeAStarCmTable::PathAreas);

        assert_eq!(cm0.index() + 1, cm1.index());
        assert_eq!(table.area_kind_of(h_cm0), Some(AreaKind::Cm(EeAStarCmTable::PathAreas)));
        assert_eq!(table.area_kind_of(h_herd), Some(AreaKind::Herd));
        assert_eq!(table.area_kind_of(h_town), Some(AreaKind::Town));
        assert!(table.herd_fields_ptr(h_herd).is_some());
        assert!(table.town_fields_ptr(h_town).is_some());
        assert!(table.area_tiles_ptr(h_herd).is_some_and(|p| !p.is_null()));
        assert!(table.area_tiles_ptr(h_town).is_some_and(|p| !p.is_null()));

        let mut herd = table.remove_herd(h_herd).expect("herd removed");
        assert_eq!(table.area_kind_of(h_herd), None);
        // SAFETY: herd just removed from table.
        unsafe {
            crate::cp::herd::free_lists(herd.herd.mLists);
            free_area(&mut herd.area);
        }

        let mut town = table.remove_town(h_town).expect("town removed");
        assert_eq!(table.area_kind_of(h_town), None);
        // SAFETY: town just removed from table.
        unsafe { free_area(&mut town.area) };
    }
}
