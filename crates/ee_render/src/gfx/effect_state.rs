//! Effect records and their save formats. The renderer retains queued
//! appearance, host lookups and child delivery. Simulation transitions
//! live in ee_sim::world::effect_store for smoke, particles, emitters,
//! damage controllers, energy walls, tracers and timed effects.

use crate::gfx::effect_kinds::EffectKind;
use ee_base::fs::{Error, FileIo, Result};
use ee_base::math::types::{Ge3DPoint, GeTransformation};
use ee_base::math::um;
use ee_sim::world::effect_store::damage::{Action as DamageAction, Child};
pub use ee_sim::world::effect_store::damage::{Children as EeGfxEffectLists, DamageTick as EeGfxDamagedTick};
pub use ee_sim::world::effect_store::emitter::{Emitter as EeGfxEffectEmitter, EmitterBurst as EeGfxEmitterBurst};
pub use ee_sim::world::effect_store::lifetime::TimedTick as EeGfxTimedTick;
use ee_sim::world::effect_store::lifetime::{self, AgeStep, Motion};
pub use ee_sim::world::effect_store::particle::ParticleMotion as EeGfxEmitterMove;
use ee_sim::world::effect_store::particle::{self, Surface, Update};
pub use ee_sim::world::effect_store::particle::{
    Particle as EeGfxEffectParticle, ParticleSetUp as EeGfxParticleSetUp, ParticleTick as EeGfxParticleTick,
};
pub use ee_sim::world::effect_store::plume::{Plume as EeGfxEffectPlume, PlumeTick as EeGfxPlumeTick};
use ee_sim::world::effect_store::smoke::{self, Emission};
pub use ee_sim::world::effect_store::smoke::{
    Smoke as EeGfxEffectSmoke, SmokeSetUp as EeGfxSmokeSetUp, SmokeTick as EeGfxSmokeTick,
};
pub use ee_sim::world::effects::EffectRandom;

use crate::gfx::effect_icon::EeGfxEffectIcon;
use crate::gfx::effect_shot::EeGfxEffectShot;
use crate::gfx::effect_storm::EeGfxEffectStorm;
use crate::gfx::effect_tracer::EeGfxEffectTracer;
use crate::gfx::effect_wall::EeGfxEffectWall;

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

/// `EEE2DBattlefieldAmbient`'s state (a ground decal: shell holes, blood stains).
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct EeGfxEffectAmbient {
    /// `mType`: the graphic effect's int param 1 (saved)
    pub kind: u32,
    /// `mOnSlope`: 1 when the corners are not level (saved)
    pub on_slope: u32,
    /// `mCenter` (saved)
    pub center: Ge3DPoint,
    /// `mCorners`: on the terrain (saved)
    pub corners: [Ge3DPoint; 4],
    /// `mTransformation`: its position is the centre (saved)
    pub transformation: GeTransformation,
    /// `mAge`: 0..1 over the effect's duration (saved)
    pub age: f32,
    /// `mRotation`, `mSize` (saved)
    pub rotation: f32,
    pub size: f32,
    /// `mHidden`: 1 off the map or on a slope
    pub hidden: f32,
    /// the queue's copy of the age and the size it draws (`mDrawAge`, `mDrawSize`)
    pub draw_age: f32,
    pub draw_size: f32,
}

impl Default for EeGfxEffectAmbient {
    fn default() -> EeGfxEffectAmbient {
        EeGfxEffectAmbient {
            kind: 0,
            on_slope: 0,
            center: Ge3DPoint::default(),
            corners: [Ge3DPoint::default(); 4],
            transformation: identity(),
            age: 0.0,
            rotation: 0.0,
            size: 0.0,
            hidden: 0.0,
            draw_age: 0.0,
            draw_size: 0.0,
        }
    }
}

/// `EEEDamagedEffect`'s state: its child effects' handles (owned: made on first use, freed with the record) and the
/// finished flag (the fire functor sets it).
#[derive(Clone, Debug, Default, PartialEq)]
pub struct EeGfxEffectDamaged {
    pub lists: Option<Box<EeGfxEffectLists>>,
    pub finished: bool,
}

/// The aged effects' state (water splash, shock wave, screen flash, water ripple, blast wave; the teleport's and the
/// time warp's age in milliseconds).
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct EeGfxEffectAged {
    /// `mAge`: 0..1 over the duration, the teleport's and time warp's in ms (saved)
    pub age: f32,
    /// the water ripple's own `mTransformation`, at water level (saved)
    pub transformation: GeTransformation,
    /// the blast wave's `mIsAging` (saved)
    pub aging: bool,
    /// the teleport's and time warp's age and place for the draw (`Queue` copies them; not saved)
    pub draw_age: f32,
    pub location: Ge3DPoint,
}

impl Default for EeGfxEffectAged {
    fn default() -> EeGfxEffectAged {
        EeGfxEffectAged {
            age: 0.0,
            transformation: identity(),
            aging: false,
            draw_age: 0.0,
            location: Ge3DPoint::default(),
        }
    }
}

/// The shield's state (`effect_follow.rs`): its texture scroll and direction, its opacity, its unit's hit points at
/// the last tick, and the draw's copies.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct EeGfxEffectShield {
    /// saved
    pub scroll: f32,
    pub draw_scroll: f32,
    /// saved
    pub opacity: f32,
    pub draw_opacity: f32,
    /// saved
    pub hit_points: i32,
    /// saved from version 0.180
    pub scrolling_down: bool,
}

/// An effect's plain state: `EEEffect`'s, `EEEffect3D`'s, `EEEffect2D`'s and the leaves' that moved.
#[derive(Clone, Debug, PartialEq)]
pub struct EeGfxEffectRecord {
    /// The originating map's region table. Rebound on load, never serialized.
    pub(crate) region_table: Option<ee_sim::world::map::EffectRegionsId>,
    /// `mKind`
    pub kind: EffectKind,
    /// `mHandle` (saved)
    pub handle: u32,
    /// `mPlayer` (the local-only test; not saved)
    pub player: i32,
    /// `mTileX` / `mTileY`: the effect region it is in (-1: none; saved)
    pub tile_x: i32,
    pub tile_y: i32,
    /// `mKeepsUnit` (saved)
    pub keeps_unit: bool,
    /// `mIsLocalOnly`
    pub local_only: bool,
    /// `mIsSaved`
    pub saved: bool,
    /// `EEEffect3D::mTransformation` (saved)
    pub transformation: GeTransformation,
    /// `EEEffect3D::mBoundingRadius` and `EEEffect2D::mBoundingRadius` (saved)
    pub bounding_radius: f32,
    /// `EEEffect2D::mPosition` (saved)
    pub position: Ge3DPoint,
    /// `EEE3DSmokeGenerator`'s
    pub smoke: EeGfxEffectSmoke,
    /// `EEE2DSmokePlume`'s
    pub plume: EeGfxEffectPlume,
    /// the pooled particles'
    pub particle: EeGfxEffectParticle,
    /// Created on first display. Queue frequency cannot affect saves or expiration.
    pub(super) particle_view: Option<Box<ParticleView>>,
    /// the battlefield decals'
    pub ambient: EeGfxEffectAmbient,
    /// the damage controller's
    pub damaged: EeGfxEffectDamaged,
    /// the particle emitter's
    pub emitter: EeGfxEffectEmitter,
    /// the aged effects'
    pub aged: EeGfxEffectAged,
    /// the weather storms' (`effect_storm.rs`)
    pub storm: EeGfxEffectStorm,
    /// the 3D icons' (`effect_icon.rs`)
    pub icon: EeGfxEffectIcon,
    /// the energy walls' (`effect_wall.rs`)
    pub wall: EeGfxEffectWall,
    /// the tracer beams' (`effect_tracer.rs`)
    pub tracer: EeGfxEffectTracer,
    pub tracer_draw: crate::gfx::effect_tracer::TracerDraw,
    /// the shield's (`effect_follow.rs`)
    pub shield: EeGfxEffectShield,
    /// the shots' (`effect_shot.rs`)
    pub shot: EeGfxEffectShot,
    /// the additive pass's (`effect_additive.rs`)
    pub pass: crate::gfx::effect_additive::EeGfxEffectPass,
    /// the orbiting effects' (`effect_orbit.rs`)
    pub orbit: crate::gfx::effect_orbit::EeGfxEffectOrbit,
    /// the nuclear explosion's and energy wave's (`effect_nuclear.rs`)
    pub blast: crate::gfx::effect_nuclear::EeGfxEffectBlast,
    /// the damage vent's (`effect_vent.rs`)
    pub vent: crate::gfx::effect_vent::EeGfxEffectVent,
    /// the command confirmation's (`effect_confirm.rs`)
    pub confirm: crate::gfx::effect_confirm::EeGfxEffectConfirm,
    /// the volcano's (`effect_volcano.rs`)
    pub volcano: crate::gfx::effect_volcano::EeGfxEffectVolcano,
    /// the 2D sprites' (`effect_sprite.rs`)
    pub sprite: crate::gfx::effect_sprite::EeGfxEffectSprite,
    /// the marching icons' (`effect_icons.rs`)
    pub marching: crate::gfx::effect_icons::EeGfxEffectMarching,
    /// the light glow's (`effect_glow.rs`)
    pub glow: crate::gfx::effect_glow::EeGfxEffectGlow,
    /// the farm's (`effect_farm.rs`)
    pub farm: crate::gfx::effect_farm::EeGfxEffectFarm,
    /// the earthquake's (`effect_quake.rs`)
    pub quake: crate::gfx::effect_quake::EeGfxEffectQuake,
    /// the marching line's (`effect_particles.rs`)
    pub march: crate::gfx::effect_particles::EeGfxEffectMarch,
}

/// The identity (`GETransformation()`).
pub fn identity() -> GeTransformation {
    let mut t = GeTransformation::default();
    for i in 0..4 {
        t.m[i][i] = 1.0;
    }
    t
}

impl EeGfxEffectRecord {
    /// Visual variation is local to a queued effect at one game time.
    /// Repainting, skipping or reordering frames cannot advance either saved stream.
    pub(super) fn frame_random(&self, game_time: u32) -> ee_base::random::URandom {
        let seed = game_time.wrapping_mul(0x9e37_79b9) ^ self.handle.wrapping_mul(0x85eb_ca6b);
        ee_base::random::URandom::new(seed)
    }

    /// A new effect's record: `Init`'s values (no handle, on no tile, everyone's, saved), the identity, no position.
    pub fn new(kind: EffectKind) -> EeGfxEffectRecord {
        EeGfxEffectRecord {
            region_table: None,
            kind,
            handle: 0,
            player: 0,
            tile_x: -1,
            tile_y: -1,
            keeps_unit: false,
            local_only: false,
            saved: true,
            transformation: identity(),
            bounding_radius: 0.0,
            position: Ge3DPoint::default(),
            smoke: EeGfxEffectSmoke::default(),
            plume: EeGfxEffectPlume::default(),
            particle: EeGfxEffectParticle::default(),
            particle_view: None,
            ambient: EeGfxEffectAmbient::default(),
            damaged: EeGfxEffectDamaged::default(),
            emitter: EeGfxEffectEmitter::default(),
            aged: EeGfxEffectAged::default(),
            storm: EeGfxEffectStorm::default(),
            icon: EeGfxEffectIcon::default(),
            wall: EeGfxEffectWall::default(),
            tracer: EeGfxEffectTracer::default(),
            tracer_draw: Default::default(),
            shield: EeGfxEffectShield::default(),
            shot: EeGfxEffectShot::default(),
            pass: crate::gfx::effect_additive::EeGfxEffectPass::default(),
            orbit: crate::gfx::effect_orbit::EeGfxEffectOrbit::default(),
            blast: crate::gfx::effect_nuclear::EeGfxEffectBlast::default(),
            vent: crate::gfx::effect_vent::EeGfxEffectVent::default(),
            confirm: crate::gfx::effect_confirm::EeGfxEffectConfirm::default(),
            volcano: crate::gfx::effect_volcano::EeGfxEffectVolcano::default(),
            sprite: crate::gfx::effect_sprite::EeGfxEffectSprite::default(),
            marching: crate::gfx::effect_icons::EeGfxEffectMarching::default(),
            glow: crate::gfx::effect_glow::EeGfxEffectGlow::default(),
            farm: crate::gfx::effect_farm::EeGfxEffectFarm::default(),
            quake: crate::gfx::effect_quake::EeGfxEffectQuake::default(),
            march: crate::gfx::effect_particles::EeGfxEffectMarch::default(),
        }
    }

