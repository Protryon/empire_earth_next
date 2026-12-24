const ACTION_IDLE: u32 = crate::unit_ids::EEUnitActionID::kActionIdle as u32;
use super::fixture::Event;
use super::*;
use crate::unit_ids::EEUnitCategory;
use crate::units::uc_mock::Mock;

#[test]
fn a_projectile_starts_at_full_speed_advancing() {
    let sim_world = &mut crate::World::new();
    let mut h = Mock::default().with_physical([1.0, 2.0, 3.0]);
    projectile_created(&mut h, Some(UnitClassHandle::fixture(1)), crate::ids::UnitHandle::from_raw(2), sim_world);
    assert!(h.edited(crate::ids::UnitHandle::from_raw(2), UnitEdit::Contact(Ge3DPoint { x: 1., y: 2., z: 3. })));
    let tail = &h.ops()[h.edit_at(UnitEdit::FullSpeed)..];
    assert!(tail.is_empty());
    assert_eq!(h.animations, [(2, ANIMATION_FLIGHT)]);
    assert_eq!(h.start_actions, [(2, ACTION_IDLE), (2, ACTION_ADVANCE)]);
    assert_eq!(h.class_actions.last(), Some(&(1, 2, h.log.len(), h.edits.len())));
    assert_eq!(h.action_at, h.log.len());
}

#[test]
fn an_icbm_waits_stopped() {
    let sim_world = &mut crate::World::new();
    let mut h = Mock::default().unit_type(i64::from(UNIT_TYPE_CP_ICBM));
    missile_created(&mut h, Some(UnitClassHandle::fixture(1)), crate::ids::UnitHandle::from_raw(2), sim_world);
    assert!(h.edited(crate::ids::UnitHandle::from_raw(2), UnitEdit::Velocity(0.)));
    assert_eq!(h.start_actions, [(2, ACTION_IDLE)]);
}

#[test]
fn a_projectile_launches_at_the_ballistic_pitch() {
    let sim_world = &mut crate::World::new();
    let mut h = Mock::default();
    let input = crate::combat::EeCombatBallisticIn { speed: 10., to_x: 5., to_y: 5., ..Default::default() };
    let launch = Launch::Projectile { transform: GeTransformation::IDENTITY, arc: Some((input, Default::default())) };
    assert!(launch.apply(&mut h, crate::ids::UnitHandle::from_raw(2), sim_world));
    assert!(h.edited(crate::ids::UnitHandle::from_raw(2), UnitEdit::FlightTime(0)));
    assert!(h.shots.events.contains(&Event::Pitch([5., 5., 0.])));
    // the identity faces y: yaw 0; the pitch 0 (the host wrote none): full launch speed
    assert!(h.edited(crate::ids::UnitHandle::from_raw(2), UnitEdit::Velocity(10.)));
    assert_eq!(h.tile_updates, [(2, h.edits.len(), [0.; 3])]);
}

#[test]
fn a_projectile_without_an_arc_still_moves_after_resetting_flight_state() {
    let sim_world = &mut crate::World::new();
    let mut h = Mock::default();
    let launch = Launch::Projectile { transform: GeTransformation::IDENTITY, arc: None };
    assert!(!launch.apply(&mut h, crate::ids::UnitHandle::from_raw(2), sim_world));
    assert!(h.shots.events.is_empty());
    assert!(h.edited(crate::ids::UnitHandle::from_raw(2), UnitEdit::FlightTime(0)));
    assert!(h.edited(crate::ids::UnitHandle::from_raw(2), UnitEdit::Velocity(0.)));
    assert_eq!(h.tile_updates, [(2, 4, [0.; 3])]);
}

#[test]
fn a_bomb_drops_pitched_down_by_its_tilt() {
    let sim_world = &mut crate::World::new();
    let mut h = Mock::default();
    let launcher = crate::units::player_upgrades::Launcher { speed: Some(4.), pitch: -0.25, unit_type: 0 };
    let launch = Launch::Bomb(LaunchSnapshot { transform: GeTransformation::IDENTITY, launcher });
    assert!(launch.apply(&mut h, crate::ids::UnitHandle::from_raw(2), sim_world));
    let pitch = h.orientation(crate::ids::UnitHandle::from_raw(2)).pitch;
    assert_eq!(pitch, um_arccos(-0.0) - HALF_PI - 0.25);
    assert!(h.edited(crate::ids::UnitHandle::from_raw(2), UnitEdit::Velocity(um_cos(pitch) * 4.)));
}

