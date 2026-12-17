//! The games behind a lock, publishing each change's events before the lock is released.

use std::sync::{Arc, Mutex};

use ee_lobby_api::Event;

use crate::model::Games;
use crate::outbox::{Audience, Outbox, PlaceChange};

/// Listed games and their staging rooms, shared by a host's handlers (cheap to clone). The lock is never held across
/// an `.await`.
#[derive(Clone, Default)]
pub struct SharedGames {
    inner: Arc<Mutex<Games>>,
}

impl SharedGames {
    /// Runs `change` under the lock and hands the events it collected to `publish` before releasing it, so each
    /// game's revisions reach every stream in order. Returns `change`'s result and the presence changes, which the
    /// caller applies after the lock.
    pub fn update<R>(
        &self,
        change: impl FnOnce(&mut Games, &mut Outbox) -> R,
        mut publish: impl FnMut(Audience, Event),
    ) -> (R, Vec<PlaceChange>) {
        let mut out = Outbox::default();
        let mut games = self.inner.lock().expect("game store poisoned");
        let result = change(&mut games, &mut out);
        for (audience, event) in out.events.drain(..) {
            publish(audience, event);
        }
        drop(games);
        (result, out.places)
    }

    /// Reads the games.
    pub fn read<R>(&self, read: impl FnOnce(&Games) -> R) -> R {
        read(&self.inner.lock().expect("game store poisoned"))
    }
}
