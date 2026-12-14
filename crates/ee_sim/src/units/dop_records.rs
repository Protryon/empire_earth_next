//! Record operations used when loading or repairing a complex unit and its
//! doppelganger. File I/O, saved-ID callbacks and action dispatch stay with
//! the caller. Each edit uses the supplied unit or World for its whole lifetime.

use crate::ids::{BehaviorId, HerdHandle, PatrolGroupId};
use crate::units::dop_repair::RepairBuffers;
use crate::units::obj_fields::doppelganger_id;
use crate::units::rec;
use crate::units::waypoints::EeUnitsWaypoint;
use crate::world::unit_class_fields::GraphicObjectHandle;
use crate::world::unit_fields::EeUnitsProductionEntry;
use crate::world::Unit;
use crate::World;
use ee_base::math::types::{Ge3DPoint, GeOrientation, GeTransformation};

pub(super) enum UnitEdit<'a> {
    Location(GeTransformation),
    Scale(f32),
    ClearWaypoints,
    PushWaypoint(EeUnitsWaypoint),
    BuildQueue(Vec<EeUnitsProductionEntry>),
    ClearCitizens,
    ClearCargo,
    RestoreCargo(&'a mut RepairBuffers),
    Patrol(Option<PatrolGroupId>),
    CurrentResearch(i32),
    Behavior(Option<BehaviorId>),
    Herd(Option<HerdHandle>),
    EraseHeld(usize),
    PhysicsAction(u32),
    ProductionTime(i32),
    ClearTurrets,
    Turrets(Vec<f32>),
    TurretAngle(usize, f32),
    WeaponTag(u32),
    ClearReleasedEffects,
    AreaEffects(u32),
    RottingTime(i32),
    Resource(i32),
    PushCitizen(u32),
    PushBuild(EeUnitsProductionEntry),
    ResizeHeld(usize),
    Held(usize, u32),
    Variable(usize, i32),
    PushCargo(u32),
    ClearLastAttacker,
    ClearOwner,
    ConversionEffect(u32),
    HealEffect(u32),
    FireEffect(u32),
    ProjectileStart(Ge3DPoint),
    LastMapPosition(Ge3DPoint),
    AngularVelocity(GeOrientation),
    Orientation(GeOrientation),
    Pair([f32; 2]),
    Color([f32; 3]),
    ContactX(f32),
    ContactY(f32),
    ContactZ(f32),
}

impl UnitEdit<'_> {
    pub(super) fn apply(self, u: &mut Unit) {
        let x = &mut u.complex;
        match self {
            Self::Location(t) => u.physical_model.location = t,
            Self::Scale(v) => u.physical_model.scale = v,
            Self::ClearWaypoints => {
                if let Some(ws) = u.waypoints.as_deref_mut() {
                    ws.clear();
                }
            }
            Self::PushWaypoint(point) => {
                if let Some(ws) = u.waypoints.as_deref_mut() {
                    ws.push_back(point);
                }
            }
            Self::BuildQueue(queue) => x.mBuildQueue = queue,
            Self::ClearCitizens => {
                x.mCitizenBuildQueue.clear();
                if let Some(p) = u.pending_load_refs.as_deref_mut() {
                    p.citizen_build_queue.clear();
                }
            }
            Self::ClearCargo => {
                x.mCargo.clear();
                if let Some(p) = u.pending_load_refs.as_deref_mut() {
                    p.cargo.clear();
                }
            }
            Self::RestoreCargo(buffer) => buffer.assign_cargo(x),
            Self::Patrol(id) => x.mPatrolGroup = id,
            Self::CurrentResearch(v) => x.mCurrentResearch = v,
            Self::Behavior(id) => x.mBehavior = id,
            Self::Herd(id) => x.mHerd = id,
            Self::EraseHeld(i) => {
                x.mHeldUnits.remove(i);
            }
            Self::PhysicsAction(v) => x.mCurrentPhysicsAction = v,
            Self::ProductionTime(v) => x.mProductionTime = v,
            Self::ClearTurrets => x.mTurretAngles.clear(),
            Self::Turrets(v) => x.mTurretAngles = v,
            Self::TurretAngle(i, v) => x.mTurretAngles[i] = v,
            Self::WeaponTag(v) => x.mWeaponTagPoint = v,
            Self::ClearReleasedEffects => x.mAreaEffects.clear(),
            Self::AreaEffects(v) => x.mNumAreaEffects = v,
            Self::RottingTime(v) => x.mRottingAwayTime = v,
            Self::Resource(v) => u.unit.mResourceAmount = v,
            Self::PushCitizen(id) => {
                x.mCitizenBuildQueue.push(None);
                u.pending_load_refs_mut().citizen_build_queue.push(id);
            }
            Self::PushBuild(entry) => x.mBuildQueue.push(entry),
            Self::ResizeHeld(n) => {
                x.mHeldUnits.resize(n, None);
                u.pending_load_refs_mut().held_units.resize(n, 0);
            }
            Self::Held(i, id) => u.pending_load_refs_mut().held_units[i] = id,
            Self::Variable(i, value) => x.mUnitVariables[i] = value,
            Self::PushCargo(id) => u.pending_load_refs_mut().cargo.push(id),
            Self::ClearLastAttacker => x.mLastAttacker = None,
            Self::ClearOwner => x.mOwner = None,
            Self::ConversionEffect(v) => x.mConversionEffect.mValue = v,
            Self::HealEffect(v) => x.mHealEffect.mValue = v,
            Self::FireEffect(v) => x.mFireEffect.mValue = v,
            Self::ProjectileStart(v) => x.mProjectileStart = v,
            Self::LastMapPosition(v) => x.mLastMapPosition = v,
            Self::AngularVelocity(v) => x.mAngularVelocity = v,
            Self::Orientation(v) => x.mOrientation = v,
            Self::Pair([a, b]) => {
                x.mU0DC.x = a;
                x.mU0DC.y = b;
            }
            Self::Color([r, g, b]) => {
                x.mColor.red = r;
                x.mColor.green = g;
                x.mColor.blue = b;
            }
            Self::ContactX(v) => x.mInitialContactLocation.x = v,
            Self::ContactY(v) => x.mInitialContactLocation.y = v,
            Self::ContactZ(v) => x.mInitialContactLocation.z = v,
        }
    }
}

