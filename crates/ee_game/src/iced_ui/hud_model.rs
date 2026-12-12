//! The in-game HUD's model (form 11, P3-3 step 5): the HUD's view state that the game's writers keep beside the
//! toolkit's controls, read by the iced HUD (`bridge::hud::LiveHudHost`) instead of the controls.
//!
//! It moves one view kind at a time (docs/progress/iced-phase3-plan.md, P3-3). Today it holds the side channels
//! whose writers already sent their state to the HUD rather than to a control: the status box's icons and colours
//! (the bars' icons and colours, the improvement buttons' icons) and the selected units' icon bar. The labels, the
//! bars' values, the buttons' faces and the rest are still read from form 11's controls.
//!
//! The model belongs to the UI thread's screen state (the mailbox), like the other screens' models, and is dropped
//! when the HUD closes.

use std::collections::BTreeMap;

use super::hud::{StatusBarDetail, UnitIconBarSnapshot};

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
    pub(crate) box_visuals: BoxVisuals,
    pub(crate) icon_bar: UnitIconBarSnapshot,
}

/// The colour code a bar has before the status box set one (green).
const DEFAULT_BAR_COLOR: u8 = 3;

impl HudModel {
    /// Status bar `control`'s icon and colour from the status box, on `detail` (its values the control's).
    pub(crate) fn bar_visuals(&self, control: u32, detail: &mut StatusBarDetail) {
        detail.icon_index = self.box_visuals.bar_icons.get(&control).copied();
        detail.color_code = self.box_visuals.bar_colors.get(&control).copied().unwrap_or(DEFAULT_BAR_COLOR);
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
