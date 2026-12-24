//! Access player-owned records without holding a borrow across a load or callback.
use super::*;
use crate::ids::{ClassId, HerdHandle, PlayerHandle};
use crate::units::player::PlayerQuery;
#[cfg(not(test))]
use crate::units::player_native::PlayerMutation;

struct StandInUpgrade;
impl PlayerMutation for StandInUpgrade {
    type Output = Option<crate::ids::StatsHandle>;
    fn apply_in(self, w: &mut crate::World) -> Option<crate::ids::StatsHandle> {
        let class = first_class(|index| {
            let slot = upgrades::SlotAt(index).read(w, None);
            (index < slot.count).then_some(slot.handle)
        });
        let id = class.and_then(|h| w.unit_classes().id_of_handle(h))?;
        crate::units::uc_rest::create_upgrade(w, id)
    }
}
use crate::units::{patrol_group, player_lists::*, player_save_members as members, player_upgrades as upgrades};

/// Select the slot and apply its record together. A hole in the save
/// consumes one stand-in record to keep the following fields aligned.
struct UpgradeRecord<'f> {
    player: PlayerHandle,
    index: usize,
    file: SaveFile<'f>,
    transfer: UpgradeTransfer,
}

#[derive(Clone, Copy)]
enum UpgradeTransfer {
    Save,
    Load { stand_in: Option<crate::ids::StatsHandle> },
}

impl PlayerMutation for UpgradeRecord<'_> {
    type Output = i32;
    fn apply_in(self, world: &mut crate::World) -> i32 {
        use crate::units::improvement;
        let loading = matches!(self.transfer, UpgradeTransfer::Load { .. });
        let slot = if loading {
            upgrades::SlotAt(self.index).read(world, Some(self.player)).upgrade
        } else {
            world.player_by_handle(self.player).and_then(|p| p.objects.upgrades.get(self.index)).copied().flatten()
        };
        let mut transfer = |id: Option<crate::ids::StatsHandle>| {
            let Some((upgrade, table, data)) = world.upgrade_with_data_mut(id) else { return OK };
            let classes = upgrade.linked_classes(table);
            let mut record = improvement::Record { upgrade, data, file: &mut *self.file.file, classes };
            if loading {
                improvement::upgrade_load(&mut record, self.file.major, self.file.minor)
            } else {
                improvement::upgrade_save(&mut record)
            }
        };
        match self.transfer {
            UpgradeTransfer::Load { stand_in } => read_upgrade(slot, stand_in, transfer),
            UpgradeTransfer::Save => transfer(slot),
        }
    }
}

impl<'f> PlayerFile<'f> {
    pub fn new(player: PlayerHandle, file: SaveFile<'f>) -> Self {
        Self { owner: (), player, file, dummy: None, queued: None }
    }

    /// The save's file and version, for a part that is not a player's record.
    pub fn file(&mut self) -> SaveFile<'_> {
        self.file.reborrow()
    }

    pub fn take_stand_in(&mut self) -> Option<crate::ids::StatsHandle> {
        self.dummy.take()
    }

    /// Resolve records again after each nested transfer. Keep only the detached
    /// queue and stand-in upgrade between sections, never a player reference.
    pub fn section<R>(
        &mut self,
        world: &mut crate::World,
        commit: QueueCommit,
        phase: impl FnOnce(&mut ArchiveRecords<'_>, &mut EeUnitsPlayerSaved) -> R,
    ) -> R {
        record_section(world, self.player, &mut self.queued, commit, |world, saved, queue| {
            let mut records = PlayerFile {
                owner: world,
                queued: queue,
                player: self.player,
                file: self.file.reborrow(),
                dummy: self.dummy,
            };
            let result = phase(&mut records, saved);
            self.dummy = records.dummy;
            result
        })
    }
}

impl ArchiveRecords<'_> {
    pub fn publish_route(
        &mut self,
        route: patrol_group::RestoredRoute,
    ) -> Result<(), (crate::ids::PatrolGroupId, ee_base::fs::Error)> {
        route.publish(self.owner, self.player)
    }
}

