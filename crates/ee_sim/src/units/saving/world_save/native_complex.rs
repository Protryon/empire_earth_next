//! Complex unit staging for saved unit goals. Read through
//! the live section without publishing a unit, starting its action, or
//! looking up another unit before all of the saved IDs have been decoded.
use crate::save_versions::{SaveFeature, SaveVersion};
use crate::unit_ids::EEUnitActionID;
use crate::unit_ids::EEUnitGoalKind;
use crate::{
    combat::goal_attack::{EeCombatAttackGoal, SavedAttack},
    units::{
        build::Build,
        dop_load::{self, EeUnitsLiveState, Restore},
        dop_records::UnitEdit,
        explore::Explore,
        gather::Gather,
        goals::GoalTimer,
        location::EeUnitsLocationGoal,
        rust_goal::{GoalBase, Held},
        save_prim::{NativeFields, Primitive, SaveIo},
        unit_load::{self, Loader, SavedPose},
        unit_save::EeUnitsUnitSaveIn,
        waypoints::{EeUnitsWaypoint, EeUnitsWaypoints},
    },
    world::{unit::PendingComplexUnitRefs, unit_fields::EeUnitsComplexUnitFields, Unit},
};
use ee_base::{
    fs::{self, FsFile, FsWrite},
    math::types::{Ge3DPoint, GeColor, GeOrientation, GeTransformation, U2DPointFloat},
};
use ee_data::value_codecs as codec;

#[derive(Debug, PartialEq)]
pub enum NativeOrder {
    Location(EeUnitsLocationGoal),
    /// Its two links are still the saved IDs, as in the live loader before pointer repair.
    Attack(EeCombatAttackGoal),
    Build(Build),
    Gather(Gather),
    Explore(Explore),
}

#[derive(Debug, PartialEq)]
pub struct NativeQueue {
    pub goals: Vec<(GoalBase, NativeOrder)>,
    pub timer: GoalTimer,
}

fn point(file: &mut NativeFields<'_>) -> Result<[f32; 3], &'static str> {
    Ok([file.number()?, file.number()?, file.number()?].map(f32::from_bits))
}

impl NativeQueue {
    // Stage only the layouts present in current native files. Unlike goal
    // creation in the game this cannot retain units or start their actions.
    fn read(file: &mut NativeFields<'_>, version: (u32, u32)) -> Result<Self, &'static str> {
        let mut goals = Vec::new();
        for _ in 0..file.number()? {
            let [kind] = file.take().ok_or("missing native goal type")?;

            let base = GoalBase {
                action: EEUnitActionID::from_id(file.number()?).ok_or("unknown native goal action")?,
                b1c: file.flag()?,
                id: file.number()?,
                b1d: file.flag()?,
                start_time: file.number()?,
                creation_time: file.number()?,
                path_attempts: if SaveVersion::from(version).has(SaveFeature::GoalPathAttempts) {
                    file.number()? as i32
                } else {
                    0
                },
                inactive: SaveVersion::from(version).has(SaveFeature::InactiveGoals) && file.flag()?,
            };
            let kind = EEUnitGoalKind::from_id(kind.into()).ok_or("unsupported active native goal")?;
            let order = match kind {
                EEUnitGoalKind::kGoalLocation => NativeOrder::Location(EeUnitsLocationGoal {
                    location: point(file)?,
                    forced_move: file.flag()?,
                    yaw: f32::from_bits(file.number()?),
                    should_face: file.flag()?,
                    auto_waypoint: file.flag()?,
                    group_movement: file.flag()?,
                    group_path_state: file.number()?.try_into().map_err(|_| "invalid group path state")?,
                }),
                EEUnitGoalKind::kGoalAttackUnit => NativeOrder::Attack(EeCombatAttackGoal {
                    target: None,
                    attacker: None,
                    saved: Some(SavedAttack { target: file.number()?, attacker: file.number()? }),
                    tile: [file.number()? as i32, file.number()? as i32],
                    convert: file.flag()?.into(),
                    location: [file.number()?, file.number()?, file.number()?],
                    sidestep: file.number()?,
                }),
                EEUnitGoalKind::kGoalGather => NativeOrder::Gather(Gather {
                    resource: Held::Saved(file.number()?),
                    storage: Held::Saved(file.number()?),
                    gathering: file.flag()?,
                    waiting_area: point(file)?,
                    waiting: file.flag()?,
                    destination: point(file)?,
                }),
                // All supported save versions carry the saved construction
                // site. The target's class and technology need pointer repair.
                EEUnitGoalKind::kGoalBuildRepair => NativeOrder::Build(Build {
                    target: Held::Saved(file.number()?),
                    worker_counted: file.flag()?,
                    first_tick_adjusted: file.flag()?,
                    first_tick_amount: file.number()? as i32,
                    repair: file.flag()?,
                    location: point(file)?,
                    center: point(file)?,
                    ..Build::empty()
                }),
                EEUnitGoalKind::kGoalExplore => NativeOrder::Explore(Explore::read_native(file)?),
                _ => return Err("unsupported active native goal"),
            };
            goals.push((base, order));
        }
        Ok(Self { goals, timer: GoalTimer { start: file.number()?, time: file.number()?, started: file.flag()? } })
    }
}

pub struct NativeComplex {
    pub fields: EeUnitsComplexUnitFields,
    pub refs: Box<PendingComplexUnitRefs>,
    pub waypoints: Box<EeUnitsWaypoints>,
    pub queues: Vec<NativeQueue>,
    pub location: GeTransformation,
    pub scale: f32,
    pub frame: u32,
    pub launcher: u32,
    pub action: u32,
    pub path: Option<[i32; 2]>,
    pub live: EeUnitsLiveState,
}

struct Stage<'a> {
    file: NativeFields<'a>,
    error: Option<&'static str>,
    edits: Vec<UnitEdit>,
    pose: Option<SavedPose>,
    path: Option<[i32; 2]>,
    queues: Vec<NativeQueue>,
    version: (u32, u32),
}

impl Stage<'_> {
    fn reject(&mut self, reason: &'static str) -> i32 {
        self.error.get_or_insert(reason);
        1
    }

    fn queues(&mut self) -> Result<(), &'static str> {
        for _ in 0..self.file.number()? {
            self.queues.push(NativeQueue::read(&mut self.file, self.version)?);
        }
        Ok(())
    }
}

