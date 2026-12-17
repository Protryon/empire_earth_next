//! The C interface of `scene.rs`: the capture's fade, letterbox, clocks and time-of-day blend
//! (`EERenderObject.cpp`), and `capture.rs`'s per-object arithmetic. The state is the C++'s storage, passed for each
//! call.

use ee_base::math::types::Ge3DPoint;

use crate::gfx::capture::{self, GroundHeights, EE_GFX_RING_POINTS};
use crate::gfx::effect_common::EeGfxParticleGround;

// ---- the capture's per-object arithmetic (capture.rs)

struct Ground<'a>(&'a EeGfxParticleGround);

impl GroundHeights for Ground<'_> {
    fn is_valid_tile(&mut self, x: u32, y: u32) -> bool {
        (self.0.is_valid_tile)(self.0.context, x, y)
    }
    fn mesh_z(&mut self, x: f32, y: f32) -> f32 {
        (self.0.mesh_z)(self.0.context, x, y)
    }
}

/// `DrawGroundCircle`'s 51 points on `ground` (the last the first again) and the strip's width.
pub fn ground_circle(
    ground: &EeGfxParticleGround,
    x: f32,
    y: f32,
    radius: f32,
) -> ([Ge3DPoint; EE_GFX_RING_POINTS], f32) {
    capture::ground_circle(&mut Ground(ground), x, y, radius)
}

// ---- the lighting set-ups (lighting.rs)

// ---- the capture's world walk (walk.rs)
