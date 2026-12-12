//! `extern "C"` for the scenario editor's main form whole in Rust (`editor_form.rs`): the object
//! `EEUIFScenarioEditor` holds, made, built, called and freed by it, its slots read and set by its accessors, its
//! selection read by `GetSelectedUnit`, and the trigger-only save run by its Ctrl+S event. The shared control ops
//! (below 100) are `ee_screenscpp_sepl` (`Scenario Editor/EESERBUnitTypes.cpp`), the form's own `editor_sefmx.rs`
//! (over `ee_screenscpp_sefmx`, `Scenario Editor/EEUIFScenarioEditor.cpp`).

use core::ffi::c_void;

use crate::screens::editor_form::*;
use crate::screens::editor_players::SeplHost;
use crate::screens::editor_sefmx::{cpp, EE_SCREENS_SEFMX_BASE_COPY_DATA};

struct Host;

impl EditorFormHost for Host {
    fn post_initial_tab(&mut self, tab: &EditorTab) -> bool {
        if !crate::screens::uit_globals::sh_has_user_interface() {
            return false;
        }
        crate::screens::ui14a_direct::sh_post_select_tab(tab.flag as u8, tab.group as i32);
        true
    }

    fn shortcut(&mut self, form: &EditorForm, group: u32, key: i32, modifiers: [i32; 2], events: [usize; 3]) {
        use super::editor_sefmx_direct::sefm_key;
        let [first, second] = modifiers.map(sefm_key);
        super::hud_shortcuts::live::Owner::Editor(form).register(
            group,
            sefm_key(key),
            [first, second, ee_base::input::hotkey::KEY_NONE],
            [events[0], events[1], events[2], 0],
            false,
        );
    }

    fn quick_file(&mut self, save: bool) {
        quick_file(save);
    }
}

impl SeplHost for Host {
    fn technology_lists(
        &mut self,
        request: crate::screens::editor_players::tech::Request,
    ) -> crate::screens::editor_players::tech::Lists {
        request.run()
    }

    fn player_changed(&mut self) {
        player_changed();
    }

    fn op(&mut self, op: u32, p: [usize; 3], i: &mut [i32; 4], f: &mut [f32; 4]) -> i32 {
        // SAFETY: the editor supplies the live objects and buffers for this operation.
        unsafe {
            if op >= 800 {
                crate::screens::editor_sefmx::compose(&mut crate::screens::editor_sefmx::cpp, op, p, i, f)
            } else {
                let p = p.map(|x| x as *mut c_void);
                crate::screens::editor_world::host(op, i, f, |i, f| {
                    crate::screens::editor_direct::sepl(op, p.as_ptr(), i, f)
                })
            }
        }
    }
}

/// The editor form (opaque to C++).
pub struct EeScreensSeForm(EditorForm);

/// The live editor form's object (one at a time: `gUIManager->mScenarioEditorForm`'s `mRust`), NULL without one.
static EDITOR: core::sync::atomic::AtomicPtr<EeScreensSeForm> =
    core::sync::atomic::AtomicPtr::new(core::ptr::null_mut());

/// The live editor form's object (`EEUIFScenarioEditor::mRust`), NULL without one.
pub(crate) fn editor_rust() -> *const EeScreensSeForm {
    EDITOR.load(core::sync::atomic::Ordering::Acquire)
}

/// The form's object over the C++ `EEUIFScenarioEditor` `shell`, empty until `EE_SCREENS_SEFM_BUILD` (the shell
/// stores it first: the build's controls call back into it). Freed by `ee_screens_sefm_free`.
pub fn ee_screens_sefm_new(shell: *mut c_void) -> *mut EeScreensSeForm {
    Box::into_raw(Box::new(EeScreensSeForm(EditorForm::new(shell as usize))))
}

