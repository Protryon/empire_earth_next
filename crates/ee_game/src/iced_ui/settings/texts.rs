//! The screen's texts and the settings it opens with, read from the UI thread.

use super::*;
use ee_base::string_ids;

/// Initial control values read from the settings model when it opens.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct InitialState {
    pub in_game: bool,
    pub show_blood_visible: bool,
    // Video
    pub window_mode: usize,
    pub ui_scale: usize,
    pub render_resolution: usize,
    pub texture_resolution: usize,
    pub frame_rate: usize,
    pub texture_filtering: usize,
    pub brightness: usize,
    pub show_blood: bool,
    pub quality: Quality,
    pub model_detail: DetailLevel,
    pub effect_detail: DetailLevel,
    pub shadows: bool,
    pub clouds: bool,
    pub battlefield_ambients: bool,
    /// Hidden graphics flags needed to compute the quality identically to the toolkit.
    /// The trilinear filter, unit lighting, full textures, vsync, weather effects and anti-aliasing.
    pub hidden_checks: [bool; 6],
    // Audio
    pub music_volume: i32,
    pub music_quality: MusicQuality,
    pub sound_volume: i32,
    pub master_volume: i32,
    pub max_sounds: i32,
    pub ambient_sounds: bool,
    pub mute_in_background: bool,
    pub output_device: usize,
    // Interface
    pub side_scroll: i32,
    pub grab_scroll: i32,
    pub zoom_out: usize,
    pub mouse_sensitivity: i32,
    pub right_handed: bool,
    pub autosave_minutes: i32,
    pub autosave_count: i32,
}

impl Default for InitialState {
    fn default() -> Self {
        InitialState {
            in_game: false,
            show_blood_visible: true,
            window_mode: 0,
            ui_scale: 0,
            render_resolution: 0,
            texture_resolution: 0,
            frame_rate: 0,
            texture_filtering: 2,
            brightness: 3,
            show_blood: true,
            quality: Quality::Highest,
            model_detail: DetailLevel::High,
            effect_detail: DetailLevel::High,
            shadows: true,
            clouds: true,
            battlefield_ambients: true,
            hidden_checks: [true, true, true, true, false, false],
            music_volume: 65,
            music_quality: MusicQuality::High,
            sound_volume: 100,
            master_volume: 100,
            max_sounds: 100,
            ambient_sounds: true,
            mute_in_background: true,
            output_device: 0,
            side_scroll: 200,
            grab_scroll: 20,
            zoom_out: 4,
            mouse_sensitivity: 31,
            right_handed: true,
            autosave_minutes: 10,
            autosave_count: 10,
        }
    }
}

/// Localized strings and initial values read on the UI thread when form 5 opens.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Texts {
    /// A fresh open starts on Video. Confirming Restore Defaults keeps the active tab.
    pub tab: Tab,
    // Tabs & bottom buttons
    pub video_tab: String,
    pub audio_tab: String,
    pub interface_tab: String,
    pub ok: String,
    pub cancel: String,
    pub restore_defaults: String,
    // Video tab labels & options
    pub video_title: String,
    pub graphics_options_title: String,
    pub show_blood: String,
    pub model_detail: String,
    pub effect_detail: String,
    pub high: String,
    pub medium: String,
    pub low: String,
    pub shadows: String,
    pub clouds: String,
    pub battlefield_ambients: String,
    pub window_modes: Vec<String>,
    pub ui_scales: Vec<String>,
    pub render_resolutions: Vec<String>,
    pub texture_resolutions: Vec<String>,
    pub frame_rates: Vec<String>,
    pub texture_filterings: Vec<String>,
    pub brightnesses: Vec<String>,
    pub qualities: Vec<String>,
    // Audio tab labels & options
    pub audio_title: String,
    pub music_volume: String,
    pub music_quality: String,
    pub off: String,
    pub min: String,
    pub max: String,
    pub sound_fx_title: String,
    pub sound_volume: String,
    pub test_sound: String,
    pub master_volume: String,
    pub max_sounds: String,
    pub best: String,
    pub performance: String,
    pub ambient_sounds: String,
    pub mute_in_background: String,
    pub output_devices: Vec<String>,
    // Interface tab labels & options
    pub interface_title: String,
    pub side_scroll: String,
    pub grab_scroll: String,
    pub slow: String,
    pub fast: String,
    pub mouse_sensitivity: String,
    pub mouse_orientation: String,
    pub right_handed: String,
    pub left_handed: String,
    pub save_options_title: String,
    pub autosave_freq: String,
    pub autosaves_to_keep: String,
    pub off_number: String,
    pub zoom_outs: Vec<String>,
    // Help tooltips
    pub help_video_tab: String,
    pub help_audio_tab: String,
    pub help_interface_tab: String,
    pub help_window_mode: String,
    pub help_ui_scale: String,
    pub help_render_res: String,
    pub help_texture_res: String,
    pub help_frame_rate: String,
    pub help_filtering: String,
    pub help_brightness: String,
    pub help_show_blood: String,
    pub help_quality: String,
    pub help_model_detail: String,
    pub help_effect_detail: String,
    pub help_shadows: String,
    pub help_clouds: String,
    pub help_ambients: String,
    pub help_music_vol: String,
    pub help_music_qual: String,
    pub help_sound_vol: String,
    pub help_test_sound: String,
    pub help_master_vol: String,
    pub help_max_sounds: String,
    pub help_ambient_sounds: String,
    pub help_mute_bg: String,
    pub help_output_device: String,
    pub help_side_scroll: String,
    pub help_grab_scroll: String,
    pub help_zoom_out: String,
    pub help_mouse_sens: String,
    pub help_mouse_orient: String,
    pub help_autosave_freq: String,
    pub help_autosave_keep: String,
    // Initial control state
    pub initial: InitialState,
    /// The mods, read as the screen opens; None leaves the Mods page as it is (Restore Defaults).
    pub mods: Option<crate::mods::Choice>,
}

