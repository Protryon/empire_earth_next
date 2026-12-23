use super::*;
use crate::ids::{GoalId, UnitHandle};

use crate::units::unit_save::*;
use crate::world::unit_fields::{EeUnitsEffectHandle, EeUnitsIgnoredTarget};

/// A file of primitive values: the saves push, the loads pop (a read past the end fails, leaving the old value);
/// Math codecs transfer typed values separately from the primitive stream.
#[derive(Default)]
struct File {
    sections: Vec<&'static str>,
    loaded: Option<Box<crate::world::Unit>>,
    data: std::collections::VecDeque<(i64, u32, u8)>,
    log: Vec<&'static str>,
    fail_at: Option<usize>,
    reads: usize,
    rotations: std::collections::VecDeque<GeOrientation>,
    projectile: Ge3DPoint,
    map: Ge3DPoint,
    pair: U2DPointFloat,
    color: GeColor,
}

impl crate::units::save_prim::SaveIo for File {
    fn transfer(&mut self, field: crate::units::save_prim::Primitive<'_>) -> i32 {
        use crate::units::save_prim::Primitive::*;
        let slot = match field {
            WriteU32(v) => (i64::from(v), 0, 0),
            WriteI32(v) => (i64::from(v), 0, 0),
            WriteF32(v) => (0, v.to_bits(), 0),
            WriteBool(v) => (0, 0, u8::from(v)),
            WriteU16(v) => (i64::from(v), 0, 0),
            read => {
                self.log.push(match &read {
                    ReadU32(_) => "u32",
                    ReadI32(_) => "i32",
                    ReadU16(_) => "u16",
                    ReadF32(_) => "f32",
                    ReadBool(_) => "bool",
                    _ => unreachable!(),
                });
                self.reads += 1;
                if self.fail_at == Some(self.reads) {
                    return 1;
                }
                let Some((i, f, b)) = self.data.pop_front() else { return 1 };
                match read {
                    ReadU32(v) => *v = i as u32,
                    ReadI32(v) => *v = i as i32,
                    ReadU16(v) => *v = i as u16,
                    ReadF32(v) => *v = f32::from_bits(f),
                    ReadBool(v) => *v = b != 0,
                    _ => unreachable!(),
                }
                return 0;
            }
        };
        self.data.push_back(slot);
        0
    }
}
impl crate::units::dop_load::Restore for File {
    fn edit(&mut self, edit: crate::units::dop_records::UnitEdit, _sim_world: &mut crate::World) {
        edit.apply(self.loaded.get_or_insert_with(|| Box::new(crate::world::Unit::new(true))));
    }
}

