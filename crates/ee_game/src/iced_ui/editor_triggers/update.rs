//! What a message does to the screen's state, and the actions it asks for.

use super::*;

impl EditorTriggersScreen {
    /// Applies a widget [`Message`] and returns safe [`Action`]s for the UI thread.
    pub fn update(&mut self, msg: Message) -> Vec<Action> {
        match msg {
            Message::JumpToEntry(page, target) => vec![Action::JumpToEntry(page, target)],
            Message::SelectSubScreen(sub) => {
                if sub == TriggerSubScreen::Conditions && self.snapshot.active_sub != sub {
                    self.snapshot.detail_controls.clear();
                }
                self.snapshot.active_sub = sub;
                self.open_combo = None;
                vec![Action::ShowTab(sub)]
            }
            Message::SwitchFormTab(page) => vec![Action::Toolbar(ToolbarCommand::Tab(page))],
            Message::BackToEditor => {
                // Switch back to the Map tab (index 0) on `EEUIFScenarioEditor`.
                vec![Action::Toolbar(ToolbarCommand::Tab(EditorPage::Map))]
            }
            Message::ToggleHideUi => {
                self.snapshot.ui_hidden = !self.snapshot.ui_hidden;
                vec![Action::Toolbar(ToolbarCommand::TogglePanels)]
            }
            Message::EntryToolbar(op) => {
                if op == EntryToolbarOp::ShowDebugIds {
                    self.snapshot.show_debug_ids = !self.snapshot.show_debug_ids;
                }
                vec![Action::ScenarioEvent(op.screen_event())]
            }
            Message::TreeSelect(id) => {
                self.snapshot.selected_entry = Some(id);
                let line = id.saturating_sub(1);
                vec![Action::ChooseEntry(line)]
            }
            Message::TreeToggle(id) => {
                toggle_tree_node(&mut self.snapshot.entry_tree, id);
                Vec::new()
            }
            Message::PropertyChanged(change) => self.apply_property_change(change),
            Message::ToggleConditionNot(slot) => {
                let idx = self.snapshot.first_condition + slot;
                if let Some(c) = self.snapshot.trigger_conditions.get_mut(idx) {
                    c.negated = !c.negated;
                }
                self.snapshot
                    .trigger_conditions
                    .get(idx)
                    .map_or_else(Vec::new, |c| vec![Action::EditClause(ClauseEdit::Negate(slot, c.negated))])
            }
            Message::CycleConditionOperator(slot) => {
                let idx = self.snapshot.first_condition + slot;
                if let Some(c) = self.snapshot.trigger_conditions.get_mut(idx) {
                    c.operator = c.operator.next();
                }
                let row = ClauseRow { list: TriggerList::Conditions, slot };
                self.snapshot.trigger_conditions.get(idx).map_or_else(Vec::new, |clause| {
                    vec![Action::EditClause(ClauseEdit::Operator(row, clause.operator.join()))]
                })
            }
            Message::RemoveConditionClause(slot) => {
                let idx = self.snapshot.first_condition + slot;
                if idx < self.snapshot.trigger_conditions.len() {
                    self.snapshot.trigger_conditions.remove(idx);
                }
                let row = ClauseRow { list: TriggerList::Conditions, slot };
                vec![Action::Statement(StatementAction::Remove(row))]
            }
            Message::StepConditions(delta) => {
                let max = self.snapshot.trigger_conditions.len().saturating_sub(1);
                self.snapshot.first_condition =
                    (self.snapshot.first_condition as isize + delta).clamp(0, max as isize) as usize;
                let to = if delta < 0 { StepTo::Back } else { StepTo::On };
                vec![Action::Statement(StatementAction::Step(TriggerList::Conditions, to))]
            }
            Message::CycleEffectOperator(slot) => {
                let idx = self.snapshot.first_effect + slot;
                if let Some(e) = self.snapshot.trigger_effects.get_mut(idx) {
                    e.operator = e.operator.next();
                }
                let row = ClauseRow { list: TriggerList::Effects, slot };
                self.snapshot.trigger_effects.get(idx).map_or_else(Vec::new, |clause| {
                    vec![Action::EditClause(ClauseEdit::Operator(row, clause.operator.join()))]
                })
            }
            Message::RemoveEffectClause(slot) => {
                let idx = self.snapshot.first_effect + slot;
                if idx < self.snapshot.trigger_effects.len() {
                    self.snapshot.trigger_effects.remove(idx);
                }
                let row = ClauseRow { list: TriggerList::Effects, slot };
                vec![Action::Statement(StatementAction::Remove(row))]
            }
            Message::StepEffects(delta) => {
                let max = self.snapshot.trigger_effects.len().saturating_sub(1);
                self.snapshot.first_effect =
                    (self.snapshot.first_effect as isize + delta).clamp(0, max as isize) as usize;
                let to = if delta < 0 { StepTo::Back } else { StepTo::On };
                vec![Action::Statement(StatementAction::Step(TriggerList::Effects, to))]
            }
            Message::SelectConditionType(ty) => {
                self.snapshot.condition_type = ty;
                self.open_combo = None;
                vec![Action::SelectTriggerType(TypeChoice::Condition(ty))]
            }
            Message::SelectEffectType(ty) => {
                self.snapshot.effect_type = ty;
                self.open_combo = None;
                self.action_category = Some(self.snapshot.effect_type_labels[menu_line(&EFFECT_CHOICES, ty)].clone());
                vec![Action::SelectTriggerType(TypeChoice::Effect(ty))]
            }
            Message::SelectAction(id) => {
                self.snapshot.selected_action = Some(id);
                if let Some(item) = self.snapshot.action_palette.iter().find(|a| a.id == id) {
                    self.snapshot.status_text = item.label.clone();
                }
                vec![Action::SetEffectChoice(0, id as usize)]
            }
            Message::ActionCategory(cat) => {
                self.action_category = cat;
                Vec::new()
            }
            Message::ActionFilter(q) => {
                self.action_filter = q;
                Vec::new()
            }
            Message::CommitConditionChat => vec![Action::ScenarioEvent(ScenarioEvent::SelectName)],
            Message::CommitObjectCounts => vec![Action::CommitObjectCounts],
            Message::SetObjectSelectOnMap(on_map) => {
                self.snapshot.object_select_on_map = on_map;
                for control in &mut self.snapshot.detail_controls {
                    if let TriggerField::ObjectMode(mode) = control.field {
                        control.checked = (mode == ObjectMode::Map) == on_map;
                    }
                }
                vec![Action::SetObjectMode(if on_map { ObjectMode::Map } else { ObjectMode::Specification })]
            }
            Message::SelectMapUnit(idx) => {
                if idx < self.snapshot.selected_map_units.len() {
                    vec![Action::SelectObjectUnit(idx as u32)]
                } else {
                    vec![]
                }
            }
            Message::SetAreaMode(mode) => {
                self.snapshot.area_mode = mode;
                self.open_combo = None;
                vec![Action::SetAreaMode(mode)]
            }
            Message::CenterCameraOnArea => vec![Action::ScenarioEvent(ScenarioEvent::CenterCameraOnArea)],
            Message::ToggleCombo(ctl) => {
                self.open_combo = if self.open_combo == Some(ctl) { None } else { Some(ctl) };
                Vec::new()
            }
            Message::SelectDetailCombo(field, line) => {
                self.open_combo = None;
                if let Some(dc) = self.detail_mut(field) {
                    dc.selected = Some(line);
                    if let Some(txt) = dc.lines.get(line) {
                        dc.text = txt.clone();
                    }
                }
                let row = line as u32;
                vec![match field {
                    TriggerField::EffectChoice(index) => Action::SetEffectChoice(index, line),
                    TriggerField::EffectTarget(index) => Action::SetEffectTarget(index, line),
                    TriggerField::EffectPlayer(role) => Action::SetEffectPlayer(role, row),
                    TriggerField::ConditionPlayer(role) => Action::SetConditionPlayer(role, row),
                    TriggerField::ConditionChoice(index) => Action::SetConditionChoice(index, line),
                    TriggerField::ConditionTrigger => Action::SetConditionTrigger(line),
                    TriggerField::ObjectReference(reference) => Action::SetObjectReference(reference, row),
                    TriggerField::ObjectPlayer(role) => Action::SetObjectPlayer(role, row),
                    TriggerField::ObjectChoice(choice) => Action::SetObjectChoice(choice, row),
                    TriggerField::ObjectCategory(category) => Action::SetObjectCategory(category, line),
                    TriggerField::Clause(clause) => Action::EditClause(ClauseEdit::Target(clause, row)),
                    TriggerField::Operator(clause) => match [Join::And, Join::Or].get(line) {
                        Some(&join) => Action::EditClause(ClauseEdit::Operator(clause, join)),
                        None => return Vec::new(),
                    },
                    _ => return Vec::new(),
                }]
            }
            Message::ClickDetailControl(field) => {
                self.open_combo = None;
                match field {
                    TriggerField::EffectRadio(index) => {
                        if !self.detail_mut(field).is_some_and(|radio| !radio.checked) {
                            return Vec::new();
                        }
                        // the radio buttons come in pairs
                        for control in &mut self.snapshot.detail_controls {
                            match control.field {
                                TriggerField::EffectRadio(other) if other / 2 == index / 2 => {
                                    control.checked = other == index;
                                }
                                _ => {}
                            }
                        }
                        vec![Action::ChooseEffectRadio(index)]
                    }
                    TriggerField::ComparePlayers(compare) => vec![Action::CompareConditionPlayer(compare)],
                    TriggerField::ObjectFilter(filter) => {
                        if let Some(c) = self.detail_mut(field) {
                            if let DetailControlKind::Filter(state) = &mut c.kind {
                                *state = state.next();
                                c.checked = *state != FilterState::Off;
                                return vec![Action::CycleObjectFilter(filter)];
                            }
                        }
                        Vec::new()
                    }
                    TriggerField::ObjectMode(mode) => {
                        self.update(Message::SetObjectSelectOnMap(mode == ObjectMode::Map))
                    }
                    TriggerField::Statement(action) => vec![Action::Statement(action)],
                    TriggerField::EffectCheck(_)
                    | TriggerField::ConditionCheck(_)
                    | TriggerField::ObjectFlag(_)
                    | TriggerField::Negated(_)
                    | TriggerField::Flag(_) => {
                        let Some(checked) = self.toggle_detail(field) else { return Vec::new() };
                        vec![match field {
                            TriggerField::EffectCheck(index) => Action::SetEffectCheck(index, checked),
                            TriggerField::ConditionCheck(index) => Action::SetConditionCheck(index, checked),
                            TriggerField::ObjectFlag(flag) => Action::SetObjectFlag(flag, checked),
                            TriggerField::Negated(slot) => Action::EditClause(ClauseEdit::Negate(slot, checked)),
                            TriggerField::Flag(flag) => Action::SetTriggerFlag(flag, checked),
                            _ => return Vec::new(),
                        }]
                    }
                    _ => Vec::new(),
                }
            }
            Message::RevealTextRow { field, row, visible } => {
                let top = match field {
                    TriggerField::Description => &mut self.description_top,
                    _ => &mut self.effect_top,
                };
                *top = (*top).clamp((row + 1).saturating_sub(visible.max(1)), row);
                Vec::new()
            }
            Message::EditText(TriggerField::Name, text) => {
                self.snapshot.entry_name = text.clone();
                vec![Action::SetTriggerName(text)]
            }
            Message::EditText(TriggerField::Description, text) => {
                self.snapshot.entry_description = text.clone();
                vec![Action::SetTriggerDescription(text)]
            }
            Message::EditText(field, text) => {
                use crate::editor::editor_tscreen::TriggerDraft;
                let Some(dc) = self.detail_mut(field).filter(|dc| dc.kind == DetailControlKind::Edit) else {
                    return Vec::new();
                };
                let text = match field {
                    TriggerField::EffectText(field) => field.edit(&text).to_owned(),
                    TriggerField::EffectAmount | TriggerField::ConditionNumber(_) => TriggerDraft::number_text(&text),
                    TriggerField::Chat => {
                        String::from_utf8_lossy(TriggerDraft::chat_line(text.as_bytes())).into_owned()
                    }
                    TriggerField::ObjectNumber(_) => crate::editor::editor_object::numeric_edit(&text).to_string(),
                    _ => text,
                };
                dc.text = text.clone();
                vec![match field {
                    TriggerField::EffectText(field) => Action::SetEffectText(field, text),
                    TriggerField::EffectAmount => Action::SetEffectAmount(text),
                    TriggerField::ConditionNumber(index) => Action::SetConditionNumber(index, text),
                    TriggerField::Chat => Action::SetConditionChat(text),
                    TriggerField::ObjectNumber(number) => Action::SetObjectNumber(number, text),
                    TriggerField::Delay(slot) => Action::EditClause(ClauseEdit::Delay(slot, text)),
                    TriggerField::Duration => Action::SetTriggerDuration(text),
                    _ => return Vec::new(),
                }]
            }
            Message::Toolbar(act) => match scenario_editor::toolbar_call(act) {
                scenario_editor::ToolbarCall::Event(ev) => vec![Action::ScenarioEvent(ev)],
                scenario_editor::ToolbarCall::Command(command) => vec![Action::Toolbar(command)],
            },
            Message::SelectDetailListLine(field, line) => {
                self.open_combo = None;
                match self.detail_mut(field) {
                    Some(dc) if dc.kind == DetailControlKind::List && line < dc.lines.len() => {
                        dc.selected = Some(line);
                        match field {
                            TriggerField::ObjectUnits => vec![Action::SelectObjectUnit(line as u32)],
                            TriggerField::Military(side) => vec![Action::MoveMilitaryObject { side, line }],
                            _ => Vec::new(),
                        }
                    }
                    _ => Vec::new(),
                }
            }
            Message::SliderDrag { slider, x, y } => {
                self.open_combo = None;
                vec![Action::SliderDragTo { slider, x, y }]
            }
            Message::Minimap(input) => vec![Action::Minimap(input)],
            Message::PointerMoved { x, y } => vec![Action::PointerAt { x, y }],
            Message::SliderRelease { slider, x, y } => {
                self.open_combo = None;
                vec![Action::SliderReleaseAt { slider, x, y }]
            }
        }
    }

