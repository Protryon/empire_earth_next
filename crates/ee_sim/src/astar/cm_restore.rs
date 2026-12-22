//! The continent manager's saved regions put back (AI Thread cluster round 7; was EEAIContinentSave.cpp's
//! EERestoreContinentRegions and its TownOrHerd): the block read, the players' towns and herds given their saved
//! serials and filed again, the serial counter; a damaged block rebuilds the regions as an older save's load does.
#![allow(clippy::unnecessary_cast)] // c_long is i32 on Windows, i64 on LP64

use std::collections::BTreeMap;

use crate::astar::cm::EeAStarCmRecord;
use crate::astar::cm_io;
use crate::ids::{AreaRef, HerdHandle, TownHandle};
use crate::world::{PlayerView, WorldView};

fn debug(text: &str) {
    ee_base::error::debug_out_str(text);
}

/// Keep the legacy RTS player slots in save order, including during staged loads.
fn players(world: &crate::World) -> Vec<(usize, PlayerView<'_>)> {
    let Some(w) = WorldView::from_world(world) else {
        // Native staging installs player records before a header exists.
        return world.players().map(|(id, p)| (id.index(), PlayerView::from_player(p))).collect();
    };
    (0..w.num_players() as usize).filter_map(|p| Some((p, w.player(p)?))).collect()
}

#[derive(Clone, Copy)]
struct OwnedArea {
    player: i64,
    kind: usize,
    area: Option<AreaRef>,
    id: i64,
}

/// Preserve player order and the order of each player's two lists.
fn owned(world: &crate::World) -> Vec<OwnedArea> {
    let mut out = Vec::new();
    for (p, v) in players(world) {
        let player = p as i64;
        for i in 0..v.towns_len() {
            let town = TownHandle::from_u64(v.town_handle(i));
            let id = world.towns().get(town).map_or(-1, |obj| i64::from(obj.town.mTownID));
            out.push(OwnedArea { player, kind: 0, area: town.map(AreaRef::Town), id });
        }
        for i in 0..v.herds_len() {
            let herd = HerdHandle::from_u64(v.herd_handle(i));
            let id = world.areas().herd_fields(herd).map_or(0, |herd| i64::from(herd.mID));
            out.push(OwnedArea { player, kind: 1, area: herd.map(AreaRef::Herd), id });
        }
    }
    out
}

/// On save, the first player mentioning an area owns its serial. A town
/// and a herd with the same index remain distinct by their owner tags.
pub(super) fn add_owners(world: &crate::World, owners: &mut BTreeMap<AreaRef, (i32, i32, i32)>) {
    for a in owned(world) {
        if let Some(area) = a.area {
            owners.entry(area).or_insert((7 + a.kind as i32, a.id as i32, a.player as i32));
        }
    }
}

/// Restore live player areas in list order after all saved tables are decoded.
fn register_areas(world: &mut crate::World, r: &mut EeAStarCmRecord, info: &cm_io::Loaded) -> (u32, usize, usize) {
    // the herds and towns the load made again: their saved serials (by player and id), else the load's
    let mut saved: [BTreeMap<(i64, i64), u32>; 2] = [BTreeMap::new(), BTreeMap::new()];
    for (map, list) in saved.iter_mut().zip([&info.towns, &info.herds]) {
        for &[player, index, serial] in list {
            map.insert((player, index), serial as u32);
        }
    }
    let mut unmatched: u32 = 0;
    let areas = owned(world);
    for OwnedArea { player, kind, area, id } in areas {
        let Some(area) = area else { continue };
        let serial = saved[kind].remove(&(player, id));
        if serial.is_none() {
            unmatched += 1;
        }
        if let Some(registered) = crate::astar::objects::restore_serial(world, area, serial) {
            r.tables_mut().add_area(registered, area);
        }
    }
    (unmatched, saved[0].len(), saved[1].len())
}

/// Leave the world borrow before writing diagnostics. The manager can also be
/// rebuilt during recovery, so no manager reference survives across those calls.
pub struct RestoredRegions {
    info: cm_io::Loaded,
    counts: (u32, usize, usize),
    registered: usize,
}

impl RestoredRegions {
    /// A native candidate cannot use live repair's fallback serials. Each
    /// saved row must identify a distinct, installed player area.
    pub fn all_player_areas_matched(&self) -> bool {
        self.counts == (0, 0, 0) && self.registered == self.info.towns.len() + self.info.herds.len()
    }
}

impl EeAStarCmRecord {
    pub(super) fn next_area_serial(&mut self) -> u32 {
        self.last_serial = self.last_serial.wrapping_add(1);
        self.last_serial
    }

    /// Decode the pending region block into the same world that staged it.
    pub fn restore_loaded_in(&mut self, world: &mut crate::World, block: &[u8]) -> Option<RestoredRegions> {
        let info = cm_io::read_regions(world, self, block)?;
        let before = self.tables().areas.len();
        let counts = register_areas(world, self, &info);
        Some(RestoredRegions { info, counts, registered: self.tables().areas.len() - before })
    }

    /// A damaged block rebuilds the regions first. The original player registration
    /// visits each published slot, its herds backwards, then its towns backwards.
    pub fn register_rebuilt_areas(&mut self, world: &mut crate::World) {
        use crate::units::player_lists::PlayerList;

        let Some(view) = WorldView::from_world(world) else { return };
        let mut areas: Vec<AreaRef> = Vec::new();
        for player in view.published_players() {
            let handles = |list| player.list(list).iter().rev().copied();
            areas.extend(handles(PlayerList::Herds).filter_map(HerdHandle::from_u64).map(AreaRef::Herd));
            areas.extend(handles(PlayerList::Towns).filter_map(TownHandle::from_u64).map(AreaRef::Town));
        }
        for area in areas {
            let serial = self.next_area_serial();
            crate::astar::objects::restore_serial(world, area, Some(serial)).expect("live town or herd");
            self.tables_mut().add_area(serial, area);
        }
    }

    pub fn finish_region_restore(&mut self, restored: RestoredRegions) {
        for message in self.apply_region_restore(restored) {
            debug(&message);
        }
    }

    pub(super) fn apply_region_restore(&mut self, restored: RestoredRegions) -> Vec<String> {
        let mut diagnostics = Vec::new();
        let RestoredRegions { info, counts: (unmatched, towns_left, herds_left), .. } = restored;
        let r = self;
        if info.unknown_owners != 0 {
            diagnostics.push(format!(
                "EEAIContinentSave: {} serials named areas of no known owner in the saved game\n",
                info.unknown_owners
            ));
        }
        if info.unfiled_sub_sectors != 0 {
            diagnostics
                .push(format!("EEAIContinentSave: {} saved sub sectors are in no sector\n", info.unfiled_sub_sectors));
        }
        if unmatched != 0 || towns_left != 0 || herds_left != 0 {
            diagnostics.push(format!(
            "EEAIContinentSave: {} herds and towns of the load are not the saved ones ({} saved towns, {} saved herds left)\n",
            unmatched,
            towns_left,
            herds_left
        ));
        }
        r.clearing = info.clearing;
        // an area of the load past the saved counter (a herd or town the saved game did not have) keeps the counter
        let last = r.tables().areas.last().map(|a| a.serial);
        match last {
            Some(s) if s > info.last_serial => {
                diagnostics.push(format!(
                    "EEAIContinentSave: an area of the load has serial {} past the saved {}: the counter stays\n",
                    s, info.last_serial
                ));
                r.last_serial = s;
            }
            _ => r.last_serial = info.last_serial,
        }
        diagnostics
    }
}
