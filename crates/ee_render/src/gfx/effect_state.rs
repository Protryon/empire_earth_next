//! What every effect saves and how its operations end. A family's own state, steps and save are in its own file; the
//! transitions that the simulation needs too are in `ee_sim::world::effect_store`.

pub use crate::gfx::effect_record::{EeGfxEffectRecord, EffectBase, EffectOf, EffectState, Region};
use ee_base::fs::{Error, FileIo, Result};
use ee_base::math::types::{Ge3DPoint, GeTransformation};
pub use ee_sim::world::effects::EffectRandom;

/// Why an effect's operation stopped before its end.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Stop {
    /// it is over: its manager removes it (the original's 7)
    Ended,
    /// out of view, another player's, or its graphics are not loaded yet: not queued (the original's 10)
    Unseen,
    /// nothing of it shows now: not queued (the original's 9)
    NothingShown,
    /// its graphic effect or its unit does not let it be made (the original's 10)
    NotMade,
    /// what it needs is missing: its media, its unit's tag point, its save's layout
    Failed(ee_base::fs::Error),
}

impl Stop {
    /// The original's number for it (the captures' words).
    pub fn code(self) -> i32 {
        match self {
            Stop::Ended => 7,
            Stop::NothingShown => 9,
            Stop::Unseen | Stop::NotMade => 10,
            Stop::Failed(error) => error.code(),
        }
    }
}

impl From<ee_base::fs::Error> for Stop {
    fn from(error: ee_base::fs::Error) -> Self {
        Stop::Failed(error)
    }
}

/// What an effect's operation gives: done, or why it stopped.
pub type OpResult = std::result::Result<(), Stop>;

/// The identity (`GETransformation()`).
pub fn identity() -> GeTransformation {
    let mut t = GeTransformation::default();
    for i in 0..4 {
        t.m[i][i] = 1.0;
    }
    t
}

// ---- the save file

/// A saved game's version (`kSaveGameMajorVersion`, `kSaveGameMinorVersion`): the effects' loads read what the
/// version that wrote them wrote. Ordered as the original's tests read it (`major > 0 || minor >= n` is
/// `version >= SaveVersion::minor(n)`).
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub struct SaveVersion {
    pub major: u32,
    pub minor: u32,
}

impl SaveVersion {
    pub const fn new(major: u32, minor: u32) -> SaveVersion {
        SaveVersion { major, minor }
    }

    /// Version 0.`minor`.
    pub const fn minor(minor: u32) -> SaveVersion {
        SaveVersion { major: 0, minor }
    }
}

/// `GE3DPoint::Load(FSFile&)`: 4 on a closed file.
pub(crate) fn load_point<F: FileIo>(f: &mut F) -> Result<Ge3DPoint> {
    if !f.is_open() {
        return Err(Error::NotOpen);
    }
    Ok(Ge3DPoint { x: f.read_f32()?, y: f.read_f32()?, z: f.read_f32()? })
}

/// `GE3DPoint::Save(FSFile&)`.
pub(crate) fn save_point<F: FileIo>(f: &mut F, p: &Ge3DPoint) -> Result<()> {
    if !f.is_open() {
        return Err(Error::NotOpen);
    }
    f.write_f32(p.x)?;
    f.write_f32(p.y)?;
    f.write_f32(p.z)
}

/// `GETransformation::Load(FSFile&)`: row by row, stopping at the first error.
pub(crate) fn load_transformation<F: FileIo>(f: &mut F, t: &mut GeTransformation) -> Result<()> {
    for value in t.m.iter_mut().flatten() {
        *value = f.read_f32()?;
    }
    Ok(())
}

/// `GETransformation::Save(FSFile&)`.
pub(crate) fn save_transformation<F: FileIo>(f: &mut F, t: &GeTransformation) -> Result<()> {
    t.m.iter().flatten().try_for_each(|&value| f.write_f32(value))
}

/// What `EEEffect::Load` read for the caller: the graphic effect's id (when read: the caller resolves, references and
/// loads it) and the unit's saved id (when its read was made: the caller keeps it for `RepairPointers`, even after a
/// failed read, as the original).
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct EeGfxEffectLoaded {
    pub graphic_effect: Option<u32>,
    pub unit: Option<u32>,
}

/// The region that a save gives an effect in none.
const NO_REGION: Region = (-1, -1);

/// The unit's id that a save gives an effect without a unit.
const NO_UNIT: u32 = u32::MAX;

