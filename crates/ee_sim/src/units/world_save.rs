//! The saved world's running state (`EEPWorldHelper`'s port parts, save versions 0.254 to 0.279; RUST_PLAN R5b.4, the
//! thirtieth round): what the original did not save and a loaded game needs to step on as the saved one would. The
//! sequence of `EEPWorldHelper::Load`/`Save` after the world's settings is here ([`load_live`], [`save_live`]): the
//! order of the world's unit chain and of the stepped units, the forests' renewals, the computer players' schedule,
//! the order of the units on each tile and in each map region, the dead units the living still hold (the ghosts),
//! the order of each player's unit list; the other systems' parts (the path manager, the area effects, the
//! experiment timers, the towns, the continent manager, the resource state, the searches, the active groups) are
//! host operations in their places.
//!
//! First-tick work runs in the receiving world, in file order alongside
//! the other systems' repairs. Ghosts are reconstructed on first use and
//! retained until the first tick.
//!
//! Kept: every count and order of the C++ (a part read until its first failed read, then no restore of it and no
//! later part); a chain restored only when it holds the same units x-sorted; the stepped lists made the saved ones
//! with the references `UpdateActiveUnits` keeps; a tile or region restored only when it holds the same units; a
//! player's units in the saved order with any unit the save did not list after the last of its id's bucket.

#![allow(clippy::unnecessary_cast)]

use crate::app::{active::StepList, active_ffi};
use crate::game_ids::ResourceType;
use crate::game_ids::TerrainType;
use crate::ids::TechnologyId;
use crate::ids::{ClassId, MapHandle, PlayerHandle, UnitClassHandle, UnitHandle, UnitId};
use crate::scenario::shared_messages::SavedMessages;
use crate::units::cu_records::FinalRelease;
use crate::units::dop_records::RecordUpdate;
use crate::units::save_prim::SaveIo;
use crate::units::shared_formations::SharedFormations;
use crate::world::unit::Before;
use std::fmt::Write as _;

#[path = "native_header.rs"]
mod native_header;
pub use native_header::NativeHeader;
#[path = "native_chunks.rs"]
mod native_chunks;
pub use native_chunks::NativeChunks;

#[path = "native_complex.rs"]
mod native_complex;
pub use native_complex::{NativeComplex, NativeOrder, NativeQueue};

#[path = "native_queues.rs"]
mod native_queues;

#[path = "native_graphics.rs"]
mod native_graphics;
pub use native_graphics::{NativeGraphics, NativeModel};

#[path = "native_player.rs"]
mod native_player;
pub use native_player::{NativeBuckets, NativeCatalog, NativePlayer, NativeUnitBase, NativeUpgrade, StagedPlayer};

#[path = "native_classes.rs"]
mod native_classes;

#[cfg(not(test))]
#[path = "native_setup.rs"]
mod native_setup;
#[cfg(not(test))]
pub use native_setup::{NativeSample, NativeSession, NativeSetup, NativeTerrain};

#[path = "native_technology.rs"]
mod native_technology;
pub use native_technology::{NativeResearch, NativeTechnologies};

#[path = "native_limits.rs"]
mod native_limits;

#[path = "native_events.rs"]
mod native_events;

#[path = "native_groups.rs"]
mod native_groups;

#[path = "native_patrols.rs"]
mod native_patrols;

#[path = "native_player_state.rs"]
mod native_player_state;
pub use native_player_state::{NativeGroup, NativePlayerState};

#[path = "native_computer.rs"]
mod native_computer;
pub use native_computer::{NativeComputer, NativePlayers};

#[path = "native_centers.rs"]
mod native_centers;

#[path = "native_contacts.rs"]
mod native_contacts;

#[path = "native_roster.rs"]
mod native_roster;
pub use native_roster::{NativeRoster, NativeSeats};

#[path = "native_ghosts.rs"]
mod native_ghosts;
pub(super) use native_ghosts::native_target;

const OK: i32 = 0;

/// Feature flags in the order checked by the save and restore passes.
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord)]
pub enum SaveFeature {
    RunningState,
    RegionOrder,
    ExperimentTimers,
    Towns,
    TownAreas,
    Ghosts,
    GhostResources,
    GoalGhosts,
    ContinentRegions,
    ResourceState,
    PlayerUnitOrder,
    PathSearches,
    ActiveGroups,
    GraphSearches,
    TechAllowed,
    TileTypes,
    GhostScale,
    PlayerRules,
    SharedFormations,
    ImprovedStats,
    TextureLayers,
    Mods,
    SharedMessages,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum WorldPart {
    PathRunning,
    AreaEffects,
    ExperimentTimers,
    Towns,
    ContinentRegions,
    ResourceState,
    PathSearches,
    ActiveGroups,
    GraphSearches,
    TechAllowed,
    TileTypes,
}

/// A save stream and the world records it can read. Handles in
/// ordered lists can include null entries. No list borrows a live arena.
pub trait WorldHost: SaveIo {
    fn has(&self, feature: SaveFeature) -> bool;
    fn load_part(&mut self, part: WorldPart, town_areas: bool, sim_world: &mut crate::World) -> i32;
    fn save_part(&mut self, part: WorldPart, sim_world: &mut crate::World);
    fn after_load(&mut self, pending: Pending, sim_world: &mut crate::World);
    fn order(&self, section: OrderSection, sim_world: &crate::World) -> SavedOrder;
    fn timers(&self, sim_world: &crate::World) -> SavedTimers;
    fn after_load_ai_schedule(&mut self, saved: SavedSchedule, sim_world: &mut crate::World);
    /// Complex ghosts precede simple ghosts. Return their count with the list.
    fn ghosts(&self, sim_world: &crate::World) -> (Vec<UnitHandle>, usize);
    fn ghost_fields(&self, unit: UnitHandle, complex: bool, sim_world: &crate::World) -> EeUnitsWorldGhost;
    /// Publish the complete block immediately, then schedule first-tick cleanup.
    fn install_ghosts(&mut self, records: Vec<EeUnitsWorldGhost>, sim_world: &mut crate::World);
}

/// A dead unit the living still hold, as saved (`EESavedGhost`).
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct EeUnitsWorldGhost {
    pub id: u32,
    /// `None` for a unit whose class is gone (`u32::MAX` in a save)
    pub unit_type: Option<ClassId>,
    pub player: u32,
    pub hit_points: i32,
    pub tile_x: i32,
    pub tile_y: i32,
    pub placement: [[f32; 4]; 4],
    /// 0.272: -1 before (the class's own)
    pub resource_type: u32,
    pub resource_amount: i32,
    pub is_built: bool,
    /// 0.275: false for a simple unit; true before
    pub is_complex: bool,
    /// 0.285 complex ghosts retain their scale separately from placement.
    /// Older saves leave the model at its initialized scale.
    pub model_scale: Option<f32>,
}

/// Next renewal time and the forest's tiles in sparse-array order.
pub type ForestRenewal = (u32, Vec<(i32, i32)>);

/// A part read from the file, put back at the first tick.
#[derive(Clone, Debug, PartialEq)]
pub enum Pending {
    /// the chain's ids and the three stepped lists' ids
    UnitOrder(Vec<u32>, [Vec<u32>; 3]),
    /// each forest's renewal and tiles
    Forests(Vec<ForestRenewal>),
    /// each tile's index and its units' ids
    TileOrder(Vec<(u32, Vec<u32>)>),
    /// each region's index and its units' ids
    RegionOrder(Vec<(u32, Vec<u32>)>),
    /// each player's unit ids in order
    PlayerUnitOrder(Vec<Vec<u32>>),
    /// each player's rules, after the load's own passes gave it those of its civilization
    PlayerRules(Vec<PlayerRules>),
    /// which groups hold one formation together, after the active groups are back
    SharedFormations(SharedFormations),
    /// what the mods kept in the game
    Mods(crate::mods::SavedMods),
    /// what the machines of several people agree on about the scenario's messages
    SharedMessages(SavedMessages),
}

/// The players a save lists. A headerless world can have gaps: its list goes through the last installed player.
fn player_slots(world: &crate::World) -> usize {
    crate::world::WorldView::from_world(world).map_or_else(
        || world.players().last().map_or(0, |(slot, _)| slot.index() + 1),
        |view| view.num_players() as usize,
    )
}

/// The player a save's list has at `slot`.
pub(crate) fn player_at(world: &crate::World, slot: usize) -> Option<crate::ids::PlayerId> {
    let id = match crate::world::WorldView::from_world(world) {
        Some(view) if slot < view.num_players() as usize => {
            view.player(slot).and_then(|p| world.player_id_of_addr(p.key()))
        }
        Some(_) => None,
        None => crate::ids::PlayerId::from_index(slot),
    };
    id.filter(|&id| world.player(id).is_some())
}

/// The rules of a player that a scenario trigger or a cheat can change, and what it may research.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct PlayerRules {
    pub population_bonus: i32,
    pub gatherer_limit: i32,
    pub instant_build: bool,
    pub technologies: Vec<TechnologyState>,
    improvements: Vec<ImprovedStats>,
}

