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
    goal_obj, patrol_group, player, player_lists::*, player_save_members as members, player_upgrades as upgrades,
    upgrade_media,
};

impl PlayerMutation for ArchiveTree {
    type Output = Option<crate::ids::TechTreeId>;
    fn apply_in(self, world: &mut crate::World) -> Self::Output {
        self.resolve(world)
    }
}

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
            let Some((upgrade, table)) = world.upgrade_and_class_table_mut(id) else { return OK };
            let classes = upgrade.linked_classes(table);
            let mut record = improvement::Record { upgrade, file: SaveCtx(self.file.file), classes };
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

impl PlayerFile<'_> {
    fn queue(&mut self) -> &mut EeUnitsQueued {
        self.queued.as_deref_mut().expect("player save queue")
    }
    fn herd(&self, index: u32, save: bool) -> i32 {
        use crate::cp::herd_game;
        let index = index as usize;
        if !save {
            let herd = herd_game::new_default();
            player_op(self.player, PlayerList::Herds, ListOp::Set(index, herd));
        }
        let herd = player_op(self.player, PlayerList::Herds, ListOp::At(index));
        let transfer = if save { herd_game::save } else { herd_game::load };
        transfer(herd, self.file.major, self.file.minor, SaveCtx(self.file.file))
    }
    fn load_off_map(&self, index: u32) -> i32 {
        with_lists_mut(self.player, |lists| {
            lists.off_map_file(
                OffMapFile::Load(index),
                SaveCtx(self.file.file).as_ptr(),
                &mut EeUnitsPlayerSaveIo::default(),
            )
        })
    }
    fn save_off_map(&self, index: u32) -> i32 {
        let record = with_player_lists(self.player, |lists| lists.off_map.get(index as usize).copied()).flatten();
        record.map_or(OK, |r| off_map_save_one(&r, SaveCtx(self.file.file).as_ptr()))
    }
    fn unit_file(&self, unit: u64, reading: bool) -> i32 {
        let kind = crate::units::rec::with_unit(unit, |u| i32::from(u.rts.mObjectKind.mValue)).expect("unit file");
        crate::units::unit_file::ee_units_unit_file(
            reading,
            unit,
            kind,
            self.file.major,
            self.file.minor,
            SaveCtx(self.file.file),
        )
    }
}
impl PlayerArchive for PlayerFile<'_> {
    fn load_saved_groups(&mut self) -> i32 {
        members::transfer(self.player, self.file, members::Section::Statistics, false)
    }
    fn save_saved_groups(&mut self) -> i32 {
        members::transfer(self.player, self.file, members::Section::Statistics, true)
    }
    fn load_rts(&mut self) -> i32 {
        members::transfer(self.player, self.file, members::Section::Rts, false)
    }
    fn save_rts(&mut self) -> i32 {
        members::transfer(self.player, self.file, members::Section::Rts, true)
    }
    fn load_air(&mut self, index: u32) -> i32 {
        members::transfer(self.player, self.file, members::Section::Air(index), false)
    }
    fn save_air(&mut self, index: u32) -> i32 {
        members::transfer(self.player, self.file, members::Section::Air(index), true)
    }
    fn load_active(&mut self) -> i32 {
        members::transfer(self.player, self.file, members::Section::Active, false)
    }
    fn save_active(&mut self) -> i32 {
        members::transfer(self.player, self.file, members::Section::Active, true)
    }
    fn load_civ(&mut self) -> i32 {
        members::transfer(self.player, self.file, members::Section::Civilization, false)
    }
    fn save_civ(&mut self) -> i32 {
        members::transfer(self.player, self.file, members::Section::Civilization, true)
    }
    fn load_group(&mut self, index: u32) -> i32 {
        members::transfer(self.player, self.file, members::Section::Group(index), false)
    }
    fn save_group(&mut self, index: u32) -> i32 {
        members::transfer(self.player, self.file, members::Section::Group(index), true)
    }
    fn load_civfile(&mut self) -> i32 {
        members::transfer(self.player, self.file, members::Section::CivilizationFile, false)
    }
    fn save_civfile(&mut self) -> i32 {
        members::transfer(self.player, self.file, members::Section::CivilizationFile, true)
    }
    fn load_events(&mut self) -> i32 {
        members::transfer(self.player, self.file, members::Section::Events, false)
    }
    fn save_events(&mut self) -> i32 {
        members::transfer(self.player, self.file, members::Section::Events, true)
    }
    fn load_herd(&mut self, index: u32) -> i32 {
        self.herd(index, false)
    }
    fn save_herd(&mut self, index: u32) -> i32 {
        self.herd(index, true)
    }
    fn load_offmap(&mut self, index: u32) -> i32 {
        self.load_off_map(index)
    }
    fn save_offmap(&mut self, index: u32) -> i32 {
        self.save_off_map(index)
    }
    fn begin_upgrades(&mut self, line: u32) {
        self.dummy = StandInUpgrade.apply();
        if self.dummy == 0 {
            verify(line);
        }
    }
    fn end_upgrades(&mut self) {
        if self.dummy != 0 {
            upgrade_media::game::destroy_upgrade(self.dummy);
        }
        self.dummy = 0;
    }
    fn load_upgrade(&mut self, index: u32) -> i32 {
        UpgradeRecord { player: self.player, index: index as usize, file: self.file, stand_in: Some(self.dummy) }
            .apply()
    }
    fn upgrade_slots(&mut self) -> usize {
        upgrades::slots(self.player)
    }
    fn has_upgrade(&mut self, index: u32) -> bool {
        upgrades::at(self.player, index as usize) != 0
    }
    fn save_upgrade(&mut self, index: u32) -> i32 {
        UpgradeRecord { player: self.player, index: index as usize, file: self.file, stand_in: None }.apply()
    }
    fn goal_counter(&mut self) -> u32 {
        goal_obj::ee_units_goal_counter()
    }
    fn reset_tech(&mut self, goal_counter: Option<u32>) {
        let old = ArchiveTree::BeforeDelete { player: self.player, goal_counter }.apply();
        if let Some(tb) = tree::tree_bodies() {
            (tb.delete)(tree::tree_raw(old));
        }
        player::with_player_mut(self.player, |pl| pl.objects.mTechnologies = None);
    }
    fn has_tech(&mut self) -> bool {
        player::with_player(self.player, |pl| pl.objects.mTechnologies.is_some()).unwrap_or(false)
    }
    fn load_tech(&mut self) -> i32 {
        let Some(tb) = tree::tree_bodies() else { return OK };
        let new = (tb.new)();
        let installed = player::with_player_mut(self.player, |pl| {
            pl.objects.mTechnologies = crate::ids::TechTreeId::from_raw(new as u64);
            pl.objects.mTechnologies
        })
        .flatten();
        (tb.copy_global)(tree::tree_raw(installed));
        let loaded = ArchiveTree::AfterCopy { player: self.player }.apply();
        (tb.file)(tree::tree_raw(loaded), self.file.file, true, self.file.major, self.file.minor) as i32
    }
    fn save_tech(&mut self) -> i32 {
        let Some(id) = player::with_player(self.player, |p| p.objects.mTechnologies).flatten() else { return OK };
        let Some(tb) = tree::tree_bodies() else { return OK };
        (tb.file)(id.to_raw() as usize, self.file.file, false, self.file.major, self.file.minor) as i32
    }
    fn store_player_table(&mut self, rec: &mut Rec<'_>, enemies: [u32; 17], send_chat: [bool; 17]) {
        debug_assert!(matches!(*rec, Rec::Player(p) if p == self.player));
        crate::units::player_native::PlayerEdit::LoadStances { player: self.player, enemies, send_chat }.apply();
    }
    fn clear_patrols(&mut self) {
        player_op(self.player, PlayerList::Patrols, ListOp::Clear(false));
    }
    fn load_patrol(&mut self) -> i32 {
        let (g, result) = patrol_group::game_load(self.file.major, self.file.minor, self.file.file as u64);
        finish_patrol(
            result,
            || {
                player_op(self.player, PlayerList::Patrols, ListOp::Add(g));
            },
            || patrol_group::game_dereference(g),
        )
    }
    fn patrol_kind(&mut self, index: u32) -> Option<Patrol> {
        let g = player_op(self.player, PlayerList::Patrols, ListOp::At(index as usize));
        if g == 0 {
            None
        } else if patrol_group::group_is_town_patrol(g) {
            Some(Patrol::Town)
        } else {
            Some(Patrol::Regular)
        }
    }
    fn save_patrol(&mut self, index: u32) -> i32 {
        let g = player_op(self.player, PlayerList::Patrols, ListOp::At(index as usize));
        patrol_group::game_save(g, self.file.major, self.file.minor, self.file.file as u64)
    }
    fn patrol_slots(&mut self) -> u32 {
        player_op(self.player, PlayerList::Patrols, ListOp::Len) as u32
    }
    fn construction_count(&mut self) -> u32 {
        player_op(self.player, PlayerList::Sites, ListOp::Len) as u32
    }
    fn wonder_count(&mut self) -> u32 {
        player_op(self.player, PlayerList::Wonders, ListOp::Len) as u32
    }
    fn herd_count(&mut self) -> u32 {
        player_op(self.player, PlayerList::Herds, ListOp::Len) as u32
    }
    fn construction_id(&mut self, index: u32) -> u32 {
        unit_id(player_op(self.player, PlayerList::Sites, ListOp::At(index as usize))) as u32
    }
    fn push_construction(&mut self, value: i32) {
        player_op(self.player, PlayerList::SiteIds, ListOp::Add(value as u64));
    }
    fn wonder_id(&mut self, index: u32) -> u32 {
        unit_id(player_op(self.player, PlayerList::Wonders, ListOp::At(index as usize))) as u32
    }
    fn push_wonder(&mut self, value: i32) {
        player_op(self.player, PlayerList::WonderIds, ListOp::Add(value as u64));
    }
    fn clear_wonders(&mut self) {
        player_op(self.player, PlayerList::Wonders, ListOp::Clear(true));
        player_op(self.player, PlayerList::Wonders, ListOp::Clear(false));
    }
    fn resize_herds(&mut self, value: u32) {
        player_op(self.player, PlayerList::Herds, ListOp::Resize(value as usize));
    }
    fn resize_off_map(&mut self, value: u32) {
        with_lists_mut(self.player, |l| {
            l.off_map.clear();
            l.off_map.resize_with(value as usize, Default::default);
        });
    }
    fn offmap_count(&mut self) -> u32 {
        with_player_lists(self.player, |l| l.off_map.len() as u32).unwrap_or(0)
    }
    fn load_queue(&mut self, id: u32) -> i32 {
        let file = SaveCtx(self.file.file);
        let mut first = self.queue().entry(id).0;
        let status = self.read_float(&mut first);
        let entry = self.queue().entry(id);
        entry.0 = first;
        if status != OK {
            return status;
        }
        load_list(&mut entry.1, &mut SaveCtx(file.0))
    }
    fn queue_len(&mut self) -> u32 {
        self.queue().map.len() as u32
    }
    fn queue_entry(&mut self, index: u32) -> (u32, f32) {
        let (&id, entry) = self.queue().map.iter().nth(index as usize).expect("queued item");
        (id, entry.0)
    }
    fn save_queue_list(&mut self, index: u32) -> i32 {
        let file = SaveCtx(self.file.file);
        let (_, entry) = self.queue().map.iter().nth(index as usize).expect("queued item");
        save_list(&entry.1, &mut SaveCtx(file.0))
    }
}

