//! Minimap control state, world texture refresh and input handling.

use ee_base::math::types::{Ge2DPoint, GeRectangle};

use crate::screens::actions::MinimapAction;
use crate::screens::game_cpp::Cpp;
use crate::screens::mini_map::*;

/// A transformation's 2D entries (m00 m01 m03 m10 m11 m13), as `EEUIMiniMapMatrix` took them.
pub(super) const MM_ENTRIES: [(u32, u32); 6] = [(0, 0), (0, 1), (0, 3), (1, 0), (1, 1), (1, 3)];

/// The constructor's body (`rect` its `GERectangle*`, `border` its border thickness): the click action, the map's
/// origin inside the border.
pub(crate) fn construct(c: &mut impl Cpp, map: usize, rect: usize, border: u32) {
    c.mm_action_new(map);
    let border = border as f32;
    let (x, y) = (c.mm_rect_left(rect) + border, c.mm_rect_top(rect) + border);
    c.mm_set_origin(map, x, y);
}

/// The destructor's body: the click action released.
pub(crate) fn destroy(c: &mut impl Cpp, map: usize) {
    if c.mm_action(map) != 0 {
        c.mm_action_dereference(map);
    }
}

/// Refresh the units layer before copying the control. Iced reads the current ping and camera.
pub(crate) fn copy_data(c: &mut impl Cpp, map: usize) -> i64 {
    c.mm_update_world_texture();
    c.mm_base_copy_data(map)
}

/// The mouse at the map (`form`: the form's mouse, else the control's), its origin, the window and the bounds.
fn mm_point(c: &mut impl Cpp, map: usize, press: bool) -> Ge2DPoint {
    let mouse = Ge2DPoint { x: c.mm_mouse_x(map), y: c.mm_mouse_y(map) };
    let origin = Ge2DPoint { x: c.mm_origin_x(map), y: c.mm_origin_y(map) };
    let (width, height) = (c.mm_window_width(), c.mm_window_height());
    let rect = c.mm_map_rect(map);
    let (w, h) = (c.mm_rect_right(rect) - c.mm_rect_left(rect), c.mm_rect_bottom(rect) - c.mm_rect_top(rect));
    let scale = ee_render::gfx::minimap::map_scale(width, height, w, h);
    scaled_point(c, mouse, origin, scale, press)
}

fn scaled_point(c: &mut impl Cpp, mouse: Ge2DPoint, origin: Ge2DPoint, scale: (f32, f32), press: bool) -> Ge2DPoint {
    let bounds = GeRectangle {
        left: c.mm_bounds_edge(0),
        top: c.mm_bounds_edge(1),
        right: c.mm_bounds_edge(2),
        bottom: c.mm_bounds_edge(3),
    };
    if press {
        ee_render::gfx::minimap::press_point_scaled(mouse, origin, scale, &bounds)
    } else {
        ee_render::gfx::minimap::center_point_scaled(mouse, origin, scale, &bounds)
    }
}

/// A camera jump and an order use the game's minimap coordinates. A flare uses a world tile.
#[derive(Clone, Copy, Debug, PartialEq)]
pub(crate) enum HudTarget {
    Queued(MinimapAction),
    Flare { x: i64, y: i64 },
}

/// The HUD supplies a normalized point relative to the visible control. Never read back the form's
/// mouse, recheck its capture or poll the keyboard after the event was queued.
pub(crate) fn hud_target(
    c: &mut impl Cpp,
    event: ee_iced::MinimapEvent,
    size_fraction: (f32, f32),
    border: f32,
) -> Option<HudTarget> {
    let (width, height) = (c.mm_window_width(), c.mm_window_height());
    let (w, h) = (size_fraction.0 * width as f32, size_fraction.1 * height as f32);
    if !(w > 0.0 && h > 0.0 && w.is_finite() && h.is_finite() && event.u.is_finite() && event.v.is_finite()) {
        return None;
    }
    let local = Ge2DPoint { x: event.u.clamp(0.0, 1.0) * w, y: event.v.clamp(0.0, 1.0) * h };
    let order = event.button == ee_iced::MinimapButton::Right;
    if !order && c.mm_pointer() == FLARE_POINTER {
        if event.drag {
            return None;
        }
        let matrix = MM_ENTRIES.map(|(row, column)| c.mm_pixel_to_map(row, column));
        let (x, y) = flare_tile(&matrix, [local.x, local.y]);
        return c.mm_tile_exists(x, y).then_some(HudTarget::Flare { x, y });
    }
    let scale = ee_render::gfx::minimap::map_scale(width, height, w, h);
    let point = scaled_point(c, local, Ge2DPoint { x: border, y: border }, scale, order);
    Some(HudTarget::Queued(if order {
        let modifiers = u32::from(event.shift) | (u32::from(event.ctrl) << 1) | (u32::from(event.alt) << 2);
        MinimapAction::Order { point, modifiers }
    } else {
        MinimapAction::Camera(point)
    }))
}

