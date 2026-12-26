use super::*;
use crate::ids::FamilyId;
use crate::ids::TechnologyId;
use crate::ids::{PlayerHandle, UnitHandle};
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Call {
    ContinentId,
    TownContinent,
    TownClosest,
    SetManagerContains,
    Waypoints,
    NextWaypoint,
    PathStart,
    TileEmpty,
    MeshValid,
    TechApplySaved,
    KillKilled,
}
use Call::*;

/// Model game state separately from the trace. Queries read typed values, including
/// full-width handles, regardless of the representation used to log their arguments.
#[derive(Default)]
struct World {
    towns: Vec<u64>,
    closest: Vec<(u64, (i32, i32))>,
    continent: u16,
    town_continents: Vec<(u64, u16)>,
    waypoint_unit: Option<u64>,
    valid_mesh_x: Option<i32>,
    tiles_empty: bool,
    copied_tree: Option<crate::ids::TechTreeId>,

    calls: Vec<(Call, u64, i64, i64)>,
    refs: Vec<(char, u64)>,
    rect_units: Vec<UnitHandle>,
    ring: Vec<[i32; 2]>,
}

impl World {
    fn tile(&self, _: u64) -> (i32, i32) {
        (3, 4)
    }

    fn observe(&mut self, op: Call, a: u64, b: i64, c: i64) {
        self.calls.push((op, a, b, c));
    }
}

impl ReloadHost for World {
    fn apply_research(&mut self, _: crate::tech::nodes::BoundTree, research: bool, _sim_world: &mut crate::World) {
        self.observe(TechApplySaved, 0, research as i64, 0);
    }
    fn copy_database(&mut self, tree: crate::ids::TechTreeId, _sim_world: &mut crate::World) {
        self.copied_tree = Some(tree);
        self.refs.push(('t', 0));
    }
    fn deliver_upgrade(&mut self, _: crate::units::selection::UpgradeAction, _sim_world: &mut crate::World) {
        unreachable!("no unit of the class")
    }
}

impl FootprintRecords for World {
    fn advance_outside(&mut self, unit: UnitHandle, _: [f32; 4]) -> Option<[f32; 3]> {
        let unit = unit.raw_u64();
        self.observe(Waypoints, unit, 0, 0);
        if self.waypoint_unit != Some(unit) {
            return None;
        }
        self.observe(NextWaypoint, unit, 0, 0);
        self.observe(PathStart, unit, 0, 0);
        Some([0.; 3])
    }
    fn free_tile(&mut self, _: UnitHandle, (x, y): (i32, i32)) -> Option<bool> {
        self.observe(TileEmpty, 0, x as i64, y as i64);
        if !self.tiles_empty || x == 9 {
            return None;
        }
        self.observe(MeshValid, 0, x as i64, y as i64);
        Some(self.valid_mesh_x == Some(x))
    }
    fn footprint(&mut self, building: UnitHandle) -> Option<Footprint> {
        let (x, y) = self.tile(building.raw_u64());
        self.observe(SetManagerContains, 0, 5, SET_NO_FOOTPRINT);
        Some(Footprint { x, y, size: 2 })
    }
    fn movable_complex(&mut self, u: Option<UnitHandle>, building: UnitHandle) -> Option<UnitHandle> {
        u.filter(|&u| u != building && u.raw() != 0x66)
    }
    fn units_in_rectangle(&mut self, bounds: [f32; 4], units: &mut Vec<UnitHandle>) {
        self.refs.push(('r', bounds[2] as u64));
        units.extend_from_slice(&self.rect_units);
    }
    fn block_ring(&mut self, _: &Footprint, tiles: &mut Vec<[i32; 2]>) {
        self.refs.push(('b', 0));
        tiles.clone_from(&self.ring);
    }
}

impl TownSearch for World {
    fn continent_id(&mut self, x: i32, y: i32) -> u16 {
        self.observe(ContinentId, 0, x as i64, y as i64);
        self.continent
    }
    fn nearest_town(
        &mut self,
        _player: PlayerHandle,
        (x, y): (i32, i32),
        continent: Option<u16>,
    ) -> Option<TownHandle> {
        let towns: Vec<_> = self.towns.iter().map(|&town| TownHandle::from_u64(town)).collect();
        closest_in_order((x, y), &towns, |town| {
            let town = town.raw_u64();
            if let Some(expected) = continent {
                self.observe(TownContinent, town, 0, 0);
                if self.town_continents.iter().find(|v| v.0 == town).map_or(0, |v| v.1) != expected {
                    return None;
                }
            }
            self.calls.push((TownClosest, town, x as i64, y as i64));
            Some(self.closest.iter().find(|(id, _)| *id == town).unwrap().1)
        })
    }
}

impl RestHost for World {
    fn kill_herd_unit(&mut self, unit: UnitHandle, killed: bool, _sim_world: &mut crate::World) {
        self.observe(KillKilled, unit.raw_u64(), killed as i64, 0);
    }
}

