//! The scenario editor's effect types whole in Rust (`EESETSEffectType` and every `EESETSET*` class, once
//! `EESETSETAI.cpp`, `EESETSETGame.cpp`, `EESETSETLogObject.cpp`, `EESETSETMaintainObject.cpp`, `EESETSETMedia.cpp`,
//! `EESETSETMSDCameraScrollChange.cpp`, `EESETSETObject.cpp`, `EESETSETPlayer.cpp`, `EESETSETSAAAttributeChange.cpp`,
//! `EESETSETSetObjectStance.cpp`): what each effect type and action shows on the effect screen's shared controls
//! (`EESETSEffectControls`), stores into the effect, loads from it and names it.
//!
//! The editor draft retains positions, alignment and text for all thirteen captions.
//! Host calls still provide scenario resources and the underlying effect records.
//! A host call can come back into the types (a combo box's event changes the action, the effect combo boxes rename
//! the effect): the types are used through `&self`, with selections and ID lists read before each
//! host call.

// the entry's `c_ulong`/`c_long` fields are 32 bits on Windows and 64 elsewhere: the casts are needed there
#![allow(clippy::unnecessary_cast)]

use std::sync::Mutex;

pub(crate) use ee_render::gestate::TextAlignment;
use ee_sim::scenario::fields::EeScenarioEffectFields;
use ee_sim::scenario::kinds::EffectKind;

pub(crate) use crate::editor::editor_tscreen::sliders::Role as SliderRole;

pub(crate) use crate::editor::editor_tscreen::EffectText;

pub use ee_sim::ids::ScenarioElementId;
use ee_sim::scenario::lists::ScenarioElementKind;

pub(crate) use crate::editor::editor_records::{Edit, RecordText};
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ListEdit {
    Sort,
    MoveDown(u32),
    MoveUp(u32),
    Delete(u32),
    Duplicate(u32),
    New,
}

/// Resources and records used by the condition and effect pages.
pub trait DetailHost {
    /// Sorted technologies on first show, titles for the retained IDs thereafter.
    fn technologies(&mut self, _kept: &[i32], _sim_world: &mut ee_sim::World) -> Vec<(i32, Vec<u8>)> {
        Vec::new()
    }

    fn scenario_graphics(&mut self) -> Vec<(u32, u32)> {
        Vec::new()
    }

    /// Selectable unit classes in the order shown by the AI effect editor.
    fn scenario_unit_types(&mut self, _sim_world: &ee_sim::World) -> Vec<ee_sim::units::uc_rest::ScenarioUnitType> {
        Vec::new()
    }

    /// Owned labels for a trigger or effect selector, in scenario order.
    fn target_names(
        &mut self,
        _kind: ee_sim::scenario::lists::NameList,
        _sim_world: &mut ee_sim::World,
    ) -> Vec<Vec<u8>> {
        Vec::new()
    }

