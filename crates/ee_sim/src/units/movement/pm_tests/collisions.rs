//! Units that touch, and what a callback may change meanwhile.

use super::*;

#[test]
fn collision_walk_keeps_its_snapshot_when_a_gate_clears_the_list() {
    let sim_world = &mut crate::World::new();
    let mut w = World::new();
    let source = w.add(ident(), 1.0);
    let a = w.add(ident(), 1.0);
    let b = w.add(ident(), 1.0);
    w.u(source).contacts = vec![b, a, b];
    w.gate_walk = Some((source, Vec::new()));
    let view = w.view_of(source);
    collide_base(&mut w.ctx(), Kind::Land, view, sim_world);
    assert!(w.u(source).contacts.is_empty());
    assert_eq!(w.gate_walk.unwrap().1, [b, a, b]);
}

#[test]
fn collision_motion_samples_live_fields_and_does_not_cache_contacts() {
    let mut world = crate::World::new();
    let mut unit = crate::world::Unit::new(true);
    let mut class = crate::world::UnitClass::new();
    class.fields.is_melee = true;
    let mut stats = crate::world::UnitClassUpgrade::new(None);
    stats.fields.max_velocity = 3.;
    unit.unit.stats = Some(world.register_upgrade(stats));
    unit.complex.collision_radius = 0.75;
    unit.complex.velocity = 1.5;
    unit.physical_model.location.m[0][3] = 5.;
    let a = CollisionMotion::from_unit(&world, &unit, Some(&class));
    unit.complex.velocity = 0.;
    unit.complex.collision_state = 2;
    let b = CollisionMotion::from_unit(&world, &unit, None);
    assert_eq!((a.location.x(), a.radius, a.velocity, a.max_velocity), (5., 0.75, 1.5, 3.));
    assert!(a.melee && !b.melee);
    assert_eq!((b.velocity, b.state), (0., 2));
}

#[test]
fn final_line_crossings_only_protect_disjoint_slots_for_one_human_order() {
    use crate::{
        formations::{units::formation_new_in, FormationKind},
        ids::{ClassId, PlayerId},
        units::{location::EeUnitsLocationGoal, player_kind::EeUnitsPlayerKindTag, unit_queries::UnitQueries},
        world::{GoalKind, Group, Player, Unit, UnitClass},
    };
    let mut world = crate::World::new();
    let me = PlayerId::new(1).unwrap();
    let mut owner = Box::new(Player::new());
    owner.kind.kind = EeUnitsPlayerKindTag::Human;
    owner.saved.enemies[2] = 1;
    world.set_player(me, owner);
    let class_id = ClassId::new(25);
    let mut class = UnitClass::new();
    class.fields.category = EEUnitCategory::kUnitCategoryLand;
    class.fields.outer_collision_sphere = 0.625;
    world.unit_classes_mut().insert(class_id, class);
    let formation = formation_new_in(&mut world, FormationKind::ShortLine);
    let center = world.goals_mut().alloc(EEUnitGoalKind::kGoalLocation, false, 0);
    world.goals_mut().set_kind_state(center, GoalKind::Location(Default::default()));
    let group =
        world.groups_mut().alloc(Group { formation: Some(formation), goal: Some(center), ..Default::default() });
    let mut add = |x: f32, slot: u32| {
        let goal = world.goals_mut().alloc(EEUnitGoalKind::kGoalLocation, false, 0);
        world.goals_mut().set_kind_state(
            goal,
            GoalKind::Location(EeUnitsLocationGoal {
                location: [x, 0., 0.],
                group_path_state: 3,
                ..Default::default()
            }),
        );
        let mut unit = Box::new(Unit::new(true));
        unit.rts.player = Some(me);
        unit.unit.unit_class = Some(class_id);
        unit.complex.active_group = Some(group);
        unit.complex.formation_slot = slot;
        unit.complex.collision_radius = 0.5;
        unit.complex.goal_state = Some(goal);
        world.units_mut().insert(unit, false)
    };
    let (moving, unit) = add(0.625, 2);
    let (arrived, peer) = add(0., 0);
    let mover = UnitQueries { unit, class: None };
    let allowed = |w: &crate::World, source| PushInputs::read(mover.resolve(w), peer, source).is_some();
    assert!(!allowed(&world, PushSource::Contact));
    assert!(allowed(&world, PushSource::Direct));

    // Separate right clicks can share a formation preset and a destination.
    // Their movers still collide, as do two members far from their slots.
    let another =
        world.groups_mut().alloc(Group { formation: Some(formation), goal: Some(center), ..Default::default() });
    world.units_mut().get_mut(arrived).unwrap().complex.active_group = Some(another);
    assert!(allowed(&world, PushSource::Contact));
    world.units_mut().get_mut(arrived).unwrap().complex.active_group = Some(group);
    for id in [moving, arrived] {
        world.units_mut().get_mut(id).unwrap().physical_model.location.m[0][3] = 8.;
    }
    assert!(allowed(&world, PushSource::Contact));
    for id in [moving, arrived] {
        world.units_mut().get_mut(id).unwrap().physical_model.location.m[0][3] = 0.;
    }

    // A finished move drops its active group and goal but retains the slot.
    let unit = world.units_mut().get_mut(arrived).unwrap();
    let center_slot = unit.complex.goal_state.take();
    unit.complex.active_group = None;
    assert!(!allowed(&world, PushSource::Contact));
    world.units_mut().get_mut(arrived).unwrap().complex.formation_slot = 1;
    assert!(allowed(&world, PushSource::Contact));
    world.units_mut().get_mut(arrived).unwrap().complex.formation_slot = 0;
    world.units_mut().get_mut(arrived).unwrap().physical_model.location.m[0][3] = 0.375;
    assert!(allowed(&world, PushSource::Contact));
    world.units_mut().get_mut(arrived).unwrap().physical_model.location.m[0][3] = 0.;
    world.units_mut().get_mut(arrived).unwrap().rts.player = PlayerId::new(2);
    assert!(allowed(&world, PushSource::Contact));
    world.units_mut().get_mut(arrived).unwrap().rts.player = Some(me);
    world.player_mut(me).unwrap().kind.kind = EeUnitsPlayerKindTag::Computer;
    assert!(allowed(&world, PushSource::Contact));
    world.player_mut(me).unwrap().kind.kind = EeUnitsPlayerKindTag::Human;
    // Both units now want the same slot. This order still has to resolve contact.
    world.units_mut().get_mut(moving).unwrap().complex.goal_state = center_slot;
    assert!(allowed(&world, PushSource::Contact));
}

