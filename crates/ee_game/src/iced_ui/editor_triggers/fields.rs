//! The fields of the trigger, object and clause pages, as controls and rows.

use super::*;

/// An object page combo box as the live tests know it.
pub(super) fn object_combo_key(field: TriggerField) -> Option<&'static str> {
    Some(match field {
        TriggerField::ObjectPlayer(ObjectPlayer::Owner) => "et_obj_owner",
        TriggerField::ObjectPlayer(ObjectPlayer::VisibleBy) => "et_obj_visible_player",
        TriggerField::ObjectPlayer(ObjectPlayer::SelectedBy) => "et_obj_selected_player",
        TriggerField::ObjectCategory(ObjectCategory::Family) => "et_obj_family",
        TriggerField::ObjectCategory(ObjectCategory::Class) => "et_obj_class",
        TriggerField::ObjectReference(ObjectReference::Parent) => "et_obj_parent",
        TriggerField::ObjectReference(ObjectReference::Area) => "et_obj_area_name",
        TriggerField::ObjectReference(ObjectReference::Near) => "et_obj_near_name",
        TriggerField::ObjectChoice(ObjectChoice::Proximity) => "et_obj_proximity",
        TriggerField::ObjectChoice(ObjectChoice::Attribute) => "et_obj_attribute_kind",
        TriggerField::ObjectChoice(ObjectChoice::State) => "et_obj_action",
        _ => return None,
    })
}

fn object_players(host: &mut impl EditorTriggersHost, fields: &ObjectFields, role: ObjectPlayer) -> Vec<String> {
    player_labels(host, role.list(fields))
}

pub(super) fn player_labels(
    host: &mut impl EditorTriggersHost,
    list: crate::editor::editor_players::PlayerList,
) -> Vec<String> {
    (0..list.len())
        .map(|row| String::from_utf8_lossy(&list.label(row, |id| host.string(id).into_bytes())).into_owned())
        .collect()
}