    fn string(&mut self, id: u32) -> Vec<u8>;
    fn format_number(&mut self, id: u32, n: i32) -> Vec<u8> {
        use crate::gamecpp::scenario_text::{c_printf, PrintArg};
        let mut format = self.string(id);
        format.truncate(4500);
        let mut label =
            c_printf(format.split(|&b| b == 0).next().unwrap_or_default(), &[PrintArg::Number(i64::from(n))]);
        label.truncate(511);
        label
    }
    fn entry(&mut self, _index: u32, _world: &ee_sim::World) -> Option<ScenarioElementId> {
        None
    }
    fn edit_list(&mut self, edit: ListEdit, world: &mut ee_sim::World);
    fn target_name(&mut self, _kind: ScenarioElementKind, _index: u32, _world: &ee_sim::World) -> Option<Vec<u8>> {
        None
    }
    fn player_count(&mut self) -> i32 {
        0
    }
    fn calamities(&mut self, _world: &ee_sim::World) -> Vec<(u32, u32)> {
        Vec::new()
    }
    fn behavior_count(&self) -> usize {
        ee_data::tables::EE_DATA_CP_BEHAVIORS
    }
    fn behavior(&self, index: usize) -> ee_data::tables::EeDataCpBehavior {
        crate::gamecpp::database::data().cp_behavior(index)
    }
    fn unit_name(&mut self, _unit: i32, _world: &ee_sim::World) -> u32 {
        0
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum FavoriteDomain {
    Air,
    Sea,
    Land,
}

impl FavoriteDomain {
    pub(crate) fn of(domains: u8) -> Self {
        use ee_sim::unit_ids::EEUnitMovementFlag;
        if domains & EEUnitMovementFlag::kMovementAir as u8 != 0 {
            Self::Air
        } else if domains & EEUnitMovementFlag::kMovementSea as u8 != 0 {
            Self::Sea
        } else {
            Self::Land
        }
    }
}

/// Lifecycle events shared by the condition and effect forms.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum DetailEvent {
    ChangeAction,
    Store,
    Hide,
    Load,
    Show,
    UpdateName,
}

// ---- shared values

#[derive(Clone, Copy)]
pub(crate) enum LayoutItem {
    Caption,
    Slider,
}
pub(crate) use LayoutItem::{Caption, Slider};

/// The scenario combo boxes' kinds (`kSETriggerScreenTrigger`, `Object`, `Area`).
pub(crate) const MODE_TRIGGER: i32 = 0;
pub(crate) const MODE_OBJECT: i32 = 3;
pub(crate) const MODE_AREA: i32 = 4;

pub(crate) use ee_sim::scenario::lists::NameList;

/// The screen events (`EE_SCREENS_SE_*`) and the editor events (`kSEE*`) the types make.
pub(crate) use crate::editor::editor_effects_ids::*;

// ---- the generic host

/// One call's context: the host, the entry (None for a control-only slot) and its numbers
/// (`F`: an effect's `EeScenarioEffectFields`, a condition's `EeScenarioConditionFields`).
pub struct Fx<'a, H: DetailHost + ?Sized, F = EeScenarioEffectFields> {
    pub(crate) model: crate::editor::editor_form::SharedEditorModel,
    pub h: &'a mut H,
    pub entry: Option<ScenarioElementId>,
    pub fields: F,
}