#[test]
fn contact_push_filters_workers_and_gates_but_direct_pushes_keep_the_selected_pair() {
    let mut world = crate::World::new();
    let goal = world.goals_mut().alloc(EEUnitGoalKind::kGoalGather, false, 0);
    let mut peer = Box::new(crate::world::Unit::new(true));
    peer.rts.object_kind = crate::units::kinds::ObjectKind::ComplexUnit;
    peer.complex.is_citizen = true;
    peer.complex.goal_state = Some(goal);
    let (peer_key, other) = world.units_mut().insert(peer, false);
    let (key, unit) = world.units_mut().insert(Box::new(crate::world::Unit::new(true)), false);
    let mover = crate::units::unit_queries::UnitQueries { unit, class: None };
    let allowed = |world: &crate::World, source| PushInputs::read(mover.resolve(world), other, source).is_some();
    assert!(!allowed(&world, PushSource::Contact));
    assert!(allowed(&world, PushSource::Direct));
    let worker = &mut world.units_mut().get_mut(key).unwrap().complex;
    worker.is_citizen = true;
    worker.goal_state = Some(goal);
    assert!(allowed(&world, PushSource::Contact));

    let mut gate = crate::world::UnitClass::new();
    gate.fields.category = EEUnitCategory::kUnitCategoryGate;
    let gate_id = crate::ids::ClassId::new(1);
    world.unit_classes_mut().insert(gate_id, gate);
    world.units_mut().get_mut(peer_key).unwrap().unit.unit_class = Some(gate_id);
    assert!(!allowed(&world, PushSource::Contact));
    assert!(allowed(&world, PushSource::Direct));
}

#[test]
fn a_contact_list_holds_any_number_of_contacts() {
    for count in [0, 1, 8, 9, 40] {
        let contacts: Vec<_> = (1..=count).map(UnitHandle::fixture).collect();
        assert_eq!(ContactList::from(&contacts[..])[..], contacts[..]);
    }
}

#[test]
fn a_walk_skips_small_units_out_of_reach_until_the_next_contact() {
    let mut world = crate::World::new();
    let mut add = |x: f32, radius: f32| {
        let mut unit = Box::new(crate::world::Unit::new(true));
        unit.complex.collision_radius = radius;
        unit.physical_model.location.m[0][3] = x;
        world.units_mut().insert(unit, true)
    };
    let (own, _) = add(5., 0.5);
    let [(_, small), (moved, far), (gone, removed), (_, large)] =
        [add(5.4, 0.5), add(6., 0.5), add(9., 0.5), add(9., 1.)];
    let after = |world: &crate::World, contacts: &[UnitHandle]| {
        PushInputs::after_near_misses(world, world.units().get(own).unwrap(), contacts).to_vec()
    };
    assert_eq!(after(&world, &[far, removed, small, far]), [small, far]);
    assert_eq!(after(&world, &[far, large]), [large]);
    assert!(after(&world, &[far, far]).is_empty());
    // A pair that is gone, or that has come closer, is a contact again.
    world.units_mut().remove(gone);
    assert_eq!(after(&world, &[far, removed]), [removed]);
    world.units_mut().get_mut(moved).unwrap().physical_model.location.m[0][3] = 5.5;
    assert_eq!(after(&world, &[far]), [far]);
}

#[test]
fn push_inputs_track_the_last_waypoint_and_directional_relations() {
    let mut world = crate::World::new();
    let mine = crate::ids::PlayerId::new(1).unwrap();
    let theirs = crate::ids::PlayerId::new(2).unwrap();
    let mut player = Box::new(crate::world::Player::new());
    player.rts.player_id = crate::ids::PlayerId::new(1).unwrap();
    player.saved.enemies[2] = 1;
    world.set_player(mine, player);
    let mut other = Box::new(crate::world::Player::new());
    other.rts.player_id = crate::ids::PlayerId::new(2).unwrap();
    world.set_player(theirs, other);
    let mut unit = crate::world::Unit::new(true);
    unit.rts.player = Some(mine);
    unit.waypoints = Some(Box::default());
    unit.waypoints.as_mut().unwrap().add([3., 4., 0.], [0.; 3]);
    let mut other = Box::new(crate::world::Unit::new(true));
    other.rts.player = Some(theirs);
    other.complex.velocity = 2.;
    let (key, peer) = world.units_mut().insert(other, true);
    let (actor, handle) = world.units_mut().insert(Box::new(unit), true);
    let mover = crate::units::unit_queries::UnitQueries { unit: handle, class: None };
    let a = PushInputs::read(mover.resolve(&world), peer, PushSource::Contact).unwrap();
    assert!(!a.friendly);
    assert_eq!(a.final_waypoint.unwrap().x, 3.);
    world.player_mut(mine).unwrap().saved.enemies[2] = 0;
    world.units_mut().get_mut(key).unwrap().complex.velocity = 4.;
    world.units_mut().get_mut(actor).unwrap().waypoints.as_mut().unwrap().add([8., 5., 0.], [0.; 3]);
    let b = PushInputs::read(mover.resolve(&world), peer, PushSource::Contact).unwrap();
    assert_eq!((a.other.velocity, b.other.velocity), (2., 4.));
    assert!(b.friendly && b.final_waypoint.is_none());
}

