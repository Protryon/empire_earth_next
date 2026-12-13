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
            fn op(&mut self, op: u32, p: [usize; 3], i: &mut [i32; 4], f: &mut [f32; 4]) -> i32 {
                // SAFETY: the host's arguments for the op (scenario records and buffers)
                if let Some(r) = unsafe { crate::screens::editor_direct::seet($cond, op, p, i, f) } {
                    return r;
                }
                // the statement sequences composed in Rust (editor_trigx.rs)
                if let Some(r) = crate::screens::editor_trigx_ffi::seet($cond, op, p, i, f) {
                    return r;
                }
                crate::screens::editor_hosts::seet(op, p, i)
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
