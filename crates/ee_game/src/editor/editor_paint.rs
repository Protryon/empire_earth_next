//! Editor paint gestures. The terrain and elevation tabs own their strokes. The game view
//! supplies map picks and the action queue retains each posted change for undo.
use crate::editor::editor_elevation::ElevationTool;
use crate::ui_host::game_cpp::{Cpp, EeScreensShimLongOut as OutL};
use ee_base::math::types::{Ge2DPoint, Ge3DLine, Ge3DPlane, Ge3DPoint, GeVector};
use ee_base::math::um;

pub(crate) fn bounds() -> [f32; 4] {
    [0., 0., crate::editor::editor_form::editor_width() - 1., crate::editor::editor_form::PANEL[1] - 1.]
}
/// `kSEPELevelHeight` (0x445618) and the scales (the unit's float literals).
const LEVEL_HEIGHT: f32 = 0.204_124_14;
const RAISE_SCALE: f32 = 4.898_979_7;
const LOWER_SCALE: f32 = 1.224_744_9;

/// The x64 float to `long` conversion (`cvttss2si`): truncation, `i32::MIN` for NaN and out of range.
pub(crate) fn cvtt(value: f32) -> i32 {
    if value.is_nan() || !(-2_147_483_648.0..2_147_483_648.0).contains(&value) {
        i32::MIN
    } else {
        value as i32
    }
}

/// `(char)UMFloor(v)`.
fn floor_char(v: f32) -> i8 {
    um::floor(v) as i8
}

type Tile = [i32; 2];

fn square([x, y]: Tile, r: i32) -> [i32; 4] {
    [x.wrapping_sub(r), y.wrapping_add(r), x.wrapping_add(r), y.wrapping_sub(r)]
}

fn tile_height(c: &mut impl Cpp, [x, y]: Tile, sim_world: &ee_sim::World) -> Option<f32> {
    let mut height = 0.;
    c.map_tile_height(x as u32, y as u32, &mut height, sim_world).then_some(height)
}

fn sample(c: &mut impl Cpp, [x, y]: [f32; 2], sim_world: &ee_sim::World) -> (Option<Tile>, f32) {
    c.shim_tile_clear();
    c.shim_point_clear();
    let (mut tx, mut ty) = (0, 0);
    let found = c.pick_tile_xy(x, y, OutL::of(&mut tx), OutL::of(&mut ty), sim_world);
    (found.then_some([tx, ty]), if c.shim_tile_exists() { c.shim_tile_height() } else { 0. })
}

fn pick(c: &mut impl Cpp, [x, y]: [f32; 2], centered: bool, sim_world: &ee_sim::World) -> (Tile, bool, [f32; 2]) {
    c.shim_tile_clear();
    c.shim_point_clear();
    c.pick_unit_or_tile(x, y, sim_world);
    let p = [c.shim_point_x(), c.shim_point_y()];
    let tile = p.map(|v| cvtt(if centered { v - 0.5 } else { v }));
    let found = if centered { tile_height(c, tile, sim_world).is_some() } else { c.shim_tile_exists() };
    (tile, found, p)
}

struct Stroke {
    last: Tile,
    centered: bool,
    radius: i32,
}
impl Stroke {
    /// Skip the starting tile. The first press already painted it. Queue the entire
    /// interpolated path before asking the host to post a single action.
    fn extend(&mut self, tile: Tile, found: bool, mut area: impl FnMut([i32; 4]) -> bool) -> bool {
        let [x, y] = self.last;
        if !found || tile == self.last {
            self.last = tile;
            return false;
        }
        let mut first = true;
        let mut changed = false;
        Ge2DPoint::new(x as f32, y as f32).interpolate_to(Ge2DPoint::new(tile[0] as f32, tile[1] as f32), 1., |q| {
            if first {
                first = false;
                return;
            }
            self.last = [cvtt(q.x), cvtt(q.y)];
            changed |= area(square(self.last, self.radius));
        });
        changed
    }
}

struct Grab {
    plane: Ge3DPlane,
    tile: Tile,
    radius: i32,
    level: i8,
}

