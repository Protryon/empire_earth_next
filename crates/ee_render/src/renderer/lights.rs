//! The 3D scene's one light, the sun: its colour, intensity and direction as the lighting set-ups
//! (`scene::lighting`) leave them, and what the model and terrain passes read of it.

use crate::renderer::models::ModelLight;
use crate::renderer::terrain::DirectionalLight;
use ee_base::math::types::GeVector;

/// The scene's light. It is off until a set-up adds it, and off again when one clears the scene's lights.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct SceneLight {
    /// The draws are lit by it now.
    pub on: bool,
    /// The colour as set, each channel within 0..1.
    color: [f32; 3],
    intensity: f32,
    /// The colour times the intensity: what it lights with.
    diffuse: [f32; 3],
    /// The direction towards it.
    to_light: [f32; 3],
}

impl Default for SceneLight {
    /// White, of intensity 1, off.
    fn default() -> Self {
        SceneLight { on: false, color: [1.0; 3], intensity: 1.0, diffuse: [1.0; 3], to_light: [0.0; 3] }
    }
}

impl SceneLight {
    /// The colour clamped; what it lights with from the colour as given.
    pub fn set_color(&mut self, color: [f32; 3]) {
        self.color = color.map(|c| c.clamp(0.0, 1.0));
        self.diffuse = color.map(|c| c * self.intensity);
    }

    pub fn set_intensity(&mut self, intensity: f32) {
        self.intensity = intensity;
        self.diffuse = self.color.map(|c| c * intensity);
    }

    /// `direction`: where it shines to. Kept reversed and normalized.
    pub fn set_direction(&mut self, direction: [f32; 3]) {
        let mut v = GeVector { x: -direction[0], y: -direction[1], z: -direction[2] };
        v.normalize();
        self.to_light = [v.x, v.y, v.z];
    }

    /// The light when it is on and not black.
    pub fn shining(&self) -> Option<DirectionalLight> {
        (self.on && self.diffuse != [0.0; 3])
            .then_some(DirectionalLight { diffuse: self.diffuse, to_light: self.to_light })
    }

    /// The model pass's lights.
    pub fn model_lights(&self) -> Vec<ModelLight> {
        let light = |DirectionalLight { diffuse, to_light }| ModelLight { diffuse, specular: [0.0; 3], to_light };
        self.shining().map(light).into_iter().collect()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_colour_is_clamped_but_what_it_lights_with_is_not() {
        let mut l = SceneLight::default();
        l.set_intensity(0.5);
        l.set_color([2.0, -1.0, 0.25]);
        assert_eq!((l.color, l.diffuse), ([1.0, 0.0, 0.25], [1.0, -0.5, 0.125]));
        l.set_intensity(2.0);
        assert_eq!(l.diffuse, [2.0, 0.0, 0.5]);
    }

    #[test]
    fn the_direction_is_reversed_and_normalized() {
        let mut l = SceneLight::default();
        l.set_direction([0.0, 3.0, 4.0]);
        assert_eq!(l.to_light, [-0.0, -0.6, -0.8]);
        l.set_direction([0.0, 0.00001, 0.0]);
        assert_eq!(l.to_light, [0.0; 3]);
    }

    #[test]
    fn only_a_light_that_is_on_and_not_black_shines() {
        let mut l = SceneLight::default();
        l.set_direction([0.0, 0.0, -1.0]);
        assert_eq!((l.shining(), l.model_lights()), (None, vec![]));
        l.on = true;
        let to_light = [-0.0, -0.0, 1.0];
        assert_eq!(l.shining(), Some(DirectionalLight { diffuse: [1.0; 3], to_light }));
        assert_eq!(l.model_lights(), [ModelLight { diffuse: [1.0; 3], specular: [0.0; 3], to_light }]);
        l.set_intensity(0.0);
        assert_eq!(l.shining(), None);
    }
}
