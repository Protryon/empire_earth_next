//! The game settings form's decisions (form 5, `UI Events/EEUIEGameSettingsEvents.cpp`): the graphics quality presets
//! (which preset the detail controls match, what a preset sets), the video tab's controls from the settings
//! (`ShowGraphics`), and the port's combo boxes, whose lines are values (`PortSelect`, `PortRead`).
//!
//! The form itself (its events, state and calls, in the original's order) is [`settings_form`](super::settings_form),
//! which reads the check boxes and radio buttons into [`EeScreensGraphics`] and makes the calls these plans name.

use crate::menu::settings_ids::SettingsId as Id;

/// The graphics check boxes in the order `GetGraphicsQuality` tests them.
#[cfg(not(target_os = "unknown"))]
pub(crate) const CHECK_CONTROLS: [Id; 9] = [
    Id::TrilinearFilter,
    Id::UnitLighting,
    Id::FullTextures,
    Id::WaitForVsync,
    Id::Shadows,
    Id::Clouds,
    Id::BattlefieldAmbients,
    Id::WeatherEffects,
    Id::AntiAliasing,
];

/// The presets' detail controls: the model detail's high, medium and low radio buttons, the effects' likewise.
pub(crate) const MODEL_RADIOS: [Id; 3] = [Id::ModelHigh, Id::ModelMedium, Id::ModelLow];
pub(crate) const EFFECT_RADIOS: [Id; 3] = [Id::EffectsHigh, Id::EffectsMedium, Id::EffectsLow];

/// The lines of the graphics quality combo box: the presets of the detail controls, and Custom for any other setting of
/// them.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
#[cfg_attr(target_os = "unknown", derive(serde::Deserialize, serde::Serialize))]
pub enum Quality {
    Lowest,
    Low,
    Medium,
    High,
    Highest,
    Custom,
}

impl Quality {
    /// In the combo box's order.
    pub const ALL: [Self; 6] = [Self::Lowest, Self::Low, Self::Medium, Self::High, Self::Highest, Self::Custom];

    pub fn at(line: usize) -> Option<Self> {
        Self::ALL.get(line).copied()
    }

    /// Its line of the combo box.
    pub fn line(self) -> u32 {
        self as u32
    }

    /// The hidden radio button that stands for it.
    #[cfg(not(target_os = "unknown"))]
    pub(crate) fn radio(self) -> Id {
        match self {
            Self::Lowest => Id::QualityLowest,
            Self::Low => Id::QualityLow,
            Self::Medium => Id::QualityMiddle,
            Self::High => Id::QualityHigh,
            Self::Highest => Id::QualityHighest,
            Self::Custom => Id::QualityCustom,
        }
    }

    /// What `SetGraphicsQuality` sets for a preset; Custom leaves the controls.
    pub fn preset(self) -> Option<EeScreensPreset> {
        let preset = |checks, detail| Some(EeScreensPreset { checks, model: detail, effect: detail });
        match self {
            Self::Lowest => preset([false, false, false, true, false, false, false, false, false], DetailLevel::Low),
            Self::Low => preset([false, false, false, true, false, false, false, false, false], DetailLevel::Medium),
            Self::Medium => preset([false, false, false, true, true, true, true, false, false], DetailLevel::Medium),
            Self::High => preset([false, true, true, true, true, true, true, false, false], DetailLevel::High),
            Self::Highest => preset([true, true, true, true, true, true, true, false, false], DetailLevel::High),
            Self::Custom => None,
        }
    }

    /// `GetGraphicsQuality`: the first preset the controls match, else Custom.
    pub fn of(g: &EeScreensGraphics) -> Self {
        let matches = |preset: EeScreensPreset| {
            g.checks == preset.checks && preset.model.agrees(&g.model) && preset.effect.agrees(&g.effect)
        };
        Self::ALL.into_iter().find(|quality| quality.preset().is_some_and(matches)).unwrap_or(Self::Custom)
    }
}