impl Grab {
    fn begin(c: &mut impl Cpp, [x, y]: [f32; 2], radius: i32, sim_world: &ee_sim::World) -> Option<Self> {
        c.shim_tile_clear();
        c.shim_point_clear();
        c.pick_map_location(x, y, sim_world);
        if !c.shim_tile_exists() {
            return None;
        }
        let (x, y, z) = (c.shim_point_x(), c.shim_point_y(), c.shim_tile_height());
        Some(Self {
            plane: Ge3DPlane { point: Ge3DPoint::new(x, y, z), normal: GeVector::new(1., -1., 0.) },
            tile: [cvtt(x), cvtt(y)],
            radius,
            level: floor_char(z * RAISE_SCALE + 0.00001),
        })
    }
    fn drag(
        &self,
        c: &mut impl Cpp,
        [x, y]: [f32; 2],
        tool: ElevationTool,
        sim_world: &ee_sim::World,
    ) -> Option<(i8, [i32; 4])> {
        c.sh_screen_line(x, y);
        let line = Ge3DLine {
            start: Ge3DPoint::new(c.sh_line_start_x(), c.sh_line_start_y(), c.sh_line_start_z()),
            direction: GeVector::new(c.sh_line_direction_x(), c.sh_line_direction_y(), c.sh_line_direction_z()),
        };
        let point = line.point_at(line.intersects_plane(&self.plane).unwrap_or(0.));
        let z = f32::from(self.level) * LEVEL_HEIGHT + point.z - self.plane.point.z;
        let (scale, factor) = match tool {
            ElevationTool::Hills => (RAISE_SCALE, 1),
            ElevationTool::Cliffs => (LOWER_SCALE, 4),
            ElevationTool::CliffPaths => return None,
        };
        let new = um::floor(z * scale + 0.00001) as f32 as i32;
        let old = um::floor(tile_height(c, self.tile, sim_world)? * scale + 0.00001) as f32 as i32;
        (new != old && (-24..=40).contains(&new.wrapping_mul(factor)))
            .then(|| (new as i8, square(self.tile, self.radius)))
    }
}

fn level(
    c: &mut impl Cpp,
    at: [f32; 2],
    selected: (ElevationTool, i8),
    grab: Option<&Grab>,
    half: impl FnOnce() -> f32,
    sim_world: &ee_sim::World,
) -> i8 {
    if let Some(grab) = grab {
        let scale = match selected.0 {
            ElevationTool::Hills => RAISE_SCALE,
            ElevationTool::Cliffs => LOWER_SCALE,
            ElevationTool::CliffPaths => return 0,
        };
        floor_char(tile_height(c, grab.tile, sim_world).unwrap_or_default() * scale + 0.00001)
    } else if c.sh_key_load(2) == 0 && c.sh_key_value() > 0 {
        floor_char(sample(c, at, sim_world).1 / (half() * 0.5) + 0.00001)
    } else {
        selected.1
    }
}

#[cfg(not(test))]
pub(crate) mod live {
    use super::*;
    use crate::editor::{
        editor_actions::SePaintKind,
        editor_form_ffi as editor,
        editor_terrain::{PaintAction, TerrainTab},
    };
    use crate::ui_host::ui14a_direct::PaintActionOwner;
    use crate::ui_host::{game_cpp::Ffi, obj_direct, ui14a_direct::editor_paint};
    use std::sync::Mutex;

    fn area(action: &PaintActionOwner, [l, t, r, b]: [i32; 4], sim_world: &mut ee_sim::World) -> bool {
        crate::editor::editor_actions_ffi::ee_screens_sea_paint_set_area(&action.paint, l, t, r, b, sim_world) != 0
    }
    fn post(action: &PaintActionOwner, _sim_world: &mut ee_sim::World) {
        crate::commands::runtime::post(action.owner.handle())
    }
    fn bound(active: bool) {
        let (l, t, r, b) = if active {
            (Ffi.view_left(), Ffi.view_top(), Ffi.view_right(), Ffi.view_bottom())
        } else {
            (0., 0., obj_direct::gb_window_width(), obj_direct::gb_window_height())
        };
        Ffi.mouse_set_bounds(l, t, r, b);
        let scroll = editor::editor_handle(crate::editor::editor_form::EE_SCREENS_SEFM_EDGE_SCROLL);
        if scroll != 0 {
            crate::ui_host::ui15a_direct::ga_set_edges(scroll, l, t, r - 1., b - 1.);
        }
    }

