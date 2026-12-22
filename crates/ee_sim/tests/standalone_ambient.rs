//! Script definitions are supplied independently to each simulation.
use ee_sim::{
    ids::{ActionHandle, ClassId, PlayerId, SavedUnitId},
    unit_ids::{EEUnitActionID, EEUnitCategory},
    units::{
        kinds::EE_OBJECT_COMPLEX_UNIT, player_objects::UnitPtrHandle, script, step::rot_countdown,
        tick_driver::offline::UnitArchive,
    },
    world::{Player, Unit, UnitClass},
    World,
};

const ROT: u32 = EEUnitActionID::kActionUnitRotting as u32;
const IDLE: u32 = EEUnitActionID::kActionIdle as u32;
const CLASS: ClassId = ClassId::new(4);
const ID: SavedUnitId = SavedUnitId::new(0x0100_0065);

fn definitions(name: &[u8], kind: u32, trigger: bool) -> World {
    definitions_after(9, name, kind, trigger)
}

/// Two worlds number their records alike, so a destination leaves out the first serials: a handle of the source is then
/// foreign to it.
fn definitions_after(serial: u32, name: &[u8], kind: u32, trigger: bool) -> World {
    let mut world = World::new();
    world.skip_handles(serial);
    let mut player = Box::new(Player::new());
    player.rts.mPlayerID = 1;
    world.set_player(PlayerId::new(1).unwrap(), player);
    let mut script = Box::<script::Script>::default();
    let mut action = Box::new(script::Action::new(kind));
    if trigger {
        action.triggers.push(Default::default());
    }
    script.actions.insert(kind as i32, action);
    let mut class = UnitClass::new();
    class.fields.mCategory = EEUnitCategory::kUnitCategoryAmbient as u32;
    class.links.mAIScript = script.install(&mut world, name);
    world.unit_classes_mut().insert(CLASS, class);
    world
}

fn actor(name: &[u8], kind: u32, remaining: i32) -> World {
    actor_after(0, name, kind, remaining)
}

fn actor_after(serial: u32, name: &[u8], kind: u32, remaining: i32) -> World {
    let mut world = definitions_after(serial, name, kind, false);
    let mut actor = Box::new(Unit::new(true));
    actor.rts.mPlayer = PlayerId::new(1);
    actor.rts.mUnitID = ID.raw();
    actor.rts.mIsValid = true;
    actor.rts.mObjectKind.mValue = EE_OBJECT_COMPLEX_UNIT;
    actor.unit.mUnitClass = Some(CLASS);
    actor.complex.mCommand =
        ActionHandle::from_u64(script::class_action(&world, world.class(CLASS).unwrap(), kind as i32));
    actor.complex.mRottingAwayTime = remaining;
    let (key, handle) = world.units_mut().insert(actor, false);
    world.units_mut().get_mut(key).unwrap().unit.mComplexUnit = Some(key);
    world.units_mut().register_saved_id(ID, key);
    let player = world.player_mut(PlayerId::new(1).unwrap()).unwrap();
    player.rts.mUnitCount = 1;
    player.objects.mFirstUnit = UnitPtrHandle::from_raw(handle as usize);
    player.objects.mLastUnit = player.objects.mFirstUnit;
    player.buckets[101].first = handle as usize;
    player.buckets[101].count = 1;
    world
}

#[test]
fn ambient_actions_rebind_by_class_script_with_exact_decay_time() {
    for (kind, time) in [(ROT, 40_000), (ROT, 0), (IDLE, 0)] {
        let source = actor(b"ambient", kind, time);
        let bytes = UnitArchive::capture(&source).unwrap().encode().unwrap();
        let archive = UnitArchive::decode(&bytes).unwrap();
        let mut destination = definitions(b"ambient", kind, false);
        archive.install(&mut destination).unwrap();
        let command = destination.units().get_by_saved(ID).unwrap().complex.mCommand;
        assert_ne!(command, source.units().get_by_saved(ID).unwrap().complex.mCommand);
        assert_eq!(script::registered_command(&destination, command), Some(kind));
        let key = destination.units().id_by_saved(ID).unwrap();
        destination.units_mut().get_mut(key).unwrap().complex.mRottingAwayTime = 0;
        archive.restore(&mut destination).unwrap();
        let restored = destination.units().get(key).unwrap().complex.mRottingAwayTime;
        assert_eq!(restored, time);
        if kind == ROT {
            assert_eq!(rot_countdown(i64::from(restored), 1000), i64::from((time - 1000).max(0)));
        }
        assert_eq!(UnitArchive::capture(&destination).unwrap().encode().unwrap(), bytes);
    }
}

