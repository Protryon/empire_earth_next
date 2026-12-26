//! Script definitions are supplied independently to each simulation.
use ee_data::known;
use ee_sim::unit_ids::Domains;
use ee_sim::{
    ids::{ClassId, PlayerId, SavedUnitId},
    unit_ids::{EEUnitActionID, EEUnitCategory, EEUnitTriggerID},
    units::{kinds::ObjectKind, script, step::rot_countdown, tick_driver::offline::UnitArchive},
    world::{Player, Unit, UnitClass},
    World,
};

const CLASS: ClassId = ClassId::new(4);
const ID: SavedUnitId = SavedUnitId::new(0x0100_0065);

fn definitions(name: &[u8], kind: EEUnitActionID, trigger: bool) -> World {
    definitions_after(9, name, kind, trigger)
}

/// Two worlds number their records alike, so a destination leaves out the first serials: a handle of the source is then
/// foreign to it.
fn definitions_after(serial: u32, name: &[u8], kind: EEUnitActionID, trigger: bool) -> World {
    let mut world = World::new();
    world.skip_handles(serial);
    let mut player = Box::new(Player::new());
    player.rts.player_id = PlayerId::new(1).unwrap();
    world.set_player(PlayerId::new(1).unwrap(), player);
    let mut script = Box::<script::Script>::default();
    let mut action = Box::new(script::Action::new(kind));
    if trigger {
        action.push_trigger(Default::default());
    }
    script.actions.insert(kind, action);
    let mut class = UnitClass::new();
    class.fields.category = EEUnitCategory::kUnitCategoryAmbient;
    class.links.ai_script = Some(script.install(&mut world, name));
    world.unit_classes_mut().insert(CLASS, class);
    world
}

fn actor(name: &[u8], kind: EEUnitActionID, remaining: i32) -> World {
    actor_after(0, name, kind, remaining)
}

fn actor_after(serial: u32, name: &[u8], kind: EEUnitActionID, remaining: i32) -> World {
    let mut world = definitions_after(serial, name, kind, false);
    let mut actor = Box::new(Unit::new(true));
    actor.rts.player = PlayerId::new(1);
    actor.rts.unit_id = ID.raw();
    actor.rts.is_valid = true;
    actor.rts.object_kind = ObjectKind::ComplexUnit;
    actor.unit.unit_class = Some(CLASS);
    actor.complex.command = script::class_action(&world, world.class(CLASS).unwrap(), kind);
    actor.complex.rotting_away_time = remaining;
    let (key, handle) = world.units_mut().insert(actor, false);
    world.units_mut().get_mut(key).unwrap().unit.complex_unit = Some(key);
    world.units_mut().register_saved_id(ID, key);
    let player = world.player_mut(PlayerId::new(1).unwrap()).unwrap();
    player.rts.unit_count = 1;
    player.objects.first_unit = Some(handle);
    player.objects.last_unit = player.objects.first_unit;
    player.buckets[101].first = Some(handle);
    player.buckets[101].count = 1;
    world
}

#[test]
fn ambient_actions_rebind_by_class_script_with_exact_decay_time() {
    for (kind, time) in [
        (EEUnitActionID::kActionUnitRotting, 40_000),
        (EEUnitActionID::kActionUnitRotting, 0),
        (EEUnitActionID::kActionIdle, 0),
    ] {
        let source = actor(b"ambient", kind, time);
        let bytes = UnitArchive::capture(&source).unwrap().encode().unwrap();
        let archive = UnitArchive::decode(&bytes).unwrap();
        let mut destination = definitions(b"ambient", kind, false);
        archive.install(&mut destination).unwrap();
        let command = destination.units().get_by_saved(ID).unwrap().complex.command;
        assert_ne!(command, source.units().get_by_saved(ID).unwrap().complex.command);
        assert_eq!(script::registered_command(&destination, command), Some(kind));
        let key = destination.units().id_by_saved(ID).unwrap();
        destination.units_mut().get_mut(key).unwrap().complex.rotting_away_time = 0;
        archive.restore(&mut destination).unwrap();
        let restored = destination.units().get(key).unwrap().complex.rotting_away_time;
        assert_eq!(restored, time);
        if kind == EEUnitActionID::kActionUnitRotting {
            assert_eq!(rot_countdown(i64::from(restored), 1000), i64::from((time - 1000).max(0)));
        }
        assert_eq!(UnitArchive::capture(&destination).unwrap().encode().unwrap(), bytes);
    }
}