/// A doppelganger may copy another record in its own arena. Snapshot the
/// source before resolving the mutable target so self-copy is well defined.
pub(super) enum DopEdit {
    Position([f32; 3]),
    Foundation(bool),
    Packed(i32),
    Frame(u32),
    Animation(u32),
    Scale(f32),
    TileX(i32),
    TileY(i32),
    Model(GraphicObjectHandle),
}

impl DopEdit {
    pub(super) fn apply(self, world: &mut World, target: u64) {
        let Some(d) = doppelganger_id(target).and_then(|id| world.doppelganger_mut(id)) else { return };
        let x = &mut d.complex;
        match self {
            Self::Position(pos) => {
                for (row, v) in x.mTransformation.m.iter_mut().zip(pos) {
                    row[3] = v;
                }
            }
            Self::Foundation(v) => x.mIsFoundation = v,
            Self::Packed(v) => x.mPackedHitPoints = v,
            Self::Frame(v) => x.mFrame = v,
            Self::Animation(v) => x.mAnimation = v,
            Self::Scale(v) => x.mScale = v,
            Self::TileX(v) => x.mTileX = v,
            Self::TileY(v) => x.mTileY = v,
            Self::Model(v) => x.mModel = v,
        }
    }
}

pub(super) fn finish_fractions(world: &mut World, unit: u64) {
    let Some(u) = rec::unit_in(world, unit) else { return };
    let stats = world.upgrade(crate::ids::StatsHandle::opt_u64(u.unit.mStats));
    let class = u.unit.mUnitClass.and_then(|id| world.class(id));
    let input = crate::units::unit_load::EeUnitsFinishLoadIn {
        max_hit_points: stats.map_or(0, |s| s.fields.mMaxHitPoints),
        flight_time: stats.map_or(0, |s| s.fields.mFlightTime),
        power: stats.map_or(0, |s| s.fields.mPower),
        garrison_capacity: class.map_or(0, |c| c.fields.mGarrisonCapacity),
    };
    if let Some(u) = rec::unit_mut_in(world, unit) {
        crate::units::unit_load::finish_fractions(&mut u.complex, &input);
    }
}

pub(super) enum RecordEdit<'a> {
    Unit(UnitEdit<'a>),
    Doppelganger(DopEdit),
    PackAmount { source: u64, resource: bool },
    SeenComplex { source: u64, model: GraphicObjectHandle },
    CopyView(u64),
    FinishFractions,
    ClassDeletability,
}

