//! The registered HUD owns its fields and command group. Short accesses
//! release the lock before a game callback can replace either record.
#![allow(non_snake_case)]

use std::cell::RefCell;
use std::collections::BTreeMap;
use std::rc::Rc;
use std::sync::atomic::{AtomicUsize, Ordering};
use std::sync::Mutex;

use crate::hud::main_form::*;

use crate::input::mouse_modes::{EeScreensBuildGateFields, EeScreensBuildWallFields, Placement};

pub(crate) struct RustMainGameForm {
    pub(crate) owner: &'static crate::sim_world::WorldCell,
    pub(crate) session: std::sync::Arc<ee_sim::world::game_hooks::SharedWorld>,
    wall: Placement<EeScreensBuildWallFields>,
    pub(crate) gate: Placement<EeScreensBuildGateFields>,
    fields: Mutex<EeScreensMainFormFields>,
    // The UI starts the status timer. CopyData polls it from the graphics thread.
    poll: Mutex<Option<ee_base::time::TimePoll>>,
    // The UI makes the edge scroll and sets its edges. CopyData updates it from the graphics thread.
    scroll: Mutex<crate::gamecpp::game_actions_cpp_host::GameAction>,
    shortcuts: Mutex<Option<Box<crate::input::hud_shortcuts::Groups>>>,
    // The UI creates the developer tool. World activation fills its lists on another thread.
    unit_hack: Mutex<Option<Box<crate::hud::unit_hack_calls::UnitHackState>>>,
    group: Mutex<Option<EEUIFMGMainGroup>>,
    pub(crate) group_key: AtomicUsize,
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
            poll: Default::default(),
            scroll: Default::default(),
            shortcuts: Default::default(),
            unit_hack: Default::default(),
            group: Default::default(),
            group_key: Default::default(),
        }
    }
}

/// A simulation-driven mode change may terminate a live placement.
pub(crate) fn wall(form: usize) -> Option<Placement<EeScreensBuildWallFields>> {
    Some(crate::ui_runtime::world_form::get_by_key(form)?.hud.as_ref()?.wall.clone())
}

pub(crate) fn gate(form: usize) -> Option<Placement<EeScreensBuildGateFields>> {
    Some(crate::ui_runtime::world_form::get_by_key(form)?.hud.as_ref()?.gate.clone())
}

pub(crate) fn with_fields<R>(form: usize, f: impl FnOnce(&mut EeScreensMainFormFields) -> R) -> Option<R> {
    with_registered_fields(form, |fields, _, _| f(fields))
}

/// Retain the same session across a form call, even if reentry replaces the HUD.
pub(crate) fn with_registered_fields<R>(
    form: usize,
    f: impl FnOnce(
        &mut EeScreensMainFormFields,
        &'static crate::sim_world::WorldCell,
        &std::sync::Arc<ee_sim::world::game_hooks::SharedWorld>,
    ) -> R,
) -> Option<R> {
    let state = crate::ui_runtime::world_form::get_by_key(form)?;
    let hud = state.hud.as_ref()?;
    let mut fields = hud.fields.lock().unwrap_or_else(|e| e.into_inner());
    Some(f(&mut fields, hud.owner, &hud.session))
}

pub(crate) fn with_poll<R>(form: usize, f: impl FnOnce(&mut Option<ee_base::time::TimePoll>) -> R) -> Option<R> {
    let state = crate::ui_runtime::world_form::get_by_key(form)?;
    let mut poll = state.hud.as_ref()?.poll.lock().unwrap_or_else(|e| e.into_inner());
    Some(f(&mut poll))
}

/// The edge scroll's slot (`mScroll`), shared by the UI thread that makes it and the graphics thread whose CopyData
/// updates it. Keep `f` short: it runs under the slot's lock.
pub(crate) fn with_scroll<R>(
    form: usize,
    f: impl FnOnce(&mut crate::gamecpp::game_actions_cpp_host::GameAction) -> R,
) -> Option<R> {
    let state = crate::ui_runtime::world_form::get_by_key(form)?;
    let mut scroll = state.hud.as_ref()?.scroll.lock().unwrap_or_else(|e| e.into_inner());
    Some(f(&mut scroll))
}