impl<H: DetailHost + ?Sized, F> Fx<'_, H, F> {
    pub(crate) fn edit_text(&self, field: EffectText) -> std::sync::Arc<[u8]> {
        self.model.lock().trigger_draft.effect_text[field as usize].text.clone()
    }

    pub(crate) fn set_edit_text(&self, field: EffectText, text: &[u8]) {
        self.model.lock().trigger_draft.effect_text[field as usize].text = text.into();
    }

    pub(crate) fn show_text(&self, field: EffectText, x: f32, y: f32, width: i32) {
        let (x, y) = (x as i32, y as i32);
        let height = if field == EffectText::Line { 20 } else { 80 };
        let edit = &mut self.model.lock().trigger_draft.effect_text[field as usize];
        edit.rect = [x, y, x + width - 1, y + height - 1];
        edit.text = Default::default();
        edit.visible = true;
    }

    pub(crate) fn hide_text(&self, field: EffectText) {
        self.model.lock().trigger_draft.effect_text[field as usize].visible = false;
    }

    pub(crate) fn amount(&self) -> crate::editor::editor_tscreen::EffectAmount {
        self.model.lock().trigger_draft.effect_amount.clone()
    }

    pub(crate) fn set_amount(&self, value: i32) {
        self.model.lock().trigger_draft.effect_amount.text = value.to_string().into();
    }

    pub(crate) fn show_amount(&self, x: f32, y: f32) {
        let field = &mut self.model.lock().trigger_draft.effect_amount;
        field.origin = [x as i32, y as i32];
        field.visible = true;
    }

    pub(crate) fn hide_amount(&self) {
        self.model.lock().trigger_draft.effect_amount.visible = false;
    }

    // Captions and sliders share positioning in the effect layouts.
    pub(crate) fn display(&self, item: LayoutItem, k: u32, shown: bool) {
        let draft = &mut self.model.lock().trigger_draft;
        match item {
            Caption => draft.effect_captions[k as usize].visible = shown,
            Slider => draft.effect_sliders[k as usize].visible = shown,
        }
    }
    pub(crate) fn show(&self, item: LayoutItem, k: u32) {
        self.display(item, k, true);
    }
    pub(crate) fn hide(&self, item: LayoutItem, k: u32) {
        self.display(item, k, false);
    }
    pub(crate) fn rect(&self, item: LayoutItem, k: u32) -> [f32; 4] {
        let draft = &self.model.lock().trigger_draft;
        match item {
            Caption => draft.effect_captions[k as usize].rect,
            Slider => draft.effect_sliders[k as usize].track.rect,
        }
        .map(|v| v as f32)
    }
    pub(crate) fn left(&self, item: LayoutItem, k: u32) -> f32 {
        self.rect(item, k)[0]
    }
    pub(crate) fn right(&self, item: LayoutItem, k: u32) -> f32 {
        self.rect(item, k)[2]
    }
    pub(crate) fn bottom(&self, item: LayoutItem, k: u32) -> f32 {
        self.rect(item, k)[3]
    }
    pub(crate) fn set_rect(&self, item: LayoutItem, k: u32, x: f32, y: f32, w: f32, h: f32) {
        let draft = &mut self.model.lock().trigger_draft;
        match item {
            Caption => draft.effect_captions[k as usize].rect = [x, y, x + w, y + h].map(|v| v as i32),
            Slider => draft.effect_sliders[k as usize].resize(x, y, w, h),
        }
    }
    pub(crate) fn locate(&self, item: LayoutItem, k: u32, x: f32, y: f32) {
        let draft = &mut self.model.lock().trigger_draft;
        match item {
            Caption => {
                let rect = &mut draft.effect_captions[k as usize].rect;
                let [left, top, right, bottom] = *rect;
                let (x, y) = (x as i32, y as i32);
                *rect = [x, y, x + right - left, y + bottom - top];
            }
            Slider => draft.effect_sliders[k as usize].locate(x, y),
        }
    }
    pub(crate) fn align(&self, k: u32, align: TextAlignment) {
        self.model.lock().trigger_draft.effect_captions[k as usize].alignment = Some(align);
    }
    pub(crate) fn text_id(&mut self, k: u32, id: u32, sim_world: &mut ee_sim::World) {
        let title = self.string(id, sim_world);
        self.text(k, &title);
    }
    pub(crate) fn text(&self, k: u32, text: &[u8]) {
        self.model.lock().trigger_draft.effect_captions[k as usize].text = text.into();
    }
    pub(crate) fn number(&self, k: u32, n: i32) {
        self.text(k, n.to_string().as_bytes());
    }
    pub(crate) fn text_int(&mut self, k: u32) -> i32 {
        crate::hud::hud_direct::atoi(&self.model.lock().trigger_draft.effect_captions[k as usize].text)
    }
    pub(crate) fn radio_checked(&self, k: usize) -> bool {
        self.model.lock().trigger_draft.effect_radios[k].checked
    }
    pub(crate) fn radio_edge(&self, k: usize, edge: usize) -> f32 {
        self.model.lock().trigger_draft.effect_radios[k].bounds[edge] as f32
    }
    pub(crate) fn hide_radio(&self, k: usize) {
        let field = &mut self.model.lock().trigger_draft.effect_radios[k];
        field.visible = false;
        field.action = RadioAction::None;
    }
    pub(crate) fn bind_pair(&self, k: usize, action: RadioAction) {
        for radio in &mut self.model.lock().trigger_draft.effect_radios[k..k + 2] {
            radio.action = action;
        }
    }
    pub(crate) fn choose_radio(&mut self, k: usize, sim_world: &mut ee_sim::World) {
        let Some(radio) = self.model.lock().trigger_draft.effect_radios.get(k).copied() else { return };
        if !radio.visible || radio.checked {
            return;
        }
        self.check(k as u32);
        let first = k.is_multiple_of(2);
        match radio.action {
            RadioAction::None => {}
            RadioAction::Message => {
                self.model.lock().trigger_draft.effect_text[EffectText::Line as usize].visible = !first;
                if first {
                    self.hide(Caption, 3)
                } else {
                    self.show(Caption, 3)
                }
            }
            RadioAction::Place => {
                self.fill_place(3, 2, first, sim_world);
                self.select_choice(2, 0);
            }
            RadioAction::Scenario => {
                self.fill_scenario(3, 1, first, sim_world);
                self.select_target(1, 0);
            }
            RadioAction::Camera => {
                let pair = (k / 2) as u32;
                self.fill_area_object(3 + pair, 1 + pair, first, sim_world);
            }
        }
    }
    pub(crate) fn effect_check(&self, index: usize) -> bool {
        self.model.lock().trigger_draft.effect_checks[index].checked
    }

    pub(crate) fn set_checked(&self, index: usize, on: bool) {
        self.model.lock().trigger_draft.effect_checks[index].checked = on;
    }

    pub(crate) fn show_check(&self, index: usize, label: Option<u32>, x: f32, y: f32, width: i32) {
        let field = &mut self.model.lock().trigger_draft.effect_checks[index];
        let (x, y) = (x as i32, y as i32);
        field.bounds = Some([x, y, x + width - 1, y + 19]);
        field.label = label;
    }

    pub(crate) fn hide_check(&self, index: usize) {
        self.model.lock().trigger_draft.effect_checks[index].bounds = None;
    }

    pub(crate) fn check(&mut self, k: u32) {
        let radios = &mut self.model.lock().trigger_draft.effect_radios;
        radios[k as usize].checked = true;
        radios[(k ^ 1) as usize].checked = false;
    }
    pub(crate) fn slider(&self, k: u32) -> i32 {
        self.model.lock().trigger_draft.effect_sliders[k as usize].track.value
    }
    pub(crate) fn set_slider(&mut self, k: u32, value: i32, sim_world: &mut ee_sim::World) {
        let previous = self.slider(k);
        self.model.lock().trigger_draft.effect_sliders[k as usize].track.set(value);
        if self.slider(k) != previous {
            self.fire_range(k, sim_world);
        }
    }
    pub(crate) fn range(&mut self, k: u32, lo: i32, hi: i32, sim_world: &mut ee_sim::World) {
        let previous = self.slider(k);
        self.model.lock().trigger_draft.effect_sliders[k as usize].range(lo, hi);
        if previous != self.slider(k) {
            self.fire_range(k, sim_world);
        }
    }
    pub(crate) fn set_role(&self, k: u32, role: SliderRole) {
        self.model.lock().trigger_draft.effect_sliders[k as usize].role = role;
    }
    pub(crate) fn fire_range(&mut self, k: u32, sim_world: &mut ee_sim::World) {
        let slider = self.model.lock().trigger_draft.effect_sliders[k as usize];
        if let Some((label, text)) = slider.caption(|id| self.string(id, sim_world)) {
            self.text(label, &text);
        }
    }
    pub(crate) fn show_choice(&self, k: u32, origin: [f32; 2], width: i32, lines: Vec<Vec<u8>>) {
        let [x, y] = origin.map(|v| v as i32);
        // ChangeWidth used the requested width and the combo's 18-unit text height.
        self.model.lock().trigger_draft.effect_choices[k as usize] = crate::editor::editor_tscreen::EffectChoice {
            lines: lines.into(),
            selected: None,
            bounds: Some([x, y, x + width, y + 18]),
        };
    }
    pub(crate) fn show_choice_ids(
        &mut self,
        k: u32,
        origin: [f32; 2],
        width: i32,
        ids: std::ops::RangeInclusive<u32>,
        sim_world: &mut ee_sim::World,
    ) {
        let lines = ids.map(|id| self.string(id, sim_world)).collect();
        self.show_choice(k, origin, width, lines);
    }
    pub(crate) fn hide_choice(&self, k: u32) {
        self.model.lock().trigger_draft.effect_choices[k as usize].bounds = None;
    }
    pub(crate) fn choice(&self, k: u32) -> crate::editor::editor_tscreen::EffectChoice {
        self.model.lock().trigger_draft.effect_choices[k as usize].clone()
    }
    pub(crate) fn choice_rect(&self, k: u32) -> [f32; 4] {
        self.choice(k).bounds.unwrap_or_default().map(|v| v as f32)
    }
    pub(crate) fn select_choice(&self, k: u32, line: u32) {
        self.model.lock().trigger_draft.effect_choices[k as usize].select(line);
    }
    pub(crate) fn player(&self, k: usize) -> u32 {
        self.model.lock().trigger_draft.effect_players[k].player()
    }
    pub(crate) fn set_player(&self, k: usize, p: u32) {
        self.model.lock().trigger_draft.effect_players[k].set_player(p);
    }
    pub(crate) fn player_flags(&self, k: usize, flags: u32) {
        let picker = &mut self.model.lock().trigger_draft.effect_players[k];
        picker.flags = flags;
        picker.line = None;
    }
    pub(crate) fn locate_player(&self, k: usize, x: f32, y: f32) {
        self.model.lock().trigger_draft.effect_players[k].origin = [x as i32, y as i32];
    }
    pub(crate) fn display_player(&self, k: usize, visible: bool) {
        self.model.lock().trigger_draft.effect_players[k].visible = visible;
    }
    pub(crate) fn player_rect(&self, k: usize) -> [f32; 4] {
        self.model.lock().trigger_draft.effect_players[k].rect()
    }
    pub(crate) fn target(&self, k: u32) -> crate::editor::editor_tscreen::EffectChoice {
        self.model.lock().trigger_draft.effect_targets.choices[k as usize].clone()
    }
    pub(crate) fn target_rect(&self, k: u32) -> [f32; 4] {
        self.target(k).bounds.unwrap_or_default().map(|v| v as f32)
    }
    pub(crate) fn show_target(
        &mut self,
        k: u32,
        origin: [f32; 2],
        width: i32,
        source: Option<(i32, NameList)>,
        sim_world: &mut ee_sim::World,
    ) {
        let [x, y] = origin.map(|v| v as i32);
        let lines = source.map_or_else(Vec::new, |(_, kind)| self.names(kind, sim_world));
        let targets = &mut self.model.lock().trigger_draft.effect_targets;
        if let Some((mode, _)) = source {
            targets.pages[k as usize] = mode as u32;
        }
        targets.choices[k as usize] = crate::editor::editor_tscreen::EffectChoice {
            lines: lines.into(),
            selected: None,
            bounds: Some([x, y, x + width, y + 18]),
        };
    }
    pub(crate) fn hide_target(&self, k: u32) {
        self.model.lock().trigger_draft.effect_targets.choices[k as usize].bounds = None;
    }
    pub(crate) fn select_target(&self, k: u32, line: u32) {
        self.model.lock().trigger_draft.effect_targets.choices[k as usize].select(line);
    }
    pub(crate) fn fill_area_object(&mut self, label: u32, scen: u32, areas: bool, sim_world: &mut ee_sim::World) {
        self.fill_scenario(label, scen, areas, sim_world);
        self.select_target(scen, 0);
    }
    pub(crate) fn fill_scenario(&mut self, label: u32, scen: u32, areas: bool, sim_world: &mut ee_sim::World) {
        let (title, mode, kind) = if areas {
            (IDS_AREA, MODE_AREA, NameList::Areas)
        } else {
            (IDS_TRIGGER_SCREEN_TAB_OBJECT, MODE_OBJECT, NameList::Objects)
        };
        self.text_id(label, title, sim_world);
        let names = self.names(kind, sim_world);
        let targets = &mut self.model.lock().trigger_draft.effect_targets;
        targets.pages[scen as usize] = mode as u32;
        let field = &mut targets.choices[scen as usize];
        field.lines = names.into();
        field.selected = None;
    }
    /// `FillPlaceComboBox(areas, mLabels[label], mComboBoxes[combo])`.
    pub(crate) fn fill_place(&mut self, label: u32, combo: u32, areas: bool, sim_world: &mut ee_sim::World) {
        let (title, kind) =
            if areas { (IDS_AREA, NameList::Areas) } else { (IDS_TRIGGER_SCREEN_TAB_OBJECT, NameList::Objects) };
        self.text_id(label, title, sim_world);
        let names = self.names(kind, sim_world);
        let field = &mut self.model.lock().trigger_draft.effect_choices[combo as usize];
        field.lines = names.into();
        field.selected = None;
    }
    // -- texts and the world

    pub(crate) fn string(&mut self, id: u32, _world: &mut ee_sim::World) -> Vec<u8> {
        self.h.string(id)
    }
    pub(crate) fn format_number(&mut self, id: u32, n: i32, _world: &mut ee_sim::World) -> Vec<u8> {
        self.h.format_number(id, n)
    }
    pub(crate) fn set_name_box(&self, text: &[u8]) {
        self.model.lock().trigger_draft.set(false, text);
    }
    pub(crate) fn name_box(&self) -> std::sync::Arc<[u8]> {
        self.model.lock().trigger_draft.name.clone()
    }
    pub(crate) fn record_text(&self, field: RecordText, world: &ee_sim::World) -> Vec<u8> {
        self.entry
            .and_then(|id| field.value(world.scenario().element(id)?))
            .map(|value| value.bytes_vec())
            .unwrap_or_default()
    }
    pub(crate) fn set_record_text(&self, field: RecordText, text: &[u8], world: &mut ee_sim::World) {
        if let Some(id) = self.entry {
            let _ = Edit::Text(field, text).apply(world.scenario_mut(), id);
        }
    }
    pub(crate) fn objects(&self, world: &ee_sim::World) -> Vec<u32> {
        self.entry
            .and_then(|id| world.scenario().element(id)?.as_effect())
            .map(|e| e.mObjects.items.to_vec())
            .unwrap_or_default()
    }
    pub(crate) fn set_objects(&self, objects: &[u32], world: &mut ee_sim::World) {
        if let Some(id) = self.entry {
            let _ = Edit::Objects(objects).apply(world.scenario_mut(), id);
        }
    }
    pub(crate) fn names(&mut self, kind: NameList, sim_world: &mut ee_sim::World) -> Vec<Vec<u8>> {
        self.h.target_names(kind, sim_world)
    }
    pub(crate) fn object_name(&mut self, index: u32, world: &ee_sim::World) -> Option<Vec<u8>> {
        self.h.target_name(ScenarioElementKind::Objects, index, world)
    }
    pub(crate) fn trigger_name(&mut self, index: u32, world: &ee_sim::World) -> Option<Vec<u8>> {
        self.h.target_name(ScenarioElementKind::Triggers, index, world)
    }
    /// The graphic effects listed for scenarios: (id, name string).
    pub(crate) fn graphic_effects(&mut self) -> Vec<(u32, u32)> {
        self.h.scenario_graphics()
    }
    /// The page retains its original IDs and refreshes just the labels on subsequent shows.
    pub(crate) fn technology_lines(&mut self, ids: &ChoiceIds, sim_world: &mut ee_sim::World) -> Vec<Vec<u8>> {
        let kept = ids.snapshot();
        let rows = self.h.technologies(&kept, sim_world);
        if kept.is_empty() {
            ids.replace(rows.iter().map(|row| row.0).collect());
        }
        rows.into_iter().map(|row| row.1).collect()
    }
}

