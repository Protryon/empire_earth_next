//! The registered HUD owns its fields and command group. Short accesses
//! release the lock before a game callback can replace either record.
#![allow(non_snake_case)]

use crate::ui_runtime::world_form::FormKey;
use core::num::NonZeroUsize;
use std::sync::atomic::{AtomicUsize, Ordering};
use std::sync::Mutex;

use crate::input::mouse_modes::{EeScreensBuildGateFields, EeScreensBuildWallFields, MouseMode, Placement};

pub(crate) struct RustMainGameForm {
    pub(crate) owner: &'static crate::sim_world::WorldCell,
    pub(crate) session: std::sync::Arc<ee_sim::world::game_hooks::SharedWorld>,
    wall: Placement<EeScreensBuildWallFields>,
    pub(crate) gate: Placement<EeScreensBuildGateFields>,
    fields: Mutex<EeScreensMainFormFields>,
    // The UI thread's, which releases them when the form goes (`retire`).
    actions: Mutex<EeScreensMainFormObjects>,
    // The UI starts the status timer. CopyData polls it from the graphics thread.
    poll: Mutex<Option<ee_base::time::TimePoll>>,
    // The UI makes the edge scroll and sets its edges. CopyData updates it from the graphics thread.
    scroll: Mutex<crate::gamecpp::game_actions_cpp_host::GameAction>,
    shortcuts: Mutex<Option<Box<crate::input::hud_shortcuts::Groups>>>,
    // The UI creates the developer tool. World activation fills its lists on another thread.
    unit_hack: Mutex<Option<Box<crate::hud::unit_hack_calls::UnitHackState>>>,
    group: Mutex<Option<EEUIFMGMainGroup>>,
    /// The command panel's key, 0 for none.
    group_key: AtomicUsize,
}

impl RustMainGameForm {
    pub(crate) fn new(
        owner: &'static crate::sim_world::WorldCell,
        session: std::sync::Arc<ee_sim::world::game_hooks::SharedWorld>,
    ) -> Self {
        Self {
            owner,
            session,
            wall: Placement::new(EeScreensBuildWallFields::new(false)),
            gate: Placement::new(EeScreensBuildGateFields::new(false)),
            fields: Default::default(),
            actions: Default::default(),
            poll: Default::default(),
            scroll: Default::default(),
            shortcuts: Default::default(),
            unit_hack: Default::default(),
            group: Default::default(),
            group_key: Default::default(),
        }
    }

    pub(crate) fn panel(&self) -> Option<PanelKey> {
        NonZeroUsize::new(self.group_key.load(Ordering::Acquire)).map(PanelKey)
    }

    /// Release the actions now, on the UI thread: another thread may hold the form a little longer.
    pub(crate) fn retire(&self) {
        let actions = core::mem::take(&mut *self.actions.lock().unwrap_or_else(|e| e.into_inner()));
        drop(actions);
    }
}

/// A simulation-driven mode change may terminate a live placement.
pub(crate) fn wall(form: Option<FormKey>) -> Option<Placement<EeScreensBuildWallFields>> {
    Some(crate::ui_runtime::world_form::find(form)?.hud.as_ref()?.wall.clone())
}

pub(crate) fn gate(form: Option<FormKey>) -> Option<Placement<EeScreensBuildGateFields>> {
    Some(crate::ui_runtime::world_form::find(form)?.hud.as_ref()?.gate.clone())
}

pub(crate) fn with_fields<R>(form: Option<FormKey>, f: impl FnOnce(&mut EeScreensMainFormFields) -> R) -> Option<R> {
    with_registered_fields(form, |fields, _, _| f(fields))
}

/// Retain the same session across a form call, even if reentry replaces the HUD.
pub(crate) fn with_registered_fields<R>(
    form: Option<FormKey>,
    f: impl FnOnce(
        &mut EeScreensMainFormFields,
        &'static crate::sim_world::WorldCell,
        &std::sync::Arc<ee_sim::world::game_hooks::SharedWorld>,
    ) -> R,
) -> Option<R> {
    let state = crate::ui_runtime::world_form::find(form)?;
    let hud = state.hud.as_ref()?;
    let mut fields = hud.fields.lock().unwrap_or_else(|e| e.into_inner());
    Some(f(&mut fields, hud.owner, &hud.session))
}

