//! Scenario Editor **Triggers, Conditions, Effects & Actions** Sub-Dialogs (`EESETriggerScreen`, `EESETSTrigger`,
//! `EESETSCondition`, `EESETSEffect`, `EESETSObject`, `EESETSArea`) in iced (`docs/progress/iced-migration-plan.md`,
//! Phase 2.5).
//!
//! - Top bar with the five trigger sub-screen tabs (`Trigger`, `Condition`, `Effect`, `Object`, `Area`), debug-ID
//!   toggle, `Back` to main editor, and `Hide UI`.
//! - Docked bottom workbench (`y = 44%..100%` of the 1024 x 768 design, matching `EESETriggerScreen`'s lower panel)
//!   leaving the upper 3D viewport (`y = 4.4%..44%`) completely transparent in [`EditorTriggersScreen::hit_rects`] so
//!   map unit selection (`EESETSObject`) and area rectangle dragging (`EESETSArea`) pass straight through to the 3D
//!   canvas.
//! - Reuses `ee_iced` editor widgets (`TreeView`, [`PropertyGrid`], [`PaletteList`]) and chrome (`SkinnedPanel`,
//!   [`FlatButton`], [`ProbeWrap`]).
//! - Pure safe Rust: reads through [`EditorTriggersHost`] and dispatches through
//!   `editor::scenario_editor_ffi` / safe toolkit control ops (never `with_world_mut`).

mod controls;
mod fields;
mod kinds;
mod panes;
mod previews;
mod skin;
mod snapshot;
mod update;

use crate::editor::editor_form::MINIMAP_SIZE;
use crate::editor::editor_groups::EditorPage;
use ee_base::string_ids;
use ee_iced::{
    toggle_tree_node, EditorWidgetSkin, Element, FlatButton, FlatButtonSkin, PaletteItem, PaletteList, ProbeWrap,
    PropertyChange, PropertyGrid, PropertyRow, PropertyValue, TreeNode, UiRenderer,
};
use ee_sim::scenario::kinds::{ConditionKind, EffectKind, Join};
use ee_sim::scenario::trigger_members::TriggerList;
use iced_core::{alignment, Background, Border, Color, ContentFit, Length, Point, Rectangle, Size};
use iced_widget::{button, column, container, image, row, scrollable, text, Space, Stack};

use super::editor_subscreens::{self, help::HelpPopup, slider::EditorSliderInput};
use super::hud::{is_point_in_rects, MinimapSnapshot};
use super::scenario_editor::{self, EditorChromeAssets, ToolbarAction, ToolbarCommand, RECT_BOTTOM_PANEL};
use super::theme::{self, DESIGN};
use crate::editor::editor_area::{AreaMode, TriggerArea};
use crate::editor::editor_object::{
    FilterState, ObjectCategory, ObjectChoice, ObjectFields, ObjectFilter, ObjectFlag, ObjectMode, ObjectNumber,
    ObjectPlayer, ObjectReference,
};
use crate::editor::editor_subscreens::{TriggerTypes, TypeChoice, CONDITION_CHOICES, EFFECT_CHOICES};
use crate::editor::editor_trigger::{
    ClauseEdit, ClauseRow, StatementAction, StepTo, TriggerFlag, TriggerOptions, TriggerRows, TriggerStatement,
};
use crate::editor::editor_tscreen::EffectText;
use crate::editor::editor_tscreen::TriggerPlayer;
use crate::editor::editor_tsubs::TriggerSubScreen;
use crate::editor::scenario_editor::ScenarioEvent;

use fields::{
    append_clauses, append_object_fields, append_object_labels, append_statement, append_trigger_options,
    object_combo_key, player_labels, read_area_props, read_object_props, read_trigger_conditions, read_trigger_effects,
    read_trigger_props,
};
use kinds::{condition_probe_key, effect_probe_key, menu_line};
pub use kinds::{
    DetailControl, DetailControlKind, EntryToolbarOp, LogicalOp, TriggerConditionClause, TriggerEffectClause,
    TriggerField, TriggerSlider,
};
use previews::{read_condition_preview, read_effect_props};
use skin::{parchment_box_style, parchment_btn_skin, parchment_editor_skin, section_heading};
use snapshot::tr;
pub use snapshot::Snapshot;

const IDS_FILTER: u32 = 33176;

// Fractional layout rectangles (1024 x 768 design).
// Leaves `y = 0..447` completely transparent so the user can see the 3D map, click units, and drag areas.
pub const RECT_UPPER_PANEL: [f32; 4] = [0.0, 447.0 / 768.0, 1.0, 606.0 / 768.0];
pub const RECT_WORKBENCH: [f32; 4] = [0.0, 447.0 / 768.0, 1.0, 1.0];
pub const RECT_HIDE_UI_CHECKBOX: [f32; 4] = scenario_editor::RECT_HIDE_UI_CHECKBOX;