impl File {
    fn update(&mut self, f: impl FnOnce(&mut Unit)) {
        f(self.loaded.get_or_insert_with(|| Box::new(Unit::new(true))))
    }
}
impl Loader for File {
    fn restore_pose(&mut self, pose: SavedPose, _sim_world: &mut crate::World) {
        self.update(|u| {
            u.physical_model.scale = pose.scale;
            pose.install(u);
        })
    }
    fn release_attacker(&mut self, _sim_world: &mut crate::World) {
        self.update(|u| u.complex.mLastAttacker = None)
    }
    fn release_owner(&mut self, _sim_world: &mut crate::World) {
        self.update(|u| u.complex.mOwner = None)
    }
    fn waypoints(&mut self, _: &mut crate::units::waypoints::EeUnitsWaypoints) -> i32 {
        self.sections.push("waypoints");
        0
    }
    fn goal_queues(&mut self, _sim_world: &mut crate::World) -> i32 {
        self.sections.push("goals");
        0
    }
    fn last_map_position(&mut self, v: &mut Ge3DPoint) -> i32 {
        *v = self.map;
        self.sections.push("map");
        0
    }
    fn projectile_start(&mut self, v: &mut Ge3DPoint) -> i32 {
        *v = self.projectile;
        0
    }
    fn location(&mut self, _sim_world: &mut crate::World) -> i32 {
        0
    }
    fn orientation(&mut self, v: &mut GeOrientation) -> i32 {
        *v = self.rotations.pop_front().unwrap_or_default();
        0
    }
    fn pair(&mut self, v: &mut U2DPointFloat) -> i32 {
        *v = self.pair;
        0
    }
    fn color(&mut self, v: &mut GeColor) -> i32 {
        *v = self.color;
        0
    }
    fn path(&mut self, _sim_world: &mut crate::World) -> i32 {
        0
    }
}
impl Writer for File {
    fn maximum(&mut self, _: Maximum) -> i64 {
        100
    }
    fn id(&mut self, key: SavedId) -> i64 {
        match key {
            SavedId::PatrolGroup => 502,
            SavedId::LastResource => 515,
            SavedId::BlockingUnit => 0x0200_00ed,
            SavedId::Herd => 512,
            SavedId::ConversionEffect => 9,
            SavedId::HealEffect => 10,
            _ => 500,
        }
    }
    fn scale(&mut self) -> f32 {
        0.
    }
    fn save_build_queue(&mut self) -> i32 {
        self.data.push_back((0, 0, 0));
        0
    }
    fn save_citizen_queue(&mut self) -> i32 {
        self.data.push_back((0, 0, 0));
        0
    }
    fn save_cargo(&mut self) -> i32 {
        self.data.push_back((0, 0, 0));
        0
    }
    fn save_waypoints(&mut self) -> i32 {
        0
    }
    fn save_turret_angles(&mut self) -> i32 {
        self.data.push_back((0, 0, 0));
        0
    }
    fn save_goal_queues(&mut self, _count: usize) -> i32 {
        0
    }
    fn save_held_units(&mut self) -> i32 {
        self.data.push_back((0, 0, 0));
        0
    }
    fn save_unit_variables(&mut self) -> i32 {
        self.data.push_back((0, 0, 0));
        0
    }
    fn save_ignored_targets(&mut self, _: &[EeUnitsIgnoredTarget]) -> i32 {
        0
    }
    fn save_bounded_path_tiles(&mut self) -> i32 {
        0
    }
    fn save_contacts(&mut self) -> i32 {
        0
    }
    fn save_projectile_start(&mut self, v: Ge3DPoint) -> i32 {
        self.projectile = v;
        0
    }
    fn save_location(&mut self) -> i32 {
        0
    }
    fn save_angular_velocity(&mut self, v: GeOrientation) -> i32 {
        self.rotations.push_back(v);
        0
    }
    fn save_orientation(&mut self, v: GeOrientation) -> i32 {
        self.rotations.push_back(v);
        0
    }
    fn save_pair(&mut self, v: U2DPointFloat) -> i32 {
        self.pair = v;
        0
    }
    fn save_color(&mut self, v: GeColor) -> i32 {
        self.color = v;
        0
    }
    fn save_fire_effect(&mut self, v: u32) -> i32 {
        self.write_ulong(v)
    }
    fn save_path(&mut self) -> i32 {
        0
    }
    fn save_last_map_position(&mut self, v: Ge3DPoint) -> i32 {
        self.map = v;
        0
    }
}
fn records() -> (EeUnitsRtsUnitFields, EeUnitsUnitFields, EeUnitsComplexUnitFields) {
    let rts = EeUnitsRtsUnitFields {
        mTileX: 40,
        mTileY: 41,
        mUnitID: 0x0300_0102,
        mIsQueuedForDelete: true,
        mIsValid: true,
        ..Default::default()
    };
    let unit = EeUnitsUnitFields { mResourceType: 2, mHitPoints: 50, mResourceAmount: 300, ..Default::default() };
    let cx = EeUnitsComplexUnitFields {
        mConversionEffect: EeUnitsEffectHandle { mValue: 9 },
        mHealEffect: EeUnitsEffectHandle { mValue: 10 },
        mFireEffect: EeUnitsEffectHandle { mValue: 11 },
        mColor: GeColor { red: 0.25, green: 0.5, blue: 0.75 },
        mU0DC: U2DPointFloat { x: 5., y: -2. },
        mProjectileStart: Ge3DPoint { x: 7., ..Default::default() },
        mLastMapPosition: Ge3DPoint { y: 8., ..Default::default() },
        mAngularVelocity: GeOrientation { roll: -1., ..Default::default() },
        mOrientation: GeOrientation { pitch: 1., ..Default::default() },
        mHeight: 1.25,
        mVelocity: 3.5,
        mF220: 6.25,
        mCurrentResearch: 100000,
        mAnimation: 7,
        mFacing: 3,
        mLaunchYaw: 0.5,
        mExitingUnitID: -1,
        mReloadTimer: 250,
        mRottingAwayTime: 9,
        mHealSearchTimer: 0.75,
        mAmmunition: 4,
        mTimesUpdated: 1234,
        mConversionStartTime: 77,
        mCollisionState: 0x102,
        mIsCommandable: true,
        mIsBuilt: true,
        mOpacity: 0.5,
        mIsCloaked: true,
        mNumAreaEffects: 2,
        mGarrisonPopulation: 5,
        mIsPaidFor: true,
        mGateDirection: 1,
        mOpenFraction: 0.25,
        mGrowth: 2.0,
        mNumAttackers: 3,
        mPowerRegenTimer: 600,
        mIsCloakable: true,
        mInitialContactLocation: ee_base::math::types::Ge3DPoint { x: 1.25, y: -2.5, z: 3.75 },
        mInitialContactHeading: 1.5,
        mExperience: 12,
        mIsFoundation: true,
        mFormationRank: 2,
        mWaterState: 1,
        mCloaked: 15,
        mCamouflageTimer: 8,
        mIsSpecialAttack: true,
        mDisabledReason: 4,
        mPlanetID: 3,
        mSight: 1.0,
        mU32C: 99,
        mLastHitPoints: 25,
        mFlightTime: 0,
        mPower: 50,
        ..Default::default()
    };
    (rts, unit, cx)
}

