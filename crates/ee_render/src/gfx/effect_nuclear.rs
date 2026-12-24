//! The nuclear explosion (kind 0x28) and the energy wave (kind 0x47) whole in Rust (`EEE3DNuclearExplosion`,
//! `EEE3DEnergyWave`, deleted).
//!
//! - The nuclear explosion stands on the ground at its unit (its tile's centre when the unit is off the map), its
//!   flash over the effect's duration and its rise over param 1 (ms); drawn after the water: the mushroom cloud (part
//!   11) and its stem (part 9) of the graphic, squashed and lifted as it rises, fading, their textures scrolling apart
//!   by param 2 (the vertex arrays' v shifted for good, as the original), then the additive flash on the standing plane
//!   at the camera's orientation in front of everything, dimming with the flash and the fog; 7 once fully risen.
//! - The energy wave is a ground ring around its unit, growing over param 1 (ms) and starting again, for the effect's
//!   duration; drawn after the water by `AddGroundQuad` at its corners' heights (param 3, 0 over a space tile, taken by
//!   the queue) raised by param 5, not for a cloaked enemy's unit (also taken by the queue).
//!
//! `EEE3DRust` holds the graphic object and answers the world (`EeGfxEffect3DHost`); the draws go through the
//! rasterizer table (`raster.rs`). The record is reached through its raw pointer field by field: the C++ reads it
//! during the host calls (the region move), so no Rust reference to it lives across one.

use crate::gestate::{BlendFactor, CompareFunction, ZBufferMode};
use crate::gfx::effect_kinds::EffectKind;
use crate::gfx::effect_record::BlastState;
use crate::renderer::scene_state::ShadingSource;
use ee_base::fs::{FileIo, Result};
use ee_base::math::types::Ge3DPoint;
use ee_base::math::um::floor_unsigned;

use crate::gfx::draw_list::DrawList;
use crate::gfx::effect_draw::{EffectPictures, Shown};
use crate::gfx::effect_rising::{EeGfxEffect3DOp, EeGfxGraphicFacts, Effect3DHost};
use crate::gfx::effect_state::{identity, EffectOf, OpResult, Stop};
use crate::gfx::effects::EeGfxColor;
use crate::gfx::lighting::EeGfxLighting;

/// `kEffect3DNuclearExplosion`, `kEffect3DEnergyWave`.
pub const EE_GFX_EFFECT_KIND_NUCLEAR_EXPLOSION: EffectKind = EffectKind(0x28);
pub const EE_GFX_EFFECT_KIND_ENERGY_WAVE: EffectKind = EffectKind(0x47);

/// The graphic's parts: the cloud and the stem (their texture is the graphic's texture 9).
const CLOUD: u32 = 11;
const STEM: u32 = 9;
/// The energy wave's corners' directions (`sEnergyWaveCornerX` / `Y`).
const CORNER_X: [f32; 4] = [-1.0, 1.0, 1.0, -1.0];
const CORNER_Y: [f32; 4] = [1.0, 1.0, -1.0, -1.0];

/// The nuclear explosion's and the energy wave's state beyond the aged record's (the wave's age is `aged.age`).
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct EeGfxEffectBlast {
    /// the explosion's `mFlash` (0..1 over the duration) and `mRise` (0..1 over param 1), both saved, and the draw's
    pub flash: f32,
    pub draw_flash: f32,
    pub rise: f32,
    pub draw_rise: f32,
    /// the explosion's texture scroll of the last step, taken (and cleared) by the queue
    pub scroll: f32,
    /// how far the explosion's textures have moved
    pub draw_scroll: f32,
    /// the wave's `mPhase` (0..1, saved) and the draw's
    pub phase: f32,
    pub draw_phase: f32,
    /// the wave's corners' heights and whether its unit is hidden (a cloaked enemy's), both taken by the queue
    pub heights: [f32; 4],
    pub hidden: bool,
}

/// A unit's tile facts (the nuclear explosion's place off the map): on the map (`tile_node`), the class's tile size
/// and the unit's tile, as floats.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct EeGfxUnitTile {
    pub on_map: bool,
    pub size: f32,
    pub x: f32,
    pub y: f32,
}

