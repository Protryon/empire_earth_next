//! Shared canvas picking for the elevation and terrain tools.
use std::sync::Arc;

use super::editor_elevation::{BrushHost, BrushPick, ElevationTab};
use ee_base::math::types::{Ge2DPoint, Ge3DPoint};

pub(super) struct CanvasHost;

impl BrushHost for CanvasHost {
    fn current_mouse(&self, form: usize) -> Option<[f32; 2]> {
        if crate::ui_runtime::world_stack::current_form_ptr() as usize != form {
            return None;
        }
        let p = crate::gamecpp::msg_direct::mouse_position();
        Some([p.x, p.y])
    }

    fn highlight(&mut self, form: usize, at: [f32; 2], pick: BrushPick, world: &ee_sim::World) {
        let r = crate::gamecpp::rast::game_viewport().view_rectangle;
        let point = Ge2DPoint { x: at[0], y: at[1] };
        let hit = pick.project(
            at,
            [r.left, r.top, r.right, r.bottom],
            || {
                let mut tile = core::ptr::null_mut();
                let (mut x, mut y) = (0, 0);
                crate::gamecpp::utilities::point_tile_xy(&point, &mut tile, &mut x, &mut y, false, world);
                [x, y]
            },
            || {
                let mut tile = core::ptr::null_mut();
                let mut ground = Ge3DPoint::default();
                crate::gamecpp::utilities::point_unit_or_tile(&point, &mut tile, &mut ground, false, world);
                [ground.x, ground.y]
            },
        );
        // Publish visibility and geometry together after the world reads.
        super::editor_form_ffi::update_model(form, |model| {
            model.brush.shown = hit.is_some();
            if let Some(([x, y], centered)) = hit {
                model.brush.highlight(x, y, centered);
            }
        });
    }
}

pub(super) fn mount_elevation(form: usize, index: &mut u32) -> Arc<ElevationTab> {
    Arc::new(ElevationTab::mount(form, &super::editor_form_ffi::building_model(form), index))
}
