//! The UI thread's calls on Rust-backed objects answered here (LLE/UI round 13, fork U2): the calls of
//! [`Cpp`](crate::ui_host::game_cpp::Cpp) marked `= tk_direct::name` in game_cpp.rs, each a one-statement C++ shim of
//! `EEUserInterface.cpp` whose statement landed on an object whose state is Rust's:
//!
//! - `gMouse` (its record, `EeRtsMouseFields`) and `gUnitPicker` (gamecpp picker.rs);
//! - the sound manager (ee_audio's, through the UI manager).
#![cfg_attr(test, allow(dead_code))]

use crate::hud::hud_direct::{BoxCallHead, EeScreensCursorRead as CursorRead, FormCallHead};
use crate::ui_host::game_cpp::EeScreensShimText;
use crate::ui_host::scratch::WideSlot as S;

// ---- gMouse, gUnitPicker, the sound manager

/// `gMouse->SetBounds(GERectangle(left, top, right, bottom))`: the bounds kept, the position clamped to them.
pub(crate) fn mouse_set_bounds(left: f32, top: f32, right: f32, bottom: f32) {
    crate::rts::mouse::with(|m| m.set_bounds(ee_base::math::types::GeRectangle { left, top, right, bottom }, true));
}

/// `gUnitPicker.PickUnit(GE2DPoint(x, y), flags)`: the unit under the point, referenced (0 if none).
fn pick_at(owner: &crate::sim_world::WorldCell, x: f32, y: f32, flags: u32, sim_world: &mut ee_sim::World) -> usize {
    crate::gamecpp::picker::pick_default_at(owner, [x, y], flags as i32, true, sim_world)
}
/// The same at `gMouse->mPosition`.
pub(crate) fn pick_at_mouse(owner: &crate::sim_world::WorldCell, flags: u32, sim_world: &mut ee_sim::World) -> usize {
    let p = crate::rts::mouse::position();
    pick_at(owner, p.x, p.y, flags, sim_world)
}
pub(crate) fn su_pick(owner: &crate::sim_world::WorldCell, sim_world: &mut ee_sim::World) -> usize {
    pick_at_mouse(owner, 0, sim_world)
}
/// `R(rec)->mPicked = gUnitPicker.PickUnit(gMouse->mPosition, 0)`.
pub(crate) fn mf_pick(rec: &mut FormCallHead, sim_world: &mut ee_sim::World) -> usize {
    let Some(owner) = rec.owner.or(rec.scope.owner) else {
        rec.o.mPicked = None;
        return 0;
    };
    let u = pick_at_mouse(owner, 0, sim_world);
    rec.o.mPicked = crate::gamecpp::records::arena_unit_id_in(u as u64, sim_world);
    u
}
pub(crate) fn md_pick(rec: &mut FormCallHead, x: f32, y: f32, sim_world: &mut ee_sim::World) -> bool {
    let Some(owner) = rec.owner.or(rec.scope.owner) else {
        rec.o.mPicked = None;
        return false;
    };
    let u = pick_at(owner, x, y, 0, sim_world);
    rec.o.mPicked = crate::gamecpp::records::arena_unit_id_in(u as u64, sim_world);
    u != 0
}
/// `CR(ctx)->mTarget = gUnitPicker.PickUnit(gMouse->mPosition, flags)`.
pub(crate) fn cur_pick(ctx: &mut CursorRead, flags: u32, sim_world: &mut ee_sim::World) {
    let u = ctx.owner.map_or(0, |owner| pick_at_mouse(owner, flags, sim_world));
    ctx.target = sim_world.units().id_of_handle(u as u64);
}

// ---- the HUD controls' host cases (`ee_screenscpp_hud_ctl`, EEUIRustControl::HostOp)