#[test]
fn push_axes_are_mutated_together_and_unchanged_zero_keeps_its_sign() {
    let mut w = World::new();
    let obj = w.add(ident(), 0.5);
    let u = w.view_of(obj);
    w.u(obj).cx.push_velocity_x = 3.;
    w.u(obj).cx.push_velocity_y = -4.;
    add_push(&mut w.u(obj).cx, -2., 1.);
    assert_eq!((w.u(obj).cx.push_velocity_x, w.u(obj).cx.push_velocity_y), (1., -3.));
    w.u(obj).cx.push_velocity_x = -0.;
    clear_push(&mut w.u(u.obj).cx);
    assert_eq!(w.u(obj).cx.push_velocity_x.to_bits(), (-0.0f32).to_bits());
    assert_eq!(w.u(obj).cx.push_velocity_y, 0.);
}

#[test]
fn collision_rest_threshold_is_strict_for_mobile_units() {
    let mut cx = EeUnitsComplexUnitFields { push_velocity_x: -TURN_EPSILON, ..Default::default() };
    assert!(!linear_rest(&cx, 1.));
    assert!(linear_rest(&cx, 0.));
    cx.push_velocity_x *= 0.5;
    assert!(linear_rest(&cx, 1.));
    cx.velocity = 0.5;
    assert!(!linear_rest(&cx, 0.));
}

#[test]
fn step_snapshot_uses_the_selected_model_and_the_live_units_action() {
    let mut world = crate::World::new();
    let mut class = crate::world::UnitClass::new();
    class.links.physics_model = Some(Kind::Naval);
    let selected = world.unit_classes_mut().insert(crate::ids::ClassId::new(5), class);
    let mut unit = Box::new(crate::world::Unit::new(true));
    unit.complex.current_physics_action = 3;
    let (id, handle) = world.units_mut().insert(unit, false);
    let (kind, input) = StepInputs::for_class(&world, Some(selected), handle).unwrap();
    assert_eq!(kind, Kind::Naval);
    assert_eq!(input.action, 3);
    assert!(input.stationary);
    assert!(StepInputs::for_class(&world, None, handle).is_none());
    world.units_mut().remove(id);
    assert_eq!(StepInputs::for_class(&world, Some(selected), handle).unwrap().1.action, 0);
}

#[test]
fn collapse_publishes_each_transform_but_only_the_head_schedules_the_gate_parts() {
    use crate::units::step::UnitStep;
    let mut world = crate::World::new();
    let mut insert = || world.units_mut().insert(Box::new(crate::world::Unit::new(true)), true);
    let (head, gate) = insert();
    let (middle, carrier) = insert();
    let (end, tail) = insert();
    world.units_mut().get_mut(head).unwrap().complex.next_part = Some(middle);
    world.units_mut().get_mut(middle).unwrap().complex.previous_part = Some(head);
    world.units_mut().get_mut(middle).unwrap().complex.next_part = Some(end);
    world.units_mut().get_mut(end).unwrap().complex.previous_part = Some(middle);
    let mut transform = GeTransformation::default();
    transform.m[2][3] = -0.25;
    assert_eq!(UnitStep::new(&mut world, gate, false).collapse(&transform, true), Some([Some(carrier), Some(tail)]));
    assert_eq!(UnitStep::new(&mut world, carrier, false).collapse(&transform, true), None);
    for id in [head, middle] {
        assert_eq!(world.units().get(id).unwrap().physical_model.location.m[2][3], -0.25);
    }
    world.units_mut().remove(middle);
    assert_eq!(UnitStep::new(&mut world, gate, false).collapse(&transform, true), None);
}

