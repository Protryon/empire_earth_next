//! Player file driver. Only a contiguous section of player records borrows
//! the world. RTS units, technology, patrols and herds can all call back into it.
use crate::sim_world::WorldCell;
use ee_sim::cp::player_game::ComputerArchive;
use ee_sim::tech::tree_objects as tree;
use ee_sim::units::{
    patrol_group::{self, PatrolSave},
    player_lists::{player_op_in, ListOp, PlayerList},
    player_save::{
        self, ArchiveRecords, EeUnitsPlayerSaved, PlayerArchive, PlayerFile, PlayerSaveHost, QueueCommit, SaveCtx,
        SaveFile,
    },
    player_save_members as members, upgrade_media,
};

struct Driver<'a> {
    owner: &'a WorldCell,
    player: u64,
    file: SaveFile,
    archive: PlayerFile,
}

impl<'a> Driver<'a> {
    fn new(owner: &'a WorldCell, player: u64, file: SaveFile) -> Self {
        Self { owner, player, file, archive: PlayerFile::new(player, file) }
    }
}

/// ReplacePlayer transfers the base records only, even for a computer player.
pub(super) fn save_base(owner: &WorldCell, player: u64, file: SaveFile) -> i32 {
    player_save::save(&mut Driver::new(owner, player, file), file.major, file.minor)
}

pub(super) fn load_base(owner: &WorldCell, player: u64, file: SaveFile) -> i32 {
    player_save::load(&mut Driver::new(owner, player, file), file.major, file.minor)
}

/// Resolve the controller before the base transfer, and append its block even
/// on a partial transfer so the computer loader sees the original status.
pub(super) fn save_player(owner: &WorldCell, player: u64, file: SaveFile) -> i32 {
    let computer = ComputerArchive::capture(owner, player, file);
    let status = save_base(owner, player, file);
    computer.map_or(status, |block| block.save(status))
}

pub(super) fn load_player(owner: &WorldCell, player: u64, file: SaveFile) -> i32 {
    let computer = ComputerArchive::capture(owner, player, file);
    let status = load_base(owner, player, file);
    computer.map_or(status, |block| block.load(status))
}

impl PlayerArchive for Driver<'_> {
    type Records<'w> = ArchiveRecords<'w>;
    fn stream(&mut self) -> &mut impl PlayerSaveHost {
        &mut self.archive
    }
    fn record_phase<R>(
        &mut self,
        commit: QueueCommit,
        phase: impl FnOnce(&mut Self::Records<'_>, &mut EeUnitsPlayerSaved) -> R,
    ) -> R {
        self.owner.update(std::panic::Location::caller(), |world| self.archive.section(world, commit, phase))
    }
    fn load_rts(&mut self) -> i32 {
        members::transfer_rts(self.owner, self.player, self.file, false)
    }
    fn save_rts(&mut self) -> i32 {
        members::transfer_rts(self.owner, self.player, self.file, true)
    }
    type HerdSnapshot = ee_sim::astar::objects::HerdSnapshot;
    fn new_herd(&mut self) -> u64 {
        ee_sim::cp::herd_game::new_default(self.owner)
    }
    fn transfer_herd(&mut self, herd: Self::HerdSnapshot, save: bool) -> i32 {
        ee_sim::cp::herd_game::transfer(
            self.owner,
            herd,
            self.file.major,
            self.file.minor,
            SaveCtx(self.file.file),
            save,
        )
    }
    fn missing_upgrade(&mut self, line: u32) {
        ee_base::error::verify(r"C:\EEX\Empire Earth\Player\EEPlayer.cpp", line, "false");
    }
    fn end_upgrades(&mut self) {
        if let Some(dummy) = self.archive.take_stand_in() {
            upgrade_media::game::destroy_upgrade(self.owner, dummy);
        }
    }
    type Technology = ee_sim::ids::TechTreeId;
    fn delete_tech(&mut self, id: Self::Technology) {
        tree::delete_tree_in(self.owner, id);
    }
    fn copy_database(&mut self, id: Self::Technology) {
        tree::copy_database_in(self.owner, id);
    }
    fn load_tech(&mut self, loaded: Self::Technology) -> i32 {
        ee_sim::tech::nodes::load_player_tree_in(
            self.owner,
            loaded,
            SaveCtx(self.file.file),
            (self.file.major, self.file.minor),
        )
    }
    fn save_tech(&mut self, id: Self::Technology) -> i32 {
        ee_sim::tech::nodes::save_player_tree_in(self.owner, id, SaveCtx(self.file.file))
    }
    fn clear_patrols(&mut self) {
        player_op_in(self.owner, self.player, PlayerList::Patrols, ListOp::Clear(false));
    }
    fn load_patrol(&mut self) -> i32 {
        let route = patrol_group::read_route(self.owner, self.file.major, self.file.minor, self.file.file as u64);
        match self.records(|records, _| records.publish_route(route)) {
            Ok(()) => 0,
            Err((group, status)) => {
                patrol_group::game_dereference(self.owner, group);
                status
            }
        }
    }
    fn save_patrol(&mut self, patrol: PatrolSave) -> i32 {
        patrol_group::game_save(self.owner, patrol, self.file.major, self.file.minor, self.file.file as u64)
    }
    fn clear_wonders(&mut self) {
        player_op_in(self.owner, self.player, PlayerList::Wonders, ListOp::Clear(true));
        player_op_in(self.owner, self.player, PlayerList::Wonders, ListOp::Clear(false));
    }
}

#[test]
fn a_partial_section_releases_the_world_but_keeps_the_archive_queue() {
    use ee_sim::units::player_save::PlayerRecords;
    use std::panic::Location;

    let owner = WorldCell::isolated();
    let player = owner.update(Location::caller(), |world| {
        let mut record = Box::new(ee_sim::world::Player::new());
        record.fields.mQueued.entry(4).0 = 7.0;
        world.register_unplaced_player(record)
    });
    let file = SaveFile { file: 0, major: 0, minor: 280, source: ee_sim::save_versions::LoadSource::SavedGame };
    let mut driver = Driver::new(&owner, player, file);
    let status = driver.records(|records, saved| {
        assert_eq!(records.queue_entry(0), (4, 7.0));
        saved.mPopulationCount = 23;
        5
    });
    assert_eq!(status, 5);
    owner.update(Location::caller(), |world| {
        let record = world.player_by_handle_mut(player).unwrap();
        assert_eq!(record.saved.mPopulationCount, 23);
        record.saved.mPopulationCount = 51;
        record.fields.mQueued.entry(4).0 = 8.0;
    });
    driver.record_phase(QueueCommit::Publish, |records, saved| {
        assert_eq!(saved.mPopulationCount, 51);
        assert_eq!(records.queue_entry(0), (4, 7.0));
    });
    owner.update(Location::caller(), |world| {
        assert_eq!(world.player_by_handle_mut(player).unwrap().fields.mQueued.entry(4).0, 7.0);
    });
}
