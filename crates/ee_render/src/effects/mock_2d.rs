//! A scripted host and an in-memory effect file for the twenty-first round's 2D effects' tests
//! (`effect_icons.rs`, `effect_glow.rs`, `effect_decal.rs`): every call logged, the answers set by the test.

use crate::gfx::effect_glow::{EeGfxGlowArea, EeGfxGlowPlace, EeGfxGlowSetUp, GlowHost};
use crate::gfx::effect_host::{EffectHost, ParticleHost, PlaceHost, RandomHost};
use crate::gfx::effect_icons::{EeGfxIconUnit, MarchingIconsHost};
use crate::gfx::effect_particle::{EeGfxParticleGround, EeGfxParticleTick};
use crate::gfx::effect_state::{OpResult, Stop};
use ee_base::fs::{Error, Result};
use ee_base::math::types::{Ge2DPoint, Ge3DPoint, GeTransformation};
use ee_sim::ids::PlayerId;

#[derive(Default)]
pub struct Host {
    pub random: std::sync::Arc<crate::gfx::effect_state::EffectRandom>,
    pub calls: Vec<String>,
    pub base: Option<Stop>,
    pub media: Option<Error>,
    pub location: GeTransformation,
    pub unit: Option<EeGfxIconUnit>,
    /// the points under an area effect
    pub covered: Vec<(f32, f32)>,
    pub set_up: EeGfxGlowSetUp,
    pub names: Vec<&'static str>,
    pub place: EeGfxGlowPlace,
    pub area: EeGfxGlowArea,
    pub tick: EeGfxParticleTick,
}

impl EffectHost for Host {
    fn base_queue(&mut self, _r: &mut crate::gfx::effect_state::EffectBase) -> OpResult {
        self.calls.push("base".into());
        self.base.map_or(Ok(()), Err)
    }
    fn queue(&mut self, queue: crate::gfx::effect_draw::EffectQueue) {
        self.calls.push(format!("queue {queue:?}"));
    }
    fn load_media(&mut self) -> Result<()> {
        self.calls.push("media".into());
        self.media.map_or(Ok(()), Err)
    }
    fn move_to(&mut self, _r: &mut crate::gfx::effect_state::EffectBase, _at: Ge3DPoint) {
        self.calls.push("move".into());
    }
}

impl PlaceHost for Host {
    fn unit_location(&mut self) -> GeTransformation {
        self.location
    }
}

impl MarchingIconsHost for Host {
    fn icon_unit(&mut self) -> Option<EeGfxIconUnit> {
        self.unit
    }
    fn area_effect(&mut self, area_type: i32, at: Ge2DPoint, player: PlayerId) -> bool {
        self.calls.push(format!("area {area_type} {} {} {}", at.x, at.y, player.raw()));
        self.covered.iter().any(|&(a, b)| (a - at.x).abs() < 1e-4 && (b - at.y).abs() < 1e-4)
    }
}

impl GlowHost for Host {
    fn glow_set_up(&mut self) -> EeGfxGlowSetUp {
        self.calls.push("glow setup".into());
        self.set_up
    }
    fn glow_tag_name(&mut self, index: u32) -> Vec<u8> {
        self.names[index as usize].as_bytes().to_vec()
    }
    fn glow_place(&mut self) -> EeGfxGlowPlace {
        self.place
    }
    fn glow_point(&mut self, index: u32) -> Ge3DPoint {
        Ge3DPoint { x: index as f32, y: 10.0, z: 20.0 }
    }
    fn glow_area(&mut self) -> EeGfxGlowArea {
        self.area
    }
}

impl RandomHost for Host {
    fn effect_random(&self) -> std::sync::Arc<crate::gfx::effect_state::EffectRandom> {
        self.random.clone()
    }
}

impl ParticleHost for Host {
    fn particle_tick(&mut self, _at: Ge3DPoint) -> EeGfxParticleTick {
        self.tick
    }
    fn particle_ground(&mut self) -> EeGfxParticleGround<'_> {
        EeGfxParticleGround::Empty
    }
}