impl SaveIo for Stage<'_> {
    fn transfer(&mut self, field: Primitive<'_>) -> ee_base::fs::Result<()> {
        // Legacy loading deliberately overwrites some read errors. Staging
        // must fail even if a later independent field would have succeeded.
        if self.error.is_some() || self.file.transfer(field).is_err() {
            self.reject("invalid complex unit field");
            return Err(fs::Error::Native);
        }
        Ok(())
    }
}

impl FsFile for Stage<'_> {
    fn read_bytes(&mut self, out: &mut [u8]) -> fs::Result<usize> {
        if self.error.is_none() {
            if let Some((src, rest)) = self.file.0.split_at_checked(out.len()) {
                out.copy_from_slice(src);
                self.file.0 = rest;
                return Ok(src.len());
            }
        }
        self.reject("truncated complex unit geometry");
        Err(fs::Error::BeyondEnd)
    }
}
impl FsWrite for Stage<'_> {
    fn write_bytes(&mut self, _: &[u8]) -> fs::Result<usize> {
        Err(fs::Error::Failed)
    }
}

impl Restore for Stage<'_> {
    fn edit(&mut self, edit: UnitEdit, _sim_world: &mut crate::World) {
        if matches!(&edit,UnitEdit::ResizeHeld(n) if *n>self.file.0.len()/4) {
            self.reject("invalid held unit count");
        }
        if self.error.is_none() {
            self.edits.push(edit);
        }
    }
}

