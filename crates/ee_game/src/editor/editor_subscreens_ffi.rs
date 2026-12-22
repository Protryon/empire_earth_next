//! Shared hosts for the condition and effect pages. Reentrant calls borrow
//! each page through its parent trigger tab.
use crate::editor::editor_effects::{DetailHost, ListEdit, ScenarioElementId};
use crate::editor::editor_form::SharedEditorModel;
use crate::editor::editor_records::RecordText;
use crate::editor::editor_trigx_ffi::scenario_element;
use crate::editor::editor_tsubs::PageEvent;
use ee_sim::scenario::lists::ScenarioElementKind;

use crate::editor::editor_subscreens::{ConditionScreen, EffectScreen};

use ee_sim::world::graphic_effects::GraphicEffects;
use std::sync::Arc;

// Retain the effect table of the editor that built the page across reentrant callbacks.
struct LiveDetails<'a> {
    condition: bool,
    owner: &'static crate::sim_world::WorldCell,
    graphics: &'a GraphicEffects,
}
impl LiveDetails<'_> {
    fn kind(&self) -> ScenarioElementKind {
        if self.condition {
            ScenarioElementKind::Conditions
        } else {
            ScenarioElementKind::Effects
        }
    }
}
impl DetailHost for LiveDetails<'_> {
    fn technologies(&mut self, kept: &[i32], sim_world: &mut ee_sim::World) -> Vec<(i32, Vec<u8>)> {
        let classes = {
            let world = &*sim_world;
            ee_sim::units::uc_rest::ScenarioUnitCatalog::snapshot(world.unit_classes())
        };
        crate::editor::editor_sorted::technologies(self.owner, kept, self.condition, &classes, sim_world)
    }

    fn scenario_graphics(&mut self) -> Vec<(u32, u32)> {
        self.graphics.scenario_choices()
    }
    fn scenario_unit_types(&mut self, sim_world: &ee_sim::World) -> Vec<ee_sim::units::uc_rest::ScenarioUnitType> {
        {
            let world = sim_world;
            ee_sim::units::uc_rest::ScenarioUnitCatalog::snapshot(world.unit_classes()).favorites()
        }
    }

    fn target_names(&mut self, kind: ee_sim::scenario::lists::NameList, sim_world: &mut ee_sim::World) -> Vec<Vec<u8>> {
        crate::editor::editor_trigx_ffi::scenario_names(self.owner, kind, sim_world)
    }

    fn string(&mut self, id: u32) -> Vec<u8> {
        crate::hud::hud_direct::resource_string(i64::from(id)).unwrap_or_default().to_vec()
    }
    fn entry(&mut self, index: u32, world: &ee_sim::World) -> Option<ScenarioElementId> {
        scenario_element(self.owner, self.kind(), index, world)
    }
    fn edit_list(&mut self, edit: ListEdit, world: &mut ee_sim::World) {
        use ee_sim::scenario::lists::{delete, duplicate, move_entry, new, sort, LiveLists};
        let manager = crate::editor::editor_world::current_manager(world).expect("live manager");
        let lists = &mut LiveLists::in_world(world, manager);
        let kind = self.kind();
        match edit {
            ListEdit::Sort => {
                sort(lists, kind);
            }
            ListEdit::MoveDown(index) => {
                move_entry(lists, kind, index, false);
            }
            ListEdit::MoveUp(index) => {
                move_entry(lists, kind, index, true);
            }
            ListEdit::Delete(index) => {
                delete(lists, kind, index);
            }
            ListEdit::Duplicate(index) => {
                duplicate(lists, kind, index);
            }
            ListEdit::New => {
                new(lists, kind);
            }
        }
    }
    fn target_name(&mut self, kind: ScenarioElementKind, index: u32, world: &ee_sim::World) -> Option<Vec<u8>> {
        let id = scenario_element(self.owner, kind, index, world)?;
        let field = match kind {
            ScenarioElementKind::Objects => RecordText::ObjectName,
            ScenarioElementKind::Triggers => RecordText::TriggerName,
            _ => return None,
        };
        field.read(self.owner, id, world)
    }
    fn player_count(&mut self) -> i32 {
        crate::editor::editor_hosts::player_count()
    }
    fn unit_name(&mut self, unit: i32, world: &ee_sim::World) -> u32 {
        crate::gamecpp::records::with_class_at_in(world, unit as usize, |class| {
            class.unit_class().fields.mNameStringID as u32
        })
        .unwrap_or(0)
    }
    fn calamities(&mut self) -> Vec<(u32, u32)> {
        use crate::gamecpp::calamity_objects::{calamity_class_fields, ee_gamecpp_calamity_class_of};
        let Some(ui) = crate::ui_runtime::ui_objects::ui() else { return Vec::new() };
        let classes = &ui.session.environment.calamities;
        (0..=classes.class_count())
            .filter_map(|index| {
                let handle = ee_gamecpp_calamity_class_of(classes, index);
                if handle == 0 {
                    return None;
                }
                let class = calamity_class_fields(classes, handle as u64)?;
                Some((class.mID as u32, class.mNameID as u32))
            })
            .collect()
    }
}
pub(super) struct ConditionPage(ConditionScreen, Arc<GraphicEffects>, &'static crate::sim_world::WorldCell);
impl ConditionPage {
    pub(crate) fn new(
        index: &mut u32,
        model: SharedEditorModel,
        owner: &'static crate::sim_world::WorldCell,
        graphics: Arc<GraphicEffects>,
    ) -> Self {
        Self(ConditionScreen::new(owner, index, model), graphics, owner)
    }
    fn host(&self) -> LiveDetails<'_> {
        LiveDetails { condition: true, graphics: &self.1, owner: self.2 }
    }
    pub(super) fn event(&self, event: PageEvent, selection: u32, sim_world: &mut ee_sim::World) {
        self.0.event(&mut self.host(), event, selection, sim_world);
    }
    pub(super) fn change_type(&self, selection: u32, sim_world: &mut ee_sim::World) {
        self.0.change_type(&mut self.host(), selection, sim_world);
    }
}
pub(super) struct EffectPage(EffectScreen, Arc<GraphicEffects>, &'static crate::sim_world::WorldCell);
impl EffectPage {
    pub(crate) fn new(
        index: &mut u32,
        model: SharedEditorModel,
        owner: &'static crate::sim_world::WorldCell,
        graphics: Arc<GraphicEffects>,
    ) -> Self {
        Self(
            EffectScreen::new(owner, &mut LiveDetails { condition: false, graphics: &graphics, owner }, index, model),
            graphics,
            owner,
        )
    }
    fn host(&self) -> LiveDetails<'_> {
        LiveDetails { condition: false, graphics: &self.1, owner: self.2 }
    }
    pub(super) fn event(&self, event: PageEvent, selection: u32, sim_world: &mut ee_sim::World) {
        self.0.event(&mut self.host(), event, selection, sim_world);
    }
    pub(super) fn change_type(&self, selection: u32, sim_world: &mut ee_sim::World) {
        self.0.change_type(&mut self.host(), selection, sim_world);
    }
    pub(super) fn change_action(&self, selection: u32, sim_world: &mut ee_sim::World) {
        self.0.change_action(&mut self.host(), selection, sim_world);
    }
    pub(super) fn show_ai_attribute(&self, sim_world: &mut ee_sim::World) {
        self.0.show_ai_attribute(&mut self.host(), sim_world);
    }
    pub(super) fn choose_radio(&self, index: usize, sim_world: &mut ee_sim::World) {
        self.0.choose_radio(&mut self.host(), index, sim_world);
    }
}