/// `EEUIFScenarioEditor`'s constructor after `UIForm`'s (`shell` the C++ form): its rectangle (0, 0, 1023, 767),
/// the form's object made into `*out` (the build's controls call back into it), built, the civilization builder's
/// points, the music file name `<NONE>`.
///
/// # Safety
/// `out` is the shell's `mRust`.
pub unsafe fn ee_screens_sefm_construct(shell: *mut c_void, out: *mut *mut EeScreensSeForm) {
    construct(&mut crate::screens::editor_sefmx::cpp, shell as usize, || {
        let form = ee_screens_sefm_new(shell);
        unsafe { *out = form };
        EDITOR.store(form, core::sync::atomic::Ordering::Release);
        editors().insert(shell as usize, form as usize);
        super::camera_ffi::ee_screens_camera_grab_reset(1);
        unsafe { (*form).0.build(&mut Host) };
    });
}

/// The editor forms' Rust objects by their C++ form (`UIForm*`).
static EDITORS: std::sync::Mutex<std::collections::BTreeMap<usize, usize>> =
    std::sync::Mutex::new(std::collections::BTreeMap::new());

fn editors() -> std::sync::MutexGuard<'static, std::collections::BTreeMap<usize, usize>> {
    EDITORS.lock().unwrap_or_else(|e| e.into_inner())
}

/// Copy data under the registry lock so destruction cannot race the read.
/// The reader must not call the host or reenter the registry.
fn read_editor<T>(shell: usize, read: impl FnOnce(&EditorForm) -> T) -> Option<T> {
    let registry = editors();
    let &object = registry.get(&shell)?;
    // SAFETY: construct registers the live form before build. Destroy removes it before freeing it.
    Some(read(unsafe { &(*(object as *const EeScreensSeForm)).0 }))
}

/// During construction the editor is registered but the manager may still point at a different form.
pub(crate) fn building_model(shell: usize) -> SharedEditorModel {
    read_editor(shell, |form| form.model.clone()).expect("editor registered before building its controls")
}

/// A radio check can immediately run the elevation file callback. Publish the mode first.
pub(crate) fn select_map_mode(shell: usize, mode: crate::screens::editor_map::MapMode) {
    update_model(shell, |model| model.map_mode = mode);
}

/// Edit one form's state without accessing its controls. Do not call the host from the edit.
pub(crate) fn update_model(shell: usize, edit: impl FnOnce(&mut EditorModel)) {
    read_editor(shell, |form| edit(&mut form.model.lock()));
}

/// Resolve localized slider text outside the model lock and retain it for Store.
pub(crate) fn update_effect_slider(
    shell: usize,
    index: usize,
    edit: impl FnOnce(&mut crate::screens::editor_players::options::PlayerSlider),
) {
    let mut changed = None;
    update_model(shell, |model| {
        if let Some(slider) = model.trigger_draft.effect_sliders.get_mut(index) {
            edit(&mut slider.track);
            changed = Some(*slider);
        }
    });
    let Some((label, text)) = changed.and_then(|slider| {
        slider.caption(|id| crate::screens::hud_direct::resource_string(i64::from(id)).unwrap_or_default().to_vec())
    }) else {
        return;
    };
    update_model(shell, |model| {
        model.trigger_draft.effect_captions[label as usize].text = text.into();
    });
}

pub(crate) fn edit_clause(edit: crate::screens::editor_trigger::ClauseEdit) {
    let form = crate::screens::ui_objects::editor_form() as usize;
    let mut action = None;
    update_model(form, |model| action = model.trigger_rows.edit(edit));
    if let Some(action) = action {
        crate::screens::editor_tabsx::statement_action(form, action);
    }
}

pub(crate) fn change_trigger_options(update: impl FnOnce(&mut crate::screens::editor_trigger::TriggerOptions)) {
    update_model(crate::screens::ui_objects::editor_form() as usize, |model| update(&mut model.trigger_options));
}

/// Update one field without holding a model lock across any callbacks.
pub(crate) fn set_trigger_text(description: bool, bytes: &[u8]) {
    read_editor(crate::screens::ui_objects::editor_form() as usize, |form| {
        form.model.lock().trigger_draft.set(description, bytes);
    });
}

