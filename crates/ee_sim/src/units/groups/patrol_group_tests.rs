use super::*;
use crate::ids::UnitHandle;
use crate::unit_ids::EEUnitGoalKind;
use crate::world::game_hooks::{GameWorld, TestOwner};

fn seat(number: u8) -> PlayerId {
    PlayerId::new(number).unwrap()
}

#[test]
fn patrol_ids_are_independent_and_reset_with_the_world() {
    let mut a = crate::World::new();
    let mut b = crate::World::new();
    assert_eq!(a.patrol_groups_mut().take_id(), 0);
    assert_eq!(a.patrol_groups_mut().take_id(), 1);
    assert_eq!(b.patrol_groups_mut().take_id(), 0);
    a.clear();
    assert_eq!(a.patrol_groups_mut().take_id(), 0);
    assert_eq!(b.patrol_groups_mut().take_id(), 1);
}

struct Mock<'a> {
    owner: &'a dyn GameWorld,
    log: Vec<String>,
    file: Vec<u32>,
    read_at: usize,
    fail_read_at: Option<usize>,
    release_during_detach: Option<PatrolGroupId>,
}

impl<'a> Mock<'a> {
    fn new(owner: &'a dyn GameWorld) -> Self {
        Self { owner, log: Vec::new(), file: Vec::new(), read_at: 0, fail_read_at: None, release_during_detach: None }
    }
}
impl PatrolGroupHost for Mock<'_> {
    fn unlink(&mut self, unit: UnitHandle, sim_world: &mut crate::World) {
        if let Some(route) = self.release_during_detach.take() {
            assert_eq!(sim_world.patrol_groups().get(route).unwrap().points.clone(), [unit]);
            assert!(!dereference(self.owner, route, self, sim_world));
            assert_eq!(sim_world.patrol_groups().get(route).unwrap().points.clone(), [unit]);
        }
        self.log.push(format!("unlink {unit:x}"));
    }
    fn kill_unit(&mut self, unit: UnitHandle, kill: bool, _sim_world: &mut crate::World) {
        self.log.push(format!("kill {unit:x} {kill}"));
    }
    fn write_u32(&mut self, value: u32) -> ee_base::fs::Result<()> {
        self.file.push(value);
        Ok(())
    }
    fn write_bool(&mut self, value: bool) -> ee_base::fs::Result<()> {
        self.file.push(value as u32);
        Ok(())
    }
    fn read_u32(&mut self) -> ee_base::fs::Result<u32> {
        if self.fail_read_at == Some(self.read_at) || self.read_at >= self.file.len() {
            return Err(ee_base::fs::Error::AlreadyOpen);
        }
        self.read_at += 1;
        Ok(self.file[self.read_at - 1])
    }
    fn read_bool(&mut self) -> ee_base::fs::Result<bool> {
        Ok(self.read_u32()? != 0)
    }
}

#[test]
fn a_broken_patrol_archive_preserves_read_ids_and_reserves_its_number() {
    let owner: &dyn GameWorld = &TestOwner(std::sync::Mutex::new(crate::World::new()));
    let mut groups = PatrolGroups::new();
    for fail in 0..=6 {
        let mut host = Mock::new(owner);
        host.file = vec![88, 2, 23, 44, 1, 1, 77];
        host.fail_read_at = Some(fail);
        let (handle, result) =
            RestoredRoute::read(GroupFields::default(), SaveVersion::minor(254), &mut host).install(&mut groups);
        assert_eq!(result, Err(ee_base::fs::Error::AlreadyOpen));
        assert_eq!(groups.next_id, fail as u32 + 1);
        let record = groups.get(handle).unwrap();
        assert_eq!(record.fields.id, if fail == 0 { 0 } else { 88 });
        assert!(record.points.is_empty());
        assert_eq!(record.saved, [23, 44][..fail.saturating_sub(2).min(2)]);
        assert_eq!(record.fields.is_loop, fail > 4);
        assert_eq!(record.fields.is_town_patrol, fail > 5);
        assert_eq!(record.refs, 1);
    }
}

#[test]
fn a_town_patrol_has_a_reference_for_each_owner_and_is_appended_in_order() {
    let mut world = crate::World::new();
    let mut player = Box::new(crate::world::Player::new());
    player.lists = Some(Box::default());
    let handle = world.register_unplaced_player(player);
    let first = TownPatrol(handle).attach(&mut world);
    let second = TownPatrol(handle).attach(&mut world);
    let lists = world.player_by_handle(handle).unwrap().lists.as_deref().unwrap();
    assert_eq!(lists.patrols, [first, second]);
    let route = world.patrol_groups().get(second).unwrap();
    assert_eq!(route.id(), 1);
    assert!(route.is_town_patrol());
    assert_eq!(route.refs, 2);
}