/// A local-player simulation update can rebuild command shortcuts.
pub(crate) fn with_shortcuts<R>(
    form: usize,
    f: impl FnOnce(&mut Option<Box<crate::input::hud_shortcuts::Groups>>) -> R,
) -> Option<R> {
    let state = crate::ui_runtime::world_form::get_by_key(form)?;
    let mut shortcuts = state.hud.as_ref()?.shortcuts.lock().unwrap_or_else(|e| e.into_inner());
    Some(f(&mut shortcuts))
}

/// Keep the lock only for the transfer. The tool's callbacks may reenter or replace the HUD.
pub(crate) fn with_unit_hack_slot<R>(
    form: usize,
    f: impl FnOnce(&mut Option<Box<crate::hud::unit_hack_calls::UnitHackState>>) -> R,
) -> Option<R> {
    let state = crate::ui_runtime::world_form::get_by_key(form)?;
    let mut slot = state.hud.as_ref()?.unit_hack.lock().unwrap_or_else(|e| e.into_inner());
    Some(f(&mut slot))
}

thread_local! {
    // Only UI-thread actions live here.
    static OBJECTS: RefCell<BTreeMap<usize, Rc<RefCell<EeScreensMainFormObjects>>>> = const { RefCell::new(BTreeMap::new()) };
}

pub(crate) fn register_objects(form: usize) {
    let old = OBJECTS.with_borrow_mut(|all| all.insert(form, Default::default()));
    assert!(old.is_none(), "HUD objects registered twice");
}

pub(crate) fn remove_objects(form: usize) {
    let old = OBJECTS.with_borrow_mut(|all| all.remove(&form));
    drop(old);
}

/// Extract handles, owned values or snapshots before calling back into the game.
pub(crate) fn with_objects<R>(form: usize, f: impl FnOnce(&mut EeScreensMainFormObjects) -> R) -> Option<R> {
    let objects = OBJECTS.with_borrow(|all| all.get(&form).cloned())?;
    let mut objects = objects.borrow_mut();
    Some(f(&mut objects))
}

/// Only the identity travels through legacy command callbacks. Replacing a
/// group gives it a fresh identity even if the allocator reuses memory.
pub(crate) fn main_group_key(form: usize) -> usize {
    crate::ui_runtime::world_form::get_by_key(form)
        .and_then(|f| f.hud.as_ref().map(|hud| hud.group_key.load(Ordering::Acquire)))
        .unwrap_or(0)
}

pub(crate) fn replace_group(form: usize, create: bool) {
    static NEXT: AtomicUsize = AtomicUsize::new(1);
    let Some(state) = crate::ui_runtime::world_form::get_by_key(form) else { return };
    let Some(hud) = state.hud.as_ref() else { return };
    let mut slot = hud.group.lock().unwrap_or_else(|e| e.into_inner());
    let key = if create { NEXT.fetch_add(1, Ordering::Relaxed) } else { 0 };
    *slot = create.then(|| EEUIFMGMainGroup { owner: form, fields: Default::default(), status: Default::default() });
    if let Some(group) = slot.as_ref() {
        hud.owner.ui.register_panel(&group.fields.mReset);
    }
    hud.group_key.store(key, Ordering::Release);
}

pub(crate) fn with_group<R>(key: usize, f: impl FnOnce(&mut EEUIFMGMainGroup) -> R) -> Option<R> {
    let state = crate::ui_runtime::world_form::group_owner(key)?;
    let hud = state.hud.as_ref()?;
    let mut group = hud.group.lock().unwrap_or_else(|e| e.into_inner());
    if hud.group_key.load(Ordering::Acquire) != key {
        return None;
    }
    Some(f(group.as_mut()?))
}