pub(super) fn append_object_fields(
    host: &mut impl EditorTriggersHost,
    controls: &mut Vec<DetailControl>,
    on_map: bool,
    fields: &ObjectFields,
) {
    use DetailControlKind as K;
    let has_attr = fields.filters[ObjectFilter::Attribute as usize] != FilterState::Off;
    let font = if fields.font_height == 0 { 16.0 } else { fields.font_height as f32 };
    if on_map {
        let rect = [589.0, 458.0 + font, 788.0, 571.0 + 2.0 * font];
        controls.push(DetailControl {
            lines: fields.unit_labels.to_vec(),
            selected: fields.unit_line,
            ..DetailControl::new(TriggerField::ObjectUnits, K::List, rect, String::new())
        });
    }
    let mut dropdown = |field, lines: Vec<String>, rect, value: Option<u32>| {
        controls.push(DetailControl::combo(field, rect, lines, value.map(|line| line as usize)));
    };
    let filtered = |filter: ObjectFilter| fields.filters[filter as usize] != FilterState::Off;
    for (role, x, y, width, shown) in [
        (ObjectPlayer::Owner, 589.0, 458.0 + font, 200.0, !on_map),
        (ObjectPlayer::VisibleBy, 508.0, 616.0, 150.0, filtered(ObjectFilter::VisibleBy)),
        (ObjectPlayer::SelectedBy, 508.0, 688.0, 150.0, filtered(ObjectFilter::SelectedBy)),
    ] {
        if shown {
            let rect = [x, y, x + width - 1.0, y + 19.0];
            let lines = object_players(host, fields, role);
            dropdown(TriggerField::ObjectPlayer(role), lines, rect, fields.player_lines[role as usize]);
        }
    }
    if !on_map {
        for (category, list, y) in [
            (ObjectCategory::Family, &fields.families, 480.0 + 2.0 * font),
            (ObjectCategory::Class, &fields.classes, 502.0 + 3.0 * font),
        ] {
            let field = TriggerField::ObjectCategory(category);
            dropdown(field, list.labels(), [589.0, y, 788.0, y + 19.0], Some(list.line as u32));
        }
    }
    let parent_y = 524.0 + 4.0 * font;
    for (reference, rect, shown) in [
        (ObjectReference::Parent, [589.0, parent_y, 788.0, parent_y + 19.0], !on_map),
        (ObjectReference::Area, [114.0, 616.0, 383.0, 635.0], filtered(ObjectFilter::Area)),
        (ObjectReference::Near, [114.0, 652.0, 383.0, 671.0], filtered(ObjectFilter::Near)),
    ] {
        if shown {
            let field = TriggerField::ObjectReference(reference);
            dropdown(field, reference.names(fields).to_vec(), rect, fields.references[reference as usize]);
        }
    }
    let mut choice = |choice: ObjectChoice, rect, value| {
        dropdown(TriggerField::ObjectChoice(choice), choice.labels(|entry| host.string(entry)), rect, value);
    };
    // The original Iced view laid out the proximity selector and Has Attribute check itself
    // because they shared IDs with hidden controls. Keep their full 80 and 110 pixel widths.
    choice(ObjectChoice::Proximity, [27.0, 652.0, 107.0, 671.0], Some(fields.proximity));
    if has_attr {
        choice(ObjectChoice::Attribute, [4.0, 708.0, 228.0, 727.0], Some(fields.attribute));
    }
    if filtered(ObjectFilter::HasState) {
        choice(ObjectChoice::State, [508.0, 652.0, 657.0, 671.0], fields.state_line);
    }
    let mut add = |field, kind, rect, text, checked| {
        controls.push(DetailControl { checked, ..DetailControl::new(field, kind, rect, text) });
    };
    for filter in ObjectFilter::ALL {
        let rect = match filter {
            ObjectFilter::Area => [4.0, 616.0, 103.0, 635.0],
            ObjectFilter::Near => [4.0, 652.0, 25.0, 671.0],
            ObjectFilter::Attribute => [4.0, 688.0, 114.0, 708.0],
            ObjectFilter::VisibleBy => [404.0, 616.0, 503.0, 635.0],
            ObjectFilter::HasState => [404.0, 652.0, 503.0, 671.0],
            ObjectFilter::SelectedBy => [404.0, 688.0, 503.0, 707.0],
        };
        let state = fields.filters[filter as usize];
        add(
            TriggerField::ObjectFilter(filter),
            K::Filter(state),
            rect,
            filter.label().map(|id| tr(host, id)).unwrap_or_default(),
            state != FilterState::Off,
        );
    }
    let number = TriggerField::ObjectNumber;
    if !on_map {
        let dynamic = tr(host, string_ids::IDS_DYNAMIC);
        let field = TriggerField::ObjectFlag(ObjectFlag::Dynamic);
        add(field, K::Check, [379.0, 545.0, 478.0, 564.0], dynamic, fields.dynamic);
        let y = 567.0 + font;
        let (min, max) = (fields.counts.min.to_string(), fields.counts.max.to_string());
        add(number(ObjectNumber::Minimum), K::Edit, [341.0, y, 390.0, y + font + 5.0], min, false);
        add(number(ObjectNumber::Maximum), K::Edit, [441.0, y, 490.0, y + font + 5.0], max, false);
    }
    if has_attr {
        let (min, max) = (fields.attributes.min.to_string(), fields.attributes.max.to_string());
        add(number(ObjectNumber::AttributeMin), K::Edit, [243.0, 708.0, 287.0, 727.0], min, false);
        add(number(ObjectNumber::AttributeMax), K::Edit, [293.0, 708.0, 337.0, 727.0], max, false);
        let field = TriggerField::ObjectFlag(ObjectFlag::Percent);
        add(field, K::Check, [343.0, 708.0, 362.0, 727.0], String::new(), fields.percent);
    }
}

