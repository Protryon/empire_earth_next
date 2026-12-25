//! The towns' saved ids, order, counters and areas (the port's save parts 0.260 and 0.268; R5b.4, the thirty-first
//! round): `EESaveTowns`, `EELoadTowns` and the pending towns a load keeps until each player's `RepairPointers`
//! makes them (`EEMakeSavedTowns`: 0.268 on) or matches the rebuilt towns to them by hull (`EEApplySavedTowns`).
//!
//! File IO uses owned rows. Each player repairs its towns in one borrowed world phase.

use ee_base::fs;
use std::collections::BTreeMap;

use crate::ids::PlayerId;
use crate::units::save_prim::{FilePrims, SaveIo};

pub trait TownHost {
    fn occupied(&mut self, player: PlayerId) -> Vec<usize>;
    fn snapshot(&mut self, player: PlayerId, index: usize) -> SavedTown;
    fn stage(&mut self, player: PlayerId, saved: &SavedTown) -> bool;
    fn discard(&mut self);
    fn commit(&mut self, player: PlayerId);
    fn restore(&mut self, player: PlayerId, index: usize, saved: &SavedTown);
    fn reorder(&mut self, player: PlayerId, order: &[usize]);
    fn debug(&mut self, text: &str);
}

/// A saved town.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct SavedTown {
    pub id: i32,
    pub hull: Vec<(i32, i32)>,
    pub counters: [i32; 8],
    pub near_water: bool,
    pub near_map_edge: bool,
    /// 0.268 on: the area as it was (`EEWriteAreaBytes`) and its continent
    pub area: Vec<u8>,
    pub continent: i32,
}

/// The towns a load read, until the loaded game's own (`sSavedTowns`, `sSavedTownIDCounter`, `sSavedTownAreas`).
#[derive(Clone, Debug, Default, PartialEq)]
pub struct PendingTowns {
    /// by player id
    pub players: BTreeMap<PlayerId, Vec<SavedTown>>,
    pub counter: i32,
    /// the towns have their areas (0.268 on)
    pub areas: bool,
}

/// `EESaveTowns`: the id counter, the players, and per player its towns (in slot order, empty slots skipped): id,
/// hull, counters, flags, continent and area; stops at the first failed write and returns its result.
#[allow(clippy::cast_possible_truncation, clippy::cast_possible_wrap)]
fn write(host: &mut (impl SaveIo + FilePrims), counter: i32, players: Vec<Vec<SavedTown>>) -> fs::Result<()> {
    host.write_long(counter)?;
    host.write_ulong(players.len() as u32)?;
    for slots in players {
        host.write_ulong(slots.len() as u32)?;
        for town in slots {
            host.write_long(town.id)?;
            host.write_ulong(town.hull.len() as u32)?;
            for (x, y) in town.hull {
                host.write_long(x)?;
                host.write_long(y)?;
            }
            for value in town.counters {
                host.write_long(value)?;
            }
            host.write_bool(town.near_water)?;
            host.write_bool(town.near_map_edge)?;
            host.write_long(town.continent)?;
            host.write_ulong(town.area.len() as u32)?;
            if !town.area.is_empty() {
                host.write_bytes(&town.area)?;
            }
        }
    }
    Ok(())
}

/// Decode first, without a live arena borrow. Only a complete record can become pending.
/// Older saves omit the continents and areas.
pub fn load(host: &mut (impl SaveIo + FilePrims), areas: bool) -> fs::Result<PendingTowns> {
    let mut players: BTreeMap<PlayerId, Vec<SavedTown>> = BTreeMap::new();
    let (mut counter, mut seats) = (0, 0);
    host.read_long(&mut counter)?;
    host.read_ulong(&mut seats)?;
    for seat in 0..seats {
        let mut count = 0;
        host.read_ulong(&mut count)?;
        for _ in 0..count {
            let mut town = SavedTown::default();
            let mut points = 0;
            host.read_long(&mut town.id)?;
            host.read_ulong(&mut points)?;
            for _ in 0..points {
                let (mut x, mut y) = (0, 0);
                host.read_long(&mut x)?;
                host.read_long(&mut y)?;
                town.hull.push((x, y));
            }
            for value in &mut town.counters {
                host.read_long(value)?;
            }
            host.read_bool(&mut town.near_water)?;
            host.read_bool(&mut town.near_map_edge)?;
            if areas {
                let mut size = 0;
                host.read_long(&mut town.continent)?;
                host.read_ulong(&mut size)?;
                let size = size as usize;
                if size > 0 {
                    if host.remaining_bytes().is_some_and(|remaining| remaining < size) {
                        return Err(fs::Error::BeyondEnd);
                    }
                    town.area.resize(size, 0);
                    if host.read_bytes(&mut town.area)? != size {
                        return Err(fs::Error::BeyondEnd);
                    }
                }
            }
            // Consume every list, including any past the game's seats.
            if let Some(player) = PlayerId::from_index(seat as usize) {
                players.entry(player).or_default().push(town);
            }
        }
    }
    Ok(PendingTowns { players, counter, areas })
}

