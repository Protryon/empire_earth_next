use super::*;
use crate::astar::continent_grid::TilePoint;
use crate::astar::kinds::MachineType;
use crate::astar::machine::test_step;

use std::sync::Mutex;

fn session() -> impl GameWorld {
    crate::world::game_hooks::TestOwner(Mutex::new(crate::World::new()))
}

#[test]
fn attackable_modifiers_hold_both_units_until_the_search_returns() {
    let owner: &dyn GameWorld = &session();
    let [(a, unit), (b, target), (c, other)] =
        owner.update(|w| std::array::from_fn(|_| w.units_mut().insert(Box::new(crate::world::Unit::new(true)), false)));
    let holders = |w: &crate::World| [a, b, c].map(|id| w.units().holders(id).unwrap());
    owner.update(|w| {
        AttackModifier::retain(w, unit, target).search(owner, w, |plan, w| {
            assert!(matches!(plan.0, Kind::Attackable { unit: walker, .. } if walker == unit));
            assert_eq!(holders(w), [2, 2, 1]);
            AttackModifier::retain(w, unit, other).search(owner, w, |_, w| assert_eq!(holders(w), [3, 2, 2]));
            assert_eq!(holders(w), [2, 2, 1]);
        })
    });
    assert_eq!(owner.inspect(holders), [1, 1, 1]);
}

#[test]
fn attackable_search_releases_both_units_on_unwind() {
    let owner: &dyn GameWorld = &session();
    let (id, unit) = owner.update(|w| w.units_mut().insert(Box::new(crate::world::Unit::new(true)), false));
    let result = owner.update(|w| {
        std::panic::catch_unwind(std::panic::AssertUnwindSafe(|| {
            AttackModifier::retain(w, unit, unit).search(owner, w, |_, _| panic!("interrupted search"))
        }))
    });
    assert!(result.is_err());
    assert_eq!(owner.inspect(|w| w.units().holders(id)), Some(1));
}

#[test]
fn machine_policies_take_walker_and_bounds_from_each_expansion() {
    assert!(new_for_machine(MachineType::LAND, false).is_none());
    let mut goal = EeAStarPathGoalRec::new();
    for (machine, bounded, kind) in [
        (MachineType::WATER, false, Kind::PlainSea),
        (MachineType::WATER, true, Kind::BoundedSea),
        (MachineType::SPACE, false, Kind::PlainSpace),
        (MachineType::SPACE, true, Kind::BoundedSpace),
    ] {
        let plan = new_for_machine(machine, bounded).unwrap();
        goal.unit = Some(UnitHandle::fixture(11));
        goal.is_bounded = bounded;
        goal.avoid_units = true;
        goal.goal_bounds.left = 5;
        let first = plan.inputs(&goal);
        goal.unit = Some(UnitHandle::fixture(12));
        goal.avoid_units = false;
        goal.goal_bounds.left = 9;
        let second = plan.inputs(&goal);
        assert_eq!(first.kind, kind);
        assert_eq!(first.is_bounded, bounded);
        assert_eq!((first.unit, first.avoid_units, first.goal_bounds.left), (Some(UnitHandle::fixture(11)), true, 5));
        assert_eq!(
            (second.unit, second.avoid_units, second.goal_bounds.left),
            (Some(UnitHandle::fixture(12)), false, 9)
        );
    }
}

#[test]
fn the_flat_costs() {
    let world = crate::World::new();
    let goal = EeAStarPathGoalRec::new();
    let query = |kind| TilePlan(kind).inputs(&goal).query(&world);
    let a = query(Kind::Attackable { unit: UnitHandle::fixture(1), range_squared: 0.0 });
    let w = query(Kind::WallsDoNotBlock);
    let p = query(Kind::WallPather);
    assert_eq!(a.cost(test_step((0, 0), (1, 1), Some((0, 0)))), 10);
    assert_eq!(w.cost(test_step((0, 0), (1, 0), Some((0, 0)))), 10);
    assert_eq!(w.cost(test_step((0, 0), (1, 1), Some((0, 0)))), 14);
    assert_eq!(p.cost(test_step((3, 3), (3, 4), Some((0, 0)))), 10);
    assert_eq!(p.cost(test_step((3, 3), (4, 4), Some((0, 0)))), 14);
    assert!(GraphPlanner::storm(true).graph_can_enter(
        &crate::World::new(),
        &crate::astar::graph_search::EeAStarGraphGoalRec::new(),
        Some(crate::ids::AreaHandle::fixture(5)),
        None
    ));
}

