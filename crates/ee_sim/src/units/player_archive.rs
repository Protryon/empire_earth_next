//! Access player-owned records without holding a borrow across a load or callback.
use super::*;
use crate::units::player::PlayerQuery;
#[cfg(not(test))]
use crate::units::player_native::PlayerMutation;

struct StandInUpgrade;
impl PlayerMutation for StandInUpgrade {
    type Output = u64;
    fn apply_in(self, w: &mut crate::World) -> u64 {
        let class = first_class(|index| {
            let slot = upgrades::SlotAt(index).read(w, 0);
            (index < slot.count).then_some(slot.handle)
        });
        let Some(id) = class.and_then(|h| w.unit_classes().id_of_handle(h)) else { return 0 };
        crate::units::uc_rest::create_upgrade(w, id)
    }
}
use crate::tech::tree_objects as tree;
use crate::units::{
    patrol_group, player_lists::*, player_save_members as members, player_upgrades as upgrades, upgrade_media,
};

/// Select the slot and apply its record together. A hole in the save
/// consumes one stand-in record to keep the following fields aligned.
struct UpgradeRecord {
    player: u64,
    index: usize,
    file: SaveFile,
    stand_in: Option<u64>,
}

impl PlayerMutation for UpgradeRecord {
    type Output = i32;
    fn apply_in(self, world: &mut crate::World) -> i32 {
        use crate::units::improvement;
        let slot = if self.stand_in.is_some() {
            upgrades::SlotAt(self.index).read(world, self.player).upgrade
        } else {
            world.player_by_handle(self.player).and_then(|p| p.objects.upgrades.get(self.index)).copied().unwrap_or(0)
        };
        let mut transfer = |id| {
            let Some((upgrade, table, data)) = world.upgrade_with_data_mut(id) else { return OK };
            let classes = upgrade.linked_classes(table);
            let mut record = improvement::Record { upgrade, data, file: SaveCtx(self.file.file), classes };
            if self.stand_in.is_some() {
                improvement::upgrade_load(&mut record, self.file.major, self.file.minor)
            } else {
                improvement::upgrade_save(&mut record)
            }
        };
        match self.stand_in {
            Some(dummy) => read_upgrade(slot, dummy, transfer),
            None => transfer(slot),
        }
    }
}

