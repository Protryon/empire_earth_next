//! The ground shadows' render object (`src/Empire Earth/Graphics Thread/EEROGroundShadows.cpp`, vtable 0x4413f0):
//! the shared "StaticShadow" quad (`CreateShadowModel`, 0x511df8, made and released through a draw list) and the
//! scene pass (`RenderScene`, 0x51207f): white lighting and the scene fog, alpha blending with the z buffer tested
//! only, no culling; the placed objects' shadows (`DrawShadows`, 0x5121c8) and the units' (`DrawUnitShadows`,
//! 0x5122bb) when ground shadows are on, then the effects' ground pass (queue 0, the C++'s), and the alpha reference
//! put back. The C++ hands the frame's render lists (`EERenderLists::mShadows2`, `mUnits2`) over as arrays.
//!
//! Drawn only (the renderer's thread).

use crate::gestate::{BlendFactor, CullMode, ZBufferMode};
use crate::renderer::scene_state::ShadingSource;
use ee_base::math::transform::RotationOrder;
use ee_base::math::types::{Ge3DPoint, GeTransformation};
use ee_base::math::um;

use crate::gfx::draw_list::DrawList;
use crate::gfx::effects::EeGfxTexCoord;
use crate::gfx::lighting::EeGfxLighting;
use crate::gfx::mesh::{EeGfxMeshTriangle, EeGfxMeshVertex, EE_GFX_MESH_COORD, EE_GFX_MESH_POINT};
use crate::gfx::raster::{EeGfxModel, EeGfxTexture};
use crate::gfx::ro_media;
use crate::renderer::built_models::{BuiltModelId, ModelCounts};
use ee_sim::geom::model_handle::ModelHandle;

/// `kShadowHeight`: the shadows' lift over the ground (.rdata 0x4413e4).
const SHADOW_HEIGHT: f32 = 0.01;
/// `kShadowFade`: a unit's shadow shrinks by this per unit of height (.rdata 0x4413e8).
const SHADOW_FADE: f32 = 0.1;
/// `kUnitCategorySubmergedNaval`: casts no shadow.
const CATEGORY_SUBMERGED_NAVAL: i32 = 0xa;

/// One placed object's shadow (`EERenderLists::mShadows2`: its texture key and `EERenderShadow`).
#[derive(Clone, Copy, Debug)]
pub struct EeGfxShadow {
    pub texture: EeGfxTexture,
    /// `mLocation`
    pub location: Ge3DPoint,
    /// `mScale` (drawn when positive)
    pub scale: f32,
    /// `mOpacity`
    pub opacity: f32,
}

/// One unit's shadow (`EERenderLists::mUnits2`'s `EERenderUnit`, its source's shadow model and texture, its class's
/// scale).
#[derive(Clone, Copy, Debug)]
pub struct EeGfxUnitShadow {
    /// `mTransformation`
    pub transformation: GeTransformation,
    /// `mSource->mShadowModel` (none: the shared quad)
    pub model: Option<ModelHandle>,
    /// `mSource->mShadowTexture`
    pub texture: EeGfxTexture,
    /// `mCategory`
    pub category: i32,
    /// `mShadowScale` (drawn when positive)
    pub shadow_scale: f32,
    /// `mGroundZ`
    pub ground_z: f32,
    /// `mScale`
    pub scale: f32,
    /// `gUnitClassTable[mUnitClassIndex]->GetScale()`
    pub class_scale: f32,
    /// `mOpacity`
    pub opacity: f32,
}

