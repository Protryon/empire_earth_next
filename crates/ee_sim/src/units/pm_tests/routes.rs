//! Units and fleets on a route, past one another.

use super::*;

#[test]
fn routing_land_slide_does_not_blame_a_blocker_from_the_diagonal() {
    let mut sim = crate::World::new();
    let mut w = World::new();
    w.floor_tiles(0, 6, 0, 6);
    let a = w.add(at(2.98, 2.98, 0., 0.), 0.5);
    let b = w.add(at(3.5, 3.5, 0., 0.), 0.5);
    w.tiles.get_mut(&(3, 3)).unwrap().1.push(b);
    w.blocked.push(b);
    w.tiles.get_mut(&(2, 3)).unwrap().0 = TerrainType::DEEP_WATER;
    w.u(a).waypoints.push(Ge3DPoint::new(2.5, 3.5, 0.));
    let actor = w.view_of(a);
    let mut io = Ge3DPoint::new(3.02, 3.02, 0.);
    let mv = GeVector { x: 0.04, y: 0.04, z: 0. };
    assert!(clip_step(&mut w.ctx(), Kind::Land, actor, mv, &mut io, &mut sim));
    assert_eq!(w.u(a).blocking, None);
    assert!(io.x > 3. && io.y < 3.);
}

#[test]
fn routing_land_corner_does_not_mark_a_passable_occupant_as_blocking() {
    let mut sim = crate::World::new();
    let mut w = World::new();
    w.floor_tiles(0, 6, 0, 6);
    let a = w.add(at(2.98, 2.98, 0., 0.), 0.5);
    let friend = w.add(at(3.5, 3.5, 0., 0.), 0.5);
    w.tiles.get_mut(&(3, 3)).unwrap().1.push(friend);
    for tile in [(2, 3), (3, 2)] {
        let wall = w.add(at(tile.0 as f32, tile.1 as f32, 0., 0.), 0.5);
        w.tiles.get_mut(&tile).unwrap().1.push(wall);
        w.blocked.push(wall);
    }
    w.u(a).waypoints.push(Ge3DPoint::new(3.5, 3.5, 0.));
    let actor = w.view_of(a);
    let mut io = Ge3DPoint::new(3.02, 3.02, 0.);
    assert!(!clip_step(&mut w.ctx(), Kind::Land, actor, GeVector { x: 0.04, y: 0.04, z: 0. }, &mut io, &mut sim));
    assert_eq!(w.u(a).blocking, None);
    assert!(io.x < 3. && io.y < 3.);
}

// Advance a fleet along supplied lanes. The fixture owns tile
// membership and waypoint consumption, the models handle steering and pushes.
fn fleet_tick(w: &mut World, sim: &mut crate::World, kind: Kind, ships: &[UnitHandle]) {
    w.tick.game_time += 25;
    for &id in ships {
        w.u(id).goal_kind = Some(EEUnitGoalKind::kGoalLocation);
        if kind == Kind::Spaceship {
            w.u(id).cx.current_physics_order = TurnOrder::Ahead;
        }
        let ship = w.view_of(id);
        step0(&mut w.ctx(), kind, ship, sim);
    }
    for &id in ships {
        let ship = w.view_of(id);
        let here = position(&w.u(id).location);
        let contacts = ships
            .iter()
            .copied()
            .filter(|&peer| peer != id && here.distance_to_squared(position(&w.u(peer).location)) < 4.)
            .collect();
        w.u(id).contacts = contacts;
        collide_base(&mut w.ctx(), kind, ship, sim);
    }
    for &id in ships {
        let ship = w.view_of(id);
        let tick = w.tick;
        let u = w.u(id);
        let push = crate::units::motion::push(
            u.cx.push_velocity_x,
            u.cx.push_velocity_y,
            tick.collision_period,
            u.stats.max_velocity,
            tick.tick_seconds,
            u.location.x(),
            u.location.y(),
        );
        move_unit(&mut w.ctx(), kind, ship, (Default::default(), push), sim);
        let u = w.u(id);
        u.rts.tile_xy = Some([u.location.x().floor() as _, u.location.y().floor() as _]);
        if u.cx.has_arrived && !u.waypoints.is_empty() {
            u.waypoints.remove(0);
            u.cx.has_arrived = false;
        }
    }
}

