//! Own scenario editor state by world form and dispatch lifecycle, input and tab callbacks.
//! Posted actions retain the current editor for the duration of each callback.

use crate::ui_runtime::game_event::UiEvent;
use crate::ui_runtime::world_form::FormKey;

use crate::editor::editor_events::{EditorEvent, QuickFile};
use crate::editor::editor_form::*;
use crate::editor::editor_form_host::{Host, Stage};
use crate::editor::editor_groups::{EditorPage, TabKey};
use crate::editor::editor_selt::queue::Loader;
use crate::gamecpp::game_actions_cpp_host::GameAction;
use ee_sim::ids::UnitHandle;
use std::rc::Rc;

/// The open editors, for one use of them. They belong to the UI thread.
fn editors<R>(f: impl FnOnce(&registry::EditorRegistry) -> R) -> R {
    use std::mem::ManuallyDrop;
    thread_local! {
        // The game closes its editor. What a sudden end leaves here is not taken apart with the thread.
        static EDITORS: ManuallyDrop<registry::EditorRegistry> =
            const { ManuallyDrop::new(registry::EditorRegistry::new()) };
    }
    crate::ui_runtime::ui_objects::check_ui_thread("the scenario editor");
    EDITORS.with(|editors| f(editors))
}

fn current_editor() -> Option<Rc<EditorForm>> {
    editors(registry::EditorRegistry::current)
}

/// Publish the editor before building the tabs that access its model.
pub(crate) fn construct_editor(
    form: FormKey,
    owner: &'static crate::sim_world::WorldCell,
    session: std::sync::Arc<ee_sim::world::game_hooks::SharedWorld>,
    sim_world: &mut ee_sim::World,
) {
    let shell = form;
    let form = crate::ui_runtime::world_form::get(shell);
    if let Some(form) = &form {
        form.set_rectangle(ee_base::math::types::GeRectangle { left: 0.0, top: 0.0, right: 1023.0, bottom: 767.0 });
    }
    let editor = editors(|editors| editors.register(shell, owner, session));
    sim_world.editor.selected.clear();
    crate::input::camera_ffi::reset_grab(crate::input::camera::View::Editor);
    editor.build(&mut Host, sim_world);

    let points = crate::editor::es_direct::civ_builder_points() as u32;
    // The editor is new: the manager has not registered it yet.
    if let Some(civ) = crate::ui_runtime::world_form::editor_civ(shell) {
        let mut civ = civ.lock().unwrap();
        civ.mMaxPoints = points;
        civ.mAvailablePoints = points;
    }
    if let Some(form) = &form {
        form.set_music(
            crate::hud::hud_direct::resource_string(i64::from(EE_SCREENS_SEFM_IDS_SE_MAP_NONE)).unwrap_or_default(),
        );
    }
    crate::mods::editor::made(sim_world);
}

/// The reader must not call the host or reenter the registry.
fn read_editor<T>(shell: Option<FormKey>, read: impl FnOnce(&EditorForm) -> T) -> Option<T> {
    let shell = shell?;
    editors(|editors| editors.read(shell, read))
}

/// Runs one of the editor's callbacks, which can come back to the editor and close it.
fn dispatch<T>(shell: FormKey, callback: impl FnOnce(&EditorForm) -> T) -> Option<T> {
    editors(|editors| editors.dispatch(shell, callback))
}

/// The editor `shell`, also while it is being destroyed, as long as it is still the current one.
pub(super) fn editor(shell: FormKey) -> Option<Rc<EditorForm>> {
    editors(|editors| editors.find(shell))
}

/// During construction the editor is registered but the manager may still point at a different form.
pub(crate) fn building_model(shell: FormKey) -> SharedEditorModel {
    read_editor(Some(shell), |form| form.model.clone()).expect("editor registered before building its controls")
}

