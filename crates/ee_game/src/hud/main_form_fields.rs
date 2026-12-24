//! The registered HUD owns its fields and command group, on the UI thread. Short uses
//! end before a game callback can replace either record.

use crate::gamecpp::game_actions_cpp_host::GameAction;
use crate::ui_runtime::world_form::FormKey;
use core::num::NonZeroUsize;
use std::cell::{Cell, RefCell};
use std::sync::atomic::{AtomicUsize, Ordering};

use crate::input::mouse_modes::{EeScreensBuildGateFields, EeScreensBuildWallFields, MouseMode, Placement};

pub(crate) struct RustMainGameForm {
    pub(crate) owner: &'static crate::sim_world::WorldCell,
    pub(crate) session: std::sync::Arc<ee_sim::world::game_hooks::SharedWorld>,
    wall: Placement<EeScreensBuildWallFields>,
    pub(crate) gate: Placement<EeScreensBuildGateFields>,
    fields: RefCell<EeScreensMainFormFields>,
    // Released when the form goes (`retire`).
    actions: RefCell<EeScreensMainFormObjects>,
    poll: RefCell<Option<ee_base::time::TimePoll>>,
    /// The edge scroll.
    scroll: RefCell<Option<GameAction>>,
    shortcuts: RefCell<Option<Box<crate::input::hud_shortcuts::Groups>>>,
    /// The developer tool.
    unit_hack: RefCell<Option<Box<crate::hud::unit_hack_calls::UnitHackState>>>,
    group: RefCell<Option<EEUIFMGMainGroup>>,
    /// The command panel's key.
    group_key: Cell<Option<PanelKey>>,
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
        self.group_key.get()
    }

    /// Release the actions now: a caller may hold the form a little longer.
    pub(crate) fn retire(&self) {
        self.owner.ui.set_cinematic_mode(false);
        self.actions.take();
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
    let mut fields = hud.fields.borrow_mut();
    Some(f(&mut fields, hud.owner, &hud.session))
}

pub(crate) fn with_poll<R>(
    form: Option<FormKey>,
    f: impl FnOnce(&mut Option<ee_base::time::TimePoll>) -> R,
) -> Option<R> {
    let state = crate::ui_runtime::world_form::find(form)?;
    let mut poll = state.hud.as_ref()?.poll.borrow_mut();
    Some(f(&mut poll))
}

/// The edge scroll's slot (`mScroll`). `f` must not come back to it.
pub(crate) fn with_scroll<R>(form: Option<FormKey>, f: impl FnOnce(&mut Option<GameAction>) -> R) -> Option<R> {
    let state = crate::ui_runtime::world_form::find(form)?;
    let mut scroll = state.hud.as_ref()?.scroll.borrow_mut();
    Some(f(&mut scroll))
}

/// A local-player simulation update can rebuild command shortcuts.
pub(crate) fn with_shortcuts<R>(
    form: Option<FormKey>,
    f: impl FnOnce(&mut Option<Box<crate::input::hud_shortcuts::Groups>>) -> R,
) -> Option<R> {
    let state = crate::ui_runtime::world_form::find(form)?;
    let mut shortcuts = state.hud.as_ref()?.shortcuts.borrow_mut();
    Some(f(&mut shortcuts))
}

/// Only for the transfer. The tool's callbacks may reenter or replace the HUD.
pub(crate) fn with_unit_hack_slot<R>(
    form: Option<FormKey>,
    f: impl FnOnce(&mut Option<Box<crate::hud::unit_hack_calls::UnitHackState>>) -> R,
) -> Option<R> {
    let state = crate::ui_runtime::world_form::find(form)?;
    let mut slot = state.hud.as_ref()?.unit_hack.borrow_mut();
    Some(f(&mut slot))
}

/// The HUD's actions. `f` must not come back to them: an action that calls the game is taken out of its slot first.
pub(crate) fn with_objects<R>(form: Option<FormKey>, f: impl FnOnce(&mut EeScreensMainFormObjects) -> R) -> Option<R> {
    let state = crate::ui_runtime::world_form::find(form)?;
    let mut actions = state.hud.as_ref()?.actions.borrow_mut();
    Some(f(&mut actions))
}

