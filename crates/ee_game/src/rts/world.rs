//! `RTSWorld`'s bodies (LLE round 8, from `src/RTS Engine/RTS Engine/RTSWorld.cpp`): the world's construction,
//! the population limit split, the players' and the map's clearing, the checksum, the player and unit
//! lookups and the player slots. Simulation code (the oracle's seeds run every one of them).
//!
//! The class is `EEWorld` (`ee/EEWorld.h`: the original's pair EEWorld > RTSWorld folded into one class with no
//! virtuals, scenario/RTS lane round 3); RTSWorld's plain members are the Rust record `EeRtsWorldFields` (ee_sim
//! records.rs, a base of the class), the players' and the map's virtuals one-statement shims of `Empire Earth.cpp`
//! ([`WorldCpp`]); what were EEWorld's overrides are its Rust bodies, called directly. The record is borrowed from
//! its owner through [`WorldRecord`]: gWorld's record lock in the game, the test's own record in the tests. Reads
//! are copies; no player or map call runs while it is borrowed.

use super::roster::Roster;
use ee_sim::ids::PlayerHandle;
use ee_sim::records::EeRtsWorldFields;
use ee_sim::units::player_body::TreeBinding;

/// Player operations that need the caller's simulation session.
#[cfg(not(test))]
pub trait PlayerLifecycle {
    fn install_player(
        &mut self,
        world: usize,
        change: ee_sim::units::player_body::InstallPlayer,
        sim_world: &mut ee_sim::World,
    ) -> Option<ee_sim::ids::TechTreeId>;
    fn player_delete(&mut self, player: usize, sim_world: &mut ee_sim::World);
    fn player_clear(&mut self, player: usize, sim_world: &mut ee_sim::World);
}

#[cfg(test)]
ee_base::seam! {
    trait PlayerLifecycle;
    @sim_world: &mut ee_sim::World; fn player_delete(player: usize) = rust::player_delete;
    @sim_world: &mut ee_sim::World; fn player_clear(player: usize) = rust::player_clear;
}

ee_base::seam! {
    trait WorldCpp;
    @sim_world: &mut ee_sim::World; fn map_delete(map: usize) = rust::map_delete;
    @sim_world: &mut ee_sim::World; fn update_population_limit(world: usize, recount: bool) = rust::update_population_limit;
}

/// The calls [`WorldCpp`] answers in Rust: what were the world's virtuals (EEWorld's bodies).
#[cfg(not(test))]
mod rust {
    /// `delete (EEMap*)map`
    pub fn map_delete(map: usize, _sim_world: &mut ee_sim::World) {
        if map != 0 {
            unreachable!("owned WorldHost deletes maps ({map:#x})");
        }
    }
    /// `UpdatePlayerPopulationLimit` (EEWorld inherited RTSWorld's)
    pub fn update_population_limit(world: usize, recount: bool, sim_world: &mut ee_sim::World) {
        super::update_population_limit(world, recount, sim_world)
    }
    /// `EEPlayer::GetChecksum` (player_rest.rs)
    pub fn player_checksum(
        player: usize,
        checksum: &mut ee_base::error::checksum::ErrorChecksum,
        sim_world: &ee_sim::World,
    ) {
        let Some(player) = ee_sim::ids::PlayerHandle::from_raw(player) else { return };
        let pending = ee_sim::units::player_rest::checksum(sim_world, player, checksum);
        for (label, value) in pending.verified() {
            checksum.add(label, value);
        }
    }
}

/// The players array's length (`mPlayers[17]`).
const PLAYERS: usize = 17;

/// The world's record (`RTSWorld`'s first base), borrowed from its owner for one change. `edit` must not reach the
/// world again: the game's record lock panics a nested access.
pub trait WorldRecord {
    /// Change anything but the player slots and their count.
    fn edit_record<R>(&mut self, world: usize, edit: impl FnOnce(&mut EeRtsWorldFields) -> R) -> R;
}

/// The player slots of the world's record, which the network reads as well ([`super::roster`]).
pub trait WorldRoster: WorldRecord {
    fn edit_roster<R>(&mut self, edit: impl FnOnce(&mut Roster<'_>) -> R, sim_world: &mut ee_sim::World) -> R;
}

#[cfg(not(test))]
struct SessionRecord<'a>(&'a ee_sim::world::game_hooks::SharedWorld);

#[cfg(not(test))]
impl WorldRecord for SessionRecord<'_> {
    fn edit_record<R>(&mut self, world: usize, edit: impl FnOnce(&mut EeRtsWorldFields) -> R) -> R {
        assert_eq!(world, crate::gamecpp::records::world_handle(self.0));
        crate::gamecpp::records::with_world_rts_mut(self.0, edit)
    }
}