impl RecordEdit<'_> {
    /// Shared commit point for live loads and repairs. Resolve links and change
    /// the target under one borrow, after all technology and goal callbacks.
    #[cfg(not(test))]
    pub(super) fn commit(self, target: u64) {
        crate::world::game_hooks::with_world_mut(|world| self.apply(world, target));
    }

    pub(super) fn apply(self, world: &mut World, target: u64) {
        match self {
            Self::Unit(edit) => {
                if let Some(u) = rec::unit_mut_in(world, target) {
                    edit.apply(u);
                }
            }
            Self::Doppelganger(edit) => edit.apply(world, target),
            Self::PackAmount { source, resource } => {
                let u = rec::unit_in(world, source);
                let amount = if resource {
                    u.map_or(0, |v| v.unit.mResourceAmount) | i32::MIN
                } else {
                    u.map_or(0, |v| v.unit.mHitPoints)
                };
                DopEdit::Packed(amount).apply(world, target);
            }
            Self::SeenComplex { source, model } => {
                let Some(id) = doppelganger_id(target) else { return };
                let mut view = world.doppelganger(id).map(|d| d.complex).unwrap_or_default();
                let u = rec::unit_in(world, source);
                view.mModel = model;
                view.mFrame = u.map_or(0, |u| u.physical_model.frame);
                view.mAnimation = u.map_or(0, |u| u.complex.mAnimation);
                if u.is_some_and(|u| u.complex.mIsBuilt) {
                    view.mPackedHitPoints |= i32::MIN;
                }
                view.mTransformation = u.map(|u| u.physical_model.location).unwrap_or_default();
                view.mScale = u.map_or(0., |u| u.physical_model.scale);
                view.mIsFoundation = u.is_some_and(|u| {
                    u.rts.mObjectKind.mValue == crate::units::kinds::EE_OBJECT_COMPLEX_UNIT && u.complex.mIsFoundation
                });
                if let Some(d) = world.doppelganger_mut(id) {
                    d.complex = view;
                }
            }
            Self::CopyView(source) => {
                let view = doppelganger_id(source).and_then(|id| world.doppelganger(id)).map(|d| d.complex);
                if let Some(d) = doppelganger_id(target).and_then(|id| world.doppelganger_mut(id)) {
                    d.complex = view.unwrap_or_else(|| crate::units::obj_fields::EeUnitsComplexDopFields {
                        mTransformation: d.complex.mTransformation,
                        ..Default::default()
                    });
                }
            }
            Self::FinishFractions => finish_fractions(world, target),
            Self::ClassDeletability => {
                let deletable = rec::unit_in(world, target)
                    .and_then(|u| world.class(u.unit.mUnitClass?))
                    .is_some_and(|c| c.fields.mIsDeletable);
                if let Some(u) = rec::unit_mut_in(world, target) {
                    u.complex.mIsDeletable = deletable;
                }
            }
        }
    }
}

pub(super) enum SaveQuery {
    TurretCount,
    TurretAngle(usize),
    GoalQueueCount,
    Herd,
    CitizenCount,
    CitizenValid(usize),
    CitizenId(usize),
    IgnoredCount,
    IgnoredTileX(usize),
    IgnoredTileY(usize),
    IgnoredFromX(usize),
    IgnoredFromY(usize),
    IgnoredUnitId(usize),
    IgnoredTime(usize),
    HasClass,
    ClassScale,
    LastAttacker,
    Owner,
}

