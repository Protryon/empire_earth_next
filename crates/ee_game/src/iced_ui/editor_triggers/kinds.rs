//! What the trigger pages are made of: the operators, the clauses, the toolbar's operations, and the controls of the
//! lower section.

use super::*;

/// Logical operator joining trigger conditions or effects (`kSMTriggerOperator*`, `editor_trigger.rs`).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum LogicalOp {
    End,
    And,
    Or,
}

impl LogicalOp {
    pub const ALL: [LogicalOp; 3] = [LogicalOp::End, LogicalOp::And, LogicalOp::Or];

    pub const fn index(self) -> usize {
        match self {
            LogicalOp::End => 0,
            LogicalOp::And => 1,
            LogicalOp::Or => 2,
        }
    }

    /// The page offers nothing for a number without a meaning: a negative one shows as the end, a larger one as OR.
    pub fn from_join(join: Join) -> Self {
        match join {
            Join::End => LogicalOp::End,
            Join::And => LogicalOp::And,
            Join::Or => LogicalOp::Or,
            Join::Other(code) if code < 0 => LogicalOp::End,
            Join::Other(_) => LogicalOp::Or,
        }
    }

    pub const fn join(self) -> Join {
        match self {
            LogicalOp::End => Join::End,
            LogicalOp::And => Join::And,
            LogicalOp::Or => Join::Or,
        }
    }

    pub const fn string_id(self) -> u32 {
        match self {
            LogicalOp::End => string_ids::IDS_TRIGGER_EDITOR_END,
            LogicalOp::And => string_ids::IDS_AND,
            LogicalOp::Or => string_ids::IDS_OR,
        }
    }

    pub const fn next(self) -> Self {
        match self {
            LogicalOp::End => LogicalOp::And,
            LogicalOp::And => LogicalOp::Or,
            LogicalOp::Or => LogicalOp::End,
        }
    }
}

/// One condition clause in a trigger's IF statement (`EESETSTrigger::conditions`).
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct TriggerConditionClause {
    pub negated: bool,
    pub condition_name: String,
    pub operator: LogicalOp,
}

/// One effect clause in a trigger's THEN statement (`EESETSTrigger::effects`).
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct TriggerEffectClause {
    pub delay_secs: u32,
    pub effect_name: String,
    pub operator: LogicalOp,
}

/// The name of a condition type's line for the interface tests.
pub(super) const fn condition_probe_key(kind: ConditionKind) -> &'static str {
    match kind {
        ConditionKind::AlwaysTrue => "et_cond_always_true",
        ConditionKind::Object => "et_cond_object",
        ConditionKind::PlayerAttribute => "et_cond_player_attr",
        ConditionKind::PlayerTechnology => "et_cond_player_tech",
        ConditionKind::TriggerAttribute => "et_cond_trigger_attr",
        ConditionKind::PlayerDiplomacy => "et_cond_diplomacy",
        ConditionKind::GameAttribute => "et_cond_game_attr",
        ConditionKind::ChatContains => "et_cond_chat",
    }
}

/// The name of an effect type's line for the interface tests.
pub(super) const fn effect_probe_key(kind: EffectKind) -> &'static str {
    match kind {
        EffectKind::None => "et_eff_type_none",
        EffectKind::Object => "et_eff_type_object",
        EffectKind::Player => "et_eff_type_player",
        EffectKind::Trigger => "et_eff_type_trigger",
        EffectKind::Media => "et_eff_type_media",
        EffectKind::Game => "et_eff_type_game",
        EffectKind::Computer => "et_eff_type_ai",
    }
}

/// The line of a type in its menu; the first one for a type that is not offered.
pub(super) fn menu_line<K: PartialEq>(offered: &[K], kind: K) -> usize {
    offered.iter().position(|k| *k == kind).unwrap_or(0)
}

/// Entry list toolbar buttons shared by `EESETriggerScreen` (`editor_tscreen.rs`).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum EntryToolbarOp {
    New,
    Duplicate,
    Delete,
    AlphaSort,
    PriorityUp,
    PriorityDown,
    ShowDebugIds,
}

impl EntryToolbarOp {
    pub const ALL: [EntryToolbarOp; 7] = [
        EntryToolbarOp::New,
        EntryToolbarOp::Duplicate,
        EntryToolbarOp::Delete,
        EntryToolbarOp::AlphaSort,
        EntryToolbarOp::PriorityUp,
        EntryToolbarOp::PriorityDown,
        EntryToolbarOp::ShowDebugIds,
    ];

