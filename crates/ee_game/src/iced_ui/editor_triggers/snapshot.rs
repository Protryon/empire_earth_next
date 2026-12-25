//! What the trigger pages show, read from the editor on the UI thread.

use super::*;

/// Immutable snapshot of the Scenario Editor Trigger / Condition / Effect / Action workbench.
#[derive(Clone, Debug, PartialEq)]
pub struct Snapshot {
    pub active_sub: TriggerSubScreen,
    pub tab_labels: [String; 5],
    pub new_label: String,
    pub duplicate_label: String,
    pub delete_label: String,
    pub name_label: String,
    pub description_label: String,
    pub no_area_selected_label: String,
    pub statement_label: String,
    pub if_label: String,
    pub then_label: String,
    pub not_label: String,
    pub remove_label: String,
    pub operator_labels: [String; 3],
    pub condition_title: String,
    pub condition_type_labels: [String; 6],
    pub effect_title: String,
    pub effect_type_labels: [String; 6],
    pub object_details_label: String,
    pub object_mode_labels: [String; 2],
    pub area_title_label: String,
    pub area_mode_labels: [String; 3],
    pub area_center_label: String,
    pub ui_hidden: bool,
    pub hide_ui_label: String,
    /// The effect palette's "All" chip, filter box placeholder and no-match line (string table).
    pub palette_all_label: String,
    pub palette_filter_placeholder: String,
    pub palette_empty_label: String,
    pub show_debug_ids: bool,
    pub alpha_sort_visible: bool,
    pub built_in_entry: bool,
    pub duplicate_visible: bool,
    pub delete_visible: bool,
    pub description_visible: bool,
    pub area_no_selection_visible: bool,
    pub entry_tree: Vec<TreeNode>,
    pub selected_entry: Option<u32>,
    pub entry_name: String,
    pub entry_description: String,
    pub detail_controls: Vec<DetailControl>,
    // Trigger sub-screen state
    pub trigger_props: Vec<PropertyRow>,
    pub trigger_conditions: Vec<TriggerConditionClause>,
    pub trigger_effects: Vec<TriggerEffectClause>,
    pub first_condition: usize,
    pub first_effect: usize,
    // Condition sub-screen state
    pub condition_type: ConditionKind,
    pub(super) condition_preview: Option<Vec<PropertyRow>>,
    // Effect & Action sub-screen state
    pub effect_type: EffectKind,
    pub action_palette: Vec<PaletteItem>,
    pub selected_action: Option<u32>,
    pub effect_props: Vec<PropertyRow>,
    pub effect_target_pages: [TriggerSubScreen; 4],
    // Object sub-screen state
    pub object_select_on_map: bool,
    pub object_props: Vec<PropertyRow>,
    pub selected_map_units: Vec<String>,
    // Area sub-screen state
    pub area_mode: AreaMode,
    pub area_props: Vec<PropertyRow>,
    pub has_live_entries: bool,
    pub status_text: String,
    /// The editor form's help label, while it shows.
    pub help_popup: Option<HelpPopup>,
    pub minimap: MinimapSnapshot,
}

pub(super) fn tr(host: &mut impl EditorTriggersHost, id: u32) -> String {
    let s = host.string(id);
    if s.is_empty() {
        #[cfg(test)]
        panic!("missing string table entry for IDS {id}");
        #[cfg(not(test))]
        format!("<missing:{id}>")
    } else {
        s
    }
}

impl Snapshot {
    pub fn operator_label(&self, op: LogicalOp) -> &str {
        self.operator_labels[op.index()].as_str()
    }

