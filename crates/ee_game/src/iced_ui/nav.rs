//! The screen stack of the model-backed screens (docs/progress/iced-phase3-plan.md, "The pattern", step 3).
//!
//! A model-backed screen has left its toolkit form: its state is a Rust model and its form is never created, so the
//! toolkit's form stack cannot hold it. [`Nav`] holds it instead, anchored to the toolkit's stack as it was when the
//! screen was pushed (the form ids under it, bottom first):
//! - while those forms are the toolkit's whole stack, the screen is **up**, over them (the top screen, if pushed last);
//! - while more forms lie over them (the game tools' civilization builder, scenario or campaign editor), the screen
//!   is **covered**: not drawn, and back up when they close;
//! - once they are no longer the bottom of the toolkit's stack (a form under the screen closed), the screen is
//!   **gone**.
//!
//! The stack keeps no toolkit pointer: only form ids. It is the mailbox's, written by the UI thread (the screen
//! events' push and pop, [`crate::iced_ui::nav_push`]) and read by its pump and the fixture's poll.

use super::{
    ScreenId, FORM_CIV_BUILDER, FORM_CIV_CHOICE, FORM_CIV_LOAD, FORM_CIV_NAME, FORM_CIV_SAVE, FORM_GAME_TOOLS,
    FORM_RANDOM_MAP,
};

/// One model-backed screen on the stack: the screen, and the toolkit's form ids under it when it was pushed.
#[derive(Clone, Debug, PartialEq, Eq)]
pub(crate) struct NavEntry {
    pub(crate) screen: ScreenId,
    pub(crate) under: Vec<u32>,
}

/// The model-backed screens up or covered, in push order.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub(crate) struct Nav {
    entries: Vec<NavEntry>,
}

/// The model-backed screen of toolkit form id `form`: its form is never created, and pushing it pushes the screen
/// here.
pub(crate) const fn model_backed(form: u32) -> Option<ScreenId> {
    match form {
        FORM_GAME_TOOLS => Some(ScreenId::GameTools),
        FORM_CIV_CHOICE => Some(ScreenId::CivChoice),
        FORM_RANDOM_MAP => Some(ScreenId::RandomMap),
        FORM_CIV_BUILDER => Some(ScreenId::CivBuilder),
        FORM_CIV_NAME => Some(ScreenId::CivName),
        FORM_CIV_SAVE => Some(ScreenId::CivSave),
        FORM_CIV_LOAD => Some(ScreenId::CivLoad),
        _ => None,
    }
}

impl Nav {
    /// Forgets the screens whose forms under them are no longer the bottom of `toolkit` (the toolkit's stacked form
    /// ids, bottom first): a form under them closed, and they closed with it.
    pub(crate) fn prune(&mut self, toolkit: &[u32]) {
        self.entries.retain(|e| toolkit.starts_with(&e.under));
    }

    /// `screen` pushed over the toolkit's stack `toolkit` (and over the screens up on it).
    pub(crate) fn push(&mut self, screen: ScreenId, toolkit: &[u32]) {
        self.prune(toolkit);
        self.entries.push(NavEntry { screen, under: toolkit.to_vec() });
    }

    /// The screens up over `toolkit`, bottom first (none while a toolkit form covers them).
    pub(crate) fn up(&self, toolkit: &[u32]) -> Vec<ScreenId> {
        self.entries.iter().filter(|e| e.under == toolkit).map(|e| e.screen).collect()
    }

    /// The top screen of all, when it is a model-backed one.
    pub(crate) fn top(&self, toolkit: &[u32]) -> Option<ScreenId> {
        self.up(toolkit).last().copied()
    }

    /// A pop: the top screen of all closes when it is a model-backed one (its screen); else `None`, and the toolkit
    /// pops its own top form.
    pub(crate) fn pop(&mut self, toolkit: &[u32]) -> Option<ScreenId> {
        self.prune(toolkit);
        let at = self.entries.iter().rposition(|e| e.under == toolkit)?;
        Some(self.entries.remove(at).screen)
    }

    /// The whole stack as form ids, bottom first: the toolkit's forms with each model-backed screen's form id at the
    /// depth it was pushed (the fixture's `stack` line, as the toolkit's stack read when the screen was a form).
    pub(crate) fn merged(&self, toolkit: &[u32]) -> Vec<u32> {
        let live: Vec<&NavEntry> = self.entries.iter().filter(|e| toolkit.starts_with(&e.under)).collect();
        let mut out = Vec::with_capacity(toolkit.len() + live.len());
        for depth in 0..=toolkit.len() {
            out.extend(live.iter().filter(|e| e.under.len() == depth).filter_map(|e| e.screen.toolkit_form()));
            if let Some(&id) = toolkit.get(depth) {
                out.push(id);
            }
        }
        out
    }
}

#[cfg(test)]
#[path = "nav_tests.rs"]
mod tests;