const NOW: EeUnitsUnitSaveIn = EeUnitsUnitSaveIn { major: 0, minor: 0x118, live_state: 0, running_state: 0 };

fn saved(inp: &EeUnitsUnitSaveIn) -> File {
    let (rts, unit, cx) = records();
    let mut f = File::default();
    assert_eq!(unit_save(&mut f, &rts, &unit, inp), 0);
    assert_eq!(complex_save_rest(&mut f, &cx, inp), 0);
    f.log.clear();
    f
}

#[test]
fn collision_push_deadline_round_trips_only_in_new_saves() {
    for (minor, expected) in [(287, 0), (288, 2_860_500)] {
        let input = EeUnitsUnitSaveIn { minor, ..NOW };
        let (_, _, mut cx) = records();
        cx.mPushImmuneUntil = 2_860_500;
        let mut file = File::default();
        assert_eq!(complex_save_rest(&mut file, &cx, &input), 0);
        let mut loaded = EeUnitsComplexUnitFields { mPushImmuneUntil: 99, ..Default::default() };
        let mut world = crate::World::new();
        assert_eq!(complex_load_rest(&mut file, &mut loaded, &input, 0, None, &mut world), 0);
        assert_eq!(loaded.mPushImmuneUntil, expected);
        assert!(file.data.is_empty());
    }
}

#[test]
fn the_roll_pack_and_shift_marks_round_trip_only_in_new_saves() {
    for (minor, kept) in [(296, false), (297, true)] {
        let input = EeUnitsUnitSaveIn { minor, ..NOW };
        let (_, _, mut cx) = records();
        (cx.mRoll, cx.mIsPacked, cx.mHasShiftQueuedBuild) = (-0.15, true, true);
        let mut file = File::default();
        assert_eq!(complex_save_rest(&mut file, &cx, &input), 0);
        let mut loaded = EeUnitsComplexUnitFields::default();
        let mut world = crate::World::new();
        assert_eq!(complex_load_rest(&mut file, &mut loaded, &input, 0, None, &mut world), 0);
        let expected = if kept { (-0.15, true, true) } else { (0.0, false, false) };
        assert_eq!((loaded.mRoll, loaded.mIsPacked, loaded.mHasShiftQueuedBuild), expected);
        assert!(file.data.is_empty());
    }
}

#[test]
fn a_blocking_unit_is_deferred_until_rosters_are_available() {
    for minor in [290, 291] {
        let input = EeUnitsUnitSaveIn { minor, ..NOW };
        let (_, _, cx) = records();
        let mut file = File::default();
        assert_eq!(complex_save_rest(&mut file, &cx, &input), 0);
        let mut loaded = EeUnitsComplexUnitFields::default();
        let mut world = crate::World::new();
        assert_eq!(complex_load_rest(&mut file, &mut loaded, &input, 0, None, &mut world), 0);
        let unit = file.loaded.unwrap();
        assert_eq!(unit.complex.mBlockingUnit, None);
        let saved = unit.pending_load_refs().unwrap().blocking_unit;
        assert_eq!(saved.map(crate::ids::SavedUnitId::raw), (minor == 291).then_some(0x0200_00ed));
        assert!(file.data.is_empty());
    }
}

