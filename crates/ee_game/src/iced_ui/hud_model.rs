//! The in-game HUD's model (form 11, P3-3 step 5): the HUD's view state that the game's writers keep beside the
//! toolkit's controls, read by the iced HUD (`bridge::hud::LiveHudHost`) instead of the controls.
//!
//! It holds the status box's bars, icons and colours, the selected units' icon bar and the main form's dynamic labels.
//! The toolkit still owns the constructor texts, the help strip and the buttons' faces.
//!
//! The model belongs to the UI thread's screen state (the mailbox), like the other screens' models, and is dropped
//! when the HUD closes.

use std::collections::BTreeMap;

use super::hud::{StatusBarDetail, UnitIconBarSnapshot};

/// The status box's bars, icons and colours, cleared on a selection change.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub(crate) struct BoxVisuals {
    /// Final range, value labels and enabled flag after the status box writes the bar.
    bars: BTreeMap<u32, StatusBarDetail>,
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
    /// Line zero by form slot. A missing entry still belongs to the toolkit. An empty line is an explicit clear.
    labels: BTreeMap<u32, String>,
    pub(crate) box_visuals: BoxVisuals,
    pub(crate) icon_bar: UnitIconBarSnapshot,
}

/// The colour code a bar has before the status box set one (green).
const DEFAULT_BAR_COLOR: u8 = 3;

/// The status box is shared with the editor. Translate only form 11's name slots (main_group::open).
pub(crate) fn box_label_index(form_id: u32, slot: i64) -> Option<u32> {
    use super::hud::{CTL_CIV_NAME, CTL_UNIT_NAME, FORM_MAIN_GAME};
    use crate::screens::status_box::{EE_SCREENS_BOX_CTL_CIV, EE_SCREENS_BOX_CTL_NAME};

    match (form_id, slot) {
        (FORM_MAIN_GAME, EE_SCREENS_BOX_CTL_NAME) => Some(CTL_UNIT_NAME),
        (FORM_MAIN_GAME, EE_SCREENS_BOX_CTL_CIV) => Some(CTL_CIV_NAME),
        _ => None,
    }
}

/// Record the line as the toolkit laid it out. The writer knows the form slot. A control's mIndex can differ.
pub(crate) fn record_label(index: u32, line: &[u8]) {
    let text = String::from_utf8_lossy(line).into_owned();
    super::mailbox::mailbox(|m| m.hud.set_label(index, text));
}

impl HudModel {
    fn set_label(&mut self, index: u32, text: String) {
        self.labels.insert(index, text);
    }

    pub(crate) fn label(&self, index: u32) -> Option<&str> {
        self.labels.get(&index).map(String::as_str)
    }

    pub(crate) fn set_bar(&mut self, control: u32, detail: StatusBarDetail) {
        self.box_visuals.bars.insert(control, detail);
    }

    pub(crate) fn bar(&self, control: u32) -> Option<StatusBarDetail> {
        let mut detail = self.box_visuals.bars.get(&control)?.clone();
        self.bar_visuals(control, &mut detail);
        Some(detail)
    }

    /// The status box can change an icon or colour independently of a value write.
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
