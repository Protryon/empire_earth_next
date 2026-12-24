//! mini_map_calls.rs over the recording fake: each body's C++ calls, in the C++ order.

use super::*;
use crate::ui_host::game_cpp::Fake;

#[test]
fn map_bounds_use_the_sampled_projection_and_dimensions() {
    let mut matrix = ee_base::math::types::GeTransformation { m: [[0.; 4]; 4] };
    matrix.m[0] = [1., 0., 0., 3.];
    matrix.m[1] = [0., 1., 0., -2.];
    let map = EeScreensMiniMapUpdate { width: 32, height: 48, size: 80, ..Default::default() };
    assert_eq!(update_bounds(map, &matrix), [3.5, 46.5, 82.5, 29.5]);
}

/// The map's edges where it is laid out.
const BOUNDS: GeRectangle = GeRectangle { left: 0.0, top: 0.0, right: 127.0, bottom: 127.0 };

fn hud_event(button: ee_iced::MinimapButton) -> ee_iced::MinimapEvent {
    ee_iced::MinimapEvent { u: 0.25, v: 0.75, button, drag: false, shift: true, ctrl: true, alt: true }
}

#[test]
fn hud_uses_the_visible_map_size_and_captured_modifiers() {
    use ee_iced::MinimapButton;
    let mut f = Fake::default();
    f.answer("mm_window_width", &[1600, 1600]).answer("mm_window_height", &[1200, 1200]);
    let size = (128.0 / 800.0, 128.0 / 600.0);
    let click = hud_event(MinimapButton::Right);
    assert_eq!(
        hud_target(&mut f, None, &BOUNDS, click, size, 2.0, crate::sim_world::cell(), &ee_sim::World::new()),
        Some(HudTarget::Queued(MinimapAction::Order { point: Ge2DPoint { x: 31.0, y: 95.0 }, modifiers: 7 }))
    );
    let drag = ee_iced::MinimapEvent { u: -0.5, v: 2.0, drag: true, ..hud_event(MinimapButton::Left) };
    assert_eq!(
        hud_target(&mut f, None, &BOUNDS, drag, size, 2.0, crate::sim_world::cell(), &ee_sim::World::new()),
        Some(HudTarget::Queued(MinimapAction::Camera(Ge2DPoint { x: 0.0, y: 127.0 })))
    );
    assert!(!f.calls().contains("mm_modifiers"));
    assert!(!f.calls().contains("mm_mouse"));
    assert_eq!(
        hud_target(&mut f, None, &BOUNDS, click, size, 0.0, crate::sim_world::cell(), &ee_sim::World::new()),
        None
    );
}

/// The same place on the map gives the same tile at every window size, the one a camera click there goes to.
#[test]
fn hud_flare_hits_the_clicked_tile_at_every_window_size() {
    let mut inverse = ee_base::math::types::GeTransformation::default();
    inverse.m[0] = [1., 0., 0., 5.5];
    inverse.m[1] = [0., 2., 0., -2.5];
    let size = (128.0 / 800.0, 128.0 / 600.0);
    for (width, height, border) in [(800, 600, 2.0), (1024, 768, 2.56), (1600, 1200, 4.0)] {
        let target = |f: &mut Fake, button| {
            f.answer("mm_window_width", &[width]).answer("mm_window_height", &[height]);
            f.answer("mm_tile_exists", &[1]);
            hud_target(
                f,
                Some(&inverse),
                &BOUNDS,
                hud_event(button),
                size,
                border,
                crate::sim_world::cell(),
                &ee_sim::World::new(),
            )
        };
        let mut f = Fake::default();
        f.answer("mm_pointer", &[PointerShape::Flare as i64]);
        let flare = target(&mut f, ee_iced::MinimapButton::Left);
        assert_eq!(flare, Some(HudTarget::Flare { x: 35, y: 185 }), "{width} x {height}");
        let Some(HudTarget::Queued(MinimapAction::Camera(point))) =
            target(&mut Fake::default(), ee_iced::MinimapButton::Left)
        else {
            panic!("no camera move")
        };
        let matrix = MM_ENTRIES.map(|(row, column)| inverse.m[row as usize][column as usize]);
        assert_eq!(flare_tile(&matrix, [point.x, point.y]), (35, 185), "{width} x {height}");
    }
}

#[test]
fn hud_flare_only_targets_valid_tiles() {
    let mut f = Fake::default();
    f.answer("mm_window_width", &[800; 4])
        .answer("mm_window_height", &[600; 4])
        .answer("mm_pointer", &[PointerShape::Flare as i64; 4])
        .answer("mm_tile_exists", &[1, 0]);
    let click = hud_event(ee_iced::MinimapButton::Left);
    let size = (128.0 / 800.0, 128.0 / 600.0);
    let world = &ee_sim::World::new();
    // no map yet
    assert_eq!(hud_target(&mut f, None, &BOUNDS, click, size, 2.0, crate::sim_world::cell(), world), None);
    let mut inverse = ee_base::math::types::GeTransformation::default();
    inverse.m[0] = [1., 0., 0., 5.5];
    inverse.m[1] = [0., 2., 0., -2.5];
    let hit = Some(HudTarget::Flare { x: 35, y: 185 });
    assert_eq!(hud_target(&mut f, Some(&inverse), &BOUNDS, click, size, 2.0, crate::sim_world::cell(), world), hit);
    assert_eq!(hud_target(&mut f, Some(&inverse), &BOUNDS, click, size, 2.0, crate::sim_world::cell(), world), None);
    let drag = ee_iced::MinimapEvent { drag: true, ..click };
    assert_eq!(hud_target(&mut f, Some(&inverse), &BOUNDS, drag, size, 2.0, crate::sim_world::cell(), world), None);
    assert_eq!(f.calls().matches("mm_tile_exists(35, 185)").count(), 2);
}
