use super::*;
use crate::game_ids::TerrainType;
use crate::ids::ClassId;
use crate::unit_ids::EEUnitGoalKind;
use crate::units::uc_mock::Mock;

#[test]
fn a_paused_unit_only_counts_its_hold() {
    let sim_world = &mut crate::World::new();
    // a paused, non-looping state: the clock asks nothing more than the reads; no sound
    let mut h = Mock::default().with_ms(100);
    h.animation_paused = true;
    let steps = animate(&mut h, Some(UnitClassHandle::fixture(1)), crate::ids::UnitHandle::fixture(2), sim_world);
    assert_eq!(steps, 0);
    assert!(h.foundation_reads.is_empty());
    assert!(h.velocity_reads.is_empty());
    assert!(!h.edits.iter().any(|e| matches!(e.2, UnitEdit::AnimationFrame { .. })));
}

#[test]
fn a_running_unit_steps_its_frames_and_sets_the_next() {
    let sim_world = &mut crate::World::new();
    let mut h = Mock::default().with_ms(100);
    h.animation_models.insert(
        0,
        EeUnitsAnimateIn { frame_time: 50, frame_count: 10, last_frame: 9, loops: true, ..Default::default() },
    );
    animate(&mut h, Some(UnitClassHandle::fixture(1)), crate::ids::UnitHandle::fixture(2), sim_world);
    assert_eq!(h.model_reads, [(2, 0)]);
    assert!(h.edits.iter().any(|e| matches!(e.2, UnitEdit::AnimationFrame { .. })));
    assert!(h.foundation_reads.is_empty());
}

#[test]
fn a_shot_fires_when_the_frame_crosses_the_sound_frame() {
    let sim_world = &mut crate::World::new();
    for (animation, paused, steps, fires) in
        [(3, false, 1, true), (3, true, 1, false), (3, false, 0, false), (1, false, 1, false)]
    {
        let mut h =
            Mock { attack_frame: 3, animation_state: animation, animation_paused: paused, ..Default::default() }
                .with_frame(4);
        h.animation_models.insert(3, EeUnitsAnimateIn { sound1_frame: 5, sound2_frame: 50, ..Default::default() });
        fire_on_attack_frame(
            &mut h,
            Some(UnitClassHandle::fixture(1)),
            Some(UnitHandle::fixture(2)),
            steps,
            6,
            sim_world,
        );
        assert_eq!(h.model_reads, [(2, 3)]);
        assert_eq!(h.fired_shots, if fires { vec![(1, 2)] } else { vec![] });
    }
}

#[test]
fn turrets_without_a_combat_goal_turn_back_and_only_changed_angles_are_stored() {
    let sim_world = &mut crate::World::new();
    let mut h = Mock { turret_angles: vec![0., 1.5, -0.25], turret_rate: 10., ..Default::default() }
        .with_life(&[true])
        .with_seconds(0.1);
    TurretAim::read(&crate::World::new(), None).turn(&mut h, Some(UnitHandle::fixture(2)), sim_world);
    assert!(h.goal_queries.is_empty());
    assert_eq!(h.turret_models, [2]);
    assert_eq!(h.turret_reads, [0, 1, 2]);
    assert_eq!(
        h.edits.iter().map(|&(_, unit, edit)| (unit, edit)).collect::<Vec<_>>(),
        [(2, UnitEdit::TurretAngle(1, 0.5)), (2, UnitEdit::TurretAngle(2, 0.))]
    );
}

#[test]
fn a_dead_unit_does_not_turn_its_turrets_back() {
    let sim_world = &mut crate::World::new();
    let mut h = Mock { turret_angles: vec![1., 2.], ..Default::default() };
    TurretAim::Rest.turn(&mut h, Some(UnitHandle::fixture(2)), sim_world);
    assert!(h.turret_models.is_empty());
    assert!(h.edits.is_empty());
}