pub(super) fn building_tab(
    shell: FormKey,
) -> (SharedEditorModel, &'static crate::sim_world::WorldCell, std::sync::Arc<ee_sim::world::game_hooks::SharedWorld>) {
    read_editor(Some(shell), |form| (form.model.clone(), form.owner, form.session.clone()))
        .expect("editor registered before building the tab")
}

/// A radio check can immediately run the elevation file callback. Publish the mode first.
pub(crate) fn select_map_mode(shell: Option<FormKey>, mode: crate::editor::editor_map::MapMode) {
    update_model(shell, |model| model.map_mode = mode);
}

pub(crate) fn is_open() -> bool {
    EDITORS.current().is_some()
}

/// The current editor's model, also while it is being made or closed.
pub(crate) fn current_model() -> Option<EditorModel> {
    EDITORS.current().map(|editor| editor.snapshot())
}

/// What the mods give the editor, with the shortcuts of their keys.
pub(crate) fn take_mods(panel: crate::editor::editor_mods::ModPanel) {
    use ee_mods::editor::KeyMoment;
    let Some(editor) = EDITORS.current() else { return };
    let panel = std::sync::Arc::new(panel);
    editor.model.lock().mods = panel.clone();
    let shortcuts = crate::input::hud_shortcuts::live::Owner::Editor(&editor);
    // (the newest of equal shortcuts fires first, and the mods' go in their order)
    for (at, key) in panel.heard_keys().rev() {
        let event = Some(UiEvent::new(EditorEvent::ModKey(at)));
        let events = match key.moment {
            KeyMoment::Press => [event, None, None, None],
            KeyMoment::Held => [None, event, None, None],
            KeyMoment::Release => [None, None, event, None],
        };
        let modifier = |at: usize| key.modifiers.get(at).map_or(ee_base::input::hotkey::KEY_NONE, |key| *key as u32);
        shortcuts.register(0, key.key as u32, [modifier(0), modifier(1), modifier(2)], events, true);
    }
}

pub(crate) fn mod_panel(shell: Option<FormKey>) -> std::sync::Arc<crate::editor::editor_mods::ModPanel> {
    read_editor(shell, |form| form.model.lock().mods.clone()).unwrap_or_default()
}

/// Edit one form's state without accessing its controls. Do not call the host from the edit.
pub(crate) fn update_model(shell: Option<FormKey>, edit: impl FnOnce(&mut EditorModel)) {
    read_editor(shell, |form| edit(&mut form.model.edit()));
}

/// Capture the placement owner alongside the model edit. Rotation itself can reenter the editor.
pub(super) fn rotate_units(
    shell: FormKey,
    input: crate::editor::editor_unit::RotationInput,
) -> Option<(f32, &'static crate::sim_world::WorldCell)> {
    read_editor(Some(shell), |form| {
        let angle = form.model.edit().unit_rotation.input(input)?;
        Some((angle, form.owner))
    })
    .flatten()
}

/// Resolve localized slider text outside the model lock and retain it for Store.
pub(crate) fn update_effect_slider(
    shell: Option<FormKey>,
    index: usize,
    edit: impl FnOnce(&mut crate::editor::editor_players::options::PlayerSlider),
) {
    let mut changed = None;
    update_model(shell, |model| {
        if let Some(slider) = model.trigger_draft.effect_sliders.get_mut(index) {
            edit(&mut slider.track);
            changed = Some(*slider);
        }
    });
    let Some((label, text)) = changed.and_then(|slider| {
        slider.caption(|id| crate::hud::hud_direct::resource_string(i64::from(id)).unwrap_or_default().to_vec())
    }) else {
        return;
    };
    update_model(shell, |model| {
        model.trigger_draft.effect_captions[label as usize].text = text.into();
    });
}

pub(crate) fn edit_clause(edit: crate::editor::editor_trigger::ClauseEdit, sim_world: &mut ee_sim::World) {
    let form = crate::ui_runtime::ui_objects::editor_form();
    let mut action = None;
    update_model(form, |model| action = model.trigger_rows.edit(edit));
    if let Some(action) = action {
        crate::editor::editor_tabsx::statement_action(form, action, sim_world);
    }
}

