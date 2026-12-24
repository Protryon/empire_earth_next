//! `RTSWorld`'s bodies (LLE round 8, from `src/RTS Engine/RTS Engine/RTSWorld.cpp`): the world's construction,
//! the population limit split, the players' and the map's clearing, the checksum, the player and unit
//! lookups and the player slots. Simulation code (the oracle's seeds run every one of them).
//!
//! The class is `EEWorld` (`ee/EEWorld.h`: the original's pair EEWorld > RTSWorld folded into one class with no
//! virtuals, scenario/RTS lane round 3); RTSWorld's plain members are the Rust record `EeRtsWorldFields` (ee_sim
//! records.rs, a base of the class), the players' and the map's virtuals one-statement shims of `Empire Earth.cpp`
//! ([`WorldCpp`]); what were EEWorld's overrides are its Rust bodies, called directly. The record is borrowed from
//! its owner through [`WorldRecord`]: the simulation's World in the game, the test's own record in the tests. Reads
//! are copies; no player or map call runs while it is borrowed.

use super::roster::Roster;
use ee_sim::ids::{MapHandle, PlayerHandle, PlayerId, UnitHandle};
use ee_sim::records::EeRtsWorldFields;
use ee_sim::units::player_body::TreeBinding;

/// Player operations that need the caller's simulation session.
pub trait PlayerLifecycle {
    #[cfg(not(test))]
    fn install_player(
        &mut self,
        world: usize,
        change: ee_sim::units::player_body::InstallPlayer,
        sim_world: &mut ee_sim::World,
    ) -> Option<ee_sim::ids::TechTreeId>;
    fn player_delete(&mut self, player: PlayerHandle, sim_world: &mut ee_sim::World);
    fn player_clear(&mut self, player: PlayerHandle, sim_world: &mut ee_sim::World);
}

/// What were the world's virtuals (EEWorld's bodies).
pub trait WorldCpp {
    /// `delete (EEMap*)map`
    fn map_delete(&mut self, map: MapHandle, sim_world: &mut ee_sim::World);
    /// `UpdatePlayerPopulationLimit` (EEWorld inherited RTSWorld's)
    fn update_population_limit(&mut self, world: usize, recount: bool, sim_world: &mut ee_sim::World);
}

#[cfg(not(test))]
mod rust {
    /// `EEPlayer::GetChecksum` (player_rest.rs)
    pub fn player_checksum(
        player: super::PlayerHandle,
        checksum: &mut ee_base::error::checksum::ErrorChecksum,
        sim_world: &ee_sim::World,
    ) {
        let pending = ee_sim::units::player_rest::checksum(sim_world, player, checksum);
        for (label, value) in pending.verified() {
            checksum.add(label, value);
        }
    }
}

/// The players array's length (`players[17]`).
const PLAYERS: usize = 17;

/// The world's record (`RTSWorld`'s first base).
pub trait WorldRecord {
    /// A copy of it.
    fn record(&self, world: usize, sim_world: &ee_sim::World) -> EeRtsWorldFields;
    /// Change anything but the player slots and their count.
    fn edit_record(&mut self, world: usize, edit: impl FnOnce(&mut EeRtsWorldFields), sim_world: &mut ee_sim::World);
}

