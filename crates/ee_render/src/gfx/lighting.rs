//! The capture's lighting set-ups (`EERenderObject.cpp`: `SetSceneFog` ... `DimUnitLighting`) as the
//! changes they make, in their order ([`LightingOp`]), to the scene's draw state and to its one shared light
//! (`gU4E9198`). The values (the environment's colours and intensities,
//! the light fade, the sun's direction, the view's rear distance) are the C++'s, passed in for each call.
//!
//! Drawn only (the renderer's thread; EE-SIM never lights).

use ee_base::math::types::GeVector;

use crate::gfx::effects::EeGfxColor;
use crate::renderer::Renderer;

/// The ambient scale of the map objects' second light set (0x441358).
const MAP_OBJECT_AMBIENT: f32 = 0.6;
/// Its sun's z scale (0x44135c).
const MAP_OBJECT_SUN_Z: f32 = 10.0;
/// The fog band per zoom lock and its base (0x441364, 0x441368).
const FOG_BAND: f32 = 4.0;
const FOG_BASE: f32 = 4.0;

/// The set-ups, one per C++ function.
#[repr(u32)]
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum EeGfxLighting {
    /// `SetSceneFog`
    SceneFog = 0,
    /// `SetFogOff`
    FogOff = 1,
    /// `SetLightingOff`
    Off = 2,
    /// `SetPrelitLighting`
    Prelit = 3,
    /// `SetCloudLighting`
    Cloud = 4,
    /// `SetWhiteLighting`
    White = 5,
    /// `SetTerrainLighting`
    Terrain = 6,
    /// `SetMapObjectLighting`
    MapObject = 7,
    /// `SetUnitLighting`
    Unit = 8,
    /// `RestoreUnitLighting`
    RestoreUnit = 9,
    /// `DimUnitLighting`
    DimUnit = 10,
}

/// One change a set-up makes to the scene's state or to the shared light.
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum LightingOp {
    Fog(bool),
    FogColor([f32; 3]),
    /// where it starts and ends
    FogRange(f32, f32),
    /// `SetFogType`'s kind
    FogType(u32),
    AmbientColor([f32; 3]),
    AmbientIntensity(f32),
    RemoveLights,
    Lighting(bool),
    LightColor([f32; 3]),
    LightIntensity(f32),
    LightDirection([f32; 3]),
    /// the shared light added to the scene's
    AddLight,
    /// the shared light's changes made in the scene
    UpdateLight,
}

fn rgb(c: EeGfxColor) -> [f32; 3] {
    [c.red, c.green, c.blue]
}

/// What the set-ups read: the light fade, the fog colour (`gU4E9220`), the view, the environment
/// (`gRenderEnvironment`), the sun (`gU4E9210`) and whether units are lit (`gUnitLighting`).
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct EeGfxLightingInputs {
    pub light_fade: f32,
    pub fog_color: EeGfxColor,
    pub orthographic: bool,
    pub unit_lighting: bool,
    pub rear_clipping: f32,
    /// The part of the rear clipping distance where the fog starts, for a mod that gives one.
    pub fog_start: Option<f32>,
    pub zoom_lock: f32,
    pub prelit: EeGfxColor,
    pub dim_prelit: EeGfxColor,
    pub cloud: EeGfxColor,
    pub terrain_ambient: EeGfxColor,
    pub terrain_light: EeGfxColor,
    pub unit_ambient: EeGfxColor,
    pub unit_light: EeGfxColor,
    pub terrain_ambient_intensity: f32,
    pub terrain_light_intensity: f32,
    pub unit_ambient_intensity: f32,
    pub unit_light_intensity: f32,
    pub sun: GeVector,
}