#[test]
fn a_load_reads_back_what_the_save_wrote() {
    let sim_world = &mut crate::World::new();
    let mut f = saved(&NOW);
    let (rts, _, cx) = records();
    let mut r2 = EeUnitsRtsUnitFields { mIsEditorSelected: true, ..Default::default() };
    let mut u2 = EeUnitsUnitFields::default();
    let mut c2 = EeUnitsComplexUnitFields::default();
    let base = unit_load(&mut f, &mut r2, &mut u2);
    assert_eq!(base, 0);
    assert_eq!(complex_load_rest(&mut f, &mut c2, &NOW, base, None, sim_world), 0);
    assert_eq!(r2, EeUnitsRtsUnitFields { mIsEditorSelected: false, ..rts });
    assert_eq!((u2.mResourceType, u2.mResourceAmount), (2, 300));
    // the fractions' bits wait in the longs for FinishLoad: 50 / 100, 25 / 100, 50 / 100; a zero flight time 0
    assert_eq!(u2.mHitPoints as u32, 0.5f32.to_bits());
    assert_eq!(c2.mLastHitPoints as u32, 0.25f32.to_bits());
    assert_eq!(c2.mPower as u32, 0.5f32.to_bits());
    assert_eq!(c2.mFlightTime, 0);
    // every other saved member is back (the running state's exact counters are the C++ live section's)
    let expect = EeUnitsComplexUnitFields {
        mLastHitPoints: c2.mLastHitPoints,
        mPower: c2.mPower,
        mInitialContactHeading: cx.mInitialContactHeading,
        ..cx
    };
    assert_eq!(c2, expect);
    let u = f.loaded.as_ref().unwrap();
    let pending = u.pending_load_refs().unwrap();
    assert_eq!((pending.patrol_group, pending.last_resource), (502, 515));
    assert_eq!(crate::ids::HerdHandle::opt_raw(u.complex.mHerd), 512);
    assert!(f.data.is_empty());
    assert_eq!(f.sections, ["waypoints", "goals", "map"]);
}

#[test]
fn a_failed_read_goes_on_at_the_original_labels() {
    let sim_world = &mut crate::World::new();
    // the height fails: on at LoadFlags (the conversion start time is the next read), whose reads then run dry
    let full = saved(&NOW);
    // the reads before the height: the base unit's 6 and the unit's 4, the three queues' counts, the firing flag, the scale, the frame, the
    // collision tile's 2, the launcher class, the 5 part ids, the action and the turret count
    let height_at = 6 + 4 + 3 + 3 + 2 + 1 + 5 + 2 + 1;
    let mut f = File { data: full.data.clone(), fail_at: Some(height_at), ..Default::default() };
    let mut r2 = EeUnitsRtsUnitFields::default();
    let mut u2 = EeUnitsUnitFields::default();
    let mut c2 = EeUnitsComplexUnitFields::default();
    let base = unit_load(&mut f, &mut r2, &mut u2);
    complex_load_rest(&mut f, &mut c2, &NOW, base, None, sim_world);
    // On height failure, the flags tail starts with conversion time.
    assert_eq!(f.log[height_at], "u32");
    assert_eq!(c2.mVelocity, 0.0);
    // EEUnit::Load failing: straight to LoadFinalVersions (no section)
    let mut f = File::default();
    let mut c3 = EeUnitsComplexUnitFields { mIsSpecialAttack: true, mSight: 2.0, ..Default::default() };
    let old = EeUnitsUnitSaveIn { major: 0, minor: 0xe0, ..Default::default() };
    assert_eq!(complex_load_rest(&mut f, &mut c3, &old, 7, None, sim_world), 7);
    assert!(f.log.is_empty());
    assert!(!c3.mIsSpecialAttack && c3.mSight == 0.0 && c3.mPlanetID == 0);
}

#[test]
fn old_saves_take_their_eras_reads() {
    let sim_world = &mut crate::World::new();
    // 0x1b: the legacy flags instead of the opacity and the cloak; none of the late versions' reads
    let old = EeUnitsUnitSaveIn { major: 0, minor: 0x1b, ..Default::default() };
    let mut f = File::default();
    for _ in 0..400 {
        f.data.push_back((1, 0, 1));
    }
    let mut c = EeUnitsComplexUnitFields { mOpacity: 0.5, mFormationRank: 9, ..Default::default() };
    assert_eq!(complex_load_rest(&mut f, &mut c, &old, 0, None, sim_world), 0);
    assert_eq!(c.mOpacity, 0.5);
    assert_eq!(c.mFormationRank, 9);
    assert!(!c.mIsCloaked && !c.mIsFoundation);
    assert!(!f.sections.contains(&"map"));
    // the RTS part up to 0.6 reads the same order as later (only its save differs)
    let mut f = saved(&EeUnitsUnitSaveIn { major: 0, minor: 0x118, ..Default::default() });
    let mut r = EeUnitsRtsUnitFields::default();
    assert_eq!(rts_load(&mut f, &mut r), 0);
    assert_eq!((r.mTileX, r.mTileY, r.mUnitID), (40, 41, 0x0300_0102));
}

