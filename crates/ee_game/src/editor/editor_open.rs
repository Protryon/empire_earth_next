//! The open scenario editors, which the UI thread keeps, and what the other threads get of the one on show.
//! The mods' handlers run on the drawing and the physics thread too, and find the editor here on each.

use std::mem::ManuallyDrop;
use std::rc::Rc;

use super::editor_form::{registry::EditorRegistry, EditorForm};
use super::editor_groups::EditorPage;
use super::editor_mods::EditorValues;
use crate::mods::editor::Requests;
use crate::ui_runtime::world_form::FormKey;

thread_local! {
    // The game closes its editor. What a sudden end leaves here is not taken apart with the thread.
    static EDITORS: ManuallyDrop<EditorRegistry> = const { ManuallyDrop::new(EditorRegistry::new()) };
}

/// The open editors, for one use of them. They belong to the UI thread.
#[cfg_attr(test, allow(dead_code))]
pub(super) fn editors<R>(f: impl FnOnce(&EditorRegistry) -> R) -> R {
    crate::ui_runtime::ui_objects::check_ui_thread("the scenario editor");
    EDITORS.with(|editors| f(editors))
}

#[cfg_attr(test, allow(dead_code))]
pub(super) fn current_editor() -> Option<Rc<EditorForm>> {
    editors(EditorRegistry::current)
}

/// What the other threads show and tell of the open editor.
#[derive(Clone, Debug, Default, PartialEq)]
pub(crate) struct EditorView {
    /// The map's highlighted rectangle: left, top, right, bottom in map coordinates.
    pub brush: Option<[f32; 4]>,
    /// The Units tab's box, and what is drawn of it or of the trigger tab's.
    pub selection: crate::editor::editor_object::selection::Selection,
    pub outline: Option<ee_base::math::types::GeRectangle>,
    /// The Units tab's command gesture while it faces.
    pub facing: Option<crate::input::command_units::gesture::Gesture>,
    pub tab: EditorPage,
    pub trigger_screen: Option<super::editor_tsubs::TriggerSubScreen>,
    pub player_page: crate::editor::editor_players::PlayerPage,
    pub ui_hidden: bool,
    /// What the mods' handlers read of it.
    pub values: EditorValues,
    /// Where they ask something of it.
    pub requests: Requests,
}

/// Hands the view of the editor `form` to the other threads. None for no editor.
pub(super) fn publish(form: Option<FormKey>) {
    let view = |form: &EditorForm| {
        let model = form.model.edit();
        EditorView {
            brush: model.brush.shown.then_some(model.brush.rect),
            selection: model.unit_selection,
            outline: model.unit_selection.outline().or_else(|| model.object_selection.outline()),
            facing: model.unit_command.facing.map(|_| model.unit_command.clone()),
            tab: model.current_tab,
            trigger_screen: model.trigger_screen,
            player_page: model.player_page,
            ui_hidden: model.ui_hidden,
            values: EditorValues::of(&model),
            requests: form.requests.clone(),
        }
    };
    crate::iced_ui::publish_editor_view(form.and_then(|form| editors(|editors| editors.read(form, view))));
}

/// The editor that this thread keeps: only the UI thread has one, also while it is made and while it goes.
fn live() -> Option<Rc<EditorForm>> {
    EDITORS.with(|editors| editors.current())
}

/// Whether a mod's handler finds the editor open. Any thread may ask.
pub(crate) fn is_open() -> bool {
    live().is_some() || crate::iced_ui::is_editor_published()
}

/// What the editor shows, for the mods' handlers: as it is now on the UI thread, on another as that one's last pass
/// left it.
pub(crate) fn values() -> Option<EditorValues> {
    match live() {
        Some(editor) => Some(EditorValues::of(&editor.model.edit())),
        None => crate::iced_ui::editor_view().map(|view| view.values),
    }
}

/// Where the mods' handlers ask something of the open editor.
pub(crate) fn requests() -> Option<Requests> {
    match live() {
        Some(editor) => Some(editor.requests.clone()),
        None => crate::iced_ui::editor_view().map(|view| view.requests),
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::editor::editor_map::MapMode;
    use ee_mods::editor::{ControlName, ControlValue};

    /// Whether the random map's button is on, as a handler asks for it.
    fn asked() -> (bool, Option<ControlValue>) {
        (is_open(), values().and_then(|values| values.value(&ControlName::Own("map.random_map"))))
    }

    fn asked_elsewhere() -> (bool, Option<ControlValue>) {
        std::thread::spawn(asked).join().unwrap()
    }

    #[test]
    fn a_handler_finds_the_editor_on_every_thread_until_it_closes() {
        let shows = |on| (true, Some(ControlValue::YesNo(on)));
        let form = FormKey::from_word(12);
        let editor = editors(|editors| editors.register(form.unwrap(), Default::default()));
        // it is being made: only the UI thread has it
        assert_eq!((asked(), asked_elsewhere()), (shows(false), (false, None)));
        publish(form);
        editor.model.edit().map_mode = MapMode::Random;
        // the UI thread reads what it is now, another what the last pass left
        assert_eq!((asked(), asked_elsewhere()), (shows(true), shows(false)));
        publish(form);
        assert_eq!(asked_elsewhere(), shows(true));
        // what is asked on another thread reaches this editor
        assert_eq!(std::thread::spawn(requests).join().unwrap(), Some(editor.requests.clone()));
        assert_ne!(editor.requests, Requests::default());
        // it goes: its last events still find it
        editors(|editors| editors.destroy(form.unwrap(), |_| assert_eq!(asked(), shows(true)))).unwrap();
        publish(form);
        assert_eq!((asked(), asked_elsewhere()), ((false, None), (false, None)));
    }
}
