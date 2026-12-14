//! World-backed class operations and atomic edits to unit fields.

use crate::units::actions::*;
use crate::units::rec::with_units_mut;
use crate::units::update::*;
use crate::world::view::{UnitView, WorldRead, WorldView};

/// `kUnitAINoHeading`: no initial contact heading
const NO_HEADING: f32 = -10000.0;

fn class_view<'t>(t: &'t WorldRead, class_handle: u64) -> Option<crate::world::view::ClassView<'t>> {
    crate::units::rec::class_view(t, class_handle)
}

fn with_read<R>(f: impl FnOnce(&WorldRead) -> R) -> R {
    crate::units::rec::with_read(f)
}

pub struct ViewUpdateHost<'h> {
    pub host: &'h EeUnitsUpdateHost<'h>,
    pub unit: u64,
    #[cfg(not(test))]
    pub(crate) queries: crate::units::unit_queries::UnitQueries,
}

#[cfg(not(test))]
impl std::ops::Deref for ViewUpdateHost<'_> {
    type Target = crate::units::unit_queries::UnitQueries;
    fn deref(&self) -> &Self::Target {
        &self.queries
    }
}

impl UpdateHost for ViewUpdateHost<'_> {
    fn act(&mut self, code: i32, a: i64, b: i64) -> i64 {
        // the C++ host's note of every operation (TEST ONLY: USST kinds 12, 13), then its compound cases split into
        // their statements (upd_split.rs), which are not noted
        crate::units::notes::host_op(code, ActionNote::ReleaseHealEffect as i32, a, b);
        if let Some(r) = crate::units::upd_split::split(&mut RawUpdateHost(self.host), code, a) {
            return r;
        }
        crate::units::upd_split::UpdSplitHost::act(&mut RawUpdateHost(self.host), code, a, b)
    }
}

/// The C++ update host's operations as they are (upd_split.rs's statements).
struct RawUpdateHost<'h>(&'h EeUnitsUpdateHost<'h>);

impl crate::units::upd_split::UpdSplitHost for RawUpdateHost<'_> {
    fn act(&mut self, code: i32, a: i64, b: i64) -> i64 {
        let mut c = self.0.ctx.get();
        // the record reads and stores and the one-call members first (cu_view.rs)
        #[cfg(not(test))]
        if let Some(v) = crate::units::cu_view::upd_act_view(&mut c, code, a, b) {
            self.0.ctx.set(c);
            return v;
        }
        let r = (self.0.act)(&mut c, code, a, b);
        self.0.ctx.set(c);
        r
    }

    #[cfg(not(test))]
    fn location_matrix(&mut self) -> [f32; 16] {
        let unit = self.0.ctx.get().mUnit as u64;
        let m = crate::units::rec::with_unit(unit, |u| u.physical_model.location.m).unwrap_or_default();
        [
            m[0][0], m[0][1], m[0][2], m[0][3], m[1][0], m[1][1], m[1][2], m[1][3], m[2][0], m[2][1], m[2][2], m[2][3],
            m[3][0], m[3][1], m[3][2], m[3][3],
        ]
    }

    #[cfg(not(test))]
    fn location(&mut self) -> [f32; 3] {
        let unit = self.0.ctx.get().mUnit as u64;
        crate::units::rec::with_unit(unit, |u| {
            let m = &u.physical_model.location.m;
            [m[0][3], m[1][3], m[2][3]]
        })
        .unwrap_or([0.0; 3])
    }

    #[cfg(not(test))]
    fn set_contact_location(&mut self, point: [f32; 3]) {
        let unit = self.0.ctx.get().mUnit as u64;
        crate::units::rec::with_unit_mut(unit, |x| {
            let cur = &mut x.complex.mInitialContactLocation;
            if !(cur.x == point[0] && cur.y == point[1] && cur.z == point[2]) {
                (cur.x, cur.y, cur.z) = (point[0], point[1], point[2]);
            }
        });
    }

    #[cfg(not(test))]
    fn contact_location(&mut self) -> [f32; 3] {
        let unit = self.0.ctx.get().mUnit as u64;
        let cur = crate::units::rec::with_unit(unit, |x| x.complex.mInitialContactLocation).unwrap_or_default();
        [cur.x, cur.y, cur.z]
    }

    #[cfg(not(test))]
    fn store_contact_location(&mut self, point: [f32; 3]) {
        let unit = self.0.ctx.get().mUnit as u64;
        crate::units::rec::with_unit_mut(unit, |x| {
            x.complex.mInitialContactLocation =
                ee_base::math::types::Ge3DPoint { x: point[0], y: point[1], z: point[2] };
        });
    }
}