/// How detailed the models or the effects are.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
#[cfg_attr(target_os = "unknown", derive(serde::Deserialize, serde::Serialize))]
pub enum DetailLevel {
    #[default]
    Low,
    Medium,
    High,
}

impl DetailLevel {
    /// A detail setting's level (`ShowGraphics`' switches): 0 low, 1 medium, any other value high.
    pub fn of_setting(value: i32) -> Self {
        match value {
            0 => Self::Low,
            1 => Self::Medium,
            _ => Self::High,
        }
    }

    /// Its place in [`MODEL_RADIOS`] and [`EFFECT_RADIOS`].
    pub fn radio_index(self) -> usize {
        match self {
            Self::High => 0,
            Self::Medium => 1,
            Self::Low => 2,
        }
    }

    /// The radio buttons (high, medium, low) with its own checked.
    pub fn as_flags(self) -> [bool; 3] {
        std::array::from_fn(|i| i == self.radio_index())
    }

    /// Whether every checked radio button (high, medium, low) is its own: none checked agrees with any level.
    fn agrees(self, radios: &[bool; 3]) -> bool {
        (0..3).all(|i| !radios[i] || i == self.radio_index())
    }
}

/// The graphics controls' states as `GetGraphicsQuality` reads them.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct EeScreensGraphics {
    /// The check boxes, in [`CHECK_CONTROLS`]' order.
    pub checks: [bool; 9],
    /// The model detail radio buttons: high, medium, low ([`MODEL_RADIOS`]).
    pub model: [bool; 3],
    /// The effects detail radio buttons: high, medium, low ([`EFFECT_RADIOS`]).
    pub effect: [bool; 3],
}

/// What `SetGraphicsQuality` sets for a preset: the check boxes ([`CHECK_CONTROLS`]' order: the C++ calls
/// `SetChecked` in that order), then the model and the effects detail radio to check.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct EeScreensPreset {
    pub checks: [bool; 9],
    pub model: DetailLevel,
    pub effect: DetailLevel,
}

/// The texture resolution combo box's line for the setting (`ShowGraphics`): 4 the third line, 2 the second, any
/// other value the first (Original).
pub fn texture_resolution_line(value: i32) -> u32 {
    match value {
        4 => 2,
        2 => 1,
        _ => 0,
    }
}

/// The settings `ShowGraphics` puts on the video tab's graphics controls.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct EeScreensGraphicsSettings {
    pub trilinear_filter: bool,
    pub unit_lighting: bool,
    pub shadows: bool,
    pub clouds: bool,
    pub battlefield_ambients: bool,
    pub weather_effects: bool,
    pub anti_aliasing: bool,
    pub wait_for_vsync: bool,
    pub mip_levels_to_drop: i32,
    pub terrain_mip_levels_to_drop: i32,
    pub texture_resolution: i32,
    pub model_detail: i32,
    pub effect_detail: i32,
}

/// `ShowGraphics`' plan: the check boxes' states in [`CHECK_CONTROLS`]' order (the C++ sets 82, 83, 84, the texture
/// resolution line, 86, 87, 110, 88, 105, the detail radios, then 85, the v-sync box, last), the texture resolution
/// line and the detail radios.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct EeScreensGraphicsShow {
    pub checks: [bool; 9],
    pub texture_line: u32,
    pub model: DetailLevel,
    pub effect: DetailLevel,
}

pub fn graphics_show(s: &EeScreensGraphicsSettings) -> EeScreensGraphicsShow {
    EeScreensGraphicsShow {
        checks: [
            s.trilinear_filter,
            s.unit_lighting,
            s.mip_levels_to_drop == 0 && s.terrain_mip_levels_to_drop == 0,
            s.wait_for_vsync,
            s.shadows,
            s.clouds,
            s.battlefield_ambients,
            s.weather_effects,
            s.anti_aliasing,
        ],
        texture_line: texture_resolution_line(s.texture_resolution),
        model: DetailLevel::of_setting(s.model_detail),
        effect: DetailLevel::of_setting(s.effect_detail),
    }
}