impl PlayerFile<&dyn crate::world::game_hooks::GameWorld> {
    fn herd(&self, index: u32, save: bool) -> i32 {
        use crate::cp::herd_game;
        let index = index as usize;
        let capture = |w: &crate::World| {
            let lists =
                w.player_by_handle(self.player).and_then(|p| p.lists.as_deref()).expect("live player for mLists");
            let handle = lists[PlayerList::Herds].get(index).copied().unwrap_or(0);
            crate::astar::objects::HerdSnapshot::archive(w, handle)
        };
        let snapshot = if save {
            self.owner.inspect(capture)
        } else {
            let herd = herd_game::new_default(self.owner);
            self.owner.update(|w| {
                let lists = w
                    .player_by_handle_mut(self.player)
                    .and_then(|p| p.lists.as_deref_mut())
                    .expect("live player for mLists");
                if let Some(slot) = lists[PlayerList::Herds].get_mut(index) {
                    *slot = herd;
                }
                capture(w)
            })
        };
        herd_game::transfer(self.owner, snapshot, self.file.major, self.file.minor, SaveCtx(self.file.file), save)
    }
}
impl PlayerArchive for PlayerFile<&dyn crate::world::game_hooks::GameWorld> {
    type Records<'w> = PlayerFile<&'w mut crate::World, &'w mut EeUnitsQueued>;
    fn records<R>(&mut self, phase: impl FnOnce(&mut Self::Records<'_>, &mut EeUnitsPlayerSaved) -> R) -> R {
        self.owner.update(|world| {
            record_section(world, self.player, &mut self.queued, |world, saved, queue| {
                let mut records = PlayerFile {
                    owner: world,
                    queued: queue,
                    player: self.player,
                    file: self.file,
                    dummy: self.dummy,
                    unit: 0,
                };
                let result = phase(&mut records, saved);
                self.dummy = records.dummy;
                result
            })
        })
    }
    fn load_rts(&mut self) -> i32 {
        members::transfer_external(self.owner, self.player, self.file, members::External::Rts, false)
    }
    fn save_rts(&mut self) -> i32 {
        members::transfer_external(self.owner, self.player, self.file, members::External::Rts, true)
    }
    fn load_active(&mut self) -> i32 {
        members::transfer_external(self.owner, self.player, self.file, members::External::Active, false)
    }
    fn save_active(&mut self) -> i32 {
        members::transfer_external(self.owner, self.player, self.file, members::External::Active, true)
    }
    fn load_group(&mut self, index: u32) -> i32 {
        members::transfer_external(self.owner, self.player, self.file, members::External::Group(index), false)
    }
    fn save_group(&mut self, index: u32) -> i32 {
        members::transfer_external(self.owner, self.player, self.file, members::External::Group(index), true)
    }
    fn load_herd(&mut self, index: u32) -> i32 {
        self.herd(index, false)
    }
    fn save_herd(&mut self, index: u32) -> i32 {
        self.herd(index, true)
    }
    fn missing_upgrade(&mut self, line: u32) {
        verify(line);
    }
    fn end_upgrades(&mut self) {
        if self.dummy != 0 {
            upgrade_media::game::destroy_upgrade(self.owner, self.dummy);
        }
        self.dummy = 0;
    }
    type Technology = crate::ids::TechTreeId;
    fn tech_header(&mut self) -> (u32, Option<Self::Technology>) {
        self.owner.inspect(|w| SavedTree.read(w, self.player))
    }
    fn reset_tech(&mut self, goal_counter: Option<u32>) {
        let old = self.owner.update(|w| ArchiveTree::BeforeDelete { player: self.player, goal_counter }.resolve(w));
        if let Some(id) = old {
            tree::delete_tree_in(self.owner, id);
        }
        self.owner.update(|w| {
            if let Some(pl) = w.player_by_handle_mut(self.player) {
                pl.objects.mTechnologies = None
            }
        });
    }
    fn load_tech(&mut self) -> i32 {
        let id = self.owner.update(|w| crate::units::player_body::game::CreateTechTree(self.player).apply_in(w));
        tree::copy_database_in(self.owner, id);
        let loaded = self.owner.update(|w| ArchiveTree::AfterCopy { player: self.player }.resolve(w));
        crate::tech::nodes::load_player_tree_in(
            self.owner,
            loaded.expect("loaded player tree"),
            SaveCtx(self.file.file),
            (self.file.major, self.file.minor),
        )
    }
    fn save_tech(&mut self, id: Self::Technology) -> i32 {
        crate::tech::nodes::save_player_tree_in(self.owner, id, SaveCtx(self.file.file))
    }
    fn clear_patrols(&mut self) {
        player_op_in(self.owner, self.player, PlayerList::Patrols, ListOp::Clear(false));
    }
    fn load_patrol(&mut self) -> i32 {
        let (g, result) = patrol_group::game_load(self.owner, self.file.major, self.file.minor, self.file.file as u64);
        finish_patrol(
            result,
            || {
                player_op_in(self.owner, self.player, PlayerList::Patrols, ListOp::Add(g));
            },
            || patrol_group::game_dereference(self.owner, g),
        )
    }
    fn save_patrol(&mut self, patrol: PatrolSave) -> i32 {
        patrol_group::game_save(self.owner, patrol, self.file.major, self.file.minor, self.file.file as u64)
    }
    fn clear_wonders(&mut self) {
        player_op_in(self.owner, self.player, PlayerList::Wonders, ListOp::Clear(true));
        player_op_in(self.owner, self.player, PlayerList::Wonders, ListOp::Clear(false));
    }
}
impl PlayerRecords for PlayerFile<&mut crate::World, &mut EeUnitsQueued> {
    fn begin_upgrades(&mut self, _line: u32) -> bool {
        self.dummy = StandInUpgrade.apply_in(self.owner);
        self.dummy != 0
    }
    fn load_saved_groups(&mut self) -> i32 {
        members::transfer(self.owner, self.player, self.file, members::Section::Statistics, false)
    }
    fn save_saved_groups(&mut self) -> i32 {
        members::transfer(self.owner, self.player, self.file, members::Section::Statistics, true)
    }
    fn load_air(&mut self, index: u32) -> i32 {
        members::transfer(self.owner, self.player, self.file, members::Section::Air(index), false)
    }
    fn save_air(&mut self, index: u32) -> i32 {
        members::transfer(self.owner, self.player, self.file, members::Section::Air(index), true)
    }
    fn load_civ(&mut self) -> i32 {
        members::transfer(self.owner, self.player, self.file, members::Section::Civilization, false)
    }
    fn save_civ(&mut self) -> i32 {
        members::transfer(self.owner, self.player, self.file, members::Section::Civilization, true)
    }
    fn load_civfile(&mut self) -> i32 {
        members::transfer(self.owner, self.player, self.file, members::Section::CivilizationFile, false)
    }
    fn save_civfile(&mut self) -> i32 {
        members::transfer(self.owner, self.player, self.file, members::Section::CivilizationFile, true)
    }
    fn load_events(&mut self) -> i32 {
        members::transfer(self.owner, self.player, self.file, members::Section::Events, false)
    }
    fn save_events(&mut self) -> i32 {
        members::transfer(self.owner, self.player, self.file, members::Section::Events, true)
    }
    fn load_offmap(&mut self, _index: u32, record: &mut EeUnitsOffMapInfo) -> i32 {
        off_map_load(record, &mut SaveCtx(self.file.file))
    }
    fn save_offmap(&mut self, record: EeUnitsOffMapInfo, id: u32) -> i32 {
        off_map_save_id(&record, id, &mut SaveCtx(self.file.file))
    }
    fn load_upgrade(&mut self, index: u32) -> i32 {
        UpgradeRecord { player: self.player, index: index as usize, file: self.file, stand_in: Some(self.dummy) }
            .apply_in(self.owner)
    }
    fn upgrade_indices(&mut self) -> Vec<u32> {
        self.owner
            .player_by_handle(self.player)
            .map(|pl| {
                pl.objects
                    .upgrades
                    .iter()
                    .enumerate()
                    .filter_map(|(i, &slot)| (slot != 0).then_some(i as u32))
                    .collect()
            })
            .unwrap_or_default()
    }
    fn save_upgrade(&mut self, index: u32) -> i32 {
        UpgradeRecord { player: self.player, index: index as usize, file: self.file, stand_in: None }
            .apply_in(self.owner)
    }
    fn store_player_table(&mut self, enemies: [u32; 17], send_chat: [bool; 17]) {
        crate::units::players::load_stances(self.owner, self.player, enemies, send_chat);
    }
    fn patrols(&mut self) -> Vec<PatrolSave> {
        SavedPatrols.read(self.owner, self.player)
    }
    fn sites_and_herds(&mut self) -> (Vec<u32>, u32) {
        let w = &*self.owner;
        let lists = w.player_by_handle(self.player).and_then(|p| p.lists.as_deref()).expect("live player for mLists");
        let sites = lists[PlayerList::Sites].iter().map(|&unit| unit_id_in(w, unit) as u32).collect();
        (sites, lists[PlayerList::Herds].len() as u32)
    }
    fn install_sites(&mut self, sites: Vec<i32>, herds: Option<u32>) {
        let w = &mut *self.owner;
        let lists =
            w.player_by_handle_mut(self.player).and_then(|p| p.lists.as_deref_mut()).expect("live player for mLists");
        lists[PlayerList::SiteIds].extend(sites.into_iter().map(|id| id as u64));
        if let Some(count) = herds {
            lists[PlayerList::Herds].resize(count as usize, 0);
        }
    }
    fn offmap_and_wonders(&mut self) -> (Vec<(EeUnitsOffMapInfo, u32)>, Vec<u32>) {
        let w = &*self.owner;
        let lists = w.player_by_handle(self.player).and_then(|p| p.lists.as_deref()).expect("live player for mLists");
        let records = lists
            .off_map
            .iter()
            .map(|&r| {
                let id = if r.mUnit.is_null() { u32::MAX } else { unit_id_in(w, r.mUnit.raw() as u64) as u32 };
                (r, id)
            })
            .collect();
        let wonders = lists[PlayerList::Wonders].iter().map(|&unit| unit_id_in(w, unit) as u32).collect();
        (records, wonders)
    }
    fn install_offmap(&mut self, records: Vec<EeUnitsOffMapInfo>, wonders: Vec<i32>) {
        let w = &mut *self.owner;
        let lists =
            w.player_by_handle_mut(self.player).and_then(|p| p.lists.as_deref_mut()).expect("live player for mLists");
        lists.off_map = records;
        lists[PlayerList::WonderIds].extend(wonders.into_iter().map(|id| id as u64));
    }
    fn load_queue(&mut self, id: u32) -> i32 {
        let file = SaveCtx(self.file.file);
        let mut first = self.queued.entry(id).0;
        let status = self.read_float(&mut first);
        let entry = self.queued.entry(id);
        entry.0 = first;
        if status != OK {
            return status;
        }
        load_list(&mut entry.1, &mut SaveCtx(file.0))
    }
    fn queue_len(&mut self) -> u32 {
        self.queued.map.len() as u32
    }
    fn queue_entry(&mut self, index: u32) -> (u32, f32) {
        let (&id, entry) = self.queued.map.iter().nth(index as usize).expect("queued item");
        (id, entry.0)
    }
    fn save_queue_list(&mut self, index: u32) -> i32 {
        let file = SaveCtx(self.file.file);
        let (_, entry) = self.queued.map.iter().nth(index as usize).expect("queued item");
        save_list(&entry.1, &mut SaveCtx(file.0))
    }
}

impl UnitArchive for PlayerFile<&dyn crate::world::game_hooks::GameWorld> {
    fn read_unit(&mut self, ty: u32, complex: bool) -> i32 {
        use crate::units::{u12a_small, unit_calls};
        let slot = self.owner.inspect(|w| upgrades::SlotAt(ty as usize).read(w, 0));
        let compatible = class_fits(slot.details, complex);
        let unit = if compatible {
            let off = (-10000i32 as u32) as f32 + 0.5;
            crate::units::uc_create::create_at_point(
                &mut crate::units::uc_body::game::Game::for_owner(self.owner),
                slot.handle,
                self.player,
                [off, off, 0.0],
                -10000,
                -10000,
                0,
                std::f32::consts::PI,
            )
        } else if complex {
            u12a_small::game::create_unit(self.owner)
        } else {
            crate::units::eu_more::game::new_unit(self.owner)
        };
        let result = crate::units::unit_file::transfer_unit(self.owner, true, unit, self.file);
        self.owner.update(|w| {
            // The file transfer can replace the unit. Resolve the current
            // object once, even after an incomplete read.
            let loaded = w.units().get_by_handle(unit);
            if compatible {
                if loaded.is_some_and(|u| u.rts.mIsQueuedForDelete) {
                    crate::units::player_units::queue_kill_in(w, self.player, unit, true);
                }
            } else {
                let id = loaded.map_or(0, |u| u.rts.mUnitID);
                let lists = w
                    .player_by_handle_mut(self.player)
                    .and_then(|p| p.lists.as_deref_mut())
                    .expect("live player for mLists");
                lists[PlayerList::LoadedIds].push(u64::from(id));
            }
        });
        if compatible {
            return result;
        }
        // Repair and release a stand-in even when the file ended early.
        unit_calls::game::repair_pointers(self.owner, unit, self.file.major, self.file.minor);
        unit_calls::game::clear(self.owner, unit);
        crate::units::cu_fwd_view::release_unit_ref_in(self.owner, unit);
        result
    }
    fn unit_kind(&self) -> (u32, bool, bool) {
        self.owner.inspect(|w| {
            let u = w.units().get_by_handle(self.unit).expect("saved unit");
            let ty = u.unit.mUnitClass.and_then(|id| w.class(id)).expect("saved unit class").fields.mUnitType;
            (ty, ty == TYPE_PATH_POINT, u.unit.mComplexUnit.is_some())
        })
    }
    fn write_unit(&mut self) -> i32 {
        crate::units::unit_file::transfer_unit(self.owner, false, self.unit, self.file)
    }
}
