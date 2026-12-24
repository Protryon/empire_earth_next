//! settings.rs over a mock config.yaml and string members: the reads, the defaults written back in the rows' order,
//! the ranges and clamps, the percents, the writes.

use crate::app::game_options::{self, EeAppOptionsLimits};
use crate::app::settings::*;
use std::collections::BTreeMap;

#[derive(Default)]
struct File {
    values: BTreeMap<(String, String), Vec<u8>>,
    writes: Vec<String>,
}

impl File {
    fn put(&mut self, block: &str, key: &str, v: &str) {
        self.values.insert((block.into(), key.into()), v.as_bytes().to_vec());
    }
    fn get(&self, block: &str, key: &str) -> Option<String> {
        self.values.get(&(block.into(), key.into())).map(|v| String::from_utf8(v.clone()).unwrap())
    }
}

impl Config for File {
    fn get_int(&mut self, block: &str, key: &str) -> Option<i32> {
        let v = self.get(block, key)?;
        match v.as_str() {
            "true" => Some(1),
            "false" => Some(0),
            t => t.parse().ok(),
        }
    }
    fn get_string(&mut self, block: &str, key: &str) -> Option<Vec<u8>> {
        self.values.get(&(block.into(), key.into())).cloned()
    }
    fn set_int(&mut self, block: &str, key: &str, value: i32) -> bool {
        self.writes.push(format!("{block}.{key}"));
        self.put(block, key, &value.to_string());
        true
    }
    fn set_bool(&mut self, block: &str, key: &str, value: bool) -> bool {
        self.writes.push(format!("{block}.{key}"));
        self.put(block, key, if value { "true" } else { "false" });
        true
    }
    fn set_string(&mut self, block: &str, key: &str, value: &[u8]) -> bool {
        self.writes.push(format!("{block}.{key}"));
        self.values.insert((block.into(), key.into()), value.to_vec());
        true
    }
}

fn records() -> Records {
    let limits = EeAppOptionsLimits { epochs: 15, ..Default::default() };
    let mut options = game_options::options_default(&limits);
    last_options_default(&mut options, 15);
    Records { settings: EeAppSettingsFields::default(), texts: Default::default(), options, map_type: Vec::new() }
}

#[test]
fn audio_device_decoding_stays_within_the_field_and_ignores_trailing_bytes() {
    let mut settings = EeAppSettingsFields { audio_device: [b'x' as _; 128], ..Default::default() };
    assert_eq!(audio_device_name(&settings), "x".repeat(128));
    settings.audio_device[1] = 0;
    settings.audio_device[2] = 0xff_u8 as _;
    assert_eq!(audio_device_name(&settings), "x");
    settings.audio_device[0] = 0xff_u8 as _;
    assert_eq!(audio_device_name(&settings), "");
}

#[test]
fn each_config_pass_updates_only_its_own_scalar_record() {
    let mut file = File::default();
    let defaults = records();
    let mut current = defaults.clone();
    file.put("game_options", "unit_limit", "600");
    file.put("display", "window_width", "1280");
    read(&mut file, &mut current, &defaults, false);
    assert_eq!(current.settings.window_width, 1280);
    assert_eq!(current.options, defaults.options);
    let settings = current.settings;
    read(&mut file, &mut current, &defaults, true);
    assert_eq!(current.settings, settings);
    assert_eq!(current.options.unit_limit, 600);
    assert_eq!(defaults.options.unit_limit, 2_000);
}

#[test]
fn an_empty_file_gets_every_default_in_the_rows_order() {
    let mut f = File::default();
    let mut s = records();
    let mut d = records();
    d.texts.player_name = b"Unknown".to_vec();
    s.settings.model_detail = 0;
    read(&mut f, &mut s, &d, false);
    read(&mut f, &mut s, &d, true);
    assert_eq!(s.settings, EeAppSettingsFields::default());
    assert_eq!(f.writes.len(), 61 + 18); // the game options' rows: the original's 17, the port's Lock Difficulty
    assert_eq!(&f.writes[..3], &["player.name", "player.computer_difficulty", "display.screen"]);
    assert_eq!(f.writes[61], "game_options.map.size");
    assert_eq!(f.get("display", "window_width").unwrap(), "0");
    assert_eq!(f.get("display", "window_height").unwrap(), "0");
    assert_eq!(f.get("player", "name").unwrap(), "Unknown");
    assert_eq!(f.get("audio", "sound_volume").unwrap(), "100");
    assert_eq!(f.get("audio.music", "volume").unwrap(), "65");
    assert_eq!(f.get("input", "mouse_sensitivity").unwrap(), "31");
    assert_eq!(f.get("debug", "game_log").unwrap(), "true");
    // Model-backed screens have no toolkit control path to enable.
    assert!(f.get("ui_iced", "main_menu").is_none());
    assert!(f.get("ui_iced", "modal_dialog").is_none());
    assert!(f.get("render", "engine").is_none());
    assert!(f.get("ui_iced", "hud").is_none());

    assert_eq!(f.get("game_options", "unit_limit").unwrap(), "2000");
    assert_eq!(f.get("game_options.epochs", "end").unwrap(), "14");
}

