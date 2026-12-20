//! The game preferences' bodies (game core lane, round 11, lane B; were EEPreferences.cpp's `Load`, `Save`, the
//! game options' load and save, `SetLastGameOptions`, `IsNotKorean`, `EEApplyPortSettings`,
//! `EESetTextureResolution`, `EEInitializeDefaultSettings` and the settings' string callback): config.yaml's rows
//! (ee_game app settings.rs) over the C++ string members, each a one-statement case of EEGameLog.cpp's
//! `EECore11OpB` ([`super::EeGameCpp`]'s `Ep` ops).
//!
//! `EEGamePreferences` and `EEGameSettings` keep their members in place (the UI, the lobby and EEGlobals.cpp's
//! references read them): the plain ones are ee_game app settings.rs's `EeAppSettingsFields`, the base of
//! `EEGameSettings`; the strings (`UWideString`, `UString`) are reached by address. The full-screen line of `Load`
//! stays in C++ (the test profile's windowed overlay patches it: tools/build.py).
#![allow(clippy::not_unsafe_ptr_arg_deref, clippy::missing_safety_doc)]

use std::ffi::CStr;
use std::sync::atomic::{AtomicBool, Ordering};

use crate::app::game_options::EeAppOptionsFields;
use crate::app::settings::{
    self, EeAppSettingsFields, Records, Strings, EE_APP_SETTINGS_HOST_GAME_NAME, EE_APP_SETTINGS_LAST_AUTO_SAVE,
    EE_APP_SETTINGS_LAST_GAME_FILE, EE_APP_SETTINGS_LAST_QUICK_SAVE, EE_APP_SETTINGS_MAP_TYPE,
    EE_APP_SETTINGS_PLAYER_NAME, EE_APP_SETTINGS_SCENARIO_AI,
};
use crate::app::settings_ffi::PlatConfig;

use super::global_objects as gobj;
use super::wstr::{self, narrow, WStr};
use super::P;

/// `IDS_GAME_UNKNOWN` (ee/EEStringIDs.h).
const IDS_GAME_UNKNOWN: i64 = 30491;

/// The resources' and the system's Korean language id.
const KOREAN: i64 = 0x412;

/// A string member of the settings: its offset and whether it is a `UWideString` (else a `UString`).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Member {
    pub off: usize,
    pub wide: bool,
}

/// The string row `id`'s member (ee_game app settings.rs `EE_APP_SETTINGS_*`): the wide ones, else the narrow
/// last game or scenario file.
pub fn member(id: u32) -> Member {
    let wide = |off| Member { off, wide: true };
    match id {
        EE_APP_SETTINGS_PLAYER_NAME => wide(gobj::SET_PLAYER_NAME),
        EE_APP_SETTINGS_HOST_GAME_NAME => wide(gobj::SET_HOST_GAME_NAME),
        EE_APP_SETTINGS_LAST_QUICK_SAVE => wide(gobj::SET_LAST_QUICK_SAVE),
        EE_APP_SETTINGS_LAST_AUTO_SAVE => wide(gobj::SET_LAST_AUTO_SAVE),
        EE_APP_SETTINGS_MAP_TYPE => wide(gobj::SET_MAP_TYPE),
        EE_APP_SETTINGS_LAST_GAME_FILE => Member { off: gobj::SET_LAST_GAME_FILE, wide: false },
        EE_APP_SETTINGS_SCENARIO_AI => Member { off: gobj::SET_SCENARIO_AI, wide: false },
        _ => Member { off: gobj::SET_LAST_SCENARIO_FILE, wide: false },
    }
}

/// `gGamePreferences.mSettings.mScenarioAI`: the AI id a scenario's computer players play when the scenario names
/// none (`ai.scenario_engine`; empty: the classic).
pub fn scenario_ai() -> Vec<u8> {
    get_text(gobj::prefs() + gobj::PREFS_SETTINGS + gobj::SET_SCENARIO_AI, false)
}

