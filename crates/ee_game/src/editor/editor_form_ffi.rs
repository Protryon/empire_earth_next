//! Own scenario editor state by world form and dispatch lifecycle, input and tab callbacks.
//! Posted actions retain the current editor for the duration of each callback.

use core::ffi::c_void;

use crate::editor::editor_events::{EditorEvent, QuickFile};
use crate::editor::editor_form::*;
use crate::editor::editor_players::SeplHost;

struct Host;

impl EditorFormHost for Host {
    fn mark(&mut self, form: &EditorForm, unit: usize, change: SelectionChange, sim_world: &mut ee_sim::World) {
        if unit == 0 {
            return;
        }
        crate::gamecpp::records::with_unit_mut_in(
            unit,
            |u| {
                u.rts.mIsEditorSelected = change == SelectionChange::Select;
            },
            sim_world,
        );
        match change {
            SelectionChange::Select => crate::gamecpp::unit_reference(form.owner, unit, sim_world),
            SelectionChange::Unmark => {}
            SelectionChange::Release => crate::gamecpp::unit_dereference(form.owner, unit, sim_world),
        }
    }

    fn open_world(
        &mut self,
        camera: &ee_sim::world::camera_targets::CameraTargets,
        players: usize,
        scroll: usize,
        sim_world: &mut ee_sim::World,
    ) -> [f32; 4] {
        crate::editor::editor_sefmx::open_world(
            &mut crate::editor::editor_sefmx::cpp,
            camera,
            players,
            scroll,
            sim_world,
        )
    }
    fn new_scroll(&mut self, sim_world: &mut ee_sim::World) -> usize {
        crate::editor::editor_sefmx::new_scroll(&mut crate::editor::editor_sefmx::cpp, sim_world)
    }

    fn preview_placement(
        &mut self,
        owner: &'static crate::sim_world::WorldCell,
        session: &ee_sim::world::game_hooks::SharedWorld,
        sim_world: &mut ee_sim::World,
    ) {
        crate::gamecpp::ghost_preview::preview_at(owner, session, crate::rts::mouse::position(), sim_world);
    }
    fn load_thread(
        &mut self,
        owner: &'static crate::sim_world::WorldCell,
        preview: std::sync::Arc<ee_sim::app::ghosts::GhostPreview>,
        _sim_world: &mut ee_sim::World,
    ) -> usize {
        crate::editor::editor_selt_direct::new(owner, preview)
    }
    fn handle(&mut self, request: EditorHandle<'_>, sim_world: &mut ee_sim::World) -> usize {
        crate::editor::editor_sefmx::handle(&mut crate::editor::editor_sefmx::cpp, request, sim_world)
    }

    fn scenario_text(
        &mut self,
        owner: &crate::sim_world::WorldCell,
        list: i32,
        index: usize,
        description: bool,
        sim_world: &mut ee_sim::World,
    ) -> Vec<u8> {
        crate::editor::editor_sefmx::scenario_text(
            owner,
            &mut crate::editor::editor_sefmx::cpp,
            list,
            index,
            description,
            sim_world,
        )
        .unwrap_or_default()
    }

    fn write_trigger_report(&mut self, text: &[u8]) {
        crate::editor::editor_sefmx_direct::write_trigger_report(text);
    }

    fn post_initial_tab(&mut self, tab: &EditorTab) -> bool {
        if !crate::ui_runtime::uit_globals::sh_has_user_interface() {
            return false;
        }
        crate::ui_host::ui14a_direct::sh_post_select_tab(tab.flag as u8, tab.group as i32);
        true
    }

    fn shortcut(&mut self, form: &EditorForm, group: u32, key: i32, modifiers: [i32; 2], events: [usize; 3]) {
        use crate::editor::editor_sefmx_direct::sefm_key;
        let [first, second] = modifiers.map(sefm_key);
        crate::input::hud_shortcuts::live::Owner::Editor(form).register(
            group,
            sefm_key(key),
            [first, second, ee_base::input::hotkey::KEY_NONE],
            [events[0], events[1], events[2], 0],
            false,
        );
    }

    fn quick_file(&mut self, command: QuickFile, sim_world: &mut ee_sim::World) {
        quick_file(command, sim_world);
    }
}

impl SeplHost for Host {
    fn technology_lists(
        &mut self,
        request: crate::editor::editor_players::tech::Request,
        sim_world: &mut ee_sim::World,
    ) -> crate::editor::editor_players::tech::Lists {
        request.run(sim_world)
    }

