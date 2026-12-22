//! What the simulation posts to the player's interface, and what the interface tells it.

use super::outputs::Output;

/// A message for the interface's own queue. It leaves the World with the other outputs.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum UiPost {
    /// The icon bar shows another state of the selected units.
    IconBar,
    RefreshGroup,
    /// A hot-key group changed (one-based, 0 or less for none).
    SavedGroup(i64),
    BackgroundMedia,
    /// The current main group forgets its panel.
    ResetPanel,
}

impl UiPost {
    pub(crate) fn queue(self, world: &mut crate::World) {
        world.outputs.push(Output::Ui(self));
    }
}

/// An edit changed what the icon bar shows. The caller posts it once the edit is done.
#[must_use]
#[derive(Debug)]
pub struct IconRefresh(());

impl IconRefresh {
    pub(crate) fn new() -> Self {
        Self(())
    }

    pub(crate) fn deliver(self, world: &mut crate::World) {
        UiPost::IconBar.queue(world);
    }
}

/// The scenario editor's state that the simulation reads. The game writes it when it changes.
#[derive(Clone, Copy, Debug)]
pub struct EditorInput {
    pub active: bool,
    /// The save ID of the unit under the mouse in the Units tab, or -1.
    pub unit_under_mouse: i32,
}

impl Default for EditorInput {
    fn default() -> Self {
        Self { active: false, unit_under_mouse: -1 }
    }
}