/// Change or read the action in `slot`, `None` while there is none. As in [`with_objects`].
pub(crate) fn edit_action<R>(
    form: Option<FormKey>,
    slot: fn(&mut EeScreensMainFormObjects) -> &mut Option<GameAction>,
    f: impl FnOnce(&mut GameAction) -> R,
) -> Option<R> {
    with_objects(form, |actions| slot(actions).as_mut().map(f)).flatten()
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
    let mut slot = hud.group.borrow_mut();
    let key = create.then(PanelKey::fresh);
    *slot =
        create.then(|| EEUIFMGMainGroup { owner: state.key(), fields: Default::default(), status: Default::default() });
    if let Some(group) = slot.as_ref() {
        hud.owner.ui.register_panel(&group.fields.reset);
    }
    hud.group_key.set(key);
}

pub(crate) fn with_group<R>(key: PanelKey, f: impl FnOnce(&mut EEUIFMGMainGroup) -> R) -> Option<R> {
    let state = crate::ui_runtime::world_form::group_owner(key)?;
    let hud = state.hud.as_ref()?;
    let mut group = hud.group.borrow_mut();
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
    pub ui_state: MouseMode,
    /// the background media (-1: none)
    /// the controls the main panel shows, and which panel that is
    pub entity_group: Option<crate::hud::main_form::ControlGroup>,
    pub current_group: crate::hud::main_form::MainPanel,
    /// the poll's elapsed time
    pub elapsed: u32,
    pub hot_key_mode: crate::hud::main_form::HotKeyMode,
    pub is_cursor_locked: bool,
    pub shift_orders: crate::input::mouse_modes::ShiftOrders,
    pub refresh_group: bool,
    pub b5f0: bool,
    pub b5f1: bool,
}

/// Actions owned by the HUD's UI thread.
#[derive(Debug, Default)]
pub struct EeScreensMainFormObjects {
    /// What each kind of order keeps from one post to the next (the edge scroll's: [`with_scroll`]).
    pub(crate) mouse_click: Option<GameAction>,
    pub(crate) lasso: Option<GameAction>,
    pub(crate) build: Option<GameAction>,
    pub(crate) calamity: Option<GameAction>,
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
pub type StatusFields = std::rc::Rc<RefCell<EeScreensStatusBoxFields>>;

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
    pub mode: crate::hud::command_panel::PanelMode,
    /// the shown unit's hit points, id and the previous id
    pub hit_points: i32,
    pub unit_id: u32,
    pub previous_id: u32,
    pub l1c: i32,
    /// the unit class's `l294`
    pub l20: i32,
    /// a unit is shown; the group was reset (`Reset`)
    pub has_unit: bool,
    pub reset: std::sync::Arc<crate::ui_runtime::ui_posts::PanelReset>,
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::hud::command_panel::PanelMode;
    use crate::input::mouse_modes::MouseHost;

    #[test]
    fn the_hud_timer_counts_whole_periods_until_the_form_is_gone() {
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
        for (now, expected) in [(209, 0), (210, 1), (610, 2)] {
            assert_eq!(with_poll(address, |p| p.as_mut().unwrap().poll_at(at(now))), Some(expected));
        }
        assert_eq!(with_poll(address, |p| p.as_mut().unwrap().poll_at(at(809))), Some(0));
        assert_eq!(with_poll(address, |p| p.as_mut().unwrap().poll_at(at(810))), Some(1));
        crate::ui_runtime::world_form::get(form).unwrap().unregister();
        assert!(with_poll(address, |_| ()).is_none());
    }

