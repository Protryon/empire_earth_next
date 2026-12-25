//! The states a draw of the 3D scene is made in (what the original kept per screen in `GERasterizer`'s records and sent
//! to the device), as a value: a pass makes its own ([`crate::renderer::scene_pass`]), a draw changes a copy, and the
//! recorders read it into the draw's [`ModelState`]. And what the scene keeps from frame to frame ([`SceneView`]).

use crate::gestate::{BlendFactor, CompareFunction, CullMode, ZBufferMode};
use ee_base::math::types::{GeRectangle, GeTransformation};

use crate::renderer::lights::SceneLight;
use crate::renderer::models::{Blend, Depth, Lighting, ModelState};
use crate::renderer::terrain::{Fog, Ripple, TerrainLights};
use crate::scene::lighting::{lighting, EeGfxLighting, EeGfxLightingInputs, LightingOp};

/// GE's fog attributes (`GERFogAttributes` less its density, which nothing reads).
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct FogAttributes {
    /// `SetFogType`'s kind
    pub kind: u32,
    pub color: [f32; 3],
    pub start: f32,
    pub end: f32,
    /// `1 / (end - start)`: the linear fade a unit of distance
    pub scale: f32,
}

/// The world's camera as the frame has it: what the effects' billboards and sprites turn to.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct SceneCamera {
    pub transformation: GeTransformation,
    pub yaw: f32,
    pub pitch: f32,
}

impl Default for SceneCamera {
    fn default() -> Self {
        SceneCamera { transformation: GeTransformation::IDENTITY, yaw: 0.0, pitch: 0.0 }
    }
}

/// Where a piece's colour comes from (`SetShadingColorSource`).
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum ShadingSource {
    #[default]
    Material,
    Vertex,
}

/// What the 3D scene keeps between its frames: the frame's camera and view, the water's ripple and clocks.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct SceneView {
    /// the frame's camera, set at the frame's start
    pub camera: SceneCamera,
    /// the view rectangle of the viewport last set by a 3D scene (`SetViewport`)
    pub rectangle: GeRectangle,
    /// the water's ripple (`SetWaterRippleEffect`) and its clock (`TransformToCamera`'s `sWaterTime`)
    pub ripple: Ripple,
    water_time: f32,
    /// the terrains' water animation clock (`sWaterLastTime`), shared by every map's terrain
    pub terrain_water: crate::renderer::terrain_state::WaterClock,
}

impl SceneView {
    /// `TransformToCamera(mesh, ...)`'s water clock: advanced by `scale` times the ripple's rate when a tile row is
    /// visible, unless only the water moves (`water_only`) and the ripple or the water is nil. The ripple and the
    /// clock after.
    pub fn transform_to_camera(
        &mut self,
        visible_rows: usize,
        water_percentage: f32,
        scale: f32,
        water_only: bool,
    ) -> (Ripple, f32) {
        let ripple = self.ripple;
        if visible_rows != 0 && !((ripple.time_rate == 0.0 || water_percentage == 0.0) && water_only) {
            self.water_time += scale * ripple.time_rate;
        }
        (ripple, self.water_time)
    }

    /// The water clock back at 0 (a new map).
    pub fn restart_water_time(&mut self) {
        self.water_time = 0.0;
    }

    /// TEST ONLY (the renderer's reference scenes: `ee_game` fixture/scene.rs's freeze): the terrains' water
    /// animation restarted: the next step runs from time 0 and frame 0, so its frame is the frozen clock's own (its
    /// whole periods since 0), whatever maps and frames ran before.
    pub fn restart_terrain_water(&mut self) {
        self.terrain_water = crate::renderer::terrain_state::WaterClock::Restarted;
    }
}

/// The scene's ambient light: its colour as set, its intensity, and their product (`GetComputedAmbientColor`), which
/// starts white.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct SceneAmbient {
    color: [f32; 3],
    intensity: f32,
    computed: [f32; 3],
}

impl Default for SceneAmbient {
    fn default() -> SceneAmbient {
        SceneAmbient { color: [1.0; 3], intensity: 0.0, computed: [1.0; 3] }
    }
}

/// The render states of a draw in the 3D scene (the switches' names are GE's).
#[derive(Clone, Debug, PartialEq)]
pub struct SceneState {
    pub lighting: bool,
    /// the scene's one light
    pub light: SceneLight,
    pub ambient: SceneAmbient,
    /// the linear fog is on
    pub fog_on: bool,
    pub fog: FogAttributes,
    /// (source, destination)
    pub blending: (BlendFactor, BlendFactor),
    pub z_buffer: ZBufferMode,
    pub z_compare: CompareFunction,
    pub alpha_testing: bool,
    pub alpha_compare: CompareFunction,
    pub alpha_ref: f32,
    pub shading: ShadingSource,
    pub culling: CullMode,
    pub specular: bool,
    pub color_keying: bool,
    /// the viewport's depth range (near, far)
    pub depth_range: (f32, f32),
}

