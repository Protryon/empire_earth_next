//! Live toolkit host adapters for the scenario editor shell, sub-screens, and triggers editor.

#[cfg(not(test))]
use ee_ui::direct::{self, Cpp};

#[cfg(not(test))]
use super::super::{editor_subscreens, hud};
use super::super::{editor_triggers, scenario_editor};
#[cfg(not(test))]
use super::hud::live_minimap;

/// Commands shared by the normal, full-view and trigger panels.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum ToolbarCommand {
    Tab(u32),
    TogglePanels,
    QuickLoad,
    QuickSave,
}

fn toolbar_command(control: u32) -> Option<ToolbarCommand> {
    use scenario_editor::{CTL_HIDE_UI_CHECKBOX, CTL_TAB_BASE, CTL_TOOLBAR_QUICK_LOAD, CTL_TOOLBAR_QUICK_SAVE};
    Some(match control {
        CTL_HIDE_UI_CHECKBOX => ToolbarCommand::TogglePanels,
        CTL_TOOLBAR_QUICK_LOAD => ToolbarCommand::QuickLoad,
        CTL_TOOLBAR_QUICK_SAVE => ToolbarCommand::QuickSave,
        id if (CTL_TAB_BASE..CTL_TAB_BASE + 7).contains(&id) => ToolbarCommand::Tab(id - CTL_TAB_BASE),
        _ => return None,
    })
}

#[cfg(not(test))]
fn dispatch_toolbar(control: u32) -> bool {
    use crate::screens::editor_form_ffi::{editor_snapshot, quick_file, select_tab, show_panels};
    match toolbar_command(control) {
        Some(ToolbarCommand::Tab(index)) => select_tab(index),
        Some(ToolbarCommand::TogglePanels) => show_panels(editor_snapshot().viewport.hide_requested),
        Some(ToolbarCommand::QuickLoad) => quick_file(false),
        Some(ToolbarCommand::QuickSave) => quick_file(true),
        None => return false,
    }
    true
}

#[cfg(not(test))]
fn read_control_text(form: Cpp, id: u32) -> String {
    if id == crate::screens::editor_form::HELP_ID {
        return crate::screens::editor_form_ffi::editor_snapshot().help.text;
    }
    if id == crate::screens::editor_form::STATUS_ID {
        return crate::screens::editor_form_ffi::editor_snapshot().status.text;
    }
    let ctl = direct::form_control_by_id(form, id);
    if ctl.is_null() {
        return String::new();
    }
    let lbl = crate::screens::hud_direct::label_text(ctl);
    if !lbl.is_empty() {
        return String::from_utf8_lossy(&lbl).into_owned();
    }
    let btn_lbl = direct::button_text_label(ctl);
    if !btn_lbl.is_null() {
        let bl = crate::screens::hud_direct::label_text(btn_lbl);
        if !bl.is_empty() {
            return String::from_utf8_lossy(&bl).into_owned();
        }
    }
    if let Some(idx) = direct::with_fields(ctl, |f| f.mIndex) {
        use crate::screens::menus::MenuHost;
        let mut host = crate::screens::menus_ffi::Form(form, std::ptr::null_mut());
        let ed = host.edit_text(idx);
        if !ed.is_empty() {
            return String::from_utf8_lossy(&ed).into_owned();
        }
    }
    String::new()
}

#[cfg(not(test))]
fn read_list_lines(form: Cpp, id: u32) -> Vec<String> {
    if id == scenario_editor::CTL_TERRAIN_TYPE_LIST {
        return crate::screens::editor_terrain_ffi::active_tab()
            .map(|tab| tab.entries.iter().map(|(name, _)| name.clone()).collect())
            .unwrap_or_default();
    }
    let ctl = direct::form_control_by_id(form, id);
    if ctl.is_null() {
        return Vec::new();
    }
    let combo_l = direct::combo_list(ctl);
    let list_ctl = if combo_l.is_null() { ctl } else { combo_l };
    let mut lines = Vec::new();
    let mut i = 0isize;
    while let Some(line) = direct::list_line(list_ctl, i) {
        lines.push(String::from_utf8_lossy(&line).into_owned());
        i += 1;
    }
    lines
}

#[cfg(not(test))]
fn read_list_selection(form: Cpp, id: u32) -> Option<usize> {
    if id == scenario_editor::CTL_PLAYER_COMBO {
        return crate::screens::editor_form_ffi::player_selector(form as usize).selected;
    }
    let ctl = direct::form_control_by_id(form, id);
    if ctl.is_null() {
        return None;
    }
    let combo_l = direct::combo_list(ctl);
    let list_ctl = if combo_l.is_null() { ctl } else { combo_l };
    let sel = direct::list_call(list_ctl, ee_ui::listobj::EeUiListCall::SelectionIndex, 0, 0)?;
    (sel >= 0).then_some(sel as usize)
}

#[cfg(not(test))]
fn read_is_checked(form: Cpp, id: u32) -> bool {
    let ctl = direct::form_control_by_id(form, id);
    if ctl.is_null() {
        return false;
    }
    if direct::button_call(ctl, ee_ui::buttonobj::EeUiButtonCall::CheckIsChecked, 0, 0).unwrap_or(0) != 0 {
        return true;
    }
    direct::button_call(ctl, ee_ui::buttonobj::EeUiButtonCall::RadioIsChecked, 0, 0).unwrap_or(0) != 0
}

#[cfg(not(test))]
fn read_is_visible(form: Cpp, id: u32) -> bool {
    if id == scenario_editor::CTL_PLAYER_COMBO {
        return crate::screens::editor_form_ffi::player_selector(form as usize).visible;
    }
    let ctl = direct::form_control_by_id(form, id);
    if ctl.is_null() {
        return false;
    }
    direct::with_fields(ctl, |f| f.mDisplayMode == 1).unwrap_or(false)
}

/// Fit once when a hover matures. The popup stays at that position until the hover changes.
#[cfg(not(test))]
fn read_help_popup(form: Cpp) -> Option<editor_subscreens::help::HelpPopup> {
    use crate::iced_ui::toolkit_text::{ControlFont, ToolkitFont};
    use crate::screens::editor_form_ffi;
    use ee_base::plat_ui::label_fit::{location_rects, TEXT_LABEL_MARGIN};
    use ee_ui::UiRect;

    let now = ee_base::plat_core::time::PlatTimeMilliseconds64();
    let mut active = None;
    editor_form_ffi::update_model(form as usize, |state| {
        if state.help.ready(now) {
            active = Some(state.help.clone());
        }
    });
    let mut help = active?;
    if !help.visible {
        let font = ControlFont::global(crate::gamecpp::startup::FONT_U531934);
        let font = ToolkitFont::new(font.face, font.px, font.bold)?;
        let (_, text_rect) = location_rects(UiRect::new(0.0, 0.0, 399.0, 399.0), 0, false);
        let lines = font.wrap(&help.text, text_rect.width());
        let width = lines.iter().map(|line| font.measure(line)).max()? + TEXT_LABEL_MARGIN as i32;
        let height = font.line_height() * lines.len() as i32;
        let at = direct::form(form)?.tooltip_origin(UiRect::new(0.0, 0.0, width as f32, height as f32))?;
        let (x, y) = (at.x as i32, at.y as i32);
        editor_form_ffi::update_model(form as usize, |state| {
            if state.help == help {
                help.rect = [x, y, x + width, y + height];
                help.lines = lines;
                help.visible = true;
                state.help = help.clone();
            }
        });
    }
    help.visible.then(|| editor_subscreens::help::HelpPopup::new(help.rect, help.text))?
}

/// The address answered by a toolkit call as the control it names (null for 0).
#[cfg(not(test))]
fn control_at(address: Option<isize>) -> Cpp {
    core::ptr::with_exposed_provenance_mut(address.unwrap_or(0) as usize)
}

/// List or multi-line edit box `id`'s scroll bar and that bar's slider (null where there is none).
#[cfg(not(test))]
fn list_bar(form: Cpp, id: u32) -> (Cpp, Cpp) {
    let ctl = direct::form_control_by_id(form, id);
    let bar = control_at(
        direct::list_call(ctl, ee_ui::listobj::EeUiListCall::ScrollBar, 0, 0)
            .or_else(|| direct::edit_call(ctl, ee_ui::editobj::EeUiEditCall::ScrollBar, 0, 0)),
    );
    let slider =
        control_at(direct::scroll_bar_call_f(bar, ee_ui::scrollbarobj::EeUiScrollBarCall::Slider, 0, 0, &[0.0; 4]));
    (bar, slider)
}

