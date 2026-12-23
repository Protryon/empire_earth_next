use super::*;

#[test]
fn the_control_table() {
    // EECreateGameSettingsEvent's cases, and nothing else
    let mine: Vec<u32> = (0..300).filter(|&i| SettingsEvent::of_control(i).is_some()).collect();
    let mut want: Vec<u32> = vec![46, 47, 48, 49, 50, 72, 73, 74, 75, 76, 77, 78, 84, 214, 215, 216, 217, 218];
    want.extend(220..=239);
    want.extend([250, 251]);
    assert_eq!(mine, want);
    assert_eq!(SettingsEvent::of_control(45), None); // the OK button's: the open events hang it
    assert_eq!(SettingsEvent::of_control(219), None); // Custom
    assert_eq!(SettingsEvent::of_control(77), Some(SettingsEvent::MusicQuality));
    assert_eq!(SettingsEvent::of_control(251), Some(SettingsEvent::DetailChanged));
    assert_eq!([0x0500, 0x0514, 0x0601].map(SettingsEvent::from_number), [None; 3]);
}

#[test]
fn a_device_name_ends_at_its_first_zero() {
    assert_eq!(ee_base::ustring::until_nul(b"dev\0rest"), b"dev");
    assert_eq!(ee_base::ustring::until_nul(b"dev"), b"dev");
}

#[test]
fn the_settings_size_as_a_mode() {
    let r = EeScreensSettingsRecord {
        game_window_width: 1600,
        game_window_height: 900,
        game_bit_depth: 32,
        ..Default::default()
    };
    assert_eq!(settings_mode(&r), EeScreensVideoMode { width: 1600, height: 900, refresh_rate: 0, bit_count: 32 });
}