#[test]
fn a_unit_holds_the_lone_patrol_allocated_for_its_staged_owner() {
    use crate::units::cu_records::Change;
    let mut world = crate::World::new();
    let mut owner = Box::new(crate::world::Player::new());
    owner.rts.player_id = crate::ids::PlayerId::new(7).unwrap();
    let player = world.register_unplaced_player(owner);
    let at = [3, 4];
    let (group, action) = (RouteCursor::Lone { owner: player, at }, &mut RouteEdit::Single).prepare_in(&mut world);
    let group = group.unwrap();
    assert_eq!(action, Some(RouteAction::Create { at, after: None, player: seat(7) }));
    let (unit, handle) = world.units_mut().insert(Box::new(crate::world::Unit::new(true)), false);
    Change::PatrolGroup(Some(group)).apply(&mut world, Some(handle));
    assert_eq!(world.units().get(unit).unwrap().complex.patrol_group, Some(group));
    assert_eq!(world.patrol_groups().get(group).unwrap().refs, 2);
}

#[test]
fn a_patrol_save_resolves_all_ids_and_the_counter_in_its_own_world() {
    let mut world = crate::World::new();
    let group = new_group_in(world.patrol_groups_mut());
    let mut unit = Box::new(crate::world::Unit::new(false));
    unit.rts.unit_id = 99;
    let (_, handle) = world.units_mut().insert(unit, false);
    world.patrol_groups_mut().get_mut(group).unwrap().points = vec![handle, UnitHandle::fixture(9_999), handle];
    let route = world.patrol_groups().get(group).unwrap();
    let saved = route.snapshot(&world);
    assert_eq!(saved.ids, [99, 0, 99]);
    assert_eq!(saved.next_id, 1);
    assert_eq!(saved.fields.id, 0);
}

#[test]
fn the_group_object_counts_references_and_kills_its_points_last() {
    let owner: &dyn GameWorld = &TestOwner(std::sync::Mutex::new(crate::World::new()));
    let mut host = Mock::new(owner);
    let group = owner.update(|w| new_group_in(w.patrol_groups_mut()));
    let f = owner.inspect(|w| w.patrol_groups().get(group).unwrap().fields);
    assert!(!f.is_loop && !f.is_town_patrol);
    owner.update(|w| set_group_points(w, group, &UnitHandle::known([1, 2])));
    assert_eq!(owner.inspect(|w| w.patrol_groups().get(group).unwrap().points.clone()).len(), 2);
    owner.update(|w| w.patrol_groups_mut().get_mut(group).unwrap().retain());
    assert!(!owner.update(|sim_world| dereference(owner, group, &mut host, sim_world)));
    assert!(host.log.is_empty());
    // the last reference: the destructor's body detaches and kills both points, then the object goes
    assert!(owner.update(|sim_world| dereference(owner, group, &mut host, sim_world)));
    assert_eq!(host.log, ["unlink 1", "kill 1 false", "unlink 2", "kill 2 false"]);
}

#[test]
fn a_reference_given_back_during_the_body_wraps() {
    let owner: &dyn GameWorld = &TestOwner(std::sync::Mutex::new(crate::World::new()));
    let mut host = Mock::new(owner);
    let group = owner.update(|w| new_group_in(w.patrol_groups_mut()));
    owner.update(|w| w.patrol_groups_mut().get_mut(group).unwrap().retain());
    let point = UnitHandle::fixture(13);
    owner.update(|w| set_group_points(w, group, &[point]));
    host.release_during_detach = Some(group);
    assert!(!owner.update(|sim_world| dereference(owner, group, &mut host, sim_world)));
    assert!(owner.update(|sim_world| dereference(owner, group, &mut host, sim_world)));
    assert!(host.release_during_detach.is_none());
    assert!(owner.inspect(|w| w.patrol_groups().get(group).is_none()));
}

#[test]
fn closest_world_point_keeps_the_first_equal_distance() {
    let mut world = crate::World::new();
    let mut point = |x| {
        let mut unit = Box::new(crate::world::Unit::new(true));
        unit.physical_model.location.m[0][3] = x;
        unit.physical_model.location.m[1][3] = -3.0;
        world.units_mut().insert(unit, true).1
    };
    let (a, b) = (point(3.0), point(5.0));
    let mut route = EeUnitsPatrolGroup::default();
    assert_eq!(route.closest(world.units(), [4, -3]), None);
    route.points.extend([a, b]);
    assert_eq!(route.closest(world.units(), [4, -3]), Some(a));
    assert_eq!(route.closest(world.units(), [6, -3]), Some(b));
    let mut off_route = Box::new(crate::world::Unit::new(true));
    off_route.rts.tile_xy = Some([4, -3]);
    let off_route = Some(world.units_mut().insert(off_route, true).1);
    assert_eq!(route.neighbor(world.units(), off_route, Direction::Next), Some(b));
    assert_eq!(route.neighbor(world.units(), off_route, Direction::Previous), None);
    route.fields.is_loop = true;
    assert_eq!(route.neighbor(world.units(), off_route, Direction::Previous), Some(b));
    assert_eq!(route.neighbor(world.units(), Some(b), Direction::Next), Some(a));
    route.points.reverse();
    assert_eq!(route.closest(world.units(), [4, -3]), Some(b));
}

