//! Where the screen's controls stand.

pub(crate) const RECT_TAB_PANEL: [f32; 4] = [219.0, 9.0, 806.0, 56.0];

pub(crate) const RECT_MAIN_PANEL: [f32; 4] = [150.0, 65.0, 879.0, 721.0];

pub(crate) const RECT_VIDEO_SUBPANEL: [f32; 4] = [240.0, 452.0, 784.0, 710.0];

pub(crate) const RECT_VIDEO_TAB: [f32; 4] = [229.0, 20.0, 418.0, 46.0];

pub(crate) const RECT_AUDIO_TAB: [f32; 4] = [418.0, 20.0, 606.0, 46.0];

pub(crate) const RECT_INTERFACE_TAB: [f32; 4] = [606.0, 20.0, 795.0, 46.0];

// With the Mods tab: four tabs a little narrower than the three, in a wider panel.
pub(super) const RECT_WIDE_TAB_PANEL: [f32; 4] = [142.0, 9.0, 883.0, 56.0];

pub(super) const RECT_FOUR_TABS: [[f32; 4]; 4] =
    [[152.0, 20.0, 332.0, 46.0], [332.0, 20.0, 512.0, 46.0], [512.0, 20.0, 692.0, 46.0], [692.0, 20.0, 872.0, 46.0]];

pub(crate) const RECT_OK: [f32; 4] = [20.0, 730.0, 250.0, 761.0];

pub(crate) const RECT_RESTORE: [f32; 4] = [398.0, 730.0, 625.0, 761.0];

pub(crate) const RECT_CANCEL: [f32; 4] = [774.0, 730.0, 1004.0, 761.0];
