//! The 3D scene's draw state (R4 step 5, part 2): what the original kept per screen in `GERasterizer`'s screen
//! records and sent through the DX7 rasterizer's state filters to the device, for the passes that draw the 3D world
//! now (models, effects, shadows, terrain, water). The setters the 3D draws call (a draw list's, the lighting
//! set-ups, the render objects' scenes, the command units' arrow) write it; the recorders read it into each draw's
//! [`ModelState`]. Each field holds the last value set, as GE's record did. DX7's filters and GE's records serve the
//! old UI's 2D draws only (iced Phase 3 deletes them).

use crate::gestate::{BlendFactor, CompareFunction, CullMode, ZBufferMode};
use ee_base::math::types::{GeRectangle, GeTransformation};

use crate::gfx::lighting::{lighting, EeGfxLighting, EeGfxLightingInputs, LightingOp};
use crate::renderer::lights::SceneLight;
use crate::renderer::models::{Blend, Depth, Lighting, ModelState};
use crate::renderer::terrain::{Fog, Ripple, TerrainLights};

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

/// The 3D scene's render states (the switches' names are GE's).
#[derive(Clone, Debug, PartialEq)]
pub struct SceneState {
    pub lighting: bool,
    /// the scene's one light
    pub light: SceneLight,
    /// the ambient colour as set, its intensity, and their product (`GetComputedAmbientColor`)
    ambient_color: [f32; 3],
    ambient_intensity: f32,
    computed_ambient: [f32; 3],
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
    /// the viewport last set by a 3D scene (`SetViewport`): its view rectangle and depth range (near, far)
    pub view_rectangle: GeRectangle,
    pub depth_range: (f32, f32),
    /// the water's ripple (`SetWaterRippleEffect`) and its clock (`TransformToCamera`'s `sWaterTime`)
    pub ripple: Ripple,
    water_time: f32,
    /// the terrains' water animation clock (`sWaterLastTime`), shared by every map's terrain
    pub terrain_water: crate::renderer::terrain_state::WaterClock,
    /// the frame's camera, set at the frame's start
    pub camera: SceneCamera,
}

impl Default for SceneState {
    /// GE's record as made (`GERScreenState`, `GERasterizer`): white fog over 0..1, a white ambient colour of
    /// intensity 0 whose computed colour starts white, an empty view rectangle over the depth range 0..1, every switch off.
    fn default() -> SceneState {
        SceneState {
            lighting: false,
            light: SceneLight::default(),
            ambient_color: [1.0; 3],
            ambient_intensity: 0.0,
            computed_ambient: [1.0; 3],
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
            view_rectangle: GeRectangle::default(),
            depth_range: (0.0, 1.0),
            ripple: Ripple::default(),
            water_time: 0.0,
            terrain_water: Default::default(),
            camera: SceneCamera::default(),
        }
    }
}

impl SceneState {
    /// `SetAmbientColor`: the computed colour is the colour times the intensity.
    pub fn set_ambient_color(&mut self, color: [f32; 3]) {
        self.ambient_color = color;
        self.compute_ambient();
    }

    /// `SetAmbientIntensity`.
    pub fn set_ambient_intensity(&mut self, intensity: f32) {
        self.ambient_intensity = intensity;
        self.compute_ambient();
    }

    fn compute_ambient(&mut self) {
        let i = self.ambient_intensity;
        self.computed_ambient = self.ambient_color.map(|c| c * i);
    }

    /// `GetAmbientColor` (the colour as set).
    pub fn ambient_color(&self) -> [f32; 3] {
        self.ambient_color
    }

    /// `GetAmbientIntensity`.
    pub fn ambient_intensity(&self) -> f32 {
        self.ambient_intensity
    }

    /// `GetComputedAmbientColor`.
    pub fn computed_ambient(&self) -> [f32; 3] {
        self.computed_ambient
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

    /// `SetViewport`: the viewport's view rectangle and depth range.
    pub fn set_viewport(&mut self, view_rectangle: GeRectangle, near: f32, far: f32) {
        self.view_rectangle = view_rectangle;
        self.depth_range = (near, far);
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
            Lighting { ambient: self.computed_ambient.map(byte), lights: self.light.model_lights() }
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
            ambient: self.computed_ambient,
            lights: self.light.shining().into_iter().collect(),
        })
    }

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

#[cfg(test)]
#[path = "scene_state_tests.rs"]
mod tests;
