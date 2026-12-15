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
fn players(world: &crate::World) -> Vec<(usize, PlayerView<'_>)> {
    let Some(w) = WorldView::from_world(world) else { return Vec::new() };
    (0..w.num_players() as usize).filter_map(|p| Some((p, w.player(p)?))).collect()
}

#[derive(Clone, Copy)]
struct OwnedArea {
    player: i64,
    kind: usize,
    handle: u64,
    id: i64,
}

/// Preserve player order and the order of each player's two lists.
fn owned(world: &crate::World) -> Vec<OwnedArea> {
    let mut out = Vec::new();
    for (p, v) in players(world) {
        let player = p as i64;
        for i in 0..v.towns_len() {
            let handle = v.town_handle(i);
            let id = world.towns().get(handle).map_or(-1, |obj| i64::from(obj.town.mTownID));
            out.push(OwnedArea { player, kind: 0, handle, id });
        }
        for i in 0..v.herds_len() {
            let handle = v.herd_handle(i);
            let id = world.areas().herd_fields(handle).map_or(0, |herd| i64::from(herd.mID));
            out.push(OwnedArea { player, kind: 1, handle, id });
        }
    }
    out
}

/// On save, the first player mentioning an area owns its serial. A town
/// and a herd with the same index remain distinct by their owner tags.
pub(super) fn add_owners(world: &crate::World, owners: &mut BTreeMap<u64, (i32, i32, i32)>) {
    for a in owned(world) {
        if a.handle != 0 {
            owners.entry(a.handle).or_insert((7 + a.kind as i32, a.id as i32, a.player as i32));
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
    for area in areas {
        if area.handle == 0 {
            continue;
        }
        let serial = saved[area.kind].remove(&(area.player, area.id));
        if serial.is_none() {
            unmatched += 1;
        }
        if let Some(registered) = crate::astar::objects::restore_serial(world, area.handle, serial) {
            r.tables_mut().add_area(registered, area.handle);
        }
    }
    (unmatched, saved[0].len(), saved[1].len())
}

impl EeAStarCmRecord {
    /// Decode a nonempty pending block. Release the simulation before any
    /// diagnostics, region rebuilds, or callbacks into individual players.
    pub fn restore_loaded(&mut self, block: &[u8]) -> bool {
        if block.is_empty() {
            return false;
        }
        let r = self;
        let decoded = crate::world::game_hooks::with_world_mut(|world| {
            let info = cm_io::read_regions(world, r, block)?;
            let counts = register_areas(world, r, &info);
            Some((info, counts))
        });
        let Some((info, (unmatched, towns_left, herds_left))) = decoded else {
            debug("EEAIContinentSave: the saved regions could not be read: the load builds its own\n");
            crate::astar::cm_inline::clear_world(world_map());
            crate::astar::cm_inline::build_regions_world(world_map());
            let slots: Vec<_> =
                crate::astar::world_view::read_world(|world| players(world).into_iter().map(|(p, _)| p).collect());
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
        if unmatched != 0 || towns_left != 0 || herds_left != 0 {
            debug(&format!(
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
}