/// Improvements can be bought before or after an epoch changes the class, and before or after
/// a civilization bonus. Replaying just the levels in a fixed order can change the last bit of
/// a float, enough for a hit to round to a different integer. Keep the direct floating-point
/// inputs to `change_level_records` on improved classes, keyed by class within this player.
/// Technology and civilization bonuses can also change movement without buying a level.
/// A one-bit speed difference changes collisions on the first tick after loading.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
struct ImprovedStats {
    class: crate::ids::ClassId,
    values: [u32; 6],
    armor: [u32; 6],
}

impl ImprovedStats {
    fn capture(world: &crate::World, upgrade: &crate::world::UnitClassUpgrade) -> Option<Self> {
        let class = upgrade.class_id()?;
        let f = &upgrade.fields;
        if !upgrade.levels.iter().any(|&level| level > 1)
            && f.max_velocity.to_bits() == world.class(class)?.fields.max_velocity.to_bits()
        {
            return None;
        }
        let values = [f.area_effect, f.attack, f.leadership, f.range, f.line_of_sight, f.max_velocity];
        Some(Self { class, values: values.map(f32::to_bits), armor: f.armor.map(f32::to_bits) })
    }

    fn load<F: SaveIo + ?Sized>(file: &mut F) -> Result<Self, i32> {
        let class = crate::ids::ClassId::new(u16::try_from(read_word(file)?).map_err(|_| -1)?);
        let mut stats = Self { class, values: [0; 6], armor: [0; 6] };
        for value in stats.values.iter_mut().chain(&mut stats.armor) {
            *value = read_word(file)?;
            if !f32::from_bits(*value).is_finite() {
                return Err(-1);
            }
        }
        Ok(stats)
    }

    fn restore(self, world: &mut crate::World, player: crate::ids::PlayerId) {
        let Some(&key) = world.player(player).and_then(|p| p.objects.upgrades.get(self.class.index())) else { return };
        let Some((upgrade, table)) = world.upgrade_and_class_table_mut(key) else { return };
        if upgrade.class_id() != Some(self.class) {
            return;
        }
        let (Some(base), projectile) = upgrade.linked_classes(table) else { return };
        let [area, attack, leadership, range, sight, speed] = self.values.map(f32::from_bits);
        let f = &mut upgrade.fields;
        f.area_effect = area;
        f.attack = attack;
        f.armor = self.armor.map(f32::from_bits);
        f.leadership = leadership;
        f.line_of_sight = sight;
        // The setters also update launch speed and the movement coefficients.
        if f.range.to_bits() != range.to_bits() {
            crate::units::improve::set_range(f, &base.fields, projectile.map(|p| &p.fields), range);
        }
        if f.max_velocity.to_bits() != speed.to_bits() {
            crate::units::stats::set_max_velocity(f, &base.fields, speed);
        }
    }
}

/// The state of a technology or an epoch that the load's replay of the research does not give back: an epoch that is
/// paid for stays locked, and the technologies of an epoch wait until it begins.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct TechnologyState {
    pub id: TechnologyId,
    pub allowed: bool,
    pub available: bool,
    pub prerequisites: u8,
}

impl TechnologyState {
    fn capture(world: &crate::World, tree: crate::ids::TechTreeId) -> Vec<Self> {
        let tech = world.tech();
        let state = |id: TechnologyId| {
            let fields = tech.fields(tech.tree_get(tree, id)?);
            Some(Self {
                id,
                allowed: fields.is_allowed,
                available: fields.is_available,
                prerequisites: fields.prerequisite_flags,
            })
        };
        tech.tree_ids(tree).filter_map(state).collect()
    }

    fn flags(self) -> u32 {
        u32::from(self.allowed) | u32::from(self.available) << 1 | u32::from(self.prerequisites) << 2
    }

    fn from_saved(id: i32, flags: u32) -> Self {
        Self {
            id: TechnologyId::new(id),
            allowed: flags & 1 != 0,
            available: flags & 2 != 0,
            prerequisites: (flags >> 2) as u8,
        }
    }

    fn restore(self, world: &mut crate::World, tree: crate::ids::TechTreeId) {
        let Some(node) = world.tech().tree_get(tree, self.id) else { return };
        let fields = world.tech_mut().fields_mut(node);
        fields.is_allowed = self.allowed;
        fields.is_available = self.available;
        fields.prerequisite_flags = self.prerequisites;
    }
}

impl PlayerRules {
    fn capture(world: &crate::World) -> Vec<Self> {
        (0..player_slots(world))
            .map(|slot| {
                player_at(world, slot).and_then(|id| world.player(id)).map_or_else(Self::default, |p| Self {
                    population_bonus: p.fields.share_bonus,
                    gatherer_limit: p.fields.mining_limit,
                    instant_build: p.fields.instant_build,
                    technologies: p
                        .objects
                        .technologies
                        .map_or_else(Vec::new, |tree| TechnologyState::capture(world, tree)),
                    improvements: p
                        .objects
                        .upgrades
                        .iter()
                        .filter_map(|&key| ImprovedStats::capture(world, world.upgrade(key)?))
                        .collect(),
                })
            })
            .collect()
    }

    fn save<F: SaveIo + ?Sized>(rows: &[Self], file: &mut F, improved_stats: bool) -> i32 {
        let mut result = file.write_ulong(rows.len() as u32);
        for row in rows {
            if result == OK {
                result = file.write_long(row.population_bonus);
            }
            if result == OK {
                result = file.write_long(row.gatherer_limit);
            }
            if result == OK {
                result = file.write_bool(row.instant_build);
            }
            if result == OK {
                result = file.write_ulong(row.technologies.len() as u32);
            }
            for technology in &row.technologies {
                if result == OK {
                    result = file.write_long(technology.id.raw());
                }
                if result == OK {
                    result = file.write_ulong(technology.flags());
                }
            }
            if improved_stats && result == OK {
                result = file.write_ulong(row.improvements.len() as u32);
                for stats in &row.improvements {
                    let class = std::iter::once(u32::from(stats.class.raw()));
                    for word in class.chain(stats.values).chain(stats.armor) {
                        if result != OK {
                            return result;
                        }
                        result = file.write_ulong(word);
                    }
                }
            }
        }
        result
    }

    pub(super) fn load<F: SaveIo + ?Sized>(file: &mut F, improved_stats: bool) -> Result<Vec<Self>, i32> {
        let mut rows = Vec::new();
        for _ in 0..read_word(file)? {
            let mut row = Self::default();
            for status in [
                file.read_long(&mut row.population_bonus),
                file.read_long(&mut row.gatherer_limit),
                file.read_bool(&mut row.instant_build),
            ] {
                if status != OK {
                    return Err(status);
                }
            }
            for _ in 0..read_word(file)? {
                let id = read_word(file)? as i32;
                row.technologies.push(TechnologyState::from_saved(id, read_word(file)?));
            }
            if improved_stats {
                let count = read_word(file)?;
                if count > u32::from(u16::MAX) + 1 {
                    return Err(-1);
                }
                for _ in 0..count {
                    row.improvements.push(ImprovedStats::load(file)?);
                }
            }
            rows.push(row);
        }
        Ok(rows)
    }

    fn restore(rows: &[Self], world: &mut crate::World) {
        for (slot, row) in rows.iter().enumerate() {
            let Some(id) = player_at(world, slot) else { continue };
            let Some(player) = world.player_mut(id) else { continue };
            let fields = &mut player.fields;
            fields.share_bonus = row.population_bonus;
            fields.mining_limit = row.gatherer_limit;
            fields.instant_build = row.instant_build;
            if let Some(tree) = player.objects.technologies {
                for technology in &row.technologies {
                    technology.restore(world, tree);
                }
            }
            for stats in &row.improvements {
                stats.restore(world, id);
            }
        }
    }
}

/// The loaded ghosts' records and the units made from them, until the first tick.
#[derive(Debug, Default)]
pub(crate) struct Ghosts {
    records: Vec<EeUnitsWorldGhost>,
    made: Vec<UnitHandle>,
}

/// Store successfully decoded records in the destination world. Do not
/// touch the units retained until the end of the restore pass.
pub fn install_ghost_records(world: &mut crate::World, records: Vec<EeUnitsWorldGhost>) {
    world.world_save_ghosts.records = records;
}