/// A yellow label of the effect screen: `mLabels[k]` at (x, y), w by h, the string `id`, shown.
#[allow(clippy::too_many_arguments)]
pub(crate) fn label<H: DetailHost + ?Sized, F>(
    c: &mut Fx<H, F>,
    k: u32,
    id: u32,
    x: f32,
    y: f32,
    w: f32,
    h: f32,
    sim_world: &mut ee_sim::World,
) {
    c.set_rect(Caption, k, x, y, w, h);
    c.text_id(k, id, sim_world);
    c.show(Caption, k);
}

pub(crate) use crate::editor::editor_tscreen::RadioAction;

/// A radio button of the effect screen at (x, y): its text, yellow, located, shown.
pub(crate) fn radio<H: DetailHost + ?Sized, F>(c: &mut Fx<H, F>, k: u32, id: u32, x: f32, y: f32) {
    let (x, y) = (x as i32, y as i32);
    let field = &mut c.model.lock().trigger_draft.effect_radios[k as usize];
    field.visible = true;
    field.label = id;
    field.bounds = [x, y, x + 124, y + 19];
}

/// The first word of a string (up to its first space when that is past the start), as the types' default names.
pub(crate) fn first_word(text: &[u8]) -> &[u8] {
    match text.iter().position(|&b| b == b' ') {
        Some(p) if p > 0 => &text[..p],
        _ => text,
    }
}

