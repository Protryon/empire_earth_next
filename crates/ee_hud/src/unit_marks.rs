//! Health and power bars, selection rings and their model detail settings.
//! Each renderer projects the original model tag into its own viewport.
#![allow(clippy::approx_constant, clippy::excessive_precision)]
use ee_base::math::types::{Ge2DPoint, Ge3DPoint, GeColor, GeRectangle, GeTransformation, TexCoord};
use ee_base::math::um::floor;

/// `kBarFraction`: the filled part's share of a bar's own width.
pub const BAR_FRACTION: f32 = 0.75;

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
const SELECTION_SIZES: [f32; 3] = [0.75, 1.5, 100.0];
/// `kSelectionGrow`: a ground ring's growth over its unit's selection size.
const SELECTION_GROW: f32 = 0.3;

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

/// The selection rings' widths by size.
const SELECTION_WIDTHS: [f32; 3] = [0.08, 0.05, 0.025];

/// A shade of the selection rings' orange.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum RingShade {
    Light,
    Middle,
    Dark,
}

/// One selection ring: its points, their texture coordinates and shades (two of each a segment) and as many triangles.
#[derive(Clone, Debug, PartialEq)]
pub struct SelectionModel {
    pub points: Vec<Ge3DPoint>,
    pub coords: Vec<TexCoord>,
    pub shades: Vec<RingShade>,
    pub triangles: Vec<[u32; 3]>,
}

/// How finely the units' models are drawn (a setting).
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum ModelDetail {
    Low,
    Medium,
    #[default]
    High,
}

impl ModelDetail {
    /// The setting's number: 0 and 1, and any other for the highest.
    pub fn from_setting(number: i32) -> Self {
        match number {
            0 => Self::Low,
            1 => Self::Medium,
            _ => Self::High,
        }
    }

    /// The selection rings' shades, a segment each.
    fn shades(self) -> &'static [RingShade] {
        use RingShade::{Dark, Light, Middle};
        match self {
            Self::Low => &[Light, Dark, Dark, Light, Dark, Dark],
            Self::Medium => &[Light, Middle, Dark, Middle, Light, Middle, Dark, Middle],
            Self::High => &[Light, Middle, Dark, Dark, Middle, Light, Middle, Dark, Dark, Middle],
        }
    }
}

/// `LoadMedia`'s selection ring of size `size` (0..2: its width) at model detail `detail`: the inner and outer
/// points turned by 2 pi / segments (the turns accumulate in one transformation), the texture's v 0 inside and 1
/// outside, two triangles per segment closing on the first pair.
pub fn selection_model(detail: ModelDetail, size: usize) -> SelectionModel {
    let shades = detail.shades();
    let angle = 6.2831855f32 / shades.len() as f32;
    let inner = Ge3DPoint { x: 0.0, y: 0.5, z: 0.0 };
    let outer = Ge3DPoint { x: 0.0, y: 0.5 - SELECTION_WIDTHS[size], z: 0.0 };
    let mut points = vec![inner, outer];
    let mut t = GeTransformation::IDENTITY;
    for _ in 1..shades.len() {
        t.revolve(angle, 0.0, 0.0);
        points.extend([t.apply_point(inner), t.apply_point(outer)]);
    }
    let count = points.len() as u32;
    let triangles = (0..count)
        .step_by(2)
        .flat_map(|v| {
            if v + 2 < count {
                [[v, v + 2, v + 1], [v + 1, v + 2, v + 3]]
            } else {
                [[v, 0, v + 1], [v + 1, 0, 1]]
            }
        })
        .collect();
    SelectionModel {
        coords: (0..count).map(|i| TexCoord { u: 0.5, v: (i & 1) as f32 }).collect(),
        shades: shades.iter().flat_map(|&shade| [shade; 2]).collect(),
        points,
        triangles,
    }
}

const fn c(red: f32, green: f32, blue: f32) -> GeColor {
    GeColor { red, green, blue }
}

const SELECTION_LIGHT: GeColor = c(1.0, 0.75, 0.5);
const SELECTION_MIDDLE: GeColor = c(1.0, 0.56, 0.25);
const SELECTION_DARK: GeColor = c(1.0, 0.375, 0.0);
pub const BAR_COLOR: GeColor = c(0.0, 1.0, 0.0);
pub const BAR_BACK_COLOR: GeColor = c(1.0, 0.0, 0.0);
const BAR_BORDER_COLOR: GeColor = c(0.9, 0.9, 0.9);
pub const POWER_COLOR: GeColor = c(0.0, 0.0, 0.7);
pub const POWER_BACK_COLOR: GeColor = c(1.0, 1.0, 1.0);