fn read_str(host: &mut impl SettingsHost, id: u32, sim_world: &mut ee_sim::World) -> String {
    String::from_utf8_lossy(&host.string(id, sim_world)).into_owned()
}

fn read_range(host: &mut impl SettingsHost, first: u32, last: u32, sim_world: &mut ee_sim::World) -> Vec<String> {
    (first..=last).map(|id| read_str(host, id, sim_world)).collect()
}

fn combo_sel(host: &mut impl SettingsHost, ctl: Id, max_len: usize) -> usize {
    host.combo_selection(ctl).map(|line| line as usize).filter(|&line| line < max_len).unwrap_or(0)
}

impl Texts {
    /// Reads all localized strings and current control values from `host` (called on the UI thread when form 5 opens).
    pub fn read(host: &mut impl SettingsHost, in_game: bool, sim_world: &mut ee_sim::World) -> Texts {
        let mut output_devices = vec![read_str(host, string_ids::IDS_OUTPUT_SYSTEM_DEFAULT, sim_world)];
        output_devices
            .extend(host.output_devices(sim_world).iter().map(|name| String::from_utf8_lossy(name).into_owned()));

        let model_detail = if host.radio(MODEL_RADIOS[2]) {
            DetailLevel::Low
        } else if host.radio(MODEL_RADIOS[1]) {
            DetailLevel::Medium
        } else {
            DetailLevel::High
        };
        let effect_detail = if host.radio(EFFECT_RADIOS[2]) {
            DetailLevel::Low
        } else if host.radio(EFFECT_RADIOS[1]) {
            DetailLevel::Medium
        } else {
            DetailLevel::High
        };
        let music_quality = if host.radio(Id::MusicOff) {
            MusicQuality::Off
        } else if host.radio(Id::ReverbOff) {
            MusicQuality::Low
        } else {
            MusicQuality::High
        };

        let window_modes =
            read_range(host, string_ids::IDS_DISPLAY_FULL_SCREEN, string_ids::IDS_DISPLAY_WINDOWED, sim_world);
        let ui_scales = read_range(host, string_ids::IDS_UI_SCALE_AUTO, string_ids::IDS_UI_SCALE_300, sim_world);
        let render_resolutions =
            read_range(host, string_ids::IDS_RENDER_RESOLUTION_100, string_ids::IDS_RENDER_RESOLUTION_50, sim_world);
        let texture_resolutions =
            read_range(host, string_ids::IDS_TEXTURES_ORIGINAL, string_ids::IDS_TEXTURES_4X, sim_world);
        let frame_rates =
            read_range(host, string_ids::IDS_FRAME_RATE_V_SYNC, string_ids::IDS_FRAME_RATE_UNLIMITED, sim_world);
        let texture_filterings =
            read_range(host, string_ids::IDS_FILTERING_BILINEAR, string_ids::IDS_FILTERING_ANISOTROPIC, sim_world);
        let brightnesses = read_range(host, string_ids::IDS_BRIGHTNESS_70, string_ids::IDS_BRIGHTNESS_130, sim_world);
        let qualities = read_range(host, string_ids::IDS_QUALITY_LOWEST, string_ids::IDS_QUALITY_CUSTOM, sim_world);
        let zoom_outs = read_range(host, string_ids::IDS_ZOOM_OUT_100, string_ids::IDS_ZOOM_OUT_300, sim_world);

        let initial = InitialState {
            in_game,
            show_blood_visible: host.show_blood_allowed(sim_world),
            window_mode: combo_sel(host, Id::WindowMode, window_modes.len()),
            ui_scale: combo_sel(host, Id::UiScale, ui_scales.len()),
            render_resolution: combo_sel(host, Id::RenderResolution, render_resolutions.len()),
            texture_resolution: combo_sel(host, Id::TextureResolution, texture_resolutions.len()),
            frame_rate: combo_sel(host, Id::FrameRate, frame_rates.len()),
            texture_filtering: combo_sel(host, Id::TextureFiltering, texture_filterings.len()),
            brightness: combo_sel(host, Id::Brightness, brightnesses.len()),
            show_blood: host.checkbox(Id::ShowBlood),
            quality: Quality::at(combo_sel(host, Id::Quality, qualities.len())).unwrap_or(Quality::Lowest),
            model_detail,
            effect_detail,
            shadows: host.checkbox(Id::Shadows),
            clouds: host.checkbox(Id::Clouds),
            battlefield_ambients: host.checkbox(Id::BattlefieldAmbients),
            hidden_checks: [
                host.checkbox(Id::TrilinearFilter),
                host.checkbox(Id::UnitLighting),
                host.checkbox(Id::FullTextures),
                host.checkbox(Id::WaitForVsync),
                host.checkbox(Id::WeatherEffects),
                host.checkbox(Id::AntiAliasing),
            ],
            music_volume: host.range(Id::MusicVolume).clamp(0, 100),
            music_quality,
            sound_volume: host.range(Id::SoundVolume).clamp(0, 100),
            master_volume: host.range(Id::MasterVolume).clamp(0, 100),
            max_sounds: host.range(Id::MaxSounds).clamp(0, 200),
            ambient_sounds: host.checkbox(Id::AmbientSounds),
            mute_in_background: host.checkbox(Id::MuteInBackground),
            output_device: combo_sel(host, Id::OutputDevice, output_devices.len()),
            side_scroll: host.range(Id::SideScroll).clamp(150, 600),
            grab_scroll: host.range(Id::GrabScroll).clamp(4, 100),
            zoom_out: combo_sel(host, Id::ZoomOut, zoom_outs.len()),
            mouse_sensitivity: host.range(Id::MouseSensitivity).clamp(1, 100),
            right_handed: !host.radio(Id::LeftHanded),
            autosave_minutes: host.range(Id::AutosaveMinutes).clamp(0, 20),
            autosave_count: host.range(Id::AutosaveCount).clamp(1, 100),
        };

        Texts {
            tab: Tab::Video,
            video_tab: read_str(host, string_ids::IDS_VIDEO, sim_world),
            audio_tab: read_str(host, string_ids::IDS_AUDIO, sim_world),
            interface_tab: read_str(host, string_ids::IDS_INTERFACE, sim_world),
            ok: read_str(host, string_ids::IDS_MENU_OK, sim_world),
            cancel: read_str(host, string_ids::IDS_MENU_CANCEL, sim_world),
            restore_defaults: read_str(host, string_ids::IDS_RESET_DEFAULTS, sim_world),
            video_title: read_str(host, string_ids::IDS_VIDEO_SETTINGS, sim_world),
            graphics_options_title: read_str(host, string_ids::IDS_GRAPHICS_OPTIONS, sim_world),
            show_blood: read_str(host, string_ids::IDS_SHOW_BLOOD, sim_world),
            model_detail: read_str(host, string_ids::IDS_MODEL_DETAIL, sim_world),
            effect_detail: read_str(host, string_ids::IDS_EFFECT_DETAIL, sim_world),
            high: read_str(host, string_ids::IDS_MENU_HIGH, sim_world),
            medium: read_str(host, string_ids::IDS_SETUP_MEDIUM, sim_world),
            low: read_str(host, string_ids::IDS_MENU_LOW, sim_world),
            shadows: read_str(host, string_ids::IDS_SHADOWS, sim_world),
            clouds: read_str(host, string_ids::IDS_CLOUDS, sim_world),
            battlefield_ambients: read_str(host, string_ids::IDS_BATTLEFIELD_AMBIENTS, sim_world),
            window_modes,
            ui_scales,
            render_resolutions,
            texture_resolutions,
            frame_rates,
            texture_filterings,
            brightnesses,
            qualities,
            audio_title: read_str(host, string_ids::IDS_MUSIC_SETTINGS, sim_world),
            music_volume: read_str(host, string_ids::IDS_MUSIC_VOLUME, sim_world),
            music_quality: read_str(host, string_ids::IDS_MUSIC_QUALITY, sim_world),
            off: read_str(host, string_ids::IDS_MENU_OFF, sim_world),
            min: read_str(host, string_ids::IDS_MENU_MIN, sim_world),
            max: read_str(host, string_ids::IDS_MENU_MAX, sim_world),
            sound_fx_title: read_str(host, string_ids::IDS_SOUND_EFFECTS_SETTINGS, sim_world),
            sound_volume: read_str(host, string_ids::IDS_SOUND_VOLUME, sim_world),
            test_sound: read_str(host, string_ids::IDS_TEST_SOUND_VOLUME, sim_world),
            master_volume: read_str(host, string_ids::IDS_MASTER_VOLUME, sim_world),
            max_sounds: read_str(host, string_ids::IDS_MAX_NUMBER_OF_SOUNDS, sim_world),
            best: read_str(host, string_ids::IDS_BEST, sim_world),
            performance: read_str(host, string_ids::IDS_PERFORMANCE, sim_world),
            ambient_sounds: read_str(host, string_ids::IDS_AMBIENT_SOUNDS, sim_world),
            mute_in_background: read_str(host, string_ids::IDS_MUTE_IN_BACKGROUND, sim_world),
            output_devices,
            interface_title: read_str(host, string_ids::IDS_INTERFACE_SETTINGS, sim_world),
            side_scroll: read_str(host, string_ids::IDS_SIDE_SCROLL_SPEED, sim_world),
            grab_scroll: read_str(host, string_ids::IDS_GRAB_SCROLL_SPEED, sim_world),
            slow: read_str(host, string_ids::IDS_MENU_SLOW, sim_world),
            fast: read_str(host, string_ids::IDS_MENU_FAST, sim_world),
            mouse_sensitivity: read_str(host, string_ids::IDS_MOUSE_SENSITIVITY, sim_world),
            mouse_orientation: read_str(host, string_ids::IDS_MOUSE_ORIENTATION, sim_world),
            right_handed: read_str(host, string_ids::IDS_RIGHT_HANDED_MOUSE, sim_world),
            left_handed: read_str(host, string_ids::IDS_LEFT_HANDED_MOUSE, sim_world),
            save_options_title: read_str(host, string_ids::IDS_SAVE_OPTIONS, sim_world),
            autosave_freq: read_str(host, string_ids::IDS_AUTOSAVE_FREQUENCY, sim_world),
            autosaves_to_keep: read_str(host, string_ids::IDS_AUTOSAVES_TO_KEEP, sim_world),
            off_number: read_str(host, string_ids::IDS_LOBBY_OFF, sim_world),
            zoom_outs,
            help_video_tab: read_str(host, string_ids::IDS_GO_TO_VIDEO_SETTINGS_SCREEN, sim_world),
            help_audio_tab: read_str(host, string_ids::IDS_GO_TO_AUDIO_SETTINGS_SCREEN, sim_world),
            help_interface_tab: read_str(host, string_ids::IDS_GO_TO_INTERFACE_SETTINGS_SCREEN, sim_world),
            help_window_mode: read_str(host, string_ids::IDS_DISPLAY_HELP, sim_world),
            help_ui_scale: read_str(host, string_ids::IDS_UI_SCALE_HELP, sim_world),
            help_render_res: read_str(host, string_ids::IDS_RENDER_RESOLUTION_HELP, sim_world),
            help_texture_res: read_str(host, string_ids::IDS_TEXTURES_HELP, sim_world),
            help_frame_rate: read_str(host, string_ids::IDS_FRAME_RATE_HELP, sim_world),
            help_filtering: read_str(host, string_ids::IDS_FILTERING_HELP, sim_world),
            help_brightness: read_str(host, string_ids::IDS_BRIGHTNESS_HELP, sim_world),
            help_show_blood: read_str(host, string_ids::IDS_TURN_ON_OR_OFF_BLOOD_EFFECTS, sim_world),
            help_quality: read_str(host, string_ids::IDS_QUALITY_HELP, sim_world),
            help_model_detail: read_str(host, string_ids::IDS_SET_DETAIL_LEVEL_OF_3D, sim_world),
            help_effect_detail: read_str(host, string_ids::IDS_SET_DETAIL_LEVEL_OF_GRAPHIC, sim_world),
            help_shadows: read_str(host, string_ids::IDS_SHOW_SHADOWS, sim_world),
            help_clouds: read_str(host, string_ids::IDS_SHOW_CLOUDS, sim_world),
            help_ambients: read_str(host, string_ids::IDS_SHOW_SHELL_HOLES_AND_BLOOD, sim_world),
            help_music_vol: read_str(host, string_ids::IDS_SET_VOLUME_OF_MUSIC_IN_GAME, sim_world),
            help_music_qual: read_str(host, string_ids::IDS_SET_SOUND_QUALITY_OF_MUSIC, sim_world),
            help_sound_vol: read_str(host, string_ids::IDS_SET_VOLUME_OF_SOUND_EFFECTS_IN_GAME, sim_world),
            help_test_sound: read_str(host, string_ids::IDS_CLICK_THIS_BUTTON_TO_HEAR_SAMPLE, sim_world),
            help_master_vol: read_str(host, string_ids::IDS_MASTER_VOLUME_HELP, sim_world),
            help_max_sounds: read_str(host, string_ids::IDS_SET_MAXIMUM_NUMBER_OF_SOUND, sim_world),
            help_ambient_sounds: read_str(host, string_ids::IDS_TURN_AMBIENT_SOUNDS_ON_OR_OFF, sim_world),
            help_mute_bg: read_str(host, string_ids::IDS_MUTE_IN_BACKGROUND_HELP, sim_world),
            help_output_device: read_str(host, string_ids::IDS_OUTPUT_HELP, sim_world),
            help_side_scroll: read_str(
                host,
                string_ids::IDS_HELP_SET_HOW_FAST_YOU_WANT_GAME_SCREEN_TO_SCROLL,
                sim_world,
            ),
            help_grab_scroll: read_str(
                host,
                string_ids::IDS_HELP_SET_HOW_FAST_YOU_WANT_GAME_SCREEN_TO_SCROLL_2155,
                sim_world,
            ),
            help_zoom_out: read_str(host, string_ids::IDS_ZOOM_OUT_HELP, sim_world),
            help_mouse_sens: read_str(host, string_ids::IDS_SET_HOW_SENSITIVE_YOU_WANT, sim_world),
            help_mouse_orient: read_str(host, string_ids::IDS_SET_WHETHER_YOU_WANT_YOUR_MOUSE, sim_world),
            help_autosave_freq: read_str(host, string_ids::IDS_SET_HOW_OFTEN_IN_GAME, sim_world),
            help_autosave_keep: read_str(host, string_ids::IDS_SET_MAXIMUM_NUMBER_OF_AUTOSAVED, sim_world),
            initial,
            mods: Some(crate::mods::choice()),
        }
    }
}

/// The dialog covers Settings without removing it from the stack. Its Yes callback changes the
/// model on the UI thread, so the graphics thread needs a new snapshot even though the form stayed open.
#[cfg(not(test))]
pub(crate) fn defaults_restored(host: &mut impl SettingsHost, in_game: bool, sim_world: &mut ee_sim::World) {
    // Reading the host takes the mailbox lock for individual controls. Publish only after the read.
    let texts = Texts::read(host, in_game, sim_world);
    super::super::mailbox(|m| queue_restored(m, texts));
}

pub(super) fn queue_restored(m: &mut super::super::mailbox::Mailbox, mut texts: Texts) {
    texts.tab = match m.settings.groups.iter().find_map(|(&group, &enabled)| enabled.then_some(group)) {
        Some(SettingsTab::Audio) => Tab::Audio,
        Some(SettingsTab::Interface) => Tab::Interface,
        _ => Tab::Video,
    };
    texts.mods = None;
    m.opened.push(super::super::mailbox::OpenedTexts::Settings(Box::new(texts)));
}