/// List `id`'s window and its bar's thumb, as the toolkit holds them.
#[cfg(not(test))]
fn read_list_scroll(form: Cpp, id: u32) -> Option<editor_subscreens::scroll::ListScroll> {
    use ee_ui::listobj::EeUiListCall as L;
    let list = direct::form_control_by_id(form, id);
    let top = direct::list_call(list, L::DisplayLine, 0, 0)?;
    let shown = direct::list_call(list, L::NumberLinesDisplayed, 0, 0).unwrap_or(0);
    let (bar, slider) = list_bar(form, id);
    let bar_shown = !bar.is_null() && direct::with_fields(bar, |f| f.mDisplayMode == 1).unwrap_or(false);
    let mut f = [0.0f32; 4];
    let thumb = (bar_shown
        && direct::slider_call_f(slider, ee_ui::sliderobj::EeUiSliderCall::ThumbRectangle, 0, 0, &mut f).is_some())
    .then(|| [f[1] as i32, f[3] as i32, f[2] as i32, f[0] as i32]);
    Some(editor_subscreens::scroll::ListScroll {
        top: top.max(0) as usize,
        shown: shown.max(0) as usize,
        thumb,
        track_top: control_top(slider),
    })
}

/// A control's top (its rectangle's, rounded), if it is one.
#[cfg(not(test))]
fn control_top(ctl: Cpp) -> Option<i32> {
    direct::with_fields(ctl, |f| f.mRectangle.top.round() as i32)
}

/// The toolkit form's mouse location set to the design point (`UIForm::UpdateMouseLocation`: its mouse-over control
/// and help label follow the iced pointer).
#[cfg(not(test))]
fn pointer_at(form: Cpp, x: i32, y: i32) {
    let mut f = [x as f32, y as f32, 0.0, 0.0];
    direct::form_call_f(form, ee_ui::formobj::EeUiFormCall::UpdateMouseLocation, 0, 0, &mut f);
}

/// A list's scroll bar input on the toolkit's bar.
#[cfg(not(test))]
fn dispatch_list_scroll(form: Cpp, call: editor_subscreens::scroll::ListScrollCall) {
    use editor_subscreens::scroll::ListScrollCall as C;
    use ee_ui::sliderobj::EeUiSliderCall as S;
    match call {
        C::Step { control, by } => {
            let (bar, _) = list_bar(form, control);
            direct::scroll_bar_call_f(
                bar,
                ee_ui::scrollbarobj::EeUiScrollBarCall::IncrementBy,
                by as isize,
                0,
                &[0.0; 4],
            );
        }
        C::Drag { control, x, y } => {
            let (_, slider) = list_bar(form, control);
            direct::slider_call_f(slider, S::DragTo, 0, 0, &mut [x as f32, y as f32, 0.0, 0.0]);
        }
        C::Release { control, x, y } => {
            let (_, slider) = list_bar(form, control);
            direct::slider_call_f(slider, S::ButtonUpAt, 0, 0, &mut [x as f32, y as f32, 0.0, 0.0]);
        }
        C::Wheel { control, by } => {
            let list = direct::form_control_by_id(form, control);
            direct::list_call(list, ee_ui::listobj::EeUiListCall::MouseWheelTurned, by as isize, 0);
        }
    }
}

/// The slider's thumb rectangle (left, top, right, bottom), if `id` is a slider.
#[cfg(not(test))]
fn read_slider_thumb(form: Cpp, id: u32) -> Option<[i32; 4]> {
    let ctl = direct::form_control_by_id(form, id);
    let mut f = [0.0f32; 4];
    direct::slider_call_f(ctl, ee_ui::sliderobj::EeUiSliderCall::ThumbRectangle, 0, 0, &mut f)?;
    // the rectangle's floats: bottom, left, right, top
    Some([f[1] as i32, f[3] as i32, f[2] as i32, f[0] as i32])
}

#[cfg(not(test))]
pub(crate) struct LiveScenarioEditorHost(pub(crate) Cpp);

#[cfg(not(test))]
impl scenario_editor::ScenarioEditorHost for LiveScenarioEditorHost {
    fn string(&mut self, id: u32) -> String {
        crate::screens::hud_direct::resource_string(id as i64)
            .map(|b| String::from_utf8_lossy(b).into_owned())
            .unwrap_or_default()
    }

    fn label_text(&mut self, control: u32) -> String {
        if let Some(row) = crate::screens::editor_elevation::ElevationRow::from_id(control) {
            return row.text(crate::screens::editor_form_ffi::editor_snapshot().elevation, |id| self.string(id));
        }
        read_control_text(self.0, control)
    }

    fn list_lines(&mut self, control: u32) -> Vec<String> {
        if control == scenario_editor::CTL_UNIT_LIST {
            return crate::screens::editor_form_ffi::unit_classes(self.0 as usize).labels.to_vec();
        }
        if control == scenario_editor::CTL_PLAYER_COMBO {
            return crate::screens::editor_form_ffi::player_selector(self.0 as usize).labels(|id| self.string(id));
        }
        read_list_lines(self.0, control)
    }

    fn list_selection(&mut self, control: u32) -> Option<usize> {
        if control == scenario_editor::CTL_UNIT_LIST {
            return crate::screens::editor_form_ffi::unit_classes(self.0 as usize).selected;
        }
        use scenario_editor::{CTL_TERRAIN_COLOR_LIST, CTL_TERRAIN_TYPE_LIST};
        match control {
            CTL_TERRAIN_TYPE_LIST => {
                crate::screens::editor_form_ffi::editor_snapshot().terrain.kind.map(|row| row as usize)
            }
            CTL_TERRAIN_COLOR_LIST => {
                crate::screens::editor_form_ffi::editor_snapshot().terrain.colour.map(|row| row as usize)
            }
            _ => read_list_selection(self.0, control),
        }
    }

    fn is_checked(&mut self, control: u32) -> bool {
        if control == scenario_editor::CTL_HIDE_UI_CHECKBOX {
            return !crate::screens::editor_form_ffi::editor_snapshot().viewport.hide_requested;
        }
        if let Some(mode) = crate::screens::editor_map::MapMode::from_radio(control) {
            return crate::screens::editor_form_ffi::editor_snapshot().map_mode == mode;
        }
        if let Some(mode) = scenario_editor::TerrainPaintMode::from_radio(control) {
            return crate::screens::editor_form_ffi::editor_snapshot().terrain.mode == mode;
        }
        if let Some(tool) = scenario_editor::ElevationTool::from_radio(control) {
            return crate::screens::editor_form_ffi::editor_snapshot().elevation.tool == tool;
        }
        read_is_checked(self.0, control)
    }

    fn map_mode(&mut self) -> crate::screens::editor_map::MapMode {
        crate::screens::editor_form_ffi::editor_snapshot().map_mode
    }

    fn is_visible(&mut self, control: u32) -> bool {
        if control == scenario_editor::CTL_HIDE_UI_CHECKBOX {
            return crate::screens::editor_form_ffi::editor_snapshot().current_tab == 4;
        }
        read_is_visible(self.0, control)
    }

    fn slider_value(&mut self, control: u32) -> Option<i32> {
        let elevation = crate::screens::editor_form_ffi::editor_snapshot().elevation;
        (elevation.tool.slider() == control).then(|| elevation.value())
    }

    fn cargo(&mut self) -> crate::screens::editor_unit::classes::Cargo {
        crate::screens::editor_form_ffi::cargo(self.0 as usize)
    }
    fn unit_filters(&mut self) -> crate::screens::editor_unit::UnitFilters {
        crate::screens::editor_form_ffi::unit_filters(self.0 as usize)
    }
    fn unit_palette(&mut self) -> crate::screens::editor_unit::UnitPalette {
        crate::screens::editor_form_ffi::unit_palette(self.0 as usize)
    }

    fn active_tab_index(&mut self) -> usize {
        crate::screens::editor_form_ffi::editor_snapshot().current_tab
    }

    fn brush_size(&mut self) -> usize {
        crate::screens::editor_form_ffi::editor_snapshot().brush.size as usize
    }