/// A string member's text (a `UString` through its `UWideString` conversion, as the callback read it).
pub fn get_text(m: P, wide: bool) -> Vec<u8> {
    if wide {
        wstr::bytes(m)
    } else {
        narrow::bytes(m)
    }
}

fn ensure_string(m: P, wide: bool) {
    if wide {
        wstr::ensure(m);
    } else {
        narrow::ensure(m);
    }
}

/// A string member set to a text (no NUL inside: the text ends at the first; a `UString` through a `UWideString`
/// of the text, the same bytes).
pub fn set_text(m: P, wide: bool, text: &[u8]) {
    ensure_string(m, wide);
    if wide {
        wstr::assign(m, text)
    } else {
        narrow::assign(m, text)
    }
}

/// A string member copied from another of the same kind (a member the fixed globals left unconstructed gets its
/// record first: the simplified `EEGameSettings` has no string members for C++ to construct).
fn copy(m: P, wide: bool, from: P) {
    ensure_string(m, wide);
    if wide {
        wstr::assign_from(m, from)
    } else {
        narrow::assign_from(m, from)
    }
}

/// The settings' strings (`s`) and their defaults' (`d`: none when writing).
struct Members<'a> {
    s: P,
    d: Option<&'a Defaults>,
}

impl Strings for Members<'_> {
    fn get(&mut self, id: u32) -> Vec<u8> {
        let m = member(id);
        get_text(self.s + m.off, m.wide)
    }
    fn set(&mut self, id: u32, value: &[u8]) {
        let m = member(id);
        set_text(self.s + m.off, m.wide, value);
    }
    fn set_default(&mut self, id: u32) {
        let m = member(id);
        if let Some(d) = self.d {
            copy(self.s + m.off, m.wide, d.string(id));
        }
    }
}

/// `&EEGamePreferences::sDefaultSettings` (global_objects.rs).
#[cfg(not(test))]
pub(crate) fn default_settings_object() -> P {
    super::global_objects::default_settings()
}

/// The tests have no C++ objects: a call is a bug of the test.
#[cfg(test)]
pub(crate) fn default_settings_object() -> P {
    panic!("no C++ settings in the tests")
}

/// What `EEReadSettings` read of a default-constructed `EEGameSettings` (game core 24, fork E: was a C++ object
/// the host made and deleted): the plain members, the last game options' and the strings a missing row copies.
struct Defaults {
    settings: EeAppSettingsFields,
    options: EeAppOptionsFields,
    player_name: WStr,
    host_game_name: WStr,
    last_quick_save: WStr,
    last_auto_save: WStr,
    map_type: WStr,
    last_game_file: narrow::NStr,
    last_scenario_file: narrow::NStr,
}

impl Defaults {
    /// The string row `id`'s default (a C++ string's address; the rows [`member`] names).
    fn string(&self, id: u32) -> P {
        match id {
            EE_APP_SETTINGS_PLAYER_NAME => self.player_name.0,
            EE_APP_SETTINGS_HOST_GAME_NAME => self.host_game_name.0,
            EE_APP_SETTINGS_LAST_QUICK_SAVE => self.last_quick_save.0,
            EE_APP_SETTINGS_LAST_AUTO_SAVE => self.last_auto_save.0,
            EE_APP_SETTINGS_MAP_TYPE => self.map_type.0,
            EE_APP_SETTINGS_LAST_GAME_FILE => self.last_game_file.0,
            _ => self.last_scenario_file.0,
        }
    }

    fn records(&self) -> Records {
        Records { settings: self.settings, options: self.options }
    }
}

