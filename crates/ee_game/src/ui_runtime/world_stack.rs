//! Navigation for the HUD and scenario editor. Iced menu layers are tracked
//! separately. A covered world stays on the stack and reopens when uncovered.

mod layers;

use crate::frame::FrameGuard;
use crate::ui_runtime::world_form::{self, Slot};
use ee_base::plat_ui::rect::UiRect;
use std::sync::{Arc, Mutex};
use world_form::{FormKey, WorldForm};

// Navigation keeps the registered owner alive through callbacks. A replacement
// with the same database ID is a different form.
#[derive(Clone)]
struct Layer(Arc<WorldForm>);

impl PartialEq for Layer {
    fn eq(&self, other: &Self) -> bool {
        self.0.key() == other.0.key()
    }
}
impl Eq for Layer {}

#[derive(Default)]
struct State {
    stack: Vec<Layer>,
    visible: Vec<Layer>,
    covered: bool,
    input_requested: bool,
}

static STATE: Mutex<State> =
    Mutex::new(State { stack: Vec::new(), visible: Vec::new(), covered: false, input_requested: false });

pub(crate) fn current_key() -> Option<FormKey> {
    STATE.lock().unwrap().stack.last().map(|layer| layer.0.key())
}

pub(crate) fn current() -> Option<Arc<WorldForm>> {
    STATE.lock().unwrap().stack.last().map(|layer| layer.0.clone())
}

pub(crate) fn form_by_id(id: u32) -> Option<FormKey> {
    world_form::by_id(id).map(|state| state.key())
}

pub(crate) fn is_visible(form: Option<FormKey>) -> bool {
    STATE.lock().unwrap().visible.iter().any(|layer| Some(layer.0.key()) == form)
}

pub(crate) fn visible_forms() -> Vec<Arc<WorldForm>> {
    STATE.lock().unwrap().visible.iter().map(|layer| layer.0.clone()).collect()
}

pub(crate) fn stacked_forms() -> Vec<Arc<WorldForm>> {
    STATE.lock().unwrap().stack.iter().map(|layer| layer.0.clone()).collect()
}

pub(crate) fn stack_snapshot() -> Vec<(Arc<WorldForm>, bool)> {
    let state = STATE.lock().unwrap();
    state.stack.iter().map(|layer| (layer.0.clone(), state.visible.contains(layer))).collect()
}

pub(crate) fn set_top_covered(covered: bool) {
    STATE.lock().unwrap().covered = covered;
}

pub(crate) fn top_covered() -> bool {
    STATE.lock().unwrap().covered
}

pub(crate) fn request_input_update() {
    STATE.lock().unwrap().input_requested = true;
}

pub(crate) fn input_requested() -> bool {
    STATE.lock().unwrap().input_requested
}

pub(crate) fn finish_input() {
    STATE.lock().unwrap().input_requested = false;
}

pub(crate) fn reset() {
    *STATE.lock().unwrap() = State::default();
}

pub(crate) fn forget(form: FormKey) {
    let mut state = STATE.lock().unwrap();
    state.stack.retain(|layer| layer.0.key() != form);
    state.visible.retain(|layer| layer.0.key() != form);
}

// Hold the recursive frame guard through each transition, releasing the
// collection mutex before calling game code that can query the same stack.
pub(crate) fn push(form: Option<FormKey>, sim_world: &mut ee_sim::World) {
    let _guard = FrameGuard::hold();
    if let Some(form) = form.and_then(world_form::get) {
        layers::push(&mut Live, Layer(form), sim_world);
    }
}

pub(crate) fn pop(sim_world: &mut ee_sim::World) {
    let _guard = FrameGuard::hold();
    layers::pop(&mut Live, sim_world);
}

pub(crate) fn pop_to(form: Option<FormKey>, sim_world: &mut ee_sim::World) {
    let _guard = FrameGuard::hold();
    if let Some(form) = form.and_then(world_form::get) {
        layers::pop_to(&mut Live, Layer(form), sim_world);
    }
}

