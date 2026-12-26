//! The geometry of the units' marks: a world point in window coordinates, the bars' sizes from the window, a unit bar's
//! origin and its stretches (what is left and the rest, each a body and an end at least a pixel wide), an object's
//! health bar, the bar tags' world points, the outline of a building being placed and the labels' places.
//!
//! This is the renderer's, not the simulation's: nothing here is simulation state.

use ee_base::math::types::{Ge2DPoint, Ge3DPoint, GeRectangle, GeTransformation};
use ee_base::math::um::floor;
use ee_sim::geom::viewport::GeViewport;

use crate::scene::draw_names::LabelFont;

/// `kBarFraction`: the filled part's share of a bar's own width.
pub const BAR_FRACTION: f32 = 0.75;

/// `GetScreenPoint`: `point` through the camera's inverse, normalised (perspective or orthographic), to the game
/// view's window coordinates.
pub fn screen_point(vp: &GeViewport, orthographic: bool, point: Ge3DPoint) -> Ge2DPoint {
    let c = vp.camera_inverse.apply_point(point);
    let (nx, ny, mut w);
    if !orthographic {
        nx = c.x * vp.perspective_scale;
        ny = c.z * vp.perspective_scale;
        w = c.y;
    } else {
        nx = c.x * vp.orthographic_scale;
        ny = c.z * vp.orthographic_scale;
        w = 1.0;
    }
    if w < 0.0 {
        w = -w;
    }
    if w != 0.0 {
        w = 1.0 / w;
    } else {
        w = 1.0;
    }
    Ge2DPoint {
        x: w * (vp.half_width * nx) + (vp.x_center - vp.view_rectangle.left),
        y: vp.y_center - vp.view_rectangle.top - ny * vp.half_width * w,
    }
}

/// `DrawBar`'s bar tag in the world: the unit's bar offset scaled by its size, through its transformation.
pub fn unit_bar_point(transformation: &GeTransformation, bar: Ge3DPoint, scale: f32) -> Ge3DPoint {
    let offset = Ge3DPoint { x: bar.x * scale, y: bar.y * scale, z: bar.z * scale };
    transformation.apply_point(offset)
}

/// `DrawObjectBars`' bar tag in the world: the object's location plus its bar offset scaled by its model scale.
pub fn object_bar_point(location: Ge3DPoint, bar: Ge3DPoint, scale: f32) -> Ge3DPoint {
    Ge3DPoint { x: location.x + bar.x * scale, y: location.y + bar.y * scale, z: location.z + bar.z * scale }
}

/// The bars' size for a frame (`sBarWidth`, `sBarHeight`, `sBarStep`).
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct BarSizes {
    pub width: u32,
    pub height: f32,
    pub step: f32,
}

impl Default for BarSizes {
    /// The unit's initial values (.data).
    fn default() -> Self {
        BarSizes { width: 24, height: 2.0, step: 5.0 }
    }
}

/// `DrawBars`' sizes from the window's size.
pub fn bar_sizes(window_width: u32, window_height: u32) -> BarSizes {
    let width = floor(24.0 * (window_width as f32 / 1024.0)).max(24);
    let scale = window_height as f32 * 0.0013020834;
    let height = if 2.0 < scale * 2.0 { scale * 2.0 } else { 2.0 };
    let step = if 5.0 < scale * 5.0 { scale * 5.0 } else { 5.0 };
    BarSizes { width: width as u32, height, step }
}

/// A bar over a unit or an object, by what is left: all of it, a part, nothing. `T` is what is drawn for a stretch.
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Bar<T> {
    Full(T),
    Partial { filled: T, empty: T },
    Empty(T),
}

/// A stretch of a unit's bar: its body, and the end that is shaded towards it.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct BarStretch {
    pub body: GeRectangle,
    pub end: GeRectangle,
}

fn rect(left: f32, top: f32, right: f32, bottom: f32) -> GeRectangle {
    GeRectangle { bottom, left, right, top }
}

