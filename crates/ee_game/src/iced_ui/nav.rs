//! The screen stack of the model-backed screens (docs/progress/iced-phase3-plan.md, "The pattern", step 3).
//!
//! A model-backed screen has left its toolkit form: its state is a Rust model and its form is never created, so the
//! toolkit's form stack cannot hold it. [`Nav`] holds it instead, anchored to the toolkit's stack as it was when the
//! screen was pushed (the form ids under it, bottom first):
//! - while those forms are the toolkit's whole stack, the screen is **up**, over them (the top screen, if pushed last);
//! - while more forms lie over them (the game tools' civilization builder, scenario or campaign editor), the screen
//!   is **covered**: not drawn, and back up when they close; but a form that does not cover the screen (the modal
//!   dialog's box: [`covers`]) leaves it **drawn** under it, as the toolkit kept a form under the box visible;
//! - once they are no longer the bottom of the toolkit's stack (a form under the screen closed), the screen is
//!   **gone**.
//!
//! The stack keeps no toolkit pointer: only form ids. It is the mailbox's, written by the UI thread (the screen
//! events' push and pop, [`crate::iced_ui::nav_push`]) and read by its pump and the fixture's poll.

use std::collections::BTreeMap;

use super::{
    ScreenId, FORM_CAMPAIGN, FORM_CIV_BUILDER, FORM_CIV_CHOICE, FORM_CIV_LOAD, FORM_CIV_NAME, FORM_CIV_SAVE,
    FORM_GAME_TOOLS, FORM_MAIN_MENU, FORM_MODAL_DIALOG, FORM_RANDOM_MAP, FORM_SINGLE_PLAYER,
};

/// One model-backed screen on the stack: the screen, the toolkit's form ids under it when it was pushed, and its
/// model.
#[derive(Clone, Debug, PartialEq, Eq)]
pub(crate) struct NavEntry {
    pub(crate) screen: ScreenId,
    pub(crate) under: Vec<u32>,
    pub(crate) model: Model,
}

/// What a model-backed screen keeps that its form's controls kept, read and written by its logic through its host
/// (`screens::menus_ffi::Form` without a form): its edit boxes' texts, by control (the single player screen's player
/// name, control 8). It lives and dies with the screen's entry.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub(crate) struct Model {
    edits: BTreeMap<u32, Vec<u8>>,
}

impl Model {
    /// Edit box `control`'s text (empty when it was never set, as a new edit box's).
    pub(crate) fn edit_text(&self, control: u32) -> Vec<u8> {
        self.edits.get(&control).cloned().unwrap_or_default()
    }

    pub(crate) fn set_edit_text(&mut self, control: u32, text: &[u8]) {
        self.edits.insert(control, text.to_vec());
    }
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
        FORM_MAIN_MENU => Some(ScreenId::MainMenu),
        FORM_GAME_TOOLS => Some(ScreenId::GameTools),
        FORM_SINGLE_PLAYER => Some(ScreenId::SinglePlayer),
        FORM_CAMPAIGN => Some(ScreenId::Campaign),
        FORM_CIV_CHOICE => Some(ScreenId::CivChoice),
        FORM_RANDOM_MAP => Some(ScreenId::RandomMap),
        FORM_CIV_BUILDER => Some(ScreenId::CivBuilder),
        FORM_CIV_NAME => Some(ScreenId::CivName),
        FORM_CIV_SAVE => Some(ScreenId::CivSave),
        FORM_CIV_LOAD => Some(ScreenId::CivLoad),
        _ => None,
    }
}

/// The screen event of a model-backed screen's toolkit control `control` (its form's control index: the fixture's
/// `click`, EE-SIM's), if the control has one.
pub(crate) fn control_event(screen: ScreenId, control: u32) -> Option<u32> {
    match screen {
        ScreenId::MainMenu => super::main_menu::control_event(control),
        ScreenId::GameTools => super::game_tools::control_event(control),
        ScreenId::SinglePlayer => super::single_player::control_event(control),
        ScreenId::Campaign => super::campaign::control_event(control),
        _ => None,
    }
}

/// The first toolkit control of a model-backed screen whose event is `event` (the fixture's `clickevent`, EE-SIM's
/// control search).
pub(crate) fn event_control(screen: ScreenId, event: u32) -> Option<u32> {
    (0..MAX_CONTROLS).find(|&c| control_event(screen, c) == Some(event))
}

/// More controls than a model-backed screen's form had.
const MAX_CONTROLS: u32 = 64;

/// Whether toolkit form `form`, stacked over a model-backed screen, covers it (the toolkit's full-screen forms); the
/// modal dialog's box and the dialog forms (`dbuiforms.csv` rows whose offsets lie inside the screen: the civilization
/// builder's dialogs 15..17, chat 18, the debug sound screen 22, diplomacy 27, the in-game options 28, the chat log
/// 29, the custom campaign 34, the account and server forms 36..38, the test form 2) do not: the screen stays drawn
/// under them, as the toolkit kept a form under them visible.
pub(crate) const fn covers(form: u32) -> bool {
    !matches!(form, FORM_MODAL_DIALOG | 2 | 15..=18 | 22 | 27..=29 | 34 | 36..=38)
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
        self.entries.push(NavEntry { screen, under: toolkit.to_vec(), model: Model::default() });
    }

    /// The screens up over `toolkit`, bottom first (none while a toolkit form covers them).
    pub(crate) fn up(&self, toolkit: &[u32]) -> Vec<ScreenId> {
        self.entries.iter().filter(|e| e.under == toolkit).map(|e| e.screen).collect()
    }

    /// The screen drawn with `toolkit` stacked, with its depth (how many of the toolkit's forms lie under it): the
    /// last one pushed of those up and those under forms that do not cover them ([`covers`]); the model-backed screens
    /// are full-screen, so the last covers the ones pushed before it (the main menu under the game tools).
    pub(crate) fn drawn(&self, toolkit: &[u32]) -> Vec<(ScreenId, usize)> {
        self.entries
            .iter()
            .filter(|e| toolkit.starts_with(&e.under) && toolkit[e.under.len()..].iter().all(|&f| !covers(f)))
            .map(|e| (e.screen, e.under.len()))
            .next_back()
            .into_iter()
            .collect()
    }

    /// The model of the screen pushed last (whose logic runs: the top screen's, or its open's at its push).
    pub(crate) fn model_mut(&mut self) -> Option<&mut Model> {
        self.entries.last_mut().map(|e| &mut e.model)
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

/// The screens to draw, bottom first: the toolkit's iced screens (`toolkit`: each with its form and its index in the
/// toolkit's stack) with the model-backed screens drawn (`drawn`, with their depths: [`Nav::drawn`]) at their places,
/// each under the toolkit's forms stacked over it (`none`: the form of a model-backed screen, which has none).
pub(crate) fn merge<T: Copy>(
    toolkit: &[(ScreenId, T, usize)],
    drawn: &[(ScreenId, usize)],
    none: T,
) -> Vec<(ScreenId, T)> {
    let mut out = Vec::with_capacity(toolkit.len() + drawn.len());
    let mut pending = drawn.iter().peekable();
    for &(screen, form, index) in toolkit {
        while let Some(&&(nav, _)) = pending.peek().filter(|(_, depth)| *depth <= index) {
            out.push((nav, none));
            pending.next();
        }
        out.push((screen, form));
    }
    out.extend(pending.map(|&(nav, _)| (nav, none)));
    out
}

#[cfg(test)]
#[path = "nav_tests.rs"]
mod tests;