/// `EEDefaultSettings`: a default-constructed settings object (`EEGameSettings()`: the settings' defaults, the game
/// options' constructor defaults, empty strings) with the names from `sDefaultSettings` (the ones
/// `EEInitializeDefaultSettings` set) and the last game options' literals (not a copy of `sDefaultSettings`, whose
/// game options' assignment reads the world rules, not loaded yet).
fn default_settings(epochs: i32) -> Defaults {
    let mut d = Defaults {
        settings: EeAppSettingsFields::default(),
        options: super::options::constructed_fields(epochs),
        player_name: WStr::new(),
        host_game_name: WStr::new(),
        last_quick_save: WStr::new(),
        last_auto_save: WStr::new(),
        map_type: WStr::new(),
        last_game_file: narrow::NStr::new(),
        last_scenario_file: narrow::NStr::new(),
    };
    let defaults = default_settings_object();
    copy(d.player_name.0, true, defaults + gobj::SET_PLAYER_NAME);
    copy(d.host_game_name.0, true, defaults + gobj::SET_HOST_GAME_NAME);
    settings::last_options_default(&mut d.options, epochs);
    set_text(d.map_type.0, true, b"Continental");
    d
}

/// `EEReadSettings`: one part's rows (the settings, or the last game options) read from config.yaml.
fn read_settings(epochs: i32, game_options: bool) {
    let s = gobj::settings_addr();
    let d = default_settings(epochs);
    let mut records = gobj::config_records();
    settings::read(&mut PlatConfig, &mut Members { s, d: Some(&d) }, &mut records, &d.records(), game_options);
    gobj::commit_config(&records, game_options);
}

