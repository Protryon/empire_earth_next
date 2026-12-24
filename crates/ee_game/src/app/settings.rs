//! The game settings (`EEGameSettings`, `EEGamePreferences`; ee/EEGamePreferences.h, EEPreferences.cpp): the plain
//! members as [`EeAppSettingsFields`], their defaults (the constructor), and config.yaml's rows: each setting's block,
//! key, kind and member, read with its default written back for a missing or out-of-range value, written in the rows'
//! order (the file's order: docs/DATA_FORMATS.md "config.yaml"). The last game's options are rows over the options'
//! record (game_options.rs). `Load`'s settings that are not stored and its port switches are [`after_load`].
//!
//! The file is ee_base's (`PlatConfig*`, through [`Config`]). The settings that are texts are [`SettingsTexts`].

use crate::app::game_options::EeAppOptionsFields;
use ee_base::ustring::until_nul;
use ee_render::frame::fill::HiddenUnits;
use std::os::raw::c_char;

/// `EEGameSettings`' plain members (without the game options and the strings), in the class's order.
#[repr(C)]
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct EeAppSettingsFields {
    pub mouse_sensitivity: f32,
    pub side_scroll_speed: f32,
    pub grab_scroll_speed: f32,
    pub sound_volume: f32,
    pub music_volume: f32,
    pub max_number_of_sounds: f32,
    pub unit_scale_factor: f32,
    pub zoom_lock: f32,
    pub zoom_style: i32,
    pub l53c: i32,
    pub l540: i32,
    pub screen_mode: i32,
    pub button_mip_levels_to_drop: i32,
    pub l54c: i32,
    pub l550: i32,
    pub l554: i32,
    pub l558: i32,
    pub l55c: i32,
    pub l560: i32,
    /// `gDifficultyLevel`
    pub computer_player_difficulty_level: i32,
    pub game_bit_depth: i32,
    pub game_window_height: u32,
    pub game_window_width: u32,
    pub ct_send_interval_step_up: i32,
    pub ct_send_interval_step_down: i32,
    pub max_pts_per_second: i32,
    pub min_pts_per_second: i32,
    pub max_ct_send_interval: i32,
    pub mip_levels_to_drop: i32,
    pub model_detail: i32,
    pub effect_detail: i32,
    pub network_adapter: i32,
    pub pt_rate_tuning_threshold: u32,
    pub screen_id: i32,
    pub starting_keyboard_layout: i32,
    pub terrain_mip_levels_to_drop: i32,
    pub texture_bit_depth: i32,
    pub number_of_auto_saves: u32,
    pub auto_save_in_milliseconds: u32,
    pub last_open_post_game_stats_page: i32,
    pub l5b8: i32,
    /// how buildings that hide units are drawn
    pub hidden_units: HiddenUnits,
    pub b5c0: bool,
    /// `gZoomEnabled`
    pub zoom_enabled: bool,
    pub b5c2: bool,
    pub animation_smoothing: bool,
    pub b5c4: bool,
    pub b5c5: bool,
    pub b5c6: bool,
    pub display_clouds: bool,
    pub display_shadows: bool,
    pub display_battlefield_ambients: bool,
    pub b5ca: bool,
    pub b5cb: bool,
    pub b5cc: bool,
    pub enable_animal_herds: bool,
    pub trilinear_filter: bool,
    /// the start screen shows when set
    pub full_screen: bool,
    pub reverb_enabled: bool,
    pub wait_for_vsync: bool,
    pub ambient_sounds: bool,
    pub show_blood: bool,
    pub music_enabled: bool,
    pub right_hand_mouse_orientation: bool,
    pub unit_lighting: bool,
    pub use_area_effect_overlays: bool,
    pub use_candidate_window: bool,
    pub display_weather_effects: bool,
    pub debug_oos_handling: bool,
    pub take_jpg_screenshots: bool,
    pub anti_aliasing: bool,
    pub take_end_game_screenshots: bool,
    pub show_auto_waypoints: bool,
    /// port: 0 (the original textures), 2 or 4 (Data/Textures-4x)
    pub texture_resolution: i32,
    /// port: percent, 0 Auto
    pub ui_scale: i32,
    /// port: percent of the display's pixels (50..100)
    pub render_resolution: i32,
    /// port: 0 full screen (borderless), 1 windowed
    pub window_mode: i32,
    /// port: 0 v-sync, -1 unlimited, else frames a second
    pub frame_rate_limit: i32,
    /// port: 0 bilinear, 1 trilinear, 2 anisotropic
    pub texture_filtering: i32,
    /// port: percent (100 unchanged)
    pub brightness: i32,
    /// port: percent
    pub master_volume: i32,
    pub mute_in_background: bool,
    /// port: percent of the original's farthest zoom (100..300)
    pub maximum_zoom_out: i32,
    /// port: 1 writes Logs/game-*.log
    pub game_log: i32,
    /// port: the audio device's name (empty: the system's default)
    pub audio_device: [c_char; 128],
    /// port: explicit windowed client width in pixels (config.yaml `display: window_width`; 0 = auto 80% of display)
    pub window_width: i32,
    /// port: explicit windowed client height in pixels (config.yaml `display: window_height`; 0 = auto 80% of display)
    pub window_height: i32,
}

