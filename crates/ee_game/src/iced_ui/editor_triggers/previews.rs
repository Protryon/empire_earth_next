//! The controls of a condition or an effect, before the editor has answered for it.

use super::*;

/// A provisional view while changing tabs. The selected condition supplies its own
/// controls on the next host refresh, including when it has no editable fields.
pub(super) fn read_condition_preview(
    host: &mut impl EditorTriggersHost,
    ty: ConditionKind,
    draft: &crate::editor::editor_tscreen::TriggerDraft,
) -> Vec<PropertyRow> {
    let player_row = |host: &mut _, id, label, index: usize| PropertyRow {
        id,
        label: tr(host, label),
        value: PropertyValue::Cycle {
            options: player_labels(host, draft.condition_players.list()),
            selected: draft.condition_players.lines[index].unwrap_or(0) as usize,
        },
    };
    let choice_row = |id, label, index: usize| {
        let choice = &draft.choices[index];
        PropertyRow {
            id,
            label,
            value: PropertyValue::Cycle { options: choice.lines.to_vec(), selected: choice.selected.unwrap_or(0) },
        }
    };
    let target_row = |label| PropertyRow {
        id: 1,
        label,
        value: PropertyValue::Cycle {
            options: draft.condition_trigger.lines(),
            selected: draft.condition_trigger.selected.unwrap_or(0),
        },
    };
    match ty {
        ConditionKind::AlwaysTrue => Vec::new(),
        ConditionKind::Object => vec![
            target_row(tr(host, string_ids::IDS_TRIGGER_SCREEN_TAB_OBJECT)),
            PropertyRow {
                id: 2,
                label: tr(host, string_ids::IDS_TRIGGER_EDITOR_MIN),
                value: PropertyValue::Number { value: draft.number(0) as i32, min: 0, max: 500, step: 1 },
            },
        ],
        ConditionKind::PlayerAttribute => vec![
            player_row(host, 1, string_ids::IDS_SE_PLAYER, 0),
            choice_row(2, tr(host, string_ids::IDS_TRIGGER_EDITOR_ATTRIBUTE), 0),
            choice_row(3, tr(host, string_ids::IDS_STATE), 1),
            PropertyRow {
                id: 4,
                label: tr(host, string_ids::IDS_USE_AMOUNT),
                value: PropertyValue::Toggle(!draft.compare_player_attribute),
            },
            PropertyRow {
                id: 5,
                label: tr(host, string_ids::IDS_AMOUNT),
                value: PropertyValue::Number { value: draft.number(0) as i32, min: 0, max: 100000, step: 50 },
            },
        ],
        ConditionKind::PlayerTechnology => {
            vec![
                player_row(host, 1, string_ids::IDS_SE_PLAYER, 0),
                choice_row(2, tr(host, string_ids::IDS_TECHNOLOGY), 0),
            ]
        }
        ConditionKind::TriggerAttribute => vec![
            target_row(tr(host, string_ids::IDS_TRIGGER_EDITOR_TRIGGER)),
            PropertyRow {
                id: 2,
                label: tr(host, string_ids::IDS_IS_ON),
                value: PropertyValue::Toggle(draft.condition_checks[0]),
            },
            PropertyRow {
                id: 3,
                label: tr(host, string_ids::IDS_HAS_FIRED),
                value: PropertyValue::Toggle(draft.condition_checks[1]),
            },
        ],
        ConditionKind::PlayerDiplomacy => vec![
            player_row(host, 1, string_ids::IDS_SE_PLAYER, 0),
            player_row(host, 2, string_ids::IDS_DIPLOMACY_TOWARDS, 1),
            choice_row(3, tr(host, string_ids::IDS_TRIGGER_EDITOR_DIPLOMACY), 0),
        ],
        ConditionKind::GameAttribute => {
            let hour = draft.hour.value();
            vec![
                PropertyRow {
                    id: 1,
                    label: tr(host, string_ids::IDS_DIFFICULTY_LEVEL_AT),
                    value: PropertyValue::Toggle(draft.condition_checks[0]),
                },
                choice_row(2, tr(host, string_ids::IDS_DIFFICULTY_LEVEL_AT), 0),
                PropertyRow {
                    id: 3,
                    label: tr(host, string_ids::IDS_ELAPSED_TIME_IS),
                    value: PropertyValue::Toggle(draft.condition_checks[1]),
                },
                PropertyRow {
                    id: 4,
                    label: tr(host, string_ids::IDS_TRIGGER_EDITOR_MIN),
                    value: PropertyValue::Number { value: draft.number(0) as i32, min: 0, max: 36000, step: 15 },
                },
                PropertyRow {
                    id: 5,
                    label: tr(host, string_ids::IDS_TRIGGER_EDITOR_MAX),
                    value: PropertyValue::Number { value: draft.number(1) as i32, min: 0, max: 36000, step: 15 },
                },
                PropertyRow {
                    id: 6,
                    label: tr(host, string_ids::IDS_HOUR_IS_AT_LEAST),
                    value: PropertyValue::Toggle(draft.condition_checks[2]),
                },
                PropertyRow {
                    id: 7,
                    label: tr(host, string_ids::IDS_HOUR_IS_AT_LEAST),
                    value: PropertyValue::Number { value: hour.clamp(0, 23), min: 0, max: 23, step: 1 },
                },
            ]
        }
        ConditionKind::ChatContains => {
            vec![PropertyRow {
                id: 1,
                label: tr(host, string_ids::IDS_GAME_CHAT),
                value: PropertyValue::Text(String::from_utf8_lossy(&draft.chat).into_owned()),
            }]
        }
    }
}