/// The two kinds' virtuals.
pub(crate) fn blast<H: Effect3DHost>(
    op: EeGfxEffect3DOp,
    r: &mut EffectOf<'_, BlastState>,
    g: &EeGfxGraphicFacts,
    h: &mut H,
) -> OpResult {
    if r.base.kind == EE_GFX_EFFECT_KIND_ENERGY_WAVE {
        return wave(op, r, g, h);
    }
    match op {
        EeGfxEffect3DOp::Create(_) => {
            {
                r.own.blast.flash = 0.0;
                r.own.blast.rise = 0.0;
            }
            Ok(())
        }
        EeGfxEffect3DOp::SetUp => {
            let tile = h.unit_tile();
            let mut p = if tile.on_map {
                h.complex_position()
            } else {
                Ge3DPoint { x: tile.size * 0.5 + tile.x, y: tile.size * 0.5 + tile.y, z: 0.0 }
            };
            p.z = h.terrain_z(p.x, p.y);
            if p.z < 0.0 {
                p.z = 0.0;
            }
            let mut t = identity();
            t.m[0][3] = p.x;
            t.m[1][3] = p.y;
            t.m[2][3] = p.z;
            r.base.transformation = t;
            h.move_to_transformation(r.base);
            r.base.bounding_radius = g.size;
            Ok(h.load_media()?)
        }
        EeGfxEffect3DOp::Queue => {
            h.base_queue(r.base)?;
            {
                let b = &mut r.own.blast;
                b.draw_flash = b.flash;
                b.draw_rise = b.rise;
                b.draw_scroll += opacity(b.draw_rise) * b.scroll;
                b.scroll = 0.0;
            }
            h.queue(r.base.kind.queue());
            Ok(())
        }
        EeGfxEffect3DOp::Step => {
            let elapsed = g.tick_seconds * 1000.0;
            {
                let b = &mut r.own.blast;
                b.flash += elapsed / g.duration as f32;
                b.rise += elapsed / g.param1;
                b.scroll = elapsed / g.param2;
                if b.flash > 1.0 {
                    b.flash = 1.0;
                }
                if b.rise > 1.0 {
                    Err(Stop::Ended)
                } else {
                    Ok(())
                }
            }
        }
        _ => Ok(()),
    }
}

/// The cloud's and the stem's opacity with the rise at `rise`; their textures slow down as they fade.
fn opacity(rise: f32) -> f32 {
    1.0 - rise * rise
}

/// The explosion's draw.
fn draw_explosion(r: Shown<'_, BlastState>, g: &EeGfxGraphicFacts, pictures: &dyn EffectPictures, x: &mut DrawList) {
    let camera = x.camera();
    let flash = x.standing_plane();
    let (draw_rise, draw_scroll, draw_flash, t) =
        (r.own.blast.draw_rise, r.own.blast.draw_scroll, r.own.blast.draw_flash, r.base.transformation);
    let opacity = opacity(draw_rise);
    let cloud = pictures.model_at(CLOUD);
    let stem = pictures.model_at(STEM);
    let height = g.start_size;
    let flash_scale = g.size;
    let fall = 1.0 - draw_rise;
    let lift = (1.0 - fall * fall) * height * 0.5;
    x.set_alpha_ref(if g.has_object { g.alpha_ref } else { 0.0 });
    let fog = x.get_fog();
    x.set_zbuffer(ZBufferMode::TestAndWrite);
    x.set_blending(BlendFactor::SrcAlpha, BlendFactor::InvSrcAlpha);
    x.set_shading_source(ShadingSource::Material);
    x.lighting(EeGfxLighting::Unit);
    let texture = pictures.texture(STEM);
    x.model_texture(cloud, texture);
    x.model_texture(stem, texture);
    let position = Ge3DPoint { x: t.m[0][3], y: t.m[1][3], z: t.m[2][3] };
    let squash = (height - lift) / height;
    let mut c = identity();
    c.scale(squash, squash, 1.0);
    c.m[0][3] += position.x;
    c.m[1][3] += position.y;
    c.m[2][3] += position.z;
    x.model_transform(cloud, &c);
    x.model_scale(cloud, height);
    let mut s = identity();
    s.m[0][3] += position.x;
    s.m[1][3] += position.y;
    s.m[2][3] += position.z;
    x.model_transform(stem, &s);
    x.model_scale(stem, lift + height);
    x.model_opacity(cloud, opacity);
    x.model_opacity(stem, opacity);
    x.model_scroll_v(cloud, draw_scroll);
    x.model_scroll_v(stem, -draw_scroll);
    x.model_draw(cloud, 1.0);
    x.model_draw(stem, 1.0);
    x.lighting(EeGfxLighting::White);
    let mut light = x.fog_factor(&position, fog);
    light = (1.0 - draw_flash * draw_flash) * light;
    x.set_ambient(EeGfxColor { red: light, green: light, blue: light });
    x.set_blending(BlendFactor::One, BlendFactor::One);
    x.set_shading_source(ShadingSource::Material);
    x.depth_range(0.0, 0.0);
    x.set_zbuffer(ZBufferMode::TestOnly);
    x.set_zcompare(CompareFunction::Less);
    x.model_color(flash, EeGfxColor { red: 1.0, green: 1.0, blue: 1.0 });
    x.model_material_opacity(flash, 1.0);
    let mut f = camera;
    f.m[0][3] = position.x;
    f.m[1][3] = position.y;
    f.m[2][3] = position.z;
    x.model_transform(flash, &f);
    x.model_scale(flash, flash_scale);
    let texture = pictures.texture(0);
    x.model_texture(flash, texture);
    x.model_draw(flash, 1.0);
    x.set_fog(fog);
    x.depth_range(0.0, 1.0);
    x.set_zbuffer(ZBufferMode::TestAndWrite);
    x.set_zcompare(CompareFunction::LessEqual);
}