impl TriggerSubScreen {
    pub const fn probe_key(self) -> &'static str {
        match self {
            TriggerSubScreen::Triggers => "et_tab_triggers",
            TriggerSubScreen::Conditions => "et_tab_conditions",
            TriggerSubScreen::Effects => "et_tab_effects",
            TriggerSubScreen::Objects => "et_tab_objects",
            TriggerSubScreen::Areas => "et_tab_areas",
        }
    }

    pub const fn string_id(self) -> u32 {
        match self {
            TriggerSubScreen::Triggers => string_ids::IDS_TRIGGER_SCREEN_TAB_TRIGGER,
            TriggerSubScreen::Conditions => string_ids::IDS_CONDITION,
            TriggerSubScreen::Effects => string_ids::IDS_EFFECT,
            TriggerSubScreen::Objects => string_ids::IDS_TRIGGER_SCREEN_TAB_OBJECT,
            TriggerSubScreen::Areas => string_ids::IDS_AREA,
        }
    }
}

/// Read-only host interface for populating an [`EditorTriggersScreen`] [`Snapshot`] without `with_world_mut`.
pub trait EditorTriggersHost {
    fn string(&mut self, id: u32) -> String;
    fn load_status(&mut self) -> String;
    fn ui_hidden(&mut self) -> bool;
    fn toolbar(&mut self) -> crate::editor::editor_tscreen::TriggerToolbar {
        crate::editor::editor_tscreen::TriggerToolbar::default()
    }
    fn trigger_rows(&mut self) -> TriggerRows {
        Default::default()
    }
    fn trigger_statement(&mut self) -> Option<TriggerStatement> {
        None
    }
    fn trigger_types(&mut self) -> TriggerTypes {
        TriggerTypes::default()
    }
    fn object_fields(&mut self) -> ObjectFields {
        Default::default()
    }
    fn object_mode(&mut self) -> Option<ObjectMode> {
        None
    }
    fn trigger_options(&mut self) -> TriggerOptions {
        TriggerOptions::default()
    }
    fn trigger_draft(&mut self) -> crate::editor::editor_tscreen::TriggerDraft {
        Default::default()
    }
    fn trigger_entries(&mut self) -> crate::editor::editor_tscreen::TriggerEntries {
        crate::editor::editor_tscreen::TriggerEntries::default()
    }
    fn area_state(&mut self) -> TriggerArea {
        TriggerArea::default()
    }
    fn active_sub(&mut self) -> Option<TriggerSubScreen> {
        None
    }
    fn minimap(&mut self, _rect_w: f32, _rect_h: f32) -> MinimapSnapshot {
        MinimapSnapshot::default()
    }
    /// The editor form's help label as the toolkit shows it (none while hidden).
    fn help_popup(&mut self) -> Option<HelpPopup> {
        None
    }
}

/// GPU/CPU visual assets for [`EditorTriggersScreen`].
#[derive(Clone, Debug)]
pub struct Assets {
    pub chrome: EditorChromeAssets,
}

impl Assets {
    /// Loads `scenpart.png`, `se buttons.png`, and `uicontrols.png`.
    pub fn load() -> Result<Self, String> {
        Ok(Self { chrome: EditorChromeAssets::load()? })
    }
}

/// Actions dispatched from [`EditorTriggersScreen::update`] to the UI thread (strictly via `scenario_editor_ffi` and
/// safe toolkit control ops, never `with_world_mut`).
#[derive(Clone, Debug, PartialEq)]
pub enum Action {
    Minimap(scenario_editor::EditorMinimapInput),
    EditClause(ClauseEdit),
    JumpToEntry(TriggerSubScreen, u32),
    Statement(StatementAction),
    SetTriggerFlag(TriggerFlag, bool),
    SetTriggerDuration(String),
    ChooseEntry(u32),
    ShowTab(TriggerSubScreen),
    SetObjectMode(ObjectMode),
    SelectObjectUnit(u32),
    SelectTriggerType(TypeChoice),
    SetObjectNumber(ObjectNumber, String),
    SetConditionChat(String),
    SetConditionNumber(usize, String),
    SetEffectText(EffectText, String),
    SetEffectAmount(String),
    SetEffectCheck(usize, bool),
    CompareConditionPlayer(bool),
    SetConditionCheck(usize, bool),
    SetConditionTrigger(usize),
    SetEffectChoice(usize, usize),
    SetEffectPlayer(TriggerPlayer, u32),
    SetConditionPlayer(TriggerPlayer, u32),
    SetConditionChoice(usize, usize),
    SetObjectFlag(ObjectFlag, bool),
    SetObjectChoice(ObjectChoice, u32),
    SetObjectPlayer(ObjectPlayer, u32),
    SetObjectReference(ObjectReference, u32),
    CycleObjectFilter(ObjectFilter),
    CommitObjectCounts,
    SetAreaMode(AreaMode),
    ScenarioEvent(ScenarioEvent),
    ChooseEffectRadio(usize),
    SetObjectCategory(ObjectCategory, usize),
    SetEffectTarget(usize, usize),
    Toolbar(ToolbarCommand),
    SetTriggerName(String),
    SetTriggerDescription(String),
    MoveMilitaryObject {
        side: usize,
        line: usize,
    },
    /// Drag the condition or effect slider thumb to the design point.
    SliderDragTo {
        slider: TriggerSlider,
        x: i32,
        y: i32,
    },
    /// Page toward the design point where the track click ended.
    SliderReleaseAt {
        slider: TriggerSlider,
        x: i32,
        y: i32,
    },
    /// The toolkit form's mouse location set to the design point (`UIForm::UpdateMouseLocation`).
    PointerAt {
        x: i32,
        y: i32,
    },
}