#[test]
fn insertion_uses_the_order_after_creation_and_appends_when_no_predecessor() {
    let mut world = crate::World::new();
    let group = new_group_in(world.patrol_groups_mut());
    let route = world.patrol_groups_mut().get_mut(group).unwrap();
    route.fields.is_loop = true;
    route.points = UnitHandle::known([9, 12, 15]).to_vec();

    insert_created(&mut world, group, Some(UnitHandle::fixture(12)), UnitHandle::fixture(13));
    insert_created(&mut world, group, None, UnitHandle::fixture(21));
    assert_eq!(world.patrol_groups().get(group).unwrap().points(), UnitHandle::known([9, 12, 13, 15, 21]));
}

#[test]
fn only_the_selected_patrol_is_retained() {
    let owner: &dyn GameWorld = &TestOwner(std::sync::Mutex::new(crate::World::new()));
    let mut host = Mock::new(owner);
    let first = owner.update(|w| new_group_in(w.patrol_groups_mut()));
    let other = owner.update(|w| new_group_in(w.patrol_groups_mut()));
    assert_eq!(owner.update(|w| RetainRoute(|_: &crate::World| None).apply_in(w)), None);
    let chosen = owner.update(|world| {
        RetainRoute(|w: &crate::World| {
            assert!(w.patrol_groups().get(first).is_some());
            Some(other)
        })
        .apply_in(world)
    });
    assert_eq!(chosen, Some(other));
    assert!(owner.update(|sim_world| dereference(owner, first, &mut host, sim_world)));
    assert!(!owner.update(|sim_world| dereference(owner, other, &mut host, sim_world)));
    assert!(owner.update(|sim_world| dereference(owner, other, &mut host, sim_world)));
}

#[test]
fn outgoing_patrol_ids_survive_until_the_last_unit_is_released() {
    let owner: &dyn GameWorld = &TestOwner(std::sync::Mutex::new(crate::World::new()));
    let mut host = Mock::new(owner);
    owner.update(|world| super::super::ffi::set_clearing_in(world, false));
    let first = owner.update(|w| new_group_in(w.patrol_groups_mut()));
    owner.update(|world| super::super::ffi::set_clearing_in(world, true));
    let last = owner.update(|w| new_group_in(w.patrol_groups_mut()));
    assert_eq!(owner.inspect(|w| w.patrol_groups().get(first).unwrap().id()), 0);
    assert_eq!(owner.inspect(|w| w.patrol_groups().get(last).unwrap().id()), 1);
    assert!(owner.update(|sim_world| dereference(owner, first, &mut host, sim_world)));
    assert!(owner.update(|sim_world| dereference(owner, last, &mut host, sim_world)));
    owner.update(|world| super::super::ffi::set_clearing_in(world, false));
    let incoming = owner.update(|w| new_group_in(w.patrol_groups_mut()));
    assert_eq!(owner.inspect(|w| w.patrol_groups().get(incoming).unwrap().id()), 0);
    assert!(owner.update(|sim_world| dereference(owner, incoming, &mut host, sim_world)));
}

#[test]
fn route_edits_stay_with_their_own_arena_even_when_handles_match() {
    let mut first = crate::World::new();
    let mut second = crate::World::new();
    let group = new_group_in(first.patrol_groups_mut());
    assert_eq!(group, new_group_in(second.patrol_groups_mut()));
    let id = group;
    let route = first.patrol_groups_mut().get_mut(group).unwrap();
    route.points = UnitHandle::known([8, 11, 8]).to_vec();
    route.fields.is_loop = true;
    assert!(!remove_first(&mut route.points, UnitHandle::fixture(8)));
    let route = first.patrol_groups().get(id).unwrap();
    assert!(route.is_loop());
    assert_eq!(route.points(), &UnitHandle::known([11, 8]));
    let route = second.patrol_groups().get(id).unwrap();
    assert!(!route.is_loop());
    assert!(route.points().is_empty());
    assert_eq!(ReleaseRoute(id).apply_in(&mut first), Some(UnitHandle::known([11, 8]).to_vec()));
    assert_eq!(first.patrol_groups().get(id).unwrap().points(), &UnitHandle::known([11, 8]));
    RetireRoute(id).apply_in(&mut first);
    assert!(first.patrol_groups().get(id).is_none());
    assert_eq!(ReleaseRoute(id).apply_in(&mut second), Some(Vec::new()));
    assert!(second.patrol_groups().get(id).is_none());
}

