use super::*;
use crate::units::uc_mock::Mock;
use crate::units::ucs_shots::fixture::Event;

fn shot(category: EEUnitCategory, height: f32) -> (crate::World, Option<UnitClassHandle>, u64) {
    use crate::world::{Map, Unit, UnitClass};
    let mut world = crate::World::new();
    let mut map = Box::new(Map::new(1.));
    map.rts.mSize = 1;
    map.reserve_tiles(1);
    map.reset_grid(1);
    let (index, _) = map.take_next_tile(1.).unwrap();
    map.set_grid_slot(0, 0, Some(index));
    world.install_map(map);
    let mut kind = UnitClass::new();
    kind.fields.mCategory = category;
    let class = world.unit_classes_mut().insert(crate::ids::ClassId::new(1), kind);
    let mut u = Box::new(Unit::new(true));
    u.rts.mObjectKind.mValue = crate::units::kinds::EE_OBJECT_COMPLEX_UNIT;
    u.rts.mTile = Some(crate::ids::TilePos::new(0, 0));
    u.complex.mFlightTime = 2000;
    u.complex.mProjectileStart.z = 10.;
    u.physical_model.location.m[0][3] = 4.5;
    u.physical_model.location.m[1][3] = 5.5;
    u.physical_model.location.m[2][3] = height;
    let (_, unit) = world.units_mut().insert(u, true);
    (world, Some(class), unit)
}

#[test]
fn a_projectile_above_the_ground_has_not_hit() {
    let sim_world = &mut crate::World::new();
    let (world, class, unit) = shot(EEUnitCategory::kUnitCategoryProjectile, 3.);
    let Some(ImpactPhase::Ready(result)) =
        ImpactRequest::start(&world, class, crate::ids::UnitHandle::from_u64(unit), false)
    else {
        panic!()
    };
    assert_eq!(result.input.tile_height, 1.);
    let mut h = Mock::default();
    assert!(!result.apply(&mut h, sim_world));
    assert_eq!(h.shots.events, [Event::Capture(false)]);
}

#[test]
fn a_projectile_on_the_ground_attacks_after_capture() {
    let sim_world = &mut crate::World::new();
    let (world, class, unit) = shot(EEUnitCategory::kUnitCategoryProjectile, 0.5);
    let Some(ImpactPhase::Ready(result)) =
        ImpactRequest::start(&world, class, crate::ids::UnitHandle::from_u64(unit), false)
    else {
        panic!()
    };
    let mut h = Mock::default();
    assert!(result.apply(&mut h, sim_world));
    assert_eq!(h.shots.events, [Event::Capture(false), Event::Attack([4.5, 5.5, 1.])]);
}

#[test]
fn water_tests_capture_cbwi_and_skip_torpedoes() {
    let sim_world = &mut crate::World::new();
    for category in [
        EEUnitCategory::kUnitCategoryProjectile,
        EEUnitCategory::kUnitCategoryBomb,
        EEUnitCategory::kUnitCategoryMissile,
    ] {
        let (world, class, unit) = shot(category, 1.);
        let Some(ImpactPhase::Ready(result)) =
            ImpactRequest::start(&world, class, crate::ids::UnitHandle::from_u64(unit), true)
        else {
            panic!()
        };
        assert_eq!(result.input.bomb, i32::from(category == EEUnitCategory::kUnitCategoryBomb));
        assert_eq!(result.input.flight_time, if category == EEUnitCategory::kUnitCategoryMissile { 0 } else { 2000 });
        let mut h = Mock::default();
        assert!(!result.apply(&mut h, sim_world));
        assert_eq!(h.shots.events, [Event::Capture(true)]);
    }
    let (world, class, unit) = shot(EEUnitCategory::kUnitCategoryTorpedo, 1.);
    assert!(ImpactRequest::start(&world, class, crate::ids::UnitHandle::from_u64(unit), true).is_none());
}

#[test]
fn only_a_missile_with_an_eligible_goal_yields_for_location() {
    use crate::unit_ids::EEUnitGoalKind;
    let (mut world, class, unit) = shot(EEUnitCategory::kUnitCategoryMissile, 3.);
    let Some(ImpactPhase::Ready(result)) =
        ImpactRequest::start(&world, class, crate::ids::UnitHandle::from_u64(unit), false)
    else {
        panic!()
    };
    assert_eq!(result.output.stage, 0);
    let goal = world.goals_mut().alloc(EEUnitGoalKind::kGoalAttackUnit as u8, false, 0);
    let id = world.units().id_of_handle(unit).unwrap();
    world.units_mut().get_mut(id).unwrap().complex.mGoalState = Some(goal);
    let Some(ImpactPhase::Locate { goal: retained, request }) =
        ImpactRequest::start(&world, class, crate::ids::UnitHandle::from_u64(unit), false)
    else {
        panic!()
    };
    assert_eq!(retained, Some(goal));
    world.units_mut().get_mut(id).unwrap().complex.mFlightTime = 0;
    let result = request.resolve(&world, Some([1., 2., 3.]));
    assert_eq!(result.input.goal_location, [1., 2., 3.]);
    assert_eq!(result.input.flight_time, 2000);
    assert_eq!(result.output.stage, 1);
    let mut base = crate::world::UnitClass::new();
    base.fields.mUnitType = 749;
    let launcher = crate::ids::ClassId::new(2);
    world.unit_classes_mut().insert(launcher, base);
    world.units_mut().get_mut(id).unwrap().complex.mLauncherClass = Some(launcher);
    let Some(ImpactPhase::Ready(result)) =
        ImpactRequest::start(&world, class, crate::ids::UnitHandle::from_u64(unit), false)
    else {
        panic!()
    };
    assert_eq!(result.output.stage, 0);
}