    fn player_changed(&mut self, sim_world: &mut ee_sim::World) {
        player_changed(sim_world);
    }

    fn op(&mut self, op: u32, p: [usize; 3], i: &mut [i32; 4], f: &mut [f32; 4], sim_world: &mut ee_sim::World) -> i32 {
        if op >= 800 {
            return crate::editor::editor_sefmx::compose(&mut crate::editor::editor_sefmx::cpp, op, p, i, f, sim_world);
        }
        crate::editor::editor_world::host(crate::sim_world::WorldScope::outputs(sim_world), op, i, f, |i, f| {
            crate::editor::editor_direct::sepl(None, op, p, i, f, sim_world)
        })
    }
}

static EDITORS: registry::EditorRegistry = registry::EditorRegistry::new();

/// Publish the editor before building the tabs that access its model.
pub(crate) fn construct_editor(
    form: *mut c_void,
    owner: &'static crate::sim_world::WorldCell,
    session: std::sync::Arc<ee_sim::world::game_hooks::SharedWorld>,
    sim_world: &mut ee_sim::World,
) {
    let shell = form as usize;
    construct(
        &mut crate::editor::editor_sefmx::cpp,
        shell,
        |sim_world| {
            let editor = EDITORS.register(shell, owner, session);
            crate::input::camera_ffi::reset_grab(crate::input::camera::View::Editor);
            editor.build(&mut Host, sim_world);
        },
        sim_world,
    );
}

/// The reader must not call the host or reenter the registry.
fn read_editor<T>(shell: usize, read: impl FnOnce(&EditorForm) -> T) -> Option<T> {
    EDITORS.read(shell, read)
}

/// During construction the editor is registered but the manager may still point at a different form.
pub(crate) fn building_model(shell: usize) -> SharedEditorModel {
    read_editor(shell, |form| form.model.clone()).expect("editor registered before building its controls")
}

pub(super) fn building_tab(
    shell: usize,
) -> (SharedEditorModel, &'static crate::sim_world::WorldCell, std::sync::Arc<ee_sim::world::game_hooks::SharedWorld>) {
    read_editor(shell, |form| (form.model.clone(), form.owner, form.session.clone()))
        .expect("editor registered before building the tab")
}

/// A radio check can immediately run the elevation file callback. Publish the mode first.
pub(crate) fn select_map_mode(shell: usize, mode: crate::editor::editor_map::MapMode) {
    update_model(shell, |model| model.map_mode = mode);
}

/// Edit one form's state without accessing its controls. Do not call the host from the edit.
pub(crate) fn update_model(shell: usize, edit: impl FnOnce(&mut EditorModel)) {
    read_editor(shell, |form| edit(&mut form.model.lock()));
}

/// Capture the placement owner alongside the model edit. Rotation itself can reenter the editor.
pub(super) fn rotate_units(
    shell: usize,
    input: crate::editor::editor_unit::RotationInput,
) -> Option<(f32, &'static crate::sim_world::WorldCell, std::sync::Arc<ee_sim::world::game_hooks::SharedWorld>)> {
    read_editor(shell, |form| {
        let angle = form.model.lock().unit_rotation.input(input)?;
        Some((angle, form.owner, form.session.clone()))
    })
    .flatten()
}

/// Resolve localized slider text outside the model lock and retain it for Store.
pub(crate) fn update_effect_slider(
    shell: usize,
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
    let form = crate::ui_runtime::ui_objects::editor_form() as usize;
    let mut action = None;
    update_model(form, |model| action = model.trigger_rows.edit(edit));
    if let Some(action) = action {
        crate::editor::editor_tabsx::statement_action(form, action, sim_world);
    }
}

pub(crate) fn change_trigger_options(update: impl FnOnce(&mut crate::editor::editor_trigger::TriggerOptions)) {
    update_model(crate::ui_runtime::ui_objects::editor_form() as usize, |model| update(&mut model.trigger_options));
}

/// Update one field without holding a model lock across any callbacks.
pub(crate) fn set_trigger_text(description: bool, bytes: &[u8]) {
    read_editor(crate::ui_runtime::ui_objects::editor_form() as usize, |form| {
        form.model.lock().trigger_draft.set(description, bytes);
    });
}