fn halt_unit(unit: &mut crate::world::unit::Unit, bc: f32, action: Option<u32>) {
    let cx = &mut unit.complex;
    if let Some(a) = action {
        cx.mCurrentPhysicsAction = a;
    }
    // (the setter's "when it differs" test keeps a -0.0)
    if cx.mVelocity != 0.0 {
        cx.mVelocity = 0.0;
    }
    cx.mF21C = if 0.0 > bc { 0.0 } else { bc };
    cx.mAngularVelocity = ee_base::math::types::GeOrientation { yaw: 0.0, pitch: 0.0, roll: 0.0 };
}

/// [`halt`] operating directly on `w`.
pub fn halt_in(w: &mut crate::World, u: &UnitView<'_>, action: Option<u32>) {
    let bc = u.stats().map_or(0.0, |s| s.upgrade().fields.mBC);
    let Some(id) = u.unit_id() else { return };
    if let Some(unit) = w.units_mut().get_mut(id) {
        halt_unit(unit, bc, action);
    }
}

/// `mAngularVelocity = GEOrientation(0, 0, 0)` and `SetVelocity(0.0f)` (its `mF21C` the stats' `mBC` when that is
/// not below 0: `max(0.0f, mBC)`), after `SetCurrentPhysicsAction(action)` when one is given: the unit stopped (the
/// update host's `STOP`, the goal host's `HALT`).
pub fn halt(u: &UnitView<'_>, action: Option<u32>) {
    let bc = u.stats().map_or(0.0, |s| s.upgrade().fields.mBC);
    let Some(id) = u.unit_id() else { return };
    with_units_mut(|units| {
        if let Some(unit) = units.get_mut(id) {
            halt_unit(unit, bc, action);
        }
    });
}

/// The values needed for a store are resolved before writing the capture note.
/// No game callbacks run while the destination or related parts are borrowed.
#[derive(Clone, Copy)]
pub(super) enum UnitStore {
    Halt(f32),
    PartsRotting(i32),
    HealDelay(f32),
    Ammunition(u32),
    LastHitPoints,
    ConversionStart(u32),
    FlightTime(i32),
    PhysicsOrder(u32),
    GrazeTime(u32),
    WorkTimer(i32),
    PhysicsAction(u32),
    SearchTimer(i32),
    NextTrigger(u32),
    Pause,
    ClearHeading,
    Rotting(i32),
    ClearArrived,
    ResourceAmount(i32),
    ProductionTime(i32),
    ClearShiftQueued,
    ExitingUnit(i32),
    ClearF220,
    Commandable(bool),
}

impl UnitStore {
    #[cfg(not(test))]
    pub(super) fn commit_update(self, unit: u64, trace: i32, value: i64) {
        let note = crate::units::notes::noting().then_some((trace, value, 0));
        if !PendingStore::Ready(self).commit(unit, 0, note) {
            // The host recorded attempted edits on units removed earlier in the tick too.
            crate::units::notes::update(trace, value, 0);
        }
    }