// ---- order sections

/// These untagged sections occur at separate positions in EEPWorldHelper.
/// The enclosing versioned stream determines which section comes next.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum OrderSection {
    Units,
    Tiles,
    Regions,
    Players,
}

/// A single section ready for I/O. The simulation releases the world
/// before the file is touched. No source handles survive the snapshot.
#[derive(Debug, PartialEq, Eq)]
pub enum SavedOrder {
    Units { chain: Vec<u32>, steps: [Vec<u32>; 3] },
    Tiles(Vec<(u32, Vec<u32>)>),
    Regions(Vec<u32>),
    Players(Vec<Vec<u32>>),
}

fn read_word<F: SaveIo + ?Sized>(file: &mut F) -> Result<u32, i32> {
    let mut value = 0;
    match file.read_ulong(&mut value) {
        OK => Ok(value),
        error => Err(error),
    }
}

fn read_ids<F: SaveIo + ?Sized>(file: &mut F) -> Result<Vec<u32>, i32> {
    let mut result = Vec::new();
    for _ in 0..read_word(file)? {
        result.push(read_word(file)?);
    }
    Ok(result)
}

/// Granary IDs in the order in which the local server admitted them.
/// A selection-based order cannot be reconstructed from an ID.
pub fn read_replants(file: &mut impl SaveIo, version: (u32, u32)) -> Result<Vec<u32>, i32> {
    if !crate::save_versions::EESaveHasPendingReplants(version.0, version.1) {
        return Ok(Vec::new());
    }
    let ids = read_ids(file)?;
    if ids.contains(&u32::MAX) {
        return Err(ee_base::fs::Error::Failed.code());
    }
    Ok(ids)
}

pub fn write_replants(file: &mut impl SaveIo, ids: &[u32]) -> i32 {
    if ids.contains(&u32::MAX) {
        return ee_base::fs::Error::Failed.code();
    }
    write_ids(file, ids)
}

impl OrderSection {
    pub fn capture(self, world: &crate::World) -> SavedOrder {
        match self {
            Self::Units => SavedOrder::Units {
                chain: chain_ids(world),
                steps: StepList::SAVE_ORDER.map(|list| {
                    stepped_handles(world, list)
                        .into_iter()
                        .map(|handle| world.units().get_by_handle(handle).expect("saved unit").rts.unit_id)
                        .collect()
                }),
            },
            Self::Tiles => SavedOrder::Tiles(TileLists::save(world, restore_map(world))),
            Self::Regions => {
                let regions = world.map_by_handle(restore_map(world)).and_then(|map| map.unit_regions_ref());
                SavedOrder::Regions(crate::combat::regions::regions_order_in(world, regions))
            }
            Self::Players => {
                // A vacant index gets an empty list.
                SavedOrder::Players(
                    (0..player_slots(world)).map(|index| super::player_roster::unit_ids(world, index as u32)).collect(),
                )
            }
        }
    }

    /// Return an owned repair only after reading the complete section.
    /// Never size allocations directly from an untrusted file count.
    pub fn read<F: SaveIo + ?Sized>(self, file: &mut F) -> Result<Pending, i32> {
        Ok(match self {
            Self::Units => {
                let chain = read_ids(file)?;
                let mut steps: [Vec<u32>; 3] = Default::default();
                for list in &mut steps {
                    *list = read_ids(file)?;
                }
                Pending::UnitOrder(chain, steps)
            }
            Self::Tiles | Self::Regions => {
                let mut entries = Vec::new();
                for _ in 0..read_word(file)? {
                    entries.push((read_word(file)?, read_ids(file)?));
                }
                if self == Self::Tiles {
                    Pending::TileOrder(entries)
                } else {
                    Pending::RegionOrder(entries)
                }
            }
            Self::Players => {
                let mut players = Vec::new();
                for _ in 0..read_word(file)? {
                    players.push(read_ids(file)?);
                }
                Pending::PlayerUnitOrder(players)
            }
        })
    }

    fn load<H: WorldHost + ?Sized>(self, h: &mut H, sim_world: &mut crate::World) -> i32 {
        match self.read(h) {
            Ok(block) => {
                h.after_load(block, sim_world);
                OK
            }
            Err(error) => error,
        }
    }
}

impl SavedOrder {
    /// Unit and player lists stop at the first failure. Tiles and regions
    /// historically attempt every write, even after a short write.
    pub fn write<F: SaveIo + ?Sized>(self, file: &mut F) -> i32 {
        let mut result = OK;
        match self {
            Self::Units { chain, steps } => {
                result = write_ids(file, &chain);
                for ids in steps {
                    if result != OK {
                        break;
                    }
                    result = write_ids(file, &ids);
                }
            }
            Self::Players(players) => {
                result = file.write_ulong(players.len() as u32);
                for ids in players {
                    if result != OK {
                        break;
                    }
                    result = write_ids(file, &ids);
                }
            }
            Self::Tiles(tiles) => {
                let mut write = |word| {
                    let code = file.write_ulong(word);
                    if result == OK {
                        result = code;
                    }
                };
                write(tiles.len() as u32);
                for (index, ids) in tiles {
                    write(index);
                    write(ids.len() as u32);
                    for id in ids {
                        write(id);
                    }
                }
            }
            Self::Regions(words) => {
                for word in words {
                    let code = file.write_ulong(word);
                    if result == OK {
                        result = code;
                    }
                }
            }
        }
        result
    }
}

// ---- the load

/// `LoadForests`: each forest's renewal and its tiles.
fn load_forests<H: WorldHost + ?Sized>(h: &mut H, sim_world: &mut crate::World) -> i32 {
    match read_forests(h) {
        Ok(forests) => {
            h.after_load(Pending::Forests(forests), sim_world);
            OK
        }
        Err(error) => error,
    }
}

fn read_forests<H: SaveIo + ?Sized>(h: &mut H) -> Result<Vec<ForestRenewal>, i32> {
    let mut forests = Vec::new();
    let mut count: u32 = 0;
    let mut result = h.read_ulong(&mut count);
    let mut i: u32 = 0;
    while i < count && result == OK {
        let mut renewal: u32 = 0;
        let mut tiles: u32 = 0;
        result = h.read_ulong(&mut renewal);
        if result == OK {
            result = h.read_ulong(&mut tiles);
        }
        let mut list = Vec::new();
        let mut t: u32 = 0;
        while t < tiles && result == OK {
            let (mut x, mut y): (i32, i32) = (0, 0);
            result = h.read_long(&mut x);
            if result == OK {
                result = h.read_long(&mut y);
            }
            list.push((x, y));
            t += 1;
        }
        forests.push((renewal, list));
        i += 1;
    }
    if result == OK {
        Ok(forests)
    } else {
        Err(result)
    }
}

/// The save records a roster index and deadline. The loaded game supplies
/// its own player count and interval when it rebuilds the roster.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct SavedSchedule {
    pub next_player: u32,
    pub next_time: u32,
}

impl SavedSchedule {
    pub(crate) fn restore(&mut self, saved: Self, players: usize) -> Result<(), &'static str> {
        if saved.next_player as usize >= players {
            return Err(
                "EEPWorldHelper: the loaded computer players are not the saved ones: their schedule is the load's\n",
            );
        }
        *self = saved;
        Ok(())
    }
}

/// The current native world chunk through PathRunning. The rest begins
/// with area effects. Unit order, forest timers and AI deadlines stay
/// staged until the caller has restored their matching roster and map.
pub struct NativeStart {
    pub area_ids: super::player_areas::AreaIds,
    pub teams: Vec<Vec<u32>>,
    pub speed: f32,
    pub time_of_day: f32,
    pub population_limit: u32,
    pub wonders_to_win: u32,
    pub victory_enabled: bool,
    /// The recorded input tape already contains these orders in its next
    /// batch. Only a live local server needs to requeue them on load.
    pub pending_replants: Vec<u32>,
    pub units: Pending,
    pub forests: Vec<ForestRenewal>,
    pub schedule: SavedSchedule,
    pub paths: crate::astar::pm::RunningState,
}

