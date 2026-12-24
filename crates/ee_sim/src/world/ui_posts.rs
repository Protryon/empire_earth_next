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
#[derive(Clone, Debug, Default)]
pub struct EditorInput {
    pub active: bool,
    /// The unit under the mouse while the Units tab places or moves one.
    pub unit_under_mouse: Option<crate::ids::SavedUnitId>,
    /// The selected units in the order they were chosen (`mSelectedUnits`), each referenced once.
    pub selected: Vec<crate::ids::SavedUnitId>,
    /// The angle the Units tab places units at, 0 without that tab.
    pub placement_yaw: f32,
    /// The database tree's technologies as the Players tab lists them: units, buildings, heroes, and the plain ones.
    pub technologies: [Vec<crate::ids::TechnologyId>; 4],
}
