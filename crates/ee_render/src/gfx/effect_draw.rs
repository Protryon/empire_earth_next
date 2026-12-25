//! The effects' draws. An effect is drawn from the snapshot that its queueing took: its state, the facts of its graphic
//! effect and the pictures of its graphic objects. A draw cannot ask the World or change the effect, and what it can
//! ask for is all in [`EffectPictures`].

use crate::gestate::{BlendFactor, ZBufferMode};
use crate::gfx::draw_list::DrawList;
use crate::gfx::effect_confirm::CommandPicture;
use crate::gfx::effect_op::EeGfxGraphicFacts;
use crate::gfx::effect_parts::EeGfx2DPart;
use crate::gfx::effect_record::{EeGfxEffectRecord, EffectBase, EffectState as S};
use crate::gfx::effect_vent::EeGfxFrames;
use crate::gfx::lighting::EeGfxLighting;
use crate::gfx::raster::{EeGfxModel, EeGfxTexture};
use crate::gfx::{
    effect_additive, effect_aged, effect_beam, effect_confirm, effect_decal, effect_farm, effect_follow, effect_glow,
    effect_hurricane, effect_icon, effect_icons, effect_nuclear, effect_orbit, effect_particles, effect_parts,
    effect_quake, effect_rising, effect_shockwave, effect_shot, effect_sprite, effect_tracer, effect_trail,
    effect_vent, effect_volcano, effect_vortex, effect_wall, effect_weather,
};
use crate::renderer::scene_pass::ScenePass;
use crate::renderer::scene_state::ShadingSource;
use ee_base::math::types::Ge3DPoint;
use ee_sim::world::graphic_effects::GraphicKind;

/// Where in the frame a queue's effects are drawn.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum EffectQueue {
    /// On the ground, with its shadows.
    Ground,
    /// With the terrain.
    Terrain,
    /// With the units.
    Units,
    /// After the water, over everything.
    Water,
}

impl EffectQueue {
    pub const ALL: [EffectQueue; 4] =
        [EffectQueue::Ground, EffectQueue::Terrain, EffectQueue::Units, EffectQueue::Water];

    /// The pass whose states each effect of the queue starts from.
    pub(crate) fn scene_pass(self) -> ScenePass {
        match self {
            EffectQueue::Ground => ScenePass::Ground,
            EffectQueue::Terrain => ScenePass::TerrainEffects,
            EffectQueue::Units => ScenePass::UnitEffects,
            EffectQueue::Water => ScenePass::Water,
        }
    }
}

impl EffectQueue {
    /// The queue that effects of `kind` are drawn in.
    pub fn of(kind: GraphicKind) -> EffectQueue {
        match kind {
            GraphicKind::EARTHQUAKE | GraphicKind::FARM | GraphicKind::DECAL => EffectQueue::Ground,
            GraphicKind::VOLCANO
            | GraphicKind::MARCHING_LINE
            | GraphicKind::TELEPORT
            | GraphicKind::TIME_WARP
            | GraphicKind::CONFIRMATION => EffectQueue::Terrain,
            GraphicKind::EXHAUST_TRAIL
            | GraphicKind::WATER_RIPPLE
            | GraphicKind::DISEASE
            | GraphicKind::VIRUS
            | GraphicKind::LINEAR_PROJECTILE
            | GraphicKind::ADDITIVE_PASS
            | GraphicKind::VORTEX
            | GraphicKind::SHIELD => EffectQueue::Units,
            _ => EffectQueue::Water,
        }
    }
}

/// The states that an effect's pieces are drawn in; the others are its pass's.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Look {
    pub depth: ZBufferMode,
    /// what the piece and what is behind it count
    pub blending: (BlendFactor, BlendFactor),
    pub shading: ShadingSource,
    pub lighting: EeGfxLighting,
}

impl Look {
    /// Added to what is behind it, in its own light: fire, flashes, beams.
    pub const ADDED: Look = Look {
        depth: ZBufferMode::TestOnly,
        blending: (BlendFactor::One, BlendFactor::One),
        shading: ShadingSource::Material,
        lighting: EeGfxLighting::White,
    };
    /// Blended by its texture's alpha, lit as a unit, hiding nothing that comes later.
    pub const BLENDED: Look = Look {
        depth: ZBufferMode::TestOnly,
        blending: (BlendFactor::SrcAlpha, BlendFactor::InvSrcAlpha),
        shading: ShadingSource::Material,
        lighting: EeGfxLighting::Unit,
    };
    /// As a unit's model: blended, and hiding what is behind it.
    pub const SOLID: Look = Look { depth: ZBufferMode::TestAndWrite, ..Look::BLENDED };
}