#[test]
fn the_nearest_town_is_the_last_of_equals_from_the_end() {
    let mut w = World {
        towns: vec![10, 0, 11, 12],
        town_continents: vec![(11, 7)],
        closest: vec![(10, (2, 0)), (11, (0, -2)), (12, (5, 5))],
        ..Default::default()
    };
    // town 11 (distance 4) is found before town 10 (also 4): the strict compare keeps 11
    assert_eq!(nearest_area(&mut w, PlayerHandle::fixture(1), 0, 0, false), Some(TownHandle::fixture(11)));
    // on continent 7 only town 11
    w.continent = 7;
    assert_eq!(nearest_area(&mut w, PlayerHandle::fixture(1), 0, 0, true), Some(TownHandle::fixture(11)));
    assert_eq!(nearest_area(&mut World::default(), PlayerHandle::fixture(1), 0, 0, false), None);
}

#[test]
fn the_checksum_sums_the_resources_and_population_unsigned() {
    let mut world = crate::World::new();
    let mut pl = Box::new(crate::world::Player::new());
    pl.saved.resource_caps = [1, 2, 3, 4, 5, 6, -1];
    pl.saved.population_count = 10;
    pl.rts.player_id = crate::ids::PlayerId::new(2).unwrap();
    pl.rts.unit_count = 3;
    pl.rts.next_unique_id = 7;
    let player = world.register_unplaced_player(pl);
    let mut out = ErrorChecksum::new(true);
    let staged = checksum(&world, player, &mut out);
    assert!(out.entries.is_empty());
    world.install_player_from_handle(crate::ids::PlayerId::new(2).unwrap(), player);
    let installed = checksum(&world, player, &mut out);
    assert_eq!(out.entries.len(), 3);
    assert_eq!(out.entries[2].description, b"RTSPlayer");
    assert_eq!(out.entries[2].checksum, 30);
    // Neither the World nor output is borrowed while reporting verification errors.
    drop(world);
    let expected = [(b"EETechTree".as_slice(), 0), (b"EEPlayer".as_slice(), 30)];
    assert_eq!(staged.verified(), expected);
    assert_eq!(installed.verified(), expected);
}

#[test]
fn herds_of_type_skip_unmatched_and_stale_entries_in_reverse_order() {
    use crate::units::player_lists::{matching_herds, EeUnitsPlayerLists};
    let mut world = crate::World::new();
    let mut player = crate::world::Player::new();
    let [first, other, last] = [3, 4, 3].map(|animal| {
        let (_, herd) = world.areas_mut().alloc_herd(crate::astar::kinds::AreaType::Herd);
        world.areas_mut().herd_fields_mut(herd).unwrap().animal_id = animal;
        herd
    });
    let herds = [first, other, last].map(Some).to_vec();
    let lists = EeUnitsPlayerLists { herds, ..Default::default() };
    player.lists = Some(Box::new(lists));
    assert_eq!(matching_herds(&world, &player, 3), vec![last, first]);
    assert!(matching_herds(&world, &player, 9).is_empty());
    world.areas_mut().remove_herd(first);
    assert_eq!(matching_herds(&world, &player, 3), vec![last]);
}

#[test]
fn restore_removes_only_the_first_matching_ally_from_each_retained_player() {
    let mut world = crate::World::new();
    let players = [1, 2, 3].map(|id| {
        let mut player = Box::new(crate::world::Player::new());
        player.lists.get_or_insert_with(Default::default).allies.extend([4, 5, 5].map(PlayerHandle::fixture));
        let handle = world.name_player(&mut player);
        world.set_player(crate::ids::PlayerId::new(id).unwrap(), player);
        handle
    });
    remove_ally(&mut world, &players[..2], PlayerHandle::fixture(5));
    let allies = |p| &world.player_by_handle(p).unwrap().lists.as_ref().unwrap().allies;
    assert_eq!(allies(players[0]), &[4, 5].map(PlayerHandle::fixture));
    assert_eq!(allies(players[1]), &[4, 5].map(PlayerHandle::fixture));
    assert_eq!(allies(players[2]), &[4, 5, 5].map(PlayerHandle::fixture));
}

#[test]
fn goal_completion_decides_on_the_live_group_before_callbacks() {
    use crate::units::player_kind::EeUnitsPlayerKindTag;
    let mut world = crate::World::new();
    use crate::units::step::UnitStep;
    let slot = crate::ids::PlayerId::new(2).unwrap();
    world.set_player(slot, Box::new(crate::world::Player::new()));
    let player = world.player_key(slot).unwrap();
    let group = world.groups_mut().alloc(Default::default());
    let mut unit = Box::new(crate::world::Unit::new(true));
    unit.rts.player = Some(slot);
    unit.complex.active_group = Some(group);
    unit.complex.is_detached_from_ai = true;
    unit.complex.citizen_build_queue.push(None);
    let (id, unit) = world.units_mut().insert(unit, false);
    world.player_by_handle_mut(player).unwrap().kind.kind = EeUnitsPlayerKindTag::Computer;
    assert_eq!(UnitStep::new(&mut world, unit, false).finish_goal(), GoalFinish::Computer(player));
    assert!(world.units().get(id).unwrap().complex.is_detached_from_ai);
    let human = crate::ids::PlayerId::new(3).unwrap();
    world.set_player(human, Box::new(crate::world::Player::new()));
    world.units_mut().get_mut(id).unwrap().rts.player = Some(human);
    assert_eq!(UnitStep::new(&mut world, unit, false).finish_goal(), GoalFinish::Done);
    let cx = &mut world.units_mut().get_mut(id).unwrap().complex;
    assert!(!cx.is_detached_from_ai);
    cx.citizen_build_queue.clear();
    assert_eq!(UnitStep::new(&mut world, unit, false).finish_goal(), GoalFinish::Leave(group));
}