#[test]
fn stale_screen_flags_are_ignored_and_omitted_on_save() {
    let d = records();
    let mut s = records();
    let mut f = File::default();
    let retired = [
        "hud",
        "settings",
        "scenario_editor",
        "lan_lobby",
        "won_internet",
        "won_dialogs",
        "won_staging",
        "editor_subscreens",
        "editor_triggers",
    ];
    for key in retired {
        f.put("ui_iced", key, "false");
    }
    read(&mut f, &mut s, &d, false);
    let mut saved = File::default();
    assert_eq!(write(&mut saved, &s, false), 0);
    for key in retired {
        assert!(saved.get("ui_iced", key).is_none());
    }
}

#[test]
fn legacy_render_engine_key_is_accepted_ignored_and_never_written_back() {
    let d = records();
    for word in ["wgpu", " Classic ", "WGPU", "dx7"] {
        let mut f = File::default();
        f.put("render", "engine", word);
        let mut s = records();
        read(&mut f, &mut s, &d, false);
        assert!(
            !f.writes.contains(&"render.engine".to_string()),
            "legacy render.engine={word:?} must be accepted without writing back"
        );
    }
    let mut f = File::default();
    let s = records();
    assert_eq!(write(&mut f, &s, false), 0);
    assert!(f.get("render", "engine").is_none(), "write must not emit legacy render.engine");
}

#[test]
fn values_out_of_range_are_defaults_and_clamped_ones_the_limit() {
    let mut f = File::default();
    f.put("display", "window_mode", "5");
    f.put("graphics.mip_levels_to_drop", "textures", "20");
    f.put("graphics.mip_levels_to_drop", "terrain", "-4");
    f.put("graphics", "model_detail", "-5");
    f.put("graphics", "effect_detail", "9");
    f.put("audio", "sound_volume", "150");
    f.put("audio", "max_sounds", "-20");
    f.put("camera", "zoom_lock", "-12");
    f.put("display.resolution", "width", "abc");
    f.put("audio", "device", "Speakers (Foo)");
    f.put("graphics", "shadows", "0");
    let mut s = records();
    let d = records();
    read(&mut f, &mut s, &d, false);
    assert_eq!(s.settings.window_mode, 0);
    assert_eq!((s.settings.mip_levels_to_drop, s.settings.terrain_mip_levels_to_drop), (8, 0));
    // a clamp's minimum "any" keeps a low value; the maximum clamps a high one
    assert_eq!((s.settings.model_detail, s.settings.effect_detail), (-5, 2));
    assert_eq!(s.settings.sound_volume, 1.0);
    assert_eq!(s.settings.max_number_of_sounds, 0.0);
    assert_eq!(s.settings.zoom_lock, -12.0f32 * 0.01);
    assert_eq!(s.settings.game_window_width, 800);
    assert!(!s.settings.display_shadows);
    let device: Vec<u8> = s.settings.audio_device.iter().take_while(|&&c| c != 0).map(|&c| c as u8).collect();
    assert_eq!(device, b"Speakers (Foo)");
    // the clamped values were read (not written back), the out-of-range ones were
    assert!(!f.writes.contains(&"graphics.mip_levels_to_drop.textures".to_string()));
    assert!(f.writes.contains(&"display.window_mode".to_string()));
    assert_eq!(f.get("display", "window_mode").unwrap(), "0");
}

#[test]
fn writes_take_whole_percents_and_flags() {
    let mut f = File::default();
    let mut s = records();
    s.texts.last_game_file = b"x.ees".to_vec();
    s.settings.mouse_sensitivity = 0.3125;
    s.settings.side_scroll_speed = 3.33;
    s.settings.game_log = 5;
    s.settings.sound_volume = 2.5;
    assert_eq!(write(&mut f, &s, false), 0);
    assert_eq!(f.get("input", "mouse_sensitivity").unwrap(), "31");
    assert_eq!(f.get("input.scroll", "side_speed").unwrap(), "333");
    assert_eq!(f.get("debug", "game_log").unwrap(), "true");
    // the clamp applies to writes too
    assert_eq!(f.get("audio", "sound_volume").unwrap(), "100");
    assert_eq!(f.get("recent", "game_file").unwrap(), "x.ees");
    assert_eq!(f.writes.len(), 61);
}

