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

mod ghosts;
mod steps;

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

#[cfg(test)]
use ghosts::saved_goal_target;
pub(crate) use ghosts::{attack_target_in, has_ghost_record, held_ghost, GhostHandle, GhostInit, GhostRequest};
pub use ghosts::{clear_ghost_records, SavedTarget};
use ghosts::{load_ghosts, read_ghosts, save_ghosts};
pub(super) use ghosts::{made_ghost, request_ghost, RestoreTarget, TargetRestore};
use steps::{restored_unit, stepped_handles};
pub(crate) use steps::{StepRestore, WorldPause};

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

/// `EEPWorldHelper::Load`'s running state (from 0.254, `EESaveHasLiveState`): each part that the save has, up to the
/// first that cannot be read, whose status is the load's.
pub fn load_live<H: WorldHost + ?Sized>(h: &mut H, sim_world: &mut crate::World) -> Result<(), i32> {
    let read = |status: i32| if status == OK { Ok(()) } else { Err(status) };
    read(OrderSection::Units.load(h, sim_world))?;
    read(load_forests(h, sim_world))?;
    if !h.has(SaveFeature::RunningState) {
        return Ok(());
    }
    read(load_ai_schedule(h, sim_world))?;
    read(h.load_part(WorldPart::PathRunning, false, sim_world))?;
    read(h.load_part(WorldPart::AreaEffects, false, sim_world))?;
    read(OrderSection::Tiles.load(h, sim_world))?;
    if !h.has(SaveFeature::RegionOrder) {
        return Ok(());
    }
    read(OrderSection::Regions.load(h, sim_world))?;
    if !h.has(SaveFeature::ExperimentTimers) {
        return Ok(());
    }
    read(h.load_part(WorldPart::ExperimentTimers, false, sim_world))?;
    if !h.has(SaveFeature::Towns) {
        return Ok(());
    }
    let areas = h.has(SaveFeature::TownAreas);
    read(h.load_part(WorldPart::Towns, areas, sim_world))?;
    if !h.has(SaveFeature::Ghosts) {
        return Ok(());
    }
    let resources = h.has(SaveFeature::GhostResources);
    let kinds = h.has(SaveFeature::GoalGhosts);
    read(load_ghosts(h, resources, kinds, sim_world))?;
    if !h.has(SaveFeature::ContinentRegions) {
        return Ok(());
    }
    read(h.load_part(WorldPart::ContinentRegions, false, sim_world))?;
    if !h.has(SaveFeature::ResourceState) {
        return Ok(());
    }
    read(h.load_part(WorldPart::ResourceState, false, sim_world))?;
    if !h.has(SaveFeature::PlayerUnitOrder) {
        return Ok(());
    }
    read(OrderSection::Players.load(h, sim_world))?;
    if !h.has(SaveFeature::PathSearches) {
        return Ok(());
    }
    read(h.load_part(WorldPart::PathSearches, false, sim_world))?;
    if h.has(SaveFeature::ActiveGroups) {
        read(h.load_part(WorldPart::ActiveGroups, false, sim_world))?;
    }
    if h.has(SaveFeature::GraphSearches) {
        read(h.load_part(WorldPart::GraphSearches, false, sim_world))?;
    }
    if h.has(SaveFeature::TechAllowed) {
        read(h.load_part(WorldPart::TechAllowed, false, sim_world))?;
    }
    if h.has(SaveFeature::PlayerRules) {
        let improved_stats = h.has(SaveFeature::ImprovedStats);
        let rows = PlayerRules::load(h, improved_stats)?;
        h.after_load(Pending::PlayerRules(rows), sim_world);
    }
    if h.has(SaveFeature::SharedFormations) {
        let state = SharedFormations::load(h)?;
        h.after_load(Pending::SharedFormations(state), sim_world);
    }
    if h.has(SaveFeature::Mods) {
        let layers = h.has(SaveFeature::TextureLayers);
        let state = crate::mods::SavedMods::load(h, layers)?;
        h.after_load(Pending::Mods(state), sim_world);
    }
    if h.has(SaveFeature::SharedMessages) {
        let state = SavedMessages::load(h)?;
        h.after_load(Pending::SharedMessages(state), sim_world);
    }
    if h.has(SaveFeature::TileTypes) {
        read(h.load_part(WorldPart::TileTypes, false, sim_world))?;
    }
    Ok(())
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

/// The units of a saved chain: each once, in nondecreasing X order.
fn checked_chain(saved: &[u32], lookup: impl Fn(u32) -> Option<(UnitHandle, i32)>) -> Option<Vec<UnitHandle>> {
    let mut last_x = i32::MIN;
    let mut units = Vec::with_capacity(saved.len());
    let mut seen = std::collections::BTreeSet::new();
    for &id in saved {
        let (unit, x) = lookup(id)?;
        if x < last_x || !seen.insert(unit) {
            return None;
        }
        last_x = x;
        units.push(unit);
    }
    Some(units)
}

/// Validate against the loading world's own player buckets. No links change
/// until every saved ID resolves to another placed unit in nondecreasing X order.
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

#[cfg(test)]
#[path = "world_save_tests.rs"]
mod tests;