#[test]
fn changed_script_missing_commands_and_invalid_clocks_fail_before_install() {
    let source = actor(b"ambient", EEUnitActionID::kActionUnitRotting, 40_000);
    let archive = UnitArchive::capture(&source).unwrap();
    for mut world in [
        definitions(b"different", EEUnitActionID::kActionUnitRotting, false),
        definitions(b"ambient", EEUnitActionID::kActionIdle, false),
        definitions(b"ambient", EEUnitActionID::kActionUnitRotting, true),
    ] {
        assert!(archive.install(&mut world).is_err());
        assert!(world.units().is_empty());
    }
    let mut other = actor_after(9, b"other", EEUnitActionID::kActionUnitRotting, 9);
    assert!(archive.restore(&mut other).is_err());
    assert_eq!(other.units().get_by_saved(ID).unwrap().complex.rotting_away_time, 9);
    let key = other.units().id_by_saved(ID).unwrap();
    other.units_mut().get_mut(key).unwrap().complex.command = source.units().get_by_saved(ID).unwrap().complex.command;
    assert!(UnitArchive::capture(&other).is_err());
    assert!(UnitArchive::capture(&actor(b"ambient", EEUnitActionID::kActionIdle, 50)).is_err());
    let mut bytes = archive.encode().unwrap();
    let n = bytes.len();
    bytes[n - 4..].copy_from_slice(&(-1i32).to_le_bytes());
    assert!(UnitArchive::decode(&bytes).is_err());
}

#[test]
fn linked_class_commands_rebind_pose_and_reject_changed_branches() {
    use ee_sim::units::pm::Kind;
    use EEUnitActionID::*;
    use EEUnitCategory::*;

    for (category, domain, model, action) in [
        (kUnitCategoryAmbient, Domains::NONE, None, kActionIdle),
        (kUnitCategoryAirAnimal, Domains::AIR, Some(Kind::AirAnimal), kActionFly),
        (kUnitCategoryAirAnimal, Domains::AIR, Some(Kind::AirAnimal), kActionContinueToFly),
        (kUnitCategoryAirAnimal, Domains::AIR, Some(Kind::AirAnimal), kActionCircle),
        (kUnitCategoryBuilding, Domains::NONE, Some(Kind::Building), kActionIdle),
        (kUnitCategoryGate, Domains::NONE, Some(Kind::Building), kActionClosed),
        (kUnitCategoryGate, Domains::NONE, Some(Kind::Building), kActionOpen),
        (kUnitCategoryGate, Domains::NONE, Some(Kind::Building), kActionOpening),
        (kUnitCategoryGate, Domains::NONE, Some(Kind::Building), kActionClosing),
        (kUnitCategoryLandPriest, Domains::LAND, Some(Kind::Land), kActionIdle),
        (kUnitCategoryNavalCitizen, Domains::SEA, Some(Kind::Naval), kActionAdvance),
        (kUnitCategoryLand, Domains::LAND, Some(Kind::Land), kActionUnitRotting),
        (kUnitCategoryLand, Domains::LAND, Some(Kind::Land), kActionShouldIReturnToInitialContactLocation),
        (kUnitCategoryLandCitizen, Domains::LAND, Some(Kind::Land), kActionShouldIReturnToInitialContactLocation),
        (kUnitCategoryProjectile, Domains::NONE, Some(Kind::Projectile), kActionAdvance),
        (kUnitCategoryProjectile, Domains::NONE, Some(Kind::Projectile), kActionDying),
        (kUnitCategoryProjectile, Domains::NONE, Some(Kind::Projectile), kActionResourcesRotting),
        (kUnitCategoryNavalCitizen, Domains::SEA, Some(Kind::Naval), kActionDying),
        (kUnitCategoryNavalCitizen, Domains::SEA, Some(Kind::Naval), kActionUnitRotting),
    ] {
        let kind = action;
        let configure = |world: &mut World, condition: EEUnitTriggerID| {
            let mut commands = Box::<script::Script>::default();
            let mut current = script::Action::new(kind);
            current.push_trigger(script::Trigger {
                conditions: vec![condition],
                any_of: true,
                true_id: EEUnitActionID::kActionIdle,
                ..Default::default()
            });
            commands.actions.insert(kind, Box::new(current));
            script::link(&mut commands);
            let script = commands.install(world, b"linked");
            let class = world.class_mut(CLASS).unwrap();
            class.fields.is_complex = 1;
            class.fields.category = category;
            class.fields.domains = domain;
            class.links.ai_script = Some(script);
            if let Some(model) = model {
                class.links.physics_model = Some(model);
            }
        };
        let mut source =
            actor(b"placeholder", kind, if kind == EEUnitActionID::kActionUnitRotting { 32_808 } else { 0 });
        configure(&mut source, EEUnitTriggerID::kTriggerAlwaysTrue);
        let command = script::class_action(&source, source.class(CLASS).unwrap(), kind);
        let key = source.units().id_by_saved(ID).unwrap();
        let cx = &mut source.units_mut().get_mut(key).unwrap().complex;
        cx.command = command;
        if kind == kActionShouldIReturnToInitialContactLocation {
            cx.initial_contact_location.x = 32.5;
            cx.initial_contact_heading = 1.25;
            cx.angular_velocity.yaw = 0.5;
        }
        if model.is_some() {
            cx.is_citizen = matches!(category, kUnitCategoryNavalCitizen | kUnitCategoryLandCitizen);
            cx.collision_radius = 0.25;
            cx.animation_time = 875;
            cx.unit_variables = vec![0, 10, 2];
        }

        let bytes = UnitArchive::capture(&source).unwrap().encode().unwrap();
        let archive = UnitArchive::decode(&bytes).unwrap();
        let mut destination = definitions(b"placeholder", kind, false);
        configure(&mut destination, EEUnitTriggerID::kTriggerAlwaysTrue);
        archive.install(&mut destination).unwrap();
        let state = &destination.units().get_by_saved(ID).unwrap().complex;
        if kind == kActionUnitRotting {
            assert_eq!(state.rotting_away_time, 32_808);
        }
        let rebound = state.command;
        assert_eq!(script::registered_command(&destination, rebound), Some(kind));
        assert_ne!(rebound, command);
        assert_eq!(UnitArchive::capture(&destination).unwrap().encode().unwrap(), bytes);

        let mut mismatch = definitions(b"placeholder", kind, false);
        configure(&mut mismatch, EEUnitTriggerID::kTriggerUnitHasGoal);
        assert!(archive.install(&mut mismatch).is_err());
        assert!(mismatch.units().is_empty());
    }
}