#[test]
fn turret_location_callback_rechecks_the_installed_graphic_before_applying_angles() {
    use crate::geom::{
        graphic::TurretLayout,
        graphic_store::{GraphicDefinition, GraphicTable},
        model_info::{self, ModelInfo},
    };
    use crate::units::step::UnitStep;
    use crate::world::{Unit, UnitClassUpgrade};
    let mut world = crate::World::new();
    let (mut model, shared) = model_info::tests::sample();
    model.sub_models[0].name = b"turret_base".to_vec();
    let layout = TurretLayout::from_model(&ModelInfo::from_cem(&model, &shared));
    let mut row = GraphicDefinition::default();
    row.fields.media_index = 7;
    let mut table = GraphicTable::default();
    let handle = table.push_with_layout(row, layout);
    world.install_graphics(table);
    let goal = world.goals_mut().alloc(EEUnitGoalKind::kGoalHealUnit, false, 0);
    let mut unit = Box::new(Unit::new(true));
    unit.complex.goal_state = Some(goal);
    let mut stats = UnitClassUpgrade::new(None);
    stats.links.model = handle;
    unit.unit.stats = Some(world.register_upgrade(stats));
    let (id, _) = world.units_mut().insert(unit, false);
    assert_eq!(UnitStep::retained(&mut world, id).aim_turrets(None), Some(goal));
    world.units_mut().get_mut(id).unwrap().unit.stats = None;
    assert_eq!(UnitStep::retained(&mut world, id).aim_turrets(Some([8., 4.])), None);
    assert_eq!(UnitStep::retained(&mut world, id).aim_turrets(None), None);
}

#[test]
fn turrets_aim_at_a_simple_target_tile() {
    let mut world = crate::World::new();
    let mut simple = Box::new(crate::world::Unit::new(false));
    simple.rts.tile_x = 3;
    simple.rts.tile_y = 7;
    let (_, target) = world.units_mut().insert(simple, false);
    let id = world.goals_mut().alloc(EEUnitGoalKind::kGoalAttackUnit, false, 0);
    world.goals_mut().set_kind_state(
        id,
        crate::world::GoalKind::AttackUnit(crate::combat::goal_attack::EeCombatAttackGoal {
            target: Some(target),
            ..Default::default()
        }),
    );
    let mut unit = crate::world::Unit::new(true);
    unit.complex.goal_state = Some(id);
    assert_eq!(TurretAim::read(&world, Some(&unit)), TurretAim::Point([3., 7.]));
    let heal = world.goals_mut().alloc(EEUnitGoalKind::kGoalHealUnit, false, 0);
    unit.complex.goal_state = Some(heal);
    assert_eq!(TurretAim::read(&world, Some(&unit)), TurretAim::Location(heal));
}

#[test]
fn the_trail_timer_counts_down_then_fires() {
    let sim_world = &mut crate::World::new();
    let mut h = Mock::default().with_ms(100);
    h.trail = 30;
    update_trail(&mut h, Some(UnitClassHandle::fixture(1)), Some(UnitHandle::fixture(2)), sim_world);
    assert!(h.edited(Some(UnitHandle::fixture(2)), UnitEdit::TrailTimer(0)));
    assert!(h.trail_emissions.is_empty());
    let mut h = Mock { trail_duration: 75, ..Default::default() };
    update_trail(&mut h, Some(UnitClassHandle::fixture(1)), Some(UnitHandle::fixture(2)), sim_world);
    assert_eq!(h.trail_emissions, [(1, 2, 0)]);
    assert!(h.edited(Some(UnitHandle::fixture(2)), UnitEdit::TrailTimer(75)));
}