#[test]
fn repairing_patrol_ids_uses_the_units_player_and_retains_only_the_match() {
    use crate::units::dop_records::{RecordUpdate, RestorePatrol};
    use crate::units::rec;
    use crate::world::Unit;
    use crate::World;
    let mut world = World::new();
    let id = crate::ids::PlayerId::new(3).unwrap();
    let mut owner = Box::new(crate::world::Player::new());
    owner.lists = Some(Box::default());
    let first = new_group_in(world.patrol_groups_mut());
    let second = new_group_in(world.patrol_groups_mut());
    let stale = new_group_in(world.patrol_groups_mut());
    world.patrol_groups_mut().remove(stale).unwrap();
    owner.lists.as_mut().unwrap().patrols.extend([stale, first, second]);
    world.set_player(id, owner);
    let mut unit = Box::new(Unit::new(true));
    unit.rts.player = Some(id);
    unit.pending_load_refs_mut().patrol_group = 1;
    let (_, target) = world.units_mut().insert(unit, false);
    assert_eq!(RestorePatrol(7).apply(&mut world, target), 7);
    assert_eq!(rec::unit_in(&world, target).unwrap().complex.patrol_group, Some(second));

    for (saved, expected) in [(0, 3), (7, 3), (u32::MAX, 7)] {
        rec::unit_mut_in(&mut world, target).unwrap().pending_load_refs_mut().patrol_group = saved;
        assert_eq!(RestorePatrol(7).apply(&mut world, target), expected);
        assert!(rec::unit_in(&world, target).unwrap().complex.patrol_group.is_none());
    }

    assert_eq!(world.patrol_groups().get(first).unwrap().refs, 1);
    assert_eq!(world.patrol_groups().get(second).unwrap().refs, 2);
}

#[test]
fn town_repair_adopts_the_first_free_matching_route_and_retains_it_once() {
    use crate::astar::continent_grid::TilePoint;
    use crate::units::player_rest::town_needing_refresh;

    let mut world = crate::World::new();
    let mut pl = Box::new(crate::world::Player::new());
    let owner_handle = world.name_player(&mut pl);
    let town = world.towns_mut().alloc_town(owner_handle).1;
    let other = world.towns_mut().alloc_town(owner_handle).1;
    world.towns_mut().get_mut(town).unwrap().area.area.hull.push(TilePoint::new(3, 4));
    let mut u = Box::new(crate::world::Unit::new(true));
    u.rts.tile_xy = Some([3, 4]);
    let (_, point) = world.units_mut().insert(u, false);
    let routes = [false, true, true, true].map(|is_town_patrol| {
        world.patrol_groups_mut().alloc(EeUnitsPatrolGroup {
            fields: GroupFields { is_town_patrol, ..Default::default() },
            refs: 1,
            points: vec![point],
            saved: Vec::new(),
        })
    });
    world.towns_mut().get_mut(other).unwrap().town.patrol_group = Some(routes[1]);
    let lists = pl.lists.get_or_insert_with(Default::default);
    lists.towns.extend([Some(town), Some(other)]);
    lists.patrols.extend(routes);
    let player = world.register_unplaced_player(pl);
    assert_eq!(town_needing_refresh(&mut world, player, 0, false), Some(town));
    assert_eq!(town_needing_refresh(&mut world, player, 0, true), None);
    assert_eq!(world.towns().get(town).unwrap().town.patrol_group, Some(routes[2]));
    assert_eq!(town_needing_refresh(&mut world, player, 0, true), None);
    assert_eq!(routes.map(|id| world.patrol_groups().get(id).unwrap().refs), [1, 1, 2, 1]);
}

fn point(world: &mut crate::World, x: i32, y: i32) -> UnitHandle {
    let mut unit = Box::new(crate::world::Unit::new(true));
    unit.rts.object_kind = crate::units::kinds::ObjectKind::ComplexUnit;
    unit.rts.tile_xy = Some([x, y]);
    unit.rts.player = crate::ids::PlayerId::new(1);
    unit.physical_model.location.m[0][3] = x as f32;
    unit.physical_model.location.m[1][3] = y as f32;
    let (id, handle) = world.units_mut().insert(unit, true);
    world.units_mut().get_mut(id).unwrap().unit.complex_unit = Some(id);
    handle
}