/// Messages produced by the Trigger / Condition / Effect / Action sub-dialog widgets.
#[derive(Clone, Debug, PartialEq)]
pub enum Message {
    RevealTextRow {
        field: TriggerField,
        row: usize,
        visible: usize,
    },
    Minimap(scenario_editor::EditorMinimapInput),
    JumpToEntry(TriggerSubScreen, u32),
    SelectSubScreen(TriggerSubScreen),
    SwitchFormTab(EditorPage),
    BackToEditor,
    ToggleHideUi,
    EntryToolbar(EntryToolbarOp),
    TreeSelect(u32),
    TreeToggle(u32),
    PropertyChanged(PropertyChange),
    // Trigger statement builder
    ToggleConditionNot(usize),
    CycleConditionOperator(usize),
    RemoveConditionClause(usize),
    StepConditions(isize),
    CycleEffectOperator(usize),
    RemoveEffectClause(usize),
    StepEffects(isize),
    // Condition sub-dialog
    SelectConditionType(ConditionKind),
    // Effect & Action sub-dialog
    SelectEffectType(EffectKind),
    SelectAction(u32),
    ActionCategory(Option<String>),
    ActionFilter(String),
    // Object sub-dialog
    SetObjectSelectOnMap(bool),
    CommitObjectCounts,
    SelectMapUnit(usize),
    // Area sub-dialog
    SetAreaMode(AreaMode),
    CenterCameraOnArea,
    // Interactive parchment combo boxes & live detail controls
    ToggleCombo(TriggerField),
    SelectDetailCombo(TriggerField, usize),
    ClickDetailControl(TriggerField),
    /// A toolbar button (the editor form's own: the same call as on the other tabs).
    Toolbar(ToolbarAction),
    /// An edit box's new text: the entry's name or description, or a detail control's edit box.
    CommitConditionChat,
    EditText(TriggerField, String),
    /// A detail list's line clicked.
    SelectDetailListLine(TriggerField, usize),
    SliderDrag {
        slider: TriggerSlider,
        x: i32,
        y: i32,
    },
    SliderRelease {
        slider: TriggerSlider,
        x: i32,
        y: i32,
    },
    /// The pointer moved to the design point (`x`, `y`): the toolkit form's mouse location, for its controls'
    /// mouse-over and its help label (`UIForm::UpdateMouseLocation`).
    PointerMoved {
        x: i32,
        y: i32,
    },
}

/// Converts a fractional `[left, top, right, bottom]` rectangle into logical pixels at `size`.
pub fn scale_rect(r: [f32; 4], size: Size) -> Rectangle {
    Rectangle {
        x: r[0] * size.width,
        y: r[1] * size.height,
        width: (r[2] - r[0]).max(0.0) * size.width,
        height: (r[3] - r[1]).max(0.0) * size.height,
    }
}

/// Returns `true` if `point` lies inside any visible trigger-editor chrome rectangle (and NOT in the transparent 3D
/// viewport).
pub fn is_point_over_triggers_ui(point: Point, rects: &[Rectangle]) -> bool {
    is_point_in_rects(point, rects)
}

fn place_rect<'a, M: 'a, R: UiRenderer + 'a>(
    rect: Rectangle,
    content: impl Into<Element<'a, M, R>>,
) -> Element<'a, M, R> {
    theme::place(content, rect.x, rect.y, Length::Fixed(rect.width), Length::Fixed(rect.height))
}

/// The iced Scenario Editor Triggers, Conditions, Effects & Actions sub-dialog screen.
pub struct EditorTriggersScreen {
    assets: Assets,
    snapshot: Snapshot,
    gpu_minimap: Option<(u64, MinimapSnapshot)>,
    action_category: Option<String>,
    action_filter: String,
    open_combo: Option<TriggerField>,
    /// The message and dialogue boxes are mutually exclusive.
    effect_top: usize,
    description_top: usize,
    /// Fonts for the help label and effect text boxes.
    fonts: super::toolkit_text::FontCache,
}

impl EditorTriggersScreen {
    pub fn new(assets: Assets, snapshot: Snapshot) -> Self {
        Self {
            assets,
            snapshot,
            gpu_minimap: None,
            action_category: None,
            action_filter: String::new(),
            open_combo: None,
            effect_top: 0,
            description_top: 0,
            fonts: super::toolkit_text::FontCache::default(),
        }
    }

    pub fn gpu_minimap_revision(&self) -> u64 {
        self.gpu_minimap.as_ref().map(|(rev, _)| *rev).unwrap_or(0)
    }

    pub fn set_gpu_minimap(&mut self, revision: u64, snapshot: MinimapSnapshot) {
        self.gpu_minimap = Some((revision, snapshot));
    }

    pub fn clear_gpu_minimap(&mut self) {
        self.gpu_minimap = None;
    }

    pub fn active_minimap(&self) -> &MinimapSnapshot {
        self.gpu_minimap.as_ref().map(|(_, m)| m).unwrap_or(&self.snapshot.minimap)
    }

    pub fn snapshot(&self) -> &Snapshot {
        &self.snapshot
    }

    fn detail_mut(&mut self, field: TriggerField) -> Option<&mut DetailControl> {
        self.snapshot.detail_controls.iter_mut().find(|control| control.field == field)
    }

    /// Switches a shown check box and says what it is now.
    fn toggle_detail(&mut self, field: TriggerField) -> Option<bool> {
        let control = self.detail_mut(field)?;
        control.checked = !control.checked;
        Some(control.checked)
    }

