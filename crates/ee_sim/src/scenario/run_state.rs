//! An effect run's own values (game core lane, round 17, second pass): the points and transformations
//! `EESMEffectRun` (Scenario Manager/EESMEffect.cpp) kept between its world calls, the run's record now (its second
//! base, right after the host context). The statements that only set or read them are [`op`]'s; the C++ statements
//! that hand them to a C++ call read the record in place.

// the record keeps the C++ member names
#![allow(non_snake_case)]

use crate::scenario::world_route::WorldOp;
use std::ffi::c_void;

use ee_base::math::types::{Ge2DPoint, Ge3DPoint, GeTransformation};

use crate::units::group_obj::EeUnitsGroup;

use crate::scenario::world_route::ee_scenario_f32_bits as bits;

/// The run's values (`EESMEffectRun`'s second base): the calamity's point, the camera move's end and start, the task
/// placement's point, the unit's transformation and the terrain's roll and pitch, the facing's transformation and
/// point, the ground's transformation, Create Units' location and transformation; the group, found units and held unit.
#[derive(Debug, PartialEq)]
pub struct EeScenarioRunState {
    pub mPoint: Ge3DPoint,
    pub mEnd: Ge3DPoint,
    pub mStart: Ge3DPoint,
    pub mPlace: Ge2DPoint,
    pub mTransformation: GeTransformation,
    pub mRoll: f32,
    pub mPitch: f32,
    pub mFace: GeTransformation,
    pub mFacePoint: Ge3DPoint,
    pub mGround: GeTransformation,
    pub mCreateLocation: Ge2DPoint,
    pub mCreateTransform: GeTransformation,
    /// the run's active group (an `EEActiveGroup*`: the record is its head), the citizen and the naval citizen its
    /// search found (`EEComplexUnit*`s), the unit a kill holds (an `EEUnit*`); scenario/RTS round 5: their
    /// statements are host_native.rs's
    pub mGroup: *mut EeUnitsGroup,
    pub mFound: [*mut c_void; 2],
    pub mHeld: *mut c_void,
    /// The calamity's class.
    pub mCalamity: u64,
    /// the load goal (a cast of a unit's goal, or a new one), the group's and a unit's new goal, the town patrol's
    /// town (an `EEAIArea*`), group and target (an `EEComplexUnit*`) (sim round 1: were EESMEffectRun's own members;
    /// their statements are host_native.rs's)
    pub mGoal: u64,
    pub mGroupGoal: u64,
    pub mUnitGoal: u64,
    pub mTown: *mut c_void,
    pub mPatrol: Option<crate::ids::PatrolGroupId>,
    pub mPatrolTarget: *mut c_void,
    /// the run's Rust lists (allocated lazily on first use)
    lists: Option<Box<EeScenarioRunLists>>,
}

/// The run's lists (were EESMEffectRun's std::vectors): the units Create Units made (their ids), the
/// load goal's units and the ones its transport refused
/// (`EEComplexUnit*`s).
#[derive(Debug, Default, PartialEq)]
pub struct EeScenarioRunLists {
    pub created: Vec<u32>,
    pub load: Vec<u64>,
    pub rejected: Vec<u64>,
    pub graphic: usize,
    pub node_ids: Vec<i32>,
    pub calamities: Vec<i32>,
    pub tiles: Vec<[i32; 2]>,
    camera_keys: Vec<Option<crate::scenario::store::ScenarioCameraKey>>,
}

impl EeScenarioRunLists {
    /// One-based run-local keys keep a nested effect from aliasing its caller's
    /// transformation. Finishing a key releases its storage even on early exit
    /// when the entire run is dropped.
    pub fn new_camera_key(&mut self) -> usize {
        self.camera_keys.push(Some(Default::default()));
        self.camera_keys.len()
    }

    pub fn camera_key(&mut self, slot: usize) -> Option<&mut crate::scenario::store::ScenarioCameraKey> {
        self.camera_keys.get_mut(slot.checked_sub(1)?)?.as_mut()
    }

    pub fn free_camera_key(&mut self, slot: usize) {
        if let Some(key) = slot.checked_sub(1).and_then(|i| self.camera_keys.get_mut(i)) {
            *key = None;
        }
        while self.camera_keys.last().is_some_and(Option::is_none) {
            self.camera_keys.pop();
        }
    }
}

impl EeScenarioRunState {
    /// The run's lists, made at their first use.
    pub fn lists(&mut self) -> &mut EeScenarioRunLists {
        self.lists.get_or_insert_with(Box::default)
    }
}