#[test]
fn boarding_reads_live_carrier_motion_and_applies_the_orientation_to_the_plane() {
    use crate::units::step::UnitStep;
    let mut world = crate::World::new();
    let mut carrier = Box::new(crate::world::Unit::new(true));
    carrier.rts.object_kind = crate::units::kinds::ObjectKind::ComplexUnit;
    carrier.complex.velocity = 2.125;
    carrier.physical_model.location.m[0][3] = 5.;
    let (id, handle) = world.units_mut().insert(carrier, true);
    let mut plane = Box::new(crate::world::Unit::new(true));
    plane.rts.object_kind = crate::units::kinds::ObjectKind::ComplexUnit;
    plane.complex.home_base = Some(id);
    plane.waypoints = Some(Box::default());
    plane.complex.is_clearance_granted = true;
    plane.physical_model.location.m[1][3] = 17.;
    let class = crate::ids::ClassId::new(4);
    plane.unit.unit_class = Some(class);
    let receiver = world.unit_classes_mut().insert(class, crate::world::UnitClass::new());
    let (pid, object) = world.units_mut().insert(plane, true);
    let base = AirRoute::read(crate::units::unit_queries::UnitQueries { unit: object, class: None }.resolve(&world));
    assert!(base.clearance);
    assert_eq!(base.location.y(), 17.);
    assert_eq!((base.carrier, base.carrier_pose.x(), base.carrier_speed), (Some(handle), 5., 2.125));
    world.units_mut().remove(id);
    assert_eq!(
        AirRoute::read(crate::units::unit_queries::UnitQueries { unit: object, class: None }.resolve(&world)).carrier,
        None
    );
    let orientation = GeOrientation { yaw: 0.5, pitch: 0., roll: 0. };
    let mut map = Box::new(crate::world::Map::new(1.));
    map.rts.size = 8;
    map.reserve_tiles(1);
    map.reset_grid(64);
    let (tile, _) = map.take_next_tile(0.).unwrap();
    map.set_grid_slot(5, 0, Some(tile));
    world.install_map(map);
    let seed = world.gameplay_seed();
    let mut step = UnitStep::new(&mut world, object, false);
    assert_eq!(step.orient_on_deck(orientation), Some(receiver));
    step.drop_path();
    let to = crate::units::cls_carrier::dock_point(&base.carrier_pose, None);
    crate::units::cls_move::RouteEdit::Flight { from: None, to, snap: true }.install(&mut step);
    let plane = world.units().get(pid).unwrap();
    assert_eq!(plane.waypoints.as_deref().unwrap().locations()[0][0], 5.);
    assert_eq!(world.gameplay_seed(), seed);
    assert_eq!(world.units().get(pid).unwrap().complex.orientation.yaw, 0.5);
}

#[test]
fn docking_keeps_the_original_yaw_rate_but_reads_the_new_pose() {
    use crate::units::{step::UnitStep, unit_queries::UnitQueries};
    let mut world = crate::World::new();
    let mut plane = Box::new(crate::world::Unit::new(true));
    plane.rts.object_kind = crate::units::kinds::ObjectKind::ComplexUnit;
    plane.complex.angular_velocity = GeOrientation { yaw: 1., pitch: 2., roll: 3. };
    plane.physical_model.location.m[2][3] = 6.;
    let (key, unit) = world.units_mut().insert(plane, false);
    let route = AirRoute::read(UnitQueries { unit, class: None }.resolve(&world));
    let plane = world.units_mut().get_mut(key).unwrap();
    plane.complex.angular_velocity.yaw = 4.;
    plane.physical_model.location.m[2][3] = 1.;
    let pose = UnitStep::for_tick(&mut world, unit).carrier_pose(false);
    let motion = MotionSample::read(&world, world.units().get(key).unwrap(), None);
    assert_eq!((route.yaw_rate, route.location.z()), (1., 6.));
    assert_eq!((motion.angular_velocity.yaw, motion.angular_velocity.pitch, pose.z()), (4., 2., 1.));
}

#[test]
fn carrier_scaling_keeps_animal_and_plane_altitude_rules_and_stopping_preserves_bank() {
    use crate::units::step::UnitStep;
    let mut w = crate::World::new();
    let class = crate::ids::ClassId::new(3);
    let mut c = crate::world::UnitClass::new();
    c.fields.air_traffic_type = 2;
    c.fields.cruise_altitude = 10.;
    w.unit_classes_mut().insert(class, c);
    let mut stats = crate::world::UnitClassUpgrade::new(None);
    stats.fields.scale = 4.;
    let mut u = Box::new(crate::world::Unit::new(true));
    u.unit.stats = Some(w.register_upgrade(stats));
    u.unit.unit_class = Some(class);
    u.rts.object_kind = crate::units::kinds::ObjectKind::ComplexUnit;
    let (id, obj) = w.units_mut().insert(u, true);
    for (z, animal, expected) in [(5., true, 3.), (-5., false, 2.), (-5., true, 1.), (20., false, 4.)] {
        w.units_mut().get_mut(id).unwrap().physical_model.location.m[2][3] = z;
        let pose = UnitStep::new(&mut w, obj, false).carrier_pose(animal);
        assert_eq!(pose.z(), z);
        assert_eq!(w.units().get(id).unwrap().physical_model.scale, expected);
    }
    let facing = GeOrientation { yaw: 1., pitch: 2., roll: 3. };
    let cx = &mut w.units_mut().get_mut(id).unwrap().complex;
    cx.orientation = facing;
    cx.angular_velocity = facing;
    cx.velocity = -0.;
    stop_motion(cx);
    assert_eq!(cx.velocity.to_bits(), (-0_f32).to_bits());
    assert_eq!((cx.orientation.roll, cx.angular_velocity.pitch), (3., 0.));
}