    /// Reads the live trigger workbench state from `host`. Empty live lists stay empty (no demo/placeholder data).
    pub fn read(host: &mut impl EditorTriggersHost) -> Self {
        let active_sub = host.active_sub().unwrap_or_default();
        let tab_labels = core::array::from_fn(|i| {
            let sub = TriggerSubScreen::ALL[i];
            tr(host, sub.string_id())
        });
        let new_label = tr(host, string_ids::IDS_TRIGGER_EDITOR_NEW);
        let duplicate_label = tr(host, string_ids::IDS_DUPLICATE);
        let delete_label = tr(host, string_ids::IDS_TRIGGER_EDITOR_DELETE);
        let name_label = tr(host, string_ids::IDS_TRIGGER_EDITOR_NAME);
        let description_label = tr(host, string_ids::IDS_DESCRIPTION_76A8);
        let no_area_selected_label = tr(host, string_ids::IDS_NO_AREA_SELECTED);
        let statement_label = tr(host, string_ids::IDS_TRIGGER_STATEMENT);
        let if_label = tr(host, string_ids::IDS_IF);
        let then_label = tr(host, string_ids::IDS_THEN);
        let not_label = tr(host, string_ids::IDS_NOT);
        let remove_label = tr(host, string_ids::IDS_DEL);
        let operator_labels = LogicalOp::ALL.map(|op| tr(host, op.string_id()));
        let condition_title = tr(host, string_ids::IDS_TYPE_OF_CONDITION);
        let condition_type_labels =
            core::array::from_fn(|i| tr(host, string_ids::IDS_TRIGGER_CONDITION_TYPE_FIRST + i as u32));
        let effect_title = tr(host, string_ids::IDS_TYPE_OF_EFFECT);
        let effect_type_labels =
            core::array::from_fn(|i| tr(host, string_ids::IDS_TRIGGER_EFFECT_TYPE_FIRST + i as u32));
        let object_details_label = tr(host, string_ids::IDS_OBJECT_DETAILS);
        let object_mode_labels =
            [tr(host, string_ids::IDS_SELECT_ON_MAP), tr(host, string_ids::IDS_OBJECT_SPECIFICATION)];
        let area_title_label = tr(host, string_ids::IDS_SELECT_AREA_TYPE);
        let area_mode_labels = [
            string_ids::IDS_SELECT_RECTANGULAR_AREA,
            string_ids::IDS_SELECT_CONTINENT_TILE,
            string_ids::IDS_SELECT_TOWN_TILE,
        ]
        .map(|id| tr(host, id));
        let area_center_label = tr(host, string_ids::IDS_CENTER_CAMERA_ON_AREA);

        let ui_hidden = host.ui_hidden();
        let hide_ui_label = tr(host, string_ids::IDS_HIDE_UI);
        let palette_all_label = tr(host, string_ids::IDS_MENU_ALL);
        let palette_filter_placeholder = tr(host, string_ids::IDS_TRIGGER_FILTER);
        let palette_empty_label = tr(host, string_ids::IDS_SE_MAP_NONE);
        let toolbar = host.toolbar();
        let show_debug_ids = toolbar.show_debug_ids;

        let entries = host.trigger_entries();
        let has_live_entries = !entries.names.is_empty();
        let entry_tree: Vec<TreeNode> =
            entries.names.iter().enumerate().map(|(i, label)| TreeNode::leaf(i as u32 + 1, label.clone())).collect();
        let selected_entry = entries.selected.filter(|&i| (i as usize) < entry_tree.len()).map(|i| i + 1);
        let has_sel = has_live_entries && selected_entry.is_some();
        let alpha_sort_visible = toolbar.alpha_sort_visible;
        let types = host.trigger_types();
        let built_in_entry = match active_sub {
            TriggerSubScreen::Conditions => types.condition == Some(ConditionKind::AlwaysTrue),
            TriggerSubScreen::Effects => types.effect == Some(EffectKind::None),
            _ => false,
        };
        let duplicate_visible = has_sel && !built_in_entry;
        let delete_visible = has_sel && !built_in_entry;
        let description_visible = toolbar.description_visible || (has_sel && active_sub != TriggerSubScreen::Objects);
        let area = host.area_state();
        let area_no_selection_visible = area.no_selection_visible;
        let draft = host.trigger_draft();
        let entry_name = String::from_utf8_lossy(&draft.name).into_owned();
        let entry_description = String::from_utf8_lossy(&draft.description).into_owned();
        let rows = host.trigger_rows();
        let mut detail_controls = Vec::new();
        if active_sub == TriggerSubScreen::Triggers && has_sel {
            if let Some(statement) = host.trigger_statement() {
                append_statement(host, &statement, &mut detail_controls);
                append_clauses(&rows, &statement, &operator_labels, &mut detail_controls);
            }
        }
        let options = host.trigger_options();
        if active_sub == TriggerSubScreen::Triggers && options.visible {
            append_trigger_options(host, &options, &mut detail_controls);
        }
        let object_fields = host.object_fields();
        let object_mode = host.object_mode();
        let object_select_on_map = object_mode.unwrap_or_default() == ObjectMode::Map;
        if active_sub == TriggerSubScreen::Objects && has_sel && object_mode.is_some() {
            for (i, mode, y) in [(0, ObjectMode::Map, 504.0), (1, ObjectMode::Specification, 524.0)] {
                let rect = [329.0, y, 528.0, y + 19.0];
                let text = object_mode_labels[i].clone();
                let radio = DetailControl::new(TriggerField::ObjectMode(mode), DetailControlKind::Radio, rect, text);
                let checked = object_mode.unwrap_or_default() == mode;
                detail_controls.insert(i, DetailControl { checked, ..radio });
            }
        }
        if active_sub == TriggerSubScreen::Objects && has_sel {
            if object_mode.is_some() {
                append_object_fields(host, &mut detail_controls, object_select_on_map, &object_fields);
            }
            append_object_labels(host, &mut detail_controls);
        }

        let trigger_props = read_trigger_props(host, &options, &entry_name, &entry_description);
        let trigger_conditions = read_trigger_conditions(&rows);
        let trigger_effects = read_trigger_effects(&rows);

        let condition_type = types.condition.unwrap_or(ConditionKind::PlayerAttribute);
        if active_sub == TriggerSubScreen::Conditions && has_sel {
            for (index, caption) in draft.condition_captions.items.iter().enumerate() {
                if caption.visible {
                    let text = caption.text(draft.hour.value(), |id| tr(host, id));
                    let rect = caption.rect.map(|v| v as f32);
                    detail_controls.push(DetailControl {
                        centered: index == 2,
                        ..DetailControl::new(TriggerField::Caption, DetailControlKind::Label, rect, text)
                    });
                }
            }
            let player_rects: &[[f32; 4]] = match condition_type {
                ConditionKind::PlayerAttribute if draft.compare_player_attribute => {
                    &[[4.0, 646.0, 153.0, 665.0], [506.0, 646.0, 655.0, 665.0]]
                }
                ConditionKind::PlayerAttribute | ConditionKind::PlayerTechnology => &[[4.0, 646.0, 153.0, 665.0]],
                ConditionKind::PlayerDiplomacy => &[[4.0, 666.0, 153.0, 685.0], [163.0, 666.0, 312.0, 685.0]],
                _ => &[],
            };
            for (role, &rect) in [TriggerPlayer::Primary, TriggerPlayer::Other].into_iter().zip(player_rects) {
                let selected = draft.condition_players.lines[role as usize].map(|v| v as usize);
                let lines = player_labels(host, draft.condition_players.list());
                detail_controls.push(DetailControl::combo(TriggerField::ConditionPlayer(role), rect, lines, selected));
            }
            for (index, choice) in draft.choices.iter().enumerate().filter(|(_, choice)| choice.visible) {
                detail_controls.push(DetailControl::combo(
                    TriggerField::ConditionChoice(index),
                    choice.rect.map(|v| v as f32),
                    choice.lines.to_vec(),
                    choice.selected,
                ));
            }
            if condition_type == ConditionKind::TriggerAttribute {
                let target = &draft.condition_trigger;
                let rect = [14.0, 666.0, 304.0, 684.0];
                detail_controls.push(DetailControl {
                    text: String::from_utf8_lossy(target.name()).into_owned(),
                    ..DetailControl::combo(TriggerField::ConditionTrigger, rect, target.lines(), target.selected)
                });
            }
            let checks: &[(u32, f32, f32, f32)] = match condition_type {
                ConditionKind::TriggerAttribute => {
                    &[(string_ids::IDS_IS_ON, 314.0, 666.0, 100.0), (string_ids::IDS_HAS_FIRED, 314.0, 695.0, 100.0)]
                }
                ConditionKind::GameAttribute => &[
                    (string_ids::IDS_DIFFICULTY_LEVEL_AT, 14.0, 646.0, 200.0),
                    (string_ids::IDS_ELAPSED_TIME_IS, 224.0, 646.0, 200.0),
                    (string_ids::IDS_HOUR_IS_AT_LEAST, 433.0, 646.0, 200.0),
                ],
                _ => &[],
            };
            for (index, &(label, x, y, width)) in checks.iter().enumerate() {
                let rect = [x, y, x + width - 1.0, y + 19.0];
                let field = TriggerField::ConditionCheck(index);
                detail_controls.push(DetailControl {
                    checked: draft.condition_checks[index],
                    ..DetailControl::new(field, DetailControlKind::Check, rect, tr(host, label))
                });
            }
            if condition_type == ConditionKind::GameAttribute && draft.condition_checks[2] {
                let rect = [493.0, 668.0, 592.0, 687.0];
                let field = TriggerField::Slider(TriggerSlider::Hour);
                detail_controls.push(DetailControl {
                    thumb: Some(draft.hour.thumb()),
                    ..DetailControl::new(field, DetailControlKind::Slider, rect, String::new())
                });
            }
            if condition_type == ConditionKind::PlayerAttribute {
                for (compare, label, y) in
                    [(false, string_ids::IDS_USE_AMOUNT, 646.0), (true, string_ids::IDS_USE_PLAYER_ATTRIBUTE, 670.0)]
                {
                    let rect = [352.0, y, 501.0, y + 19.0];
                    let field = TriggerField::ComparePlayers(compare);
                    detail_controls.push(DetailControl {
                        checked: draft.compare_player_attribute == compare,
                        ..DetailControl::new(field, DetailControlKind::Radio, rect, tr(host, label))
                    });
                }
            }
            let mut edit = |field, rect, text| {
                detail_controls.push(DetailControl::new(field, DetailControlKind::Edit, rect, text));
            };
            let number = |index: usize| draft.condition_numbers[index].to_string();
            match condition_type {
                ConditionKind::ChatContains => {
                    let chat = String::from_utf8_lossy(&draft.chat).into_owned();
                    edit(TriggerField::Chat, [14.0, 641.0, 304.0, 661.0], chat);
                }
                ConditionKind::PlayerAttribute if !draft.compare_player_attribute => {
                    edit(TriggerField::ConditionNumber(0), [506.0, 646.0, 565.0, 665.0], number(0));
                }
                ConditionKind::GameAttribute if draft.condition_checks[1] => {
                    edit(TriggerField::ConditionNumber(0), [264.0, 691.0, 323.0, 710.0], number(0));
                    edit(TriggerField::ConditionNumber(1), [334.0, 691.0, 393.0, 710.0], number(1));
                }
                _ => {}
            }
        }
        let condition_preview =
            (active_sub != TriggerSubScreen::Conditions).then(|| read_condition_preview(host, condition_type, &draft));
        let effect_type = types.effect.filter(|&kind| kind != EffectKind::None).unwrap_or(EffectKind::Object);
        let effect_category = effect_type_labels[menu_line(&EFFECT_CHOICES, effect_type)].clone();
        let actions = &draft.effect_choices[0];
        let action_palette: Vec<PaletteItem> = actions
            .lines
            .iter()
            .enumerate()
            .map(|(i, label)| {
                PaletteItem::new(i as u32, effect_category.clone(), String::from_utf8_lossy(label).into_owned())
            })
            .collect();
        let selected_action = actions.selected;
        if active_sub == TriggerSubScreen::Effects && has_sel && draft.effect_amount.visible {
            let amount = &draft.effect_amount;
            detail_controls.push(DetailControl::new(
                TriggerField::EffectAmount,
                DetailControlKind::Edit,
                amount.rect(),
                amount.text.to_string(),
            ));
        }
        if active_sub == TriggerSubScreen::Effects && has_sel {
            for caption in draft.effect_captions.iter().filter(|caption| caption.visible) {
                let kind = if caption.alignment == Some(crate::editor::editor_tscreen::TextAlignment::Right) {
                    DetailControlKind::RightLabel
                } else {
                    DetailControlKind::Label
                };
                let text = String::from_utf8_lossy(&caption.text).into_owned();
                detail_controls.push(DetailControl {
                    centered: caption.alignment == Some(crate::editor::editor_tscreen::TextAlignment::Center),
                    ..DetailControl::new(TriggerField::Caption, kind, caption.rect.map(|v| v as f32), text)
                });
            }
            if draft.military.visible {
                for (side, rect) in crate::editor::editor_tscreen::military::RECTS.into_iter().enumerate() {
                    let field = TriggerField::Military(side);
                    detail_controls.push(DetailControl {
                        lines: draft.military.lines(side),
                        ..DetailControl::new(field, DetailControlKind::List, rect, String::new())
                    });
                }
            }
            for (index, slider) in draft.effect_sliders.iter().enumerate().filter(|(_, slider)| slider.visible) {
                let field = TriggerField::Slider(TriggerSlider::Effect(index));
                let rect = slider.track.rect.map(|n| n as f32);
                detail_controls.push(DetailControl {
                    thumb: Some(slider.track.thumb()),
                    ..DetailControl::new(field, DetailControlKind::Slider, rect, String::new())
                });
            }
            for (index, radio) in draft.effect_radios.iter().enumerate().filter(|(_, radio)| radio.visible) {
                let (field, rect) = (TriggerField::EffectRadio(index), radio.bounds.map(|v| v as f32));
                detail_controls.push(DetailControl {
                    checked: radio.checked,
                    ..DetailControl::new(field, DetailControlKind::Radio, rect, tr(host, radio.label))
                });
            }
            for (index, check) in draft.effect_checks.iter().enumerate() {
                let Some(rect) = check.bounds else { continue };
                let text = check.label.map(|id| tr(host, id)).unwrap_or_default();
                let (field, rect) = (TriggerField::EffectCheck(index), rect.map(|v| v as f32));
                detail_controls.push(DetailControl {
                    checked: check.checked,
                    ..DetailControl::new(field, DetailControlKind::Check, rect, text)
                });
            }
            for field in EffectText::ALL {
                let edit = &draft.effect_text[field as usize];
                if edit.visible {
                    detail_controls.push(DetailControl::new(
                        TriggerField::EffectText(field),
                        DetailControlKind::Edit,
                        edit.rect.map(|v| v as f32),
                        String::from_utf8_lossy(&edit.text).into_owned(),
                    ));
                }
            }
            let choices = (0..).map(TriggerField::EffectChoice).zip(&draft.effect_choices);
            let targets = (0..).map(TriggerField::EffectTarget).zip(&draft.effect_targets.choices);
            for (field, choice) in choices.chain(targets) {
                let Some(rect) = choice.bounds else { continue };
                let lines = choice.lines.iter().map(|v| String::from_utf8_lossy(v).into_owned()).collect();
                let selected = choice.selected.map(|v| v as usize);
                detail_controls.push(DetailControl {
                    text: String::from_utf8_lossy(choice.text()).into_owned(),
                    ..DetailControl::combo(field, rect.map(|v| v as f32), lines, selected)
                });
            }
            for (role, picker) in [TriggerPlayer::Primary, TriggerPlayer::Other].into_iter().zip(&draft.effect_players)
            {
                if picker.visible {
                    let lines = player_labels(host, picker.list());
                    let selected = picker.line.map(|v| v as usize);
                    let field = TriggerField::EffectPlayer(role);
                    detail_controls.push(DetailControl::combo(field, picker.rect(), lines, selected));
                }
            }
        }
        let effect_props = read_effect_props(host, effect_type, &draft);

        let object_props = read_object_props(host, &object_fields, object_mode.is_some());
        let selected_map_units = object_fields.unit_labels.to_vec();

        let area_props = read_area_props(area.rectangle, area.point, area.flags());

        let help_popup = host.help_popup();
        let status_text = {
            let load = host.load_status();
            if !load.is_empty() {
                load
            } else if active_sub == TriggerSubScreen::Areas && area_no_selection_visible {
                no_area_selected_label.clone()
            } else {
                String::new()
            }
        };

        Self {
            active_sub,
            tab_labels,
            new_label,
            duplicate_label,
            delete_label,
            name_label,
            description_label,
            no_area_selected_label,
            statement_label,
            if_label,
            then_label,
            not_label,
            remove_label,
            operator_labels,
            condition_title,
            condition_type_labels,
            effect_title,
            effect_type_labels,
            object_details_label,
            object_mode_labels,
            area_title_label,
            area_mode_labels,
            area_center_label,
            ui_hidden,
            hide_ui_label,
            palette_all_label,
            palette_filter_placeholder,
            palette_empty_label,
            show_debug_ids,
            alpha_sort_visible,
            built_in_entry,
            duplicate_visible,
            delete_visible,
            description_visible,
            area_no_selection_visible,
            entry_tree,
            selected_entry,
            entry_name,
            entry_description,
            detail_controls,
            trigger_props,
            trigger_conditions,
            trigger_effects,
            first_condition: 0,
            first_effect: 0,
            condition_type,
            condition_preview,
            effect_type,
            action_palette,
            selected_action,
            effect_props,
            effect_target_pages: draft.effect_targets.pages,
            object_select_on_map,
            object_props,
            selected_map_units,
            area_mode: area.mode,
            area_props,
            has_live_entries,
            status_text,
            help_popup,
            minimap: host.minimap(MINIMAP_SIZE, MINIMAP_SIZE),
        }
    }
}