impl Default for EeScenarioRunState {
    /// The C++ members' defaults: the points 0, the transformations the identity.
    fn default() -> Self {
        let i = GeTransformation::IDENTITY;
        let p = Ge3DPoint::default();
        EeScenarioRunState {
            mPoint: p,
            mEnd: p,
            mStart: p,
            mPlace: Ge2DPoint::default(),
            mTransformation: i,
            mRoll: 0.0,
            mPitch: 0.0,
            mFace: i,
            mFacePoint: p,
            mGround: i,
            mCreateLocation: Ge2DPoint::default(),
            mCreateTransform: i,
            mGroup: std::ptr::null_mut(),
            mFound: [std::ptr::null_mut(); 2],
            mHeld: std::ptr::null_mut(),
            mCalamity: 0,
            mGoal: 0,
            mGroupGoal: 0,
            mUnitGoal: 0,
            mTown: std::ptr::null_mut(),
            mPatrol: None,
            mPatrolTarget: std::ptr::null_mut(),
            lists: None,
        }
    }
}

/// A new run's values (`EESMEffectRun`'s constructor).
pub fn ee_scenario_run_state_new() -> EeScenarioRunState {
    EeScenarioRunState::default()
}

/// `EESMEffectRun` layout: `EeScenarioHostContext`, `EeScenarioRunState`, `mText`, `mWallPieces`.
#[repr(C)]
pub struct EeScenarioRun {
    pub ctx: crate::scenario::entry::EeScenarioHostContext,
    pub state: EeScenarioRunState,
    pub text: crate::wide_text::WideText,
    pub wall_pieces: Vec<u64>,
}

impl EeScenarioRun {
    /// Creates a new effect run for `effect`.
    pub fn new(effect: *mut c_void) -> Self {
        Self {
            ctx: crate::scenario::entry::EeScenarioHostContext { effect, ..Default::default() },
            state: ee_scenario_run_state_new(),
            text: crate::wide_text::WideText::new(),
            wall_pieces: Vec::new(),
        }
    }
}

impl Drop for EeScenarioRun {
    fn drop(&mut self) {
        crate::scenario::elements::free_wide(&mut self.text);
    }
}

/// `GE3DPoint(t)`: a transformation's translation.
fn position(t: &GeTransformation) -> [f32; 3] {
    [t.m[0][3], t.m[1][3], t.m[2][3]]
}

/// Whether [`op`] answers the world operation `op` (it is an effect run's).
pub fn is_op(op: WorldOp) -> bool {
    matches!(
        op,
        WorldOp::LocationX
            | WorldOp::LocationY
            | WorldOp::LocationSet(..)
            | WorldOp::TFrom(..)
            | WorldOp::PlaceSet(..)
            | WorldOp::PlaceX
            | WorldOp::PlaceY
            | WorldOp::FaceFromUnit(..)
            | WorldOp::FacePoint
            | WorldOp::PointSet(..)
            | WorldOp::TFromUnit(..)
            | WorldOp::TSetX(..)
            | WorldOp::TSetY(..)
            | WorldOp::TSetZ(..)
            | WorldOp::TX
            | WorldOp::TY
            | WorldOp::GroundIdentity
            | WorldOp::GroundPosition
            | WorldOp::CameraPoint(..)
    )
}