/// a fraction's bits as a load leaves them in a `long` (its first four bytes)
fn held(fraction: f32) -> i32 {
    fraction.to_bits() as i32
}

#[test]
fn finish_load_turns_the_fractions_into_amounts() {
    let mut cx = crate::units::unit_fields::EeUnitsComplexUnitFields {
        mLastHitPoints: held(0.5),
        mFlightTime: held(0.0001),
        mGarrisonCount: held(0.0),
        mPower: held(0.333_333_34),
        ..Default::default()
    };
    let input = EeUnitsFinishLoadIn { max_hit_points: 125, flight_time: 1000, garrison_capacity: 10, power: 300 };
    finish_fractions(&mut cx, &input);
    // 62.5 truncated; 0.1 truncated to 0, then 1 (not a zero fraction); 0 stays 0; 100.000_01 truncated
    assert_eq!((cx.mLastHitPoints, cx.mFlightTime, cx.mGarrisonCount, cx.mPower), (62, 1, 0, 100));
}

#[test]
fn base_finish_load_waits_for_valid_class_and_player_stats() {
    use crate::ids::{ClassId, StatsHandle};
    use crate::units::step::UnitStep;
    use crate::world::{unit_class_upgrade::UnitClassUpgrade, Unit, UnitClass};
    let mut world = crate::World::new();
    let class = ClassId::new(4);
    let mut unit = Box::new(Unit::new(true));
    unit.unit.mUnitClass = Some(class);
    unit.unit.mHitPoints = held(0.5);
    let (id, handle) = world.units_mut().insert_unit(unit, true);
    let stats = world.register_upgrade(UnitClassUpgrade::new(Some(class)));
    world.upgrade_mut(stats).unwrap().fields.mMaxHitPoints = 125;
    world.units_mut().get_mut(id).unwrap().unit.mStats = StatsHandle::from_u64(stats);
    UnitStep::new(&mut world, handle, false).finish_load();
    assert_eq!(world.units().get(id).unwrap().unit.mHitPoints, held(0.5));
    world.unit_classes_mut().insert(class, UnitClass::new());
    world.units_mut().get_mut(id).unwrap().unit.mStats = None;
    UnitStep::new(&mut world, handle, false).finish_load();
    assert_eq!(world.units().get(id).unwrap().unit.mHitPoints, held(0.5));
    world.units_mut().get_mut(id).unwrap().unit.mStats = StatsHandle::from_u64(stats);
    UnitStep::new(&mut world, handle, false).finish_load();
    assert_eq!(world.units().get(id).unwrap().unit.mHitPoints, 63);
}

#[test]
fn finish_load_rounds_the_units_hit_points() {
    let mut u = crate::units::unit_fields::EeUnitsUnitFields { mHitPoints: held(0.5), ..Default::default() };
    finish_hit_points(&mut u, 125);
    // 62.500_01 rounds to 63 (the truncating four give 62)
    assert_eq!(u.mHitPoints, 63);
    let mut u = crate::units::unit_fields::EeUnitsUnitFields { mHitPoints: held(0.001), ..Default::default() };
    finish_hit_points(&mut u, 100);
    assert_eq!(u.mHitPoints, 1);
}

#[test]
fn rts_load_normalizes_noncanonical_flag_bytes_before_views_read_them() {
    let mut f = File::default();
    f.data.extend([0, 0, 0, 2, 0, 255].map(|b| (0, 0, b)));
    let mut r = EeUnitsRtsUnitFields::default();
    assert_eq!(rts_load(&mut f, &mut r), 0);
    assert!(r.mIsQueuedForDelete);
    assert!(!r.mIsEditorSelected);
    assert!(r.mIsValid);
}

/// Supply a hand-edited save to the real loader before passing the flag to
/// view fixtures. Writing a noncanonical byte into a Rust bool is invalid.
pub(crate) fn loaded_built_flag(true_byte: u8, sim_world: &mut crate::World) -> bool {
    let mut file = saved(&NOW);
    for (_, _, byte) in &mut file.data {
        if *byte == 1 {
            *byte = true_byte;
        }
    }
    let mut rts = EeUnitsRtsUnitFields::default();
    let mut unit = EeUnitsUnitFields::default();
    let mut complex = EeUnitsComplexUnitFields::default();
    let base = unit_load(&mut file, &mut rts, &mut unit);
    assert_eq!(base, 0);
    assert_eq!(complex_load_rest(&mut file, &mut complex, &NOW, base, None, sim_world), 0);
    complex.mIsBuilt
}

