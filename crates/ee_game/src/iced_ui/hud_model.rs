//! The in-game HUD's model (form 11, P3-3 step 5): the HUD's view state that the game's writers keep beside the
//! toolkit's controls, read by the iced HUD (`bridge::hud::LiveHudHost`) instead of the controls.
//!
//! It moves one view kind at a time (docs/progress/iced-phase3-plan.md, P3-3):
//! - the labels: line 0 of each label, as the toolkit laid it out, written at each write of the label (the main
//!   game form's, the status box's, the chat lines', the screens' label ops); the help strip (label 12) is the
//!   toolkit's own help pass and stays with the help kind;
//! - the status bars (`30, 31, 50, 51`): the inner bar's range and value as the toolkit clamped them, the two value
//!   labels and the enabled flag, written at each write of one of them by the status box;
//! - the command buttons' and the portrait's faces: the icon, dithered or not, the queue count, written at each write
//!   of the button's object, availability, icon or count;
//! - the status box's side channel (the bars' icons and colours, the improvement buttons' icons) and the selected
//!   units' icon bar, which their writers sent here already.
//!
//! The model belongs to the UI thread's screen state (the mailbox), like the other screens' models; it is filled by
//! the HUD's open (every entry read once from the form, [`HudModel::seed`]) and kept by the writers after it, and is
//! dropped when the HUD closes.

use std::collections::BTreeMap;

use super::hud::{StatusBarDetail, UnitIconBarSnapshot};

/// One status bar's state (`EEUIFMGStatusBar`: its inner `UIStatusBar`, its value labels, `mEnabled`).
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub(crate) struct BarModel {
    /// The inner bar's `(current, max)`; `None` when the control has none.
    pub(crate) range: Option<(i32, i32)>,
    /// `mValue2`'s line 0 (the value over the bar).
    pub(crate) value_top: String,
    /// `mValue`'s line 0 (the value under the bar).
    pub(crate) value_bottom: String,
    /// `mEnabled`.
    pub(crate) enabled: bool,
}

/// One command button's (`78..=86`, `110..=205`: `EEUIFMGStatusButton`) or the portrait's (`42`) face.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub(crate) struct ButtonModel {
    /// The `dbbuttons` row of its icon (`mButtonObject`'s, the portrait's `mButton`'s), when it draws one.
    pub(crate) icon_id: Option<i32>,
    /// It draws its icon dithered (`mDrawIcon && !mAvailable`).
    pub(crate) disabled: bool,
    /// The queue count drawn on it (`mCount` while `mShowCount`, else 0).
    pub(crate) queue_count: i32,
}

/// The status box's visual side channel (`EEUIFMGStatusBox`'s icons and colours), cleared on a selection change.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub(crate) struct BoxVisuals {
    /// Bar control (`30, 31, 50, 51`) -> unit-improvement icon index (`0..50`).
    pub(crate) bar_icons: BTreeMap<u32, usize>,
    /// Bar control -> bar colour code (`1` blue, `2` yellow, `3` green).
    pub(crate) bar_colors: BTreeMap<u32, u8>,
    /// Improvement button (`69..=77`) -> `(normal icon, pressed icon)`.
    pub(crate) attr_icons: BTreeMap<u32, (Option<usize>, Option<usize>)>,
}

/// The HUD's model (see the module).
#[derive(Clone, Debug, Default, PartialEq)]
pub(crate) struct HudModel {
    labels: BTreeMap<u32, String>,
    bars: BTreeMap<u32, BarModel>,
    buttons: BTreeMap<u32, ButtonModel>,
    pub(crate) box_visuals: BoxVisuals,
    pub(crate) icon_bar: UnitIconBarSnapshot,
}

/// The colour code a bar has before the status box set one (green).
const DEFAULT_BAR_COLOR: u8 = 3;

impl HudModel {
    /// The model as the HUD's open reads the form: every label's line 0, every status bar and every button's face,
    /// from `labels`, `bars` and `buttons`; the side channels as their writers left them.
    pub(crate) fn seed(
        &mut self,
        labels: impl IntoIterator<Item = (u32, String)>,
        bars: impl IntoIterator<Item = (u32, BarModel)>,
        buttons: impl IntoIterator<Item = (u32, ButtonModel)>,
    ) {
        self.labels = labels.into_iter().collect();
        self.bars = bars.into_iter().collect();
        self.buttons = buttons.into_iter().collect();
    }

    /// Button `control`'s face after a write.
    pub(crate) fn set_button(&mut self, control: u32, button: ButtonModel) {
        self.buttons.insert(control, button);
    }

    /// Button `control`'s face (none for a control that is no command button or portrait).
    pub(crate) fn button(&self, control: u32) -> ButtonModel {
        self.buttons.get(&control).copied().unwrap_or_default()
    }

    /// Label `control`'s line 0 after a write.
    pub(crate) fn set_label(&mut self, control: u32, line: String) {
        self.labels.insert(control, line);
    }

    /// Label `control`'s line 0 (empty for a label never written, or a control that is no label).
    pub(crate) fn label(&self, control: u32) -> String {
        self.labels.get(&control).cloned().unwrap_or_default()
    }

    /// Status bar `control`'s state after a write.
    pub(crate) fn set_bar(&mut self, control: u32, bar: BarModel) {
        self.bars.insert(control, bar);
    }

    /// Status bar `control`'s `(current, max)` (`None` without an inner bar).
    pub(crate) fn bar_range(&self, control: u32) -> Option<(i32, i32)> {
        self.bars.get(&control).and_then(|b| b.range)
    }

    /// Status bar `control`'s whole state, with the status box's icon and colour for it.
    pub(crate) fn bar_detail(&self, control: u32) -> StatusBarDetail {
        let bar = self.bars.get(&control).cloned().unwrap_or_default();
        let (cur, max) = bar.range.unwrap_or((0, 0));
        StatusBarDetail {
            cur,
            max,
            value_top: bar.value_top,
            value_bottom: bar.value_bottom,
            icon_index: self.box_visuals.bar_icons.get(&control).copied(),
            color_code: self.box_visuals.bar_colors.get(&control).copied().unwrap_or(DEFAULT_BAR_COLOR),
            enabled: bar.enabled,
        }
    }

    /// Improvement button `control`'s `(normal, pressed)` icons.
    pub(crate) fn attr_icons(&self, control: u32) -> (Option<usize>, Option<usize>) {
        self.box_visuals.attr_icons.get(&control).copied().unwrap_or((None, None))
    }

    /// The status box set an improvement button's icon (`pressed`: its pressed face).
    pub(crate) fn set_attr_icon(&mut self, control: u32, pressed: bool, icon: usize) {
        let entry = self.box_visuals.attr_icons.entry(control).or_insert((None, None));
        if pressed {
            entry.1 = Some(icon);
        } else {
            entry.0 = Some(icon);
        }
    }
}

#[cfg(test)]
#[path = "hud_model_tests.rs"]
mod tests;