/// Give each lookup its own file. A nested preview must not overwrite the
/// outer preview's file or release its archive member.
/// The caller frees the file.
fn map_file(name: &[u8]) -> Option<ee_base::fs::FileHandle> {
    use ee_base::{
        fs::{path_obj::FsPath, spec::TempSpec},
        ustring::UString,
    };

    if let Ok(resource) = crate::ui_host::ui15a_direct::find_save_game_file(name, b"") {
        return Some(resource);
    }

    let path = FsPath::startup_directory_path(b"");
    let mut directory = TempSpec::startup();
    let found = path.find_file(&UString::from_bytes(name), &mut directory.0).ok()?;
    Some(found.into_handle())
}

/// Decode the map once for the iced model, preferring the saved game resource.
pub(crate) fn map_picture(name: &[u8]) -> Option<crate::iced_ui::theme::MapBackdrop> {
    let file = map_file(name)?;
    let read = file.with(|f| ee_base::fs::spec::read_spec_bytes(f.spec()));
    file.free();
    let (_, bytes) = read?;
    crate::iced_ui::scenario_intro::decode_backdrop_bytes(&bytes)
}

// ---- the platform: the C runtime's locale, the FPU, the game window, the mixer's mute, the mouse's lock

use ee_base::plat_winit::GameWindow;

pub(crate) fn set_locale_all(name: EeScreensShimText) {
    crate::native_runtime::set_startup_locale(name.bytes());
}

/// `kFPPrecision53`.
const FP_PRECISION_53: u32 = 0x10000;
pub(crate) fn fpu_set_precision_53() {
    ee_base::util::fp::set_precision(FP_PRECISION_53);
}
pub(crate) fn fpu_precision_is_53() -> bool {
    ee_base::util::fp::precision() == FP_PRECISION_53
}
pub(crate) fn fpu_rounding_mode() -> u32 {
    ee_base::util::fp::rounding() as u32
}
pub(crate) fn fpu_set_rounding_mode(mode: u32) {
    ee_base::util::fp::set_rounding(mode);
}

/// Refresh the stored client origin before a pointer update.
pub(crate) fn game_window_client_origin(sim_world: &mut ee_sim::World) {
    crate::gamecpp::app_direct_ops::window_client_origin(sim_world);
}
pub(crate) fn ui_minimize() {
    let window = crate::ui_host::obj_direct::game_window_os(crate::ui_host::obj_direct::game_window());
    if let Some(window) = GameWindow::from_raw(window) {
        window.minimize();
    }
}
pub(crate) fn ui_mute(muted: bool) {
    ee_audio::mixer::real::SPIMSetMuted(muted);
}
/// `gMouse->SetPosition(the game window's centre)`.
pub(crate) fn ui_center_mouse() {
    let w = |height: bool| (crate::ui_host::obj_direct::window_size(height) >> 1) as f32;
    crate::rts::mouse::with(|m| m.set_position(ee_base::math::types::Ge2DPoint { x: w(false), y: w(true) }));
}
pub(crate) fn mouse_input_lock_enter() {
    crate::rts::ge_direct::mouse_input_enter();
}
pub(crate) fn mouse_input_lock_leave() {
    crate::rts::ge_direct::mouse_input_leave();
}

// ---- the main group's hot keys (a UIHotKey registered by the input layer)

use crate::input::hotkeyobj::hotkey;
use ee_base::input::hotkey::{HotKey, HotKeyEvent};

pub(crate) fn mg_hot_key_always_fire(key: usize) {
    if let Some(k) = hotkey(HotKey(key)) {
        k.set_always_fire(true);
    }
}
/// `SetModifier(kKeyShift, 0)`.
pub(crate) fn mg_hot_key_shift(key: usize) {
    if let Some(k) = hotkey(HotKey(key)) {
        k.set_modifier(0xe1, 0);
    }
}
pub(crate) fn mg_hot_key_delete(key: usize) {
    crate::input::hotkeyobj::EeUiHotKey::destroy(HotKey(key));
}
pub(crate) fn mg_hot_key_pressed_event(key: usize, event: usize) {
    if let Some(k) = hotkey(HotKey(key)) {
        k.set_event(HotKeyEvent::JustPressed, event);
    }
}
pub(crate) fn mg_hot_key_unpressed_event(key: usize, event: usize) {
    if let Some(k) = hotkey(HotKey(key)) {
        k.set_event(HotKeyEvent::JustUnpressed, event);
    }
}