#[test]
fn ripples_wait_on_land_and_count_on_water() {
    let sim_world = &mut crate::World::new();
    let mut h = Mock::default().on_tile(4);
    update_ripples(&mut h, Some(UnitClassHandle::fixture(1)), crate::ids::UnitHandle::fixture(2), sim_world);
    assert!(h.wake_reads.is_empty());
    let mut h = Mock::default().on_tile(4).with_ms(100);
    h.terrain = TerrainType::DEEP_WATER;
    h.ripple_interval = [100, 1000];
    update_ripples(&mut h, Some(UnitClassHandle::fixture(1)), crate::ids::UnitHandle::fixture(2), sim_world);
    assert!(h.edited(Some(UnitHandle::fixture(2)), UnitEdit::WakeTimer(100)));
    let mut h = Mock::default().on_tile(4).with_velocity(2.);
    h.terrain = TerrainType::SHALLOW_WATER;
    h.ripple_interval = [100, 1000];
    h.group_inverse = Some(0.25);
    h.wake = 550;
    update_ripples(&mut h, Some(UnitClassHandle::fixture(1)), crate::ids::UnitHandle::fixture(2), sim_world);
    assert_eq!(h.ripple_sources, [2]);
    assert!(h.edited(Some(UnitHandle::fixture(2)), UnitEdit::WakeTimer(0)));
}

#[test]
fn ripples_appear_only_under_water() {
    let sim_world = &mut crate::World::new();
    let mut h = Mock::default().visible().with_tile(8).at_height(-1.0);
    h.ripple_points = vec![[1., 2., -0.5], [3., 4., 0.], [5., 6., -0.25]];
    h.current_tile = 4;
    h.terrain = TerrainType::DEEP_WATER;
    update_ripples(&mut h, Some(UnitClassHandle::fixture(1)), crate::ids::UnitHandle::fixture(2), sim_world);
    assert_eq!(h.tile_queries, [[1, 2], [3, 4], [5, 6]]);
    let graphic = crate::world::graphic_effects::GraphicEffectId::from_handle(1).unwrap();
    assert_eq!(h.ripple_emissions, [(graphic, [1., 2., -0.5]), (graphic, [5., 6., -0.25])]);
    let mut h = Mock { ripple_points: vec![[1., 2., -0.5]], ..Default::default() };
    h.current_tile = 4;
    h.terrain = TerrainType::DEEP_WATER;
    update_ripples(&mut h, Some(UnitClassHandle::fixture(1)), crate::ids::UnitHandle::fixture(2), sim_world);
    assert!(h.transform_reads.is_empty());
}

#[test]
fn a_garrison_heals_each_due_tick_and_refreshes_the_panel() {
    let sim_world = &mut crate::World::new();
    let mut h = Mock::default().with_passengers(3);
    h.garrison = [12, 0, 14].map(UnitHandle::from_raw).to_vec();
    h.selected_unit = Some(2);
    h.regeneration =
        crate::combat::EeCombatRegenerateIn { tick_ms: 1, interval: 3, hit_points: 10, ..Default::default() };
    h.healing = crate::combat::EeCombatHealIn { hit_points: 2, healing: 5, max_hit_points: 10 };
    heal_garrison(&mut h, Some(UnitClassHandle::fixture(1)), Some(UnitHandle::fixture(2)), sim_world);
    assert_eq!(h.health_changes, [(12, 7), (14, 7)]);
    assert_eq!(h.panel_resets, 1);
    assert!(h.edited(Some(UnitHandle::fixture(2)), UnitEdit::RegenerationTimer(3)));
}

#[test]
fn no_garrison_healing_in_a_cinematic() {
    let sim_world = &mut crate::World::new();
    let mut h = Mock::default().with_passengers(2).during_cinematic();
    h.healing.healing = 5;
    heal_garrison(&mut h, Some(UnitClassHandle::fixture(1)), Some(UnitHandle::fixture(2)), sim_world);
    assert!(h.regeneration_reads.is_empty());
}

#[test]
fn regeneration_sets_the_hit_points_and_the_timer() {
    let sim_world = &mut crate::World::new();
    let mut h = Mock {
        regeneration: crate::combat::EeCombatRegenerateIn {
            timer: 0,
            tick_ms: 1,
            interval: 4,
            hit_points: 5,
            regeneration: 4,
            max_hit_points: 10,
        },
        ..Default::default()
    };
    regenerate(&mut h, Some(UnitClassHandle::fixture(1)), Some(UnitHandle::fixture(2)), sim_world);
    assert_eq!(h.health_changes, [(2, 9)]);
    assert_eq!(h.panel_resets, 0);
    assert!(h.edited(Some(UnitHandle::fixture(2)), UnitEdit::RegenerationTimer(4)));
    h.selected_unit = Some(2);
    regenerate(&mut h, Some(UnitClassHandle::fixture(1)), Some(UnitHandle::fixture(2)), sim_world);
    assert_eq!(h.panel_resets, 1);
    h.regeneration.timer = 4;
    regenerate(&mut h, Some(UnitClassHandle::fixture(1)), Some(UnitHandle::fixture(2)), sim_world);
    assert_eq!(h.panel_resets, 1);
}

