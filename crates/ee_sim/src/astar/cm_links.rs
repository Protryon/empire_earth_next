//! The sub sectors' links and neighbours over their records (EEAIContinentManager.cpp): `LinkSubSectors` for each
//! call a link walk lists (`ApplySubSectorLinks`: `sub_sector_links`' walk over the whole grid or a grown sector),
//! and `RemoveSubSectors` (a sector's sub sectors unlinked from their neighbours, out of the table and the id grid,
//! deleted through the host, their ids freed).
//!
//! RUST_PLAN 2.1: the C++'s orders (the walk's calls in order, the neighbours from the last, `std::find` from the
//! front, the multimap's inserts after the equal keys).

// `c_long`/`c_ulong` are 32 bits on Windows, 64 on LP64: their casts are needed on one or the other
#![allow(clippy::unnecessary_cast)]

use std::ffi::c_ulong;

use crate::astar::cm::{EeAStarCmFree, EeAStarCmRecord, EeAStarCmTable};
use crate::astar::cm_io;
use crate::astar::sector_rec::EeAStarSubSectorLink;
use crate::astar::sparse::PointList;
use crate::astar::sub_sector_links::EeSubSectorLink;

/// `IsNeighbor`.
unsafe fn is_neighbor(sub: u64, other: u64) -> bool {
    (*cm_io::sub(sub).lists).neighbors.contains(&other)
}

impl EeAStarCmRecord {
    /// `LinkSubSectors(sub, other id, add, (first, second))`.
    ///
    /// # Safety
    /// `sub` a live sub sector; the table's sub sectors live.
    pub unsafe fn link_sub_sectors(&self, sub: u64, other_id: u16, add: bool, first: u64, second: u64) {
        let other = self.table_at(EeAStarCmTable::PathSubSectors, other_id as usize);
        if other == 0 {
            return;
        }
        let sub_id = cm_io::sub(sub).id;
        if !add {
            if !(*cm_io::sub(sub).lists).links_of(other_id).is_empty() {
                (*cm_io::sub(sub).lists).remove_links(other_id);
                (*cm_io::sub(other).lists).remove_links(sub_id);
            }
        } else {
            if !is_neighbor(sub, other) {
                (*cm_io::sub(sub).lists).insert_link(EeAStarSubSectorLink { id: other_id, first, second });
            }
            if !is_neighbor(other, sub) {
                (*cm_io::sub(other).lists).insert_link(EeAStarSubSectorLink { id: sub_id, first, second });
            }
        }
        if !is_neighbor(sub, other) {
            (*cm_io::sub(sub).lists).neighbors.push(other);
        }
        if !is_neighbor(other, sub) {
            (*cm_io::sub(other).lists).neighbors.push(sub);
        }
    }

    /// `ApplySubSectorLinks`: the walk's calls in order (their ids name the table's live sub sectors).
    pub fn apply_links(&self, list: &[EeSubSectorLink]) {
        for l in list {
            let first = if l.first != 0 { self.table_at(EeAStarCmTable::PathSubSectors, l.first as usize) } else { 0 };
            let second =
                if l.second != 0 { self.table_at(EeAStarCmTable::PathSubSectors, l.second as usize) } else { 0 };
            let sub = self.table_at(EeAStarCmTable::PathSubSectors, l.sub as usize);
            // SAFETY: a listed sub sector is a live object
            unsafe { self.link_sub_sectors(sub, l.other, l.add, first, second) };
        }
    }

    /// `RemoveSubSectors(sector)`.
    ///
    /// # Safety
    /// `sector` a live sector; its sub sectors and their neighbours live.
    pub unsafe fn remove_sub_sectors(&mut self, sector: u64) {
        let subs = (*cm_io::sector(sector).lists).sub_sectors.clone();
        let mut ids: Vec<u16> = Vec::with_capacity(subs.len());
        let mut tiles = Vec::new();
        for entry in &subs {
            let s = entry.sub;
            let id = cm_io::sub(s).id;
            let neighbors = (*cm_io::sub(s).lists).neighbors.clone();
            for &n in neighbors.iter().rev() {
                (*cm_io::sub(n).lists).remove_neighbor(s, id);
            }
            if let Some(slot) = self.tables_mut().tables[EeAStarCmTable::PathSubSectors as usize].get_mut(id as usize) {
                *slot = 0;
            }
            cm_io::sub_tiles(s).set.points(PointList::All(1), &mut tiles);
            let width = self.width;
            if let Some(g) = self.sub_sector_ids.as_mut() {
                for p in tiles.iter().rev() {
                    let at = width.wrapping_mul(p.x as c_ulong).wrapping_add(p.y as c_ulong) as usize;
                    if let Some(v) = g.get_mut(at) {
                        *v = 0;
                    }
                }
            }
            ids.push(id);
        }
        // `DeleteSubSectors`: the objects, then the map
        for entry in &subs {
            crate::astar::objects::delete_object(EeAStarCmTable::PathSubSectors, entry.sub);
        }
        (*cm_io::sector(sector).lists).sub_sectors.clear();
        self.tables_mut().free[EeAStarCmFree::SubSectors as usize].extend_from_slice(&ids);
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_link_to_no_sub_sector_does_nothing() {
        let r = &mut EeAStarCmRecord::new();
        // SAFETY: the other id names no sub sector, so no record is read
        unsafe {
            r.link_sub_sectors(0, 5, true, 0, 0);
        }
    }
}
