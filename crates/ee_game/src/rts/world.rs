//! `RTSWorld`'s bodies (LLE round 8, from `src/RTS Engine/RTS Engine/RTSWorld.cpp`): the world's construction and
//! teardown, the population limit split, the players' and the map's clearing, the checksum, the player and unit
//! lookups and the player slots. Simulation code (the oracle's seeds run every one of them).
//!
//! The class is `EEWorld` (`ee/EEWorld.h`: the original's pair EEWorld > RTSWorld folded into one class with no
//! virtuals, scenario/RTS lane round 3); RTSWorld's plain members are the Rust record `EeRtsWorldFields` (ee_sim
//! records.rs, a base of the class, reached through the C++ cast), the players' and the map's virtuals one-statement
//! shims of `Empire Earth.cpp` ([`WorldCpp`]); what were EEWorld's overrides are its Rust bodies, called directly.

use core::ffi::c_void;

use ee_sim::records::EeRtsWorldFields;
use ee_sim::units::player_body::TreeBinding;

/// Player operations that need the caller's simulation session.
#[cfg(not(test))]
pub trait PlayerLifecycle {
    fn install_player(
        &mut self,
        world: usize,
        change: ee_sim::units::player_body::InstallPlayer,
    ) -> Option<ee_sim::ids::TechTreeId>;
    fn player_delete(&mut self, player: usize);
    fn player_clear(&mut self, player: usize);
    fn player_checksum(&mut self, player: usize, checksum: usize);
}

#[cfg(test)]
ee_base::seam! {
    trait PlayerLifecycle;
    fn player_delete(player: usize) = rust::player_delete;
    fn player_clear(player: usize) = rust::player_clear;
    fn player_checksum(player: usize, checksum: usize) = rust::player_checksum;
}

ee_base::seam! {
    trait WorldCpp;
    fn fields(world: usize) -> *mut EeRtsWorldFields = rust::fields;
    fn map_delete(map: usize) = rust::map_delete;
    fn checksum_add_world(checksum: usize, players: u32) = rust::checksum_add_world;
    fn update_population_limit(world: usize, recount: bool) = rust::update_population_limit;
}

/// The calls [`WorldCpp`] answers in Rust: what were the world's virtuals (EEWorld's bodies).
#[cfg(not(test))]
mod rust {
    use ee_sim::records::EeRtsWorldFields;
    /// `EEWorld` derives from `EeRtsWorldFields` at offset 0 (no virtuals).
    pub fn fields(world: usize) -> *mut EeRtsWorldFields {
        world as *mut EeRtsWorldFields
    }
    /// `delete (EEMap*)map`
    pub fn map_delete(map: usize) {
        if map != 0 {
            unreachable!("owned WorldHost deletes maps ({map:#x})");
        }
    }
    struct Checksum(usize);

    impl Checksum {
        fn target(&mut self) -> &mut ee_base::error::checksum::ErrorChecksum {
            // SAFETY: RTSWorld supplies a live ESChecksum whose first member
            // points to the output. Each borrow ends before any game callback.
            unsafe { &mut **(self.0 as *const *mut ee_base::error::checksum::ErrorChecksum) }
        }
    }
    pub fn checksum_add_world(checksum: usize, players: u32) {
        Checksum(checksum).target().add(b"RTSWorld", players);
    }
    /// `UpdatePlayerPopulationLimit` (EEWorld inherited RTSWorld's)
    pub fn update_population_limit(world: usize, recount: bool) {
        super::update_population_limit(crate::sim_world::cell(), world, recount)
    }
    /// `EEPlayer::GetChecksum` (player_rest.rs)
    pub fn player_checksum(owner: &crate::sim_world::WorldCell, player: usize, checksum: usize) {
        let mut output = Checksum(checksum);
        let pending = owner.inspect(std::panic::Location::caller(), |world| {
            ee_sim::units::player_rest::checksum(world, player as u64, output.target())
        });
        for (label, value) in pending.verified() {
            output.target().add(label, value);
        }
    }
}

/// The players array's length (`mPlayers[17]`).
const PLAYERS: usize = 17;