#[test]
fn town_edits_restore_the_survivors_after_deletion_and_order_new_points() {
    let mut world = crate::World::new();
    let mut player = Box::new(crate::world::Player::new());
    player.rts.player_id = crate::ids::PlayerId::new(1).unwrap();
    player.lists = Some(Box::default());
    let owner = world.name_player(&mut player);
    world.set_player(crate::ids::PlayerId::new(1).unwrap(), player);
    let group = TownPatrol(owner).attach(&mut world);
    let a = point(&mut world, 0, 0);
    let b = point(&mut world, 5, 0);
    let c = point(&mut world, 9, 9);
    world.patrol_groups_mut().get_mut(group).unwrap().points = vec![a, b, c];
    let mut edit = RouteEdit::Town(TownEdit::new(owner, &[(9, 9), (1, 1), (0, 0)]));
    assert_eq!(edit.advance(&mut world, group, Resume::Start), Some(RouteAction::Delete(b)));
    world.patrol_groups_mut().get_mut(group).unwrap().points.clear();
    assert_eq!(
        edit.advance(&mut world, group, Resume::Deleted),
        Some(RouteAction::Create { at: [1, 1], after: Some(c), player: seat(1) })
    );
    let d = point(&mut world, 1, 1);
    assert_eq!(edit.advance(&mut world, group, Resume::Created { after: Some(c), unit: Some(d) }), None);
    let route = world.patrol_groups().get(group).unwrap();
    assert_eq!(route.points(), [c, d, a]);
    assert_eq!(route.refs, 3);
    assert_eq!(world.units().get_by_handle(d).unwrap().complex.patrol_group, Some(group));
    assert!(route.is_loop());
    assert!(!remove_point(&mut world, group, a));
    assert!(!remove_point(&mut world, group, d));
    let route = world.patrol_groups().get(group).unwrap();
    assert_eq!(route.neighbor(world.units(), Some(c), Direction::Next), Some(c));
    assert_eq!(route.neighbor(world.units(), Some(c), Direction::Previous), Some(c));
    assert!(remove_point(&mut world, group, c));
    assert_eq!(world.patrol_groups().get(group).unwrap().refs, 2);
    assert!(world.player_by_handle(owner).unwrap().lists.as_ref().unwrap().patrols.is_empty());
}

#[test]
fn a_point_that_was_not_created_leaves_the_route_as_it_was() {
    let mut w = crate::World::new();
    let group = new_group_in(w.patrol_groups_mut());
    let a = point(&mut w, 0, 0);
    set_group_points(&mut w, group, &[a]);
    let refs = w.patrol_groups().get(group).unwrap().refs;
    let resume = RouteCursor::Existing(group, Resume::Created { after: Some(a), unit: None });
    assert_eq!((resume, &mut RouteEdit::Single).prepare_in(&mut w), (Some(group), None));
    let route = w.patrol_groups().get(group).unwrap();
    assert_eq!(route.points(), [a]);
    assert_eq!(route.refs, refs);
    assert!(!route.is_loop());
}

#[test]
fn an_order_without_a_route_gets_no_point() {
    use crate::units::goal_obj::goal_new_in;
    let mut w = crate::World::new();
    let mut player = Box::new(crate::world::Player::new());
    player.rts.player_id = crate::ids::PlayerId::new(1).unwrap();
    player.lists = Some(Box::default());
    let owner = w.name_player(&mut player);
    w.set_player(crate::ids::PlayerId::new(1).unwrap(), player);
    let target = point(&mut w, 3, 7);
    let id = w.units().id_of_handle(target).unwrap();
    w.units_mut().register_saved_id(crate::ids::SavedUnitId::new(17), id);
    let routeless = goal_new_in(&mut w, EEUnitGoalKind::kGoalPatrol, false, 0);
    for goal in [None, Some(routeless)] {
        let cursor = RouteCursor::Goal { owner, goal, at: [3, 4] };
        assert_eq!((cursor, &mut RouteEdit::Register { owner, goal }).prepare_in(&mut w), (None, None));
    }
    // The first unit has no route, the second does not exist.
    for unit in [17, 13] {
        let cursor = RouteCursor::Ordered { player: owner, command: PatrolAppend::Target { unit, target: 17 } };
        assert_eq!((cursor, &mut RouteEdit::Single).prepare_in(&mut w), (None, None));
    }
    assert!(w.player_by_handle(owner).unwrap().lists.as_ref().unwrap().patrols.is_empty());
}

#[test]
fn adding_on_the_first_tile_only_closes_the_loop() {
    let mut world = crate::World::new();
    let group = new_group_in(world.patrol_groups_mut());
    let a = point(&mut world, 0, 0);
    let mut map = crate::world::Map::new(1.);
    map.rts.size = 1;
    map.reserve_tiles(1);
    map.reset_grid(1);
    let (idx, _) = map.take_next_tile(0.).unwrap();
    map.set_grid_slot(0, 0, Some(idx));
    map.tile_mut(0, 0).unwrap().add_unit_raw(a);
    world.install_map(Box::new(map));
    world.patrol_groups_mut().get_mut(group).unwrap().points.push(a);
    assert_eq!(
        (RouteCursor::Existing(group, Resume::Append { at: [0, 0], player: seat(1) }), &mut RouteEdit::Single)
            .prepare_in(&mut world),
        (Some(group), None)
    );
    let route = world.patrol_groups().get(group).unwrap();
    assert!(route.is_loop());
    assert_eq!(route.points(), [a]);
}

