//! Enter units and players in the world's lookups by saved ID. Entries and
//! membership flags share the same mutable borrow, including saved-ID synchronization.

use crate::units::kinds::EE_OBJECT_UNIT;
use crate::units::players::EE_UNITS_PLAYER_COUNT;
use crate::units::store::Listing;
use crate::world::unit::Unit;

pub(super) struct Roster {
    pub player: u64,
    pub owner: u32,
    pub first: u64,
    pub enemies: [u32; EE_UNITS_PLAYER_COUNT],
}

impl Roster {
    pub(super) fn read(p: &crate::world::player::Player) -> Self {
        Self {
            player: p.as_handle(),
            owner: p.rts.mPlayerID,
            first: p.objects.mFirstUnit.raw() as u64,
            enemies: p.saved.mEnemies,
        }
    }
}

/// The previous link distinguishes a member of the map chain from a detached node.
pub(super) fn tile_link(units: &crate::world::unit::Units, u: &Unit) -> Option<crate::world::unit::RtsUnitLink> {
    let node = crate::ids::TileNodeHandle::opt_u64(u.rts.mTileNode);
    units.get(crate::ids::UnitId::from_raw(node)?)?.tile_node
}

/// The entry of a unit and the next unit of its list. A listed unit uses its list's owner, even when its own
/// player differs. An unlisted object below EEUnit has no owner.
pub(super) fn listing(world: &crate::World, object: u64, list: Option<(u32, u64)>) -> Option<(Listing, u64)> {
    let unit = world.units().id_of_handle(object)?;
    let rts = &world.units().get(unit)?.rts;
    let (owner, player) = list.unwrap_or_else(|| {
        let player = rts.mPlayer.filter(|_| rts.mObjectKind.mValue >= EE_OBJECT_UNIT);
        let player = player.map_or(0, |id| world.player_handle(id));
        (world.player_by_handle(player).map_or(0, |p| p.rts.mPlayerID), player)
    });
    Some((Listing { unit, object, owner, player }, world.units().handle_of_opt(rts.mNext)))
}

/// Publish the entry and mark its unit as stored. A listed unit
/// may also have the none ID, but an unlisted unit must have it.
pub(crate) fn insert(world: &mut crate::World, object: u64, list: Option<(u32, u64)>) {
    let Some((entry, _)) = listing(world, object, list) else { return };
    let rts = &mut world.units_mut().get_mut(entry.unit).expect("the unit just read").rts;
    let id = rts.mUnitID;
    if list.is_none() && (rts.mInUnitStore || id != crate::units::store::EE_UNIT_ID_UNLISTED) {
        return;
    }
    rts.mInUnitStore = true;
    world.insert_listing(id, entry);
}

/// Publishing a player's roster and clearing the owner's units each update both
/// views of the same player without any callbacks between them.
pub(super) fn clear_player(world: &mut crate::World, player: crate::ids::PlayerHandle) -> u32 {
    let removed = world.clear_listings(player.raw_u64());
    world.unit_players.drop_player(player.raw_u64());
    removed as u32
}

pub(super) fn publish_player(world: &mut crate::World, player: u64) {
    let record = world.player_by_handle(player).map_or_else(Default::default, |p| {
        crate::units::players::PlayerRecord { id: p.rts.mPlayerID, enemies: p.saved.mEnemies }
    });
    world.unit_players.set(player, record);
}