#[test]
fn a_missile_waits_its_launch_delay() {
    let sim_world = &mut crate::World::new();
    let mut h = Mock::default();
    let launch =
        Launch::Missile(LaunchSnapshot { transform: GeTransformation::IDENTITY, launcher: Default::default() });
    assert!(launch.apply(&mut h, crate::ids::UnitHandle::from_raw(2), sim_world));
    assert!(h.edited(crate::ids::UnitHandle::from_raw(2), UnitEdit::LaunchTimers));
    assert_eq!(h.edits, [(h.log.len(), 2, UnitEdit::LaunchTimers), (h.log.len(), 2, UnitEdit::Velocity(0.))]);
    assert_eq!(h.tile_updates, [(2, 0, [0.; 3])]);
}

#[test]
fn dead_projectiles_suppress_both_effects_but_still_ones_keep_the_ripple_step() {
    let sim_world = &mut crate::World::new();
    let world = crate::World::new();
    let mut unit = crate::world::Unit::new(true);
    let mut class = crate::world::UnitClass::new();
    unit.unit.mHitPoints = 0;
    assert!(ProjectileEffects::read(&world, &unit, &class).is_none());
    unit.unit.mHitPoints = 1;
    unit.complex.mVelocity = 0.5;
    assert!(ProjectileEffects::read(&world, &unit, &class).unwrap().trail.is_none());
    class.links.mTrailEffect = crate::world::graphic_effects::GraphicEffectId::from_handle(1);
    unit.complex.mVelocity = 0.;
    let step = ProjectileEffects::read(&world, &unit, &class).unwrap();
    assert!(step.trail.is_none());
    let mut h = Mock::default();
    step.emit(&mut h, Some(UnitClassHandle::fixture(1)), crate::ids::UnitHandle::from_raw(2), sim_world);
    assert!(h.trail_reads.is_empty());
}

#[test]
fn sas_bomb_blinks_only_a_complex_attack_target_after_the_half_second() {
    use crate::units::kinds::{EE_OBJECT_COMPLEX_UNIT, EE_OBJECT_UNIT};
    use crate::units::uck_kinds::ClassUpdate;
    use crate::world::{GoalKind, Unit, UnitClass};
    let mut world = crate::World::new();
    let id = crate::ids::ClassId::new(1);
    let mut class = UnitClass::new();
    class.fields.mCategory = EEUnitCategory::kUnitCategoryBomb;
    class.fields.mUnitType = UNIT_TYPE_BOMB_FOR_SAS_EXPLOSIVE_EXPERT;
    world.unit_classes_mut().insert(id, class);

    let mut victim = Box::new(Unit::new(true));
    victim.rts.mObjectKind.mValue = EE_OBJECT_COMPLEX_UNIT;
    let (key, target) = world.units_mut().insert(victim, false);
    let goal = world.goals_mut().alloc(GOAL_ATTACK_UNIT, false, 0);
    world.goals_mut().get_mut(goal).unwrap().state =
        GoalKind::AttackUnit(crate::combat::goal_attack::EeCombatAttackGoal {
            target: crate::ids::UnitHandle::from_u64(target),
            ..Default::default()
        });
    let mut bomb = Box::new(Unit::new(true));
    bomb.unit.mUnitClass = Some(id);
    bomb.complex.mGoalState = Some(goal);
    let (actor, handle) = world.units_mut().insert(bomb, false);
    let update = |world: &mut crate::World, time| {
        world.units_mut().get_mut(actor).unwrap().complex.mFlightTime = time;
        ClassUpdate::for_unit(world, handle).unwrap();
        world.units().get(key).unwrap().complex.mIsTinted
    };
    assert!(update(&mut world, 1501));
    let red = GeColor { red: 0.9, green: 0., blue: 0.2 };
    assert_eq!(world.units().get(key).unwrap().complex.mColor, red);
    assert!(!update(&mut world, 2500));
    assert_eq!(world.units().get(key).unwrap().complex.mColor, red);
    world.units_mut().get_mut(key).unwrap().rts.mObjectKind.mValue = EE_OBJECT_UNIT;
    assert!(!update(&mut world, 2700));
    world.units_mut().get_mut(key).unwrap().rts.mObjectKind.mValue = EE_OBJECT_COMPLEX_UNIT;
    world.class_mut(id).unwrap().fields.mUnitType = 0;
    assert!(!update(&mut world, 2700));
    world.class_mut(id).unwrap().fields.mUnitType = UNIT_TYPE_BOMB_FOR_SAS_EXPLOSIVE_EXPERT;
    world.goals_mut().get_mut(goal).unwrap().kind = 0;
    assert!(!update(&mut world, 2700));
    world.goals_mut().remove(goal).unwrap();
    assert!(!update(&mut world, 2700));
}