/// `max(width, 1)`: a rectangle under a pixel wide grows to one (`GetWidth() < 1`).
fn at_least_a_pixel(mut r: GeRectangle) -> GeRectangle {
    if r.right - r.left < 1.0 {
        r.right = r.left + 1.0;
    }
    r
}

/// `DrawBar`'s origin: the screen point of the bar tag moved left by half a bar and up by `row` steps, floored.
pub fn bar_origin(screen: Ge2DPoint, row: i32, sizes: &BarSizes) -> Ge2DPoint {
    let x = screen.x - (sizes.width / 2) as f32;
    let y = screen.y - row as f32 * sizes.step;
    Ge2DPoint { x: floor(x) as f32, y: floor(y) as f32 }
}

/// `DrawBar`'s rectangles from its origin and fraction.
pub fn unit_bar(origin: Ge2DPoint, fraction: f32, sizes: &BarSizes) -> Bar<BarStretch> {
    let w = sizes.width as f32;
    let (x, y) = (origin.x, origin.y);
    let whole = || {
        let body = rect(x, y, w * BAR_FRACTION + x, y + sizes.height);
        BarStretch { body, end: rect(body.right, body.top, w + x, body.bottom) }
    };
    if fraction >= 1.0 {
        Bar::Full(whole())
    } else if fraction != 0.0 {
        let bar = at_least_a_pixel(rect(x, y, w * BAR_FRACTION * fraction + x, y + sizes.height));
        let back = at_least_a_pixel(rect(bar.right, bar.top, w * fraction + x, bar.bottom));
        let rest =
            at_least_a_pixel(rect(back.right, back.top, (w - w * fraction) * BAR_FRACTION + back.right, back.bottom));
        let rest_back = rect(rest.right, rest.top, w + x, rest.bottom);
        Bar::Partial { filled: BarStretch { body: bar, end: back }, empty: BarStretch { body: rest, end: rest_back } }
    } else {
        Bar::Empty(whole())
    }
}

/// `DrawObjectBars`' rectangles from the screen point of the object's bar tag (not floored) and its health.
pub fn object_bar(screen: Ge2DPoint, health: f32, sizes: &BarSizes) -> Bar<GeRectangle> {
    let w = sizes.width as f32;
    let x = screen.x - (sizes.width / 2) as f32;
    let y = screen.y - sizes.step;
    if health >= 1.0 {
        Bar::Full(rect(x, y, w + x, y + sizes.height))
    } else if health != 0.0 {
        let filled = rect(x, y, w * health + x, y + sizes.height);
        Bar::Partial { filled, empty: rect(filled.right, filled.top, w + filled.left, filled.bottom) }
    } else {
        Bar::Empty(rect(x, y, w + x, y + sizes.height))
    }
}

/// `sSelectionSizes`: the largest selection size each ground ring model fits (the last takes the rest).
pub(crate) const SELECTION_SIZES: [f32; 3] = [0.75, 1.5, 100.0];
/// `kSelectionGrow`: a ground ring's growth over its unit's selection size.
pub(crate) const SELECTION_GROW: f32 = 0.3;

/// A ground unit's selection ring: which of the three models (`sSelectionModels`) and its scale.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct SelectionRing {
    pub model: usize,
    pub scale: f32,
}

/// `DrawSelection`'s size choice: the first model whose size the unit's does not exceed (of the first two; else the
/// third), grown by 0.3 of the size.
pub fn selection_ring(size: f32) -> SelectionRing {
    let mut model = 0;
    while model < 2 {
        if size <= SELECTION_SIZES[model] {
            break;
        }
        model += 1;
    }
    let mut scale = SELECTION_GROW * size;
    scale += size;
    SelectionRing { model, scale }
}

/// The area-effect ring's segments: `ring` in the ring colour (one per strength point), then `highlight` in the
/// highlight colour up to seven in all; three vertices each.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct RingSegments {
    pub ring: u32,
    pub highlight: u32,
}