#[test]
fn patrol_state_ends_before_the_next_record_in_each_file_layout() {
    let owner: &dyn GameWorld = &TestOwner(std::sync::Mutex::new(crate::World::new()));
    for (version, town, floor) in
        [(SaveVersion::minor(253), false, 0), (SaveVersion::minor(254), true, 40), (SaveVersion::new(1, 0), true, 40)]
    {
        let mut host = Mock::new(owner);
        let record = PatrolSave {
            fields: GroupFields { id: 9, is_loop: true, is_town_patrol: true },
            ids: vec![0x0100_0001],
            next_id: 40,
        };
        save(record, version, &mut host).unwrap();
        host.file.push(1234);
        let route = RestoredRoute::read(GroupFields::default(), version, &mut host);
        route.result.unwrap();
        assert_eq!(route.fields.id, 9);
        assert!(route.fields.is_loop);
        assert_eq!(route.fields.is_town_patrol, town);
        assert_eq!(route.floor, floor);
        assert_eq!(route.ids, Some(vec![0x0100_0001]));
        assert_eq!(host.read_u32().unwrap(), 1234);
        assert_eq!(host.read_at, host.file.len());
    }
}

#[test]
fn repair_keeps_the_resolved_prefix_and_retains_each_unit_once() {
    use crate::world::{game_hooks::GameSession, view_tests::FakeWorld, WorldView};
    let owner: &dyn GameWorld = &TestOwner(std::sync::Mutex::new(crate::World::new()));
    let mut host = Mock::new(owner);
    let record = || PatrolSave {
        fields: GroupFields { id: 9, is_loop: true, is_town_patrol: true },
        ids: vec![0x0100_0001, 0x0100_0002],
        next_id: 40,
    };
    assert_eq!(save(record(), SaveVersion::minor(253), &mut host), Ok(()));
    assert_eq!(host.file, [9, 2, 0x0100_0001, 0x0100_0002, 1]);
    host.file.clear();
    assert_eq!(save(record(), SaveVersion::minor(254), &mut host), Ok(()));
    assert_eq!(host.file, [9, 2, 0x0100_0001, 0x0100_0002, 1, 1, 40]);
    let mut header = FakeWorld::default();
    let mut world = crate::World::new();
    let a = point(&mut world, 0, 0);
    let b = point(&mut world, 1, 0);
    let mut player = Box::new(crate::world::Player::new());
    player.rts.player_id = crate::ids::PlayerId::new(1).unwrap();
    for (n, h) in [(1, a), (2, b)] {
        world.units_mut().get_by_handle_mut(h).unwrap().rts.unit_id = 0x0100_0000 | n;
        player.buckets[n as usize].first = Some(h);
        player.buckets[n as usize].count = 1;
    }
    header.rts.num_players = 2;
    header.rts.players[1] = Some(world.name_player(&mut player));
    GameSession::publish(&mut world, WorldView::fixture(&header).fixture_records());
    world.set_player(crate::ids::PlayerId::new(1).unwrap(), player);
    let (group, result) = RestoredRoute::read(GroupFields::default(), SaveVersion::minor(254), &mut host)
        .install(world.patrol_groups_mut());
    assert_eq!(result, Ok(()));
    assert_eq!(world.patrol_groups().next_id, 40);
    let old = new_group_in(world.patrol_groups_mut());
    world.units_mut().get_by_handle_mut(b).unwrap().complex.patrol_group = Some(old);
    let mut repair = Repair::default();
    assert_eq!(repair.advance(&mut world, group, None), Ok(Some(b)));
    assert_eq!(world.patrol_groups().get(group).unwrap().points(), [a]);
    super::super::cu_records::Change::PatrolGroup(Some(group)).apply(&mut world, Some(b));
    assert_eq!(repair.advance(&mut world, group, Some(b)), Ok(None));
    let route = world.patrol_groups().get(group).unwrap();
    assert_eq!(route.points(), [a, b]);
    assert_eq!(route.refs, 3);
    // a second loaded route: one unit named twice, then one that is gone
    world.units_mut().get_by_handle_mut(a).unwrap().complex.patrol_group = None;
    host.file = vec![10, 3, 0x0100_0001, 0x0100_0001, 987, 1, 1, 41];
    host.read_at = 0;
    let (group, result) = RestoredRoute::read(GroupFields::default(), SaveVersion::minor(254), &mut host)
        .install(world.patrol_groups_mut());
    assert_eq!(result, Ok(()));
    assert_eq!(Repair::default().advance(&mut world, group, None), Err(3));
    let route = world.patrol_groups().get(group).unwrap();
    assert_eq!(route.points(), [a, a]);
    assert_eq!(route.refs, 2);
}