impl NativeStart {
    /// Read a current game save (0.283+), consuming nothing on failure.
    pub fn read(bytes: &mut &[u8], version: (u32, u32)) -> Result<Self, &'static str> {
        let mut file = super::save_prim::NativeFields(bytes);
        let word = |file: &mut super::save_prim::NativeFields<'_>| {
            file.take().map(u32::from_le_bytes).ok_or("truncated native world")
        };
        let mut teams = Vec::new();
        for _ in 0..word(&mut file)? {
            let mut players = Vec::new();
            for _ in 0..word(&mut file)? {
                players.push(word(&mut file)?);
            }
            teams.push(players);
        }
        // Wonders, daylight, spare byte, zoom, population cap, speed,
        // victory and rule flags, town/herd counters and Carbon flag.
        let settings = file.take::<32>().ok_or("missing world settings")?;
        let wonders_to_win = u32::from_le_bytes(settings[..4].try_into().unwrap());
        let time_of_day = f32::from_le_bytes(settings[4..8].try_into().unwrap());
        let population_limit = u32::from_le_bytes(settings[13..17].try_into().unwrap());
        let speed = f32::from_le_bytes(settings[17..21].try_into().unwrap());
        let area_ids = super::player_areas::AreaIds {
            town: i32::from_le_bytes(settings[25..29].try_into().unwrap()),
            herd: u16::from_le_bytes(settings[29..31].try_into().unwrap()),
        };
        if !speed.is_finite() || speed <= 0. || !time_of_day.is_finite() {
            return Err("invalid world clock");
        }
        let pending_replants = read_replants(&mut file, version).map_err(|_| "invalid pending farm orders")?;
        let units = OrderSection::Units.read(&mut file).map_err(|_| "invalid world unit order")?;
        let forests = read_forests(&mut file).map_err(|_| "invalid forest timers")?;
        let schedule = SavedSchedule { next_player: word(&mut file)?, next_time: word(&mut file)? };
        let paths =
            crate::astar::pm::RunningState::read_native(&mut file.0).map_err(|_| "invalid path manager record")?;
        *bytes = file.0;
        Ok(Self {
            area_ids,
            teams,
            speed,
            time_of_day,
            population_limit,
            wonders_to_win,
            victory_enabled: settings[21] != 0,
            pending_replants,
            units,
            forests,
            schedule,
            paths,
        })
    }
}

/// `LoadAISchedule`.
fn load_ai_schedule<H: WorldHost + ?Sized>(h: &mut H, sim_world: &mut crate::World) -> i32 {
    let (mut next, mut time): (u32, u32) = (0, 0);
    let mut result = h.read_ulong(&mut next);
    if result == OK {
        result = h.read_ulong(&mut time);
    }
    if result == OK {
        h.after_load_ai_schedule(SavedSchedule { next_player: next, next_time: time }, sim_world);
    }
    result
}

/// `LoadGhosts`: the record layout depends on the version of the save.
fn load_ghosts<H: WorldHost + ?Sized>(
    h: &mut H,
    has_resources: bool,
    has_kinds: bool,
    sim_world: &mut crate::World,
) -> i32 {
    let has_scale = h.has(SaveFeature::GhostScale);
    match read_ghosts(h, has_resources, has_kinds, has_scale) {
        Ok(records) => {
            h.install_ghosts(records, sim_world);
            OK
        }
        Err(code) => code,
    }
}

fn read_ghosts(
    h: &mut (impl SaveIo + ?Sized),
    has_resources: bool,
    has_kinds: bool,
    has_scale: bool,
) -> Result<Vec<EeUnitsWorldGhost>, i32> {
    let mut records = Vec::new();
    let mut count: u32 = 0;
    let mut result = h.read_ulong(&mut count);
    let mut i: u32 = 0;
    while i < count && result == OK {
        let mut g = EeUnitsWorldGhost::default();
        result = h.read_ulong(&mut g.id);
        if result == OK {
            let mut unit_type = 0;
            result = h.read_ulong(&mut unit_type);
            g.unit_type = ClassId::from_record(unit_type as i32);
        }
        if result == OK {
            result = h.read_ulong(&mut g.player);
        }
        if result == OK {
            result = h.read_long(&mut g.hit_points);
        }
        if result == OK {
            result = h.read_long(&mut g.tile_x);
        }
        if result == OK {
            result = h.read_long(&mut g.tile_y);
        }
        if result == OK {
            result = h.read_bool(&mut g.is_built);
        }
        for r in 0..4 {
            for c in 0..4 {
                if result == OK {
                    result = h.read_float(&mut g.placement[r][c]);
                }
            }
        }
        g.resource_type = u32::MAX;
        if has_resources && result == OK {
            result = h.read_ulong(&mut g.resource_type);
            if result == OK {
                result = h.read_long(&mut g.resource_amount);
            }
        }
        g.is_complex = true;
        if has_kinds && result == OK {
            result = h.read_bool(&mut g.is_complex);
        }
        if has_scale && g.is_complex && result == OK {
            let mut scale = 0.;
            result = h.read_float(&mut scale);
            g.model_scale = Some(scale);
        }
        records.push(g);
        i += 1;
    }
    if result == OK {
        Ok(records)
    } else {
        Err(result)
    }
}

/// `EEPWorldHelper::Load`'s running state (from 0.254, `EESaveHasLiveState`): each part while the ones before it
/// read and the save has it.
pub fn load_live<H: WorldHost + ?Sized>(h: &mut H, sim_world: &mut crate::World) {
    if OrderSection::Units.load(h, sim_world) != OK || load_forests(h, sim_world) != OK {
        return;
    }
    if !h.has(SaveFeature::RunningState) || load_ai_schedule(h, sim_world) != OK {
        return;
    }
    if h.load_part(WorldPart::PathRunning, false, sim_world) != OK
        || h.load_part(WorldPart::AreaEffects, false, sim_world) != OK
        || OrderSection::Tiles.load(h, sim_world) != OK
    {
        return;
    }
    if !h.has(SaveFeature::RegionOrder) || OrderSection::Regions.load(h, sim_world) != OK {
        return;
    }
    if !h.has(SaveFeature::ExperimentTimers) || h.load_part(WorldPart::ExperimentTimers, false, sim_world) != OK {
        return;
    }
    if !h.has(SaveFeature::Towns) {
        return;
    }
    let areas = h.has(SaveFeature::TownAreas);
    if h.load_part(WorldPart::Towns, areas, sim_world) != OK {
        return;
    }
    if !h.has(SaveFeature::Ghosts) {
        return;
    }
    let resources = h.has(SaveFeature::GhostResources);
    let kinds = h.has(SaveFeature::GoalGhosts);
    if load_ghosts(h, resources, kinds, sim_world) != OK {
        return;
    }
    if !h.has(SaveFeature::ContinentRegions) || h.load_part(WorldPart::ContinentRegions, false, sim_world) != OK {
        return;
    }
    if !h.has(SaveFeature::ResourceState) || h.load_part(WorldPart::ResourceState, false, sim_world) != OK {
        return;
    }
    if !h.has(SaveFeature::PlayerUnitOrder) || OrderSection::Players.load(h, sim_world) != OK {
        return;
    }
    if !h.has(SaveFeature::PathSearches) || h.load_part(WorldPart::PathSearches, false, sim_world) != OK {
        return;
    }
    if h.has(SaveFeature::ActiveGroups) && h.load_part(WorldPart::ActiveGroups, false, sim_world) != OK {
        return;
    }
    if h.has(SaveFeature::GraphSearches) && h.load_part(WorldPart::GraphSearches, false, sim_world) != OK {
        return;
    }
    if h.has(SaveFeature::TechAllowed) && h.load_part(WorldPart::TechAllowed, false, sim_world) != OK {
        return;
    }
    if h.has(SaveFeature::PlayerRules) {
        let improved_stats = h.has(SaveFeature::ImprovedStats);
        match PlayerRules::load(h, improved_stats) {
            Ok(rows) => h.after_load(Pending::PlayerRules(rows), sim_world),
            Err(_) => return,
        }
    }
    if h.has(SaveFeature::SharedFormations) {
        match SharedFormations::load(h) {
            Ok(state) => h.after_load(Pending::SharedFormations(state), sim_world),
            Err(_) => return,
        }
    }
    if h.has(SaveFeature::Mods) {
        let layers = h.has(SaveFeature::TextureLayers);
        match crate::mods::SavedMods::load(h, layers) {
            Ok(state) => h.after_load(Pending::Mods(state), sim_world),
            Err(_) => return,
        }
    }
    if h.has(SaveFeature::SharedMessages) {
        match SavedMessages::load(h) {
            Ok(state) => h.after_load(Pending::SharedMessages(state), sim_world),
            Err(_) => return,
        }
    }
    if h.has(SaveFeature::TileTypes) {
        h.load_part(WorldPart::TileTypes, false, sim_world);
    }
}

// ---- the save

/// `count` ids after their count, until the first failed write.
fn write_ids<F: SaveIo + ?Sized>(h: &mut F, ids: &[u32]) -> i32 {
    let mut result = h.write_ulong(ids.len() as u32);
    for &id in ids {
        if result != OK {
            break;
        }
        result = h.write_ulong(id);
    }
    result
}

