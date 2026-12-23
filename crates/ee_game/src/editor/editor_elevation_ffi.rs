//! Shared canvas picking for the elevation and terrain tools.
use crate::ui_runtime::world_form::FormKey;
use std::sync::Arc;

use super::editor_elevation::{BrushHost, BrushPick, ElevationTab};
use ee_base::math::types::Ge2DPoint;

pub(super) struct CanvasHost;

impl BrushHost for CanvasHost {
    fn current_mouse(&self, form: FormKey) -> Option<[f32; 2]> {
        if crate::ui_runtime::world_stack::current_key() != Some(form) {
            return None;
        }
        let p = crate::gamecpp::msg_direct::mouse_position();
        Some([p.x, p.y])
    }

    fn highlight(&mut self, form: FormKey, at: [f32; 2], pick: BrushPick, world: &ee_sim::World) {
        let r = crate::gamecpp::rast::game_viewport().view_rectangle;
        let point = Ge2DPoint { x: at[0], y: at[1] };
        let hit = pick.project(
            at,
            [r.left, r.top, r.right, r.bottom],
            || crate::gamecpp::utilities::point_tile_xy(point, false, world).position,
            || {
                let ground = crate::gamecpp::utilities::point_unit_or_tile(point, false, world).position;
                [ground.x, ground.y]
            },
        );
        // Publish visibility and geometry together after the world reads.
        super::editor_form_ffi::update_model(Some(form), |model| {
            model.brush.shown = hit.is_some();
            if let Some(([x, y], centered)) = hit {
                model.brush.highlight(x, y, centered);
            }
        });
    }
}

pub(super) fn mount_elevation(form: FormKey, index: &mut u32) -> Arc<ElevationTab> {
    Arc::new(ElevationTab::mount(form, &super::editor_form_ffi::building_model(form), index))
}