    fn terrain_entries(&mut self) -> Vec<(String, String)> {
        crate::screens::editor_terrain_ffi::active_tab().map(|tab| tab.entries.clone()).unwrap_or_default()
    }

    fn terrain_thumbnails(&mut self) -> std::sync::Arc<[Option<iced_core::image::Handle>]> {
        crate::screens::editor_terrain_ffi::active_tab().map(|tab| tab.previews.clone()).unwrap_or_default()
    }
    fn terrain_preview(&mut self) -> Option<iced_core::image::Handle> {
        crate::screens::editor_form_ffi::editor_snapshot().terrain_preview.map(|preview| preview.image)
    }
    fn terrain_color_ramps(&mut self) -> Vec<Vec<[f32; 3]>> {
        crate::screens::editor_terrain_ffi::active_tab().map(|tab| tab.ramps.clone()).unwrap_or_default()
    }

    fn minimap(&mut self, rect_w: f32, rect_h: f32) -> hud::MinimapSnapshot {
        let size = direct::form_rect(self.0).map(|r| (r.width(), r.height())).unwrap_or((1024.0, 768.0));
        live_minimap(size, rect_w, rect_h)
    }

    fn controls(
        &mut self,
        wanted: &[(u32, editor_triggers::DetailControlKind)],
    ) -> Vec<editor_triggers::DetailControl> {
        if wanted == scenario_editor::MAP_TAB_CONTROLS {
            let model = crate::screens::editor_form_ffi::editor_snapshot();
            return scenario_editor::map::controls(&model.map, model.map_mode, |id| self.string(id));
        }
        wanted.iter().filter_map(|&(id, kind)| read_control(self.0, id, kind, false)).collect()
    }

    fn slider_thumb(&mut self, control: u32) -> Option<[i32; 4]> {
        let elevation = crate::screens::editor_form_ffi::editor_snapshot().elevation;
        (elevation.tool.slider() == control).then(|| elevation.thumb())
    }

    fn help_popup(&mut self) -> Option<editor_subscreens::help::HelpPopup> {
        read_help_popup(self.0)
    }

    fn list_scroll(&mut self, control: u32) -> Option<editor_subscreens::scroll::ListScroll> {
        if control == scenario_editor::CTL_UNIT_LIST {
            let classes = crate::screens::editor_form_ffi::unit_classes(self.0 as usize);
            return Some(editor_subscreens::scroll::ListTrack::CLASSES.window(classes.top, classes.ids.len()));
        }
        if matches!(control, scenario_editor::CTL_TERRAIN_TYPE_LIST | scenario_editor::CTL_TERRAIN_COLOR_LIST) {
            let tab = crate::screens::editor_terrain_ffi::active_tab()?;
            let total =
                if control == scenario_editor::CTL_TERRAIN_TYPE_LIST { tab.entries.len() } else { tab.ramps.len() };
            let selection = crate::screens::editor_form_ffi::editor_snapshot().terrain;
            return Some(scenario_editor::terrain_scroll::window(&selection, control, total));
        }
        read_list_scroll(self.0, control)
    }

    fn unit_rotation(&mut self) -> u32 {
        crate::screens::editor_form_ffi::unit_rotation(self.0 as usize).index()
    }
}

#[cfg(not(test))]
pub(crate) fn read_scenario_editor_snapshot(form: Cpp) -> scenario_editor::Snapshot {
    scenario_editor::Snapshot::read(&mut LiveScenarioEditorHost(form))
}

#[cfg(not(test))]
fn dispatch_editor_minimap(input: scenario_editor::EditorMinimapInput) {
    use crate::screens::editor_form::MINIMAP_BORDER;
    use crate::screens::mini_map_calls::{hud_target, HudTarget};
    if crate::gamecpp::globals::get!(gMiniMap).is_null() {
        return;
    }
    match hud_target(&mut crate::screens::game_cpp::Ffi, input.event, input.size_fraction, MINIMAP_BORDER) {
        Some(HudTarget::Queued(action)) => crate::screens::actions_ffi::post_minimap(action),
        Some(HudTarget::Flare { x, y }) => {
            crate::screens::ui14a_direct::mm_send_flare(x, y);
            crate::screens::uit_direct::mm_pointer_clear();
        }
        None => {}
    }
}

#[cfg(not(test))]
pub(crate) fn dispatch_scenario_editor_action(form: Cpp, action: scenario_editor::Action) {
    match action {
        scenario_editor::Action::Minimap(input) => dispatch_editor_minimap(input),
        scenario_editor::Action::SelectUnitFilter(filter) => {
            crate::screens::editor_form_ffi::select_unit_filter(form as usize, filter);
        }
        scenario_editor::Action::SelectUnitPalette(palette) => {
            crate::screens::editor_form_ffi::select_unit_palette(form as usize, palette);
        }
        scenario_editor::Action::SelectElevationTool(tool) => {
            crate::screens::editor_form_ffi::update_model(form as usize, |m| m.elevation.select(tool));
        }
        scenario_editor::Action::ScenarioEvent(event) => {
            let mut host = crate::screens::menus_ffi::Form(form, std::ptr::null_mut());
            crate::screens::scenario_editor_ffi::dispatch(&mut host, event);
        }
        scenario_editor::Action::TriggerControl(control) => {
            if dispatch_toolbar(control) {
                return;
            }
            if let Some(mode) = crate::screens::editor_map::MapMode::from_radio(control) {
                crate::screens::editor_form_ffi::select_map_mode(form as usize, mode);
                return;
            }
            if control == scenario_editor::CTL_MAP_CREATE {
                crate::screens::editor_map_ffi::create_from_model();
                return;
            }
            if let Some(mode) = scenario_editor::TerrainPaintMode::from_radio(control) {
                crate::screens::editor_form_ffi::update_model(form as usize, |model| model.terrain.mode = mode);
                return;
            }
            use crate::screens::editor_brush::BrushRow;
            if let Some(BrushRow::Preset(size)) = BrushRow::from_id(control) {
                crate::screens::editor_form_ffi::update_model(form as usize, |model| model.brush.size = size);
                return;
            }
            let ctl = direct::form_control_by_id(form, control);
            if !ctl.is_null() {
                direct::button_virtual_up(ctl);
            }
        }
        scenario_editor::Action::RemoveCargo => crate::screens::ui15a_direct::remove_cargo(form as usize),
        scenario_editor::Action::SelectListLine { control, line } => {
            if control == scenario_editor::CTL_CARGO_LIST {
                return crate::screens::editor_form_ffi::update_model(form as usize, |state| {
                    state.cargo.select(line as usize)
                });
            }
            if control == scenario_editor::CTL_UNIT_LIST {
                return crate::screens::editor_form_ffi::select_unit_class(form as usize, line as usize);
            }
            if matches!(control, scenario_editor::CTL_TERRAIN_TYPE_LIST | scenario_editor::CTL_TERRAIN_COLOR_LIST) {
                crate::screens::editor_terrain_ffi::pick_terrain(
                    line,
                    control == scenario_editor::CTL_TERRAIN_COLOR_LIST,
                );
                return;
            }
            let ctl = direct::form_control_by_id(form, control);
            if !ctl.is_null() {
                let combo_l = direct::combo_list(ctl);
                let list_ctl = if combo_l.is_null() { ctl } else { combo_l };
                let fire = isize::from(control == scenario_editor::CTL_UNIT_LIST);
                direct::list_call(list_ctl, ee_ui::listobj::EeUiListCall::ChangeSelectionIndex, line as isize, fire);
            }
        }
        scenario_editor::Action::CommitComboLine { control, line } => {
            if control == scenario_editor::CTL_PLAYER_COMBO {
                return crate::screens::editor_form_ffi::choose_player(line);
            }
            if scenario_editor::MAP_TAB_CONTROLS.contains(&(control, editor_triggers::DetailControlKind::Combo)) {
                crate::screens::editor_form_ffi::update_model(form as usize, |m| m.map_mut().pick(control, line));
                return;
            }
            let ctl = direct::form_control_by_id(form, control);
            direct::combo_call(ctl, ee_ui::comboobj::EeUiComboCall::CommitLine, line as isize, 0);
        }
        scenario_editor::Action::SetEditText { control, text } => {
            crate::screens::editor_form_ffi::update_model(form as usize, |m| m.map_mut().edit(control, text));
        }
        scenario_editor::Action::SliderDragTo { control, y, .. } => {
            crate::screens::editor_form_ffi::update_model(form as usize, |m| m.elevation.drag(control, y));
        }
        scenario_editor::Action::ListScroll(call) => {
            if call.control() == scenario_editor::CTL_CARGO_LIST {
                return crate::screens::editor_form_ffi::update_model(form as usize, |state| {
                    let cargo = &mut state.cargo;
                    cargo.top = editor_subscreens::scroll::ListTrack::CARGO.scroll(cargo.top, cargo.ids.len(), &call);
                });
            }
            if call.control() == scenario_editor::CTL_UNIT_LIST {
                return crate::screens::editor_form_ffi::update_model(form as usize, |model| {
                    let list = &mut model.unit_classes;
                    list.top = editor_subscreens::scroll::ListTrack::CLASSES.scroll(list.top, list.ids.len(), &call);
                });
            }
            let mut handled = false;
            if let Some(tab) = crate::screens::editor_terrain_ffi::active_tab() {
                let counts = [tab.entries.len(), tab.ramps.len()];
                crate::screens::editor_form_ffi::update_model(form as usize, |model| {
                    handled = scenario_editor::terrain_scroll::scroll(&mut model.terrain, &call, counts);
                });
            }
            if !handled {
                dispatch_list_scroll(form, call);
            }
        }
        scenario_editor::Action::PointerAt { x, y } => pointer_at(form, x, y),
        scenario_editor::Action::RotateStep(step) => {
            crate::screens::editor_unit_ffi::rotate(
                form as usize,
                crate::screens::editor_unit::RotationInput::Step(step),
            );
        }
        scenario_editor::Action::SliderReleaseAt { control, y, .. } => {
            crate::screens::editor_form_ffi::update_model(form as usize, |m| m.elevation.page(control, y));
        }
        scenario_editor::Action::SelectPlayer(idx) => {
            // This action is followed by the editor's new-player event.
            crate::screens::editor_form_ffi::update_model(form as usize, |state| {
                state.player_selector.select(idx);
            });
        }
    }
}