/// The world's record (`RTSWorld`'s first base).
fn f<'a, C: WorldCpp>(c: &mut C, world: usize) -> &'a mut EeRtsWorldFields {
    crate::gamecpp::records::at_head_mut(c.fields(world) as usize, 0)
}
fn player<C: WorldCpp>(c: &mut C, world: usize, i: usize) -> usize {
    f(c, world).mPlayers[i] as usize
}
fn set_player_slot<C: WorldCpp + PlayerLifecycle>(
    c: &mut C,
    world: usize,
    i: usize,
    p: usize,
    binding: TreeBinding,
) -> Option<ee_sim::ids::TechTreeId> {
    #[cfg(not(test))]
    {
        let slot = ee_sim::ids::PlayerId::from_index(i).expect("RTS player slot");
        c.install_player(
            world,
            ee_sim::units::player_body::InstallPlayer { slot: Some(slot), handle: p as u64, binding },
        )
    }
    #[cfg(test)]
    {
        f(c, world).mPlayers[i] = p as *mut _;
        let _ = binding;
        None
    }
}

fn count<C: WorldCpp>(c: &mut C, world: usize) -> u32 {
    f(c, world).mNumPlayers
}

/// `RTSWorld::RTSWorld`: the lock, no players or map, normal game speed and view, a population limit of 800.
pub fn construct<C: WorldCpp>(
    c: &mut C,
    world: usize,
    new_lock: &mut dyn FnMut() -> Result<*mut c_void, i32>,
    verify: &mut dyn FnMut(bool),
) {
    let r = f(c, world);
    match new_lock() {
        Ok(lock) => {
            r.mLock = lock.cast();
            verify(true);
        }
        Err(_) => verify(false),
    }
    r.mPlayers = [core::ptr::null_mut(); PLAYERS];
    r.mGameSpeed = 1.0;
    r.mCameraYaw = 0.0;
    r.mMap = core::ptr::null_mut();
    r.mCameraPitch = 0.0;
    r.mNumPlayers = 0;
    r.mPopulationLimit = 800;
}

/// `RTSWorld::~RTSWorld`: the lock, then the map.
pub fn destruct<C: WorldCpp>(c: &mut C, world: usize, free_lock: &mut dyn FnMut(*mut c_void)) {
    free_lock(f(c, world).mLock as *mut c_void);
    let map = f(c, world).mMap as usize;
    if map != 0 {
        c.map_delete(map);
    }
}

/// Preserve slot order, including holes, and exclude player zero.
fn population_roster(fields: &EeRtsWorldFields) -> [u64; PLAYERS - 1] {
    let mut roster = [0; PLAYERS - 1];
    for (slot, handle) in roster.iter_mut().zip(fields.mPlayers.iter().take(fields.mNumPlayers as usize).skip(1)) {
        *slot = handle.addr() as u64;
    }
    roster
}

/// An empty roster can be published before a simulation is installed.
#[cfg(not(test))]
fn update_population_limit(owner: &crate::sim_world::WorldCell, world: usize, recount: bool) {
    use crate::gamecpp::records::{with_world_rts_mut, world_rts};
    let _ = world;
    let fields = world_rts();
    let roster = population_roster(&fields);
    if roster.iter().all(|&p| p == 0) {
        with_world_rts_mut(|r| r.mPlayerPopulationLimit = 0);
        return;
    }
    // (the recount does not read the limit: it is published once the update returns)
    let mut limit = fields.mPlayerPopulationLimit;
    owner.update(std::panic::Location::caller(), |arena| {
        ee_sim::units::player_units::update_population_limit(
            arena,
            &roster,
            fields.mPopulationLimit,
            &mut limit,
            recount,
        );
    });
    with_world_rts_mut(|r| r.mPlayerPopulationLimit = limit);
}

/// `RTSWorld::Clear`: every player deleted, then the map.
pub fn clear<C: WorldCpp + PlayerLifecycle>(c: &mut C, world: usize) {
    for i in 0..PLAYERS {
        let p = player(c, world, i);
        if p != 0 {
            c.player_delete(p);
        }
        set_player_slot(c, world, i, 0, TreeBinding::Keep);
    }
    delete_map(c, world);
}

fn delete_map<C: WorldCpp>(c: &mut C, world: usize) {
    let map = f(c, world).mMap as usize;
    if map != 0 {
        c.map_delete(map);
    }
    f(c, world).mMap = core::ptr::null_mut();
}

/// `RTSWorld::Reset`: every player cleared (kept), the map deleted.
pub fn reset<C: WorldCpp + PlayerLifecycle>(c: &mut C, world: usize) {
    for i in 0..PLAYERS {
        let p = player(c, world, i);
        if p != 0 {
            c.player_clear(p);
        }
    }
    delete_map(c, world);
}

/// `RTSWorld::GetChecksum`: every player's, then ("RTSWorld", the player count) (the map's was empty).
pub fn checksum<C: WorldCpp + PlayerLifecycle>(c: &mut C, world: usize, checksum: usize) {
    for i in 0..count(c, world) as usize {
        let p = player(c, world, i);
        if p != 0 {
            c.player_checksum(p, checksum);
        }
    }
    // (the map adds nothing: RTSMap's GetChecksum was empty)
    let n = count(c, world);
    c.checksum_add_world(checksum, n);
}