impl PlayerRecords for PlayerFile<'_, &mut crate::World, &mut EeUnitsQueued> {
    type Herd = crate::cp::herd_game::HerdArchive;
    fn herd_snapshot(&mut self, index: u32, replacement: Option<HerdHandle>) -> Self::Herd {
        let lists = self
            .owner
            .player_by_handle_mut(self.player)
            .and_then(|p| p.lists.as_deref_mut())
            .expect("live player for mLists");
        let handle = lists.herds.get_mut(index as usize).and_then(|slot| {
            if let Some(herd) = replacement {
                *slot = Some(herd);
            }
            *slot
        });
        use crate::cp::herd_game::HerdArchive;
        if replacement.is_some() {
            HerdArchive::Load(Box::new(crate::astar::objects::HerdSnapshot::archive(self.owner, handle)))
        } else {
            HerdArchive::Save(Box::new(crate::cp::herd::SavedHerd::read(self.owner, handle)))
        }
    }
    type Tree = crate::ids::TechTreeId;
    fn tech_header(&mut self) -> (u32, Option<Self::Tree>) {
        SavedTree.read(self.owner, Some(self.player))
    }
    fn before_delete(&mut self, goal_counter: Option<u32>) -> Option<Self::Tree> {
        ArchiveTree::BeforeDelete { player: self.player, goal_counter }.resolve(self.owner)
    }
    fn clear_tech(&mut self) {
        if let Some(pl) = self.owner.player_by_handle_mut(self.player) {
            pl.objects.technologies = None;
        }
    }
    fn create_tech(&mut self) -> Self::Tree {
        crate::units::player_body::game::CreateTechTree(self.player).apply_in(self.owner)
    }
    fn load_copied_tech(&mut self) -> i32 {
        let tree = ArchiveTree::AfterCopy { player: self.player }.resolve(self.owner).expect("loaded player tree");
        crate::tech::nodes::load_player_tree_in(self.owner, tree, self.file.file, (self.file.major, self.file.minor))
    }
    fn save_tech(&mut self, tree: Self::Tree) -> i32 {
        crate::tech::nodes::save_player_tree_in(self.owner, tree, self.file.file)
    }
    fn begin_upgrades(&mut self, _line: u32) -> bool {
        self.dummy = StandInUpgrade.apply_in(self.owner);
        self.dummy.is_some()
    }
    fn load_active(&mut self) -> i32 {
        members::transfer(self.owner, self.player, self.file.reborrow(), members::Section::Active, false)
    }
    fn save_active(&mut self) -> i32 {
        members::transfer(self.owner, self.player, self.file.reborrow(), members::Section::Active, true)
    }
    fn load_group(&mut self, index: u32) -> i32 {
        members::transfer(self.owner, self.player, self.file.reborrow(), members::Section::Group(index), false)
    }
    fn save_group(&mut self, index: u32) -> i32 {
        members::transfer(self.owner, self.player, self.file.reborrow(), members::Section::Group(index), true)
    }
    fn load_saved_groups(&mut self) -> i32 {
        members::transfer(self.owner, self.player, self.file.reborrow(), members::Section::Statistics, false)
    }
    fn save_saved_groups(&mut self) -> i32 {
        members::transfer(self.owner, self.player, self.file.reborrow(), members::Section::Statistics, true)
    }
    fn load_air(&mut self, index: u32) -> i32 {
        members::transfer(self.owner, self.player, self.file.reborrow(), members::Section::Air(index), false)
    }
    fn save_air(&mut self, index: u32) -> i32 {
        members::transfer(self.owner, self.player, self.file.reborrow(), members::Section::Air(index), true)
    }
    fn load_civ(&mut self) -> i32 {
        members::transfer(self.owner, self.player, self.file.reborrow(), members::Section::Civilization, false)
    }
    fn save_civ(&mut self) -> i32 {
        members::transfer(self.owner, self.player, self.file.reborrow(), members::Section::Civilization, true)
    }
    fn load_civfile(&mut self) -> i32 {
        members::transfer(self.owner, self.player, self.file.reborrow(), members::Section::CivilizationFile, false)
    }
    fn save_civfile(&mut self) -> i32 {
        members::transfer(self.owner, self.player, self.file.reborrow(), members::Section::CivilizationFile, true)
    }
    fn load_events(&mut self) -> i32 {
        members::transfer(self.owner, self.player, self.file.reborrow(), members::Section::Events, false)
    }
    fn save_events(&mut self) -> i32 {
        members::transfer(self.owner, self.player, self.file.reborrow(), members::Section::Events, true)
    }
    fn load_offmap(&mut self, _index: u32, record: &mut EeUnitsOffMapInfo) -> i32 {
        off_map_load(record, self.file.file)
    }
    fn save_offmap(&mut self, record: EeUnitsOffMapInfo, id: u32) -> i32 {
        off_map_save_id(&record, id, self.file.file)
    }
    fn load_upgrade(&mut self, index: u32) -> i32 {
        UpgradeRecord {
            player: self.player,
            index: index as usize,
            file: self.file.reborrow(),
            transfer: UpgradeTransfer::Load { stand_in: self.dummy },
        }
        .apply_in(self.owner)
    }
    fn upgrade_indices(&mut self) -> Vec<u32> {
        self.owner
            .player_by_handle(self.player)
            .map(|pl| pl.objects.upgrades.iter().enumerate().filter_map(|(i, &slot)| slot.map(|_| i as u32)).collect())
            .unwrap_or_default()
    }
    fn save_upgrade(&mut self, index: u32) -> i32 {
        UpgradeRecord {
            player: self.player,
            index: index as usize,
            file: self.file.reborrow(),
            transfer: UpgradeTransfer::Save,
        }
        .apply_in(self.owner)
    }
    fn store_player_table(&mut self, enemies: [u32; 17], send_chat: [bool; 17]) {
        crate::units::players::load_stances(self.owner, self.player, enemies, send_chat);
    }
    fn clear_patrols(&mut self) {
        let lists = self
            .owner
            .player_by_handle_mut(self.player)
            .and_then(|p| p.lists.as_deref_mut())
            .expect("live player lists");
        lists.patrols.clear();
    }
    fn take_wonders(&mut self) -> WonderReleases {
        WonderReleases::take(self.owner, self.player)
    }
    fn forget_wonders(&mut self) {
        let lists = self
            .owner
            .player_by_handle_mut(self.player)
            .and_then(|p| p.lists.as_deref_mut())
            .expect("live player lists");
        lists.wonders.clear();
    }
    fn patrols(&mut self) -> Vec<PatrolSave> {
        SavedPatrols.read(self.owner, Some(self.player))
    }
    fn sites_and_herds(&mut self) -> (Vec<u32>, u32) {
        let w = &*self.owner;
        let lists = w.player_by_handle(self.player).and_then(|p| p.lists.as_deref()).expect("live player for mLists");
        let sites = lists.sites.iter().map(|&unit| unit_id_in(w, unit) as u32).collect();
        (sites, lists.herds.len() as u32)
    }
    fn install_sites(&mut self, sites: Vec<i32>, herds: Option<u32>) {
        let w = &mut *self.owner;
        let lists =
            w.player_by_handle_mut(self.player).and_then(|p| p.lists.as_deref_mut()).expect("live player for mLists");
        lists.site_ids.extend(sites.into_iter().map(|id| id as u32));
        if let Some(count) = herds {
            lists.herds.resize(count as usize, None);
        }
    }
    fn offmap_and_wonders(&mut self) -> (Vec<(EeUnitsOffMapInfo, u32)>, Vec<u32>) {
        let w = &*self.owner;
        let lists = w.player_by_handle(self.player).and_then(|p| p.lists.as_deref()).expect("live player for mLists");
        let records = lists
            .off_map
            .iter()
            .map(|&r| {
                let id = r.unit.live().map_or(u32::MAX, |unit| unit_id_in(w, unit) as u32);
                (r, id)
            })
            .collect();
        let wonders = lists.wonders.iter().map(|&unit| unit_id_in(w, unit) as u32).collect();
        (records, wonders)
    }
    fn install_offmap(&mut self, records: Vec<EeUnitsOffMapInfo>, wonders: Vec<i32>) {
        let w = &mut *self.owner;
        let lists =
            w.player_by_handle_mut(self.player).and_then(|p| p.lists.as_deref_mut()).expect("live player for mLists");
        lists.off_map = records;
        lists.wonder_ids.extend(wonders.into_iter().map(|id| id as u32));
    }
    fn load_queue(&mut self, id: u32) -> i32 {
        // The entry of a type no table can have is read past and dropped.
        let class = ClassId::from_record(id as i32);
        let mut first = class.map_or(0.0, |class| self.queued.entry(class).0);
        let status = self.read_float(&mut first);
        let mut dropped = Default::default();
        let entry = class.map_or(&mut dropped, |class| self.queued.entry(class));
        entry.0 = first;
        if status != OK {
            return status;
        }
        load_list(&mut entry.1, self.file.file)
    }
    fn queue_len(&mut self) -> u32 {
        self.queued.map.len() as u32
    }
    fn queue_entry(&mut self, index: u32) -> (u32, f32) {
        let (&id, entry) = self.queued.map.iter().nth(index as usize).expect("queued item");
        (id.raw().into(), entry.0)
    }
    fn save_queue_list(&mut self, index: u32) -> i32 {
        let (_, entry) = self.queued.map.iter().nth(index as usize).expect("queued item");
        save_list(&entry.1, self.file.file)
    }
}