#[cfg(not(test))]
impl editor_subscreens::EditorSubscreensHost for LiveScenarioEditorHost {
    fn string(&mut self, id: u32) -> String {
        <Self as scenario_editor::ScenarioEditorHost>::string(self, id)
    }

    fn label_text(&mut self, control: u32) -> String {
        if (editor_subscreens::CTL_INSTR_MAP_LABEL..=editor_subscreens::CTL_INSTR_LOCALIZATION).contains(&control)
            || control == editor_subscreens::CTL_INSTR_HISTORY
        {
            let draft = crate::screens::editor_instructions_ffi::draft(self.0 as usize);
            return draft.field(control).map(|s| String::from_utf8_lossy(s).into_owned()).unwrap_or_default();
        }
        if let Some(id) =
            control.checked_sub(1).filter(|&id| crate::screens::editor_players::citizens_row(id).is_some())
        {
            return crate::screens::editor_form_ffi::player_slider(self.0 as usize, id)
                .map(|s| s.value.to_string())
                .unwrap_or_default();
        }
        if let Some(player) = crate::screens::editor_players::PlayerIdentity::name_row(control) {
            return crate::screens::editor_form_ffi::player_identity(self.0 as usize, player).text().into_owned();
        }
        if let Some(field) = crate::screens::editor_players::PlayerResource::by_id(control) {
            return crate::screens::editor_form_ffi::player_resource(self.0 as usize, field).1;
        }
        <Self as scenario_editor::ScenarioEditorHost>::label_text(self, control)
    }

    fn list_lines(&mut self, control: u32) -> Vec<String> {
        if let Some(i) = crate::screens::editor_instructions::media_index(control) {
            let none = self.string(20009);
            return crate::screens::editor_instructions_ffi::draft(self.0 as usize).files[i].lines(none);
        }
        if control == editor_subscreens::CTL_PLAYERS_MAX_COMBO {
            let players = <Self as scenario_editor::ScenarioEditorHost>::string(
                self,
                crate::screens::editor_players::EE_SCREENS_SEPL_IDS_SE_PLAYERS,
            );
            return crate::screens::editor_form_ffi::player_counts(self.0 as usize).labels(&players);
        }
        if let Some(side) = crate::screens::editor_players::tech::Side::from_id(control) {
            return crate::screens::editor_form_ffi::technologies(self.0 as usize)
                .map(|(lists, ..)| lists[side as usize].labels.to_vec())
                .unwrap_or_default();
        }
        if let Some(row) = crate::screens::editor_players::civs::Civilization::row(control) {
            return crate::screens::editor_form_ffi::player_civ(self.0 as usize, row).labels();
        }
        if let Some(row) = crate::screens::editor_players::engine::EngineChoice::row(control) {
            return crate::screens::editor_form_ffi::player_engine(self.0 as usize, row).labels(
                |id| <Self as scenario_editor::ScenarioEditorHost>::string(self, id),
                crate::cp_engine::choice_name,
            );
        }
        if let Some(field) = crate::screens::editor_players::epochs::EpochField::by_id(control) {
            let row = crate::screens::editor_form_ffi::player_epochs(self.0 as usize, field.row);
            return field.lines(row, |id| <Self as scenario_editor::ScenarioEditorHost>::string(self, id));
        }
        <Self as scenario_editor::ScenarioEditorHost>::list_lines(self, control)
    }

    fn list_selection(&mut self, control: u32) -> Option<usize> {
        if let Some(i) = crate::screens::editor_instructions::media_index(control) {
            return Some(crate::screens::editor_instructions_ffi::draft(self.0 as usize).files[i].selection());
        }
        if control == editor_subscreens::CTL_PLAYERS_MAX_COMBO {
            return crate::screens::editor_form_ffi::player_counts(self.0 as usize).selection();
        }
        if let Some(side) = crate::screens::editor_players::tech::Side::from_id(control) {
            return crate::screens::editor_form_ffi::technologies(self.0 as usize)?.0[side as usize].selected;
        }
        if let Some(row) = crate::screens::editor_players::civs::Civilization::row(control) {
            return Some(crate::screens::editor_form_ffi::player_civ(self.0 as usize, row).index());
        }
        if let Some(row) = crate::screens::editor_players::engine::EngineChoice::row(control) {
            return Some(crate::screens::editor_form_ffi::player_engine(self.0 as usize, row).index());
        }
        if let Some(field) = crate::screens::editor_players::epochs::EpochField::by_id(control) {
            let row = crate::screens::editor_form_ffi::player_epochs(self.0 as usize, field.row);
            return Some(field.index(row) as usize);
        }
        <Self as scenario_editor::ScenarioEditorHost>::list_selection(self, control)
    }

    fn is_checked(&mut self, control: u32) -> bool {
        if let Some(check) = crate::screens::editor_players::PlayerCheck::by_id(control) {
            return crate::screens::editor_form_ffi::player_check(self.0 as usize, check).1;
        }
        <Self as scenario_editor::ScenarioEditorHost>::is_checked(self, control)
    }

    fn map_mode(&mut self) -> editor_subscreens::MapMode {
        <Self as scenario_editor::ScenarioEditorHost>::map_mode(self)
    }

    fn is_visible(&mut self, control: u32) -> bool {
        if let Some(check) = crate::screens::editor_players::PlayerCheck::by_id(control) {
            return crate::screens::editor_form_ffi::player_check(self.0 as usize, check).0;
        }
        if let Some(player) = crate::screens::editor_players::PlayerIdentity::name_row(control) {
            return crate::screens::editor_form_ffi::player_identity(self.0 as usize, player).name_shown;
        }
        if let Some(field) = crate::screens::editor_players::PlayerResource::by_id(control) {
            return crate::screens::editor_form_ffi::player_resource(self.0 as usize, field).0;
        }
        if let Some(row) = crate::screens::editor_players::civs::Civilization::row(control) {
            return crate::screens::editor_form_ffi::player_civ(self.0 as usize, row).shown;
        }
        if let Some(row) = crate::screens::editor_players::engine::EngineChoice::row(control) {
            return crate::screens::editor_form_ffi::player_engine(self.0 as usize, row).shown;
        }
        if let Some(field) = crate::screens::editor_players::epochs::EpochField::by_id(control) {
            return crate::screens::editor_form_ffi::player_epochs(self.0 as usize, field.row).shown;
        }
        <Self as scenario_editor::ScenarioEditorHost>::is_visible(self, control)
    }

