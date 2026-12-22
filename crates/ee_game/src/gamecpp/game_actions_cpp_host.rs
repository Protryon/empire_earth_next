//! Game action storage and shared queue ownership.

use crate::commands::game_actions::{ActionKind, EeScreensGaFields};
use std::collections::BTreeMap;
use std::sync::{Condvar, Mutex};
use std::thread::ThreadId;

use ee_base::math::types::{Ge2DPoint, GeRectangle};
use ee_base::time::TimePoll;

#[derive(Debug, Default)]
pub(crate) struct ActionData {
    pub(crate) upgrade_owner: Option<UpgradeOwner>,
    // Standalone minimap commands do not have a queue identity.
    pub(crate) owner: usize,
    pub(crate) point: Ge2DPoint,
    pub edges: GeRectangle,
    pub poll: TimePoll,
    pub text: Vec<u8>,
    pub player_name: Vec<u8>,
    pub game_name: Vec<u8>,
    pub file_name: Vec<u8>,
    pub description: Vec<u8>,
    pub name: Vec<u8>,
    pub players: Vec<u32>,
}

struct Entry {
    references: usize,
    payload: Option<Box<EeScreensGaFields>>,
    thread: Option<ThreadId>,
}

// Only the ownership transfer is serialized. Host calls, new posts and the final
// release can all re-enter this registry and must run without the registry lock.
static ACTIONS: Mutex<BTreeMap<usize, Entry>> = Mutex::new(BTreeMap::new());
static AVAILABLE: Condvar = Condvar::new();

/// A temporary exclusive borrow that survives a nested release of the last
/// external owner. The action returns to its slot even if dispatch unwinds.
pub(crate) struct ActionBorrow {
    // The recursion check belongs to the acquiring thread.
    thread_bound: core::marker::PhantomData<std::rc::Rc<()>>,
    id: usize,
    payload: Option<Box<EeScreensGaFields>>,
}

impl core::ops::Deref for ActionBorrow {
    type Target = EeScreensGaFields;
    fn deref(&self) -> &Self::Target {
        self.payload.as_deref().unwrap()
    }
}

impl core::ops::DerefMut for ActionBorrow {
    fn deref_mut(&mut self) -> &mut Self::Target {
        self.payload.as_deref_mut().unwrap()
    }
}

impl ActionBorrow {
    fn take(id: usize) -> Option<Self> {
        let thread = std::thread::current().id();
        let mut actions = ACTIONS.lock().unwrap();
        loop {
            let entry = actions.get_mut(&id)?;
            if let Some(payload) = entry.payload.take() {
                entry.thread = Some(thread);
                return Some(Self { id, payload: Some(payload), thread_bound: core::marker::PhantomData });
            }
            // Recursive callbacks must never alias the active mutable borrow.
            if entry.thread == Some(thread) {
                return None;
            }
            actions = AVAILABLE.wait(actions).unwrap();
        }
    }
}

impl Drop for ActionBorrow {
    fn drop(&mut self) {
        let payload = self.payload.take().unwrap();
        {
            let mut actions = ACTIONS.lock().unwrap();
            if let Some(entry) = actions.get_mut(&self.id) {
                entry.payload = Some(payload);
                entry.thread = None;
                AVAILABLE.notify_all();
                return;
            }
        }
        retire(payload);
    }
}

fn free(fields: &mut EeScreensGaFields, sim_world: &mut ee_sim::World) {
    #[cfg(not(test))]
    crate::commands::game_actions_ffi::free(fields, sim_world);
    #[cfg(test)]
    let _ = fields;
}

pub(crate) fn with_fields<R>(id: usize, run: impl FnOnce(&mut EeScreensGaFields) -> R) -> Option<R> {
    let mut payload = ActionBorrow::take(id)?;
    Some(run(&mut payload))
}

