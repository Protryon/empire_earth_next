use super::*;
use crate::astar::continent_grid::TilePoint;

fn new(owner: &dyn GameWorld, kind: Kind) -> Modifier {
    owner.inspect(|world| register(world, kind))
}

fn session() -> impl GameWorld {
    crate::world::game_hooks::TestOwner(Mutex::new(crate::World::new()))
}

fn ptr_of(m: &Modifier) -> *const c_void {
    handle(m) as *const c_void
}

#[test]
fn a_modifier_lives_until_its_last_reference() {
    let owner: &dyn GameWorld = &session();
    let m = new(owner, Kind::WallsDoNotBlock);
    assert_eq!(Arc::strong_count(&m), 1);
    let m2 = lookup(owner, handle(&m)).unwrap();
    assert_eq!(Arc::strong_count(&m), 2);
    drop(m2);
    assert_eq!(Arc::strong_count(&m), 1);
    // null is no modifier
    assert!(lookup(owner, 0).is_none());
    assert!(TileModifier::resolve(&crate::World::new(), ptr::null()).is_none());
}

#[test]
fn attackable_modifiers_hold_both_units_until_the_search_returns() {
    let owner: &dyn GameWorld = &session();
    let [(a, unit), (b, target), (c, other)] =
        owner.update(|w| std::array::from_fn(|_| w.units_mut().insert(Box::new(crate::world::Unit::new(true)), false)));
    let holders = || owner.inspect(|w| [a, b, c].map(|id| w.units().holders(id).unwrap()));
    let key = owner.update(|w| AttackModifier::retain(w, unit, target)).search(owner, |plan| {
        assert!(owner.inspect(|world| world.path_modifiers.0.lock().unwrap().is_empty()));
        let modifier = owner.inspect(|world| plan.register(world));
        let key = handle(&modifier);
        assert!(lookup(owner, key).is_some());
        assert_eq!(holders(), [2, 2, 1]);
        owner.update(|w| AttackModifier::retain(w, unit, other)).search(owner, |_| assert_eq!(holders(), [3, 2, 2]));
        assert_eq!(holders(), [2, 2, 1]);
        key
    });
    assert!(lookup(owner, key).is_none());
    assert_eq!(holders(), [1, 1, 1]);
}

#[test]
fn attackable_search_releases_both_units_on_unwind() {
    let owner: &dyn GameWorld = &session();
    let (id, unit) = owner.update(|w| w.units_mut().insert(Box::new(crate::world::Unit::new(true)), false));
    let result = std::panic::catch_unwind(std::panic::AssertUnwindSafe(|| {
        owner.update(|w| AttackModifier::retain(w, unit, unit)).search(owner, |_| panic!("interrupted search"));
    }));
    assert!(result.is_err());
    assert_eq!(owner.inspect(|w| w.units().holders(id)), Some(1));
}

#[test]
fn the_machine_types_modifiers_and_their_goals() {
    let world = crate::World::new();
    let g = Arc::new(Mutex::new(EeAStarPathGoalRec::new()));
    assert!(new_for_machine(&world, 1, false, &g).is_none());
    let plain = new_for_machine(&world, 2, false, &g).unwrap();
    let bounded = new_for_machine(&world, 0x10, true, &g).unwrap();
    assert_eq!(plain.kind, Kind::PlainSea);
    assert!(Arc::ptr_eq(plain.goal.lock().unwrap().as_ref().unwrap(), &g));
    assert!(plain.bounded_goal.lock().unwrap().is_none());
    assert_eq!(bounded.kind, Kind::BoundedSpace);
    assert!(Arc::ptr_eq(bounded.bounded_goal.lock().unwrap().as_ref().unwrap(), &g));
    // a plain modifier is no bounded one: the bounded goal's attach gets none
    let other = Arc::new(Mutex::new(EeAStarPathGoalRec::new()));
    assert!(plain.attach(&other, false));
    assert!(Arc::ptr_eq(plain.goal.lock().unwrap().as_ref().unwrap(), &other));
    assert!(!plain.attach(&other, true));
    assert!(bounded.attach(&other, true));
    assert!(Arc::ptr_eq(bounded.goal.lock().unwrap().as_ref().unwrap(), &other));
    assert!(Arc::ptr_eq(bounded.bounded_goal.lock().unwrap().as_ref().unwrap(), &other));
}

#[test]
fn the_flat_costs() {
    let owner: &dyn GameWorld = &session();
    let world = crate::World::new();
    let query = |kind| TileModifier { world: &world, modifier: new(owner, kind), map: 0 };
    let a = query(Kind::Attackable { unit: 0, range_squared: 0.0 });
    let w = query(Kind::WallsDoNotBlock);
    let p = query(Kind::WallPather);
    assert_eq!(a.cost(0, 0, 1, 1, 0, 0), 10);
    assert_eq!(w.cost(0, 0, 1, 0, 0, 0), 10);
    assert_eq!(w.cost(0, 0, 1, 1, 0, 0), 14);
    assert_eq!(p.cost(3, 3, 3, 4, 0, 0), 10);
    assert_eq!(p.cost(3, 3, 4, 4, 0, 0), 14);
    assert!(GraphPlanner::storm(true).graph_can_enter(
        &crate::World::new(),
        &crate::astar::graph_search::EeAStarGraphGoalRec::new(),
        5,
        0
    ));
}