    fn slider_value(&mut self, control: u32) -> Option<i32> {
        crate::screens::editor_form_ffi::player_slider(self.0 as usize, control).map(|s| s.value)
    }

    fn slider_thumb(&mut self, control: u32) -> Option<[i32; 4]> {
        crate::screens::editor_form_ffi::player_slider(self.0 as usize, control).map(|s| s.thumb())
    }

    fn help_popup(&mut self) -> Option<editor_subscreens::help::HelpPopup> {
        read_help_popup(self.0)
    }

    fn tech_marks(&mut self, control: u32) -> Vec<usize> {
        use crate::screens::editor_players::tech::{live, Side};
        let Some(side) = Side::from_id(control) else { return Vec::new() };
        let Some((lists, player, ..)) = crate::screens::editor_form_ffi::technologies(self.0 as usize) else {
            return Vec::new();
        };
        live::marks(&lists[side as usize], side, player)
    }
    fn list_scroll(&mut self, control: u32) -> Option<editor_subscreens::scroll::ListScroll> {
        let side = crate::screens::editor_players::tech::Side::from_id(control)?;
        let lists = crate::screens::editor_form_ffi::technologies(self.0 as usize)?.0;
        Some(editor_subscreens::tech_scroll::window(&lists[side as usize], side))
    }

    fn display_epochs(&mut self) -> bool {
        crate::screens::editor_form_ffi::display_epochs(self.0 as usize)
    }

    fn tech_filter(&mut self) -> crate::screens::editor_players::TechFilter {
        crate::screens::editor_form_ffi::tech_filter(self.0 as usize)
    }
    fn players_page(&mut self) -> usize {
        crate::screens::editor_form_ffi::player_page(self.0 as usize) as usize
    }

    fn active_tab_index(&mut self) -> usize {
        <Self as scenario_editor::ScenarioEditorHost>::active_tab_index(self)
    }

    fn game_options(&mut self) -> Option<crate::screens::editor_players::options::GameOptions> {
        crate::screens::editor_form_ffi::game_options(self.0 as usize)
    }

    fn diplomacy_grid(&mut self) -> Option<(crate::screens::editor_players::DiplomacyGrid, usize)> {
        crate::screens::editor_form_ffi::diplomacy_grid(self.0 as usize)
    }

    fn player_color_rgb(&mut self, player_idx: usize) -> [u8; 3] {
        let rgb = crate::screens::editor_form_ffi::player_identity(self.0 as usize, player_idx + 1).rgb();
        [
            (rgb[0].clamp(0.0, 1.0) * 255.0).round() as u8,
            (rgb[1].clamp(0.0, 1.0) * 255.0).round() as u8,
            (rgb[2].clamp(0.0, 1.0) * 255.0).round() as u8,
        ]
    }

    fn trigger_draft(&mut self) -> crate::screens::editor_tscreen::TriggerDraft {
        crate::screens::editor_form_ffi::editor_snapshot().trigger_draft
    }
    fn trigger_entries(&mut self) -> crate::screens::editor_tscreen::TriggerEntries {
        crate::screens::editor_form_ffi::editor_snapshot().trigger_entries
    }
    fn area_state(&mut self) -> crate::screens::editor_area::TriggerArea {
        crate::screens::editor_form_ffi::editor_snapshot().trigger_area
    }
}

#[cfg(not(test))]
pub(crate) fn read_editor_subscreens_snapshot(form: Cpp) -> editor_subscreens::Snapshot {
    editor_subscreens::Snapshot::read(&mut LiveScenarioEditorHost(form))
}

#[cfg(not(test))]
pub(crate) fn dispatch_editor_subscreens_action(form: Cpp, action: editor_subscreens::Action) {
    match action {
        editor_subscreens::Action::MoveTechnology(arrow) => {
            crate::screens::ui15a_direct::move_technology(form as usize, arrow);
        }
        editor_subscreens::Action::SetDisplayEpochs(shown) => {
            crate::screens::editor_form_ffi::set_display_epochs(form as usize, shown);
        }
        editor_subscreens::Action::SelectTechFilter(filter) => {
            crate::screens::editor_form_ffi::select_tech_filter(form as usize, filter);
        }
        editor_subscreens::Action::SetAllPlayers => crate::screens::ui15a_direct::copy_first_player_to_all(),
        editor_subscreens::Action::SelectPlayerPage(page) => {
            crate::screens::ui15a_direct::select_player_page(page);
        }
        editor_subscreens::Action::ChooseEntry(row) => {
            crate::screens::editor_tabsx::choose_trigger_entry(form as usize, row);
        }
        editor_subscreens::Action::SetAreaMode(mode) => {
            crate::screens::editor_tabsx::select_area_mode(form as usize, mode);
        }
        editor_subscreens::Action::ScenarioEvent(event) => {
            let mut host = crate::screens::menus_ffi::Form(form, std::ptr::null_mut());
            crate::screens::scenario_editor_ffi::dispatch(&mut host, event);
        }
        editor_subscreens::Action::TriggerControl(control) if editor_subscreens::CTL_OPT_CHECKS.contains(&control) => {
            crate::screens::editor_form_ffi::update_model(form as usize, |model| {
                if let Some(check) = model.game_options.check(control) {
                    *check = !*check;
                }
            });
        }
        editor_subscreens::Action::TriggerControl(editor_subscreens::CTL_INSTR_IMPORT) => {
            crate::screens::editor_instructions_ffi::localization_event(form, true);
        }
        editor_subscreens::Action::TriggerControl(editor_subscreens::CTL_INSTR_EXPORT) => {
            crate::screens::editor_instructions_ffi::localization_event(form, false);
        }
        editor_subscreens::Action::TriggerControl(control) => {
            if let Some(check) = crate::screens::editor_players::PlayerCheck::by_id(control) {
                crate::screens::editor_form_ffi::update_model(form as usize, |m| {
                    let value = check.value(&mut m.player_checks);
                    *value = !*value;
                });
            } else if !dispatch_toolbar(control) {
                let ctl = direct::form_control_by_id(form, control);
                if !ctl.is_null() {
                    let mut f = [0.0f32; 4];
                    // a button's (a check box's, a shell button's) virtual ButtonUp, as a click ends in: the record's
                    // ButtonUp op does not reach a check box's toggle
                    if direct::control_is(ctl, ee_ui::controlobj::EeUiControlKind::Button) {
                        direct::button_virtual_up(ctl);
                    } else {
                        direct::control_virtual(ctl, ee_ui::obj::EeUiOp::ButtonUp, 0, 0, &mut f);
                    }
                }
            }
        }
        editor_subscreens::Action::SelectListLine { control, line } => {
            if control == scenario_editor::CTL_UNIT_LIST {
                return crate::screens::editor_form_ffi::select_unit_class(form as usize, line);
            }
            if let Some(side) = crate::screens::editor_players::tech::Side::from_id(control) {
                return crate::screens::editor_form_ffi::update_model(form as usize, |state| {
                    state.tech_lists[side as usize].select(line)
                });
            }
            let ctl = direct::form_control_by_id(form, control);
            if !ctl.is_null() {
                let combo_l = direct::combo_list(ctl);
                let list_ctl = if combo_l.is_null() { ctl } else { combo_l };
                direct::list_call(list_ctl, ee_ui::listobj::EeUiListCall::ChangeSelectionIndex, line as isize, 0);
            }
        }
        editor_subscreens::Action::SelectPlayer(idx) => {
            // This action is followed by the editor's new-player event.
            crate::screens::editor_form_ffi::update_model(form as usize, |state| {
                state.player_selector.select(idx);
            });
        }
        editor_subscreens::Action::CommitComboLine { control, line } => {
            if let Some(row) = crate::screens::editor_players::civs::Civilization::row(control) {
                return crate::screens::editor_form_ffi::update_model(form as usize, |m| {
                    m.player_civs[row].select(line as u32)
                });
            }
            if let Some(row) = crate::screens::editor_players::engine::EngineChoice::row(control) {
                return crate::screens::editor_form_ffi::update_model(form as usize, |m| {
                    m.player_engines[row].select(line as u32)
                });
            }
            if let Some(i) = crate::screens::editor_instructions::media_index(control) {
                return crate::screens::editor_form_ffi::update_model(form as usize, |m| {
                    m.instructions_mut().files[i].pick(line as usize)
                });
            }
            if let Some(field) = crate::screens::editor_players::epochs::EpochField::by_id(control) {
                return crate::screens::editor_form_ffi::update_model(form as usize, |m| {
                    field.select(&mut m.player_epochs, line as u32)
                });
            }
            if control == scenario_editor::CTL_PLAYER_COMBO {
                return crate::screens::editor_form_ffi::choose_player(line);
            }
            if control == editor_subscreens::CTL_PLAYERS_MAX_COMBO {
                return crate::screens::ui15a_direct::choose_player_count(line as usize);
            }
            let ctl = direct::form_control_by_id(form, control);
            if !ctl.is_null() {
                direct::combo_call(ctl, ee_ui::comboobj::EeUiComboCall::CommitLine, line as isize, 0);
            }
        }
        editor_subscreens::Action::SetEditText { control, text } => {
            if let Some(player) = crate::screens::editor_players::PlayerIdentity::name_row(control) {
                crate::screens::editor_form_ffi::update_model(form as usize, |m| {
                    m.player_identities[player].edit(text.as_bytes())
                });
                return;
            }
            if let Some(field) = crate::screens::editor_players::PlayerResource::by_id(control) {
                crate::screens::editor_form_ffi::update_model(form as usize, |m| {
                    field.edit(&mut m.player_resources, &text)
                });
                return;
            }
            crate::screens::editor_form_ffi::update_model(form as usize, |m| {
                m.instructions_mut().edit(control, text.into_bytes())
            });
        }
        editor_subscreens::Action::SliderDragTo { control, x, .. } => {
            crate::screens::editor_form_ffi::update_model(form as usize, |model| {
                if let Some(slider) = model.player_slider(control) {
                    slider.drag(x);
                }
            });
        }
        editor_subscreens::Action::SliderReleaseAt { control, x, y } => {
            crate::screens::editor_form_ffi::update_model(form as usize, |model| {
                if let Some(slider) = model.player_slider(control) {
                    slider.page(x, y);
                }
            });
        }
        editor_subscreens::Action::CycleColor { control, back } => {
            if let Some(row) = crate::screens::editor_players::PlayerIdentity::color_row(control) {
                crate::screens::editor_form_ffi::update_model(form as usize, |state| {
                    state.player_identities[row].cycle_color(back)
                });
            }
        }
        editor_subscreens::Action::ListScroll(call) => {
            crate::screens::editor_form_ffi::update_model(form as usize, |state| {
                editor_subscreens::tech_scroll::scroll(&mut state.tech_lists, call)
            })
        }
        editor_subscreens::Action::PointerAt { x, y } => {
            pointer_at(form, x, y);
            crate::screens::editor_form_ffi::hover_diplomacy(form as usize, x, y);
            crate::screens::editor_instructions_ffi::hover(form as usize, x, y);
        }
        editor_subscreens::Action::ToggleDiplomacy(control) => {
            crate::screens::editor_form_ffi::toggle_diplomacy(form as usize, control);
        }
        editor_subscreens::Action::EnterKey(control) => {
            crate::screens::editor_instructions_ffi::submit(form as usize, control);
        }
    }
}