#[test]
fn a_zero_camouflage_delay_is_distinct_from_disabling_the_power() {
    let mut w = crate::World::new();
    let (id, unit) = w.units_mut().insert(Box::new(crate::world::unit::Unit::new(true)), false);
    let c = &mut w.units_mut().get_mut(id).unwrap().complex;
    c.is_cloakable = true;
    c.is_cloaked = true;
    c.camouflage_timer = 73;
    c.u32c = 88;
    camouflage_timer(w.units_mut(), unit, Some(0));
    let c = &w.units().get(id).unwrap().complex;
    assert_eq!((c.is_cloakable, c.is_cloaked, c.camouflage_timer, c.u32c), (true, true, 0, 88));
    camouflage_timer(w.units_mut(), unit, None);
    let c = &w.units().get(id).unwrap().complex;
    assert_eq!((c.is_cloakable, c.is_cloaked, c.camouflage_timer, c.u32c), (false, false, 0, 0));
}

#[test]
fn delay_visits_repeated_wonders_and_wraps_time() {
    let mut world = crate::World::new();
    let (id, wonder) = world.units_mut().insert(Box::new(crate::world::unit::Unit::new(true)), false);
    let mut p = Box::new(crate::world::Player::new());
    p.lists = Some(Box::default());
    p.lists.as_mut().unwrap().wonders.extend([wonder, wonder]);
    let player = world.register_unplaced_player(p);
    WonderChange::Delay(-1).update(&mut world, player);
    assert_eq!(world.units().get(id).unwrap().complex.cloaked, u32::MAX - 1);
}

#[test]
fn alliance_resets_both_wonder_lists() {
    let mut world = crate::World::new();
    let [a, b, c] = [(); 3].map(|_| {
        let mut u = Box::new(crate::world::Unit::new(true));
        u.complex.cloaked = 77;
        let (_, handle) = world.units_mut().insert(u, false);
        let mut pl = Box::new(crate::world::Player::new());
        pl.lists.get_or_insert_with(Default::default).wonders.push(handle);
        world.register_unplaced_player(pl)
    });
    WonderChange::Restart { other: b }.update(&mut world, a);
    assert_eq!([a, b, c].map(|p| wonder_time(&world, p, 0)), [0, 0, 77]);
}

#[test]
fn editor_resources_are_set_before_the_player_is_installed() {
    let mut world = crate::World::new();
    let player = world.register_unplaced_player(Box::new(crate::world::Player::new()));
    let pl = world.player_by_handle_mut(player).unwrap();
    pl.saved.resource_caps = [1, 2, 3, 4, 5, 6, 7];
    set_all_resources(&mut world, player, 7);
    assert_eq!(world.player_by_handle(player).unwrap().saved.resource_caps, [1, 2, 7, 7, 7, 7, 7]);
}

#[test]
fn prevention_and_batch_resets_are_session_local() {
    let mut a = crate::World::new();
    let mut b = crate::World::new();
    let report = crate::units::player_rest::DefeatReport::default();
    a.defeat_guard.begin_report(&report);
    a.defeat_guard.configure(true);
    assert!(a.defeat_guard.prevent_local_defeat());
    assert!(!b.defeat_guard.prevent_local_defeat());
    assert_eq!(b.defeat_guard.hits(), 0);
    b.defeat_guard.configure(true);
    assert!(b.defeat_guard.prevent_local_defeat());
    a.clear();
    assert_eq!(report.hits(), 1);
    assert!(a.defeat_guard.prevent_local_defeat());
    assert_eq!(report.hits(), 2);
    a.defeat_guard.begin_report(&report);
    assert_eq!(report.hits(), 0);
    drop(report);
    assert_eq!(a.defeat_guard.hits(), 0);
    assert_eq!(b.defeat_guard.hits(), 1);
    assert!(a.defeat_guard.prevent_local_defeat());
    assert_eq!(a.defeat_guard.hits(), 1);
    a.defeat_guard.configure(false);
    assert!(!a.defeat_guard.prevent_local_defeat());
    assert!(b.defeat_guard.prevent_local_defeat());
    assert_eq!(b.defeat_guard.hits(), 2);
}

