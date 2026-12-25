//! Native saved IDs and owner order, before the player records have been
//! bound to a class catalog. No destination units or handles are created.
use super::{read_ghosts, EeUnitsWorldGhost, OrderSection, Pending};
use crate::{
    astar::pm::{land, RequestRecord, SavedGraph, SavedSearch},
    cp::{
        file::SaveFile,
        lists::EeCpDangerZone,
        timers::{self, Timers},
    },
    ids::{PlayerId, SavedUnitId},
    save_versions,
    tech::area_effect_save::EeAreaEffectRunning,
    units::{
        group_obj::{self, SavedGroup, SavedPaths},
        save_prim::{NativeFields, SaveIo},
        shared_formations::SharedFormations,
        town_save::{self, PendingTowns},
    },
};
use ee_base::fs::ResultCode as _;
use std::collections::BTreeSet;

/// The three words before the first player in the native players chunk.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct NativeSeats {
    pub count: usize,
    pub maximum: usize,
    pub local: PlayerId,
}

impl NativeSeats {
    pub fn read(bytes: &mut &[u8]) -> Result<Self, &'static str> {
        let mut file = NativeFields(bytes);
        let count = file.number()? as usize;
        let maximum = file.number()? as usize;
        let local = PlayerId::from_index(file.number()? as usize).ok_or("invalid local player")?;
        if maximum > PlayerId::MAX_SLOTS || count > maximum || local.index() >= count {
            return Err("invalid native player slots");
        }
        *bytes = file.0;
        Ok(Self { count, maximum, local })
    }
}

impl SavedPaths for NativeFields<'_> {
    fn save_path(&mut self, _: &RequestRecord) {
        unreachable!("native fields are read-only")
    }
    fn load_path(&mut self) -> Result<RequestRecord, i32> {
        land::read_native(&mut self.0, RequestRecord::read)
    }
}

#[derive(Clone)]
pub(super) struct NativeWorldTail {
    pub(super) searches: Vec<SavedSearch>,
    pub(super) groups: Vec<Vec<SavedGroup>>,
    pub(super) graphs: Vec<SavedGraph>,
    pub(super) disabled_techs: Vec<Vec<i32>>,
    pub(super) rules: Vec<super::PlayerRules>,
    pub(super) formations: SharedFormations,
    pub(super) mods: crate::mods::SavedMods,
    pub(super) messages: crate::scenario::shared_messages::SavedMessages,
}