fn rec_form(rec: &FormCallHead) -> usize {
    rec.o.mForm
}
pub(crate) fn mf_tooltip_shadow(rec: &FormCallHead) -> bool {
    crate::ui_runtime::world_form::get_by_key(rec_form(rec)).is_some_and(|form| form.tooltip_shadow())
}
pub(crate) fn mf_set_tooltip_shadow(rec: &FormCallHead, value: bool) {
    if let Some(form) = crate::ui_runtime::world_form::get_by_key(rec_form(rec)) {
        form.set_tooltip_shadow(value);
    }
}
/// Mouse modes inspect the same panel visibility as the HUD renderer.
pub(crate) fn md_entity_enabled(_rec: &FormCallHead, group: i64) -> bool {
    crate::iced_ui::hud_model::group_enabled(group as u32)
}
/// `AddHotKey(key, modifiers, the four events, group, always fire)`.
#[allow(clippy::too_many_arguments)]
pub(crate) fn mf_add_hot_key(
    rec: &FormCallHead,
    key: u32,
    m1: u32,
    m2: u32,
    m3: u32,
    e1: usize,
    e2: usize,
    e3: usize,
    e4: usize,
    group: u32,
    always: bool,
) {
    crate::input::hud_shortcuts::live::Shortcuts::for_owner(rec_form(rec)).bind(
        group,
        key,
        [m1, m2, m3],
        [e1, e2, e3, e4],
        always,
    );
}

pub(crate) fn mg_hide(_group: usize, control: u32) {
    crate::iced_ui::hud_model::record_visible(control, false);
}
pub(crate) fn mg_show(_group: usize, control: u32) {
    crate::iced_ui::hud_model::record_visible(control, true);
}
pub(crate) fn mg_cancel_hidden(_group: usize) -> bool {
    crate::iced_ui::hud_model::cancel_hidden()
}

/// The UI owns the posted text through both HUD display and chat logging.
pub(crate) fn mf_info_set_text(rec: &FormCallHead) {
    let text = rec.o.mMessage.as_ref().map_or(&[][..], |msg| msg.mText.bytes());
    crate::iced_ui::hud_model::record_label(crate::iced_ui::hud::CTL_DIALOG_MESSAGE, text);
}

pub(crate) fn uim_delete_dialog(dialog: usize) {
    if let Some(ui) = crate::ui_runtime::ui_objects::ui() {
        ui.release_dialog(dialog);
    }
}

// ---- the call records' held texts: a system chat line, the length, the suffix

/// `gUserInterface->AddChatLogEntry(text, 0)` (a white system line, posted).
pub(crate) fn chat_line(t: &[u8]) {
    crate::editor::es_direct::add_chat_log(EeScreensShimText::of(t), 0);
}
pub(crate) fn sbt_chat_add_string() {
    let value = crate::gamecpp::records::ref_of(crate::ui_host::str_direct::scratch(S::kScratchSBTString));
    let bytes = value.bytes().to_vec();
    chat_line(&bytes);
}
pub(crate) fn mf_chat_log_error(rec: &FormCallHead) {
    let bytes = rec.text.bytes().to_vec();
    chat_line(&bytes);
}
/// `strlen(R(rec)->mText)`.
pub(crate) fn sbt_text_length(rec: &FormCallHead) -> i64 {
    rec.text.bytes().len() as i64
}
/// `SBC(call).mText += EEScratch<UWideString>(kScratchSBSuffix)`.
pub(crate) fn sb_text_append_suffix(call: &mut BoxCallHead) {
    let mut text = call.text.bytes().to_vec();
    let suffix = crate::gamecpp::records::ref_of(crate::ui_host::str_direct::scratch(S::kScratchSBSuffix));
    text.extend_from_slice(suffix.bytes());
    call.text.assign_bytes(&text);
}