    enum Drag {
        Left(Stroke, PaintActionOwner),
        Right(Grab),
    }
    #[derive(Default)]
    pub(crate) struct Canvas(Mutex<Option<Drag>>);
    impl Canvas {
        fn take(&self) -> Option<Drag> {
            self.0.lock().unwrap_or_else(|e| e.into_inner()).take()
        }
        pub(crate) fn cancel(&self) {
            if self.take().is_some() {
                bound(false);
            }
        }
        pub(crate) fn store_mouse_tile(&self, sim_world: &ee_sim::World) {
            let (Some(tile), _) = sample(&mut Ffi, [Ffi.mouse_x(), Ffi.mouse_y()], sim_world) else { return };
            if let Some(Drag::Left(stroke, _)) = self.0.lock().unwrap_or_else(|e| e.into_inner()).as_mut() {
                stroke.last = tile;
            }
        }
        pub(crate) fn input(&self, at: [f32; 2], terrain: Option<&TerrainTab>, sim_world: &mut ee_sim::World) {
            let [l, t, r, b] = bounds();
            let [x, y] = at;
            if !(l..=r).contains(&x) || !(t..=b).contains(&y) || !Ffi.view_contains(x, y) {
                return;
            }
            if Ffi.mouse_left_just_pressed() {
                let state = editor::editor_snapshot();
                let old = self.take();
                let (kind, centered) = if let Some(tab) = terrain {
                    match tab.begin_paint() {
                        PaintAction::Terrain(terrain, texture) => (SePaintKind::Terrain { terrain, texture }, true),
                        PaintAction::Bulldozer => (SePaintKind::Bulldozer, false),
                        PaintAction::None => return,
                    }
                } else {
                    let grab = match &old {
                        Some(Drag::Right(grab)) if Ffi.mouse_right_down() => Some(grab),
                        _ => None,
                    };
                    let level = level(
                        &mut Ffi,
                        at,
                        state.elevation.paint(),
                        grab,
                        || crate::gamecpp::records::world_map_rts(sim_world).mF1955F4,
                        sim_world,
                    );
                    (SePaintKind::Elevation { level }, false)
                };
                let (last, found, _) = pick(&mut Ffi, at, centered, sim_world);
                let stroke = Stroke { last, centered, radius: state.brush.size as i32 };
                bound(true);
                let action = editor_paint(kind);
                if found && area(&action, square(last, stroke.radius), sim_world) {
                    post(&action, sim_world);
                }
                *self.0.lock().unwrap_or_else(|e| e.into_inner()) = Some(Drag::Left(stroke, action));
            } else if terrain.is_none() && Ffi.mouse_right_just_pressed() && !Ffi.mouse_left_down() {
                self.grab(at, sim_world);
            }
        }
        fn grab(&self, at: [f32; 2], sim_world: &ee_sim::World) {
            if let Some(grab) = Grab::begin(&mut Ffi, at, editor::editor_snapshot().brush.size as i32, sim_world) {
                bound(true);
                *self.0.lock().unwrap_or_else(|e| e.into_inner()) = Some(Drag::Right(grab));
            }
        }
        /// CopyData samples even a stationary cursor while edge-scrolling. Never hold the
        /// tab lock while calling the game, which can re-enter the editor via an action.
        pub(crate) fn tick(&self, sim_world: &mut ee_sim::World) {
            let Some(mut drag) = self.take() else { return };
            let at = [Ffi.mouse_x(), Ffi.mouse_y()];
            let state = editor::editor_snapshot();
            if state.suspended {
                bound(false);
                return;
            }
            match &mut drag {
                Drag::Left(stroke, action) => {
                    if !Ffi.mouse_left_down() || Ffi.mouse_left_just_unpressed() {
                        bound(false);
                        if state.current_tab == crate::editor::editor_groups::TAB_ELEVATION as usize
                            && Ffi.mouse_right_down()
                        {
                            self.grab(at, sim_world);
                        }
                        return;
                    }
                    let (tile, found, p) = pick(&mut Ffi, at, stroke.centered, sim_world);
                    if stroke.extend(tile, found, |rect| area(action, rect, sim_world)) {
                        post(action, sim_world);
                    }
                    editor::update_brush(|brush| brush.highlight(p[0], p[1], stroke.centered));
                }
                Drag::Right(grab) => {
                    if !Ffi.mouse_right_down() || Ffi.mouse_right_just_unpressed() {
                        bound(false);
                        return;
                    }
                    if let Some((level, rect)) = grab.drag(&mut Ffi, at, state.elevation.tool, sim_world) {
                        let action = editor_paint(SePaintKind::Elevation { level });
                        if area(&action, rect, sim_world) {
                            post(&action, sim_world);
                        }
                    }
                }
            }
            *self.0.lock().unwrap_or_else(|e| e.into_inner()) = Some(drag);
        }
    }
}
#[cfg(test)]
mod tests;