impl NativeWorldTail {
    fn read(input: &mut NativeFields<'_>, version: (u32, u32), seats: NativeSeats) -> Result<Self, &'static str> {
        let mut searches = Vec::new();
        for _ in 0..input.number()? {
            searches
                .push(land::read_native(&mut input.0, SavedSearch::read).map_err(|_| "invalid native tile search")?);
        }
        // Check before load_all doubles the slot count to visit both lists.
        if NativeFields(input.0).number()? as usize != seats.count {
            return Err("native active group player count mismatch");
        }
        let groups = group_obj::load_all(input).map_err(|_| "invalid native active groups")?;
        for group in groups.iter().flatten() {
            if group.formation.is_some_and(|formation| formation.kind.is_none())
                || !group.values.iter().all(|v| v.is_finite())
            {
                return Err("invalid native group state");
            }
        }
        let mut graphs = Vec::new();
        for _ in 0..input.number()? {
            graphs.push(land::read_native(&mut input.0, SavedGraph::read).map_err(|_| "invalid native graph search")?);
        }
        // EESaveTechAllowed records disabled IDs per player. The live loader
        // sorts each list before applying it by binary search on first tick.
        if input.number()? as usize != seats.count {
            return Err("native technology player count mismatch");
        }
        let mut disabled_techs = Vec::new();
        for _ in 0..seats.count {
            let mut ids = Vec::new();
            for _ in 0..input.number()? {
                ids.push(input.number()? as i32);
            }
            ids.sort_unstable();
            disabled_techs.push(ids);
        }
        let mut rules = Vec::new();
        if save_versions::EESaveHasPlayerRules(version.0, version.1) {
            let improved_stats = save_versions::EESaveHasImprovedStats(version.0, version.1);
            rules = super::PlayerRules::load(input, improved_stats).map_err(|_| "invalid native player rules")?;
            if rules.len() != seats.count {
                return Err("native player rules count mismatch");
            }
        }
        let mut formations = SharedFormations::default();
        if save_versions::EESaveHasSharedFormations(version.0, version.1) {
            formations = SharedFormations::load(input).map_err(|_| "invalid native formations")?;
            if !formations.is_valid(seats.count) {
                return Err("invalid native formations");
            }
        }
        let mut mods = crate::mods::SavedMods::default();
        if save_versions::EESaveHasModState(version.0, version.1) {
            let layers = save_versions::EESaveHasTextureLayers(version.0, version.1);
            mods = crate::mods::SavedMods::load(input, layers).map_err(|_| "invalid native mod state")?;
        }
        let messages = if save_versions::EESaveHasSharedMessages(version.0, version.1) {
            crate::scenario::shared_messages::SavedMessages::load(input).map_err(|_| "invalid native messages")?
        } else {
            Default::default()
        };
        Ok(Self { searches, groups, graphs, disabled_techs, rules, formations, mods, messages })
    }
}

/// Staged native world sections from AreaEffects through the shared formations.
/// The placement orders and effects refer to saved unit IDs. They can only
/// be applied after the matching player and unit bodies have been loaded.
pub struct NativeRoster {
    pub(super) tail: NativeWorldTail,
    pub areas: EeAreaEffectRunning,
    pub tiles: Pending,
    pub regions: Pending,
    pub timers: Timers,
    pub towns: PendingTowns,
    pub ghosts: Vec<EeUnitsWorldGhost>,
    pub continents: Vec<u8>,
    pub zones: Vec<Vec<EeCpDangerZone>>,
    pub players: Vec<Vec<SavedUnitId>>,
}

impl NativeRoster {
    /// Continue at the end of [super::NativeStart]. On success the next
    /// block is TileTypes. Leave the input untouched on every error.
    pub fn read(bytes: &mut &[u8], version: (u32, u32), seats: NativeSeats) -> Result<Self, &'static str> {
        if !((0, 283)..=save_versions::CURRENT).contains(&version) {
            return Err("unsupported native roster version");
        }
        let mut input = NativeFields(bytes);
        let areas = EeAreaEffectRunning::load_from(&mut input).map_err(|_| "invalid area effect lists")?;
        let tiles = OrderSection::Tiles.read(&mut input).map_err(|_| "invalid tile order")?;
        let regions = OrderSection::Regions.read(&mut input).map_err(|_| "invalid region order")?;
        let mut timers = timers::load_timers(&mut SaveFile::new(&mut input)).1.ok_or("invalid AI timers")?;
        let towns = town_save::load(&mut input, true).map_err(|_| "invalid saved towns")?;
        let scale = save_versions::EESaveHasGhostScale(version.0, version.1);
        let ghosts = read_ghosts(&mut input, true, true, scale).map_err(|_| "invalid ghost list")?;
        let length = input.number()? as usize;
        let (continents, tail) = input.0.split_at_checked(length).ok_or("truncated continent regions")?;
        if !continents.is_empty() && !continents.starts_with(b"CMRG") {
            return Err("invalid continent regions");
        }
        input.0 = tail;
        let mut zones = Vec::new();
        (timers.claim_steps, timers.claim_last) =
            timers::load_resource_state(&mut SaveFile::new(&mut input), &mut zones)
                .1
                .ok_or("invalid AI resource state")?;
        let Pending::PlayerUnitOrder(order) =
            OrderSection::Players.read(&mut input).map_err(|_| "invalid player order")?
        else {
            unreachable!()
        };
        if order.len() != seats.count {
            return Err("native player count mismatch");
        }
        let mut players = Vec::new();
        for (index, ids) in order.into_iter().enumerate() {
            let row: Vec<_> = ids.into_iter().map(SavedUnitId::new).collect();
            let mut seen = BTreeSet::new();
            if row.iter().any(|id| id.player().map(PlayerId::index) != Some(index) || !seen.insert(*id)) {
                return Err("invalid native unit ownership");
            }
            players.push(row);
        }
        let tail = NativeWorldTail::read(&mut input, version, seats)?;
        *bytes = input.0;
        Ok(Self { tail, areas, tiles, regions, timers, towns, ghosts, continents: continents.to_vec(), zones, players })
    }
}

