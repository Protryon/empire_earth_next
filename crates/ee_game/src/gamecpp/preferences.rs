//! The game's preferences: loading them from config.yaml and saving them (the rows are in app/settings.rs), what the
//! settings change outside them (the renderer, the mixer, the texture packs), and keeping the last game's options.

use std::ffi::CStr;
use std::sync::atomic::{AtomicBool, Ordering};

use crate::app::settings::{self, EeAppSettingsFields, Records, SettingsTexts};
use crate::app::settings_ffi::PlatConfig;

use super::global_objects as gobj;
use super::wstr;

/// The resources' and the system's Korean language id.
const KOREAN: i64 = 0x412;

/// `gGamePreferences.settings.scenario_ai`: the AI id a scenario's computer players play when the scenario names
/// none (`ai.scenario_engine`; empty: the classic).
pub fn scenario_ai() -> Vec<u8> {
    gobj::settings_text(|texts| &texts.scenario_ai)
}

/// What a missing row is set to: the settings' defaults, the names of a player and a game nobody has named yet, and
/// the last game options' literals.
fn default_records(epochs: i32) -> Records {
    let unknown = wstr::resource_text(i64::from(ee_base::string_ids::IDS_GAME_UNKNOWN)).unwrap_or_default();
    let mut options = super::options::constructed_fields(epochs);
    settings::last_options_default(&mut options, epochs);
    Records {
        settings: EeAppSettingsFields::default(),
        texts: SettingsTexts { player_name: unknown.clone(), host_game_name: unknown, ..Default::default() },
        options,
        map_type: b"Continental".to_vec(),
    }
}

/// `EEReadSettings`: one part's rows (the settings, or the last game options) read from config.yaml.
fn read_settings(epochs: i32, game_options: bool) {
    let mut records = gobj::config_records();
    settings::read(&mut PlatConfig, &mut records, &default_records(epochs), game_options);
    gobj::commit_config(records, game_options);
}

/// `EEWriteSettings`: one part's rows written -> the first failure, else 0.
fn write_settings(game_options: bool) -> i32 {
    settings::write(&mut PlatConfig, &gobj::config_records(), game_options)
}

/// `IsNotKorean`: neither the game resources' language nor the system's is Korean.
pub fn is_not_korean() -> bool {
    // gResource->GetLanguage(): the strings' language, else the system's (lle/UResourceFile.h)
    let os = i64::from(ee_base::util::system::os_language());
    let strings = i64::from(ee_base::util::strings::resource_strings_language());
    let resources = if strings != 0 { strings } else { os & 0xffff };
    !(resources == KOREAN || os == KOREAN)
}

/// The texture packs (`EESetTextureResolution`; docs/DATA_FORMATS.md "Texture packs"): resolution 2 draws
/// Data/Textures-4x at half size (one more MIP level dropped), 4 at full size, anything else the original textures.
pub fn texture_pack(resolution: i32) -> (Option<&'static CStr>, i32, i32) {
    match resolution {
        2 => (Some(c"textures-4x"), 2, 1),
        4 => (Some(c"textures-4x"), 2, 0),
        _ => (None, 0, 0),
    }
}

/// `EESetTextureResolution`: the pack's log (`EE_TEXTURE_PACK_LOG`) told of the resolution in force. The loads read the
/// settings' ([`settings_texture_pack`]).
pub fn log_texture_resolution(resolution: i32) {
    ee_render::renderer::texture_pack_log::set_pack(&resolution_texture_pack(resolution));
}

/// The texture pack of a texture resolution (0, 2 or 4: [`texture_pack`]).
pub(crate) fn resolution_texture_pack(resolution: i32) -> ee_render::renderer::texture_files::TexturePack {
    let (directory, shift, drop) = texture_pack(resolution);
    let kept = Some(&crate::mods::active().pictures).filter(|pictures| !pictures.is_empty());
    let mut pack = ee_render::renderer::texture_files::TexturePack { kept, ..Default::default() };
    pack.set(directory.map_or(&[][..], CStr::to_bytes), shift, drop);
    pack
}

/// The texture pack the settings' resolution asks for: every load's.
pub(crate) fn settings_texture_pack() -> ee_render::renderer::texture_files::TexturePack {
    resolution_texture_pack(gobj::with_settings(|live| live.texture_resolution))
}

/// A `textures\<name>` picture read outside the texture library (the mouse pointer, the mini map's flare): the pack's
/// file (`textures-4x\<name>`, exactly that name on the data path) while the settings' pack is on and has it. None
/// otherwise: the caller reads the original. The picture's logical size is the original's (docs/DATA_FORMATS.md
/// "Texture packs"): a caller that measures it must measure in logical pixels, not the file's.
#[cfg(not(test))]
pub(crate) fn pack_texture_png(name: &str) -> Option<ee_base::png::PngTexture> {
    let packed = settings_texture_pack().enabled_pack_name(name.as_bytes())?;
    let packed = std::str::from_utf8(&packed).ok()?;
    let packed = packed.strip_suffix(".png").or_else(|| packed.strip_suffix(".PNG")).unwrap_or(packed);
    let path = super::startup::data_path();
    ee_render::openformats::find::find_texture_in_path(path.as_deref(), packed.as_bytes()).ok()
}