#[test]
fn the_attackable_modifier_moves_the_goal_onto_a_node_in_range() {
    let owner: &dyn GameWorld = &session();
    let mut goal = EeAStarPathGoalRec::new();
    goal.destination = TilePoint { x: 10, y: 10 };
    goal.goal = TilePoint { x: 10, y: 10 };
    let g = Arc::new(Mutex::new(goal));
    let m = new(owner, Kind::Attackable { unit: 0, range_squared: 9.0 });
    m.attach(&g, false);
    m.attach(&g, true);
    assert!(m.check_node(None));
    assert!(!m.check_node(Some((14, 10))), "16 is out of range");
    assert_eq!(g.lock().unwrap().destination, TilePoint { x: 10, y: 10 });
    assert!(m.check_node(Some((13, 10))), "9 is in range");
    assert_eq!(g.lock().unwrap().destination, TilePoint { x: 13, y: 10 });
    assert_eq!(g.lock().unwrap().goal, TilePoint { x: 13, y: 10 });
    // the plain bounded ones only test for the end
    let s = new(owner, Kind::BoundedSea);
    assert!(s.check_node(None));
    assert!(!s.check_node(Some((1, 1))));
    let storm = new(owner, Kind::Storm(StormShaper { max_steps: 0, ..Default::default() }));
    assert!(storm.check_node(Some((1, 1))), "no steps left");
}

#[test]
fn the_squared_distance_is_two_float_terms() {
    assert_eq!(distance_squared_f(0, 0, 3, 4), 25.0);
    assert_eq!(distance_squared_f(-2, 5, 1, 1), 25.0);
    // large terms each rounded to a float before the sum
    assert_eq!(distance_squared_f(0, 0, 16_777_217, 0), 16_777_217i64.pow(2) as i32 as f32);
}

#[test]
fn the_saved_route_planners_come_back() {
    let mut out = EePathSavedGraph::default();
    let mut i = Influence { player: 3, enemy: 2, ..Default::default() };
    i.weights[4] = 1.5;
    let planner = GraphPlanner::EnemyAvoidance(i);
    assert_eq!(planner.save(&mut out), SAVED_ENEMY_AVOIDANCE);
    assert_eq!((out.modifier_player, out.modifier_enemy, out.weights[4]), (3, 2, 1.5));
    out.modifier = SAVED_ENEMY_AVOIDANCE as i32;
    assert_eq!(from_saved(&out), Some(planner));
    assert_eq!(GraphPlanner::storm(false).save(&mut out), SAVED_STORM_SNOW);
    for (kind, want) in [(2, Some(GraphPlanner::wall(0, 0))), (9, Some(GraphPlanner::StormRain)), (5, None)] {
        let s = EePathSavedGraph { modifier: kind, ..Default::default() };
        assert_eq!(from_saved(&s), want);
    }
}

#[test]
fn a_modifier_unregisters_without_borrowing_the_world_again() {
    let owner: &dyn GameWorld = &session();
    let m = new(owner, Kind::WallsDoNotBlock);
    let key = handle(&m);
    let registry = owner.inspect(|world| world.path_modifiers.0.clone());
    assert!(registry.lock().unwrap().contains_key(&key));
    owner.update(|_| drop(m));
    assert!(!registry.lock().unwrap().contains_key(&key));
    assert!(lookup(owner, key).is_none());
}

#[test]
fn a_different_world_cannot_resolve_a_live_modifier() {
    let owner: &dyn GameWorld = &session();
    let m = new(owner, Kind::WallPather);
    let key = handle(&m);
    let other = crate::World::new();
    assert!(!other.path_modifiers.0.lock().unwrap().contains_key(&key));
    assert!(Arc::ptr_eq(&lookup(owner, key).unwrap(), &m));
}

#[test]
fn tile_query_keeps_the_modifier_alive_only_in_its_own_world() {
    let owner: &dyn GameWorld = &session();
    let m = new(owner, Kind::WallsDoNotBlock);
    let handle = ptr_of(&m);
    let other = crate::World::new();
    assert!(TileModifier::resolve(&other, handle).is_none());
    owner.inspect(|w| {
        let query = TileModifier::resolve(w, handle).unwrap();
        drop(m);
        assert_eq!(query.cost(0, 0, 1, 1, 0, 0), 14);
        assert!(lookup_in(w, handle as u64).is_some());
    });
    assert!(lookup(owner, handle as u64).is_none());
}

