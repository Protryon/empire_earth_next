//! The calamities of a game that is made, loaded or played, until its world takes them over: a load's casts and
//! contagions, and the session whose classes they use. The staged game and the world each name theirs by its handle.

use std::sync::Arc;

use super::calamity_record::RepairedCasts;
use super::contagion_store::EeContagionManager;
use crate::world::environment::Environment;
use crate::world::heads::CalamityHead;

/// One game's (`EEPCalamityHelper`).
pub struct CalamityHelper {
    /// Only an installed helper has a live session. A staged one is loaded with the destination's database, while the
    /// game before it still runs.
    pub owner: Option<Arc<Environment>>,
    /// The casts as they were read, until their repair. A load that is given up drops them.
    pub staged: Option<Vec<Option<CalamityHead>>>,
    /// The repaired casts, which move to the world when the game starts.
    pub calamities: Option<RepairedCasts>,
    contagion: Option<EeContagionManager>,
}

impl CalamityHelper {
    /// No calamity, and a fresh contagion manager.
    pub fn new(owner: Option<Arc<Environment>>) -> Self {
        Self { owner, staged: None, calamities: None, contagion: Some(Default::default()) }
    }

    pub fn contagion_manager(&mut self) -> &mut EeContagionManager {
        self.contagion.as_mut().expect("staged contagion manager")
    }

    pub fn take_contagions(&mut self) -> EeContagionManager {
        self.contagion.take().expect("install staged contagions only once")
    }
}

#[test]
fn a_helpers_contagions_are_installed_once() {
    let mut helper = CalamityHelper::new(None);
    helper.take_contagions();
    assert!(helper.contagion.is_none());
}