#[test]
fn the_attackable_modifier_moves_only_the_goal_it_borrows() {
    let mut goal = EeAStarPathGoalRec::new();
    goal.destination = TilePoint { x: 10, y: 10 };
    goal.goal = goal.destination;
    let other = goal;
    let m = TilePlan(Kind::Attackable { unit: UnitHandle::fixture(1), range_squared: 9.0 });
    assert!(m.check_node(&mut goal, None));
    assert!(!m.check_node(&mut goal, Some(TilePoint { x: 14, y: 10 })), "16 is out of range");
    assert_eq!(goal.destination, TilePoint { x: 10, y: 10 });
    assert!(m.check_node(&mut goal, Some(TilePoint { x: 13, y: 10 })), "9 is in range");
    assert_eq!(goal.destination, TilePoint { x: 13, y: 10 });
    assert_eq!(goal.goal, TilePoint { x: 13, y: 10 });
    assert_eq!(other.goal, TilePoint { x: 10, y: 10 });
    let s = TilePlan(Kind::BoundedSea);
    assert!(s.check_node(&mut goal, None));
    assert!(!s.check_node(&mut goal, Some(TilePoint { x: 1, y: 1 })));
    let storm = TilePlan(Kind::Storm(StormShaper { max_steps: 0, ..Default::default() }));
    assert!(storm.check_node(&mut goal, Some(TilePoint { x: 1, y: 1 })), "no steps left");
}

#[test]
fn the_squared_distance_is_two_float_terms() {
    assert_eq!(distance_squared_f(TilePoint::new(0, 0), TilePoint::new(3, 4)), 25.0);
    assert_eq!(distance_squared_f(TilePoint::new(-2, 5), TilePoint::new(1, 1)), 25.0);
    // large terms each rounded to a float before the sum
    assert_eq!(
        distance_squared_f(TilePoint::new(0, 0), TilePoint::new(16_777_217, 0)),
        16_777_217i64.pow(2) as i32 as f32
    );
}

#[test]
fn the_saved_route_planners_come_back() {
    let mut out = EePathSavedGraph::default();
    let mut i = Influence::new(PlayerId::new(3).unwrap(), PlayerId::new(2).unwrap());
    i.weights[4] = 1.5;
    let planner = GraphPlanner::EnemyAvoidance(i);
    assert_eq!(planner.save(&mut out), SAVED_ENEMY_AVOIDANCE);
    assert_eq!((out.modifier_player, out.modifier_enemy, out.weights[4]), (3, 2, 1.5));
    out.modifier = SAVED_ENEMY_AVOIDANCE as i32;
    assert_eq!(from_saved(&out), Some(planner));
    assert_eq!(GraphPlanner::storm(false).save(&mut out), SAVED_STORM_SNOW);
    for (kind, want) in
        [(2, Some(GraphPlanner::wall(PlayerId::GAIA, PlayerId::GAIA))), (9, Some(GraphPlanner::StormRain)), (5, None)]
    {
        let s = EePathSavedGraph { modifier: kind, ..Default::default() };
        assert_eq!(from_saved(&s), want);
    }
}

#[test]
fn invalid_planner_players_keep_both_saved_words_and_match_no_live_slot() {
    for modifier in [SAVED_ENEMY_AVOIDANCE as i32, 2] {
        let input =
            EePathSavedGraph { modifier, modifier_player: 0x8000_0001, modifier_enemy: u32::MAX, ..Default::default() };
        let planner = from_saved(&input).unwrap();
        let (GraphPlanner::EnemyAvoidance(info) | GraphPlanner::WallPlanner(info)) = planner else { panic!() };
        assert_eq!(info.player.slot(), None);
        assert_eq!(info.enemy.slot(), None);
        let mut out = EePathSavedGraph::default();
        assert_eq!(planner.save(&mut out) as i32, modifier);
        assert_eq!((out.modifier_player, out.modifier_enemy), (input.modifier_player, input.modifier_enemy));
    }
}