impl Loader for Stage<'_> {
    fn check_turret_count(&mut self, count: i64) -> bool {
        if count < 0 || count as usize > self.file.0.len() / 4 {
            self.reject("invalid turret count");
            return false;
        }
        true
    }
    fn restore_pose(&mut self, pose: SavedPose, _sim_world: &mut crate::World) {
        self.pose = Some(pose);
    }
    // A fresh, detached record has no previous owner or attacker to release.
    fn release_attacker(&mut self, _sim_world: &mut crate::World) {}
    fn release_owner(&mut self, _sim_world: &mut crate::World) {}
    fn waypoints(&mut self, points: &mut EeUnitsWaypoints) -> i32 {
        let Ok(count) = self.read_i32() else { return 1 };
        if count < 0 {
            return self.reject("negative waypoint count");
        }
        for _ in 0..count {
            let Ok(point) = codec::point_3d_load(self) else { return 1 };
            let Ok(distance) = self.read_f32() else { return 1 };
            let Ok(start_distance) = self.read_f32() else { return 1 };
            points.push_back(EeUnitsWaypoint { location: [point.x, point.y, point.z], distance, start_distance });
        }
        0
    }
    fn goal_queues(&mut self, _sim_world: &mut crate::World) -> i32 {
        match self.queues() {
            Ok(()) => 0,
            Err(e) => self.reject(e),
        }
    }
    fn projectile_start(&mut self, out: &mut Ge3DPoint) -> ee_base::fs::Result<()> {
        *out = codec::point_3d_load(self).map_err(|_| fs::Error::Native)?;
        Ok(())
    }
    fn location(&mut self, sim_world: &mut crate::World) -> i32 {
        let Ok(value) = codec::transform_load(self) else { return 1 };
        self.edit(UnitEdit::Location(value), sim_world);
        0
    }
    fn orientation(&mut self, out: &mut GeOrientation) -> i32 {
        let Ok(value) = codec::orientation_load(self) else { return 1 };
        *out = value;
        0
    }
    fn pair(&mut self, out: &mut U2DPointFloat) -> i32 {
        let mut pair = [0.; 2];
        if ee_base::math::u2d::point_io_float(self, &mut pair, false).is_err() {
            return 1;
        }
        [out.x, out.y] = pair;
        0
    }
    fn color(&mut self, out: &mut GeColor) -> i32 {
        let Ok(value) = codec::color_load(self) else { return 1 };
        *out = value;
        0
    }
    fn path(&mut self, _sim_world: &mut crate::World) -> i32 {
        let mut closed = false;
        if SaveIo::read_bool(self, &mut closed).is_err() {
            return 1;
        }
        let mut pair = [0; 2];
        if ee_base::math::u2d::point_io_long(self, &mut pair, false).is_err() {
            return 1;
        }
        self.path = (!closed).then_some(pair);
        0
    }
    fn last_map_position(&mut self, out: &mut Ge3DPoint) -> ee_base::fs::Result<()> {
        self.projectile_start(out)
    }
}

impl NativeComplex {
    /// Decode immediately after a complex [super::NativeUnitBase]. Preserve
    /// the input on unsupported goal records and malformed sections.
    pub fn read(bytes: &mut &[u8], version: (u32, u32), sim_world: &mut crate::World) -> Result<Self, &'static str> {
        if !((0, 283)..=crate::save_versions::CURRENT).contains(&version) {
            return Err("unsupported unit version");
        }
        let mut reader = Stage {
            file: NativeFields(bytes),
            error: None,
            edits: Vec::new(),
            pose: None,
            path: None,
            queues: Vec::new(),
            version,
        };
        let mut unit = Unit::new(true);
        // The archive stores formation rank but leaves the slot at the
        // constructor default until group repair. The stream supplies the
        // heading and class-dependent reset inputs, so no draw is needed.
        crate::units::unit_bulk::reset(&mut unit.complex, &Default::default());
        unit.waypoints = Some(Box::default());
        let input = EeUnitsUnitSaveIn { major: version.0, minor: version.1, live_state: 1, running_state: 1 };
        let status = unit_load::complex_load_rest(&mut reader, &mut unit.complex, &input, 0, None, sim_world);
        if let Some(error) = reader.error {
            return Err(error);
        }
        if status != 0 {
            return Err("invalid complex unit");
        }
        let live = dop_load::live_state(&mut reader, true, unit.complex.turret_angles.clone())
            .map_err(|_| "invalid live unit state")?;
        let pose = reader.pose.ok_or("missing complex unit pose")?;
        pose.install(&mut unit);
        for edit in reader.edits {
            match edit {
                UnitEdit::Variable(index, value) if index == unit.complex.unit_variables.len() => {
                    unit.complex.unit_variables.push(value)
                }
                UnitEdit::Variable(..) => return Err("invalid unit variable index"),
                other => other.apply(&mut unit),
            }
        }
        let staged = Self {
            fields: unit.complex,
            refs: unit.pending_load_refs.ok_or("missing unit links")?,
            waypoints: unit.waypoints.unwrap(),
            queues: reader.queues,
            location: unit.physical_model.location,
            frame: unit.physical_model.frame,
            scale: pose.scale,
            launcher: pose.launcher.ok_or("missing launcher class")?,
            action: pose.action.ok_or("missing saved action")?,
            path: reader.path,
            live,
        };
        *bytes = reader.file.0;
        Ok(staged)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    fn words(data: &mut Vec<u8>, values: &[u32]) {
        data.extend(values.iter().flat_map(|n| n.to_le_bytes()));
    }
    #[test]
    fn staged_goals_preserve_ids_path_attempts_and_timer() {
        for minor in [283, 284, 285] {
            let mut bytes = 2u32.to_le_bytes().to_vec();
            for kind in [EEUnitGoalKind::kGoalLocation, EEUnitGoalKind::kGoalAttackUnit] {
                bytes.push(kind as u8);
                words(&mut bytes, &[5000]);
                bytes.push(1);
                words(&mut bytes, &[kind as u32]);
                bytes.push(0);
                words(&mut bytes, &[30, 22]);
                if minor >= 284 {
                    words(&mut bytes, &[7]);
                }
                if kind == EEUnitGoalKind::kGoalLocation {
                    words(&mut bytes, &[1f32.to_bits(), 2f32.to_bits(), 0]);
                    bytes.push(1);
                    words(&mut bytes, &[3f32.to_bits()]);
                    bytes.extend([0, 1, 1]);
                    words(&mut bytes, &[1]);
                } else {
                    words(&mut bytes, &[88, 31, 9, 7]);
                    bytes.push(0);
                    words(&mut bytes, &[0, 0, 0, 4]);
                }
            }
            words(&mut bytes, &[45, 100]);
            bytes.push(1);
            let mut file = NativeFields(&bytes);
            let queue = NativeQueue::read(&mut file, (0, minor)).unwrap();
            assert!(file.0.is_empty());
            assert_eq!(queue.timer, GoalTimer { start: 45, time: 100, started: true });
            assert_eq!(queue.goals[0].0.path_attempts, if minor >= 284 { 7 } else { 0 });
            let NativeOrder::Location(order) = &queue.goals[0].1 else { panic!() };
            assert_eq!(order.location, [1., 2., 0.]);
            assert_eq!(order.group_path_state, 1);
            let NativeOrder::Attack(attack) = &queue.goals[1].1 else { panic!() };
            assert_eq!((attack.saved, attack.sidestep), (Some(SavedAttack { target: 88, attacker: 31 }), 4));
            bytes[4] = 255;
            assert_eq!(NativeQueue::read(&mut NativeFields(&bytes), (0, minor)), Err("unsupported active native goal"));
        }
    }