/// `DrawRings`' colours. A strength past 7 colours more than the ring's seven segments, as the original did (its
/// first loop runs to the strength).
pub fn ring_segments(strength: u32) -> RingSegments {
    RingSegments { ring: strength, highlight: 7_u32.saturating_sub(strength) }
}

/// `EERenderUnitRecord`'s footprint grid (`heights`, `mCells`: 12 x 12 corners and cells).
pub(crate) const PLACEMENT_GRID: usize = 12;

/// One edge of a placed building's footprint, in window coordinates: of the outline, or (`blocked`) between a cell that
/// can be built on and one that cannot.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct PlacementLine {
    pub blocked: bool,
    pub start: Ge2DPoint,
    pub end: Ge2DPoint,
}

/// `DrawPlacement`'s footprint edges for a `size` x `size` grid round tile (`tile_x`, `tile_y`), in the order the
/// original drew them: the outline, then every edge with a cell that is not `usable[x][y]` on exactly one side.
/// `heights[x][y]` are the grid's corner heights. A size past 11 would index past the 12 x 12 grid (the original's
/// stack overrun): it draws no edges.
pub fn placement_lines(
    vp: &GeViewport,
    orthographic: bool,
    size: i32,
    [tile_x, tile_y]: [i32; 2],
    heights: &[[f32; PLACEMENT_GRID]; PLACEMENT_GRID],
    usable: &[[bool; PLACEMENT_GRID]; PLACEMENT_GRID],
    mut emit: impl FnMut(PlacementLine),
) {
    placement_edges(size, [tile_x, tile_y], heights, usable, |blocked, a, b| {
        emit(PlacementLine {
            blocked,
            start: screen_point(vp, orthographic, a),
            end: screen_point(vp, orthographic, b),
        });
    });
}

/// World-space edges before projection. A second camera can draw the
/// same footprint without repeating the rules for blocked cells.
pub fn placement_edges(
    size: i32,
    [tile_x, tile_y]: [i32; 2],
    heights: &[[f32; PLACEMENT_GRID]; PLACEMENT_GRID],
    usable: &[[bool; PLACEMENT_GRID]; PLACEMENT_GRID],
    mut emit: impl FnMut(bool, Ge3DPoint, Ge3DPoint),
) {
    if !(1..PLACEMENT_GRID as i32).contains(&size) {
        return;
    }
    let half = (size / 2) as f32;
    let left = tile_x as f32 - half;
    let top = tile_y as f32 - half;
    // the edge from corner (j, x) one tile along x (`along_x`) or along y
    let mut push = |blocked: bool, j: i32, x: i32, along_x: bool| {
        let (ju, xu) = (j as usize, x as usize);
        let line_x = j as f32 + left;
        let line_y = x as f32 + top;
        let start = Ge3DPoint { x: line_x, y: line_y, z: heights[ju][xu] };
        let end = if along_x {
            Ge3DPoint { x: line_x + 1.0, y: line_y, z: heights[ju + 1][xu] }
        } else {
            Ge3DPoint { x: line_x, y: line_y + 1.0, z: heights[ju][xu + 1] }
        };
        emit(blocked, start, end);
    };
    for x in 0..=size {
        for j in 0..=size {
            if (x == 0 || x == size) && j != size {
                push(false, j, x, true);
            }
            if (j != 0 && j != size) || x == size {
                continue;
            }
            push(false, j, x, false);
        }
    }
    // A boundary separates one blocked cell from a usable cell or the
    // outside of the footprint. Shared edges of two blocked cells cancel.
    let side = size as usize;
    for y in 0..=side {
        for x in 0..=side {
            if x < side && (y > 0 && !usable[x][y - 1]) != (y < side && !usable[x][y]) {
                push(true, x as i32, y as i32, true);
            }
            if y < side && (x > 0 && !usable[x - 1][y]) != (x < side && !usable[x][y]) {
                push(true, x as i32, y as i32, false);
            }
        }
    }
}

