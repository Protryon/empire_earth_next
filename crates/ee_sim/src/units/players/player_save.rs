//! The player's saved state (`EEPlayer::Load` 0x565cfa, `EEPlayer::Save` 0x569c46): the plain numbers as a record. The
//! game drives the active file and lifecycle operations. The simulation owns the borrowed units, player queues and
//! member records. File primitives still use the original FSFile overloads and read into the previous value for each
//! operation. The original's four load bodies (one per save era: minor < 0xd7, < 0xe1, < 0xe8, later) were the same
//! reads, each later era appending its own; [`load`] is that one sequence with the era's returns.
//!
//! Each contiguous run of file primitives and player-owned records shares a
//! World borrow. Re-read the saved fields after each reentrant member transfer.
//! Diplomacy and chat flags are committed together with the combat table,
//! including the successfully read prefix when a file ends early.
//! Kept quirks: the results the original ignored (the upgrades' count, a real upgrade's load, `RTSPlayer`'s
//! record, the saved groups, the population count, the save's air traffic and per-id writes), `theCount`,
//! `theColumns` and the scratch words carried from one read to the next, the queued improvements' loop that runs
//! on after a failed read, the tribute rows' unsigned bounds. One difference: a count from the file past an
//! array's size (resource caps 7, tributes 10, trade and refunds 5) reads its extra words into a scratch word
//! where the original wrote past the array (every save writes 7, 2 x 5 and 5).

use crate::ids::{ClassId, HerdHandle, PlayerHandle};
use crate::save_versions::{SaveFeature, SaveVersion};
pub use crate::world::player_fields::EeUnitsPlayerSaved;
#[cfg(not(test))]
use ee_base::fs::ResultCode as _;
use ee_data::known;

use crate::units::player::EeUnitsQueued;
#[cfg(not(test))]
use crate::units::player::{load_list, save_list};

/// One operation's values: a number (`long`/`unsigned long`/an id/a count), a float, a bool (0 or 1).
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct EeUnitsPlayerSaveIo {
    pub i: i64,
    pub f: f32,
    pub b: u8,
}

const OK: i32 = 0;
use crate::units::patrol_group::PatrolSave;
use crate::units::player_lists::{EeUnitsOffMapInfo, WonderReleases};
use crate::units::player_objects::EE_UNITS_PLAYER_AIR_TRAFFIC;

/// Slots, points and counter must all belong to the same player archive.
/// An empty list slot is absent. A nonzero but missing handle still emits
/// the default record, matching the original lookup during a partial load.
struct SavedPatrols;
impl crate::units::player::PlayerQuery for SavedPatrols {
    type Output = Vec<PatrolSave>;

    fn read(self, world: &crate::World, player: Option<crate::ids::PlayerHandle>) -> Self::Output {
        let lists = world.player_by_handle(player).and_then(|p| p.lists.as_deref()).expect("live player for mLists");
        lists
            .patrols
            .iter()
            .map(|&id| world.patrol_groups().get(id).map(|g| g.snapshot(world)).unwrap_or_default())
            .collect()
    }
}

/// Snapshot the counter and tree after saving the RTS player. Both header
/// fields and the concrete tree stream use this same borrow.
struct SavedTree;
impl crate::units::player::PlayerQuery for SavedTree {
    type Output = (u32, Option<crate::ids::TechTreeId>);
    fn read(self, world: &crate::World, player: Option<crate::ids::PlayerHandle>) -> Self::Output {
        (world.goal_counter(), world.player_by_handle(player).and_then(|p| p.objects.technologies))
    }
}

/// Resolve the tree at each archive boundary. Delete and copy callbacks
/// may re-enter the simulation, so no tree borrow survives either call.
enum ArchiveTree {
    BeforeDelete { player: PlayerHandle, goal_counter: Option<u32> },
    AfterCopy { player: PlayerHandle },
}

impl ArchiveTree {
    fn resolve(self, world: &mut crate::World) -> Option<crate::ids::TechTreeId> {
        match self {
            Self::BeforeDelete { player, goal_counter } => {
                if let Some(value) = goal_counter {
                    world.goals_mut().set_counter(value);
                }
                world.player_by_handle(player)?.objects.technologies
            }
            Self::AfterCopy { player } => {
                let p = world.player_by_handle(player).expect("loading player");
                let index = p.raw_id() as i32;
                let tree = p.objects.technologies.expect("live tech tree");
                let fields = world.tech_mut().tree_fields_mut(tree);
                fields.player_index = index;
                fields.player = Some(player);
                Some(tree)
            }
        }
    }
}