fn placed_units(world: &crate::World) -> impl Iterator<Item = Option<&crate::world::Unit>> {
    std::iter::successors(world.units().first_placed().map(Some), |unit| {
        let next = unit.as_ref()?.tile_node?.next?;
        Some(world.units().get_by_handle(next))
    })
}

pub fn chain_ids(world: &crate::World) -> Vec<u32> {
    placed_units(world).map(|unit| unit.expect("saved unit").rts.unit_id).collect()
}

fn checked_chain(saved: &[u32], lookup: impl Fn(u32) -> Option<(UnitHandle, i32)>) -> Option<Vec<UnitHandle>> {
    let mut last_x = i32::MIN;
    let mut units = Vec::with_capacity(saved.len());
    for &id in saved {
        let (unit, x) = lookup(id)?;
        if x < last_x {
            return None;
        }
        last_x = x;
        units.push(unit);
    }
    Some(units)
}

/// Validate against the loading world's own player buckets. No links change
/// until every saved ID resolves to a placed unit in nondecreasing X order.
pub fn restore_chain(world: &mut crate::World, saved: &[u32]) -> bool {
    if placed_units(world).count() != saved.len() {
        return false;
    }
    let order = checked_chain(saved, |id| {
        let handle = restored_unit(world, id)?;
        let unit = world.units().get_by_handle(handle)?;
        let placed = unit.tile_node?.prev.is_some()
            || world.units().first_placed().is_some_and(|head| head.key() == Some(handle));
        placed.then_some((handle, unit.rts.tile_or_far()[0]))
    });
    let Some(order) = order else { return false };
    link_chain(world, order);
    true
}

fn link_chain(world: &mut crate::World, order: Vec<UnitHandle>) {
    let mut previous = Before::Head;
    for handle in order {
        super::placement::link_in(world, handle, previous);
        previous = Before::Unit(handle);
    }
}

/// Forest renewals and the immediately following AI cursor belong to the
/// same simulation instant. No World references cross file writes.
pub struct SavedTimers {
    pub forests: Vec<ForestRenewal>,
    pub schedule: SavedSchedule,
}

/// `SaveForests`.
fn save_forests<H: WorldHost + ?Sized>(h: &mut H, forests: Vec<ForestRenewal>) {
    let mut result = h.write_ulong(forests.len() as u32);
    for (renewal, tiles) in forests {
        if result != OK {
            break;
        }
        result = h.write_ulong(renewal);
        if result == OK {
            result = h.write_ulong(tiles.len() as u32);
        }
        for (x, y) in tiles {
            if result != OK {
                break;
            }
            result = h.write_long(x);
            if result == OK {
                result = h.write_long(y);
            }
        }
    }
}

/// `SaveAISchedule` (its writes' results ignored).
fn save_ai_schedule<H: WorldHost + ?Sized>(h: &mut H, saved: SavedSchedule) {
    h.write_ulong(saved.next_player);
    h.write_ulong(saved.next_time);
}

/// A sparse snapshot in grid order. Saves need only crowded tiles. Loads
/// inspect every requested index, even a single unit or a missing tile.
#[derive(Default)]
pub struct TileLists(std::collections::BTreeMap<u32, Vec<UnitHandle>>);

struct TileChanges(Vec<(u32, Vec<UnitHandle>)>);

impl TileLists {
    fn snapshot<'a>(count: u32, saved: Option<&[(u32, Vec<u32>)]>, units: impl Fn(u32) -> &'a [UnitHandle]) -> Self {
        let mut tiles = Self::default();
        if let Some(saved) = saved {
            for (index, _) in saved {
                if *index >= count {
                    break;
                }
                tiles.0.insert(*index, units(*index).to_vec());
            }
        } else {
            for index in 0..count {
                let list = units(index);
                if list.len() >= 2 {
                    tiles.0.insert(index, list.to_vec());
                }
            }
        }
        tiles
    }

    fn capture(world: &crate::World, map: Option<MapHandle>, saved: Option<&[(u32, Vec<u32>)]>) -> Self {
        let Some(map) = world.map_by_handle(map) else { return Self::default() };
        Self::snapshot((map.size() * map.size()) as u32, saved, |index| {
            map.tile_by_grid_index(index as usize).map_or(&[], |tile| tile.units())
        })
    }

    fn ids(self, unit_id: impl Fn(UnitHandle) -> u32) -> Vec<(u32, Vec<u32>)> {
        self.0.into_iter().map(|(index, units)| (index, units.into_iter().map(&unit_id).collect())).collect()
    }

    fn changes(self, tiles: &[(u32, Vec<u32>)], unit_id: impl Fn(UnitHandle) -> u32) -> (TileChanges, u32) {
        let Self(mut lists) = self;
        let mut changes = TileChanges(Vec::new());
        let mut other: u32 = 0;
        for (index, ids) in tiles {
            let Some(nodes) = lists.get_mut(index) else {
                break;
            };
            let mut units: Vec<UnitHandle> = Vec::new();
            if nodes.len() == ids.len() {
                for &id in ids {
                    let found = nodes.iter().copied().find(|&unit| unit_id(unit) == id && !units.contains(&unit));
                    let Some(unit) = found else { break };
                    units.push(unit);
                }
            }
            if units.len() != nodes.len() || units.len() != ids.len() {
                other += 1;
                continue;
            }
            nodes.copy_from_slice(&units);
            changes.0.push((*index, units));
        }

        (changes, other)
    }

    /// Resolve each node in the world that supplied its tile, before file writes.
    pub fn save(world: &crate::World, map: Option<MapHandle>) -> Vec<(u32, Vec<u32>)> {
        Self::capture(world, map, None).ids(|u| world.units().get_by_handle(u).expect("saved unit").rts.unit_id)
    }

    /// Stage the requested slots before replacing their order. Repeated indices
    /// compare against the order produced by the previous entry.
    pub fn restore(world: &mut crate::World, map: Option<MapHandle>, saved: &[(u32, Vec<u32>)]) -> u32 {
        let (changes, other) = Self::capture(world, map, Some(saved))
            .changes(saved, |u| world.units().get_by_handle(u).expect("saved unit").rts.unit_id);
        if let Some(map) = world.map_by_handle_mut(map) {
            for (index, units) in changes.0 {
                if let Some(tile) = map.tile_by_grid_index_mut(index as usize) {
                    for (slot, unit) in units.into_iter().enumerate() {
                        tile.set_unit_at(slot, unit);
                    }
                }
            }
        }
        other
    }
}

/// Version 0.283 saves the entire grid, including holes, in row-major runs.
/// The published map can be different from the most recently installed one.
pub fn terrain_runs(world: &crate::World, map: Option<MapHandle>) -> (i32, Vec<(u32, i32)>) {
    let Some(map) = world.map_by_handle(map) else { return (0, Vec::new()) };
    let size = map.size() as i32;
    let mut runs = Vec::new();
    for i in 0..size * size {
        let kind = map.tile_by_grid_index(i as usize).map_or(-1, |tile| tile.terrain_type().raw());
        match runs.last_mut() {
            Some((count, prev)) if *prev == kind => *count += 1,
            _ => runs.push((1, kind)),
        }
    }
    (size, runs)
}

pub fn restore_terrain(world: &mut crate::World, map: Option<MapHandle>, types: &[i32]) {
    let Some(map) = world.map_by_handle_mut(map) else { return };
    let size = map.size() as i32;
    if types.len() as i32 != size.wrapping_mul(size) {
        return;
    }
    for (i, &kind) in types.iter().enumerate() {
        if kind >= 0 {
            if let Some(tile) = map.tile_by_grid_index_mut(i) {
                tile.set_terrain_type(TerrainType::new(kind));
            }
        }
    }
}

/// `SaveGhosts`: each unit's record (a simple unit: no placement, not built); the writes' results ignored.
fn save_ghosts<H: WorldHost + ?Sized>(h: &mut H, sim_world: &crate::World) {
    let has_scale = h.has(SaveFeature::GhostScale);
    let (units, complex) = h.ghosts(sim_world);
    h.write_ulong(units.len() as u32);
    for (i, &unit) in units.iter().enumerate() {
        let is_complex = i < complex;
        let g = h.ghost_fields(unit, is_complex, sim_world);
        h.write_ulong(g.id);
        h.write_ulong(g.unit_type.map_or(u32::MAX, |unit_type| unit_type.raw().into()));
        h.write_ulong(g.player);
        h.write_long(g.hit_points);
        h.write_long(g.tile_x);
        h.write_long(g.tile_y);
        h.write_bool(is_complex && g.is_built);
        for v in g.placement.into_iter().flatten() {
            h.write_float(if is_complex { v } else { 0.0 });
        }
        h.write_ulong(g.resource_type);
        h.write_long(g.resource_amount);
        h.write_bool(is_complex);
        if has_scale && is_complex {
            h.write_float(g.model_scale.expect("complex ghost model scale"));
        }
    }
}