impl Default for SceneState {
    /// GE's record as made (`GERScreenState`, `GERasterizer`): white fog over 0..1, a white ambient colour of
    /// intensity 0 whose computed colour starts white, the depth range 0..1, every switch off.
    fn default() -> SceneState {
        SceneState {
            lighting: false,
            light: SceneLight::default(),
            ambient: SceneAmbient::default(),
            fog_on: false,
            fog: FogAttributes { kind: 0, color: [1.0; 3], start: 0.0, end: 1.0, scale: 1.0 },
            blending: (BlendFactor::Zero, BlendFactor::Zero),
            z_buffer: ZBufferMode::Disabled,
            z_compare: CompareFunction::Never,
            alpha_testing: false,
            alpha_compare: CompareFunction::Never,
            alpha_ref: 0.0,
            shading: ShadingSource::Material,
            culling: CullMode::None,
            specular: false,
            color_keying: false,
            depth_range: (0.0, 1.0),
        }
    }
}

impl SceneState {
    /// `SetAmbientColor`: the computed colour is the colour times the intensity.
    pub fn set_ambient_color(&mut self, color: [f32; 3]) {
        self.ambient.color = color;
        self.compute_ambient();
    }

    /// `SetAmbientIntensity`.
    pub fn set_ambient_intensity(&mut self, intensity: f32) {
        self.ambient.intensity = intensity;
        self.compute_ambient();
    }

    fn compute_ambient(&mut self) {
        let i = self.ambient.intensity;
        self.ambient.computed = self.ambient.color.map(|c| c * i);
    }

    /// `GetAmbientColor` (the colour as set).
    pub fn ambient_color(&self) -> [f32; 3] {
        self.ambient.color
    }

    /// `GetAmbientIntensity`.
    pub fn ambient_intensity(&self) -> f32 {
        self.ambient.intensity
    }

    /// `GetComputedAmbientColor`.
    pub fn computed_ambient(&self) -> [f32; 3] {
        self.ambient.computed
    }

    /// The lighting set-up `kind` from `inputs`.
    pub fn set_lighting(&mut self, kind: EeGfxLighting, inputs: &EeGfxLightingInputs) {
        lighting(kind, inputs, |op| match op {
            LightingOp::Fog(on) => self.fog_on = on,
            LightingOp::FogColor(color) => self.set_fog_color(color),
            LightingOp::FogRange(start, end) => self.set_fog_range(start, end),
            LightingOp::FogType(kind) => self.fog.kind = kind,
            LightingOp::AmbientColor(color) => self.set_ambient_color(color),
            LightingOp::AmbientIntensity(value) => self.set_ambient_intensity(value),
            LightingOp::Lighting(on) => self.lighting = on,
            LightingOp::LightColor(color) => self.light.set_color(color),
            LightingOp::LightIntensity(value) => self.light.set_intensity(value),
            LightingOp::LightDirection(direction) => self.light.set_direction(direction),
            LightingOp::Light(on) => self.light.on = on,
        });
    }

    /// `SetFogColor`.
    pub fn set_fog_color(&mut self, color: [f32; 3]) {
        self.fog.color = color;
    }

    /// `SetFogRange`: the range and its scale.
    pub fn set_fog_range(&mut self, start: f32, end: f32) {
        self.fog.start = start;
        self.fog.end = end;
        self.fog.scale = 1.0 / (end - start);
    }

    /// The state a model, an effect or a shadow is drawn in now, lit when the lighting is on: the ambient as
    /// the device took it (each channel a byte).
    pub fn model_state(&self) -> ModelState {
        let lighting = self.lighting.then(|| {
            let byte = |v: f32| crate::renderer::vertex_color::unit_to_byte(v).clamp(0, 255) as f32 / 255.0;
            Lighting { ambient: self.ambient.computed.map(byte), lights: self.light.model_lights() }
        });
        let fog = self.fog_on.then(|| Fog {
            start: self.fog.start,
            end: self.fog.end,
            color: self.fog.color.map(|c| (c * 255.0) as i32 as u8),
        });
        let blend = match self.blending {
            (BlendFactor::SrcAlpha, BlendFactor::InvSrcAlpha) => Blend::Alpha,
            (BlendFactor::One, BlendFactor::One) => Blend::Add,
            (source, destination) => Blend::Other(source, destination),
        };
        ModelState {
            lighting,
            vertex_color: self.shading == ShadingSource::Vertex,
            fog,
            blend,
            depth: Depth::new(self.z_buffer, self.z_compare, self.depth_range),
            alpha_test: self.alpha_test(),
            culling: self.culling,
            color_key: self.color_keying,
            specular: self.specular,
        }
    }

    /// The alpha test (`SetAlphaTesting`, its compare and reference): the test and the reference in 0..255
    /// (`(ref * 255)` truncated, as the device took it); None when off.
    pub fn alpha_test(&self) -> Option<(CompareFunction, f32)> {
        self.alpha_testing.then_some((self.alpha_compare, (self.alpha_ref * 255.0) as i32 as f32))
    }

    /// `Light(mesh)`: the terrain's lights (the computed ambient and the scene's light), none with no visible tile
    /// row.
    pub fn terrain_lights(&self, visible_rows: usize) -> Option<TerrainLights> {
        (visible_rows != 0).then(|| TerrainLights {
            ambient: self.ambient.computed,
            lights: self.light.shining().into_iter().collect(),
        })
    }
}

#[cfg(test)]
#[path = "scene_state_tests.rs"]
mod tests;