impl SaveQuery {
    /// Only the requested scalar is written. Some callers pass the angle
    /// index in the integer channel and read the result from the float channel.
    pub(super) fn read(self, world: &World, unit: u64, io: &mut crate::units::unit_save::EeUnitsUnitSaveIo) {
        let u = rec::unit_in(world, unit);
        let x = u.map(|u| &u.complex);
        let citizen = |i: usize| world.units().get(x?.mCitizenBuildQueue[i]?);
        match self {
            Self::TurretAngle(i) => io.f = x.map_or(0.0, |x| x.mTurretAngles[i]),
            Self::ClassScale => io.f = u.and_then(|u| world.class(u.unit.mUnitClass?)).map_or(0.0, |c| c.fields.mScale),
            Self::TurretCount => {
                io.i = x.filter(|x| !x.mTurretAngles.is_empty()).map_or(0, |x| i64::from(x.mNumTurretAngles))
            }
            Self::GoalQueueCount => io.i = u.map_or(0, |u| u.goal_queues().len() as i64),
            Self::Herd => io.i = i64::from(x.is_some_and(|x| x.mHerd.is_some())),
            Self::CitizenCount => io.i = x.map_or(0, |x| x.mCitizenBuildQueue.len() as i64),
            Self::CitizenValid(i) => io.i = i64::from(citizen(i).is_some_and(|t| t.rts.mIsValid)),
            Self::CitizenId(i) => io.i = citizen(i).map_or(0, |t| i64::from(t.rts.mUnitID)),
            Self::IgnoredCount => io.i = x.map_or(0, |x| x.mIgnoredTargets.len() as i64),
            Self::IgnoredTileX(i) => io.i = x.map_or(0, |x| i64::from(x.mIgnoredTargets[i].mTileX)),
            Self::IgnoredTileY(i) => io.i = x.map_or(0, |x| i64::from(x.mIgnoredTargets[i].mTileY)),
            Self::IgnoredFromX(i) => io.i = x.map_or(0, |x| i64::from(x.mIgnoredTargets[i].mFromX)),
            Self::IgnoredFromY(i) => io.i = x.map_or(0, |x| i64::from(x.mIgnoredTargets[i].mFromY)),
            Self::IgnoredUnitId(i) => io.i = x.map_or(0, |x| i64::from(x.mIgnoredTargets[i].mUnitID)),
            Self::IgnoredTime(i) => io.i = x.map_or(0, |x| i64::from(x.mIgnoredTargets[i].mTime)),
            Self::HasClass => io.i = i64::from(u.is_some_and(|u| u.unit.mUnitClass.is_some())),
            Self::LastAttacker => io.i = i64::from(x.is_some_and(|x| x.mLastAttacker.is_some())),
            Self::Owner => io.i = i64::from(x.is_some_and(|x| x.mOwner.is_some())),
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::units::unit_save::EeUnitsUnitSaveIo;
    use crate::world::unit_fields::EeUnitsIgnoredTarget;

    #[test]
    fn loaded_ids_remain_pending_until_repair_and_clears_reset_both_lists() {
        use UnitEdit::*;
        let mut unit = Unit::new(true);
        unit.complex.mUnitVariables = vec![0; 2];
        let entry = EeUnitsProductionEntry { mTechnology: 42, mFlag: -1 };
        for edit in [PushCitizen(91), PushCargo(45), ResizeHeld(2), Held(1, 23), Variable(1, -42), PushBuild(entry)] {
            edit.apply(&mut unit);
        }
        let pending = unit.pending_load_refs().unwrap();
        assert_eq!(pending.citizen_build_queue, [91]);
        assert_eq!(pending.cargo, [45]);
        assert_eq!(pending.held_units, [0, 23]);
        assert_eq!(unit.complex.mHeldUnits, [None, None]);
        assert_eq!(unit.complex.mCitizenBuildQueue, [None]);
        assert_eq!(unit.complex.mUnitVariables, [0, -42]);
        assert_eq!(unit.complex.mBuildQueue, [entry]);
        for edit in [ClearCitizens, ClearCargo, BuildQueue(Vec::new()), EraseHeld(0)] {
            edit.apply(&mut unit);
        }
        assert!(unit.complex.mCitizenBuildQueue.is_empty());
        let pending = unit.pending_load_refs().unwrap();
        assert!(pending.citizen_build_queue.is_empty() && pending.cargo.is_empty());
        assert_eq!(unit.complex.mHeldUnits, [None]);
        let mut buffer = RepairBuffers { cargo: vec![None], ..Default::default() };
        RestoreCargo(&mut buffer).apply(&mut unit);
        assert!(buffer.cargo.is_empty());
        assert!(unit.complex.mBuildQueue.is_empty());
        BuildQueue(vec![entry]).apply(&mut unit);
        assert_eq!(unit.complex.mBuildQueue, [entry]);
        assert_eq!(unit.complex.mCargo, [None]);
    }

    #[test]
    fn save_queries_resolve_citizens_in_the_supplied_world_and_preserve_scalar_widths() {
        use SaveQuery::*;
        let mut w = World::new();
        let mut target = Box::new(Unit::new(true));
        target.rts.mIsValid = true;
        target.rts.mUnitID = u32::MAX - 1;
        let (id, _) = w.units_mut().insert(target, false);
        let mut u = Box::new(Unit::new(true));
        u.complex.mCitizenBuildQueue = vec![Some(id), None];
        u.complex.mNumTurretAngles = 2;
        u.complex.mIgnoredTargets.push(EeUnitsIgnoredTarget {
            mTileX: -3,
            mTileY: 5,
            mFromX: 71,
            mFromY: -1,
            mUnitID: u32::MAX,
            mTime: 33,
        });
        UnitEdit::Turrets(vec![1.0, 2.0]).apply(&mut u);
        UnitEdit::TurretAngle(1, -3.25).apply(&mut u);
        let (_, h) = w.units_mut().insert(u, false);
        let mut io = EeUnitsUnitSaveIo { i: 1, f: 0.0, b: 7 };
        TurretAngle(1).read(&w, h, &mut io);
        assert_eq!((io.i, io.f, io.b), (1, -3.25, 7));
        for (q, expected) in [
            (CitizenCount, 2),
            (CitizenId(0), i64::from(u32::MAX - 1)),
            (CitizenValid(0), 1),
            (CitizenValid(1), 0),
            (IgnoredCount, 1),
            (IgnoredTileX(0), -3),
            (IgnoredTileY(0), 5),
            (IgnoredFromX(0), 71),
            (IgnoredFromY(0), -1),
            (IgnoredUnitId(0), i64::from(u32::MAX)),
            (IgnoredTime(0), 33),
            (TurretCount, 2),
            (HasClass, 0),
            (Herd, 0),
            (LastAttacker, 0),
            (Owner, 0),
            (GoalQueueCount, 0),
        ] {
            q.read(&w, h, &mut io);
            assert_eq!(io.i, expected);
            assert_eq!((io.f, io.b), (-3.25, 7));
        }
        ClassScale.read(&w, h, &mut io);
        assert_eq!(io.f, 0.0);
        CitizenId(0).read(&World::new(), h, &mut io);
        assert_eq!(io.i, 0);
        RecordEdit::Unit(UnitEdit::ClearTurrets).apply(&mut w, h);
        rec::unit_mut_in(&mut w, h).unwrap().complex.mIgnoredTargets.clear();
        TurretCount.read(&w, h, &mut io);
        assert_eq!(io.i, 0);
        IgnoredCount.read(&w, h, &mut io);
        assert_eq!(io.i, 0);
    }

    #[test]
    fn live_fields_stay_on_the_target_and_fraction_repair_uses_class_defaults() {
        use UnitEdit::*;
        let mut w = World::new();
        let (_, h) = w.units_mut().insert(Box::new(Unit::new(true)), false);
        let half = 0.5_f32.to_bits() as i32;
        for e in [
            Patrol(None),
            CurrentResearch(-2),
            Behavior(None),
            Herd(None),
            ClearOwner,
            ClearLastAttacker,
            PhysicsAction(u32::MAX),
            ProductionTime(3),
            WeaponTag(84),
            ClearReleasedEffects,
            AreaEffects(3),
            RottingTime(-3),
            Resource(50),
        ] {
            RecordEdit::Unit(e).apply(&mut w, h);
        }
        let x = &mut rec::unit_mut_in(&mut w, h).unwrap().complex;
        x.mFlightTime = half;
        x.mGarrisonCount = half;
        x.mLastHitPoints = 0;
        x.mPower = 0;
        RecordEdit::ClassDeletability.apply(&mut w, h);
        RecordEdit::FinishFractions.apply(&mut w, h);
        let u = rec::unit_in(&w, h).unwrap();
        let x = &u.complex;
        assert!(!x.mIsDeletable);
        assert_eq!((x.mLastHitPoints, x.mFlightTime, x.mGarrisonCount, x.mPower), (0, 1, 1, 0));
        assert_eq!((x.mCurrentPhysicsAction, x.mCurrentResearch, x.mProductionTime), (u32::MAX, -2, 3));
        assert_eq!((x.mWeaponTagPoint, x.mNumAreaEffects, x.mRottingAwayTime, u.unit.mResourceAmount), (84, 3, -3, 50));
    }

    #[test]
    fn doppelganger_copies_the_seen_unit_and_can_copy_its_own_transform() {
        let mut w = World::new();
        let mut u = Box::new(Unit::new(true));
        u.rts.mObjectKind.mValue = crate::units::kinds::EE_OBJECT_COMPLEX_UNIT;
        u.complex.mIsFoundation = true;
        u.unit.mResourceAmount = 55;
        u.unit.mHitPoints = 9;
        u.physical_model.frame = 11;
        u.physical_model.scale = 1.25;
        u.complex.mAnimation = 48;
        let (_, source) = w.units_mut().insert(u, false);
        let id = w.register_doppelganger(Default::default());
        let h = id.to_raw();
        RecordEdit::PackAmount { source, resource: true }.apply(&mut w, h);
        RecordEdit::SeenComplex { source, model: GraphicObjectHandle::from_raw(37) }.apply(&mut w, h);
        let d = &w.doppelganger(id).unwrap().complex;
        assert!(d.mIsFoundation);
        assert_eq!(d.mModel.raw(), 37);
        assert_eq!((d.mPackedHitPoints, d.mFrame, d.mAnimation, d.mScale), (i32::MIN | 55, 11, 48, 1.25));
        RecordEdit::PackAmount { source, resource: false }.apply(&mut w, h);
        crate::units::dop_file::place_simple(&mut w.doppelganger_mut(id).unwrap().complex, 0.);
        for edit in [
            DopEdit::TileX(-10000),
            DopEdit::TileY(8),
            DopEdit::Model(GraphicObjectHandle::NONE),
            DopEdit::Position([1.0, 2.0, 3.0]),
        ] {
            RecordEdit::Doppelganger(edit).apply(&mut w, h);
        }
        RecordEdit::CopyView(h).apply(&mut w, h);
        let other = w.register_doppelganger(Default::default());
        RecordEdit::CopyView(h).apply(&mut w, other.to_raw());
        assert_eq!(w.doppelganger(other).unwrap().complex, w.doppelganger(id).unwrap().complex);
        RecordEdit::CopyView(0).apply(&mut w, other.to_raw());
        assert_eq!(
            w.doppelganger(other).unwrap().complex.mTransformation,
            w.doppelganger(id).unwrap().complex.mTransformation
        );
        let d = &w.doppelganger(id).unwrap().complex;
        assert_eq!((d.mTileX, d.mTileY, d.mScale, d.mPackedHitPoints), (-10000, 8, 0.0, i32::MIN | 9));
        let m = &d.mTransformation.m;
        assert_eq!([m[0][3], m[1][3], m[2][3]], [1.0, 2.0, 3.0]);
    }

    #[test]
    fn loaded_waypoints_require_complex_storage_and_keep_the_model_transform() {
        use UnitEdit::*;
        let mut u = Unit::new(true);
        let mut t = GeTransformation::IDENTITY;
        t.m[1][3] = -4.0;
        Location(t).apply(&mut u);
        Scale(1.25).apply(&mut u);
        let point = EeUnitsWaypoint { distance: 5.0, ..Default::default() };
        PushWaypoint(point).apply(&mut u);
        assert!(u.waypoints.is_none());
        u.waypoints = Some(Box::default());
        PushWaypoint(point).apply(&mut u);
        assert_eq!(u.waypoints.as_ref().unwrap().front().unwrap().distance, 5.0);
        ClearWaypoints.apply(&mut u);
        assert!(u.waypoints.as_ref().unwrap().is_empty());
        assert_eq!(u.physical_model.location.m[1][3], -4.0);
        assert_eq!(u.physical_model.scale, 1.25);
    }

    #[test]
    fn decoded_parts_update_only_the_selected_components() {
        use UnitEdit::*;
        let mut u = Unit::new(true);
        for edit in [
            ConversionEffect(9),
            HealEffect(10),
            FireEffect(11),
            Pair([5.0, -2.0]),
            Color([0.25, 0.5, 0.75]),
            ProjectileStart(Ge3DPoint { x: 7.0, ..Default::default() }),
            LastMapPosition(Ge3DPoint { y: 8.0, ..Default::default() }),
            AngularVelocity(GeOrientation { roll: -1.0, ..Default::default() }),
            Orientation(GeOrientation { pitch: 1.0, ..Default::default() }),
            ContactX(1.0),
            ContactY(2.0),
            ContactZ(3.0),
            ContactY(-2.0),
        ] {
            edit.apply(&mut u);
        }
        let x = &u.complex;
        assert_eq!((x.mConversionEffect.mValue, x.mHealEffect.mValue, x.mFireEffect.mValue), (9, 10, 11));
        assert_eq!((x.mU0DC.x, x.mU0DC.y), (5.0, -2.0));
        assert_eq!((x.mColor.red, x.mColor.green, x.mColor.blue), (0.25, 0.5, 0.75));
        assert_eq!(
            (x.mProjectileStart.x, x.mLastMapPosition.y, x.mAngularVelocity.roll, x.mOrientation.pitch),
            (7.0, 8.0, -1.0, 1.0)
        );
        assert_eq!(x.mInitialContactLocation, Ge3DPoint { x: 1.0, y: -2.0, z: 3.0 });
    }
}