pub(crate) fn change_trigger_options(update: impl FnOnce(&mut crate::editor::editor_trigger::TriggerOptions)) {
    update_model(crate::ui_runtime::ui_objects::editor_form(), |model| update(&mut model.trigger_options));
}

/// Update one field without holding a model lock across any callbacks.
pub(crate) fn set_trigger_text(description: bool, bytes: &[u8]) {
    read_editor(crate::ui_runtime::ui_objects::editor_form(), |form| {
        form.model.edit().trigger_draft.set(description, bytes);
    });
}

pub(crate) fn player_selector(shell: Option<FormKey>) -> crate::editor::editor_players::PlayerSelector {
    read_editor(shell, |form| form.model.edit().player_selector).unwrap_or_default()
}

/// Release the editor registry and model before the event refreshes Units and Tech.
pub(crate) fn choose_player(line: usize, sim_world: &mut ee_sim::World) {
    let shell = crate::ui_runtime::ui_objects::editor_form();
    if read_editor(shell, |form| form.model.edit().player_selector.select(line)) == Some(true) {
        player_changed(sim_world);
    }
}

pub(crate) fn player_changed(sim_world: &mut ee_sim::World) {
    let shell = crate::ui_runtime::ui_objects::editor_form();
    if shell.is_some() {
        crate::editor::scenario_editor_ffi::dispatch(
            shell,
            crate::editor::scenario_editor::EE_SCREENS_SE_NEW_PLAYER,
            sim_world,
        );
    }
}

pub(crate) fn game_options(shell: Option<FormKey>) -> Option<crate::editor::editor_players::options::GameOptions> {
    read_editor(shell, |form| form.model.edit().game_options)
}

pub(crate) fn diplomacy_grid(shell: Option<FormKey>) -> Option<(crate::editor::editor_players::DiplomacyGrid, usize)> {
    read_editor(shell, |form| {
        let model = form.model.edit();
        (model.diplomacy.clone(), model.player_counts.count() as usize)
    })
}

fn show_pair_help(id: i32, delay: u32) {
    record_help(crate::hud::hud_direct::resource_string(i64::from(id)).unwrap_or_default(), delay);
}

pub(crate) fn toggle_diplomacy(shell: Option<FormKey>, control: u32) {
    let mut help = None;
    update_model(shell, |model| {
        if let Some(stance) = model.diplomacy.toggle(control) {
            if model.diplomacy.hovered == Some(control) {
                help = Some(stance.help());
            }
        }
    });
    if let Some(id) = help {
        show_pair_help(id, 0);
    }
}

pub(crate) fn player_counts(shell: Option<FormKey>) -> crate::editor::editor_players::PlayerCounts {
    read_editor(shell, |form| form.model.edit().player_counts).unwrap_or_default()
}

pub(crate) fn technologies(
    shell: Option<FormKey>,
) -> Option<(
    crate::editor::editor_players::tech::Lists,
    ee_sim::ids::PlayerId,
    crate::editor::editor_players::TechFilter,
    bool,
)> {
    read_editor(shell, |form| {
        let model = form.model.edit();
        (model.tech_lists.clone(), model.player_selector.player(), model.tech_filter, model.display_epochs)
    })
}

pub(crate) fn tech_filter(shell: Option<FormKey>) -> crate::editor::editor_players::TechFilter {
    read_editor(shell, |form| form.model.edit().tech_filter).unwrap_or_default()
}

pub(crate) fn player_slider(
    shell: Option<FormKey>,
    id: u32,
) -> Option<crate::editor::editor_players::options::PlayerSlider> {
    read_editor(shell, |form| form.model.edit().player_slider(id).copied()).flatten()
}

pub(crate) fn player_civ(shell: Option<FormKey>, row: usize) -> crate::editor::editor_players::civs::Civilization {
    read_editor(shell, |form| form.model.edit().player_civs[row].clone()).unwrap_or_default()
}