#[test]
fn a_game_result_is_announced_once_for_another_player() {
    use crate::ids::PlayerId;
    use crate::units::player_kind::EeUnitsPlayerKindTag;
    use crate::world::{game_hooks::GameSession, view_tests::FakeWorld, Player, WorldView};
    let mut header = FakeWorld::default();
    let mut world = crate::World::new();
    let mut pl = Box::new(Player::new());
    pl.names.name = crate::wide_text::WideText::from_bytes(b"Ann");
    pl.kind.kind = EeUnitsPlayerKindTag::Human;
    pl.saved.game_result = 0;
    let player = world.name_player(&mut pl);
    header.fields.current_player = 1;
    header.rts.players[1] = Some(player);
    header.rts.num_players = 2;
    GameSession::publish(&mut world, WorldView::fixture(&header).fixture_records());
    world.set_player(PlayerId::new(1).unwrap(), pl);
    world.defeat_guard.configure(true);
    assert!(GameResult::prepare(&mut world, player, 2).is_none());
    assert_eq!(world.defeat_guard.hits(), 1);
    assert_eq!(world.player_by_handle(player).unwrap().saved.game_result, 0);
    assert!(GameResult::prepare(&mut world, player, 1).is_none());
    assert_eq!(world.player_by_handle(player).unwrap().saved.game_result, 1);

    let mut other = crate::World::new();
    let mut pl = Box::new(Player::new());
    pl.names.name = crate::wide_text::WideText::from_bytes(b"Ann");
    pl.kind.kind = EeUnitsPlayerKindTag::Human;
    pl.saved.game_result = 0;
    let remote = other.name_player(&mut pl);
    other.set_player(PlayerId::new(1).unwrap(), pl);
    let change = ResultChange::Request { player: remote, state: 2 }.advance(&mut other).unwrap();
    let pl = other.player_by_handle_mut(remote).unwrap();
    assert_eq!(pl.saved.game_result, 0, "chat precedes the saved result");
    pl.names.name.assign_str("new name");
    assert_eq!(
        other.take_outputs().unwrap(),
        [crate::world::outputs::Output::ResultAnnouncement { won: false, name: b"Ann".to_vec() }]
    );
    assert!(world.take_outputs().is_none());
    assert!(ResultChange::Announced(change).advance(&mut other).is_none());
    assert_eq!(other.player_by_handle(remote).unwrap().saved.game_result, 2);
    assert!(GameResult::prepare(&mut other, remote, 2).is_none());
    assert!(GameResult::prepare(&mut other, remote, 0).is_none());
    assert_eq!(other.player_by_handle(remote).unwrap().saved.game_result, 0);
    assert_eq!(world.player_by_handle(player).unwrap().saved.game_result, 1);
}

#[test]
fn a_dead_unit_counts_by_its_class() {
    assert_eq!(
        dead_unit_statistic(EEUnitCategory::kUnitCategoryResource, FamilyId::new(0), ClassId::new(5), 1.0),
        None,
        "a resource"
    );
    assert_eq!(
        dead_unit_statistic(EEUnitCategory::kUnitCategoryLandCitizen, FamilyId::new(0x11), ClassId::new(5), 1.0),
        None,
        "an animal first"
    );
    assert_eq!(
        dead_unit_statistic(EEUnitCategory::kUnitCategoryNavalCitizen, FamilyId::new(8), ClassId::new(5), 0.0),
        Some(Statistic::Citizens),
        "a citizen before a hero"
    );
    assert_eq!(
        dead_unit_statistic(EEUnitCategory::kUnitCategoryAirplane, FamilyId::new(8), ClassId::new(5), 0.0),
        Some(Statistic::Heroes)
    );
    assert_eq!(
        dead_unit_statistic(EEUnitCategory::kUnitCategoryAirplane, FamilyId::new(2), ClassId::new(5), 2.5),
        Some(Statistic::ArmySize)
    );
    assert_eq!(
        dead_unit_statistic(EEUnitCategory::kUnitCategoryAirplane, FamilyId::new(2), ClassId::new(5), 0.0),
        None,
        "a building does not move"
    );
    assert_eq!(
        dead_unit_statistic(EEUnitCategory::kUnitCategoryMissile, FamilyId::new(2), ClassId::new(5), 9.0),
        None,
        "a missile"
    );
    assert_eq!(
        dead_unit_statistic(EEUnitCategory::kUnitCategoryAirplane, FamilyId::new(2), ClassId::new(0xdf), 9.0),
        None,
        "a path point"
    );
}