/// Clear this owner's membership and ID indexes before detaching the player.
/// Its events and civilization must be released after the World borrow ends.
pub fn detach_player(world: &mut crate::World, player: crate::ids::PlayerHandle) -> Option<Box<crate::world::Player>> {
    clear_player(world, player);
    world.take_player_by_addr(player)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::world::player::Player;

    #[test]
    fn detaching_a_staged_player_only_clears_that_owners_records() {
        let mut world = crate::World::new();
        let [first, second] = [1, 2].map(|id| {
            let mut owner = Box::new(Player::new());
            owner.rts.mPlayerID = 1;
            let handle = world.register_unplaced_player(owner);
            publish_player(&mut world, handle.raw_u64());
            let (unit, object) = world.units_mut().insert(Box::new(Unit::new(true)), false);
            world.units_mut().get_mut(unit).unwrap().rts.mUnitID = id;
            insert(&mut world, object, Some((1, handle.raw_u64())));
            handle
        });
        let owner = detach_player(&mut world, first).unwrap();
        assert_eq!(owner.handle(), first);
        assert!(world.player_by_handle(first).is_none());
        assert!(world.unit_players.get(first.raw_u64()).is_none());
        assert!(world.unit_players.get(second.raw_u64()).is_some());
        assert!(world.unit_record(1).is_none());
        assert_eq!(world.unit_record(2).unwrap().player, second.raw_u64());
        assert!(detach_player(&mut world, first).is_none());
    }

    #[test]
    fn the_order_and_the_player_table() {
        let mut w = crate::World::new();
        crate::app::active_ffi::active_set_list_in(&mut w, crate::app::active::StepList::Update, &[10, 11, 12]);
        assert_eq!(crate::app::active_ffi::active_list_in(&w, crate::app::active::StepList::Update), [10, 11, 12]);
        let mut p = Player::new();
        p.rts.mPlayerID = 2;
        p.saved.mEnemies[3] = 1;
        w.name_player(&mut p);
        let table = Roster::read(&p);
        assert_eq!((table.player, table.owner, table.enemies[3], table.enemies[0]), (p.as_handle(), 2, 1, 0));
        assert_eq!(table.first, 0);
    }

    #[test]
    fn insert_and_remove_sync_saved_identity_and_membership() {
        let mut w = crate::World::new();
        let (id, unit) = w.units_mut().insert(Box::new(Unit::new(false)), false);
        let u = w.units_mut().get_mut(id).unwrap();
        u.rts.mObjectKind.mValue = EE_OBJECT_UNIT;
        u.rts.mUnitID = 42;
        u.unit.mHitPoints = 71;
        let saved = crate::ids::SavedUnitId::new(42);
        w.remove_stored_unit(unit);
        assert!(w.unit_store.is_empty());
        insert(&mut w, unit, Some((3, 0x80)));
        assert!(w.units().get(id).unwrap().rts.mInUnitStore);
        assert_eq!(w.units().id_by_saved(saved), Some(id));
        assert_eq!(w.unit_store.object_of(42), Some(unit));
        let record = w.unit_record(42).unwrap();
        assert_eq!((record.owner, record.player, record.hit_points), (3, 0x80, 71));
        w.remove_stored_unit(unit);
        assert!(w.unit_store.is_empty());
        assert!(!w.units().get(id).unwrap().rts.mInUnitStore);
        assert_eq!(w.units().id_by_saved(saved), None);
    }
    #[test]
    fn an_unlisted_unit_needs_the_none_id_and_no_store_and_takes_its_owner() {
        let mut w = crate::World::new();
        let player = crate::ids::PlayerId::new(1).unwrap();
        let mut p = Box::new(Player::new());
        p.rts.mPlayerID = 2;
        let handle = w.name_player(&mut p);
        w.set_player(player, p);
        let (id, unit) = w.units_mut().insert(Box::new(Unit::new(false)), false);
        let u = w.units_mut().get_mut(id).unwrap();
        u.rts.mObjectKind.mValue = EE_OBJECT_UNIT;
        u.rts.mPlayer = Some(player);
        u.rts.mUnitID = 42;
        insert(&mut w, unit, None);
        insert(&mut w, 0, None);
        let u = w.units_mut().get_mut(id).unwrap();
        u.rts.mUnitID = u32::MAX;
        u.rts.mInUnitStore = true;
        insert(&mut w, unit, None);
        assert!(w.unit_store.unlisted_objects().is_empty());
        w.units_mut().get_mut(id).unwrap().rts.mInUnitStore = false;
        insert(&mut w, unit, None);
        assert_eq!(w.unit_store.unlisted_objects(), [unit]);
        let entry = |list| listing(&w, unit, list).unwrap().0;
        assert_eq!(entry(None), Listing { unit: id, object: unit, owner: 2, player: handle.raw_u64() });
        assert_eq!(entry(Some((5, 0x80))), Listing { unit: id, object: unit, owner: 5, player: 0x80 });
        // An object below EEUnit has no owner of its own.
        w.units_mut().get_mut(id).unwrap().rts.mObjectKind.mValue = 0;
        assert_eq!(listing(&w, unit, None).unwrap().0.player, 0);
    }

    #[test]
    fn a_listing_gives_the_next_unit_of_its_list() {
        let mut w = crate::World::new();
        let [first, second] = [(); 2].map(|_| w.units_mut().insert(Box::new(Unit::new(true)), false));
        w.units_mut().get_mut(first.0).unwrap().rts.mNext = Some(second.0);
        assert_eq!(listing(&w, first.1, Some((1, 5))).unwrap().1, second.1);
        assert_eq!(listing(&w, second.1, Some((1, 5))).unwrap().1, 0);
        assert!(listing(&w, 0, None).is_none());
    }
}