pub(crate) fn player_engine(shell: Option<FormKey>, row: usize) -> crate::editor::editor_players::engine::EngineChoice {
    read_editor(shell, |form| form.model.edit().player_engines[row]).unwrap_or_default()
}

pub(crate) fn epoch_lines(
    shell: Option<FormKey>,
    field: crate::editor::editor_players::epochs::EpochField,
    text: impl FnMut(u32) -> String,
) -> Vec<String> {
    let Some((row, titles)) = read_editor(shell, |form| {
        let model = form.model.edit();
        (model.player_epochs[field.row], model.epoch_titles.clone())
    }) else {
        return Vec::new();
    };
    field.lines(row, &titles, text)
}

pub(crate) fn player_epochs(shell: Option<FormKey>, row: usize) -> crate::editor::editor_players::epochs::EpochRange {
    read_editor(shell, |form| form.model.edit().player_epochs[row]).unwrap_or_default()
}

pub(crate) fn player_identity(shell: Option<FormKey>, player: usize) -> crate::editor::editor_players::PlayerIdentity {
    read_editor(shell, |form| form.model.edit().player_identities[player].clone()).unwrap_or_default()
}

pub(crate) fn player_resource(
    shell: Option<FormKey>,
    field: crate::editor::editor_players::PlayerResource,
) -> (bool, String) {
    read_editor(shell, |form| {
        let model = form.model.edit();
        let (shown, text) = field.read(&model.player_resources);
        (shown, text.to_owned())
    })
    .unwrap_or_default()
}

pub(crate) fn player_check(shell: Option<FormKey>, check: crate::editor::editor_players::PlayerCheck) -> (bool, bool) {
    read_editor(shell, |form| check.state(&form.model.edit().player_checks)).unwrap_or_default()
}

pub(crate) fn display_epochs(shell: Option<FormKey>) -> bool {
    read_editor(shell, |form| form.model.edit().display_epochs).unwrap_or_default()
}

pub(crate) fn set_display_epochs(shell: Option<FormKey>, shown: bool, sim_world: &mut ee_sim::World) {
    let players = update_tech_lists(shell, |model| model.display_epochs = shown);
    crate::editor::editor_calls::with_players(players, |tab, h| tab.rebuild_tech_lists(h, sim_world));
}

pub(crate) fn select_tech_filter(
    shell: Option<FormKey>,
    filter: crate::editor::editor_players::TechFilter,
    sim_world: &mut ee_sim::World,
) {
    let players = update_tech_lists(shell, |model| model.tech_filter = filter);
    crate::editor::editor_calls::with_players(players, |tab, h| tab.fill_tech_lists(h, sim_world));
}

/// Return the players tab after releasing the model lock. Rebuilding reenters the model for sort keys.
fn update_tech_lists(shell: Option<FormKey>, update: impl FnOnce(&mut EditorModel)) -> Option<TabKey> {
    read_editor(shell, |form| {
        update(&mut form.model.edit());
        form.tab(EditorPage::Players)
    })
}

pub(crate) fn player_page(shell: Option<FormKey>) -> crate::editor::editor_players::PlayerPage {
    read_editor(shell, |form| form.model.edit().player_page).unwrap_or_default()
}

pub(crate) fn instructions(shell: Option<FormKey>) -> std::sync::Arc<crate::editor::editor_instructions::Instructions> {
    read_editor(shell, |form| form.model.edit().instructions.clone()).unwrap_or_default()
}

pub(crate) fn unit_palette(shell: Option<FormKey>) -> crate::editor::editor_unit::UnitPalette {
    read_editor(shell, |form| form.model.edit().unit_palette).unwrap_or_default()
}

pub(crate) fn unit_status(shell: Option<FormKey>) -> std::sync::Arc<crate::editor::editor_unit::status::UnitStatus> {
    read_editor(shell, |form| form.model.edit().unit_status.clone()).unwrap_or_default()
}