/// The frame's lists and the host's answers for one `RenderScene`.
pub struct EeGfxShadowScene<'a, C> {
    pub shadows: &'a [EeGfxShadow],
    pub units: &'a [EeGfxUnitShadow],
    /// `gDrawGroundShadows`
    pub draw_shadows: bool,
    /// `gRenderSnapshot.mIsSpaceMap`
    pub space_map: bool,
    /// the terrain mesh's water info of a tile, none off the mesh (`GetIsValidTile`, `GetWaterInfo`)
    pub tile_water: &'a dyn Fn(u32, u32) -> Option<u8>,
    /// the effects of render queue 0, batched per texture (`BeginEffectBatches`, `DrawPass2`, `FlushEffectBatches`,
    /// `EndEffectBatches`)
    pub draw_effects: &'a dyn Fn(&mut C),
}

/// `CreateShadowModel` (0x511df8): a unit square in the ground plane, white, opaque, two triangles.
pub fn create_shadow_model(x: &mut DrawList) -> EeGfxModel {
    let model = x.create_model(ModelCounts { polygons: 2, vertices: 4 }, "StaticShadow", 1);
    x.model_reference(model);
    let corners = [(-0.5, 0.5, 0.0, 0.0), (0.5, 0.5, 1.0, 0.0), (-0.5, -0.5, 0.0, 1.0), (0.5, -0.5, 1.0, 1.0)];
    let mut vertices = [EeGfxMeshVertex::default(); 4];
    for (v, &(px, py, u, w)) in vertices.iter_mut().zip(corners.iter()) {
        v.set = EE_GFX_MESH_POINT | EE_GFX_MESH_COORD;
        v.point = Ge3DPoint { x: px, y: py, z: 0.0 };
        v.coord = EeGfxTexCoord { u, v: w };
    }
    let triangles = [EeGfxMeshTriangle { set: 1, v: [0, 3, 1] }, EeGfxMeshTriangle { set: 1, v: [0, 2, 3] }];
    x.store_mesh(model, &vertices, &triangles);
    x.material_ranges(model, 2, 4);
    x.model_normals(model);
    x.model_bounds(model);
    x.media(|m| m.shadow_model = ro_media::keep(model));
    model
}

/// `ReleaseShadowModel` (0x512513).
pub fn release_shadow_model(x: &mut DrawList) {
    let model = x.media(|m| ro_media::model(m.shadow_model.take()));
    if !model.is_null() {
        x.model_dereference(model);
    }
}

/// `RenderScene` (0x51207f) over the shared quad `quad`: its states and shadows as a draw list, replayed before the
/// effects' draw; the alpha reference restored after it (`drawn` as `ro_units::render_scene`'s).
/// `cx` is what the draws are made in (the game's held graphics system), handed to `drawn` and the effects' draw.
pub fn render_scene<C>(
    cx: &mut C,
    quad: Option<BuiltModelId>,
    shadows: &[EeGfxShadow],
    units: &[EeGfxUnitShadow],
    s: &EeGfxShadowScene<'_, C>,
    mut drawn: impl FnMut(&mut C, bool, &mut dyn FnMut(&mut DrawList)),
) {
    let mut alpha_ref = 0.0;
    drawn(cx, true, &mut |l| {
        l.lighting(EeGfxLighting::White);
        l.lighting(EeGfxLighting::SceneFog);
        alpha_ref = l.get_alpha_ref();
        l.set_alpha_ref(0.0);
        l.set_blending(BlendFactor::SrcAlpha, BlendFactor::InvSrcAlpha);
        l.set_zbuffer(ZBufferMode::TestOnly);
        l.set_shading_source(ShadingSource::Material);
        l.set_culling(CullMode::None);
        if s.draw_shadows {
            draw_shadows(l, quad, shadows);
            draw_unit_shadows(l, quad, units, |p| over_space(s, p));
        }
    });
    (s.draw_effects)(cx);
    drawn(cx, true, &mut |l| l.set_alpha_ref(alpha_ref));
}

/// `DrawShadows` (0x5121c8): each shadow with a positive scale as the quad just above its location.
pub fn draw_shadows(x: &mut DrawList, quad: Option<BuiltModelId>, shadows: &[EeGfxShadow]) {
    let mut t = GeTransformation::IDENTITY;
    for s in shadows {
        if s.scale > 0.0 {
            t.m[0][3] = s.location.x;
            t.m[1][3] = s.location.y;
            t.m[2][3] = s.location.z + SHADOW_HEIGHT;
            x.placed(quad, s.texture, &t, s.scale, s.opacity);
        }
    }
}