/// Each caption follows its field's visibility. Use the original editor font height reflected
/// in the first field's position so scaled and translated screens follow the same layout.
pub(super) fn append_object_labels(host: &mut impl EditorTriggersHost, controls: &mut Vec<DetailControl>) {
    let font = controls
        .iter()
        .find(|c| matches!(c.field, TriggerField::ObjectPlayer(ObjectPlayer::Owner) | TriggerField::ObjectUnits))
        .map_or(16.0, |c| c.rect[1] - 458.0);
    let fields = controls.len();
    for i in 0..fields {
        let control = &controls[i];
        let [x, y, right, _] = control.rect;
        let over = [x, y - font, right, y - 1.0];
        let attribute = [x, y - 20.0, right, y - 1.0];
        let (text, rect) = match control.field {
            TriggerField::ObjectNumber(ObjectNumber::Minimum) => {
                (tr(host, string_ids::IDS_TRIGGER_EDITOR_MIN), [329.0, 566.0, 403.0, y - 2.0])
            }
            TriggerField::ObjectNumber(ObjectNumber::Maximum) => {
                (tr(host, string_ids::IDS_TRIGGER_EDITOR_MAX), [429.0, 566.0, 503.0, y - 2.0])
            }
            TriggerField::ObjectPlayer(ObjectPlayer::Owner) => (tr(host, string_ids::IDS_TRIGGER_EDITOR_OWNER), over),
            TriggerField::ObjectCategory(ObjectCategory::Family) => (tr(host, string_ids::IDS_FAMILY), over),
            TriggerField::ObjectCategory(ObjectCategory::Class) => (tr(host, string_ids::IDS_CLASS), over),
            TriggerField::ObjectReference(ObjectReference::Parent) => {
                (tr(host, string_ids::IDS_TRIGGER_EDITOR_USE_OBJECT), over)
            }
            TriggerField::ObjectUnits => (tr(host, string_ids::IDS_UNIT_SELECTED_LIST), over),
            TriggerField::ObjectNumber(ObjectNumber::AttributeMin) => {
                (tr(host, string_ids::IDS_TRIGGER_EDITOR_MIN), attribute)
            }
            TriggerField::ObjectNumber(ObjectNumber::AttributeMax) => {
                (tr(host, string_ids::IDS_TRIGGER_EDITOR_MAX), attribute)
            }
            TriggerField::ObjectFlag(ObjectFlag::Percent) => ("%".into(), attribute),
            _ => continue,
        };
        controls.push(DetailControl::new(TriggerField::Caption, DetailControlKind::Label, rect, text));
    }
}

/// Reproduce the two visible clauses of each kind, including their original geometry.
pub(super) fn append_statement(
    host: &mut impl EditorTriggersHost,
    statement: &TriggerStatement,
    controls: &mut Vec<DetailControl>,
) {
    use DetailControlKind as K;
    let mut add = |field, kind, x, y, width: f32, text, centered| {
        let rect = [x, y, x + width - 1.0, y + 19.0];
        controls.push(DetailControl { centered, ..DetailControl::new(field, kind, rect, text) });
    };
    let caption = TriggerField::Caption;
    add(caption, K::Label, 3.0, 664.0, 40.0, tr(host, string_ids::IDS_IF), true);
    add(caption, K::Label, 3.0, 711.0, 40.0, tr(host, string_ids::IDS_THEN), true);
    add(caption, K::Label, 0.0, 616.0, 150.0, tr(host, string_ids::IDS_TRIGGER_STATEMENT), false);
    let del = tr(host, string_ids::IDS_DEL);
    // the conditions' remove buttons stand before the effects'
    for (list, window, y, first_remove, header_text, noun) in [
        (TriggerList::Conditions, statement.conditions, 641.0, 0, string_ids::IDS_NOT, string_ids::IDS_CONDITION),
        (TriggerList::Effects, statement.effects, 689.0, 2, string_ids::IDS_DELAY, string_ids::IDS_EFFECT),
    ] {
        let title = tr(host, noun);
        for row in 0..window.count.saturating_sub(window.first).min(2) {
            let x = 308.0 * row as f32;
            let text = format!("{} {}", title, window.first + row);
            let header = tr(host, header_text);
            add(caption, K::Label, x + 45.0, y, 45.0, header, header_text == string_ids::IDS_NOT);
            add(caption, K::Label, x + 103.0, y, 200.0, text.clone(), false);
            if window.count > 1 {
                let remove = StatementAction::Remove(ClauseRow { list, slot: row as usize });
                let x = 180.0 + 116.0 * (first_remove + row) as f32;
                add(TriggerField::Statement(remove), K::Button, x, 616.0, 115.0, format!("{del} {text}"), true);
            }
        }
        let step = |to| TriggerField::Statement(StatementAction::Step(list, to));
        if window.first > 0 {
            add(step(StepTo::Back), K::Button, 3.0, y, 20.0, "<".into(), true);
        }
        if window.first < window.count.saturating_sub(2) {
            add(step(StepTo::On), K::Button, 636.0, y, 20.0, ">".into(), true);
        }
    }
}