pub(crate) fn with_poll<R>(
    form: Option<FormKey>,
    f: impl FnOnce(&mut Option<ee_base::time::TimePoll>) -> R,
) -> Option<R> {
    let state = crate::ui_runtime::world_form::find(form)?;
    let mut poll = state.hud.as_ref()?.poll.lock().unwrap_or_else(|e| e.into_inner());
    Some(f(&mut poll))
}

/// The edge scroll's slot (`mScroll`), shared by the UI thread that makes it and the graphics thread whose CopyData
/// updates it. Keep `f` short: it runs under the slot's lock.
pub(crate) fn with_scroll<R>(
    form: Option<FormKey>,
    f: impl FnOnce(&mut crate::gamecpp::game_actions_cpp_host::GameAction) -> R,
) -> Option<R> {
    let state = crate::ui_runtime::world_form::find(form)?;
    let mut scroll = state.hud.as_ref()?.scroll.lock().unwrap_or_else(|e| e.into_inner());
    Some(f(&mut scroll))
}

/// A local-player simulation update can rebuild command shortcuts.
pub(crate) fn with_shortcuts<R>(
    form: Option<FormKey>,
    f: impl FnOnce(&mut Option<Box<crate::input::hud_shortcuts::Groups>>) -> R,
) -> Option<R> {
    let state = crate::ui_runtime::world_form::find(form)?;
    let mut shortcuts = state.hud.as_ref()?.shortcuts.lock().unwrap_or_else(|e| e.into_inner());
    Some(f(&mut shortcuts))
}

/// Keep the lock only for the transfer. The tool's callbacks may reenter or replace the HUD.
pub(crate) fn with_unit_hack_slot<R>(
    form: Option<FormKey>,
    f: impl FnOnce(&mut Option<Box<crate::hud::unit_hack_calls::UnitHackState>>) -> R,
) -> Option<R> {
    let state = crate::ui_runtime::world_form::find(form)?;
    let mut slot = state.hud.as_ref()?.unit_hack.lock().unwrap_or_else(|e| e.into_inner());
    Some(f(&mut slot))
}

/// The HUD's actions. Take or share an action first: its record is not used under this lock.
pub(crate) fn with_objects<R>(form: Option<FormKey>, f: impl FnOnce(&mut EeScreensMainFormObjects) -> R) -> Option<R> {
    let state = crate::ui_runtime::world_form::find(form)?;
    let mut actions = state.hud.as_ref()?.actions.lock().unwrap_or_else(|e| e.into_inner());
    Some(f(&mut actions))
}

/// A reference to the action `slot` picks, `None` while there is none.
pub(crate) fn action(
    form: Option<FormKey>,
    slot: fn(&EeScreensMainFormObjects) -> &crate::gamecpp::game_actions_cpp_host::GameAction,
) -> Option<crate::gamecpp::game_actions_cpp_host::GameAction> {
    with_objects(form, |actions| slot(actions).share()).filter(|action| action.handle() != 0)
}

/// A command panel, distinct from the one that replaces it on the same form.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) struct PanelKey(NonZeroUsize);

impl PanelKey {
    fn fresh() -> Self {
        static NEXT: AtomicUsize = AtomicUsize::new(1);
        Self(NonZeroUsize::new(NEXT.fetch_add(1, Ordering::Relaxed)).expect("panel identity space exhausted"))
    }

    #[cfg(test)]
    pub(crate) fn numbered(number: usize) -> Self {
        Self(NonZeroUsize::new(number).unwrap())
    }
}

/// The form's command panel, if it has one. A panel that replaces another gets a new key.
pub(crate) fn main_group_key(form: Option<FormKey>) -> Option<PanelKey> {
    crate::ui_runtime::world_form::find(form)?.hud.as_ref()?.panel()
}

pub(crate) fn replace_group(form: Option<FormKey>, create: bool) {
    let Some(state) = crate::ui_runtime::world_form::find(form) else { return };
    let Some(hud) = state.hud.as_ref() else { return };
    let mut slot = hud.group.lock().unwrap_or_else(|e| e.into_inner());
    let key = create.then(PanelKey::fresh);
    *slot =
        create.then(|| EEUIFMGMainGroup { owner: state.key(), fields: Default::default(), status: Default::default() });
    if let Some(group) = slot.as_ref() {
        hud.owner.ui.register_panel(&group.fields.mReset);
    }
    hud.group_key.store(key.map_or(0, |key| key.0.get()), Ordering::Release);
}