#[test]
fn storm_query_uses_the_search_origin_even_after_the_goal_is_reused() {
    let mut goal = EeAStarPathGoalRec::new();
    goal.start = TilePoint { x: 3, y: 5 };
    let plan = TilePlan::storm(AStarRect::default(), AStarRect::default(), 3, true, false);
    let inputs = plan.inputs(&goal);
    goal.start = TilePoint { x: 9, y: 12 };
    let Kind::Storm(policy) = inputs.kind else { unreachable!() };
    let old = storm_state(&policy, inputs.start);
    let new = storm_state(&policy, plan.inputs(&goal).start);
    assert_eq!((old.start_x, old.start_y), (3, 5));
    assert_eq!((new.start_x, new.start_y), (9, 12));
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
    let (from, to) = (Some(from), Some(to));
    areas.sub_mut(from).unwrap().rec.sector = Some(a);
    areas.sub_mut(to).unwrap().rec.sector = Some(a);
    assert_eq!(SectorStep::read(&areas, from, to).cost(), 1);
    areas.sub_mut(to).unwrap().rec.sector = Some(b);
    areas.sector_mut(b).unwrap().center.x = 3;
    assert_eq!(SectorStep::read(&areas, from, to).cost(), 10);
    areas.sector_mut(b).unwrap().center.y = 4;
    assert_eq!(SectorStep::read(&areas, from, to).cost(), 14);

    let mut flags = [false; 17];
    areas.sub_mut(from).unwrap().rec.id = 7;
    areas.sub_mut(from).unwrap().rec.kind = Some(TileKind::Cliff);
    assert!(has_passable_link(&areas, &flags, areas.sub(to).unwrap(), from));
    areas.sub_mut(to).unwrap().rec.lists.insert_link(EeAStarSubSectorLink { id: 7, first: None, second: from });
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
    player.rts.player_id = crate::ids::PlayerId::new(1).unwrap();
    player.saved.enemies[2] = 1;
    enemy.rts.player_id = crate::ids::PlayerId::new(2).unwrap();
    let mut arena = crate::World::new();
    world.rts.players[1] = Some(arena.name_player(&mut player));
    world.rts.players[2] = Some(arena.name_player(&mut enemy));
    arena.set_player(crate::ids::PlayerId::new(1).unwrap(), player);
    arena.set_player(crate::ids::PlayerId::new(2).unwrap(), enemy);
    let view = WorldView::fixture(&world).in_arena(&arena);
    let mut table = crate::cp::influence::EeCpInfluence::new(90, 9, 3);
    let step = SectorStep { location: TilePoint::new(18, 18), kind: None, straight: false, other: true };
    let cost = |table: &crate::cp::influence::EeCpInfluence, size, player| {
        step.avoidance_cost(size, |rect| {
            crate::cp::ffi::influence_enemies(table, &view, PlayerId::new(player).unwrap(), rect, true, true)
        })
    };
    table.add(PlayerId::new(1).unwrap(), 20, [19, 19]);
    table.add(PlayerId::new(2).unwrap(), 30, [36, 18]);
    assert_eq!(cost(&table, 9, 1), 14);
    table.add(PlayerId::new(2).unwrap(), 10, [9, 18]);
    table.add(PlayerId::new(2).unwrap(), 15, [27, 27]);
    assert_eq!(cost(&table, 9, 1), 364);
    assert_eq!(cost(&table, 0, 1), 14);
    assert_eq!(cost(&table, 9, 2), 14);
}

#[test]
fn storm_draws_follow_the_same_stream_as_weather_and_only_that_session() {
    let owner: &dyn GameWorld = &session();
    owner.update(|w| {
        w.restore_gameplay_seed(27);
        let mut expected = ee_base::random::LcgRandom { seed: 27, ..Default::default() };
        assert_eq!(w.draw().to_bits(), expected.generate().to_bits());
        let other = crate::World::new();
        let before = w.gameplay_seed();
        let outer = AStarRect { left: 1, top: 1, right: 4, bottom: 4 };
        let storm = modifiers::EeAStarStorm {
            inner: AStarRect { left: 0, top: 0, right: 0, bottom: 0 },
            outer,
            start_x: 0,
            start_y: 0,
            distance_squared: 0,
            snow: false,
            rain: true,
        };
        let mut view = super::super::world_view::EeAStarWorldView {
            terrain_rows: vec![vec![0; 5]; 5],
            draws: super::super::world_view::SearchDraws::of(w),
            ..Default::default()
        };
        // Every tile of the outer ring takes one draw, in order, and one inside or off the map none.
        for (x, y) in [(1, 1), (0, 0), (2, 3), (9, 9), (4, 4)] {
            let enters = modifiers::storm_can_enter(&mut view.bind(w), &storm, x, y);
            let expected = match x {
                0 => true,
                9 => false,
                _ => expected.generate() <= modifiers::STORM_OUTER_CHANCE,
            };
            assert_eq!(enters, expected, "tile {x}, {y}");
        }
        assert_eq!(w.gameplay_seed(), before, "a search only reads the World");
        view.draws.commit(w);
        assert_eq!(w.gameplay_seed(), expected.seed);
        assert_eq!(other.gameplay_seed(), 1);
    });
}

#[test]
fn attack_search_retains_the_initial_weapon_range_across_callbacks() {
    let owner: &dyn GameWorld = &session();
    let (unit, modifier) = owner.update(|w| {
        let mut stats = crate::world::UnitClassUpgrade::new(None);
        stats.fields.range = 3.;
        let mut actor = Box::new(crate::world::Unit::new(true));
        actor.unit.stats = Some(w.register_upgrade(stats));
        let (id, unit) = w.units_mut().insert(actor, false);
        let modifier = AttackModifier::retain(w, unit, unit);
        assert_eq!(w.units().holders(id), Some(3));
        w.units_mut().get_mut(id).unwrap().unit.stats = None;
        (unit, modifier)
    });
    owner.update(|w| {
        modifier.search(owner, w, |plan, _| {
            assert_eq!(plan.0, Kind::Attackable { unit, range_squared: 9. });
        })
    });
    owner.inspect(|w| assert_eq!(w.units().holders(w.units().id_of_handle(unit).unwrap()), Some(1)));
}