/// `EEUIFMainGame`'s plain members (ee/EEUIFMainGame.h), in the class's order.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct EeScreensMainFormFields {
    /// the keyboard and mouse modes of each interface state (`EE_SCREENS_MF_MODE_*`; 2: the cinematic's keys)
    pub mKeyboardModes: [i32; 22],
    pub mMouseModes: [i32; 22],
    /// the interface state (5: gate, 6: wall, 0x11: no scrolling)
    pub mUIState: i32,
    /// the background media (-1: none)
    pub mMediaID: i32,
    /// the enabled entity group and the index into the panel groups
    pub mEntityGroup: i32,
    pub mCurrentGroup: u32,
    /// the poll's elapsed time
    pub mElapsed: u32,
    pub mHotKeyMode: u32,
    pub mEntityGroupSet: bool,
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
    pub(crate) owner: usize,
    pub(crate) status: StatusFields,
}

/// Fill and Refresh share these slots. A nested callback can replace the group
/// while a previous update still has its own reference to the slots.
pub type StatusFields = std::sync::Arc<std::sync::Mutex<EeScreensStatusBoxFields>>;

/// The status plan retains the attribute slots between Fill and Refresh. The rendered
/// controls and their labels live entirely in the HUD or editor model.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct EeScreensStatusBoxFields {
    pub mAttributes: [i32; 14],
    pub mAttributeCount: i32,
    pub mArmorAttributeCount: i32,
    pub mIsResourceShown: bool,
}

impl Default for EeScreensStatusBoxFields {
    fn default() -> Self {
        Self { mAttributes: [-1; 14], mAttributeCount: 0, mArmorAttributeCount: 0, mIsResourceShown: false }
    }
}

/// `EE_SCREENS_MF_OP_FIELD` (`set` None) or `SET_FIELD` (`set` the value) of the field `id` on the record: the
/// C++'s `member = (decltype(member))value; return (int64_t)member;`. None for a field the record does not hold
/// (the gate's direction, the wall's state, the tooltip shadow, the build's tech: the C++'s).
pub(crate) fn field(r: &mut EeScreensMainFormFields, id: i64, set: Option<i64>) -> Option<i64> {
    macro_rules! long {
        ($m:ident) => {{
            if let Some(v) = set {
                r.$m = v as i32;
            }
            r.$m as i64
        }};
    }
    macro_rules! ulong {
        ($m:ident) => {{
            if let Some(v) = set {
                r.$m = v as u32;
            }
            r.$m as i64
        }};
    }
    macro_rules! flag {
        ($m:ident) => {{
            if let Some(v) = set {
                r.$m = v != 0;
            }
            r.$m as i64
        }};
    }
    Some(match id {
        EE_SCREENS_MF_FIELD_STRINGS_CHANGED => 0, // The hidden diagnostic line is stored in the HUD model.
        EE_SCREENS_MF_FIELD_ELAPSED => ulong!(mElapsed),
        EE_SCREENS_MF_FIELD_REFRESH_GROUP => flag!(mRefreshGroup),
        EE_SCREENS_MF_FIELD_UI_STATE => long!(mUIState),
        EE_SCREENS_MF_FIELD_CURSOR_LOCKED => flag!(mIsCursorLocked),
        EE_SCREENS_MF_FIELD_INFO_BLINKING => flag!(mInfoBlinking),
        EE_SCREENS_MF_FIELD_BUTTON_BLINKING => flag!(mIsButtonBlinking),
        EE_SCREENS_MF_FIELD_ENTITY_GROUP => long!(mEntityGroup),
        EE_SCREENS_MF_FIELD_CURRENT_GROUP => ulong!(mCurrentGroup),
        EE_SCREENS_MF_FIELD_MEDIA_ID => long!(mMediaID),
        EE_SCREENS_MF_FIELD_ENTITY_GROUP_SET => flag!(mEntityGroupSet),
        EE_SCREENS_MF_FIELD_B5F0 => flag!(mB5F0),
        EE_SCREENS_MF_FIELD_HOT_KEY_MODE => ulong!(mHotKeyMode),
        _ => return None,
    })
}

