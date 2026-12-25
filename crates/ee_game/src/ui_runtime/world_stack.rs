//! Navigation for the HUD and scenario editor. Iced menu layers are tracked
//! separately. A covered world stays on the stack and reopens when uncovered.

mod layers;

use crate::ui_runtime::world_form::{self, Slot};
use ee_base::plat_ui::rect::UiRect;
use std::rc::Rc;
use world_form::{FormKey, WorldForm};

// Navigation keeps the registered owner alive through callbacks. A replacement
// with the same database ID is a different form.
#[derive(Clone)]
struct Layer(Rc<WorldForm>);

impl PartialEq for Layer {
    fn eq(&self, other: &Self) -> bool {
        self.0.key() == other.0.key()
    }
}
impl Eq for Layer {}

/// The world forms' places, a part of [`world_form::Forms`].
#[derive(Default)]
pub(super) struct State {
    stack: Vec<Layer>,
    visible: Vec<Layer>,
    covered: bool,
}

fn with<R>(f: impl FnOnce(&mut State) -> R) -> R {
    world_form::with_forms(|forms| f(&mut forms.stack))
}

/// Change which forms are on the stack, and tell the screens and the other threads.
fn change_stack(change: impl FnOnce(&mut State)) {
    let screens: Vec<_> = with(|state| {
        change(state);
        state.stack.iter().map(|layer| layer.0.screen()).collect()
    });
    #[cfg(not(test))]
    crate::iced_ui::publish_world_forms(screens);
    #[cfg(test)]
    let _ = screens;
}

pub(crate) fn current_key() -> Option<FormKey> {
    with(|state| state.stack.last().map(|layer| layer.0.key()))
}

pub(crate) fn current() -> Option<Rc<WorldForm>> {
    with(|state| state.stack.last().map(|layer| layer.0.clone()))
}

pub(crate) fn is_visible(form: Option<FormKey>) -> bool {
    with(|state| state.visible.iter().any(|layer| Some(layer.0.key()) == form))
}

pub(crate) fn visible_forms() -> Vec<Rc<WorldForm>> {
    with(|state| state.visible.iter().map(|layer| layer.0.clone()).collect())
}

pub(crate) fn stacked_forms() -> Vec<Rc<WorldForm>> {
    with(|state| state.stack.iter().map(|layer| layer.0.clone()).collect())
}

pub(crate) fn stack_snapshot() -> Vec<(Rc<WorldForm>, bool)> {
    with(|state| state.stack.iter().map(|layer| (layer.0.clone(), state.visible.contains(layer))).collect())
}

pub(crate) fn set_top_covered(covered: bool) {
    with(|state| state.covered = covered);
}

pub(crate) fn top_covered() -> bool {
    with(|state| state.covered)
}

pub(crate) fn reset() {
    let mut old = State::default();
    change_stack(|state| core::mem::swap(state, &mut old));
}

pub(crate) fn forget(form: FormKey) {
    change_stack(|state| {
        state.stack.retain(|layer| layer.0.key() != form);
        state.visible.retain(|layer| layer.0.key() != form);
    });
}

// Game code runs between the uses of the stack, and can query the same stack.
pub(crate) fn push(form: Option<FormKey>, sim_world: &mut ee_sim::World) {
    if let Some(form) = form.and_then(world_form::get) {
        layers::push(&mut Live, Layer(form), sim_world);
    }
}

pub(crate) fn pop(sim_world: &mut ee_sim::World) {
    layers::pop(&mut Live, sim_world);
}

pub(crate) fn pop_to(form: Option<FormKey>, sim_world: &mut ee_sim::World) {
    if let Some(form) = form.and_then(world_form::get) {
        layers::pop_to(&mut Live, Layer(form), sim_world);
    }
}

pub(crate) fn swap(form: Option<FormKey>, sim_world: &mut ee_sim::World) {
    if let Some(form) = form.and_then(world_form::get) {
        layers::swap_form(&mut Live, Layer(form), sim_world);
    }
}

struct Live;

impl Live {
    fn notify(&self, form: Layer, slot: Slot, sim_world: &mut ee_sim::World) {
        if form.0.registered() {
            let state = form.0;
            #[cfg(not(test))]
            state.dispatch(slot, sim_world);
            #[cfg(test)]
            match slot {
                Slot::Open => state.open(),
                Slot::Activate => state.activate(),
                Slot::Close | Slot::Deactivate => {}
            }
        }
    }
}