/// The combo boxes whose lines stand for values.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum ValueList {
    WindowMode,
    UiScale,
    RenderResolution,
    FrameRate,
    TextureFiltering,
    Brightness,
    ZoomOut,
}

const WINDOW_MODES: &[i32] = &[0, 1];
const UI_SCALES: &[i32] = &[0, 100, 125, 150, 175, 200, 250, 300];
const RENDER_RESOLUTIONS: &[i32] = &[100, 75, 67, 50];
const FRAME_RATES: &[i32] = &[0, 60, 120, -1];
const TEXTURE_FILTERINGS: &[i32] = &[0, 1, 2];
const BRIGHTNESSES: &[i32] = &[70, 80, 90, 100, 110, 120, 130];
const ZOOM_OUTS: &[i32] = &[100, 125, 150, 175, 200, 225, 250, 275, 300];

impl ValueList {
    /// Its lines' values.
    pub fn values(self) -> &'static [i32] {
        match self {
            Self::WindowMode => WINDOW_MODES,
            Self::UiScale => UI_SCALES,
            Self::RenderResolution => RENDER_RESOLUTIONS,
            Self::FrameRate => FRAME_RATES,
            Self::TextureFiltering => TEXTURE_FILTERINGS,
            Self::Brightness => BRIGHTNESSES,
            Self::ZoomOut => ZOOM_OUTS,
        }
    }
}

/// `PortSelect`: the line whose value is nearest the setting, the first of equally near ones (`labs` of the
/// wrapping `long` difference, as the C++ under `-fwrapv`: `labs(LONG_MIN)` stays negative, so nearest).
pub fn nearest_line(values: &[i32], value: i32) -> u32 {
    let distance = |v: i32| v.wrapping_sub(value).wrapping_abs();
    let mut best = 0;
    for i in 1..values.len() {
        if distance(values[i]) < distance(values[best]) {
            best = i;
        }
    }
    best as u32
}

/// `PortRead`: the selected line's value; none past the lines (the setting stays).
pub fn line_value(values: &[i32], selection: u32) -> Option<i32> {
    usize::try_from(selection).ok().and_then(|s| values.get(s)).copied()
}

/// The C++'s float -> `long` conversion on the Windows build (`cvttss2si`): toward zero, and the "integer
/// indefinite" `LONG_MIN` for NaN and anything past the type (where arm64 would saturate: one answer everywhere).
pub fn float_to_long(v: f32) -> i32 {
    let limit = -(i32::MIN as f32); // 2^31 (2^63 on a 64-bit long), exact
    if v >= -limit && v < limit {
        v as i32
    } else {
        i32::MIN
    }
}

/// The C++'s float -> `unsigned long` conversion (clang on x86-64: `cvttss2si` to 64 bits, the low bits kept): a
/// negative value wraps; NaN and anything past 2^63 give 0x8000000000000000's low bits.
pub fn float_to_ulong(v: f32) -> u32 {
    let limit = 9_223_372_036_854_775_808.0f32; // 2^63
    let wide = if v >= -limit && v < limit { v as i64 } else { i64::MIN };
    wide as u32
}

/// A slider's percent as a factor (`GetCurrentRangeValue() * 0.01f`).
pub fn slider_factor(value: i32) -> f32 {
    value as f32 * 0.01f32
}

/// A factor as a slider's percent (`(long)(inValue * 100.0f)`: the audio and interface tabs).
pub fn slider_percent(value: f32) -> i32 {
    float_to_long(value * 100.0f32)
}

/// `ApplySettings`' floor on the mouse sensitivity.
pub const EE_SCREENS_MINIMUM_MOUSE_SENSITIVITY: f32 = 0.01;
/// `ApplySettings`' floor on the sound channels.
pub const EE_SCREENS_MINIMUM_CHANNELS: u32 = 8;