    fn apply_in(self, world: &mut crate::World, unit: u64, note: Option<(i32, i64, i64)>) -> bool {
        let Some(id) = world.units().id_of_handle(unit) else { return false };
        if world.units().get(id).is_none_or(|u| u.rts.mObjectKind.mValue != crate::units::kinds::EE_OBJECT_COMPLEX_UNIT)
        {
            return false;
        }
        if let Some((code, a, b)) = note {
            let notes = &mut world.unit_diagnostics.notes;
            if code >= ActionNote::ReleaseHealEffect as i32 {
                notes.action(code, a, b);
            } else {
                notes.update(code, a, b);
            }
        }
        let entry = world.units_mut().get_mut(id).expect("validated unit, no intervening callbacks");
        let c = &mut entry.complex;
        match self {
            Self::Halt(bc) => halt_unit(entry, bc, None),
            Self::PartsRotting(time) => {
                let mut next = c.mNextPart;
                while let Some(part) = next.and_then(|id| world.units_mut().get_mut(id)) {
                    part.complex.mRottingAwayTime = time;
                    next = part.complex.mNextPart;
                }
            }
            Self::HealDelay(delay) => {
                if c.mHealSearchTimer != delay {
                    c.mHealSearchTimer = delay;
                }
            }
            Self::Ammunition(v) => c.mAmmunition = v,
            Self::LastHitPoints => c.mLastHitPoints = entry.unit.mHitPoints,
            Self::ConversionStart(v) => c.mConversionStartTime = v,
            Self::FlightTime(v) => c.mFlightTime = v,
            Self::PhysicsOrder(v) => c.mCurrentPhysicsOrder = v,
            Self::GrazeTime(v) => c.mGrazeTime = v,
            Self::WorkTimer(v) => c.mWorkTimer = v,
            Self::PhysicsAction(v) => c.mCurrentPhysicsAction = v,
            Self::SearchTimer(v) => c.mTargetSearchTimer = v,
            Self::NextTrigger(v) => c.mNextTriggerTime = v,
            Self::Pause => c.mIsAnimationPaused = true,
            Self::ClearHeading => c.mInitialContactHeading = NO_HEADING,
            Self::Rotting(v) => c.mRottingAwayTime = v,
            Self::ClearArrived => c.mHasArrived = false,
            Self::ResourceAmount(v) => entry.unit.mResourceAmount = v,
            Self::ProductionTime(v) => c.mProductionTime = v,
            Self::ClearShiftQueued => c.mHasShiftQueuedBuild = false,
            Self::ExitingUnit(v) => c.mExitingUnitID = v,
            Self::ClearF220 => {
                if c.mF220 != 0.0 {
                    c.mF220 = 0.0;
                }
            }
            Self::Commandable(v) => c.mIsCommandable = v,
        }
        true
    }
}

/// Operations that read the dispatching class or live stats resolve their
/// arguments under the same borrow as the store.
pub(super) enum PendingStore {
    Ready(UnitStore),
    HealDelay,
    Ammunition,
    FlightTime,
    ConversionStart,
    Halt,
}

impl PendingStore {
    #[cfg(not(test))]
    pub(super) fn commit(self, unit: u64, class_handle: u64, note: Option<(i32, i64, i64)>) -> bool {
        crate::world::game_hooks::with_world_mut(|world| {
            self.resolve(world, unit, class_handle).is_some_and(|edit| edit.apply_in(world, unit, note))
        })
    }