/// The player slots of the world's record, which the network reads as well ([`super::roster`]).
pub trait WorldRoster: WorldRecord {
    fn edit_roster<R>(&mut self, edit: impl FnOnce(&mut Roster<'_>) -> R, sim_world: &mut ee_sim::World) -> R;
}

fn player<C: WorldRecord>(c: &C, world: usize, i: usize, sim_world: &ee_sim::World) -> Option<PlayerHandle> {
    c.record(world, sim_world).players[i]
}
fn set_player_slot<C: WorldRoster + PlayerLifecycle>(
    c: &mut C,
    world: usize,
    i: usize,
    p: Option<PlayerHandle>,
    binding: TreeBinding,
    sim_world: &mut ee_sim::World,
) -> Option<ee_sim::ids::TechTreeId> {
    #[cfg(not(test))]
    {
        let slot = PlayerId::from_index(i).expect("RTS player slot");
        c.install_player(
            world,
            ee_sim::units::player_body::InstallPlayer { slot: Some(slot), handle: p, binding },
            sim_world,
        )
    }
    #[cfg(test)]
    {
        let _ = (world, binding);
        c.edit_roster(|r| r.set_player(i, p), sim_world);
        None
    }
}

fn count<C: WorldRecord>(c: &C, world: usize, sim_world: &ee_sim::World) -> u32 {
    c.record(world, sim_world).num_players
}

/// `RTSWorld::RTSWorld` initializes an empty world with the default population limit.
pub fn construct<C: WorldRoster>(c: &mut C, world: usize, sim_world: &mut ee_sim::World) {
    c.edit_roster(|r| r.clear(), sim_world);
    c.edit_record(
        world,
        |r| {
            r.game_speed = 1.0;
            r.camera_yaw = 0.0;
            r.map = None;
            r.camera_pitch = 0.0;
            r.population_limit = crate::app::game_options::DEFAULT_UNIT_LIMIT as i32;
        },
        sim_world,
    );
}

/// Preserve slot order, including holes, and exclude player zero.
fn population_roster(fields: &EeRtsWorldFields) -> [Option<PlayerHandle>; PLAYERS - 1] {
    let mut roster = [None; PLAYERS - 1];
    for (slot, player) in roster.iter_mut().zip(fields.players.iter().take(fields.num_players as usize).skip(1)) {
        *slot = *player;
    }
    roster
}

/// An empty roster can be published before a simulation is installed.
#[cfg(not(test))]
fn update_population_limit(world: usize, recount: bool, sim_world: &mut ee_sim::World) {
    let _ = world;
    let fields = sim_world.rts_record;
    let roster: Vec<_> = population_roster(&fields).into_iter().flatten().collect();
    if roster.is_empty() {
        sim_world.rts_record.player_population_limit = 0;
        return;
    }
    // (the recount does not read the limit: it is published once the update returns)
    let mut limit = fields.player_population_limit;
    ({
        let arena = &mut *sim_world;
        ee_sim::units::player_units::update_population_limit(
            arena,
            &roster,
            fields.population_limit,
            &mut limit,
            recount,
        );
    });
    sim_world.rts_record.player_population_limit = limit;
}

/// `RTSWorld::Clear`: every player deleted, then the map.
pub fn clear<C: WorldCpp + WorldRoster + PlayerLifecycle>(c: &mut C, world: usize, sim_world: &mut ee_sim::World) {
    for i in 0..PLAYERS {
        if let Some(p) = player(c, world, i, sim_world) {
            c.player_delete(p, sim_world);
        }
        set_player_slot(c, world, i, None, TreeBinding::Keep, sim_world);
    }
    delete_map(c, world, sim_world);
}

fn delete_map<C: WorldCpp + WorldRecord>(c: &mut C, world: usize, sim_world: &mut ee_sim::World) {
    if let Some(map) = c.record(world, sim_world).map {
        c.map_delete(map, sim_world);
    }
    c.edit_record(world, |r| r.map = None, sim_world);
}

/// `RTSWorld::Reset`: every player cleared (kept), the map deleted.
pub fn reset<C: WorldCpp + WorldRecord + PlayerLifecycle>(c: &mut C, world: usize, sim_world: &mut ee_sim::World) {
    for i in 0..PLAYERS {
        if let Some(p) = player(c, world, i, sim_world) {
            c.player_clear(p, sim_world);
        }
    }
    delete_map(c, world, sim_world);
}

/// `RTSWorld::GetChecksum`: every player's, then ("RTSWorld", the player count) (the map's was empty).
pub fn checksum(
    record: &EeRtsWorldFields,
    checksum: &mut ee_base::error::checksum::ErrorChecksum,
    mut player_checksum: impl FnMut(PlayerHandle, &mut ee_base::error::checksum::ErrorChecksum),
) {
    for &p in record.players[..record.num_players as usize].iter().flatten() {
        player_checksum(p, checksum);
    }
    // (the map adds nothing: RTSMap's GetChecksum was empty)
    checksum.add(b"RTSWorld", record.num_players);
}

/// `RTSWorld::GetPlayerIndex`: the last index of the player among the counted ones, -1 if absent.
pub fn player_index<C: WorldRecord>(c: &C, world: usize, wanted: PlayerHandle, sim_world: &ee_sim::World) -> i32 {
    let mut result = -1;
    for i in 0..count(c, world, sim_world) as usize {
        if player(c, world, i, sim_world) == Some(wanted) {
            result = i as i32;
        }
    }
    result
}

/// `RTSWorld::GetUnit`: the unit of an id through its player (the id's top byte), none past the counted players.
pub(crate) fn unit(roster: &EeRtsWorldFields, id: u32, sim_world: &ee_sim::World) -> Option<UnitHandle> {
    let index = (id >> 24) as usize;
    if index >= roster.num_players as usize {
        return None;
    }
    ee_sim::units::player_units::player_unit_in(sim_world, roster.players[index]?, id)?.key()
}

/// `RTSWorld::SetPlayer`: the old player deleted unless it is the same one.
pub fn set_player<C: WorldRoster + PlayerLifecycle>(
    c: &mut C,
    world: usize,
    index: usize,
    p: Option<PlayerHandle>,
    binding: TreeBinding,
    sim_world: &mut ee_sim::World,
) -> Option<ee_sim::ids::TechTreeId> {
    let old = player(c, world, index, sim_world);
    if p == old {
        #[cfg(not(test))]
        if matches!(binding, TreeBinding::Bind) {
            return c.install_player(
                world,
                ee_sim::units::player_body::InstallPlayer { slot: None, handle: p, binding },
                sim_world,
            );
        }
        return None;
    }
    if let Some(old) = old {
        c.player_delete(old, sim_world);
    }
    set_player_slot(c, world, index, p, binding, sim_world)
}

/// `RTSWorld::SetNumPlayers`: the count, then the limit re-split with a recount (a virtual).
pub fn set_num_players<C: WorldCpp + WorldRoster>(c: &mut C, world: usize, n: u32, sim_world: &mut ee_sim::World) {
    c.edit_roster(|r| r.set_count(n), sim_world);
    c.update_population_limit(world, true, sim_world);
}

/// `gWorld.GetUnit(id)`: the unit of an id in the one world (the unit tests have no world).
pub fn g_world_unit(id: u32, sim_world: &ee_sim::World) -> Option<UnitHandle> {
    #[cfg(not(test))]
    {
        unit(&sim_world.rts_record, id, sim_world)
    }
    #[cfg(test)]
    {
        let _ = (id, sim_world);
        None
    }
}

#[cfg(not(test))]
pub(crate) mod ffi {
    use super::*;
    /// `RTSWorld::RTSWorld`.
    pub fn construct_direct(owner: &crate::sim_world::WorldCell, world: usize, sim_world: &mut ee_sim::World) {
        crate::sim_world::mark_lock_ready(true);
        construct(&mut WorldHost(owner), world, sim_world)
    }

    struct WorldHost<'a>(&'a crate::sim_world::WorldCell);

    impl PlayerLifecycle for WorldHost<'_> {
        fn install_player(
            &mut self,
            _world: usize,
            change: ee_sim::units::player_body::InstallPlayer,
            sim_world: &mut ee_sim::World,
        ) -> Option<ee_sim::ids::TechTreeId> {
            // Publish both slot records under one borrow. Release the old
            // allocation only after the simulation is unlocked.
            let (old, tree) = {
                let arena = &mut *sim_world;
                if let Some(slot) = change.slot {
                    self.0.edit_roster(|r| r.set_player(slot.index(), change.handle), arena);
                }
                change.install(arena)
            };
            drop(old);
            tree
        }
        fn player_delete(&mut self, player: PlayerHandle, sim_world: &mut ee_sim::World) {
            crate::gamecpp::player_alloc::delete(self.0, player, sim_world);
        }
        fn player_clear(&mut self, player: PlayerHandle, sim_world: &mut ee_sim::World) {
            ee_sim::units::player_kind::clear(self.0, player, sim_world);
        }
    }