/// The pictures an effect is drawn with. Every answer is required: one left out would be drawn as nothing, and nobody
/// would be told.
pub trait EffectPictures {
    /// the model of its graphic object
    fn model(&self) -> EeGfxModel;
    /// the graphic object's model of the state `index`
    fn model_at(&self, index: u32) -> EeGfxModel;
    /// the graphic object's texture of the state `index`
    fn texture(&self, index: u32) -> EeGfxTexture;
    /// the graphic object's animation `index`
    fn frames(&self, index: u32) -> EeGfxFrames;
    /// the model of the graphic object's part `index` that circles around it
    fn orbital_model(&self, index: u32) -> EeGfxModel;
    /// its unit's model of the state `index`
    fn unit_model_at(&self, index: u32) -> EeGfxModel;
    /// the plane that a flat effect shows its texture on
    fn plane(&self) -> EeGfxModel;
    /// the effect's parts
    fn part_count(&self) -> u32;
    fn part(&self, index: u32) -> EeGfx2DPart;
    fn part_frames(&self, index: u32) -> EeGfxFrames;
    fn part_texture(&self, index: u32) -> EeGfxTexture;
    /// the ground under each of the marching icons shown
    fn grounds(&self) -> &[Option<Ge3DPoint>];
    /// whether the player wants to see blood
    fn blood(&self) -> bool;
    /// a command confirmation's picture, one of the units' (`x` has their media)
    fn command_texture(&self, x: &DrawList<'_>, picture: CommandPicture) -> EeGfxTexture;
}

/// An effect as its draw sees it: what all have and its kind's own state.
#[derive(Debug)]
pub struct Shown<'a, T> {
    pub base: &'a EffectBase,
    pub own: &'a T,
}

/// The draws of the effect `r` into `x`.
pub fn draw_effect(r: &EeGfxEffectRecord, g: &EeGfxGraphicFacts, pictures: &dyn EffectPictures, x: &mut DrawList<'_>) {
    let base = &r.base;
    match &r.own {
        S::Volcano(own) => effect_volcano::draw(Shown { base, own }, g, x),
        S::Storm(own) => effect_weather::draw(Shown { base, own }, g, x),
        S::Rising(own) => effect_rising::draw(Shown { base, own }, g, pictures, x),
        S::Follow(own) => effect_follow::draw(Shown { base, own }, g, pictures, x),
        S::Shot(own) => effect_shot::draw(Shown { base, own }, g, pictures, x),
        S::Beam(own) => effect_beam::draw(Shown { base, own }, g, pictures, x),
        S::Aged(own) => effect_aged::draw(Shown { base, own }, g, pictures, x),
        S::Additive(own) => effect_additive::draw(Shown { base, own }, g, pictures, x),
        S::Orbit(own) => effect_orbit::draw(Shown { base, own }, g, pictures, x),
        S::Hurricane(own) => effect_hurricane::draw(Shown { base, own }, g, pictures, x),
        S::Blast(own) => effect_nuclear::draw(Shown { base, own }, g, pictures, x),
        S::Wall(own) => effect_wall::draw(Shown { base, own }, g, x),
        S::Vent(own) => effect_vent::draw(Shown { base, own }, g, pictures, x),
        S::Icon(own) => effect_icon::draw(Shown { base, own }, g, pictures, x),
        S::Tracer(own) => effect_tracer::draw(Shown { base, own }, g, pictures, x),
        S::Farm(own) => effect_farm::draw(Shown { base, own }, g, x),
        S::Quake(own) => effect_quake::draw(Shown { base, own }, g, x),
        S::Particle3d(own) => effect_particles::draw_particle(Shown { base, own }, g, pictures, x),
        S::March(own) => effect_particles::draw_march(Shown { base, own }, g, x),
        S::Confirm(own) => effect_confirm::draw(Shown { base, own }, g, pictures, x),
        S::Shockwave(own) => effect_shockwave::draw(Shown { base, own }, g, pictures, x),
        S::Parts(own) => effect_parts::draw(Shown { base, own }, g, pictures, x),
        S::Plume(own) => effect_parts::draw_plume(Shown { base, own }, g, x),
        S::Trail(own) => effect_trail::draw(Shown { base, own }, g, pictures, x),
        S::Vortex(own) => effect_vortex::draw(Shown { base, own }, g, pictures, x),
        S::Marching(_) => effect_icons::draw(g, pictures, x),
        S::Glow(own) => effect_glow::draw(Shown { base, own }, g, x),
        S::Decal(own) => effect_decal::draw_decal(Shown { base, own }, g, x),
        S::Particle2d(own) => effect_decal::draw_particle(Shown { base, own }, g, x),
        S::Ripple(own) => effect_sprite::draw_ripple(Shown { base, own }, g, x),
        S::Sprite(own) => effect_sprite::draw(Shown { base, own }, g, pictures, x),
        // these only make other effects, and are never queued
        S::Smoke(_) | S::Emitter(_) | S::Multi(_) | S::Damaged(_) | S::None => {}
    }
}

