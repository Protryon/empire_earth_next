//! The computer player and its economy (the AI Thread's port, lane B): what of `EEComputerPlayer`, its placement,
//! resource centres, towns, herds and the influence table moved into Rust whole.
//!
//! - `fields`: `EEComputerPlayer`'s plain members as the record the class derives from ([`fields::EeCpFields`]);
//! - `objects`: its pointer members and engine, the record after it ([`objects::EeCpObjects`]);
//! - `influence`: `EEInfluenceTable` whole (the regions' influence by player, the enemies' sums);
//! - `init`: `Init`'s tuning values from the behaviour table;
//! - `difficulty`: port: a computer player's own difficulty (the LAN lobby's per seat);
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

pub mod difficulty;
pub mod events;
#[cfg(test)]
mod events_tests;
mod favorites;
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

use crate::ids::{PlayerHandle, UnitHandle, UnitHandleKey};
use crate::units::player::PlayerMutation;

/// Loading and save capture resolve slots in the installed roster only.
/// Direct player handles (e.g. herd save) may also refer to a staged player.
pub(crate) enum Owner {
    Player(PlayerHandle),
    Installed(PlayerHandle),
    Slot(u32),
}

/// Borrow all inputs to a CP query together. A projection may borrow the
/// selected player, class or map, but only owned results can leave the read.
pub(crate) trait Selection: Sized {
    type Matched<'w>;

    fn select_in(self, world: &crate::World) -> Option<Self::Matched<'_>>;

    /// Resolve the entire selection before leaving the owner's read phase.
    /// In particular a (player, unit) pair must belong to the same world.
    fn read_for<R>(
        self,
        _owner: &dyn crate::world::game_hooks::GameWorld,
        read: impl for<'w> FnOnce(&'w crate::World, Self::Matched<'w>) -> R,
        sim_world: &crate::World,
    ) -> Option<R> {
        self.read_in(sim_world, read)
    }

    fn read_in<'w, R>(
        self,
        world: &'w crate::World,
        read: impl FnOnce(&'w crate::World, Self::Matched<'w>) -> R,
    ) -> Option<R> {
        self.select_in(world).map(|matched| read(world, matched))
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
            Self::Installed(handle) => world.player(world.player_id_of_addr(handle)?),
            Self::Slot(index) => world.player(crate::ids::PlayerId::from_index(index as usize)?),
        }
    }
}

/// Resolves a unit handle to a [`crate::ids::UnitId`] inside an existing [`crate::World`] borrow.
#[cfg_attr(test, allow(dead_code))]
#[inline]
pub(crate) fn unit_id_in(w: &crate::World, handle: impl UnitHandleKey) -> Option<crate::ids::UnitId> {
    w.units().id_of_handle(handle)
}

/// A host argument is a handle. Across a callback retain the generational
/// key instead, so a replacement at the same address cannot be mistaken for it.
enum UnitKey {
    Handle(Option<UnitHandle>),
    Id(crate::ids::UnitId),
}