#[test]
fn a_placed_unit_joins_the_region_of_its_tile() {
    let mut w = crate::World::new();
    let mut map = Box::new(crate::world::Map::new(1.0));
    map.init_unit_regions(3, 8);
    w.install_map(map);
    let class = crate::ids::ClassId::new(1);
    w.unit_classes_mut().insert(class, crate::world::UnitClass::new());
    let (id, handle) = w.units_mut().insert(Box::new(crate::world::Unit::new(true)), true);
    let u = w.units_mut().get_mut(id).unwrap();
    u.rts.tile_x = 17;
    u.rts.tile_y = 9;
    u.unit.unit_class = Some(class);
    u.unit.complex_unit = Some(id);
    let members = |w: &crate::World| w.map().unwrap().unit_regions_ref().unwrap().region(2, 1).unwrap().clone();
    region(&mut w, Some(handle), true);
    assert!(members(&w).is_empty());
    w.units_mut().get_mut(id).unwrap().rts.tile_node = Some(id);
    region(&mut w, Some(handle), true);
    assert_eq!(members(&w), [Some(handle)]);
    region(&mut w, Some(handle), false);
    assert!(members(&w).is_empty());
    for kind in [0x104, 0xdf] {
        w.class_mut(class).unwrap().fields.unit_type = ClassId::new(kind as u16);
        region(&mut w, Some(handle), true);
        assert!(members(&w).is_empty());
    }
}

#[test]
fn animation_snapshot_matches_statement_inputs_and_survives_unit_changes() {
    let sim_world = &mut crate::World::new();
    use crate::ids::{ClassId, GraphicObjectHandle};
    use crate::world::{Unit, UnitClass, UnitClassUpgrade};
    let mut world = crate::World::new();
    let id = ClassId::new(2);
    let mut base = UnitClass::new();
    base.fields.max_velocity = 6.0;
    base.fields.max_angular_velocity = 3.0;
    let class = world.unit_classes_mut().insert(id, base);
    let mut stats = UnitClassUpgrade::new(Some(id));
    stats.fields.can_fire_over_walls = true;
    stats.links.model = Some(GraphicObjectHandle::fixture(47));
    let stats = world.register_upgrade(stats);
    let mut u = Unit::new(true);
    u.unit.stats = Some(stats);
    u.complex.animation = 8;
    u.complex.animation_time = 17;
    u.complex.velocity = 4.5;
    u.complex.angular_velocity.yaw = -2.0;
    u.physical_model.frame = 7;
    let mut g = ee_data::tables::graphic_object_default();
    g.is_speed_scaled[8] = true;
    g.loops[8] = true;
    g.shares_frames[8] = true;
    g.hold_times[8] = 150;
    g.start_frames[8] = 6;
    g.last_frames[8] = 11;
    g.frame_counts[8] = 6;
    g.frame_times[8] = 50;
    g.sound1_frames[8] = 8;
    g.sound2_frames[8] = 10;
    for paused in [false, true] {
        u.complex.is_animation_paused = paused;
        let snapshot = AnimationSnapshot::read(&world, Some(&u), Some(class), Some(100));
        assert_eq!(snapshot.model, Some(GraphicObjectHandle::fixture(47)));
        u.complex.is_animation_paused = !paused;
        let mut h = Mock::default().with_ms(100).with_frame(7).with_velocity(4.5);
        h.animation_state = 8;
        h.animation_time = 17;
        h.animation_paused = paused;
        h.fires_over_walls = true;
        h.animation_speeds = (6.0, -2.0, 3.0);
        h.animation_models.insert(
            8,
            EeUnitsAnimateIn {
                loops: true,
                speed_scaled: true,
                shares_frames: true,
                hold_time: 150,
                start_frame: 6,
                last_frame: 11,
                frame_count: 6,
                frame_time: 50,
                sound1_frame: 8,
                sound2_frame: 10,
                ..Default::default()
            },
        );
        assert_eq!(snapshot.input(&g), animation_fields(&mut h, Some(class), Some(UnitHandle::fixture(1)), sim_world));
    }
    u.complex.is_foundation = true;
    assert!(AnimationSnapshot::read(&world, Some(&u), Some(class), Some(100)).model.is_none());
    u.complex.animation_time = 99;
    let mut projected = EeUnitsAnimateIn { state: 4, speed_scaled: true, ..Default::default() };
    AnimationSnapshot::read(&world, Some(&u), Some(class), Some(120)).apply_clock(&mut projected);
    assert_eq!((projected.state, projected.time, projected.tick_ms), (4, 99, 120));
    assert_eq!((projected.velocity, projected.max_velocity, projected.yaw_velocity), (4.5, 6., -2.));
    u.complex.is_foundation = false;
    world.remove_upgrade(stats);
    assert!(AnimationSnapshot::read(&world, Some(&u), Some(class), Some(100)).model.is_none());
}