#[cfg(not(test))]
pub(crate) fn is_editor_triggers_tab_active(form: Cpp) -> bool {
    scenario_editor::ScenarioEditorHost::active_tab_index(&mut LiveScenarioEditorHost(form)) == 4
}

#[cfg(not(test))]
struct LiveEditorTriggersHost(Cpp, crate::screens::editor_form::EditorModel);

#[cfg(not(test))]
impl editor_triggers::EditorTriggersHost for LiveEditorTriggersHost {
    fn string(&mut self, id: u32) -> String {
        crate::screens::hud_direct::resource_string(id as i64)
            .map(|b| String::from_utf8_lossy(b).into_owned())
            .unwrap_or_default()
    }

    fn label_text(&mut self, control: u32) -> String {
        read_control_text(self.0, control)
    }

    fn list_lines(&mut self, control: u32) -> Vec<String> {
        read_list_lines(self.0, control)
    }

    fn list_selection(&mut self, control: u32) -> Option<usize> {
        read_list_selection(self.0, control)
    }

    fn is_visible(&mut self, control: u32) -> bool {
        if control == scenario_editor::CTL_HIDE_UI_CHECKBOX {
            return crate::screens::editor_form_ffi::editor_snapshot().current_tab == 4;
        }
        read_is_visible(self.0, control)
    }

    fn is_checked(&mut self, control: u32) -> bool {
        read_is_checked(self.0, control)
    }

    fn trigger_draft(&mut self) -> crate::screens::editor_tscreen::TriggerDraft {
        self.1.trigger_draft.clone()
    }
    fn trigger_rows(&mut self) -> crate::screens::editor_trigger::TriggerRows {
        self.1.trigger_rows.clone()
    }
    fn trigger_statement(&mut self) -> Option<crate::screens::editor_trigger::TriggerStatement> {
        self.1.trigger_statement
    }
    fn trigger_types(&mut self) -> crate::screens::editor_subscreens::TriggerTypes {
        self.1.trigger_types
    }
    fn object_fields(&mut self) -> crate::screens::editor_object::ObjectFields {
        self.1.object_fields.clone()
    }
    fn object_mode(&mut self) -> Option<crate::screens::editor_object::ObjectMode> {
        Some(self.1.object_mode)
    }
    fn trigger_options(&mut self) -> crate::screens::editor_trigger::TriggerOptions {
        self.1.trigger_options.clone()
    }
    fn trigger_entries(&mut self) -> crate::screens::editor_tscreen::TriggerEntries {
        self.1.trigger_entries.clone()
    }
    fn area_state(&mut self) -> crate::screens::editor_area::TriggerArea {
        self.1.trigger_area
    }

    fn toolbar(&mut self) -> crate::screens::editor_tscreen::TriggerToolbar {
        self.1.trigger_toolbar
    }

    fn ui_hidden(&mut self) -> bool {
        self.1.ui_hidden
    }

    fn detail_controls(&mut self, sub: editor_triggers::TriggerSubScreen) -> Vec<editor_triggers::DetailControl> {
        read_detail_controls(self.0, sub)
    }

    fn help_popup(&mut self) -> Option<editor_subscreens::help::HelpPopup> {
        read_help_popup(self.0)
    }

    fn active_sub_index(&mut self) -> Option<usize> {
        self.1.trigger_screen
    }

    fn minimap(&mut self, rect_w: f32, rect_h: f32) -> hud::MinimapSnapshot {
        let size = direct::form_rect(self.0).map(|r| (r.width(), r.height())).unwrap_or((1024.0, 768.0));
        live_minimap(size, rect_w, rect_h)
    }
}

/// Control `id` as a detail control of `kind`, if it is shown: its rectangle, text, lines and check.
#[cfg(not(test))]
fn read_control(
    form: Cpp,
    id: u32,
    kind: editor_triggers::DetailControlKind,
    centered: bool,
) -> Option<editor_triggers::DetailControl> {
    use editor_triggers::{DetailControl, DetailControlKind as K};
    let ctl = direct::form_control_by_id(form, id);
    if ctl.is_null() || !direct::with_fields(ctl, |f| f.mDisplayMode == 1).unwrap_or(false) {
        return None;
    }
    let rect =
        direct::with_fields(ctl, |f| [f.mRectangle.left, f.mRectangle.top, f.mRectangle.right, f.mRectangle.bottom])?;
    if rect[2] <= rect[0] || rect[3] <= rect[1] {
        return None;
    }
    let (text, lines, selected, checked) = match kind {
        K::Combo | K::List => {
            let lines = read_list_lines(form, id);
            let sel = read_list_selection(form, id);
            let text = sel
                .and_then(|i| lines.get(i).cloned())
                .filter(|s| !s.is_empty())
                .unwrap_or_else(|| read_control_text(form, id));
            (text, lines, sel, false)
        }
        K::Check | K::Radio => (read_control_text(form, id), Vec::new(), None, read_is_checked(form, id)),
        _ => (read_control_text(form, id), Vec::new(), None, false),
    };
    let thumb = if kind == K::Slider { read_slider_thumb(form, id) } else { None };
    Some(DetailControl { id, kind, rect, text, checked, centered, lines, selected, thumb })
}

