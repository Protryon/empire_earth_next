use super::*;
use crate::ids::ClassId;
use crate::units::group_host::OwnedGroups;
use crate::world::{game_hooks::WorldStore, Player, Unit, UnitClass, UnitClassUpgrade};

#[test]
fn client_selection_keeps_the_active_group_and_does_not_restore_the_old_view() {
    let mut world = crate::World::new();
    let (id, local) = world.units_mut().insert(Box::new(Unit::new(false)), false);
    let mut pl = Box::new(Player::new());
    pl.objects.active_group = Some(crate::ids::GroupId::from_parts(7, 1));
    pl.objects.selected_group = Some(crate::ids::GroupId::from_parts(11, 1));
    pl.objects.viewed_unit = Some(local);
    let player = world.register_unplaced_player(pl);
    let store = WorldStore::new(world);
    let mut groups = OwnedGroups::for_owner(&store);
    store.update(|sim_world| {
        LocalSelection::Client.execute(
            &mut groups,
            |_sim_world| {
                let world = &mut *_sim_world;
                assert!(world.executing_local_selection);
                assert_eq!(world.units().holders(id), Some(1));
                let pl = world.player_by_handle_mut(player).unwrap();
                assert_eq!(pl.objects.active_group.unwrap().index(), 7);
                pl.objects.active_group = Some(crate::ids::GroupId::from_parts(9, 1));
                pl.objects.viewed_unit = None;
            },
            sim_world,
        )
    });
    store.inspect(|world| {
        assert!(!world.executing_local_selection);
        let objects = &world.player_by_handle(player).unwrap().objects;
        assert_eq!((objects.active_group.unwrap().index(), objects.selected_group.unwrap().index()), (9, 11));
        assert_eq!(objects.viewed_unit, None);
        assert_eq!(world.units().holders(id), Some(1));
    });
}

#[test]
fn a_server_without_a_local_player_still_runs_the_message() {
    let store = WorldStore::new(crate::World::new());
    let mut runs = 0;
    store.update(|sim_world| {
        LocalSelection::server(None).execute(
            &mut OwnedGroups::for_owner(&store),
            |world| {
                assert!(world.executing_local_selection);
                runs += 1;
            },
            sim_world,
        )
    });
    assert_eq!(runs, 1);
    assert!(!store.inspect(|world| world.executing_local_selection));
}

#[test]
fn network_restore_observes_a_view_changed_during_release() {
    let mut world = crate::World::new();
    let [(local_id, local), (_, old), (next_id, next), (_, changed)] =
        [(); 4].map(|_| world.units_mut().insert(Box::new(Unit::new(false)), false));
    let mut pl = Box::new(Player::new());
    pl.objects.viewed_unit = Some(next);
    pl.objects.selected_viewed_unit = Some(old);
    let player = world.register_unplaced_player(pl);
    let end = ViewChange::EndMessage(Some((player, Some(local), None)));
    let (released, install) = end.advance(&mut world).unwrap();
    assert!(matches!(released,ViewCallback::Release(unit) if unit == old));
    assert_eq!(world.units().holders(next_id), Some(1));
    world.player_by_handle_mut(player).unwrap().objects.viewed_unit = Some(changed);
    let (released, restore) = install.advance(&mut world).unwrap();
    assert!(matches!(released,ViewCallback::Release(unit) if unit == changed));
    assert_eq!(world.units().holders(next_id), Some(2));
    assert!(restore.advance(&mut world).is_none());
    let pl = world.player_by_handle(player).unwrap();
    assert_eq!(pl.objects.selected_viewed_unit, Some(next));
    assert_eq!(pl.objects.viewed_unit, Some(local));
    assert_eq!(world.units().holders(local_id), Some(1));
}

#[test]
fn network_message_restores_local_view_and_moves_the_network_holder() {
    let mut world = crate::World::new();
    let [(local_id, local), (old_id, old), (next_id, next)] =
        [(); 3].map(|_| world.units_mut().insert(Box::new(Unit::new(false)), false));
    let mut pl = Box::new(Player::new());
    pl.objects.active_group = Some(crate::ids::GroupId::from_parts(7, 1));
    pl.objects.selected_group = Some(crate::ids::GroupId::from_parts(11, 1));
    pl.objects.viewed_unit = Some(local);
    world.units_mut().add_holder(local_id);
    let player = world.register_unplaced_player(pl);
    let store = WorldStore::new(world);
    let mut h = OwnedGroups::for_owner(&store);
    store.update(|sim_world| set_selected_viewed_unit(&mut h, player, Some(old), sim_world));
    store.update(|sim_world| {
        LocalSelection::Server(player).execute(
            &mut h,
            |_sim_world| {
                let world = &mut *_sim_world;
                assert!(world.executing_local_selection);
                assert_eq!(world.units().holders(local_id), Some(3));
                let pl = world.player_by_handle_mut(player).unwrap();
                assert_eq!(pl.objects.active_group.unwrap().index(), 11);
                pl.objects.active_group = Some(crate::ids::GroupId::from_parts(12, 1));
                pl.objects.viewed_unit = Some(next);
                world.units_mut().release_holder(local_id);
                world.units_mut().add_holder(next_id);
            },
            sim_world,
        )
    });
    store.inspect(|world| {
        assert!(!world.executing_local_selection);
        let objects = &world.player_by_handle(player).unwrap().objects;
        assert_eq!((objects.active_group.unwrap().index(), objects.selected_group.unwrap().index()), (7, 12));
        assert_eq!((objects.viewed_unit, objects.selected_viewed_unit), (Some(local), Some(next)));
        assert_eq!(world.units().holders(local_id), Some(2));
        assert_eq!(world.units().holders(old_id), Some(1));
        assert_eq!(world.units().holders(next_id), Some(2));
    });
    store.update(|sim_world| set_selected_viewed_unit(&mut h, player, None, sim_world));
    assert_eq!(store.inspect(|world| world.units().holders(next_id)), Some(1));
}