    fn apply_property_change(&mut self, change: PropertyChange) -> Vec<Action> {
        let rows = match self.snapshot.active_sub {
            TriggerSubScreen::Triggers => &mut self.snapshot.trigger_props,
            TriggerSubScreen::Conditions => return Vec::new(),
            TriggerSubScreen::Effects => &mut self.snapshot.effect_props,
            TriggerSubScreen::Objects => &mut self.snapshot.object_props,
            TriggerSubScreen::Areas => &mut self.snapshot.area_props,
        };
        apply_row_change(rows, &change);

        match (self.snapshot.active_sub, &change) {
            (TriggerSubScreen::Triggers, PropertyChange::Text(1, text)) => {
                self.snapshot.entry_name = text.clone();
                vec![Action::SetTriggerName(text.clone())]
            }
            (TriggerSubScreen::Triggers, PropertyChange::Text(2, text)) => {
                self.snapshot.entry_description = text.clone();
                vec![Action::SetTriggerDescription(text.clone())]
            }
            (TriggerSubScreen::Triggers, PropertyChange::Toggle(id, value)) => {
                let flag = match id {
                    3 => TriggerFlag::On,
                    4 => TriggerFlag::Timer,
                    6 => TriggerFlag::Looping,
                    7 => TriggerFlag::Cinematic,
                    _ => return Vec::new(),
                };
                vec![Action::SetTriggerFlag(flag, *value)]
            }
            (TriggerSubScreen::Triggers, PropertyChange::Number(5, value)) => {
                vec![Action::SetTriggerDuration(value.to_string())]
            }
            (TriggerSubScreen::Effects, PropertyChange::Cycle(1, line))
                if matches!(
                    self.snapshot.effect_type,
                    EffectKind::Player | EffectKind::Computer | EffectKind::Game
                ) =>
            {
                vec![Action::SetEffectPlayer(TriggerPlayer::Primary, *line as u32)]
            }
            (TriggerSubScreen::Effects, PropertyChange::Toggle(id, value))
                if matches!((self.snapshot.effect_type, *id), (EffectKind::Object, 3) | (EffectKind::Computer, 2)) =>
            {
                vec![Action::SetEffectCheck(0, *value)]
            }
            (TriggerSubScreen::Effects, PropertyChange::Toggle(2, use_area))
                if self.snapshot.effect_type == EffectKind::Object =>
            {
                vec![Action::ChooseEffectRadio(usize::from(!*use_area))]
            }
            (TriggerSubScreen::Effects, PropertyChange::Toggle(2, clear))
                if self.snapshot.effect_type == EffectKind::Media =>
            {
                vec![Action::ChooseEffectRadio(usize::from(!*clear))]
            }
            (TriggerSubScreen::Objects, PropertyChange::Toggle(4, _)) => {
                vec![Action::CycleObjectFilter(ObjectFilter::Area)]
            }
            (TriggerSubScreen::Objects, PropertyChange::Toggle(5, _)) => {
                vec![Action::CycleObjectFilter(ObjectFilter::Attribute)]
            }
            _ => Vec::new(),
        }
    }
}
