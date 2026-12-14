//! Access player-owned records without holding a borrow across a load or callback.
use super::*;
use crate::tech::tree_objects as tree;
use crate::units::{
    goal_obj, patrol_group, player, player_lists::*, player_save_members as members, player_upgrades as upgrades,
    upgrade_media,
};

impl PlayerFile<'_> {
    fn queue(&mut self) -> &mut EeUnitsQueued {
        self.queued.as_deref_mut().expect("player save queue")
    }
    fn tree(&self) -> usize {
        player::with_player(self.player, |pl| tree::tree_raw(pl.objects.mTechnologies)).unwrap_or_default()
    }
    fn upgrade(&self, id: u64, save: bool) -> i32 {
        let file = SaveCtx(self.file.file);
        crate::world::unit_class_upgrade::with_upgrade_and_classes_mut(id, |upgrade, classes| {
            use crate::units::improvement;
            let mut record = improvement::Record { upgrade, file, classes };
            if save {
                improvement::upgrade_save(&mut record)
            } else {
                improvement::upgrade_load(&mut record, self.file.major, self.file.minor)
            }
        })
        .unwrap_or(OK)
    }
    fn herd(&self, index: u32, save: bool) -> i32 {
        use crate::cp::herd_game;
        let index = index as usize;
        if !save {
            let herd = herd_game::new_default();
            player_op(self.player, EE_UNITS_LISTS_HERDS, ListOp::Set(index, herd));
        }
        let herd = player_op(self.player, EE_UNITS_LISTS_HERDS, ListOp::At(index));
        let transfer = if save { herd_game::save } else { herd_game::load };
        transfer(herd, self.file.major, self.file.minor, SaveCtx(self.file.file).as_ptr(), members::file_primitive)
    }
    fn load_off_map(&self, index: u32) -> i32 {
        with_lists_mut(self.player, |lists| {
            lists.off_map_file(
                OffMapFile::Load(index),
                SaveCtx(self.file.file).as_ptr(),
                members::file_primitive,
                &mut EeUnitsPlayerSaveIo::default(),
            )
        })
    }
    fn save_off_map(&self, index: u32) -> i32 {
        let record = with_player_lists(self.player, |lists| lists.off_map.get(index as usize).map(|r| **r)).flatten();
        record.map_or(OK, |r| off_map_save_one(&r, SaveCtx(self.file.file).as_ptr(), members::file_primitive))
    }
    fn unit_file(&self, unit: u64, reading: bool) -> i32 {
        let kind = crate::units::rec::with_unit(unit, |u| i32::from(u.rts.mObjectKind.mValue)).expect("unit file");
        crate::units::unit_file::ee_units_unit_file(
            reading,
            unit,
            kind,
            self.file.major,
            self.file.minor,
            SaveCtx(self.file.file).as_ptr(),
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
        self.dummy = first_class(|index| {
            let slot = upgrades::class_slot(index, 0);
            (index < slot.count).then_some(slot.handle)
        })
        .map_or(0, upgrade_media::game::create_upgrade);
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
        let slot = upgrades::class_slot(index as usize, self.player);
        read_upgrade(slot.upgrade, self.dummy, |upgrade| self.upgrade(upgrade, false))
    }
    fn upgrade_slots(&mut self) -> usize {
        upgrades::slots(self.player)
    }
    fn has_upgrade(&mut self, index: u32) -> bool {
        upgrades::at(self.player, index as usize) != 0
    }
    fn save_upgrade(&mut self, index: u32) -> i32 {
        self.upgrade(upgrades::at(self.player, index as usize), true)
    }
    fn set_goal_counter(&mut self, value: u32) {
        goal_obj::ee_units_goal_counter_set(value);
    }
    fn goal_counter(&mut self) -> u32 {
        goal_obj::ee_units_goal_counter()
    }
    fn delete_tech(&mut self) {
        if let Some(tb) = tree::tree_bodies() {
            (tb.delete)(self.tree());
        }
        player::with_player_mut(self.player, |pl| pl.objects.mTechnologies = None);
    }
    fn has_tech(&mut self) -> bool {
        player::with_player(self.player, |pl| pl.objects.mTechnologies.is_some()).unwrap_or(false)
    }
    fn load_tech(&mut self) -> i32 {
        let Some(tb) = tree::tree_bodies() else { return OK };
        let new = (tb.new)();
        player::with_player_mut(self.player, |pl| {
            pl.objects.mTechnologies = crate::ids::TechTreeId::from_raw(new as u64)
        });
        (tb.copy_global)(self.tree());
        let id = player::with_player(self.player, |pl| pl.rts.mPlayerID as i32).expect("loading player");
        tree::with_tree_mut(self.tree(), |t| {
            t.mPlayerIndex = id;
            t.mPlayer = crate::units::player_objects::HumanPlayerHandle::from_ptr(
                std::ptr::with_exposed_provenance_mut(self.player as usize),
            );
        });
        (tb.file)(self.tree(), self.file.file, true, self.file.major, self.file.minor) as i32
    }
    fn save_tech(&mut self) -> i32 {
        if !self.has_tech() {
            return OK;
        }
        let Some(tb) = tree::tree_bodies() else { return OK };
        (tb.file)(self.tree(), self.file.file, false, self.file.major, self.file.minor) as i32
    }
    fn store_player_table(&mut self) {
        crate::units::us_fill::game::ee_units_store_player_table(self.player);
    }
    fn clear_patrols(&mut self) {
        player_op(self.player, EE_UNITS_LISTS_PATROLS, ListOp::Clear(false));
    }
    fn load_patrol(&mut self) -> i32 {
        let g = patrol_group::ee_units_pg_new();
        let result = patrol_group::game_load(g, self.file.major, self.file.minor, self.file.file as u64);
        finish_patrol(
            result,
            || {
                player_op(self.player, EE_UNITS_LISTS_PATROLS, ListOp::Add(g));
            },
            || patrol_group::game_dereference(g),
        )
    }
    fn patrol_kind(&mut self, index: u32) -> Option<Patrol> {
        let g = player_op(self.player, EE_UNITS_LISTS_PATROLS, ListOp::At(index as usize));
        if g == 0 {
            None
        } else if patrol_group::group_is_town_patrol(g) {
            Some(Patrol::Town)
        } else {
            Some(Patrol::Regular)
        }
    }
    fn save_patrol(&mut self, index: u32) -> i32 {
        let g = player_op(self.player, EE_UNITS_LISTS_PATROLS, ListOp::At(index as usize));
        patrol_group::game_save(g, self.file.major, self.file.minor, self.file.file as u64)
    }
    fn patrol_slots(&mut self) -> u32 {
        player_op(self.player, EE_UNITS_LISTS_PATROLS, ListOp::Len) as u32
    }
    fn construction_count(&mut self) -> u32 {
        player_op(self.player, EE_UNITS_LISTS_SITES, ListOp::Len) as u32
    }
    fn wonder_count(&mut self) -> u32 {
        player_op(self.player, EE_UNITS_LISTS_WONDERS, ListOp::Len) as u32
    }
    fn herd_count(&mut self) -> u32 {
        player_op(self.player, EE_UNITS_LISTS_HERDS, ListOp::Len) as u32
    }
    fn construction_id(&mut self, index: u32) -> u32 {
        unit_id(player_op(self.player, EE_UNITS_LISTS_SITES, ListOp::At(index as usize))) as u32
    }
    fn push_construction(&mut self, value: i32) {
        player_op(self.player, EE_UNITS_LISTS_SITE_IDS, ListOp::Add(value as u64));
    }
    fn wonder_id(&mut self, index: u32) -> u32 {
        unit_id(player_op(self.player, EE_UNITS_LISTS_WONDERS, ListOp::At(index as usize))) as u32
    }
    fn push_wonder(&mut self, value: i32) {
        player_op(self.player, EE_UNITS_LISTS_WONDER_IDS, ListOp::Add(value as u64));
    }
    fn clear_wonders(&mut self) {
        player_op(self.player, EE_UNITS_LISTS_WONDERS, ListOp::Clear(true));
        player_op(self.player, EE_UNITS_LISTS_WONDERS, ListOp::Clear(false));
    }
    fn resize_herds(&mut self, value: u32) {
        player_op(self.player, EE_UNITS_LISTS_HERDS, ListOp::Resize(value as usize));
    }
    fn resize_off_map(&mut self, value: u32) {
        with_lists_mut(self.player, |l| {
            l.off_map.clear();
            l.off_map.resize_with(value as usize, Box::default);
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
        load_list(&mut entry.1, |op, io| members::file_primitive(file, op, 0, io))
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
        save_list(&entry.1, |op, io| members::file_primitive(file, op, 0, io))
    }
}

impl UnitArchive for PlayerFile<'_> {
    fn read_unit(&mut self, ty: u32, complex: bool) -> i32 {
        use crate::units::{u12a_small, unit_calls};
        let slot = upgrades::class_slot(ty as usize, 0);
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
        let unit = if complex {
            u12a_small::game::call(u12a_small::EE_UNITS_CU_T_DO_CREATE, [0; 2], [0; 2], [0.0; 3]) as u64
        } else {
            crate::units::eu_more::game::new_unit()
        };
        let result = self.unit_file(unit, true);
        player_op(self.player, EE_UNITS_LISTS_LOADED_IDS, ListOp::Add(unit_id(unit)));
        unit_calls::game::call(
            unit_calls::EE_UNITS_VC_REPAIR_POINTERS,
            unit,
            [self.file.major.into(), self.file.minor.into(), 0, 0],
        );
        unit_calls::game::call(unit_calls::EE_UNITS_VC_CLEAR, unit, [0; 4]);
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