pub(crate) fn cargo(shell: Option<FormKey>) -> crate::editor::editor_unit::classes::Cargo {
    read_editor(shell, |form| form.model.edit().cargo.clone()).unwrap_or_default()
}

pub(crate) fn unit_classes(shell: Option<FormKey>) -> crate::editor::editor_unit::classes::UnitClasses {
    read_editor(shell, |form| form.model.edit().unit_classes.clone()).unwrap_or_default()
}

pub(crate) fn select_unit_class(shell: Option<FormKey>, line: usize, sim_world: &mut ee_sim::World) {
    use crate::editor::editor_unit_ffi::{send_unit_event, UnitEvent};
    let units = read_editor(shell, |form| {
        let selected = form.model.edit().unit_classes.select(line);
        selected.then(|| form.tab(EditorPage::Units))
    });
    send_unit_event(units.flatten(), UnitEvent::Select, sim_world);
}

pub(crate) fn unit_filters(shell: Option<FormKey>) -> crate::editor::editor_unit::UnitFilters {
    read_editor(shell, |form| form.model.edit().unit_filters).unwrap_or_default()
}

pub(crate) fn select_unit_filter(
    shell: Option<FormKey>,
    filter: crate::editor::editor_unit::UnitFilter,
    sim_world: &mut ee_sim::World,
) {
    change_unit_list(shell, |model| filter.select(&mut model.unit_filters), sim_world);
}

pub(crate) fn select_unit_palette(
    shell: Option<FormKey>,
    palette: crate::editor::editor_unit::UnitPalette,
    sim_world: &mut ee_sim::World,
) {
    change_unit_list(shell, |model| model.unit_palette = palette, sim_world);
}

/// Fills the unit list again, as another palette does.
pub(crate) fn refill_unit_list(sim_world: &mut ee_sim::World) {
    let shell = EDITORS.current().map(|editor| editor.shell());
    // (no palette: the list differs from the one asked for)
    change_unit_list(shell, |model| model.unit_state.type_mode = -1, sim_world);
}

fn change_unit_list(shell: Option<FormKey>, change: impl FnOnce(&mut EditorModel), sim_world: &mut ee_sim::World) {
    use crate::editor::editor_unit_ffi::{send_unit_event, UnitEvent};
    let units = read_editor(shell, |form| {
        change(&mut form.model.edit());
        form.tab(EditorPage::Units)
    });
    // Refresh can trigger selection and placement callbacks. Release both locks first.
    send_unit_event(units, UnitEvent::Refresh, sim_world);
}

pub(crate) fn unit_rotation(shell: Option<FormKey>) -> crate::editor::editor_unit::UnitRotation {
    read_editor(shell, |form| form.model.edit().unit_rotation).unwrap_or_default()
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
    pub trigger_screen: Option<usize>,
    pub player_page: crate::editor::editor_players::PlayerPage,
    pub ui_hidden: bool,
}

/// Hands the open editor's view to the other threads, at the end of each pass of the UI loop.
pub(crate) fn publish_view() {
    crate::iced_ui::publish_editor_view(read_editor(crate::ui_runtime::ui_objects::editor_form(), |form| {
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
        }
    }));
}

/// The editor can be scaled after construction. Help popups and the minimap use the same live bounds.
pub(crate) fn editor_bounds() -> Option<ee_base::plat_ui::rect::UiRect> {
    crate::ui_runtime::world_form::get(crate::ui_runtime::ui_objects::editor_form()?).map(|form| form.rectangle())
}

pub(crate) fn editor_snapshot() -> EditorModel {
    read_editor(crate::ui_runtime::ui_objects::editor_form(), EditorForm::snapshot).unwrap_or_default()
}

/// The tab `page` of the editor on show.
pub(crate) fn shown_tab(page: EditorPage) -> Option<TabKey> {
    let form = crate::ui_runtime::ui_objects::editor_form()?;
    editors(|editors| editors.tab(Some(form), page))
}

