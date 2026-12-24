//! What the effects ask of the game. An effect's own state steps and is drawn without the World; whatever it needs
//! from it goes through a trait: [`EffectHost`] for what every effect does, one trait for each question that several
//! families have (here), and one beside each family's code for its own. No question has a default answer, so a host
//! that forgets one does not compile. The game's answers are `effect_live.rs`; the tests script theirs.

use crate::gfx::effect_draw::EffectQueue;
use crate::gfx::effect_orbit::EeGfxOrbital;
use crate::gfx::effect_particle::{EeGfxParticleGround, EeGfxParticleTick};
use crate::gfx::effect_record::EffectBase;
use crate::gfx::effect_state::OpResult;
use crate::gfx::effect_vent::EeGfxFrames;
use crate::gfx::raster::EeGfxTexture;
use ee_base::fs::Result;
use ee_base::math::types::{Ge3DPoint, GeTransformation};

/// What every effect asks while it is made, steps, is queued, saved or loaded.
pub trait EffectHost {
    /// Whether the effect is drawn this frame: in view, for the player at the screen and on a tile that player sees.
    fn base_queue(&mut self, r: &mut EffectBase) -> OpResult;
    /// The effect filed in one of the frame's queues.
    fn queue(&mut self, queue: EffectQueue);
    /// The graphic object that the graphic effect shows, chosen and loaded.
    fn load_media(&mut self) -> Result<()>;
    /// The effect's region under `at`
    fn move_to(&mut self, r: &mut EffectBase, at: Ge3DPoint);
    /// The region under a standing effect's place.
    fn move_to_transformation(&mut self, r: &mut EffectBase) {
        let at = Ge3DPoint { x: r.transformation.x(), y: r.transformation.y(), z: r.transformation.z() };
        self.move_to(r, at);
    }
    /// The region under a flat effect's position.
    fn move_to_position(&mut self, r: &mut EffectBase) {
        let at = r.position;
        self.move_to(r, at);
    }
    /// A flat effect moved to `at`.
    fn set_position(&mut self, r: &mut EffectBase, at: Ge3DPoint) {
        r.position = at;
        self.move_to(r, at);
    }
}

/// The effects' own random sequence.
pub trait RandomHost {
    fn effect_random(&self) -> std::sync::Arc<crate::gfx::effect_state::EffectRandom>;
}

/// Where the effect's unit stands.
pub trait PlaceHost {
    fn unit_location(&mut self) -> GeTransformation;
}

/// The animations of the effect's graphic object.
pub trait FramesHost {
    fn frames(&mut self, index: u32) -> EeGfxFrames;
}

/// The parts of the graphic object that circle around it.
pub trait OrbitalHost {
    fn orbital_count(&mut self) -> u32;
    fn orbital(&mut self, index: u32) -> EeGfxOrbital;
}

/// The texture of a mesh that the effect builds itself.
pub trait MeshHost {
    /// Whether the graphic object's textures can be read. The first one to find that they cannot asks for the load.
    fn media_loaded(&mut self) -> bool;
    fn texture_at(&mut self, index: u32) -> EeGfxTexture;
}

/// The wind that carries smoke and breath.
pub trait WindHost {
    fn wind(&mut self) -> Ge3DPoint;
}

/// A particle's tick and the ground under it.
pub trait ParticleHost {
    fn particle_tick(&mut self, at: Ge3DPoint) -> EeGfxParticleTick;
    fn particle_ground(&mut self) -> EeGfxParticleGround<'_>;
}
