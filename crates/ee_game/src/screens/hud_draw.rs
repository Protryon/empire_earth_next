//! Selection box geometry for the world renderer and its immediate line fallback.

use ee_base::math::types::Ge2DPoint;
use ee_render::ge::list2d::{self, Cmd, Color, Shape};

pub fn draw(cmd: Cmd) -> i64 {
    match ee_ui::draw2d::target() {
        Some(t) => list2d::draw(t, &cmd) as i64,
        None => 0,
    }
}

/// A temporary line from `start` to `end` in a colour drawn (`GELine l; l.SetStartPoint; l.SetEndPoint; l.SetColor;
/// Draw(&l, 1)`).
pub fn line(start: Ge2DPoint, end: Ge2DPoint, color: Color) -> i64 {
    let Some(mut s) = Shape::line() else { return 0 };
    s.set_point(0, start).set_point(1, end).set_color(color);
    draw(Cmd::Lines(s.handle(), 1))
}

/// The box selection's eight lines (`EEUICSelectUnits`' `GELine[8]`: four black shadow lines, then four white),
/// each from `f[i * 4..i * 4 + 4]` (start x, y, end x, y), drawn in that order -> the last draw's result.
pub fn select_box(f: &[f32]) -> i64 {
    if f.len() >= 32 {
        let mut segments = [[0.0f32; 4]; 8];
        for (i, seg) in segments.iter_mut().enumerate() {
            seg.copy_from_slice(&f[i * 4..i * 4 + 4]);
        }
        if crate::gamecpp::ro_models::record_selection_box(&segments) {
            return 0;
        }
    }
    let mut result = 0;
    for i in 0..8 {
        let p = &f[i * 4..i * 4 + 4];
        let color = if i < 4 { [0.0, 0.0, 0.0] } else { [1.0, 1.0, 1.0] };
        result = line(Ge2DPoint { x: p[0], y: p[1] }, Ge2DPoint { x: p[2], y: p[3] }, color);
    }
    result
}