#[test]
fn step_tile_uses_active_map_and_preserves_the_current_tile_exception() {
    let mut world = crate::World::new();
    let mut map = Box::new(crate::world::Map::new(1.0));
    map.rts.size = 2;
    map.reserve_tiles(2);
    map.reset_grid(4);
    map.set_grid_slot(0, 0, Some(0));
    map.set_grid_slot(1, 0, Some(1));
    world.install_map(map);
    let mut unit = Box::new(crate::world::Unit::new(true));
    unit.rts.tile = Some(crate::ids::TilePos::new(0, 0));
    let (id, handle) = world.units_mut().insert(unit, false);
    let map = world.map().unwrap();
    assert_eq!(StepTile::read(&world, map, handle, [0, 0]), StepTile::Current);
    assert_eq!(StepTile::read(&world, map, handle, [-1, 0]), StepTile::Missing);
    assert_eq!(StepTile::read(&world, map, handle, [1, 0]), StepTile::Blocked);
    let terrain = map.tile(1, 0).unwrap().terrain_type();
    let mut class = crate::world::UnitClass::new();
    class.fields.terrain_types[terrain.index()] = true;
    let cid = crate::ids::ClassId::new(1);
    world.unit_classes_mut().insert(cid, class);
    world.units_mut().get_mut(id).unwrap().unit.unit_class = Some(cid);
    let map = world.map().unwrap();
    assert_eq!(StepTile::read(&world, map, handle, [1, 0]), StepTile::Open(map.tile(1, 0).unwrap().ai_value()));
    world.map_mut().unwrap().rts.l195608 = 1;
    world.set_standalone_rate(2, 1.);
    let map = world.map().unwrap();
    assert_eq!(StepTile::read(&world, map, handle, [1, 0]), StepTile::Blocked);
    assert_eq!(StepTile::read(&world, map, handle, [0, 0]), StepTile::Current);
}

#[test]
fn pushes_sample_the_post_move_radius_and_pause_for_shuffle_only_on_idle() {
    let mut cx = EeUnitsComplexUnitFields {
        current_physics_action: 5,
        angular_velocity: GeOrientation { yaw: 3., ..Default::default() },
        collision_radius: 0.5,
        ..Default::default()
    };
    let mut movement = PushMove { xy: [4., 5.], elapsed: 0.5, kind: PushKind::Submerged };
    movement.apply(&mut cx, false, 2.);
    assert_eq!((cx.angular_velocity.yaw, cx.collision_resolution_count), (3., 0.5));
    movement.kind = PushKind::Helicopter;
    movement.apply(&mut cx, false, 2.);
    assert_eq!((cx.angular_velocity.yaw, cx.collision_resolution_count), (0., 1.));
    movement.kind = PushKind::Base { time: 2., past_move: true, on_ground: true };
    cx.current_physics_action = 1;
    cx.animation = 7;
    assert_eq!(movement.apply(&mut cx, false, 0.), PushAnimation::Continue);
    assert_eq!(movement.apply(&mut cx, true, 0.), PushAnimation::StartShuffle);
    assert_eq!(cx.collision_resolution_count, 2.);
    cx.animation = 0xd;
    cx.is_animation_paused = true;
    assert_eq!(movement.apply(&mut cx, true, 0.), PushAnimation::Continue);
    assert!(!cx.is_animation_paused);
}

#[test]
fn collision_time_uses_post_animation_state_only_when_shuffle_started() {
    use crate::units::step::UnitStep;
    let mut world = crate::World::new();
    let mut unit = Box::new(crate::world::Unit::new(true));
    unit.complex.collision_resolution_count = 2.25;
    unit.complex.animation_time = 91;
    unit.complex.is_animation_paused = true;
    let (id, handle) = world.units_mut().insert(unit, true);
    assert!(UnitStep::new(&mut world, handle, false).finish_push(false, 0.5, false).is_none());
    let cx = &world.units().get(id).unwrap().complex;
    assert_eq!((cx.is_animation_paused, cx.animation_time, cx.collision_resolution_count), (true, 91, 2.75));
    assert!(UnitStep::new(&mut world, handle, false).finish_push(true, 0.25, true).is_some());
    let cx = &world.units().get(id).unwrap().complex;
    assert_eq!((cx.is_animation_paused, cx.animation_time, cx.collision_resolution_count), (false, 0, 3.0));
}

#[test]
fn aircraft_checks_the_live_surface_after_a_splash_and_planes_ignore_space() {
    let mut contact = AircraftContact {
        at: Ge3DPoint::new(1., 2., -3.),
        plane: true,
        splash: true,
        death: true,
        decal: true,
        tile: Some(TileHandle::fixture(7)),
    };
    let water = EeUnitsPmTile { height: -2., terrain_type: TerrainType::LAND };
    assert_eq!(contact.resolve(water), SurfaceHit::Splash);
    contact.splash = false;
    assert_eq!(contact.resolve(water), SurfaceHit::Stop { death: false, decal: false });
    assert_eq!(contact.resolve(EeUnitsPmTile::default()), SurfaceHit::Stop { death: true, decal: true });
    let decal_only = AircraftContact { death: false, ..contact };
    assert_eq!(decal_only.resolve(EeUnitsPmTile::default()), SurfaceHit::Stop { death: false, decal: true });
    let space = EeUnitsPmTile { height: 0., terrain_type: TerrainType::SPACE };
    assert_eq!(contact.resolve(space), SurfaceHit::Clear);
    contact.plane = false;
    contact.decal = false;
    assert_eq!(contact.resolve(space), SurfaceHit::Stop { death: true, decal: false });
    contact.at.z = 0.;
    assert_eq!(contact.resolve(space), SurfaceHit::Clear);
}