#[test]
fn path_marker_partial_reads_and_early_failure() {
    let mut f = File::default();
    f.data.push_back((0, 0, 1));
    assert_eq!(pending_path(&mut f, || (0, [1, 2])), (0, None));
    f.data.push_back((0, 0, 0));
    assert_eq!(pending_path(&mut f, || (4, [7, 0])), (4, Some([7, 0])));
    assert_eq!(pending_path(&mut f, || panic!("tile after short read")), (1, Some([0, 0])));
}
#[test]
fn queue_load_stops_before_overflow_after_failure() {
    let mut f = File::default();
    f.data.push_back((3, 0, 0));
    let mut world = crate::World::new();
    let (_, unit) = world.units_mut().insert_unit(Box::new(Unit::new(true)), false);
    let u = world.units_mut().get_by_handle_mut(unit).unwrap();
    for id in [0, 1] {
        u.push_owned_goal_queue(Box::new(EeUnitsGoalQueue {
            unit: Some(unit),
            goals: vec![GoalId::tagged(id)],
            ..Default::default()
        }));
    }
    let mut steps = Vec::new();
    let status = load_queues(
        &mut f,
        &mut world,
        |_, step, world| {
            steps.push(step.next);
            step.apply(world, unit)
        },
        |_, queue, _sim_world| {
            let q = queue.expect("no overflow reads after failure");
            q.goals.push(Some(GoalId::fixture(9)));
            if q.goals[0] == Some(GoalId::fixture(1)) {
                5
            } else {
                0
            }
        },
    );
    assert_eq!(status, 5);
    assert_eq!(steps, [Some(0), Some(1), None]);
    let u = world.units().get_by_handle(unit).unwrap();
    assert_eq!(u.owned_goal_queue(0).unwrap().goals, [None, GoalId::tagged(9)]);
    assert_eq!(u.owned_goal_queue(1).unwrap().goals, [1, 9].map(GoalId::tagged));
}
#[test]
fn scenario_scale_and_action_resolution() {
    assert_eq!(saved_scale(2.0, true, || Some(1.25)), 1.25);
    assert_eq!(saved_scale(2.0, false, || panic!("no class needed")), 2.0);
    assert_eq!(saved_scale(0.0, false, || None), 1.0);
    assert_eq!(saved_action(0, |id| id == 0), Some(5000));
    assert_eq!(saved_action(3, |_| false), None);
    assert_eq!(saved_action(7, |_| true), Some(7));
}
fn unit_at_depth(depth: u8) -> Box<Unit> {
    let mut unit = Box::new(Unit::new(depth >= 2));
    unit.rts.mObjectKind.mValue = depth;
    unit
}

#[test]
fn arena_load_preserves_fields_across_complex_callbacks() {
    let sim_world = &mut crate::World::new();
    let h = crate::world::game_hooks::with_world_mut(|world| world.units_mut().insert_unit(unit_at_depth(2), false).1);
    let mut f = saved(&NOW);
    assert_eq!(load_with(&mut f, &mut crate::units::eu_more::Game, h, &NOW, sim_world), 0);
    assert_eq!(
        crate::units::rec::with_unit(h, |u| (u.rts.mTileX, u.unit.mResourceAmount, u.complex.mHeight)),
        Some((40, 300, 1.25))
    );
}

#[test]
fn queue_load_detaches_the_owner_and_distinguishes_an_extra_section() {
    let mut world = crate::World::new();
    let (_, unit) = world.units_mut().insert_unit(Box::new(Unit::new(true)), false);
    let u = world.units_mut().get_by_handle_mut(unit).unwrap();
    u.push_owned_goal_queue(Box::new(EeUnitsGoalQueue {
        unit: Some(unit),
        goals: vec![Some(GoalId::fixture(57)), Some(GoalId::fixture(91))],
        ..Default::default()
    }));
    let old = TakeSavedQueue(0).apply(&mut world, unit).unwrap();
    assert_eq!(old.goals, [57, 91].map(GoalId::tagged));
    let current = world.units().get_by_handle(unit).unwrap().owned_goal_queue(0).unwrap();
    assert!(current.goals.is_empty());
    assert_eq!(current.unit, Some(unit));
    assert!(TakeSavedQueue(1).apply(&mut world, unit).is_none());
    assert!(TakeSavedQueue(0).apply(&mut world, UnitHandle::from_raw(0xffff_0000).unwrap()).is_none());
}