    /// `EEEffect::Init`'s part (the C++ clears the unit and graphic effect pointers).
    pub fn init(&mut self) {
        self.particle_view = None;
        self.marching.lists = None;
        self.handle = 0;
        self.tile_x = -1;
        self.tile_y = -1;
        self.player = 0;
        self.keeps_unit = false;
        self.saved = true;
        self.local_only = false;
    }

    /// `EEEffect3D::InitTransformation`.
    pub fn init_transformation(&mut self) {
        self.transformation = identity();
        self.bounding_radius = 0.0;
    }

    /// `EEEffect2D::Clear`'s part (the C++ drops the parts and the model pointer).
    pub fn clear_2d(&mut self) {
        self.position = Ge3DPoint::default();
        self.bounding_radius = 0.0;
    }

    /// `MoveToPoint` / `MoveToTransformation`'s region: the region under (x, y) for regions of `size` tiles; whether
    /// it differs from the one the effect is in (the C++ then leaves the old region's list, `set_region`s and joins
    /// the new one).
    pub fn region_of(x: f32, y: f32, size: i32) -> (i32, i32) {
        let rx = um::floor(x);
        let ry = um::floor(y);
        (rx.wrapping_div(size), ry.wrapping_div(size))
    }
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
fn load_transformation<F: FileIo>(f: &mut F, t: &mut GeTransformation) -> Result<()> {
    for value in t.m.iter_mut().flatten() {
        *value = f.read_f32()?;
    }
    Ok(())
}

/// `GETransformation::Save(FSFile&)`.
fn save_transformation<F: FileIo>(f: &mut F, t: &GeTransformation) -> Result<()> {
    t.m.iter().flatten().try_for_each(|&value| f.write_f32(value))
}

/// What `EEEffect::Load` read for the C++: the graphic effect's id (when read: the C++ resolves, references and
/// loads it) and the unit's saved id (when its read was made: the C++ keeps it in the unit pointer for
/// RepairPointers, even after a failed read, as the original).
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct EeGfxEffectLoaded {
    pub graphic_effect_id: u32,
    pub has_graphic_effect: bool,
    pub unit_id: u32,
    pub has_unit: bool,
}

/// `EEEffect::Load`: the graphic effect id, the region, the unit's id, the handle, the keeps-unit flag; the first
/// error.
pub fn load_base<F: FileIo>(r: &mut EeGfxEffectRecord, f: &mut F, out: &mut EeGfxEffectLoaded) -> Result<()> {
    let graphic_effect = f.read_u32()?;
    out.graphic_effect_id = graphic_effect;
    out.has_graphic_effect = true;
    r.tile_x = f.read_i32()?;
    r.tile_y = f.read_i32()?;
    let unit = f.read_u32();
    // the original read both ids into one variable: after a failed read it still holds the first
    out.unit_id = unit.unwrap_or(graphic_effect);
    out.has_unit = true;
    unit?;
    r.handle = f.read_u32()?;
    r.keeps_unit = f.read_bool()?;
    Ok(())
}

/// `EEEffect::Save`: the graphic effect's id (the C++'s `long` copy), the region, the unit's id (-1: none), the
/// handle, the keeps-unit flag; the first error.
pub fn save_base<F: FileIo>(r: &EeGfxEffectRecord, f: &mut F, graphic_effect_id: i32, unit_id: u32) -> Result<()> {
    f.write_i32(graphic_effect_id)?;
    f.write_i32(r.tile_x)?;
    f.write_i32(r.tile_y)?;
    f.write_u32(unit_id)?;
    f.write_u32(r.handle)?;
    f.write_bool(r.keeps_unit)
}

/// `EEEffect3D::Load` after the base's (whose result it ignores): the transformation and the radius.
pub fn load_3d<F: FileIo>(r: &mut EeGfxEffectRecord, f: &mut F) -> Result<()> {
    load_transformation(f, &mut r.transformation)?;
    r.bounding_radius = f.read_f32()?;
    Ok(())
}

/// `EEEffect3D::Save` after the base's (result ignored).
pub fn save_3d<F: FileIo>(r: &EeGfxEffectRecord, f: &mut F) -> Result<()> {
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
    /// a loaded part: the C++ gives it the effect's graphic object, loads its media and keeps it when that
    /// succeeded; the media's result
    fn push(&mut self, part: &EeGfxEffectPart) -> Result<()>;
    fn count(&mut self) -> u32;
    fn get(&mut self, i: u32) -> EeGfxEffectPart;
}

/// `EEEffect2D::Load` after the base's (result ignored): the position, the radius, the parts; the first error,
/// stopping at a part whose media fails.
pub fn load_2d<F: FileIo, P: EffectParts>(r: &mut EeGfxEffectRecord, f: &mut F, parts: &mut P) -> Result<()> {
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
pub fn save_2d<F: FileIo, P: EffectParts>(r: &EeGfxEffectRecord, f: &mut F, parts: &mut P) -> Result<()> {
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

/// `EEE3DSmokeGenerator::Load` after `EEEffect3D::Load` (result ignored): the times; kind 0x1e (the destruction
/// smoke) then the radius, whose result it returns (the generator's ignored).
pub fn load_smoke<F: FileIo>(r: &mut EeGfxEffectRecord, f: &mut F) -> Result<()> {
    let s = &mut r.smoke;
    let times = f.read_f32().and_then(|time| {
        s.time = time;
        s.since_emit = f.read_f32()?;
        Ok(())
    });
    if r.kind != EE_GFX_EFFECT_KIND_DESTRUCTION_SMOKE {
        return times;
    }
    s.radius = f.read_f32()?;
    Ok(())
}

/// `EEE3DSmokeGenerator::Save` after `EEEffect3D::Save` (result ignored); kind 0x1e then the radius.
pub fn save_smoke<F: FileIo>(r: &EeGfxEffectRecord, f: &mut F) -> Result<()> {
    let times = f.write_f32(r.smoke.time).and_then(|()| f.write_f32(r.smoke.since_emit));
    if r.kind == EE_GFX_EFFECT_KIND_DESTRUCTION_SMOKE {
        return f.write_f32(r.smoke.radius);
    }
    times
}

/// `EEE2DSmokePlume::Load`'s own reads after `EEEffect2D::Load` (result ignored) and the C++'s media load: the
/// point, age, rotation, brightness, the first error; kind 0xc then the velocity, whose result it returns (the
/// puff's ignored).
pub fn load_plume<F: FileIo>(r: &mut EeGfxEffectRecord, f: &mut F) -> Result<()> {
    let p = &mut r.plume;
    let puff = load_point(f).and_then(|start| {
        p.start = start;
        p.age = f.read_f32()?;
        p.rotation = f.read_f32()?;
        p.brightness = f.read_f32()?;
        Ok(())
    });
    if r.kind != EE_GFX_EFFECT_KIND_VELOCITY_PARTICLE {
        return puff;
    }
    p.velocity = load_point(f)?;
    Ok(())
}

/// `EEE2DSmokePlume::Save`'s own writes after `EEEffect2D::Save` (result ignored); kind 0xc then the velocity.
pub fn save_plume<F: FileIo>(r: &EeGfxEffectRecord, f: &mut F) -> Result<()> {
    let p = &r.plume;
    let puff = save_point(f, &p.start).and_then(|()| {
        f.write_f32(p.age)?;
        f.write_f32(p.rotation)?;
        f.write_f32(p.brightness)
    });
    if r.kind == EE_GFX_EFFECT_KIND_VELOCITY_PARTICLE {
        return save_point(f, &p.velocity);
    }
    puff
}

// ---- the smoke generators (EEE3DSmokeGenerator; kinds 0x2b, 0x2c damage smoke, 0x1e destruction smoke)

/// The plain smoke generator (on a unit or at a point).
pub const EE_GFX_EFFECT_KIND_SMOKE_GENERATOR: EffectKind = EffectKind(0x2b);
/// The damage smoke: puffs from a damaged unit's tag points, more often the lower its hit points.
pub const EE_GFX_EFFECT_KIND_DAMAGE_SMOKE: EffectKind = EffectKind(smoke::DAMAGE.0);
/// The destruction smoke: lines thrown out around a destroyed unit at its set-up.
pub const EE_GFX_EFFECT_KIND_DESTRUCTION_SMOKE: EffectKind = EffectKind(smoke::DESTRUCTION.0);

/// `kActionDead`.
pub const EE_GFX_EFFECT_ACTION_DEAD: i32 = smoke::DEAD;

/// The world a smoke generator's tick and set-up call into (in order: each puff is created before the next one's
/// draws, as the original).
pub trait SmokeHost {
    /// the damage smoke's tag point `i` (`GetPoint(frame, the scaled location)`)
    fn tag_point(&mut self, i: u32) -> Ge3DPoint;
    /// `CreatePlacedEffect(point, mLinkedEffect1, NULL)`; its result
    fn place(&mut self, point: Ge3DPoint) -> OpResult;
    /// `CreateLineEffect(line, mLinkedEffect1, NULL)`
    fn line(&mut self, start: Ge3DPoint, direction: Ge3DPoint);
}

/// `EEE3DSmokeGenerator::Step` (and the damage smoke's): 7 when it ends.
pub fn smoke_step<H: SmokeHost>(
    rng: &EffectRandom,
    r: &mut EeGfxEffectRecord,
    t: &EeGfxSmokeTick,
    host: &mut H,
) -> OpResult {
    let transform = r.transformation;
    let origin = Ge3DPoint { x: transform.x(), y: transform.y(), z: transform.z() };
    let step = r.smoke.step(r.kind.graphic(), origin, t, rng);
    let mut result = if step.expired { Err(Stop::Ended) } else { Ok(()) };
    match step.emission {
        Emission::None => {}
        Emission::Puff(point) => {
            let _ = host.place(point);
        }
        Emission::DamageAtUnit(center) => result = host.place(t.damage_puff(center, rng)),
        Emission::DamageAtTags(count) => {
            for i in 0..count {
                let center = host.tag_point(i);
                result = host.place(t.damage_puff(center, rng));
            }
        }
    }
    step.complete(&mut r.smoke);
    result
}

/// `EEE3DDestructionSmoke::SetUp`: lines from the centre out in random directions, more for a bigger radius; the
/// other smoke generators set up nothing. 0.
pub fn smoke_set_up<H: SmokeHost>(
    rng: &EffectRandom,
    r: &EeGfxEffectRecord,
    s: &EeGfxSmokeSetUp,
    host: &mut H,
) -> OpResult {
    let t = r.transformation;
    let center = Ge3DPoint { x: t.x(), y: t.y(), z: t.z() };
    for (start, direction) in s.lines(r.kind.graphic(), r.smoke.radius, center, rng) {
        host.line(start, direction);
    }
    Ok(())
}

// ---- the smoke puffs (EEE2DSmokePlume; kinds 0xb, 0xc velocity particle)

/// The smoke puff.
pub const EE_GFX_EFFECT_KIND_SMOKE_PLUME: EffectKind = EffectKind(0xb);
/// The velocity particle: a puff thrown along a line's direction, slowing down over the effect's int param 1.
pub const EE_GFX_EFFECT_KIND_VELOCITY_PARTICLE: EffectKind =
    EffectKind(ee_sim::world::effect_store::plume::VELOCITY_PARTICLE.0);

/// `EEE2DSmokePlume(point, ...)`: at the point, a random rotation, then a random brightness in param 1 +- param 2
/// clamped to 0..1 (the original's `max`/`min` macros); the velocity particle's velocity.
pub fn plume_new(
    rng: &EffectRandom,
    r: &mut EeGfxEffectRecord,
    start: Ge3DPoint,
    param1: f32,
    param2: f32,
    velocity: Ge3DPoint,
) {
    r.plume = EeGfxEffectPlume::new(rng, start, param1, param2, velocity);
}

/// `EEE2DSmokePlume::Step` (and `EEE2DVelocityParticle::Step`): 7 once its life is over; `moved`: the velocity
/// particle moved (the C++ then sets the effect's position to the puff's point: `SetPosition(mStart)`).
pub fn plume_step(r: &mut EeGfxEffectRecord, t: &EeGfxPlumeTick, moved: &mut bool) -> OpResult {
    let motion = r.plume.step(r.kind.graphic(), t);
    *moved = motion == Motion::Moved;
    if motion == Motion::Finished {
        Err(Stop::Ended)
    } else {
        Ok(())
    }
}

// ---- the marching icons' layouts (EEE2DMarchingIcons; kinds 0x10 circle, 0xf square)

/// The icons on a circle (the original's `EEE2DCircularMarchingIcons`).
pub const EE_GFX_EFFECT_KIND_CIRCULAR_ICONS: EffectKind = EffectKind(0x10);
/// The icons on a square (the original's `EEE2DSquareMarchingIcons`).
pub const EE_GFX_EFFECT_KIND_SQUARE_ICONS: EffectKind = EffectKind(0xf);

/// `ComputeOffsets`' candidates in order (the C++ keeps those `IsIconShown` takes): `count` icons spaced evenly from
/// `angle`, on the circle of `radius` (the effect's bounding radius) or the square of half side `half_side` (the
/// graphic effect's param 1).
pub fn marching_offsets(kind: EffectKind, count: i32, angle: f32, radius: f32, half_side: f32) -> Vec<Ge3DPoint> {
    let mut out = vec![Ge3DPoint::default(); count.max(0) as usize];
    let n = marching_offsets_into(kind, count, angle, radius, half_side, &mut out);
    out.truncate(n);
    out
}

/// `marching_offsets` into `out` (no allocation: the tick makes none the original did not); the count written.
pub fn marching_offsets_into(
    kind: EffectKind,
    count: i32,
    angle: f32,
    radius: f32,
    half_side: f32,
    out: &mut [Ge3DPoint],
) -> usize {
    if count <= 0 {
        return 0;
    }
    let step = 6.2831855 / count as f32;
    let mut n = 0;
    for i in 0..count {
        if n == out.len() {
            break;
        }
        let a = angle + i as f32 * step;
        out[n] =
            if kind == EE_GFX_EFFECT_KIND_SQUARE_ICONS { square_icon(a, half_side) } else { circle_icon(a, radius) };
        n += 1;
    }
    n
}

/// `EEE2DCircularMarchingIcons::AddIcon`'s point (the exe's pi/2, not `UMSin`'s).
fn circle_icon(angle: f32, radius: f32) -> Ge3DPoint {
    Ge3DPoint { x: um::um_cos(angle) * radius, y: um::um_cos(1.5707964 - angle) * radius, z: 0.0 }
}

/// `EEE2DSquareMarchingIcons::AddIcon`'s point: the angle mapped onto the square's perimeter, one side per quarter.
fn square_icon(angle: f32, radius: f32) -> Ge3DPoint {
    let mut angle = angle;
    let sign: i32 = if angle >= 0.0 { 1 } else { -1 };
    while sign as f32 * angle > 6.2831855 {
        angle -= sign as f32 * 6.2831855;
    }
    let mut fraction = angle.abs() * 0.15915494;
    let mut p = Ge3DPoint::default();
    if fraction > 0.875 || fraction <= 0.125 {
        p.x = radius;
        fraction += 0.125;
        if fraction > 1.0 {
            fraction -= 1.0;
        }
        p.y = (fraction * 4.0 - 0.5) * radius * 2.0;
    } else if fraction <= 0.375 {
        p.y = radius;
        p.x = -(((fraction - 0.125) * 4.0 - 0.5) * radius * 2.0);
    } else if fraction <= 0.625 {
        p.x = -radius;
        p.y = -(((fraction - 0.375) * 4.0 - 0.5) * radius * 2.0);
    } else {
        p.y = -radius;
        p.x = ((fraction - 0.625) * 4.0 - 0.5) * radius * 2.0;
    }
    p
}

/// The square's bounding radius: its half diagonal (`sqrt` through `double`).
pub fn square_radius(half_side: f32) -> f32 {
    um::sqrt(half_side * half_side + half_side * half_side)
}

// ---- the pooled particles (EEE2DParticle, kind 0x2e; EEE3DParticle, kind 0x39)

/// The 2D particle (a billboard).
pub const EE_GFX_EFFECT_KIND_PARTICLE_2D: EffectKind = EffectKind(0x2e);
/// The 3D particle (a model).
pub const EE_GFX_EFFECT_KIND_PARTICLE_3D: EffectKind = EffectKind(particle::MODEL.0);

/// Render placement can depend on queue frequency (particles) or viewer selection
/// (marching icons). Neither may change the effect's saved coordinates.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub(super) struct DisplayPlacement {
    pub position: Ge3DPoint,
    pub region: (i32, i32),
}

/// The queue integrates motion from the previous visible position. Only
/// the display region follows it. The saved origin and velocity stay as
/// they would in a session with no rendered frames.
#[derive(Clone, Debug, PartialEq)]
pub(super) struct ParticleView {
    pub motion: EeGfxEffectParticle,
    pub placement: DisplayPlacement,
}

impl EeGfxEffectRecord {
    pub(super) fn display_particle(&self) -> EeGfxEffectParticle {
        self.particle_view.as_ref().map_or(self.particle, |v| v.motion)
    }

    fn display_placement(&self) -> Option<&DisplayPlacement> {
        self.particle_view.as_ref().map(|v| &v.placement).or_else(|| self.marching.lists.as_ref().map(|v| &v.placement))
    }

    pub(super) fn display_position(&self, origin: Ge3DPoint) -> Ge3DPoint {
        self.display_placement().map_or(origin, |v| v.position)
    }

    pub(super) fn display_region(&self) -> (i32, i32) {
        self.display_placement().map_or((self.tile_x, self.tile_y), |v| v.region)
    }

    pub(super) fn set_display_region(&mut self, region: (i32, i32)) {
        if let Some(view) = &mut self.particle_view {
            view.placement.region = region;
        } else if let Some(view) = &mut self.marching.lists {
            view.placement.region = region;
        } else {
            (self.tile_x, self.tile_y) = region;
        }
    }
}

/// `EEE2DParticle::SetUp`'s and `EEE3DParticle::SetUp`'s state (the C++ sets the radius and loads the graphic):
/// age 0, the turn (2D: one draw for the rotation when int param 1 is 0; 3D: yaw, pitch and roll), then the
/// brightness in param 2 +- param 3 clamped to 0..1 (the 3D particle spells the range differently: kept).
pub fn particle_set_up(rng: &EffectRandom, r: &mut EeGfxEffectRecord, s: &EeGfxParticleSetUp) {
    r.particle.set_up(r.kind.graphic(), rng, s);
}

/// The terrain a bouncing particle asks (`GETerrainMesh`).
pub trait ParticleGround {
    fn is_valid_tile(&mut self, x: u32, y: u32) -> bool;
    fn is_space_tile(&mut self, x: u32, y: u32) -> bool;
    fn mesh_z(&mut self, x: f32, y: f32) -> f32;
    fn mesh_normal(&mut self, x: f32, y: f32) -> Ge3DPoint;
}

/// `EEE2DParticle::Update` / `EEE3DParticle::Update` (run by the renderer's `Queue`): the move by the game time since
/// the last one (drag, gravity, wind and lift, a bounce off the ground with flag 2); 7 once past the duration (the
/// 2D particle also off the map).
pub fn particle_update<G: ParticleGround>(
    r: &mut EeGfxEffectRecord,
    t: &EeGfxParticleTick,
    ground: &mut G,
) -> OpResult {
    let view = r.particle_view.get_or_insert_with(|| {
        Box::new(ParticleView {
            motion: r.particle,
            placement: DisplayPlacement { position: t.position, region: (r.tile_x, r.tile_y) },
        })
    });
    let p = &mut view.motion;
    let contact = match p.update(r.kind.graphic(), t) {
        Update::Complete => return Ok(()),
        Update::Finished => return Err(Stop::Ended),
        Update::Terrain(contact) => contact,
    };
    let [x, y] = contact.tile;
    if !ground.is_valid_tile(x, y) {
        return if contact.off_map() == Update::Finished { Err(Stop::Ended) } else { Ok(()) };
    }
    let pos = contact.position;
    let height = ground.mesh_z(pos.x, pos.y);
    let solid = match contact.surface(height) {
        Surface::AboveGround => false,
        Surface::CheckSpace => !ground.is_space_tile(x, y),
        Surface::Solid => true,
    };
    let bounce = solid.then(|| (height, ground.mesh_normal(pos.x, pos.y)));
    contact.resolve(p, bounce);
    Ok(())
}

/// Expiration uses only the saved time and duration. The same step can
/// advance the display region once after a successful visual move.
pub(super) fn particle_step(r: &mut EeGfxEffectRecord, now: f32) -> std::result::Result<Option<Ge3DPoint>, Stop> {
    if r.particle.step(r.kind.graphic(), now) == Motion::Finished {
        return Err(Stop::Ended);
    }
    let Some(view) = &mut r.particle_view else { return Ok(None) };
    if !std::mem::take(&mut view.motion.moved) {
        return Ok(None);
    }
    view.placement.position = view.motion.draw_position;
    Ok(Some(view.placement.position))
}

/// `Clear`'s state (the C++ drops the graphic object).
pub fn particle_clear(r: &mut EeGfxEffectRecord) {
    r.particle = EeGfxEffectParticle::default();
    r.particle_view = None;
}

/// The particles' Load after the base's (result ignored) and the C++'s media load: the velocity, age, the turn (2D
/// rotation; 3D yaw, pitch, roll), brightness, and from 0.218 the last move's clock; the first error. On success
/// the C++ sets the draw position from the effect's and the duration from the graphic effect (`loaded`).
pub fn load_particle<F: FileIo>(
    r: &mut EeGfxEffectRecord,
    f: &mut F,
    version: SaveVersion,
    loaded: &mut bool,
) -> Result<()> {
    r.particle_view = None;
    let three_d = r.kind == EE_GFX_EFFECT_KIND_PARTICLE_3D;
    let p = &mut r.particle;
    *loaded = false;
    p.velocity = load_point(f)?;
    p.age = f.read_f32()?;
    p.yaw = f.read_f32()?;
    if three_d {
        p.pitch = f.read_f32()?;
        p.roll = f.read_f32()?;
    }
    p.brightness = f.read_f32()?;
    p.moved = false;
    *loaded = true;
    p.last_time = if version <= SaveVersion::minor(0xd9) { 0.0 } else { f.read_f32()? };
    Ok(())
}

/// The particles' Save after the base's (result ignored).
pub fn save_particle<F: FileIo>(r: &EeGfxEffectRecord, f: &mut F) -> Result<()> {
    let p = &r.particle;
    save_point(f, &p.velocity)?;
    f.write_f32(p.age)?;
    f.write_f32(p.yaw)?;
    if r.kind == EE_GFX_EFFECT_KIND_PARTICLE_3D {
        f.write_f32(p.pitch)?;
        f.write_f32(p.roll)?;
    }
    f.write_f32(p.brightness)?;
    f.write_f32(p.last_time)
}

// ---- the battlefield decals (EEE2DBattlefieldAmbient, kind 0x32)

/// What a decal's constructor reads from its graphic effect: `GetStartSize()`, `GetSize()`, `mIntParam1`, `mFlag1`.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct EeGfxAmbientNew {
    pub start_size: f32,
    pub size: f32,
    pub int_param1: i32,
    pub flag1: bool,
}

/// `EEE2DBattlefieldAmbient(point, ...)`: a random size, the four corners on the terrain; off the map or not level
/// (a rise over 0.03) it is hidden and expires at once (age 1), else a random turn when flag 1 asks and the
/// transformation at the point. The original's on-slope branch cannot run (an uneven corner hides the decal first):
/// kept.
pub fn ambient_new<G: ParticleGround>(
    rng: &EffectRandom,
    r: &mut EeGfxEffectRecord,
    at: Ge3DPoint,
    n: &EeGfxAmbientNew,
    ground: &mut G,
) {
    let a = &mut r.ambient;
    a.age = 0.0;
    a.hidden = 0.0;
    a.kind = n.int_param1 as u32;
    a.size = n.start_size + rng.random() * (n.size - n.start_size);
    a.center = at;
    let h = a.size * 0.5;
    a.corners[0].x = at.x - h;
    a.corners[0].y = at.y - h;
    a.corners[1].x = at.x + h;
    a.corners[1].y = at.y - h;
    a.corners[2].x = at.x + h;
    a.corners[2].y = at.y + h;
    a.corners[3].x = at.x - h;
    a.corners[3].y = at.y + h;
    let mut level = true;
    let mut first = 0.0f32;
    for i in 0..4 {
        let x = um::floor_unsigned(a.corners[i].x);
        let y = um::floor_unsigned(a.corners[i].y);
        if !ground.is_valid_tile(x, y) {
            a.hidden = 1.0;
            break;
        }
        a.corners[i].z = ground.mesh_z(a.corners[i].x, a.corners[i].y);
        let z = a.corners[i].z;
        if i == 0 {
            first = a.corners[0].z;
        } else if level {
            let rise = z - first;
            if rise > 0.03 || rise < -0.03 {
                level = false;
                a.hidden = 1.0;
            }
        }
    }
    if a.hidden != 0.0 {
        a.age = 1.0;
    } else {
        if level {
            a.on_slope = 0;
            a.rotation = if n.flag1 { rng.random() * 6.2831855 } else { 0.0 };
        } else {
            a.on_slope = 1;
            a.rotation = 0.0;
        }
        a.transformation.m[0][3] = at.x;
        a.transformation.m[1][3] = at.y;
        a.transformation.m[2][3] = at.z;
    }
}

/// `EEE2DBattlefieldAmbient::Step`: the age by the tick over the duration; 7 past 1.
pub fn ambient_step(r: &mut EeGfxEffectRecord, tick_seconds: f32, duration: u32) -> OpResult {
    if lifetime::expired(&mut r.ambient.age, tick_seconds * 1000.0, duration) {
        Err(Stop::Ended)
    } else {
        Ok(())
    }
}

/// `EEE2DBattlefieldAmbient::Load`'s own reads after the base's (ignored) and the media load: the transformation,
/// age, centre, type, rotation, size, slope flag and corners, each after the last succeeded; hidden by the slope
/// flag whatever was read.
pub fn load_ambient<F: FileIo>(r: &mut EeGfxEffectRecord, f: &mut F) -> Result<()> {
    let a = &mut r.ambient;
    let mut read = || {
        load_transformation(f, &mut a.transformation)?;
        a.age = f.read_f32()?;
        a.center = load_point(f)?;
        a.kind = f.read_i32()? as u32;
        a.rotation = f.read_f32()?;
        a.size = f.read_f32()?;
        a.on_slope = f.read_i32()? as u32;
        for corner in &mut a.corners {
            *corner = load_point(f)?;
        }
        Ok(())
    };
    let result = read();
    a.hidden = if a.on_slope != 0 { 1.0 } else { 0.0 };
    result
}

/// `EEE2DBattlefieldAmbient::Save`'s own writes after the base's (ignored).
pub fn save_ambient<F: FileIo>(r: &EeGfxEffectRecord, f: &mut F) -> Result<()> {
    let a = &r.ambient;
    save_transformation(f, &a.transformation)?;
    f.write_f32(a.age)?;
    save_point(f, &a.center)?;
    f.write_i32(a.kind as i32)?;
    f.write_f32(a.rotation)?;
    f.write_f32(a.size)?;
    f.write_i32(a.on_slope as i32)?;
    a.corners.iter().try_for_each(|corner| save_point(f, corner))
}

// ---- the damage controller (EEEDamagedEffect, kind 0x3e)

/// `kEffectDamaged`: the damage controller (on `EEE2DRust`: its virtuals answer here, its tick and files are the C++'s
/// calls of `ee_gfx_effect_damaged_step`, `ee_gfx_effect_load_damaged` and `ee_gfx_effect_save_damaged`).
pub const EE_GFX_EFFECT_KIND_DAMAGED: EffectKind = EffectKind(0x3e);

/// The world the damage controller's tick calls into, in the original's order.
pub trait DamagedHost {
    /// `CreateUnitEffect(unit, linked effect 1 or 2, &handle, 0, index, 0)`: the handle
    fn create(&mut self, secondary: bool, index: u32) -> u32;
    /// `DestroyEffect(handle)`
    fn destroy(&mut self, handle: u32);
}

/// `EEEDamagedEffect::Step`: one child effect (and its secondary) per damage tag point, more as the health drops;
/// none on a hidden unit; once finished, destroys them all and returns 7.
pub fn damaged_step<H: DamagedHost>(
    finished: &mut bool,
    lists: &mut EeGfxEffectLists,
    t: &EeGfxDamagedTick,
    host: &mut H,
) -> OpResult {
    let mut changes = t.step(finished, lists);
    while let Some(action) = changes.next_action(lists) {
        match action {
            DamageAction::Create(child, index) => {
                let handle = host.create(child == Child::Secondary, index);
                lists.created(child, handle);
            }
            DamageAction::Destroy(handle) => host.destroy(handle),
        }
    }
    if changes.expired {
        Err(Stop::Ended)
    } else {
        Ok(())
    }
}

/// `EEEDamagedEffect::Load`'s own reads after the base's (ignored): whether secondaries were saved, the handles,
/// and from 0.249 the finished flag; the first error.
pub fn load_damaged<F: FileIo>(
    finished: &mut bool,
    lists: &mut EeGfxEffectLists,
    f: &mut F,
    version: SaveVersion,
) -> Result<()> {
    let has_second = f.read_bool()?;
    for _ in 0..f.read_u32()? {
        lists.primary.push(f.read_u32()?);
        if has_second {
            lists.secondary.push(f.read_u32()?);
        }
    }
    if version >= SaveVersion::minor(0xf9) {
        *finished = f.read_bool()?;
    }
    Ok(())
}

/// `EEEDamagedEffect::Save`'s own writes after the base's (ignored): whether linked effect 2 is set, the handles
/// (each primary with its secondary), the finished flag; the first error.
pub fn save_damaged<F: FileIo>(finished: bool, lists: &EeGfxEffectLists, f: &mut F, has_linked2: bool) -> Result<()> {
    f.write_bool(has_linked2)?;
    f.write_u32(lists.primary.len() as u32)?;
    for (i, &primary) in lists.primary.iter().enumerate() {
        f.write_u32(primary)?;
        if has_linked2 {
            f.write_u32(lists.secondary.get(i).copied().unwrap_or(0))?;
        }
    }
    f.write_bool(finished)
}

// ---- the particle emitter (EEE3DParticleEmitter, kind 0x3a)

/// `EEE3DParticleEmitter::Step`'s start: the tick in ms (`GetTickSeconds() * 1000`) added to the running time;
/// returns it (the move takes it in seconds, `/ 1000`).
pub fn emitter_begin(r: &mut EeGfxEffectRecord, tick_seconds: f32) -> f32 {
    r.emitter.begin(tick_seconds)
}

/// `EEE3DParticleEmitter::Move`: drag, gravity, wind and rise on the velocity, the next position from the
/// transformation's; with flag 2 a bounce off the terrain, 7 off the map.
pub fn emitter_move<G: ParticleGround>(
    r: &mut EeGfxEffectRecord,
    seconds: f32,
    m: &EeGfxEmitterMove,
    ground: &mut G,
    out: &mut Ge3DPoint,
) -> OpResult {
    let t = r.transformation;
    let origin = Ge3DPoint { x: t.x(), y: t.y(), z: t.z() };
    let v = &mut r.emitter.velocity;
    *out = m.advance(v, origin, seconds);
    if let Some([x, y]) = m.terrain_tile(*out) {
        if !ground.is_valid_tile(x, y) {
            return Err(Stop::Ended);
        }
        let height = ground.mesh_z(out.x, out.y);
        if out.z <= height {
            let normal = ground.mesh_normal(out.x, out.y);
            particle::bounce(out, v, height, normal, m.param10);
        }
    }
    Ok(())
}

/// The emitter's line effects (`CreateLineEffect(line, mLinkedEffect1, NULL)`; its result).
pub trait EmitterHost {
    fn line(&mut self, start: Ge3DPoint, direction: Ge3DPoint) -> OpResult;
}

/// `EEE3DParticleEmitter::Step`'s burst (when the effect goes on): the countdown by the tick; when it runs out,
/// `count` line particles from the location, each spread, turned by a random pitch and yaw from the transformation
/// and thrown at a random speed, then a new random countdown. Returns the last line's result (`result` without a
/// burst).
pub fn emitter_burst<H: EmitterHost>(
    rng: &EffectRandom,
    r: &mut EeGfxEffectRecord,
    delta: f32,
    (location, transformation): (Ge3DPoint, &GeTransformation),
    b: &EeGfxEmitterBurst,
    result: OpResult,
    host: &mut H,
) -> OpResult {
    let mut result = result;
    if r.emitter.burst_due(delta) {
        for (start, direction) in b.lines(rng, location, *transformation) {
            result = host.line(start, direction);
        }
        r.emitter.reset_countdown(rng, b);
    }
    result
}

/// `EEE3DParticleEmitter::Load`'s own reads after `EEEffect3D::Load` (ignored): the velocity, running time,
/// countdown and tag point; the first error.
pub fn load_emitter<F: FileIo>(r: &mut EeGfxEffectRecord, f: &mut F) -> Result<()> {
    let e = &mut r.emitter;
    e.velocity = load_point(f)?;
    e.time = f.read_f32()?;
    e.emit_time = f.read_f32()?;
    e.tag_point = f.read_u32()?;
    Ok(())
}

/// `EEE3DParticleEmitter::Save`'s own writes.
pub fn save_emitter<F: FileIo>(r: &EeGfxEffectRecord, f: &mut F) -> Result<()> {
    let e = &r.emitter;
    save_point(f, &e.velocity)?;
    f.write_f32(e.time)?;
    f.write_f32(e.emit_time)?;
    f.write_u32(e.tag_point)
}

// ---- the effects that only age (EEE3DWaterSplash 0x1b, EEE2DShockwave 0x12, EEE3DScreenFlash 0x46, EEE2DWaterRipple 0x22)

/// The water splash.
pub const EE_GFX_EFFECT_KIND_WATER_SPLASH: EffectKind = EffectKind(0x1b);
/// The shock wave.
pub const EE_GFX_EFFECT_KIND_SHOCKWAVE: EffectKind = EffectKind(0x12);
/// The screen flash.
pub const EE_GFX_EFFECT_KIND_SCREEN_FLASH: EffectKind = EffectKind(lifetime::SCREEN_FLASH.0);
/// The water ripple.
pub const EE_GFX_EFFECT_KIND_WATER_RIPPLE: EffectKind = EffectKind(lifetime::WATER_RIPPLE.0);

/// The aged effects' `Step`: the age by the tick in ms over the duration; finished once past 1 (the screen flash
/// at 1). The ripple, still young, sits at water level and asks whether its tile is blocked: it ends unless it is.
pub fn aged_step(r: &mut EeGfxEffectRecord, tick_seconds: f32, duration: u32) -> AgeStep {
    let a = &mut r.aged;
    lifetime::age_step(r.kind.graphic(), &mut a.age, &mut a.transformation, tick_seconds, duration)
}

/// The blast wave.
pub const EE_GFX_EFFECT_KIND_BLAST_WAVE: EffectKind = EffectKind(lifetime::BLAST_WAVE.0);
/// The teleport.
pub const EE_GFX_EFFECT_KIND_TELEPORT: EffectKind = EffectKind(0x3f);
/// The time warp.
pub const EE_GFX_EFFECT_KIND_TIME_WARP: EffectKind = EffectKind(0x44);

/// The blast wave's, teleport's and time warp's `Step` (the blast wave follows its unit first, in the C++):
/// - the blast wave, while aging, ages by the tick over the duration; it ends once past 1;
/// - the teleport and the time warp age by the tick in ms and, within the duration, move down (flag 1) or up by the
///   speed times the tick in seconds; they end past the duration.
///
/// True when it moved: the caller moves it to its new transformation's region.
pub fn timed_step(r: &mut EeGfxEffectRecord, t: &EeGfxTimedTick) -> std::result::Result<bool, Stop> {
    match t.step(r.kind.graphic(), &mut r.aged.age, r.aged.aging, &mut r.transformation.m[2][3]) {
        Motion::Moved => Ok(true),
        Motion::Finished => Err(Stop::Ended),
        Motion::Stationary => Ok(false),
    }
}

/// The aged effects' own Load after the base's and the media load: the ripple's transformation, then the age, then
/// the blast wave's aging flag; the first error.
pub fn load_aged<F: FileIo>(r: &mut EeGfxEffectRecord, f: &mut F) -> Result<()> {
    let a = &mut r.aged;
    if r.kind == EE_GFX_EFFECT_KIND_WATER_RIPPLE {
        // the original ignores its result
        let _ = load_transformation(f, &mut a.transformation);
    }
    a.age = f.read_f32()?;
    if r.kind == EE_GFX_EFFECT_KIND_BLAST_WAVE {
        a.aging = f.read_bool()?;
    }
    Ok(())
}

/// The aged effects' own Save.
pub fn save_aged<F: FileIo>(r: &EeGfxEffectRecord, f: &mut F) -> Result<()> {
    let a = &r.aged;
    if r.kind == EE_GFX_EFFECT_KIND_WATER_RIPPLE {
        let _ = save_transformation(f, &a.transformation);
    }
    f.write_f32(a.age)?;
    if r.kind == EE_GFX_EFFECT_KIND_BLAST_WAVE {
        f.write_bool(a.aging)?;
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::gfx::effect_file_mock::TypedFile;
    use ee_base::fs::FsWrite;
    use ee_base::random::URandom;

    #[derive(Default)]
    struct Parts(Vec<EeGfxEffectPart>, Option<Error>);

    impl EffectParts for Parts {
        fn push(&mut self, part: &EeGfxEffectPart) -> Result<()> {
            if let Some(error) = self.1 {
                return Err(error);
            }
            self.0.push(*part);
            Ok(())
        }
        fn count(&mut self) -> u32 {
            self.0.len() as u32
        }
        fn get(&mut self, i: u32) -> EeGfxEffectPart {
            self.0[i as usize]
        }
    }

    fn sample() -> EeGfxEffectRecord {
        let mut r = EeGfxEffectRecord::new(EffectKind(0x2b));
        r.handle = 77;
        r.tile_x = 3;
        r.tile_y = -1;
        r.keeps_unit = true;
        r.transformation.m[0][3] = 12.5;
        r.transformation.m[2][1] = -0.25;
        r.bounding_radius = 1.75;
        r.position = Ge3DPoint { x: 1.0, y: 2.0, z: 3.0 };
        r.smoke = EeGfxEffectSmoke { time: 10.0, since_emit: 2.5, radius: 0.5 };
        r
    }

    #[test]
    fn new_records_hold_init_s_values() {
        let r = EeGfxEffectRecord::new(EffectKind(9));
        assert_eq!((r.kind, r.handle, r.player, r.tile_x, r.tile_y), (EffectKind(9), 0, 0, -1, -1));
        assert!(!r.keeps_unit && !r.local_only && r.saved);
        assert_eq!(r.transformation, identity());
        let mut s = sample();
        s.player = 4;
        s.local_only = true;
        s.saved = false;
        s.init();
        assert_eq!((s.handle, s.player, s.tile_x, s.keeps_unit, s.local_only, s.saved), (0, 0, -1, false, false, true));
        assert_eq!(s.kind, EffectKind(0x2b));
        s.init_transformation();
        s.clear_2d();
        assert_eq!((s.transformation, s.bounding_radius, s.position), (identity(), 0.0, Ge3DPoint::default()));
    }

    #[test]
    fn the_base_and_3d_save_in_the_original_s_order_and_types() {
        let r = sample();
        let mut f = TypedFile::default();
        assert_eq!(save_base(&r, &mut f, 41, u32::MAX), Ok(()));
        assert_eq!(save_3d(&r, &mut f), Ok(()));
        assert_eq!(save_smoke(&r, &mut f), Ok(()));
        let types: String = f.items.iter().map(|i| i.0).collect();
        assert_eq!(types, "iiiuub".to_owned() + &"f".repeat(17) + "ff");
        assert_eq!(f.items[0].1, 41);
        assert_eq!(f.items[2].1, u32::MAX);
        assert_eq!(f.items[3].1, u32::MAX);
        assert_eq!(f.items[4].1, 77);
        // the reads take back what was written (the file's types checked)
        let mut back = EeGfxEffectRecord::new(EffectKind(0x2b));
        let mut g = TypedFile {
            items: f.items.iter().map(|&(t, v)| (if t == 'i' && v == 41 { 'u' } else { t }, v)).collect(),
            ..Default::default()
        };
        // the graphic effect id is written as a long and read as an unsigned long
        g.items[3].0 = 'u';
        let mut out = EeGfxEffectLoaded::default();
        assert_eq!(load_base(&mut back, &mut g, &mut out), Ok(()));
        assert_eq!(load_3d(&mut back, &mut g), Ok(()));
        assert_eq!(load_smoke(&mut back, &mut g), Ok(()));
        assert_eq!(
            out,
            EeGfxEffectLoaded { graphic_effect_id: 41, has_graphic_effect: true, unit_id: u32::MAX, has_unit: true }
        );
        assert_eq!((back.tile_x, back.tile_y, back.handle, back.keeps_unit), (3, -1, 77, true));
        assert_eq!((back.transformation, back.bounding_radius, back.smoke.time), (r.transformation, 1.75, 10.0));
        assert_eq!(back.smoke.radius, 0.0);
    }

    #[test]
    fn a_failed_read_stops_where_the_original_does() {
        let r = sample();
        let mut f = TypedFile::default();
        assert_eq!(save_base(&r, &mut f, 5, 9), Ok(()));
        f.items[0].0 = 'u';
        // the unit's read fails: its id is still taken, the rest is not read
        let mut g = TypedFile { items: f.items.clone(), fail_at: Some(3), ..Default::default() };
        let mut back = EeGfxEffectRecord::new(EffectKind(1));
        let mut out = EeGfxEffectLoaded::default();
        assert_eq!(load_base(&mut back, &mut g, &mut out), Err(Error::EndOfFile));
        assert!(out.has_graphic_effect && out.has_unit);
        assert_eq!((back.tile_x, back.handle), (3, 0));
        let mut g = TypedFile { items: f.items.clone(), fail_at: Some(0), ..Default::default() };
        let mut out = EeGfxEffectLoaded::default();
        assert_eq!(load_base(&mut EeGfxEffectRecord::new(EffectKind(1)), &mut g, &mut out), Err(Error::EndOfFile));
        assert!(!out.has_graphic_effect && !out.has_unit);
        // a failed write stops the save
        let mut h = TypedFile { fail_at: Some(2), ..Default::default() };
        assert_eq!(save_base(&r, &mut h, 5, 9), Err(Error::Failed));
        assert_eq!(h.items.len(), 2);
        // the destruction smoke's radius result is the one returned
        let mut d = EeGfxEffectRecord::new(EE_GFX_EFFECT_KIND_DESTRUCTION_SMOKE);
        let mut m = TypedFile {
            items: vec![('f', 1.0f32.to_bits()), ('f', 2.0f32.to_bits()), ('f', 4.0f32.to_bits())],
            ..Default::default()
        };
        assert_eq!(load_smoke(&mut d, &mut m), Ok(()));
        assert_eq!(d.smoke, EeGfxEffectSmoke { time: 1.0, since_emit: 2.0, radius: 4.0 });
        let mut m = TypedFile { items: vec![('f', 1.0f32.to_bits())], ..Default::default() };
        assert_eq!(load_smoke(&mut d, &mut m), Err(Error::EndOfFile));
    }

    #[test]
    fn the_2d_state_saves_its_parts_and_loads_the_kept_ones() {
        let r = sample();
        let mut parts = Parts::default();
        parts.0.push(EeGfxEffectPart {
            position: Ge3DPoint { x: 4.0, y: 5.0, z: 6.0 },
            tag: 10000,
            frame: 3,
            time: 0.5,
            done: false,
        });
        parts.0.push(EeGfxEffectPart { position: Ge3DPoint::default(), tag: 2, frame: 0, time: 0.0, done: true });
        let mut f = TypedFile::default();
        assert_eq!(save_2d(&r, &mut f, &mut parts), Ok(()));
        let types: String = f.items.iter().map(|i| i.0).collect();
        assert_eq!(types, "ffffi".to_owned() + "fffuufb" + "fffuufb");
        let mut back = EeGfxEffectRecord::new(EffectKind(1));
        let mut got = Parts::default();
        let mut g = TypedFile { items: f.items.clone(), ..Default::default() };
        assert_eq!(load_2d(&mut back, &mut g, &mut got), Ok(()));
        assert_eq!(got.0, parts.0);
        assert_eq!((back.position, back.bounding_radius), (r.position, 1.75));
        // a part whose media fails stops the load (not kept)
        let mut bad = Parts(Vec::new(), Some(Error::Failed));
        let mut g = TypedFile { items: f.items.clone(), ..Default::default() };
        assert_eq!(load_2d(&mut back, &mut g, &mut bad), Err(Error::Failed));
        assert_eq!((bad.0.len(), g.at), (0, 12));
    }

    #[test]
    fn the_puffs_save_load_and_step() {
        let mut r = EeGfxEffectRecord::new(EE_GFX_EFFECT_KIND_VELOCITY_PARTICLE);
        r.plume = EeGfxEffectPlume {
            age: 0.25,
            start: Ge3DPoint { x: 1.0, y: 2.0, z: 3.0 },
            rotation: 0.5,
            brightness: 0.75,
            velocity: Ge3DPoint { x: 0.5, y: -0.5, z: 0.125 },
        };
        let mut f = TypedFile::default();
        assert_eq!(save_plume(&r, &mut f), Ok(()));
        let types: String = f.items.iter().map(|i| i.0).collect();
        assert_eq!(types, "ffffffff".to_owned() + "f");
        let mut back = EeGfxEffectRecord::new(EE_GFX_EFFECT_KIND_VELOCITY_PARTICLE);
        let mut g = TypedFile { items: f.items.clone(), ..Default::default() };
        assert_eq!(load_plume(&mut back, &mut g), Ok(()));
        assert_eq!(back.plume, r.plume);
        // a plain puff stops before the velocity
        let mut puff = EeGfxEffectRecord::new(EE_GFX_EFFECT_KIND_SMOKE_PLUME);
        let mut g = TypedFile { items: f.items.clone(), ..Default::default() };
        assert_eq!(load_plume(&mut puff, &mut g), Ok(()));
        assert_eq!((g.at, puff.plume.velocity), (6, Ge3DPoint::default()));

        // the velocity particle: damped by int param 1, carried by the wind, rising as it ages
        let t = EeGfxPlumeTick {
            tick_seconds: 0.1,
            tick_time: 100.0,
            wind: Ge3DPoint { x: 0.01, y: 0.0, z: 0.0 },
            duration: 1000,
            int_param1: 500,
            param3: 0.001,
            flag1: false,
        };
        let mut moved = false;
        let mut v = r;
        assert_eq!(plume_step(&mut v, &t, &mut moved), Ok(()));
        assert!(moved);
        let age = 0.25f32 + 100.0 / 1000.0;
        let d = 1.0 - age * 1000.0 / 500.0;
        assert_eq!(v.plume.age, age);
        assert_eq!(v.plume.start.x, 1.0 + (0.5 * d + 0.01 * 12.5));
        assert_eq!(v.plume.start.z, 3.0 + ((1.0 - age) * 0.001 * 100.0 + 0.125 * d + 0.0 * 12.5));
        v.plume.age = 0.95;
        assert_eq!(plume_step(&mut v, &t, &mut moved), Err(Stop::Ended));
        assert!(!moved);
        // the puff: its age by the tick's seconds; flag 1 holds it in place
        let mut p = EeGfxEffectRecord::new(EE_GFX_EFFECT_KIND_SMOKE_PLUME);
        p.plume.start = Ge3DPoint { x: 1.0, y: 1.0, z: 1.0 };
        assert_eq!(plume_step(&mut p, &t, &mut moved), Ok(()));
        assert!(!moved);
        assert_eq!(p.plume.start.x, 1.0 + 0.1 * 0.01 * 25.0);
        assert_eq!(p.plume.start.z, 1.0 + (0.9 * 0.001 * 100.0 + 0.0 * 0.1 * 25.0));
        let mut q = EeGfxEffectRecord::new(EE_GFX_EFFECT_KIND_SMOKE_PLUME);
        assert_eq!(plume_step(&mut q, &EeGfxPlumeTick { flag1: true, ..t }, &mut moved), Ok(()));
        assert_eq!((q.plume.age, q.plume.start), (0.1, Ge3DPoint::default()));
    }

    #[test]
    fn the_marching_icons_lie_on_their_circle_and_square() {
        assert!(marching_offsets(EE_GFX_EFFECT_KIND_SQUARE_ICONS, 0, 0.0, 1.0, 1.0).is_empty());
        let c = marching_offsets(EE_GFX_EFFECT_KIND_CIRCULAR_ICONS, 4, 0.0, 2.0, 9.0);
        assert_eq!(c.len(), 4);
        assert_eq!(c[0], Ge3DPoint { x: um::um_cos(0.0) * 2.0, y: um::um_cos(1.5707964) * 2.0, z: 0.0 });
        for p in &c {
            assert!(((p.x * p.x + p.y * p.y).sqrt() - 2.0).abs() < 0.01);
        }
        // the square: the right side first (from -1/8 to 1/8 turn), then the top, left and bottom
        let s = marching_offsets(EE_GFX_EFFECT_KIND_SQUARE_ICONS, 4, 0.0, 9.0, 1.0);
        assert_eq!(s[0], Ge3DPoint { x: 1.0, y: 0.0, z: 0.0 });
        assert_eq!((s[1].y, s[2].x, s[3].y), (1.0, -1.0, -1.0));
        for p in &s {
            assert!(p.x.abs() <= 1.0 && p.y.abs() <= 1.0);
        }
        // angles past a turn wrap; negative ones by their size
        // (the C++'s subtractions, one turn at a time)
        assert_eq!(square_icon(6.2831855 * 2.0 + 0.1, 1.0), square_icon(6.2831855 * 2.0 + 0.1 - 6.2831855, 1.0));
        assert!((square_icon(6.2831855 + 0.1, 1.0).y - square_icon(0.1, 1.0).y).abs() < 1e-5);
        assert_eq!(square_icon(-0.3, 1.0), square_icon(0.3, 1.0));
        assert_eq!(square_radius(1.0), (2.0f64).sqrt() as f32);
    }

    struct Flat(f32, bool, bool);

    impl ParticleGround for Flat {
        fn is_valid_tile(&mut self, _x: u32, _y: u32) -> bool {
            self.1
        }
        fn is_space_tile(&mut self, _x: u32, _y: u32) -> bool {
            self.2
        }
        fn mesh_z(&mut self, _x: f32, _y: f32) -> f32 {
            self.0
        }
        fn mesh_normal(&mut self, _x: f32, _y: f32) -> Ge3DPoint {
            Ge3DPoint { x: 0.0, y: 0.0, z: 1.0 }
        }
    }

    #[test]
    fn particles_move_bounce_age_and_save() {
        let tick = EeGfxParticleTick {
            now: 100.0,
            game_over: false,
            wind: Ge3DPoint { x: 1.0, y: 0.0, z: 0.0 },
            position: Ge3DPoint { x: 5.0, y: 5.0, z: 0.05 },
            duration: 1000,
            param4: 0.0,
            param8: 10.0,
            param9: 0.5,
            param10: 0.5,
            param11: 0.0,
            flag2: true,
        };
        // falls onto the ground at 0 and bounces up at half speed
        let mut r = EeGfxEffectRecord::new(EE_GFX_EFFECT_KIND_PARTICLE_2D);
        r.particle.velocity = Ge3DPoint { x: 0.0, y: 0.0, z: -1.0 };
        assert_eq!(particle_update(&mut r, &tick, &mut Flat(0.0, true, false)), Ok(()));
        let vz = -10.0f32 * 0.1 + -1.0;
        let bounce = vz * (-1.0 - 0.5) / 1.0;
        let shown = r.display_particle();
        assert_eq!(shown.velocity.z, 1.0 * bounce + vz);
        assert_eq!(shown.draw_position.z, 0.0);
        assert_eq!(shown.draw_position.x, 0.5 * 1.0 * 0.1 + 0.0 * 0.1 + 5.0);
        assert_eq!((shown.age, shown.last_time, shown.draw_age, shown.moved), (100.0, 100.0, 0.1, true));
        // no time passed: nothing
        assert_eq!(particle_update(&mut r, &tick, &mut Flat(0.0, true, false)), Ok(()));
        assert_eq!(r.display_particle().age, 100.0);
        // off the map: the 2D particle ends, the 3D one freezes
        let t2 = EeGfxParticleTick { now: 200.0, ..tick };
        let mut a = r.clone();
        assert_eq!(particle_update(&mut a, &t2, &mut Flat(0.0, false, false)), Err(Stop::Ended));
        let mut b = r.clone();
        b.kind = EE_GFX_EFFECT_KIND_PARTICLE_3D;
        b.particle_view.as_mut().unwrap().motion.moved = false;
        assert_eq!(particle_update(&mut b, &t2, &mut Flat(0.0, false, false)), Ok(()));
        assert!(!b.display_particle().moved);
        // the game over stops the 2D particle only
        let mut g2 = r.clone();
        assert_eq!(
            particle_update(&mut g2, &EeGfxParticleTick { game_over: true, ..t2 }, &mut Flat(0.0, true, false)),
            Ok(())
        );
        assert_eq!(g2.display_particle().age, 100.0);
        // past the duration
        let mut c = r.clone();
        assert_eq!(
            particle_update(&mut c, &EeGfxParticleTick { now: 2000.0, ..tick }, &mut Flat(0.0, true, false)),
            Err(Stop::Ended)
        );
        // the tick applies a moved position once and ends past the duration
        r.particle.duration = 1000.0;
        let saved = r.particle;
        let moved = r.display_particle().draw_position;
        assert_eq!(particle_step(&mut r, 100.0), Ok(Some(moved)));
        assert!(!r.display_particle().moved);
        assert_eq!(particle_step(&mut r, 100.0), Ok(None));
        assert_eq!(particle_step(&mut r, 1001.0), Err(Stop::Ended));
        assert_eq!(r.particle, saved);
        // save and load: the 3D particle's three angles, the clock from 0.218
        let mut s = EeGfxEffectRecord::new(EE_GFX_EFFECT_KIND_PARTICLE_3D);
        s.particle = EeGfxEffectParticle {
            velocity: Ge3DPoint { x: 1.0, y: 2.0, z: 3.0 },
            age: 4.0,
            yaw: 5.0,
            pitch: 6.0,
            roll: 7.0,
            brightness: 0.5,
            last_time: 9.0,
            ..Default::default()
        };
        let mut f = TypedFile::default();
        assert_eq!(save_particle(&s, &mut f), Ok(()));
        assert_eq!(f.items.len(), 3 + 6);
        let mut back = EeGfxEffectRecord::new(EE_GFX_EFFECT_KIND_PARTICLE_3D);
        let mut g = TypedFile { items: f.items.clone(), ..Default::default() };
        let mut loaded = false;
        assert_eq!(load_particle(&mut back, &mut g, SaveVersion::minor(0x10c), &mut loaded), Ok(()));
        assert!(loaded);
        assert_eq!(back.particle, s.particle);
        let mut old = EeGfxEffectRecord::new(EE_GFX_EFFECT_KIND_PARTICLE_3D);
        let mut g = TypedFile { items: f.items.clone(), ..Default::default() };
        assert_eq!(load_particle(&mut old, &mut g, SaveVersion::minor(0xd9), &mut loaded), Ok(()));
        assert_eq!((old.particle.last_time, g.at), (0.0, 8));
        let mut two = EeGfxEffectRecord::new(EE_GFX_EFFECT_KIND_PARTICLE_2D);
        two.particle = s.particle;
        let mut f2 = TypedFile::default();
        assert_eq!(save_particle(&two, &mut f2), Ok(()));
        assert_eq!(f2.items.len(), 3 + 4);
        particle_clear(&mut two);
        assert_eq!(two.particle, EeGfxEffectParticle::default());
    }

    #[test]
    fn decals_lie_level_or_hide_and_save() {
        let rng = EffectRandom::default();
        rng.set_random_seed(777);
        let mut check = URandom { seed: 777 };
        let n = EeGfxAmbientNew { start_size: 1.0, size: 3.0, int_param1: 2, flag1: true };
        let at = Ge3DPoint { x: 10.0, y: 10.0, z: 0.5 };
        let mut r = EeGfxEffectRecord::new(EffectKind(0x32));
        ambient_new(&rng, &mut r, at, &n, &mut Flat(0.5, true, false));
        let size = 1.0 + check.generate() * (3.0 - 1.0);
        let rot = check.generate() * 6.2831855;
        let a = r.ambient;
        assert_eq!((a.size, a.rotation, a.hidden, a.age, a.kind, a.on_slope), (size, rot, 0.0, 0.0, 2, 0));
        assert_eq!(a.corners[2], Ge3DPoint { x: 10.0 + size * 0.5, y: 10.0 + size * 0.5, z: 0.5 });
        assert_eq!(a.transformation.m[0][3], 10.0);
        // off the map: hidden, expired, no turn drawn
        let mut h = EeGfxEffectRecord::new(EffectKind(0x32));
        ambient_new(&rng, &mut h, at, &n, &mut Flat(0.5, false, false));
        check.generate();
        assert_eq!((h.ambient.hidden, h.ambient.age, h.ambient.transformation), (1.0, 1.0, identity()));
        assert_eq!(rng.random_seed(), check.seed);
        // ages by the tick
        assert_eq!(ambient_step(&mut r, 0.5, 1000), Ok(()));
        assert_eq!(ambient_step(&mut r, 0.6, 1000), Err(Stop::Ended));
        // save and load
        let mut f = TypedFile::default();
        assert_eq!(save_ambient(&r, &mut f), Ok(()));
        assert_eq!(f.items.len(), 16 + 1 + 3 + 1 + 1 + 1 + 1 + 12);
        let mut back = EeGfxEffectRecord::new(EffectKind(0x32));
        let mut g = TypedFile { items: f.items.clone(), ..Default::default() };
        assert_eq!(load_ambient(&mut back, &mut g), Ok(()));
        let mut want = r.ambient;
        want.hidden = 0.0;
        assert_eq!(back.ambient, want);
    }

    #[derive(Default)]
    struct Children {
        next: u32,
        log: Vec<(char, u32)>,
    }

    impl DamagedHost for Children {
        fn create(&mut self, secondary: bool, index: u32) -> u32 {
            self.next += 1;
            self.log.push((if secondary { 's' } else { 'p' }, index));
            self.next
        }
        fn destroy(&mut self, handle: u32) {
            self.log.push(('d', handle));
        }
    }

    #[test]
    fn the_damage_controller_keeps_a_child_per_lost_share_and_saves_them() {
        let mut lists = EeGfxEffectLists::default();
        let mut finished = false;
        let mut h = Children::default();
        let t = EeGfxDamagedTick {
            has_unit: true,
            tag_count: 4,
            hit_points: 25,
            max_hit_points: 100,
            param2: 0.5,
            has_linked2: true,
            hidden: false,
        };
        // a quarter of the health with damage below half: ceil((1 - 0.25 / 0.5) * 4) = 2 children, each with its secondary
        assert_eq!(damaged_step(&mut finished, &mut lists, &t, &mut h), Ok(()));
        assert_eq!(lists, EeGfxEffectLists { primary: vec![1, 3], secondary: vec![2, 4] });
        assert_eq!(h.log, vec![('p', 0), ('s', 0), ('p', 1), ('s', 1)]);
        // hidden: all go, last first
        h.log.clear();
        assert_eq!(damaged_step(&mut finished, &mut lists, &EeGfxDamagedTick { hidden: true, ..t }, &mut h), Ok(()));
        assert_eq!(h.log, vec![('d', 3), ('d', 4), ('d', 1), ('d', 2)]);
        // healed past the share: finished (param 2 below 1), then everything goes and it ends
        lists = EeGfxEffectLists { primary: vec![7], secondary: vec![8] };
        h.log.clear();
        assert_eq!(damaged_step(&mut finished, &mut lists, &EeGfxDamagedTick { hit_points: 80, ..t }, &mut h), Ok(()));
        assert!(finished);
        assert_eq!(damaged_step(&mut finished, &mut lists, &t, &mut h), Err(Stop::Ended));
        assert_eq!(h.log, vec![('d', 7), ('d', 8)]);
        // without a unit nothing happens
        let mut f2 = false;
        assert_eq!(damaged_step(&mut f2, &mut lists, &EeGfxDamagedTick { has_unit: false, ..t }, &mut h), Ok(()));
        // save and load
        let full = EeGfxEffectLists { primary: vec![5, 6], secondary: vec![9, 10] };
        let mut f = TypedFile::default();
        assert_eq!(save_damaged(true, &full, &mut f, true), Ok(()));
        let types: String = f.items.iter().map(|i| i.0).collect();
        assert_eq!(types, "buuuuub");
        let mut back = EeGfxEffectLists::default();
        let mut fin = false;
        let mut g = TypedFile { items: f.items.clone(), ..Default::default() };
        assert_eq!(load_damaged(&mut fin, &mut back, &mut g, SaveVersion::minor(0x10c)), Ok(()));
        assert_eq!((back, fin), (full.clone(), true));
        // before 0.249 the flag was not saved
        let mut old = EeGfxEffectLists::default();
        let mut fin2 = false;
        let mut g = TypedFile { items: f.items.clone(), ..Default::default() };
        assert_eq!(load_damaged(&mut fin2, &mut old, &mut g, SaveVersion::minor(0xf8)), Ok(()));
        assert!(!fin2);
    }

    struct Lines(Vec<(Ge3DPoint, Ge3DPoint)>);

    impl EmitterHost for Lines {
        fn line(&mut self, s: Ge3DPoint, d: Ge3DPoint) -> OpResult {
            self.0.push((s, d));
            Ok(())
        }
    }

    #[test]
    fn the_emitter_moves_bursts_and_saves() {
        let rng = EffectRandom::default();
        let mut r = EeGfxEffectRecord::new(EffectKind(0x3a));
        r.transformation.m[0][3] = 3.0;
        r.emitter.velocity = Ge3DPoint { x: 1.0, y: 0.0, z: 0.0 };
        assert_eq!(emitter_begin(&mut r, 0.125), 125.0);
        assert_eq!(r.emitter.time, 125.0);
        let m = EeGfxEmitterMove {
            wind: Ge3DPoint::default(),
            param4: 0.0,
            param8: 0.0,
            param9: 0.0,
            param10: 0.0,
            param11: 1.0,
            flag2: true,
        };
        let mut out = Ge3DPoint::default();
        assert_eq!(emitter_move(&mut r, 0.125, &m, &mut Flat(-5.0, true, false), &mut out), Ok(()));
        let vx = -0.125f32 + 1.0;
        assert_eq!((r.emitter.velocity.x, out.x), (vx, vx * 0.125 + 3.0));
        assert_eq!(emitter_move(&mut r, 0.125, &m, &mut Flat(-5.0, false, false), &mut out), Err(Stop::Ended));
        // the burst: three draws of place (two when flat), pitch, yaw and speed per particle, then the countdown
        rng.set_random_seed(4242);
        let mut check = URandom { seed: 4242 };
        let b = EeGfxEmitterBurst {
            count: 2,
            position_spread: 1.0,
            flat: true,
            param1: 0.5,
            param2: 0.1,
            param3: 0.0,
            param4: 1.0,
            param5: 2.0,
            param6: 0.5,
            int_param1: 300,
            int_param2: 100,
        };
        let mut lines = Lines(Vec::new());
        let t = identity();
        // the last line's result replaces the one so far
        let at = Ge3DPoint { x: 1.0, y: 1.0, z: 1.0 };
        assert_eq!(emitter_burst(&rng, &mut r, 10.0, (at, &t), &b, Err(Stop::Unseen), &mut lines), Ok(()));
        assert_eq!(lines.0.len(), 2);
        for (s, d) in &lines.0 {
            let x = (0.5 - check.generate()) * 1.0 + 1.0;
            let y = (0.5 - check.generate()) * 1.0 + 1.0;
            let pitch = (0.5 - check.generate()) * 0.1 + 0.5;
            let yaw = (0.5 - check.generate()) * 1.0 + 0.0;
            let speed = (0.5 - check.generate()) * 0.5 + 2.0;
            assert_eq!(*s, Ge3DPoint { x, y, z: 1.0 });
            let mut turn = identity();
            turn.revolve(yaw, pitch, 0.0);
            let v = turn.apply_vector(ee_base::math::types::GeVector { x: 0.0, y: 0.0, z: 1.0 });
            assert_eq!(*d, Ge3DPoint { x: speed * v.x, y: speed * v.y, z: speed * v.z });
        }
        assert_eq!(r.emitter.emit_time, (0.5 - check.generate()) * 100.0 + 300.0);
        // no burst while the countdown runs
        let before = Err(Stop::Unseen);
        assert_eq!(emitter_burst(&rng, &mut r, 10.0, (Ge3DPoint::default(), &t), &b, before, &mut lines), before);
        assert_eq!(lines.0.len(), 2);
        assert_eq!(rng.random_seed(), check.seed);
        // save and load
        let mut f = TypedFile::default();
        assert_eq!(save_emitter(&r, &mut f), Ok(()));
        let mut back = EeGfxEffectRecord::new(EffectKind(0x3a));
        let mut g = TypedFile { items: f.items.clone(), ..Default::default() };
        assert_eq!(load_emitter(&mut back, &mut g), Ok(()));
        assert_eq!(back.emitter, r.emitter);
    }

    #[test]
    fn the_aged_effects_end_by_their_age() {
        let mut s = EeGfxEffectRecord::new(EE_GFX_EFFECT_KIND_WATER_SPLASH);
        assert_eq!(aged_step(&mut s, 0.5, 1000), AgeStep::Active);
        assert_eq!(aged_step(&mut s, 0.5, 1000), AgeStep::Active);
        assert_eq!(aged_step(&mut s, 0.001, 1000), AgeStep::Finished);
        let mut f = EeGfxEffectRecord::new(EE_GFX_EFFECT_KIND_SCREEN_FLASH);
        assert_eq!(aged_step(&mut f, 0.5, 1000), AgeStep::Active);
        assert_eq!(aged_step(&mut f, 0.5, 1000), AgeStep::Finished);
        let mut w = EeGfxEffectRecord::new(EE_GFX_EFFECT_KIND_WATER_RIPPLE);
        w.aged.transformation.m[0][3] = 3.5;
        w.aged.transformation.m[1][3] = -0.5;
        w.aged.transformation.m[2][3] = 2.0;
        assert_eq!(aged_step(&mut w, 0.5, 1000), AgeStep::CheckBlocked([3, -1]));
        assert_eq!(w.aged.transformation.m[2][3], 0.0);
        assert_eq!(aged_step(&mut w, 0.6, 1000), AgeStep::Finished);
        let mut m = TypedFile::default();
        assert_eq!(save_aged(&w, &mut m), Ok(()));
        assert_eq!(m.items.len(), 17);
        let mut back = EeGfxEffectRecord::new(EE_GFX_EFFECT_KIND_WATER_RIPPLE);
        let mut g = TypedFile { items: m.items.clone(), ..Default::default() };
        assert_eq!(load_aged(&mut back, &mut g), Ok(()));
        assert_eq!(back.aged, w.aged);
        let mut m2 = TypedFile::default();
        assert_eq!(save_aged(&s, &mut m2), Ok(()));
        assert_eq!(m2.items.len(), 1);
    }

    #[test]
    fn the_timed_effects_age_and_rise_or_sink() {
        let t = EeGfxTimedTick { tick_seconds: 0.25, tick_time: 250.0, duration: 500, speed: 2.0, sinking: false };
        // the blast wave ages only while aging, by the tick over the duration
        let mut b = EeGfxEffectRecord::new(EE_GFX_EFFECT_KIND_BLAST_WAVE);
        assert_eq!(timed_step(&mut b, &t), Ok(false));
        assert_eq!(b.aged.age, 0.0);
        b.aged.aging = true;
        assert_eq!([timed_step(&mut b, &t), timed_step(&mut b, &t)], [Ok(false); 2]);
        assert_eq!(b.aged.age, 1.0);
        assert_eq!(timed_step(&mut b, &t), Err(Stop::Ended));
        let mut m = TypedFile::default();
        assert_eq!(save_aged(&b, &mut m), Ok(()));
        assert_eq!(m.items.len(), 2);
        let mut back = EeGfxEffectRecord::new(EE_GFX_EFFECT_KIND_BLAST_WAVE);
        let mut g = TypedFile { items: m.items.clone(), ..Default::default() };
        assert_eq!(load_aged(&mut back, &mut g), Ok(()));
        assert_eq!(back.aged, b.aged);
        // the teleport rises (the time warp sinks with flag 1) within the duration in ms, then ends
        let mut p = EeGfxEffectRecord::new(EE_GFX_EFFECT_KIND_TELEPORT);
        p.transformation.m[2][3] = 1.0;
        assert_eq!(timed_step(&mut p, &t), Ok(true));
        assert_eq!((p.aged.age, p.transformation.m[2][3]), (250.0, 1.5));
        assert_eq!(timed_step(&mut p, &t), Ok(true));
        assert_eq!(timed_step(&mut p, &t), Err(Stop::Ended));
        assert_eq!(p.transformation.m[2][3], 2.0);
        let mut w = EeGfxEffectRecord::new(EE_GFX_EFFECT_KIND_TIME_WARP);
        assert_eq!(timed_step(&mut w, &EeGfxTimedTick { sinking: true, ..t }), Ok(true));
        assert_eq!(w.transformation.m[2][3], -0.5);
        let mut m = TypedFile::default();
        assert_eq!(save_aged(&w, &mut m), Ok(()));
        assert_eq!(m.items.len(), 1);
    }

    #[test]
    fn regions_floor_then_divide() {
        assert_eq!(EeGfxEffectRecord::region_of(17.9, 0.0, 8), (2, 0));
        assert_eq!(EeGfxEffectRecord::region_of(-0.5, 15.99, 8), (0, 1));
        assert_eq!(EeGfxEffectRecord::region_of(-9.5, 64.0, 8), (-1, 8));
    }

    #[test]
    fn interleaved_plumes_keep_their_session_sequences() {
        let draw = |rng: &EffectRandom| {
            let mut r = EeGfxEffectRecord::new(EE_GFX_EFFECT_KIND_SMOKE_PLUME);
            plume_new(rng, &mut r, Ge3DPoint::default(), 0.5, 0.25, Ge3DPoint::default());
            r.plume
        };
        let first = EffectRandom::default();
        let second = EffectRandom::default();
        let a = draw(&first);
        let b = draw(&first);
        assert_eq!(second.random_seed(), 1);
        assert_eq!(draw(&second), a);
        assert_eq!(draw(&second), b);
        assert_eq!(first.random_seed(), second.random_seed());
    }

    /// The generator's draws, checked against an independent URandom.
    struct Host<'a> {
        rng: &'a EffectRandom,
        placed: Vec<Ge3DPoint>,
        lines: Vec<(Ge3DPoint, Ge3DPoint)>,
        tags: Vec<Ge3DPoint>,
    }

    impl SmokeHost for Host<'_> {
        fn tag_point(&mut self, i: u32) -> Ge3DPoint {
            self.tags[i as usize]
        }
        fn place(&mut self, p: Ge3DPoint) -> OpResult {
            self.placed.push(p);
            // a created effect draws too (its constructor's spread): the next puff's draws follow it
            self.rng.random();
            Ok(())
        }
        fn line(&mut self, s: Ge3DPoint, d: Ge3DPoint) {
            self.lines.push((s, d));
        }
    }

