//! A scripted `Effect2DHost` and an in-memory effect file for the twenty-first round's 2D effects' tests
//! (`effect_icons.rs`, `effect_glow.rs`, `effect_decal.rs`): every call logged, the answers set by the test.

use ee_base::fs::{Error, Result};
use ee_base::math::types::{Ge2DPoint, Ge3DPoint, GeTransformation};
use ee_sim::ids::PlayerId;

use crate::gfx::effect_2d::Effect2DHost;
use crate::gfx::effect_confirm::{EeGfxConfirmGoal, EeGfxConfirmUnit};
use crate::gfx::effect_glow::{EeGfxGlowArea, EeGfxGlowPlace, EeGfxGlowSetUp};
use crate::gfx::effect_icons::EeGfxIconUnit;
use crate::gfx::effect_sprite::EeGfx2DPoint;
use crate::gfx::effect_state::{EeGfxParticleTick, OpResult, Stop};
use crate::gfx::effect_vent::EeGfxFrames;
use crate::gfx::raster::EeGfxModel;

#[derive(Default)]
pub struct Host {
    pub random: std::sync::Arc<crate::gfx::effect_state::EffectRandom>,
    pub calls: Vec<String>,
    pub base: Option<Stop>,
    pub media: Option<Error>,
    pub location: GeTransformation,
    pub unit: EeGfxIconUnit,
    /// the points under an area effect
    pub covered: Vec<(f32, f32)>,
    pub set_up: EeGfxGlowSetUp,
    pub names: Vec<&'static str>,
    pub place: EeGfxGlowPlace,
    pub area: EeGfxGlowArea,
    pub tick: EeGfxParticleTick,
}

impl Effect2DHost for Host {
    fn effect_random(&self) -> std::sync::Arc<crate::gfx::effect_state::EffectRandom> {
        self.random.clone()
    }
    fn base_queue(&mut self, _r: &mut crate::gfx::effect_state::EffectBase) -> OpResult {
        self.calls.push("base".into());
        self.base.map_or(Ok(()), Err)
    }
    fn queue(&mut self, index: u32) {
        self.calls.push(format!("queue {index}"));
    }
    fn load_media(&mut self) -> Result<()> {
        panic!("not these kinds'")
    }
    fn frames(&mut self, _index: u32) -> EeGfxFrames {
        EeGfxFrames::default()
    }
    fn move_to_point(&mut self, _r: &mut crate::gfx::effect_state::EffectBase, _at: Ge3DPoint) {
        self.calls.push("move".into());
    }
    fn model(&mut self) -> EeGfxModel {
        EeGfxModel::NULL
    }
    fn selection_size(&mut self) -> f32 {
        0.0
    }
    fn confirm_enemy(&mut self) -> bool {
        false
    }
    fn confirm_goal(&mut self, _goal_index: u32, _tile: [i32; 2]) -> EeGfxConfirmGoal {
        EeGfxConfirmGoal::NoUnit
    }
    fn confirm_unit(&mut self) -> EeGfxConfirmUnit {
        EeGfxConfirmUnit::default()
    }
    fn unit_location(&mut self) -> GeTransformation {
        self.location
    }
    fn terrain_z(&mut self, _x: f32, _y: f32) -> f32 {
        0.0
    }
    fn object_media(&mut self) -> Result<()> {
        self.calls.push("media".into());
        self.media.map_or(Ok(()), Err)
    }
    fn icon_unit(&mut self) -> EeGfxIconUnit {
        self.unit
    }
    fn area_effect(&mut self, area_type: i32, at: Ge2DPoint, player: PlayerId) -> bool {
        self.calls.push(format!("area {area_type} {} {} {}", at.x, at.y, player.raw()));
        self.covered.iter().any(|&(a, b)| (a - at.x).abs() < 1e-4 && (b - at.y).abs() < 1e-4)
    }
    fn ground_point(&mut self, at: Ge3DPoint) -> EeGfx2DPoint {
        EeGfx2DPoint { has: at.x >= 0.0, point: Ge3DPoint { z: at.z - 1.0, ..at } }
    }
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
    fn particle_tick(&mut self, _at: Ge3DPoint) -> EeGfxParticleTick {
        self.tick
    }
    fn orbital_model(&mut self, _: u32) -> EeGfxModel {
        EeGfxModel::NULL
    }
}