impl UnitArchive for PlayerFile<'_> {
    fn read_unit(&mut self, ty: u32, complex: bool) -> i32 {
        use crate::units::{u12a_small, unit_calls};
        let slot = upgrades::SlotAt(ty as usize).query(0);
        if class_fits(slot.details, complex) {
            let off = (-10000i32 as u32) as f32 + 0.5;
            let unit = crate::units::uc_create::create_at_point(
                &mut crate::units::uc_body::game::Game::default(),
                slot.handle,
                self.player,
                [off, off, 0.0],
                -10000,
                -10000,
                0,
                std::f32::consts::PI,
            );
            let result = self.unit_file(unit, true);
            if crate::units::rec::with_unit(unit, |u| u.rts.mIsQueuedForDelete).unwrap_or(false) {
                crate::units::player_units::kill_unit(self.player, unit, true);
            }
            return result;
        }
        // Missing class or incompatible record. Consume the original bytes, remember
        // its id and release the temporary object even if the read failed.
        let unit = if complex { u12a_small::game::create_unit() } else { crate::units::eu_more::game::new_unit() };
        let result = self.unit_file(unit, true);
        player_op(self.player, PlayerList::LoadedIds, ListOp::Add(unit_id(unit)));
        unit_calls::game::repair_pointers(unit, self.file.major, self.file.minor);
        unit_calls::game::clear(unit);
        unit_calls::shims::dereference(unit as usize);
        result
    }
    fn unit_kind(&self) -> (u32, bool, bool) {
        crate::units::rec::with_unit_class(self.unit, |u, c| {
            let ty = c.fields.mUnitType;
            (ty, ty == TYPE_PATH_POINT, u.unit.mComplexUnit.is_some())
        })
        .expect("saved unit class")
    }
    fn write_unit(&mut self) -> i32 {
        self.unit_file(self.unit, false)
    }
}