impl Default for EeAppSettingsFields {
    /// `EEGameSettings()`'s values (0x1324f8)
    fn default() -> Self {
        EeAppSettingsFields {
            mouse_sensitivity: 0.3125,
            side_scroll_speed: 2.0,
            grab_scroll_speed: 0.2,
            sound_volume: 1.0,
            music_volume: 0.65,
            max_number_of_sounds: 1.0,
            unit_scale_factor: 1.0,
            zoom_lock: 1.0,
            zoom_style: 0,
            l53c: 15020,
            l540: 0,
            screen_mode: 1,
            button_mip_levels_to_drop: 0,
            l54c: 0,
            l550: 0,
            l554: 0,
            l558: 0,
            l55c: 0,
            l560: 0,
            computer_player_difficulty_level: 1,
            game_bit_depth: 16,
            game_window_height: 600,
            game_window_width: 800,
            ct_send_interval_step_up: 125,
            ct_send_interval_step_down: 10,
            max_pts_per_second: 125,
            min_pts_per_second: 15,
            max_ct_send_interval: 2250,
            mip_levels_to_drop: 0,
            model_detail: 2,
            effect_detail: 2,
            network_adapter: 0,
            pt_rate_tuning_threshold: 30,
            screen_id: 0,
            starting_keyboard_layout: 0,
            terrain_mip_levels_to_drop: 0,
            texture_bit_depth: 16,
            number_of_auto_saves: 10,
            auto_save_in_milliseconds: 600000,
            last_open_post_game_stats_page: 1,
            l5b8: 0,
            hidden_units: HiddenUnits::Normal,
            b5c0: true,
            zoom_enabled: true,
            b5c2: true,
            animation_smoothing: true,
            b5c4: false,
            b5c5: true,
            b5c6: false,
            display_clouds: true,
            display_shadows: true,
            display_battlefield_ambients: true,
            b5ca: true,
            b5cb: true,
            b5cc: true,
            enable_animal_herds: true,
            trilinear_filter: true,
            // TEST ONLY: the test profile's build (the `test_profile` feature) is windowed
            full_screen: !cfg!(feature = "test_profile"),
            reverb_enabled: true,
            wait_for_vsync: true,
            ambient_sounds: true,
            show_blood: true,
            music_enabled: true,
            right_hand_mouse_orientation: true,
            unit_lighting: true,
            use_area_effect_overlays: true,
            use_candidate_window: false,
            display_weather_effects: false,
            debug_oos_handling: true,
            take_jpg_screenshots: false,
            anti_aliasing: false,
            take_end_game_screenshots: false,
            show_auto_waypoints: false,
            texture_resolution: 0,
            ui_scale: 0,
            render_resolution: 100,
            window_mode: 0,
            frame_rate_limit: 0,
            texture_filtering: 2,
            brightness: 100,
            master_volume: 100,
            mute_in_background: true,
            maximum_zoom_out: 200,
            game_log: 1,
            audio_device: [0; 128],
            window_width: 0,
            window_height: 0,
        }
    }
}