#[test]
fn contact_push_reads_the_unit_after_collision_and_moves_once() {
    let sim_world = &mut crate::World::new();
    let mut host = World::new();
    let actor = host.add(ident(), 1.);
    let view = host.view_of(actor);
    let CollisionResume::Push(limit) = AfterMotion::Resolve.apply(&mut host.ctx(), Kind::Naval, view, sim_world) else {
        panic!("naval push")
    };
    assert!(matches!(limit, PushLimit::Maximum));
    let mut world = crate::World::new();
    let mut unit = Box::new(crate::world::Unit::new(true));
    unit.complex.push_velocity_x = 2.;
    let (_, handle) = world.units_mut().insert(unit, false);
    let tick = EeUnitsPmTick::default();
    let push = crate::units::step::UnitStep::for_tick(&mut world, handle).push_motion(limit, &tick);
    assert_eq!(push.0.push_x, 2.);
    move_unit(&mut host.ctx(), Kind::Naval, view, push, sim_world);
    assert_eq!(host.notes.iter().filter(|note| note.0 == 4).count(), 1);
}

#[test]
fn after_motion_rechecks_the_unit_after_roll_delivery_without_repeating_the_roll() {
    let sim_world = &mut crate::World::new();
    use crate::units::step::UnitStep;
    let mut world = crate::World::new();
    let mut unit = Box::new(crate::world::Unit::new(true));
    unit.complex.roll = 0.25;
    unit.complex.collision_resolution_count = 3.;
    unit.complex.is_collidable = 1;
    let (id, handle) = world.units_mut().insert(unit, false);
    let action = UnitStep::new(&mut world, handle, false).contacts(Some(0.025), true);
    assert!(matches!(action, AfterMotion::Roll { before: 0.25, .. }));
    let mut host = World::new();
    let actor = host.add(ident(), 1.);
    let view = host.view_of(actor);
    assert!(matches!(action.apply(&mut host.ctx(), Kind::Naval, view, sim_world), CollisionResume::Recheck));
    assert_eq!(host.notes.len(), 1);
    assert_eq!(host.notes[0].0, 3);
    let cx = &mut world.units_mut().get_mut(id).unwrap().complex;
    assert_eq!(cx.collision_resolution_count, 3.);
    cx.roll = 0.125;
    cx.velocity = 2.;
    assert_eq!(UnitStep::new(&mut world, handle, false).after_motion(None), AfterMotion::Resolve);
    let cx = &mut world.units_mut().get_mut(id).unwrap().complex;
    assert_eq!((cx.collision_resolution_count, cx.roll), (3., 0.125));
    cx.is_collidable = 0;
    assert_eq!(UnitStep::new(&mut world, handle, false).after_motion(None), AfterMotion::Done);
    assert_eq!(world.units().get(id).unwrap().complex.collision_resolution_count, 0.);
}

#[test]
fn waypoint_leg_keeps_the_height_and_length_from_the_same_route() {
    let mut unit = crate::world::Unit::new(true);
    assert!(RouteLeg::read(&unit).is_none());
    unit.waypoints = Some(Box::default());
    assert!(RouteLeg::read(&unit).is_none());
    let route = unit.waypoints.as_mut().unwrap();
    route.add([3., 4., 0.], [0.; 3]);
    route.add([3., 4., 2.], [0.; 3]);
    let leg = RouteLeg::read(&unit).unwrap();
    unit.waypoints = None;
    assert_eq!((leg.count, leg.target.z, leg.remaining), (2, 0., 7.));
    assert!(RouteLeg::read(&unit).is_none());
}

#[test]
fn falling_aircraft_keep_their_own_fallback_tile_and_descent_off_map() {
    for (plane, expected) in [(Some(UnitHandle::fixture(9)), 9), (None, 7)] {
        let mut at = Ge3DPoint::new(-0.5, 0.25, -0.2);
        let fall = AircraftFall { plane, from: Ge3DPoint::new(0.25, 0.5, 0.1), moved: true };
        let on_map = |x, y| ((x, y) == (0, 0)).then(|| TileHandle::fixture(7));
        let tile = fall.resolve(&mut at, on_map, |obj| TileHandle::from_raw(obj.raw()));
        assert_eq!(tile, Some(TileHandle::fixture(expected)));
        assert_eq!((at.x, at.y, at.z), (0.25, 0.5, -0.2));
    }
}

#[test]
fn changing_rates_after_steering_preserves_heading() {
    let sim_world = &mut crate::World::new();
    let mut w = World::new();
    let obj = w.add(ident(), 0.5);
    let u = w.view_of(obj);
    w.ctx().set_heading(u, 2., 3., 4., 5., sim_world);
    w.ctx().set_angular(u, 6., 7., 8., sim_world);
    let cx = &w.u(obj).cx;
    assert_eq!((cx.orientation.yaw, cx.orientation.pitch, cx.angular_velocity.roll), (4., 5., 8.));
}

#[test]
fn movement_uses_the_installed_sessions_tick_without_a_published_game() {
    let mut world = crate::World::new();
    world.install_legacy_physics(crate::units::physics_save::EeUnitsPhysicsSaved {
        game_time: 1234,
        ..world.saved_physics()
    });
    assert_eq!(EeUnitsPmTick::from_world(&world).game_time, 0);
    world.set_standalone_rate(4, 2.);
    let tick = EeUnitsPmTick::from_world(&world);
    assert_eq!(tick.game_time, 1234);
    assert_eq!(tick.tick_seconds, 0.5);
    assert_eq!(tick.ticks_per_second, 2.);
    assert_eq!(tick.tick_time, 500.);
}

