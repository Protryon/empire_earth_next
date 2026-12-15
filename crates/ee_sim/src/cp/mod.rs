//! The computer player and its economy (the AI Thread's port, lane B): what of `EEComputerPlayer`, its placement,
//! resource centres, towns, herds and the influence table moved into Rust whole.
//!
//! - `fields`: `EEComputerPlayer`'s plain members as the record the class derives from ([`fields::EeCpFields`]);
//! - `objects`: its pointer members and engine, the record after it ([`objects::EeCpObjects`]);
//! - `influence`: `EEInfluenceTable` whole (the regions' influence by player, the enemies' sums);
//! - `init`: `Init`'s tuning values from the behaviour table;
//! - `save`: the class's `Load` and `Save` (one field order for both);
//! - `player`: the per-difficulty scales, their setters, `ScaleCost`, `SetNextAttackTime`, `RestoreManagers`' fields;
//! - `timers`: the experiments' timers (Rust's) and the resource state's save blocks;
//! - `file`: the saved game's primitives as these loads and saves use them;
//! - `placement`: `EECPPlacement` whole (the site searches, `CanBuildAt`, the "unit near" tests, the epoch's classes,
//!   the verbs' `EECPNextPlaceSearch`); `resource_center`: `EECPResourceCenter`'s bodies; `place_host`: the world
//!   both ask ([`place_host::PlaceHost`]); `place_game`: its game host and their C ABI;
//! - `events`: `EEComputerPlayer`'s own bodies (the population cap, the centres' grouping, the favourite types,
//!   the civilization's pick, the retired units, the pending epoch, `AvoidsEnemies`) over [`events::PlayerHost`];
//! - `legacy_load`: the readers that step over a retail file's deleted C++ manager blocks (`EECPLegacyLoad.cpp`);
//! - `herd`: `EEHerd` whole (its members as the record the class derives from, its lists, every body) over
//!   [`herd::HerdHost`]; `herd_game`: its game host and C ABI;
//! - `town`: `EETown`'s bodies (its counters as the record the class derives from) over [`town::TownHost`];
//!   `town_game`: its game host and C ABI;
//! - `lists`: the computer player's lists (the resource centres whole, with their forwarders' PLCE records, the
//!   favourite types' history, the units to kill, the danger zones);
//! - `place_capture`: TEST ONLY, the PLCE and CPEV capture scopes (was EECPPlaceCapture.cpp);
//! - `player_game`: `EEComputerPlayer`'s members in the game (the events, the tick, the start, the load and save's
//!   C++ parts, the favourite screener, the hero count); `player_ops`: their rules;
//! - `ffi`: the C ABI the C++ calls (`rust/sim/cp.h`).

pub mod events;
#[cfg(test)]
mod events_tests;
pub mod ffi;
pub mod fields;
pub mod file;
pub mod herd;
pub mod herd_game;
#[cfg(test)]
mod herd_tests;
pub mod herd_world;
pub mod influence;
pub mod init;
pub mod legacy_load;
pub mod lists;
#[cfg(test)]
mod lists_tests;
pub mod objects;
pub mod place_capture;
pub mod place_game;
pub mod place_host;
pub mod place_world;
pub mod placement;
#[cfg(test)]
mod placement_tests;
pub mod player;
pub mod player_game;
/// cbindgen:ignore
pub mod player_ops;
pub mod player_world;
pub mod resource_center;
#[cfg(test)]
mod resource_center_tests;
pub mod save;
pub mod timers;
pub mod town;
pub mod town_game;
#[cfg(test)]
mod town_tests;
pub mod town_world;

/// Simulation-thread [`crate::world::WorldRead`] helper for `cp`.
#[cfg_attr(test, allow(dead_code))]
pub(crate) fn cp_world_read<R>(f: impl FnOnce(&crate::world::WorldRead) -> R) -> R {
    crate::units::rec::with_read(f)
}

/// One uninterrupted change to computer-player records. Return any pending
/// releases or random inputs before the game can re-enter the simulation.
pub(crate) trait Change: Sized {
    type Output;
    fn apply_in(self, world: &mut crate::World) -> Self::Output;

    #[cfg(not(test))]
    fn apply(self) -> Self::Output {
        crate::world::game_hooks::with_world_mut(|world| self.apply_in(world))
    }
}

/// Loading and save capture resolve slots in the installed roster only.
/// Direct player handles (e.g. herd save) may also refer to a staged player.
pub(crate) enum Owner {
    Player(u64),
    Installed(u64),
    Slot(u32),
}

/// Borrow all inputs to a CP query together. A projection may borrow the
/// selected player, class or map, but only owned results can leave the read.
pub(crate) trait Selection: Sized {
    type Matched<'w>;

    fn select_in(self, world: &crate::World) -> Option<Self::Matched<'_>>;

    fn read<R>(self, read: impl for<'w> FnOnce(&'w crate::World, Self::Matched<'w>) -> R) -> Option<R> {
        crate::world::game_hooks::with_world(|world| self.select_in(world).map(|matched| read(world, matched)))
    }
}

impl<A: Selection, B: Selection> Selection for (A, B) {
    type Matched<'w> = (A::Matched<'w>, B::Matched<'w>);

    fn select_in(self, world: &crate::World) -> Option<Self::Matched<'_>> {
        Some((self.0.select_in(world)?, self.1.select_in(world)?))
    }
}

impl Selection for Owner {
    type Matched<'w> = &'w crate::world::Player;

    fn select_in(self, world: &crate::World) -> Option<&crate::world::Player> {
        match self {
            Self::Player(handle) => world.player_by_handle(handle),
            Self::Installed(handle) => world.player(world.player_id_of_addr(handle as usize)?),
            Self::Slot(index) => world.player(crate::ids::PlayerId::from_index(index as usize)?),
        }
    }
}

