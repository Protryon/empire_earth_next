use super::*;
use crate::units::unit_save::stream::*;

/// A file of values read in turn (a read past the end fails, leaving the old value); every operation recorded as
/// (op, index, io.i); the gets answer from `turrets` and `contacts_empty`.
#[derive(Default)]
struct File {
    data: std::collections::VecDeque<i64>,
    floats: std::collections::VecDeque<f32>,
    log: Vec<(i32, u32, i64)>,
    turrets: Vec<f32>,
    contacts_empty: bool,
    registered: Vec<EeUnitsLiveState>,
}

impl crate::units::save_prim::SaveIo for File {
    fn transfer(&mut self, field: crate::units::save_prim::Primitive<'_>) -> i32 {
        record(field, |tag, io| self.op(tag, 0, io))
    }
}
impl SaveHost for File {
    fn register_live_state(&mut self, state: EeUnitsLiveState) {
        self.registered.push(state);
        self.log.push((EE_UNITS_UNIT_LOAD_SET, EE_UNITS_UNIT_LOAD_SET_LIVE_REGISTER, 0));
    }
    fn op(&mut self, op: i32, index: u32, io: &mut EeUnitsUnitSaveIo) -> i32 {
        self.log.push((op, index, io.i));
        if op == EE_UNITS_UNIT_LOAD_GET {
            match index {
                EE_UNITS_UNIT_LOAD_GET_TURRET_COUNT => io.i = self.turrets.len() as i64,
                EE_UNITS_UNIT_LOAD_GET_TURRET_ANGLE => io.f = self.turrets[io.i as usize],
                _ => io.i = i64::from(self.contacts_empty),
            }
            return 0;
        }
        if is_read(op) {
            if op == READ_F32 {
                return match self.floats.pop_front() {
                    Some(f) => {
                        io.f = f;
                        0
                    }
                    None => 1,
                };
            }
            return match self.data.pop_front() {
                Some(v) => {
                    io.i = v;
                    0
                }
                None => 1,
            };
        }
        0
    }
}

impl File {
    fn sets(&self) -> Vec<(u32, i64)> {
        self.log.iter().filter(|e| e.0 == EE_UNITS_UNIT_LOAD_SET).map(|e| (e.1, e.2)).collect()
    }
    fn reads(&self) -> Vec<i32> {
        self.log.iter().filter(|e| is_read(e.0)).map(|e| e.0).collect()
    }
}

#[test]
fn the_build_queue_reads_its_flags_from_0xf8() {
    let mut f = File { data: [2, 10, 1, 11, 0].into(), ..Default::default() };
    assert_eq!(build_queue(&mut f, 0xf8), 0);
    assert_eq!(
        f.sets(),
        [
            (EE_UNITS_UNIT_LOAD_SET_BUILD_QUEUE_CLEAR, 0),
            (EE_UNITS_UNIT_LOAD_SET_BUILD_QUEUE_SECOND, 1),
            (EE_UNITS_UNIT_LOAD_SET_BUILD_QUEUE_PUSH, 10),
            (EE_UNITS_UNIT_LOAD_SET_BUILD_QUEUE_SECOND, 0),
            (EE_UNITS_UNIT_LOAD_SET_BUILD_QUEUE_PUSH, 11),
        ]
    );
    let (l, u) = (READ_I32, READ_U32);
    assert_eq!(f.reads(), [l, l, u, l, u]);
    // before 0xf8 no flag: two entries of one long each
    let mut f = File { data: [2, 10, 11].into(), ..Default::default() };
    assert_eq!(build_queue(&mut f, 0xf7), 0);
    assert_eq!(f.sets().iter().filter(|s| s.0 == EE_UNITS_UNIT_LOAD_SET_BUILD_QUEUE_PUSH).count(), 2);
    // a failed entry read ends the loop with its error, nothing pushed
    let mut f = File { data: [3, 10].into(), ..Default::default() };
    assert_eq!(build_queue(&mut f, 0xf8), 1);
    assert!(!f.sets().iter().any(|s| s.0 == EE_UNITS_UNIT_LOAD_SET_BUILD_QUEUE_PUSH));
}