#[test]
fn hard_collisions_preserve_the_human_fishing_job_and_its_cargo() {
    use crate::unit_ids::{EEUnitActionID::*, EEUnitCategory};
    use crate::units::{
        goal_obj::GoalSeed, goals::EeUnitsGoalQueue, player_kind::EeUnitsPlayerKindTag, step::UnitStep,
    };

    let mut world = crate::World::new();
    world.goals_mut().enable_fixture_orders();
    let owner = crate::ids::PlayerId::new(1).unwrap();
    let mut player = Box::new(crate::world::Player::new());
    player.kind.kind = EeUnitsPlayerKindTag::Human;
    world.set_player(owner, player);
    let id = crate::ids::ClassId::new(108);
    let mut class = crate::world::UnitClass::new();
    class.fields.category = EEUnitCategory::kUnitCategoryNavalCitizen;
    class.fields.domains = crate::unit_ids::Domains::SEA;
    world.unit_classes_mut().insert(id, class);
    let gather = GoalSeed::Gather { resource: None, storage: None }.insert_in(&mut world, false).unwrap();
    let scout = GoalSeed::ScoutFish.insert_in(&mut world, false).unwrap();
    let manual = world.goals_mut().alloc(crate::unit_ids::EEUnitGoalKind::kGoalExplore, false, 0);
    let mut boat = Box::new(crate::world::Unit::new(true));
    boat.rts.object_kind = crate::units::kinds::ObjectKind::ComplexUnit;
    boat.rts.is_valid = true;
    boat.rts.player = Some(owner);
    boat.unit.unit_class = Some(id);
    boat.push_owned_goal_queue(Box::new(EeUnitsGoalQueue::default()));
    let (key, unit) = world.units_mut().insert(boat, true);

    for (goal, load, expected) in
        [(gather, 0, kActionFindNewResource), (gather, 3, kActionFindNewStorage), (scout, 0, kActionFindUnexploredArea)]
    {
        let boat = world.units_mut().get_mut(key).unwrap();
        boat.complex.goal_state = Some(goal);
        boat.owned_goal_queue_mut(0).unwrap().goals = vec![Some(goal)];
        boat.unit.resource_amount = load;
        world.goals_mut().get_mut(goal).unwrap().path_attempts = 2;
        for contact in [false, true] {
            let c = &mut world.units_mut().get_mut(key).unwrap().complex;
            c.collision_state = 2;
            c.velocity = 1.;
            c.has_arrived = true;
            UnitStep::for_tick(&mut world, unit).append_waypoint([2., 3., 0.], false);
            let action = if contact {
                let mut blocked = BlockerChange { unit, reason: Blocked::GiveUp, phase: BlockerPhase::Begin };
                let Break(action) = blocked.advance(&mut world) else { panic!("cleared the fishing order") };
                action
            } else {
                UnitStep::for_tick(&mut world, unit).failed_detour(Some(goal), None).ok().flatten()
            };
            assert_eq!(action, Some(expected));
            assert_eq!(world.goals().get(goal).unwrap().path_attempts, 2);
            let boat = world.units().get(key).unwrap();
            assert_eq!(boat.unit.resource_amount, load);
            assert_eq!(boat.owned_goal_queue(0).unwrap().goals, [Some(goal)]);
            assert_eq!(boat.complex.collision_state, 0);
            assert!(!boat.complex.has_arrived);
            assert!(boat.waypoints.as_ref().is_none_or(|w| w.is_empty()));
        }
    }
    let boat = world.units_mut().get_mut(key).unwrap();
    boat.complex.goal_state = Some(gather);
    boat.owned_goal_queue_mut(0).unwrap().goals = vec![Some(gather), Some(manual)];
    let mut blocked = BlockerChange { unit, reason: Blocked::GiveUp, phase: BlockerPhase::Begin };
    assert!(matches!(blocked.advance(&mut world), Break(Some(kActionIdle))));
    assert_eq!(world.units().get(key).unwrap().owned_goal_queue(0).unwrap().goals, [Some(gather), Some(manual)]);

    // Explicit exploration and computer orders keep the ordinary collision behavior.
    for (kind, goal) in [(EeUnitsPlayerKindTag::Human, manual), (EeUnitsPlayerKindTag::Computer, gather)] {
        world.player_mut(owner).unwrap().kind.kind = kind;
        let boat = world.units_mut().get_mut(key).unwrap();
        boat.complex.goal_state = Some(goal);
        boat.complex.collision_state = 2;
        boat.owned_goal_queue_mut(0).unwrap().goals = vec![Some(goal)];
        assert!(matches!(UnitStep::for_tick(&mut world, unit).failed_detour(Some(goal), None), Ok(Some(kActionIdle))));
    }
}

#[test]
fn giving_up_stops_after_blocker_release_and_resets_collision_after_goal_clear() {
    use super::super::cu_transition::Pause;

    let mut world = crate::World::new();
    let (blocker, other) = world.units_mut().insert(Box::new(crate::world::Unit::new(false)), false);
    let mut walker = Box::new(crate::world::Unit::new(true));
    walker.rts.object_kind = crate::units::kinds::ObjectKind::ComplexUnit;
    walker.complex.blocking_unit = Some(blocker);
    walker.complex.collision_resolution_count = 5.;
    walker.complex.velocity = 3.;
    walker.complex.collision_state = 2;
    let (key, unit) = world.units_mut().insert(walker, true);
    let mut blocked = BlockerChange { unit, reason: Blocked::GiveUp, phase: BlockerPhase::Begin };
    let Continue(Pause::Release(last)) = blocked.advance(&mut world) else { panic!("missing last release") };
    assert_eq!(last.unit, Some(other));
    let row = &world.units().get(key).unwrap().complex;
    assert_eq!(row.blocking_unit, Some(blocker));
    assert_eq!((row.collision_resolution_count, row.velocity), (5., 3.));
    assert!(matches!(blocked.advance(&mut world), Continue(Pause::Call(BlockerCall::ClearGoals))));
    let row = &world.units().get(key).unwrap().complex;
    assert_eq!(row.blocking_unit, None);
    assert_eq!(
        (row.collision_resolution_count, row.velocity, row.collision_state, row.current_physics_action),
        (0., 0., 2, 6)
    );
    assert!(matches!(blocked.advance(&mut world), Break(Some(action)) if action == EEUnitActionID::kActionIdle));
    assert_eq!(world.units().get(key).unwrap().complex.collision_state, 0);
}