/// `DrawUnitShadows` (0x5122bb): each unit's shadow (its own model or the quad) on the ground under it, turned to its
/// heading and shrunk by its height (none from 10 up); not for submerged units or units over space (`over_space`).
pub fn draw_unit_shadows(
    x: &mut DrawList,
    quad: Option<BuiltModelId>,
    units: &[EeGfxUnitShadow],
    mut over_space: impl FnMut(&Ge3DPoint) -> bool,
) {
    let mut t = GeTransformation::IDENTITY;
    for u in units {
        let casts = u.shadow_scale > 0.0;
        if u.category == CATEGORY_SUBMERGED_NAVAL || !casts {
            continue;
        }
        let m = &u.transformation.m;
        if over_space(&Ge3DPoint { x: m[0][3], y: m[1][3], z: m[2][3] }) {
            continue;
        }
        t.set_orientation(RotationOrder::Ypr, um::um_arctan2(m[1][0], m[0][0]), 0.0, 0.0);
        t.m[0][3] = m[0][3];
        t.m[1][3] = m[1][3];
        t.m[2][3] = SHADOW_HEIGHT + u.ground_z;
        let mut fade = 1.0 - (m[2][3] - u.ground_z) * SHADOW_FADE;
        // `min(1.0f, theFade)` (the macro: `1 < fade ? 1 : fade`)
        if 1.0 < fade {
            fade = 1.0;
        }
        // a unit 10 or more units above the ground casts no shadow (a negative scale would mirror it)
        if fade > 0.0 {
            let scale = u.scale / u.class_scale * u.shadow_scale * fade;
            let Some(model) = u.model else {
                x.placed(quad, u.texture, &t, scale, u.opacity);
                continue;
            };
            let state = x.scene().clone();
            x.posed(model, 1.0, &state, |pose, _| {
                pose.place(&t, scale);
                pose.draw.set_opacity(&[], u.opacity);
                pose.draw.set_material_texture(&[], 0, u.texture.material());
            });
        }
    }
}

/// `GetIsOverSpace` (0x51246b): on a space map, a space tile (water info 0x80) or off the mesh.
fn over_space<C>(s: &EeGfxShadowScene<'_, C>, p: &Ge3DPoint) -> bool {
    if !s.space_map {
        return false;
    }
    (s.tile_water)(um::floor_unsigned(p.x), um::floor_unsigned(p.y)).is_none_or(|water| water == 0x80)
}