pub(crate) fn with_group<R>(key: PanelKey, f: impl FnOnce(&mut EEUIFMGMainGroup) -> R) -> Option<R> {
    let state = crate::ui_runtime::world_form::group_owner(key)?;
    let hud = state.hud.as_ref()?;
    let mut group = hud.group.lock().unwrap_or_else(|e| e.into_inner());
    if hud.panel() != Some(key) {
        return None;
    }
    Some(f(group.as_mut()?))
}

/// `EEUIFMainGame`'s plain members (ee/EEUIFMainGame.h), in the class's order.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct EeScreensMainFormFields {
    /// the keyboard and mouse modes of each interface state (2: the cinematic's keys)
    /// the interface state (5: gate, 6: wall, 0x11: no scrolling)
    pub mUIState: MouseMode,
    /// the background media (-1: none)
    pub mMediaID: i32,
    /// the controls the main panel shows, and which panel that is
    pub mEntityGroup: Option<crate::hud::main_form::ControlGroup>,
    pub mCurrentGroup: crate::hud::main_form::MainPanel,
    /// the poll's elapsed time
    pub mElapsed: u32,
    pub mHotKeyMode: crate::hud::main_form::HotKeyMode,
    pub mIsCursorLocked: bool,
    pub mRefreshGroup: bool,
    pub mB5F0: bool,
    pub mB5F1: bool,
    pub mInfoBlinking: bool,
    pub mIsButtonBlinking: bool,
}

/// Actions owned by the HUD's UI thread.
#[derive(Debug, Default)]
pub struct EeScreensMainFormObjects {
    /// Each action slot holds the initial reference until released or replaced (the edge scroll's is shared:
    /// [`with_scroll`]).
    pub(crate) mMouseClick: crate::gamecpp::game_actions_cpp_host::GameAction,
    pub(crate) mLasso: crate::gamecpp::game_actions_cpp_host::GameAction,
    pub(crate) mBuild: crate::gamecpp::game_actions_cpp_host::GameAction,
    pub(crate) mCalamity: crate::gamecpp::game_actions_cpp_host::GameAction,
}

#[derive(Debug)]
#[allow(clippy::upper_case_acronyms)]
pub(crate) struct EEUIFMGMainGroup {
    pub(crate) fields: EeScreensMainGroupFields,
    pub(crate) owner: FormKey,
    pub(crate) status: StatusFields,
}

/// Fill and Refresh share these slots. A nested callback can replace the group
/// while a previous update still has its own reference to the slots.
pub type StatusFields = std::sync::Arc<std::sync::Mutex<EeScreensStatusBoxFields>>;

/// The status plan retains the attribute slots between Fill and Refresh. The rendered
/// controls and their labels live entirely in the HUD or editor model.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct EeScreensStatusBoxFields {
    /// The icon that shows each attribute.
    pub icons: [Option<u32>; 14],
    pub icon_count: u32,
    pub armor_icon_count: u32,
    /// The carried resource has the icon after the attributes'.
    pub resource_shown: bool,
}

/// Only the reset flag is shared with simulation, through a weak registration.
#[derive(Debug, Default)]
pub struct EeScreensMainGroupFields {
    pub mMode: crate::hud::command_panel::PanelMode,
    /// the shown unit's hit points, id and the previous id
    pub mHitPoints: i32,
    pub mUnitID: u32,
    pub mPreviousID: u32,
    pub mL1C: i32,
    /// the unit class's `mL294`
    pub mL20: i32,
    /// a unit is shown; the group was reset (`Reset`)
    pub mHasUnit: bool,
    pub mReset: std::sync::Arc<crate::ui_runtime::ui_posts::PanelReset>,
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::hud::command_panel::PanelMode;
    use crate::input::mouse_modes::MouseHost;