/// The unit that a saved id names.
pub(crate) fn saved_unit(id: u32) -> Option<u32> {
    (id != NO_UNIT).then_some(id)
}

/// What a save writes for `unit`.
pub(crate) fn unit_to_save(unit: Option<u32>) -> u32 {
    unit.unwrap_or(NO_UNIT)
}

/// `EEEffect::Load`: the graphic effect id, the region, the unit's id, the handle, the keeps-unit flag; the first
/// error.
pub fn load_base<F: FileIo>(r: &mut EffectBase, f: &mut F, out: &mut EeGfxEffectLoaded) -> Result<()> {
    let graphic_effect = f.read_u32()?;
    out.graphic_effect = Some(graphic_effect);
    let region = (f.read_i32()?, f.read_i32()?);
    r.region = (region != NO_REGION).then_some(region);
    let unit = f.read_u32();
    // the original read both ids into one variable: after a failed read it still holds the first
    out.unit = Some(unit.unwrap_or(graphic_effect));
    unit?;
    r.handle = f.read_u32()?;
    r.keeps_unit = f.read_bool()?;
    Ok(())
}

/// `EEEffect::Save`: the graphic effect's id (the C++'s `long` copy), the region, the unit's id (-1: none), the
/// handle, the keeps-unit flag; the first error.
pub fn save_base<F: FileIo>(r: &EffectBase, f: &mut F, graphic_effect_id: i32, unit: Option<u32>) -> Result<()> {
    f.write_i32(graphic_effect_id)?;
    let (x, y) = r.region.unwrap_or(NO_REGION);
    f.write_i32(x)?;
    f.write_i32(y)?;
    f.write_u32(unit_to_save(unit))?;
    f.write_u32(r.handle)?;
    f.write_bool(r.keeps_unit)
}

/// `EEEffect3D::Load` after the base's (whose result it ignores): the transformation and the radius.
pub fn load_3d<F: FileIo>(r: &mut EffectBase, f: &mut F) -> Result<()> {
    load_transformation(f, &mut r.transformation)?;
    r.bounding_radius = f.read_f32()?;
    Ok(())
}

/// `EEEffect3D::Save` after the base's (result ignored).
pub fn save_3d<F: FileIo>(r: &EffectBase, f: &mut F) -> Result<()> {
    save_transformation(f, &r.transformation)?;
    f.write_f32(r.bounding_radius)
}

/// A 2D effect's part as saved (`EEEffect2DPart` without its graphic object and draw frame).
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct EeGfxEffectPart {
    pub position: Ge3DPoint,
    pub tag: u32,
    pub frame: u32,
    pub time: f32,
    pub done: bool,
}

/// The C++'s parts (`EEEffect2D::mParts`) as `load_2d` and `save_2d` use them.
pub trait EffectParts {
    /// a loaded part: the caller gives it the effect's graphic object, loads its media and keeps it when that
    /// succeeded; the media's result
    fn push(&mut self, part: &EeGfxEffectPart) -> Result<()>;
    fn count(&mut self) -> u32;
    fn get(&mut self, i: u32) -> EeGfxEffectPart;
}

/// `EEEffect2D::Load` after the base's (result ignored): the position, the radius, the parts; the first error,
/// stopping at a part whose media fails.
pub fn load_2d<F: FileIo, P: EffectParts>(r: &mut EffectBase, f: &mut F, parts: &mut P) -> Result<()> {
    r.position = load_point(f)?;
    r.bounding_radius = f.read_f32()?;
    for _ in 0..f.read_i32()? {
        let part = EeGfxEffectPart {
            position: load_point(f)?,
            tag: f.read_u32()?,
            frame: f.read_u32()?,
            time: f.read_f32()?,
            done: f.read_bool()?,
        };
        parts.push(&part)?;
    }
    Ok(())
}

/// `EEEffect2D::Save` after the base's (result ignored).
pub fn save_2d<F: FileIo, P: EffectParts>(r: &EffectBase, f: &mut F, parts: &mut P) -> Result<()> {
    save_point(f, &r.position)?;
    f.write_f32(r.bounding_radius)?;
    f.write_i32(parts.count() as i32)?;
    for i in 0..parts.count() {
        let p = parts.get(i);
        save_point(f, &p.position)?;
        f.write_u32(p.tag)?;
        f.write_u32(p.frame)?;
        f.write_f32(p.time)?;
        f.write_bool(p.done)?;
    }
    Ok(())
}

#[cfg(test)]
#[path = "effect_state_tests.rs"]
mod tests;
