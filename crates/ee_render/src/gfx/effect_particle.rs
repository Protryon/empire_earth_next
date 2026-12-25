//! One particle that flies by itself: the 2D and the 3D kind, set up, moved, bounced off the terrain, saved. The
//! families that send them out are in `effect_particles.rs` and `effect_decal.rs`.

use crate::gfx::effect_record::{EffectOf, ParticleState};
use crate::gfx::effect_state::{load_point, save_point, OpResult, SaveVersion, Stop};
use ee_base::fs::{FileIo, Result};
use ee_base::math::types::Ge3DPoint;
use ee_sim::world::effect_store::lifetime::Motion;
pub use ee_sim::world::effect_store::particle::{
    Particle as EeGfxEffectParticle, ParticleSetUp as EeGfxParticleSetUp, ParticleTick as EeGfxParticleTick,
};
use ee_sim::world::effect_store::particle::{Surface, Update};
use ee_sim::world::effects::EffectRandom;
use ee_sim::world::graphic_effects::GraphicKind;

impl ParticleState {
    pub(super) fn display(&self) -> EeGfxEffectParticle {
        self.view.as_deref().copied().unwrap_or(self.particle)
    }
}

/// `EEE2DParticle::SetUp`'s and `EEE3DParticle::SetUp`'s state (the C++ sets the radius and loads the graphic):
/// age 0, the turn (2D: one draw for the rotation when int param 1 is 0; 3D: yaw, pitch and roll), then the
/// brightness in param 2 +- param 3 clamped to 0..1 (the 3D particle spells the range differently: kept).
pub fn particle_set_up(rng: &EffectRandom, r: &mut EffectOf<'_, ParticleState>, s: &EeGfxParticleSetUp) {
    r.own.particle.set_up(r.base.kind, rng, s);
}

/// The terrain a bouncing particle asks (`GETerrainMesh`).
pub trait ParticleGround {
    fn is_valid_tile(&mut self, x: u32, y: u32) -> bool;
    fn is_space_tile(&mut self, x: u32, y: u32) -> bool;
    fn mesh_z(&mut self, x: f32, y: f32) -> f32;
    fn mesh_normal(&mut self, x: f32, y: f32) -> Ge3DPoint;
}

/// `EEE2DParticle::Update` / `EEE3DParticle::Update` (run by the renderer's `Queue`): the move by the game time since
/// the last one (drag, gravity, wind and lift, a bounce off the ground with flag 2); ends once past the duration (the
/// 2D particle also off the map).
pub fn particle_update<G: ParticleGround>(
    r: &mut EffectOf<'_, ParticleState>,
    t: &EeGfxParticleTick,
    ground: &mut G,
) -> OpResult {
    let particle = r.own.particle;
    let p = &mut **r.own.view.get_or_insert_with(|| {
        r.base.show_at(t.position);
        Box::new(particle)
    });
    let contact = match p.update(r.base.kind, t) {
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
pub(super) fn particle_step(
    r: &mut EffectOf<'_, ParticleState>,
    now: f32,
) -> std::result::Result<Option<Ge3DPoint>, Stop> {
    if r.own.particle.step(r.base.kind, now) == Motion::Finished {
        return Err(Stop::Ended);
    }
    let Some(view) = &mut r.own.view else { return Ok(None) };
    if !std::mem::take(&mut view.moved) {
        return Ok(None);
    }
    r.base.show_at(view.draw_position);
    Ok(Some(view.draw_position))
}

/// The particles' Load after the base's (result ignored) and the C++'s media load: the velocity, age, the turn (2D
/// rotation; 3D yaw, pitch, roll), brightness, and from 0.218 the last move's clock; the first error. On success
/// the C++ sets the draw position from the effect's and the duration from the graphic effect (`loaded`).
pub fn load_particle<F: FileIo>(
    r: &mut EffectOf<'_, ParticleState>,
    f: &mut F,
    version: SaveVersion,
    loaded: &mut bool,
) -> Result<()> {
    r.own.view = None;
    r.base.shown = None;
    let three_d = r.base.kind == GraphicKind::PARTICLE_3D;
    let p = &mut r.own.particle;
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
pub fn save_particle<F: FileIo>(r: &EffectOf<'_, ParticleState>, f: &mut F) -> Result<()> {
    let p = &r.own.particle;
    save_point(f, &p.velocity)?;
    f.write_f32(p.age)?;
    f.write_f32(p.yaw)?;
    if r.base.kind == GraphicKind::PARTICLE_3D {
        f.write_f32(p.pitch)?;
        f.write_f32(p.roll)?;
    }
    f.write_f32(p.brightness)?;
    f.write_f32(p.last_time)
}

/// The terrain a bouncing particle asks (`gWorld.mMap->mTerrainMesh`).
pub enum EeGfxParticleGround<'a> {
    Terrain(&'a ee_sim::terrain::TerrainField),
    Flat,
    Empty,
}

impl EeGfxParticleGround<'_> {
    pub(crate) fn valid(&self, x: u32, y: u32) -> bool {
        match self {
            Self::Terrain(t) => t.is_valid_tile(x, y),
            Self::Flat => true,
            Self::Empty => false,
        }
    }
    pub(crate) fn z(&self, x: f32, y: f32) -> f32 {
        match self {
            Self::Terrain(t) => t.mesh_z(x, y),
            _ => 0.0,
        }
    }
}

pub(crate) struct Ground<'a>(pub(crate) &'a EeGfxParticleGround<'a>);

impl ParticleGround for Ground<'_> {
    fn is_valid_tile(&mut self, x: u32, y: u32) -> bool {
        self.0.valid(x, y)
    }
    fn is_space_tile(&mut self, x: u32, y: u32) -> bool {
        matches!(self.0, EeGfxParticleGround::Terrain(t) if t.is_space_tile(x, y))
    }
    fn mesh_z(&mut self, x: f32, y: f32) -> f32 {
        self.0.z(x, y)
    }
    fn mesh_normal(&mut self, x: f32, y: f32) -> Ge3DPoint {
        match self.0 {
            EeGfxParticleGround::Terrain(t) => {
                let n = t.mesh_normal(x, y);
                Ge3DPoint { x: n.x, y: n.y, z: n.z }
            }
            EeGfxParticleGround::Flat => Ge3DPoint { x: 0.0, y: 0.0, z: 1.0 },
            EeGfxParticleGround::Empty => Ge3DPoint::default(),
        }
    }
}