/// `MouseRButtonDown`: a mini map action (mode 1, the keyboard's modifiers) posted at the clicked map point, the
/// mouse captured.
pub(crate) fn mouse_r_down(c: &mut impl Cpp, map: usize) -> i64 {
    let modifiers = c.mm_modifiers();
    let point = mm_point(c, map, true);
    c.mm_action_mode(map, 1);
    c.mm_action_point(map, point.x, point.y);
    c.mm_action_modifiers(map, modifiers);
    c.mm_post_action(map);
    c.mm_capture(map);
    0
}

/// `CenterCamera`: a mini map action (mode 0) posted at the map point under the mouse.
pub(crate) fn center_camera(c: &mut impl Cpp, map: usize) {
    let point = mm_point(c, map, false);
    c.mm_action_mode(map, 0);
    c.mm_action_point(map, point.x, point.y);
    c.mm_post_action(map);
}

/// `SetLocation`: the control and its map origin (inside the border) moved.
pub(crate) fn set_location(c: &mut impl Cpp, map: usize, x: f32, y: f32) {
    c.mm_base_set_location(map, x, y);
    let border = c.mm_border(map) as f32;
    c.mm_set_origin(map, x + border, y + border);
}

/// Recompute the bounds and transformation when a map is installed.
pub(crate) fn update_map(c: &mut impl Cpp, minimap: usize) {
    if minimap == 0 {
        return;
    }
    let mut u = EeScreensMiniMapUpdate {
        width: c.mm_map_width(),
        height: c.mm_map_height(),
        size: c.mm_map_size(),
        ..Default::default()
    };
    for (k, (row, column)) in MM_ENTRIES.into_iter().enumerate() {
        u.map_to_pixel[k] = c.mm_update_map_to_pixel(minimap, row, column);
    }
    update(&mut u);
    c.mm_set_bounds(u.bounds[0], u.bounds[1], u.bounds[2], u.bounds[3]);
    c.mm_set_transformation(minimap);
}

/// The `RustOp` cases moved (`op` without `EE_SCREENS_HC_CLASS`; `mouse` the read's record): `None` for the others.
pub(crate) fn rust_op(
    c: &mut impl Cpp,
    map: usize,
    op: u32,
    a: i64,
    b: i64,
    mouse: Option<&mut EeScreensMiniMapMouse>,
) -> Option<i64> {
    match op {
        EE_SCREENS_MM_OP_CENTER => center_camera(c, map),
        EE_SCREENS_MM_OP_READ_MOUSE => {
            let m = mouse?;
            let rect = c.mm_map_rect(map);
            m.mouse = [c.mm_form_mouse_x(map), c.mm_form_mouse_y(map)];
            m.rect = [c.mm_rect_left(rect), c.mm_rect_top(rect), c.mm_rect_right(rect), c.mm_rect_bottom(rect)];
            for (k, (row, column)) in MM_ENTRIES.into_iter().enumerate() {
                m.pixel_to_map[k] = c.mm_pixel_to_map(row, column);
            }
        }
        EE_SCREENS_MM_OP_TILE_EXISTS => return Some(c.mm_tile_exists(a, b) as i64),
        EE_SCREENS_MM_OP_HAS_CAPTURE => return Some(c.mm_has_capture(map) as i64),
        EE_SCREENS_MM_OP_LEFT_DOWN => return Some(c.mm_left_down(map) as i64),
        EE_SCREENS_MM_OP_POINTER => return Some(c.mm_pointer()),
        EE_SCREENS_MM_OP_SEND_FLARE => c.mm_send_flare(a, b),
        EE_SCREENS_MM_OP_FLARE_DONE => {
            c.mm_pointer_clear();
            c.mm_form_ui_state_clear(map);
        }
        _ => return None,
    }
    Some(0)
}

#[cfg(not(test))]
pub(crate) mod ffi {
    use crate::screens::game_cpp::Ffi;

    /// `EEUIMiniMap`'s constructor's body (`rect` the `GERectangle*`).
    pub fn ee_screens_mm_construct(map: usize, rect: usize, border: u32) {
        super::construct(&mut Ffi, map, rect, border)
    }
    /// `~EEUIMiniMap`'s body.
    pub fn ee_screens_mm_destroy(map: usize) {
        super::destroy(&mut Ffi, map)
    }
    /// `EEUIMiniMap::CopyData`.
    pub fn ee_screens_mm_copy_data(map: usize) -> i64 {
        super::copy_data(&mut Ffi, map)
    }
    /// `EEUIMiniMap::MouseRButtonDown`.
    pub fn ee_screens_mm_mouse_r_down(map: usize) -> i64 {
        super::mouse_r_down(&mut Ffi, map)
    }
    /// `EEUIMiniMap::SetLocation`.
    pub fn ee_screens_mm_set_location(map: usize, x: f32, y: f32) {
        super::set_location(&mut Ffi, map, x, y)
    }
    /// `EEUIMiniMap::Update` (`minimap` the `EEMiniMap*`).
    pub fn ee_screens_mm_update(minimap: usize) {
        super::update_map(&mut Ffi, minimap)
    }
}

#[cfg(test)]
#[path = "mini_map_calls_tests.rs"]
mod tests;