#[test]
fn the_id_lists_carry_the_value_through() {
    let mut f = File { data: [2, 7, 8].into(), ..Default::default() };
    let mut value = 99;
    let clear = EE_UNITS_UNIT_LOAD_SET_CARGO_CLEAR;
    let push = EE_UNITS_UNIT_LOAD_SET_CARGO_PUSH;
    assert_eq!(ids(&mut f, clear, push, &mut value), 0);
    assert_eq!(value, 8);
    assert_eq!(f.sets(), [(clear, 0), (push, 7), (push, 8)]);
    // a failed id read keeps the old value and pushes nothing
    let mut f = File { data: [2].into(), ..Default::default() };
    let mut value = 5;
    assert_eq!(ids(&mut f, clear, push, &mut value), 1);
    assert_eq!((value, f.sets().len()), (5, 1));
}

#[test]
fn the_held_units_set_even_a_failed_read_and_leave_on_the_next() {
    let mut f = File { data: [3, 7].into(), ..Default::default() };
    let mut value = 4;
    assert_eq!(held_units(&mut f, &mut value), (1, true));
    assert_eq!(
        f.sets(),
        [
            (EE_UNITS_UNIT_LOAD_SET_HELD_RESIZE, 3),
            (EE_UNITS_UNIT_LOAD_SET_SLOT, 0),
            (EE_UNITS_UNIT_LOAD_SET_HELD_UNIT, 7),
            (EE_UNITS_UNIT_LOAD_SET_SLOT, 1),
            (EE_UNITS_UNIT_LOAD_SET_HELD_UNIT, 7),
        ]
    );
    // the last read failing does not leave
    let mut f = File { data: [1].into(), ..Default::default() };
    assert_eq!(held_units(&mut f, &mut value), (1, false));
}

#[test]
fn the_unit_variables_go_to_their_slots() {
    let mut f = File { data: [2, 30, 31].into(), ..Default::default() };
    let mut state = 0;
    assert_eq!(unit_variables(&mut f, &mut state), 0);
    assert_eq!(state, 31);
    assert_eq!(
        f.sets(),
        [
            (EE_UNITS_UNIT_LOAD_SET_SLOT, 0),
            (EE_UNITS_UNIT_LOAD_SET_UNIT_VARIABLE, 30),
            (EE_UNITS_UNIT_LOAD_SET_SLOT, 1),
            (EE_UNITS_UNIT_LOAD_SET_UNIT_VARIABLE, 31),
        ]
    );
}

#[test]
fn the_live_state_registers_its_contacts_and_itself() {
    // next frame, AI state, trigger time, 1 attacker (6), 1 tile (2), then the running state's 7, 2 contacts
    let longs = [5, 6, 7, 1, 1, 2, 3, 4, 50, 60, 1, 8, 9, 100, 0, 3, 100000, 20, 0, 40, 2, 71, 72];
    let mut f = File {
        data: longs.into(),
        floats: [0.5, 1.0, 0.25, 0.75, 2.0].into(),
        turrets: vec![0.5],
        contacts_empty: true,
        ..Default::default()
    };
    // Match ee_units_unit_load's wrapper order. Both adapters must forward the first-tick fixup.
    let mut sections = crate::units::dop_save::DopSaveHost { inner: &mut f };
    let mut view = crate::units::unit_save_views::ViewLoadHost { inner: &mut sections, unit: 0 };
    assert_eq!(live_state(&mut view, true), 0);
    assert_eq!(f.registered.len(), 1);
    let state = &f.registered[0];
    assert!(state.running);
    assert_eq!(state.frame, 100);
    assert_eq!(state.bounded_path_tiles, [(8, 9)]);
    assert!(f.data.is_empty() && f.floats.is_empty());
    let sets = f.sets();
    assert_eq!(
        sets,
        [
            (EE_UNITS_UNIT_LOAD_SET_CONTACTS_REGISTER, 0),
            (EE_UNITS_UNIT_LOAD_SET_CONTACTS_BEGIN, 0),
            (EE_UNITS_UNIT_LOAD_SET_CONTACT_ID, 71),
            (EE_UNITS_UNIT_LOAD_SET_CONTACT_ID, 72),
            (EE_UNITS_UNIT_LOAD_SET_LIVE_REGISTER, 0),
        ]
    );
    // a later unit does not register the restore again; no running state, no contacts
    let mut f = File { data: [5, 6, 7, 0, 0].into(), floats: [0.0; 5].into(), ..Default::default() };
    assert_eq!(live_state(&mut f, false), 0);
    assert_eq!(f.sets().len(), 1);
    // a failed read registers nothing
    let mut f = File { data: [5].into(), floats: [0.0; 5].into(), ..Default::default() };
    assert_eq!(live_state(&mut f, true), 1);
    assert!(f.sets().is_empty());
}

