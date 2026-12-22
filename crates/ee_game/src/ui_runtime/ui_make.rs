//! Allocate game actions, HUD and scenario editor records.

#![cfg(not(test))]
#![allow(clippy::unnecessary_cast)]

use crate::ui_runtime::game_event::EventKey;
use crate::ui_runtime::world_form::{self, FormKey, FormSpec, Slot};

// ---- Rust-allocated UIEvent, GEFontBitmap, UWideString, and EEScreenCapture shims (UI round 16) ----

/// `EECreateScreenEvent(code)` exported under the old C++ shim name for `gamecpp::server_direct`.
///
/// cbindgen:ignore
pub fn ee_screenscpp_event_new(code: u32) -> Option<EventKey> {
    crate::ui_runtime::cpp_events::screen_event(code, 0, 0)
}

pub(crate) fn mg_hot_key_event_new(button: usize, pressed: bool) -> Option<EventKey> {
    crate::ui_runtime::cpp_events::screen_event(
        crate::ui_runtime::cpp_events::EE_SCREENS_EV_HOT_KEY,
        button,
        usize::from(pressed),
    )
}

pub(crate) fn uim_delete_wstring(text: usize) {
    if text != 0 {
        crate::gamecpp::str_free(text);
    }
}

pub(crate) fn uh_post_screen_shot(size: i32, plain: bool) {
    if let Some(ui) = crate::ui_runtime::ui_objects::ui().filter(|ui| ui.mThread.is_some()) {
        let id = crate::gamecpp::render_to::ScreenCapture::request(size);
        crate::ui_runtime::ui_objects::UiSignal::Capture { request: id, plain }.post_to(&ui);
    }
}

pub(crate) fn post_cinematic_screen_shot() {
    uh_post_screen_shot(-1, true);
}

pub(crate) fn uim_capture_delete(capture: usize) {
    crate::gamecpp::render_to::ScreenCapture::remove(capture);
}

// ---- Rust-allocated UIForm family, UIManager, and EECBUIListBox (UI round 23) ----

/// Only the registered allocation can be destroyed, even during a recursive callback.
pub(crate) fn drop_form(form: usize, sim_world: &mut ee_sim::World) {
    let Some(state) = world_form::get_by_key(form) else { return };
    if !state.begin_destroy() {
        return;
    }
    state.dispatch(Slot::Destroy, sim_world);
    crate::ui_runtime::world_stack::forget(state.key());
    state.unregister();
    if state.id() == crate::iced_ui::FORM_MAIN_GAME {
        crate::hud::main_form_fields::remove_objects(state.key().get());
    }
}

pub(crate) fn new_hud(
    data: FormSpec,
    owner: &'static crate::sim_world::WorldCell,
    session: std::sync::Arc<ee_sim::world::game_hooks::SharedWorld>,
    sim_world: &mut ee_sim::World,
) -> usize {
    let form = world_form::register_hud(data, owner, session);
    crate::hud::main_form_ffi::construct(form, sim_world);
    form.get()
}

/// Allocates an `EEUIFScenarioEditor` and stores it in `manager->mScenarioEditorForm`.
pub(crate) fn um_new_editor(manager: crate::ui_runtime::ui_objects::ManagerKey, sim_world: &mut ee_sim::World) {
    let Some(owner) = crate::ui_runtime::ui_objects::manager_for(manager) else { return };
    let mut editor = crate::civilization::EeGameCivFields::default();
    crate::civilization::ee_gamecpp_civ_init(&mut editor);
    let form = world_form::register_editor(editor);
    crate::editor::editor_form_ffi::construct_editor(form, owner.owner, owner.session.clone(), sim_world);
    if let Some(fields) = crate::ui_runtime::ui_objects::manager_for(manager) {
        fields.set_editor_form(Some(form));
    } else {
        // Construction may reenter teardown. Do not attach to a replacement manager.
        drop_form(form.get(), sim_world);
    }
}

/// Deletes `manager->GetScenarioEditorForm()`.
pub(crate) fn um_delete_editor(manager: crate::ui_runtime::ui_objects::ManagerKey, sim_world: &mut ee_sim::World) {
    drop_form(crate::ui_host::obj_direct::um_editor_form(manager), sim_world);
}

/// Allocate the UI manager and register it before the first form opens.
pub(crate) fn ui_manager_new(
    owner: &'static crate::sim_world::WorldCell,
    session: std::sync::Arc<ee_sim::world::game_hooks::SharedWorld>,
    sim_world: &mut ee_sim::World,
) -> std::sync::Arc<crate::ui_runtime::ui_objects::EeScreensUiManagerFields> {
    crate::ui_runtime::world_stack::reset();
    crate::ui_runtime::ui_manager_ffi::new_manager(owner, session, sim_world)
}

/// The caller retains the manager across editor and HUD teardown and has already retired it.
pub(crate) fn ui_manager_delete(
    manager: &crate::ui_runtime::ui_objects::EeScreensUiManagerFields,
    sim_world: &mut ee_sim::World,
) {
    um_delete_editor(manager.key(), sim_world);
    crate::ui_runtime::ui_objects::forget_manager(manager, sim_world);
    if let Some(m) = ee_audio::sound::managerobj::current() {
        ee_audio::sound::menu_music::release(m);
    }
    drop_form(FormKey::word(crate::ui_runtime::world_stack::form_by_id(crate::iced_ui::FORM_MAIN_GAME)), sim_world);
    crate::ui_runtime::world_stack::reset();
    // World forms release their private copies before the shared database bindings.
    crate::input::hotkeyobj::delete_all();
}