/// Whether the effect still has a default `<...>` name.
pub(crate) fn default_named<H: DetailHost + ?Sized>(c: &mut Fx<H>, sim_world: &mut ee_sim::World) -> bool {
    c.record_text(RecordText::EffectName, sim_world).first() == Some(&b'<')
}

/// The new name into the effect and the trigger tab's name box.
pub(crate) fn rename<H: DetailHost + ?Sized>(c: &mut Fx<H>, name: &[u8], sim_world: &mut ee_sim::World) {
    c.set_record_text(RecordText::EffectName, name, sim_world);
    c.set_name_box(name);
}

/// `"<" + first word of the action's string + ">"` (the media, game and AI types' names); an unknown action gives no
/// name.
pub(crate) fn rename_by_action<H: DetailHost + ?Sized>(c: &mut Fx<H>, id: Option<u32>, sim_world: &mut ee_sim::World) {
    let Some(id) = id else { return };
    if default_named(c, sim_world) {
        let s = c.string(id, sim_world);
        let mut name = b"<".to_vec();
        name.extend_from_slice(first_word(&s));
        name.push(b'>');
        rename(c, &name, sim_world);
    }
}

/// A player's name as the triggers write it: the string of players 0..=6, else the player format of `p - 6`.
pub(crate) fn player_name<H: DetailHost + ?Sized, F>(
    c: &mut Fx<H, F>,
    p: u32,
    sim_world: &mut ee_sim::World,
) -> Vec<u8> {
    if p <= 6 {
        c.string(p + IDS_TRIGGER_PLAYER_FIRST, sim_world)
    } else {
        c.format_number(IDS_TRIGGER_PLAYER, p.wrapping_sub(6) as i32, sim_world)
    }
}