#[cfg(not(test))]
fn read_detail_controls(form: Cpp, sub: editor_triggers::TriggerSubScreen) -> Vec<editor_triggers::DetailControl> {
    use editor_triggers::{DetailControlKind as K, TriggerSubScreen as Sub};

    let mut out = Vec::new();
    let mut push = |id: u32, kind: K, centered: bool| out.extend(read_control(form, id, kind, centered));

    match sub {
        Sub::Conditions => {
            for id in [0x92e, 0x92f] {
                push(id, K::Combo, false);
            }
        }
        Sub::Effects => {
            for id in 0x96a..=0x976 {
                push(id, K::Label, false);
            }
            for id in [0x992, 0x993, 0x994, 0x997, 0x998, 0x999, 0x99a, 0x99b, 0x99c, 0x99d, 0x99e, 0x99f, 0x9a0] {
                push(id, K::Combo, false);
            }
            for id in [0x979, 0x97a, 0x97e, 0x97f, 0x983, 0x9ab] {
                push(id, K::Edit, false);
            }
            for id in 0x988..=0x98d {
                push(id, K::Radio, false);
            }
            for id in 0x9b5..=0x9b6 {
                push(id, K::Check, false);
            }
            for id in 0x9a6..=0x9a9 {
                push(id, K::Slider, false);
            }
            for id in 0x9bf..=0x9c0 {
                push(id, K::List, false);
            }
        }
        Sub::Triggers | Sub::Objects | Sub::Areas => {}
    }

    out
}

#[cfg(not(test))]
pub(crate) fn read_editor_triggers_snapshot(form: Cpp) -> editor_triggers::Snapshot {
    editor_triggers::Snapshot::read(&mut LiveEditorTriggersHost(
        form,
        crate::screens::editor_form_ffi::editor_snapshot(),
    ))
}