/// A copy of the world's record.
fn record<C: WorldRecord>(c: &mut C, world: usize) -> EeRtsWorldFields {
    c.edit_record(world, |r| *r)
}
fn player<C: WorldRecord>(c: &mut C, world: usize, i: usize) -> usize {
    record(c, world).mPlayers[i] as usize
}
fn set_player_slot<C: WorldRoster + PlayerLifecycle>(
    c: &mut C,
    world: usize,
    i: usize,
    p: usize,
    binding: TreeBinding,
    sim_world: &mut ee_sim::World,
) -> Option<ee_sim::ids::TechTreeId> {
    #[cfg(not(test))]
    {
        let slot = ee_sim::ids::PlayerId::from_index(i).expect("RTS player slot");
        c.install_player(
            world,
            ee_sim::units::player_body::InstallPlayer {
                slot: Some(slot),
                handle: PlayerHandle::from_u64(p as u64),
                binding,
            },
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

fn count<C: WorldRecord>(c: &mut C, world: usize) -> u32 {
    record(c, world).mNumPlayers
}

/// `RTSWorld::RTSWorld` initializes an empty world with the default population limit.
pub fn construct<C: WorldRoster>(c: &mut C, world: usize, sim_world: &mut ee_sim::World) {
    c.edit_roster(|r| r.clear(), sim_world);
    c.edit_record(world, |r| {
        r.mGameSpeed = 1.0;
        r.mCameraYaw = 0.0;
        r.mMap = 0;
        r.mCameraPitch = 0.0;
        r.mPopulationLimit = crate::app::game_options::DEFAULT_UNIT_LIMIT as i32;
    });
}

/// Preserve slot order, including holes, and exclude player zero.
fn population_roster(fields: &EeRtsWorldFields) -> [Option<PlayerHandle>; PLAYERS - 1] {
    let mut roster = [None; PLAYERS - 1];
    for (slot, handle) in roster.iter_mut().zip(fields.mPlayers.iter().take(fields.mNumPlayers as usize).skip(1)) {
        *slot = PlayerHandle::from_raw(*handle);
    }
    roster
}

/// An empty roster can be published before a simulation is installed.
#[cfg(not(test))]
fn update_population_limit(world: usize, recount: bool, sim_world: &mut ee_sim::World) {
    use crate::gamecpp::records::{with_world_rts_mut, world_rts};
    let _ = world;
    let fields = world_rts(&sim_world.shared);
    let roster: Vec<_> = population_roster(&fields).into_iter().flatten().collect();
    if roster.is_empty() {
        with_world_rts_mut(&sim_world.shared, |r| r.mPlayerPopulationLimit = 0);
        return;
    }
    // (the recount does not read the limit: it is published once the update returns)
    let mut limit = fields.mPlayerPopulationLimit;
    ({
        let arena = &mut *sim_world;
        ee_sim::units::player_units::update_population_limit(
            arena,
            &roster,
            fields.mPopulationLimit,
            &mut limit,
            recount,
        );
    });
    with_world_rts_mut(&sim_world.shared, |r| r.mPlayerPopulationLimit = limit);
}

/// `RTSWorld::Clear`: every player deleted, then the map.
pub fn clear<C: WorldCpp + WorldRoster + PlayerLifecycle>(c: &mut C, world: usize, sim_world: &mut ee_sim::World) {
    for i in 0..PLAYERS {
        let p = player(c, world, i);
        if p != 0 {
            c.player_delete(p, sim_world);
        }
        set_player_slot(c, world, i, 0, TreeBinding::Keep, sim_world);
    }
    delete_map(c, world, sim_world);
}

fn delete_map<C: WorldCpp + WorldRecord>(c: &mut C, world: usize, sim_world: &mut ee_sim::World) {
    let map = record(c, world).mMap as usize;
    if map != 0 {
        c.map_delete(map, sim_world);
    }
    c.edit_record(world, |r| r.mMap = 0);
}

/// `RTSWorld::Reset`: every player cleared (kept), the map deleted.
pub fn reset<C: WorldCpp + WorldRecord + PlayerLifecycle>(c: &mut C, world: usize, sim_world: &mut ee_sim::World) {
    for i in 0..PLAYERS {
        let p = player(c, world, i);
        if p != 0 {
            c.player_clear(p, sim_world);
        }
    }
    delete_map(c, world, sim_world);
}

/// `RTSWorld::GetChecksum`: every player's, then ("RTSWorld", the player count) (the map's was empty).
pub fn checksum<C: WorldRecord>(
    c: &mut C,
    world: usize,
    checksum: &mut ee_base::error::checksum::ErrorChecksum,
    mut player_checksum: impl FnMut(usize, &mut ee_base::error::checksum::ErrorChecksum),
) {
    for i in 0..count(c, world) as usize {
        let p = player(c, world, i);
        if p != 0 {
            player_checksum(p, checksum);
        }
    }
    // (the map adds nothing: RTSMap's GetChecksum was empty)
    checksum.add(b"RTSWorld", count(c, world));
}

/// `RTSWorld::GetPlayerIndex`: the last index of the player among the counted ones, -1 if absent.
pub fn player_index<C: WorldRecord>(c: &mut C, world: usize, wanted: usize) -> i32 {
    let mut result = -1;
    for i in 0..count(c, world) as usize {
        if player(c, world, i) == wanted {
            result = i as i32;
        }
    }
    result
}

/// `RTSWorld::GetUnit`: the unit of an id through its player (the id's top byte), NULL past the counted players.
pub(crate) fn unit(roster: &EeRtsWorldFields, id: u32, sim_world: &ee_sim::World) -> usize {
    let index = (id >> 24) as usize;
    if index >= roster.mNumPlayers as usize {
        return 0;
    }
    ee_sim::ids::PlayerHandle::from_raw(roster.mPlayers[index])
        .and_then(|player| ee_sim::units::player_units::player_unit_in(sim_world, player, id))
        .map_or(0, |record| record.as_handle() as usize)
}

/// `RTSWorld::SetPlayer`: the old player deleted unless it is the same one.
pub fn set_player<C: WorldRoster + PlayerLifecycle>(
    c: &mut C,
    world: usize,
    index: usize,
    p: usize,
    binding: TreeBinding,
    sim_world: &mut ee_sim::World,
) -> Option<ee_sim::ids::TechTreeId> {
    let old = player(c, world, index);
    if p == old {
        #[cfg(not(test))]
        if matches!(binding, TreeBinding::Bind) {
            return c.install_player(
                world,
                ee_sim::units::player_body::InstallPlayer {
                    slot: None,
                    handle: PlayerHandle::from_u64(p as u64),
                    binding,
                },
                sim_world,
            );
        }
        return None;
    }
    if old != 0 {
        c.player_delete(old, sim_world);
    }
    set_player_slot(c, world, index, p, binding, sim_world)
}

/// `RTSWorld::SetNumPlayers`: the count, then the limit re-split with a recount (a virtual).
pub fn set_num_players<C: WorldCpp + WorldRoster>(c: &mut C, world: usize, n: u32, sim_world: &mut ee_sim::World) {
    c.edit_roster(|r| r.set_count(n), sim_world);
    c.update_population_limit(world, true, sim_world);
}

/// `gWorld.GetUnit(id)`: the unit of an id in the one world, 0 if none (the unit tests have no world).
pub fn g_world_unit(id: u32, sim_world: &ee_sim::World) -> usize {
    #[cfg(not(test))]
    {
        unit(&crate::gamecpp::records::world_rts(&sim_world.shared), id, sim_world)
    }
    #[cfg(test)]
    {
        let _ = id;
        0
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
                    let player = PlayerHandle::opt_raw(change.handle);
                    self.0.edit_roster(|r| r.set_player(slot.index(), player), arena);
                }
                change.install(arena)
            };
            drop(old);
            tree
        }
        fn player_delete(&mut self, player: usize, sim_world: &mut ee_sim::World) {
            crate::gamecpp::player_alloc::delete(self.0, player, sim_world);
        }
        fn player_clear(&mut self, player: usize, sim_world: &mut ee_sim::World) {
            if let Some(player) = ee_sim::ids::PlayerHandle::from_raw(player) {
                ee_sim::units::player_kind::clear(self.0, player, sim_world);
            }
        }
    }

    impl WorldRecord for WorldHost<'_> {
        fn edit_record<R>(&mut self, world: usize, edit: impl FnOnce(&mut EeRtsWorldFields) -> R) -> R {
            SessionRecord(&self.0.shared()).edit_record(world, edit)
        }
    }

    impl WorldRoster for WorldHost<'_> {
        fn edit_roster<R>(&mut self, edit: impl FnOnce(&mut Roster<'_>) -> R, sim_world: &mut ee_sim::World) -> R {
            self.0.edit_roster(edit, sim_world)
        }
    }

    impl WorldCpp for WorldHost<'_> {
        fn map_delete(&mut self, map: usize, sim_world: &mut ee_sim::World) {
            if map != 0 {
                crate::gamecpp::app_direct_ops::st_delete_map(self.0, map, sim_world);
            }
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
    pub fn checksum_direct(
        world: usize,
        checksum: &mut ee_base::error::checksum::ErrorChecksum,
        sim_world: &ee_sim::World,
    ) {
        super::checksum(&mut SessionRecord(&sim_world.shared), world, checksum, |player, checksum| {
            rust::player_checksum(player, checksum, sim_world);
        })
    }

    /// `RTSWorld::SetPlayer`.
    pub fn set_player_direct(
        owner: &crate::sim_world::WorldCell,
        world: usize,
        index: usize,
        player: usize,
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
        fn edit_record<R>(&mut self, world: usize, edit: impl FnOnce(&mut EeRtsWorldFields) -> R) -> R {
            assert_eq!(world, 1);
            edit(&mut self.w.borrow_mut())
        }
    }

    impl WorldRoster for Host {
        fn edit_roster<R>(&mut self, edit: impl FnOnce(&mut Roster<'_>) -> R, _: &mut ee_sim::World) -> R {
            self.present.edit(&mut self.w.borrow_mut(), edit)
        }
    }

    impl WorldCpp for Host {
        fn map_delete(&mut self, map: usize, sim_world: &mut ee_sim::World) {
            self.idle();
            self.c.map_delete(map, sim_world)
        }
        fn update_population_limit(&mut self, world: usize, recount: bool, sim_world: &mut ee_sim::World) {
            self.idle();
            self.c.update_population_limit(world, recount, sim_world)
        }
    }

    impl PlayerLifecycle for Host {
        fn player_delete(&mut self, player: usize, sim_world: &mut ee_sim::World) {
            self.idle();
            self.c.player_delete(player, sim_world)
        }
        fn player_clear(&mut self, player: usize, sim_world: &mut ee_sim::World) {
            self.idle();
            self.c.player_clear(player, sim_world)
        }
    }

    fn host(w: Box<World>) -> Host {
        Host { c: Fake::default(), w: RefCell::new(w), present: Default::default() }
    }

    fn world() -> Box<World> {
        let mut w = Box::new(World::default());
        w.mPlayers[0] = 10;
        w.mPlayers[1] = 11;
        w.mPlayers[3] = 13;
        w.mNumPlayers = 4;
        w.mPopulationLimit = 800;
        w.mMap = 0x70;
        w
    }

    #[test]
    fn population_uses_only_published_non_gaia_slots() {
        let mut w = world();
        assert_eq!(population_roster(&w)[..4], [PlayerHandle::from_raw(11), None, PlayerHandle::from_raw(13), None]);
        w.mNumPlayers = 2;
        assert_eq!(population_roster(&w)[..4], [PlayerHandle::from_raw(11), None, None, None]);
        w.mNumPlayers = 0;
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
            record.rts.mUnitID = id;
            let (_, handle) = world.units_mut().insert(record, false);
            player.buckets[5].first = handle as usize;
            player.buckets[5].count = 1;
            roster.mPlayers[3] = world.name_player(&mut player).raw();
            world.register_unplaced_player(player);
            handle
        });
        assert_eq!(simulation.inspect(std::panic::Location::caller(), |w| unit(&roster, id, w)), handle as usize);
        assert_eq!(simulation.inspect(std::panic::Location::caller(), |w| unit(&roster, id + 128, w)), 0);
        roster.mNumPlayers = 3;
        assert_eq!(simulation.inspect(std::panic::Location::caller(), |w| unit(&roster, id, w)), 0);
    }

    #[test]
    fn lookups_checksum_and_slots() {
        let sim_world = &mut ee_sim::World::new();
        let mut c = host(world());
        assert_eq!(player_index(&mut c, 1, 13), 3);
        assert_eq!(player_index(&mut c, 1, 99), -1);
        let mut sum = ee_base::error::checksum::ErrorChecksum::new(true);
        let mut players = Vec::new();
        checksum(&mut c, 1, &mut sum, |player, _| players.push(player));
        assert_eq!(players.len(), 3);
        assert_eq!(sum.entries.len(), 1);
        assert_eq!(sum.entries[0].description, b"RTSWorld");
        assert_eq!(sum.total(), count(&mut c, 1));
        set_player(&mut c, 1, 3, 13, TreeBinding::Bind, sim_world);
        assert_eq!(c.c.count("player_delete"), 0);
        set_player(&mut c, 1, 3, 14, TreeBinding::Bind, sim_world);
        assert!(c.c.calls().contains("player_delete(13)"));
        assert_eq!(c.w.borrow().mPlayers[3] as usize, 14);
        set_num_players(&mut c, 1, 2, sim_world);
        assert_eq!(c.w.borrow().mNumPlayers, 2);
        assert!(c.c.calls().contains("update_population_limit(1, true)"));
    }

    #[test]
    fn clear_deletes_and_reset_keeps_the_players() {
        let sim_world = &mut ee_sim::World::new();
        let mut c = host(world());
        reset(&mut c, 1, sim_world);
        assert_eq!(c.c.count("player_clear"), 3);
        assert!(c.w.borrow().mMap == 0);
        assert_eq!(c.w.borrow().mPlayers[1] as usize, 11);
        c.w.borrow_mut().mMap = 0x71;
        clear(&mut c, 1, sim_world);
        assert_eq!(c.c.count("player_delete"), 3);
        assert!(c.w.borrow().mPlayers.iter().all(|p| *p == 0));
        assert!(c.c.calls().contains("map_delete(113)"));
    }

    /// The roster of an installed World, changed as the game does: through its session.
    struct Installed<'a>(&'a crate::sim_world::WorldCell);

    impl WorldRecord for Installed<'_> {
        fn edit_record<R>(&mut self, _: usize, edit: impl FnOnce(&mut EeRtsWorldFields) -> R) -> R {
            crate::gamecpp::records::with_world_rts_mut(&self.0.shared(), edit)
        }
    }
    impl WorldRoster for Installed<'_> {
        fn edit_roster<R>(&mut self, edit: impl FnOnce(&mut Roster<'_>) -> R, sim_world: &mut ee_sim::World) -> R {
            self.0.edit_roster(edit, sim_world)
        }
    }
    impl PlayerLifecycle for Installed<'_> {
        fn player_delete(&mut self, _: usize, _: &mut ee_sim::World) {}
        fn player_clear(&mut self, _: usize, _: &mut ee_sim::World) {}
    }
    impl WorldCpp for Installed<'_> {
        fn map_delete(&mut self, _: usize, _: &mut ee_sim::World) {}
        fn update_population_limit(&mut self, _: usize, _: bool, _: &mut ee_sim::World) {}
    }

    /// The network's thread reads the mask while this one still has the World, so the reader cannot have waited for it.
    #[test]
    fn the_network_sees_each_roster_change_without_the_world() {
        let cell = crate::sim_world::WorldCell::isolated();
        let seen = || {
            std::thread::scope(|threads| {
                let reader = threads.spawn(|| (0..=u8::MAX).filter(|&i| cell.present.has(i)).collect::<Vec<_>>());
                reader.join().unwrap()
            })
        };
        let c = &mut Installed(&cell);
        cell.update(std::panic::Location::caller(), |world| {
            construct(c, 1, world);
            assert!(seen().is_empty());
            // a new game: a filled slot counts once the count reaches it
            set_player(c, 1, 0, 10, TreeBinding::Keep, world);
            set_player(c, 1, 1, 11, TreeBinding::Keep, world);
            assert!(seen().is_empty());
            set_num_players(c, 1, 2, world);
            assert_eq!(seen(), [0, 1]);
            // a player joins, and leaves
            set_player(c, 1, 2, 12, TreeBinding::Keep, world);
            set_num_players(c, 1, 3, world);
            assert_eq!(seen(), [0, 1, 2]);
            set_player(c, 1, 1, 0, TreeBinding::Keep, world);
            assert_eq!(seen(), [0, 2]);
            // a load clears the world, then installs the saved players with their holes
            clear(c, 1, world);
            assert!(seen().is_empty());
            set_num_players(c, 1, 17, world);
            for (slot, player) in [(0, 20), (3, 23), (16, 36)] {
                set_player(c, 1, slot, player, TreeBinding::Keep, world);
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
            crate::gamecpp::records::with_world_rts_mut(&cell.shared(), |r| r.mNumPlayers = 3)
        });
        assert!(std::panic::catch_unwind(edit).is_err());
    }

    #[test]
    fn construction_leaves_an_empty_world_with_the_default_limit() {
        let mut c = host(world());
        construct(&mut c, 1, &mut ee_sim::World::new());
        let r = **c.w.borrow();
        assert_eq!((r.mGameSpeed, r.mNumPlayers, r.mPopulationLimit), (1.0, 0, 2000));
        assert!(r.mMap == 0 && r.mPlayers.iter().all(|p| *p == 0));
    }
}