impl crate::tech::calamity_record::CalamityIo for NativeFields<'_> {
    fn read_ulong(&mut self, out: &mut u32) -> i32 {
        SaveIo::read_ulong(self, out).code()
    }
    fn read_long(&mut self, out: &mut i32) -> i32 {
        SaveIo::read_long(self, out).code()
    }
    fn read_f32(&mut self, out: &mut f32) -> i32 {
        SaveIo::read_float(self, out).code()
    }
    fn read_bool(&mut self, out: &mut bool) -> i32 {
        SaveIo::read_bool(self, out).code()
    }
    fn write_ulong(&mut self, _: u32) -> i32 {
        1
    }
    fn write_long(&mut self, _: i32) -> i32 {
        1
    }
    fn write_f32(&mut self, _: f32) -> i32 {
        1
    }
    fn write_bool(&mut self, _: bool) -> i32 {
        1
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::ids::TechnologyId;

    fn words(bytes: &mut Vec<u8>, values: &[u32]) {
        bytes.extend(values.iter().flat_map(|v| v.to_le_bytes()));
    }

    fn seats() -> NativeSeats {
        let mut players = Vec::new();
        words(&mut players, &[2, 2, 1, 123]);
        let mut input = players.as_slice();
        let seats = NativeSeats::read(&mut input).unwrap();
        assert_eq!(input, &123u32.to_le_bytes());
        seats
    }

    fn sample(version: u32, last_id: u32) -> Vec<u8> {
        let mut data = vec![];
        // One area owner and no active refs, one tile and one region.
        words(&mut data, &[1, 9, 0, 0, 0, 1, 22, 1, 9, 1, 3, 1, 9]);
        // Ten experiment arrays, one value in the first.
        words(&mut data, &[1, 77]);
        words(&mut data, &[0; 9]);
        // Two players with one town, containing an embedded CMRG marker.
        words(&mut data, &[123, 2, 0, 1, 10, 0]);
        words(&mut data, &[0; 8]);
        data.extend([0, 1]);
        words(&mut data, &[1, 4]);
        data.extend(b"CMRG");
        // One dead complex unit, including its resource and type fields.
        words(&mut data, &[1, 12, 4, 0, 0, 1, 2]);
        data.push(1);
        words(&mut data, &[0; 18]);
        data.push(1);
        if version >= 285 {
            words(&mut data, &[2f32.to_bits()]);
        }
        words(&mut data, &[5]);
        data.extend(b"CMRG!");
        // Claims, one danger zone, two players with stable unit order.
        words(&mut data, &[1, 4, 1, 250, 2, 0, 1, 10, 11, 12, 2, 1, 9, 2, 0x1000004, last_id]);
        // No tile searches, one running group on seat 1 with a pending request.
        words(&mut data, &[0, 2, 0, 0, 1, 1, 0x1000004]);
        data.push(1);
        words(&mut data, &[8, 0, 0, 5000, 0, 0, 0]);
        words(&mut data, &[0; 17]);
        data.extend([0; 4]);
        words(&mut data, &[1, 11, 1, 0x1000004, 1]);
        data.extend([0; 17]);
        words(&mut data, &[0, 2, 3, 4, 5, 1, 91, 2]);
        data.push(0);
        words(&mut data, &[1]);
        data.extend([0; 17]);
        // Two path points, no pending groups, no graph searches.
        words(&mut data, &[2, 2, 3, 4, 5, 0, 0]);
        // First seat unrestricted, second seat with repeated, unsorted IDs.
        words(&mut data, &[2, 0, 4, 101, 11, 101, u32::MAX]);
        if version >= 298 {
            for (count, bonus, limit) in [(Some(2), 0, 6), (None, 12, 9)] {
                words(&mut data, count.as_slice());
                words(&mut data, &[bonus, limit]);
                data.push(u8::from(bonus != 0));
                // One technology of the second seat: available, not allowed.
                words(&mut data, if bonus == 0 { &[0] } else { &[1, 101, 2 | 0x1e << 2] });
                if version >= 300 {
                    if bonus == 0 {
                        words(&mut data, &[0]);
                    } else {
                        words(&mut data, &[1, 15, 0, 19.500002f32.to_bits()]);
                        words(&mut data, &[0; 10]);
                    }
                }
            }
        }
        if version >= 299 {
            // One wedge, which both groups of the second seat hold.
            words(&mut data, &[1, 4]);
            words(&mut data, &[0; 21]);
            data.push(1);
            words(&mut data, &[2, 0, 2, 0, 0]);
        }
        if version >= 301 {
            words(&mut data, &[0, 0]); // no mod properties or grants
        }
        if version >= 304 {
            words(&mut data, &[1, 1, 123, 880, 1, 2, 500, 0]); // one measured voice and one waiting line
        }
        data
    }

    #[test]
    fn native_roster_stages_saved_ids_in_order_through_tech_allowed() {
        for version in [283, 285, 297, 298, 299, 300, 303, 304] {
            let mut data = sample(version, 0x1000001);
            data.extend(b"tiles");
            let mut input = data.as_slice();
            let roster = NativeRoster::read(&mut input, (0, version), seats()).unwrap();
            assert_eq!(input, b"tiles");
            assert_eq!(roster.tail.messages.checkpoint().is_some(), version >= 304);
            assert!(roster.tail.searches.is_empty() && roster.tail.graphs.is_empty());
            assert_eq!(roster.tail.disabled_techs, [vec![], vec![-1, 11, 101, 101]]);
            let rules = |population_bonus, gatherer_limit, instant_build| super::super::PlayerRules {
                population_bonus,
                gatherer_limit,
                instant_build,
                improvements: if instant_build && version >= 300 {
                    vec![super::super::ImprovedStats {
                        class: crate::ids::ClassId::new(15),
                        values: [0, 19.500002f32.to_bits(), 0, 0, 0, 0],
                        armor: [0; 6],
                    }]
                } else {
                    Vec::new()
                },
                technologies: if instant_build {
                    vec![super::super::TechnologyState {
                        id: TechnologyId::new(101),
                        allowed: false,
                        available: true,
                        prerequisites: 0x1e,
                    }]
                } else {
                    Vec::new()
                },
            };
            let expected = if version >= 298 { vec![rules(0, 6, false), rules(12, 9, true)] } else { Vec::new() };
            assert_eq!(roster.tail.rules, expected);
            assert_eq!(roster.tail.formations.is_valid(2), version >= 299);
            let lists = &roster.tail.groups;
            assert_eq!(lists.iter().map(Vec::len).collect::<Vec<_>>(), [0, 0, 1, 0]);
            assert_eq!(lists[2][0].units, [(0x1000004, true)]);
            assert_eq!(lists[2][0].action, crate::unit_ids::EEUnitActionID::kActionIdle);
            let path = &lists[2][0].requests[0];
            assert_eq!((path.key, path.request.r.id), (11, 91));
            assert_eq!(path.request.path, [[2, 3], [4, 5]]);
            assert_eq!(roster.areas.units[0].id, 9);
            assert_eq!(roster.tiles, Pending::TileOrder(vec![(22, vec![9])]));
            assert_eq!(roster.regions, Pending::RegionOrder(vec![(3, vec![9])]));
            assert_eq!(roster.timers.boats[0], 77);
            assert_eq!(roster.towns.players[&crate::ids::PlayerId::new(1).unwrap()][0].area, b"CMRG");
            assert_eq!(roster.ghosts[0].model_scale, (version >= 285).then_some(2.));
            assert_eq!(roster.continents, b"CMRG!");
            assert_eq!(roster.timers.claim_last[0], 250);
            assert_eq!(roster.zones[1][0].time, 12);
            assert_eq!(roster.players[1], [SavedUnitId::new(0x1000004), SavedUnitId::new(0x1000001)]);
        }
    }

    #[test]
    fn bad_ownership_truncation_and_oversized_town_areas_leave_the_cursor_unchanged() {
        let data = sample(285, 0x1000001);
        let reject = |bytes: &[u8]| {
            let mut input = bytes;
            assert!(NativeRoster::read(&mut input, (0, 285), seats()).is_err());
            assert_eq!(input, bytes);
        };
        for len in 0..data.len() {
            reject(&data[..len]);
        }
        for id in [9u32, 0x1000004] {
            reject(&sample(285, id));
        }
        let mut short = Vec::new();
        words(&mut short, &[0, 1, 1, 4, 0]);
        words(&mut short, &[0; 8]);
        short.extend([0, 0]);
        words(&mut short, &[1, u32::MAX]);
        assert!(town_save::load(&mut NativeFields(&short), true).is_err());
    }
}
