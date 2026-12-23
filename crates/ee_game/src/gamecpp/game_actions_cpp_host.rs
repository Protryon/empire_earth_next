//! The actions of the UI thread's queue, as values.

use crate::commands::game_actions::{ActionKind, EeScreensGaFields};
use crate::editor::{editor_actions::PaintRef, editor_whole::SewActionRef};

use ee_base::math::types::{Ge2DPoint, GeRectangle};
use ee_base::time::TimePoll;

#[derive(Debug, Default)]
pub(crate) struct ActionData {
    pub(crate) upgrade_owner: Option<UpgradeOwner>,
    pub(crate) point: Ge2DPoint,
    pub edges: GeRectangle,
    pub poll: TimePoll,
    pub text: Vec<u8>,
    pub player_name: Vec<u8>,
    pub game_name: Vec<u8>,
    pub file_name: Vec<u8>,
    pub description: Vec<u8>,
    pub name: Vec<u8>,
    pub players: Vec<ee_sim::ids::PlayerId>,
}

/// An action for the UI thread's queue. It is one value: whoever makes it fills it in, and posting it gives it to the
/// queue, so nobody else can reach an action that waits or runs.
#[derive(Debug)]
pub struct GameAction(Box<EeScreensGaFields>);

impl GameAction {
    pub(crate) fn new(kind: ActionKind) -> Self {
        let mut fields = Box::new(EeScreensGaFields::zeroed(kind));
        fields.data.poll = TimePoll::new(10);
        fields.set_defaults();
        Self(fields)
    }

    pub(crate) fn new_with(kind: ActionKind, configure: impl FnOnce(&mut EeScreensGaFields)) -> Self {
        let mut action = Self::new(kind);
        configure(&mut action);
        action
    }

    /// One run of the editor's action. Its gestures go on with the same one.
    pub(crate) fn whole(action: &SewActionRef) -> Self {
        Self::new_with(ActionKind::EditorWhole, |fields| fields.mAction = Some(action.clone()))
    }

    /// One run of the editor's paint. The stroke goes on with the same one.
    pub(crate) fn paint(paint: &PaintRef) -> Self {
        Self::new_with(ActionKind::EditorPaint, |fields| fields.mPaint = Some(paint.clone()))
    }

    /// The end of an action, whether it ran or not: what it took from the simulation goes back.
    pub(crate) fn finish(mut self, sim_world: &mut ee_sim::World) {
        #[cfg(not(test))]
        crate::commands::game_actions_ffi::free(&mut self, sim_world);
        #[cfg(test)]
        let _ = (&mut self, sim_world);
    }
}

impl core::ops::Deref for GameAction {
    type Target = EeScreensGaFields;
    fn deref(&self) -> &Self::Target {
        &self.0
    }
}

impl core::ops::DerefMut for GameAction {
    fn deref_mut(&mut self) -> &mut Self::Target {
        &mut self.0
    }
}

/// Retain the session that took the unit reference until the action frees it.
pub(crate) struct UpgradeOwner(pub &'static crate::sim_world::WorldCell);

impl std::fmt::Debug for UpgradeOwner {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.write_str("UpgradeOwner")
    }
}

#[cfg(test)]
#[path = "pick_reference_tests.rs"]
mod pick_reference_tests;