#[test]
fn a_footprint_is_cleared_onto_waypoints_or_the_free_ring() {
    // the building 0x40 at (3, 4), size 2: units 0x40 (itself), 0x66 (not movable), 0x70 (a waypoint outside), 0x71
    // (no path: every free tile but x 9)
    let mut w = World {
        rect_units: [0x40, 0x66, 0x70, 0x71].map(UnitHandle::fixture).to_vec(),
        ring: vec![[9, 4], [5, 5], [5, 4]],
        waypoint_unit: Some(0x70),
        valid_mesh_x: Some(5),
        tiles_empty: true,
        ..Default::default()
    };
    // the building's tile is (3, 4) (World::tile)
    let mut scan = Clearance::begin(&mut w, UnitHandle::fixture(0x40)).unwrap();
    let mut moves = Vec::new();
    while let Some((unit, target)) = scan.next(&mut w) {
        moves.push((unit, target.point(1.0, |x, y| x + y), matches!(target, FootprintTarget::Ring { .. })));
    }
    assert_eq!(w.refs[0], ('r', 4), "the rectangle's right: 3 + 2 - 1");
    // The waypoint keeps its z. The two valid ring tiles sample the mesh at their centers.
    assert_eq!(
        moves,
        vec![
            (UnitHandle::fixture(0x70), [0.0; 3], false),
            (UnitHandle::fixture(0x71), [5.5, 4.5, 10.0], true),
            (UnitHandle::fixture(0x71), [5.5, 5.5, 11.0], true)
        ]
    );
    // the ring sorted by the distance to the building's top right (4, 4): (5, 4) before (5, 5)
    let moved: Vec<i64> = w.calls.iter().filter(|c| c.0 == MeshValid).map(|c| c.3).collect();
    assert_eq!(moved, vec![4, 5]);
}

#[test]
fn clearance_rechecks_occupancy_after_each_move_without_restarting_the_ring() {
    let mut w = World {
        rect_units: vec![UnitHandle::fixture(0x71)],
        ring: vec![[5, 5], [5, 4]],
        tiles_empty: true,
        ..Default::default()
    };
    let mut scan = Clearance::begin(&mut w, UnitHandle::fixture(0x40)).unwrap();
    let (unit, target) = scan.next(&mut w).unwrap();
    assert_eq!(unit.raw(), 0x71);
    assert_eq!(target.point(8.0, |_, _| panic!("invalid mesh")), [5.5, 4.5, 8.0]);
    w.tiles_empty = false;
    assert!(scan.next(&mut w).is_none());
    assert_eq!(w.refs, vec![('r', 4), ('b', 0)]);
    let checked: Vec<_> = w.calls.iter().filter(|c| c.0 == TileEmpty).map(|c| c.3).collect();
    assert_eq!(checked, vec![4, 5]);
}

#[test]
fn the_tech_tree_reloads_through_a_memory_file() {
    let sim_world = &mut crate::World::new();
    use crate::world::game_hooks::{GameWorld, TestOwner};
    for status in [0, 5] {
        let mut world = crate::World::new();
        let store = world.tech_mut();
        let tree = store.new_tree();
        let replacement = store.new_tree();
        store.tree_fields_mut(tree).start_epoch = 2;
        store.tree_fields_mut(tree).end_epoch = 9;
        for (key, class) in [(0, 31), (1, 32)] {
            let epoch = store.prepare_epoch(tree, key);
            let destination = store.prepare_epoch(replacement, key);
            for slot in [epoch, destination] {
                store.node_data_mut(slot).unwrap().fields.id = TechnologyId::new(key as i32);
            }
            store.fields_mut(epoch).current_sol = 10 + key as i32;
            let node = store.prepare_node(epoch);
            let data = &mut store.node_data_mut(node).unwrap().fields;
            data.unit_class = Some(crate::ids::ClassId::new(class));
            data.id = TechnologyId::new(1000 + key as i32);
            store.index_database_node(epoch, key as i32, node);
        }
        let class = crate::ids::ClassId::new(1);
        let mut base = crate::world::UnitClass::new();
        base.fields.hit_points = 73;
        world.unit_classes_mut().insert(class, base);
        let upgrade = crate::units::uc_rest::create_upgrade(&mut world, class);
        world.upgrade_mut(upgrade).unwrap().fields.max_hit_points = 42;
        let mut pl = Box::new(crate::world::Player::new());
        pl.objects.upgrades = vec![None, upgrade];
        pl.objects.technologies = Some(tree);
        pl.fields.population_limit_bonus = 7;
        let player = world.name_player(&mut pl);
        world.set_player(crate::ids::PlayerId::new(1).unwrap(), pl);
        let session = TestOwner(std::sync::Mutex::new(world));
        let owner: &dyn GameWorld = &session;
        let mut host = World::default();
        let before = owner.inspect(|w| w.tech().tree_fields(replacement).end_epoch);
        let mut reload = TechTreeReload::new(player, false);
        let mut refreshed = false;
        loop {
            let work = owner.update(|world| reload.advance(world));
            match reload.apply_with(&mut host, work, sim_world) {
                ReloadProgress::Continue => {}
                ReloadProgress::Finished => break,
                ReloadProgress::RefreshPurchased => {
                    assert!(!refreshed);
                    refreshed = true;
                    assert!(reload.file.state().position() >= 32);
                    if status != 0 {
                        // Replace the stream with an empty file to force a real short read.
                        reload.file = MemoryFile::new(ee_base::fs::MemoryBuffer::new(1000, true, 1));
                    }
                    owner.update(|w| {
                        assert_eq!(w.tech().tree_fields(tree).player, Some(player));
                        assert_eq!(w.upgrade(upgrade).unwrap().fields.max_hit_points, 73);
                        let p = w.player_by_handle_mut(player).unwrap();
                        assert_eq!(p.fields.population_limit_bonus, 0);
                        p.objects.technologies = Some(replacement);
                    });
                }
            }
        }
        assert!(refreshed);
        assert_eq!(host.copied_tree, Some(tree));
        assert_eq!(host.refs, [('t', 0)]);
        assert_eq!(host.calls.contains(&(TechApplySaved, 0, 1, 0)), status == 0);
        owner.inspect(|w| {
            let fields = w.tech().tree_fields(replacement);
            if status == 0 {
                assert_eq!((fields.current_epoch, fields.start_epoch, fields.end_epoch), (2, 2, 9));
                assert_eq!(
                    fields.saved.as_deref().unwrap().sols,
                    [(TechnologyId::new(0), 10), (TechnologyId::new(1), 11)]
                );
            } else {
                assert_eq!(fields.end_epoch, before);
            }
        });
    }
}

