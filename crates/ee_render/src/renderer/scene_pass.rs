//! What each pass of the 3D scene draws in. A pass's states are made whole from the frame's lighting
//! ([`ScenePass::state`]): no pass finds what another one left. A draw that wants something else states it in its own copy.

use crate::gestate::{BlendFactor, CompareFunction, CullMode, ZBufferMode};
use crate::renderer::scene_state::{SceneState, ShadingSource};
use crate::renderer::Renderer;
use crate::scene::lighting::{EeGfxLighting, EeGfxLightingInputs};

/// A part of the 3D scene, in the order a frame draws them.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum ScenePass {
    /// the effects that lie on the terrain, before any shadow
    TerrainEffects,
    /// the shadows on the ground, then the effects among them
    Ground,
    /// the rings under the selected and the leading units
    Rings,
    /// the models of units, map objects and buildings being placed
    Models,
    /// the rings of the selected aircraft
    AirRings,
    /// the effects among the units
    UnitEffects,
    /// the effects over the water, and what the interface draws into the scene after them
    Water,
}

impl ScenePass {
    /// The states of the pass under the frame's `lighting`.
    pub fn state(self, lighting: &EeGfxLightingInputs) -> SceneState {
        let mut s = SceneState {
            blending: (BlendFactor::SrcAlpha, BlendFactor::InvSrcAlpha),
            z_buffer: ZBufferMode::TestOnly,
            z_compare: CompareFunction::LessEqual,
            alpha_testing: true,
            alpha_compare: CompareFunction::Greater,
            alpha_ref: 0.0,
            shading: ShadingSource::Vertex,
            culling: CullMode::None,
            color_keying: true,
            ..SceneState::default()
        };
        s.set_lighting(EeGfxLighting::SceneFog, lighting);
        match self {
            ScenePass::TerrainEffects => {
                s.blending = (BlendFactor::One, BlendFactor::Zero);
                s.depth_range = (0.0, 0.0);
                s.alpha_testing = false;
            }
            ScenePass::Ground | ScenePass::Models => {
                s.shading = ShadingSource::Material;
                s.set_lighting(EeGfxLighting::White, lighting);
            }
            ScenePass::Rings => {
                s.z_compare = CompareFunction::Less;
                s.depth_range = (0.0, 0.0);
                s.set_lighting(EeGfxLighting::White, lighting);
            }
            ScenePass::AirRings => s.set_lighting(EeGfxLighting::White, lighting),
            ScenePass::UnitEffects => {
                s.z_buffer = ZBufferMode::TestAndWrite;
                s.set_lighting(EeGfxLighting::White, lighting);
            }
            // unlit
            ScenePass::Water => {}
        }
        s
    }
}

impl Renderer {
    /// The states of `pass` in this frame.
    pub fn pass_state(&self, pass: ScenePass) -> SceneState {
        pass.state(&EeGfxLightingInputs::of(self))
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::renderer::models::Blend;

    const ALL: [ScenePass; 7] = [
        ScenePass::TerrainEffects,
        ScenePass::Ground,
        ScenePass::Rings,
        ScenePass::Models,
        ScenePass::AirRings,
        ScenePass::UnitEffects,
        ScenePass::Water,
    ];

    fn frame() -> EeGfxLightingInputs {
        EeGfxLightingInputs { light_fade: 0.5, rear_clipping: 100.0, zoom_lock: 1.0, ..Default::default() }
    }

    #[test]
    fn every_pass_is_drawn_in_the_scene_s_fog_and_colour_key() {
        for pass in ALL {
            let s = pass.state(&frame()).model_state();
            let fog = s.fog.expect("a fog in perspective");
            assert_eq!((fog.start, fog.end), (92.0, 100.0), "{pass:?}");
            assert!(s.color_key && !s.specular, "{pass:?}");
            assert_eq!(s.culling, CullMode::None, "{pass:?}");
            let flat = pass.state(&EeGfxLightingInputs { orthographic: true, ..frame() });
            assert!(!flat.fog_on, "{pass:?} in the orthographic view");
        }
    }

    #[test]
    fn a_pass_s_states_are_these() {
        let of = |pass: ScenePass| {
            let s = pass.state(&frame()).model_state();
            let white = s.lighting.as_ref().map(|l| (l.ambient[0], l.lights.len()));
            (white, s.vertex_color, s.blend == Blend::Alpha, s.depth.test, s.depth.range, s.alpha_test)
        };
        let half = Some((128.0 / 255.0, 0));
        let above_zero = Some((CompareFunction::Greater, 0.0));
        let (less, equal) = (Some(CompareFunction::Less), Some(CompareFunction::LessEqual));
        assert_eq!(of(ScenePass::TerrainEffects), (None, true, false, equal, (0.0, 0.0), None));
        assert_eq!(of(ScenePass::Ground), (half, false, true, equal, (0.0, 1.0), above_zero));
        assert_eq!(of(ScenePass::Rings), (half, true, true, less, (0.0, 0.0), above_zero));
        assert_eq!(of(ScenePass::Models), (half, false, true, equal, (0.0, 1.0), above_zero));
        assert_eq!(of(ScenePass::AirRings), (half, true, true, equal, (0.0, 1.0), above_zero));
        assert_eq!(of(ScenePass::UnitEffects), (half, true, true, equal, (0.0, 1.0), above_zero));
        assert_eq!(of(ScenePass::Water), (None, true, true, equal, (0.0, 1.0), above_zero));
        let writes = ALL.map(|pass| pass.state(&frame()).model_state().depth.write);
        assert_eq!(writes, [false, false, false, false, false, true, false]);
    }
}
