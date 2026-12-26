//! The screen's texts and the settings it opens with, read from the UI thread.

use super::*;
use ee_base::string_ids;

/// Initial control values read from the settings model when it opens.
#[derive(Clone, Debug, PartialEq, Eq)]
#[cfg_attr(target_os = "unknown", derive(serde::Deserialize, serde::Serialize))]
#[cfg_attr(target_os = "unknown", serde(default))]
pub struct InitialState {
    pub in_game: bool,
    #[cfg(target_os = "unknown")]
    pub wasd: bool,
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
            #[cfg(target_os = "unknown")]
            wasd: false,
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
    #[cfg(not(target_os = "unknown"))]
    pub mods: Option<crate::mods::Choice>,
}

#[cfg(not(target_os = "unknown"))]
fn combo_sel(host: &mut impl SettingsHost, ctl: Id, max_len: usize) -> usize {
    host.combo_selection(ctl).map(|line| line as usize).filter(|&line| line < max_len).unwrap_or(0)
}

impl Texts {
    /// Reads all localized strings and current control values from `host` (called on the UI thread when form 5 opens).
    #[cfg(not(target_os = "unknown"))]
    pub fn read(host: &mut impl SettingsHost, in_game: bool, sim_world: &mut ee_sim::World) -> Texts {
        let mut texts = Self::from_strings(
            |id| String::from_utf8_lossy(&host.string(id, sim_world)).into_owned(),
            InitialState::default(),
        );
        texts
            .output_devices
            .extend(host.output_devices(sim_world).iter().map(|name| String::from_utf8_lossy(name).into_owned()));
        texts.mods = Some(crate::mods::choice());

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

        texts.initial = InitialState {
            in_game,
            show_blood_visible: host.show_blood_allowed(sim_world),
            window_mode: combo_sel(host, Id::WindowMode, texts.window_modes.len()),
            ui_scale: combo_sel(host, Id::UiScale, texts.ui_scales.len()),
            render_resolution: combo_sel(host, Id::RenderResolution, texts.render_resolutions.len()),
            texture_resolution: combo_sel(host, Id::TextureResolution, texts.texture_resolutions.len()),
            frame_rate: combo_sel(host, Id::FrameRate, texts.frame_rates.len()),
            texture_filtering: combo_sel(host, Id::TextureFiltering, texts.texture_filterings.len()),
            brightness: combo_sel(host, Id::Brightness, texts.brightnesses.len()),
            show_blood: host.checkbox(Id::ShowBlood),
            quality: Quality::at(combo_sel(host, Id::Quality, texts.qualities.len())).unwrap_or(Quality::Lowest),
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
            output_device: combo_sel(host, Id::OutputDevice, texts.output_devices.len()),
            side_scroll: host.range(Id::SideScroll).clamp(150, 600),
            grab_scroll: host.range(Id::GrabScroll).clamp(4, 100),
            zoom_out: combo_sel(host, Id::ZoomOut, texts.zoom_outs.len()),
            mouse_sensitivity: host.range(Id::MouseSensitivity).clamp(1, 100),
            right_handed: !host.radio(Id::LeftHanded),
            autosave_minutes: host.range(Id::AutosaveMinutes).clamp(0, 20),
            autosave_count: host.range(Id::AutosaveCount).clamp(1, 100),
        };

        texts
    }