pub(crate) fn swap(form: Option<FormKey>, sim_world: &mut ee_sim::World) {
    let _guard = FrameGuard::hold();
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
        STATE.lock().unwrap().stack.len()
    }
    fn stack(&self, i: usize) -> Layer {
        STATE.lock().unwrap().stack[i].clone()
    }
    fn stack_push(&mut self, form: Layer) {
        STATE.lock().unwrap().stack.push(form);
    }
    fn stack_pop(&mut self) {
        STATE.lock().unwrap().stack.pop();
    }
    fn visible_len(&self) -> usize {
        STATE.lock().unwrap().visible.len()
    }
    fn visible(&self, i: usize) -> Layer {
        STATE.lock().unwrap().visible[i].clone()
    }
    fn visible_push(&mut self, form: Layer) {
        STATE.lock().unwrap().visible.push(form);
    }
    fn visible_pop(&mut self) {
        STATE.lock().unwrap().visible.pop();
    }
    fn visible_insert(&mut self, i: usize, form: Layer) {
        STATE.lock().unwrap().visible.insert(i, form);
    }
    fn visible_erase(&mut self, i: usize) {
        STATE.lock().unwrap().visible.remove(i);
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
        form.0.id()
    }
    #[cfg(test)]
    fn relayout(&mut self, form: Layer, rect: UiRect) {
        form.0.set_rectangle(rect);
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn on_stack(form: Option<FormKey>) -> bool {
        stacked_forms().iter().any(|f| Some(f.key()) == form)
    }

    /// The tests that change the process's one stack take turns.
    static TURN: Mutex<()> = Mutex::new(());

    #[test]
    fn a_stale_event_cannot_reach_a_replacement_with_the_same_database_id() {
        let register = || world_form::register(world_form::FormSpec { form_id: 303, ..Default::default() });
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
        let _turn = TURN.lock().unwrap_or_else(|e| e.into_inner());
        let sim_world = &mut ee_sim::World::new();
        let a = world_form::register(world_form::FormSpec { form_id: 301, ..Default::default() });
        let b = world_form::register(world_form::FormSpec { form_id: 302, ..Default::default() });
        push(Some(a), sim_world);
        push(Some(b), sim_world);
        assert_eq!(current_key(), Some(b));
        assert!(on_stack(Some(a)) && !is_visible(Some(a)));
        assert!(is_visible(Some(b)));
        assert_eq!(stacked_forms().iter().map(|f| f.id()).collect::<Vec<_>>(), [301, 302]);
        assert_eq!(visible_forms().iter().map(|f| f.id()).collect::<Vec<_>>(), [302]);
        assert_eq!(
            stack_snapshot().iter().map(|(f, visible)| (f.id(), *visible)).collect::<Vec<_>>(),
            [(301, false), (302, true)]
        );
        set_top_covered(true);
        request_input_update();
        assert!(top_covered() && input_requested());
        finish_input();
        assert!(top_covered() && !input_requested());
        set_top_covered(false);
        pop_to(Some(a), sim_world);
        assert_eq!(visible_forms().iter().map(|f| f.id()).collect::<Vec<_>>(), [301]);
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
        let _turn = TURN.lock().unwrap_or_else(|e| e.into_inner());
        let sim_world = &mut ee_sim::World::new();
        let game = world_form::register(world_form::FormSpec { form_id: 304, ..Default::default() });
        push(Some(game), sim_world);
        assert!(nav_push(crate::iced_ui::ScreenId::PauseMenu, sim_world));
        crate::ui_runtime::ui_game_calls::replace_game(crate::iced_ui::ScreenId::Splash, sim_world);
        let left = on_stack(Some(game));
        assert!(current_form_is(crate::iced_ui::ScreenId::Splash));
        assert!(nav_pop(sim_world));
        reset();
        world_form::get(game).unwrap().unregister();
        assert!(!left, "the game's form is still below the loading screen");
    }

    /// Who changes screens knows nothing of a mod's form over them: a swap would close that one instead.
    #[test]
    fn a_mods_form_goes_with_the_menu_under_it() {
        use crate::iced_ui::{close_top, nav_pop, nav_pop_mod_forms, nav_push, nav_top, navigate, ScreenId};
        let _turn = TURN.lock().unwrap_or_else(|e| e.into_inner());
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