#[test]
fn swapping_a_wall_adds_one_site_holder_and_replaces_only_the_first_wonder() {
    let mut world = crate::World::new();
    let class = ClassId::new(2);
    let mut wall = UnitClass::new();
    wall.fields.is_wall = true;
    world.unit_classes_mut().insert(class, wall);
    let mut unit = Box::new(Unit::new(true));
    unit.unit.unit_class = Some(class);
    unit.complex.is_built = false;
    let (id, new) = world.units_mut().insert(unit, false);
    let player = RegisterPlayer(Box::new(Player::new())).install(&mut world);
    world
        .player_by_handle_mut(player)
        .unwrap()
        .lists
        .as_mut()
        .unwrap()
        .wonders
        .extend([21, 21].map(UnitHandle::fixture));
    let [old, missing] = [21, 22].map(UnitHandle::fixture);
    let unit = new;
    assert!(swap_player_lists(&mut world, PlayerListSwap { player, old, new: unit }));
    assert!(!swap_player_lists(&mut world, PlayerListSwap { player, old: missing, new: unit }));
    let lists = world.player_by_handle(player).unwrap().lists.as_deref().unwrap();
    assert_eq!(lists.sites, [new]);
    assert_eq!(lists.wonders, [new, old]);
    assert_eq!(world.units().holders(id), Some(2));
}

#[test]
fn nearest_site_uses_list_order_for_ties_and_excludes_ten_tiles() {
    let mut world = crate::World::new();
    let [center, far, first, second] = [(10, 10), (20, 10), (13, 14), (15, 10)].map(|(x, y)| {
        let mut u = Box::new(Unit::new(false));
        u.rts.tile_xy = Some([x, y]);
        world.units_mut().insert(u, false).1
    });
    let player = RegisterPlayer(Box::new(Player::new())).install(&mut world);
    world.player_by_handle_mut(player).unwrap().lists.as_mut().unwrap().sites.extend([far, first, second]);
    assert_eq!(nearest_construction_site(&world, player, center), Some(first));
    world.player_by_handle_mut(player).unwrap().lists.as_mut().unwrap().sites.truncate(1);
    assert_eq!(nearest_construction_site(&world, player, center), None);
}

#[test]
fn citizen_mask_and_first_team_come_from_the_staged_player() {
    let mut world = crate::World::new();
    let class = known::unit::CITIZEN;
    world.unit_classes_mut().insert(class, UnitClass::new());
    let mut upgrade = UnitClassUpgrade::new(Some(class));
    upgrade.fields.terrain_mask = 1 | 2 | 0x1000;
    let mut pl = Box::new(Player::new());
    pl.rts.player_id = crate::ids::PlayerId::new(4).unwrap();
    pl.objects.upgrades.resize(known::unit::CITIZEN.index() + 1, None);
    pl.objects.upgrades[known::unit::CITIZEN.index()] = Some(world.register_upgrade(upgrade));
    let player = world.register_unplaced_player(pl);
    world.teams = std::sync::Arc::new(
        [&[1][..], &[3, 4], &[4]]
            .map(|team| team.iter().map(|&n| crate::ids::PlayerId::new(n).unwrap()).collect())
            .to_vec(),
    );
    assert_eq!(team_index(&world, player), 1);
    assert_eq!(citizen_passability_in(&world, player), 14);
    assert_eq!(citizen_passability_in(&world, PlayerHandle::fixture(999)), 0);
}

#[test]
fn complex_walk_follows_the_live_links_and_respects_an_empty_tail() {
    let mut world = crate::World::new();
    let (first_id, first) = world.units_mut().insert(Box::new(Unit::new(false)), false);
    let (last_id, last) = world.units_mut().insert(Box::new(Unit::new(true)), false);
    world.units_mut().get_mut(first_id).unwrap().rts.object_kind = crate::units::kinds::ObjectKind::Unit;
    world.units_mut().get_mut(last_id).unwrap().rts.object_kind = crate::units::kinds::ObjectKind::ComplexUnit;
    world.units_mut().get_mut(first_id).unwrap().rts.next = Some(last_id);
    world.units_mut().get_mut(last_id).unwrap().unit.complex_unit = Some(last_id);
    let mut pl = Box::new(Player::new());
    pl.objects.first_unit = Some(first);
    pl.objects.last_unit = Some(last);
    let player = world.register_unplaced_player(pl);
    assert_eq!(next_complex_unit(&world, player, None), Some(last));
    assert_eq!(next_complex_unit(&world, player, Some(last)), None);
    world.player_by_handle_mut(player).unwrap().objects.last_unit = None;
    assert_eq!(next_complex_unit(&world, player, None), None);
}
