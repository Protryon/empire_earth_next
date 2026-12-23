//! Game action storage and shared queue ownership.

use crate::commands::game_actions::{ActionKind, EeScreensGaFields};
use std::collections::BTreeMap;
use std::sync::Mutex;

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
    pub players: Vec<ee_sim::ids::PlayerId>,
}

struct Entry {
    references: usize,
    /// None while the action is in use ([`ActionBorrow`]).
    payload: Option<Box<EeScreensGaFields>>,
}

/// The actions that are known by an ID. Any thread may make one: it is complete before it has an entry here. Then
/// the UI thread alone uses it, so nobody waits for an action that is in use.
struct Registry {
    actions: BTreeMap<usize, Entry>,
    /// The last ID given. One is never used again: a stale delayed command cannot reach a new object.
    last: usize,
    /// A destructor can run inside a world edit. Its handle is gone at once, and the payload that needs the
    /// simulation is finished at the edit's end. (The retired fields keep the boxes their handles were made from.)
    #[allow(clippy::vec_box)]
    retired: Vec<Box<EeScreensGaFields>>,
}

/// Locked only to move an action in or out. Host calls, new posts and the final release can all come back here.
static REGISTRY: Mutex<Registry> = Mutex::new(Registry { actions: BTreeMap::new(), last: 0, retired: Vec::new() });

/// A temporary exclusive borrow that survives a nested release of the last
/// external owner. The action returns to its slot even if dispatch unwinds.
pub(crate) struct ActionBorrow {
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
    /// None for an action that is gone, and for one in use: a recursive callback must never alias its borrow.
    fn take(id: usize) -> Option<Self> {
        let payload = REGISTRY.lock().unwrap().actions.get_mut(&id)?.payload.take()?;
        Some(Self { id, payload: Some(payload) })
    }
}

impl Drop for ActionBorrow {
    fn drop(&mut self) {
        let payload = self.payload.take().unwrap();
        {
            let mut registry = REGISTRY.lock().unwrap();
            if let Some(entry) = registry.actions.get_mut(&self.id) {
                entry.payload = Some(payload);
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
    let mut registry = REGISTRY.lock().unwrap();
    let entry = registry.actions.get_mut(&id).expect("retaining an expired action");
    entry.references = entry.references.checked_add(1).expect("too many action references");
}

fn retire(fields: Box<EeScreensGaFields>) {
    #[cfg(not(test))]
    REGISTRY.lock().unwrap().retired.push(fields);
    #[cfg(test)]
    drop(fields);
}

pub(crate) fn finish_releases(world: &mut ee_sim::World) {
    loop {
        let pending = core::mem::take(&mut REGISTRY.lock().unwrap().retired);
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
    let mut registry = REGISTRY.lock().unwrap();
    let entry = registry.actions.get_mut(&id).expect("releasing an expired action");
    entry.references -= 1;
    if entry.references != 0 {
        return None;
    }
    // If dispatch still holds the payload, its guard performs the final cleanup.
    registry.actions.remove(&id).unwrap().payload
}

/// Allocate a game action with one reference owned by the caller.
pub(crate) fn ga_new(kind: ActionKind) -> usize {
    ga_new_with(kind, |_| {})
}

pub(crate) fn ga_new_with(kind: ActionKind, configure: impl FnOnce(&mut EeScreensGaFields)) -> usize {
    GameAction::new_with(kind, configure).into_handle()
}

/// One independently owned reference. A default value denotes an empty HUD slot.
#[derive(Default, Debug, PartialEq, Eq)]
pub struct GameAction(usize);

impl GameAction {
    pub(crate) fn new(kind: ActionKind) -> Self {
        Self::new_with(kind, |_| {})
    }

    pub(crate) fn new_with(kind: ActionKind, configure: impl FnOnce(&mut EeScreensGaFields)) -> Self {
        let id = {
            let mut registry = REGISTRY.lock().unwrap();
            registry.last = registry.last.checked_add(1).expect("action handles exhausted");
            registry.last
        };
        let mut payload = Box::new(EeScreensGaFields::zeroed(kind));
        payload.data.owner = id;
        payload.data.poll = TimePoll::new(10);
        payload.set_defaults();
        configure(&mut payload);
        REGISTRY.lock().unwrap().actions.insert(id, Entry { references: 1, payload: Some(payload) });
        Self(id)
    }

    /// Another reference to the live action `id`.
    pub(crate) fn held(id: usize) -> Self {
        retain(id);
        Self(id)
    }

    /// Transfer this reference to an older caller that explicitly releases its ID.
    pub(crate) fn into_handle(mut self) -> usize {
        core::mem::take(&mut self.0)
    }

    pub(crate) fn handle(&self) -> usize {
        self.0
    }

    /// Give the reference back now. The last one frees what the action holds in the world, which a drop leaves to
    /// the next world command.
    pub(crate) fn release(self, sim_world: &mut ee_sim::World) {
        release(self.into_handle(), sim_world);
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
        action.data.players.extend(players.iter().filter_map(|&slot| ee_sim::ids::PlayerId::from_index(slot as usize)));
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
        // the editor's jobs copy the handle while the action is filled in
        let mut seen = 0;
        let filled = GameAction::new_with(ActionKind::Scroll, |fields| seen = fields.data.owner);
        assert_eq!(seen, filled.handle());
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
        let (posted, ready) = std::sync::mpsc::channel();
        let producer = std::thread::spawn(move || {
            let owner = GameAction::new_with(ActionKind::Build, |fields| fields.mTechnology = 37);
            super::retain(owner.handle());
            posted.send(owner.handle()).unwrap();
        });
        let id = ready.recv().unwrap();
        producer.join().unwrap();
        assert_eq!(super::with_fields(id, |r| r.mTechnology), Some(37));
        super::release(id, sim_world);
        assert!(super::with_fields(id, |_| ()).is_none());
    }

    /// The thread that asked for an action in use on another thread waited for it, whatever it held itself.
    #[test]
    fn an_action_in_use_on_another_thread_is_refused_and_not_waited_for() {
        let owner = GameAction::new(ActionKind::Build);
        let id = owner.handle();
        let fields = owner.fields();
        assert!(std::thread::spawn(move || super::with_fields(id, |_| ()).is_none()).join().unwrap());
        drop(fields);
        assert!(std::thread::spawn(move || super::with_fields(id, |_| ()).is_some()).join().unwrap());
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
