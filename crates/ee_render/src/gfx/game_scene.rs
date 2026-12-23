//! What the 3D scene keeps between frames: its environment (the colours, the light fade, the fog and the sun), its
//! one light, the clocks its animations run on and the textures loaded once for it. The renderer owns it: the graphics
//! thread reads and steps it while it draws. The other threads ask for a change with a message to that thread
//! ([`SceneChange`]), which makes it at the start of its next frame.

use ee_base::math::types::GeVector;

use crate::gfx::capture::SwayClock;
use crate::gfx::light::Light;
use crate::gfx::raster::EeGfxTexture;
use crate::gfx::ro_terrain::EeGfxTerrainTextures;
use crate::gfx::scene::{self, EeGfxSceneFade};
use crate::renderer::textures::AnimatedTextureId;
use crate::renderer::Renderer;

/// The scene's environment.
pub struct SceneEnvironment {
    pub env: RenderEnv,
    pub fade: EeGfxSceneFade,
    pub ambient: [f32; 3],
    pub fog: [f32; 3],
    pub sun: GeVector,
}

/// The original's render environment fields, in its order.
pub struct RenderEnv {
    pub direction: [f32; 3],
    pub terrain_ambient_color: [f32; 3],
    pub terrain_light_color: [f32; 3],
    pub unit_ambient_color: [f32; 3],
    pub unit_light_color: [f32; 3],
    pub prelit_color: [f32; 3],
    pub dim_prelit_color: [f32; 3],
    pub color54: [f32; 3],
    pub unit_ambient_intensity: f32,
    pub unit_light_intensity: f32,
    pub terrain_ambient_intensity: f32,
    pub terrain_light_intensity: f32,
    pub sea_level: f32,
    pub time_of_day: f32,
    pub water_phase: f32,
    pub cloud_offset: f32,
    pub wind_speed: f32,
    pub camera_yaw: f32,
    pub show_hidden_units: i32,
    pub b8c: bool,
    pub time_of_day_changed: bool,
}

const WHITE: [f32; 3] = [1.0, 1.0, 1.0];

impl Default for SceneEnvironment {
    fn default() -> Self {
        Self {
            fade: EeGfxSceneFade::default(),
            ambient: WHITE,
            fog: WHITE,
            sun: GeVector::default(),
            env: RenderEnv {
                direction: [0.0; 3],
                terrain_ambient_color: WHITE,
                terrain_light_color: WHITE,
                unit_ambient_color: WHITE,
                unit_light_color: WHITE,
                prelit_color: WHITE,
                dim_prelit_color: WHITE,
                color54: WHITE,
                unit_ambient_intensity: 0.0,
                unit_light_intensity: 0.0,
                terrain_ambient_intensity: 0.0,
                terrain_light_intensity: 0.0,
                sea_level: 0.0,
                time_of_day: 0.0,
                water_phase: 0.0,
                cloud_offset: 0.0,
                wind_speed: 1.25e-6,
                camera_yaw: 0.0,
                show_hidden_units: 1,
                b8c: false,
                time_of_day_changed: true,
            },
        }
    }
}

impl SceneEnvironment {
    fn reset(&mut self) {
        self.env.time_of_day = -100.0;
        self.ambient = [0.663, 0.784, 1.0];
        scene::reset(&mut self.fade);
    }
}

/// The clocks the scene's animations run on. The times are the game clock's milliseconds.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct FrameClocks {
    /// The scroll of the grid's and the area rings' texture, in [0, 1).
    pub grid_phase: f32,
    /// 1: the full view, 0: closed down to the letterbox's band.
    pub letterbox_zoom: f32,
    pub sway: SwayClock,
    /// The last frame that stepped the clocks and the last that moved the water (none before the first).
    pub scene_last: Option<u32>,
    pub terrain_last: Option<u32>,
    /// When the music's intensity was last chosen from the fighting in view.
    pub music_last: u32,
    /// The frame's number, for the animations drawn by it.
    pub frame: u32,
}

impl Default for FrameClocks {
    fn default() -> Self {
        Self {
            grid_phase: 0.0,
            letterbox_zoom: 1.0,
            sway: SwayClock::default(),
            scene_last: None,
            terrain_last: None,
            music_last: 0,
            frame: 0,
        }
    }
}

/// A change to the scene asked for outside a frame.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum SceneChange {
    /// A new scene starts ([`GameScene::reset`]).
    Reset,
    /// The light fades to black (`down`) or back over a number of frames.
    LightFade { down: bool, frames: u32 },
    /// The view opens (`out`) or closes to the letterbox's band over a number of frames (at once for 0).
    Letterbox { out: bool, frames: u32 },
}

/// The renderer's 3D scene (see the module's text).
pub struct GameScene {
    pub environment: SceneEnvironment,
    pub clocks: FrameClocks,
    pub light: Light,
    /// The light's slot in the renderer's scene lights: none before it is added, or when they were all in use.
    light_slot: Option<u32>,
    /// The space maps' cliff textures, loaded once and handed to each terrain mesh.
    cliffs: Vec<Option<AnimatedTextureId>>,
    /// The area effects' textures, from the sky models' creation to their release.
    pub area_textures: Option<EeGfxTerrainTextures>,
}

impl Default for GameScene {
    fn default() -> Self {
        Self {
            environment: SceneEnvironment::default(),
            clocks: FrameClocks::default(),
            light: Light::new(),
            light_slot: None,
            cliffs: Vec::new(),
            area_textures: None,
        }
    }
}

