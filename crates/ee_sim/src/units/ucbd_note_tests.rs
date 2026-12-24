use super::*;
use crate::game_ids::ResourceType;
use crate::ids::{UnitClassHandle, UnitHandle};

#[test]
fn only_the_outermost_note_records_and_a_later_tick_writes_the_record() {
    let notes = CallNotes::default();
    let mut outer = Note::begin(Some(&notes), 1);
    let inner = Note::begin(Some(&notes), 9);
    assert!(outer.is_on() && !inner.is_on());
    assert!(inner.end(&notes, 5).is_none());
    outer.i(2);
    assert!(outer.end(&notes, 5).unwrap().record.is_none());
    let output = Note::begin(Some(&notes), 3).end(&notes, 6).unwrap();
    // the tick 5 record: one call of words 1, 2
    let mut digest = FNV_OFFSET;
    for word in [1u32, 2] {
        for b in 0..4 {
            digest ^= u64::from((word >> (8 * b)) & 0xff);
            digest = digest.wrapping_mul(FNV_PRIME);
        }
    }
    assert_eq!(output.record, Some((5, 1, digest)));
}

#[test]
fn nothing_records_without_the_capture() {
    let note = Note::begin(None, 1);
    assert!(!note.is_on());
    assert!(note.end(&CallNotes::default(), 0).is_none());
}

/// A world of three units (ids 100 + handle), class 7 of type 0x42, a two-waypoint path, a location goal.
struct Notes;

impl NoteWorld for Notes {
    fn unit_id(&self, unit: Option<UnitHandle>) -> u32 {
        100 + UnitHandle::opt_u64(unit) as u32
    }
    fn class_type(&self, class: Option<UnitClassHandle>) -> ClassId {
        if class == Some(UnitClassHandle::fixture(7)) {
            ClassId::new(0x42)
        } else {
            ClassId::new(0)
        }
    }
    fn path(&self, _unit: Option<UnitHandle>) -> Vec<[f32; 5]> {
        vec![[1.0, 2.0, 3.0, 4.0, 5.0], [6.0, 7.0, 8.0, 9.0, 10.0]]
    }
    fn location(&self, _unit: Option<UnitHandle>) -> [f32; 3] {
        [0.5, 1.5, 2.5]
    }
    fn goal(&self, unit: Option<UnitHandle>) -> Option<(Option<EEUnitGoalKind>, Option<[f32; 3]>)> {
        match UnitHandle::opt_u64(unit) {
            1 => Some((Some(EEUnitGoalKind::kGoalLocation), Some([3.0, 4.0, 0.0]))),
            2 => Some((Some(EEUnitGoalKind::kGoalGather), None)),
            _ => None,
        }
    }
    fn home_base(&self, unit: Option<UnitHandle>) -> Option<UnitHandle> {
        UnitHandle::from_u64(UnitHandle::opt_u64(unit) + 1)
    }
    fn resource(&self, _unit: Option<UnitHandle>) -> (i32, ResourceType) {
        (250, ResourceType::FOOD)
    }
}

fn on(kind: u32) -> Note {
    Note::begin(Some(&CallNotes::default()), kind)
}

fn bits(v: f32) -> u32 {
    v.to_bits()
}

#[test]
fn a_note_writes_the_wrappers_words_in_order() {
    let mut n = on(10);
    n.c(&Notes, Some(UnitClassHandle::fixture(7)))
        .u(&Notes, Some(UnitHandle::fixture(2)))
        .u(&Notes, None)
        .c(&Notes, None)
        .i(-3)
        .f(1.5)
        .t([2, -4]);
    assert_eq!(
        n.words(),
        [10, 0x42, 102, (-2i32) as u32, (-2i32) as u32, (-3i32) as u32, bits(1.5), 2, (-4i32) as u32]
    );
    let mut n = on(4);
    n.ts(&[[3, 4], [-1, 5]])
        .ul(&Notes, &[1, 0, 3].map(UnitHandle::from_raw))
        .home(&Notes, Some(UnitHandle::fixture(2)))
        .resource(&Notes, Some(UnitHandle::fixture(1)));
    assert_eq!(n.words(), [4, 2, 3, 4, (-1i32) as u32, 5, 3, 101, (-2i32) as u32, 103, 103, 250, 2]);
}