impl layers::StackHost for Live {
    type Form = Layer;
    fn stack_len(&self) -> usize {
        with(|state| state.stack.len())
    }
    fn stack(&self, i: usize) -> Layer {
        with(|state| state.stack[i].clone())
    }
    fn stack_push(&mut self, form: Layer) {
        change_stack(|state| state.stack.push(form));
    }
    fn stack_pop(&mut self) {
        change_stack(|state| drop(state.stack.pop()));
    }
    fn visible_len(&self) -> usize {
        with(|state| state.visible.len())
    }
    fn visible(&self, i: usize) -> Layer {
        with(|state| state.visible[i].clone())
    }
    fn visible_push(&mut self, form: Layer) {
        with(|state| state.visible.push(form));
    }
    fn visible_pop(&mut self) {
        with(|state| state.visible.pop());
    }
    fn visible_insert(&mut self, i: usize, form: Layer) {
        with(|state| state.visible.insert(i, form));
    }
    fn visible_erase(&mut self, i: usize) {
        with(|state| state.visible.remove(i));
    }
    fn rect(&self, form: Layer) -> UiRect {
        form.0.rectangle()
    }
    fn open(&mut self, form: Layer, sim_world: &mut ee_sim::World) {
        self.notify(form, Slot::Open, sim_world);
    }
    fn close(&mut self, form: Layer, sim_world: &mut ee_sim::World) {
        self.notify(form, Slot::Close, sim_world);
    }
    fn activate(&mut self, form: Layer, sim_world: &mut ee_sim::World) {
        self.notify(form, Slot::Activate, sim_world);
    }
    fn deactivate(&mut self, form: Layer, sim_world: &mut ee_sim::World) {
        self.notify(form, Slot::Deactivate, sim_world);
    }
    #[cfg(test)]
    fn forms_len(&self) -> usize {
        self.stack_len()
    }
    #[cfg(test)]
    fn forms(&self, i: usize) -> Layer {
        self.stack(i)
    }
    #[cfg(test)]
    fn form_id(&self, form: Layer) -> u32 {
        form.0.screen().number()
    }
    #[cfg(test)]
    fn relayout(&mut self, form: Layer, rect: UiRect) {
        form.0.set_rectangle(rect);
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::iced_ui::ScreenId;

    // World forms belong to the test thread, but the iced mailbox shares one menu stack.
    // Keep each navigation sequence together, including the final pop.
    static MENU_STACK: std::sync::Mutex<()> = std::sync::Mutex::new(());

    fn on_stack(form: Option<FormKey>) -> bool {
        stacked_forms().iter().any(|f| Some(f.key()) == form)
    }

    #[test]
    fn a_stale_event_cannot_reach_a_replacement_with_the_same_database_id() {
        let register = || world_form::register(ScreenId::Hud);
        let key = register();
        let queued = Some(key);
        let snapshot = world_form::get(key).unwrap();
        snapshot.unregister();
        let replacement = register();
        assert_ne!(key, replacement);
        assert!(world_form::find(queued).is_none());
        assert!(!snapshot.registered());
        snapshot.unregister();
        let live = world_form::get(replacement).unwrap();
        assert!(live.registered());
        live.unregister();
    }

    #[test]
    fn snapshots_preserve_stack_order_while_a_covering_world_hides_the_previous_one() {
        let sim_world = &mut ee_sim::World::new();
        let a = world_form::register(ScreenId::Hud);
        let b = world_form::register(ScreenId::ScenarioEditor);
        push(Some(a), sim_world);
        push(Some(b), sim_world);
        assert_eq!(current_key(), Some(b));
        assert!(on_stack(Some(a)) && !is_visible(Some(a)));
        assert!(is_visible(Some(b)));
        assert_eq!(
            stacked_forms().iter().map(|f| f.screen()).collect::<Vec<_>>(),
            [ScreenId::Hud, ScreenId::ScenarioEditor]
        );
        assert_eq!(visible_forms().iter().map(|f| f.screen()).collect::<Vec<_>>(), [ScreenId::ScenarioEditor]);
        assert_eq!(
            stack_snapshot().iter().map(|(f, visible)| (f.screen(), *visible)).collect::<Vec<_>>(),
            [(ScreenId::Hud, false), (ScreenId::ScenarioEditor, true)]
        );
        set_top_covered(true);
        assert!(top_covered());
        set_top_covered(false);
        pop_to(Some(a), sim_world);
        assert_eq!(visible_forms().iter().map(|f| f.screen()).collect::<Vec<_>>(), [ScreenId::Hud]);
        forget(a);
        assert!(stack_snapshot().is_empty());
        reset();
        world_form::get(a).unwrap().unregister();
        world_form::get(b).unwrap().unregister();
    }

    /// A restart from the pause menu swaps the game's form for the loading screen. Only the menu was replaced: when
    /// the load failed, the game's form was still there, read a player that was gone, and the game stopped.
    #[test]
    fn the_loading_screen_replaces_the_world_form_and_the_screens_over_it() {
        use crate::iced_ui::{current_form_is, nav_pop, nav_push};
        let _guard = MENU_STACK.lock().unwrap();
        let sim_world = &mut ee_sim::World::new();
        let game = world_form::register(ScreenId::Hud);
        push(Some(game), sim_world);
        assert!(nav_push(ScreenId::PauseMenu, sim_world));
        crate::ui_runtime::ui_game_calls::replace_game(ScreenId::Splash, sim_world);
        let left = on_stack(Some(game));
        assert!(current_form_is(ScreenId::Splash));
        assert!(nav_pop(sim_world));
        reset();
        world_form::get(game).unwrap().unregister();
        assert!(!left, "the game's form is still below the loading screen");
    }

    /// Who changes screens knows nothing of a mod's form over them: a swap would close that one instead.
    #[test]
    fn a_mods_form_goes_with_the_menu_under_it() {
        use crate::iced_ui::{close_top, nav_pop, nav_pop_mod_forms, nav_push, nav_top, navigate, ScreenId};
        let _guard = MENU_STACK.lock().unwrap();
        let sim_world = &mut ee_sim::World::new();
        for screen in [ScreenId::GameTools, ScreenId::ModForm] {
            assert!(nav_push(screen, sim_world));
        }
        navigate(ScreenId::SinglePlayer, true, sim_world);
        assert_eq!(nav_top(), Some(ScreenId::SinglePlayer));
        assert!(nav_push(ScreenId::ModForm, sim_world));
        nav_pop_mod_forms(sim_world);
        nav_pop_mod_forms(sim_world);
        assert_eq!(nav_top(), Some(ScreenId::SinglePlayer), "nothing but the mods' forms closes with them");
        assert!(nav_push(ScreenId::ModForm, sim_world));
        close_top(sim_world);
        assert_eq!(nav_top(), None);
        assert!(!nav_pop(sim_world));
    }
}