#[test]
fn native_patrol_point_keeps_idle_command_and_complex_pose_without_physics() {
    let configure = |world: &mut World| {
        let class = world.class_mut(CLASS).unwrap();
        class.fields.unit_type = known::unit::PATHPOINT;
        class.fields.is_complex = 0;
    };
    let mut source = actor(b"patrol", EEUnitActionID::kActionIdle, 0);
    configure(&mut source);
    let key = source.units().id_by_saved(ID).unwrap();
    let cx = &mut source.units_mut().get_mut(key).unwrap().complex;
    cx.initial_contact_heading = 0.875;
    cx.initial_contact_location.x = 15.;
    cx.current_physics_action = 3;
    cx.collision_radius = 0.25;
    cx.animation = 2;
    cx.unit_variables = vec![0; 3];
    cx.exiting_unit_id = -1;
    cx.f220 = 0.125;
    cx.color = ee_base::math::types::GeColor { red: 1., green: 1., blue: 1. };
    let bytes = UnitArchive::capture(&source).unwrap().encode().unwrap();
    let archive = UnitArchive::decode(&bytes).unwrap();
    let mut dest = definitions(b"patrol", EEUnitActionID::kActionIdle, false);
    configure(&mut dest);
    archive.install(&mut dest).unwrap();
    let restored = &dest.units().get_by_saved(ID).unwrap().complex;
    assert_eq!(restored.initial_contact_heading, 0.875);
    assert_eq!(script::registered_command(&dest, restored.command), Some(EEUnitActionID::kActionIdle));
    assert_eq!(UnitArchive::capture(&dest).unwrap().encode().unwrap(), bytes);

    let mut mismatch = definitions(b"patrol", EEUnitActionID::kActionIdle, true);
    configure(&mut mismatch);
    assert!(archive.install(&mut mismatch).is_err());
    assert!(mismatch.units().is_empty());
}

#[test]
fn impacted_projectile_rebinds_its_unit_rotting_countdown() {
    use ee_sim::units::pm;
    fn projectile(mut world: World) -> World {
        let shot = world.class_mut(CLASS).unwrap();
        shot.fields.category = EEUnitCategory::kUnitCategoryProjectile;
        shot.fields.unit_type = ClassId::new(98);
        shot.fields.is_complex = 1;
        shot.fields.is_projectile = true;
        shot.links.physics_model = Some(pm::Kind::Projectile);
        world
    }

    let source = projectile(actor(b"arrow", EEUnitActionID::kActionUnitRotting, 4916));
    let bytes = UnitArchive::capture(&source).unwrap().encode().unwrap();
    let mut target = projectile(definitions(b"arrow", EEUnitActionID::kActionUnitRotting, false));
    UnitArchive::decode(&bytes).unwrap().install(&mut target).unwrap();
    let restored = &target.units().get_by_saved(ID).unwrap().complex;
    assert_eq!(restored.rotting_away_time, 4916);
    assert_eq!(script::registered_command(&target, restored.command), Some(EEUnitActionID::kActionUnitRotting));
    assert_ne!(restored.command, source.units().get_by_saved(ID).unwrap().complex.command);
    assert_eq!(UnitArchive::capture(&target).unwrap().encode().unwrap(), bytes);
    let invalid = projectile(actor(b"arrow", EEUnitActionID::kActionResourcesRotting, 4001));
    assert!(UnitArchive::capture(&invalid).is_err());
    let invalid = projectile(actor(b"arrow", EEUnitActionID::kActionHealUnit, 0));
    assert!(UnitArchive::capture(&invalid).is_err());
}