    fn host(rng: &EffectRandom) -> Host<'_> {
        Host {
            rng,
            placed: Vec::new(),
            lines: Vec::new(),
            tags: vec![Ge3DPoint { x: 1.0, y: 2.0, z: 3.0 }, Ge3DPoint { x: -1.0, y: 0.0, z: 8.0 }],
        }
    }

    #[test]
    fn the_smoke_generators_step_draw_and_place_in_the_original_s_order() {
        let rng = EffectRandom::default();
        rng.set_random_seed(12345);
        let mut check = URandom { seed: 12345 };
        // a point generator: puffs once its interval passes, ends after its duration
        let mut r = EeGfxEffectRecord::new(EE_GFX_EFFECT_KIND_SMOKE_GENERATOR);
        r.transformation.m[0][3] = 10.0;
        r.transformation.m[1][3] = 20.0;
        r.transformation.m[2][3] = 1.0;
        let t = EeGfxSmokeTick { tick_seconds: 0.1, duration: 250, time1: 150, param1: 2.0, ..Default::default() };
        let mut h = host(&rng);
        assert_eq!(smoke_step(&rng, &mut r, &t, &mut h), Ok(()));
        assert_eq!((r.smoke.time, r.smoke.since_emit, h.placed.len()), (100.0, 100.0, 0));
        assert_eq!(smoke_step(&rng, &mut r, &t, &mut h), Ok(()));
        let x = 2.0 * (0.5 - check.generate()) + 10.0;
        let y = (0.5 - check.generate()) * 2.0 + 20.0;
        let z = (0.5 - check.generate()) * 2.0 + 1.0;
        check.generate();
        assert_eq!(h.placed, vec![Ge3DPoint { x, y, z }]);
        assert_eq!(r.smoke.since_emit, 50.0);
        // past its duration it still puffs in its last tick
        assert_eq!(smoke_step(&rng, &mut r, &t, &mut h), Err(Stop::Ended));
        for _ in 0..4 {
            check.generate();
        }
        assert_eq!((h.placed.len(), r.smoke.since_emit), (2, 0.0));
        // on a unit: the unit's position, its death ends it
        let mut u = EeGfxEffectRecord::new(EE_GFX_EFFECT_KIND_SMOKE_GENERATOR);
        let tu = EeGfxSmokeTick {
            has_unit: true,
            unit_position: Ge3DPoint { x: 5.0, y: 5.0, z: 0.0 },
            unit_command: EE_GFX_EFFECT_ACTION_DEAD,
            ..t
        };
        assert_eq!(smoke_step(&rng, &mut u, &tu, &mut h), Err(Stop::Ended));
        // the destruction smoke draws and counts down but places nothing
        let mut d = EeGfxEffectRecord::new(EE_GFX_EFFECT_KIND_DESTRUCTION_SMOKE);
        d.smoke.since_emit = 200.0;
        let before = h.placed.len();
        assert_eq!(smoke_step(&rng, &mut d, &t, &mut h), Ok(()));
        for _ in 0..3 {
            check.generate();
        }
        assert_eq!((h.placed.len(), d.smoke.since_emit), (before, 150.0));
        // the damage smoke: below param 2's share, a puff per tag point at its interval
        let mut s = EeGfxEffectRecord::new(EE_GFX_EFFECT_KIND_DAMAGE_SMOKE);
        let ts = EeGfxSmokeTick {
            tick_time: 100.0,
            has_unit: true,
            hit_points: 25,
            max_hit_points: 100,
            time1: 100,
            time2: 500,
            param1: 1.0,
            param2: 0.5,
            has_tag_points: true,
            tag_point_count: 2,
            ..Default::default()
        };
        // interval: lrintf(400 * 0.5 + 100) = 300
        h.placed.clear();
        assert_eq!(smoke_step(&rng, &mut s, &ts, &mut h), Ok(()));
        assert_eq!(smoke_step(&rng, &mut s, &ts, &mut h), Ok(()));
        assert!(h.placed.is_empty());
        assert_eq!(smoke_step(&rng, &mut s, &ts, &mut h), Ok(()));
        let mut want = Vec::new();
        for p in &h.tags {
            let x = (0.5 - check.generate()) * 1.0 + p.x;
            let y = (0.5 - check.generate()) * 1.0 + p.y;
            let z = (0.5 - check.generate()) * 1.0 + p.z;
            check.generate();
            want.push(Ge3DPoint { x, y, z });
        }
        assert_eq!(h.placed, want);
        assert_eq!(s.smoke.since_emit, 0.0);
        // healed past param 2's share, or dead: it ends
        assert_eq!(smoke_step(&rng, &mut s, &EeGfxSmokeTick { hit_points: 60, ..ts }, &mut h), Err(Stop::Ended));
        assert_eq!(
            smoke_step(&rng, &mut s, &EeGfxSmokeTick { unit_command: EE_GFX_EFFECT_ACTION_DEAD, ..ts }, &mut h),
            Err(Stop::Ended)
        );
        // time2 below time1: the unsigned difference. The interval rounds to 2^31 + 256, past the `long` range,
        // where the UCRT's lrintf answers 0 (ee_ge um.rs): it puffs at the unit at once
        let mut w = EeGfxEffectRecord::new(EE_GFX_EFFECT_KIND_DAMAGE_SMOKE);
        let tw = EeGfxSmokeTick { time1: 500, time2: 100, has_tag_points: false, ..ts };
        let before = h.placed.len();
        assert_eq!(smoke_step(&rng, &mut w, &tw, &mut h), Ok(()));
        assert_eq!(h.placed.len(), before + 1);
        // three draws for the place and the mock host's own (as each tag point's above)
        for _ in 0..4 {
            check.generate();
        }
        assert_eq!(w.smoke.since_emit, 100.0);
        assert_eq!(rng.random_seed(), check.seed);

        // the destruction smoke's set-up: lines by the radius, three draws each
        let mut e = EeGfxEffectRecord::new(EE_GFX_EFFECT_KIND_DESTRUCTION_SMOKE);
        e.smoke.radius = 2.0;
        e.transformation.m[0][3] = 4.0;
        e.transformation.m[2][3] = 1.5;
        let su = EeGfxSmokeSetUp { param1: 1.0, param2: 3.0, int_param1: 2 };
        assert_eq!(smoke_set_up(&rng, &e, &su, &mut h), Ok(()));
        assert_eq!(h.lines.len(), 4);
        let mut turn = identity();
        for (s, d) in &h.lines {
            let a = check.generate();
            let b = check.generate();
            let dist = (1.0 - a * b) * 2.0;
            turn.set_orientation(ee_base::math::transform::RotationOrder::Ypr, check.generate() * 6.2831855, 0.0, 0.0);
            let rot = turn.apply_point(Ge3DPoint { x: dist, y: 0.0, z: 0.0 });
            assert_eq!(*s, Ge3DPoint { x: rot.x + 4.0, y: rot.y, z: 1.5 });
            assert_eq!(*d, Ge3DPoint { x: rot.x * 3.0, y: rot.y * 3.0, z: 0.0 });
        }
        assert_eq!(smoke_set_up(&rng, &EeGfxEffectRecord::new(EE_GFX_EFFECT_KIND_DAMAGE_SMOKE), &su, &mut h), Ok(()));
        assert_eq!(h.lines.len(), 4);
        // GetEffectRandomLong clamps to the maximum
        let v = rng.random_long(2, 5);
        let want = um::lrintf(check.generate() * 3.0 + 2.0).min(5);
        assert_eq!(v, want);
        assert_eq!(rng.random_float(1.0, 3.0), check.generate_range(1.0, 3.0));

        // a new puff: the rotation, then the brightness, clamped
        let mut p = EeGfxEffectRecord::new(EE_GFX_EFFECT_KIND_SMOKE_PLUME);
        plume_new(&rng, &mut p, Ge3DPoint { x: 1.0, y: 2.0, z: 3.0 }, 0.5, 0.25, Ge3DPoint::default());
        let rot = check.generate() * 6.2831855;
        let b = check.generate() * (0.75 - 0.25) + 0.25;
        assert_eq!((p.plume.rotation, p.plume.brightness, p.plume.age), (rot, b, 0.0));
        plume_new(&rng, &mut p, Ge3DPoint::default(), 3.0, 0.5, Ge3DPoint { x: 1.0, y: 0.0, z: 0.0 });
        check.generate();
        check.generate();
        assert_eq!((p.plume.brightness, p.plume.velocity.x), (1.0, 1.0));
        plume_new(&rng, &mut p, Ge3DPoint::default(), -3.0, 0.5, Ge3DPoint::default());
        check.generate();
        check.generate();
        assert_eq!(p.plume.brightness, 0.0);
        assert_eq!(rng.random_seed(), check.seed);

        // the particles' set-ups: the 2D rotation then brightness; the 3D yaw, pitch, roll then brightness
        let mut q = EeGfxEffectRecord::new(EE_GFX_EFFECT_KIND_PARTICLE_2D);
        particle_set_up(&rng, &mut q, &EeGfxParticleSetUp { int_param1: 0, param2: 0.5, param3: 0.25 });
        let rot = check.generate() * 6.2831855;
        let b = check.generate() * (0.75 - 0.25) + 0.25;
        assert_eq!((q.particle.yaw, q.particle.brightness), (rot, b));
        particle_set_up(&rng, &mut q, &EeGfxParticleSetUp { int_param1: 1, param2: 0.5, param3: 0.25 });
        check.generate();
        assert_eq!(q.particle.yaw, 0.0);
        let mut d = EeGfxEffectRecord::new(EE_GFX_EFFECT_KIND_PARTICLE_3D);
        particle_set_up(&rng, &mut d, &EeGfxParticleSetUp { int_param1: 0, param2: 0.5, param3: 0.25 });
        let y = check.generate() * 6.2831855;
        let pi = check.generate() * 6.2831855;
        let ro = check.generate() * 6.2831855;
        let diff = 0.5f32 - 0.25;
        let b3 = check.generate() * (0.25 + 0.5 - diff) + diff;
        assert_eq!(
            (d.particle.yaw, d.particle.pitch, d.particle.roll, d.particle.brightness),
            (y, pi, ro, b3.min(1.0))
        );
        assert_eq!(rng.random_seed(), check.seed);
    }

    #[test]
    fn a_failed_read_keeps_the_old_value() {
        // wave 7 (877a8bae1) read into a zeroed local and always stored it: a failed read wrote 0 over the value
        let mut f = ee_base::fs::MemoryBuffer::new(1000, true, 1);
        let (mut r, mut out) = (sample(), EeGfxEffectLoaded::default());
        (r.tile_x, r.bounding_radius) = (-7, 2.5);
        let kept = r.clone();
        assert!(load_base(&mut r, &mut f, &mut out).is_err());
        assert!(!out.has_graphic_effect);
        assert!(load_3d(&mut r, &mut f).is_err());
        assert_eq!(r, kept);
        // the file ends after the graphic effect's id and the first region number
        assert_eq!((f.write_u32(5), f.write_i32(3)), (Ok(()), Ok(())));
        f.set_position(0, 0).unwrap();
        assert!(load_base(&mut r, &mut f, &mut out).is_err());
        assert_eq!((out.graphic_effect_id, r.tile_x), (5, 3));
        assert_eq!((r.tile_y, r.handle, r.keeps_unit), (kept.tile_y, kept.handle, kept.keeps_unit));
    }
}