pub(crate) fn player_selector(shell: usize) -> crate::editor::editor_players::PlayerSelector {
    read_editor(shell, |form| form.model.lock().player_selector).unwrap_or_default()
}

/// Release the editor registry and model before the event refreshes Units and Tech.
pub(crate) fn choose_player(line: usize, sim_world: &mut ee_sim::World) {
    let shell = crate::ui_runtime::ui_objects::editor_form() as usize;
    if read_editor(shell, |form| form.model.lock().player_selector.select(line)) == Some(true) {
        player_changed(sim_world);
    }
}

pub(crate) fn player_changed(sim_world: &mut ee_sim::World) {
    let shell = crate::ui_runtime::ui_objects::editor_form();
    if !shell.is_null() {
        crate::editor::scenario_editor_ffi::dispatch(
            shell as usize,
            crate::editor::scenario_editor::EE_SCREENS_SE_NEW_PLAYER,
            sim_world,
        );
    }
}

pub(crate) fn game_options(shell: usize) -> Option<crate::editor::editor_players::options::GameOptions> {
    read_editor(shell, |form| form.model.lock().game_options)
}

pub(crate) fn diplomacy_grid(shell: usize) -> Option<(crate::editor::editor_players::DiplomacyGrid, usize)> {
    read_editor(shell, |form| {
        let model = form.model.lock();
        (model.diplomacy.clone(), model.player_counts.count() as usize)
    })
}

fn show_pair_help(id: i32, delay: u32) {
    record_help(crate::hud::hud_direct::resource_string(i64::from(id)).unwrap_or_default(), delay);
}