/// Channels requested by the Voices slider before the audio device's own limit.
pub fn requested_channels(maximum: u32, factor: f32) -> u32 {
    float_to_ulong(maximum as f32 * factor).max(EE_SCREENS_MINIMUM_CHANNELS)
}

/// Channels the game mixer actually allocates, including its hardware cap.
pub fn sound_channels(voices: i32) -> u32 {
    let capacity = ee_base::MAX_SOUND_CHANNELS;
    requested_channels(capacity, slider_factor(voices)).min(capacity)
}

#[test]
fn mixer_honours_the_voices_slider_and_its_limits() {
    assert_eq!(sound_channels(0), 8);
    assert_eq!(sound_channels(25), 8);
    assert_eq!(sound_channels(33), 10);
    assert_eq!(sound_channels(50), 16);
    assert_eq!(sound_channels(100), 32);
    assert_eq!(sound_channels(200), 32);
    assert_eq!(requested_channels(32, 2.), 64);
}

/// The controls `ApplySettings` reads.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct EeScreensApplyControls {
    /// 13: show blood.
    pub show_blood: bool,
    /// 82, 83, 84: the trilinear filter, unit lighting, full-resolution textures.
    pub trilinear: bool,
    pub unit_lighting: bool,
    pub full_textures: bool,
    /// 111, the port's texture resolution combo box: whether it is there with a selection, and the selection.
    /// The texture resolution box's line.
    pub texture_line: Option<u32>,
    /// 86, 87, 110, 88: shadows, clouds, battlefield ambients, weather effects.
    pub shadows: bool,
    pub clouds: bool,
    pub battlefield_ambients: bool,
    pub weather_effects: bool,
    /// The model and the effects detail radios: high, medium, low (75..77, 79..81).
    pub model: [bool; 3],
    pub effect: [bool; 3],
    /// 66: the ambient sounds.
    pub ambient_sounds: bool,
    /// 39: the voices slider (percent of the mixer's channels).
    pub voices: i32,
    /// The mixer's channels (`GetMaxChannels`).
    pub max_channels: u32,
    /// 29 music off, 27 reverb on, 28 reverb off.
    pub music_off: bool,
    pub reverb_on: bool,
    pub reverb_off: bool,
    /// 56, 49, 62: the mouse sensitivity and the side and grab scroll speeds (percent).
    pub mouse_sensitivity: i32,
    pub side_scroll: i32,
    pub grab_scroll: i32,
    /// 53: the right-handed mouse.
    pub right_handed: bool,
    /// 91, 94: the autosave minutes and count.
    pub autosave_minutes: i32,
    pub autosave_count: i32,
}

/// The settings `ApplySettings` writes, in and out: a detail level, the reverb and the texture resolution stay when
/// no control decides them.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct EeScreensApplied {
    pub show_blood: bool,
    pub trilinear: bool,
    pub unit_lighting: bool,
    pub mip_levels_to_drop: i32,
    pub terrain_mip_levels_to_drop: i32,
    /// Whether the texture resolution is set (and `EESetTextureResolution` called), and its value.
    pub set_texture_resolution: bool,
    pub texture_resolution: i32,
    pub shadows: bool,
    pub clouds: bool,
    pub battlefield_ambients: bool,
    pub weather_effects: bool,
    pub model_detail: i32,
    pub effect_detail: i32,
    pub ambient_sounds: bool,
    /// The voices factor (`max_number_of_sounds`) and the channels it leaves (`SetMaxChannels`).
    pub max_number_of_sounds: f32,
    pub channels: u32,
    pub music_enabled: bool,
    pub reverb: bool,
    pub mouse_sensitivity: f32,
    pub side_scroll: f32,
    pub grab_scroll: f32,
    pub right_handed: bool,
    pub autosave_ms: u32,
    pub autosaves: u32,
}

