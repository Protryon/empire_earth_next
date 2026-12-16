use super::*;

#[derive(Default)]
struct World {
    stream: Option<NoteStream<64>>,
    tick: u32,
    records: Vec<(u32, u32, u64)>,
}

impl UcbdWorld for World {
    fn ticks(&mut self) -> u32 {
        self.tick
    }
    fn record(&mut self, tick: u32, calls: u32, digest: u64) {
        self.records.push((tick, calls, digest));
    }
    fn counts(&mut self, _tick: u32, _kinds: &[u32; 64]) {}
}

#[test]
fn only_the_outermost_note_records_and_a_later_tick_writes_the_record() {
    let mut w = World { stream: Some(NoteStream::default()), tick: 5, ..Default::default() };
    let mut outer = Note::begin(w.stream.as_ref(), 1);
    let inner = Note::begin(w.stream.as_ref(), 9);
    assert!(outer.is_on() && !inner.is_on());
    inner.end(&mut w);
    outer.i(2);
    outer.end(&mut w);
    assert!(w.records.is_empty());
    w.tick = 6;
    Note::begin(w.stream.as_ref(), 3).end(&mut w);
    // the tick 5 record: one call of words 1, 2
    let mut digest = FNV_OFFSET;
    for word in [1u32, 2] {
        for b in 0..4 {
            digest ^= u64::from((word >> (8 * b)) & 0xff);
            digest = digest.wrapping_mul(FNV_PRIME);
        }
    }
    assert_eq!(w.records.last(), Some(&(5, 1, digest)));
}

#[test]
fn nothing_records_without_the_capture() {
    let mut w = World::default();
    let note = Note::begin(w.stream.as_ref(), 1);
    assert!(!note.is_on());
    note.end(&mut w);
    assert!(w.records.is_empty());
}

/// A world of three units (ids 100 + handle), class 7 of type 0x42, a two-waypoint path, a location goal.
struct Notes;

impl NoteWorld for Notes {
    fn unit_id(&self, unit: u64) -> u32 {
        100 + unit as u32
    }
    fn class_type(&self, class: u64) -> u32 {
        if class == 7 {
            0x42
        } else {
            0
        }
    }
    fn path(&self, _unit: u64) -> Vec<[f32; 5]> {
        vec![[1.0, 2.0, 3.0, 4.0, 5.0], [6.0, 7.0, 8.0, 9.0, 10.0]]
    }
    fn location(&self, _unit: u64) -> [f32; 3] {
        [0.5, 1.5, 2.5]
    }
    fn goal(&self, unit: u64) -> Option<(u8, Option<[f32; 3]>)> {
        match unit {
            1 => Some((1, Some([3.0, 4.0, 0.0]))),
            2 => Some((6, None)),
            _ => None,
        }
    }
    fn home_base(&self, unit: u64) -> u64 {
        unit + 1
    }
    fn resource(&self, _unit: u64) -> (i32, u32) {
        (250, 2)
    }
}

fn on(kind: u32) -> Note {
    Note::begin(Some(&NoteStream::default()), kind)
}

fn bits(v: f32) -> u32 {
    v.to_bits()
}

#[test]
fn a_note_writes_the_wrappers_words_in_order() {
    let mut n = on(10);
    n.c(&Notes, 7).u(&Notes, 2).u(&Notes, 0).c(&Notes, 0).i(-3).f(1.5).t([2, -4]);
    assert_eq!(
        n.words(),
        [10, 0x42, 102, (-2i32) as u32, (-2i32) as u32, (-3i32) as u32, bits(1.5), 2, (-4i32) as u32]
    );
    let mut n = on(4);
    n.ts(&[[3, 4], [-1, 5]]).ul(&Notes, &[1, 0, 3]).home(&Notes, 2).resource(&Notes, 1);
    assert_eq!(n.words(), [4, 2, 3, 4, (-1i32) as u32, 5, 3, 101, (-2i32) as u32, 103, 103, 250, 2]);
}

#[test]
fn a_units_state_is_its_path_location_goal_and_point() {
    let mut n = on(19);
    n.s(&Notes, 1);
    let mut want = vec![19, 2];
    want.extend([1.0f32, 2.0, 3.0, 4.0, 5.0, 6.0, 7.0, 8.0, 9.0, 10.0, 0.5, 1.5, 2.5].map(bits));
    want.push(1);
    want.extend([3.0f32, 4.0, 0.0].map(bits));
    assert_eq!(n.words(), want);
    let mut n = on(19);
    n.s(&Notes, 2);
    assert_eq!(*n.words().last().unwrap(), 6);
    let mut n = on(19);
    n.s(&Notes, 3);
    assert_eq!(*n.words().last().unwrap(), (-1i32) as u32);
    let mut n = on(19);
    n.s(&Notes, 0);
    assert_eq!(n.words(), [19, (-2i32) as u32]);
}

#[test]
fn an_off_note_reads_nothing_and_keeps_no_words() {
    let mut n = Note::begin(None, 0);
    n.i(1).c(&Notes, 7).u(&Notes, 1).s(&Notes, 1).ts(&[]).ul(&Notes, &[1]);
    assert!(n.words().is_empty() && !n.is_on());
}

#[test]
fn note_finishes_on_its_original_clock_and_stream() {
    use crate::app::capture::tests::recorded_as;
    use crate::combat::capture::records;
    let bytes = recorded_as("class-body", |owner| {
        let diagnostics = Default::default();
        let clock = &owner.clock;
        clock.publish();
        let pending = Note::for_session(1, &diagnostics, owner);
        let nested = recorded_as("class-body-nested", |other| {
            let other_diagnostics = Default::default();
            let other_clock = &other.clock;
            other_clock.publish();
            other_clock.update(|s| s.mNumTicksDone = 55);
            Note::for_session(7, &other_diagnostics, other).commit();
            clock.update(|s| s.mNumTicksDone = 12);
            pending.commit();
        });
        assert!(nested.is_empty());
        clock.update(|s| s.mNumTicksDone = 13);
        Note::for_session(2, &diagnostics, owner).commit();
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
    unit.rts.mUnitID = 17;
    unit.rts.mObjectKind.mValue = crate::units::kinds::EE_OBJECT_COMPLEX_UNIT;
    let mut path = Box::<crate::units::waypoints::EeUnitsWaypoints>::default();
    path.push_back(crate::units::waypoints::EeUnitsWaypoint {
        location: [2.0, 3.0, 4.0],
        distance: 5.0,
        start_distance: 1.0,
    });
    unit.waypoints = Some(path);
    let (id, handle) = world.units_mut().insert(unit, false);
    let mut n = on(19);
    n.u(&world, handle).s(&world, handle);
    world.units_mut().remove(id).unwrap();
    n.u(&world, handle).u(&world, 0);
    assert_eq!(
        n.words(),
        [19, 17, 1, bits(2.0), bits(3.0), bits(4.0), bits(5.0), bits(1.0), 0, 0, 0, u32::MAX, 0, (-2i32) as u32]
    );
}