/// `RTSWorld::GetPlayerIndex`: the last index of the player among the counted ones, -1 if absent.
pub fn player_index<C: WorldCpp>(c: &mut C, world: usize, wanted: usize) -> i32 {
    let mut result = -1;
    for i in 0..count(c, world) as usize {
        if player(c, world, i) == wanted {
            result = i as i32;
        }
    }
    result
}

/// `RTSWorld::GetUnit`: the unit of an id through its player (the id's top byte), NULL past the counted players.
pub(crate) fn unit(owner: &crate::sim_world::WorldCell, roster: &EeRtsWorldFields, id: u32) -> usize {
    let index = (id >> 24) as usize;
    if index >= roster.mNumPlayers as usize {
        return 0;
    }
    let player = roster.mPlayers[index].addr() as u64;
    owner.inspect(std::panic::Location::caller(), |world| {
        ee_sim::units::player_units::player_unit_in(world, player, id).map_or(0, |record| record.as_handle() as usize)
    })
}

/// `RTSWorld::SetPlayer`: the old player deleted unless it is the same one.
pub fn set_player<C: WorldCpp + PlayerLifecycle>(
    c: &mut C,
    world: usize,
    index: usize,
    p: usize,
    binding: TreeBinding,
) -> Option<ee_sim::ids::TechTreeId> {
    let old = player(c, world, index);
    if p == old {
        #[cfg(not(test))]
        if matches!(binding, TreeBinding::Bind) {
            return c.install_player(
                world,
                ee_sim::units::player_body::InstallPlayer { slot: None, handle: p as u64, binding },
            );
        }
        return None;
    }
    if old != 0 {
        c.player_delete(old);
    }
    set_player_slot(c, world, index, p, binding)
}

/// `RTSWorld::SetNumPlayers`: the count, then the limit re-split with a recount (a virtual).
pub fn set_num_players<C: WorldCpp>(c: &mut C, world: usize, n: u32) {
    f(c, world).mNumPlayers = n;
    c.update_population_limit(world, true);
}

