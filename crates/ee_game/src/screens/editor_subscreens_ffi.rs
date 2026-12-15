//! Shared hosts for the condition and effect pages. Reentrant calls borrow
//! each page through its parent trigger tab.
use super::editor_form::SharedEditorModel;
use crate::screens::editor_players::SeplHost;
use crate::screens::editor_subscreens::{ConditionScreen, EffectScreen};

// The two hosts share scenario operations. Only effects provide a control table.
macro_rules! host {
    ($name:ident, $cond:expr) => {
        struct $name;

        impl SeplHost for $name {
            fn technologies(&mut self, kept: &[i32]) -> Vec<(i32, Vec<u8>)> {
                super::editor_sorted::technologies(kept, $cond)
            }

            fn scenario_graphics(&mut self) -> Vec<(u32, u32)> {
                crate::sim_world::shared().graphic_effects.scenario_choices()
            }
            fn scenario_unit_types(&mut self) -> Vec<ee_sim::units::uc_rest::ScenarioUnitType> {
                ee_sim::units::uc_rest::ScenarioUnitCatalog::snapshot().favorites()
            }

            fn target_names(&mut self, kind: ee_sim::scenario::lists::NameList) -> Vec<Vec<u8>> {
                super::editor_trigx_ffi::scenario_names(kind)
            }

            fn op(&mut self, op: u32, args: [usize; 3], i: &mut [i32; 4], f: &mut [f32; 4]) -> i32 {
                self.trigger(op, &mut crate::screens::editor_trigx::Statement { args, ..Default::default() }, i, f)
            }

            fn trigger(
                &mut self,
                op: u32,
                call: &mut crate::screens::editor_trigx::Statement<'_>,
                i: &mut [i32; 4],
                f: &mut [f32; 4],
            ) -> i32 {
                if let Some(r) = crate::screens::editor_direct::seet($cond, op, call, i) {
                    return r;
                }
                if let Some(r) = crate::screens::editor_trigx_ffi::seet($cond, op, call, i, f) {
                    return r;
                }
                crate::screens::editor_hosts::seet(op, call)
            }
        }
    };
}

host!(Sect, true);
host!(Seet, false);

pub(super) struct ConditionPage(ConditionScreen);
impl ConditionPage {
    pub(super) fn new(index: &mut u32, model: SharedEditorModel) -> Self {
        Self(ConditionScreen::new(index, model))
    }
    pub(super) fn call(&self, what: u32, selection: i32) {
        self.0.call(&mut Sect, what, selection);
    }
}
pub(super) struct EffectPage(EffectScreen);
impl EffectPage {
    pub(super) fn new(index: &mut u32, model: SharedEditorModel) -> Self {
        Self(EffectScreen::new(&mut Seet, index, model))
    }
    pub(super) fn call(&self, what: u32, selection: i32) {
        self.0.call(&mut Seet, what, selection);
    }
}