    fn resolve(self, world: &crate::World, unit: u64, class: u64) -> Option<UnitStore> {
        let host = || crate::world::ClassView::from_world_handle(world, class);
        let stats = || {
            let u = UnitView::from_world_handle(world, unit)?;
            if !u.is_complex() {
                return None;
            }
            u.stats()
        };
        Some(match self {
            Self::Ready(edit) => edit,
            Self::HealDelay => UnitStore::HealDelay(host()?.unit_class().fields.mHealDelay),
            Self::Ammunition => UnitStore::Ammunition(host()?.unit_class().fields.mAmmunition as u32),
            Self::FlightTime => UnitStore::FlightTime(stats()?.upgrade().fields.mFlightTime),
            Self::ConversionStart => {
                UnitStore::ConversionStart(WorldView::from_world(world).map_or(0, |v| v.game_time() as u32))
            }
            Self::Halt => UnitStore::Halt(stats().map_or(0.0, |s| s.upgrade().fields.mBC)),
        })
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn plain_stores_preserve_action_and_update_digests() {
        use crate::world::unit::Unit;
        let mut world = crate::World::new();
        let mut target = Box::new(Unit::new(true));
        target.rts.mObjectKind.mValue = crate::units::kinds::EE_OBJECT_COMPLEX_UNIT;
        target.unit.mHitPoints = 37;
        target.complex.mF220 = -0.0;
        let (id, handle) = world.units_mut().insert(target, true);
        let (_, plain) = world.units_mut().insert(Box::new(Unit::new(false)), false);

        let mut expected = crate::units::notes::Notes::default();
        expected.action_begin(47);
        world.unit_diagnostics.notes.action_begin(47);
        for (edit, code, a, b) in [
            (UnitStore::LastHitPoints, 20, 0, 1),
            (UnitStore::WorkTimer(-3), ActionNote::SetWorkTimer as i32, -3, 0),
            (UnitStore::WorkTimer(77), 59, 77, 8),
            (UnitStore::ClearF220, ActionNote::ClearF220 as i32, 5, -1),
        ] {
            let note = Some((code, a, b));
            assert!(!edit.apply_in(&mut world, plain, note));
            assert!(edit.apply_in(&mut world, handle, note));
        }
        expected.update(20, 0, 1);
        expected.action(ActionNote::SetWorkTimer as i32, -3, 0);
        expected.update(59, 77, 8);
        expected.action(ActionNote::ClearF220 as i32, 5, -1);
        let target = &world.units().get(id).unwrap().complex;
        assert_eq!(target.mLastHitPoints, 37);
        assert_eq!(target.mWorkTimer, 77);
        assert!(target.mF220.is_sign_negative());
        world.units_mut().remove(id);
        assert!(!UnitStore::LastHitPoints.apply_in(&mut world, handle, Some((20, 0, 1))));
        let actual = &mut world.unit_diagnostics.notes;
        actual.action_end();
        actual.update_commit(47);
        expected.action_end();
        expected.update_commit(47);
        assert_eq!(actual.commit(11), expected.commit(11));
    }

    #[test]
    fn linked_stores_use_the_host_class_and_only_visit_following_parts() {
        let mut world = crate::World::new();
        let mut class = crate::world::UnitClass::new();
        class.fields.mAmmunition = -1;
        class.fields.mHealDelay = 0.0;
        let class = world.unit_classes_mut().insert(crate::ids::ClassId::new(7), class);
        let mut unit = Box::new(crate::world::Unit::new(true));
        unit.rts.mObjectKind.mValue = crate::units::kinds::EE_OBJECT_COMPLEX_UNIT;
        unit.complex.mHealSearchTimer = -0.0;
        unit.complex.mRottingAwayTime = 11;
        let (root, handle) = world.units_mut().insert(unit, true);
        let (first, _) = world.units_mut().insert(Box::new(crate::world::Unit::new(true)), false);
        let (last, _) = world.units_mut().insert(Box::new(crate::world::Unit::new(true)), false);
        world.units_mut().get_mut(root).unwrap().complex.mNextPart = Some(first);
        world.units_mut().get_mut(first).unwrap().complex.mNextPart = Some(last);
        assert!(PendingStore::Ammunition.resolve(&world, handle, 0).is_none());
        assert!(PendingStore::FlightTime.resolve(&world, handle, class).is_none());
        let parts = UnitStore::PartsRotting(-42);
        for pending in [PendingStore::HealDelay, PendingStore::Ammunition, PendingStore::Ready(parts)] {
            let edit = pending.resolve(&world, handle, class).unwrap();
            assert!(edit.apply_in(&mut world, handle, None));
        }
        let cx = &world.units().get(root).unwrap().complex;
        assert_eq!(cx.mAmmunition, u32::MAX);
        assert!(cx.mHealSearchTimer.is_sign_negative());
        assert_eq!(cx.mRottingAwayTime, 11);
        for part in [first, last] {
            assert_eq!(world.units().get(part).unwrap().complex.mRottingAwayTime, -42);
        }
    }

    #[test]
    fn graze_time_preserves_unsigned_time_and_ignores_missing_units() {
        let mut world = crate::World::new();
        assert!(!UnitStore::GrazeTime(100).apply_in(&mut world, 0, None));
        let mut unit = Box::new(crate::world::Unit::new(true));
        unit.rts.mObjectKind.mValue = crate::units::kinds::EE_OBJECT_COMPLEX_UNIT;
        let (id, handle) = world.units_mut().insert(unit, true);
        assert!(UnitStore::GrazeTime(u32::MAX).apply_in(&mut world, handle, None));
        assert_eq!(world.units().get(id).unwrap().complex.mGrazeTime, u32::MAX);
    }
}