/// The form host's ops on the record: the fields, and the modes' setters (`mMouseModes[a] = b`,
/// `mKeyboardModes[a] = b`); None for the host's others.
pub(crate) fn op(r: &mut EeScreensMainFormFields, op: u32, a: i64, b: i64) -> Option<i64> {
    match op {
        EE_SCREENS_MF_OP_FIELD => field(r, a, None),
        EE_SCREENS_MF_OP_SET_FIELD => field(r, a, Some(b)),
        EE_SCREENS_MF_OP_MOUSE_TEST => {
            r.mMouseModes[a as usize] = b as i32;
            Some(0)
        }
        EE_SCREENS_MF_OP_KEYBOARD_TEST => {
            r.mKeyboardModes[a as usize] = b as i32;
            Some(0)
        }
        _ => None,
    }
}

/// Only the reset flag is shared with simulation, through a weak registration.
#[derive(Debug, Default)]
pub struct EeScreensMainGroupFields {
    /// the mode: 0, 3, 4 (the market's unit type 0x321); 1, 2 tested
    pub mMode: i32,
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

    #[test]
    fn fields_keep_the_cpp_conversions() {
        let mut r = EeScreensMainFormFields::default();
        assert_eq!(op(&mut r, EE_SCREENS_MF_OP_SET_FIELD, EE_SCREENS_MF_FIELD_UI_STATE, 6), Some(6));
        assert_eq!(r.mUIState, 6);
        // a bool stores != 0 and answers 0 or 1
        assert_eq!(op(&mut r, EE_SCREENS_MF_OP_SET_FIELD, EE_SCREENS_MF_FIELD_CURSOR_LOCKED, 5), Some(1));
        assert!(r.mIsCursorLocked);
        // an unsigned long answers zero-extended, a long sign-extended
        assert_eq!(op(&mut r, EE_SCREENS_MF_OP_SET_FIELD, EE_SCREENS_MF_FIELD_ELAPSED, -1), Some(u32::MAX as i64));
        assert_eq!(op(&mut r, EE_SCREENS_MF_OP_SET_FIELD, EE_SCREENS_MF_FIELD_MEDIA_ID, -1), Some(-1));
        assert_eq!(op(&mut r, EE_SCREENS_MF_OP_FIELD, EE_SCREENS_MF_FIELD_MEDIA_ID, 0), Some(-1));
        assert_eq!(op(&mut r, EE_SCREENS_MF_OP_FIELD, EE_SCREENS_MF_FIELD_HOT_KEY_MODE, 0), Some(0));
        // the gate's direction and the others stay the C++'s
        assert_eq!(op(&mut r, EE_SCREENS_MF_OP_FIELD, EE_SCREENS_MF_FIELD_GATE_DIRECTION, 0), None);
        assert_eq!(op(&mut r, EE_SCREENS_MF_OP_FIELD, EE_SCREENS_MF_FIELD_TOOLTIP_SHADOW, 0), None);
        assert_eq!(op(&mut r, EE_SCREENS_MF_OP_MOUSE_TEST, 21, 4), Some(0));
        assert_eq!(op(&mut r, EE_SCREENS_MF_OP_KEYBOARD_TEST, 0, 2), Some(0));
        assert_eq!((r.mMouseModes[21], r.mKeyboardModes[0]), (4, 2));
        assert_eq!(op(&mut r, EE_SCREENS_MF_OP_POLL, 0, 0), None);
    }