    /// The edge scroll is made with the form, gets its edges when the form is activated, and is updated each frame.
    #[test]
    fn the_edge_scroll_follows_the_form() {
        // ui14a_direct::mf_scroll_new and ui15a_direct::mf_scroll_set_edges, without their hosts
        use crate::commands::game_actions::ActionKind;
        use ee_base::math::types::GeRectangle;
        let form = crate::ui_runtime::world_form::register_hud(
            crate::ui_runtime::world_form::FormSpec { form_id: crate::iced_ui::FORM_MAIN_GAME, ..Default::default() },
            crate::sim_world::cell(),
            Default::default(),
        );
        let address = Some(form);
        let set_edges = |right: f32, bottom: f32| {
            let edges = GeRectangle { bottom, left: 0.0, right, top: 0.0 };
            with_scroll(address, |slot| slot.as_mut().map(|scroll| scroll.data.edges = edges)).flatten()
        };
        let edges = || with_scroll(address, |slot| slot.as_ref().map(|s| (s.data.edges.right, s.data.edges.bottom)));
        assert_eq!(set_edges(1.0, 1.0), None);
        with_scroll(address, |slot| *slot = Some(GameAction::new(ActionKind::Scroll))).unwrap();
        // the activation after a resize moves the edges
        for (right, bottom) in [(1023.0, 767.0), (1439.0, 899.0)] {
            set_edges(right, bottom).unwrap();
            assert_eq!(edges(), Some(Some((right, bottom))));
        }
        crate::ui_host::obj_direct::mfb_scroll_dereference(address);
        assert_eq!(edges(), Some(None));
        crate::ui_runtime::world_form::get(form).unwrap().unregister();
        assert_eq!(edges(), None);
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
        gate(address).unwrap().set(|g| g.wall_type = Some(ee_sim::ids::ClassId::new(12)));
        with_fields(address, |f| f.refresh_group = true).unwrap();
        // another thread has no forms at all
        assert!(std::thread::spawn(move || with_fields(address, |_| ()).is_none()).join().unwrap());
        assert_eq!(placement.snapshot().wall_type, Some(ee_sim::ids::ClassId::new(12)));
        assert_eq!(with_fields(address, |f| f.refresh_group), Some(true));
        assert_eq!(with_shortcuts(address, |keys| keys.is_none()), Some(true));
        let scope = crate::sim_world::WorldScope::read();
        let mut call = crate::hud::hud_direct::FormCallHead::new(&scope);
        call.o.form = Some(form);
        assert_eq!(call.with_fields(|fields| fields.elapsed), Some(0));
        assert!(call.owner.is_some());
        assert!(call.session.is_some());
        replace_group(address, true);
        let first = main_group_key(address).unwrap();
        let old_reset = with_group(first, |g| g.fields.reset.clone()).unwrap();
        old_reset.set(false);
        let status = with_group(first, |g| {
            assert_eq!(g.owner, form);
            g.fields.mode = PanelMode::Market;
            g.status.clone()
        })
        .unwrap();
        replace_group(address, true);
        assert!(with_registered_fields(address, |_, _, live| std::sync::Arc::ptr_eq(live, &session)).unwrap());
        let second = main_group_key(address).unwrap();
        assert_ne!(first, second);
        with_group(second, |g| g.fields.reset.set(false)).unwrap();
        crate::sim_world::cell().ui.reset_panel();
        assert_eq!(with_group(second, |g| g.fields.reset.pending()), Some(true));
        assert!(!old_reset.pending());
        assert!(with_group(first, |_| ()).is_none());
        assert_eq!(with_group(second, |g| g.fields.mode), Some(PanelMode::None));
        status.borrow_mut().icon_count = 4;
        assert_eq!(with_group(second, |g| g.status.borrow().icon_count), Some(0));
        replace_group(address, false);
        assert!(with_group(second, |_| ()).is_none());
        crate::ui_runtime::world_form::get(form).unwrap().unregister();
        let mut stale = crate::hud::hud_direct::FormCallHead::new(&scope);
        stale.o.form = Some(form);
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
    fn a_retired_hud_has_no_actions() {
        use crate::commands::game_actions::ActionKind;
        use ee_sim::ids::TechnologyId;
        let form = crate::ui_runtime::world_form::register_hud(
            crate::ui_runtime::world_form::FormSpec { form_id: crate::iced_ui::FORM_MAIN_GAME, ..Default::default() },
            crate::sim_world::cell(),
            Default::default(),
        );
        let key = Some(form);
        let technology = |key| edit_action(key, |o| &mut o.build, |build| build.technology);
        assert_eq!(technology(key).flatten(), None);
        let build = || GameAction::new_with(ActionKind::Build, |build| build.technology = Some(TechnologyId::new(47)));
        with_objects(key, |o| o.build = Some(build())).unwrap();
        assert_eq!(technology(key).flatten(), Some(TechnologyId::new(47)));
        // the panel of another kind of order keeps its own
        assert_eq!(edit_action(key, |o| &mut o.calamity, |_| ()), None);
        let state = crate::ui_runtime::world_form::get(form).unwrap();
        state.hud.as_ref().unwrap().retire();
        assert_eq!(technology(key).flatten(), None);
        state.unregister();
        assert!(with_objects(key, |_| ()).is_none());
    }
}
