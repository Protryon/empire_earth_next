use super::*;

fn controls(checks: [bool; 9], model: DetailLevel, effect: DetailLevel) -> EeScreensGraphics {
    EeScreensGraphics { checks, model: model.as_flags(), effect: effect.as_flags() }
}

#[test]
fn every_preset_matches_itself() {
    for q in [Quality::Lowest, Quality::Low, Quality::Medium, Quality::High, Quality::Highest] {
        let p = q.preset().unwrap();
        let g = controls(p.checks, p.model, p.effect);
        // presets 1 and 2 share nothing, but 0 and 1 differ only in their detail levels
        assert_eq!(Quality::of(&g), q);
    }
}

#[test]
fn no_radio_checked_agrees_with_any_level() {
    let p = Quality::Low.preset().unwrap();
    let g = EeScreensGraphics { checks: p.checks, model: [false; 3], effect: [false; 3] };
    // presets 0 and 1 have the same check boxes: the first one wins
    assert_eq!(Quality::of(&g), Quality::Lowest);
}

#[test]
fn two_checked_radios_of_different_levels_match_nothing() {
    let p = Quality::Highest.preset().unwrap();
    let mut g = controls(p.checks, DetailLevel::High, DetailLevel::High);
    g.model = [true, true, false];
    assert_eq!(Quality::of(&g), Quality::Custom);
}

#[test]
fn custom_when_a_check_box_differs() {
    let p = Quality::High.preset().unwrap();
    let mut checks = p.checks;
    checks[7] = true; // weather effects: on in no preset
    assert_eq!(Quality::of(&controls(checks, p.model, p.effect)), Quality::Custom);
}

#[test]
fn the_combo_box_has_five_presets_and_custom() {
    assert!(Quality::Custom.preset().is_none());
    assert_eq!((Quality::at(3), Quality::at(5), Quality::at(6)), (Some(Quality::High), Some(Quality::Custom), None));
    assert!(Quality::ALL.iter().enumerate().all(|(line, quality)| quality.line() as usize == line));
}

#[test]
fn detail_and_texture_lines() {
    use DetailLevel::{High, Low, Medium};
    assert_eq!([0, 1, 2, -1, 7].map(DetailLevel::of_setting), [Low, Medium, High, High, High]);
    assert_eq!([texture_resolution_line(0), texture_resolution_line(2), texture_resolution_line(4)], [0, 1, 2]);
    assert_eq!(texture_resolution_line(3), 0);
}

#[test]
fn graphics_show_follows_the_settings() {
    let s = EeScreensGraphicsSettings {
        trilinear_filter: true,
        wait_for_vsync: true,
        mip_levels_to_drop: 0,
        terrain_mip_levels_to_drop: 1,
        texture_resolution: 4,
        model_detail: 1,
        effect_detail: 9,
        ..Default::default()
    };
    let p = graphics_show(&s);
    assert_eq!(p.checks, [true, false, false, true, false, false, false, false, false]);
    assert_eq!((p.texture_line, p.model, p.effect), (2, DetailLevel::Medium, DetailLevel::High));
    let s = EeScreensGraphicsSettings { terrain_mip_levels_to_drop: 0, ..s };
    assert!(graphics_show(&s).checks[2]);
}

#[test]
fn nearest_line_takes_the_first_of_equals() {
    let t = ValueList::UiScale.values();
    assert_eq!(nearest_line(t, 0), 0);
    assert_eq!(nearest_line(t, 112), 1); // 100 and 125: 12 against 13
    assert_eq!(nearest_line(t, 225), 5); // 200 and 250 equally near: the first
    assert_eq!(nearest_line(t, 1000), 7);
    let t = ValueList::FrameRate.values();
    assert_eq!(nearest_line(t, -5), 3); // -1, unlimited
    assert_eq!(nearest_line(t, 90), 1); // 60 and 120 equally near
}

#[test]
fn nearest_line_wraps_as_the_cpp() {
    // labs(LONG_MIN) is LONG_MIN under -fwrapv: the most negative distance, so nearest
    let t = ValueList::WindowMode.values();
    assert_eq!(nearest_line(t, i32::MIN + 1), 1); // 1 - (MIN + 1) wraps to MIN
    assert_eq!(nearest_line(t, i32::MIN), 0); // 0 - MIN = MIN; 1 - MIN wraps to MIN + 1 (positive after abs)
}

#[test]
fn line_values() {
    let t = ValueList::Brightness.values();
    assert_eq!(line_value(t, 0), Some(70));
    assert_eq!(line_value(t, 6), Some(130));
    assert_eq!(line_value(t, 7), None);
    assert_eq!(line_value(t, u32::MAX), None);
}