pub(crate) fn retain(id: usize) {
    if id == 0 {
        return;
    }
    let mut actions = ACTIONS.lock().unwrap();
    let entry = actions.get_mut(&id).expect("retaining an expired action");
    entry.references = entry.references.checked_add(1).expect("too many action references");
}

// A destructor can run inside a world edit. Retire the handle immediately,
// then finish payloads that require the simulation at the edit boundary.
// the retired fields keep the boxes their handles were made from
#[allow(clippy::vec_box)]
static RETIRED: Mutex<Vec<Box<EeScreensGaFields>>> = Mutex::new(Vec::new());

fn retire(fields: Box<EeScreensGaFields>) {
    #[cfg(not(test))]
    RETIRED.lock().unwrap().push(fields);
    #[cfg(test)]
    drop(fields);
}

pub(crate) fn finish_releases(world: &mut ee_sim::World) {
    loop {
        let pending = core::mem::take(&mut *RETIRED.lock().unwrap());
        if pending.is_empty() {
            return;
        }
        for mut fields in pending {
            free(&mut fields, world);
        }
    }
}

pub(crate) fn release_on_drop(id: usize) {
    if let Some(fields) = remove_reference(id) {
        retire(fields);
    }
}

pub(crate) fn release(id: usize, sim_world: &mut ee_sim::World) {
    if let Some(mut fields) = remove_reference(id) {
        free(&mut fields, sim_world);
    }
}

fn remove_reference(id: usize) -> Option<Box<EeScreensGaFields>> {
    if id == 0 {
        return None;
    }
    let removed = {
        let mut actions = ACTIONS.lock().unwrap();
        let entry = actions.get_mut(&id).expect("releasing an expired action");
        entry.references -= 1;
        if entry.references != 0 {
            return None;
        }
        actions.remove(&id).unwrap()
    };
    // If dispatch still holds the payload, its guard performs the final cleanup.
    AVAILABLE.notify_all();
    removed.payload
}

/// Allocate a game action with one reference owned by the caller.
pub(crate) fn ga_new(kind: ActionKind) -> usize {
    ga_new_with(kind, |_| {})
}

pub(crate) fn ga_new_with(kind: ActionKind, configure: impl FnOnce(&mut EeScreensGaFields)) -> usize {
    GameAction::new_with(kind, configure).into_handle()
}

/// One independently owned reference. A default value denotes an empty HUD slot.
#[derive(Default, Debug)]
pub(crate) struct GameAction(usize);

impl GameAction {
    pub(crate) fn new(kind: ActionKind) -> Self {
        Self::new_with(kind, |_| {})
    }

    pub(crate) fn new_with(kind: ActionKind, configure: impl FnOnce(&mut EeScreensGaFields)) -> Self {
        use std::sync::atomic::{AtomicUsize, Ordering};
        static NEXT: AtomicUsize = AtomicUsize::new(1);
        // Never recycle an ID. A stale delayed command cannot reach a new object.
        let id = NEXT
            .try_update(Ordering::Relaxed, Ordering::Relaxed, |v| v.checked_add(1))
            .expect("action handles exhausted");
        let mut payload = Box::new(EeScreensGaFields::zeroed(kind));
        payload.data.owner = id;
        payload.data.poll = TimePoll::new(
            &ee_base::time::TIME,
            &ee_base::time::SystemClock,
            10,
            ee_base::time::TimeUnit::Milliseconds,
            false,
        );
        payload.set_defaults();
        let entry = Entry { references: 1, payload: Some(payload), thread: None };
        ACTIONS.lock().unwrap().insert(id, entry);
        let initial = Self(id);
        configure(&mut initial.fields());
        initial
    }

    /// Transfer this reference to an older caller that explicitly releases its ID.
    pub(crate) fn into_handle(mut self) -> usize {
        core::mem::take(&mut self.0)
    }

    pub(crate) fn handle(&self) -> usize {
        self.0
    }

    /// Another reference to the same action (an empty slot stays empty): the slot can be released or replaced
    /// meanwhile, the action lives until both are gone.
    pub(crate) fn share(&self) -> Self {
        retain(self.0);
        Self(self.0)
    }

