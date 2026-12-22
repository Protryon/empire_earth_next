//! What the 3D scene keeps between frames: its environment (the colours, the light fade, the fog and the sun), its
//! one light, the clocks its animations run on and the textures loaded once for it. The graphics thread reads and
//! steps all of it while it draws. The loading and UI threads only reset it, when a scene starts or ends. The
//! session's [`GameMedia`](crate::media::GameMedia) owns it, so a second session's scene shares nothing with it.
//!
//! Every lock here is a leaf: the closures only copy or edit fields. Do not call the renderer, the settings' writer
//! or the simulation from one.

use std::sync::atomic::{AtomicBool, Ordering};

use parking_lot::Mutex;

use ee_base::math::types::GeVector;

use crate::gfx::capture::SwayClock;
use crate::gfx::light::Light;
use crate::gfx::raster::{EeGfxModel, EeGfxTexture};
use crate::gfx::ro_terrain::EeGfxTerrainTextures;
use crate::gfx::scene::{self, EeGfxSceneFade};
use crate::renderer::lights::LIGHT_SLOTS;
use crate::renderer::textures::AnimatedTextureId;
use crate::renderer::Renderer;

/// The scene's environment. Fade, fog and sunlight are copied together for each lighting pass, before calling the
/// renderer.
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

/// The light and its slot in the renderer's scene lights ([`LIGHT_SLOTS`]: none).
struct SceneLight {
    light: Light,
    slot: u32,
}

/// One session's 3D scene (see the module's text).
pub struct GameScene {
    started: AtomicBool,
    environment: Mutex<SceneEnvironment>,
    clocks: Mutex<FrameClocks>,
    light: Mutex<SceneLight>,
    /// The effects' shared plane models: on the ground facing up (0x4e8df4), then standing facing -y (0x4e8df8, the
    /// 2D effects' quad).
    effect_planes: Mutex<[EeGfxModel; 2]>,
    /// The space maps' cliff textures, loaded once and handed to each terrain mesh.
    cliffs: Mutex<Vec<Option<AnimatedTextureId>>>,
    /// The area effects' textures, from the sky models' creation to their release.
    area: Mutex<Option<EeGfxTerrainTextures>>,
}

impl Default for GameScene {
    fn default() -> Self {
        Self {
            started: AtomicBool::new(false),
            environment: Mutex::default(),
            clocks: Mutex::default(),
            light: Mutex::new(SceneLight { light: Light::new(), slot: 0 }),
            effect_planes: Mutex::default(),
            cliffs: Mutex::default(),
            area: Mutex::default(),
        }
    }
}

impl GameScene {
    /// Whether a scene has started and not ended yet.
    pub fn started(&self) -> bool {
        self.started.load(Ordering::Relaxed)
    }

    pub fn set_started(&self, on: bool) {
        self.started.store(on, Ordering::Relaxed);
    }

    /// The light, the time-of-day colour, the fade and the letterbox as a new scene has them.
    pub fn reset(&self) {
        self.environment(SceneEnvironment::reset);
        self.light(|light| {
            light.attenuation0 = 1.0;
            light.attenuation1 = 0.0;
            light.attenuation2 = 0.0;
            light.style = 1;
        });
        self.clocks(|clocks| clocks.letterbox_zoom = 1.0);
    }

    pub fn environment<R>(&self, edit: impl FnOnce(&mut SceneEnvironment) -> R) -> R {
        edit(&mut self.environment.lock())
    }

    pub fn clocks<R>(&self, edit: impl FnOnce(&mut FrameClocks) -> R) -> R {
        edit(&mut self.clocks.lock())
    }

    pub fn grid_phase(&self) -> f32 {
        self.clocks.lock().grid_phase
    }

    pub fn light<R>(&self, edit: impl FnOnce(&mut Light) -> R) -> R {
        edit(&mut self.light.lock().light)
    }

    /// The light added to the renderer's scene lights, its slot kept.
    pub fn add_light(&self, renderer: &mut Renderer) {
        let mut held = self.light.lock();
        held.slot = renderer.scene_lights_mut().add(held.light.scene_light()).unwrap_or(LIGHT_SLOTS as u32);
    }

    /// The light's changes sent to the slot [`GameScene::add_light`] got.
    pub fn update_light(&self, renderer: &mut Renderer) {
        let held = self.light.lock();
        renderer.scene_lights_mut().update(held.slot, held.light.scene_light());
    }

    /// The effects' standing or ground plane model (none before they are created).
    pub fn effect_plane(&self, standing: bool) -> EeGfxModel {
        self.effect_planes.lock()[usize::from(standing)]
    }

    /// The plane model replaced; returns the last one.
    pub fn set_effect_plane(&self, standing: bool, model: EeGfxModel) -> EeGfxModel {
        std::mem::replace(&mut self.effect_planes.lock()[usize::from(standing)], model)
    }

    pub fn cliff_textures(&self) -> Vec<Option<AnimatedTextureId>> {
        self.cliffs.lock().clone()
    }

    /// The cliff textures, loaded by `load` when the scene has none yet.
    pub fn load_cliff_textures(&self, load: impl FnOnce() -> Vec<Option<AnimatedTextureId>>) {
        let mut cliffs = self.cliffs.lock();
        if cliffs.is_empty() {
            *cliffs = load();
        }
    }

    pub fn set_area_textures(&self, textures: Option<EeGfxTerrainTextures>) {
        *self.area.lock() = textures;
    }

    /// The ring texture of the area effects, which the ground circles and the grid runs use too.
    pub fn area_effect_texture(&self) -> EeGfxTexture {
        self.area.lock().map_or(EeGfxTexture::NONE, |textures| textures.area_effect)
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
        let first = GameScene::default();
        let second = GameScene::default();
        assert_eq!(first.clocks(|c| *c), FrameClocks::default());
        first.clocks(|c| {
            c.letterbox_zoom = 0.25;
            c.grid_phase = 0.5;
            c.scene_last = Some(40);
            c.frame = 7;
        });
        first.light(|l| l.attenuation1 = 2.0);
        first.reset();
        let clocks = first.clocks(|c| *c);
        assert_eq!((clocks.letterbox_zoom, clocks.grid_phase), (1.0, 0.5));
        assert_eq!((clocks.scene_last, clocks.frame), (Some(40), 7));
        assert_eq!(first.light(|l| (l.attenuation0, l.attenuation1, l.style)), (1.0, 0.0, 1));
        assert_eq!(second.clocks(|c| *c), FrameClocks::default());
        assert_eq!(second.light(|l| l.style), 0);
    }

    #[test]
    fn cliff_textures_load_once() {
        let scene = GameScene::default();
        scene.load_cliff_textures(|| vec![None; 2]);
        scene.load_cliff_textures(|| panic!("already loaded"));
        assert_eq!(scene.cliff_textures().len(), 2);
    }
}