/// `EEMakeSavedTowns`: the player's towns made from the pending ones (each one's area, continent, counters and
/// flags, in the saved order); false (nothing made) when the save has no areas or an area cannot be read.
pub fn make(host: &mut impl TownHost, pending: Option<&PendingTowns>, player: PlayerId) -> bool {
    let Some(pending) = pending.filter(|p| p.counter >= 0 && p.areas) else {
        return false;
    };
    for saved in pending.players.get(&player).map_or(&[][..], Vec::as_slice) {
        if !host.stage(player, saved) {
            host.debug(&format!(
                "EEPlayer: player {}'s saved town {} could not be read: its towns are rebuilt\n",
                player.raw(),
                saved.id
            ));
            host.discard();
            return false;
        }
    }
    host.commit(player);
    true
}

/// Restore the counter only when applying the pending data. Staging,
/// constructing, and a failed load must all leave the active sequence alone.
fn restore_counter(counter: &mut i32, pending: Option<&PendingTowns>) {
    if let Some(saved) = pending.filter(|p| p.counter >= 0) {
        *counter = saved.counter;
    }
}

/// `EEApplySavedTowns`: each rebuilt town whose hull equals a saved one's (the first unmatched,
/// in slot order) takes its id, counters and flags; the towns are indexed by id again, and when every saved town
/// is matched and no other was rebuilt they take the saved order.
#[allow(clippy::cast_possible_truncation, clippy::cast_possible_wrap)]
fn apply(host: &mut impl TownHost, pending: Option<&PendingTowns>, player: PlayerId) {
    let Some(pending) = pending.filter(|p| p.counter >= 0) else {
        return;
    };
    let Some(saved) = pending.players.get(&player) else {
        return;
    };
    let mut order = vec![None; saved.len()];
    let mut matched = 0;
    let occupied = host.occupied(player);
    let loaded = occupied.len();
    for t in occupied {
        let hull = host.snapshot(player, t).hull;
        if let Some(s) = (0..saved.len()).find(|&s| order[s].is_none() && saved[s].hull == hull) {
            order[s] = Some(t);
            matched += 1;
        }
    }
    for (s, slot) in order.iter().enumerate() {
        if let Some(t) = *slot {
            host.restore(player, t, &saved[s]);
        }
    }
    if matched == saved.len() && loaded == saved.len() {
        let order: Vec<_> = order.into_iter().flatten().collect();
        host.reorder(player, &order);
    } else {
        host.debug(
            &format!(
                "EEPlayer: player {} rebuilt {loaded} towns, {matched} of the {} saved ones: their ids and order are partly the load's\n",
                player.raw(),
                saved.len()
            ),
        );
    }
}

/// Own the town counter, hulls and area bytes before the first file write.
pub struct TownArchive {
    counter: i32,
    players: Vec<Vec<SavedTown>>,
}

impl TownArchive {
    pub fn capture(world: &crate::World) -> Self {
        let (counter, players) = super::town_split::archive(world);
        Self { counter, players }
    }

    pub fn save_file(self, file: &mut fs::GameFile) -> fs::Result<()> {
        write(file, self.counter, self.players)
    }
}

impl PendingTowns {
    /// Keep the save available during player repair and clear it on this
    /// world's first tick. An interrupted load discards the queued cleanup.
    pub fn install(self, world: &mut crate::World) {
        world.pending_towns = Some(std::sync::Arc::new(self));
        world.fixups.queue(crate::world::game_hooks::WorldFixup::ClearTowns);
    }
}

struct RepairSource {
    player: PlayerId,
    towns: Option<std::sync::Arc<PendingTowns>>,
}

fn prepare(world: &mut crate::World, p: crate::ids::PlayerHandle, apply: bool) -> Option<RepairSource> {
    let player = world.player_by_handle(p)?.player_id();
    if apply {
        restore_counter(&mut world.area_ids.town, world.pending_towns.as_deref());
    }
    Some(RepairSource { player, towns: world.pending_towns.clone() })
}

/// `EEMakeSavedTowns` (`apply` false: the player's towns made from the save, else false) or `EEApplySavedTowns`
/// (`apply` true: the rebuilt towns take their saved ids and order) for player `p` (its id `player`).
pub(super) fn repair_in(world: &mut crate::World, p: crate::ids::PlayerHandle, apply: bool) -> (bool, Option<String>) {
    let Some(RepairSource { player, towns }) = prepare(world, p, apply) else { return (false, None) };
    let mut host = super::town_split::TownRepair::new(world, p);
    let result = if apply {
        self::apply(&mut host, towns.as_deref(), player);
        true
    } else {
        make(&mut host, towns.as_deref(), player)
    };
    (result, host.diagnostic)
}

#[cfg(test)]
#[path = "town_save_tests.rs"]
mod tests;