/// The settings that are texts. Each ends before its first NUL: [`set_text`].
#[derive(Clone, Debug, Default, PartialEq)]
pub struct SettingsTexts {
    pub player_name: Vec<u8>,
    pub host_game_name: Vec<u8>,
    pub last_quick_save: Vec<u8>,
    pub last_auto_save: Vec<u8>,
    pub last_game_file: Vec<u8>,
    pub last_scenario_file: Vec<u8>,
    /// The AI id (`Data/ai/ais.json`) a scenario's or the scenario editor's computer player plays when the scenario
    /// names none; empty: the classic.
    pub scenario_ai: Vec<u8>,
    /// The renderer's name in the settings screen. Not stored.
    pub rasterizer_name: Vec<u8>,
}

/// Sets a text of the settings, up to `value`'s first NUL.
pub fn set_text(text: &mut Vec<u8>, value: &[u8]) {
    text.clear();
    text.extend_from_slice(until_nul(value));
}

/// config.yaml (`PlatConfig*`): the block's path and the key; `None` / false for a missing value or a failed write.
pub trait Config {
    fn get_int(&mut self, block: &str, key: &str) -> Option<i32>;
    fn get_string(&mut self, block: &str, key: &str) -> Option<Vec<u8>>;
    fn set_int(&mut self, block: &str, key: &str, value: i32) -> bool;
    fn set_bool(&mut self, block: &str, key: &str, value: bool) -> bool;
    fn set_string(&mut self, block: &str, key: &str, value: &[u8]) -> bool;
}

/// A row's kind.
#[derive(Clone, Copy, Debug, PartialEq)]
enum Kind {
    /// a `long` or `unsigned long`
    Long,
    /// a `float`, stored as a whole percent
    Percent,
    /// a `bool`, stored true/false
    Bool,
    /// a `long` 0 or 1, stored true/false
    LongFlag,
    /// a text (UTF-8)
    Str,
    /// `audio_device`
    Chars,
}

/// Where a row's member lives: typed accessors on the records.
#[derive(Clone, Copy)]
enum Field {
    Long(
        fn(&EeAppSettingsFields, &EeAppOptionsFields) -> i32,
        fn(&mut EeAppSettingsFields, &mut EeAppOptionsFields, i32),
    ),
    Float(
        fn(&EeAppSettingsFields, &EeAppOptionsFields) -> f32,
        fn(&mut EeAppSettingsFields, &mut EeAppOptionsFields, f32),
    ),
    Bool(
        fn(&EeAppSettingsFields, &EeAppOptionsFields) -> bool,
        fn(&mut EeAppSettingsFields, &mut EeAppOptionsFields, bool),
    ),
    Text(fn(&Records) -> &Vec<u8>, fn(&mut Records) -> &mut Vec<u8>),
    None,
}

#[derive(Clone, Copy)]
struct Row {
    block: &'static str,
    key: &'static str,
    kind: Kind,
    field: Field,
    minimum: i32,
    maximum: i32,
    clamp: bool,
}

const ANY_MINIMUM: i32 = i32::MIN;
const ANY_MAXIMUM: i32 = i32::MAX;

macro_rules! s_long {
    ($f:ident) => {
        Field::Long(|s, _| s.$f as i32, |s, _, v| s.$f = v as _)
    };
}
macro_rules! s_float {
    ($f:ident) => {
        Field::Float(|s, _| s.$f, |s, _, v| s.$f = v)
    };
}
macro_rules! s_bool {
    ($f:ident) => {
        Field::Bool(|s, _| s.$f, |s, _, v| s.$f = v)
    };
}
macro_rules! s_text {
    ($f:ident) => {
        Field::Text(|r| &r.texts.$f, |r| &mut r.texts.$f)
    };
}
macro_rules! o_long {
    ($f:ident) => {
        Field::Long(|_, o| o.$f as i32, |_, o, v| o.$f = v as _)
    };
}
macro_rules! o_bool {
    ($f:ident) => {
        Field::Bool(|_, o| o.$f, |_, o, v| o.$f = v)
    };
}