    #[test]
    fn staged_ai_goals_keep_ghost_ids_construction_flags_and_search_tiles() {
        let mut bytes = 3u32.to_le_bytes().to_vec();
        for kind in [EEUnitGoalKind::kGoalGather, EEUnitGoalKind::kGoalBuildRepair, EEUnitGoalKind::kGoalExplore] {
            bytes.push(kind as u8);
            bytes.extend([0; 22]);
            match kind {
                EEUnitGoalKind::kGoalGather => {
                    words(&mut bytes, &[42, u32::MAX]);
                    bytes.push(1);
                    words(&mut bytes, &[1f32.to_bits(), 0, 0]);
                    bytes.push(0);
                    words(&mut bytes, &[2f32.to_bits(), 0, 0]);
                }
                EEUnitGoalKind::kGoalBuildRepair => {
                    words(&mut bytes, &[9]);
                    bytes.extend([1, 0]);
                    words(&mut bytes, &[(-7i32) as u32]);
                    bytes.push(1);
                    words(&mut bytes, &[0, 0, 0, 0, 3f32.to_bits(), 0]);
                }
                _ => {
                    words(&mut bytes, &[1, 8, 9, 3, 4]);
                    bytes.extend([0, 1]);
                    words(&mut bytes, &[u32::MAX]);
                }
            }
        }
        bytes.extend([0; 9]);
        let mut file = NativeFields(&bytes);
        let queue = NativeQueue::read(&mut file, (0, 285)).unwrap();
        assert!(file.0.is_empty());
        let NativeOrder::Gather(g) = &queue.goals[0].1 else { panic!() };
        assert_eq!((g.resource, g.storage), (Held::Saved(42), Held::Saved(u32::MAX)));
        assert!(g.gathering && !g.waiting);
        assert_eq!((g.waiting_area[0], g.destination[0]), (1., 2.));
        let NativeOrder::Build(b) = &queue.goals[1].1 else { panic!() };
        assert_eq!((b.target, b.first_tick_amount, b.center[1]), (Held::Saved(9), -7, 3.));
        assert!(b.worker_counted && !b.first_tick_adjusted && b.repair);
        let NativeOrder::Explore(e) = &queue.goals[2].1 else { panic!() };
        assert_eq!(e.tile(), (3, 4));
    }

    #[test]
    fn impossible_turret_count_fails_before_resizing_or_consuming_input() {
        let sim_world = &mut crate::World::new();
        // Empty build, citizen, cargo and waypoint sections. The saved pose
        // ends with five ID links and action following the launcher.
        let mut data = vec![0; 16 + 12 + 64 + 1 + 4 + 4 + 24 + 8 + 28];
        data.extend(u32::MAX.to_le_bytes());
        let mut input = data.as_slice();
        assert_eq!(NativeComplex::read(&mut input, (0, 285), sim_world).err(), Some("invalid turret count"));
        assert_eq!(input, data);
    }
}
