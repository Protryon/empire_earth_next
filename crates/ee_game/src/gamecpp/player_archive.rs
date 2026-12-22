//! Player file driver. Only a contiguous section of player records borrows
//! the world. RTS units, technology lifecycle, patrols and herds can all call back into it.
use crate::sim_world::WorldCell;
use ee_sim::cp::player_game::ComputerArchive;
use ee_sim::tech::tree_objects as tree;
use ee_sim::units::{
    patrol_group::{self, PatrolSave},
    player_lists::WonderReleases,
    player_save::{
        self, ArchiveRecords, EeUnitsPlayerSaved, PlayerArchive, PlayerFile, QueueCommit, SaveCtx, SaveFile,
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
pub(super) fn save_base(owner: &WorldCell, player: u64, file: SaveFile, sim_world: &mut ee_sim::World) -> i32 {
    player_save::save(&mut Driver::new(owner, player, file), file.major, file.minor, sim_world)
}

pub(super) fn load_base(owner: &WorldCell, player: u64, file: SaveFile, sim_world: &mut ee_sim::World) -> i32 {
    player_save::load(&mut Driver::new(owner, player, file), file.major, file.minor, sim_world)
}

/// Resolve the controller before the base transfer, and append its block even
/// on a partial transfer so the computer loader sees the original status.
pub(super) fn save_player(owner: &WorldCell, player: u64, file: SaveFile, sim_world: &mut ee_sim::World) -> i32 {
    let computer = ee_sim::ids::PlayerHandle::from_u64(player)
        .and_then(|player| ComputerArchive::capture(owner, player, file, sim_world));
    let status = save_base(owner, player, file, sim_world);
    computer.map_or(status, |block| block.save(status, sim_world))
}

pub(super) fn load_player(owner: &WorldCell, player: u64, file: SaveFile, sim_world: &mut ee_sim::World) -> i32 {
    let computer = ee_sim::ids::PlayerHandle::from_u64(player)
        .and_then(|player| ComputerArchive::capture(owner, player, file, sim_world));
    let status = load_base(owner, player, file, sim_world);
    computer.map_or(status, |block| block.load(status, sim_world))
}

impl PlayerArchive for Driver<'_> {
    type Records<'w> = ArchiveRecords<'w>;
    fn record_phase<R>(
        &mut self,
        commit: QueueCommit,
        phase: impl FnOnce(&mut Self::Records<'_>, &mut EeUnitsPlayerSaved) -> R,
        sim_world: &mut ee_sim::World,
    ) -> R {
        {
            let world = &mut *sim_world;
            self.archive.section(world, commit, phase)
        }
    }
    fn load_rts(&mut self, sim_world: &mut ee_sim::World) -> i32 {
        members::transfer_rts(self.owner, self.player, self.file, false, sim_world)
    }
    fn save_rts(&mut self, sim_world: &mut ee_sim::World) -> i32 {
        members::transfer_rts(self.owner, self.player, self.file, true, sim_world)
    }
    type HerdSnapshot = ee_sim::cp::herd_game::HerdArchive;
    fn new_herd(&mut self, sim_world: &mut ee_sim::World) -> u64 {
        ee_sim::cp::herd_game::new_default(self.owner, sim_world)
    }
    fn transfer_herd(&mut self, herd: Self::HerdSnapshot, sim_world: &mut ee_sim::World) -> i32 {
        ee_sim::cp::herd_game::transfer(
            self.owner,
            herd,
            self.file.major,
            self.file.minor,
            SaveCtx(self.file.file),
            sim_world,
        )
    }
    fn missing_upgrade(&mut self, line: u32) {
        ee_base::error::verify(r"C:\EEX\Empire Earth\Player\EEPlayer.cpp", line, "false");
    }
    fn end_upgrades(&mut self, sim_world: &mut ee_sim::World) {
        if let Some(dummy) = self.archive.take_stand_in() {
            upgrade_media::game::destroy_upgrade(self.owner, dummy, sim_world);
        }
    }
    type Technology = ee_sim::ids::TechTreeId;
    fn delete_tech(&mut self, id: Self::Technology, sim_world: &mut ee_sim::World) {
        tree::delete_tree_in(self.owner, id, sim_world);
    }
    fn copy_database(&mut self, id: Self::Technology, sim_world: &mut ee_sim::World) {
        tree::copy_database_in(self.owner, id, sim_world);
    }
    fn load_patrol(&mut self, sim_world: &mut ee_sim::World) -> ee_base::fs::Result<()> {
        let route = patrol_group::read_route(self.owner, self.file.major, self.file.minor, self.file.file);
        self.records(|records, _| records.publish_route(route), sim_world).map_err(|(group, status)| {
            patrol_group::game_dereference(self.owner, group, sim_world);
            status
        })
    }
    fn save_patrol(&mut self, patrol: PatrolSave) -> ee_base::fs::Result<()> {
        patrol_group::game_save(self.owner, patrol, self.file.major, self.file.minor, self.file.file)
    }
    fn release_wonders(&mut self, mut releases: WonderReleases, sim_world: &mut ee_sim::World) {
        while releases.run(self.owner, sim_world) {
            ({
                let world = &mut *sim_world;
                releases.advance(world)
            });
        }
    }
}

#[test]
fn a_partial_section_releases_the_world_but_keeps_the_archive_queue() {
    let sim_world = &mut ee_sim::World::new();
    use ee_sim::units::player_save::PlayerRecords;

    let owner = WorldCell::isolated();
    let player = {
        let world = &mut *sim_world;
        let mut record = Box::new(ee_sim::world::Player::new());
        record.fields.mQueued.entry(4).0 = 7.0;
        world.register_unplaced_player(record)
    };
    let file = SaveFile {
        file: ee_base::fs::FileHandle::NULL,
        major: 0,
        minor: 280,
        source: ee_sim::save_versions::LoadSource::SavedGame,
    };
    let mut driver = Driver::new(&owner, player, file);
    let status = driver.records(
        |records, saved| {
            assert_eq!(records.queue_entry(0), (4, 7.0));
            saved.mPopulationCount = 23;
            5
        },
        sim_world,
    );
    assert_eq!(status, 5);
    ({
        let world = &mut *sim_world;
        let record = world.player_by_handle_mut(player).unwrap();
        assert_eq!(record.saved.mPopulationCount, 23);
        record.saved.mPopulationCount = 51;
        record.fields.mQueued.entry(4).0 = 8.0;
    });
    driver.record_phase(
        QueueCommit::Publish,
        |records, saved| {
            assert_eq!(saved.mPopulationCount, 51);
            assert_eq!(records.queue_entry(0), (4, 7.0));
        },
        sim_world,
    );
    ({
        let world = &mut *sim_world;
        assert_eq!(world.player_by_handle_mut(player).unwrap().fields.mQueued.entry(4).0, 7.0);
    });
}