impl EeGfxLightingInputs {
    /// What `renderer`'s scene and settings say now.
    pub fn of(renderer: &Renderer) -> Self {
        let e = &renderer.game_scene().environment;
        let settings = renderer.scene_settings();
        let color = |[red, green, blue]: [f32; 3]| EeGfxColor { red, green, blue };
        Self {
            light_fade: e.fade.light_fade,
            fog_color: color(e.fog),
            orthographic: settings.view.orthographic,
            unit_lighting: settings.unit_lighting,
            rear_clipping: renderer.media().camera.frame.snapshot().rear_clipping_distance,
            zoom_lock: settings.zoom_lock,
            fog_start: settings.fog_start,
            prelit: color(e.env.prelit_color),
            dim_prelit: color(e.env.dim_prelit_color),
            cloud: color(e.env.color54),
            terrain_ambient: color(e.env.terrain_ambient_color),
            terrain_light: color(e.env.terrain_light_color),
            unit_ambient: color(e.env.unit_ambient_color),
            unit_light: color(e.env.unit_light_color),
            terrain_ambient_intensity: e.env.terrain_ambient_intensity,
            terrain_light_intensity: e.env.terrain_light_intensity,
            unit_ambient_intensity: e.env.unit_ambient_intensity,
            unit_light_intensity: e.env.unit_light_intensity,
            sun: e.sun,
        }
    }
}

impl Renderer {
    /// The lighting set-up `kind`, from the frame's inputs, made in the 3D scene's draw state and lights.
    pub fn apply_lighting(&mut self, kind: EeGfxLighting) {
        lighting(kind, &EeGfxLightingInputs::of(self), |op| match op {
            LightingOp::Fog(on) => self.scene_state_mut().fog_on = on,
            LightingOp::FogColor(color) => self.scene_state_mut().set_fog_color(color),
            LightingOp::FogRange(start, end) => self.scene_state_mut().set_fog_range(start, end),
            LightingOp::FogType(kind) => self.scene_state_mut().fog.kind = kind,
            LightingOp::AmbientColor(color) => self.scene_state_mut().set_ambient_color(color),
            LightingOp::AmbientIntensity(value) => self.scene_state_mut().set_ambient_intensity(value),
            LightingOp::RemoveLights => self.scene_lights_mut().clear(),
            LightingOp::Lighting(on) => self.scene_state_mut().lighting = on,
            LightingOp::LightColor(color) => self.game_scene_mut().light.set_color(color),
            LightingOp::LightIntensity(value) => self.game_scene_mut().light.set_intensity(value),
            LightingOp::LightDirection(direction) => self.game_scene_mut().light.set_direction(direction),
            LightingOp::AddLight => self.add_scene_light(),
            LightingOp::UpdateLight => self.update_scene_light(),
        });
    }

    /// The scene's fog (`SceneFog`'s changes): (start, end, colour), None when it is off (the orthographic view).
    pub fn scene_fog(&self) -> Option<(f32, f32, [f32; 3])> {
        let (mut on, mut range, mut color) = (false, (0.0, 0.0), [0.0; 3]);
        lighting(EeGfxLighting::SceneFog, &EeGfxLightingInputs::of(self), |op| match op {
            LightingOp::Fog(value) => on = value,
            LightingOp::FogRange(start, end) => range = (start, end),
            LightingOp::FogColor(value) => color = value,
            _ => {}
        });
        on.then_some((range.0, range.1, color))
    }
}