const fn row(
    block: &'static str,
    key: &'static str,
    kind: Kind,
    field: Field,
    minimum: i32,
    maximum: i32,
    clamp: bool,
) -> Row {
    Row { block, key, kind, field, minimum, maximum, clamp }
}
const fn int(block: &'static str, key: &'static str, field: Field) -> Row {
    row(block, key, Kind::Long, field, ANY_MINIMUM, ANY_MAXIMUM, false)
}
const fn flag(block: &'static str, key: &'static str, field: Field) -> Row {
    row(block, key, Kind::Bool, field, 0, 0, false)
}
const fn text(block: &'static str, key: &'static str, field: Field) -> Row {
    row(block, key, Kind::Str, field, 0, 0, false)
}

/// The last game options' rows (config.yaml's game_options block).
fn option_rows() -> Vec<Row> {
    vec![
        int("game_options.map", "size", o_long!(map_size)),
        text("game_options.map", "type", Field::Text(|r| &r.map_type, |r| &mut r.map_type)),
        int("game_options", "starting_resources", o_long!(resources)),
        int("game_options.epochs", "start", o_long!(epoch_start)),
        int("game_options.epochs", "end", o_long!(epoch_end)),
        int("game_options", "unit_limit", o_long!(unit_limit)),
        int("game_options", "wonders_for_victory", o_long!(wonders_for_victory)),
        int("game_options", "variant", o_long!(variant)),
        int("game_options", "difficulty", o_long!(difficulty)),
        int("game_options", "speed", o_long!(game_speed)),
        flag("game_options", "record_game", o_bool!(record_games)),
        flag("game_options", "reveal_map", o_bool!(reveal_map)),
        flag("game_options", "allow_custom_civs", o_bool!(allow_custom_civs)),
        flag("game_options", "lock_teams", o_bool!(lock_teams)),
        flag("game_options", "lock_speed", o_bool!(lock_speed)),
        flag("game_options", "lock_difficulty", o_bool!(lock_difficulty)),
        flag("game_options", "cheat_codes", o_bool!(cheat_codes)),
        flag("game_options", "victory_allowed", o_bool!(victory)),
    ]
}