/// `EEApplyPortSettings`: the port's settings to the camera, the renderer and the mixer.
pub(crate) fn apply_port(graphics: &ee_render::renderer::system::Graphics) {
    let s = gobj::settings_snapshot();
    graphics.media().camera.set_max_zoom(s.maximum_zoom_out as f32 / 100.0f32);
    sys::render_percent(graphics, s.render_resolution as _);
    sys::frame_limit(graphics, s.frame_rate_limit);
    sys::brightness(graphics, s.brightness as f32 / 100.0f32);
    sys::render_stats(graphics);
    sys::master_volume(s.master_volume as f32 / 100.0f32);
    sys::output_device(&settings::audio_device_name(&s));
}

/// Focus callbacks may run while the settings form is being edited. Only
/// apply the persisted value or the value committed by the settings host.
static MUTE_IN_BACKGROUND: AtomicBool = AtomicBool::new(true);

pub(crate) fn publish_settings(
    settings: &EeAppSettingsFields,
    effects: Option<&ee_sim::world::graphic_effects::GraphicEffects>,
) {
    if let Some(effects) = effects {
        effects.set_detail(settings.effect_detail as u32);
    }
    MUTE_IN_BACKGROUND.store(settings.mute_in_background, Ordering::Relaxed);
}

pub(crate) fn mute_in_background() -> bool {
    MUTE_IN_BACKGROUND.load(Ordering::Relaxed)
}

/// `EEGamePreferences::Load` but its full-screen line: every setting read from config.yaml (the default written
/// for each missing value; no blood in Korean), the settings that are not stored, the port's switches, then the
/// game options -> their result.
pub fn load_g_prefs(
    owner: &crate::sim_world::WorldCell,
    effects: &ee_sim::world::graphic_effects::GraphicEffects,
    sim_world: &ee_sim::World,
) -> i32 {
    let epochs = sim_world.tech().epoch_count();
    read_settings(epochs, false);
    let korean = !is_not_korean();
    let d = EeAppSettingsFields::default();
    let (loaded, rewrite) = gobj::with_settings_mut(|loaded| {
        let rewrite = settings::after_load(loaded, &d, korean);
        (*loaded, rewrite)
    });
    publish_settings(&loaded, Some(effects));
    let changed = rewrite.then_some(loaded.texture_resolution);
    if let Some(resolution) = changed {
        ee_base::plat_core::config::set_int(b"graphics", b"texture_resolution", resolution as i32);
    }
    apply_port(&owner.graphics());
    log_texture_resolution(gobj::with_settings(|live| live.texture_resolution));
    read_settings(epochs, true);
    0
}

/// Save settings and game options even if the first pass fails. Return the first failure.
pub fn save_g_prefs() -> i32 {
    let result = write_settings(false);
    let options = write_settings(true);
    if result != 0 {
        result
    } else {
        options
    }
}

/// Keep a new random-map game's options (load type 0) as the last ones, then save.
pub fn set_last_lobby_options(sim_world: &ee_sim::World) {
    if gobj::with_lobby_options(&sim_world.shared, |options| options.fields_mut().load_type) == 0 {
        let last = gobj::settings_addr() + gobj::SET_OPTIONS;
        super::options::assign(
            super::records::user_interface().owner,
            last,
            super::records::lobby_options_ptr(&sim_world.shared),
            sim_world,
        );
    }
    save_g_prefs();
}

// The renderer's and the mixer's settings.
/// cbindgen:ignore
#[cfg(not(test))]
mod sys {

    pub fn render_percent(graphics: &ee_render::renderer::system::Graphics, percent: u32) {
        graphics.settings().set_render_percent(percent)
    }
    pub fn frame_limit(graphics: &ee_render::renderer::system::Graphics, frames_per_second: i32) {
        graphics.settings().set_frame_limit(ee_render::renderer::settings::FrameLimit::from_setting(frames_per_second))
    }
    pub fn brightness(graphics: &ee_render::renderer::system::Graphics, gamma: f32) {
        graphics.settings().set_brightness(gamma)
    }
    /// `EE_RENDER_STATS=<n>`: the renderer's stats line every n frames.
    pub fn render_stats(graphics: &ee_render::renderer::system::Graphics) {
        let every = std::env::var("EE_RENDER_STATS").ok().and_then(|v| v.trim().parse().ok()).unwrap_or(0);
        graphics.settings().set_stats_every(every);
    }
    pub fn master_volume(volume: f32) {
        ee_audio::sound::engine::set_output_volume(volume)
    }
    pub fn output_device(name: &str) {
        ee_audio::sound::engine::set_output_device(name)
    }
}

/// The tests set nothing outside Rust: a call is a bug of the test.
#[cfg(test)]
mod sys {

    pub fn render_percent(_: &ee_render::renderer::system::Graphics, _: u32) {
        panic!("no renderer in the tests")
    }
    pub fn frame_limit(_: &ee_render::renderer::system::Graphics, _: i32) {
        panic!("no renderer in the tests")
    }
    pub fn brightness(_: &ee_render::renderer::system::Graphics, _: f32) {
        panic!("no renderer in the tests")
    }
    pub fn render_stats(_: &ee_render::renderer::system::Graphics) {
        panic!("no renderer in the tests")
    }
    pub fn master_volume(_: f32) {
        panic!("no mixer in the tests")
    }
    pub fn output_device(_: &str) {
        panic!("no mixer in the tests")
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_texture_resolutions_pick_the_pack() {
        assert_eq!(texture_pack(2), (Some(c"textures-4x"), 2, 1));
        assert_eq!(texture_pack(4), (Some(c"textures-4x"), 2, 0));
        assert_eq!(texture_pack(0), (None, 0, 0));
        assert_eq!(texture_pack(3), (None, 0, 0));
    }
}