#[test]
fn relinking_waits_for_release_and_inserts_against_the_changed_route() {
    let mut world = crate::World::new();
    let group = new_group_in(world.patrol_groups_mut());
    let old = new_group_in(world.patrol_groups_mut());
    let a = point(&mut world, 0, 0);
    let b = point(&mut world, 1, 0);
    let c = point(&mut world, 2, 0);
    set_group_points(&mut world, group, &[a]);
    let mut edit = RouteEdit::Single;
    assert_eq!(
        edit.advance(&mut world, group, Resume::Append { at: [1, 0], player: seat(1) }),
        Some(RouteAction::Create { at: [1, 0], after: Some(a), player: seat(1) })
    );
    world.units_mut().get_by_handle_mut(b).unwrap().complex.patrol_group = Some(old);
    set_group_points(&mut world, old, &[c]);
    let Some(RouteAction::Detach { after, unit, retire, points }) =
        edit.advance(&mut world, group, Resume::Created { after: Some(a), unit: Some(b) })
    else {
        panic!("expected old route to detach")
    };
    assert_eq!((after, unit, points), (Some(a), b, vec![c]));
    assert_eq!(world.patrol_groups().get(group).unwrap().points(), [a]);
    assert_eq!(world.patrol_groups().get(group).unwrap().refs, 1);
    set_group_points(&mut world, group, &[a, c]);
    assert_eq!(edit.advance(&mut world, group, Resume::Detached { after, unit, retire }), None);
    assert!(world.patrol_groups().get(old).is_none());
    let route = world.patrol_groups().get(group).unwrap();
    assert_eq!(route.points(), [a, b, c]);
    assert_eq!(route.refs, 2);
}

#[test]
fn archive_transfers_one_reference_and_drops_a_partial_route_on_error() {
    let owner: &dyn GameWorld = &TestOwner(std::sync::Mutex::new(crate::World::new()));
    let player = owner.update(|world| {
        let mut player = Box::new(crate::world::Player::new());
        player.lists = Some(Box::default());
        world.register_unplaced_player(player)
    });
    let mut host = Mock::new(owner);
    host.file = vec![88, 2, 23, 44, 1, 1, 77];
    let route = RestoredRoute::read(GroupFields::default(), SaveVersion::minor(254), &mut host);
    owner.update(|world| route.publish(world, player)).unwrap();
    host.read_at = 0;
    host.fail_read_at = Some(3);
    let partial = RestoredRoute::read(GroupFields::default(), SaveVersion::minor(254), &mut host);
    let (failed, status) = owner.update(|world| partial.publish(world, player)).unwrap_err();
    assert_eq!(status, ee_base::fs::Error::AlreadyOpen);
    assert!(owner.update(|sim_world| dereference(owner, failed, &mut host, sim_world)));
    // The ids of a broken archive are not units: nothing is unlinked or killed for them.
    assert!(host.log.is_empty());
    owner.inspect(|world| {
        let lists = world.player_by_handle(player).unwrap().lists.as_deref().unwrap();
        assert_eq!(lists.patrols.len(), 1);
        let live = world.patrol_groups().get(lists.patrols[0]).unwrap();
        assert_eq!(live.refs, 1);
        assert_eq!(live.saved, [23, 44]);
        assert!(live.points.is_empty());
        assert!(world.patrol_groups().get(failed).is_none());
    });
}

#[test]
fn removing_the_final_patrol_point_releases_its_link_and_the_list_reference() {
    let mut world = crate::World::new();
    let slot = crate::ids::PlayerId::new(1).unwrap();
    let mut player = Box::new(crate::world::Player::new());
    player.lists = Some(Box::default());
    let owner = world.name_player(&mut player);
    world.set_player(slot, player);
    let group = TownPatrol(owner).attach(&mut world);
    let mut point = Box::new(crate::world::Unit::new(true));
    point.rts.player = Some(slot);
    point.complex.patrol_group = Some(group);
    let (id, unit) = world.units_mut().insert(point, false);
    let route = world.patrol_groups_mut().get_mut(group).unwrap();
    route.retain();
    route.points.push(unit);
    assert!(matches!(Release::Point(unit).prepare_in(&mut world), std::ops::ControlFlow::Break(false)));
    assert_eq!(world.units().get(id).unwrap().complex.patrol_group, None);
    assert!(world.player_by_handle(owner).unwrap().lists.as_deref().unwrap().patrols.is_empty());
    assert_eq!(world.patrol_groups().get(group).unwrap().refs, 1);
    assert_eq!(take_last_or_retain(&mut world, group), None);
    assert_eq!(world.patrol_groups().get(group).unwrap().refs, 2);
}

#[test]
fn invalidation_keeps_other_points_visible_during_reentrant_release() {
    let owner: &dyn GameWorld = &TestOwner(std::sync::Mutex::new(crate::World::new()));
    let (group, unit) = owner.update(|w| {
        let group = new_group_in(w.patrol_groups_mut());
        let mut point = Box::new(crate::world::Unit::new(true));
        point.complex.patrol_group = Some(group);
        let (_, unit) = w.units_mut().insert(point, false);
        set_group_points(w, group, &[unit, UnitHandle::fixture(13)]);
        (group, unit)
    });
    let mut host = Mock::new(owner);
    host.release_during_detach = Some(group);
    assert!(owner.update(|sim_world| Release::Point(unit).run(owner, &mut host, sim_world)));
    assert_eq!(host.log, ["unlink d", "kill d false"]);
    owner.inspect(|w| {
        assert!(w.patrol_groups().get(group).is_none());
        assert!(w.units().get_by_handle(unit).unwrap().complex.patrol_group.is_none());
    });
}