pub(super) fn read_effect_props(
    host: &mut impl EditorTriggersHost,
    ty: EffectKind,
    draft: &crate::editor::editor_tscreen::TriggerDraft,
) -> Vec<PropertyRow> {
    let amount = draft.effect_amount.value();
    let first = draft.effect_checks[0];
    let player = draft.effect_players[0];
    let target_row = |host: &mut _, label, index: usize| {
        let choice = &draft.effect_targets.choices[index];
        PropertyRow {
            id: 1,
            label: tr(host, label),
            value: PropertyValue::Cycle {
                options: choice.lines.iter().map(|v| String::from_utf8_lossy(v).into_owned()).collect(),
                selected: choice.selected.unwrap_or_default() as usize,
            },
        }
    };
    let choice_row = |host: &mut _, label| {
        let choice = &draft.effect_choices[1];
        PropertyRow {
            id: 2,
            label: tr(host, label),
            value: PropertyValue::Cycle {
                options: choice.lines.iter().map(|v| String::from_utf8_lossy(v).into_owned()).collect(),
                selected: choice.selected.unwrap_or_default() as usize,
            },
        }
    };
    let player_row = |host: &mut _| PropertyRow {
        id: 1,
        label: tr(host, string_ids::IDS_SE_PLAYER),
        value: PropertyValue::Cycle {
            options: player_labels(host, player.list()),
            selected: player.line.unwrap_or_default() as usize,
        },
    };
    match ty {
        EffectKind::None => Vec::new(),
        EffectKind::Object => vec![
            target_row(host, string_ids::IDS_TRIGGER_SCREEN_TAB_OBJECT, 1),
            PropertyRow {
                id: 2,
                label: tr(host, string_ids::IDS_USE_AREA),
                value: PropertyValue::Toggle(draft.effect_radios[0].checked),
            },
            PropertyRow {
                id: 3,
                label: tr(host, first.label.unwrap_or(string_ids::IDS_USE_PERCENT)),
                value: PropertyValue::Toggle(first.checked),
            },
            PropertyRow {
                id: 4,
                label: tr(host, string_ids::IDS_AMOUNT),
                value: PropertyValue::Number { value: amount, min: -10000, max: 10000, step: 25 },
            },
        ],
        EffectKind::Player => vec![
            player_row(host),
            choice_row(host, string_ids::IDS_TRIGGER_EDITOR_ATTRIBUTE),
            PropertyRow {
                id: 3,
                label: tr(host, string_ids::IDS_AMOUNT),
                value: PropertyValue::Number { value: amount, min: -50000, max: 50000, step: 50 },
            },
        ],
        EffectKind::Media => vec![
            PropertyRow {
                id: 1,
                label: tr(host, string_ids::IDS_MESSAGE),
                value: PropertyValue::Text(
                    draft
                        .effect_text
                        .iter()
                        .find(|field| field.visible)
                        .map(|field| String::from_utf8_lossy(&field.text).into_owned())
                        .unwrap_or_default(),
                ),
            },
            PropertyRow {
                id: 2,
                label: tr(host, string_ids::IDS_CLEAR),
                value: PropertyValue::Toggle(draft.effect_radios[0].checked),
            },
            PropertyRow {
                id: 3,
                label: tr(host, string_ids::IDS_DURATION_IN_SECONDS),
                value: PropertyValue::Number { value: amount, min: 0, max: 120, step: 1 },
            },
        ],
        EffectKind::Game => vec![
            player_row(host),
            choice_row(host, string_ids::IDS_ACTIVE_AMBIENT_WEATHER),
            PropertyRow {
                id: 3,
                label: tr(host, string_ids::IDS_MSG_GAME_SPEED),
                value: PropertyValue::Number { value: amount, min: 0, max: 20, step: 1 },
            },
        ],
        EffectKind::Computer => vec![
            player_row(host),
            PropertyRow {
                id: 2,
                label: tr(host, first.label.unwrap_or(string_ids::IDS_AI_TOGGLE)),
                value: PropertyValue::Toggle(first.checked),
            },
            PropertyRow {
                id: 3,
                label: tr(host, string_ids::IDS_SET_INT_VALUE_1),
                value: PropertyValue::Number { value: amount, min: 0, max: 100, step: 1 },
            },
        ],
        EffectKind::Trigger => {
            vec![target_row(host, string_ids::IDS_TRIGGER_EDITOR_TRIGGER, 0), choice_row(host, string_ids::IDS_STATE)]
        }
    }
}