/// `EEPWorldHelper::Save`'s running state (from 0.254): the parts the version has.
pub fn save_live<H: WorldHost + ?Sized>(h: &mut H, sim_world: &mut crate::World) {
    h.order(OrderSection::Units, sim_world).write(h);
    let SavedTimers { forests, schedule } = h.timers(sim_world);
    save_forests(h, forests);
    if !h.has(SaveFeature::RunningState) {
        return;
    }
    save_ai_schedule(h, schedule);
    h.save_part(WorldPart::PathRunning, sim_world);
    h.save_part(WorldPart::AreaEffects, sim_world);
    h.order(OrderSection::Tiles, sim_world).write(h);
    if h.has(SaveFeature::RegionOrder) {
        h.order(OrderSection::Regions, sim_world).write(h);
    }
    if h.has(SaveFeature::ExperimentTimers) {
        h.save_part(WorldPart::ExperimentTimers, sim_world);
    }
    if h.has(SaveFeature::Towns) {
        h.save_part(WorldPart::Towns, sim_world);
    }
    if h.has(SaveFeature::Ghosts) {
        save_ghosts(h, sim_world);
    }
    if h.has(SaveFeature::ContinentRegions) {
        h.save_part(WorldPart::ContinentRegions, sim_world);
    }
    if h.has(SaveFeature::ResourceState) {
        h.save_part(WorldPart::ResourceState, sim_world);
    }
    if h.has(SaveFeature::PlayerUnitOrder) {
        h.order(OrderSection::Players, sim_world).write(h);
    }
    if h.has(SaveFeature::PathSearches) {
        h.save_part(WorldPart::PathSearches, sim_world);
    }
    if h.has(SaveFeature::ActiveGroups) {
        h.save_part(WorldPart::ActiveGroups, sim_world);
    }
    if h.has(SaveFeature::GraphSearches) {
        h.save_part(WorldPart::GraphSearches, sim_world);
    }
    if h.has(SaveFeature::TechAllowed) {
        h.save_part(WorldPart::TechAllowed, sim_world);
    }
    if h.has(SaveFeature::PlayerRules) {
        let improved_stats = h.has(SaveFeature::ImprovedStats);
        PlayerRules::save(&PlayerRules::capture(sim_world), h, improved_stats);
    }
    if h.has(SaveFeature::SharedFormations) {
        SharedFormations::capture(sim_world, player_slots(sim_world)).save(h);
    }
    if h.has(SaveFeature::Mods) {
        crate::mods::SavedMods::capture(sim_world).save(h);
    }
    if h.has(SaveFeature::SharedMessages) {
        SavedMessages::capture(sim_world).save(h);
    }
    if h.has(SaveFeature::TileTypes) {
        h.save_part(WorldPart::TileTypes, sim_world);
    }
}

// ---- the restores at the first tick

/// A live load can publish a staged map before it replaces the installed
/// one. Only a session with no RTS header uses the installed map directly.
pub(crate) fn restore_map(world: &crate::World) -> Option<MapHandle> {
    match crate::world::WorldView::from_world(world) {
        Some(view) => view.map_handle(),
        None => world.map()?.key(),
    }
}

fn restored_unit(world: &crate::World, id: u32) -> Option<UnitHandle> {
    if let Some(view) = crate::world::WorldView::from_world(world) {
        return super::uu_cases::world_unit_in_view(world, view.header(), id);
    }
    let saved = crate::ids::SavedUnitId::new(id);
    if let Some(player) = saved.player().and_then(|slot| world.player(slot)) {
        let bucket = player.buckets[id as usize & 127];
        return super::player_units::find_bucket_unit(world.units(), bucket, id);
    }
    // A standalone arena can load the serialized ID index before
    // installing the owner records. Never override a published roster.
    world.units().get_by_saved(saved).filter(|unit| unit.rts.unit_id == id)?.key()
}

/// A standalone load can have installed owner buckets before registering
/// live IDs. Resolve the previous holders the same way when reloading an
/// already restored list, or each load would retain those entries again.
fn stepped_handles(world: &crate::World, list: StepList) -> Vec<Option<UnitHandle>> {
    if crate::world::WorldView::from_world(world).is_some() {
        return active_ffi::active_handles_in(world, list);
    }
    active_ffi::active_list_in(world, list)
        .into_iter()
        .map(|id| {
            let live = super::ffi::UnitLookup::Live.resolve_in(world, id);
            live.or_else(|| restored_unit(world, id))
        })
        .collect()
}

/// Diagnostics and last dereferences run after the edit. Only a last
/// dereference needs to resume the unfinished step list.
pub(crate) struct WorldPause {
    warnings: String,
    resume: Option<(FinalRelease, Box<StepRestore>)>,
}

impl WorldPause {
    fn warnings(warnings: String) -> Option<Self> {
        (!warnings.is_empty()).then_some(Self { warnings, resume: None })
    }

    pub(crate) fn finish(
        self,
        owner: &dyn crate::world::game_hooks::GameWorld,
        sim_world: &mut crate::World,
    ) -> Option<Box<StepRestore>> {
        for line in self.warnings.split_inclusive('\n') {
            ee_base::error::debug_out(line.as_bytes());
        }
        let (release, steps) = self.resume?;
        #[cfg(not(test))]
        release.finish(owner, sim_world);
        #[cfg(test)]
        {
            let _ = owner;
            panic!("unit fixtures must intercept the final release {release:?} before resuming list {}", steps.index);
        }
        #[cfg(not(test))]
        Some(steps)
    }
}

/// Keep the old list published while a destructor runs. Pending entries
/// own one holder, stepped entries own another for the active set.
struct ListChange {
    list: StepList,
    order: Vec<UnitId>,
    previous: Vec<UnitId>,
    removed: std::vec::IntoIter<UnitId>,
    deactivate: Option<u32>,
}

impl ListChange {
    fn begin(world: &crate::World, list: StepList, saved: &[u32], warnings: &mut String) -> Self {
        Self::resolved(world, list, saved, warnings, restored_unit)
    }

    fn resolved(
        world: &crate::World,
        list: StepList,
        saved: &[u32],
        warnings: &mut String,
        resolve: impl Fn(&crate::World, u32) -> Option<UnitHandle>,
    ) -> Self {
        let mut order = Vec::with_capacity(saved.len());
        for &id in saved {
            let key = resolve(world, id)
                .and_then(|handle| world.units().id_of_handle(handle))
                .filter(|&key| world.units().get(key).is_some_and(|unit| unit.rts.object_kind.is_complex()));
            if let Some(key) = key {
                if !order.contains(&key) {
                    order.push(key);
                }
            } else {
                let _ = writeln!(warnings, "EEPWorldHelper: saved stepped unit {id} is not in the loaded game");
            }
        }
        let previous: Vec<_> =
            stepped_handles(world, list).into_iter().filter_map(|unit| world.units().id_of_handle(unit?)).collect();
        let removed = previous.iter().copied().filter(|key| !order.contains(key)).collect::<Vec<_>>().into_iter();
        Self { list, order, previous, removed, deactivate: None }
    }

    fn advance(&mut self, world: &mut crate::World) -> Option<FinalRelease> {
        let stepped = self.list == StepList::Update;
        loop {
            if let Some(id) = self.deactivate.take() {
                active_ffi::set_active_in(world, id, false);
            }
            let Some(key) = self.removed.next() else { break };
            let Some(unit) = world.units().get(key) else { continue };
            let handle = unit.key();
            self.deactivate = stepped.then_some(unit.rts.unit_id);
            for _ in 0..=usize::from(stepped) {
                if let Some(release) = FinalRelease::take(world, handle) {
                    return Some(release);
                }
            }
        }
        let mut ids = Vec::with_capacity(self.order.len());
        for &key in &self.order {
            // A prior destructor can retire this generation.
            let Some(unit) = world.units().get(key) else { continue };
            let id = unit.rts.unit_id;
            ids.push(id);
            if !self.previous.contains(&key) {
                world.units_mut().add_holder(key);
                if stepped {
                    world.units_mut().add_holder(key);
                    active_ffi::set_active_in(world, id, true);
                }
            }
        }
        active_ffi::active_set_list_in(world, self.list, &ids);
        None
    }
}

pub(crate) struct StepRestore {
    lists: [Vec<u32>; 3],
    index: usize,
    current: Option<ListChange>,
}