#[test]
fn regeneration_checks_healing_and_cargo_before_reading_passengers() {
    use crate::units::step::UnitStep;
    use crate::world::{Unit, UnitClassUpgrade};
    let mut world = crate::World::new();
    let mut stats = UnitClassUpgrade::new(None);
    stats.fields.healing_points = 3;
    stats.fields.regeneration = 4;
    stats.fields.max_hit_points = 9;
    let mut u = Unit::new(true);
    u.unit.stats = Some(world.register_upgrade(stats));
    u.unit.hit_points = 7;
    u.complex.regeneration_timer = 13;
    let (key, handle) = world.units_mut().insert(Box::new(u), true);
    assert!(UnitStep::new(&mut world, handle, false).regeneration(true, Some(5)).is_none());
    let state = UnitStep::new(&mut world, handle, false).regeneration(false, Some(5)).unwrap();
    assert_eq!(
        (state.timer, state.tick_ms, state.hit_points, state.regeneration, state.max_hit_points),
        (13, 5, 7, 4, 9)
    );
    world.units_mut().get_mut(key).unwrap().complex.cargo.push(None);
    assert!(UnitStep::new(&mut world, handle, false).regeneration(true, Some(5)).is_some());
    world.units_mut().get_mut(key).unwrap().unit.stats = None;
    assert!(UnitStep::new(&mut world, handle, false).regeneration(true, Some(5)).is_none());
    assert_eq!(UnitStep::new(&mut world, handle, false).regeneration(false, Some(5)).unwrap().tick_ms, 0);
}

#[test]
fn horse_weather_preserves_daylight_edges_and_distinguishes_snow_from_storms() {
    use crate::units::step::UnitStep;
    let mut w = crate::World::new();
    let mut map = Box::new(crate::world::Map::new(1.0));
    map.rts.size = 1;
    map.rts.u19561c = 1;
    map.reserve_tiles(1);
    map.reset_grid(1);
    let (index, _) = map.take_next_tile(0.0).unwrap();
    map.set_grid_slot(0, 0, Some(index));
    map.tile_mut(0, 0).unwrap().set_terrain_type(TerrainType::SNOW);
    w.install_map(map);
    let mut unit = crate::world::Unit::new(true);
    unit.rts.tile_x = -2;
    unit.rts.tile_y = 7;
    let (id, handle) = w.units_mut().insert(Box::new(unit), true);
    for time in [0.075, 0.45, f32::NAN] {
        assert_eq!(UnitStep::new(&mut w, handle, false).breath_weather(time), BreathWeather::Cold);
    }
    assert_eq!(UnitStep::new(&mut w, handle, false).breath_weather(0.1), BreathWeather::CheckStorm([-2, 7]));
    w.units_mut().get_mut(id).unwrap().rts.tile = Some(crate::ids::TilePos::new(0, 0));
    assert_eq!(UnitStep::new(&mut w, handle, false).breath_weather(0.1), BreathWeather::Cold);
    assert_eq!(
        UnitStep::new(&mut w, None::<crate::ids::UnitHandle>, false).breath_weather(0.1),
        BreathWeather::MissingUnit
    );
}