/// The settings' rows. Settings the port does not use any more are not stored: the rasterizer name (one renderer),
/// the bit depths (32), "Wait for VSync" (the frame rate limit decides it), the WON and Sierra.com accounts, the IME
/// candidate window and the values nothing reads (unit scale factor, animal herds, area effect overlays, button MIP
/// levels, auto waypoints, keyboard layout, load game name).
fn setting_rows() -> Vec<Row> {
    use Kind::*;
    vec![
        text("player", "name", s_text!(player_name)),
        int("player", "computer_difficulty", s_long!(computer_player_difficulty_level)),
        row("display", "screen", Long, s_long!(screen_id), 0, ANY_MAXIMUM, false),
        row("display", "window_mode", Long, s_long!(window_mode), 0, 1, false), // 0 full screen, 1 windowed
        row("display.resolution", "width", Long, s_long!(game_window_width), 1, ANY_MAXIMUM, false),
        row("display.resolution", "height", Long, s_long!(game_window_height), 1, ANY_MAXIMUM, false),
        row("display", "window_width", Long, s_long!(window_width), 0, ANY_MAXIMUM, false), // 0 auto (80% of display)
        row("display", "window_height", Long, s_long!(window_height), 0, ANY_MAXIMUM, false), // 0 auto (80% of display)
        row("display", "ui_scale", Long, s_long!(ui_scale), 0, 300, false),                 // percent; 0 Auto
        row("display", "render_resolution", Long, s_long!(render_resolution), 50, 100, false),
        row("display", "frame_rate_limit", Long, s_long!(frame_rate_limit), -1, 1000, false), // 0 v-sync, -1 none
        row("display", "brightness", Long, s_long!(brightness), 50, 200, false),
        row("graphics", "texture_resolution", Long, s_long!(texture_resolution), 0, 4, false), // 0, 2 or 4
        row("graphics", "texture_filtering", Long, s_long!(texture_filtering), 0, 2, false),
        flag("graphics", "trilinear_filter", s_bool!(trilinear_filter)),
        row("graphics.mip_levels_to_drop", "textures", Long, s_long!(mip_levels_to_drop), 0, 8, true),
        row("graphics.mip_levels_to_drop", "terrain", Long, s_long!(terrain_mip_levels_to_drop), 0, 8, true),
        row("graphics", "model_detail", Long, s_long!(model_detail), ANY_MINIMUM, 2, true),
        row("graphics", "effect_detail", Long, s_long!(effect_detail), ANY_MINIMUM, 2, true),
        flag("graphics", "unit_lighting", s_bool!(unit_lighting)),
        flag("graphics", "animation_smoothing", s_bool!(animation_smoothing)),
        flag("graphics", "shadows", s_bool!(display_shadows)),
        flag("graphics", "clouds", s_bool!(display_clouds)),
        flag("graphics", "battlefield_ambients", s_bool!(display_battlefield_ambients)),
        flag("graphics", "show_blood", s_bool!(show_blood)),
        row("audio", "device", Chars, Field::None, 0, 0, false), // empty: the system's default
        row("audio", "master_volume", Long, s_long!(master_volume), 0, 100, false),
        row("audio", "sound_volume", Percent, s_float!(sound_volume), 0, 100, true),
        flag("audio.music", "enabled", s_bool!(music_enabled)),
        row("audio.music", "volume", Percent, s_float!(music_volume), 0, 100, true),
        flag("audio", "reverb", s_bool!(reverb_enabled)),
        flag("audio", "ambient_sounds", s_bool!(ambient_sounds)),
        row("audio", "max_sounds", Percent, s_float!(max_number_of_sounds), 0, ANY_MAXIMUM, true),
        flag("audio", "mute_in_background", s_bool!(mute_in_background)),
        row("input", "mouse_sensitivity", Percent, s_float!(mouse_sensitivity), 1, ANY_MAXIMUM, true),
        flag("input", "right_hand_mouse", s_bool!(right_hand_mouse_orientation)),
        row("input.scroll", "side_speed", Percent, s_float!(side_scroll_speed), 1, ANY_MAXIMUM, true),
        row("input.scroll", "grab_speed", Percent, s_float!(grab_scroll_speed), 1, ANY_MAXIMUM, true),
        row("camera", "maximum_zoom_out", Long, s_long!(maximum_zoom_out), 100, 300, false),
        int("camera", "zoom_style", s_long!(zoom_style)),
        row("camera", "zoom_lock", Percent, s_float!(zoom_lock), ANY_MINIMUM, ANY_MAXIMUM, false),
        row("autosave", "interval_ms", Long, s_long!(auto_save_in_milliseconds), 0, ANY_MAXIMUM, false),
        row("autosave", "count", Long, s_long!(number_of_auto_saves), 0, ANY_MAXIMUM, false),
        text("network", "host_game_name", s_text!(host_game_name)),
        row("network", "adapter", Long, s_long!(network_adapter), 0, ANY_MAXIMUM, false),
        int("network.pt_rate", "min", s_long!(min_pts_per_second)),
        int("network.pt_rate", "max", s_long!(max_pts_per_second)),
        int("network.pt_rate", "tuning_threshold", s_long!(pt_rate_tuning_threshold)), // percent
        int("network.ct_send_interval", "max", s_long!(max_ct_send_interval)),
        int("network.ct_send_interval", "step_down", s_long!(ct_send_interval_step_down)),
        int("network.ct_send_interval", "step_up", s_long!(ct_send_interval_step_up)),
        flag("screenshots", "jpg", s_bool!(take_jpg_screenshots)),
        flag("screenshots", "end_game", s_bool!(take_end_game_screenshots)),
        row("debug", "game_log", LongFlag, s_long!(game_log), 0, 0, false), // Logs/game-*.log (ee/EEGameLog.h)
        flag("debug", "oos_handling", s_bool!(debug_oos_handling)),
        text("ai", "scenario_engine", s_text!(scenario_ai)), // a scenario's AI id (ee/EECPEngine.h)
        text("recent", "game_file", s_text!(last_game_file)),
        text("recent", "scenario_file", s_text!(last_scenario_file)),
        text("recent", "quick_save", s_text!(last_quick_save)),
        text("recent", "auto_save", s_text!(last_auto_save)),
        int("recent", "post_game_stats_page", s_long!(last_open_post_game_stats_page)),
    ]
}