    pub fn set_snapshot(&mut self, snapshot: Snapshot) {
        self.snapshot = snapshot;
    }

    /// Refreshes live fields from the UI thread without clobbering local filter state.
    pub fn refresh_snapshot(&mut self, snapshot: Snapshot) {
        if self.snapshot.selected_entry != snapshot.selected_entry
            || self.snapshot.selected_action != snapshot.selected_action
            || self.snapshot.active_sub != snapshot.active_sub
        {
            self.effect_top = 0;
            self.description_top = 0;
        }
        self.snapshot.active_sub = snapshot.active_sub;
        self.snapshot.tab_labels = snapshot.tab_labels;
        self.snapshot.new_label = snapshot.new_label;
        self.snapshot.duplicate_label = snapshot.duplicate_label;
        self.snapshot.delete_label = snapshot.delete_label;
        self.snapshot.name_label = snapshot.name_label;
        self.snapshot.description_label = snapshot.description_label;
        self.snapshot.no_area_selected_label = snapshot.no_area_selected_label;
        self.snapshot.statement_label = snapshot.statement_label;
        self.snapshot.if_label = snapshot.if_label;
        self.snapshot.then_label = snapshot.then_label;
        self.snapshot.not_label = snapshot.not_label;
        self.snapshot.remove_label = snapshot.remove_label;
        self.snapshot.operator_labels = snapshot.operator_labels;
        self.snapshot.condition_title = snapshot.condition_title;
        self.snapshot.condition_type_labels = snapshot.condition_type_labels;
        self.snapshot.effect_title = snapshot.effect_title;
        self.snapshot.effect_type_labels = snapshot.effect_type_labels;
        self.snapshot.object_details_label = snapshot.object_details_label;
        self.snapshot.object_mode_labels = snapshot.object_mode_labels;
        self.snapshot.area_title_label = snapshot.area_title_label;
        self.snapshot.area_mode_labels = snapshot.area_mode_labels;
        self.snapshot.area_center_label = snapshot.area_center_label;
        self.snapshot.ui_hidden = snapshot.ui_hidden;
        self.snapshot.show_debug_ids = snapshot.show_debug_ids;
        self.snapshot.alpha_sort_visible = snapshot.alpha_sort_visible;
        self.snapshot.built_in_entry = snapshot.built_in_entry;
        self.snapshot.duplicate_visible = snapshot.duplicate_visible;
        self.snapshot.delete_visible = snapshot.delete_visible;
        self.snapshot.description_visible = snapshot.description_visible;
        self.snapshot.area_no_selection_visible = snapshot.area_no_selection_visible;
        self.snapshot.entry_tree = snapshot.entry_tree;
        self.snapshot.selected_entry = snapshot.selected_entry;
        self.snapshot.has_live_entries = snapshot.has_live_entries;
        self.snapshot.entry_name = snapshot.entry_name;
        self.snapshot.entry_description = snapshot.entry_description;
        self.snapshot.detail_controls = snapshot.detail_controls;
        self.snapshot.trigger_props = snapshot.trigger_props;
        self.snapshot.trigger_conditions = snapshot.trigger_conditions;
        self.snapshot.trigger_effects = snapshot.trigger_effects;
        self.snapshot.condition_type = snapshot.condition_type;
        self.snapshot.condition_preview = snapshot.condition_preview;
        self.snapshot.effect_type = snapshot.effect_type;
        self.snapshot.action_palette = snapshot.action_palette;
        self.snapshot.selected_action = snapshot.selected_action;
        self.snapshot.effect_props = snapshot.effect_props;
        self.snapshot.effect_target_pages = snapshot.effect_target_pages;
        self.snapshot.object_select_on_map = snapshot.object_select_on_map;
        self.snapshot.object_props = snapshot.object_props;
        self.snapshot.selected_map_units = snapshot.selected_map_units;
        self.snapshot.area_mode = snapshot.area_mode;
        self.snapshot.area_props = snapshot.area_props;
        self.snapshot.status_text = snapshot.status_text;
        self.snapshot.help_popup = snapshot.help_popup;
        self.snapshot.minimap.refresh(snapshot.minimap);
    }

    /// Logical rectangles occupied by visible Trigger Editor panels (`y = 447..768`, or `y = 606..768` + minimap
    /// when the upper trigger workbench is hidden via Hide UI) so `iced_ui::offer` lets 3D map clicks pass through.
    pub fn hit_rects(&self, size: Size) -> Vec<Rectangle> {
        if self.snapshot.ui_hidden {
            vec![scale_rect(RECT_BOTTOM_PANEL, size), scenario_editor::editor_rect(scenario_editor::RECT_MINIMAP, size)]
        } else {
            vec![scale_rect(RECT_WORKBENCH, size)]
        }
    }