// ---- the effect types

/// The kind a page shows now: none for a number that no version of the game knew, which shows no fields and stays
/// in the entry.
#[derive(Debug)]
pub struct Shown<K>(Mutex<Option<K>>);

impl<K: Copy + Default> Default for Shown<K> {
    fn default() -> Self {
        Self::new(K::default())
    }
}

impl<K: Copy> Shown<K> {
    pub fn new(kind: K) -> Self {
        Self(Mutex::new(Some(kind)))
    }

    pub fn get(&self) -> Option<K> {
        *self.0.lock().unwrap()
    }

    pub fn set(&self, kind: Option<K>) {
        *self.0.lock().unwrap() = kind;
    }
}

/// Every effect type (`EESETSEffect::mTypes`): no effect, object, player, trigger, media, game, AI.
#[derive(Debug, Default)]
pub struct EffectTypes {
    pub(crate) model: crate::editor::editor_form::SharedEditorModel,
    pub object: crate::editor::editor_effects_object::ObjectTypes,
    pub player: crate::editor::editor_effects_player::PlayerTypes,
    pub media: crate::editor::editor_effects_more::MediaTypes,
    pub game: crate::editor::editor_effects_more::GameTypes,
    pub ai: crate::editor::editor_effects_more::AiTypes,
}