/// The renderer's shared quad (0x529098: none before `create_shadow_model`).
pub fn shadow_model(g: &mut crate::renderer::system::System) -> Option<BuiltModelId> {
    g.renderer().raster_tables().media.shadow_model
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::gfx::draw_list::{DrawItem, PlacedModel};
    use crate::gfx::raster::LogRaster;

    fn unit(z: f32, ground: f32) -> EeGfxUnitShadow {
        let mut t = GeTransformation::IDENTITY;
        t.m[0][3] = 3.5;
        t.m[1][3] = 4.5;
        t.m[2][3] = z;
        EeGfxUnitShadow {
            transformation: t,
            model: None,
            texture: EeGfxTexture::NONE,
            category: 1,
            shadow_scale: 0.5,
            ground_z: ground,
            scale: 2.0,
            class_scale: 4.0,
            opacity: 0.75,
        }
    }

    #[test]
    fn the_quad_is_a_white_unit_square() {
        let mut x = LogRaster::default();
        let mut l = DrawList::unread(x.resources());
        let q = create_shadow_model(&mut l);
        l.log_lines(&mut x);
        assert_eq!(x.model(q).points[3], Ge3DPoint { x: 0.5, y: -0.5, z: 0.0 });
        assert_eq!(x.model(q).triangles, vec![[0, 3, 1], [0, 2, 3]]);
        assert_eq!(x.calls[0], "create StaticShadow 2 4 1");
        assert_eq!(x.tables.borrow().media.shadow_model, ro_media::keep(q));
        let mut l = DrawList::unread(x.resources());
        release_shadow_model(&mut l);
        l.log_lines(&mut x);
        assert!(x.tables.borrow().media.shadow_model.is_none());
        assert_eq!(x.calls.last().unwrap(), "dereference 1");
    }

    /// The quads that `f` draws with the shadows' media made.
    fn quads(f: impl FnOnce(&mut DrawList, Option<BuiltModelId>)) -> Vec<PlacedModel> {
        let mut x = LogRaster::default();
        let quad = ro_media::keep(x.drawn(false, create_shadow_model));
        let mut list = x.list(true);
        f(&mut list, quad);
        let draws = list.items().iter().map(|item| match item {
            DrawItem::Placed(draw) if Some(draw.model) == quad => (**draw).clone(),
            other => panic!("{other:?}"),
        });
        draws.collect()
    }

    #[test]
    fn a_unit_shadow_shrinks_with_height_and_vanishes_at_ten() {
        let units = [unit(5.0, 0.0), unit(12.0, 2.0), unit(1.0, 3.0)];
        let drawn = quads(|l, quad| draw_unit_shadows(l, quad, &units, |_| false));
        // 0.5 * 0.5 at height 5; at 10 nothing; below the ground the fade is 1
        assert_eq!(
            drawn.iter().map(|d| (d.pose.scale, d.pose.opacity)).collect::<Vec<_>>(),
            [(0.125, 0.75), (0.25, 0.75)]
        );
    }

    #[test]
    fn a_unit_s_own_shadow_model_is_posed_with_its_texture() {
        let (model, texture) = (Some(ModelHandle::new(0x20, std::num::NonZeroU32::MIN)), EeGfxTexture::for_test(0x30));
        let x = LogRaster::default();
        let mut list = x.list(true);
        draw_unit_shadows(&mut list, None, &[EeGfxUnitShadow { model, texture, ..unit(5.0, 0.0) }], |_| false);
        let [DrawItem::Posed(draw)] = list.items() else { panic!("{:?}", list.items()) };
        assert_eq!((Some(draw.model), draw.pose.scale, draw.pose.opacity), (model, 0.125, 0.75));
        assert_eq!(draw.pose.materials[0].texture, Some(texture.material()));
    }

    #[test]
    fn submerged_units_and_units_over_space_cast_none() {
        let sub = EeGfxUnitShadow { category: CATEGORY_SUBMERGED_NAVAL, ..unit(0.0, 0.0) };
        assert!(quads(|l, quad| draw_unit_shadows(l, quad, &[sub], |_| false)).is_empty());
        assert!(quads(|l, quad| draw_unit_shadows(l, quad, &[unit(0.0, 0.0)], |_| true)).is_empty());
    }

    #[test]
    fn only_shadows_with_a_scale_are_drawn() {
        let s = |scale| EeGfxShadow {
            texture: EeGfxTexture::for_test(0x30),
            location: Ge3DPoint { x: 1.0, y: 2.0, z: 3.0 },
            scale,
            opacity: 0.5,
        };
        let drawn = quads(|l, quad| draw_shadows(l, quad, &[s(0.0), s(2.0)]));
        let [d] = &drawn[..] else { panic!("{drawn:?}") };
        let t = d.pose.world_transform.expect("a place");
        assert_eq!((t[0][3], t[1][3], t[2][3]), (1.0, 2.0, 3.0 + SHADOW_HEIGHT));
        assert_eq!((d.texture, d.pose.scale, d.pose.opacity), (s(2.0).texture, 2.0, 0.5));
    }
}