    #[test]
    fn graphics_thread_polls_the_hud_timer_started_on_the_ui_thread() {
        /// The counter at `ms` milliseconds.
        fn at(ms: i64) -> i64 {
            ms * ee_base::plat_core::time::COUNTER_FREQUENCY / 1000
        }
        let form = crate::ui_runtime::world_form::register_hud(
            crate::ui_runtime::world_form::FormSpec { form_id: crate::iced_ui::FORM_MAIN_GAME, ..Default::default() },
            crate::sim_world::cell(),
            Default::default(),
        );
        let address = Some(form);
        with_poll(address, |slot| {
            assert!(slot.is_none());
            slot.insert(ee_base::time::TimePoll::new(200)).start_at(at(10));
        })
        .unwrap();
        std::thread::scope(|s| {
            s.spawn(|| {
                for (now, expected) in [(209, 0), (210, 1), (610, 2)] {
                    assert_eq!(with_poll(address, |p| p.as_mut().unwrap().poll_at(at(now))), Some(expected));
                }
            });
        });
        assert_eq!(with_poll(address, |p| p.as_mut().unwrap().poll_at(at(809))), Some(0));
        assert_eq!(with_poll(address, |p| p.as_mut().unwrap().poll_at(at(810))), Some(1));
        crate::ui_runtime::world_form::get(form).unwrap().unregister();
        assert!(with_poll(address, |_| ()).is_none());
    }

    /// The edge scroll is made and given its edges by the UI thread (the form's construction and activation) and
    /// updated by CopyData on the graphics thread: when its slot was thread-local, the graphics thread never found it
    /// and the camera never scrolled at the screen's edges.
    #[test]
    fn graphics_thread_reaches_the_edge_scroll_made_on_the_ui_thread() {
        // ui14a_direct::mf_scroll_new, ui15a_direct::mf_scroll_set_edges (UI thread) and ui14a_direct::mf_scroll
        // (graphics thread), without their FFI hosts
        use crate::commands::game_actions::ActionKind;
        use crate::gamecpp::game_actions_cpp_host::{with_fields as action, GameAction};
        use ee_base::math::types::GeRectangle;
        let set_edges = |address: Option<FormKey>, right: f32, bottom: f32| {
            let handle = with_scroll(address, |slot| slot.handle()).unwrap();
            action(handle, |r| r.data.edges = GeRectangle { bottom, left: 0.0, right, top: 0.0 }).unwrap();
        };
        let graphics_edges = |address: Option<FormKey>| {
            std::thread::spawn(move || {
                let scroll = with_scroll(address, |slot| slot.share()).expect("the HUD's scroll slot");
                (scroll.handle(), action(scroll.handle(), |r| r.data.edges))
            })
            .join()
            .unwrap()
        };
        let form = crate::ui_runtime::world_form::register_hud(
            crate::ui_runtime::world_form::FormSpec { form_id: crate::iced_ui::FORM_MAIN_GAME, ..Default::default() },
            crate::sim_world::cell(),
            Default::default(),
        );
        let address = Some(form);
        assert_eq!(with_scroll(address, |slot| slot.handle()), Some(0));
        drop(with_scroll(address, |slot| core::mem::replace(slot, GameAction::new(ActionKind::Scroll))));
        set_edges(address, 1023.0, 767.0);
        let (handle, edges) = graphics_edges(address);
        assert_ne!(handle, 0);
        assert_eq!(edges, Some(GeRectangle { bottom: 767.0, left: 0.0, right: 1023.0, top: 0.0 }));
        // the activation after a resize moves the edges the graphics thread sees
        set_edges(address, 1439.0, 899.0);
        assert_eq!(graphics_edges(address).1.map(|e| (e.right, e.bottom)), Some((1439.0, 899.0)));
        // a shared reference outlives the slot's release, which empties the slot
        let shared = with_scroll(address, |slot| slot.share()).unwrap();
        crate::ui_host::obj_direct::mfb_scroll_dereference(address);
        assert_eq!(with_scroll(address, |slot| slot.handle()), Some(0));
        assert!(action(shared.handle(), |_| ()).is_some());
        drop(shared);
        assert!(action(handle, |_| ()).is_none());
        crate::ui_runtime::world_form::get(form).unwrap().unregister();
        assert!(with_scroll(address, |_| ()).is_none());
    }