/// A detail radio group (high, medium, low) as `ApplySettings` reads it: low first, then medium, then high; none
/// checked keeps the setting.
fn applied_detail(radios: &[bool; 3], current: i32) -> i32 {
    if radios[2] {
        0
    } else if radios[1] {
        1
    } else if radios[0] {
        2
    } else {
        current
    }
}

/// The texture resolution combo box's line as a setting (0 Original, 1 2x, 2 4x); none past the lines.
pub fn texture_resolution_of_line(line: u32) -> Option<i32> {
    match line {
        0 => Some(0),
        1 => Some(2),
        2 => Some(4),
        _ => None,
    }
}

/// `ApplySettings`' values from the form's controls (the rasterizer, the port's combo boxes and the volumes the engine
/// holds are not among them).
pub fn apply(c: &EeScreensApplyControls, io: &mut EeScreensApplied) {
    io.show_blood = c.show_blood;
    io.trilinear = c.trilinear;
    io.unit_lighting = c.unit_lighting;
    let drop = if c.full_textures { 0 } else { 1 };
    io.mip_levels_to_drop = drop;
    io.terrain_mip_levels_to_drop = drop;
    io.set_texture_resolution = false;
    if let Some(r) = c.texture_line.and_then(texture_resolution_of_line) {
        io.set_texture_resolution = true;
        io.texture_resolution = r;
    }
    io.shadows = c.shadows;
    io.clouds = c.clouds;
    io.battlefield_ambients = c.battlefield_ambients;
    io.weather_effects = c.weather_effects;
    io.model_detail = applied_detail(&c.model, io.model_detail);
    io.effect_detail = applied_detail(&c.effect, io.effect_detail);
    io.ambient_sounds = c.ambient_sounds;
    io.max_number_of_sounds = slider_factor(c.voices);
    io.channels = requested_channels(c.max_channels, io.max_number_of_sounds);
    io.music_enabled = !c.music_off;
    if c.reverb_on {
        io.reverb = true;
    } else if c.reverb_off {
        io.reverb = false;
    }
    let sensitivity = slider_factor(c.mouse_sensitivity);
    io.mouse_sensitivity = if sensitivity < EE_SCREENS_MINIMUM_MOUSE_SENSITIVITY {
        EE_SCREENS_MINIMUM_MOUSE_SENSITIVITY
    } else {
        sensitivity
    };
    io.side_scroll = slider_factor(c.side_scroll);
    io.grab_scroll = slider_factor(c.grab_scroll);
    io.right_handed = c.right_handed;
    io.autosave_ms = c.autosave_minutes.wrapping_mul(60_000) as u32;
    io.autosaves = c.autosave_count as u32;
}

/// The audio tab's settings as `ShowAudio` reads them (with the defaults' volumes: a volume equal to its default is
/// put into effect, as Restore Default does).
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct EeScreensAudioSettings {
    pub music_volume: f32,
    pub default_music_volume: f32,
    pub sound_volume: f32,
    pub default_sound_volume: f32,
    pub max_number_of_sounds: f32,
    pub reverb: bool,
    pub music_enabled: bool,
}

/// `ShowAudio`'s plan: whether to put the music and the sound volume into effect, the voices slider, the reverb
/// radio to check (27 on, else 28 off) and whether to check music off (29). The music and sound sliders show the
/// engine's volumes afterwards ([`slider_percent`]).
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct EeScreensAudioShow {
    pub set_music_volume: bool,
    pub set_sound_volume: bool,
    pub voices: i32,
    pub reverb_on: bool,
    pub music_off: bool,
}

pub fn audio_show(s: &EeScreensAudioSettings) -> EeScreensAudioShow {
    EeScreensAudioShow {
        set_music_volume: s.music_volume == s.default_music_volume,
        set_sound_volume: s.sound_volume == s.default_sound_volume,
        voices: slider_percent(s.max_number_of_sounds),
        reverb_on: s.reverb,
        music_off: !s.music_enabled,
    }
}

