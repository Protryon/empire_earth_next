//! State shared by the game's HUD and scenario editor. The world stack and
//! queued actions identify each form by a non-reusable registry key.

use core::num::NonZeroUsize;
use std::cell::RefCell;
use std::collections::BTreeMap;
use std::mem::ManuallyDrop;
use std::rc::Rc;
use std::sync::atomic::{AtomicUsize, Ordering};
use std::sync::Arc;

use ee_base::plat_ui::{
    layout::Layout,
    rect::{UiPoint, UiRect},
};

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum Slot {
    Open,
    Close,
    Activate,
    Deactivate,
    /// The form's work of one frame.
    #[cfg(not(test))]
    Frame,
    /// What is to be placed follows the pointer.
    #[cfg(not(test))]
    PointerMoved,
    #[cfg(not(test))]
    Destroy,
}

#[derive(Default)]
pub(crate) struct FormSpec {
    pub form_id: u32,
    pub layout: Layout,
    pub music: Vec<u8>,
    pub use_tool_tips: bool,
    #[cfg(test)]
    pub designed_width: u32,
    #[cfg(test)]
    pub designed_height: u32,
    #[cfg(test)]
    pub use_exclusive_coords: bool,
}

#[derive(Default)]
struct View {
    destroying: bool,
    mouse: UiPoint,
    rect: UiRect,
    music: Vec<u8>,
    shadow: bool,
}

/// The civilization of the scenario editor. Nothing changes it once the editor is registered.
pub(crate) type EditorCiv = Arc<crate::civilization::EeGameCivFields>;

/// A form instance, distinct from the database ID shared by its replacements.
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord)]
pub(crate) struct FormKey(NonZeroUsize);

impl FormKey {
    fn fresh() -> Self {
        static NEXT: AtomicUsize = AtomicUsize::new(1);
        let value = NEXT
            .try_update(Ordering::Relaxed, Ordering::Relaxed, |n| n.checked_add(1))
            .expect("form identity space exhausted");
        Self(NonZeroUsize::new(value).unwrap())
    }

    pub(crate) fn from_word(word: usize) -> Option<Self> {
        NonZeroUsize::new(word).map(Self)
    }

    pub(crate) fn get(self) -> usize {
        self.0.get()
    }

    pub(crate) fn word(key: Option<Self>) -> usize {
        key.map_or(0, Self::get)
    }
}

pub(crate) struct WorldForm {
    editor: Option<EditorCiv>,
    pub(crate) hud: Option<Box<crate::hud::main_form_fields::RustMainGameForm>>,
    key: FormKey,
    id: u32,
    layout: Layout,
    view: RefCell<View>,
}

/// The HUD and the editor, and how they are stacked. Only the UI thread has them. What other threads ask of them is
/// published: `iced_ui::top_world_form`, the manager's keys, the session's `UiRegistration`.
#[derive(Default)]
pub(super) struct Forms {
    live: BTreeMap<FormKey, Rc<WorldForm>>,
    pub(super) stack: super::world_stack::State,
}

/// The forms, for one use of them. No game callback runs in `f`: a handler may change the stack or release its form.
pub(super) fn with_forms<R>(f: impl FnOnce(&mut Forms) -> R) -> R {
    thread_local! {
        // The game closes its forms. What a sudden end leaves here is not taken apart with the thread.
        static FORMS: ManuallyDrop<RefCell<Forms>> = ManuallyDrop::default();
    }
    #[cfg(not(test))]
    super::ui_objects::check_ui_thread("a world form");
    FORMS.with(|forms| f(&mut forms.borrow_mut()))
}

pub(crate) fn by_id(id: u32) -> Option<Rc<WorldForm>> {
    with_forms(|forms| forms.live.values().find(|form| form.id == id).cloned())
}

pub(crate) fn get(key: FormKey) -> Option<Rc<WorldForm>> {
    with_forms(|forms| forms.live.get(&key).cloned())
}

/// The live form of an optional key: `None` also for a form that is gone.
pub(crate) fn find(form: Option<FormKey>) -> Option<Rc<WorldForm>> {
    get(form?)
}

#[cfg(test)]
pub(crate) fn register(spec: FormSpec) -> FormKey {
    let key = FormKey::fresh();
    register_form(key, spec, None, None);
    key
}

pub(crate) fn register_hud(
    spec: FormSpec,
    owner: &'static crate::sim_world::WorldCell,
    session: std::sync::Arc<ee_sim::world::game_hooks::SharedWorld>,
) -> FormKey {
    assert_eq!(spec.form_id, crate::iced_ui::FORM_MAIN_GAME);
    let hud = Box::new(crate::hud::main_form_fields::RustMainGameForm::new(owner, session));
    let key = FormKey::fresh();
    register_form(key, spec, Some(hud), None);
    key
}

/// The form that has the command panel `key` now.
pub(crate) fn group_owner(key: crate::hud::main_form_fields::PanelKey) -> Option<Rc<WorldForm>> {
    with_forms(|forms| {
        forms.live.values().find(|state| state.hud.as_ref().and_then(|hud| hud.panel()) == Some(key)).cloned()
    })
}

pub(crate) fn editor_civ(form: FormKey) -> Option<EditorCiv> {
    get(form)?.editor.clone()
}

pub(crate) fn register_editor(editor: crate::civilization::EeGameCivFields) -> FormKey {
    // The editor and its civilization share a stable identity for the builder.
    let owner = Arc::new(editor);
    let key = FormKey::fresh();
    register_form(
        key,
        FormSpec { form_id: crate::iced_ui::FORM_SCENARIO_EDITOR, ..FormSpec::default() },
        None,
        Some(owner),
    );
    key
}