    pub(crate) fn fields(&self) -> ActionBorrow {
        ActionBorrow::take(self.0).expect("HUD action must be available")
    }
}

impl Drop for GameAction {
    fn drop(&mut self) {
        release_on_drop(self.0);
    }
}

/// Allocates an `EEAResetAllPlayerInfo` (`EEARust(ActionKind::ResetPlayers)` with `players`).
pub(crate) fn reset_players_new(players: &[u32]) -> usize {
    ga_new_with(crate::commands::game_actions::ActionKind::ResetPlayers, |action| {
        action.data.players.extend_from_slice(players);
    }) as usize
}

#[cfg(test)]
mod hud_action_tests {
    use super::GameAction;
    use crate::commands::game_actions::ActionKind;

    #[test]
    fn a_queued_action_knows_its_handle_and_a_standalone_one_has_none() {
        let slot = GameAction::new(ActionKind::Scroll);
        assert_eq!(slot.fields().data.owner, slot.handle());
        assert_ne!(slot.handle(), 0);
        let standalone = crate::commands::game_actions::EeScreensGaFields::zeroed(ActionKind::MiniMap);
        assert_eq!(standalone.data.owner, 0);
    }

    #[test]
    fn nested_release_keeps_active_fields_live_and_never_recycles_the_handle() {
        let sim_world = &mut ee_sim::World::new();
        let id = super::ga_new(ActionKind::Build);
        super::with_fields(id, |fields| {
            assert!(super::with_fields(id, |_| ()).is_none());
            super::release(id, sim_world);
            assert!(super::with_fields(id, |_| ()).is_none());
            fields.mTechnology = 99;
            assert_eq!(fields.mTechnology, 99);
        })
        .unwrap();
        let replacement = GameAction::new(ActionKind::Build);
        assert_ne!(replacement.handle(), id);
        assert!(super::with_fields(id, |_| ()).is_none());
    }

    #[test]
    fn pending_command_observes_the_completed_payload_even_after_its_producer_releases_it() {
        let sim_world = &mut ee_sim::World::new();
        let owner = GameAction::new(ActionKind::Build);
        let mut fields = owner.fields();
        let id = owner.handle();
        super::retain(id);
        let (posted, ready) = std::sync::mpsc::channel();
        let worker = std::thread::spawn(move || {
            let sim_world = &mut ee_sim::World::new();
            posted.send(()).unwrap();
            let value = super::with_fields(id, |r| r.mTechnology);
            super::release(id, sim_world);
            value
        });
        ready.recv().unwrap();
        drop(owner);
        fields.mTechnology = 37;
        drop(fields);
        assert_eq!(worker.join().unwrap(), Some(37));
        assert!(super::with_fields(id, |_| ()).is_none());
    }

    #[test]
    fn unwinding_restores_the_payload_without_poisoning_the_registry() {
        let slot = GameAction::new(ActionKind::Build);
        let result = std::panic::catch_unwind(|| {
            super::with_fields(slot.handle(), |r| {
                r.mTechnology = 73;
                panic!("interrupted command");
            });
        });
        assert!(result.is_err());
        assert_eq!(slot.fields().mTechnology, 73);
    }

    #[test]
    fn replacing_and_releasing_a_slot_preserves_a_queued_action() {
        let mut slot = GameAction::new(ActionKind::Build);
        slot.fields().mTechnology = 47;
        super::retain(slot.handle());
        let queued = GameAction(slot.0);
        slot = GameAction::new(ActionKind::Scroll);
        assert_ne!(slot.handle(), queued.handle());
        assert_eq!(slot.fields().mKind, ActionKind::Scroll);
        assert_eq!(queued.fields().mKind, ActionKind::Build);
        drop(core::mem::take(&mut slot));
        assert_eq!(slot.handle(), 0);
        assert_eq!(queued.fields().mTechnology, 47);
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