#[test]
fn ships_resume_after_a_blocker_with_the_current_motion_and_queued_outputs() {
    let mut world = crate::World::new();
    let mut actor = Box::new(crate::world::Unit::new(true));
    actor.physical_model.location = ident();
    actor.complex.collision_radius = 1.;
    actor.complex.velocity = 1.;
    actor.complex.collision_state = 2;
    let (key, u) = world.units_mut().insert(actor, true);
    let mut peer = Box::new(crate::world::Unit::new(true));
    peer.physical_model.location = at(0.625, 0.5, 0., 0.);
    peer.complex.collision_radius = 1.;
    let (_, o) = world.units_mut().insert(peer, true);
    let pair = Contact { u, o, tick: EeUnitsPmTick { game_time: 40, ..Default::default() } };
    let inspect = |source| {
        PushInputs::read(super::super::unit_queries::UnitQueries { unit: u, class: None }.resolve(&world), o, source)
    };
    // Outside the ground corridor but inside the wider naval corridor.
    assert!(matches!(pair.prepare(ContactStage::Moving(Kind::Land), inspect), Break(ContactResult::Done(false))));
    let Break(ContactResult::Block(Blocked::GiveUp, next)) = pair.prepare(ContactStage::Moving(Kind::Naval), inspect)
    else {
        panic!("naval contact did not give up")
    };
    assert_eq!(world.units().get(key).unwrap().complex.velocity, 1.);
    // The callback stopped the mover. Standalone worlds retain their outputs.
    world.units_mut().get_mut(key).unwrap().complex.velocity = 0.;
    world.request_replant(7);
    let Continue(edit) = pair.prepare(ContactStage::Yield(next), |_| panic!("retried contact")) else {
        panic!("missing yield")
    };
    let units =
        [u, o].map(|unit| crate::units::rec::UnitRef { id: world.units().id_of_handle(unit), handle: Some(unit) });
    let mut contact = ContactUnits { world: &mut world, pair: units };
    assert!(matches!(pair.apply(&mut contact, edit), ContactResult::Done(true)));
    let cx = &world.units().get(key).unwrap().complex;
    assert_eq!((cx.push_velocity_x, cx.push_velocity_y, cx.push_immune_until), (TURN_EPSILON, TURN_EPSILON, 5040));
    assert!(world.has_outputs());
}

#[test]
fn equal_ground_contacts_break_a_route_tie_by_unit_id_before_pushing_the_peer() {
    let sim_world = &mut crate::World::new();
    let mut world = World::new();
    let mut across = at(-0.5, 0.5, 0., 0.);
    across.m[0][1] = 1.;
    across.m[1][1] = 0.;
    let peer = world.add(across, 1.);
    let actor = world.add(ident(), 1.);
    world.u(actor).cx.velocity = 2.;
    world.u(actor).cx.collision_resolution_count = 11.;
    world.u(peer).cx.velocity = 1.;
    let own = world.view_of(actor);
    let other = world.view_of(peer);
    assert!(!push_moving(&mut world.ctx(), Kind::Land, own, other, sim_world));
    let row = &world.u(actor).cx;
    assert_eq!((row.velocity, row.collision_resolution_count), (0.5, 0.));
    assert_eq!(world.u(peer).cx.push_velocity_x, -1.5);
}

#[test]
fn melee_contact_resamples_speed_and_attack_target_after_aiming() {
    let sim_world = &mut crate::World::new();
    let mut world = World::new();
    let u = world.add(ident(), 1.);
    let o = world.add(at(0., 0.5, 0., 0.), 1.);
    world.u(u).cx.velocity = 1.;
    world.u(u).class.is_melee = 1;
    world.u(o).goal_kind = Some(EEUnitGoalKind::kGoalAttackUnit);
    world.u(o).cx.reload_timer = 1;
    let pair = Contact { u, o, tick: world.tick };
    let ContactResult::Aim(geometry) = world.resolve_contact(pair, ContactStage::Direct, sim_world) else {
        panic!("missing melee aim")
    };
    assert_eq!(world.u(o).cx.push_velocity_y, 0.);
    world.u(u).cx.velocity = 3.;
    world.u(u).goal_kind = Some(EEUnitGoalKind::kGoalAttackUnit);
    world.u(u).attack = Some(o);
    let result =
        world.resolve_contact(pair, ContactStage::Melee(geometry, Some(Ge3DPoint::new(0., 1., 0.))), sim_world);
    assert!(matches!(result, ContactResult::Done(false)));
    assert!((world.u(u).cx.push_velocity_y + 6.).abs() < 0.001);
    assert_eq!(world.u(o).cx.push_velocity_y, 0.75 * 0.25);
}