pub(crate) fn shown_edge_scroll() -> Option<GameAction> {
    read_editor(crate::ui_runtime::ui_objects::editor_form(), EditorForm::edge_scroll).flatten()
}

pub(crate) fn shown_load_thread() -> Option<Loader> {
    read_editor(crate::ui_runtime::ui_objects::editor_form(), EditorForm::load_thread).flatten()
}

pub(crate) fn select_page(page: EditorPage, sim_world: &mut ee_sim::World) {
    select_group(page.tab().flag, page, sim_world);
}

/// The UI message supplies the group flag separately from the page.
/// Selection can reenter the editor through the outgoing tab's save callbacks.
pub(crate) fn select_group(flag: u32, page: EditorPage, sim_world: &mut ee_sim::World) {
    if let Some(form) = current_editor() {
        form.select_tab(&mut Host, flag, page, sim_world);
    }
}

/// The UI bridge and the scripted editor issue the same commands without looking up a button.
pub(crate) fn quick_file(command: QuickFile, sim_world: &mut ee_sim::World) {
    let shell = crate::ui_runtime::ui_objects::editor_form();
    let Some(save) = read_editor(shell, EditorForm::quick_action).flatten() else { return };
    match command {
        QuickFile::Load => {
            if let Some(form) = current_editor() {
                form.post_suspended(&mut Host, LoadPost::LoadedObject(save));
            }
        }
        QuickFile::Save => {
            let action = crate::gamecpp::editor_actions_host::sea_new(
                crate::editor::editor_whole::SewKind::QuickSave { save },
                sim_world,
            );
            crate::commands::runtime::post_owned(action);
        }
    }
}

pub(crate) fn record_help(bytes: &[u8], delay_ms: u32) {
    let now = ee_base::plat_core::time::milliseconds64();
    update_model(crate::ui_runtime::ui_objects::editor_form(), |model| model.help.hover(bytes, delay_ms, now));
}

pub(crate) fn set_load_text(bytes: &[u8]) {
    update_model(crate::ui_runtime::ui_objects::editor_form(), |model| model.status.set(bytes));
}

pub(crate) fn show_panels(show: bool) {
    let shell = crate::ui_runtime::ui_objects::editor_form();
    let hidden = !show;
    let mut next = None;
    update_model(shell, |model| next = model.viewport.request(hidden));
    if let Some(rectangle) = next {
        EditorEvent::Viewport { rectangle, hidden }.post();
    }
}

/// The editor may have closed between enqueue and delivery.
pub(crate) fn deliver(event: EditorEvent, sim_world: &mut ee_sim::World) -> i32 {
    let Some(form) = current_editor() else { return 0 };
    match event {
        EditorEvent::ModKey(key) => {
            crate::mods::editor::key(sim_world, key);
            0
        }
        EditorEvent::SaveTriggers => EditorForm::save_triggers(&mut Host, sim_world),
        EditorEvent::Viewport { rectangle, hidden } => {
            form.run(&mut Host, FormCommand::SetView { rectangle, hidden }, sim_world);
            0
        }
    }
}

/// World actions and the paint area share the live editor's brush.
pub(crate) fn update_brush(edit: impl FnOnce(&mut EditorBrush)) {
    update_model(crate::ui_runtime::ui_objects::editor_form(), |model| edit(&mut model.brush));
}

pub(crate) fn update_input(
    world: &crate::ui_runtime::world_form::WorldForm,
    pass: crate::ui_runtime::ui_helpers::WorldInput,
    sim_world: &mut ee_sim::World,
) {
    use crate::ui_runtime::ui_helpers::WorldInput;
    dispatch(world.key(), |editor| match pass {
        WorldInput::Keyboard => {
            if !editor.model.lock().suspended {
                crate::mods::editor::run_asked(sim_world);
            }
            if editor.update_keyboard(&mut Host, sim_world) {
                crate::input::hud_shortcuts::live::Owner::Editor(editor).dispatch(sim_world);
            }
        }
        WorldInput::Mouse => {
            if editor.update_mouse(&mut Host, sim_world) {
                crate::input::camera_ffi::pointer(crate::input::camera::View::Editor, sim_world);
            }
        }
    });
}