/// Parts 1 -> 2 -> 3 with their flags.
struct Chain {
    flags: Vec<[bool; 2]>,
    writes: Vec<(u64, u32, bool)>,
}

impl CloakHost for Chain {
    fn change_cloakable(&mut self, u: UnitHandle, value: bool) -> bool {
        if self.flags[u.fixture_tag() - 1][0] == value {
            return false;
        }
        self.writes.push((u.raw_u64(), 0, value));
        self.flags[u.fixture_tag() - 1][0] = value;
        true
    }
    fn change_cloaked(&mut self, u: UnitHandle, value: bool) -> bool {
        if self.flags[u.fixture_tag() - 1][1] == value {
            return false;
        }
        self.writes.push((u.raw_u64(), 1, value));
        self.flags[u.fixture_tag() - 1][1] = value;
        true
    }
    fn next_part(&mut self, u: UnitHandle) -> Option<UnitHandle> {
        (u.raw() < 3).then(|| UnitHandle::fixture(u.fixture_tag() + 1))
    }
}

#[test]
fn the_cloak_chains_walk_the_parts_until_one_is_so() {
    let mut c = Chain { flags: vec![[true, true], [true, true], [false, false]], writes: Vec::new() };
    set_cloakable_chain(&mut c, UnitHandle::fixture(1), false);
    // cloakable off down the chain (part 3 already off stops it), then each part uncloaked from its own call up
    assert_eq!(c.writes, vec![(1, 0, false), (2, 0, false), (2, 1, false), (1, 1, false)]);
    let mut c = Chain { flags: vec![[false, false], [false, true], [false, false]], writes: Vec::new() };
    set_cloaked_chain(&mut c, UnitHandle::fixture(1), true);
    assert_eq!(c.writes, vec![(1, 1, true)], "part 2 already cloaked stops the walk");
    set_cloakable_chain(&mut c, UnitHandle::fixture(2), true);
    assert_eq!(c.writes[1..], [(2, 0, true), (3, 0, true)]);
}

#[test]
fn a_herd_dies_from_its_last_unit() {
    let sim_world = &mut crate::World::new();
    let mut w = World::default();
    kill_herd_units(&mut w, &[0x41, 0x42].map(UnitHandle::fixture), false, sim_world);
    let kills: Vec<u64> = w.calls.iter().filter(|c| c.0 == KillKilled).map(|c| c.1).collect();
    assert_eq!(kills, vec![0x42, 0x41]);
}

#[test]
fn a_leak_report_walks_only_pooled_units_the_last_first() {
    use crate::world::{Unit, UnitClass};
    let mut world = crate::World::new();
    let class = crate::ids::ClassId::new(7);
    let mut knight = UnitClass::new();
    knight.set_name_bytes(b"Knight");
    world.unit_classes_mut().insert(class, knight);
    for id in 1..=3 {
        let mut unit = Box::new(Unit::new(true));
        unit.unit.unit_class = Some(class);
        unit.rts.unit_id = id;
        world.units_mut().insert(unit, id != 2);
    }
    let leaks = leaked_units(&world);
    assert_eq!(leaks.iter().map(|leak| leak.id).collect::<Vec<_>>(), [3, 1]);
    assert_eq!(leaks[0].class_name, "Knight");
}

