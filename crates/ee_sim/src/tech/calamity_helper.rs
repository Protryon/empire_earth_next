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

/// The helpers of a world and of the game staged beside it. No handle is given out twice.
#[derive(Default)]
pub struct CalamityHelpers {
    last: usize,
    live: Vec<(usize, CalamityHelper)>,
}

impl CalamityHelpers {
    pub fn insert(&mut self, helper: CalamityHelper) -> usize {
        self.last += 1;
        self.live.push((self.last, helper));
        self.last
    }

    pub fn get(&self, handle: usize) -> Option<&CalamityHelper> {
        self.live.iter().find(|(key, _)| *key == handle).map(|(_, helper)| helper)
    }

    pub fn get_mut(&mut self, handle: usize) -> Option<&mut CalamityHelper> {
        self.live.iter_mut().find(|(key, _)| *key == handle).map(|(_, helper)| helper)
    }

    pub fn remove(&mut self, handle: usize) -> Option<CalamityHelper> {
        let index = self.live.iter().position(|(key, _)| *key == handle)?;
        Some(self.live.remove(index).1)
    }
}

impl std::fmt::Debug for CalamityHelpers {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_list().entries(self.live.iter().map(|(handle, _)| handle)).finish()
    }
}

#[test]
fn a_released_handle_names_no_later_helper() {
    let mut helpers = CalamityHelpers::default();
    let old = helpers.insert(CalamityHelper::new(None));
    assert!(helpers.remove(old).is_some());
    let next = helpers.insert(CalamityHelper::new(None));
    assert_ne!(old, next);
    assert!(helpers.get(old).is_none() && helpers.get(0).is_none());
    assert!(helpers.remove(old).is_none());
    helpers.get_mut(next).unwrap().take_contagions();
    assert!(helpers.get(next).unwrap().contagion.is_none());
}