/// A copy of what the file has rows for. No live settings are borrowed while the file is read or written.
#[derive(Clone, Debug, PartialEq)]
pub struct Records {
    pub settings: EeAppSettingsFields,
    pub texts: SettingsTexts,
    pub options: EeAppOptionsFields,
    /// The last game options' map type.
    pub map_type: Vec<u8>,
}

impl Records {
    fn long(&self, f: Field) -> i32 {
        let (s, o) = (&self.settings, &self.options);
        match f {
            Field::Long(get, _) => get(s, o),
            _ => unreachable!("long field expected"),
        }
    }
    fn set_long(&mut self, f: Field, v: i32) {
        let (s, o) = (&mut self.settings, &mut self.options);
        match f {
            Field::Long(_, set) => set(s, o, v),
            _ => unreachable!("long field expected"),
        }
    }
    fn float(&self, f: Field) -> f32 {
        let (s, o) = (&self.settings, &self.options);
        match f {
            Field::Float(get, _) => get(s, o),
            _ => unreachable!("float field expected"),
        }
    }
    fn set_float(&mut self, f: Field, v: f32) {
        let (s, o) = (&mut self.settings, &mut self.options);
        match f {
            Field::Float(_, set) => set(s, o, v),
            _ => unreachable!("float field expected"),
        }
    }
    fn flag(&self, f: Field) -> bool {
        let (s, o) = (&self.settings, &self.options);
        match f {
            Field::Bool(get, _) => get(s, o),
            _ => unreachable!("bool field expected"),
        }
    }
    fn set_flag(&mut self, f: Field, v: bool) {
        let (s, o) = (&mut self.settings, &mut self.options);
        match f {
            Field::Bool(_, set) => set(s, o, v),
            _ => unreachable!("bool field expected"),
        }
    }
    fn text(&self, f: Field) -> &Vec<u8> {
        match f {
            Field::Text(get, _) => get(self),
            _ => unreachable!("text field expected"),
        }
    }
    fn text_mut(&mut self, f: Field) -> &mut Vec<u8> {
        match f {
            Field::Text(_, get) => get(self),
            _ => unreachable!("text field expected"),
        }
    }
}

/// The C cast `(long)f`: truncation; the x86 conversion's "integer indefinite" (the type's minimum) out of range.
fn ftol(f: f32) -> i32 {
    let t = f.trunc();
    if t.is_nan() || t < i32::MIN as f32 || t >= -(i32::MIN as f32) {
        i32::MIN
    } else {
        t as i32
    }
}

/// `(int32_t)value`: UConfig's write of a `long` (64 bits on LP64).
#[allow(clippy::unnecessary_cast)]
fn to_i32(v: i32) -> i32 {
    v as i32
}

fn clamp(v: i32, r: &Row) -> i32 {
    if v < r.minimum {
        r.minimum
    } else if v > r.maximum {
        r.maximum
    } else {
        v
    }
}

/// The C string of `audio_device` (up to its NUL).
fn chars_text(c: &[c_char; 128]) -> Vec<u8> {
    c.iter().take_while(|&&b| b != 0).map(|&b| b as u8).collect()
}

/// A non-terminated device field ends at the record boundary. Invalid
/// UTF-8 selects the system default, as it does for an empty name.
pub(crate) fn audio_device_name(settings: &EeAppSettingsFields) -> String {
    String::from_utf8(chars_text(&settings.audio_device)).unwrap_or_default()
}

/// `snprintf(audio_device, 128, "%s", text)`.
fn set_chars(c: &mut [c_char; 128], text: &[u8]) {
    let n = text.iter().position(|&b| b == 0).unwrap_or(text.len()).min(127);
    for (d, &s) in c.iter_mut().zip(text[..n].iter()) {
        *d = s as c_char;
    }
    c[n] = 0;
}