#[test]
fn repatrol_follows_the_current_owner_and_retains_only_new_entries() {
    let mut world = crate::World::new();
    let [first, second] = [1, 2].map(|n| {
        let slot = crate::ids::PlayerId::new(n).unwrap();
        let mut pl = Box::new(crate::world::Player::new());
        pl.lists = Some(Box::default());
        let handle = world.register_unplaced_player(pl);
        world.stage_player(slot, handle);
        slot
    });
    let (id, unit) = world.units_mut().insert(Box::new(crate::world::Unit::new(true)), false);
    for slot in [first, first, second] {
        world.units_mut().get_mut(id).unwrap().rts.player = Some(slot);
        add_to_repatrol(&mut world, unit);
    }
    for slot in [first, second] {
        let pl = world.player_by_handle(world.player_key(slot)).unwrap();
        assert_eq!(pl.lists.as_ref().unwrap().repatrol, [unit]);
    }
    assert_eq!(world.units().holders(id), Some(3));
}

#[test]
fn editor_restores_epochs_only_for_an_installed_tree() {
    let mut world = crate::World::new();
    let mut pl = Box::new(crate::world::Player::new());
    let tree = world.tech_mut().new_tree();
    pl.objects.technologies = Some(tree);
    let player = world.register_unplaced_player(pl);
    world.tech_mut().tree_fields_mut(tree).player = Some(player);
    assert!(restore_epochs(&mut world, player, (2, 9)).is_none());
    world.install_player_from_handle(crate::ids::PlayerId::new(2).unwrap(), player);
    let (_, owner) = restore_epochs(&mut world, player, (2, 9)).unwrap();
    let fields = world.tech().tree_fields(tree);
    assert_eq!(owner, Some(player));
    assert_eq!((fields.current_epoch, fields.start_epoch, fields.end_epoch), (2, 2, 9));
}

#[test]
fn a_color_and_its_shade() {
    let (mut color, mut shade) = (ee_base::math::types::GeColor::default(), ee_base::math::types::GeColor::default());
    set_player_color(&mut color, &mut shade, [1.0, 0.5, 0.25]);
    assert_eq!([color.red, color.green, color.blue], [1.0, 0.5, 0.25]);
    assert_eq!([shade.red, shade.green, shade.blue], [1.0f32 * 0.6, 0.5 * 0.6, 0.25 * 0.6]);
}

#[test]
fn a_computer_players_result_names_its_civilization() {
    let mut world = crate::World::new();
    let mut pl = Box::new(crate::world::Player::new_computer());
    pl.names.name = crate::wide_text::WideText::from_bytes(b"Ann");
    pl.civilization.name = crate::wide_text::WideText::from_bytes(b"Rome");
    pl.kind.kind = crate::units::player_kind::EeUnitsPlayerKindTag::Computer;
    pl.saved.game_result = 0;
    let player = world.name_player(&mut pl);
    world.set_player(crate::ids::PlayerId::new(1).unwrap(), pl);
    let result = GameResult::prepare(&mut world, player, 1).unwrap();
    assert_eq!(result.announcement(), (true, b"Rome - (Ann)".as_slice()));
}

#[test]
fn cloak_chain_uses_live_part_links_and_clears_both_flags() {
    use crate::world::unit::{Unit, Units};

    let mut units = Units::new();
    let (child, part) = units.insert(Box::new(Unit::new(true)), false);
    let mut first = Unit::new(true);
    first.complex.next_part = Some(child);
    let (_, root) = units.insert(Box::new(first), false);
    set_cloakable_chain(&mut units, root, true);
    set_cloaked_chain(&mut units, root, true);
    let child = &units.get_by_handle(part).unwrap().complex;
    assert!(child.is_cloakable && child.is_cloaked);
    set_cloakable_chain(&mut units, root, false);
    for h in [root, part] {
        let fields = &units.get_by_handle(h).unwrap().complex;
        assert!(!fields.is_cloakable && !fields.is_cloaked);
    }
}

#[test]
fn finish_load_rebuilds_the_foundations_of_old_saves_only() {
    let mut world = crate::World::new();
    let class_id = crate::ids::ClassId::new(3);
    let mut class = crate::world::UnitClass::new();
    class.fields.unit_type = ClassId::new(43);
    class.fields.category = EEUnitCategory::kUnitCategoryBuilding;
    world.unit_classes_mut().insert(class_id, class);
    let mut foundation = || {
        let mut unit = Box::new(crate::world::Unit::new(true));
        unit.rts.object_kind = crate::units::kinds::ObjectKind::ComplexUnit;
        unit.unit.unit_class = Some(class_id);
        unit.unit.hit_points = 1;
        unit.complex.is_built = false;
        unit.complex.is_foundation = false;
        world.units_mut().insert(unit, false)
    };
    let (key, first) = foundation();
    let (last, _) = foundation();
    let (unlisted, _) = foundation();
    world.units_mut().get_mut(key).unwrap().rts.next = Some(last);
    let mut player = Box::new(crate::world::Player::new());
    player.objects.first_unit = Some(first);
    let handle = world.register_unplaced_player(player);

    let foundations =
        |world: &crate::World| [key, last, unlisted].map(|id| world.units().get(id).unwrap().complex.is_foundation);
    finish_units(&mut world, handle, SaveVersion::minor(201));
    assert_eq!(foundations(&world), [false; 3]);
    finish_units(&mut world, handle, SaveVersion::minor(200));
    assert_eq!(foundations(&world), [true, true, false]);
}