#[test]
fn a_carrier_drops_its_first_bomb() {
    let sim_world = &mut crate::World::new();
    let mut h = Mock::default().with_passengers(2);
    h.shots.drop_target = 30;
    h.shots.cargo = crate::ids::UnitHandle::from_raw(40);
    launch_stored(&mut h, Some(UnitClassHandle::fixture(1)), crate::ids::UnitHandle::from_raw(2), sim_world);
    assert_eq!(h.shots.events, [Event::Unload(crate::ids::UnitHandle::from_raw(40)), Event::Launch(30, 40)]);
    assert_eq!(h.start_actions, [(40, ACTION_ADVANCE)]);
    assert_eq!(h.changed_actions, [40]);
}

#[test]
fn a_unit_on_a_large_targets_footprint_is_on_it() {
    let sim_world = &mut crate::World::new();
    let mut h = Mock::default().with_complex(crate::ids::UnitHandle::from_raw(50)).with_tiles(&[1, 2, 7]);
    h.shots.tiles = vec![7];
    h.shots.size = 2;
    assert!(on_target_tiles(
        &mut h,
        crate::ids::UnitHandle::from_raw(2),
        crate::ids::UnitHandle::from_raw(3),
        sim_world
    ));
    assert_eq!(h.tile_queries.len(), 3);
    let mut h = Mock::default().with_complex(crate::ids::UnitHandle::from_raw(50));
    h.shots.tiles = vec![7, 7];
    h.shots.size = 1;
    assert!(on_target_tiles(
        &mut h,
        crate::ids::UnitHandle::from_raw(2),
        crate::ids::UnitHandle::from_raw(3),
        sim_world
    ));
    assert!(h.tile_queries.is_empty());
    let mut h = Mock::default();
    h.shots.tiles = vec![7, 8];
    assert!(!on_target_tiles(
        &mut h,
        crate::ids::UnitHandle::from_raw(2),
        crate::ids::UnitHandle::from_raw(3),
        sim_world
    ));
}

#[test]
fn missing_launcher_does_not_hide_a_live_units_transform() {
    let mut world = crate::World::new();
    let mut unit = Box::new(crate::world::Unit::new(true));
    unit.physical_model.location.m[0][3] = 18.5;
    let (id, handle) = world.units_mut().insert(unit, true);
    let before = LaunchSnapshot::read(&world, crate::ids::UnitHandle::from_u64(handle));
    let (transform, input) = projectile_input(&world, crate::ids::UnitHandle::from_u64(handle), [0.; 3]);
    assert_eq!(transform, before.transform);
    assert!(input.is_none());
    assert_eq!(before.launcher.speed, None);
    assert_eq!(position(&before.transform)[0], 18.5);
    world.units_mut().remove(id).unwrap();
    let after = LaunchSnapshot::read(&world, crate::ids::UnitHandle::from_u64(handle));
    assert_eq!(after.transform, GeTransformation::IDENTITY);
}

#[test]
fn a_moving_projectile_checks_detail_and_emits_its_linked_trail_once() {
    let sim_world = &mut crate::World::new();
    use crate::world::graphic_effects::EffectRow;
    let world = crate::World::new();
    let effects = &world.shared.graphic_effects;
    effects.replace(vec![Some(EffectRow {
        fields: ee_data::tables::EeDataGraphicEffectFields { mDetailLevel: 2, ..Default::default() },
        object: None,
        linked: [0; 3],
    })]);
    let mut unit = crate::world::Unit::new(true);
    let mut class = crate::world::UnitClass::new();
    unit.unit.mHitPoints = 1;
    unit.complex.mVelocity = -1.;
    class.links.mTrailEffect = effects.id(0);
    let mut h = Mock::default();
    effects.set_detail(1);
    ProjectileEffects::read(&world, &unit, &class).unwrap().emit(
        &mut h,
        Some(UnitClassHandle::fixture(1)),
        crate::ids::UnitHandle::from_raw(2),
        sim_world,
    );
    assert!(h.trail_reads.is_empty());
    let step = ProjectileEffects::read(&world, &unit, &class).unwrap();
    effects.set_detail(2);
    step.emit(&mut h, Some(UnitClassHandle::fixture(1)), crate::ids::UnitHandle::from_raw(2), sim_world);
    assert_eq!(h.trail_reads, [2]);
    assert_eq!(h.trail_emissions, [(1, 2, 0)]);
}