/// `kLabelBottom`: the top of the main game form's bottom strip over the window's height (548 / 768).
pub(crate) const LABEL_BOTTOM: f32 = 0.7135417;
/// `kLabelMargin`: the unit panel's width over the window's (185 / 1024).
pub(crate) const LABEL_MARGIN: f32 = 0.18066406;

/// `DrawLabels`' clip rectangles: above the bottom strip (`view`) and the strip's part beside the panels
/// (`strip`), the strip's top (`bottom`) and the font.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct LabelClip {
    pub view: GeRectangle,
    pub strip: GeRectangle,
    pub bottom: f32,
    pub font: LabelFont,
}

/// `DrawLabels`' rectangles from the game view's rectangle and the window's size. With the free camera (the
/// scenario editor) the view is the whole game view and the strip unused (all zero).
pub fn label_clip(view: GeRectangle, width: u32, height: u32, free_camera: bool, panel_active: bool) -> LabelClip {
    let window_width = width as f32;
    let mut view = view;
    let mut strip = GeRectangle::default();
    let mut margin = window_width;
    margin *= LABEL_MARGIN;
    let bottom = height as f32 * LABEL_BOTTOM;
    if !free_camera {
        strip.left = view.left;
        strip.top = bottom;
        strip.bottom = view.bottom;
        if panel_active {
            strip.left = margin;
        }
        strip.right = window_width - margin;
        view.bottom = bottom;
    }
    let font = if width >= 0x640 {
        LabelFont::Tahoma16
    } else if width >= 0x500 {
        LabelFont::Tahoma12
    } else {
        LabelFont::Tahoma10
    };
    LabelClip { view, strip, bottom, font }
}

/// The rectangles that a label is drawn in, clipped to each.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum LabelTargets {
    /// the view above the main form's bottom strip
    View,
    /// the strip's part beside the panels
    Strip,
    /// the text crosses the strip's top: the view first, then the strip
    ViewAndStrip,
    /// the scenario editor's whole view (the free camera)
    Editor,
}

/// Where a label at screen height `y` is drawn.
pub fn label_targets(y: f32, text_height: f32, bottom: f32, free_camera: bool) -> LabelTargets {
    if free_camera {
        LabelTargets::Editor
    } else if y + text_height < bottom {
        LabelTargets::View
    } else if y - text_height > bottom {
        LabelTargets::Strip
    } else {
        LabelTargets::ViewAndStrip
    }
}