/// `gWorld.GetUnit(id)`: the unit of an id in the one world, 0 if none (the unit tests have no world).
pub fn g_world_unit(id: u32) -> usize {
    #[cfg(not(test))]
    {
        unit(crate::sim_world::cell(), &crate::gamecpp::records::world_rts(), id)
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
    use ee_base::seam::Live as Ffi;

    /// `RTSWorld::RTSWorld`.
    pub fn construct_direct(world: usize) {
        crate::sim_world::mark_lock_ready(true);
        let mut lock = || Ok(core::ptr::null_mut());
        let mut verify = |ok: bool| {
            if !ok {
                ee_base::error::verify(
                    "C:\\EEX\\RTS Engine\\RTS Engine\\RTSWorld.cpp",
                    49,
                    "TSScheduler::CreateReadWriteLock(this->mLock) == keseOK",
                );
            }
        };
        construct(&mut Ffi, world, &mut lock, &mut verify)
    }

    struct WorldHost<'a>(&'a crate::sim_world::WorldCell);

    impl PlayerLifecycle for WorldHost<'_> {
        fn install_player(
            &mut self,
            _world: usize,
            change: ee_sim::units::player_body::InstallPlayer,
        ) -> Option<ee_sim::ids::TechTreeId> {
            // Publish both slot records under one borrow. Release the old
            // allocation only after the simulation is unlocked.
            let (old, tree) = self.0.update(std::panic::Location::caller(), |arena| {
                if let Some(slot) = change.slot {
                    let player = std::ptr::with_exposed_provenance_mut(change.handle as usize);
                    crate::gamecpp::records::with_world_rts_mut(|r| r.mPlayers[slot.index()] = player);
                }
                change.install(arena)
            });
            drop(old);
            tree
        }
        fn player_checksum(&mut self, player: usize, checksum: usize) {
            rust::player_checksum(self.0, player, checksum);
        }
        fn player_delete(&mut self, player: usize) {
            crate::gamecpp::player_alloc::delete(self.0, player);
        }
        fn player_clear(&mut self, player: usize) {
            ee_sim::units::player_kind::clear(self.0, player as u64);
        }
    }

    impl WorldCpp for WorldHost<'_> {
        fn fields(&mut self, world: usize) -> *mut EeRtsWorldFields {
            Ffi.fields(world)
        }
        fn map_delete(&mut self, map: usize) {
            if map != 0 {
                crate::gamecpp::app_direct_ops::st_delete_map(self.0, map);
            }
        }
        fn checksum_add_world(&mut self, checksum: usize, players: u32) {
            Ffi.checksum_add_world(checksum, players);
        }
        fn update_population_limit(&mut self, world: usize, recount: bool) {
            super::update_population_limit(self.0, world, recount);
        }
    }

    /// `RTSWorld::Clear`.
    pub fn clear_direct(owner: &crate::sim_world::WorldCell, world: usize) {
        clear(&mut WorldHost(owner), world)
    }

    /// `RTSWorld::Reset`.
    pub fn reset_direct(owner: &crate::sim_world::WorldCell, world: usize) {
        reset(&mut WorldHost(owner), world)
    }

    /// `RTSWorld::GetChecksum`.
    pub fn checksum_direct(world: usize, checksum: usize) {
        super::checksum(&mut WorldHost(crate::sim_world::cell()), world, checksum)
    }

    /// `RTSWorld::SetPlayer`.
    pub fn set_player_direct(
        owner: &crate::sim_world::WorldCell,
        world: usize,
        index: usize,
        player: usize,
        binding: TreeBinding,
    ) -> Option<ee_sim::ids::TechTreeId> {
        set_player(&mut WorldHost(owner), world, index, player, binding)
    }

    /// `RTSWorld::SetNumPlayers`.
    pub fn set_num_players_direct(world: usize, n: u32) {
        set_num_players(&mut Ffi, world, n)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use ee_base::seam::Fake;

    type World = EeRtsWorldFields;

    fn fake(w: &mut World) -> Fake {
        let mut c = Fake::default();
        c.answer("fields", &[w as *mut World as i64; 256]);
        c
    }

    fn world() -> Box<World> {
        let mut w = Box::new(World::default());
        w.mPlayers[0] = 10 as *mut _;
        w.mPlayers[1] = 11 as *mut _;
        w.mPlayers[3] = 13 as *mut _;
        w.mNumPlayers = 4;
        w.mPopulationLimit = 800;
        w.mMap = 0x70 as *mut _;
        w
    }

    #[test]
    fn population_uses_only_published_non_gaia_slots() {
        let mut w = world();
        assert_eq!(&population_roster(&w)[..4], &[11, 0, 13, 0]);
        w.mNumPlayers = 2;
        assert_eq!(&population_roster(&w)[..4], &[11, 0, 0, 0]);
        w.mNumPlayers = 0;
        assert_eq!(population_roster(&w), [0; PLAYERS - 1]);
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
            roster.mPlayers[3] = std::ptr::from_mut(player.as_mut()).cast();
            world.register_unplaced_player(player);
            handle
        });
        assert_eq!(unit(&simulation, &roster, id), handle as usize);
        assert_eq!(unit(&simulation, &roster, id + 128), 0);
        roster.mNumPlayers = 3;
        assert_eq!(unit(&simulation, &roster, id), 0);
    }

    #[test]
    fn lookups_checksum_and_slots() {
        let mut w = world();
        let mut c = fake(&mut w);
        assert_eq!(player_index(&mut c, 1, 13), 3);
        assert_eq!(player_index(&mut c, 1, 99), -1);
        let mut c = fake(&mut w);
        checksum(&mut c, 1, 9);
        let names: Vec<&str> =
            c.log.iter().map(|l| l.split('(').next().unwrap()).filter(|n| n.contains("checksum")).collect();
        assert_eq!(names, ["player_checksum", "player_checksum", "player_checksum", "checksum_add_world"]);
        let mut c = fake(&mut w);
        set_player(&mut c, 1, 3, 13, TreeBinding::Bind);
        assert_eq!(c.count("player_delete"), 0);
        set_player(&mut c, 1, 3, 14, TreeBinding::Bind);
        assert!(c.calls().contains("player_delete(13)"));
        assert_eq!(w.mPlayers[3] as usize, 14);
    }

    #[test]
    fn clear_deletes_and_reset_keeps_the_players() {
        let mut w = world();
        let mut c = fake(&mut w);
        reset(&mut c, 1);
        assert_eq!(c.count("player_clear"), 3);
        assert!(w.mMap.is_null());
        assert_eq!(w.mPlayers[1] as usize, 11);
        w.mMap = 0x71 as *mut _;
        let mut c = fake(&mut w);
        clear(&mut c, 1);
        assert_eq!(c.count("player_delete"), 3);
        assert!(w.mPlayers.iter().all(|p| p.is_null()));
        assert!(c.calls().contains("map_delete(113)"));
    }
}