pub(crate) fn player_selector(shell: usize) -> crate::screens::editor_players::PlayerSelector {
    read_editor(shell, |form| form.model.lock().player_selector).unwrap_or_default()
}

/// Release the editor registry and model before the event refreshes Units and Tech.
pub(crate) fn choose_player(line: usize) {
    let shell = crate::screens::ui_objects::editor_form() as usize;
    if read_editor(shell, |form| form.model.lock().player_selector.select(line)) == Some(true) {
        player_changed();
    }
}

pub(crate) fn player_changed() {
    let shell = crate::screens::ui_objects::editor_form();
    if !shell.is_null() {
        crate::screens::scenario_editor_ffi::dispatch(
            shell as usize,
            crate::screens::scenario_editor::EE_SCREENS_SE_NEW_PLAYER,
        );
    }
}

pub(crate) fn game_options(shell: usize) -> Option<crate::screens::editor_players::options::GameOptions> {
    read_editor(shell, |form| form.model.lock().game_options)
}

pub(crate) fn diplomacy_grid(shell: usize) -> Option<(crate::screens::editor_players::DiplomacyGrid, usize)> {
    read_editor(shell, |form| {
        let model = form.model.lock();
        (model.diplomacy.clone(), model.player_counts.count() as usize)
    })
}