/// The debug label's place: the unit's bar tag on the screen, above its `bars` extra bars and ten pixels more.
pub fn label_point(
    vp: &GeViewport,
    orthographic: bool,
    transformation: &GeTransformation,
    bar: Ge3DPoint,
    scale: f32,
    bars: u64,
) -> Ge2DPoint {
    let location = unit_bar_point(transformation, bar, scale);
    let mut p = screen_point(vp, orthographic, location);
    p.y = p.y - bars as f32 * 5.0 - 10.0;
    p
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn bars_size_with_the_window() {
        assert_eq!(bar_sizes(1024, 768), BarSizes { width: 24, height: 2.0, step: 5.0 });
        let big = bar_sizes(2048, 1536);
        assert_eq!(big.width, 48);
        assert!((big.height - 4.0).abs() < 1e-5 && (big.step - 10.0).abs() < 1e-5);
        assert_eq!(bar_sizes(640, 480).width, 24);
    }

    #[test]
    fn a_partial_bar_splits_in_four() {
        let s = BarSizes::default();
        let o = bar_origin(Ge2DPoint { x: 100.7, y: 50.2 }, 1, &s);
        assert_eq!(o, Ge2DPoint { x: 88.0, y: 45.0 });
        let Bar::Partial { filled, empty } = unit_bar(o, 0.5, &s) else { panic!("half a bar") };
        assert_eq!(filled.body.right, 88.0 + 9.0);
        assert_eq!(filled.end.right, 88.0 + 12.0);
        assert_eq!(empty.body.right, 100.0 + 9.0);
        assert_eq!(empty.end.right, 88.0 + 24.0);
        // a sliver still draws a pixel
        let Bar::Partial { filled: thin, .. } = unit_bar(o, 0.001, &s) else { panic!("a sliver of a bar") };
        assert_eq!(thin.body.right - thin.body.left, 1.0);
        assert!(matches!(unit_bar(o, 1.0, &s), Bar::Full(_)));
        assert!(matches!(unit_bar(o, 0.0, &s), Bar::Empty(_)));
    }

    #[test]
    fn object_bars_split_in_two() {
        let s = BarSizes::default();
        let b = object_bar(Ge2DPoint { x: 20.0, y: 20.0 }, 0.25, &s);
        assert_eq!(b, Bar::Partial { filled: rect(8.0, 15.0, 14.0, 17.0), empty: rect(14.0, 15.0, 32.0, 17.0) });
    }

    #[test]
    fn a_footprint_draws_its_outline_and_the_blocked_cells() {
        let vp = GeViewport::default();
        let heights = [[0.0f32; PLACEMENT_GRID]; PLACEMENT_GRID];
        let mut usable = [[true; PLACEMENT_GRID]; PLACEMENT_GRID];
        let lines = |size, usable: &[[bool; PLACEMENT_GRID]; PLACEMENT_GRID]| {
            let mut lines = Vec::new();
            placement_lines(&vp, false, size, [10, 10], &heights, usable, |line| lines.push(line));
            lines
        };
        let outline = lines(3, &usable);
        assert_eq!(outline.len(), 12);
        assert!(outline.iter().all(|l| !l.blocked));
        // one blocked cell inside: its four edges besides
        usable[1][1] = false;
        let one = lines(3, &usable);
        assert_eq!(one.len(), 16);
        assert!(one[12..].iter().all(|l| l.blocked));
        // two blocked neighbours: the edge between them is not drawn
        usable[2][1] = false;
        assert_eq!(lines(3, &usable).len(), 12 + 6);
        assert!(lines(i32::MIN, &usable).is_empty());
        assert!(lines(0, &usable).is_empty());
        let checker = std::array::from_fn(|i| std::array::from_fn(|j| (i + j) % 2 != 0));
        let dense = lines(11, &checker);
        assert_eq!(dense.len(), 44 + 61 * 4);
        assert!(dense[..44].iter().all(|line| !line.blocked));
        assert!(dense[44..].iter().all(|line| line.blocked));
        assert_eq!(lines(12, &usable).len(), 0);
        assert_eq!(lines(11, &[[false; PLACEMENT_GRID]; PLACEMENT_GRID]).len(), 44 + 44);
    }

    #[test]
    fn labels_clip_above_and_beside_the_strip() {
        let view = rect(0.0, 0.0, 1024.0, 768.0);
        let c = label_clip(view, 1024, 768, false, true);
        assert_eq!(c.bottom, 768.0 * LABEL_BOTTOM);
        assert_eq!(c.view, rect(0.0, 0.0, 1024.0, c.bottom));
        assert_eq!(c.strip, rect(1024.0 * LABEL_MARGIN, c.bottom, 1024.0 - 1024.0 * LABEL_MARGIN, 768.0));
        assert_eq!(c.font, LabelFont::Tahoma10);
        assert_eq!(label_clip(view, 1280, 768, false, false).font, LabelFont::Tahoma12);
        assert_eq!(label_clip(view, 1600, 768, false, false).font, LabelFont::Tahoma16);
        let free = label_clip(view, 1024, 768, true, true);
        assert_eq!((free.view, free.strip), (view, GeRectangle::default()));
        assert_eq!(label_targets(100.0, 14.0, 548.0, false), LabelTargets::View);
        assert_eq!(label_targets(600.0, 14.0, 548.0, false), LabelTargets::Strip);
        assert_eq!(label_targets(540.0, 14.0, 548.0, false), LabelTargets::ViewAndStrip);
        assert_eq!(label_targets(540.0, 14.0, 548.0, true), LabelTargets::Editor);
    }
}
