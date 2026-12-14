//! The continent manager's saved regions put back (AI Thread cluster round 7; was EEAIContinentSave.cpp's
//! EERestoreContinentRegions and its TownOrHerd): the block read, the players' towns and herds given their saved
//! serials and filed again, the serial counter; a damaged block rebuilds the regions as an older save's load does.
#![cfg(not(test))]
#![allow(clippy::unnecessary_cast)] // c_long is i32 on Windows, i64 on LP64

use std::collections::BTreeMap;

use crate::astar::cm::EeAStarCmRecord;
use crate::astar::cm_io;
use crate::world::{PlayerView, WorldView};

fn world_map() -> u64 {
    crate::astar::world_view::read_world(|world| world.map().map_or(0, |map| map.as_handle()))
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

/// Towns and herds use save tags 7 and 8 respectively.
pub(crate) fn owner(h: u64) -> (i32, i32, i32) {
    owned(Some(h)).first().map_or((0, -1, -1), |a| (7 + a.kind as i32, a.id as i32, a.player as i32))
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
        crate::astar::cm_inline::clear_world(world_map());
        crate::astar::cm_inline::build_regions_world(world_map());
        let slots: Vec<_> = players(&crate::astar::world_view::token()).into_iter().map(|(p, _)| p).collect();
        for p in slots {
            // Reacquire the player after registering herds, before registering towns.
            for herds in [true, false] {
                let player = crate::astar::world_view::read_world(|world| {
                    WorldView::from_world(world).and_then(|w| w.player(p)).map_or(0, |p| p.handle())
                });
                crate::units::player_rest::register(
                    &mut crate::units::player_rest::game::Game,
                    player,
                    i64::from(herds),
                );
            }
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