    impl WorldRecord for WorldHost<'_> {
        fn record(&self, _: usize, sim_world: &ee_sim::World) -> EeRtsWorldFields {
            sim_world.rts_record
        }
        fn edit_record(&mut self, _: usize, edit: impl FnOnce(&mut EeRtsWorldFields), sim_world: &mut ee_sim::World) {
            edit(&mut sim_world.rts_record);
        }
    }

    impl WorldRoster for WorldHost<'_> {
        fn edit_roster<R>(&mut self, edit: impl FnOnce(&mut Roster<'_>) -> R, sim_world: &mut ee_sim::World) -> R {
            self.0.edit_roster(edit, sim_world)
        }
    }

    impl WorldCpp for WorldHost<'_> {
        fn map_delete(&mut self, map: MapHandle, sim_world: &mut ee_sim::World) {
            crate::gamecpp::app_direct_ops::st_delete_map(self.0, map, sim_world);
        }
        fn update_population_limit(&mut self, world: usize, recount: bool, sim_world: &mut ee_sim::World) {
            super::update_population_limit(world, recount, sim_world);
        }
    }

    /// `RTSWorld::Clear`.
    pub fn clear_direct(owner: &crate::sim_world::WorldCell, world: usize, sim_world: &mut ee_sim::World) {
        clear(&mut WorldHost(owner), world, sim_world)
    }

    /// `RTSWorld::Reset`.
    pub fn reset_direct(owner: &crate::sim_world::WorldCell, world: usize, sim_world: &mut ee_sim::World) {
        reset(&mut WorldHost(owner), world, sim_world)
    }

    /// `RTSWorld::GetChecksum`.
    pub fn checksum_direct(checksum: &mut ee_base::error::checksum::ErrorChecksum, sim_world: &ee_sim::World) {
        super::checksum(&sim_world.rts_record, checksum, |player, checksum| {
            rust::player_checksum(player, checksum, sim_world);
        })
    }

    /// `RTSWorld::SetPlayer`.
    pub fn set_player_direct(
        owner: &crate::sim_world::WorldCell,
        world: usize,
        index: usize,
        player: Option<PlayerHandle>,
        binding: TreeBinding,
        sim_world: &mut ee_sim::World,
    ) -> Option<ee_sim::ids::TechTreeId> {
        set_player(&mut WorldHost(owner), world, index, player, binding, sim_world)
    }

    /// `RTSWorld::SetNumPlayers`.
    pub fn set_num_players_direct(
        owner: &crate::sim_world::WorldCell,
        world: usize,
        n: u32,
        sim_world: &mut ee_sim::World,
    ) {
        set_num_players(&mut WorldHost(owner), world, n, sim_world);
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use ee_base::seam::Fake;
    use std::cell::RefCell;

    type World = EeRtsWorldFields;

    /// The fake's calls and the world's record, owned by the test. The record is a `RefCell`: a nested or
    /// overlapping borrow panics, and every player or map call checks that the record is not borrowed.
    struct Host {
        c: Fake,
        w: RefCell<Box<World>>,
        present: crate::rts::roster::Present,
    }

    impl Host {
        fn idle(&self) {
            assert!(self.w.try_borrow_mut().is_ok(), "a player or map call while the record is borrowed");
        }
    }

    impl WorldRecord for Host {
        fn record(&self, world: usize, _: &ee_sim::World) -> EeRtsWorldFields {
            assert_eq!(world, 1);
            **self.w.borrow()
        }
        fn edit_record(&mut self, world: usize, edit: impl FnOnce(&mut EeRtsWorldFields), _: &mut ee_sim::World) {
            assert_eq!(world, 1);
            edit(&mut self.w.borrow_mut());
        }
    }

    impl WorldRoster for Host {
        fn edit_roster<R>(&mut self, edit: impl FnOnce(&mut Roster<'_>) -> R, _: &mut ee_sim::World) -> R {
            self.present.edit(&mut self.w.borrow_mut(), edit)
        }
    }

    impl WorldCpp for Host {
        fn map_delete(&mut self, map: MapHandle, _: &mut ee_sim::World) {
            self.idle();
            self.c.log.push(format!("map_delete({})", map.raw()));
        }
        fn update_population_limit(&mut self, world: usize, recount: bool, _: &mut ee_sim::World) {
            self.idle();
            self.c.log.push(format!("update_population_limit({world}, {recount})"));
        }
    }

    impl PlayerLifecycle for Host {
        fn player_delete(&mut self, player: PlayerHandle, _: &mut ee_sim::World) {
            self.idle();
            self.c.log.push(format!("player_delete({})", player.raw()));
        }
        fn player_clear(&mut self, player: PlayerHandle, _: &mut ee_sim::World) {
            self.idle();
            self.c.log.push(format!("player_clear({})", player.raw()));
        }
    }

    fn host(w: Box<World>) -> Host {
        Host { c: Fake::default(), w: RefCell::new(w), present: Default::default() }
    }

    /// A player no world issued.
    fn key(n: usize) -> Option<PlayerHandle> {
        PlayerHandle::from_raw(n)
    }

    fn world() -> Box<World> {
        let mut w = Box::new(World::default());
        w.players[0] = PlayerHandle::from_raw(10);
        w.players[1] = PlayerHandle::from_raw(11);
        w.players[3] = PlayerHandle::from_raw(13);
        w.num_players = 4;
        w.population_limit = 800;
        w.map = MapHandle::from_raw(0x70);
        w
    }

    #[test]
    fn population_uses_only_published_non_gaia_slots() {
        let mut w = world();
        assert_eq!(population_roster(&w)[..4], [PlayerHandle::from_raw(11), None, PlayerHandle::from_raw(13), None]);
        w.num_players = 2;
        assert_eq!(population_roster(&w)[..4], [PlayerHandle::from_raw(11), None, None, None]);
        w.num_players = 0;
        assert_eq!(population_roster(&w), [None; PLAYERS - 1]);
    }

    #[test]
    fn unit_lookup_uses_the_counted_player_and_its_own_bucket() {
        let simulation = crate::sim_world::WorldCell::isolated();
        let mut roster = world();
        let mut player = Box::new(ee_sim::world::Player::new());
        let id = 0x0300_0005;
        let handle = simulation.update(std::panic::Location::caller(), |world| {
            let mut record = Box::new(ee_sim::world::Unit::new(true));
            record.rts.unit_id = id;
            let (_, handle) = world.units_mut().insert(record, false);
            player.buckets[5].first = Some(handle);
            player.buckets[5].count = 1;
            roster.players[3] = Some(world.name_player(&mut player));
            world.register_unplaced_player(player);
            handle
        });
        assert_eq!(simulation.inspect(std::panic::Location::caller(), |w| unit(&roster, id, w)), Some(handle));
        assert_eq!(simulation.inspect(std::panic::Location::caller(), |w| unit(&roster, id + 128, w)), None);
        roster.num_players = 3;
        assert_eq!(simulation.inspect(std::panic::Location::caller(), |w| unit(&roster, id, w)), None);
    }

    #[test]
    fn lookups_checksum_and_slots() {
        let sim_world = &mut ee_sim::World::new();
        let mut c = host(world());
        assert_eq!(player_index(&c, 1, key(13).unwrap(), sim_world), 3);
        assert_eq!(player_index(&c, 1, key(99).unwrap(), sim_world), -1);
        let mut sum = ee_base::error::checksum::ErrorChecksum::new(true);
        let mut players = Vec::new();
        checksum(&c.record(1, sim_world), &mut sum, |player, _| players.push(player));
        assert_eq!(players.len(), 3);
        assert_eq!(sum.entries.len(), 1);
        assert_eq!(sum.entries[0].description, b"RTSWorld");
        assert_eq!(sum.total(), count(&c, 1, sim_world));
        set_player(&mut c, 1, 3, key(13), TreeBinding::Bind, sim_world);
        assert_eq!(c.c.count("player_delete"), 0);
        set_player(&mut c, 1, 3, key(14), TreeBinding::Bind, sim_world);
        assert!(c.c.calls().contains("player_delete(13)"));
        assert_eq!(c.w.borrow().players[3], key(14));
        set_num_players(&mut c, 1, 2, sim_world);
        assert_eq!(c.w.borrow().num_players, 2);
        assert!(c.c.calls().contains("update_population_limit(1, true)"));
    }

    #[test]
    fn clear_deletes_and_reset_keeps_the_players() {
        let sim_world = &mut ee_sim::World::new();
        let mut c = host(world());
        reset(&mut c, 1, sim_world);
        assert_eq!(c.c.count("player_clear"), 3);
        assert!(c.w.borrow().map.is_none());
        assert_eq!(c.w.borrow().players[1], key(11));
        c.w.borrow_mut().map = MapHandle::from_raw(0x71);
        clear(&mut c, 1, sim_world);
        assert_eq!(c.c.count("player_delete"), 3);
        assert!(c.w.borrow().players.iter().all(Option::is_none));
        assert!(c.c.calls().contains("map_delete(113)"));
    }

    /// The roster of an installed World, changed as the game does.
    struct Installed<'a>(&'a crate::sim_world::WorldCell);

    impl WorldRecord for Installed<'_> {
        fn record(&self, _: usize, sim_world: &ee_sim::World) -> EeRtsWorldFields {
            sim_world.rts_record
        }
        fn edit_record(&mut self, _: usize, edit: impl FnOnce(&mut EeRtsWorldFields), sim_world: &mut ee_sim::World) {
            edit(&mut sim_world.rts_record);
        }
    }
    impl WorldRoster for Installed<'_> {
        fn edit_roster<R>(&mut self, edit: impl FnOnce(&mut Roster<'_>) -> R, sim_world: &mut ee_sim::World) -> R {
            self.0.edit_roster(edit, sim_world)
        }
    }
    impl PlayerLifecycle for Installed<'_> {
        fn player_delete(&mut self, _: PlayerHandle, _: &mut ee_sim::World) {}
        fn player_clear(&mut self, _: PlayerHandle, _: &mut ee_sim::World) {}
    }
    impl WorldCpp for Installed<'_> {
        fn map_delete(&mut self, _: MapHandle, _: &mut ee_sim::World) {}
        fn update_population_limit(&mut self, _: usize, _: bool, _: &mut ee_sim::World) {}
    }

    /// The network's thread reads the mask while this one still has the World, so the reader cannot have waited for it.
    #[test]
    fn the_network_sees_each_roster_change_without_the_world() {
        let cell = crate::sim_world::WorldCell::isolated();
        let seen = || {
            std::thread::scope(|threads| {
                let reader = threads.spawn(|| {
                    let players = (0..PlayerId::MAX_SLOTS).filter_map(PlayerId::from_index);
                    players.filter(|&player| cell.present.has(player)).map(PlayerId::raw).collect::<Vec<_>>()
                });
                reader.join().unwrap()
            })
        };
        let c = &mut Installed(&cell);
        cell.update(std::panic::Location::caller(), |world| {
            construct(c, 1, world);
            assert!(seen().is_empty());
            // a new game: a filled slot counts once the count reaches it
            set_player(c, 1, 0, key(10), TreeBinding::Keep, world);
            set_player(c, 1, 1, key(11), TreeBinding::Keep, world);
            assert!(seen().is_empty());
            set_num_players(c, 1, 2, world);
            assert_eq!(seen(), [0, 1]);
            // a player joins, and leaves
            set_player(c, 1, 2, key(12), TreeBinding::Keep, world);
            set_num_players(c, 1, 3, world);
            assert_eq!(seen(), [0, 1, 2]);
            set_player(c, 1, 1, None, TreeBinding::Keep, world);
            assert_eq!(seen(), [0, 2]);
            // a load clears the world, then installs the saved players with their holes
            clear(c, 1, world);
            assert!(seen().is_empty());
            set_num_players(c, 1, 17, world);
            for (slot, player) in [(0, 20), (3, 23), (16, 36)] {
                set_player(c, 1, slot, key(player), TreeBinding::Keep, world);
            }
            assert_eq!(seen(), [0, 3, 16]);
            // shutdown
            clear(c, 1, world);
            assert!(seen().is_empty());
        });
    }

    #[test]
    #[cfg(debug_assertions)]
    fn a_record_edit_cannot_change_the_roster_behind_the_mask() {
        let cell = crate::sim_world::WorldCell::isolated();
        let edit = std::panic::AssertUnwindSafe(|| {
            cell.update(std::panic::Location::caller(), |world| {
                world.rts_record.players[0] = key(5);
                world.rts_record.num_players = 1;
            })
        });
        assert!(std::panic::catch_unwind(edit).is_err());
    }

    #[test]
    fn construction_leaves_an_empty_world_with_the_default_limit() {
        let mut c = host(world());
        construct(&mut c, 1, &mut ee_sim::World::new());
        let r = **c.w.borrow();
        assert_eq!((r.game_speed, r.num_players, r.population_limit), (1.0, 0, 2000));
        assert!(r.map.is_none() && r.players.iter().all(Option::is_none));
    }
}