    /// Labels and line order come from the same string table on both hosts.
    pub fn from_strings(mut string: impl FnMut(u32) -> String, initial: InitialState) -> Self {
        let mut range = |first: u32, last: u32| (first..=last).map(&mut string).collect::<Vec<_>>();
        let window_modes = range(string_ids::IDS_DISPLAY_FULL_SCREEN, string_ids::IDS_DISPLAY_WINDOWED);
        let ui_scales = range(string_ids::IDS_UI_SCALE_AUTO, string_ids::IDS_UI_SCALE_300);
        let render_resolutions = range(string_ids::IDS_RENDER_RESOLUTION_100, string_ids::IDS_RENDER_RESOLUTION_50);
        let texture_resolutions = range(string_ids::IDS_TEXTURES_ORIGINAL, string_ids::IDS_TEXTURES_4X);
        let frame_rates = range(string_ids::IDS_FRAME_RATE_V_SYNC, string_ids::IDS_FRAME_RATE_UNLIMITED);
        let texture_filterings = range(string_ids::IDS_FILTERING_BILINEAR, string_ids::IDS_FILTERING_ANISOTROPIC);
        let brightnesses = range(string_ids::IDS_BRIGHTNESS_70, string_ids::IDS_BRIGHTNESS_130);
        let qualities = range(string_ids::IDS_QUALITY_LOWEST, string_ids::IDS_QUALITY_CUSTOM);
        let zoom_outs = range(string_ids::IDS_ZOOM_OUT_100, string_ids::IDS_ZOOM_OUT_300);

        Texts {
            tab: Tab::Video,
            video_tab: string(string_ids::IDS_VIDEO),
            audio_tab: string(string_ids::IDS_AUDIO),
            interface_tab: string(string_ids::IDS_INTERFACE),
            ok: string(string_ids::IDS_MENU_OK),
            cancel: string(string_ids::IDS_MENU_CANCEL),
            restore_defaults: string(string_ids::IDS_RESET_DEFAULTS),
            video_title: string(string_ids::IDS_VIDEO_SETTINGS),
            graphics_options_title: string(string_ids::IDS_GRAPHICS_OPTIONS),
            show_blood: string(string_ids::IDS_SHOW_BLOOD),
            model_detail: string(string_ids::IDS_MODEL_DETAIL),
            effect_detail: string(string_ids::IDS_EFFECT_DETAIL),
            high: string(string_ids::IDS_MENU_HIGH),
            medium: string(string_ids::IDS_SETUP_MEDIUM),
            low: string(string_ids::IDS_MENU_LOW),
            shadows: string(string_ids::IDS_SHADOWS),
            clouds: string(string_ids::IDS_CLOUDS),
            battlefield_ambients: string(string_ids::IDS_BATTLEFIELD_AMBIENTS),
            window_modes,
            ui_scales,
            render_resolutions,
            texture_resolutions,
            frame_rates,
            texture_filterings,
            brightnesses,
            qualities,
            audio_title: string(string_ids::IDS_MUSIC_SETTINGS),
            music_volume: string(string_ids::IDS_MUSIC_VOLUME),
            music_quality: string(string_ids::IDS_MUSIC_QUALITY),
            off: string(string_ids::IDS_MENU_OFF),
            min: string(string_ids::IDS_MENU_MIN),
            max: string(string_ids::IDS_MENU_MAX),
            sound_fx_title: string(string_ids::IDS_SOUND_EFFECTS_SETTINGS),
            sound_volume: string(string_ids::IDS_SOUND_VOLUME),
            test_sound: string(string_ids::IDS_TEST_SOUND_VOLUME),
            master_volume: string(string_ids::IDS_MASTER_VOLUME),
            max_sounds: string(string_ids::IDS_MAX_NUMBER_OF_SOUNDS),
            best: string(string_ids::IDS_BEST),
            performance: string(string_ids::IDS_PERFORMANCE),
            ambient_sounds: string(string_ids::IDS_AMBIENT_SOUNDS),
            mute_in_background: string(string_ids::IDS_MUTE_IN_BACKGROUND),
            output_devices: vec![string(string_ids::IDS_OUTPUT_SYSTEM_DEFAULT)],
            interface_title: string(string_ids::IDS_INTERFACE_SETTINGS),
            side_scroll: string(string_ids::IDS_SIDE_SCROLL_SPEED),
            grab_scroll: string(string_ids::IDS_GRAB_SCROLL_SPEED),
            slow: string(string_ids::IDS_MENU_SLOW),
            fast: string(string_ids::IDS_MENU_FAST),
            mouse_sensitivity: string(string_ids::IDS_MOUSE_SENSITIVITY),
            mouse_orientation: string(string_ids::IDS_MOUSE_ORIENTATION),
            right_handed: string(string_ids::IDS_RIGHT_HANDED_MOUSE),
            left_handed: string(string_ids::IDS_LEFT_HANDED_MOUSE),
            save_options_title: string(string_ids::IDS_SAVE_OPTIONS),
            autosave_freq: string(string_ids::IDS_AUTOSAVE_FREQUENCY),
            autosaves_to_keep: string(string_ids::IDS_AUTOSAVES_TO_KEEP),
            off_number: string(string_ids::IDS_LOBBY_OFF),
            zoom_outs,
            help_video_tab: string(string_ids::IDS_GO_TO_VIDEO_SETTINGS_SCREEN),
            help_audio_tab: string(string_ids::IDS_GO_TO_AUDIO_SETTINGS_SCREEN),
            help_interface_tab: string(string_ids::IDS_GO_TO_INTERFACE_SETTINGS_SCREEN),
            help_window_mode: string(string_ids::IDS_DISPLAY_HELP),
            help_ui_scale: string(string_ids::IDS_UI_SCALE_HELP),
            help_render_res: string(string_ids::IDS_RENDER_RESOLUTION_HELP),
            help_texture_res: string(string_ids::IDS_TEXTURES_HELP),
            help_frame_rate: string(string_ids::IDS_FRAME_RATE_HELP),
            help_filtering: string(string_ids::IDS_FILTERING_HELP),
            help_brightness: string(string_ids::IDS_BRIGHTNESS_HELP),
            help_show_blood: string(string_ids::IDS_TURN_ON_OR_OFF_BLOOD_EFFECTS),
            help_quality: string(string_ids::IDS_QUALITY_HELP),
            help_model_detail: string(string_ids::IDS_SET_DETAIL_LEVEL_OF_3D),
            help_effect_detail: string(string_ids::IDS_SET_DETAIL_LEVEL_OF_GRAPHIC),
            help_shadows: string(string_ids::IDS_SHOW_SHADOWS),
            help_clouds: string(string_ids::IDS_SHOW_CLOUDS),
            help_ambients: string(string_ids::IDS_SHOW_SHELL_HOLES_AND_BLOOD),
            help_music_vol: string(string_ids::IDS_SET_VOLUME_OF_MUSIC_IN_GAME),
            help_music_qual: string(string_ids::IDS_SET_SOUND_QUALITY_OF_MUSIC),
            help_sound_vol: string(string_ids::IDS_SET_VOLUME_OF_SOUND_EFFECTS_IN_GAME),
            help_test_sound: string(string_ids::IDS_CLICK_THIS_BUTTON_TO_HEAR_SAMPLE),
            help_master_vol: string(string_ids::IDS_MASTER_VOLUME_HELP),
            help_max_sounds: string(string_ids::IDS_SET_MAXIMUM_NUMBER_OF_SOUND),
            help_ambient_sounds: string(string_ids::IDS_TURN_AMBIENT_SOUNDS_ON_OR_OFF),
            help_mute_bg: string(string_ids::IDS_MUTE_IN_BACKGROUND_HELP),
            help_output_device: string(string_ids::IDS_OUTPUT_HELP),
            help_side_scroll: string(string_ids::IDS_HELP_SET_HOW_FAST_YOU_WANT_GAME_SCREEN_TO_SCROLL),
            help_grab_scroll: string(string_ids::IDS_HELP_SET_HOW_FAST_YOU_WANT_GAME_SCREEN_TO_SCROLL_2155),
            help_zoom_out: string(string_ids::IDS_ZOOM_OUT_HELP),
            help_mouse_sens: string(string_ids::IDS_SET_HOW_SENSITIVE_YOU_WANT),
            help_mouse_orient: string(string_ids::IDS_SET_WHETHER_YOU_WANT_YOUR_MOUSE),
            help_autosave_freq: string(string_ids::IDS_SET_HOW_OFTEN_IN_GAME),
            help_autosave_keep: string(string_ids::IDS_SET_MAXIMUM_NUMBER_OF_AUTOSAVED),
            initial,
            #[cfg(not(target_os = "unknown"))]
            mods: None,
        }
    }
}

/// The dialog covers Settings without removing it from the stack. Its Yes callback changes the
/// model on the UI thread, so the graphics thread needs a new snapshot even though the form stayed open.
#[cfg(all(not(test), not(target_os = "unknown")))]
pub(crate) fn defaults_restored(host: &mut impl SettingsHost, in_game: bool, sim_world: &mut ee_sim::World) {
    // Reading the host takes the mailbox lock for individual controls. Publish only after the read.
    let texts = Texts::read(host, in_game, sim_world);
    super::super::mailbox(|m| queue_restored(m, texts));
}

#[cfg(not(target_os = "unknown"))]
pub(super) fn queue_restored(m: &mut super::super::mailbox::Mailbox, mut texts: Texts) {
    texts.tab = match m.settings.groups.iter().find_map(|(&group, &enabled)| enabled.then_some(group)) {
        Some(SettingsTab::Audio) => Tab::Audio,
        Some(SettingsTab::Interface) => Tab::Interface,
        _ => Tab::Video,
    };
    texts.mods = None;
    m.opened.push(super::super::mailbox::OpenedTexts::Settings(Box::new(texts)));
}