#[test]
fn routing_fleet_convoy_does_not_push_the_follower_into_the_leader() {
    for kind in [Kind::Naval, Kind::Spaceship] {
        for reverse in [false, true] {
            let mut sim = crate::World::new();
            let mut w = World::new();
            w.floor_tiles(0, 32, 0, 32);
            let rear = w.add(at(10., 5., 0., 0.), 1.);
            let front = w.add(at(10., 6.25, 0., 0.), 1.);
            let ships = if reverse { [front, rear] } else { [rear, front] };
            for id in ships {
                let u = w.u(id);
                u.cx.velocity = 2.;
                u.arrived_within = 0.25;
                u.waypoints.push(Ge3DPoint::new(10., u.location.y() + 8., 0.));
            }
            for tick in 0..320 {
                fleet_tick(&mut w, &mut sim, kind, &ships);
                let gap = w.u(front).location.y() - w.u(rear).location.y();
                assert!(gap >= 1., "tick {tick}, reversed {reverse}, gap {gap}");
            }
            assert!(ships.iter().all(|&id| w.u(id).waypoints.is_empty()));
        }
    }
}

#[test]
fn routing_fleet_turn_keeps_parallel_lanes_and_reaches_each_slot() {
    for kind in [Kind::Naval, Kind::Spaceship] {
        let mut sim = crate::World::new();
        let mut w = World::new();
        w.floor_tiles(0, 32, 0, 32);
        let mut ships = Vec::new();
        for lane in 0..3 {
            let offset = lane as f32 * 1.25;
            let id = w.add(at(6. + offset, 6. - offset, 0., 0.), 1.);
            let u = w.u(id);
            u.arrived_within = 0.4;
            u.waypoints =
                vec![Ge3DPoint::new(6. + offset, 13. - offset, 0.), Ge3DPoint::new(15. + offset, 13. - offset, 0.)];
            ships.push(id);
        }
        for tick in 0..640 {
            fleet_tick(&mut w, &mut sim, kind, &ships);
            for pair in ships.windows(2) {
                let a = position(&w.u(pair[0]).location);
                let b = position(&w.u(pair[1]).location);
                assert!(b.x > a.x && b.y < a.y && a.distance_to_squared(b) >= 1., "tick {tick}: {a:?} {b:?}");
            }
        }
        assert!(ships.iter().all(|&id| w.u(id).waypoints.is_empty()));
    }
}

#[test]
fn routing_fleet_slows_behind_a_teammate_and_resumes_when_clear() {
    for kind in [Kind::Naval, Kind::Spaceship] {
        let mut sim = crate::World::new();
        let mut w = World::new();
        w.floor_tiles(0, 32, 0, 32);
        let rear = w.add(at(10., 5., 0., 0.), 1.);
        let front = w.add(at(10., 6.5, 0., 0.), 1.);
        for id in [front, rear] {
            w.u(id).waypoints.push(Ge3DPoint::new(10., 24., 0.));
            w.u(id).cx.velocity = 2.;
        }
        w.u(front).stats.max_velocity = 1.;
        w.u(front).cx.velocity = 1.;
        for tick in 0..80 {
            fleet_tick(&mut w, &mut sim, kind, &[rear, front]);
            let gap = w.u(front).location.y() - w.u(rear).location.y();
            assert!((1. ..=1.51).contains(&gap), "tick {tick}: gap {gap}");
            assert!(w.u(rear).cx.velocity <= 1.);
        }
        w.u(front).stats.max_velocity = 2.;
        for _ in 0..60 {
            fleet_tick(&mut w, &mut sim, kind, &[rear, front]);
        }
        assert!(w.u(rear).cx.velocity > 1.9);
    }
}