    /// Builds the iced element tree for the Trigger / Condition / Effect / Action sub-dialogs at `size`, matching the
    /// original double-`scenpart.png` parchment layout (`y = 448..606` + `y = 606..768`) with `y = 0..448` 100%
    /// transparent over the 3D world.
    pub fn view<'a, R: UiRenderer + 'static>(&'a self, size: Size) -> Element<'a, Message, R> {
        let sy = (size.height / DESIGN.height).max(0.5);
        // the toolkit keeps the editor's controls at their 1024-pixel places on a wide window
        let sx = scenario_editor::editor_x_scale((size.width / DESIGN.width).max(0.5), sy);
        let parchment_skin = parchment_editor_skin(sx, sy);

        if self.snapshot.ui_hidden {
            // `EditorViewport::request`: unchecking Hide UI expands the 3D viewport to `0..606`, hiding the upper trigger
            // workbench (`y = 447..606`) and trigger detail controls while keeping the bottom panel (`y = 606..768`),
            // icon strip, minimap, and unchecked Hide UI checkbox visible.
            let mut hidden_layers: Vec<Element<'a, Message, R>> = Vec::with_capacity(20);
            hidden_layers.push(scenario_editor::view_panel_tiles::<Message, R>(
                &self.assets.chrome,
                size,
                606.0,
                162.0,
            ));
            hidden_layers.extend(scenario_editor::view_editor_icon_strip::<Message, R>(
                &self.assets.chrome,
                sx,
                sy,
                EditorPage::Triggers,
                Message::SwitchFormTab,
                Message::BackToEditor,
                Message::Toolbar,
            ));
            hidden_layers.push(scenario_editor::view_editor_minimap::<Message, R>(
                size,
                self.active_minimap(),
                self.snapshot.minimap.flare.clone(),
                Message::Minimap,
            ));
            let hide_rect = scenario_editor::editor_rect(RECT_HIDE_UI_CHECKBOX, size);
            let chk = button(
                image::Image::new(self.assets.chrome.controls.checkbox.unchecked.clone())
                    .width(Length::Fill)
                    .height(Length::Fill)
                    .content_fit(ContentFit::Fill),
            )
            .padding(0)
            .width(Length::Fill)
            .height(Length::Fill)
            .style(|_, _| button::Style { background: None, border: Border::default(), ..button::Style::default() })
            .on_press(Message::ToggleHideUi);
            hidden_layers.push(place_rect(
                hide_rect,
                ProbeWrap::new("et_chk_hide_ui", self.snapshot.hide_ui_label.as_str(), chk),
            ));
            return Stack::with_children(hidden_layers).width(Length::Fill).height(Length::Fill).into();
        }

        let font = theme::sans(iced_core::font::Weight::Normal);
        let text_sz = (11.0 * sy).clamp(8.5, 15.0);
        let gold = Color::from_rgb8(255, 248, 32);
        let dark_bg = Color::from_rgba(0.0, 0.0, 0.0, 0.40);
        let sel_blue = Color::from_rgb8(0, 0, 255);
        let red = Color::from_rgb8(255, 0, 0);
        let place = |x: f32, y: f32, w: f32, h: f32, el: Element<'a, Message, R>| -> Element<'a, Message, R> {
            place_rect(Rectangle { x: x * sx, y: y * sy, width: w * sx, height: h * sy }, el)
        };

        let make_label = |caption: String, centered: bool, color: Color| -> Element<'a, Message, R> {
            let mut c = container(text(caption).font(font).size(text_sz).color(color))
                .width(Length::Fill)
                .height(Length::Fill)
                .align_y(alignment::Vertical::Center)
                .style(move |_| container::Style {
                    background: Some(Background::Color(dark_bg)),
                    border: Border::default(),
                    ..container::Style::default()
                });
            if centered {
                c = c.align_x(alignment::Horizontal::Center);
            } else {
                c = c.padding([0.0, 3.0 * sx]);
            }
            c.into()
        };

        let make_edit = |caption: String, top_align: bool| -> Element<'a, Message, R> {
            let mut c = container(text(caption).font(font).size(text_sz).color(gold))
                .width(Length::Fill)
                .height(Length::Fill)
                .padding([1.0 * sy, 3.0 * sx])
                .style(move |_| container::Style {
                    background: Some(Background::Color(dark_bg)),
                    border: Border::default(),
                    ..container::Style::default()
                });
            if !top_align {
                c = c.align_y(alignment::Vertical::Center);
            }
            theme::bevel_frame(c.into(), 2.0, true)
        };

        let arrow = &self.assets.chrome.controls.combo.arrow;
        let make_combo = |value: String, field: TriggerField, probe_key: &'static str| -> Element<'a, Message, R> {
            let text_box = container(text(value.clone()).font(font).size(text_sz).color(gold))
                .width(Length::Fill)
                .height(Length::Fill)
                .align_y(alignment::Vertical::Center)
                .padding([0.0, 3.0 * sx])
                .style(move |_| container::Style {
                    background: Some(Background::Color(dark_bg)),
                    border: Border::default(),
                    ..container::Style::default()
                });
            let inner = row![
                container(theme::bevel_frame(text_box.into(), 2.0, true)).width(Length::Fill).height(Length::Fill),
                image::Image::new(arrow.clone())
                    .width(Length::Fixed(20.0 * sx))
                    .height(Length::Fill)
                    .content_fit(ContentFit::Fill),
            ]
            .spacing(0.0)
            .width(Length::Fill)
            .height(Length::Fill)
            .align_y(alignment::Vertical::Center);
            let btn = button(inner)
                .padding(0)
                .width(Length::Fill)
                .height(Length::Fill)
                .style(|_, _| button::Style { background: None, border: Border::default(), ..button::Style::default() })
                .on_press(Message::ToggleCombo(field));
            ProbeWrap::new(probe_key, value, btn).into()
        };

        let mut layers: Vec<Element<'_, Message, R>> = Vec::with_capacity(48);

