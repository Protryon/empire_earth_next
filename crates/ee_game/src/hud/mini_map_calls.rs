//! Minimap control state and input handling.

use crate::rts::mouse::PointerShape;
use ee_base::math::types::{Ge2DPoint, GeRectangle};

use crate::commands::queue::MinimapAction;
use crate::hud::mini_map::*;
use crate::ui_host::game_cpp::Cpp;

/// A camera jump and an order use the game's minimap coordinates. A flare uses a world tile.
#[derive(Clone, Copy, Debug, PartialEq)]
pub(crate) enum HudTarget {
    Queued(MinimapAction),
    Flare { x: i64, y: i64 },
}

/// The HUD supplies a normalized point relative to the visible control. Never read back the form's
/// mouse, recheck its capture or poll the keyboard after the event was queued. `bounds`: the map's edges as last laid
/// out.
pub(crate) fn hud_target(
    c: &mut impl Cpp,
    pixel_to_map: Option<&ee_base::math::types::GeTransformation>,
    bounds: &GeRectangle,
    event: ee_iced::MinimapEvent,
    size_fraction: (f32, f32),
    border: f32,
    sim_world: &ee_sim::World,
) -> Option<HudTarget> {
    let (width, height) = (c.mm_window_width(), c.mm_window_height());
    let (w, h) = (size_fraction.0 * width as f32, size_fraction.1 * height as f32);
    if !(w > 0.0 && h > 0.0 && w.is_finite() && h.is_finite() && event.u.is_finite() && event.v.is_finite()) {
        return None;
    }
    let local = Ge2DPoint { x: event.u.clamp(0.0, 1.0) * w, y: event.v.clamp(0.0, 1.0) * h };
    let scale = ee_render::view::minimap::map_scale(width, height, w, h);
    let order = event.button == ee_iced::MinimapButton::Right;
    if !order && c.mm_pointer() == PointerShape::Flare {
        if event.drag {
            return None;
        }
        let inverse = pixel_to_map?;
        // The transform is in the map's own units, as for the other clicks. A flare off the map is refused below,
        // not moved to the map's edge. (The original left the window's scale out, right only at 800 x 600.)
        let (x, y) = flare_tile(&entries(inverse), [(local.x - border) / scale.0, (local.y - border) / scale.1]);
        return c.mm_tile_exists(x, y, sim_world).then_some(HudTarget::Flare { x, y });
    }
    let origin = Ge2DPoint { x: border, y: border };
    let point = if order {
        ee_render::view::minimap::press_point_scaled(local, origin, scale, bounds)
    } else {
        ee_render::view::minimap::center_point_scaled(local, origin, scale, bounds)
    };
    Some(HudTarget::Queued(if order {
        let modifiers = u32::from(event.shift) | (u32::from(event.ctrl) << 1) | (u32::from(event.alt) << 2);
        MinimapAction::Order { point, modifiers }
    } else {
        MinimapAction::Camera(point)
    }))
}

#[cfg(not(test))]
pub(crate) mod ffi {
    pub fn minimap_update(minimap: &crate::rts::minimap::Published, sim_world: &ee_sim::World) {
        if !sim_world.minimap.installed() {
            return;
        }
        let extent = crate::ui_runtime::uit_direct::map_extent(sim_world);
        let transforms = ee_render::view::minimap::transforms(extent);
        let bounds = super::bounds(extent, &transforms.map_to_pixel);
        minimap.set_layout(crate::rts::minimap::Layout { pixel_to_map: transforms.pixel_to_map, bounds });
    }
}

#[cfg(test)]
#[path = "mini_map_calls_tests.rs"]
mod tests;