#[derive(Clone, Copy, PartialEq, Eq)]
pub enum QueueCommit {
    Detached,
    Publish,
}

/// Resolve the staged or installed player anew after each callback. Only the
/// queue is detached for the entire archive. A short read commits its prefix.
fn record_section<R>(
    world: &mut crate::World,
    player: PlayerHandle,
    queued: &mut Option<EeUnitsQueued>,
    commit: QueueCommit,
    phase: impl FnOnce(&mut crate::World, &mut EeUnitsPlayerSaved, &mut EeUnitsQueued) -> R,
) -> R {
    let pl = world.player_by_handle(player);
    let mut saved = pl.map(|p| p.saved).unwrap_or_default();
    let queue = queued.get_or_insert_with(|| pl.map(|p| p.fields.queued.clone()).unwrap_or_default());
    let result = phase(world, &mut saved, queue);
    if let Some(pl) = world.player_by_handle_mut(player) {
        pl.saved = saved;
        if commit == QueueCommit::Publish {
            pl.fields.queued = std::mem::take(queue);
        }
    }
    result
}

/// Operations that may enter other simulation subsystems run between sections.
pub trait PlayerArchive {
    type Technology;
    type HerdSnapshot;
    type Records<'w>: PlayerRecords<Tree = Self::Technology, Herd = Self::HerdSnapshot>;
    fn record_phase<R>(
        &mut self,
        commit: QueueCommit,
        phase: impl FnOnce(&mut Self::Records<'_>, &mut EeUnitsPlayerSaved) -> R,
        sim_world: &mut crate::World,
    ) -> R;
    fn records<R>(
        &mut self,
        phase: impl FnOnce(&mut Self::Records<'_>, &mut EeUnitsPlayerSaved) -> R,
        sim_world: &mut crate::World,
    ) -> R {
        self.record_phase(QueueCommit::Detached, phase, sim_world)
    }
    fn load_rts(&mut self, sim_world: &mut crate::World) -> i32;
    fn save_rts(&mut self, sim_world: &mut crate::World) -> i32;
    fn new_herd(&mut self, sim_world: &mut crate::World) -> HerdHandle;
    fn transfer_herd(&mut self, herd: Self::HerdSnapshot, sim_world: &mut crate::World) -> i32;
    fn missing_upgrade(&mut self, line: u32);
    fn end_upgrades(&mut self, sim_world: &mut crate::World);
    fn delete_tech(&mut self, tree: Self::Technology, sim_world: &mut crate::World);
    fn copy_database(&mut self, tree: Self::Technology, sim_world: &mut crate::World);
    fn load_patrol(&mut self, sim_world: &mut crate::World) -> ee_base::fs::Result<()>;
    fn save_patrol(&mut self, patrol: PatrolSave) -> ee_base::fs::Result<()>;
    fn release_wonders(&mut self, releases: WonderReleases, sim_world: &mut crate::World);
}
/// Only file primitives and borrowed arena operations belong here. Lifecycle
/// callbacks (RTS units, herds, tree replacement and media) require PlayerArchive.
pub trait PlayerRecords: PlayerSaveHost {
    type Herd;
    fn herd_snapshot(&mut self, index: u32, replacement: Option<HerdHandle>) -> Self::Herd;
    type Tree;
    fn tech_header(&mut self) -> (u32, Option<Self::Tree>);
    fn before_delete(&mut self, goal_counter: Option<u32>) -> Option<Self::Tree>;
    fn clear_tech(&mut self);
    fn create_tech(&mut self) -> Self::Tree;
    fn load_copied_tech(&mut self) -> i32;
    fn save_tech(&mut self, tree: Self::Tree) -> i32;
    fn load_active(&mut self) -> i32;
    fn save_active(&mut self) -> i32;
    fn load_group(&mut self, index: u32) -> i32;
    fn save_group(&mut self, index: u32) -> i32;
    fn load_saved_groups(&mut self) -> i32;
    fn save_saved_groups(&mut self) -> i32;
    fn load_air(&mut self, index: u32) -> i32;
    fn save_air(&mut self, index: u32) -> i32;
    fn load_civ(&mut self) -> i32;
    fn save_civ(&mut self) -> i32;
    fn load_civfile(&mut self) -> i32;
    fn save_civfile(&mut self) -> i32;
    fn load_events(&mut self) -> i32;
    fn save_events(&mut self) -> i32;
    fn load_offmap(&mut self, index: u32, record: &mut EeUnitsOffMapInfo) -> i32;
    fn save_offmap(&mut self, record: EeUnitsOffMapInfo, id: u32) -> i32;
    fn begin_upgrades(&mut self, line: u32) -> bool;
    fn load_upgrade(&mut self, index: u32) -> i32;
    fn upgrade_indices(&mut self) -> Vec<u32>;
    fn save_upgrade(&mut self, index: u32) -> i32;
    fn store_player_table(&mut self, enemies: [u32; 17], send_chat: [bool; 17]);
    fn patrols(&mut self) -> Vec<PatrolSave>;
    fn clear_patrols(&mut self);
    fn take_wonders(&mut self) -> WonderReleases;
    fn forget_wonders(&mut self);
    fn sites_and_herds(&mut self) -> (Vec<u32>, u32);
    fn install_sites(&mut self, sites: Vec<i32>, herds: Option<u32>);
    fn offmap_and_wonders(&mut self) -> (Vec<(EeUnitsOffMapInfo, u32)>, Vec<u32>);
    fn install_offmap(&mut self, records: Vec<EeUnitsOffMapInfo>, wonders: Vec<i32>);
    fn load_queue(&mut self, id: u32) -> i32;
    fn queue_len(&mut self) -> u32;
    fn queue_entry(&mut self, index: u32) -> (u32, f32);
    fn save_queue_list(&mut self, index: u32) -> i32;
}

/// The count of a list whose entries have at least a number each. More than the file can hold is an error.
fn read_count(h: &mut (impl PlayerSaveHost + ?Sized), count: &mut u32) -> i32 {
    match h.read_ulong(count) {
        OK if h.remaining_bytes().is_some_and(|remaining| *count as usize > remaining / 4) => 1,
        status => status,
    }
}

/// Only successfully decoded IDs are appended. Never reserve the
/// untrusted count up front when the file might end after one ID.
fn read_ids(h: &mut (impl PlayerSaveHost + ?Sized), count: u32) -> (Vec<i32>, i32) {
    let mut ids = Vec::new();
    for _ in 0..count {
        let mut id = 0;
        let status = h.read_long(&mut id);
        if status != OK {
            return (ids, status);
        }
        ids.push(id);
    }
    (ids, OK)
}

/// Sparse class tables can have gaps at the beginning.
fn first_class(
    mut slot: impl FnMut(usize) -> Option<Option<crate::ids::UnitClassHandle>>,
) -> Option<crate::ids::UnitClassHandle> {
    (0..).map_while(&mut slot).find_map(|class| class)
}

/// Only the substitute upgrade propagates its read error.
fn read_upgrade(
    real: Option<crate::ids::StatsHandle>,
    stand_in: Option<crate::ids::StatsHandle>,
    read: impl FnOnce(Option<crate::ids::StatsHandle>) -> i32,
) -> i32 {
    if real.is_none() {
        return read(stand_in);
    }
    read(real);
    OK
}

pub(super) fn class_fits(details: Option<(ClassId, i32)>, complex: bool) -> bool {
    details.is_some_and(|(ty, flag)| {
        if complex {
            ty == known::unit::PATHPOINT || flag == 1
        } else {
            ty != known::unit::PATHPOINT && flag == 0
        }
    })
}

#[cfg(test)]
trait UnitArchive: PlayerSaveHost {
    fn write_unit(&mut self, unit: &SavedUnit) -> i32;
}

/// File primitives shared by the save readers and writers.
pub trait PlayerSaveHost {
    /// How much of the file is left, where that is known.
    fn remaining_bytes(&self) -> Option<usize> {
        None
    }
    fn read_ulong(&mut self, v: &mut u32) -> i32;
    fn write_ulong(&mut self, v: u32) -> i32;
    fn read_long(&mut self, v: &mut i32) -> i32;
    fn write_long(&mut self, v: i32) -> i32;
    fn read_float(&mut self, v: &mut f32) -> i32;
    fn write_float(&mut self, v: f32) -> i32;
    fn read_bool(&mut self, v: &mut bool) -> i32;
    fn write_bool(&mut self, v: bool) -> i32;
}

/// Each of the four player loaders appended records to the preceding layout.
#[derive(Copy, Clone, PartialEq, Eq)]
enum PlayerLayout {
    Basic,
    OffMap,
    Wonders,
    Economy,
}

impl PlayerLayout {
    fn for_version(version: SaveVersion) -> Self {
        match version {
            v if v < SaveVersion::minor(0xd7) => Self::Basic,
            v if v < SaveVersion::minor(0xe1) => Self::OffMap,
            v if v < SaveVersion::minor(0xe8) => Self::Wonders,
            _ => Self::Economy,
        }
    }

    /// The original assertion line appears in the diagnostics for a missing upgrade.
    fn upgrade_line(self) -> u32 {
        match self {
            Self::Basic => 4282,
            Self::OffMap => 4610,
            Self::Wonders => 4960,
            Self::Economy => 5331,
        }
    }
}

/// Read the player's saved state in the order used by EEPlayer::Load.
pub fn load<H: PlayerArchive>(h: &mut H, version: SaveVersion, sim_world: &mut crate::World) -> i32 {
    let layout = PlayerLayout::for_version(version);
    let verify_line = layout.upgrade_line();
    let mut rows: i32 = 0;
    let mut columns: i32 = 0;
    let mut count: u32 = 0;
    let mut goal_counter: u32 = 0;
    let mut format_version: u32 = 0;
    let mut id: u32 = 0;
    let mut scratch_long: i32 = 0;
    let mut scratch_ulong: u32 = 0;
    let mut result = OK;

    let mut i: u32 = 0;
    let (mut upgrade_result, has_dummy) = h.records(
        |h, s| {
            while i < 10 && result == OK {
                result = h.read_ulong(&mut s.scenario_variables[i as usize]);
                i += 1;
            }
            h.read_ulong(&mut count);
            (h.read_ulong(&mut format_version), h.begin_upgrades(verify_line))
        },
        sim_world,
    );
    if !has_dummy {
        h.missing_upgrade(verify_line);
    }
    // A real upgrade's result is ignored, the stand-in's ends the loop.
    i = 0;
    h.records(
        |h, _| {
            while upgrade_result == OK && i < count {
                upgrade_result = h.read_ulong(&mut id);
                if upgrade_result == OK {
                    upgrade_result = h.load_upgrade(id);
                }
                i += 1;
            }
        },
        sim_world,
    );
    h.end_upgrades(sim_world);
    h.load_rts(sim_world);
    let old = h.records(
        |h, _| {
            let status = h.read_ulong(&mut goal_counter);
            h.before_delete((status == OK).then_some(goal_counter))
        },
        sim_world,
    );
    if let Some(tree) = old {
        h.delete_tech(tree, sim_world);
    }
    // Deletion can replace the player. Clear the current slot even on a short read.
    let tree = h.records(
        |h, _| {
            h.clear_tech();
            let mut present = false;
            result = h.read_bool(&mut present);
            (result == OK && present).then(|| h.create_tech())
        },
        sim_world,
    );
    if result == OK {
        let copied = tree.is_some();
        if let Some(tree) = tree {
            h.copy_database(tree, sim_world);
        }
        let load_patrols = h.records(
            |h, s| {
                if copied {
                    result = h.load_copied_tech();
                    if result != OK {
                        return false;
                    }
                }
                result = h.read_long(&mut s.pop_limit);
                if result == OK {
                    result = h.read_ulong(&mut count);
                }
                if result == OK {
                    i = 0;
                    while i < count && result == OK {
                        result = if i < 7 {
                            h.read_long(&mut s.resource_caps[i as usize])
                        } else {
                            h.read_long(&mut scratch_long)
                        };
                        i += 1;
                    }
                }
                // A short patrol header leaves the existing routes intact.
                if result == OK && h.read_ulong(&mut count) == OK && count > 0 {
                    h.clear_patrols();
                    true
                } else {
                    false
                }
            },
            sim_world,
        );
        if load_patrols {
            for _ in 0..count {
                if h.load_patrol(sim_world).is_err() {
                    break;
                }
            }
        }
    }
    // the original discards these results, even after a failed record
    h.records(
        |h, s| {
            h.load_saved_groups();
            h.read_long(&mut s.population_count);
            result = h.read_long(&mut s.end_of_game_count);

            for (stance, chat) in s.enemies.iter_mut().zip(&mut s.send_chat_message) {
                if result != OK {
                    break;
                }
                result = h.read_ulong(stance);
                if result == OK {
                    result = h.read_bool(chat);
                }
            }
            h.store_player_table(s.enemies, s.send_chat_message);
            if result == OK {
                result = h.read_ulong(&mut count);
            }
            if result == OK && count as usize > EE_UNITS_PLAYER_AIR_TRAFFIC {
                result = 1;
            }
            if result == OK {
                i = 0;
                while i < count && result == OK {
                    result = h.load_air(i);
                    i += 1;
                }
            }
            if result == OK {
                result = h.load_active();
            }
            if result == OK {
                result = h.read_ulong(&mut s.combat_state);
                if result == OK {
                    // the saved num_capitols word, read and dropped
                    result = h.read_ulong(&mut format_version);
                }
                if result == OK {
                    result = h.read_bool(&mut s.shared_los);
                }
                if result == OK {
                    result = h.read_ulong(&mut s.chat_type);
                }
                if result == OK {
                    result = h.load_civ();
                }
            }
            for g in 0..20 {
                if result == OK {
                    result = h.load_group(g);
                }
            }
            if result == OK {
                result = h.load_civfile();
                if result == OK {
                    result = read_count(h, &mut count);
                }
                if result == OK {
                    i = 0;
                    while i < count && result == OK {
                        result = h.read_ulong(&mut id);
                        if result == OK {
                            result = h.load_queue(id);
                        }
                        i += 1;
                    }
                }
                if result == OK {
                    result = h.read_ulong(&mut count);
                }
                if result == OK {
                    // Site IDs and the herd count are consecutive primitives. Commit the
                    // prefix before calling any herd loader, even if a read failed.
                    let (sites, status) = read_ids(h, count);
                    result = status;
                    if result == OK {
                        count = 0;
                        result = read_count(h, &mut count);
                    }
                    h.install_sites(sites, (result == OK).then_some(count));
                }
            }
        },
        sim_world,
    );
    if result == OK {
        for index in 0..count {
            let herd = h.new_herd(sim_world);
            let snapshot = h.records(|h, _| h.herd_snapshot(index, Some(herd)), sim_world);
            result = h.transfer_herd(snapshot, sim_world);
            if result != OK {
                break;
            }
        }
    }
    // Only the first version with wonders clears live wonders. Their release callbacks
    // must see the old queue, including when the final read was truncated.
    let clear_wonders = version == SaveVersion::minor(0xe1);
    let commit = if clear_wonders { QueueCommit::Detached } else { QueueCommit::Publish };
    let mut releases = None;
    let status = h.record_phase(
        commit,
        |h, s| {
            if result == OK {
                result = h.read_long(&mut rows);
                if result == OK {
                    result = h.read_long(&mut columns);
                    // `unsigned long r < long theRows`: the bounds compare unsigned
                    let mut r: u32 = 0;
                    while columns != 0 && r < rows as u32 && result == OK {
                        let mut c: u32 = 0;
                        while c < columns as u32 && result == OK {
                            let at = r.wrapping_mul(5).wrapping_add(c);
                            result = if at < 10 {
                                h.read_ulong(&mut s.tributes[at as usize])
                            } else {
                                h.read_ulong(&mut scratch_ulong)
                            };
                            c += 1;
                        }
                        r = r.wrapping_add(1);
                    }
                }
            }
            if result == OK {
                result = h.read_ulong(&mut s.game_result);
            }
            if result == OK {
                result = h.load_events();
            }
            if result == OK {
                result = h.read_float(&mut s.high_ground_bonus);
            }
            if result == OK {
                result = h.read_float(&mut s.heal_timer);
            }
            if result == OK {
                result = h.read_bool(&mut s.disconnected);
            }
            if result == OK {
                result = h.read_bool(&mut s.civilization_locked);
            }
            if result == OK {
                result = h.read_bool(&mut s.civilization_chosen);
            }
            if result == OK {
                result = h.read_bool(&mut s.civ_upgrades_purchased);
            }
            if layout == PlayerLayout::Basic {
                return result;
            }
            if result == OK {
                count = 0;
                result = h.read_ulong(&mut count);
                if result == OK {
                    // The old loader resized first. The count is the file's, so the records are made as they
                    // are read. A failed load keeps the partially read one, but no default suffix after it.
                    let mut records = Vec::new();
                    for index in 0..count {
                        let mut record = EeUnitsOffMapInfo::default();
                        result = h.load_offmap(index, &mut record);
                        records.push(record);
                        if result != OK {
                            break;
                        }
                    }
                    let mut wonders = Vec::new();
                    if matches!(layout, PlayerLayout::Wonders | PlayerLayout::Economy) && result == OK {
                        count = 0;
                        result = h.read_ulong(&mut count);
                        if result == OK {
                            (wonders, result) = read_ids(h, count);
                        }
                    }
                    h.install_offmap(records, wonders);
                }
            }
            if layout != PlayerLayout::Economy {
                if clear_wonders {
                    releases = Some(h.take_wonders());
                }
                return result;
            }
            if version < SaveVersion::minor(0xe9) {
                s.free_unit_counter = 0;
            } else if result == OK {
                result = h.read_ulong(&mut s.free_unit_counter);
            }
            if result == OK {
                if version >= SaveVersion::minor(0xf1) {
                    i = 0;
                    while i < columns as u32 && result == OK {
                        result = if i < 5 {
                            h.read_long(&mut s.resource_trade[i as usize])
                        } else {
                            h.read_long(&mut scratch_long)
                        };
                        i += 1;
                    }
                }
                if version >= SaveVersion::minor(0xf2) {
                    i = 0;
                    while i < columns as u32 && result == OK {
                        result = if i < 5 {
                            h.read_long(&mut s.insurance_refunds[i as usize])
                        } else {
                            h.read_long(&mut scratch_long)
                        };
                        i += 1;
                    }
                }
                if result == OK && version >= SaveVersion::minor(0xf5) {
                    result = h.read_long(&mut s.num_vital_buildings);
                }
                if result == OK && version >= SaveVersion::minor(0xf6) {
                    result = h.read_ulong(&mut s.free_unit_interval);
                }
            }
            result
        },
        sim_world,
    );
    if let Some(releases) = releases {
        h.release_wonders(releases, sim_world);
        // The second clear discards additions made by reentrant destructors.
        h.record_phase(QueueCommit::Publish, |records, _| records.forget_wonders(), sim_world);
    }
    status
}

/// `EEPlayer::Save`: the player's state; the write status (some writes' errors ignored, as in the original).
pub fn save<H: PlayerArchive>(h: &mut H, version: SaveVersion, sim_world: &mut crate::World) -> i32 {
    h.records(
        |h, saved| {
            for value in saved.scenario_variables {
                if h.write_ulong(value) != OK {
                    break;
                }
            }
            let upgrades = h.upgrade_indices();
            h.write_ulong(upgrades.len() as u32);
            let mut result = h.write_ulong(0x10);
            for index in upgrades {
                if result != OK {
                    break;
                }
                result = h.write_ulong(index);
                if result == OK {
                    result = h.save_upgrade(index);
                }
            }
        },
        sim_world,
    );
    h.save_rts(sim_world);
    let (mut result, patrols) = h.records(
        |h, saved| {
            let (goal_counter, tree) = h.tech_header();
            let mut result = h.write_ulong(goal_counter);
            if result == OK {
                result = h.write_bool(tree.is_some());
            }
            if result == OK {
                if let Some(tree) = tree {
                    result = h.save_tech(tree);
                }
            }
            if result != OK {
                return (result, Vec::new());
            }
            result = h.write_long(saved.pop_limit);
            if result == OK {
                result = h.write_ulong(7);
            }
            for cap in saved.resource_caps {
                if result != OK {
                    break;
                }
                result = h.write_long(cap);
            }
            if result != OK {
                return (result, Vec::new());
            }
            let mut patrols = h.patrols();
            if !version.has(SaveFeature::LiveState) {
                // Before 0.254, omit town routes and emit ordinary routes backwards.
                patrols.retain(|route| !route.fields.is_town_patrol);
                patrols.reverse();
            }
            result = h.write_ulong(patrols.len() as u32);
            (result, patrols)
        },
        sim_world,
    );
    for patrol in patrols {
        if result != OK {
            break;
        }
        // the route's result joins the stream's status numbers
        result = h.save_patrol(patrol).err().map_or(OK, ee_base::fs::Error::code);
    }
    let (herds, first) = h.records(
        |h, saved| {
            h.save_saved_groups();

            h.write_long(saved.population_count);
            h.write_long(saved.end_of_game_count);
            for e in 0..17 {
                h.write_ulong(saved.enemies[e]);
                h.write_bool(saved.send_chat_message[e]);
            }
            result = h.write_ulong(EE_UNITS_PLAYER_AIR_TRAFFIC as u32);
            let mut i = 0;
            while i < EE_UNITS_PLAYER_AIR_TRAFFIC as u32 && result == OK {
                result = h.save_air(i);
                i += 1;
            }
            if result == OK {
                result = h.save_active();
            }
            if result == OK {
                result = h.write_ulong(saved.combat_state);
            }
            if result == OK {
                result = h.write_long(saved.num_capitols);
            }
            if result == OK {
                result = h.write_bool(saved.shared_los);
            }
            if result == OK {
                result = h.write_ulong(saved.chat_type);
            }
            if result == OK {
                result = h.save_civ();
            }
            for g in 0..20 {
                if result == OK {
                    result = h.save_group(g);
                }
            }
            if result == OK {
                result = h.save_civfile();
            }
            if result == OK {
                let size = h.queue_len();
                result = h.write_ulong(size);
                if result == OK {
                    for k in 0..size {
                        let (id, value) = h.queue_entry(k);
                        result = h.write_ulong(id);
                        if result != OK {
                            continue;
                        }
                        result = h.write_float(value);
                        if result == OK {
                            result = h.save_queue_list(k);
                        }
                    }
                }
            }
            if result == OK {
                let (sites, herds) = h.sites_and_herds();
                result = h.write_ulong(sites.len() as u32);
                if result == OK {
                    // Every site ID is written. Only the last result survives.
                    for id in sites {
                        result = h.write_ulong(id);
                    }
                }
                if result == OK {
                    result = h.write_ulong(herds);
                }
                // Read the first herd before releasing the roster. Each transfer can
                // replace later entries, so resolve those only after the callback.
                let first = (result == OK && herds > 0).then(|| h.herd_snapshot(0, None));
                (herds, first)
            } else {
                (0, None)
            }
        },
        sim_world,
    );
    if result != OK {
        return result;
    }
    if let Some(first) = first {
        result = h.transfer_herd(first, sim_world);
        for index in 1..herds {
            if result != OK {
                break;
            }
            let snapshot = h.records(|h, _| h.herd_snapshot(index, None), sim_world);
            result = h.transfer_herd(snapshot, sim_world);
        }
    }
    h.records(
        |h, saved| {
            if result == OK {
                result = h.write_ulong(2);
            }
            if result == OK {
                result = h.write_ulong(5);
                if result == OK {
                    for tribute in saved.tributes {
                        result = h.write_ulong(tribute);
                        if result != OK {
                            return result;
                        }
                    }
                    result = h.write_ulong(saved.game_result);
                }
            }
            if result == OK {
                result = h.save_events();
            }
            if result != OK {
                return result;
            }

            result = h.write_float(saved.high_ground_bonus);
            if result == OK {
                result = h.write_float(saved.heal_timer);
            }
            if result == OK {
                result = h.write_bool(saved.disconnected);
            }
            if result == OK {
                result = h.write_bool(saved.civilization_locked);
            }
            if result == OK {
                result = h.write_bool(saved.civilization_chosen);
            }
            if result == OK {
                result = h.write_bool(saved.civ_upgrades_purchased);
            }
            if result == OK {
                let (records, wonders) = h.offmap_and_wonders();
                result = h.write_ulong(records.len() as u32);
                for (record, id) in records {
                    if result != OK {
                        break;
                    }
                    result = h.save_offmap(record, id);
                }
                if result == OK {
                    result = h.write_ulong(wonders.len() as u32);
                }
                for id in wonders {
                    if result != OK {
                        break;
                    }
                    result = h.write_ulong(id);
                }
            }
            if result == OK {
                result = h.write_ulong(saved.free_unit_counter);
            }
            if result == OK {
                let mut k = 0;
                while k < 5 && result == OK {
                    result = h.write_long(saved.resource_trade[k]);
                    k += 1;
                }
            }
            if result == OK {
                let mut k = 0;
                while k < 5 && result == OK {
                    result = h.write_long(saved.insurance_refunds[k]);
                    k += 1;
                }
            }
            if result == OK {
                result = h.write_long(saved.num_vital_buildings);
            }
            if result == OK {
                result = h.write_ulong(saved.free_unit_interval);
            }
            result
        },
        sim_world,
    )
}

/// The unit selected during the bucket walk, including the class fields
/// needed to emit its header and the matching record before the nested save.
pub(super) struct SavedUnit {
    pub(super) snapshot: Box<super::unit_save::UnitSnapshot>,
    pub handle: crate::ids::UnitHandle,
    unit_type: ClassId,
    complex: bool,
}

impl SavedUnit {
    pub(super) fn read(world: &crate::World, handle: crate::ids::UnitHandle) -> Self {
        let u = world.units().get_by_handle(handle).expect("saved unit");
        let class = u.unit.unit_class.and_then(|id| world.class(id)).expect("saved unit class");
        Self {
            handle,
            snapshot: Box::new(super::unit_save::UnitSnapshot::capture(u)),
            unit_type: class.fields.unit_type,
            complex: u.unit.complex_unit.is_some(),
        }
    }
}

/// `EEPlayer::SaveUnit`: the type, whether it is saved (not a path point before 0.254's live state), whether it is
/// complex, then the unit's own save.
fn save_unit_header(
    h: &mut (impl PlayerSaveHost + ?Sized),
    unit: &SavedUnit,
    version: SaveVersion,
) -> Result<bool, i32> {
    let result = h.write_ulong(unit.unit_type.raw().into());
    if result != OK {
        return Err(result);
    }
    let saved = unit.unit_type != known::unit::PATHPOINT || version.has(SaveFeature::LiveState);
    let mut result = h.write_bool(saved);
    // The complex flag overwrites the previous result for a saved unit.
    if saved {
        result = h.write_bool(unit.complex);
    }
    if result == OK {
        Ok(saved)
    } else {
        Err(result)
    }
}

#[cfg(test)]
fn save_unit<H: UnitArchive + ?Sized>(h: &mut H, unit: &SavedUnit, version: SaveVersion) -> i32 {
    match save_unit_header(h, unit, version) {
        Ok(true) => h.write_unit(unit),
        Ok(false) => OK,
        Err(result) => result,
    }
}

/// The active saved game's file and version.
pub struct SaveFile<'f> {
    pub source: crate::save_versions::LoadSource,
    pub file: &'f mut ee_base::fs::GameFile,
    pub version: SaveVersion,
}

impl SaveFile<'_> {
    /// The same file and version for a part of the save.
    pub fn reborrow(&mut self) -> SaveFile<'_> {
        SaveFile { source: self.source, file: self.file, version: self.version }
    }
}