/// The shared world form handles activation and deactivation.
pub(crate) fn editor_slot(
    world: &crate::ui_runtime::world_form::WorldForm,
    slot: crate::ui_runtime::world_form::Slot,
    sim_world: &mut ee_sim::World,
) -> Option<isize> {
    use crate::ui_runtime::world_form::Slot;
    match slot {
        Slot::Activate | Slot::Deactivate => None,
        Slot::Destroy => {
            editors(|editors| editors.destroy(world.key(), |editor| destroy_editor(editor, sim_world)))?;
            Some(0)
        }
        Slot::Open => dispatch(world.key(), |editor| {
            editor.open(&mut Host, sim_world);
            0
        }),
        Slot::Close => dispatch(world.key(), |editor| {
            stage::close(&mut Stage, &editor.owner.camera, sim_world);
            0
        }),
        Slot::PointerMoved => dispatch(world.key(), |editor| {
            editor.preview_placement(&mut Host, sim_world);
            0
        }),
        Slot::Frame => dispatch(world.key(), |editor| {
            editor.copy_data(&mut Host, sim_world);
            0
        }),
    }
}

/// Keep the editor available to action callbacks until all owned resources are released.
fn destroy_editor(form_state: &EditorForm, sim_world: &mut ee_sim::World) {
    crate::mods::editor::closed(sim_world);
    form_state.destroy(&mut Host, sim_world);
    sim_world.editor.selected.clear();
    crate::input::camera_ffi::reset_grab(crate::input::camera::View::Editor);
    let shortcuts = form_state.shortcuts.take();
    crate::input::hud_shortcuts::live::destroy(shortcuts);
}

/// The tab `page` of the current editor. Some actions fire before the manager publishes the newly
/// constructed editor, so this is not always the one on show.
pub(crate) fn current_tab(page: EditorPage) -> Option<TabKey> {
    editors(|editors| editors.tab(None, page))
}

pub(crate) fn current_edge_scroll() -> Option<GameAction> {
    current_editor()?.edge_scroll()
}

pub(crate) fn current_load_thread() -> Option<Loader> {
    current_editor()?.load_thread()
}

/// The tab `page` of the editor `form`, or of the current one without a form.
pub(crate) fn tab(form: Option<FormKey>, page: EditorPage) -> Option<TabKey> {
    editors(|editors| editors.tab(form, page))
}

pub(crate) fn exit_after_save() {
    if let Some(form) = current_editor() {
        form.model.edit().exit_after_save = true;
    }
}

/// The selected unit `index`'s id (`EEUnitHandle`'s `kNone` past the end).
pub(crate) fn selected_unit_id(index: u32, sim_world: &ee_sim::World) -> u32 {
    sim_world.editor.selected.get(index as usize).map_or(u32::MAX, |id| id.raw())
}

pub(crate) fn selected_unit(index: u32, sim_world: &ee_sim::World) -> Option<UnitHandle> {
    let id = selected_unit_id(index, sim_world);
    ee_sim::units::ffi::UnitLookup::Live.resolve_in(sim_world, id)
}

pub(crate) fn editor_owner(shell: Option<FormKey>) -> Option<&'static crate::sim_world::WorldCell> {
    read_editor(shell, |form| form.owner).or_else(|| current_editor().map(|editor| editor.owner))
}

pub(crate) fn clear_selection(sim_world: &mut ee_sim::World) {
    run_form_command(FormCommand::ClearSelection, sim_world);
}

/// Hold the active editor through callbacks that can synchronously change tabs.
pub(crate) fn run_form_command(command: FormCommand, sim_world: &mut ee_sim::World) {
    if let Some(form) = current_editor() {
        form.run(&mut Host, command, sim_world);
    }
}