#[test]
fn garrison_scan_refreshes_passengers_after_a_heal_but_keeps_the_initial_count() {
    use crate::world::{Unit, UnitClassUpgrade};
    let mut world = crate::World::new();
    let mut stats = UnitClassUpgrade::new(None);
    stats.fields.healing_points = 4;
    stats.fields.max_hit_points = 11;
    let unit = || Box::new(Unit::new(true));
    let shared = Some(world.register_upgrade(stats));
    let mut cargo = unit();
    cargo.unit.stats = shared;
    cargo.unit.hit_points = 3;
    let (a, first) = world.units_mut().insert(cargo, false);
    let mut cargo = unit();
    cargo.unit.stats = shared;
    cargo.unit.hit_points = 6;
    let (b, second) = world.units_mut().insert(cargo, false);
    let mut carrier = unit();
    carrier.unit.stats = shared;
    carrier.complex.cargo.extend([None, Some(a), Some(a)]);
    let (key, handle) = world.units_mut().insert(carrier, false);
    let mut scan = GarrisonScan::new(Some(handle));
    let (target, read) = scan.next_in(&world, Some(handle)).unwrap();
    assert_eq!((target, read.hit_points, read.healing, read.max_hit_points), (Some(first), 3, 4, 11));
    let slots = &mut world.units_mut().get_mut(key).unwrap().complex.cargo;
    slots[2] = Some(b);
    slots.push(Some(a));
    let (target, read) = scan.next_in(&world, Some(handle)).unwrap();
    assert_eq!((target, read.hit_points), (Some(second), 6));
    assert!(scan.finished());
    assert!(scan.next_in(&world, Some(handle)).is_none());
}

#[test]
fn foundation_graphic_uses_actual_class_while_clock_follows_late_dispatch_state() {
    use crate::ids::{ClassId, GraphicObjectHandle};
    use crate::world::{Unit, UnitClass};
    let mut w = crate::World::new();
    let mut host = UnitClass::new();
    host.fields.max_velocity = 8.;
    let dispatch = w.unit_classes_mut().insert(ClassId::new(7), host);
    let mut farm = UnitClass::new();
    farm.fields.unit_type = ClassId::new(0x33a);
    w.unit_classes_mut().insert(ClassId::new(6), farm);
    let mut fallow = UnitClass::new();
    fallow.links.model = Some(GraphicObjectHandle::fixture(81));
    w.unit_classes_mut().insert(ClassId::new(0x33b), fallow);
    let mut u = Unit::new(true);
    u.rts.object_kind.value = crate::units::kinds::EE_OBJECT_COMPLEX_UNIT;
    u.unit.unit_class = Some(ClassId::new(6));
    u.complex.is_foundation = true;
    u.complex.animation = 3;
    let snapshot = AnimationSnapshot::read(&w, Some(&u), Some(dispatch), Some(10));
    assert_eq!(snapshot.model, None);
    assert_eq!(snapshot.fallback_model, Some(GraphicObjectHandle::fixture(81)));
    let graphic = UnitGraphic::read(&w, &u);
    assert_eq!(
        (graphic.model(), graphic.scale(), graphic.attack_state()),
        (Some(GraphicObjectHandle::fixture(81)), None, 0)
    );
    let mut input = EeUnitsAnimateIn { state: snapshot.input.state, speed_scaled: true, ..Default::default() };
    u.complex.animation = 4;
    u.complex.animation_time = 92;
    AnimationSnapshot::read(&w, Some(&u), Some(dispatch), Some(21)).complete_late(&mut input);
    assert!(input.foundation);
    assert_eq!((input.state, input.time, input.tick_ms, input.max_velocity), (3, 92, 21, 8.));
}

