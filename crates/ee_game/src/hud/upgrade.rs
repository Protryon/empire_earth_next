//! Improvement purchases, refunds and help for the current selection.
//! Iced owns pointer capture and refreshes help on the next HUD snapshot.

#[cfg(not(any(test, target_os = "emscripten")))]
pub(crate) use crate::hud::upgrade_ffi::dispatch_hud;
#[cfg(not(test))]
pub(crate) use crate::hud::upgrade_ffi::{hud_available, hud_help};

use ee_sim::game_ids::EEImprovementKind;
use ee_sim::ids::UnitHandle;

pub(super) const NO_TECHNOLOGY_NODE: &str = "No Technology Node Associated With This Object";

#[derive(Clone, Copy)]
pub(super) struct Unit(pub(super) UnitHandle);

#[derive(Clone, Copy)]
pub(super) enum Change {
    Buy,
    Refund,
}

pub(super) trait UpgradeHost {
    /// None: the control only shows its help.
    fn attribute(&mut self) -> Option<EEImprovementKind>;
    fn selection(&mut self) -> Option<Unit>;
    fn has_selection(&mut self) -> bool;
    fn help_unit(&mut self) -> Option<Unit>;
    fn allowed(&mut self) -> bool;
    fn can_buy(&mut self, unit: Unit) -> bool;
    fn maxed(&mut self, unit: Unit) -> bool;
    fn step(&mut self, unit: Unit) -> f32;
    fn level(&mut self, unit: Unit) -> i32;
    fn name(&mut self, unit: Unit);
    fn gain(&mut self, unit: Unit, level: i32);
    fn cost(&mut self, unit: Unit, level: i32);
    fn at_maximum(&mut self);
    fn disallowed(&mut self);
    fn play_feedback(&mut self, accepted: bool);
    fn apply(&mut self, unit: Unit, change: Change);
    fn has_reason(&mut self) -> bool;
    fn interval(&mut self) -> u32;
    fn last_message(&mut self) -> u32;
    fn now(&mut self) -> u32;
    fn post_reason(&mut self);
    fn remember_message(&mut self, now: u32);

    // The legacy control also served the editor. Its traces exercise this branch.
    fn editor(&mut self) -> bool {
        false
    }
    fn editor_unit(&mut self) -> Option<Unit> {
        None
    }
    fn can_raise(&mut self, _unit: Unit) -> bool {
        false
    }
    fn base_help(&mut self) {}
    fn refresh_help(&mut self) {}
}

fn can_upgrade(h: &mut impl UpgradeHost) -> Option<Unit> {
    if h.editor() {
        let unit = h.editor_unit()?;
        return h.can_raise(unit).then_some(unit);
    }
    let unit = h.selection()?;
    (h.allowed() && h.can_buy(unit)).then_some(unit)
}

pub(super) fn disabled(h: &mut impl UpgradeHost) -> bool {
    if h.editor() {
        return !h.editor_unit().is_some_and(|unit| h.can_raise(unit));
    }
    let Some(unit) = h.selection() else {
        return true;
    };
    !(h.allowed()
        && !h.maxed(unit)
        && h.attribute() != Some(EEImprovementKind::kImprovementRepair)
        && h.step(unit) > 0.0)
}

pub(super) fn help(h: &mut impl UpgradeHost) -> bool {
    let attribute = h.attribute();
    if h.editor() {
        let Some(unit) = h.help_unit() else { return false };
        if h.can_raise(unit) {
            let level = h.level(unit);
            h.name(unit);
            h.gain(unit, level);
        } else {
            h.at_maximum();
        }
        return true;
    }
    if !h.has_selection() {
        return false;
    }
    if !h.allowed() {
        h.disallowed();
    } else if attribute.is_none() {
        h.base_help();
    } else {
        let Some(unit) = h.help_unit() else { return false };
        h.name(unit);
        if attribute != Some(EEImprovementKind::kImprovementRepair) && h.step(unit) > 0.0 && !h.maxed(unit) {
            let level = h.level(unit);
            h.gain(unit, level);
            h.cost(unit, level);
        } else {
            h.at_maximum();
        }
    }
    true
}

fn buy(h: &mut impl UpgradeHost) {
    if let Some(unit) = can_upgrade(h) {
        h.play_feedback(true);
        h.apply(unit, Change::Buy);
    } else if !disabled(h) {
        h.play_feedback(false);
        if h.has_reason() {
            let interval = h.interval();
            let last = h.last_message();
            if h.now().wrapping_sub(last) > interval {
                h.post_reason();
                let now = h.now();
                h.remember_message(now);
            }
        }
    }
    h.refresh_help();
}

fn sell(h: &mut impl UpgradeHost) {
    let selected = if h.editor() { h.editor_unit() } else { h.selection() };
    if let Some(unit) = selected {
        h.apply(unit, Change::Refund);
    }
}

pub(super) fn hud_click(h: &mut impl UpgradeHost, right_button: bool) {
    if right_button {
        sell(h);
        h.refresh_help();
    } else {
        buy(h);
    }
}

#[cfg(test)]
mod golden;