impl RingShade {
    pub fn color(self) -> GeColor {
        match self {
            Self::Light => SELECTION_LIGHT,
            Self::Middle => SELECTION_MIDDLE,
            Self::Dark => SELECTION_DARK,
        }
    }
}

/// A bar rhombus's four vertex colours: `color` but the border colour at `border` (the fill's top right, its back's
/// top left).
pub fn bar_colors(color: GeColor, border: usize) -> [GeColor; 4] {
    let mut c = [color; 4];
    c[border] = BAR_BORDER_COLOR;
    c
}

/// Emit a unit's power bar below its own health and the health of its cargo.
pub fn unit_bars(
    screen: Ge2DPoint,
    sizes: &BarSizes,
    power: Option<f32>,
    health: impl IntoIterator<Item = f32>,
    mut emit: impl FnMut(GeRectangle, [GeColor; 4]),
) {
    let mut row = 0;
    if let Some(fraction) = power {
        draw_bar(screen, sizes, POWER_COLOR, POWER_BACK_COLOR, fraction, 0, &mut emit);
        row = 1;
    }
    for fraction in health {
        draw_bar(screen, sizes, BAR_COLOR, BAR_BACK_COLOR, fraction, row, &mut emit);
        row += 1;
    }
}

/// `DrawBar`: one bar of a unit at row `row` above its bar tag, the filled part in `color` and the rest in
/// `back`, each as two shaded rhombi.
fn draw_bar(
    screen: Ge2DPoint,
    sizes: &BarSizes,
    color: GeColor,
    back: GeColor,
    fraction: f32,
    row: i32,
    emit: &mut impl FnMut(GeRectangle, [GeColor; 4]),
) {
    let body = |stretch: &BarStretch, color| (stretch.body, bar_colors(color, 1));
    let end = |stretch: &BarStretch, color| (stretch.end, bar_colors(color, 0));
    let mut push = |(rect, colors)| emit(rect, colors);
    match unit_bar(bar_origin(screen, row, sizes), fraction, sizes) {
        Bar::Full(all) => {
            push(body(&all, color));
            push(end(&all, color));
        }
        // in a part that is under a pixel wide the body lies over the end
        Bar::Partial { filled, empty } => {
            for (stretch, color) in [(filled, color), (empty, back)] {
                push(end(&stretch, color));
                push(body(&stretch, color));
            }
        }
        Bar::Empty(all) => {
            push(body(&all, back));
            push(end(&all, back));
        }
    }
}

/// An object's solid bar uses the same fill colours without the unit bar's shaded ends.
pub fn object_bars(
    screen: Ge2DPoint,
    sizes: &BarSizes,
    fraction: f32,
    mut emit: impl FnMut(GeRectangle, [GeColor; 4]),
) {
    let (health, lost) = ([BAR_COLOR; 4], [BAR_BACK_COLOR; 4]);
    match object_bar(screen, fraction, sizes) {
        Bar::Full(all) => emit(all, health),
        Bar::Partial { filled, empty } => {
            emit(filled, health);
            emit(empty, lost);
        }
        Bar::Empty(all) => emit(all, lost),
    }
}

/// Only the owner and non-enemies see the cargo's health. Keep the original cargo order.
#[cfg(feature = "world")]
pub fn cargo_health<'a>(
    world: &'a ee_sim::World,
    carrier: ee_sim::world::UnitView<'a>,
    current: ee_sim::world::PlayerView<'a>,
) -> impl Iterator<Item = f32> + 'a {
    let count = carrier.cargo_len();
    let visible = count > 0
        && carrier
            .player_in(world)
            .is_some_and(|owner| owner.key() == current.key() || owner.enemy(current.id() as usize) == 0);
    (0..if visible { count } else { 0 }).filter_map(move |i| {
        let unit = carrier.cargo_in(world, i)?;
        let max = unit.stats()?.max_hit_points() as i32;
        (max > 0).then(|| unit.hit_points() as i32 as f32 / max as f32)
    })
}

pub fn power_fraction(value: i32, maximum: i32) -> Option<f32> {
    (maximum != 0).then(|| value as f32 / maximum as f32)
}