pub(super) fn append_trigger_options(
    host: &mut impl EditorTriggersHost,
    options: &TriggerOptions,
    controls: &mut Vec<DetailControl>,
) {
    use DetailControlKind as K;
    let mut add = |field, kind, rect, text, checked| {
        controls.push(DetailControl { checked, ..DetailControl::new(field, kind, rect, text) });
    };
    for (flag, label, x, y, checked) in [
        (TriggerFlag::On, string_ids::IDS_TRIGGER_IS_ON, 329.0, 510.0, options.on),
        (TriggerFlag::Timer, string_ids::IDS_CONDITIONS_TRUE_FOR, 329.0, 535.0, options.timer),
        (TriggerFlag::Looping, string_ids::IDS_LOOPING, 329.0, 586.0, options.looping),
        (TriggerFlag::Cinematic, string_ids::IDS_INCLUDE_IN_CINEMATIC, 583.0, 586.0, options.cinematic),
    ] {
        add(TriggerField::Flag(flag), K::Check, [x, y, x + 249.0, y + 19.0], tr(host, label), checked);
    }
    if options.timer {
        add(TriggerField::Duration, K::Edit, [349.0, 557.0, 408.0, 576.0], options.duration.to_string(), false);
        let seconds = tr(host, string_ids::IDS_SECONDS);
        add(TriggerField::Caption, K::Label, [411.0, 557.0, 510.0, 576.0], seconds, false);
    }
}

pub(super) fn read_trigger_props(
    host: &mut impl EditorTriggersHost,
    options: &TriggerOptions,
    name: &str,
    desc: &str,
) -> Vec<PropertyRow> {
    vec![
        PropertyRow {
            id: 1,
            label: tr(host, string_ids::IDS_TRIGGER_EDITOR_NAME),
            value: PropertyValue::Text(name.into()),
        },
        PropertyRow {
            id: 2,
            label: tr(host, string_ids::IDS_DESCRIPTION_76A8),
            value: PropertyValue::Text(desc.into()),
        },
        PropertyRow { id: 3, label: tr(host, string_ids::IDS_TRIGGER_IS_ON), value: PropertyValue::Toggle(options.on) },
        PropertyRow {
            id: 4,
            label: tr(host, string_ids::IDS_CONDITIONS_TRUE_FOR),
            value: PropertyValue::Toggle(options.timer),
        },
        PropertyRow {
            id: 5,
            label: tr(host, string_ids::IDS_SECONDS),
            value: PropertyValue::Number { value: options.seconds(), min: 0, max: 3600, step: 5 },
        },
        PropertyRow { id: 6, label: tr(host, string_ids::IDS_LOOPING), value: PropertyValue::Toggle(options.looping) },
        PropertyRow {
            id: 7,
            label: tr(host, string_ids::IDS_INCLUDE_IN_CINEMATIC),
            value: PropertyValue::Toggle(options.cinematic),
        },
    ]
}

pub(super) fn append_clauses(
    rows: &TriggerRows,
    statement: &TriggerStatement,
    operators: &[String; 3],
    controls: &mut Vec<DetailControl>,
) {
    use DetailControlKind as K;
    for (list, window, slots, names, y) in [
        (TriggerList::Conditions, statement.conditions, &rows.conditions, &rows.condition_names, 664.0),
        (TriggerList::Effects, statement.effects, &rows.effects, &rows.effect_names, 711.0),
    ] {
        let count = window.count.saturating_sub(window.first).min(2) as usize;
        for (slot, clause) in slots.iter().take(count).enumerate() {
            let row = ClauseRow { list, slot };
            let x = 308.0 * slot as f32;
            let rect = |left: f32, width: f32| [x + left, y, x + left + width - 1.0, y + 19.0];
            controls.push(match list {
                TriggerList::Effects => {
                    DetailControl::new(TriggerField::Delay(slot), K::Edit, rect(45.0, 45.0), clause.delay.to_string())
                }
                TriggerList::Conditions => DetailControl {
                    checked: clause.negated,
                    ..DetailControl::new(TriggerField::Negated(slot), K::Check, rect(56.0, 22.0), String::new())
                },
            });
            let target = clause.target as usize;
            let selected = (target < names.len()).then_some(target);
            controls.push(DetailControl::combo(TriggerField::Clause(row), rect(92.0, 200.0), names.to_vec(), selected));
            let operator = LogicalOp::from_join(clause.operator).index();
            let (lines, selected) = (operators[1..].to_vec(), operator.checked_sub(1));
            controls.push(DetailControl {
                text: operators[operator].clone(),
                ..DetailControl::combo(TriggerField::Operator(row), rect(294.0, 55.0), lines, selected)
            });
        }
    }
}