/// The interface tab's settings as `ShowInterface` reads them.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct EeScreensInterfaceSettings {
    pub mouse_sensitivity: f32,
    pub side_scroll: f32,
    pub grab_scroll: f32,
    pub network_adapter: i32,
    /// The adapters the protocol lists (the box holds Default, then them).
    pub adapters: u32,
    pub right_handed: bool,
    pub autosave_ms: u32,
    pub autosaves: u32,
}

/// `ShowInterface`'s plan: the three sliders, the adapter box's line (an adapter past the list: Default), the mouse
/// hand (`SetMouseLeftHanded`; 53 or 54 checked) and the autosave sliders' and labels' values.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct EeScreensInterfaceShow {
    pub mouse_sensitivity: i32,
    pub side_scroll: i32,
    pub grab_scroll: i32,
    pub adapter_line: u32,
    pub left_handed: bool,
    pub autosave_minutes: i32,
    pub autosaves: i32,
}

pub fn interface_show(s: &EeScreensInterfaceSettings) -> EeScreensInterfaceShow {
    let adapter = s.network_adapter as u32;
    EeScreensInterfaceShow {
        mouse_sensitivity: slider_percent(s.mouse_sensitivity),
        side_scroll: slider_percent(s.side_scroll),
        grab_scroll: slider_percent(s.grab_scroll),
        adapter_line: if adapter > s.adapters { 0 } else { adapter },
        left_handed: !s.right_handed,
        autosave_minutes: (s.autosave_ms / 60_000) as i32,
        autosaves: s.autosaves as i32,
    }
}

/// A video mode as the settings' lists see it (`GEVideoMode` without its pixel format).
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct EeScreensVideoMode {
    pub width: u32,
    pub height: u32,
    pub refresh_rate: u32,
    pub bit_count: u32,
}

impl EeScreensVideoMode {
    fn same_size(&self, other: &EeScreensVideoMode) -> bool {
        self.width == other.width && self.height == other.height && self.bit_count == other.bit_count
    }
}

/// `EEVideoModeGreater`: the resolution list's order, largest first (width, height, bits, then refresh rate).
pub fn video_mode_greater(a: &EeScreensVideoMode, b: &EeScreensVideoMode) -> bool {
    (a.width, a.height, a.bit_count, a.refresh_rate) > (b.width, b.height, b.bit_count, b.refresh_rate)
}

/// `ShowResolutions`' line over the sorted modes: the last mode of the settings' size, else the first of the
/// defaults' size before any of the settings', else the first line.
pub fn resolution_line(
    modes: &[EeScreensVideoMode],
    current: &EeScreensVideoMode,
    default: &EeScreensVideoMode,
) -> u32 {
    let mut line = 0;
    let mut found = false;
    for (i, mode) in modes.iter().enumerate() {
        if mode.same_size(current) {
            line = i;
            found = true;
        }
        if !found && mode.same_size(default) {
            line = i;
            found = true;
        }
    }
    line as u32
}

/// `ApplySettings`' mode index: the last mode of the settings' size, else 0.
pub fn mode_index(modes: &[EeScreensVideoMode], settings: &EeScreensVideoMode) -> u32 {
    modes.iter().rposition(|m| m.same_size(settings)).unwrap_or(0) as u32
}

/// `ShowScreens`' line: the settings' screen when the rasterizer has it, else none (`c_ulong::MAX`).
pub fn screen_line(count: u32, screen_id: u32) -> u32 {
    if screen_id < count {
        screen_id
    } else {
        u32::MAX
    }
}

#[cfg(test)]
mod golden;
#[cfg(test)]
mod golden2;
#[cfg(test)]
mod golden3;
#[cfg(test)]
mod tests;