#[cfg(not(test))]
pub(crate) fn dispatch_editor_triggers_action(form: Cpp, action: editor_triggers::Action) {
    match action {
        editor_triggers::Action::Minimap(input) => dispatch_editor_minimap(input),
        editor_triggers::Action::EditClause(edit) => crate::screens::editor_form_ffi::edit_clause(edit),
        editor_triggers::Action::JumpToEntry(kind, selection) => {
            crate::screens::editor_trigx_ffi::ee_screens_trgx_trigger_jump(kind, selection)
        }
        editor_triggers::Action::Statement(action) => {
            crate::screens::editor_tabsx::statement_action(form as usize, action)
        }
        editor_triggers::Action::SetTriggerFlag(flag, value) => {
            crate::screens::editor_form_ffi::change_trigger_options(|options| *options.flag(flag) = value);
        }
        editor_triggers::Action::SetTriggerDuration(text) => {
            crate::screens::editor_form_ffi::change_trigger_options(|options| options.duration = text.into());
        }
        editor_triggers::Action::ShowTab(page) => {
            crate::screens::editor_tabsx::show_trigger_tab(form as usize, page.tab_control_id());
        }
        editor_triggers::Action::ChooseEntry(row) => {
            crate::screens::editor_tabsx::choose_trigger_entry(form as usize, row);
        }
        editor_triggers::Action::SetConditionChoice(index, line) => {
            crate::screens::editor_form_ffi::update_model(form as usize, |m| {
                if let Some(choice) = m.trigger_draft.choices.get_mut(index) {
                    choice.select(line);
                }
            })
        }
        editor_triggers::Action::SetConditionTrigger(line) => {
            crate::screens::editor_tabsx::select_condition_trigger(form as usize, line)
        }
        editor_triggers::Action::SetConditionCheck(index, checked) => {
            crate::screens::editor_tabsx::set_condition_check(form as usize, index, checked)
        }
        editor_triggers::Action::CompareConditionPlayer(compare) => {
            crate::screens::editor_tabsx::compare_condition_player(form as usize, compare)
        }
        editor_triggers::Action::SetConditionNumber(index, text) => {
            crate::screens::editor_form_ffi::update_model(form as usize, |m| m.trigger_draft.set_number(index, &text));
        }
        editor_triggers::Action::SetConditionChat(text) => {
            crate::screens::editor_form_ffi::update_model(form as usize, |m| m.trigger_draft.set_chat(text.as_bytes()));
        }
        editor_triggers::Action::SetObjectNumber(field, text) => {
            crate::screens::editor_form_ffi::update_model(form as usize, |m| field.edit(&mut m.object_fields, &text))
        }
        editor_triggers::Action::CycleObjectFilter(filter) => {
            crate::screens::editor_tabsx::cycle_object_filter(form as usize, filter)
        }
        editor_triggers::Action::SetObjectReference(reference, line) => {
            crate::screens::editor_tabsx::select_object_reference(form as usize, reference, line)
        }
        editor_triggers::Action::SetObjectPlayer(role, line) => {
            crate::screens::editor_tabsx::select_object_player(form as usize, role, line)
        }
        editor_triggers::Action::SetObjectChoice(choice, line) => {
            crate::screens::editor_form_ffi::update_model(form as usize, |m| choice.select(&mut m.object_fields, line))
        }
        editor_triggers::Action::SetObjectFlag(flag, value) => {
            crate::screens::editor_form_ffi::update_model(form as usize, |m| flag.set(&mut m.object_fields, value))
        }
        editor_triggers::Action::CommitObjectCounts => {
            crate::screens::editor_tabsx::commit_object_counts(form as usize)
        }
        editor_triggers::Action::SelectTriggerType(choice) => {
            crate::screens::editor_tabsx::select_trigger_type(form as usize, choice)
        }
        editor_triggers::Action::SelectObjectUnit(line) => {
            crate::screens::scenario_editor_ffi::select_object_unit(form as usize, line);
        }
        editor_triggers::Action::SetObjectMode(mode) => {
            crate::screens::scenario_editor_ffi::select_object_mode(form as usize, mode);
        }
        editor_triggers::Action::SetAreaMode(mode) => {
            crate::screens::editor_tabsx::select_area_mode(form as usize, mode);
        }
        editor_triggers::Action::ScenarioEvent(event) => {
            let mut host = crate::screens::menus_ffi::Form(form, std::ptr::null_mut());
            crate::screens::scenario_editor_ffi::dispatch(&mut host, event);
        }
        editor_triggers::Action::ScenarioControlEvent { control, event } => {
            let entity = direct::form_control_by_id(form, control);
            let mut host = crate::screens::menus_ffi::Form(form, entity);
            crate::screens::scenario_editor_ffi::dispatch(&mut host, event);
        }
        editor_triggers::Action::SetObjectCategory(category, line) => {
            crate::screens::editor_tabsx::select_object_category(form as usize, category, line)
        }
        editor_triggers::Action::SelectListLine { control, line, event } => {
            let ctl = direct::form_control_by_id(form, control);
            if !ctl.is_null() {
                let combo_l = direct::combo_list(ctl);
                let list_ctl = if combo_l.is_null() { ctl } else { combo_l };
                direct::list_call(list_ctl, ee_ui::listobj::EeUiListCall::ChangeSelectionIndex, line as isize, 0);
            }
            if let Some(ev) = event {
                let mut host = crate::screens::menus_ffi::Form(form, ctl);
                crate::screens::scenario_editor_ffi::dispatch(&mut host, ev);
            }
        }
        editor_triggers::Action::TriggerControl(control) => {
            if dispatch_toolbar(control) {
                return;
            }
            let ctl = direct::form_control_by_id(form, control);
            if !ctl.is_null() {
                direct::button_virtual_up(ctl);
            }
        }
        editor_triggers::Action::PointerAt { x, y } => pointer_at(form, x, y),
        editor_triggers::Action::ClickListLine { control, line } => {
            let ctl = direct::form_control_by_id(form, control);
            if !ctl.is_null() {
                // a click on a line: the selection and its trigger
                direct::list_call(ctl, ee_ui::listobj::EeUiListCall::ChangeSelectionIndex, line as isize, 1);
            }
        }
        editor_triggers::Action::SliderDragTo { control: editor_triggers::CTL_CONDITION_HOUR_SLIDER, x, .. } => {
            crate::screens::editor_tabsx::update_condition_hour(form as usize, |hour| hour.drag(x))
        }
        editor_triggers::Action::SliderReleaseAt { control: editor_triggers::CTL_CONDITION_HOUR_SLIDER, x, y } => {
            crate::screens::editor_tabsx::update_condition_hour(form as usize, |hour| hour.page(x, y))
        }
        editor_triggers::Action::SliderDragTo { control, x, y } => {
            let mut f = [x as f32, y as f32, 0.0, 0.0];
            direct::slider_call_f(
                direct::form_control_by_id(form, control),
                ee_ui::sliderobj::EeUiSliderCall::DragTo,
                0,
                0,
                &mut f,
            );
        }
        editor_triggers::Action::SliderReleaseAt { control, x, y } => {
            let mut f = [x as f32, y as f32, 0.0, 0.0];
            let call = ee_ui::sliderobj::EeUiSliderCall::ButtonUpAt;
            direct::slider_call_f(direct::form_control_by_id(form, control), call, 0, 0, &mut f);
        }
        editor_triggers::Action::SetEditText { control, text, commit_event } => {
            use crate::screens::menus::MenuHost;
            let ctl = if matches!(control, editor_triggers::CTL_NAME_EDIT | editor_triggers::CTL_TEXT_EDIT) {
                crate::screens::editor_form_ffi::set_trigger_text(
                    control == editor_triggers::CTL_TEXT_EDIT,
                    text.as_bytes(),
                );
                std::ptr::null_mut()
            } else {
                let ctl = direct::form_control_by_id(form, control);
                if let Some(idx) = direct::with_fields(ctl, |f| f.mIndex) {
                    let mut host = crate::screens::menus_ffi::Form(form, std::ptr::null_mut());
                    host.set_edit_text(idx, text.as_bytes());
                }
                ctl
            };
            if let Some(ev) = commit_event {
                let mut ev_host = crate::screens::menus_ffi::Form(form, ctl);
                crate::screens::scenario_editor_ffi::dispatch(&mut ev_host, ev);
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::screens::editor_events::{
        SeeHost, SeeKind, EE_SCREENS_SEE_CHANGE_VIEWPORT, EE_SCREENS_SEE_HIDE_UI, EE_SCREENS_SEE_OP_CHECKED,
        EE_SCREENS_SEE_OP_HAS_EDITOR, EE_SCREENS_SEE_OP_POST_VIEWPORT, EE_SCREENS_SEE_OP_SET_GAME_VIEW,
    };
    use crate::screens::editor_form::{EditorForm, EE_SCREENS_SEFM_UI_HIDDEN};
    use crate::screens::editor_players::SeplHost;

    struct DummySeplHost;
    impl SeplHost for DummySeplHost {
        fn op(&mut self, _op: u32, _p: [usize; 3], _i: &mut [i32; 4], _f: &mut [f32; 4]) -> i32 {
            0
        }
    }

    struct HideUiHost<'a> {
        checked: bool,
        form: &'a EditorForm,
        posted: Option<([f32; 4], bool)>,
    }

    impl SeeHost for HideUiHost<'_> {
        fn op(&mut self, id: u32, _p: [usize; 3], i: &mut [i32; 4], f: &mut [f32; 4]) -> i32 {
            match id {
                EE_SCREENS_SEE_OP_CHECKED => i32::from(self.checked),
                EE_SCREENS_SEE_OP_POST_VIEWPORT => {
                    self.posted = Some((*f, i[0] != 0));
                    0
                }
                EE_SCREENS_SEE_OP_HAS_EDITOR => 1,
                EE_SCREENS_SEE_OP_SET_GAME_VIEW => {
                    let mut sepl = DummySeplHost;
                    self.form.set_game_view(&mut sepl, *f, i[0] != 0);
                    0
                }
                _ => 0,
            }
        }
    }

    struct DummyUiHost;
    impl scenario_editor::ScenarioEditorHost for DummyUiHost {
        fn string(&mut self, id: u32) -> String {
            format!("s{id}")
        }
        fn label_text(&mut self, _control: u32) -> String {
            String::new()
        }
        fn list_lines(&mut self, _control: u32) -> Vec<String> {
            Vec::new()
        }
        fn active_tab_index(&mut self) -> usize {
            4
        }
    }
    impl editor_triggers::EditorTriggersHost for DummyUiHost {
        fn string(&mut self, id: u32) -> String {
            format!("s{id}")
        }
        fn label_text(&mut self, _control: u32) -> String {
            String::new()
        }
        fn list_lines(&mut self, _control: u32) -> Vec<String> {
            Vec::new()
        }
        fn list_selection(&mut self, _control: u32) -> Option<usize> {
            None
        }
        fn is_visible(&mut self, _control: u32) -> bool {
            false
        }
        fn is_checked(&mut self, _control: u32) -> bool {
            false
        }
    }

    #[test]
    fn both_panels_issue_the_same_toolbar_commands() {
        let mut ui_host = DummyUiHost;
        let blank = ee_iced::Rgba { width: 1, height: 1, pixels: vec![0, 0, 0, 255] };
        let chrome = scenario_editor::EditorChromeAssets::from_textures(&blank, &blank, &blank);
        let mut se = scenario_editor::ScenarioEditorScreen::new(
            scenario_editor::Assets { chrome: chrome.clone() },
            scenario_editor::Snapshot::read(&mut ui_host),
        );
        let se_actions = se.update(scenario_editor::Message::ToggleHideUi);
        assert_eq!(se_actions, vec![scenario_editor::Action::TriggerControl(scenario_editor::CTL_HIDE_UI_CHECKBOX)]);
        assert_eq!(toolbar_command(scenario_editor::CTL_HIDE_UI_CHECKBOX), Some(ToolbarCommand::TogglePanels));

        let mut et = editor_triggers::EditorTriggersScreen::new(
            editor_triggers::Assets { chrome },
            editor_triggers::Snapshot::read(&mut ui_host),
        );
        let et_actions = et.update(editor_triggers::Message::ToggleHideUi);
        assert_eq!(et_actions, vec![editor_triggers::Action::TriggerControl(editor_triggers::CTL_HIDE_UI_CHECKBOX)]);
        assert_eq!(toolbar_command(editor_triggers::CTL_HIDE_UI_CHECKBOX), Some(ToolbarCommand::TogglePanels));

        assert_eq!(toolbar_command(scenario_editor::CTL_TAB_BASE + 4), Some(ToolbarCommand::Tab(4)));
        assert_eq!(toolbar_command(scenario_editor::CTL_TOOLBAR_QUICK_SAVE), Some(ToolbarCommand::QuickSave));
        assert_eq!(toolbar_command(scenario_editor::CTL_TOOLBAR_QUICK_LOAD), Some(ToolbarCommand::QuickLoad));
        assert_eq!(toolbar_command(scenario_editor::CTL_MAP_CREATE), None);
    }

    #[test]
    fn historical_hide_ui_event_sets_the_same_viewport() {
        let form = EditorForm::new(0);
        assert_eq!(form.get(EE_SCREENS_SEFM_UI_HIDDEN), 0);
        let mut host = HideUiHost { checked: true, form: &form, posted: None };
        let mut hide_ev = SeeKind::new(&mut host, EE_SCREENS_SEE_HIDE_UI, 0).expect("HideUi event");
        hide_ev.set_hide_ui_views([0.0, 0.0, 1024.0, 606.0], [0.0, 0.0, 1024.0, 447.0]);

        // Click 1: checked -> unchecked (UI hidden = true).
        host.checked = !host.checked;
        hide_ev.process(&mut host, 0);
        let (rect, is_checked) = host.posted.take().expect("HideUi must post viewport");
        let mut vp_ev = SeeKind::new(&mut host, EE_SCREENS_SEE_CHANGE_VIEWPORT, 0).expect("ChangeViewport event");
        vp_ev.set_viewport(rect, is_checked);
        vp_ev.process(&mut host, 0);
        assert_eq!(form.get(EE_SCREENS_SEFM_UI_HIDDEN), 1);

        // Click 2: unchecked -> checked (UI hidden = false).
        host.checked = !host.checked;
        hide_ev.process(&mut host, 0);
        let (rect, is_checked) = host.posted.take().expect("HideUi must post viewport");
        vp_ev.set_viewport(rect, is_checked);
        vp_ev.process(&mut host, 0);
        assert_eq!(form.get(EE_SCREENS_SEFM_UI_HIDDEN), 0);
    }
}