#[test]
fn replacing_a_last_link_waits_for_detach_before_retaining_its_successor() {
    use std::ops::ControlFlow::{Break, Continue};
    let mut world = crate::World::new();
    let old = new_group_in(world.patrol_groups_mut());
    let next = new_group_in(world.patrol_groups_mut());
    let unit = point(&mut world, 3, 4);
    world.units_mut().get_by_handle_mut(unit).unwrap().complex.patrol_group = Some(old);
    set_group_points(&mut world, old, &[unit]);
    let Continue((retire, points)) = (Release::Relink { unit, next: Some(next) }).prepare_in(&mut world) else {
        panic!("expected detach")
    };
    assert_eq!(points, [unit]);
    assert_eq!(world.units().get_by_handle(unit).unwrap().complex.patrol_group, Some(old));
    assert_eq!(world.patrol_groups().get(next).unwrap().refs, 1);
    assert!(matches!(Release::Relink { unit, next: None }.prepare_in(&mut world), Break(false)));
    assert!(world.units().get_by_handle(unit).unwrap().complex.patrol_group.is_none());
    assert!(matches!(retire.prepare_in(&mut world), Break(true)));
    assert!(world.patrol_groups().get(old).is_none());
    assert_eq!(world.units().get_by_handle(unit).unwrap().complex.patrol_group, Some(next));
    assert_eq!(world.patrol_groups().get(next).unwrap().refs, 2);
}

#[test]
fn ordered_points_resolve_the_saved_target_and_sender_before_creation() {
    let mut w = crate::World::new();
    let mut player = Box::new(crate::world::Player::new());
    player.rts.player_id = crate::ids::PlayerId::new(1).unwrap();
    let handle = w.name_player(&mut player);
    w.set_player(crate::ids::PlayerId::new(1).unwrap(), player);
    let group = new_group_in(w.patrol_groups_mut());
    let a = point(&mut w, 0, 0);
    let b = point(&mut w, 3, 7);
    set_group_points(&mut w, group, &[a]);
    super::super::cu_records::Change::PatrolGroup(Some(group)).apply(&mut w, Some(a));
    for (saved, unit) in [(13, a), (17, b)] {
        let id = w.units().id_of_handle(unit).unwrap();
        w.units_mut().register_saved_id(crate::ids::SavedUnitId::new(saved), id);
    }
    for command in [PatrolAppend::Target { unit: 13, target: 17 }, PatrolAppend::Tile { group, at: [3, 7] }] {
        let cursor = RouteCursor::Ordered { player: handle, command };
        assert_eq!(
            (cursor, &mut RouteEdit::Single).prepare_in(&mut w),
            (Some(group), Some(RouteAction::Create { at: [3, 7], after: Some(a), player: seat(1) }))
        );
    }
}

#[test]
fn point_creation_registers_the_goals_current_route_after_the_callback() {
    use crate::units::{goal_obj::goal_new_in, patrol::Patrol};
    use crate::world::GoalKind;
    let mut world = crate::World::new();
    let mut player = Box::new(crate::world::Player::new());
    player.rts.player_id = crate::ids::PlayerId::new(7).unwrap();
    player.lists = Some(Box::default());
    let owner = world.register_unplaced_player(player);
    let goal = goal_new_in(&mut world, EEUnitGoalKind::kGoalPatrol, false, 0);
    let old = new_group_in(world.patrol_groups_mut());
    let new = new_group_in(world.patrol_groups_mut());
    world.goals_mut().set_kind_state(goal, GoalKind::Patrol(Patrol::empty(old)));
    let mut edit = RouteEdit::Register { owner, goal: Some(goal) };
    let at = [3, 4];
    let first = RouteCursor::Goal { owner, goal: Some(goal), at };
    assert_eq!(
        (first, &mut edit).prepare_in(&mut world),
        (Some(old), Some(RouteAction::Create { at, after: None, player: seat(7) }))
    );
    assert!(world.player_by_handle(owner).unwrap().lists.as_ref().unwrap().patrols.is_empty());
    let unit = point(&mut world, 3, 4);
    world.goals_mut().set_kind_state(goal, GoalKind::Patrol(Patrol::empty(new)));
    let resume = RouteCursor::Existing(old, Resume::Created { after: None, unit: Some(unit) });
    assert_eq!((resume, &mut edit).prepare_in(&mut world), (Some(old), None));
    assert_eq!(world.patrol_groups().get(old).unwrap().points(), &[unit]);
    assert_eq!(world.player_by_handle(owner).unwrap().lists.as_ref().unwrap().patrols, [new]);
    assert_eq!(world.patrol_groups().get(new).unwrap().refs, 2);
}