#[cfg(not(test))]
pub struct PlayerFile<'f, W = (), Q = Option<EeUnitsQueued>> {
    owner: W,
    queued: Q,
    player: PlayerHandle,
    file: SaveFile<'f>,
    dummy: Option<crate::ids::StatsHandle>,
}

/// A section cannot outlive its world borrow or its archive's detached queue.
#[cfg(not(test))]
pub type ArchiveRecords<'a> = PlayerFile<'a, &'a mut crate::World, &'a mut EeUnitsQueued>;

#[cfg(not(test))]
impl<W, Q> PlayerSaveHost for PlayerFile<'_, W, Q> {
    fn remaining_bytes(&self) -> Option<usize> {
        crate::units::save_prim::SaveIo::remaining_bytes(self.file.file)
    }
    fn read_ulong(&mut self, v: &mut u32) -> i32 {
        crate::units::save_prim::SaveIo::read_ulong(self.file.file, v).code()
    }
    fn write_ulong(&mut self, v: u32) -> i32 {
        crate::units::save_prim::SaveIo::write_ulong(self.file.file, v).code()
    }
    fn read_long(&mut self, v: &mut i32) -> i32 {
        crate::units::save_prim::SaveIo::read_long(self.file.file, v).code()
    }
    fn write_long(&mut self, v: i32) -> i32 {
        crate::units::save_prim::SaveIo::write_long(self.file.file, v).code()
    }
    fn read_float(&mut self, v: &mut f32) -> i32 {
        crate::units::save_prim::SaveIo::read_float(self.file.file, v).code()
    }
    fn write_float(&mut self, v: f32) -> i32 {
        crate::units::save_prim::SaveIo::write_float(self.file.file, v).code()
    }
    fn read_bool(&mut self, v: &mut bool) -> i32 {
        crate::units::save_prim::SaveIo::read_bool(self.file.file, v).code()
    }
    fn write_bool(&mut self, v: bool) -> i32 {
        crate::units::save_prim::SaveIo::write_bool(self.file.file, v).code()
    }
}
#[cfg(not(test))]
#[path = "player_archive.rs"]
mod archive;
#[cfg(not(test))]
pub(super) fn write_unit_header(player: PlayerHandle, file: SaveFile<'_>, unit: &SavedUnit) -> Result<bool, i32> {
    let version = file.version;
    save_unit_header(&mut PlayerFile::new(player, file), unit, version)
}

#[cfg(test)]
#[path = "player_save_tests.rs"]
mod tests;