impl StepRestore {
    // The portable archive publishes lookup IDs before activity. A just
    // removed projectile still owns active references but has no bucket.
    pub(crate) fn portable(world: &mut crate::World, lists: &[Vec<u32>; 3]) {
        for (kind, ids) in StepList::SAVE_ORDER.into_iter().zip(lists) {
            let mut warnings = String::new();
            let mut change = ListChange::resolved(world, kind, ids, &mut warnings, |w, id| {
                super::ffi::UnitLookup::Live.resolve_in(w, id)
            });
            assert!(warnings.is_empty() && change.advance(world).is_none(), "validated portable unit activity");
        }
    }

    pub(crate) fn new(lists: [Vec<u32>; 3]) -> Self {
        Self { lists, index: 0, current: None }
    }

    pub(crate) fn advance(mut self, world: &mut crate::World, mut warnings: String) -> Option<WorldPause> {
        while let Some(&list) = StepList::SAVE_ORDER.get(self.index) {
            let current = self
                .current
                .get_or_insert_with(|| ListChange::begin(world, list, &self.lists[self.index], &mut warnings));
            if let Some(release) = current.advance(world) {
                return Some(WorldPause { warnings, resume: Some((release, Box::new(self))) });
            }
            self.current = None;
            self.index += 1;
        }
        let forgotten = crate::app::active::start_forgotten(world);
        if forgotten != 0 {
            let _ =
                writeln!(warnings, "EEPWorldHelper: {forgotten} placed units were in no saved list: they move again");
        }
        WorldPause::warnings(warnings)
    }
}

impl Pending {
    /// The native candidate has owner buckets and detached complex nodes,
    /// but no initial placement sweep. Validate every row before linking
    /// anything. A chain entry borrows its node and acquires no holder.
    pub(super) fn stage_unit_order(self, world: &mut crate::World) -> Result<(), &'static str> {
        let Self::UnitOrder(chain, lists) = self else { return Err("missing native unit order") };
        if world.units().first_placed().is_some()
            || !world.update_order.is_empty()
            || !world.active_lists.active.is_empty()
            || !world.active_lists.activate.is_empty()
            || !world.active_lists.deactivate.is_empty()
        {
            return Err("native unit order requires fresh lists");
        }
        let order = checked_chain(&chain, |id| {
            let handle = restored_unit(world, id)?;
            let key = world.units().id_of_handle(handle)?;
            let unit = world.units().get(key)?;
            let node = unit.tile_node?;
            (unit.rts.is_valid && unit.rts.tile_node == Some(key) && node == Default::default())
                .then_some((handle, unit.rts.tile_or_far()[0]))
        })
        .ok_or("invalid native unit chain")?;
        if order.iter().copied().collect::<std::collections::BTreeSet<_>>().len() != order.len() {
            return Err("duplicate native chain member");
        }
        let mut steps = Vec::with_capacity(lists.len());
        for (list, ids) in StepList::SAVE_ORDER.into_iter().zip(&lists) {
            let change = ListChange::begin(world, list, ids, &mut String::new());
            if change.order.len() != ids.len() {
                return Err("invalid native stepped unit");
            }
            steps.push(change);
        }
        link_chain(world, order);
        // No previous members can require a last release or a callback.
        for mut change in steps {
            if change.advance(world).is_some() {
                return Err("unexpected native unit release");
            }
        }
        Ok(())
    }

    pub(crate) fn apply(self, world: &mut crate::World) -> Option<WorldPause> {
        let mut warnings = String::new();
        match self {
            Self::UnitOrder(chain, lists) => {
                if !restore_chain(world, &chain) {
                    warnings.push_str(
                        "EEPWorldHelper: the loaded units are not the saved ones: their order is the load's\n",
                    );
                }
                return StepRestore::new(lists).advance(world, warnings);
            }
            Self::Forests(forests) => {
                let manager = world.continent_record.clone();
                if !restore_forests(world, manager.as_deref(), &forests, ForestLayout::Rebuilt) {
                    warnings.push_str(
                        "EEPWorldHelper: a rebuilt forest is not the saved one: its renewal is the saved forest's\n",
                    );
                }
            }
            Self::TileOrder(tiles) => {
                let map = restore_map(world);
                let other = TileLists::restore(world, map, &tiles);
                if other != 0 {
                    let _ = writeln!(
                        warnings,
                        "EEPWorldHelper: {other} tiles hold other units than the saved ones: their order is the load's"
                    );
                }
            }
            Self::RegionOrder(regions) => {
                let other = restore_regions(world, &regions);
                if other != 0 {
                    let _ = writeln!(warnings,
                            "EEPWorldHelper: {other} map regions hold other units than the saved ones: their order is the load's");
                }
            }
            Self::PlayerRules(rows) => PlayerRules::restore(&rows, world),
            // (its game takes it before the first tick: `ModState::install`)
            Self::Mods(saved) => world.mods.stage(saved),
            Self::SharedMessages(saved) => world.scenario_mut().stage_messages(saved),
            Self::SharedFormations(state) => {
                if !state.restore(world) {
                    warnings.push_str(
                        "EEPWorldHelper: a player's loaded groups are not the saved ones: each keeps its own formation\n",
                    );
                }
            }
            Self::PlayerUnitOrder(orders) => {
                let count = crate::world::WorldView::from_world(world)
                    .map_or(crate::ids::PlayerId::MAX_SLOTS, |view| view.num_players() as usize);
                for (player, ids) in orders.iter().take(count).enumerate() {
                    if !super::player_roster::restore_order(world, player as u32, ids) {
                        let _ = writeln!(warnings,
                            "EEPWorldHelper: player {player}'s saved units are not its list's: their order is the load's");
                    }
                }
            }
        }
        WorldPause::warnings(warnings)
    }
}

#[derive(Clone, Copy, PartialEq, Eq)]
enum ForestLayout {
    // Live loading may rebuild a different forest partition. Apply the
    // timer to each surviving piece and keep the existing size warning.
    Rebuilt,
    // A native candidate carries the actual saved continent tables.
    Saved,
}

fn restore_forests(
    world: &mut crate::World,
    manager: Option<&crate::astar::cm::EeAStarCmRecord>,
    forests: &[ForestRenewal],
    layout: ForestLayout,
) -> bool {
    use crate::astar::{cm_io, cm_queries::CmArea, continent_grid::TilePoint};
    let Some(manager) = manager else { return forests.is_empty() };
    let mut same = true;
    for (renewal, tiles) in forests {
        let exact = layout == ForestLayout::Saved;
        if exact && (*renewal == 0 || tiles.is_empty()) {
            return false;
        }
        let mut seen = std::collections::BTreeSet::new();
        let mut done = Vec::new();
        for &(x, y) in tiles {
            let forest = manager.area_at_in(world, CmArea::Forest, TilePoint { x, y });
            if exact && (forest.is_none() || !seen.insert((x, y)) || done.first().is_some_and(|&first| first != forest))
            {
                return false;
            }
            if forest.is_none() || done.contains(&forest) {
                continue;
            }
            done.push(forest);
            cm_io::set_forest_next_renewal_in(world, forest, *renewal);
            same = same && cm_io::area_tile_count_in(world, forest) as usize == tiles.len();
        }
    }
    same
}

/// Stage the table once. Later entries see the previous entries' results,
/// and an invalid index stops the walk without undoing earlier repairs.
fn restore_regions(world: &mut crate::World, regions: &[(u32, Vec<u32>)]) -> u32 {
    let map = restore_map(world);
    let Some(mut table) = world.map_by_handle(map).and_then(|map| map.unit_regions_ref()).cloned() else {
        return 0;
    };
    let mut other = 0;
    for (index, ids) in regions {
        match crate::combat::regions::regions_restore_in(world, Some(&mut table), *index, ids) {
            -1 => break,
            0 => other += 1,
            _ => {}
        }
    }
    if let Some(live) = world.map_by_handle_mut(map).and_then(|map| map.unit_regions_mut()) {
        *live = table;
    }
    other
}

/// Transfer temporary references to the first-tick owner. Releasing each unit
/// can re-enter the simulation, so the records must stay available until then.
pub fn take_ghost_references(world: &mut crate::World) -> Vec<UnitHandle> {
    std::mem::take(&mut world.world_save_ghosts.made)
}

/// Only discard the records after all previous references have been released.
pub fn clear_ghost_records(world: &mut crate::World) {
    world.world_save_ghosts.records.clear();
}