#[test]
fn base_fields_share_one_edit_and_stop_at_each_short_read() {
    let sim_world = &mut crate::World::new();
    struct Header {
        world: crate::World,
        visits: usize,
    }
    impl crate::units::eu_more::UnitRecords for Header {
        fn records<R>(&mut self, load: impl FnOnce(&mut crate::World) -> R, _sim_world: &mut crate::World) -> R {
            self.visits += 1;
            load(&mut self.world)
        }
    }

    for failure in 1..=10 {
        let mut stream = saved(&NOW);
        stream.fail_at = Some(failure);
        let mut arena = Header { world: crate::World::new(), visits: 0 };
        let mut unit = unit_at_depth(1);
        unit.rts.mIsEditorSelected = true;
        unit.unit.mHitPoints = 91;
        unit.unit.mResourceAmount = 43;
        let (id, handle) = arena.world.units_mut().insert_unit(unit, false);
        let status = load_with(&mut stream, &mut arena, handle, &NOW, sim_world);
        assert_eq!((status, stream.reads, arena.visits), (1, failure, 1));
        assert!(arena.world.fixups.is_empty());
        let unit = arena.world.units().get(id).unwrap();
        assert_eq!(unit.rts.mIsEditorSelected, failure < 5);
        let hp = match failure {
            1..=7 => 91,
            8 => 0,
            _ => held(0.5),
        };
        assert_eq!(unit.unit.mHitPoints, hp);
        assert_eq!(unit.unit.mResourceAmount, if failure <= 9 { 43 } else { 300 });
    }
}

#[test]
fn load_depth_edits_only_the_requested_blocks_in_the_supplied_arena() {
    let sim_world = &mut crate::World::new();
    for depth in 0..=2 {
        let mut world = crate::World::new();
        let (id, handle) = world.units_mut().insert_unit(unit_at_depth(depth), false);
        let before = world.units().get(id).unwrap();
        let (amount, height) = (before.unit.mResourceAmount, before.complex.mHeight);
        let mut file = saved(&NOW);
        assert_eq!(load_with(&mut file, &mut world, handle, &NOW, sim_world), 0);
        let after = world.units().get(id).unwrap();
        assert_eq!(after.rts.mTileX, 40);
        assert_eq!(after.unit.mResourceAmount, if depth >= 1 { 300 } else { amount });
        assert_eq!(after.complex.mHeight, if depth == 2 { 1.25 } else { height });
    }
}

#[test]
fn truncated_contact_keeps_unread_coordinates_in_the_target_arena() {
    let sim_world = &mut crate::World::new();
    let mut file = saved(&NOW);
    let floats: Vec<_> = file.data.iter().map(|&(_, bits, _)| bits).collect();
    let contact = [1.25_f32, -2.5, 3.75].map(f32::to_bits);
    let start = floats.windows(3).position(|values| values == contact).expect("saved contact");
    file.data.truncate(start + 1);

    let mut world = crate::World::new();
    let mut unit = unit_at_depth(2);
    unit.complex.mInitialContactLocation = Ge3DPoint { x: 9., y: 8., z: 7. };
    let (id, handle) = world.units_mut().insert_unit(unit, false);
    assert_ne!(load_with(&mut file, &mut world, handle, &NOW, sim_world), 0);
    let location = world.units().get(id).unwrap().complex.mInitialContactLocation;
    assert_eq!(location, Ge3DPoint { x: 1.25, y: 8., z: 7. });
}

#[test]
fn live_contacts_are_staged_only_after_the_last_id_is_read() {
    let sim_world = &mut crate::World::new();
    for complete in [false, true] {
        let mut world = crate::World::new();
        let (_, handle) = world.units_mut().insert_unit(unit_at_depth(2), false);
        let mut file = saved(&NOW);
        // Five floats, three counters, empty attacker and path lists, seven running counters.
        file.data.extend([(0, 0, 0); 17]);
        file.data.extend([(2, 0, 0), (71, 0, 0)]);
        if complete {
            file.data.push_back((72, 0, 0));
        }
        let input = EeUnitsUnitSaveIn { live_state: 1, running_state: 1, ..NOW };
        let status = load_with(&mut file, &mut world, handle, &input, sim_world);
        assert_eq!(status == 0, complete);
        assert!(file.data.is_empty());
        if complete {
            assert!(!world.fixups.is_empty());
            let id = world.units().get_by_handle(handle).unwrap().rts.mUnitID;
            assert_eq!(world.dop_contacts_loaded, [(handle, id, vec![71, 72])]);
        } else {
            assert!(world.fixups.is_empty());
            assert!(world.dop_contacts_loaded.is_empty());
        }
    }
}

