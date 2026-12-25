//! Enter units and players in the world's lookups by saved ID. Entries and
//! membership flags share the same mutable borrow, including saved-ID synchronization.

use crate::ids::{PlayerHandle, UnitHandle};
use crate::units::players::EE_UNITS_PLAYER_COUNT;
use crate::units::store::Listing;
use crate::world::unit::Unit;

pub(super) struct Roster {
    pub player: Option<PlayerHandle>,
    pub owner: u32,
    pub first: Option<UnitHandle>,
    pub enemies: [u32; EE_UNITS_PLAYER_COUNT],
}

impl Roster {
    pub(super) fn read(p: &crate::world::player::Player) -> Self {
        Self { player: Some(p.handle()), owner: p.raw_id(), first: p.objects.first_unit, enemies: p.saved.enemies }
    }
}

/// The previous link distinguishes a member of the map chain from a detached node.
pub(super) fn tile_link(units: &crate::world::unit::Units, u: &Unit) -> Option<crate::world::unit::RtsUnitLink> {
    units.get(u.rts.tile_node?)?.tile_node
}

/// The entry of a unit and the next unit of its list. A listed unit uses its list's owner, even when its own
/// player differs. An unlisted object below EEUnit has no owner.
pub(super) fn listing(
    world: &crate::World,
    object: UnitHandle,
    list: Option<(u32, Option<PlayerHandle>)>,
) -> Option<(Listing, Option<UnitHandle>)> {
    let unit = world.units().id_of_handle(object)?;
    let rts = &world.units().get(unit)?.rts;
    let (owner, player) = list.unwrap_or_else(|| {
        let player = rts.player.filter(|_| rts.object_kind.is_unit());
        let player = player.and_then(|id| world.player_key(id));
        (world.player_by_handle(player).map_or(0, |p| p.raw_id()), player)
    });
    Some((Listing { unit, object, owner, player }, rts.next.and_then(|next| world.units().key_of(next))))
}

/// Publish the entry and mark its unit as stored. A listed unit
/// may also have the none ID, but an unlisted unit must have it.
pub(crate) fn insert(world: &mut crate::World, object: UnitHandle, list: Option<(u32, Option<PlayerHandle>)>) {
    let Some((entry, _)) = listing(world, object, list) else { return };
    let rts = &mut world.units_mut().get_mut(entry.unit).expect("the unit just read").rts;
    let id = rts.unit_id;
    if list.is_none() && (rts.in_unit_store || id != crate::units::store::EE_UNIT_ID_UNLISTED) {
        return;
    }
    rts.in_unit_store = true;
    world.insert_listing(id, entry);
}

/// Publishing a player's roster and clearing the owner's units each update both
/// views of the same player without any callbacks between them.
pub(super) fn clear_player(world: &mut crate::World, player: PlayerHandle) -> u32 {
    let removed = world.clear_listings(player);
    world.unit_players.drop_player(player);
    removed as u32
}

pub(super) fn publish_player(world: &mut crate::World, player: PlayerHandle) {
    let record = world.player_by_handle(player).map_or_else(Default::default, |p| {
        crate::units::players::PlayerRecord { id: p.raw_id(), enemies: p.saved.enemies }
    });
    world.unit_players.set(player, record);
}