/// Each text's row reads and writes its own field, up to the first NUL.
#[test]
fn each_text_has_a_row_of_its_own() {
    let rows = [
        ("player", "name"),
        ("network", "host_game_name"),
        ("ai", "scenario_engine"),
        ("recent", "game_file"),
        ("recent", "scenario_file"),
        ("recent", "quick_save"),
        ("recent", "auto_save"),
        ("game_options.map", "type"),
    ];
    let mut f = File::default();
    for (block, key) in rows {
        f.put(block, key, &format!("{block}.{key}\0rest"));
    }
    let mut s = records();
    for game_options in [false, true] {
        read(&mut f, &mut s, &records(), game_options);
    }
    let t = &s.texts;
    let fields = [
        &t.player_name,
        &t.host_game_name,
        &t.scenario_ai,
        &t.last_game_file,
        &t.last_scenario_file,
        &t.last_quick_save,
        &t.last_auto_save,
        &s.map_type,
    ];
    let mut saved = File::default();
    for game_options in [false, true] {
        assert_eq!(write(&mut saved, &s, game_options), 0);
    }
    for ((block, key), field) in rows.into_iter().zip(fields) {
        assert_eq!(field, format!("{block}.{key}").as_bytes());
        assert_eq!(saved.get(block, key).unwrap(), format!("{block}.{key}"));
    }
}

#[test]
fn after_load_fixes_the_texture_resolution_and_the_switches() {
    let d = EeAppSettingsFields::default();
    let mut s = EeAppSettingsFields { texture_resolution: 3, window_mode: 1, frame_rate_limit: 60, ..d };
    s.game_bit_depth = 16;
    s.l540 = 7;
    assert!(after_load(&mut s, &d, true));
    assert_eq!((s.texture_resolution, s.game_bit_depth, s.texture_bit_depth, s.l540), (0, 32, 32, 0));
    assert!(!s.show_blood && !s.full_screen && !s.wait_for_vsync);
    let mut s = EeAppSettingsFields { texture_resolution: 4, ..d };
    assert!(!after_load(&mut s, &d, false));
    assert!(s.show_blood && s.wait_for_vsync);
    // The presentation harness keeps mode zero windowed for concurrent game clients.
    assert_eq!(s.full_screen, !cfg!(feature = "test_profile"));
}

#[test]
fn pinned_window_size_respects_fullscreen_and_explicit_dimensions() {
    let mut f = File::default();
    f.put("display", "window_width", "1024");
    f.put("display", "window_height", "768");
    let mut s = records();
    let d = records();
    read(&mut f, &mut s, &d, false);
    assert_eq!((s.settings.window_width, s.settings.window_height), (1024, 768));

    // Fullscreen ignores the windowed pin
    assert_eq!(pinned_window_size(&s.settings, false), None);

    // Windowed with both positive dimensions uses the exact pin
    assert_eq!(pinned_window_size(&s.settings, true), Some((1024, 768)));
    assert_eq!(window_client_size(&s.settings, Some((1920, 1080))), Some((1024, 768)));

    // Missing or zero dimension falls back to auto (None)
    s.settings.window_height = 0;
    assert_eq!(pinned_window_size(&s.settings, true), None);
    assert_eq!(pinned_window_size(&EeAppSettingsFields::default(), true), None);
    assert_eq!(window_client_size(&s.settings, Some((1920, 1080))), Some((1536, 864)));
    assert_eq!(window_client_size(&s.settings, None), None);
}

/// The settings' OK once gave the game 80% of the display instead of its pinned window's size.
#[test]
fn a_pinned_window_is_the_game_s_size_after_the_settings_too() {
    let display = ee_render::renderer::modes::DisplayInfo { logical: Some((1920, 1080)), pixels: Some((1920, 1080)) };
    let mut s = EeAppSettingsFields::default();
    let mut size = |width, height| {
        (s.window_width, s.window_height) = (width, height);
        game_size(&s, 100, true, &display)
    };
    // no mode has the second one: the game is 800 by 600 in it, as at the start
    assert_eq!([size(1152, 864), size(1100, 700)], [(1152, 864), (800, 600)]);
    assert_eq!(size(0, 0), (1536, 864));
}