impl EffectTypes {
    pub fn new<H: DetailHost + ?Sized>(c: &mut Fx<H>) -> EffectTypes {
        EffectTypes { model: c.model.clone(), ..Default::default() }
    }

    /// Deliver the event to the selected effect type.
    pub fn call<H: DetailHost + ?Sized>(
        &self,
        c: &mut Fx<H>,
        ty: Option<EffectKind>,
        slot: DetailEvent,
        sim_world: &mut ee_sim::World,
    ) {
        match ty {
            Some(EffectKind::Object) => self.object.call(c, slot, sim_world),
            Some(EffectKind::Player) => self.player.call(c, slot, sim_world),
            Some(EffectKind::Trigger) => trigger(c, slot, sim_world),
            Some(EffectKind::Media) => self.media.call(c, slot, sim_world),
            Some(EffectKind::Game) => self.game.call(c, slot, sim_world),
            Some(EffectKind::Computer) => self.ai.call(c, slot, sim_world),
            // The editor model hides the built-in entry controls.
            Some(EffectKind::None) | None => {}
        }
    }
}

/// `EESETSETTrigger`: a trigger switched to a state.
fn trigger<H: DetailHost + ?Sized>(c: &mut Fx<H>, slot: DetailEvent, sim_world: &mut ee_sim::World) {
    match slot {
        DetailEvent::ChangeAction => {
            trigger(c, DetailEvent::Store, sim_world);
            trigger(c, DetailEvent::UpdateName, sim_world);
            let name = c.name_box();
            c.set_record_text(RecordText::EffectName, &name, sim_world);
        }
        DetailEvent::Store => {
            if let Some(s) = c.target(0).selected {
                c.fields.mTrigger = s as u32;
            }
            if let Some(s) = c.choice(5).selected {
                c.fields.mTriggerState = s as u32;
            }
        }
        DetailEvent::Hide => {
            c.hide(Caption, 2);
            c.hide(Caption, 0);
            c.hide_target(0);
            c.hide(Caption, 1);
            c.hide_choice(5);
        }
        DetailEvent::Load => {
            let (t, s) = (c.fields.mTrigger, c.fields.mTriggerState);
            c.select_target(0, t as u32);
            c.select_choice(5, s as u32);
        }
        DetailEvent::Show => {
            label(c, 2, IDS_TRIGGER_EFFECT, 4.0, 616.0, 206.0, 20.0, sim_world);
            label(c, 0, IDS_TRIGGER_SCREEN_TAB_TRIGGER, 10.0, 641.0, 200.0, 20.0, sim_world);
            c.show_target(0, [10.0, 666.0], 200, Some((MODE_TRIGGER, NameList::Triggers)), sim_world);
            let x = c.right(Caption, 0) + 10.0;
            label(c, 1, IDS_STATE, x, 641.0, 200.0, 20.0, sim_world);
            c.show_choice_ids(5, [x, 666.0], 200, IDS_TRIGGER_SWITCH_STATE_FIRST..=IDS_NOT_FIRED, sim_world);
        }
        DetailEvent::UpdateName if default_named(c, sim_world) => {
            let t = c.fields.mTrigger;
            let name = match c.trigger_name(t as u32, sim_world) {
                Some(n) => n,
                None => c.string(IDS_NONE, sim_world),
            };
            // the original reads an unset selection when there is none: no state word then
            let state = match c.choice(5).selected {
                Some(s) => c.string(s.wrapping_add(IDS_TRIGGER_SWITCH_STATE_FIRST), sim_world),
                None => Vec::new(),
            };
            let mut text = b"<".to_vec();
            text.extend_from_slice(&name);
            text.push(b' ');
            text.extend_from_slice(&state);
            text.push(b'>');
            rename(c, &text, sim_world);
        }
        _ => {}
    }
}