#[test]
fn nearest_town_reads_one_players_live_slots_in_reverse() {
    use crate::units::player::PlayerQuery;
    let mut world = crate::World::new();
    let mut owner = Box::new(crate::world::Player::new());
    let mut slots = Vec::new();
    for (x, continent) in [(2, 5), (4, 7)] {
        let owner_handle = world.name_player(&mut owner);
        let town = world.towns_mut().alloc_town(owner_handle).1;
        let record = world.towns_mut().get_mut(town).unwrap();
        record.area.tiles.set.insert(ee_base::sparse::TilePoint { x, y: 1 });
        record.town.continent = continent;
        slots.push(town);
    }
    owner.lists = Some(Box::default());
    owner.lists.as_mut().unwrap().towns.extend([Some(slots[0]), None, Some(slots[1])]);
    let handle = world.register_unplaced_player(owner);
    let nearest = |continent| NearestTown { point: (3, 1), continent }.read(&world, Some(handle));
    assert_eq!(nearest(None), Some(slots[1]));
    assert_eq!(nearest(Some(5)), Some(slots[0]));
    assert_eq!(nearest(Some(8)), None);
}

#[test]
fn patrol_adoption_rechecks_the_towns_live_link() {
    let mut world = crate::World::new();
    let mut owner = Box::new(crate::world::Player::new());
    let owner_handle = world.name_player(&mut owner);
    let town = world.towns_mut().alloc_town(owner_handle).1;
    owner.lists = Some(Box::default());
    owner.lists.as_mut().unwrap().towns.extend([None, Some(town)]);
    let player = world.register_unplaced_player(owner);
    let route = world.patrol_groups_mut().alloc(Default::default());
    assert_eq!(town_needing_refresh(&mut world, player, 0, true), None);
    assert_eq!(town_needing_refresh(&mut world, player, 1, true), Some(town));
    world.towns_mut().get_mut(town).unwrap().town.patrol_group = Some(route);
    assert_eq!(town_needing_refresh(&mut world, player, 1, true), None);
}

#[test]
fn repair_refresh_rechecks_live_slots_within_the_original_length() {
    let mut world = crate::World::new();
    let mut owner = Box::new(crate::world::Player::new());
    owner.kind.kind = crate::units::player_kind::EeUnitsPlayerKindTag::Computer;
    owner.lists = Some(Box::default());
    let owner_handle = world.name_player(&mut owner);
    let towns = [(); 3].map(|_| world.towns_mut().alloc_town(owner_handle).1);
    owner.lists.as_mut().unwrap().towns.extend([Some(towns[0]), None, Some(towns[1])]);
    let player = world.register_unplaced_player(owner);
    assert_eq!(TownRefresh::Normal.next(&mut world, player, &mut None), None);
    assert_eq!(TownRefresh::Assigned.next(&mut world, player, &mut None), Some(towns[1]));
    let repair = TownRefresh::Repair { adopt: false };
    let mut remaining = None;
    assert_eq!(repair.next(&mut world, player, &mut remaining), Some(towns[1]));
    let lists = world.player_by_handle_mut(player).unwrap().lists.as_deref_mut().unwrap();
    lists.towns[0] = Some(towns[2]);
    lists.towns.push(Some(towns[0]));
    assert_eq!(repair.next(&mut world, player, &mut remaining), Some(towns[2]));
    assert_eq!(repair.next(&mut world, player, &mut remaining), None);
}

#[test]
fn death_series_reads_the_live_class_and_ignores_missing_units() {
    let mut world = crate::World::new();
    let id = crate::ids::ClassId::new(1);
    let mut class = crate::world::unit_class::UnitClass::new();
    class.fields.category = EEUnitCategory::kUnitCategoryLandCitizen;
    class.fields.family = FamilyId::new(0);
    class.fields.unit_type = ClassId::new(5);
    world.unit_classes_mut().insert(id, class);
    let mut unit = Box::new(crate::world::Unit::new(true));
    unit.rts.object_kind = crate::units::kinds::ObjectKind::ComplexUnit;
    unit.unit.unit_class = Some(id);
    let (id, unit) = world.units_mut().insert(unit, false);
    world.units_mut().get_mut(id).unwrap().unit.complex_unit = Some(id);
    assert_eq!(death_series(&world, unit), Some(Statistic::Citizens));
    world.units_mut().get_mut(id).unwrap().rts.object_kind = crate::units::kinds::ObjectKind::RtsUnit;
    assert_eq!(death_series(&world, unit), None);
    world.units_mut().get_mut(id).unwrap().rts.object_kind = crate::units::kinds::ObjectKind::Unit;
    assert_eq!(death_series(&world, unit), Some(Statistic::Citizens));
    world.units_mut().get_mut(id).unwrap().unit.unit_class = None;
    assert_eq!(death_series(&world, unit), None);
    world.units_mut().remove(id);
    assert_eq!(death_series(&world, unit), None);
}
