//! The live scenario's areas, map and mouse for the area page. Iced owns the controls.

use ee_base::math::types::Ge2DPoint;
use ee_base::ustring::until_nul;
use ee_sim::ids::ScenarioElementId;
use ee_sim::scenario::lists::ScenarioElementKind;

use crate::editor::editor_area::{scroll_edges, AreaHost, AreaMode, AreaScreen, LeftButton, StoredArea};
use crate::editor::editor_effects::ListEdit;
use crate::editor::editor_form::SharedEditorModel;
use crate::editor::editor_form_ffi::{editor_snapshot, set_trigger_text};
use crate::editor::editor_hosts::trigger_command;
use crate::editor::editor_records::{Edit, Fields, RecordText};
use crate::editor::editor_scenario_lists::{edit_scenario_list, scenario_element};
use crate::editor::editor_tscreen::TriggerCommand;
use crate::editor::editor_tsubs::PageEvent;
use crate::gamecpp::{map, map_more};
use crate::ui_host::game_cpp::{Cpp as _, Ffi};

struct Host(&'static crate::sim_world::WorldCell);

impl Host {
    fn area(&self, area: u32, sim_world: &ee_sim::World) -> Option<ScenarioElementId> {
        scenario_element(self.0, ScenarioElementKind::Areas, area, sim_world)
    }
}

/// The mouse kept within `bounds`, the edge scrolling started at their last lines.
fn set_bounds(bounds: [f32; 4]) {
    let [left, top, right, bottom] = bounds;
    Ffi.mouse_set_bounds(left, top, right, bottom);
    let [left, top, right, bottom] = scroll_edges(bounds);
    crate::editor::editor_form_ffi::with_current_edge_scroll(|scroll| {
        crate::ui_host::ui15a_direct::ga_set_edges(scroll, left, top, right, bottom);
    });
}

impl AreaHost for Host {
    fn activate(&mut self, sim_world: &mut ee_sim::World) {
        trigger_command(TriggerCommand::ShowText(false), sim_world);
        trigger_command(TriggerCommand::ShowAlphaSort(true), sim_world);
    }
    fn edit_list(&mut self, edit: ListEdit, sim_world: &mut ee_sim::World) {
        edit_scenario_list(ScenarioElementKind::Areas, edit, sim_world);
    }
    fn load(&mut self, area: u32, sim_world: &mut ee_sim::World) -> Option<StoredArea> {
        let id = self.area(area, sim_world)?;
        trigger_command(TriggerCommand::ShowText(true), sim_world);
        for (description, text) in [(false, RecordText::AreaName), (true, RecordText::AreaText)] {
            set_trigger_text(description, &text.read(self.0, id, sim_world).unwrap_or_default());
        }
        let area = Fields::read(self.0, id, sim_world).and_then(Fields::area).unwrap_or_default();
        let rectangle = area.mRect;
        Some(StoredArea {
            rectangle: [rectangle.mLeft, rectangle.mTop, rectangle.mRight, rectangle.mBottom],
            anchor: [area.mAnchor.mX, area.mAnchor.mY],
            has_rectangle: area.mHasRectangle,
            has_anchor: area.mHasAnchor,
            mode: AreaMode::from_index(area.mSelectMode),
        })
    }
    fn store(&mut self, area: u32, mode: AreaMode, sim_world: &mut ee_sim::World) {
        let Some(id) = self.area(area, sim_world) else { return };
        let draft = editor_snapshot().trigger_draft;
        Edit::Text(RecordText::AreaName, until_nul(&draft.name)).commit(self.0, id, sim_world);
        Edit::Text(RecordText::AreaText, until_nul(&draft.description)).commit(self.0, id, sim_world);
        Edit::SelectMode(mode as u32).commit(self.0, id, sim_world);
    }
    fn set_rectangle(&mut self, area: u32, rectangle: [f32; 4], sim_world: &mut ee_sim::World) {
        if let Some(id) = self.area(area, sim_world) {
            Edit::Rectangle(rectangle).commit(self.0, id, sim_world);
        }
    }
    fn set_anchor(&mut self, area: u32, anchor: [i32; 2], sim_world: &mut ee_sim::World) {
        if let Some(id) = self.area(area, sim_world) {
            Edit::Anchor(anchor).commit(self.0, id, sim_world);
        }
    }

    fn mouse(&self) -> [f32; 2] {
        [Ffi.mouse_x(), Ffi.mouse_y()]
    }
    fn left_button(&self) -> LeftButton {
        LeftButton {
            held: Ffi.mouse_left_down(),
            just_pressed: Ffi.mouse_left_just_pressed(),
            just_released: Ffi.mouse_left_just_unpressed(),
        }
    }
    fn in_view(&self, [x, y]: [f32; 2]) -> bool {
        Ffi.view_contains(x, y)
    }
    fn pick(&self, [x, y]: [f32; 2], sim_world: &ee_sim::World) -> Option<[i32; 2]> {
        let (tile, at) = map_more::pick_tile(map::map_in(sim_world), Ge2DPoint { x, y }, true, sim_world);
        let (x, y) = at.unwrap_or_default();
        (tile != 0).then_some([x, y])
    }
    fn ground(&self, [x, y]: [f32; 2], sim_world: &ee_sim::World) -> [i32; 2] {
        let point = Ge2DPoint { x, y };
        let (tile, _, _) = map::closest_tile(map::map_in(sim_world), point, sim_world);
        let height = map::tile_height(tile, sim_world);
        let at = map::screen_line(point).solve_for_z_point(height).map(|(_, at)| at).unwrap_or_default();
        [at.x as i32, at.y as i32]
    }
    fn begin_paint(&mut self) {
        set_bounds([Ffi.view_left(), Ffi.view_top(), Ffi.view_right(), Ffi.view_bottom()]);
    }
    fn end_paint(&mut self) {
        use crate::ui_host::obj_direct::{gb_window_height, gb_window_width};
        set_bounds([0.0, 0.0, gb_window_width(), gb_window_height()]);
    }
}

pub(super) struct AreaPage(AreaScreen, &'static crate::sim_world::WorldCell);
impl AreaPage {
    pub(crate) fn new(owner: &'static crate::sim_world::WorldCell, index: &mut u32, model: SharedEditorModel) -> Self {
        // Reserve the label, combo and button indices.
        *index += 3;
        Self(AreaScreen::new(model), owner)
    }
    pub(super) fn event(&self, event: PageEvent, selection: u32, sim_world: &mut ee_sim::World) {
        self.0.event(&mut Host(self.1), event, selection, sim_world);
    }
    pub(super) fn set_mode(&self, mode: AreaMode) {
        self.0.set_area_mode(&mut Host(self.1), mode);
    }
}