pub(crate) fn toggle_diplomacy(shell: usize, control: u32) {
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

pub(crate) fn player_counts(shell: usize) -> crate::editor::editor_players::PlayerCounts {
    read_editor(shell, |form| form.model.lock().player_counts).unwrap_or_default()
}

pub(crate) fn technologies(
    shell: usize,
) -> Option<(crate::editor::editor_players::tech::Lists, u32, crate::editor::editor_players::TechFilter, bool)> {
    read_editor(shell, |form| {
        let model = form.model.lock();
        (model.tech_lists.clone(), model.player_selector.index() as u32, model.tech_filter, model.display_epochs)
    })
}

pub(crate) fn tech_filter(shell: usize) -> crate::editor::editor_players::TechFilter {
    read_editor(shell, |form| form.model.lock().tech_filter).unwrap_or_default()
}

pub(crate) fn player_slider(shell: usize, id: u32) -> Option<crate::editor::editor_players::options::PlayerSlider> {
    read_editor(shell, |form| form.model.lock().player_slider(id).copied()).flatten()
}

pub(crate) fn player_civ(shell: usize, row: usize) -> crate::editor::editor_players::civs::Civilization {
    read_editor(shell, |form| form.model.lock().player_civs[row].clone()).unwrap_or_default()
}

pub(crate) fn player_engine(shell: usize, row: usize) -> crate::editor::editor_players::engine::EngineChoice {
    read_editor(shell, |form| form.model.lock().player_engines[row]).unwrap_or_default()
}

pub(crate) fn epoch_lines(
    shell: usize,
    field: crate::editor::editor_players::epochs::EpochField,
    text: impl FnMut(u32) -> String,
) -> Vec<String> {
    let Some((row, titles)) = read_editor(shell, |form| {
        let model = form.model.lock();
        (model.player_epochs[field.row], model.epoch_titles.clone())
    }) else {
        return Vec::new();
    };
    field.lines(row, &titles, text)
}

pub(crate) fn player_epochs(shell: usize, row: usize) -> crate::editor::editor_players::epochs::EpochRange {
    read_editor(shell, |form| form.model.lock().player_epochs[row]).unwrap_or_default()
}

pub(crate) fn player_identity(shell: usize, player: usize) -> crate::editor::editor_players::PlayerIdentity {
    read_editor(shell, |form| form.model.lock().player_identities[player].clone()).unwrap_or_default()
}

pub(crate) fn player_resource(shell: usize, field: crate::editor::editor_players::PlayerResource) -> (bool, String) {
    read_editor(shell, |form| {
        let model = form.model.lock();
        let (shown, text) = field.read(&model.player_resources);
        (shown, text.to_owned())
    })
    .unwrap_or_default()
}

pub(crate) fn player_check(shell: usize, check: crate::editor::editor_players::PlayerCheck) -> (bool, bool) {
    read_editor(shell, |form| check.state(&form.model.lock().player_checks)).unwrap_or_default()
}

pub(crate) fn display_epochs(shell: usize) -> bool {
    read_editor(shell, |form| form.model.lock().display_epochs).unwrap_or_default()
}

pub(crate) fn set_display_epochs(shell: usize, shown: bool, sim_world: &mut ee_sim::World) {
    if let Some(group) = update_tech_lists(shell, |model| model.display_epochs = shown) {
        crate::editor::editor_calls::with_players(group, |tab, h| tab.rebuild_tech_lists(h, sim_world));
    }
}

pub(crate) fn select_tech_filter(
    shell: usize,
    filter: crate::editor::editor_players::TechFilter,
    sim_world: &mut ee_sim::World,
) {
    if let Some(group) = update_tech_lists(shell, |model| model.tech_filter = filter) {
        crate::editor::editor_calls::with_players(group, |tab, h| tab.fill_tech_lists(h, sim_world));
    }
}

/// Return the group after releasing the model lock. Rebuilding reenters the model for sort keys.
fn update_tech_lists(shell: usize, update: impl FnOnce(&mut EditorModel)) -> Option<usize> {
    read_editor(shell, |form| {
        update(&mut form.model.lock());
        form.get(EE_SCREENS_SEFM_GROUP + crate::editor::editor_ids::EE_SCREENS_SE_EDITOR_TAB_PLAYERS as u32)
    })
}

pub(crate) fn player_page(shell: usize) -> crate::editor::editor_players::PlayerPage {
    read_editor(shell, |form| form.model.lock().player_page).unwrap_or_default()
}

pub(crate) fn unit_palette(shell: usize) -> crate::editor::editor_unit::UnitPalette {
    read_editor(shell, |form| form.model.lock().unit_palette).unwrap_or_default()
}

pub(crate) fn unit_status(shell: usize) -> std::sync::Arc<crate::editor::editor_unit::status::UnitStatus> {
    read_editor(shell, |form| form.model.lock().unit_status.clone()).unwrap_or_default()
}

pub(crate) fn cargo(shell: usize) -> crate::editor::editor_unit::classes::Cargo {
    read_editor(shell, |form| form.model.lock().cargo.clone()).unwrap_or_default()
}

pub(crate) fn unit_classes(shell: usize) -> crate::editor::editor_unit::classes::UnitClasses {
    read_editor(shell, |form| form.model.lock().unit_classes.clone()).unwrap_or_default()
}

pub(crate) fn select_unit_class(shell: usize, line: usize, sim_world: &mut ee_sim::World) {
    use crate::editor::editor_calls::{segr_tab, seun_call};
    let group = read_editor(shell, |form| {
        if !form.model.lock().unit_classes.select(line) {
            return 0;
        }
        form.get(EE_SCREENS_SEFM_GROUP + 3)
    });
    if let Some(group) = group.filter(|&g| g != 0) {
        seun_call(segr_tab(group), crate::editor::editor_unit_ffi::EE_SCREENS_SEUN_SELECT, 0, 0, sim_world);
    }
}

pub(crate) fn unit_filters(shell: usize) -> crate::editor::editor_unit::UnitFilters {
    read_editor(shell, |form| form.model.lock().unit_filters).unwrap_or_default()
}

pub(crate) fn select_unit_filter(
    shell: usize,
    filter: crate::editor::editor_unit::UnitFilter,
    sim_world: &mut ee_sim::World,
) {
    change_unit_list(shell, |model| filter.select(&mut model.unit_filters), sim_world);
}

pub(crate) fn select_unit_palette(
    shell: usize,
    palette: crate::editor::editor_unit::UnitPalette,
    sim_world: &mut ee_sim::World,
) {
    change_unit_list(shell, |model| model.unit_palette = palette, sim_world);
}

fn change_unit_list(shell: usize, change: impl FnOnce(&mut EditorModel), sim_world: &mut ee_sim::World) {
    use crate::editor::editor_calls::{segr_tab, seun_call, EE_SCREENS_SEUN_REFRESH};
    let group = read_editor(shell, |form| {
        change(&mut form.model.lock());
        form.get(EE_SCREENS_SEFM_GROUP + 3)
    });
    // Refresh can trigger selection and placement callbacks. Release both locks first.
    if let Some(group) = group.filter(|&g| g != 0) {
        seun_call(segr_tab(group), EE_SCREENS_SEUN_REFRESH, 0, 0, sim_world);
    }
}

pub(crate) fn unit_rotation(shell: usize) -> crate::editor::editor_unit::UnitRotation {
    read_editor(shell, |form| form.model.lock().unit_rotation).unwrap_or_default()
}

/// The Units tab's command gesture while it faces: a copy, drawn without holding the editor or model lock.
pub(crate) fn facing_unit_command() -> Option<crate::input::command_units::gesture::Gesture> {
    read_editor(crate::ui_runtime::ui_objects::editor_form() as usize, |form| {
        let model = form.model.lock();
        model.unit_command.facing.map(|_| model.unit_command.clone())
    })
    .flatten()
}

pub(crate) fn editor_selection_box() -> Option<ee_base::math::types::GeRectangle> {
    read_editor(crate::ui_runtime::ui_objects::editor_form() as usize, |form| {
        let model = form.model.lock();
        model.unit_selection.outline().or_else(|| model.object_selection.outline())
    })
    .flatten()
}

/// The editor can be scaled after construction. Help popups and the minimap use the same live bounds.
pub(crate) fn editor_bounds() -> Option<ee_base::plat_ui::rect::UiRect> {
    crate::ui_runtime::world_form::get(crate::ui_runtime::ui_objects::editor_form()).map(|form| form.rectangle())
}

pub(crate) fn editor_snapshot() -> EditorModel {
    read_editor(crate::ui_runtime::ui_objects::editor_form() as usize, EditorForm::snapshot).unwrap_or_default()
}

pub(crate) fn editor_handle(slot: u32) -> usize {
    read_editor(crate::ui_runtime::ui_objects::editor_form() as usize, |form| form.get(slot)).unwrap_or_default()
}

pub(crate) fn select_tab(index: u32, sim_world: &mut ee_sim::World) {
    if let Some(tab) = EDITOR_TABS.get(index as usize) {
        select_group(tab.flag, index as usize, sim_world);
    }
}

/// The UI message supplies the group flag separately from the page index.
/// Selection can reenter the editor through the outgoing tab's save callbacks.
pub(crate) fn select_group(flag: u32, index: usize, sim_world: &mut ee_sim::World) {
    if let Some(form) = EDITORS.current() {
        form.select_tab(&mut Host, flag, index, sim_world);
    }
}

/// The UI bridge and the scripted editor issue the same commands without looking up a button.
pub(crate) fn quick_file(command: QuickFile, sim_world: &mut ee_sim::World) {
    let shell = crate::ui_runtime::ui_objects::editor_form() as usize;
    let Some(owner) = read_editor(shell, |form| form.quick_action.load(core::sync::atomic::Ordering::Relaxed)) else {
        return;
    };
    if owner == 0 {
        return;
    }
    match command {
        QuickFile::Load => {
            if let Some(form) = EDITORS.current() {
                form.post_suspended(&mut Host, EE_SCREENS_SEFM_POST_40C, owner, sim_world);
            }
        }
        QuickFile::Save => {
            let action = crate::gamecpp::editor_actions_host::sea_new(
                crate::editor::editor_whole::EE_SCREENS_SEW_QUICK_SAVE,
                owner,
                [0; 4],
                sim_world,
            );
            crate::commands::runtime::post(action);
            crate::gamecpp::game_actions_cpp_host::release(action, sim_world);
        }
    }
}

pub(crate) fn record_help(bytes: &[u8], delay_ms: u32) {
    let now = ee_base::plat_core::time::milliseconds64();
    update_model(crate::ui_runtime::ui_objects::editor_form() as usize, |model| model.help.hover(bytes, delay_ms, now));
}

pub(crate) fn set_load_text(bytes: &[u8]) {
    update_model(crate::ui_runtime::ui_objects::editor_form() as usize, |model| model.status.set(bytes));
}

pub(crate) fn show_panels(show: bool) {
    let shell = crate::ui_runtime::ui_objects::editor_form() as usize;
    let hidden = !show;
    let mut next = None;
    update_model(shell, |model| next = model.viewport.request(hidden));
    if let Some(rectangle) = next {
        EditorEvent::Viewport { rectangle, hidden }.post();
    }
}

/// The editor may have closed between enqueue and delivery.
pub(crate) fn deliver(event: EditorEvent, sim_world: &mut ee_sim::World) -> i32 {
    let Some(form) = EDITORS.current() else { return 0 };
    match event {
        EditorEvent::SaveTriggers => EditorForm::save_triggers(form.owner, &mut Host, sim_world),
        EditorEvent::Viewport { rectangle, hidden } => {
            form.run(&mut Host, FormCommand::SetView { rectangle, hidden }, sim_world);
            crate::frame::request_redraw();
            0
        }
    }
}

/// Copy the latest drag while the form remains in the registry.
pub(crate) fn unit_selection() -> Option<crate::editor::editor_object::selection::Selection> {
    read_editor(crate::ui_runtime::ui_objects::editor_form() as usize, |form| form.model.lock().unit_selection)
}

/// World actions and the paint area share the live editor's brush.
pub(crate) fn update_brush(edit: impl FnOnce(&mut EditorBrush)) {
    update_model(crate::ui_runtime::ui_objects::editor_form() as usize, |model| edit(&mut model.brush));
}

pub(crate) fn update_input(
    world: &crate::ui_runtime::world_form::WorldForm,
    pass: crate::ui_runtime::ui_helpers::WorldInput,
    sim_world: &mut ee_sim::World,
) {
    use crate::ui_runtime::ui_helpers::WorldInput;
    EDITORS.dispatch(world.address(), |editor| match pass {
        WorldInput::Keyboard => {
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
            EDITORS.destroy(world.address(), |editor| destroy_editor(editor, sim_world))?;
            Some(0)
        }
        Slot::Open => EDITORS.dispatch(world.address(), |editor| {
            editor.open(&mut Host, sim_world);
            0
        }),
        Slot::Close => EDITORS.dispatch(world.address(), |editor| {
            crate::editor::editor_sefmx::close(
                &mut crate::editor::editor_sefmx::cpp,
                &editor.session.camera,
                sim_world,
            );
            0
        }),
        Slot::CopyData => EDITORS.dispatch(world.address(), |editor| {
            editor.copy_data(&mut Host, sim_world);
            0
        }),
    }
}

/// Keep the editor available to action callbacks until all owned resources are released.
fn destroy_editor(form_state: &EditorForm, sim_world: &mut ee_sim::World) {
    form_state.destroy(&mut Host, sim_world);
    crate::input::camera_ffi::reset_grab(crate::input::camera::View::Editor);
    let shortcuts = core::mem::take(&mut *form_state.shortcuts.lock().unwrap_or_else(|e| e.into_inner()));
    crate::input::hud_shortcuts::live::destroy(shortcuts);
}

/// Some actions fire before the manager publishes the newly constructed editor.
pub(crate) fn active_handle(slot: u32) -> usize {
    EDITORS.current().map_or(0, |form| form.get(slot))
}

pub(crate) fn tab_group(shell: usize, tab: u32) -> usize {
    EDITORS.tab_group(shell, tab)
}

pub(crate) fn exit_after_save() {
    if let Some(form) = EDITORS.current() {
        form.set(EE_SCREENS_SEFM_EXIT_AFTER_SAVE, 1);
    }
}

pub(crate) fn selected_unit_count() -> u32 {
    EDITORS.current().map_or(0, |editor| editor.selected_count() as u32)
}

pub(crate) fn selected_unit_id(index: u32) -> u32 {
    EDITORS.current().map_or(u32::MAX, |editor| editor.selected_id(index as usize))
}

/// The selected ID and its registry belong to the same editor, even if
/// another form becomes active before the caller acts on the selection.
pub(crate) fn selected_unit(index: u32, sim_world: &ee_sim::World) -> usize {
    let Some(editor) = EDITORS.current() else { return 0 };
    let id = editor.selected_id(index as usize);
    {
        let w = &*sim_world;
        ee_sim::units::ffi::UnitLookup::Live.resolve_in(w, id)
    }
}

pub(crate) fn editor_owner(shell: usize) -> Option<&'static crate::sim_world::WorldCell> {
    if shell != 0 {
        if let Some(owner) = read_editor(shell, |form| form.owner) {
            return Some(owner);
        }
    }
    EDITORS.current().map(|editor| editor.owner)
}

/// Hold the active editor through callbacks that can synchronously change tabs.
pub(crate) fn run_form_command(command: FormCommand, sim_world: &mut ee_sim::World) {
    if let Some(form) = EDITORS.current() {
        form.run(&mut Host, command, sim_world);
    }
}