impl GameScene {
    /// The light, the time-of-day colour, the fade and the letterbox as a new scene has them.
    pub fn reset(&mut self) {
        self.environment.reset();
        self.light.attenuation0 = 1.0;
        self.light.attenuation1 = 0.0;
        self.light.attenuation2 = 0.0;
        self.light.style = 1;
        self.clocks.letterbox_zoom = 1.0;
    }

    pub fn change(&mut self, change: SceneChange) {
        match change {
            SceneChange::Reset => self.reset(),
            SceneChange::LightFade { down, frames } => scene::start_fade(&mut self.environment.fade, down, frames),
            SceneChange::Letterbox { out, frames } => {
                scene::start_letterbox(&mut self.environment.fade, out, frames, self.clocks.letterbox_zoom)
            }
        }
    }

    /// The space maps' cliff textures, loaded by `load` when the scene has none yet.
    pub fn cliff_textures(
        &mut self,
        load: impl FnOnce() -> Vec<Option<AnimatedTextureId>>,
    ) -> &[Option<AnimatedTextureId>] {
        if self.cliffs.is_empty() {
            self.cliffs = load();
        }
        &self.cliffs
    }

    /// The ring texture of the area effects, which the ground circles and the grid runs use too.
    pub fn area_effect_texture(&self) -> EeGfxTexture {
        self.area_textures.map_or(EeGfxTexture::NONE, |textures| textures.area_effect)
    }
}

impl Renderer {
    /// The scene's light added to the scene lights, its slot kept.
    pub fn add_scene_light(&mut self) {
        let light = self.game_scene().light.scene_light();
        self.game_scene_mut().light_slot = self.scene_lights_mut().add(light);
    }

    /// The scene light's changes sent to the slot [`Renderer::add_scene_light`] got.
    pub fn update_scene_light(&mut self) {
        let scene = self.game_scene();
        let (slot, light) = (scene.light_slot, scene.light.scene_light());
        if let Some(slot) = slot {
            self.scene_lights_mut().update(slot, light);
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::mem::{offset_of, size_of};

    #[test]
    fn resetting_scene_restarts_lighting_but_preserves_the_bar_clear_flag() {
        let mut state = SceneEnvironment::default();
        assert_eq!(state.ambient, WHITE);
        assert_eq!(state.fog, WHITE);
        scene::start_fade(&mut state.fade, true, 4);
        scene::step(&mut state.fade, 2.0, 1.0);
        assert_eq!(state.fade.light_fade, 0.5);
        state.fade.bars_cleared = true;
        state.reset();
        assert!(state.fade.bars_cleared);
        assert_eq!(state.fade.light_fade, 1.0);
        assert_eq!(state.ambient, [0.663, 0.784, 1.0]);
        assert_eq!(state.env.time_of_day, -100.0);
    }

    #[test]
    fn the_environment_mirrors_the_render_environment() {
        // ee/EERenderLists.h's offsets (the 32-bit long of the Windows build; LP64 moves the tail by four)
        assert_eq!(offset_of!(RenderEnv, terrain_ambient_color), 0x0c);
        assert_eq!(offset_of!(RenderEnv, color54), 0x54);
        assert_eq!(offset_of!(RenderEnv, unit_ambient_intensity), 0x60);
        assert_eq!(offset_of!(RenderEnv, camera_yaw), 0x84);
        assert_eq!(offset_of!(RenderEnv, show_hidden_units), 0x88);
        assert_eq!(offset_of!(RenderEnv, time_of_day_changed), 0x89 + size_of::<i32>());
    }

    #[test]
    fn a_new_scene_keeps_the_running_clocks_and_opens_the_view() {
        let mut scene = GameScene::default();
        scene.clocks =
            FrameClocks { letterbox_zoom: 0.25, grid_phase: 0.5, scene_last: Some(40), frame: 7, ..scene.clocks };
        scene.light.attenuation1 = 2.0;
        scene.change(SceneChange::Reset);
        let clocks = scene.clocks;
        assert_eq!((clocks.letterbox_zoom, clocks.grid_phase), (1.0, 0.5));
        assert_eq!((clocks.scene_last, clocks.frame), (Some(40), 7));
        assert_eq!((scene.light.attenuation0, scene.light.attenuation1, scene.light.style), (1.0, 0.0, 1));
    }

    #[test]
    fn the_changes_start_the_fades_a_reset_ends() {
        let mut scene = GameScene::default();
        scene.change(SceneChange::LightFade { down: true, frames: 4 });
        scene.change(SceneChange::Letterbox { out: false, frames: 4 });
        let (mut fade, zoom) = (EeGfxSceneFade::default(), scene.clocks.letterbox_zoom);
        scene::start_fade(&mut fade, true, 4);
        scene::start_letterbox(&mut fade, false, 4, zoom);
        assert_eq!(scene.environment.fade, fade);
        scene.change(SceneChange::Reset);
        assert_ne!(scene.environment.fade, fade);
    }

    #[test]
    fn cliff_textures_load_once() {
        let mut scene = GameScene::default();
        scene.cliff_textures(|| vec![None; 2]);
        assert_eq!(scene.cliff_textures(|| panic!("already loaded")).len(), 2);
    }

    #[test]
    fn the_light_is_updated_in_its_own_slot() {
        let mut renderer = Renderer::default();
        renderer.game_scene_mut().light.style = 1;
        renderer.update_scene_light();
        assert_eq!(renderer.scene_lights().in_use().count(), 0);
        renderer.add_scene_light();
        renderer.game_scene_mut().light.set_direction([0.0, 0.0, -1.0]);
        renderer.update_scene_light();
        let lights: Vec<_> = renderer.scene_lights().in_use().copied().collect();
        assert_eq!(lights, [renderer.game_scene().light.scene_light()]);
    }
}