#[test]
fn changed_script_missing_commands_and_invalid_clocks_fail_before_install() {
    let source = actor(b"ambient", ROT, 40_000);
    let archive = UnitArchive::capture(&source).unwrap();
    for mut world in [
        definitions(b"different", ROT, false),
        definitions(b"ambient", IDLE, false),
        definitions(b"ambient", ROT, true),
    ] {
        assert!(archive.install(&mut world).is_err());
        assert!(world.units().is_empty());
    }
    let mut other = actor_after(9, b"other", ROT, 9);
    assert!(archive.restore(&mut other).is_err());
    assert_eq!(other.units().get_by_saved(ID).unwrap().complex.mRottingAwayTime, 9);
    let key = other.units().id_by_saved(ID).unwrap();
    other.units_mut().get_mut(key).unwrap().complex.mCommand =
        source.units().get_by_saved(ID).unwrap().complex.mCommand;
    assert!(UnitArchive::capture(&other).is_err());
    assert!(UnitArchive::capture(&actor(b"ambient", IDLE, 50)).is_err());
    let mut bytes = archive.encode().unwrap();
    let n = bytes.len();
    bytes[n - 4..].copy_from_slice(&(-1i32).to_le_bytes());
    assert!(UnitArchive::decode(&bytes).is_err());
}

#[test]
fn linked_class_commands_rebind_pose_and_reject_changed_branches() {
    use ee_sim::units::{
        group::{EE_MOVEMENT_AIR, EE_MOVEMENT_LAND, EE_MOVEMENT_SEA},
        pm::Kind,
    };
    use EEUnitActionID::*;
    use EEUnitCategory::*;

    for (category, domain, model, action) in [
        (kUnitCategoryAmbient, 0, None, kActionIdle),
        (kUnitCategoryAirAnimal, EE_MOVEMENT_AIR, Some(Kind::AirAnimal), kActionFly),
        (kUnitCategoryAirAnimal, EE_MOVEMENT_AIR, Some(Kind::AirAnimal), kActionContinueToFly),
        (kUnitCategoryAirAnimal, EE_MOVEMENT_AIR, Some(Kind::AirAnimal), kActionCircle),
        (kUnitCategoryBuilding, 0, Some(Kind::Building), kActionIdle),
        (kUnitCategoryGate, 0, Some(Kind::Building), kActionClosed),
        (kUnitCategoryGate, 0, Some(Kind::Building), kActionOpen),
        (kUnitCategoryGate, 0, Some(Kind::Building), kActionOpening),
        (kUnitCategoryGate, 0, Some(Kind::Building), kActionClosing),
        (kUnitCategoryLandPriest, EE_MOVEMENT_LAND, Some(Kind::Land), kActionIdle),
        (kUnitCategoryNavalCitizen, EE_MOVEMENT_SEA, Some(Kind::Naval), kActionAdvance),
        (kUnitCategoryLand, EE_MOVEMENT_LAND, Some(Kind::Land), kActionUnitRotting),
        (kUnitCategoryLand, EE_MOVEMENT_LAND, Some(Kind::Land), kActionShouldIReturnToInitialContactLocation),
        (kUnitCategoryProjectile, 0, Some(Kind::Projectile), kActionAdvance),
    ] {
        let kind = action as u32;
        let configure = |world: &mut World, condition: i64| {
            let mut commands = Box::<script::Script>::default();
            let mut current = script::Action::new(kind);
            current.triggers.push(script::Trigger {
                conditions: vec![condition],
                any_of: true,
                true_id: IDLE as i32,
                ..Default::default()
            });
            commands.actions.insert(kind as i32, Box::new(current));
            script::link(&mut commands);
            let script = commands.install(world, b"linked");
            let class = world.class_mut(CLASS).unwrap();
            class.fields.mIsComplex = 1;
            class.fields.mCategory = category as u32;
            class.fields.mDomains = domain;
            class.links.mAIScript = script;
            if let Some(model) = model {
                class.links.mPhysicsModel = Some(model);
            }
        };
        let mut source = actor(b"placeholder", kind, if kind == ROT { 32_808 } else { 0 });
        configure(&mut source, 17);
        let command = script::class_action(&source, source.class(CLASS).unwrap(), kind as i32);
        let key = source.units().id_by_saved(ID).unwrap();
        let cx = &mut source.units_mut().get_mut(key).unwrap().complex;
        cx.mCommand = ActionHandle::from_u64(command);
        if kind == kActionShouldIReturnToInitialContactLocation as u32 {
            cx.mInitialContactLocation.x = 32.5;
            cx.mInitialContactHeading = 1.25;
            cx.mAngularVelocity.yaw = 0.5;
        }
        if model.is_some() {
            cx.mIsCitizen = category as u32 == kUnitCategoryNavalCitizen as u32;
            cx.mCollisionRadius = 0.25;
            cx.mAnimationTime = 875;
            cx.mUnitVariables = vec![0, 10, 2];
        }

        let bytes = UnitArchive::capture(&source).unwrap().encode().unwrap();
        let archive = UnitArchive::decode(&bytes).unwrap();
        let mut destination = definitions(b"placeholder", kind, false);
        configure(&mut destination, 17);
        archive.install(&mut destination).unwrap();
        let rebound = destination.units().get_by_saved(ID).unwrap().complex.mCommand;
        assert_eq!(script::registered_command(&destination, rebound), Some(kind));
        assert_ne!(rebound, ActionHandle::from_u64(command));
        assert_eq!(UnitArchive::capture(&destination).unwrap().encode().unwrap(), bytes);

        let mut mismatch = definitions(b"placeholder", kind, false);
        configure(&mut mismatch, 18);
        assert!(archive.install(&mut mismatch).is_err());
        assert!(mismatch.units().is_empty());
    }
}