        // 1. Upper `scenpart.png` panel (`y = 448..610`, exact 162px tile height starting at y=448 per
        //    `editor_trigx.rs:294`; the lower panel drawn next at `y = 606..768` cleanly covers rows 606..610).
        layers.push(scenario_editor::view_panel_tiles::<Message, R>(&self.assets.chrome, size, 448.0, 162.0));

        // 2. Lower `scenpart.png` panel (`y = 606..768`)
        layers.push(scenario_editor::view_panel_tiles::<Message, R>(&self.assets.chrome, size, 606.0, 162.0));

        // 3. Five trigger sub-tab buttons (`Trigger`, `Condition`, `Effect`, `Object`, `Area`) at exact
        //    `editor_trigx.rs:1482-1485` coords (`left = k * 60 + 4, y = 458..477`, 58x20, bg 0.4, raised bevel)
        for (i, sub) in TriggerSubScreen::ALL.into_iter().enumerate() {
            let tab_lbl = self.snapshot.tab_labels[i].as_str();
            let tab_content = container(text(tab_lbl).font(font).size(text_sz).color(gold))
                .width(Length::Fill)
                .height(Length::Fill)
                .align_y(alignment::Vertical::Center)
                .padding([0.0, 2.0 * sx])
                .style(move |_| container::Style {
                    background: Some(Background::Color(dark_bg)),
                    border: Border::default(),
                    ..container::Style::default()
                });
            let tab_btn = button(theme::bevel_frame(tab_content.into(), 2.0, false))
                .padding(0)
                .width(Length::Fill)
                .height(Length::Fill)
                .style(|_, _| button::Style { background: None, border: Border::default(), ..button::Style::default() })
                .on_press(Message::SelectSubScreen(sub));
            layers.push(place(
                4.0 + i as f32 * 60.0,
                458.0,
                58.0,
                20.0,
                ProbeWrap::new(sub.probe_key(), tab_lbl, tab_btn).into(),
            ));
        }