/// `EEWriteSetting`: one row's member written; whether it was.
fn write_row(cfg: &mut dyn Config, rec: &Records, r: &Row) -> bool {
    match r.kind {
        Kind::Long => cfg.set_int(r.block, r.key, to_i32(rec.long(r.field))),
        Kind::Percent => {
            let mut v = ftol(rec.float(r.field) * 100.0f32);
            if r.clamp {
                v = clamp(v, r);
            }
            cfg.set_int(r.block, r.key, to_i32(v))
        }
        Kind::Bool => cfg.set_bool(r.block, r.key, rec.flag(r.field)),
        Kind::LongFlag => cfg.set_bool(r.block, r.key, rec.long(r.field) != 0),
        Kind::Str => cfg.set_string(r.block, r.key, rec.text(r.field)),
        Kind::Chars => {
            let v = chars_text(&rec.settings.audio_device);
            cfg.set_string(r.block, r.key, &v)
        }
    }
}

/// `EEReadSetting`: one row read into its member; a missing value (or one out of range) is the default's, written
/// to the file.
fn read_row(cfg: &mut dyn Config, rec: &mut Records, defaults: &Records, r: &Row) {
    let read = match r.kind {
        Kind::Long | Kind::Percent => {
            let mut read = false;
            if let Some(v) = cfg.get_int(r.block, r.key) {
                let mut v = v;
                if r.clamp {
                    v = clamp(v, r);
                }
                if v >= r.minimum && v <= r.maximum {
                    read = true;
                    if r.kind == Kind::Long {
                        rec.set_long(r.field, v);
                    } else {
                        rec.set_float(r.field, v as f32 * 0.01f32);
                    }
                }
            }
            if !read {
                if r.kind == Kind::Long {
                    rec.set_long(r.field, defaults.long(r.field));
                } else {
                    rec.set_float(r.field, defaults.float(r.field));
                }
            }
            read
        }
        Kind::Bool | Kind::LongFlag => {
            let v = cfg.get_int(r.block, r.key).map(|v| v != 0);
            if r.kind == Kind::Bool {
                rec.set_flag(r.field, v.unwrap_or_else(|| defaults.flag(r.field)));
            } else {
                rec.set_long(
                    r.field,
                    match v {
                        Some(f) => i32::from(f),
                        None => i32::from(defaults.long(r.field) != 0),
                    },
                );
            }
            v.is_some()
        }
        Kind::Str => {
            let v = cfg.get_string(r.block, r.key);
            set_text(rec.text_mut(r.field), v.as_ref().unwrap_or(defaults.text(r.field)));
            v.is_some()
        }
        Kind::Chars => {
            let v = cfg.get_string(r.block, r.key);
            let text = match &v {
                Some(t) => t.clone(),
                None => chars_text(&defaults.settings.audio_device),
            };
            set_chars(&mut rec.settings.audio_device, &text);
            v.is_some()
        }
    };
    if !read {
        write_row(cfg, rec, r);
    }
}

fn rows(game_options: bool) -> Vec<Row> {
    if game_options {
        option_rows()
    } else {
        setting_rows()
    }
}

/// `EEReadSettings`: every row of the settings (or, `game_options`, of the last game options) read.
pub fn read(cfg: &mut dyn Config, rec: &mut Records, defaults: &Records, game_options: bool) {
    for r in rows(game_options) {
        read_row(cfg, rec, defaults, &r);
    }
}

/// `EEWriteSettings`: every row written; the first failure (`kErrorNotFound`), else 0.
pub fn write(cfg: &mut dyn Config, rec: &Records, game_options: bool) -> i32 {
    let mut result = 0;
    for r in rows(game_options) {
        let ok = write_row(cfg, rec, &r);
        if result == 0 && !ok {
            result = EE_APP_SETTINGS_ERROR_NOT_FOUND;
        }
    }
    result
}

/// `kErrorNotFound`: UConfig's failed read or write.
pub const EE_APP_SETTINGS_ERROR_NOT_FOUND: i32 = 3;