    #[test]
    fn replaced_and_removed_groups_never_resolve_to_a_new_panel() {
        let sim_world = &mut ee_sim::World::new();
        let session = std::sync::Arc::new(ee_sim::world::game_hooks::SharedWorld::default());
        let form = crate::ui_runtime::world_form::register_hud(
            crate::ui_runtime::world_form::FormSpec { form_id: crate::iced_ui::FORM_MAIN_GAME, ..Default::default() },
            crate::sim_world::cell(),
            session.clone(),
        );
        let address = Some(form);
        assert_eq!(main_group_key(address), None);
        assert_eq!(wall(address).unwrap().snapshot().start.x, -99.0);
        assert_eq!(gate(address).unwrap().snapshot().tile_x, -99);
        let placement = gate(address).unwrap();
        std::thread::spawn(move || {
            gate(address).unwrap().set(|g| g.wall_type = 12);
            with_fields(address, |f| f.mRefreshGroup = true).unwrap();
        })
        .join()
        .unwrap();
        assert_eq!(placement.snapshot().wall_type, 12);
        assert_eq!(with_fields(address, |f| f.mRefreshGroup), Some(true));
        assert_eq!(with_shortcuts(address, |keys| keys.is_none()), Some(true));
        let scope = crate::sim_world::WorldScope::read();
        let mut call = crate::hud::hud_direct::FormCallHead::new(&scope);
        call.o.mForm = Some(form);
        assert_eq!(call.with_fields(|fields| fields.mMediaID), Some(0));
        assert!(call.owner.is_some());
        assert!(call.session.is_some());
        replace_group(address, true);
        let first = main_group_key(address).unwrap();
        let old_reset = with_group(first, |g| g.fields.mReset.clone()).unwrap();
        old_reset.set(false);
        let status = with_group(first, |g| {
            assert_eq!(g.owner, form);
            g.fields.mMode = PanelMode::Market;
            g.status.clone()
        })
        .unwrap();
        replace_group(address, true);
        assert!(with_registered_fields(address, |_, _, live| std::sync::Arc::ptr_eq(live, &session)).unwrap());
        let second = main_group_key(address).unwrap();
        assert_ne!(first, second);
        with_group(second, |g| g.fields.mReset.set(false)).unwrap();
        crate::sim_world::cell().ui.reset_panel();
        assert_eq!(with_group(second, |g| g.fields.mReset.pending()), Some(true));
        assert!(!old_reset.pending());
        assert!(with_group(first, |_| ()).is_none());
        assert_eq!(with_group(second, |g| g.fields.mMode), Some(PanelMode::None));
        status.lock().unwrap().icon_count = 4;
        assert_eq!(with_group(second, |g| g.status.lock().unwrap().icon_count), Some(0));
        replace_group(address, false);
        assert!(with_group(second, |_| ()).is_none());
        crate::ui_runtime::world_form::get(form).unwrap().unregister();
        let mut stale = crate::hud::hud_direct::FormCallHead::new(&scope);
        stale.o.mForm = Some(form);
        assert!(stale.with_fields(|_| ()).is_none());
        let mut host = crate::ui_host::game_cpp::Fake::default();
        let direction =
            crate::hud::main_form_calls::Host { c: &mut host, rec: &mut stale }.preview_gate([0.0; 2], 42, sim_world);
        assert_eq!(direction, 42);
        assert!(host.calls().is_empty());
        assert!(stale.owner.is_none());
        assert!(stale.session.is_none());
        assert!(std::sync::Arc::ptr_eq(call.session.as_ref().unwrap(), &session));
        assert!(with_fields(address, |_| ()).is_none());
    }

    #[test]
    fn hud_starts_without_registered_actions() {
        let hud = EeScreensMainFormObjects::default();
        for action in [&hud.mMouseClick, &hud.mLasso, &hud.mBuild, &hud.mCalamity] {
            assert_eq!(action.handle(), 0);
        }
    }

    #[test]
    fn a_retired_hud_releases_its_actions() {
        use crate::commands::game_actions::ActionKind;
        use crate::gamecpp::game_actions_cpp_host::{with_fields, GameAction};
        let form = crate::ui_runtime::world_form::register_hud(
            crate::ui_runtime::world_form::FormSpec { form_id: crate::iced_ui::FORM_MAIN_GAME, ..Default::default() },
            crate::sim_world::cell(),
            Default::default(),
        );
        let key = Some(form);
        assert!(action(key, |o| &o.mBuild).is_none());
        with_objects(key, |o| o.mBuild = GameAction::new(ActionKind::Build)).unwrap();
        // a call that holds the action goes on without the slot
        let call = action(key, |o| &o.mBuild).unwrap();
        let handle = call.handle();
        let state = crate::ui_runtime::world_form::get(form).unwrap();
        state.unregister();
        state.hud.as_ref().unwrap().retire();
        assert!(with_objects(key, |_| ()).is_none());
        assert!(with_fields(handle, |_| ()).is_some());
        drop(call);
        assert!(with_fields(handle, |_| ()).is_none());
    }
}