#[test]
fn routing_fleet_close_turn_reaches_distinct_slots_without_swapping_sides() {
    for kind in [Kind::Naval, Kind::Spaceship] {
        let mut sim = crate::World::new();
        let mut w = World::new();
        w.floor_tiles(0, 32, 0, 32);
        let left = w.add(at(8., 5., 0., 0.), 1.);
        let right = w.add(at(9.1, 5., 0., 0.), 1.);
        for (id, x, y) in [(left, 8., 12.1), (right, 9.1, 11.)] {
            let u = w.u(id);
            u.arrived_within = 0.4;
            u.waypoints = vec![Ge3DPoint::new(x, y, 0.), Ge3DPoint::new(18., y, 0.)];
        }
        for tick in 0..640 {
            fleet_tick(&mut w, &mut sim, kind, &[left, right]);
            let a = position(&w.u(left).location);
            let b = position(&w.u(right).location);
            assert!(b.x - a.x + a.y - b.y > 0. && a.distance_to_squared(b) >= 1., "tick {tick}: {a:?} {b:?}");
        }
        for id in [left, right] {
            assert!(w.u(id).waypoints.is_empty(), "ship {id}: {:?}", position(&w.u(id).location));
        }
    }
}

#[test]
fn routing_friendly_ships_pass_head_on_without_losing_their_orders() {
    for kind in [Kind::Naval, Kind::Spaceship] {
        for reverse in [false, true] {
            let mut sim = crate::World::new();
            let mut w = World::new();
            w.floor_tiles(0, 32, 0, 32);
            let a = w.add(at(12., 8., 0., 0.), 1.);
            let b = w.add(at(12., 16., 0., PI), 1.);
            for (id, y) in [(a, 20.), (b, 4.)] {
                w.u(id).waypoints.push(Ge3DPoint::new(12., y, 0.));
                w.u(id).arrived_within = 0.35;
            }
            let order = if reverse { [a, b] } else { [b, a] };
            for tick in 0..440 {
                fleet_tick(&mut w, &mut sim, kind, &order);
                let pa = position(&w.u(a).location);
                let pb = position(&w.u(b).location);
                assert!(pa.distance_to_squared(pb) >= 1., "tick {tick} {pa:?} {pb:?}");
            }
            assert!(w.u(a).location.y() > 19.5 && w.u(b).location.y() < 4.5);
            assert!(w.u(a).waypoints.is_empty() && w.u(b).waypoints.is_empty());
        }
    }
}

#[test]
fn routing_ship_passes_a_stopped_friendly_without_pushing_it() {
    for kind in [Kind::Naval, Kind::Spaceship] {
        let mut sim = crate::World::new();
        let mut w = World::new();
        w.floor_tiles(0, 32, 0, 32);
        let a = w.add(at(10., 5., 0., 0.), 1.);
        let b = w.add(at(10., 8., 0., 0.), 1.);
        w.u(a).waypoints.push(Ge3DPoint::new(10., 13., 0.));
        w.u(a).arrived_within = 0.35;
        for tick in 0..340 {
            fleet_tick(&mut w, &mut sim, kind, &[a, b]);
            let pa = position(&w.u(a).location);
            let pb = position(&w.u(b).location);
            assert_eq!((pb.x, pb.y), (10., 8.));
            assert!(pa.distance_to_squared(pb) >= 1., "tick {tick} {pa:?} {pb:?}");
        }
        assert!(w.u(a).location.y() > 12.5 && w.u(a).waypoints.is_empty());
    }
}