#[test]
fn a_units_state_is_its_path_location_goal_and_point() {
    let mut n = on(19);
    n.s(&Notes, Some(UnitHandle::fixture(1)));
    let mut want = vec![19, 2];
    want.extend([1.0f32, 2.0, 3.0, 4.0, 5.0, 6.0, 7.0, 8.0, 9.0, 10.0, 0.5, 1.5, 2.5].map(bits));
    want.push(1);
    want.extend([3.0f32, 4.0, 0.0].map(bits));
    assert_eq!(n.words(), want);
    let mut n = on(19);
    n.s(&Notes, Some(UnitHandle::fixture(2)));
    assert_eq!(*n.words().last().unwrap(), 6);
    let mut n = on(19);
    n.s(&Notes, Some(UnitHandle::fixture(3)));
    assert_eq!(*n.words().last().unwrap(), (-1i32) as u32);
    let mut n = on(19);
    n.s(&Notes, None);
    assert_eq!(n.words(), [19, (-2i32) as u32]);
}

#[test]
fn an_off_note_reads_nothing_and_keeps_no_words() {
    let mut n = Note::begin(None, 0);
    n.i(1)
        .c(&Notes, Some(UnitClassHandle::fixture(7)))
        .u(&Notes, Some(UnitHandle::fixture(1)))
        .s(&Notes, Some(UnitHandle::fixture(1)))
        .ts(&[])
        .ul(&Notes, &[UnitHandle::fixture(1)]);
    assert!(n.words().is_empty() && !n.is_on());
}

#[test]
fn a_note_belongs_to_one_world_and_takes_its_step() {
    use crate::app::capture::tests::recorded_on;
    use crate::combat::capture::records;
    let mut first = crate::World::new();
    let mut second = crate::World::new();
    let bytes = recorded_on("class-body", first.shared.recording.clone(), |_| {
        first.publish_clock();
        let pending = Note::of(&first, 1);
        let nested = recorded_on("class-body-nested", second.shared.recording.clone(), |_| {
            second.publish_clock();
            second.install_legacy_physics(crate::units::physics_save::EeUnitsPhysicsSaved {
                num_ticks_done: 55,
                ..second.saved_physics()
            });
            Note::of(&second, 7).commit(&second);
            first.install_legacy_physics(crate::units::physics_save::EeUnitsPhysicsSaved {
                num_ticks_done: 12,
                ..first.saved_physics()
            });
            pending.commit(&first);
        });
        assert!(nested.is_empty());
        first.install_legacy_physics(crate::units::physics_save::EeUnitsPhysicsSaved {
            num_ticks_done: 13,
            ..first.saved_physics()
        });
        Note::of(&first, 2).commit(&first);
    });
    let rows = records(&bytes).unwrap();
    assert_eq!(rows.len(), 1);
    assert_eq!(rows[0].tag, UCBD);
    assert_eq!(&rows[0].payload[..4], &12u32.to_le_bytes());
    assert_eq!(&rows[0].payload[4..8], &1u32.to_le_bytes());
}

#[test]
fn note_words_read_the_live_path_then_observe_removal() {
    let mut world = crate::World::new();
    let mut unit = Box::new(crate::world::Unit::new(true));
    unit.rts.unit_id = 17;
    unit.rts.object_kind.value = crate::units::kinds::EE_OBJECT_COMPLEX_UNIT;
    let mut path = Box::<crate::units::waypoints::EeUnitsWaypoints>::default();
    path.push_back(crate::units::waypoints::EeUnitsWaypoint {
        location: [2.0, 3.0, 4.0],
        distance: 5.0,
        start_distance: 1.0,
    });
    unit.waypoints = Some(path);
    let (id, handle) = world.units_mut().insert(unit, false);
    let mut n = on(19);
    n.u(&world, Some(handle)).s(&world, Some(handle));
    world.units_mut().remove(id).unwrap();
    n.u(&world, Some(handle)).u(&world, None);
    assert_eq!(
        n.words(),
        [19, 17, 1, bits(2.0), bits(3.0), bits(4.0), bits(5.0), bits(1.0), 0, 0, 0, u32::MAX, 0, (-2i32) as u32]
    );
}
