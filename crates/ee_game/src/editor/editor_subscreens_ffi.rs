//! Shared hosts for the condition and effect pages. Reentrant calls borrow
//! each page through its parent trigger tab.
use crate::editor::editor_form::SharedEditorModel;
use crate::editor::editor_players::SeplHost;
use crate::editor::editor_subscreens::{ConditionScreen, EffectScreen};

use ee_sim::world::graphic_effects::GraphicEffects;
use std::sync::Arc;

// Retain the effect table of the editor that built the page across reentrant callbacks.
struct DetailHost<'a> {
    condition: bool,
    owner: &'static crate::sim_world::WorldCell,
    graphics: &'a GraphicEffects,
}
impl SeplHost for DetailHost<'_> {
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
            let world = &*sim_world;
            ee_sim::units::uc_rest::ScenarioUnitCatalog::snapshot(world.unit_classes()).favorites()
        }
    }

    fn target_names(&mut self, kind: ee_sim::scenario::lists::NameList, sim_world: &mut ee_sim::World) -> Vec<Vec<u8>> {
        crate::editor::editor_trigx_ffi::scenario_names(self.owner, kind, sim_world)
    }

    fn op(
        &mut self,
        op: u32,
        args: [usize; 3],
        i: &mut [i32; 4],
        f: &mut [f32; 4],
        sim_world: &mut ee_sim::World,
    ) -> i32 {
        self.trigger(op, &mut crate::editor::editor_trigx::Statement { args, ..Default::default() }, i, f, sim_world)
    }

    fn trigger(
        &mut self,
        op: u32,
        call: &mut crate::editor::editor_trigx::Statement<'_>,
        i: &mut [i32; 4],
        f: &mut [f32; 4],
        sim_world: &mut ee_sim::World,
    ) -> i32 {
        if let Some(r) = crate::editor::editor_direct::seet(self.owner, self.condition, op, call, i, sim_world) {
            return r;
        }
        if let Some(r) = crate::editor::editor_trigx_ffi::seet(self.owner, self.condition, op, call, i, f, sim_world) {
            return r;
        }
        crate::editor::editor_hosts::seet(op, call)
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
    pub(super) fn call(&self, what: u32, selection: i32, sim_world: &mut ee_sim::World) {
        self.0.call(&mut DetailHost { condition: true, graphics: &self.1, owner: self.2 }, what, selection, sim_world);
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
            EffectScreen::new(owner, &mut DetailHost { condition: false, graphics: &graphics, owner }, index, model),
            graphics,
            owner,
        )
    }
    pub(super) fn call(&self, what: u32, selection: i32, sim_world: &mut ee_sim::World) {
        self.0.call(&mut DetailHost { condition: false, graphics: &self.1, owner: self.2 }, what, selection, sim_world);
    }
}