#[test]
fn impact_distinguishes_missing_publication_from_two_off_map_tiles() {
    let mut world = crate::World::new();
    let mut map = Box::new(crate::world::Map::new(1.0));
    map.rts.mSize = 1;
    map.rts.mU19561C = 1;
    map.reserve_tiles(1);
    map.reset_grid(1);
    let (index, _) = map.take_next_tile(0.0).unwrap();
    map.set_grid_slot(0, 0, Some(index));
    world.install_map(map);
    let published = world.map().unwrap().key();
    let mut u = crate::world::Unit::new(false);
    u.complex.mFlightTime = 320;
    u.complex.mProjectileStart.z = 1.25;
    u.rts.mTileX = 0;
    u.rts.mTileY = 0;
    u.rts.mTile = None;
    let (id, handle) = world.units_mut().insert(Box::new(u), true);
    world.set_physics_rate(16, 1.);
    let unpublished = ImpactSite::for_order(&world, crate::ids::UnitHandle::from_u64(handle)).unwrap();
    assert!(!unpublished.same_tile(-1, -1));
    assert_eq!(unpublished.projectile().tile_present, 0);
    world.set_standalone_rate(16, 1.);
    let site = ImpactSite::for_order(&world, crate::ids::UnitHandle::from_u64(handle)).unwrap();
    assert!(site.same_tile(-1, -1));
    assert!(!site.same_tile(0, 0));
    let snapshot = site.projectile();
    assert_eq!((snapshot.tile_present, snapshot.flight_time, snapshot.start_z), (1, 320, 1.25));
    world.units_mut().get_mut(id).unwrap().rts.mTile = Some(crate::ids::TilePos::new(0, 0));
    let site = ImpactSite::new(&world, crate::ids::UnitHandle::from_u64(handle), published).unwrap();
    assert!(site.same_tile(0, 0));
    assert!(!site.same_tile(-1, -1));
    assert!(ImpactSite::new(&world, None, published).is_none());
}

#[test]
fn attack_checks_the_whole_chain_even_when_the_goal_points_to_the_last_piece() {
    use crate::ids::{ClassId, TilePos};
    use crate::world::{GoalKind, Unit, UnitClass};
    let mut world = crate::World::new();
    let mut map = Box::new(crate::world::Map::new(1.0));
    map.rts.mSize = 3;
    map.reserve_tiles(9);
    map.reset_grid(9);
    for x in 0..3 {
        for y in 0..3 {
            let (slot, _) = map.take_next_tile(0.0).unwrap();
            map.set_grid_slot(x, y, Some(slot));
        }
    }
    world.install_map(map);
    for (index, size) in [(1, 2), (2, 1)] {
        let mut c = UnitClass::new();
        c.fields.mTileSize = size;
        c.fields.mIsWall = true;
        world.unit_classes_mut().insert(ClassId::new(index), c);
    }
    let mut front = Box::new(Unit::new(true));
    front.unit.mUnitClass = Some(ClassId::new(1));
    front.rts.mTileX = 0;
    front.rts.mTileY = 0;
    let (front, _) = world.units_mut().insert(front, true);
    let mut tail = Box::new(Unit::new(true));
    tail.unit.mUnitClass = Some(ClassId::new(2));
    tail.complex.mPreviousPart = Some(front);
    tail.rts.mTileX = 2;
    tail.rts.mTileY = 2;
    tail.rts.mTile = Some(TilePos::new(2, 2));
    let (tail, target) = world.units_mut().insert(tail, true);
    world.units_mut().get_mut(tail).unwrap().unit.mComplexUnit = Some(tail);
    world.units_mut().get_mut(front).unwrap().complex.mNextPart = Some(tail);
    let goal = world.goals_mut().alloc(crate::unit_ids::EEUnitGoalKind::kGoalAttackUnit as u8, false, 0);
    world.goals_mut().set_kind_state(
        goal,
        GoalKind::AttackUnit(crate::combat::goal_attack::EeCombatAttackGoal {
            target: crate::ids::UnitHandle::from_u64(target),
            ..Default::default()
        }),
    );
    let mut shot = Box::new(Unit::new(true));
    shot.complex.mGoalState = Some(goal);
    shot.rts.mTileX = 1;
    shot.rts.mTileY = 1;
    shot.rts.mTile = Some(TilePos::new(1, 1));
    let (id, shot) = world.units_mut().insert(shot, true);
    let query = ImpactTarget::read(&world, crate::ids::UnitHandle::from_u64(shot));
    let info = query.summary();
    assert_eq!((info.building, info.tile, info.size, info.unit_tile), (1, [2, 2], 1, [1, 1]));
    assert!(query.contains_projectile());
    world.units_mut().get_mut(id).unwrap().rts.mTile = Some(TilePos::new(2, 0));
    assert!(!ImpactTarget::read(&world, crate::ids::UnitHandle::from_u64(shot)).contains_projectile());
    world.units_mut().get_mut(id).unwrap().rts.mTile = Some(TilePos::new(2, 2));
    assert!(ImpactTarget::read(&world, crate::ids::UnitHandle::from_u64(shot)).contains_projectile());
    world.units_mut().get_mut(id).unwrap().complex.mGoalState = None;
    assert!(!ImpactTarget::read(&world, crate::ids::UnitHandle::from_u64(shot)).contains_projectile());
}