#[test]
fn turret_load_keeps_decoded_angles_and_zeroes_unread_slots() {
    let mut file = File::default();
    file.write_float(-3.25);
    let mut cx = EeUnitsComplexUnitFields { mTurretAngles: vec![7., 8., 9.], ..Default::default() };
    assert_eq!(load_turrets(&mut file, &mut cx, 3), 1);
    assert_eq!(cx.mNumTurretAngles, 3);
    assert_eq!(cx.mTurretAngles, [-3.25, 0., 0.]);
    assert_eq!(file.reads, 2);
    assert_eq!(load_turrets(&mut file, &mut cx, 0), 0);
    assert_eq!(cx.mNumTurretAngles, 0);
    assert!(cx.mTurretAngles.is_empty());
}

#[test]
fn short_effect_read_seeds_from_the_record_after_reentry() {
    let sim_world = &mut crate::World::new();
    struct Reader {
        unit: UnitHandle,
        first: bool,
    }
    impl SaveIo for Reader {
        fn transfer(&mut self, field: crate::units::save_prim::Primitive<'_>) -> i32 {
            let crate::units::save_prim::Primitive::ReadU32(value) = field else { unreachable!() };
            if self.first {
                self.first = false;
                crate::units::rec::with_unit_mut(self.unit, |u| u.complex.mHealEffect.mValue = 0xabcd_1234).unwrap();
                *value = 72;
                0
            } else {
                assert_eq!(crate::units::rec::with_unit(self.unit, |u| u.complex.mConversionEffect.mValue), Some(72));
                *value = (*value & 0xffff_0000) | 19;
                4
            }
        }
    }
    let handle =
        crate::world::game_hooks::with_world_mut(|w| w.units_mut().insert_unit(Box::new(Unit::new(true)), false).1);
    let mut records = crate::units::eu_more::Game;
    let mut cx = ArenaUnit { records: &mut records, handle };
    assert_eq!(load_effects(&mut Reader { unit: handle, first: true }, &mut cx, sim_world), 4);
    assert_eq!(crate::units::rec::with_unit(handle, |u| u.complex.mHealEffect.mValue), Some(0xabcd_0013));
}

#[test]
fn pose_short_reads_keep_the_carried_link_but_reset_the_action_word() {
    let sim_world = &mut crate::World::new();
    fn read(words: &[i64], sim_world: &mut crate::World) -> SavedPose {
        let mut f = File::default();
        f.data.extend(words.iter().map(|&word| (word, 0, 0)));
        let mut rd = R { host: &mut f, value: 13, fraction: 0., flag: 0, state: 0, minor: NOW.minor };
        let (status, pose) = read_pose(&mut rd, &mut EeUnitsComplexUnitFields::default(), 2., sim_world);
        assert_eq!(status, 1);
        pose
    }
    let mut world = crate::World::new();
    let (_, unit) = world.units_mut().insert_unit(Box::new(Unit::new(true)), false);
    let u = world.units_mut().get_by_handle_mut(unit).unwrap();
    u.pending_load_refs_mut().next_part = 555;
    let pose = read(&[7, -2, 3, 0, 42], sim_world);
    assert_eq!(pose.action, None);
    assert_eq!(pose.apply(&mut world, (unit, LoadSource::SavedGame)), None);
    let u = world.units().get_by_handle(unit).unwrap();
    assert_eq!((u.physical_model.scale, u.physical_model.frame), (2., 7));
    assert_eq!((u.complex.mCollisionTile.mX, u.complex.mCollisionTile.mY), (-2, 3));
    let links = u.pending_load_refs().unwrap();
    assert_eq!((links.patrol_group, links.previous_part, links.next_part), (42, 42, 555));

    assert_eq!(read(&[7, -2, 3, 0, 42, 43, 44, 45, 46], sim_world).action, Some(0));
    let failed_frame = read(&[], sim_world);
    assert_eq!(failed_frame.frame, 13);
    assert_eq!(failed_frame.collision, None);
}
