//! Complex unit staging for saves whose goal queues are empty. Read through
//! the live section without publishing a unit, starting its action, or
//! looking up another unit before all of the saved IDs have been decoded.
use crate::{
    units::{
        dop_load::{self, EeUnitsLiveState, Restore},
        dop_records::UnitEdit,
        goals::GoalTimer,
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

pub struct NativeComplex {
    pub fields: EeUnitsComplexUnitFields,
    pub refs: Box<PendingComplexUnitRefs>,
    pub waypoints: Box<EeUnitsWaypoints>,
    pub timers: Vec<GoalTimer>,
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
    timers: Vec<GoalTimer>,
}

impl Stage<'_> {
    fn reject(&mut self, reason: &'static str) -> i32 {
        self.error.get_or_insert(reason);
        1
    }

    fn queues(&mut self) -> Result<(), &'static str> {
        for _ in 0..self.file.number()? {
            if self.file.number()? != 0 {
                return Err("unsupported active native goal");
            }
            self.timers.push(GoalTimer {
                start: self.file.number()?,
                time: self.file.number()?,
                started: self.file.flag()?,
            });
        }
        Ok(())
    }
}

impl SaveIo for Stage<'_> {
    fn transfer(&mut self, field: Primitive<'_>) -> i32 {
        // Legacy loading deliberately overwrites some read errors. Staging
        // must fail even if a later independent field would have succeeded.
        if self.error.is_some() || self.file.transfer(field) != 0 {
            return self.reject("invalid complex unit field");
        }
        0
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
    fn edit(&mut self, edit: UnitEdit) {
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
    fn restore_pose(&mut self, pose: SavedPose) {
        self.pose = Some(pose);
    }
    // A fresh, detached record has no previous owner or attacker to release.
    fn release_attacker(&mut self) {}
    fn release_owner(&mut self) {}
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
    fn goal_queues(&mut self) -> i32 {
        match self.queues() {
            Ok(()) => 0,
            Err(e) => self.reject(e),
        }
    }
    fn projectile_start(&mut self, out: &mut Ge3DPoint) -> i32 {
        let Ok(value) = codec::point_3d_load(self) else { return 1 };
        *out = value;
        0
    }
    fn location(&mut self) -> i32 {
        let Ok(value) = codec::transform_load(self) else { return 1 };
        self.edit(UnitEdit::Location(value));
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
    fn path(&mut self) -> i32 {
        let Ok(closed) = FsFile::read_bool(self) else { return 1 };
        let mut pair = [0; 2];
        if ee_base::math::u2d::point_io_long(self, &mut pair, false).is_err() {
            return 1;
        }
        self.path = (!closed).then_some(pair);
        0
    }
    fn last_map_position(&mut self, out: &mut Ge3DPoint) -> i32 {
        self.projectile_start(out)
    }
}

impl NativeComplex {
    /// Decode immediately after a complex [super::NativeUnitBase]. Preserve
    /// the input on unsupported goal records and malformed sections.
    pub fn read(bytes: &mut &[u8], version: (u32, u32)) -> Result<Self, &'static str> {
        if !((0, 283)..=crate::save_versions::CURRENT).contains(&version) {
            return Err("unsupported unit version");
        }
        let mut reader = Stage {
            file: NativeFields(*bytes),
            error: None,
            edits: Vec::new(),
            pose: None,
            path: None,
            timers: Vec::new(),
        };
        let mut unit = Unit::new(true);
        unit.waypoints = Some(Box::default());
        let input = EeUnitsUnitSaveIn { major: version.0, minor: version.1, live_state: 1, running_state: 1 };
        let status = unit_load::complex_load_rest(&mut reader, &mut unit.complex, &input, 0, None);
        if let Some(error) = reader.error {
            return Err(error);
        }
        if status != 0 {
            return Err("invalid complex unit");
        }
        let live = dop_load::live_state(&mut reader, true, unit.complex.mTurretAngles.clone())
            .map_err(|_| "invalid live unit state")?;
        let pose = reader.pose.ok_or("missing complex unit pose")?;
        pose.install(&mut unit);
        for edit in reader.edits {
            match edit {
                UnitEdit::Variable(index, value) if index == unit.complex.mUnitVariables.len() => {
                    unit.complex.mUnitVariables.push(value)
                }
                UnitEdit::Variable(..) => return Err("invalid unit variable index"),
                other => other.apply(&mut unit),
            }
        }
        let staged = Self {
            fields: unit.complex,
            refs: unit.pending_load_refs.ok_or("missing unit links")?,
            waypoints: unit.waypoints.unwrap(),
            timers: reader.timers,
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