fn register_form(
    key: FormKey,
    spec: FormSpec,
    hud: Option<Box<crate::hud::main_form_fields::RustMainGameForm>>,
    editor: Option<EditorCiv>,
) {
    let state = WorldForm {
        editor,
        hud,
        key,
        id: spec.form_id,
        layout: spec.layout,
        view: RefCell::new(View { music: spec.music, shadow: spec.use_tool_tips, ..View::default() }),
    };
    let old = with_forms(|forms| forms.live.insert(key, Rc::new(state)));
    assert!(old.is_none(), "world form registered twice");
}

impl WorldForm {
    pub(crate) fn key(&self) -> FormKey {
        self.key
    }

    /// A destroy callback may attempt to release its own form again.
    pub(crate) fn begin_destroy(&self) -> bool {
        !core::mem::replace(&mut self.view.borrow_mut().destroying, true)
    }

    /// A previous callback in a snapshot can unregister a later layer.
    pub(crate) fn registered(&self) -> bool {
        with_forms(|forms| forms.live.contains_key(&self.key))
    }

    pub(crate) fn unregister(&self) {
        let state = with_forms(|forms| forms.live.remove(&self.key));
        drop(state);
    }

    /// The HUD and editor use separate records and update routines. The caller
    /// retains the state through any stack changes made by the callback.
    #[cfg(not(test))]
    pub(crate) fn dispatch(&self, slot: Slot, sim_world: &mut ee_sim::World) -> isize {
        match self.id {
            crate::iced_ui::FORM_MAIN_GAME => crate::hud::main_form_ffi::lifecycle(self, slot, sim_world),
            crate::iced_ui::FORM_SCENARIO_EDITOR => {
                match slot {
                    Slot::Activate => self.activate(),
                    Slot::Deactivate => {}
                    _ => return crate::editor::editor_form_ffi::editor_slot(self, slot, sim_world).unwrap_or_default(),
                }
                0
            }
            _ => unreachable!("unknown world form"),
        }
    }

    pub(crate) fn id(&self) -> u32 {
        self.id
    }

    pub(crate) fn rectangle(&self) -> UiRect {
        self.view.borrow().rect
    }

    pub(crate) fn set_rectangle(&self, rect: UiRect) {
        self.view.borrow_mut().rect = rect;
    }

    /// Client rectangles include both endpoints, including after a display-mode change.
    pub(crate) fn relayout_at(&self, width: u32, height: u32) {
        let parent = UiRect::new(0., 0., width as f32 - 1., height as f32 - 1.);
        self.set_rectangle(self.layout.calculate(&parent, false));
    }

    pub(crate) fn mouse_location(&self) -> UiPoint {
        self.view.borrow().mouse
    }

    pub(crate) fn update_mouse_location(&self, point: UiPoint) {
        self.view.borrow_mut().mouse = point;
    }

    pub(crate) fn set_music(&self, bytes: &[u8]) {
        let mut view = self.view.borrow_mut();
        view.music.clear();
        view.music.extend_from_slice(ee_base::ustring::until_nul(bytes));
    }

    pub(crate) fn activation_music(&self) -> Vec<u8> {
        self.view.borrow().music.clone()
    }

    #[cfg(test)]
    fn tooltip_shadow(&self) -> bool {
        self.view.borrow().shadow
    }

    pub(crate) fn set_tooltip_shadow(&self, enabled: bool) {
        self.view.borrow_mut().shadow = enabled;
    }

    pub(crate) fn open(&self) {
        let (width, height) = window_size();
        self.relayout_at(width, height);
    }

    pub(crate) fn activate(&self) {
        #[cfg(not(test))]
        if let Some(m) = ee_audio::sound::managerobj::current() {
            ee_audio::sound::menu_music::select(m, &self.activation_music());
        }
    }
}

pub(crate) fn window_size() -> (u32, u32) {
    (crate::ui_host::obj_direct::window_size(false), crate::ui_host::obj_direct::window_size(true))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn retained_editor_survives_unregistration_until_the_builder_closes() {
        let key = register_editor(Default::default());
        let held = editor_civ(key).unwrap();
        let weak = Arc::downgrade(&held);
        get(key).unwrap().unregister();
        assert!(editor_civ(key).is_none());
        assert!(weak.upgrade().is_some());
        drop(held);
        assert!(weak.upgrade().is_none());
    }

    #[test]
    fn destroy_keeps_the_record_visible_but_claims_it_only_once() {
        let key = register(FormSpec { form_id: 303, ..Default::default() });
        let form = get(key).unwrap();
        assert!(form.begin_destroy());
        assert!(!get(key).unwrap().begin_destroy());
        form.unregister();
        assert!(get(key).is_none());
    }

    #[test]
    fn resizing_a_form_recomputes_its_bounds_and_preserves_its_view_state() {
        let key = register(FormSpec { form_id: 11, ..Default::default() });
        let form = get(key).unwrap();
        assert_eq!(form.id(), 11);
        form.set_music(b"editor.mp3\0ignored");
        form.set_tooltip_shadow(true);
        form.update_mouse_location(UiPoint { x: 20., y: 40. });
        for (width, height) in [(800, 600), (1280, 960)] {
            form.relayout_at(width, height);
            assert_eq!(form.rectangle(), UiRect::new(0., 0., (width - 1) as f32, (height - 1) as f32));
            form.relayout_at(1024, 768);
            assert_eq!(form.rectangle(), UiRect::new(0., 0., 1023., 767.));
            assert_eq!(form.activation_music(), b"editor.mp3");
            assert!(form.tooltip_shadow());
            assert_eq!(form.mouse_location(), UiPoint { x: 20., y: 40. });
            form.activate();
        }
        form.unregister();
        assert!(get(key).is_none());
    }
}
