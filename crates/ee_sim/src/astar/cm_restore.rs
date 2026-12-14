//! The continent manager's saved regions put back (AI Thread cluster round 7; was EEAIContinentSave.cpp's
//! EERestoreContinentRegions and its TownOrHerd): the block read, the players' towns and herds given their saved
//! serials and filed again, the serial counter; a damaged block rebuilds the regions as an older save's load does.
//! The towns' ids and what only C++ holds (the manager's Clear and BuildRegions, the players' RegisterHerds and
//! RegisterTowns, the debug output) are one host case each (EE_ASTAR_CM_* from 41).

#![cfg(not(test))]
#![allow(clippy::unnecessary_cast)] // c_long is i32 on Windows, i64 on LP64

use std::collections::BTreeMap;

use crate::astar::cm::EeAStarCmRecord;
use crate::astar::cm_io::{self, EeAStarCmIo};
use crate::world::{PlayerView, WorldView};

/// `gContinentManager.Clear(gWorld.mMap)`, `.BuildRegions(gWorld.mMap)`
pub const EE_ASTAR_CM_CLEAR_MAP: i32 = 42;
pub const EE_ASTAR_CM_BUILD_MAP: i32 = 43;
/// player `i[0]`'s `RegisterHerds()` (`i[1]` 0) or `RegisterTowns()` (1)
pub const EE_ASTAR_CM_REGISTER: i32 = 44;
fn host(op: i32, h: u64, i: [i64; 4]) -> i64 {
    let mut io = EeAStarCmIo { h: [h, 0], i };
    cm_io::call_host(op, &mut io)
}

fn debug(text: &str) {
    ee_base::error::debug_out_str(text);
}

/// Keep the legacy RTS player slots in save order, including during staged loads.
/// Resolve them before borrowing the simulation's area tables.
fn players(t: &crate::world::WorldRead) -> Vec<(usize, PlayerView<'_>)> {
    let Some(w) = WorldView::global(t) else { return Vec::new() };
    (0..w.num_players() as usize).filter_map(|p| Some((p, w.player(p)?))).collect()
}

#[derive(Clone, Copy)]
struct OwnedArea {
    player: i64,
    kind: usize,
    handle: u64,
    id: i64,
}

/// Collect in player order, towns before herds. Saving only needs the first
/// matching handle. Restoring needs every id before calls to AddObjectArea.
fn owned(find: Option<u64>) -> Vec<OwnedArea> {
    let t = crate::astar::world_view::token();
    let players = players(&t);
    crate::world::game_hooks::with_world(|world| {
        let mut out = Vec::new();
        for (p, v) in players {
            let player = p as i64;
            for i in 0..v.towns_len() {
                let handle = v.town_handle(i);
                if find.is_some_and(|h| h != handle) {
                    continue;
                }
                let id = world.towns().get(handle).map_or(-1, |obj| i64::from(obj.town.mTownID));
                out.push(OwnedArea { player, kind: 0, handle, id });
                if find.is_some() {
                    return out;
                }
            }
            for i in 0..v.herds_len() {
                let handle = v.herd_handle(i);
                if find.is_some_and(|h| h != handle) {
                    continue;
                }
                let id = world.areas().herd_fields(handle).map_or(0, |herd| i64::from(herd.mID));
                out.push(OwnedArea { player, kind: 1, handle, id });
                if find.is_some() {
                    return out;
                }
            }
        }
        out
    })
}

/// `EE_ASTAR_CM_OWNER`'s answer (was TownOrHerd): 7, the town's id and its player for a town; 8 for a herd; 0 else.
pub(crate) fn owner(h: u64, io: &mut EeAStarCmIo) {
    io.i = match owned(Some(h)).first() {
        Some(a) => [7 + a.kind as i64, a.id, a.player, io.i[3]],
        None => [0, -1, -1, io.i[3]],
    };
}

impl EeAStarCmRecord {
    /// `EERestoreContinentRegions`: the regions of the save being loaded put back (its block taken: `cm_file.rs`);
    /// false without one.
    pub fn restore_loaded(&mut self) -> bool {
        let bytes = crate::world::game_hooks::with_world_mut(|world| std::mem::take(&mut world.cm_loaded_regions));
        !bytes.is_empty() && restore_regions(self, &bytes)
    }
}

/// `EERestoreContinentRegions` after its block was taken: false when the block could not be read (the regions are
/// built again).
fn restore_regions(r: &mut EeAStarCmRecord, block: &[u8]) -> bool {
    let Some(info) = cm_io::read_regions(r, block) else {
        debug("EEAIContinentSave: the saved regions could not be read: the load builds its own\n");
        host(EE_ASTAR_CM_CLEAR_MAP, 0, [0; 4]);
        host(EE_ASTAR_CM_BUILD_MAP, 0, [0; 4]);
        let slots: Vec<_> = players(&crate::astar::world_view::token()).into_iter().map(|(p, _)| p).collect();
        for p in slots {
            host(EE_ASTAR_CM_REGISTER, 0, [p as i64, 0, 0, 0]);
            host(EE_ASTAR_CM_REGISTER, 0, [p as i64, 1, 0, 0]);
        }
        return false;
    };
    if info.unknown_owners != 0 {
        debug(&format!(
            "EEAIContinentSave: {} serials named areas of no known owner in the saved game\n",
            info.unknown_owners
        ));
    }
    if info.unfiled_sub_sectors != 0 {
        debug(&format!("EEAIContinentSave: {} saved sub sectors are in no sector\n", info.unfiled_sub_sectors));
    }
    // the herds and towns the load made again: their saved serials (by player and id), else the load's
    let mut saved: [BTreeMap<(i64, i64), u32>; 2] = [BTreeMap::new(), BTreeMap::new()];
    for (map, list) in saved.iter_mut().zip([&info.towns, &info.herds]) {
        for &[player, index, serial] in list {
            map.insert((player, index), serial as u32);
        }
    }
    let mut unmatched: u32 = 0;
    for area in owned(None) {
        if area.handle == 0 {
            continue;
        }
        match saved[area.kind].remove(&(area.player, area.id)) {
            Some(serial) => {
                crate::astar::objects::with_area(area.handle, |a, _| a.serial = serial);
            }
            None => unmatched += 1,
        }
        r.add_object_area(area.handle);
    }
    if unmatched != 0 || !saved[0].is_empty() || !saved[1].is_empty() {
        debug(&format!(
            "EEAIContinentSave: {} herds and towns of the load are not the saved ones ({} saved towns, {} saved herds left)\n",
            unmatched,
            saved[0].len(),
            saved[1].len()
        ));
    }
    let r = &mut *r;
    r.clearing = info.clearing;
    // an area of the load past the saved counter (a herd or town the saved game did not have) keeps the counter
    let last = r.tables().areas.last().map(|a| a.serial);
    match last {
        Some(s) if s > info.last_serial => {
            debug(&format!(
                "EEAIContinentSave: an area of the load has serial {} past the saved {}: the counter stays\n",
                s, info.last_serial
            ));
            r.last_serial = s;
        }
        _ => r.last_serial = info.last_serial,
    }
    true
}
