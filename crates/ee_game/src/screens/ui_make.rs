//! Allocate game actions, HUD and scenario editor records.

#![cfg(not(test))]
#![allow(clippy::unnecessary_cast)]

use core::ffi::c_void;
use core::mem::offset_of;
use core::ptr::{self, addr_of_mut};

use super::world_form::{self, FormSpec, Slot};
use ee_base::ustring::{ee_uwstring_new, EeUWideStringObj};
use ee_ui::managerobj::{ee_ui_manager_free, ee_ui_manager_new, ManagerRef};

use crate::screens::uit_direct::Rec;
use ee_ui::obj::EeUiOp;

/// Dispatch game events here while the remaining window operations belong
/// to the legacy form and manager hosts.
///
/// # Safety
/// The host supplies a live object, retained events and a valid operation buffer.
unsafe fn host<const MANAGER: bool>(
    obj: *mut c_void,
    op: EeUiOp,
    a: isize,
    b: isize,
    c: isize,
    d: isize,
    f: *mut f32,
) -> isize {
    use crate::screens::game_event;
    // SAFETY: form events originate on obj. Queued events retain their
    // originating form and entity in b and c until dispatch completes.
    unsafe {
        match op {
            EeUiOp::FormEventProcess if !MANAGER => {
                game_event::process(a as *mut c_void, obj, ptr::null_mut()) as isize
            }
            EeUiOp::MgrEventProcess if MANAGER => {
                game_event::process(a as *mut c_void, b as *mut c_void, c as *mut c_void);
                0
            }
            _ => ee_ui::lle_hosts::dispatch::<MANAGER>(obj, op, a, b, c, d, f),
        }
    }
}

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

/// `UIManager` / `EEUIManager`: `EeScreensUiManagerFields` + `mRust: Option<ManagerRef>`.
#[repr(C)]
pub(crate) struct RustUiManager {
    pub fields: crate::screens::ui_objects::EeScreensUiManagerFields,
    pub rust: Option<ManagerRef>,
}

/// `EEAction` followed by `EeScreensGaFields` (`EEARust` in `ee/EEARust.h`).
#[repr(C)]
struct RustEeAction {
    ref_count: crate::preload_media::EeRefCounter,
    is_undoable: bool,
    class: u8,
}

#[repr(C)]
struct RustEeActionHead {
    action: RustEeAction,
    fields: crate::screens::game_actions::EeScreensGaFields,
}

/// Record offsets for game UI and sim types (replaced `ee_screenscpp_rec_offset`).
pub(crate) fn rec_offset(kind: Rec) -> isize {
    match kind {
        Rec::UiManager => offset_of!(RustUiManager, fields) as isize,
        Rec::MainForm => offset_of!(RustMainGameForm, fields) as isize,
        Rec::MainFormObjects => offset_of!(RustMainGameForm, objects) as isize,
        Rec::Action => offset_of!(RustEeActionHead, fields) as isize,
        Rec::UserInterface | Rec::ButtonObject | Rec::SelectedGroup => 0,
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
    // SAFETY: `text` is NULL or a `UWideString*` allocated by `owned::wstr_new` / `new UWideString`
    unsafe { ee_render::ge::cppobj::owned::wstr_delete(text) };
}

pub(crate) fn uh_post_screen_shot(size: i32, plain: bool) {
    let cap = Box::into_raw(Box::new(crate::gamecpp::render_to::ScreenCapture {
        width: size as i32,
        surface: ptr::null_mut(),
        done: ptr::null_mut(),
        post_game: false,
    })) as usize;
    // SAFETY: `gUserInterface` is the live UI thread
    let ui = crate::gamecpp::globals::get!(gUserInterface) as usize;
    crate::screens::editor_selt_direct::post(ui, 0x41b, cap, usize::from(plain));
}

pub(crate) fn post_cinematic_screen_shot() {
    uh_post_screen_shot(-1, true);
}

pub(crate) fn uim_capture_delete(capture: usize) {
    if capture != 0 {
        // SAFETY: `capture` was allocated by `uh_post_screen_shot`
        drop(unsafe { Box::from_raw(capture as *mut crate::gamecpp::render_to::ScreenCapture) });
    }
}

// ---- Rust-allocated UIForm family, UIManager, and EECBUIListBox (UI round 23) ----

/// Release the game callbacks before dropping the corresponding record.
///
/// # Safety
/// `form` is NULL or a live form allocated by `ui_make`.
pub(crate) unsafe fn drop_form(form: *mut c_void) {
    let Some(state) = world_form::get(form) else { return };
    super::list_kinds::form_member(form, Slot::Destroy);
    world_form::unregister(form);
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
pub(crate) fn new_hud(_manager: usize, data: FormSpec) -> usize {
    debug_assert_eq!(data.form_id, crate::iced_ui::FORM_MAIN_GAME);
    // SAFETY: zeroed fields/objects match C++ value-initialization
    let form = Box::into_raw(Box::new(unsafe {
        RustMainGameForm { fields: core::mem::zeroed(), objects: core::mem::zeroed() }
    }));
    world_form::register(form.cast(), data);
    // SAFETY: the newly allocated form is live and registered for event binding.
    unsafe {
        (*form).objects.mBuildWall = crate::screens::placement_ffi::ee_screens_wall_new(false);
        (*form).objects.mBuildGate = crate::screens::placement_ffi::ee_screens_gate_new(false);
        let wide = || EeUWideStringObj { rec: ee_uwstring_new() };
        let mut objects: crate::screens::hud_direct::EeScreensFormCallObjects = core::mem::zeroed();
        objects.mForm = form.cast();
        let mut call = crate::screens::hud_direct::FormCallHead { o: objects, text: wide() };
        crate::screens::main_form_ffi::ee_screens_main_form_new(
            addr_of_mut!(call).cast(),
            &mut *addr_of_mut!((*form).fields),
        );
        call.text.free();
    }
    form as usize
}

/// Allocates an `EEUIFScenarioEditor` and stores it in `manager->mScenarioEditorForm`.
pub(crate) fn um_new_editor(manager: usize) {
    let form =
        Box::into_raw(Box::new(RustScenarioEditorForm { civ: ee_sim::units::player_civ::EeGameCivFields::default() }));
    world_form::register(
        form.cast(),
        FormSpec { form_id: crate::iced_ui::FORM_SCENARIO_EDITOR, ..FormSpec::default() },
    );
    // SAFETY: the new editor record and its owning manager are live.
    unsafe {
        (*form).civ.mName = ee_sim::wide_text::WideText::new();
        crate::civilization::ee_gamecpp_civ_init(addr_of_mut!((*form).civ).cast());
        crate::screens::editor_form_ffi::construct_editor(form.cast());
        (*(manager as *mut RustUiManager)).fields.mScenarioEditorForm = form.cast();
    }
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
    // SAFETY: zeroed fields are initialized by `ee_screens_ui_manager_new`
    let mgr = Box::into_raw(Box::new(unsafe { RustUiManager { fields: core::mem::zeroed(), rust: None } }));
    // SAFETY: the newly allocated manager is live until ui_manager_delete.
    unsafe {
        let rust = ee_ui_manager_new(mgr.cast(), Some(host::<true>), world_form::window_size);
        (*mgr).rust = Some(rust);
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
        if let Some(rust) = (*m).rust.take() {
            ee_audio::sound::menu_music::release(crate::gamecpp::globals::get!(gSoundManager) as usize);
            ee_ui_manager_free(&rust);
        }
        drop(Box::from_raw(m));
    }
}