impl<K: UnitHandleKey> From<K> for UnitKey {
    fn from(handle: K) -> Self {
        Self::Handle(handle.key())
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
impl<F: FnOnce(&mut crate::world::Unit) -> Option<crate::ids::UnitId>> PlayerMutation for EditUnit<F> {
    type Output = Option<UnitHandle>;

    fn apply_in(self, world: &mut crate::World) -> Option<UnitHandle> {
        self.0.edit_in(world, self.1)
    }
}

impl UnitKey {
    fn edit_in(
        self,
        world: &mut crate::World,
        change: impl FnOnce(&mut crate::world::Unit) -> Option<crate::ids::UnitId>,
    ) -> Option<UnitHandle> {
        let unit = self.select_in(world).and_then(|id| world.units_mut().get_mut(id))?;
        let detached = change(unit)?;
        world.units().key_of(detached)
    }
}

/// Unlike a retained key, a view requires a matching live generation.
struct LiveUnit(UnitKey);

impl Selection for LiveUnit {
    type Matched<'w> = crate::world::UnitView<'w>;
    fn select_in(self, world: &crate::World) -> Option<Self::Matched<'_>> {
        crate::world::UnitView::from_world_id(world, self.0.select_in(world)?)
    }
}

/// Runs a list function of `units` that still takes numbers on a list of handles.
fn with_unit_numbers<R>(units: &mut Vec<UnitHandle>, f: impl FnOnce(&mut Vec<u64>) -> R) -> R {
    let mut numbers = units.iter().map(|unit| unit.raw_u64()).collect();
    let result = f(&mut numbers);
    units.clear();
    units.extend(numbers.into_iter().filter_map(UnitHandle::from_u64));
    result
}

/// Read a unit and its links in `world` together. Only owned facts may cross
/// the surrounding world borrow; run script, placement and goal callbacks after it ends.
#[cfg_attr(test, allow(dead_code))]
fn read_unit_in<R>(
    world: &crate::World,
    key: impl Into<UnitKey>,
    read: impl FnOnce(&crate::World, crate::world::UnitView<'_>) -> R,
) -> Option<R> {
    LiveUnit(key.into()).read_in(world, read)
}

#[cfg(test)]
mod access_tests {
    use super::*;
    use crate::world::{Player, Unit};

    #[test]
    fn saves_can_read_unplaced_owners_but_rosters_and_captures_cannot() {
        let mut world = crate::World::new();
        let player =
            crate::ids::PlayerHandle::from_u64(world.register_unplaced_player(Box::new(Player::new())).raw_u64())
                .unwrap();
        let slot = crate::ids::PlayerId::from_index(2).unwrap();
        world.stage_player(slot, player.raw());
        assert_eq!(Owner::Player(player).select_in(&world).unwrap().handle(), player);
        assert!(Owner::Slot(2).select_in(&world).is_none());
        assert!(Owner::Installed(player).select_in(&world).is_none());
        world.install_player_from_handle(slot, player);
        assert_eq!(Owner::Slot(2).select_in(&world).unwrap().handle(), player);
        assert_eq!(Owner::Installed(player).select_in(&world).unwrap().handle(), player);
    }

    #[test]
    fn unit_edits_reject_reused_ids_and_resolve_links_before_release() {
        let mut world = crate::World::new();
        let (id, handle) = world.units_mut().insert_unit(Box::new(Unit::new(true)), false);
        let (holder, link) = world.units_mut().insert_unit(Box::new(Unit::new(true)), false);
        world.units_mut().get_mut(id).unwrap().complex.mHolder = Some(holder);
        assert_eq!(UnitKey::from(handle).edit_in(&mut world, |u| u.complex.mHolder.take()), Some(link));
        assert_eq!(world.units().get(id).unwrap().complex.mHolder, None);
        world.units_mut().remove(holder);
        let (replacement, _) = world.units_mut().insert(Box::new(Unit::new(true)), false);
        assert_ne!(replacement, holder);
        assert!(LiveUnit(UnitKey::Id(holder)).select_in(&world).is_none());
        assert_eq!(LiveUnit(UnitKey::Id(replacement)).select_in(&world).unwrap().unit_id(), Some(replacement));
        assert_eq!(UnitKey::Id(holder).edit_in(&mut world, |_| unreachable!()), None);
        world.units_mut().get_mut(id).unwrap().complex.mLastAttacker = Some(holder);
        assert_eq!(UnitKey::Id(id).edit_in(&mut world, |u| u.complex.mLastAttacker.take()), None);
    }

    #[test]
    fn player_edits_and_queries_isolate_identical_player_and_unit_slots_across_worlds() {
        struct BumpSlotAndUnit {
            slot: u32,
            unit: crate::ids::UnitId,
            cap: i32,
            tile_x: i32,
        }

        impl PlayerMutation for BumpSlotAndUnit {
            type Output = Option<(i32, i32)>;

            fn apply_in(self, world: &mut crate::World) -> Self::Output {
                let player_id = crate::ids::PlayerId::from_index(self.slot as usize)?;
                let old_cap = {
                    let cp = world.computer_player_mut(player_id)?;
                    let prev = cp.fields.mPopulationCap;
                    cp.fields.mPopulationCap = self.cap;
                    cp.fields.mActive = true;
                    prev
                };
                let unit = world.units_mut().get_mut(self.unit)?;
                let old_x = unit.rts.mTileX;
                unit.rts.mTileX = self.tile_x;
                unit.complex.mIsDetachedFromAI = true;
                Some((old_cap, old_x))
            }
        }

        let setup_world = |cap: i32, tile_x: i32| {
            let mut world = crate::World::new();
            world.skip_handles(cap as u32);
            let mut player = Box::new(Player::new());
            let mut cp = Box::new(crate::world::player::ComputerPlayer::new());
            cp.fields.mPopulationCap = cap;
            player.computer = Some(cp);
            let player_handle = world.register_unplaced_player(player);
            let slot = crate::ids::PlayerId::from_index(1).unwrap();
            world.install_player_from_handle(slot, player_handle);

            let mut unit = Box::new(Unit::new(true));
            unit.rts.mObjectKind.mValue = crate::units::kinds::EE_OBJECT_COMPLEX_UNIT;
            unit.rts.mTileX = tile_x;
            let (unit_id, unit_handle) = world.units_mut().insert(unit, false);
            (world, player_handle, unit_id, unit_handle)
        };

        let (mut world_a, player_a, unit_id_a, unit_handle_a) = setup_world(50, 12);
        let (world_b, player_b, unit_id_b, unit_handle_b) = setup_world(200, 77);
        assert_eq!(unit_id_a, unit_id_b, "fresh worlds allocate identical initial UnitId slots");

        let previous = BumpSlotAndUnit { slot: 1, unit: unit_id_a, cap: 125, tile_x: 34 }.apply_in(&mut world_a);
        assert_eq!(previous, Some((50, 12)));

        let (selected_a, matched_uid_a) = (Owner::Slot(1), UnitKey::Id(unit_id_a)).select_in(&world_a).unwrap();
        assert_eq!(selected_a.handle(), player_a);
        assert_eq!(selected_a.computer().unwrap().fields.mPopulationCap, 125);
        assert!(selected_a.computer().unwrap().fields.mActive);
        assert_eq!(
            read_unit_in(&world_a, matched_uid_a, |_, u| (u.rts_fields().mTileX, u.complex_fields().mIsDetachedFromAI)),
            Some((34, true))
        );

        let (selected_b, matched_uid_b) = (Owner::Slot(1), UnitKey::Id(unit_id_b)).select_in(&world_b).unwrap();
        assert_eq!(selected_b.handle(), player_b);
        assert_eq!(selected_b.computer().unwrap().fields.mPopulationCap, 200);
        assert!(!selected_b.computer().unwrap().fields.mActive);
        assert_eq!(
            read_unit_in(&world_b, matched_uid_b, |_, u| (u.rts_fields().mTileX, u.complex_fields().mIsDetachedFromAI)),
            Some((77, false))
        );

        // Cross-world handles never resolve in the sibling World.
        assert!(Owner::Player(player_a).select_in(&world_b).is_none());
        assert!(Owner::Installed(player_b).select_in(&world_a).is_none());
        assert!(UnitKey::from(unit_handle_a).select_in(&world_b).is_none());
        assert!(UnitKey::from(unit_handle_b).select_in(&world_a).is_none());
    }

    #[test]
    fn selection_read_in_isolates_two_worlds_with_identical_slots_and_unit_ids() {
        let setup_world = |cap: i32, tile_xy: (i32, i32), hp: i32| {
            let mut world = crate::World::new();
            world.skip_handles(cap as u32);
            let slot = crate::ids::PlayerId::from_index(1).unwrap();
            let mut player = Box::new(Player::new());
            let mut cp = Box::new(crate::world::player::ComputerPlayer::new());
            cp.fields.mPopulationCap = cap;
            player.computer = Some(cp);
            let player_handle = world.register_unplaced_player(player);
            world.install_player_from_handle(slot, player_handle);

            let mut unit = Box::new(Unit::new(true));
            unit.rts.mObjectKind.mValue = crate::units::kinds::EE_OBJECT_COMPLEX_UNIT;
            unit.rts.mPlayer = Some(slot);
            unit.rts.mTileX = tile_xy.0;
            unit.rts.mTileY = tile_xy.1;
            unit.unit.mHitPoints = hp;
            let (unit_id, unit_handle) = world.units_mut().insert(unit, false);
            (world, player_handle, unit_id, unit_handle)
        };

        let (world_a, player_a, unit_id_a, unit_handle_a) = setup_world(80, (11, 22), 150);
        let (world_b, player_b, unit_id_b, unit_handle_b) = setup_world(240, (99, 88), 420);
        assert_eq!(unit_id_a, unit_id_b, "independent worlds share identical initial UnitId values");

        let facts_in = |world: &crate::World, uid: crate::ids::UnitId| {
            (Owner::Slot(1), LiveUnit(UnitKey::Id(uid))).read_in(world, |_, (player, view)| {
                let cap = player.computer().unwrap().fields.mPopulationCap;
                (
                    player.handle(),
                    cap,
                    view.rts_fields().mTileX,
                    view.rts_fields().mTileY,
                    view.unit_fields().mHitPoints,
                )
            })
        };

        assert_eq!(facts_in(&world_a, unit_id_a), Some((player_a, 80, 11, 22, 150)));
        assert_eq!(facts_in(&world_b, unit_id_b), Some((player_b, 240, 99, 88, 420)));

        // Handle-based Selection::read_in resolves only in the owning World.
        assert_eq!(
            (Owner::Installed(player_a), UnitKey::from(unit_handle_a))
                .read_in(&world_a, |w, (p, id)| { (p.handle(), w.units().get(id).unwrap().unit.mHitPoints) }),
            Some((player_a, 150)),
        );
        assert_eq!(
            (Owner::Installed(player_b), UnitKey::from(unit_handle_b))
                .read_in(&world_b, |w, (p, id)| { (p.handle(), w.units().get(id).unwrap().unit.mHitPoints) }),
            Some((player_b, 420)),
        );
        assert!((Owner::Player(player_a), UnitKey::Id(unit_id_b)).read_in(&world_b, |_, _| ()).is_none());
        assert!((Owner::Slot(1), UnitKey::from(unit_handle_a)).read_in(&world_b, |_, _| ()).is_none());
        assert!((Owner::Slot(1), UnitKey::from(unit_handle_b)).read_in(&world_a, |_, _| ()).is_none());
    }
}