#[test]
fn projectile_uses_its_owners_high_arc_even_without_an_upgrade() {
    let mut world = crate::World::new();
    let class_id = crate::ids::ClassId::new(1);
    let mut class = crate::world::UnitClass::new();
    class.fields.mShootsHigh = true;
    world.unit_classes_mut().insert(class_id, class);
    let mut launcher = Box::new(crate::world::Unit::new(true));
    launcher.unit.mUnitClass = Some(class_id);
    let (owner, _) = world.units_mut().insert(launcher, true);
    let mut shot = Box::new(crate::world::Unit::new(true));
    shot.complex.mOwner = Some(owner);
    shot.complex.mLauncherClass = Some(class_id);
    shot.physical_model.location.m[2][3] = 7.;
    let (_, handle) = world.units_mut().insert(shot, true);
    let (_, input) = projectile_input(&world, crate::ids::UnitHandle::from_u64(handle), [2., 3., 4.]);
    let input = input.unwrap();
    assert_eq!((input.high, input.speed, input.from_z, input.to_z), (1, 0., 7., 4.));
}

#[test]
fn dispatch_uses_the_supplied_class_even_when_the_unit_has_no_launcher() {
    let sim_world = &mut crate::World::new();
    use crate::world::{Unit, UnitClass};
    let mut world = crate::World::new();
    let (_, unit) = world.units_mut().insert(Box::new(Unit::new(true)), true);
    let mut plan = |category| {
        let mut class = UnitClass::new();
        class.fields.mCategory = category;
        let dispatch = world.unit_classes_mut().insert(crate::ids::ClassId::new(category as u16), class);
        Launch::read(&world, Some(dispatch), crate::ids::UnitHandle::from_u64(unit), [1.; 3])
    };
    assert!(matches!(plan(EEUnitCategory::kUnitCategoryBomb), Some(Launch::Bomb(_))));
    assert!(matches!(plan(EEUnitCategory::kUnitCategoryMissile), Some(Launch::Missile(_))));
    assert!(matches!(plan(EEUnitCategory::kUnitCategoryTorpedo), Some(Launch::Missile(_))));
    let mut h = Mock::default();
    assert!(!plan(EEUnitCategory::kUnitCategoryProjectile).unwrap().apply(
        &mut h,
        crate::ids::UnitHandle::from_u64(unit),
        sim_world
    ));
    assert!(h.edited(crate::ids::UnitHandle::from_u64(unit), UnitEdit::Velocity(0.)));
    assert!(plan(EEUnitCategory::kUnitCategoryResource).is_none());
}

#[test]
fn flight_contact_speed_and_hold_use_the_current_model_and_class() {
    use crate::ids::ClassId;
    use crate::world::{Unit, UnitClass, UnitClassUpgrade};
    let mut world = crate::World::new();
    let id = ClassId::new(7);
    let mut class = UnitClass::new();
    class.fields.mUnitType = UNIT_TYPE_CP_ICBM;
    world.unit_classes_mut().insert(id, class);
    let mut stats = UnitClassUpgrade::new(Some(id));
    stats.fields.mMaxVelocity = 1.25;
    let mut row = Box::new(Unit::new(true));
    row.unit.mUnitClass = Some(id);
    row.unit.mStats = Some(world.register_upgrade(stats));
    row.physical_model.location.m[1][3] = 3.25;
    let (key, unit) = world.units_mut().insert(row, false);
    assert!(initialize_flight_in(&mut world, crate::ids::UnitHandle::from_u64(unit), false));
    assert_eq!(world.units().get(key).unwrap().complex.mVelocity, 1.25);
    assert!(!initialize_flight_in(&mut world, crate::ids::UnitHandle::from_u64(unit), true));
    let fields = &world.units().get(key).unwrap().complex;
    assert_eq!((fields.mInitialContactLocation.y, fields.mVelocity), (3.25, 0.0));
}
