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
use crate::ids::AreaId;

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
            let o = &mut *(self.ptr as *mut EeAStarSectorObj);
            if o.rec.lists.is_null() {
                return Vec::new();
            }
            std::mem::take(&mut (*o.rec.lists).sub_sectors).into_iter().map(|s| s.sub).collect()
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
                    let mut o = Box::from_raw(ptr as *mut EeAStarContinentObj);
                    o.rec.free();
                    free_area(&mut o.base);
                }
                T::PathAreas => {
                    let mut o = Box::from_raw(ptr as *mut EeAStarPathAreaObj);
                    o.rec.free();
                    free_area(&mut o.base);
                }
                T::Forests => free_area(&mut Box::from_raw(ptr as *mut EeAStarForestObj).base),
                T::Hills => free_area(&mut Box::from_raw(ptr as *mut EeAStarHillObj).base),
                T::ChokePoints => {
                    let mut o = Box::from_raw(ptr as *mut EeAStarChokeObj);
                    o.rec.free();
                    free_area(&mut o.base);
                }
                T::RectangleAreas => free_area(&mut Box::from_raw(ptr as *mut EeAStarRectObj).base),
                T::PathSectors => {
                    let mut o = Box::from_raw(ptr as *mut EeAStarSectorObj);
                    o.rec.free();
                }
                T::PathSubSectors => {
                    let mut o = Box::from_raw(ptr as *mut EeAStarSubSectorObj);
                    o.rec.free();
                    ee_base::sparse::ee_sparse_free(o.tiles);
                }
            }
        }
    }
}

/// Owned arena of continent-manager areas (`Arena<AreaId, Area>`), stored in [`World`](crate::world::World).
#[derive(Default, Debug)]
pub struct AreaTable {
    arena: Arena<AreaId, Area>,
    by_handle: BTreeMap<u64, AreaId>,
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

/// Frees object `h` of table `t`'s kind (0: nothing).
///
/// # Safety
/// `h` is 0 or a live handle from [`new_object`] of the same kind, not used after.
pub unsafe fn delete_object(_t: EeAStarCmTable, h: u64) {
    if h == 0 {
        return;
    }
    AREA_STORE.lock().unwrap_or_else(|e| e.into_inner()).free_by_handle(h);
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
                let b = unsafe { &*(h as *const EeAStarAreaObj) };
                assert_eq!(b.area.area_type, 0);
                assert!(!b.tiles.is_null());
            }
            if t == EeAStarCmTable::PathAreas {
                // SAFETY: a path area
                assert_eq!(unsafe { (*(h as *const EeAStarPathAreaObj)).rec.unit_id }, -1);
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
        unsafe { (*(*(s as *mut EeAStarSectorObj)).rec.lists).insert_sub(3, sub) };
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
}