/// The last game options' defaults, used until a player's preferences have been saved.
pub fn last_options_default(o: &mut EeAppOptionsFields, epochs: i32) {
    o.map_size = 1;
    o.resources = 0;
    o.epoch_start = 0;
    o.epoch_end = epochs.wrapping_sub(1);
    o.unit_limit = crate::app::game_options::DEFAULT_UNIT_LIMIT;
    o.wonders_for_victory = 3;
    o.variant = 2;
    o.difficulty = 1;
    o.game_speed = 1;
    o.record_games = false;
    o.reveal_map = false;
    o.allow_custom_civs = true;
    o.lock_teams = false;
    o.lock_speed = false;
    o.lock_difficulty = false;
    o.cheat_codes = true;
    o.victory = true;
}

/// `Load`'s rest after the rows: a texture resolution other than 0, 2 or 4 is the default's (written back: returns
/// true), no blood when `korean`, the settings that are not stored (the defaults' or fixed), and the port's switches
/// (full screen is window mode 0, v-sync is frame rate limit 0).
pub fn after_load(s: &mut EeAppSettingsFields, d: &EeAppSettingsFields, korean: bool) -> bool {
    let mut rewrite = false;
    if s.texture_resolution != 0 && s.texture_resolution != 2 && s.texture_resolution != 4 {
        s.texture_resolution = d.texture_resolution;
        rewrite = true;
    }
    if korean {
        s.show_blood = false;
    }
    s.game_bit_depth = 32;
    s.texture_bit_depth = 32;
    s.use_candidate_window = d.use_candidate_window;
    s.starting_keyboard_layout = d.starting_keyboard_layout;
    s.button_mip_levels_to_drop = d.button_mip_levels_to_drop;
    s.unit_scale_factor = d.unit_scale_factor;
    s.enable_animal_herds = d.enable_animal_herds;
    s.use_area_effect_overlays = d.use_area_effect_overlays;
    s.screen_mode = d.screen_mode;
    s.hidden_units = d.hidden_units;
    s.l5b8 = 0;
    s.show_auto_waypoints = false;
    s.b5c0 = true;
    s.l53c = 15020;
    s.l540 = 0;
    s.b5c5 = true;
    s.b5c2 = true;
    s.b5ca = true;
    s.b5cb = true;
    s.b5cc = true;
    s.display_weather_effects = false;
    s.zoom_enabled = true;
    s.l54c = 0;
    s.l550 = 0;
    s.l554 = 0;
    s.l558 = 0;
    s.l55c = 0;
    s.l560 = 0;
    s.b5c4 = false;
    s.b5c6 = false;
    s.anti_aliasing = false;
    s.full_screen = is_full_screen(s.window_mode);
    s.wait_for_vsync = s.frame_rate_limit == 0;
    rewrite
}

/// Whether window mode 0 fills the screen (TEST ONLY: never in the test profile's build, the `test_profile` feature).
pub fn is_full_screen(window_mode: i32) -> bool {
    !cfg!(feature = "test_profile") && window_mode == 0
}

/// Explicit windowed client size (`display.window_width` / `display.window_height` > 0 when windowed).
/// Returns `None` in full screen or when either dimension is 0 (auto: 80% of the display).
pub fn pinned_window_size(s: &EeAppSettingsFields, windowed: bool) -> Option<(u32, u32)> {
    if windowed && s.window_width > 0 && s.window_height > 0 {
        Some((s.window_width as u32, s.window_height as u32))
    } else {
        None
    }
}

/// The game's size, the same at the start and when the settings close: a pinned window's, else the UI scale's.
pub fn game_size(
    s: &EeAppSettingsFields,
    ui_scale: i32,
    windowed: bool,
    display: &ee_render::renderer::modes::DisplayInfo,
) -> (u32, u32) {
    let pinned = pinned_window_size(s, windowed);
    ee_render::renderer::modes::listed_game_size(display, ui_scale as u32, windowed, pinned)
}

/// The logical size of a window that is not full screen: the pinned one, else 80% of the display's (None: no display).
pub fn window_client_size(s: &EeAppSettingsFields, display: Option<(i32, i32)>) -> Option<(u32, u32)> {
    let share = |(width, height): (i32, i32)| (width > 0).then_some(((width * 4 / 5) as u32, (height * 4 / 5) as u32));
    pinned_window_size(s, true).or_else(|| share(display?))
}