/// Pictures for the tests, each set by the test that draws with it.
#[cfg(test)]
#[derive(Clone, Default)]
pub struct TestPictures {
    pub model: EeGfxModel,
    pub models: Vec<EeGfxModel>,
    pub unit_models: Vec<EeGfxModel>,
    pub orbital_models: Vec<EeGfxModel>,
    pub plane: EeGfxModel,
    pub texture: EeGfxTexture,
    pub frames: EeGfxFrames,
    pub parts: Vec<EeGfx2DPart>,
    pub part_frames: EeGfxFrames,
    pub grounds: Vec<Option<Ge3DPoint>>,
    pub blood: bool,
    pub command_textures: Vec<EeGfxTexture>,
    /// what the draws asked for, in order
    pub asked: std::cell::RefCell<Vec<String>>,
}

#[cfg(test)]
impl TestPictures {
    fn ask(&self, what: impl Into<String>) {
        self.asked.borrow_mut().push(what.into());
    }

    /// What was asked for since the last call.
    pub fn take_asked(&self) -> Vec<String> {
        self.asked.take()
    }
}

/// The items `r`'s draw makes, from states of its own.
#[cfg(test)]
pub fn drawn_effect(
    x: &mut crate::gfx::raster::LogRaster,
    r: &EeGfxEffectRecord,
    g: &EeGfxGraphicFacts,
    pictures: &TestPictures,
) {
    x.drawn(true, |l| draw_effect(r, g, pictures, l));
}

#[cfg(test)]
impl EffectPictures for TestPictures {
    fn model(&self) -> EeGfxModel {
        self.ask("model");
        self.model
    }
    fn model_at(&self, index: u32) -> EeGfxModel {
        self.ask(format!("model {index}"));
        self.models.get(index as usize).copied().unwrap_or_default()
    }
    fn texture(&self, index: u32) -> EeGfxTexture {
        self.ask(format!("texture {index}"));
        self.texture
    }
    fn frames(&self, _index: u32) -> EeGfxFrames {
        self.frames
    }
    fn orbital_model(&self, index: u32) -> EeGfxModel {
        self.orbital_models.get(index as usize).copied().unwrap_or_default()
    }
    fn unit_model_at(&self, index: u32) -> EeGfxModel {
        self.ask(format!("unit model {index}"));
        self.unit_models.get(index as usize).copied().unwrap_or_default()
    }
    fn plane(&self) -> EeGfxModel {
        self.plane
    }
    fn part_count(&self) -> u32 {
        self.parts.len() as u32
    }
    fn part(&self, index: u32) -> EeGfx2DPart {
        self.parts[index as usize]
    }
    fn part_frames(&self, _index: u32) -> EeGfxFrames {
        self.part_frames
    }
    fn part_texture(&self, _index: u32) -> EeGfxTexture {
        self.texture
    }
    fn grounds(&self) -> &[Option<Ge3DPoint>] {
        &self.grounds
    }
    fn blood(&self) -> bool {
        self.blood
    }
    fn command_texture(&self, _x: &DrawList<'_>, picture: CommandPicture) -> EeGfxTexture {
        self.ask(format!("command texture {picture:?}"));
        self.command_textures.get(picture as usize).copied().unwrap_or_default()
    }
}