#[test]
fn native_patrol_point_keeps_idle_command_and_complex_pose_without_physics() {
    use ee_sim::units::select::EE_UNIT_TYPE_PATH_POINT;
    let configure = |world: &mut World| {
        let class = world.class_mut(CLASS).unwrap();
        class.fields.mUnitType = EE_UNIT_TYPE_PATH_POINT as u32;
        class.fields.mIsComplex = 0;
    };
    let mut source = actor(b"patrol", IDLE, 0);
    configure(&mut source);
    let key = source.units().id_by_saved(ID).unwrap();
    let cx = &mut source.units_mut().get_mut(key).unwrap().complex;
    cx.mInitialContactHeading = 0.875;
    cx.mInitialContactLocation.x = 15.;
    cx.mCurrentPhysicsAction = 3;
    cx.mCollisionRadius = 0.25;
    cx.mAnimation = 2;
    cx.mUnitVariables = vec![0; 3];
    cx.mExitingUnitID = -1;
    cx.mF220 = 0.125;
    cx.mColor = ee_base::math::types::GeColor { red: 1., green: 1., blue: 1. };
    let bytes = UnitArchive::capture(&source).unwrap().encode().unwrap();
    let archive = UnitArchive::decode(&bytes).unwrap();
    let mut dest = definitions(b"patrol", IDLE, false);
    configure(&mut dest);
    archive.install(&mut dest).unwrap();
    let restored = &dest.units().get_by_saved(ID).unwrap().complex;
    assert_eq!(restored.mInitialContactHeading, 0.875);
    assert_eq!(script::registered_command(&dest, restored.mCommand), Some(IDLE));
    assert_eq!(UnitArchive::capture(&dest).unwrap().encode().unwrap(), bytes);

    let mut mismatch = definitions(b"patrol", IDLE, true);
    configure(&mut mismatch);
    assert!(archive.install(&mut mismatch).is_err());
    assert!(mismatch.units().is_empty());
}

#[test]
fn impacted_projectile_rebinds_its_unit_rotting_countdown() {
    use ee_sim::units::pm;
    fn projectile(mut world: World) -> World {
        let shot = world.class_mut(CLASS).unwrap();
        shot.fields.mCategory = EEUnitCategory::kUnitCategoryProjectile as u32;
        shot.fields.mUnitType = 98;
        shot.fields.mIsComplex = 1;
        shot.fields.mIsProjectile = true;
        shot.links.mPhysicsModel = Some(pm::Kind::Projectile);
        world
    }

    let source = projectile(actor(b"arrow", ROT, 4916));
    let bytes = UnitArchive::capture(&source).unwrap().encode().unwrap();
    let mut target = projectile(definitions(b"arrow", ROT, false));
    UnitArchive::decode(&bytes).unwrap().install(&mut target).unwrap();
    let restored = &target.units().get_by_saved(ID).unwrap().complex;
    assert_eq!(restored.mRottingAwayTime, 4916);
    assert_eq!(script::registered_command(&target, restored.mCommand), Some(ROT));
    assert_ne!(restored.mCommand, source.units().get_by_saved(ID).unwrap().complex.mCommand);
    assert_eq!(UnitArchive::capture(&target).unwrap().encode().unwrap(), bytes);
    let invalid = projectile(actor(b"arrow", EEUnitActionID::kActionResourcesRotting as u32, 1000));
    assert!(UnitArchive::capture(&invalid).is_err());
}