/// `EEWriteSettings`: one part's rows written -> the first failure, else 0.
fn write_settings(game_options: bool) -> i32 {
    let s = gobj::settings_addr();
    settings::write(&mut PlatConfig, &mut Members { s, d: None }, &gobj::config_records(), game_options)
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

/// `EESetTextureResolution`: the texture manager's pack (and the pack log's, `EE_TEXTURE_PACK_LOG`).
pub fn apply_texture_resolution(resolution: i32) {
    let (directory, shift, drop) = texture_pack(resolution);
    super::texture_manager::set_pack(directory.map_or(&[][..], CStr::to_bytes), shift, drop);
    ee_render::renderer::texture_pack_log::set_pack(&resolution_texture_pack(resolution));
}

/// The texture pack of a texture resolution (0, 2 or 4: [`texture_pack`]).
pub(crate) fn resolution_texture_pack(resolution: i32) -> ee_render::renderer::texture_files::TexturePack {
    let (directory, shift, drop) = texture_pack(resolution);
    let mut pack = ee_render::renderer::texture_files::TexturePack::default();
    pack.set(directory.map_or(&[][..], CStr::to_bytes), shift, drop);
    pack
}

/// The texture pack the settings' resolution asks for: the one a texture manager starts with.
pub(crate) fn settings_texture_pack() -> ee_render::renderer::texture_files::TexturePack {
    resolution_texture_pack(gobj::with_settings(|live| live.mTextureResolution))
}

/// A `textures\<name>` picture read outside the texture manager (the mouse pointer, the mini map's flare): the pack's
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
    crate::gamecpp::globals::set!(gCameraMaxZoom, s.mMaximumZoomOut as f32 / 100.0f32);
    sys::render_percent(graphics, s.mRenderResolution as _);
    sys::frame_limit(graphics, s.mFrameRateLimit);
    sys::brightness(graphics, s.mBrightness as f32 / 100.0f32);
    sys::render_stats(graphics);
    sys::master_volume(s.mMasterVolume as f32 / 100.0f32);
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
        effects.set_detail(settings.mEffectDetail as u32);
    }
    MUTE_IN_BACKGROUND.store(settings.mMuteInBackground, Ordering::Relaxed);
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
    let s = gobj::settings_addr();
    let defaults = default_settings_object();
    let epochs = sim_world.tech().epoch_count();
    read_settings(epochs, false);
    let korean = !is_not_korean();
    let d = gobj::default_fields();
    let (loaded, rewrite) = gobj::with_settings_mut(|loaded| {
        let rewrite = settings::after_load(loaded, &d, korean);
        (*loaded, rewrite)
    });
    publish_settings(&loaded, Some(effects));
    let changed = rewrite.then_some(loaded.mTextureResolution);
    if let Some(resolution) = changed {
        ee_base::plat_core::config::set_int(b"graphics", b"texture_resolution", resolution as i32);
    }
    let kept = [
        (gobj::SET_RASTERIZER_NAME, false),
        (gobj::SET_SIERRA_USER_ID, true),
        (gobj::SET_SIERRA_GAME_NAME, true),
        (gobj::SET_WON_NET_PASSWORD, false),
    ];
    for (off, wide) in kept {
        copy(s + off, wide, defaults + off);
    }
    // the game's own location is where it runs from (the data root), never a stored path: a play folder can move
    for (directory, to) in [(false, gobj::SET_INSTALLED_VOLUME), (true, gobj::SET_INSTALLED_DIRECTORY)] {
        let m = s + to;
        narrow::assign(m, ee_base::ustring::startup_path(directory).bytes());
        narrow::upper(m);
    }
    apply_port(&owner.graphics());
    apply_texture_resolution(gobj::with_settings(|live| live.mTextureResolution));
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
    if gobj::with_lobby_options(&sim_world.shared, |options| options.fields_mut().mLoadType) == 0 {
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

/// `EEInitializeDefaultSettings`: the default player, host and Sierra names the "unknown" string, the WON password "".
pub fn init_defaults() {
    let d = default_settings_object();
    for off in [gobj::SET_HOST_GAME_NAME, gobj::SET_PLAYER_NAME, gobj::SET_SIERRA_USER_ID, gobj::SET_SIERRA_GAME_NAME] {
        wstr::resource(d + off, IDS_GAME_UNKNOWN);
    }
    set_text(d + gobj::SET_WON_NET_PASSWORD, false, b"");
}

// The renderer's and the mixer's settings (ee_render gx, ee_audio mixer: their C ABI).
/// cbindgen:ignore
#[cfg(not(test))]
mod sys {

    pub fn render_percent(graphics: &ee_render::renderer::system::Graphics, percent: u32) {
        graphics.settings().set_render_percent(percent)
    }
    pub fn frame_limit(graphics: &ee_render::renderer::system::Graphics, frames_per_second: i32) {
        graphics.settings().set_frame_limit(i64::from(frames_per_second))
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
        ee_audio::mixer::real::SPIMSetMasterVolume(volume)
    }
    pub fn output_device(name: &str) {
        ee_audio::mixer::real::SPIMSetOutputDevice(name)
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
    use crate::app::settings::{EE_APP_SETTINGS_LAST_SCENARIO_FILE, EE_APP_SETTINGS_SCENARIO_AI};

    #[test]
    fn the_string_rows_name_their_members() {
        assert_eq!(member(EE_APP_SETTINGS_PLAYER_NAME), Member { off: gobj::SET_PLAYER_NAME, wide: true });
        assert_eq!(member(EE_APP_SETTINGS_MAP_TYPE), Member { off: gobj::SET_MAP_TYPE, wide: true });
        assert_eq!(member(EE_APP_SETTINGS_LAST_GAME_FILE), Member { off: gobj::SET_LAST_GAME_FILE, wide: false });
        assert_eq!(
            member(EE_APP_SETTINGS_LAST_SCENARIO_FILE),
            Member { off: gobj::SET_LAST_SCENARIO_FILE, wide: false }
        );
        assert!(member(EE_APP_SETTINGS_LAST_AUTO_SAVE).wide && member(EE_APP_SETTINGS_LAST_QUICK_SAVE).wide);
        assert!(member(EE_APP_SETTINGS_HOST_GAME_NAME).wide);
        assert_eq!(member(EE_APP_SETTINGS_SCENARIO_AI), Member { off: gobj::SET_SCENARIO_AI, wide: false });
    }

    #[test]
    fn the_texture_resolutions_pick_the_pack() {
        assert_eq!(texture_pack(2), (Some(c"textures-4x"), 2, 1));
        assert_eq!(texture_pack(4), (Some(c"textures-4x"), 2, 0));
        assert_eq!(texture_pack(0), (None, 0, 0));
        assert_eq!(texture_pack(3), (None, 0, 0));
    }
}