#[test]
fn the_live_state_is_put_back_on_the_world_unit_only() {
    use crate::units::rec::with_unit;
    use crate::world::{game_hooks::with_world_mut, Unit};
    let unit = with_world_mut(|w| {
        let mut u = Box::new(Unit::new(true));
        u.complex.mTurretAngles = vec![3., 4.];
        w.units_mut().insert(u, false).1
    });
    let mut s = EeUnitsLiveState {
        animation_fraction: 0.75,
        next_frame: -1,
        collision_radius: 2.5,
        push_velocity_x: -1.,
        push_velocity_y: 0.5,
        f24c: 7.,
        ai_state: 7,
        next_trigger_time: 981,
        ignored_targets: vec![[1, 2, 3, 4, -1, 6]],
        bounded_path_tiles: vec![(5, -9)],
        running: true,
        frame: 33,
        flight_time: -5,
        rotting_away_time: 6,
        current_research: -2,
        last_hit_points: 321,
        garrison_count: 4,
        power: 11,
        turret_angles: vec![0.25, 0.75],
    };
    live_apply(unit, 0, &s, || panic!("stale unit"));
    assert!(with_unit(unit, |u| u.complex.mIgnoredTargets.is_empty()).unwrap());
    live_apply(unit, unit, &s, || {
        // Model lookup can re-enter after the scalar and list edits.
        with_unit(unit, |u| assert_eq!(u.physical_model.frame, 33)).unwrap();
        1
    });
    with_unit(unit, |u| {
        let x = &u.complex;
        assert_eq!((x.mAnimationFraction, x.mNextFrame, x.mCollisionRadius), (0.75, -1, 2.5));
        assert_eq!(
            (x.mPushVelocityX, x.mPushVelocityY, x.mF24C, x.mAIState, x.mNextTriggerTime),
            (-1., 0.5, 7., 7, 981)
        );
        assert_eq!(
            (x.mFlightTime, x.mRottingAwayTime, x.mCurrentResearch, x.mLastHitPoints, x.mGarrisonCount, x.mPower),
            (-5, 6, -2, 321, 4, 11)
        );
        let target = &x.mIgnoredTargets[0];
        assert_eq!(
            (target.mTileX, target.mTileY, target.mFromX, target.mFromY, target.mUnitID, target.mTime),
            (1, 2, 3, 4, u32::MAX, 6)
        );
        assert_eq!(x.mBoundedPathTiles, [EeUnitsTilePoint { mX: 5, mY: -9 }]);
        assert_eq!(x.mTurretAngles, [0.25, 4.]);
    })
    .unwrap();
    s.running = false;
    s.frame = 0;
    s.power = 0;
    s.ignored_targets.clear();
    s.bounded_path_tiles.clear();
    s.turret_angles.push(1.25);
    live_apply(unit, unit, &s, || 3);
    with_unit(unit, |u| {
        assert_eq!((u.physical_model.frame, u.complex.mPower), (33, 11));
        assert!(u.complex.mIgnoredTargets.is_empty() && u.complex.mBoundedPathTiles.is_empty());
        assert_eq!(u.complex.mTurretAngles, [0.25, 0.75]);
    })
    .unwrap();
}
