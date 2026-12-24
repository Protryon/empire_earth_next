//! State owned by one scenario effect. Nested effects have separate transforms,
//! camera points, groups and pending unit lists.

// the record keeps the C++ member names

use crate::ids::TechnologyId;
use ee_base::math::types::{Ge2DPoint, Ge3DPoint, GeTransformation};

use crate::ids::{GoalId, GroupId, ScenarioElementId, UnitHandle};

/// The run's values (`EESMEffectRun`'s second base): the calamity's point, the camera move's end and start, the task
/// placement's point, the unit's transformation and the terrain's roll and pitch, the facing's transformation and
/// point, the ground's transformation, Create Units' location and transformation; the group, found units and held unit.
#[derive(Debug, PartialEq)]
pub struct EeScenarioRunState {
    pub point: Ge3DPoint,
    pub end: Ge3DPoint,
    pub start: Ge3DPoint,
    pub place: Ge2DPoint,
    pub transformation: GeTransformation,
    pub roll: f32,
    pub pitch: f32,
    pub face: GeTransformation,
    pub ground: GeTransformation,
    pub create_location: Ge2DPoint,
    pub create_transform: GeTransformation,
    /// Active group for the current task.
    pub group: Option<GroupId>,
    /// The calamity's class.
    pub calamity: Option<crate::ids::CalamityClassHandle>,
    /// The load goal may be reused from the target unit.
    pub goal: Option<GoalId>,
    pub group_goal: Option<GoalId>,
    pub unit_goal: Option<GoalId>,
    /// the run's Rust lists (allocated lazily on first use)
    lists: Option<Box<EeScenarioRunLists>>,
}

/// The run's lists (were EESMEffectRun's std::vectors): the units Create Units made (their ids), the
/// load goal's units and the ones its transport refused
/// (`EEComplexUnit*`s).
#[derive(Debug, Default, PartialEq)]
pub struct EeScenarioRunLists {
    pub created: Vec<u32>,
    pub load: Vec<Option<UnitHandle>>,
    pub rejected: Vec<Option<UnitHandle>>,
    pub node_ids: Vec<TechnologyId>,
    pub calamities: Vec<TechnologyId>,
}

impl EeScenarioRunState {
    pub(super) fn task_group(&self) -> GroupId {
        self.group.expect("group created for task")
    }

    /// The run's lists, made at their first use.
    pub fn lists(&mut self) -> &mut EeScenarioRunLists {
        self.lists.get_or_insert_with(Box::default)
    }
}

impl Default for EeScenarioRunState {
    /// The original members' defaults: the points 0, the transformations the identity.
    fn default() -> Self {
        let i = GeTransformation::IDENTITY;
        let p = Ge3DPoint::default();
        EeScenarioRunState {
            point: p,
            end: p,
            start: p,
            place: Ge2DPoint::default(),
            transformation: i,
            roll: 0.0,
            pitch: 0.0,
            face: i,
            ground: i,
            create_location: Ge2DPoint::default(),
            create_transform: i,
            group: None,
            calamity: None,
            goal: None,
            group_goal: None,
            unit_goal: None,
            lists: None,
        }
    }
}

/// A new run's values (`EESMEffectRun`'s constructor).
pub fn run_state_new() -> EeScenarioRunState {
    EeScenarioRunState::default()
}

/// Temporary values owned by one invocation of an effect.
pub struct EeScenarioRun {
    pub effect: ScenarioElementId,
    pub object: Option<ScenarioElementId>,
    pub state: EeScenarioRunState,
    pub text: crate::wide_text::WideText,
    pub wall_pieces: Vec<Option<UnitHandle>>,
}

impl EeScenarioRun {
    /// Creates a new effect run for `effect`.
    pub fn new(effect: ScenarioElementId) -> Self {
        Self {
            effect,
            object: None,
            state: run_state_new(),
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

impl EeScenarioRunState {
    pub(super) fn reset_ground(&mut self) {
        self.ground = GeTransformation::IDENTITY;
        for row in 0..3 {
            self.ground.m[row][3] = self.transformation.m[row][3];
        }
    }
    pub(super) fn set_camera_point(&mut self, start: bool, point: Ge3DPoint) {
        if start {
            self.start = point;
        } else {
            self.end = point;
        }
    }
}

#[test]
fn ground_copies_translation_only_and_preserves_float_bits() {
    let mut state = EeScenarioRunState::default();
    let x = f32::from_bits(0x7fc0_1234);
    state.ground.m[0][0] = 5.0;
    state.transformation.m[0][0] = -2.0;
    state.transformation.m[0][3] = x;
    state.transformation.m[1][3] = -0.0;
    state.transformation.m[2][3] = 9.0;
    state.reset_ground();
    assert_eq!(state.ground.m[0][0], 1.0);
    assert_eq!(state.ground.m[0][3].to_bits(), x.to_bits());
    assert_eq!(state.ground.m[1][3].to_bits(), (-0.0f32).to_bits());
    assert_eq!(state.ground.m[2][3], 9.0);
    state.set_camera_point(true, Ge3DPoint { x: 1., y: 2., z: 3. });
    state.set_camera_point(false, Ge3DPoint { x: 4., y: 5., z: 6. });
    assert_eq!((state.start.z, state.end.x), (3., 4.));
}