        // 4. Entry list box (`editor_tscreen.rs:158`: x = 4..304, y = 480..585, translucent 0.40 fill + blue selection)
        let entry_rows: Vec<Element<'_, Message, R>> = self
            .snapshot
            .entry_tree
            .iter()
            .map(|node| {
                let is_sel = self.snapshot.selected_entry == Some(node.id);
                let row_bg = if is_sel { Some(Background::Color(sel_blue)) } else { None };
                let row_content = container(text(&node.label).font(font).size(text_sz).color(gold))
                    .width(Length::Fill)
                    .height(Length::Fixed((12.0 * sy).clamp(10.0, 18.0)))
                    .align_y(alignment::Vertical::Center)
                    .padding([0.0, 2.0 * sx])
                    .style(move |_| container::Style { background: row_bg, ..container::Style::default() });
                button(row_content)
                    .padding(0)
                    .width(Length::Fill)
                    .style(|_, _| button::Style {
                        background: None,
                        border: Border::default(),
                        ..button::Style::default()
                    })
                    .on_press(Message::TreeSelect(node.id))
                    .into()
            })
            .collect();
        let entry_inner: Element<'_, Message, R> = if entry_rows.is_empty() {
            Space::new().width(Length::Fill).height(Length::Fill).into()
        } else {
            scrollable(column(entry_rows).spacing(0)).width(Length::Fill).height(Length::Fill).into()
        };
        let entry_box = ProbeWrap::new(
            "et_entry_tree",
            "Entries",
            theme::bevel_frame(
                container(entry_inner)
                    .width(Length::Fill)
                    .height(Length::Fill)
                    .style(move |_| container::Style {
                        background: Some(Background::Color(dark_bg)),
                        border: Border::default(),
                        ..container::Style::default()
                    })
                    .into(),
                2.0,
                true,
            ),
        );
        layers.push(place(4.0, 480.0, 300.0, 105.0, entry_box.into()));

        // Side buttons right of the entry list start at y=480 with a 20-pixel pitch.
        if self.snapshot.alpha_sort_visible {
            let sort_btn = button(
                image::Image::new(self.assets.chrome.alpha_sort.clone())
                    .width(Length::Fill)
                    .height(Length::Fill)
                    .content_fit(ContentFit::Fill),
            )
            .padding(0)
            .width(Length::Fill)
            .height(Length::Fill)
            .style(|_, _| button::Style { background: None, border: Border::default(), ..button::Style::default() })
            .on_press(Message::EntryToolbar(EntryToolbarOp::AlphaSort));
            layers.push(place(305.0, 480.0, 20.0, 20.0, ProbeWrap::new("et_btn_sort", "Sort", sort_btn).into()));
        }

        let up_btn = button(
            image::Image::new(self.assets.chrome.scroll_up_normal.clone())
                .width(Length::Fill)
                .height(Length::Fill)
                .content_fit(ContentFit::Fill),
        )
        .padding(0)
        .width(Length::Fill)
        .height(Length::Fill)
        .style(|_, _| button::Style { background: None, border: Border::default(), ..button::Style::default() })
        .on_press(Message::EntryToolbar(EntryToolbarOp::PriorityUp));
        layers.push(place(305.0, 500.0, 20.0, 20.0, ProbeWrap::new("et_btn_up", "Up", up_btn).into()));

        let down_btn = button(
            image::Image::new(self.assets.chrome.scroll_down.clone())
                .width(Length::Fill)
                .height(Length::Fill)
                .content_fit(ContentFit::Fill),
        )
        .padding(0)
        .width(Length::Fill)
        .height(Length::Fill)
        .style(|_, _| button::Style { background: None, border: Border::default(), ..button::Style::default() })
        .on_press(Message::EntryToolbar(EntryToolbarOp::PriorityDown));
        layers.push(place(305.0, 520.0, 20.0, 20.0, ProbeWrap::new("et_btn_down", "Down", down_btn).into()));

        let ids_icon = if self.snapshot.show_debug_ids {
            &self.assets.chrome.controls.checkbox.checked
        } else {
            &self.assets.chrome.controls.checkbox.unchecked
        };
        let ids_btn = button(
            image::Image::new(ids_icon.clone()).width(Length::Fill).height(Length::Fill).content_fit(ContentFit::Fill),
        )
        .padding(0)
        .width(Length::Fill)
        .height(Length::Fill)
        .style(|_, _| button::Style { background: None, border: Border::default(), ..button::Style::default() })
        .on_press(Message::EntryToolbar(EntryToolbarOp::ShowDebugIds));
        layers.push(place(305.0, 540.0, 20.0, 20.0, ProbeWrap::new("et_chk_debug_ids", "Show IDs", ids_btn).into()));

        // 5. `New`, `Duplicate`, `Delete` buttons (`editor_tscreen.rs:172-176`: x = 4 / 104 / 204, y = 586, 90x20)
        let btn_skin = parchment_btn_skin(sy, false);
        layers.push(place(
            4.0,
            586.0,
            90.0,
            20.0,
            FlatButton::new(btn_skin.clone(), "et_btn_new", self.snapshot.new_label.as_str())
                .on_press(Message::EntryToolbar(EntryToolbarOp::New))
                .into(),
        ));
        if self.snapshot.duplicate_visible {
            layers.push(place(
                104.0,
                586.0,
                90.0,
                20.0,
                FlatButton::new(btn_skin.clone(), "et_btn_duplicate", self.snapshot.duplicate_label.as_str())
                    .on_press(Message::EntryToolbar(EntryToolbarOp::Duplicate))
                    .into(),
            ));
        }
        if self.snapshot.delete_visible {
            layers.push(place(
                204.0,
                586.0,
                90.0,
                20.0,
                FlatButton::new(btn_skin.clone(), "et_btn_delete", self.snapshot.delete_label.as_str())
                    .on_press(Message::EntryToolbar(EntryToolbarOp::Delete))
                    .into(),
            ));
        }

        // 6. Selected entry chrome & detail section (only shown when entries exist & one is selected)
        let has_sel = self.snapshot.has_live_entries && self.snapshot.selected_entry.is_some();
        if has_sel {
            // 6a. `Name` label (329, 458, 250x16) + `Name` edit box (329, 480, 250x17)
            if !self.snapshot.built_in_entry {
                layers.push(place(
                    329.0,
                    458.0,
                    250.0,
                    16.0,
                    make_label(self.snapshot.name_label.clone(), false, gold),
                ));
                layers.push(place(
                    329.0,
                    480.0,
                    250.0,
                    17.0,
                    ProbeWrap::new(
                        "et_name_edit",
                        self.snapshot.entry_name.as_str(),
                        editor_subscreens::typing_layer(
                            make_edit(self.snapshot.entry_name.clone(), false),
                            self.snapshot.entry_name.as_str(),
                            text_sz,
                            17.0 * sy,
                            |text| Message::EditText(TriggerField::Name, text),
                            None,
                        ),
                    )
                    .into(),
                ));
            }

            // 6b. `Description` label (589, 458, 220x16) + multi-line box (589, 478, 200x98; 20px right scrollbar reserve)
            if self.snapshot.description_visible {
                layers.push(place(
                    589.0,
                    458.0,
                    220.0,
                    16.0,
                    make_label(self.snapshot.description_label.clone(), false, gold),
                ));
                layers.push(place(
                    589.0,
                    478.0,
                    200.0,
                    98.0,
                    ProbeWrap::new(
                        "et_desc_edit",
                        self.snapshot.entry_description.as_str(),
                        self.description_input(|visible| make_edit(visible, true)).unwrap_or_else(|| {
                            editor_subscreens::typing_layer(
                                make_edit(self.snapshot.entry_description.clone(), true),
                                self.snapshot.entry_description.as_str(),
                                text_sz,
                                98.0 * sy,
                                |text| Message::EditText(TriggerField::Description, text),
                                None,
                            )
                        }),
                    )
                    .into(),
                ));
            }

            // 6c. Sub-screen upper-middle controls (`x = 329, y = 504..600`)
            match self.snapshot.active_sub {
                TriggerSubScreen::Conditions if !self.snapshot.built_in_entry => {
                    let cur_idx = menu_line(&CONDITION_CHOICES, self.snapshot.condition_type);
                    let cur_label = self.snapshot.condition_type_labels[cur_idx.min(5)].clone();
                    layers.push(place(
                        329.0,
                        504.0,
                        200.0,
                        20.0,
                        make_label(self.snapshot.condition_title.clone(), false, gold),
                    ));
                    layers.push(place(
                        329.0,
                        527.0,
                        200.0,
                        19.0,
                        make_combo(cur_label, TriggerField::ConditionType, "et_cond_type_combo"),
                    ));
                }
                TriggerSubScreen::Effects if !self.snapshot.built_in_entry => {
                    let cur_idx = menu_line(&EFFECT_CHOICES, self.snapshot.effect_type);
                    let cur_label = self.snapshot.effect_type_labels[cur_idx.min(5)].clone();
                    layers.push(place(
                        329.0,
                        504.0,
                        200.0,
                        20.0,
                        make_label(self.snapshot.effect_title.clone(), false, gold),
                    ));
                    layers.push(place(
                        329.0,
                        527.0,
                        200.0,
                        19.0,
                        make_combo(cur_label, TriggerField::EffectType, "et_eff_type_combo"),
                    ));
                }
                TriggerSubScreen::Areas => {
                    let mode_idx = self.snapshot.area_mode as usize;
                    let mode_label = self.snapshot.area_mode_labels[mode_idx].clone();
                    layers.push(place(
                        329.0,
                        504.0,
                        250.0,
                        20.0,
                        make_combo(mode_label, TriggerField::AreaMode, "et_area_mode_combo"),
                    ));
                    if self.snapshot.area_no_selection_visible {
                        layers.push(place(
                            329.0,
                            580.0,
                            250.0,
                            20.0,
                            make_label(self.snapshot.no_area_selected_label.clone(), true, red),
                        ));
                    } else {
                        layers.push(place(
                            329.0,
                            580.0,
                            250.0,
                            20.0,
                            FlatButton::new(
                                btn_skin.clone(),
                                "et_area_center_cam",
                                self.snapshot.area_center_label.as_str(),
                            )
                            .on_press(Message::CenterCameraOnArea)
                            .into(),
                        ));
                    }
                }
                _ => {}
            }

            // 6d. Bottom detail section (`y = 606..735, x = 0..850`) from live toolkit controls or parchment fallback
            if !self.snapshot.detail_controls.is_empty() {
                self.push_live_detail_controls::<R>(&mut layers, sx, sy, font, text_sz);
            } else {
                self.push_fallback_detail_pane::<R>(&mut layers, sx, sy, &parchment_skin);
            }
        }

        // 7. Bottom-left 7 tab icons + Civ Builder + bottom-right 6 toolbar icons (`se buttons.png`)
        layers.extend(scenario_editor::view_editor_icon_strip::<Message, R>(
            &self.assets.chrome,
            sx,
            sy,
            EditorPage::Triggers,
            Message::SwitchFormTab,
            Message::BackToEditor,
            Message::Toolbar,
        ));

        // 8. Bottom-right minimap (`854.16..1024, 598.16..768`) + Hide-UI corner checkbox (`849, 718, 20x20`)
        layers.push(scenario_editor::view_editor_minimap::<Message, R>(
            size,
            self.active_minimap(),
            self.snapshot.minimap.flare.clone(),
            Message::Minimap,
        ));
        let hide_ui_icon = if self.snapshot.ui_hidden {
            &self.assets.chrome.controls.checkbox.unchecked
        } else {
            &self.assets.chrome.controls.checkbox.checked
        };
        let hide_ui_btn = button(
            image::Image::new(hide_ui_icon.clone())
                .width(Length::Fill)
                .height(Length::Fill)
                .content_fit(ContentFit::Fill),
        )
        .padding(0)
        .width(Length::Fill)
        .height(Length::Fill)
        .style(|_, _| button::Style { background: None, border: Border::default(), ..button::Style::default() })
        .on_press(Message::ToggleHideUi);
        layers.push(place_rect(
            scenario_editor::editor_rect(RECT_HIDE_UI_CHECKBOX, size),
            ProbeWrap::new("et_chk_hide_ui", self.snapshot.hide_ui_label.as_str(), hide_ui_btn),
        ));

        // 9. Active combo dropdown overlay (rendered above all panels so options are clickable)
        if let Some(open) = self.open_combo {
            self.push_open_combo_dropdown::<R>(&mut layers, open, sx, sy, font, text_sz);
        }

        // 10. The form's help label over everything (the toolkit's tool tip)
        if let Some(help) = &self.snapshot.help_popup {
            layers.push(help.view::<Message, R>(&self.fonts, (sx, sy)));
        }

        editor_subscreens::pointer_layer(
            Stack::with_children(layers).width(Length::Fill).height(Length::Fill).into(),
            (sx, sy),
            |x, y| Message::PointerMoved { x, y },
        )
    }
}

fn apply_row_change(rows: &mut [PropertyRow], change: &PropertyChange) {
    for row in rows {
        match change {
            PropertyChange::Text(id, val) if row.id == *id => row.value = PropertyValue::Text(val.clone()),
            PropertyChange::Number(id, val) if row.id == *id => {
                if let PropertyValue::Number { value, min, max, .. } = &mut row.value {
                    *value = (*val).clamp(*min, *max);
                }
            }
            PropertyChange::Toggle(id, val) if row.id == *id => row.value = PropertyValue::Toggle(*val),
            PropertyChange::Cycle(id, idx) if row.id == *id => {
                if let PropertyValue::Cycle { options, selected } = &mut row.value {
                    if !options.is_empty() {
                        *selected = (*idx).min(options.len() - 1);
                    }
                }
            }
            _ => {}
        }
    }
}

#[cfg(test)]
#[path = "editor_triggers_tests.rs"]
mod tests;