#[test]
fn attack_animation_and_picker_use_the_live_upgrade_and_actual_class() {
    use crate::ids::{ClassId, GraphicObjectHandle};
    use crate::world::{Unit, UnitClass, UnitClassUpgrade};
    let mut world = crate::World::new();
    let class = ClassId::new(42);
    let mut base = UnitClass::new();
    base.fields.unit_type = ClassId::new(0x2dc);
    world.unit_classes_mut().insert(class, base);
    let mut stats = UnitClassUpgrade::new(Some(class));
    stats.fields.scale = 1.5;
    stats.fields.can_fire_over_walls = true;
    stats.links.model = Some(GraphicObjectHandle::fixture(83));
    let mut unit = Unit::new(true);
    unit.complex.is_firing_high = true;
    unit.unit.stats = Some(world.register_upgrade(stats));
    assert_eq!(UnitGraphic::read(&world, &unit).attack_state(), 0);
    unit.unit.unit_class = Some(class);
    let graphic = UnitGraphic::read(&world, &unit);
    assert_eq!(
        (graphic.model(), graphic.scale(), graphic.attack_state()),
        (Some(GraphicObjectHandle::fixture(83)), Some(1.5), 8)
    );
    assert_eq!(graphic.attack_progress(), None);
    unit.complex.animation = 8;
    unit.physical_model.frame = 17;
    assert_eq!(UnitGraphic::read(&world, &unit).attack_progress(), Some((8, 17)));
    unit.complex.is_animation_paused = true;
    assert_eq!(UnitGraphic::read(&world, &unit).attack_progress(), None);
    unit.complex.is_animation_paused = false;
    unit.complex.is_special_attack = true;
    assert_eq!(UnitGraphic::read(&world, &unit).attack_state(), 11);
    assert_eq!(UnitGraphic::read(&world, &unit).attack_progress(), None);
    unit.unit.stats = None;
    let graphic = UnitGraphic::read(&world, &unit);
    assert_eq!((graphic.model(), graphic.scale(), graphic.attack_state()), (None, None, 0));
}

#[test]
fn only_a_due_idle_loop_draws_from_its_animation_stream() {
    let sim_world = &mut crate::World::new();
    let mut h = Mock::default().with_ms(100);
    h.animation_paused = true;
    h.animation_state = 7;
    h.animation_models.insert(7, EeUnitsAnimateIn { loops: true, hold_time: 101, ..Default::default() });
    h.animation_random.seed = 0x1234;
    animate(&mut h, Some(UnitClassHandle::fixture(1)), crate::ids::UnitHandle::fixture(2), sim_world);
    assert_eq!(h.animation_random.seed, 0x1234);
    h.animation_models.get_mut(&7).unwrap().hold_time = 100;
    let mut expected = ee_base::random::URandom::new(0x1234);
    let index = if expected.generate() < 0.5 { 7 } else { 8 };
    animate(&mut h, Some(UnitClassHandle::fixture(1)), crate::ids::UnitHandle::fixture(2), sim_world);
    assert_eq!(h.animations, [(2, index)]);
    assert_eq!(h.animation_random.seed, expected.seed);
}

#[test]
fn animation_uses_the_installed_tick_only_after_standalone_admission() {
    let mut world = crate::World::new();
    let mut unit = crate::world::Unit::new(true);
    unit.complex.animation = 8;
    let (_, handle) = world.units_mut().insert(Box::new(unit), false);
    let sample = |world: &crate::World| {
        AnimationSnapshot::for_tick(world.graphics(), || AnimationSnapshot::sample(world, None, handle))
    };
    world.set_physics_rate(10, 1.);
    assert_eq!(sample(&world).tick_ms, 0);
    world.set_standalone_rate(10, 1.);
    assert_eq!(sample(&world).tick_ms, 100);
    world.set_physics_rate(20, 1.);
    assert_eq!(sample(&world).tick_ms, 50);
}