/// The energy wave's virtuals.
fn wave<H: Effect3DHost>(
    op: EeGfxEffect3DOp,
    r: &mut EffectOf<'_, BlastState>,
    g: &EeGfxGraphicFacts,
    h: &mut H,
) -> OpResult {
    match op {
        EeGfxEffect3DOp::Create(_) => {
            {
                r.own.age = 0.0;
                r.own.blast.phase = 0.0;
            }
            Ok(())
        }
        EeGfxEffect3DOp::SetUp => {
            let p = h.complex_position();
            let mut t = identity();
            t.m[0][3] = p.x;
            t.m[1][3] = p.y;
            t.m[2][3] = p.z;
            r.base.transformation = t;
            h.move_to_transformation(r.base);
            r.base.bounding_radius = g.size;
            Ok(h.load_media()?)
        }
        EeGfxEffect3DOp::Queue => {
            h.base_queue(r.base)?;
            let phase = {
                r.own.blast.draw_phase = r.own.blast.phase;
                r.own.blast.draw_phase
            };
            let hidden = h.unit_hidden();
            r.own.blast.hidden = hidden;
            let t = r.base.transformation;
            for i in 0..4 {
                let distance = g.size * phase;
                let tile_x = floor_unsigned(distance * CORNER_X[i] + t.m[0][3]);
                let tile_y = floor_unsigned(distance * CORNER_Y[i] + t.m[1][3]);
                let height = if h.space_tile(tile_x, tile_y) { 0.0 } else { g.param3 };
                r.own.blast.heights[i] = height;
            }
            h.queue(r.base.kind.queue());
            Ok(())
        }
        EeGfxEffect3DOp::Step => {
            let elapsed = g.tick_seconds * 1000.0;
            {
                let b = &mut r.own.blast;
                b.phase += elapsed / g.param1;
                while b.phase >= 1.0 {
                    b.phase -= 1.0;
                }
                r.own.age += elapsed / g.duration as f32;
                if r.own.age >= 1.0 {
                    Err(Stop::Ended)
                } else {
                    Ok(())
                }
            }
        }
        _ => Ok(()),
    }
}

/// `Load` after the base's (ignored) of either kind: the media (ignored), then the explosion's flash and rise (the
/// first read error) or the wave's age and phase (the phase read's result).
pub(crate) fn load_blast<H: Effect3DHost, F: FileIo>(
    r: &mut EffectOf<'_, BlastState>,
    f: &mut F,
    h: &mut H,
) -> Result<()> {
    let _ = h.load_media();
    if r.base.kind == EE_GFX_EFFECT_KIND_ENERGY_WAVE {
        r.own.age = f.read_f32()?;
        r.own.blast.phase = f.read_f32()?;
    } else {
        r.own.blast.flash = f.read_f32()?;
        r.own.blast.rise = f.read_f32()?;
    }
    Ok(())
}

/// `Save` after the base's (ignored): the explosion's flash and rise (the first write error) or the wave's age and
/// phase (the phase write's result).
pub(crate) fn save_blast<F: FileIo>(r: &EffectOf<'_, BlastState>, f: &mut F) -> Result<()> {
    if r.base.kind == EE_GFX_EFFECT_KIND_ENERGY_WAVE {
        f.write_f32(r.own.age)?;
        f.write_f32(r.own.blast.phase)
    } else {
        f.write_f32(r.own.blast.flash)?;
        f.write_f32(r.own.blast.rise)
    }
}

/// The energy wave: a square on the ground, nothing while its unit is hidden.
fn draw_wave(r: Shown<'_, BlastState>, g: &EeGfxGraphicFacts, x: &mut DrawList) {
    let (hidden, t, draw_phase, heights) =
        (r.own.blast.hidden, r.base.transformation, r.own.blast.draw_phase, r.own.blast.heights);
    if hidden {
        return;
    }
    let center = Ge3DPoint { x: t.m[0][3], y: t.m[1][3], z: g.param5 + t.m[2][3] };
    let reference = if g.has_object { g.alpha_ref } else { 0.0 };
    let white = EeGfxColor { red: 1.0, green: 1.0, blue: 1.0 };
    x.ground_quad(&center, white, 0.0, g.size * draw_phase * 2.0, &heights, g.param4, reference);
}

/// The nuclear explosion or the energy wave.
pub(crate) fn draw(r: Shown<'_, BlastState>, g: &EeGfxGraphicFacts, pictures: &dyn EffectPictures, x: &mut DrawList) {
    if r.base.kind == EE_GFX_EFFECT_KIND_ENERGY_WAVE {
        draw_wave(r, g, x);
    } else {
        draw_explosion(r, g, pictures, x);
    }
}

#[cfg(test)]
#[path = "effect_nuclear_tests.rs"]
mod tests;
