use super::*;

#[test]
fn elevation_and_terrain_project_only_inside_the_inclusive_view() {
    use super::super::editor_elevation::BrushPick;
    let view = [1., 2., 5., 6.];
    let outside = BrushPick::Tile.project([0., 3.], view, || unreachable!(), || unreachable!());
    assert_eq!(outside, None);
    let tile = BrushPick::Tile.project([5., 6.], view, || [12, -3], || unreachable!());
    assert_eq!(tile, Some(([12., -3.], false)));
    let ground = BrushPick::Ground { centered: true }.project([1., 2.], view, || unreachable!(), || [1.5, 2.75]);
    assert_eq!(ground, Some(([1.5, 2.75], true)));
}

#[test]
fn float_text_prints_as_the_crt() {
    let t = |f: &str, v: f64| String::from_utf8(c_float_text(f.as_bytes(), v)).unwrap();
    assert_eq!(t("%2.0f", 3.0), " 3");
    assert_eq!(t("%2.0f", 120.0), "120");
    assert_eq!(t("%#2.1f", 0.5), "0.5");
    assert_eq!(t("%#2.0f", 7.0), "7.");
    assert_eq!(t("%g", 200.0), "200");
    assert_eq!(t("%g", 0.25), "0.25");
    assert_eq!(t("%g", 1234567.0), "1.23457e+06");
    assert_eq!(t("%g", 0.0001), "0.0001");
    assert_eq!(t("%g", 0.00001), "1e-05");
    assert_eq!(t("%g", 0.0), "0");
    assert_eq!(t("%g", -2.5), "-2.5");
    assert_eq!(t("x%5.1f%%", 2.25), "x  2.2%");
    assert_eq!(t("%-5.1f|", 1.0), "1.0  |");
    assert_eq!(t("%05.1f", -1.0), "-01.0");
}

#[test]
fn map_seed_uses_the_first_draw_even_at_clock_wrap() {
    assert_eq!(map_seed(u32::MAX), 1079);
    assert_eq!(map_seed(0), 1179);
    assert_eq!(map_seed(1), 1278);
}