/// Resolves a transitional unit handle to a typed [`crate::ids::UnitId`] inside an existing [`crate::World`] borrow.
#[cfg_attr(test, allow(dead_code))]
#[inline]
pub(crate) fn unit_id_in(w: &crate::World, handle: u64) -> Option<crate::ids::UnitId> {
    w.units().id_of_handle(handle)
}

/// A host argument is a handle. Across a callback retain the generational
/// key instead, so a replacement at the same address cannot be mistaken for it.
enum UnitKey {
    Handle(u64),
    Id(crate::ids::UnitId),
}

impl From<u64> for UnitKey {
    fn from(handle: u64) -> Self {
        Self::Handle(handle)
    }
}

impl From<crate::ids::UnitId> for UnitKey {
    fn from(id: crate::ids::UnitId) -> Self {
        Self::Id(id)
    }
}

impl Selection for UnitKey {
    type Matched<'w> = crate::ids::UnitId;

    fn select_in(self, world: &crate::World) -> Option<crate::ids::UnitId> {
        match self {
            Self::Handle(handle) => unit_id_in(world, handle),
            Self::Id(id) => Some(id),
        }
    }
}

#[cfg(not(test))]
struct EditUnit<F>(UnitKey, F);

#[cfg(not(test))]
impl<F: FnOnce(&mut crate::world::Unit) -> Option<crate::ids::UnitId>> Change for EditUnit<F> {
    type Output = u64;

    fn apply_in(self, world: &mut crate::World) -> u64 {
        self.0.edit_in(world, self.1)
    }
}

impl UnitKey {
    fn edit_in(
        self,
        world: &mut crate::World,
        change: impl FnOnce(&mut crate::world::Unit) -> Option<crate::ids::UnitId>,
    ) -> u64 {
        let Some(unit) = self.select_in(world).and_then(|id| world.units_mut().get_mut(id)) else { return 0 };
        let detached = change(unit);
        world.units().handle_of_opt(detached)
    }

    /// Resolve detached links in the same arena as the edit. Dereferencing
    /// them is a separate step because it can run destruction callbacks.
    #[cfg(not(test))]
    fn detach(self, change: impl FnOnce(&mut crate::world::Unit) -> Option<crate::ids::UnitId>) -> u64 {
        EditUnit(self, change).apply()
    }

    #[cfg(not(test))]
    fn edit(self, change: impl FnOnce(&mut crate::world::Unit)) {
        self.detach(|unit| {
            change(unit);
            None
        });
    }
}

/// Read a unit and its links together. Only owned facts may cross this
/// boundary. Run script, placement and goal callbacks after the read ends.
fn read_unit<R>(
    key: impl Into<UnitKey>,
    read: impl FnOnce(&crate::World, crate::world::UnitView<'_>) -> R,
) -> Option<R> {
    key.into().read(|w, id| Some(read(w, crate::world::UnitView::from_world_id(w, id)?))).flatten()
}

/// Shared-read helper for a live player handle inside `cp`.
#[cfg_attr(test, allow(dead_code))]
pub(crate) fn cp_player_view<'t>(t: &'t crate::world::WorldRead, handle: u64) -> Option<crate::world::PlayerView<'t>> {
    crate::units::rec::player_view(t, handle)
}

/// Shared-read helper for a live unit-class handle inside `cp`.
#[cfg_attr(test, allow(dead_code))]
pub(crate) fn cp_class_view<'t>(t: &'t crate::world::WorldRead, handle: u64) -> Option<crate::world::ClassView<'t>> {
    crate::units::rec::class_view(t, handle)
}

#[cfg(test)]
mod access_tests {
    use super::*;
    use crate::world::{Player, Unit};

    #[test]
    fn saves_can_read_unplaced_owners_but_rosters_and_captures_cannot() {
        let mut world = crate::World::new();
        let player = world.register_unplaced_player(Box::new(Player::new()));
        let slot = crate::ids::PlayerId::from_index(2).unwrap();
        world.stage_player(slot, player as usize);
        assert_eq!(Owner::Player(player).select_in(&world).unwrap().as_handle(), player);
        assert!(Owner::Slot(2).select_in(&world).is_none());
        assert!(Owner::Installed(player).select_in(&world).is_none());
        world.install_player_from_handle(slot, player);
        assert_eq!(Owner::Slot(2).select_in(&world).unwrap().as_handle(), player);
        assert_eq!(Owner::Installed(player).select_in(&world).unwrap().as_handle(), player);
    }

    #[test]
    fn unit_edits_reject_reused_ids_and_resolve_links_before_release() {
        let mut world = crate::World::new();
        let (id, handle) = world.units_mut().insert(Box::new(Unit::new(true)), false);
        let (holder, link) = world.units_mut().insert(Box::new(Unit::new(true)), false);
        world.units_mut().get_mut(id).unwrap().complex.mHolder = Some(holder);
        assert_eq!(UnitKey::Handle(handle).edit_in(&mut world, |u| u.complex.mHolder.take()), link);
        assert_eq!(world.units().get(id).unwrap().complex.mHolder, None);
        world.units_mut().remove(holder);
        let (replacement, _) = world.units_mut().insert(Box::new(Unit::new(true)), false);
        assert_ne!(replacement, holder);
        assert_eq!(UnitKey::Id(holder).edit_in(&mut world, |_| unreachable!()), 0);
        world.units_mut().get_mut(id).unwrap().complex.mLastAttacker = Some(holder);
        assert_eq!(UnitKey::Id(id).edit_in(&mut world, |u| u.complex.mLastAttacker.take()), 0);
    }
}