fn show_pair_help(id: i32, delay: u32) {
    record_help(crate::screens::hud_direct::resource_string(i64::from(id)).unwrap_or_default(), delay);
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

pub(crate) fn player_counts(shell: usize) -> crate::screens::editor_players::PlayerCounts {
    read_editor(shell, |form| form.model.lock().player_counts).unwrap_or_default()
}

pub(crate) fn technologies(
    shell: usize,
) -> Option<(crate::screens::editor_players::tech::Lists, u32, crate::screens::editor_players::TechFilter, bool)> {
    read_editor(shell, |form| {
        let model = form.model.lock();
        (model.tech_lists.clone(), model.player_selector.index() as u32, model.tech_filter, model.display_epochs)
    })
}

pub(crate) fn tech_filter(shell: usize) -> crate::screens::editor_players::TechFilter {
    read_editor(shell, |form| form.model.lock().tech_filter).unwrap_or_default()
}

pub(crate) fn player_slider(shell: usize, id: u32) -> Option<crate::screens::editor_players::options::PlayerSlider> {
    read_editor(shell, |form| form.model.lock().player_slider(id).copied()).flatten()
}

pub(crate) fn player_civ(shell: usize, row: usize) -> crate::screens::editor_players::civs::Civilization {
    read_editor(shell, |form| form.model.lock().player_civs[row].clone()).unwrap_or_default()
}

pub(crate) fn player_engine(shell: usize, row: usize) -> crate::screens::editor_players::engine::EngineChoice {
    read_editor(shell, |form| form.model.lock().player_engines[row]).unwrap_or_default()
}

pub(crate) fn player_epochs(shell: usize, row: usize) -> crate::screens::editor_players::epochs::EpochRange {
    read_editor(shell, |form| form.model.lock().player_epochs[row]).unwrap_or_default()
}

pub(crate) fn player_identity(shell: usize, player: usize) -> crate::screens::editor_players::PlayerIdentity {
    read_editor(shell, |form| form.model.lock().player_identities[player].clone()).unwrap_or_default()
}

pub(crate) fn player_resource(shell: usize, field: crate::screens::editor_players::PlayerResource) -> (bool, String) {
    read_editor(shell, |form| {
        let model = form.model.lock();
        let (shown, text) = field.read(&model.player_resources);
        (shown, text.to_owned())
    })
    .unwrap_or_default()
}

pub(crate) fn player_check(shell: usize, check: crate::screens::editor_players::PlayerCheck) -> (bool, bool) {
    read_editor(shell, |form| check.state(&form.model.lock().player_checks)).unwrap_or_default()
}

pub(crate) fn display_epochs(shell: usize) -> bool {
    read_editor(shell, |form| form.model.lock().display_epochs).unwrap_or_default()
}

pub(crate) fn set_display_epochs(shell: usize, shown: bool) {
    if let Some(group) = update_tech_lists(shell, |model| model.display_epochs = shown) {
        crate::screens::editor_calls::with_players(group, |tab, h| tab.rebuild_tech_lists(h));
    }
}

pub(crate) fn select_tech_filter(shell: usize, filter: crate::screens::editor_players::TechFilter) {
    if let Some(group) = update_tech_lists(shell, |model| model.tech_filter = filter) {
        crate::screens::editor_calls::with_players(group, |tab, h| tab.fill_tech_lists(h));
    }
}

/// Return the group after releasing the model lock. Rebuilding reenters the model for sort keys.
fn update_tech_lists(shell: usize, update: impl FnOnce(&mut EditorModel)) -> Option<usize> {
    read_editor(shell, |form| {
        update(&mut form.model.lock());
        form.get(EE_SCREENS_SEFM_GROUP + crate::screens::editor_ids::EE_SCREENS_SE_EDITOR_TAB_PLAYERS as u32)
    })
}

pub(crate) fn player_page(shell: usize) -> crate::screens::editor_players::PlayerPage {
    read_editor(shell, |form| form.model.lock().player_page).unwrap_or_default()
}

pub(crate) fn unit_palette(shell: usize) -> crate::screens::editor_unit::UnitPalette {
    read_editor(shell, |form| form.model.lock().unit_palette).unwrap_or_default()
}

pub(crate) fn unit_status(shell: usize) -> std::sync::Arc<crate::screens::editor_unit::status::UnitStatus> {
    read_editor(shell, |form| form.model.lock().unit_status.clone()).unwrap_or_default()
}

pub(crate) fn cargo(shell: usize) -> crate::screens::editor_unit::classes::Cargo {
    read_editor(shell, |form| form.model.lock().cargo.clone()).unwrap_or_default()
}

pub(crate) fn unit_classes(shell: usize) -> crate::screens::editor_unit::classes::UnitClasses {
    read_editor(shell, |form| form.model.lock().unit_classes.clone()).unwrap_or_default()
}

pub(crate) fn select_unit_class(shell: usize, line: usize) {
    use crate::screens::editor_calls::{segr_tab, seun_call};
    let group = read_editor(shell, |form| {
        if !form.model.lock().unit_classes.select(line) {
            return 0;
        }
        form.get(EE_SCREENS_SEFM_GROUP + 3)
    });
    if let Some(group) = group.filter(|&g| g != 0) {
        seun_call(segr_tab(group), crate::screens::editor_unit_ffi::EE_SCREENS_SEUN_SELECT, 0, 0);
    }
}

pub(crate) fn unit_filters(shell: usize) -> crate::screens::editor_unit::UnitFilters {
    read_editor(shell, |form| form.model.lock().unit_filters).unwrap_or_default()
}

pub(crate) fn select_unit_filter(shell: usize, filter: crate::screens::editor_unit::UnitFilter) {
    change_unit_list(shell, |model| filter.select(&mut model.unit_filters));
}

pub(crate) fn select_unit_palette(shell: usize, palette: crate::screens::editor_unit::UnitPalette) {
    change_unit_list(shell, |model| model.unit_palette = palette);
}

fn change_unit_list(shell: usize, change: impl FnOnce(&mut EditorModel)) {
    use crate::screens::editor_calls::{segr_tab, seun_call, EE_SCREENS_SEUN_REFRESH};
    let group = read_editor(shell, |form| {
        change(&mut form.model.lock());
        form.get(EE_SCREENS_SEFM_GROUP + 3)
    });
    // Refresh can trigger selection and placement callbacks. Release both locks first.
    if let Some(group) = group.filter(|&g| g != 0) {
        seun_call(segr_tab(group), EE_SCREENS_SEUN_REFRESH, 0, 0);
    }
}

pub(crate) fn unit_rotation(shell: usize) -> crate::screens::editor_unit::UnitRotation {
    read_editor(shell, |form| form.model.lock().unit_rotation).unwrap_or_default()
}

/// Copy the gesture, then draw without holding the editor or model lock.
pub(crate) fn draw_unit_command() {
    let command = read_editor(crate::screens::ui_objects::editor_form() as usize, |form| {
        let model = form.model.lock();
        model.unit_command.facing.map(|_| model.unit_command.clone())
    })
    .flatten();
    if let Some(command) = command {
        command.draw();
    }
}

pub(crate) fn editor_selection_box() -> Option<ee_base::math::types::GeRectangle> {
    read_editor(crate::screens::ui_objects::editor_form() as usize, |form| {
        let model = form.model.lock();
        model.unit_selection.outline().or_else(|| model.object_selection.outline())
    })
    .flatten()
}

/// The editor can be scaled after construction. Help popups and the minimap use the same live bounds.
pub(crate) fn editor_bounds(shell: *mut c_void) -> Option<ee_base::plat_ui::rect::UiRect> {
    ee_ui::direct::form_rect(shell)
}

pub(crate) fn editor_snapshot() -> EditorModel {
    read_editor(crate::screens::ui_objects::editor_form() as usize, EditorForm::snapshot).unwrap_or_default()
}

pub(crate) fn editor_handle(slot: u32) -> usize {
    read_editor(crate::screens::ui_objects::editor_form() as usize, |form| form.get(slot)).unwrap_or_default()
}

pub(crate) fn select_tab(index: u32) {
    if let Some(tab) = EDITOR_TABS.get(index as usize) {
        select_group(tab.flag, index as usize);
    }
}

/// The UI message supplies the group flag separately from the page index.
/// Selection can reenter the editor through the outgoing tab's save callbacks.
pub(crate) fn select_group(flag: u32, index: usize) {
    // SAFETY: the UI thread owns the active editor during the synchronous tab switch.
    if let Some(form) = unsafe { editor_rust().as_ref() } {
        form.0.select_tab(&mut Host, flag, index);
    }
}

/// The UI bridge and the scripted editor issue the same commands without looking up a button.
pub(crate) fn quick_file(save: bool) {
    let shell = crate::screens::ui_objects::editor_form() as usize;
    let Some(owner) = read_editor(shell, |form| form.quick_action.load(core::sync::atomic::Ordering::Relaxed)) else {
        return;
    };
    if owner != 0 {
        crate::screens::editor_whole_ffi::quick_file(owner, save);
    }
}

pub(crate) fn record_help(bytes: &[u8], delay_ms: u32) {
    let now = ee_base::plat_core::time::PlatTimeMilliseconds64();
    update_model(crate::screens::ui_objects::editor_form() as usize, |model| model.help.hover(bytes, delay_ms, now));
}

pub(crate) fn set_load_text(bytes: &[u8]) {
    update_model(crate::screens::ui_objects::editor_form() as usize, |model| model.status.set(bytes));
}

pub(crate) fn show_panels(show: bool) {
    let shell = crate::screens::ui_objects::editor_form() as usize;
    let mut next = None;
    update_model(shell, |model| next = model.viewport.request(!show));
    if let Some(rect) = next {
        crate::screens::editor_whole_ffi::post_viewport(rect, show);
    }
}

/// Copy the latest drag while the form remains in the registry.
pub(crate) fn unit_selection(shell: usize) -> Option<crate::screens::editor_object::selection::Selection> {
    read_editor(shell, |form| form.model.lock().unit_selection)
}

/// World actions and the paint area share the live editor's brush.
pub(crate) fn update_brush(edit: impl FnOnce(&mut EditorBrush)) {
    update_model(crate::screens::ui_objects::editor_form() as usize, |model| edit(&mut model.brush));
}

/// The scenario editor form's (`EEUIFScenarioEditor`) members by slot (LLE/UI round 11: once EEUserInterface.cpp's
/// form kind host): its Rust object's; `None` for the slots it does not override (UIForm's run). `f` a rectangle in
/// `UIF4`'s order.
#[cfg(not(test))]
pub(crate) fn editor_slot(form: *mut c_void, slot: ee_ui::formobj::EeUiFormSlot, _f: *mut f32) -> Option<isize> {
    use ee_ui::formobj::EeUiFormSlot as S;
    let o = editors().get(&(form as usize)).copied()? as *mut EeScreensSeForm;
    let call = |what: u32, r: *const f32| {
        // SAFETY: the live form's object
        unsafe { ee_screens_sefm_call(o, what, 0, core::ptr::null_mut(), r) as i32 as isize }
    };
    Some(match slot {
        S::UpdateKeyboard => call(EE_SCREENS_SEFM_UPDATE_KEYBOARD_WHOLE, core::ptr::null()),
        S::Open => {
            call(EE_SCREENS_SEFM_OPEN, core::ptr::null());
            0
        }
        S::Close => {
            // SAFETY: the live editor form
            unsafe { crate::screens::editor_sefmx::ee_screens_sefm_close(form) };
            0
        }
        S::CopyData => call(EE_SCREENS_SEFM_COPY_DATA_WHOLE, core::ptr::null()),
        S::UpdateMouse => call(EE_SCREENS_SEFM_UPDATE_MOUSE_WHOLE, core::ptr::null()),
        S::Destroy => {
            editors().remove(&(form as usize));
            // SAFETY: made by the constructor, freed once (the form's destructor body)
            unsafe { ee_screens_sefm_free(o) };
            0
        }
        _ => return None,
    })
}

/// The destructor: the events released and the controls deleted (the original's order), the object freed.
///
/// # Safety
/// `form` comes from `ee_screens_sefm_new` (or is NULL) and is not used again.
pub unsafe fn ee_screens_sefm_free(form: *mut EeScreensSeForm) {
    if form.is_null() {
        return;
    }
    let form_state = unsafe { &(*form).0 };
    form_state.destroy(&mut Host);
    super::camera_ffi::ee_screens_camera_grab_reset(1);
    let shortcuts = core::mem::take(&mut *form_state.shortcuts.lock().unwrap_or_else(|e| e.into_inner()));
    super::hud_shortcuts::live::destroy(shortcuts);
    let _ = EDITOR.compare_exchange(
        form,
        core::ptr::null_mut(),
        core::sync::atomic::Ordering::AcqRel,
        core::sync::atomic::Ordering::Acquire,
    );
    drop(unsafe { Box::from_raw(form) });
}

/// The form's slot `slot` (`EE_SCREENS_SEFM_*`: a control, an event, a flag, the current tab ...); 0 for none.
///
/// # Safety
/// `form` comes from `ee_screens_sefm_new` (or is NULL).
pub unsafe fn ee_screens_sefm_get(form: *const EeScreensSeForm, slot: u32) -> usize {
    if form.is_null() {
        return 0;
    }
    unsafe { (*form).0.get(slot) }
}

/// The form's slot `slot` set to `value`.
///
/// # Safety
/// `form` comes from `ee_screens_sefm_new` (or is NULL).
pub unsafe fn ee_screens_sefm_set(form: *const EeScreensSeForm, slot: u32, value: usize) {
    if !form.is_null() {
        unsafe { (*form).0.set(slot, value) };
    }
}

/// The selection's size (`index` = -1) or its unit `index`'s id (`EEUnitHandle`'s 0xffffffff past the end).
///
/// # Safety
/// `form` comes from `ee_screens_sefm_new` (or is NULL).
pub unsafe fn ee_screens_sefm_selected(form: *const EeScreensSeForm, index: isize) -> u32 {
    if form.is_null() {
        return if index < 0 { 0 } else { u32::MAX };
    }
    let f = unsafe { &(*form).0 };
    if index < 0 {
        f.selected_count() as u32
    } else {
        f.selected_id(index as usize)
    }
}

/// Dispatch one editor form operation with its flag, object and optional four-float rectangle.
/// Returns the member's result (the trigger-only save's) or whether the form's own
/// `UpdateKeyboard` / `UpdateMouse` runs.
///
/// # Safety
/// `form` comes from `ee_screens_sefm_new` (or is NULL); `r` is NULL or points at four floats.
pub unsafe fn ee_screens_sefm_call(
    form: *const EeScreensSeForm,
    what: u32,
    a: i32,
    p: *mut c_void,
    r: *const f32,
) -> i32 {
    if form.is_null() {
        return 0;
    }
    let f = unsafe { &(*form).0 };
    let rect: [f32; 4] = if r.is_null() { [0.0; 4] } else { unsafe { core::ptr::read(r as *const [f32; 4]) } };
    let h = &mut Host;
    let p = p as usize;
    match what {
        EE_SCREENS_SEFM_BUILD => f.build(h),
        EE_SCREENS_SEFM_LEAVE_TAB => f.leave_tab(h),
        EE_SCREENS_SEFM_ENTER_FULL_VIEW => f.enter_full_view(h),
        EE_SCREENS_SEFM_LEAVE_FULL_VIEW => f.leave_full_view(h),
        EE_SCREENS_SEFM_EXIT_EDITOR => f.exit_editor(h, a != 0),
        EE_SCREENS_SEFM_STORE_GROUP => f.store_group(h),
        EE_SCREENS_SEFM_RESUME_GROUP => f.resume_group(h),
        EE_SCREENS_SEFM_POST_LOAD_EVENT => f.post_suspended(h, EE_SCREENS_SEFM_POST_40B, p),
        EE_SCREENS_SEFM_POST_SHOW_LOADED => f.post_suspended(h, EE_SCREENS_SEFM_POST_40C, p),
        EE_SCREENS_SEFM_OPEN => f.open(h),
        EE_SCREENS_SEFM_COPY_DATA => f.copy_data(h),
        EE_SCREENS_SEFM_UPDATE_KEYBOARD => return i32::from(f.update_keyboard(h)),
        EE_SCREENS_SEFM_UPDATE_MOUSE => return i32::from(f.update_mouse(h)),
        EE_SCREENS_SEFM_SELECT_UNIT => f.select_unit(h, p),
        EE_SCREENS_SEFM_DESELECT_UNIT => f.deselect_unit(h, p),
        EE_SCREENS_SEFM_DESELECT_FIRST => f.deselect_first(h),
        EE_SCREENS_SEFM_CLEAR_SELECTION => f.clear_selection(h),
        EE_SCREENS_SEFM_SET_GAME_VIEW => f.set_game_view(h, rect, a != 0),
        EE_SCREENS_SEFM_SAVE_TRIGGERS => return save_triggers(),
        EE_SCREENS_SEFM_COPY_DATA_WHOLE => {
            f.copy_data(h);
            return whole(&mut cpp, f.shell(), true, EE_SCREENS_SEFMX_BASE_COPY_DATA);
        }
        EE_SCREENS_SEFM_UPDATE_KEYBOARD_WHOLE => {
            if f.update_keyboard(h) {
                super::hud_shortcuts::live::Owner::Editor(f).dispatch();
            }
        }
        EE_SCREENS_SEFM_UPDATE_MOUSE_WHOLE => {
            if f.update_mouse(h) {
                super::camera_ffi::pointer(super::camera::View::Editor);
            }
        }
        _ => {}
    }
    0
}

/// The trigger-only save (Ctrl+S): the scenario saved to ScenarioTriggers.scn, the report written; the open's
/// result.
pub(crate) fn save_triggers() -> i32 {
    EditorForm::save_triggers(&mut Host)
}