#[test]
fn routing_blocked_wait_survives_rest_only_while_moving_on_a_route() {
    use crate::units::step::UnitStep;
    let mut w = crate::World::new();
    let mut unit = Box::new(crate::world::Unit::new(true));
    unit.waypoints = Some(Box::default());
    unit.waypoints.as_mut().unwrap().add([3., 4., 0.], [0.; 3]);
    unit.complex.collision_state = 1;
    unit.complex.current_physics_action = 0;
    unit.complex.collision_resolution_count = 1200.;
    unit.complex.is_collidable = 1;
    let (id, h) = w.units_mut().insert(unit, false);
    UnitStep::new(&mut w, h, false).after_motion(None);
    assert_eq!(w.units().get(id).unwrap().complex.collision_resolution_count, 1200.);
    w.units_mut().get_mut(id).unwrap().waypoints = None;
    UnitStep::new(&mut w, h, false).after_motion(None);
    assert_eq!(w.units().get(id).unwrap().complex.collision_resolution_count, 0.);
}

#[test]
fn routing_submarines_pass_on_opposite_sides_in_a_head_on_contact() {
    let mut sim = crate::World::new();
    let mut w = World::new();
    let a = w.add(at(10., 8., -1., 0.), 1.);
    let b = w.add(at(10., 9.4, -1., PI), 1.);
    for id in [a, b] {
        w.u(id).goal_kind = Some(EEUnitGoalKind::kGoalLocation);
        w.u(id).cx.velocity = 0.65;
    }
    let (first, second) = (w.view_of(a), w.view_of(b));
    assert!(!push_moving(&mut w.ctx(), Kind::SubmergedNaval, first, second, &mut sim));
    assert!(!push_moving(&mut w.ctx(), Kind::SubmergedNaval, second, first, &mut sim));
    assert!(w.u(a).cx.push_velocity_x * w.u(b).cx.push_velocity_x < 0.);
    for id in [a, b] {
        assert!(w.u(id).cx.push_velocity_y.abs() < 0.001);
        assert!(w.u(id).cx.velocity > 0.);
    }
}

#[test]
fn routing_prolonged_naval_clipping_counts_full_ticks_after_the_initial_slide() {
    for kind in [Kind::Naval, Kind::Spaceship] {
        let mut sim = crate::World::new();
        let mut w = World::new();
        w.floor_tiles(0, 5, 0, 5);
        let actor = w.add(at(1.5, 1.5, 0., 0.), 0.5);
        w.tiles.get_mut(&(2, 1)).unwrap().0 = TerrainType::DEEP_WATER;
        let view = w.view_of(actor);
        w.u(actor).cx.collision_resolution_count = 500.;
        for _ in 0..40 {
            let mut io = Ge3DPoint::new(2.5, 1.5, 0.);
            clip_step(&mut w.ctx(), kind, view, GeVector { x: 1., y: 0., z: 0. }, &mut io, &mut sim);
            assert_eq!(io.x, 1.5);
        }
        assert_eq!(w.u(actor).cx.collision_resolution_count, 1500.);
    }
}

#[test]
fn routing_friendly_ship_pass_charges_one_tick_even_when_pinned() {
    for kind in [Kind::Naval, Kind::Spaceship] {
        for pinned in [false, true] {
            let mut sim = crate::World::new();
            let mut w = World::new();
            w.floor_tiles(if pinned { 10 } else { 0 }, 20, 0, 20);
            let ship = w.add(at(10.01, 5., 0., 0.), 1.);
            let near = w.add(at(10.35, 5.8, 0., 0.), 1.);
            let far = w.add(at(10.35, 6.85, 0., 0.), 1.);
            w.u(ship).cx.velocity = 1.;
            w.u(ship).cx.collision_resolution_count = 500.;
            w.u(ship).waypoints.push(Ge3DPoint::new(10.01, 12., 0.));
            fleet_tick(&mut w, &mut sim, kind, &[ship, near, far]);
            assert_eq!(w.u(ship).location.x() < 10., !pinned);
            assert_eq!(w.u(ship).cx.collision_resolution_count, 525.);
        }
    }
}