pub(super) fn read_trigger_conditions(rows: &TriggerRows) -> Vec<TriggerConditionClause> {
    rows.conditions
        .iter()
        .filter_map(|row| {
            Some(TriggerConditionClause {
                negated: row.negated,
                condition_name: rows.condition_names.get(row.target as usize)?.clone(),
                operator: LogicalOp::from_join(row.operator),
            })
        })
        .collect()
}

pub(super) fn read_trigger_effects(rows: &TriggerRows) -> Vec<TriggerEffectClause> {
    rows.effects
        .iter()
        .filter_map(|row| {
            Some(TriggerEffectClause {
                delay_secs: row.delay.trim().parse().unwrap_or(0),
                effect_name: rows.effect_names.get(row.target as usize)?.clone(),
                operator: LogicalOp::from_join(row.operator),
            })
        })
        .collect()
}

pub(super) fn read_object_props(
    host: &mut impl EditorTriggersHost,
    fields: &ObjectFields,
    initialized: bool,
) -> Vec<PropertyRow> {
    vec![
        PropertyRow {
            id: 1,
            label: tr(host, string_ids::IDS_TRIGGER_EDITOR_OWNER),
            value: PropertyValue::Cycle {
                options: if initialized { object_players(host, fields, ObjectPlayer::Owner) } else { Vec::new() },
                selected: fields.player_lines[ObjectPlayer::Owner as usize].unwrap_or_default() as usize,
            },
        },
        PropertyRow {
            id: 3,
            label: tr(host, string_ids::IDS_TRIGGER_EDITOR_MIN),
            value: PropertyValue::Number {
                value: fields.counts.min.parse().unwrap_or_default(),
                min: 0,
                max: 500,
                step: 1,
            },
        },
        PropertyRow {
            id: 4,
            label: tr(host, string_ids::IDS_AREA),
            value: PropertyValue::Toggle(fields.filters[ObjectFilter::Area as usize] != FilterState::Off),
        },
        PropertyRow {
            id: 5,
            label: tr(host, string_ids::IDS_TRIGGER_EDITOR_ATTRIBUTE),
            value: PropertyValue::Toggle(fields.filters[ObjectFilter::Attribute as usize] != FilterState::Off),
        },
    ]
}

pub(super) fn read_area_props(rect: [f32; 4], point: [f32; 2], flags: u32) -> Vec<PropertyRow> {
    if (flags & 2) != 0 {
        vec![
            PropertyRow {
                id: 1,
                label: "X1".into(),
                value: PropertyValue::Number { value: rect[0].round() as i32, min: 0, max: 400, step: 2 },
            },
            PropertyRow {
                id: 2,
                label: "Y1".into(),
                value: PropertyValue::Number { value: rect[1].round() as i32, min: 0, max: 400, step: 2 },
            },
            PropertyRow {
                id: 3,
                label: "X2".into(),
                value: PropertyValue::Number { value: rect[2].round() as i32, min: 0, max: 400, step: 2 },
            },
            PropertyRow {
                id: 4,
                label: "Y2".into(),
                value: PropertyValue::Number { value: rect[3].round() as i32, min: 0, max: 400, step: 2 },
            },
        ]
    } else if (flags & 4) != 0 {
        vec![
            PropertyRow {
                id: 1,
                label: "X".into(),
                value: PropertyValue::Number { value: point[0].round() as i32, min: 0, max: 400, step: 2 },
            },
            PropertyRow {
                id: 2,
                label: "Y".into(),
                value: PropertyValue::Number { value: point[1].round() as i32, min: 0, max: 400, step: 2 },
            },
        ]
    } else {
        Vec::new()
    }
}
