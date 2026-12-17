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
    let mut world = World::new();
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
    let mut world = definitions(name, kind, false);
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
    let mut other = actor(b"other", ROT, 9);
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