/// The family's title (`mLabels[0]` at (4, 616), `title_w` wide), its "Action" label and the action combo box
/// (10, 666) filled with the strings `first..=last`.
pub(crate) fn show_actions<H: DetailHost + ?Sized>(
    c: &mut Fx<H>,
    title: u32,
    title_w: f32,
    first: u32,
    last: u32,
    sim_world: &mut ee_sim::World,
) {
    label(c, 0, title, 4.0, 616.0, title_w, 20.0, sim_world);
    label(c, 1, IDS_ACTION, 10.0, 641.0, 200.0, 20.0, sim_world);
    c.show_choice_ids(0, [10.0, 666.0], 200, first..=last, sim_world);
}

/// The combo row to scenario identifier mapping. Return copies so that a host
/// callback can rebuild a list even while a caller is using its previous value.
#[derive(Debug, Default)]
pub struct ChoiceIds(Mutex<Vec<i32>>);
impl ChoiceIds {
    fn ids(&self) -> std::sync::MutexGuard<'_, Vec<i32>> {
        self.0.lock().unwrap_or_else(|e| e.into_inner())
    }
    pub(crate) fn get(&self, row: usize) -> Option<i32> {
        self.ids().get(row).copied()
    }
    pub(crate) fn position(&self, id: i32) -> Option<usize> {
        self.ids().iter().position(|&value| value == id)
    }
    pub(crate) fn clear(&self) {
        self.ids().clear();
    }
    pub(crate) fn push(&self, id: i32) {
        self.ids().push(id);
    }
    pub(crate) fn replace(&self, ids: Vec<i32>) {
        *self.ids() = ids;
    }
    pub(crate) fn snapshot(&self) -> Vec<i32> {
        self.ids().clone()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_choice_snapshot_survives_reentrant_repopulation() {
        let choices = ChoiceIds::default();
        choices.replace(vec![7, 5, 5]);
        let visible = choices.snapshot();
        assert_eq!(choices.position(5), Some(1));
        for id in visible.iter().copied() {
            choices.replace(vec![id]);
        }
        assert_eq!(visible, [7, 5, 5]);
        assert_eq!(choices.get(0), Some(5));
        assert_eq!(choices.get(1), None);
    }

    #[test]
    fn first_word_stops_at_a_space_past_the_start() {
        assert_eq!(first_word(b"Kill Object"), b"Kill");
        assert_eq!(first_word(b"Remove"), b"Remove");
        assert_eq!(first_word(b" lead"), b" lead");
        assert_eq!(first_word(b""), b"");
    }

    /// The private string ids equal the language table's (`ee_base::string_ids`).
    #[test]
    fn string_ids_match_the_header() {
        let ids = include_str!("editor_effects_ids.rs");
        let mut checked = 0;
        for line in ids.lines() {
            let Some(rest) = line.strip_prefix("pub(crate) const ") else { continue };
            let (name, value) = rest.split_once(": u32 = ").unwrap();
            let value = value.trim_end_matches(';');
            let want =
                ee_base::string_ids::by_name(name).unwrap_or_else(|| panic!("{name} not in the table")).to_string();
            assert_eq!(want, value, "{name}");
            checked += 1;
        }
        assert!(checked > 100);
    }
}
