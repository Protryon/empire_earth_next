//! The status box's live host: its unit in the world, its fields in the call's record and its controls in the HUD
//! model (or the scenario editor's own).

use ee_sim::game_ids::EEImprovementKind;
use ee_sim::ids::ClassId;
use ee_sim::World;

use crate::hud::attributes::EeScreensHudUnit;
use crate::hud::hud_direct::BoxCallHead;
use crate::hud::status_box::{
    self, ArmorValues, BarFace, BarLine, BoxBar, BoxControl, BoxText, IconCount, StatusBoxHost,
};
use crate::iced_ui::hud_model::{self as hud, BarWrite, BoxWrite, HudModel};
use crate::ui_host::game_cpp::{Cpp, Ffi};

struct Host<'a> {
    call: &'a mut BoxCallHead,
    editor: Option<&'a mut HudModel>,
}

impl Host<'_> {
    fn model<R>(&mut self, f: impl FnOnce(&mut HudModel) -> R) -> R {
        hud::with_status_model(self.editor.as_deref_mut(), f)
    }
    fn write(&mut self, control: BoxControl, write: BoxWrite) {
        self.model(|model| model.write_box(crate::iced_ui::hud::FORM_MAIN_GAME, control, write))
    }
    fn write_bar(&mut self, bar: BoxBar, write: BarWrite) {
        self.write(BoxControl::Bar(bar), BoxWrite::Bar(write));
    }
    fn set_portrait(&mut self, unit: Option<ee_sim::ids::UnitHandle>, world: &World) {
        let portrait = crate::hud::portrait_ffi::hud_portrait(unit, world);
        self.model(|m| m.portrait = portrait);
    }
    fn held_text(&self) -> String {
        String::from_utf8_lossy(self.call.text.bytes()).into_owned()
    }
}

