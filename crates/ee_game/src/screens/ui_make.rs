//! Allocate game actions, HUD and scenario editor records.

#![cfg(not(test))]
#![allow(clippy::unnecessary_cast)]

use core::ffi::c_void;
use core::mem::offset_of;
use core::ptr::{self, addr_of_mut};

use super::world_form::{self, FormSpec, Slot};

use crate::screens::uit_direct::Rec;

// ---- Layouts ----

/// HUD fields used by game actions and panel updates.
#[repr(C)]
pub(crate) struct RustMainGameForm {
    pub fields: crate::screens::main_form_fields::EeScreensMainFormFields,
    pub objects: crate::screens::main_form_fields::EeScreensMainFormObjects,
}

/// The scenario editor owns the civilization used by the player tab.
#[repr(C)]
pub(crate) struct RustScenarioEditorForm {
    pub civ: ee_sim::units::player_civ::EeGameCivFields,
}

/// Game-owned manager fields used by the UI thread.
#[repr(C)]
pub(crate) struct RustUiManager {
    pub fields: crate::screens::ui_objects::EeScreensUiManagerFields,
}

/// Record offsets for game UI and sim types (replaced `ee_screenscpp_rec_offset`).
pub(crate) fn rec_offset(kind: Rec) -> isize {
    match kind {
        Rec::UiManager => offset_of!(RustUiManager, fields) as isize,
        Rec::MainForm => offset_of!(RustMainGameForm, fields) as isize,
        Rec::MainFormObjects => offset_of!(RustMainGameForm, objects) as isize,
        Rec::Action => offset_of!(crate::screens::actions::RustAction, ga) as isize,
        Rec::SelectedGroup => 0,
        Rec::ClassName => ee_sim::world::UnitClass::NAME_REC_OFFSET as isize,
    }
}

// ---- Rust-allocated UIEvent, GEFontBitmap, UWideString, and EEScreenCapture shims (UI round 16) ----

/// `EECreateScreenEvent(code)` exported under the old C++ shim name for `gamecpp::server_direct`.
///
/// cbindgen:ignore
pub fn ee_screenscpp_event_new(code: u32) -> *mut c_void {
    crate::screens::cpp_events::screen_event(code, 0, 0)
}

pub(crate) fn mg_hot_key_event_new(button: usize, pressed: bool) -> usize {
    crate::screens::cpp_events::screen_event(
        crate::screens::cpp_events::EE_SCREENS_EV_HOT_KEY,
        button,
        usize::from(pressed),
    ) as usize
}

pub(crate) fn uim_delete_wstring(text: usize) {
    if text != 0 {
        crate::gamecpp::str_free(text);
    }
}

pub(crate) fn uh_post_screen_shot(size: i32, plain: bool) {
    if let Some(ui) = super::ui_objects::ui().filter(|ui| ui.mThread.is_some()) {
        let id = crate::gamecpp::render_to::ScreenCapture::request(size);
        if ui.post(0x41b, id as *mut c_void, usize::from(plain) as *mut c_void, true) != 0 {
            crate::gamecpp::render_to::ScreenCapture::remove(id);
        }
    }
}

pub(crate) fn post_cinematic_screen_shot() {
    uh_post_screen_shot(-1, true);
}

pub(crate) fn uim_capture_delete(capture: usize) {
    crate::gamecpp::render_to::ScreenCapture::remove(capture);
}

// ---- Rust-allocated UIForm family, UIManager, and EECBUIListBox (UI round 23) ----

/// Release the game callbacks before dropping the corresponding record.
///
/// # Safety
/// `form` is NULL or a live form allocated by `ui_make`.
pub(crate) unsafe fn drop_form(form: *mut c_void) {
    let Some(state) = world_form::get(form) else { return };
    state.dispatch(Slot::Destroy);
    super::world_stack::forget(form);
    state.unregister();
    // SAFETY: only these constructors register a world form, each with its own ID.
    unsafe {
        match state.id() {
            crate::iced_ui::FORM_MAIN_GAME => drop(Box::from_raw(form as *mut RustMainGameForm)),
            crate::iced_ui::FORM_SCENARIO_EDITOR => {
                let mut boxed = Box::from_raw(form as *mut RustScenarioEditorForm);
                ee_sim::units::player_civ::ee_civ_free(&mut boxed.civ);
            }
            _ => unreachable!("unknown world form"),
        }
    }
}

