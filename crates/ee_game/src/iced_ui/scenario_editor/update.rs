//! What a message does to the screen's state, and the actions it asks for.

use super::*;

impl ScenarioEditorScreen {
    fn map_control(&mut self, row: MapRow) -> Option<&mut MapControl> {
        self.snapshot.map_controls.iter_mut().find(|c| c.row == row)
    }

    /// Processes a [`Message`], updates local state, and returns any [`Action`]s for the UI thread.
    pub fn update(&mut self, message: Message) -> Vec<Action> {
        // a drop-down closes on any other message (the toolkit's list closes when the click leaves it)
        if !matches!(
            message,
            Message::ToggleCombo(_) | Message::EditText(..) | Message::HoverHelp(_) | Message::PointerMoved { .. }
        ) {
            self.open_combo = None;
        }
        match message {
            Message::SelectTab(tab) => {
                if tab == EditorTab::Tech {
                    return vec![Action::ScenarioEvent(ScenarioEvent::OpenCivBuilder)];
                }
                self.snapshot.active_tab = tab;
                let mut actions = Vec::new();
                if let Some(page) = tab.form_page() {
                    actions.push(Action::Toolbar(ToolbarCommand::Tab(page)));
                }
                if tab == EditorTab::Areas {
                    actions.push(Action::ShowTriggerTab(crate::editor::editor_tsubs::TriggerSubScreen::Areas));
                }
                actions
            }
            Message::Toolbar(act) => match toolbar_call(act) {
                ToolbarCall::Event(ev) => vec![Action::ScenarioEvent(ev)],
                ToolbarCall::Command(command) => vec![Action::Toolbar(command)],
            },
            Message::ToggleHideUi => {
                self.snapshot.ui_hidden = !self.snapshot.ui_hidden;
                vec![Action::Toolbar(ToolbarCommand::TogglePanels)]
            }
            Message::CyclePlayer(delta) => {
                if !self.snapshot.players.is_empty() {
                    let len = self.snapshot.players.len() as isize;
                    let next = (self.snapshot.active_player as isize + delta).rem_euclid(len) as usize;
                    self.snapshot.active_player = next;
                    vec![Action::SelectPlayer(next), Action::ScenarioEvent(ScenarioEvent::NewPlayer)]
                } else {
                    Vec::new()
                }
            }
            Message::SelectBrushSize(size_idx) => {
                let clamped = size_idx.min(BRUSH_SIZE_COUNT - 1);
                self.snapshot.brush_size = clamped;
                vec![Action::SelectBrushSize(clamped)]
            }
            Message::SelectTerrainMode(mode) => {
                self.snapshot.terrain_mode = mode;
                vec![Action::SelectTerrainMode(mode)]
            }
            Message::SelectTerrain(id) => {
                self.snapshot.selected_terrain = Some(id);
                vec![Action::SelectListLine(EditorList::Terrain(TerrainList::Types), id)]
            }
            Message::TerrainCategory(cat) => {
                self.terrain_category = cat;
                Vec::new()
            }
            Message::TerrainFilter(q) => {
                self.terrain_filter = q;
                Vec::new()
            }
            Message::SelectElevationTool(tool) => {
                self.snapshot.elevation_tool = tool;
                vec![Action::SelectElevationTool(tool)]
            }
            Message::SelectUnitFilter(filter) => {
                filter.select(&mut self.snapshot.unit_filters);
                vec![Action::SelectUnitFilter(filter)]
            }
            Message::SelectUnitPalette(palette) => {
                self.snapshot.unit_type_mode = palette;
                vec![Action::SelectUnitPalette(palette)]
            }
            Message::SelectCargo(line) => {
                let cargo = &mut self.snapshot.cargo;
                if !cargo.shown || line >= cargo.ids.len() {
                    return Vec::new();
                }
                cargo.select(line);
                vec![Action::SelectListLine(EditorList::Cargo, line as u32)]
            }
            Message::RemoveCargo => {
                let cargo = &self.snapshot.cargo;
                if cargo.shown && cargo.selected_id().is_some() {
                    vec![Action::RemoveCargo]
                } else {
                    Vec::new()
                }
            }
            Message::SelectUnit(id) => {
                self.snapshot.selected_unit = Some(id);
                vec![Action::SelectListLine(EditorList::Units, id)]
            }
            Message::UnitCategory(cat) => {
                self.unit_category = cat;
                Vec::new()
            }
            Message::UnitFilter(q) => {
                self.unit_filter = q;
                Vec::new()
            }
            Message::TreeSelect(id) => {
                let Some(row) = id.checked_sub(1).filter(|&row| (row as usize) < self.snapshot.trigger_tree.len())
                else {
                    return Vec::new();
                };
                self.snapshot.selected_tree_node = Some(id);
                vec![Action::ChooseEntry(row)]
            }
            Message::TreeToggle(id) => {
                toggle_tree_node(&mut self.snapshot.trigger_tree, id);
                Vec::new()
            }
            Message::TriggerAction(ev) => vec![Action::ScenarioEvent(ev)],
            Message::PropertyChanged(change) => {
                let target_rows = match self.snapshot.active_tab {
                    EditorTab::Elevation => &mut self.snapshot.elevation_props,
                    EditorTab::Units | EditorTab::Groups => &mut self.snapshot.unit_props,
                    EditorTab::Triggers | EditorTab::Areas => &mut self.snapshot.trigger_props,
                    EditorTab::Players => &mut self.snapshot.player_props,
                    EditorTab::Instructions => &mut self.snapshot.instruction_props,
                    _ => &mut self.snapshot.map_props,
                };
                apply_property_change(target_rows, change);
                Vec::new()
            }
            Message::HoverHelp(help) => {
                self.hovered_help = help;
                Vec::new()
            }
            Message::SelectMapMode(mode) => vec![Action::SelectMapMode(mode)],
            Message::CreateMap => vec![Action::CreateMap],
            Message::ToggleCombo(combo) => {
                self.open_combo =
                    if self.open_combo == Some(combo) || self.combo_of(combo).is_none() { None } else { Some(combo) };
                Vec::new()
            }
            Message::CloseCombo => Vec::new(),
            Message::SelectComboLine(combo, line) => {
                let Some((shown, _, _)) = self.combo_of(combo) else {
                    return Vec::new();
                };
                if line >= shown.lines.len() {
                    return Vec::new();
                }
                match combo {
                    EditorCombo::Mod(at) => return self.change_mod(at, ControlChange::Picked(line)),
                    EditorCombo::Player => self.snapshot.active_player = line,
                    EditorCombo::Map(choice) => {
                        if let Some(c) = self.map_control(MapRow::Choice(choice)) {
                            c.selected = Some(line);
                            c.text = shown.lines[line].clone();
                        }
                    }
                }
                vec![Action::CommitComboLine(combo, line)]
            }
            Message::EditText(edit, text) => {
                // the number boxes take six digits
                let text = editor_subscreens::edit_filter(&text, 6, true);
                if let Some(c) = self.map_control(MapRow::Edit(edit)) {
                    c.text = text.clone();
                }
                vec![Action::SetEditText(edit, text)]
            }
            Message::ModControl { at, change } => self.change_mod(at, change),
            Message::SliderDrag { tool, y } => vec![Action::SliderDragTo { tool, y }],
            Message::SliderRelease { tool, y } => vec![Action::SliderReleaseAt { tool, y }],
            Message::ListScroll(list, call) => vec![Action::ListScroll(list, call)],
            Message::Minimap(input) => vec![Action::Minimap(input)],
            Message::PointerMoved { x, y } => vec![Action::PointerAt { x, y }],
            Message::Rotate { back } => {
                let step = if back { -1 } else { 1 };
                self.snapshot.unit_rotation = (self.snapshot.unit_rotation as i32 + step).rem_euclid(8) as u32;
                vec![Action::RotateStep(step)]
            }
            Message::SelectTerrainColor(line) => {
                if line >= self.snapshot.terrain_color_ramps.len() {
                    return Vec::new();
                }
                self.snapshot.selected_terrain_color = Some(line);
                vec![Action::SelectListLine(EditorList::Terrain(TerrainList::Colours), line as u32)]
            }
        }
    }
}

fn apply_property_change(rows: &mut [PropertyRow], change: PropertyChange) {
    match change {
        PropertyChange::Text(id, val) => {
            if let Some(row) = rows.iter_mut().find(|r| r.id == id) {
                if let PropertyValue::Text(cur) = &mut row.value {
                    *cur = val;
                }
            }
        }
        PropertyChange::Number(id, val) => {
            if let Some(row) = rows.iter_mut().find(|r| r.id == id) {
                if let PropertyValue::Number { value, min, max, .. } = &mut row.value {
                    *value = val.clamp(*min, *max);
                }
            }
        }
        PropertyChange::Toggle(id, val) => {
            if let Some(row) = rows.iter_mut().find(|r| r.id == id) {
                if let PropertyValue::Toggle(cur) = &mut row.value {
                    *cur = val;
                }
            }
        }
        PropertyChange::Cycle(id, idx) => {
            if let Some(row) = rows.iter_mut().find(|r| r.id == id) {
                if let PropertyValue::Cycle { options, selected } = &mut row.value {
                    if !options.is_empty() {
                        *selected = idx.min(options.len() - 1);
                    }
                }
            }
        }
    }
}