    pub const fn probe_key(self) -> &'static str {
        match self {
            EntryToolbarOp::New => "et_btn_new",
            EntryToolbarOp::Duplicate => "et_btn_duplicate",
            EntryToolbarOp::Delete => "et_btn_delete",
            EntryToolbarOp::AlphaSort => "et_btn_sort",
            EntryToolbarOp::PriorityUp => "et_btn_up",
            EntryToolbarOp::PriorityDown => "et_btn_down",
            EntryToolbarOp::ShowDebugIds => "et_btn_debug_ids",
        }
    }

    pub const fn screen_event(self) -> ScenarioEvent {
        match self {
            EntryToolbarOp::New => ScenarioEvent::NewEntry,
            EntryToolbarOp::Duplicate => ScenarioEvent::DuplicateEntry,
            EntryToolbarOp::Delete => ScenarioEvent::DeleteEntry,
            EntryToolbarOp::AlphaSort => ScenarioEvent::AlphaSort,
            EntryToolbarOp::PriorityUp => ScenarioEvent::IncPriority,
            EntryToolbarOp::PriorityDown => ScenarioEvent::DecPriority,
            EntryToolbarOp::ShowDebugIds => ScenarioEvent::ShowDebugIds,
        }
    }
}

/// A slider of the trigger pages.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum TriggerSlider {
    /// The hour a condition waits for.
    Hour,
    Effect(usize),
}

/// What a control of the trigger pages shows, edits or does. Rows of one kind are numbered from zero.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum TriggerField {
    /// Text that takes no input.
    Caption,
    // every page
    Name,
    Description,
    // the trigger page
    Flag(TriggerFlag),
    Duration,
    Negated(usize),
    Delay(usize),
    Clause(ClauseRow),
    Operator(ClauseRow),
    Statement(StatementAction),
    // the condition page
    ConditionType,
    ConditionPlayer(TriggerPlayer),
    ConditionChoice(usize),
    ConditionTrigger,
    ConditionCheck(usize),
    ConditionNumber(usize),
    /// Whether the condition compares with another player's attribute instead of an amount.
    ComparePlayers(bool),
    Chat,
    // the effect page
    EffectType,
    EffectPlayer(TriggerPlayer),
    EffectChoice(usize),
    EffectTarget(usize),
    EffectCheck(usize),
    EffectRadio(usize),
    EffectAmount,
    EffectText(EffectText),
    /// The military group's objects: the available ones, then the added ones.
    Military(usize),
    Slider(TriggerSlider),
    // the object page
    ObjectMode(ObjectMode),
    ObjectUnits,
    ObjectNumber(ObjectNumber),
    ObjectPlayer(ObjectPlayer),
    ObjectCategory(ObjectCategory),
    ObjectReference(ObjectReference),
    ObjectChoice(ObjectChoice),
    ObjectFilter(ObjectFilter),
    ObjectFlag(ObjectFlag),
    // the area page
    AreaMode,
}

/// How a detail control in the trigger editor's lower section looks.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum DetailControlKind {
    Label,
    RedLabel,
    RightLabel,
    Edit,
    Combo,
    Check,
    Filter(FilterState),
    Radio,
    Button,
    Slider,
    List,
}

/// One visible control of the active trigger page (exact 1024x768 design geometry).
#[derive(Clone, Debug, PartialEq)]
pub struct DetailControl {
    pub field: TriggerField,
    pub kind: DetailControlKind,
    /// `[left, top, right, bottom]` in 1024x768 design coordinates.
    pub rect: [f32; 4],
    pub text: String,
    pub checked: bool,
    pub centered: bool,
    pub lines: Vec<String>,
    pub selected: Option<usize>,
    /// A slider's thumb (the toolkit's thumb rectangle: left, top, right, bottom).
    pub thumb: Option<[i32; 4]>,
}

impl DetailControl {
    pub(super) fn new(field: TriggerField, kind: DetailControlKind, rect: [f32; 4], text: String) -> Self {
        Self {
            field,
            kind,
            rect,
            text,
            checked: false,
            centered: false,
            lines: Vec::new(),
            selected: None,
            thumb: None,
        }
    }

    /// A drop-down list with the picked line's text.
    pub(super) fn combo(field: TriggerField, rect: [f32; 4], lines: Vec<String>, selected: Option<usize>) -> Self {
        let text = selected.and_then(|line| lines.get(line)).cloned().unwrap_or_default();
        Self { lines, selected, ..Self::new(field, DetailControlKind::Combo, rect, text) }
    }
}