#[test]
fn animation_samples_stay_with_the_tick_session_across_a_frame_change() {
    use crate::world::game_hooks::{GameWorld, TestOwner};
    use std::sync::Mutex;

    let mut world = crate::World::new();
    let mut unit = crate::world::Unit::new(true);
    unit.complex.animation = 8;
    unit.physical_model.frame = 11;
    let (id, handle) = world.units_mut().insert(Box::new(unit), false);
    let owner: &dyn GameWorld = &TestOwner(Mutex::new(world));
    let before = owner.inspect(|world| AnimationSnapshot::sample(world, None, handle));
    owner.update(|w| w.units_mut().get_mut(id).unwrap().physical_model.frame = 12);
    let after = owner.inspect(|world| AnimationSnapshot::sample(world, None, handle));

    assert_eq!((before.input.state, before.input.frame, after.input.frame), (8, 11, 12));
}

#[test]
fn missing_graphic_retries_the_state_then_reads_the_late_clock() {
    let world = crate::World::new();
    let mut unit = crate::world::Unit::new(true);
    let mut reads = 0;
    let input = AnimationSnapshot::for_tick(world.graphics(), || {
        reads += 1;
        unit.complex.animation = reads;
        unit.physical_model.frame = reads + 5;
        let mut sample = AnimationSnapshot::read(&world, Some(&unit), None, Some(reads * 10));
        if reads == 1 {
            sample.model = Some(crate::ids::GraphicObjectHandle::fixture(1));
        }
        sample
    });
    assert_eq!(reads, 3);
    assert_eq!((input.state, input.frame, input.tick_ms), (2, 8, 30));
}

#[test]
fn healing_pass_releases_for_capture_and_samples_the_next_live_slot() {
    use crate::world::{Unit, UnitClassUpgrade};
    let mut world = crate::World::new();
    world.set_standalone_rate(10, 1.);
    let mut stats = UnitClassUpgrade::new(None);
    stats.fields.healing_points = 3;
    stats.fields.regeneration = 2;
    stats.fields.max_hit_points = 9;
    let stats = Some(world.register_upgrade(stats));
    let mut spawn = |points| {
        let mut u = Box::new(Unit::new(true));
        u.unit.stats = stats;
        u.unit.hit_points = points;
        world.units_mut().insert(u, true)
    };
    let (carrier, unit) = spawn(3);
    let (first, a) = spawn(4);
    let (second, b) = spawn(5);
    world.units_mut().get_mut(carrier).unwrap().complex.regeneration_timer = 0;
    world.units_mut().get_mut(carrier).unwrap().complex.cargo.extend([Some(first), Some(first)]);
    let mut body = HealingPass::new(Healing::Body);
    assert!(body.advance(&mut world, Some(unit)).is_none());
    assert_eq!(world.units().get(carrier).unwrap().unit.hit_points, 5);
    world.units_mut().get_mut(carrier).unwrap().complex.regeneration_timer = -1;
    world.shared.recording.attach(std::io::sink(), &[]).unwrap();
    let mut pass = HealingPass::new(Healing::Garrison);
    let mut targets = Vec::new();
    while let Some(pause) = pass.advance(&mut world, Some(unit)) {
        let formula = match pause {
            HealingPause::Record(formula) => formula,
            HealingPause::Refresh(panel) => {
                panic!("unselected units require no panel: {panel:?}");
            }
        };
        if let HealingFormula::Passenger(target, _) = &formula {
            targets.push(*target);
            if *target == Some(a) {
                let slots = &mut world.units_mut().get_mut(carrier).unwrap().complex.cargo;
                slots[1] = Some(second);
                slots.push(Some(first));
            }
        }
        assert_eq!(world.units().get(carrier).unwrap().complex.regeneration_timer, -1);
        pass.calculate(Some(unit), formula);
    }
    assert_eq!(targets, [a, b].map(Some));
    assert_eq!(world.units().get(first).unwrap().unit.hit_points, 7);
    assert_eq!(world.units().get(second).unwrap().unit.hit_points, 8);
    assert_eq!(
        world.units().get(carrier).unwrap().complex.regeneration_timer,
        world.data().rules.combat.regeneration_interval
    );
}