/// Allocates an `EEUIFMainGame` (`new EEUIFMainGame(manager, *data)`).
pub(crate) fn new_hud(data: FormSpec) -> usize {
    debug_assert_eq!(data.form_id, crate::iced_ui::FORM_MAIN_GAME);
    let mut hud = Box::new(RustMainGameForm { fields: Default::default(), objects: Default::default() });
    let fields = ptr::from_mut(&mut hud.fields);
    let form = Box::into_raw(hud);
    world_form::register(ptr::NonNull::new(form).unwrap(), data);
    super::main_form_fields::ee_screens_main_form_fields(form.cast(), fields);
    super::main_form_ffi::construct(form.cast());
    form as usize
}

/// Allocates an `EEUIFScenarioEditor` and stores it in `manager->mScenarioEditorForm`.
pub(crate) fn um_new_editor(manager: usize) {
    let mut editor = Box::new(RustScenarioEditorForm { civ: Default::default() });
    crate::civilization::ee_gamecpp_civ_init(ptr::from_mut(&mut editor.civ).cast());
    let form = Box::into_raw(editor);
    world_form::register(
        ptr::NonNull::new(form).unwrap(),
        FormSpec { form_id: crate::iced_ui::FORM_SCENARIO_EDITOR, ..FormSpec::default() },
    );
    super::editor_form_ffi::construct_editor(form.cast());
    // SAFETY: manager owns this editor and is live through construction.
    unsafe { (*(manager as *mut RustUiManager)).fields.mScenarioEditorForm = form.cast() };
}

/// Deletes `manager->GetScenarioEditorForm()`.
pub(crate) fn um_delete_editor(manager: usize) {
    // SAFETY: `manager` is a live `RustUiManager`
    let editor = unsafe { (*(manager as *const RustUiManager)).fields.mScenarioEditorForm };
    // SAFETY: `editor` is NULL or a live `RustScenarioEditorForm`
    unsafe { drop_form(editor) };
}

/// Allocate the UI manager and register it before the first form opens.
pub(crate) fn ui_manager_new() -> *mut c_void {
    let mgr = Box::into_raw(Box::new(RustUiManager { fields: Default::default() }));
    // SAFETY: the newly allocated manager is live until ui_manager_delete.
    unsafe {
        super::world_stack::reset();
        crate::screens::ui_manager_ffi::ee_screens_ui_manager_new(addr_of_mut!((*mgr).fields));
    }
    mgr.cast()
}

/// Deletes a Rust-allocated `UIManager` (`delete gUIManager`).
///
/// # Safety
/// `mgr` is NULL or a live `RustUiManager` from `ui_manager_new`.
pub(crate) unsafe fn ui_manager_delete(mgr: *mut c_void) {
    if mgr.is_null() {
        return;
    }
    // SAFETY: `mgr` is a live `RustUiManager`
    unsafe {
        let m = mgr as *mut RustUiManager;
        drop_form((*m).fields.mScenarioEditorForm);
        crate::screens::ui_objects::ee_screens_ui_manager_fields_drop(&mut *addr_of_mut!((*m).fields));
        ee_audio::sound::menu_music::release(crate::gamecpp::globals::get!(gSoundManager) as usize);
        drop_form(super::world_stack::form_by_id(crate::iced_ui::FORM_MAIN_GAME));
        super::world_stack::reset();
        // World forms release their private copies before the shared database bindings.
        crate::screens::hotkeyobj::delete_all();
        drop(Box::from_raw(m));
    }
}