/// Apply a run-state operation. Floating-point results are returned as their bits.
/// `location(op, a0)` is the unit's
/// `mPhysicalModel.GetLocation()` the operation names (None: the C++'s NULL complex unit).
pub fn op(
    s: &mut EeScenarioRunState,
    op: WorldOp,
    location: &mut dyn FnMut(WorldOp, i64) -> Option<GeTransformation>,
) -> Option<i64> {
    match op {
        WorldOp::LocationX => return Some(bits(s.mCreateLocation.x)),
        WorldOp::LocationY => return Some(bits(s.mCreateLocation.y)),
        WorldOp::LocationSet(x, y) => s.mCreateLocation = Ge2DPoint { x, y },
        WorldOp::TFrom(handle) => s.mCreateTransform = location(op, handle as i64)?,
        WorldOp::PlaceSet(arg0, arg1) => s.mPlace = Ge2DPoint { x: arg0, y: arg1 },
        WorldOp::PlaceX => return Some(bits(s.mPlace.x)),
        WorldOp::PlaceY => return Some(bits(s.mPlace.y)),
        WorldOp::FaceFromUnit(id) => s.mFace = location(op, i64::from(id))?,
        WorldOp::FacePoint => {
            let [x, y, z] = position(&s.mFace);
            s.mFacePoint = Ge3DPoint { x, y, z };
        }
        WorldOp::PointSet(x, y, z) => s.mPoint = Ge3DPoint { x, y, z },
        WorldOp::TFromUnit(arg0) => s.mTransformation = location(op, arg0.into())?,
        WorldOp::TSetX(arg0) => s.mTransformation.m[0][3] = arg0,
        WorldOp::TSetY(arg0) => s.mTransformation.m[1][3] = arg0,
        WorldOp::TSetZ(arg0) => {
            s.mTransformation.m[2][3] = arg0;
            return Some(bits(s.mTransformation.m[2][3]));
        }
        WorldOp::TX => return Some(bits(s.mTransformation.m[0][3])),
        WorldOp::TY => return Some(bits(s.mTransformation.m[1][3])),
        WorldOp::GroundIdentity => s.mGround = GeTransformation::IDENTITY,
        WorldOp::GroundPosition => {
            let p = position(&s.mTransformation);
            for (row, v) in s.mGround.m.iter_mut().zip(p) {
                row[3] = v;
            }
        }
        WorldOp::CameraPoint(is_start, x, y, z) => {
            let p = Ge3DPoint { x, y, z };
            if is_start {
                s.mStart = p;
            } else {
                s.mEnd = p;
            }
        }
        _ => return None,
    }
    Some(0)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_run_s_values_are_set_and_read_as_the_cpp_did() {
        let mut s = ee_scenario_run_state_new();
        assert_eq!(s.mGround, GeTransformation::IDENTITY);
        let mut t = GeTransformation::IDENTITY;
        t.m[0][3] = 4.0;
        t.m[1][3] = 5.0;
        t.m[2][3] = 6.0;
        let mut loc = |_: WorldOp, id: i64| (id == 7).then_some(t);
        let mut run = |s: &mut EeScenarioRunState, o| op(s, o, &mut loc);
        assert_eq!(run(&mut s, WorldOp::PlaceSet(1.5, 2.5)), Some(0));
        assert_eq!(run(&mut s, WorldOp::PlaceY), Some(bits(2.5)));
        assert_eq!(run(&mut s, WorldOp::TFromUnit(8)), None);
        assert_eq!(run(&mut s, WorldOp::TFromUnit(7)), Some(0));
        assert_eq!(run(&mut s, WorldOp::TSetZ(9.0)), Some(bits(9.0)));
        assert_eq!(run(&mut s, WorldOp::TX), Some(bits(4.0)));
        assert_eq!(run(&mut s, WorldOp::GroundPosition), Some(0));
        assert_eq!(position(&s.mGround), [4.0, 5.0, 9.0]);
        assert_eq!(run(&mut s, WorldOp::FaceFromUnit(7)), Some(0));
        assert_eq!(run(&mut s, WorldOp::FacePoint), Some(0));
        assert_eq!(s.mFacePoint, Ge3DPoint { x: 4.0, y: 5.0, z: 6.0 });
        run(&mut s, WorldOp::CameraPoint(true, 1.0, 2.0, 3.0));
        run(&mut s, WorldOp::CameraPoint(false, 4.0, 5.0, 6.0));
        assert_eq!((s.mStart.z, s.mEnd.x), (3.0, 4.0));
        run(&mut s, WorldOp::LocationSet(0.5, 0.25));
        assert_eq!(run(&mut s, WorldOp::LocationX), Some(bits(0.5)));
        let x = f32::from_bits(0x7fc0_1234);
        assert_eq!(run(&mut s, WorldOp::TSetX(x)), Some(0));
        assert_eq!(run(&mut s, WorldOp::TSetY(-0.0)), Some(0));
        assert_eq!(run(&mut s, WorldOp::TX), Some(bits(x)));
        assert_eq!(run(&mut s, WorldOp::TY), Some(bits(-0.0)));
        assert_eq!(run(&mut s, WorldOp::GroundIdentity), Some(0));
        assert_eq!(s.mGround, GeTransformation::IDENTITY);
        assert_eq!(run(&mut s, WorldOp::Detach(0)), None);
        assert!(is_op(WorldOp::TY) && !is_op(WorldOp::Detach(0)));
    }
}

#[test]
fn nested_effects_stage_independent_camera_keys() {
    let mut outer = EeScenarioRunState::default();
    let slot = outer.lists().new_camera_key();
    let key = outer.lists().camera_key(slot).unwrap();
    key.rate = 0.125;
    key.offset_turn.set_orientation(ee_base::math::transform::RotationOrder::Ypr, 0.5, 0., 0.);
    let expected = *key;
    assert_eq!(expected.view_turn, GeTransformation::IDENTITY);
    assert_ne!(expected.offset_turn, expected.view_turn);
    let mut inner = EeScenarioRunState::default();
    assert!(inner.lists().camera_key(slot).is_none());
    let second = outer.lists().new_camera_key();
    outer.lists().camera_key(second).unwrap().changed = true;
    assert_eq!(outer.lists().camera_key(slot).copied(), Some(expected));
    outer.lists().free_camera_key(slot);
    assert!(outer.lists().camera_key(slot).is_none());
    assert!(outer.lists().camera_key(second).unwrap().changed);
    outer.lists().free_camera_key(second);
    assert!(outer.lists().camera_keys.is_empty());
}