/// Hands the changes of a set-up to `change`, in their order.
pub fn lighting(kind: EeGfxLighting, i: &EeGfxLightingInputs, mut change: impl FnMut(LightingOp)) {
    use LightingOp as Op;
    let fade = i.light_fade;
    let white = EeGfxColor { red: 1.0, green: 1.0, blue: 1.0 };
    match kind {
        EeGfxLighting::SceneFog => {
            let c = EeGfxColor {
                red: i.fog_color.red * fade,
                green: i.fog_color.green * fade,
                blue: i.fog_color.blue * fade,
            };
            if !i.orthographic {
                change(Op::Fog(true));
                change(Op::FogColor(rgb(c)));
                let start = match i.fog_start {
                    Some(part) => i.rear_clipping * part,
                    None => i.rear_clipping - (FOG_BAND * i.zoom_lock + FOG_BASE),
                };
                change(Op::FogRange(start, i.rear_clipping));
                change(Op::FogType(1));
            } else {
                change(Op::Fog(false));
            }
        }
        EeGfxLighting::FogOff => change(Op::Fog(false)),
        EeGfxLighting::Off => {
            change(Op::AmbientIntensity(0.0));
            change(Op::RemoveLights);
            change(Op::Lighting(false));
        }
        EeGfxLighting::Prelit | EeGfxLighting::Cloud | EeGfxLighting::White => {
            let c = match kind {
                EeGfxLighting::Prelit => i.prelit,
                EeGfxLighting::Cloud => i.cloud,
                _ => white,
            };
            change(Op::AmbientColor(rgb(c)));
            change(Op::AmbientIntensity(fade));
            change(Op::RemoveLights);
            change(Op::Lighting(true));
        }
        EeGfxLighting::Terrain => {
            change(Op::RemoveLights);
            change(Op::Lighting(true));
            change(Op::AmbientColor(rgb(i.terrain_ambient)));
            change(Op::AmbientIntensity(i.terrain_ambient_intensity * fade));
            change(Op::LightColor(rgb(i.terrain_light)));
            change(Op::LightIntensity(i.terrain_light_intensity * fade));
            change(Op::LightDirection([i.sun.x, i.sun.y, i.sun.z]));
            change(Op::AddLight);
        }
        EeGfxLighting::MapObject | EeGfxLighting::Unit => {
            let map_object = kind == EeGfxLighting::MapObject;
            change(Op::RemoveLights);
            change(Op::Lighting(true));
            if i.unit_lighting {
                let mut direction = i.sun;
                let ambient = if map_object {
                    direction.z = i.sun.z * MAP_OBJECT_SUN_Z;
                    direction.normalize();
                    i.unit_ambient_intensity * (fade * MAP_OBJECT_AMBIENT)
                } else {
                    i.unit_ambient_intensity * fade
                };
                change(Op::AmbientColor(rgb(i.unit_ambient)));
                change(Op::AmbientIntensity(ambient));
                change(Op::LightColor(rgb(i.unit_light)));
                change(Op::LightIntensity(i.unit_light_intensity * fade));
                change(Op::LightDirection([direction.x, direction.y, direction.z]));
                change(Op::AddLight);
            } else {
                change(Op::AmbientColor(rgb(i.prelit)));
                change(Op::AmbientIntensity(if map_object { MAP_OBJECT_AMBIENT } else { fade }));
            }
        }
        EeGfxLighting::RestoreUnit | EeGfxLighting::DimUnit => {
            let dim = kind == EeGfxLighting::DimUnit;
            if i.unit_lighting {
                let (ambient, light) = if dim {
                    (i.unit_ambient_intensity * fade * 0.5, i.unit_light_intensity * fade * 0.5)
                } else {
                    (i.unit_ambient_intensity * fade, i.unit_light_intensity * fade)
                };
                change(Op::AmbientIntensity(ambient));
                change(Op::LightIntensity(light));
                change(Op::UpdateLight);
            } else {
                change(Op::AmbientColor(rgb(if dim { i.dim_prelit } else { i.prelit })));
                change(Op::AmbientIntensity(fade));
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::LightingOp as Op;
    use super::*;

    fn made(kind: EeGfxLighting, i: &EeGfxLightingInputs) -> Vec<LightingOp> {
        let mut ops = Vec::new();
        lighting(kind, i, |op| ops.push(op));
        ops
    }

    fn inputs() -> EeGfxLightingInputs {
        let c = |r: f32| EeGfxColor { red: r, green: r + 0.1, blue: r + 0.2 };
        EeGfxLightingInputs {
            light_fade: 0.5,
            fog_color: c(0.4),
            orthographic: false,
            unit_lighting: true,
            rear_clipping: 100.0,
            fog_start: None,
            zoom_lock: 2.0,
            prelit: c(0.1),
            dim_prelit: c(0.05),
            cloud: c(0.3),
            terrain_ambient: c(0.2),
            terrain_light: c(0.6),
            unit_ambient: c(0.25),
            unit_light: c(0.7),
            terrain_ambient_intensity: 0.8,
            terrain_light_intensity: 1.2,
            unit_ambient_intensity: 0.9,
            unit_light_intensity: 1.1,
            sun: GeVector { x: 0.0, y: 0.6, z: -0.08 },
        }
    }

    #[test]
    fn the_scene_fog_ends_at_the_rear_distance_unless_orthographic() {
        let mut i = inputs();
        assert_eq!(
            made(EeGfxLighting::SceneFog, &i),
            [
                Op::Fog(true),
                Op::FogColor([0.2, 0.5 * 0.5, 0.6 * 0.5]),
                Op::FogRange(100.0 - 12.0, 100.0),
                Op::FogType(1)
            ]
        );
        i.fog_start = Some(0.25);
        assert_eq!(made(EeGfxLighting::SceneFog, &i)[2], Op::FogRange(25.0, 100.0));
        i.orthographic = true;
        assert_eq!(made(EeGfxLighting::SceneFog, &i), [Op::Fog(false)]);
        assert_eq!(made(EeGfxLighting::FogOff, &i), [Op::Fog(false)]);
    }

    #[test]
    fn the_flat_set_ups_light_by_one_colour() {
        let i = inputs();
        assert_eq!(made(EeGfxLighting::Off, &i), [Op::AmbientIntensity(0.0), Op::RemoveLights, Op::Lighting(false)]);
        for (kind, colour) in [
            (EeGfxLighting::Prelit, i.prelit),
            (EeGfxLighting::Cloud, i.cloud),
            (EeGfxLighting::White, EeGfxColor { red: 1.0, green: 1.0, blue: 1.0 }),
        ] {
            assert_eq!(
                made(kind, &i),
                [Op::AmbientColor(rgb(colour)), Op::AmbientIntensity(0.5), Op::RemoveLights, Op::Lighting(true)]
            );
        }
    }

    #[test]
    fn the_terrain_and_units_add_the_sun() {
        let mut i = inputs();
        let sun = Op::LightDirection([0.0, 0.6, -0.08]);
        assert_eq!(
            made(EeGfxLighting::Terrain, &i),
            [
                Op::RemoveLights,
                Op::Lighting(true),
                Op::AmbientColor(rgb(i.terrain_ambient)),
                Op::AmbientIntensity(0.4),
                Op::LightColor(rgb(i.terrain_light)),
                Op::LightIntensity(0.6),
                sun,
                Op::AddLight
            ]
        );
        assert_eq!(
            made(EeGfxLighting::Unit, &i),
            [
                Op::RemoveLights,
                Op::Lighting(true),
                Op::AmbientColor(rgb(i.unit_ambient)),
                Op::AmbientIntensity(0.45),
                Op::LightColor(rgb(i.unit_light)),
                Op::LightIntensity(0.55),
                sun,
                Op::AddLight
            ]
        );
        // the map objects flatten the sun (z times 10, normalized) and dim the ambient light
        let o = made(EeGfxLighting::MapObject, &i);
        assert_eq!(o[3], Op::AmbientIntensity(0.9 * (0.5 * 0.6)));
        let Op::LightDirection([_, y, z]) = o[6] else { panic!("no direction: {o:?}") };
        assert!((y - 0.6).abs() < 1e-6 && (z + 0.8).abs() < 1e-6);
        // without unit lighting: the prelit colour, the map objects at 0.6, the units at the fade
        i.unit_lighting = false;
        for (kind, intensity) in [(EeGfxLighting::MapObject, 0.6), (EeGfxLighting::Unit, 0.5)] {
            assert_eq!(
                made(kind, &i),
                [
                    Op::RemoveLights,
                    Op::Lighting(true),
                    Op::AmbientColor(rgb(i.prelit)),
                    Op::AmbientIntensity(intensity)
                ]
            );
        }
    }

    #[test]
    fn restore_and_dim_update_the_light() {
        let mut i = inputs();
        for (kind, ambient, light) in [(EeGfxLighting::RestoreUnit, 0.45, 0.55), (EeGfxLighting::DimUnit, 0.225, 0.275)]
        {
            assert_eq!(made(kind, &i), [Op::AmbientIntensity(ambient), Op::LightIntensity(light), Op::UpdateLight]);
        }
        i.unit_lighting = false;
        for (kind, colour) in [(EeGfxLighting::RestoreUnit, i.prelit), (EeGfxLighting::DimUnit, i.dim_prelit)] {
            assert_eq!(made(kind, &i), [Op::AmbientColor(rgb(colour)), Op::AmbientIntensity(0.5)]);
        }
    }
}