/// Classify the initialized object, not the saved format's complex flag.
/// Old saves may encode a simple resource as a complex ghost.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub(crate) struct GhostHandle {
    pub unit: Option<UnitHandle>,
    pub complex: Option<UnitHandle>,
}
impl GhostHandle {
    fn new(unit: UnitHandle, u: &crate::world::Unit) -> Self {
        let complex = u.rts.object_kind.is_complex();
        Self { unit: Some(unit), complex: complex.then_some(unit) }
    }
}

/// A used-up resource needs its tile for terrain queries. A dead attacker
/// held by a surviving unit needs it for sight checks. Neither rejoins the
/// tile's unit list.
impl RecordUpdate for EeUnitsWorldGhost {
    type Output = GhostHandle;
    fn apply(self, world: &mut crate::World, unit: UnitHandle) -> GhostHandle {
        let g = self;
        let tile = world.map().map(|map| {
            map.tile(i64::from(g.tile_x), i64::from(g.tile_y))
                .map(|_| crate::ids::TilePos::new(g.tile_x as u16, g.tile_y as u16))
        });
        let u = world.units_mut().get_by_handle_mut(unit).expect("new ghost unit");
        if g.is_complex {
            u.complex.is_built = g.is_built;
            u.physical_model.location.m = g.placement;
            if let Some(scale) = g.model_scale {
                u.physical_model.scale = scale;
            }
        }
        if let Some(tile) = tile {
            u.rts.tile = tile;
        }
        u.rts.unit_id = g.id;
        u.unit.hit_points = g.hit_points;
        u.rts.tile_xy = crate::world::unit_fields::EeUnitsRtsUnitFields::tile_from_numbers(g.tile_x, g.tile_y);
        if g.resource_type != u32::MAX {
            u.unit.resource_type = ResourceType::from_saved(g.resource_type);
            u.unit.resource_amount = g.resource_amount;
        }
        u.rts.is_valid = false;
        let restored = GhostHandle::new(unit, u);
        if g.id != u32::MAX {
            world.unit_ids.register(g.id, unit);
        }
        world.world_save_ghosts.made.push(unit);
        restored
    }
}

pub(crate) struct GhostInit {
    pub record: EeUnitsWorldGhost,
    class: Option<UnitClassHandle>,
    player: PlayerHandle,
}

impl GhostInit {
    /// Resolve against the loading roster, including players pending installation.
    fn lookup(w: &crate::World, id: u32) -> Option<Self> {
        let ghost = w.world_save_ghosts.records.iter().find(|r| r.id == id)?;
        let class = w.class(ghost.unit_type?)?.as_handle();
        let view = crate::world::WorldView::from_world(w)?;
        if u64::from(ghost.player) >= view.num_players() {
            return None;
        }
        let player = *view.rts().get().players.get(ghost.player as usize)?;
        Self::new(*ghost, Some(class), player)
    }

    pub(super) fn new(
        record: EeUnitsWorldGhost,
        class: Option<UnitClassHandle>,
        player: Option<PlayerHandle>,
    ) -> Option<Self> {
        class.is_some().then_some(Self { record, class, player: player? })
    }

    /// Only complex constructors can reenter. Complete a simple resource
    /// ghost and register its ID while still resolving the missing link.
    fn begin(self, world: &mut crate::World) -> GhostRequest {
        if self.record.is_complex {
            return GhostRequest::Create(self);
        }
        let unit = super::eu_more::create_simple(world, self.class, None, Some(self.player));
        GhostRequest::Ready(self.record.apply(world, unit))
    }
}

impl RecordUpdate for GhostInit {
    type Output = GhostHandle;
    fn apply(self, world: &mut crate::World, unit: UnitHandle) -> GhostHandle {
        super::eu_more::init_complex(world, unit, self.class, Some(self.player));
        self.record.apply(world, unit)
    }
}

pub(crate) enum GhostRequest {
    Ready(GhostHandle),
    Create(GhostInit),
}

pub(super) fn made_ghost(world: &crate::World, id: u32) -> Option<GhostHandle> {
    world.world_save_ghosts.made.iter().find_map(|&handle| {
        let unit = world.units().get_by_handle(handle)?;
        (unit.rts.unit_id == id).then(|| GhostHandle::new(handle, unit))
    })
}

pub(super) fn request_ghost(world: &mut crate::World, id: u32) -> GhostRequest {
    if let Some(ghost) = made_ghost(world, id) {
        return GhostRequest::Ready(ghost);
    }
    match GhostInit::lookup(world, id) {
        Some(init) => init.begin(world),
        None => GhostRequest::Ready(GhostHandle::default()),
    }
}

/// The dead unit that a saved cast or citizen still holds (0: the save has no record of it). Their links are repaired in
/// a world that does not run yet, so a new unit has no action to end.
pub(crate) fn held_ghost(world: &mut crate::World, id: u32) -> Option<UnitHandle> {
    match request_ghost(world, id) {
        GhostRequest::Ready(ghost) => ghost.unit,
        GhostRequest::Create(init) => {
            let unit = super::eu_more::publish_complex(world);
            init.apply(world, unit).unit
        }
    }
}

/// Whether the save has a record of a dead unit with this id.
pub(crate) fn has_ghost_record(world: &crate::World, id: u32) -> bool {
    world.world_save_ghosts.records.iter().any(|ghost| ghost.id == id)
}

/// A live bucket entry wins if it satisfies the requested object kind.
/// In particular a simple resource cannot stand in for complex storage.
fn saved_goal_target(world: &mut crate::World, id: u32, live: Option<UnitHandle>, complex: bool) -> GhostRequest {
    if let Some((live, unit)) = live.and_then(|live| Some((live, world.units().get_by_handle(live)?))) {
        let handle = GhostHandle::new(live, unit);
        if !complex || handle.complex.is_some() {
            return GhostRequest::Ready(handle);
        }
    }
    request_ghost(world, id)
}

impl GhostInit {
    /// The attack goal retains the restored target in this same borrow.
    pub(crate) fn finish_attack(self, world: &mut crate::World, unit: UnitHandle) -> Option<UnitHandle> {
        self.apply(world, unit).unit
    }
}

/// Only a complex ghost needs to leave the current attack-goal borrow.
pub(crate) fn attack_target_in(world: &mut crate::World, id: u32) -> GhostRequest {
    #[cfg(not(test))]
    let live = super::uu_cases::world_unit_in(world, id);
    #[cfg(test)]
    let live = super::ffi::UnitLookup::Live.resolve_in(world, id);
    saved_goal_target(world, id, live, false)
}

/// Install just the selected gather link. A ghost constructor can reenter
/// the goal, so the other link and motion state must remain untouched.
#[derive(Clone, Copy)]
pub enum SavedTarget {
    Resource(u32),
    Storage(u32),
}

impl SavedTarget {
    pub(super) fn request(self) -> (u32, bool) {
        match self {
            Self::Resource(id) => (id, false),
            Self::Storage(id) => (id, true),
        }
    }

    pub(super) fn link(self, handle: Option<UnitHandle>) -> super::gather::Edit {
        let held = super::rust_goal::Held::of(handle);
        match self {
            Self::Resource(_) => super::gather::Edit::Resource(held),
            Self::Storage(_) => super::gather::Edit::Storage(held),
        }
    }
}

#[derive(Clone, Copy)]
pub(super) struct RestoreTarget {
    pub goal: Option<crate::ids::GoalId>,
    pub target: SavedTarget,
}

impl RestoreTarget {
    fn install(self, world: &mut crate::World, ghost: GhostHandle) -> Option<UnitHandle> {
        let handle = match self.target {
            SavedTarget::Resource(_) => ghost.unit,
            SavedTarget::Storage(_) => ghost.complex,
        };
        self.target.link(handle).apply_in(world.goals_mut(), self.goal);
        handle
    }
}

pub(super) enum TargetRestore {
    Installed(Option<UnitHandle>),
    Create(GhostInit),
}

impl super::goal_obj::GoalMutation for RestoreTarget {
    type Pending = TargetRestore;
    fn prepare_in(self, world: &mut crate::World) -> Self::Pending {
        let (id, complex) = self.target.request();
        let live = super::uu_cases::world_unit_in(world, id);
        match saved_goal_target(world, id, live, complex) {
            GhostRequest::Ready(ghost) => TargetRestore::Installed(self.install(world, ghost)),
            GhostRequest::Create(init) => TargetRestore::Create(init),
        }
    }
}

#[cfg(not(test))]
impl RecordUpdate for (RestoreTarget, GhostInit) {
    type Output = Option<UnitHandle>;
    fn apply(self, world: &mut crate::World, unit: UnitHandle) -> Self::Output {
        let ghost = self.1.apply(world, unit);
        self.0.install(world, ghost)
    }
}

#[cfg(test)]
#[path = "world_save_tests.rs"]
mod tests;