    #[test]
    fn graphics_thread_polls_the_hud_timer_started_on_the_ui_thread() {
        use ee_base::time::{Clock, TimePoll, TimeState, TimeUnit};
        struct Millis(u32);
        impl Clock for Millis {
            fn counter_frequency(&self) -> i64 {
                0
            }
            fn counter_ticks(&self) -> i64 {
                unreachable!()
            }
            fn milliseconds(&self) -> u32 {
                self.0
            }
        }
        let form = crate::ui_runtime::world_form::register_hud(
            crate::ui_runtime::world_form::FormSpec { form_id: crate::iced_ui::FORM_MAIN_GAME, ..Default::default() },
            crate::sim_world::cell(),
            Default::default(),
        );
        let address = form.get();
        let time = TimeState::new();
        with_poll(address, |slot| {
            assert!(slot.is_none());
            *slot = Some(TimePoll::new(&time, &Millis(10), 200, TimeUnit::Milliseconds, true));
        })
        .unwrap();
        std::thread::scope(|s| {
            s.spawn(|| {
                for (now, expected) in [(209, 0), (210, 1), (610, 2)] {
                    assert_eq!(with_poll(address, |p| p.as_mut().unwrap().poll(&time, &Millis(now))), Some(expected));
                }
            });
        });
        assert_eq!(with_poll(address, |p| p.unwrap().start_time), Some(610));
        crate::ui_runtime::world_form::get(form).unwrap().unregister();
        remove_objects(address);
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
        let set_edges = |address: usize, right: f32, bottom: f32| {
            let handle = with_scroll(address, |slot| slot.handle()).unwrap();
            action(handle, |r| r.data.edges = GeRectangle { bottom, left: 0.0, right, top: 0.0 }).unwrap();
        };
        let graphics_edges = |address: usize| {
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
        let address = form.get();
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
        remove_objects(address);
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
        let address = form.get();
        assert_eq!(main_group_key(address), 0);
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
        call.o.mForm = form.get();
        assert_eq!(call.with_fields(|fields| op(fields, EE_SCREENS_MF_OP_PREVIEW_GATE, 0, 0)), Some(None));
        assert!(call.owner.is_some());
        assert!(call.session.is_some());
        replace_group(address, true);
        let first = main_group_key(address);
        let old_reset = with_group(first, |g| g.fields.mReset.clone()).unwrap();
        old_reset.set(false);
        let status = with_group(first, |g| {
            assert_eq!(g.owner, address);
            g.fields.mMode = 3;
            g.status.clone()
        })
        .unwrap();
        replace_group(address, true);
        assert!(with_registered_fields(address, |_, _, live| std::sync::Arc::ptr_eq(live, &session)).unwrap());
        let second = main_group_key(address);
        assert_ne!(first, second);
        with_group(second, |g| g.fields.mReset.set(false)).unwrap();
        crate::sim_world::cell().ui.reset_panel();
        assert_eq!(with_group(second, |g| g.fields.mReset.pending()), Some(true));
        assert!(!old_reset.pending());
        assert!(with_group(first, |_| ()).is_none());
        assert_eq!(with_group(second, |g| g.fields.mMode), Some(0));
        status.lock().unwrap().mAttributeCount = 4;
        assert_eq!(with_group(second, |g| g.status.lock().unwrap().mAttributeCount), Some(0));
        replace_group(address, false);
        assert!(with_group(second, |_| ()).is_none());
        crate::ui_runtime::world_form::get(form).unwrap().unregister();
        remove_objects(address);
        let mut stale = crate::hud::hud_direct::FormCallHead::new(&scope);
        stale.o.mForm = form.get();
        assert!(stale.with_fields(|_| ()).is_none());
        let mut host = crate::ui_host::game_cpp::Fake::default();
        let mut io = EeScreensMainFormIo { n: [42, 0], ..Default::default() };
        assert_eq!(
            crate::hud::main_form_calls::call(
                &mut host,
                &mut stale,
                EE_SCREENS_MF_OP_PREVIEW_GATE,
                0,
                0,
                &mut io,
                sim_world,
                crate::sim_world::cell()
            ),
            Some(0)
        );
        assert_eq!(io.n[0], 42);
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
    fn objects_are_released_without_retaining_a_registry_borrow() {
        let key = 0x1001;
        register_objects(key);
        with_objects(key, |o| {
            remove_objects(key);
            assert!(with_objects(key, |_| ()).is_none());
            assert_eq!(o.mBuild.handle(), 0);
        })
        .unwrap();
    }
}