/// Clear this owner's membership and ID indexes before detaching the player.
/// Its events and civilization must be released after the World borrow ends.
pub fn detach_player(world: &mut crate::World, player: PlayerHandle) -> Option<Box<crate::world::Player>> {
    clear_player(world, player);
    world.take_player_by_addr(player)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::units::kinds::ObjectKind;
    use crate::world::player::Player;

    fn new_unit(w: &mut crate::World, complex: bool) -> (crate::ids::UnitId, UnitHandle) {
        let (id, unit) = w.units_mut().insert(Box::new(Unit::new(complex)), false);
        (id, unit)
    }

    #[test]
    fn detaching_a_staged_player_only_clears_that_owners_records() {
        let mut world = crate::World::new();
        let [first, second] = [1, 2].map(|id| {
            let mut owner = Box::new(Player::new());
            owner.rts.player_id = crate::ids::PlayerId::new(1).unwrap();
            let handle = world.register_unplaced_player(owner);
            publish_player(&mut world, handle);
            let (unit, object) = world.units_mut().insert(Box::new(Unit::new(true)), false);
            world.units_mut().get_mut(unit).unwrap().rts.unit_id = id;
            insert(&mut world, object, Some((1, Some(handle))));
            handle
        });
        let owner = detach_player(&mut world, first).unwrap();
        assert_eq!(owner.handle(), first);
        assert!(world.player_by_handle(first).is_none());
        assert!(world.unit_players.get(first).is_none());
        assert!(world.unit_players.get(second).is_some());
        assert!(world.unit_record(1).is_none());
        assert_eq!(world.unit_record(2).unwrap().player, Some(second));
        assert!(detach_player(&mut world, first).is_none());
    }

    #[test]
    fn the_order_and_the_player_table() {
        let mut w = crate::World::new();
        crate::app::active_ffi::active_set_list_in(&mut w, crate::app::active::StepList::Update, &[10, 11, 12]);
        assert_eq!(crate::app::active_ffi::active_list_in(&w, crate::app::active::StepList::Update), [10, 11, 12]);
        let mut p = Player::new();
        p.rts.player_id = crate::ids::PlayerId::new(2).unwrap();
        p.saved.enemies[3] = 1;
        w.name_player(&mut p);
        let table = Roster::read(&p);
        assert_eq!((table.player, table.owner, table.enemies[3], table.enemies[0]), (Some(p.handle()), 2, 1, 0));
        assert_eq!(table.first, None);
    }

    #[test]
    fn insert_and_remove_sync_saved_identity_and_membership() {
        let mut w = crate::World::new();
        let (id, unit) = new_unit(&mut w, false);
        let u = w.units_mut().get_mut(id).unwrap();
        u.rts.object_kind = ObjectKind::Unit;
        u.rts.unit_id = 42;
        u.unit.hit_points = 71;
        let saved = crate::ids::SavedUnitId::new(42);
        w.remove_stored_unit(unit);
        assert!(w.unit_store.is_empty());
        insert(&mut w, unit, Some((3, Some(PlayerHandle::fixture(0x80)))));
        assert!(w.units().get(id).unwrap().rts.in_unit_store);
        assert_eq!(w.units().id_by_saved(saved), Some(id));
        assert_eq!(w.unit_store.object_of(42), Some(unit));
        let record = w.unit_record(42).unwrap();
        assert_eq!((record.owner, record.player, record.hit_points), (3, Some(PlayerHandle::fixture(0x80)), 71));
        w.remove_stored_unit(unit);
        assert!(w.unit_store.is_empty());
        assert!(!w.units().get(id).unwrap().rts.in_unit_store);
        assert_eq!(w.units().id_by_saved(saved), None);
    }
    #[test]
    fn an_unlisted_unit_needs_the_none_id_and_no_store_and_takes_its_owner() {
        let mut w = crate::World::new();
        let player = crate::ids::PlayerId::new(1).unwrap();
        let mut p = Box::new(Player::new());
        p.rts.player_id = crate::ids::PlayerId::new(2).unwrap();
        let handle = w.name_player(&mut p);
        w.set_player(player, p);
        let (id, unit) = new_unit(&mut w, false);
        let u = w.units_mut().get_mut(id).unwrap();
        u.rts.object_kind = ObjectKind::Unit;
        u.rts.player = Some(player);
        u.rts.unit_id = 42;
        insert(&mut w, unit, None);
        let u = w.units_mut().get_mut(id).unwrap();
        u.rts.unit_id = u32::MAX;
        u.rts.in_unit_store = true;
        insert(&mut w, unit, None);
        assert!(w.unit_store.unlisted_objects().is_empty());
        w.units_mut().get_mut(id).unwrap().rts.in_unit_store = false;
        insert(&mut w, unit, None);
        assert_eq!(w.unit_store.unlisted_objects(), [unit]);
        let entry = |list| listing(&w, unit, list).unwrap().0;
        assert_eq!(entry(None), Listing { unit: id, object: unit, owner: 2, player: Some(handle) });
        assert_eq!(
            entry(Some((5, Some(PlayerHandle::fixture(0x80))))),
            Listing { unit: id, object: unit, owner: 5, player: Some(PlayerHandle::fixture(0x80)) }
        );
        // An object below EEUnit has no owner of its own.
        w.units_mut().get_mut(id).unwrap().rts.object_kind = crate::units::kinds::ObjectKind::RtsUnit;
        assert_eq!(listing(&w, unit, None).unwrap().0.player, None);
    }

    #[test]
    fn a_listing_gives_the_next_unit_of_its_list() {
        let mut w = crate::World::new();
        let [first, second] = [(); 2].map(|_| new_unit(&mut w, true));
        w.units_mut().get_mut(first.0).unwrap().rts.next = Some(second.0);
        assert_eq!(listing(&w, first.1, Some((1, None))).unwrap().1, Some(second.1));
        assert_eq!(listing(&w, second.1, Some((1, None))).unwrap().1, None);
        w.units_mut().remove(second.0);
        assert!(listing(&w, second.1, None).is_none());
    }
}