impl StatusBoxHost for Host<'_> {
    fn view(&mut self, fill: bool, world: &World) -> EeScreensHudUnit {
        let unit = crate::ui_runtime::uit_direct::status_box_unit(self.call, world);
        let two_bars = self.editor.is_none();
        crate::hud::hud_views::status_box_view(unit, two_bars, fill, world)
    }
    fn unit_name(&mut self, refresh: bool, world: &World) -> String {
        if !refresh {
            // a new selection starts from an empty box
            self.write(BoxControl::Name, BoxWrite::Reset);
        }
        crate::hud::status_box_calls::unit_name(&mut Ffi, self.call, refresh, world);
        self.held_text()
    }
    fn civilization_name(&mut self, world: &World) -> String {
        Ffi.sb_text_civ(self.call, world);
        self.held_text()
    }
    fn armor(&mut self, kind: u32, world: &World) -> ArmorValues {
        let kind = kind.into();
        ArmorValues {
            stat: Ffi.sb_stats_armor(self.call, kind, world),
            class: Ffi.sb_class_armor(self.call, kind, world) as i32,
            stats_class: Ffi.sb_stats_class_armor(self.call, kind, world) as i32,
        }
    }
    fn unit_type(&mut self, world: &World) -> Option<ClassId> {
        Ffi.sb_complex_unit_type(self.call, world)
    }
    fn count_queued(&mut self, unit_type: ClassId, improvement: EEImprovementKind, world: &World) -> i64 {
        Ffi.sb_count_queued(self.call, unit_type, improvement, world)
    }
    fn in_cinematic(&mut self, world: &World) -> bool {
        ee_sim::world::WorldView::from_world(world).is_some_and(|w| w.in_cinematic())
    }

    fn count(&mut self, which: IconCount) -> u32 {
        self.call.count(which)
    }
    fn set_count(&mut self, which: IconCount, count: u32) {
        self.call.set_count(which, count);
    }
    fn resource_shown(&mut self) -> bool {
        self.call.fields().resource_shown
    }
    fn set_resource_shown(&mut self, shown: bool) {
        self.call.edit_fields(|fields| fields.resource_shown = shown);
    }
    fn attribute_icon(&mut self, slot: usize) -> Option<u32> {
        self.call.fields().icons[slot]
    }
    fn set_attribute_icon(&mut self, slot: usize, icon: Option<u32>) {
        self.call.edit_fields(|fields| fields.icons[slot] = icon);
    }

    fn present(&mut self, control: BoxControl) -> bool {
        let game_only = matches!(control, BoxControl::Civilization | BoxControl::Bar(BoxBar::Third | BoxBar::Fourth));
        self.editor.is_none() || !game_only
    }
    fn shown(&mut self, control: BoxControl) -> bool {
        hud::box_index(control).is_some_and(|index| self.model(|m| m.box_shown(index)))
    }
    fn show(&mut self, control: BoxControl, shown: bool) {
        self.write(control, BoxWrite::Visible(shown));
    }
    fn text_differs(&mut self, control: BoxControl, text: &str) -> bool {
        hud::box_index(control).is_some_and(|index| self.model(|m| m.label(index).unwrap_or_default() != text))
    }
    fn set_text(&mut self, control: BoxControl, text: &str) {
        if let Some(index) = hud::box_index(control) {
            self.model(|m| m.set_label(index, text.to_owned()));
        }
    }
    fn improvement(&mut self, control: BoxControl) -> Option<EEImprovementKind> {
        hud::box_index(control).and_then(|index| self.model(|m| m.box_attribute(index)))
    }
    fn set_improvement(&mut self, control: BoxControl, improvement: EEImprovementKind) {
        self.write(control, BoxWrite::Improvement(improvement));
    }
    /// The HUD does not show how often an improvement is queued.
    fn set_queued(&mut self, _: BoxControl, _: i64) {}
    fn set_cost_label(&mut self, icon: u32, label: Option<u32>) {
        self.write(BoxControl::Icon(icon), BoxWrite::CostLabel(label));
    }
    /// Only the icons have cost labels.
    fn set_cost(&mut self, control: BoxControl, text: BoxText) {
        if let BoxControl::Icon(_) = control {
            self.write(control, BoxWrite::Cost(text.to_string()));
        }
    }
    /// The HUD lays the icons out itself.
    fn set_face(&mut self, icon: u32, _: u32, cell: usize) {
        self.update_face(icon, cell);
    }
    fn update_face(&mut self, icon: u32, cell: usize) {
        for (pressed, cell) in [(false, cell), (true, cell + 1)] {
            self.write(BoxControl::Icon(icon), BoxWrite::Icon { pressed, cell });
        }
    }
    fn set_help(&mut self, bar: BoxBar, string: u32) {
        self.write(BoxControl::Bar(bar), BoxWrite::Help(string));
    }

    fn set_bar_face(&mut self, bar: BoxBar, face: BarFace) {
        self.write(BoxControl::Bar(bar), BoxWrite::BarIcon(face.cell));
        if let Some(color) = face.color {
            self.write(BoxControl::Bar(bar), BoxWrite::BarColor(color as u8));
        }
        self.set_bar_range(bar, face.max);
        self.set_bar_value(bar, face.current);
    }
    fn set_bar_range(&mut self, bar: BoxBar, max: i32) {
        self.write_bar(bar, BarWrite::Range(max));
    }
    fn set_bar_value(&mut self, bar: BoxBar, value: i32) {
        self.write_bar(bar, BarWrite::Value(value));
    }
    fn enable_bar(&mut self, bar: BoxBar, enabled: bool) {
        self.write_bar(bar, BarWrite::Enabled(enabled));
    }
    fn bar_line_differs(&mut self, bar: BoxBar, line: BarLine, text: BoxText) -> bool {
        let (index, text) = (hud::bar_index(bar), text.to_string());
        self.model(|m| m.bar_line_changed(index, line == BarLine::Bonus, text.as_bytes()))
    }
    fn set_bar_line(&mut self, bar: BoxBar, line: BarLine, text: BoxText) {
        self.write_bar(bar, BarWrite::Line { top: line == BarLine::Bonus, text: text.to_string() });
    }

    fn show_portrait(&mut self, world: &World) {
        let unit = crate::ui_runtime::uit_direct::status_box_unit(self.call, world);
        self.set_portrait(unit, world);
    }
    fn update_portrait(&mut self, world: &World) {
        self.show_portrait(world);
    }
    fn clear_portrait(&mut self, world: &World) {
        self.write(BoxControl::Portrait, BoxWrite::Reset);
        self.set_portrait(None, world);
    }
    fn show_background(&mut self, id: u32, shown: bool) {
        if self.editor.is_none() {
            hud::record_background(id, shown);
        }
    }
    fn report_too_many(&mut self, which: IconCount) {
        match which {
            IconCount::All => Ffi.sb_verify_count(),
            IconCount::Armor => Ffi.sb_verify_armor_count(),
        }
    }
}

/// A new selection (`unit`: the call's unit is set).
pub fn ee_screens_status_box_fill(call: &mut BoxCallHead, unit: bool, sim_world: &World) {
    status_box::fill(&mut Host { call, editor: None }, unit, sim_world);
}

/// The editor uses the same status box plan with just the left and middle bars.
pub(crate) fn fill_editor(call: &mut BoxCallHead, unit: bool, model: &mut HudModel, sim_world: &World) {
    status_box::fill(&mut Host { call, editor: Some(model) }, unit, sim_world);
}

pub fn ee_screens_status_box_refresh(call: &mut BoxCallHead, sim_world: &World) {
    status_box::refresh(&mut Host { call, editor: None }, sim_world);
}

pub fn ee_screens_status_box_update_queued(call: &mut BoxCallHead, sim_world: &World) {
    status_box::update_queued_counts(&mut Host { call, editor: None }, sim_world);
}

pub fn ee_screens_status_box_hide_backgrounds(call: &mut BoxCallHead) {
    status_box::hide_backgrounds(&mut Host { call, editor: None });
}