#[test]
fn sector_costs_and_corner_links_use_the_same_area_table() {
    use crate::astar::cm::EeAStarCmTable::{PathSectors, PathSubSectors};
    use crate::astar::objects::AreaTable;
    use crate::astar::sector_rec::EeAStarSubSectorLink;
    let mut areas = AreaTable::new();
    let (_, a) = areas.alloc(PathSectors);
    let (_, b) = areas.alloc(PathSectors);
    let (_, from) = areas.alloc(PathSubSectors);
    let (_, to) = areas.alloc(PathSubSectors);
    areas.sub_mut(from).unwrap().rec.sector = a;
    areas.sub_mut(to).unwrap().rec.sector = a;
    assert_eq!(SectorStep::read(&areas, from, to).cost(), 1);
    areas.sub_mut(to).unwrap().rec.sector = b;
    areas.sector_mut(b).unwrap().center.x = 3;
    assert_eq!(SectorStep::read(&areas, from, to).cost(), 10);
    areas.sector_mut(b).unwrap().center.y = 4;
    assert_eq!(SectorStep::read(&areas, from, to).cost(), 14);

    let mut flags = [false; 17];
    areas.sub_mut(from).unwrap().rec.id = 7;
    areas.sub_mut(from).unwrap().rec.kind = 3;
    assert!(has_passable_link(&areas, &flags, areas.sub(to).unwrap(), from));
    areas.sub_mut(to).unwrap().rec.lists.insert_link(EeAStarSubSectorLink { id: 7, first: 0, second: from });
    assert!(!has_passable_link(&areas, &flags, areas.sub(to).unwrap(), from));
    flags[3] = true;
    assert!(has_passable_link(&areas, &flags, areas.sub(to).unwrap(), from));
}

#[test]
fn avoidance_penalizes_only_hostile_neighbors_and_only_once() {
    use crate::world::{view_tests::FakeWorld, Player};
    let mut world = FakeWorld::default();
    let mut player = Box::new(Player::new());
    let mut enemy = Box::new(Player::new());
    player.rts.mPlayerID = 1;
    player.saved.mEnemies[2] = 1;
    enemy.rts.mPlayerID = 2;
    world.rts.mPlayers[1] = std::ptr::from_mut(&mut *player).cast();
    world.rts.mPlayers[2] = std::ptr::from_mut(&mut *enemy).cast();
    let view = WorldView::fixture(&world);
    let mut table = crate::cp::influence::EeCpInfluence::new(90, 9, 3);
    let step =
        SectorStep { location: crate::astar::hull::EeHullPoint::new(18, 18), kind: 0, straight: false, other: true };
    let cost = |table: &crate::cp::influence::EeCpInfluence, size, player| {
        step.avoidance_cost(size, |rect| crate::cp::ffi::influence_enemies(table, &view, player, rect, true, true))
    };
    table.add(1, 20, 19, 19);
    table.add(2, 30, 36, 18);
    assert_eq!(cost(&table, 9, 1), 14);
    table.add(2, 10, 9, 18);
    table.add(2, 15, 27, 27);
    assert_eq!(cost(&table, 9, 1), 364);
    assert_eq!(cost(&table, 0, 1), 14);
    assert_eq!(cost(&table, 9, 2), 14);
}

#[test]
fn storm_draws_follow_the_same_stream_as_weather_and_only_that_session() {
    let owner: &dyn GameWorld = &session();
    let shaper =
        owner.inspect(|w| TilePlan::storm(AStarRect::default(), AStarRect::default(), 3, true, false).register(w));
    owner.inspect(|w| {
        let random = &w.shared.random;
        let query = TileModifier::resolve(w, ptr_of(&shaper)).unwrap();
        let mut expected = ee_base::random::LcgRandom { seed: random.seed(), ..Default::default() };
        assert_eq!(random.generate().to_bits(), expected.generate().to_bits());
        let other = crate::World::new();
        let accepted = query.with_view(|view| modifiers::ModView::random_at_most(view, 0.5));
        assert_eq!(accepted, expected.generate() <= 0.5);
        assert_eq!(random.seed(), expected.seed);
        assert_eq!(other.shared.random.seed(), 1);
    });
}

#[test]
fn attack_search_retains_the_initial_weapon_range_across_callbacks() {
    let owner: &dyn GameWorld = &session();
    let (unit, modifier) = owner.update(|w| {
        let mut stats = crate::world::UnitClassUpgrade::new(None);
        stats.fields.mRange = 3.;
        let mut actor = Box::new(crate::world::Unit::new(true));
        actor.unit.mStats = crate::ids::StatsHandle::from_u64(w.register_upgrade(stats));
        let (id, unit) = w.units_mut().insert(actor, false);
        let modifier = AttackModifier::retain(w, unit, unit);
        assert_eq!(w.units().holders(id), Some(3));
        w.units_mut().get_mut(id).unwrap().unit.mStats = None;
        (unit, modifier)
    });
    modifier.search(owner, |plan| {
        assert_eq!(plan.0, Kind::Attackable { unit, range_squared: 9. });
    });
    owner.inspect(|w| assert_eq!(w.units().holders(w.units().id_of_handle(unit).unwrap()), Some(1)));
}
