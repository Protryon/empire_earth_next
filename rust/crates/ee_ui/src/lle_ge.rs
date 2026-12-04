// The toolkit's calls on the Graphics Engine's and the File System's objects (UI round 14): the manager's
// rasterizer, its screen's window and texture manager, the textures, the bitmaps, the database files. Each was a C++
// shim of one statement (`ee_uicpp_*`, User Interface.cpp) over a header's forwarder to the Rust object, so the call
// is made here on that object: a `GERasterizer` is its Rust rasterizer then its DX7 one, a `GEWindow` and a
// `GETextureManager` their Rust object alone, a `GETexture` and a `GEBitmap` reference-counted shells (ee_render
// cppobj.rs), an `FSFileSpec` its record. Included by lle_cpp.rs as `gecalls` (the typed shims' `rust:` part) and
// named by lle_hosts_tables.rs (the host ops).

use core::ffi::{c_long, c_ulong, c_void};

use ee_base::fs::cppfile::{ee_fs_file_close, ee_fs_file_open, ee_fs_file_read, ee_fs_read_ulong};
use ee_base::fs::spec::EeFsSpec;
use ee_render::dx7::rastobj::{ee_dx7r_set_blending, EeDx7Rasterizer};
use ee_render::ge::bmpobj::{
    ee_ge_bmp_getf, ee_ge_bmp_quad, ee_ge_bmp_set_texture, ee_ge_bmp_set_values, ee_ge_bmp_stretch, ee_ge_bmp_texture,
    EeGeBitmap, EeGeBmpFloat, EeGeBmpQuadCall,
};
use ee_render::ge::cppobj::{counted, plain, str_text, surface_logical_size, CppScreen};
use ee_render::ge::rastobj::{ee_ge_rast_screen, EeGeRastScreen};
use ee_render::ge::smallobj::{ee_ge_win_origin, ee_ge_win_size};
use ee_render::ge::texobj::{ee_ge_texman_load, EeGeTextureDescription};
use ee_render::ge::texobj_tex::{
    ee_ge_tex_get, ee_ge_tex_set_stage, ee_ge_tex_set_stage_bias, EeGeTexStageField, EeGeTexVal, EeGeTexture,
};

use crate::controlobj::EeUiControlFields;
use crate::direct::{self, Cpp};
use crate::formobj::EeUiFormCall as F;
use crate::lle_cpp::{EeUiShimF32Out, EeUiShimText, EeUiShimU8Out, EeUiShimULongOut};
use crate::managerobj::EeUiManagerCall as M;

/// `kFileAccessRead`.
const READ: c_ulong = 1;

fn mgr_call(m: usize, call: M) -> isize {
    direct::manager_call(m as Cpp, call, 0, 0, 0)
}
/// `form->GetManager()`.
fn form_mgr(form: usize) -> usize {
    direct::form_call(form as Cpp, F::Manager, 0, 0) as usize
}
/// `control->GetForm()->GetManager()`.
fn ctl_mgr(control: usize) -> usize {
    form_mgr(direct::with_fields(control as Cpp, |r: &mut EeUiControlFields| r.mForm as usize).unwrap_or(0))
}
/// `m->GetScreen()`.
fn screen(m: usize) -> c_ulong {
    mgr_call(m, M::Screen) as c_ulong
}
/// The rasterizer's record of the manager's screen (`m->GetRasterizer()`'s `ee_ge_rast_screen`).
unsafe fn rast_screen(m: usize) -> *mut EeGeRastScreen {
    // SAFETY: the manager's live rasterizer (its Rust object is the C++ object's first member)
    unsafe { ee_ge_rast_screen(plain(mgr_call(m, M::Rasterizer) as usize), screen(m)) }
}
/// `m->GetRasterizer()->GetWindow(m->GetScreen())`'s size.
unsafe fn window_size(m: usize, height: bool) -> isize {
    // SAFETY: the screen's live window
    unsafe { ee_ge_win_size(plain((*rast_screen(m)).window as usize), height) as isize }
}
fn tex(t: usize) -> *mut EeGeTexture {
    // SAFETY: a live GETexture (or NULL)
    unsafe { counted(t) }
}
fn bmp(b: usize) -> *mut EeGeBitmap {
    // SAFETY: a live GEBitmap (or NULL)
    unsafe { counted(b) }
}
fn spec(file: usize) -> *mut EeFsSpec {
    file as *mut EeFsSpec
}
/// The text's bytes up to its first NUL, as a C string (`UIShimString`).
fn c_text(text: EeUiShimText) -> std::ffi::CString {
    // SAFETY: a text lives for the call it is handed to
    let bytes = if text.len == 0 { &[][..] } else { unsafe { core::slice::from_raw_parts(text.ptr, text.len) } };
    let end = bytes.iter().position(|&b| b == 0).unwrap_or(bytes.len());
    std::ffi::CString::new(&bytes[..end]).unwrap_or_default()
}
/// `GETextureDescription{1, 0, depth, 0, false, false, alpha, true}` (the texture pack on: the default).
fn ui_description(depth: u32, alpha: bool) -> EeGeTextureDescription {
    EeGeTextureDescription {
        surface_volatility: 1,
        frame_format: 0,
        pixel_depth: depth as c_ulong,
        num_mip_levels_to_drop: 0,
        is_3d_renderable: false,
        is_transparency_enabled: false,
        has_alpha: alpha,
        create_mipmaps: true,
        use_texture_pack: true,
    }
}

// ---- the typed shims (lle_cpp.rs `shims!`'s `rust:` part)

/// `m->GetRasterizer()->GetScreen(m->GetScreen())` (its value unused).
pub(crate) fn mgr_rasterizer_screen(m: usize) {
    // SAFETY: the manager's rasterizer
    unsafe { rast_screen(m) };
}
/// `m->GetRasterizer()->GetWindow(m->GetScreen())`.
pub(crate) fn mgr_window(m: usize) -> usize {
    // SAFETY: the manager's rasterizer
    unsafe { (*rast_screen(m)).window as usize }
}
/// `w->GetClientOrigin().GetX()`.
pub(crate) fn window_origin_x(w: usize) -> f32 {
    // SAFETY: a live GEWindow
    unsafe { (*ee_ge_win_origin(plain(w))).x }
}
/// `w->GetClientOrigin().GetY()`.
pub(crate) fn window_origin_y(w: usize) -> f32 {
    // SAFETY: a live GEWindow
    unsafe { (*ee_ge_win_origin(plain(w))).y }
}
pub(crate) fn window_width(w: usize) -> u32 {
    // SAFETY: a live GEWindow
    unsafe { ee_ge_win_size(plain(w), false) as u32 }
}
pub(crate) fn window_height(w: usize) -> u32 {
    // SAFETY: a live GEWindow
    unsafe { ee_ge_win_size(plain(w), true) as u32 }
}
/// `m->GetRasterizer()->GetBlending(source, destination, m->GetScreen())`.
///
/// # Safety
/// The outs are writable.
pub(crate) unsafe fn mgr_blending(m: usize, source: EeUiShimULongOut, destination: EeUiShimULongOut) {
    // SAFETY: the contract; the manager's rasterizer
    unsafe {
        *source.0 = (*rast_screen(m)).blend_source;
        *destination.0 = (*rast_screen(m)).blend_destination;
    }
}
/// `m->GetRasterizer()->GetScreen(m->GetScreen())->GetTextureManager()` (`GetTextureManager(screen)` is the same).
pub(crate) fn mgr_texture_manager(m: usize) -> usize {
    // SAFETY: the manager's rasterizer, its live screen (cppobj.rs CppScreen)
    unsafe { (*((*rast_screen(m)).screen as *const CppScreen)).texture_manager as usize }
}
/// `manager->LoadTexture(name, GETextureDescription{1, 0, depth, 0, false, false, alpha, true})`.
pub(crate) fn texture_load_ui(manager: usize, name: EeUiShimText, depth: u32, alpha: bool) -> usize {
    let name = c_text(name);
    // SAFETY: a live GETextureManager; the name and description for the call
    unsafe { ee_ge_texman_load(plain(manager), name.as_ptr(), &ui_description(depth, alpha)) as usize }
}
/// [`texture_load_ui`] under its C++ shim's name: ee_game's editor (screens editor_sefmx_direct.rs) still calls it.
///
/// cbindgen:ignore
#[no_mangle]
pub extern "C" fn ee_uicpp_texture_load_ui(manager: usize, name: EeUiShimText, depth: u32, alpha: bool) -> usize {
    texture_load_ui(manager, name, depth, alpha)
}
/// The same with the name a `UString*`.
pub(crate) fn texture_load_ui_string(manager: usize, name: usize, depth: u32, alpha: bool) -> usize {
    // SAFETY: a live GETextureManager and UString
    unsafe { ee_ge_texman_load(plain(manager), str_text(name), &ui_description(depth, alpha)) as usize }
}
/// The background `record`'s form's manager's texture manager's `LoadTexture(name, *description)`.
pub(crate) fn bg_texture_load(record: usize, name: EeUiShimText, description: usize) -> usize {
    let name = c_text(name);
    // SAFETY: a live background record; a live GETextureDescription
    unsafe {
        let m = form_mgr((*(record as *const crate::bgobj::EeUiBackgroundFields)).mForm as usize);
        ee_ge_texman_load(plain(mgr_texture_manager(m)), name.as_ptr(), description as *const EeGeTextureDescription)
            as usize
    }
}
fn stage(t: usize, field: EeGeTexStageField, mode: u32) {
    // SAFETY: a live GETexture
    unsafe { ee_ge_tex_set_stage(tex(t), field, mode as c_ulong) }
}
pub(crate) fn texture_stage_alpha(t: usize, mode: u32) {
    stage(t, EeGeTexStageField::AlphaMode, mode)
}
pub(crate) fn texture_stage_color(t: usize, mode: u32) {
    stage(t, EeGeTexStageField::ColorMode, mode)
}
pub(crate) fn texture_stage_min(t: usize, mode: u32) {
    stage(t, EeGeTexStageField::MinFilterMode, mode)
}
pub(crate) fn texture_stage_mag(t: usize, mode: u32) {
    stage(t, EeGeTexStageField::MagFilterMode, mode)
}
pub(crate) fn texture_stage_mip(t: usize, mode: u32) {
    stage(t, EeGeTexStageField::MipFilterMode, mode)
}
pub(crate) fn texture_stage_address(t: usize, mode: u32) {
    stage(t, EeGeTexStageField::TextureAddressingMode, mode)
}
pub(crate) fn texture_stage_bias(t: usize, bias: f32) {
    // SAFETY: a live GETexture
    unsafe { ee_ge_tex_set_stage_bias(tex(t), bias) }
}
/// `t->GetWidth()` (`height` false) or `GetHeight()`: its surface's logical size.
fn texture_size(t: usize, height: bool) -> c_ulong {
    // SAFETY: a live GETexture and its surface
    unsafe { surface_logical_size(ee_ge_tex_get(tex(t), EeGeTexVal::Surface) as usize, height) }
}
pub(crate) fn texture_width(t: usize) -> u32 {
    texture_size(t, false) as u32
}
pub(crate) fn texture_height(t: usize) -> u32 {
    texture_size(t, true) as u32
}
/// `GEBitmap::Make()`.
pub(crate) fn bitmap_new() -> usize {
    ee_render::ge::cppobj::made::ee_ge_bitmap_make() as usize
}
pub(crate) fn bitmap_set_texture(b: usize, t: usize, screen: u32) {
    // SAFETY: a live GEBitmap
    unsafe { ee_ge_bmp_set_texture(bmp(b), t as *mut c_void, screen as c_ulong) }
}
pub(crate) fn bitmap_texture(b: usize, screen: u32) -> usize {
    // SAFETY: a live GEBitmap
    unsafe { ee_ge_bmp_texture(bmp(b), screen as c_ulong) as usize }
}
pub(crate) fn bitmap_set_opacity(b: usize, opacity: f32) {
    // SAFETY: a live GEBitmap
    unsafe { ee_ge_bmp_set_values(bmp(b), false, opacity, opacity, opacity, opacity) }
}
/// `b->GetTextureCoordinatesPerVertex(uvs[0], uvs[1], uvs[2], uvs[3])` (four `GETextureCoordinate`s: eight floats).
///
/// # Safety
/// `uvs` holds eight floats.
pub(crate) unsafe fn bitmap_uvs(b: usize, uvs: EeUiShimF32Out) {
    let p = uvs.0;
    // SAFETY: the contract
    unsafe { ee_ge_bmp_quad(bmp(b), EeGeBmpQuadCall::Uvs, p.cast(), p.add(2).cast(), p.add(4).cast(), p.add(6).cast()) }
}
#[allow(clippy::too_many_arguments)]
pub(crate) fn bitmap_set_uvs(b: usize, u0: f32, v0: f32, u1: f32, v1: f32, u2: f32, v2: f32, u3: f32, v3: f32) {
    let uv = [[u0, v0], [u1, v1], [u2, v2], [u3, v3]];
    let at = |i: usize| uv[i].as_ptr() as *const c_void;
    // SAFETY: a live GEBitmap; four texture coordinates
    unsafe { ee_ge_bmp_quad(bmp(b), EeGeBmpQuadCall::SetUvs, at(0), at(1), at(2), at(3)) }
}
/// `b->ComputeStretchedCoordsAndScale(*rect, *rect, *texture_rect, screen)`.
pub(crate) fn bitmap_stretch(b: usize, rect: usize, texture_rect: usize, screen: u32) {
    // SAFETY: a live GEBitmap; two live GERectangles
    unsafe {
        ee_ge_bmp_stretch(bmp(b), rect as *const _, rect as *const _, texture_rect as *const _, screen as c_ulong)
    }
}
/// `file->Open(kFileAccessRead)`.
pub(crate) fn file_open(file: usize) {
    // SAFETY: a live FSFileSpec
    unsafe { ee_fs_file_open(spec(file), READ) };
}
/// `file->Read(count)` (an `unsigned long`).
///
/// # Safety
/// `count` is writable.
pub(crate) unsafe fn file_read_count(file: usize, count: EeUiShimULongOut) -> c_long {
    // SAFETY: the contract; a live FSFileSpec
    unsafe { ee_fs_read_ulong(file as *mut c_void, count.0) }
}
/// `file->Read(data, length, read)` (the byte count unread).
///
/// # Safety
/// `data` holds `length` bytes.
pub(crate) unsafe fn file_read(file: usize, data: EeUiShimU8Out, length: c_ulong) -> c_long {
    let mut read: c_ulong = 0;
    // SAFETY: the contract; a live FSFileSpec
    unsafe { ee_fs_file_read(spec(file), data.0, length, &mut read) }
}
pub(crate) fn file_close(file: usize) {
    // SAFETY: a live FSFileSpec
    unsafe { ee_fs_file_close(spec(file)) };
}
/// `FSDeleteFile(file)` (the files' C++ calls table: a path was made before).
pub(crate) fn file_delete(file: usize) {
    if file != 0 {
        // SAFETY: a live C++ file the caller owns, not used again
        unsafe { ee_base::fs::path_obj::delete_found_file(file as *mut c_void) }
    }
}

// ---- the host ops (lle_hosts_tables.rs `x`): o the host's object, a..d its numbers, f its floats

macro_rules! ops {
    ($( $(#[$m:meta])* $name:ident => |$o:ident, $a:ident, $b:ident, $c:ident, $d:ident, $f:ident| $e:expr; )*) => {$(
        $(#[$m])*
        ///
        /// # Safety
        /// The host contract: `o` (and the objects the numbers name) live, `f` the op's floats.
        #[allow(unused_variables, unused_unsafe, clippy::unnecessary_cast)]
        pub(crate) unsafe fn $name($o: *mut c_void, $a: isize, $b: isize, $c: isize, $d: isize, $f: *mut f32) -> isize {
            // SAFETY: the contract
            unsafe { $e }
        }
    )*};
}

/// The manager of the background record `o`'s form.
unsafe fn bg_mgr(o: *mut c_void) -> usize {
    // SAFETY: a live background record
    form_mgr(unsafe { (*(o as *const crate::bgobj::EeUiBackgroundFields)).mForm } as usize)
}

ops! {
    /// The window's height (`a`) or width of the background's form's manager.
    bg_window => |o, a, b, c, d, f| window_size(bg_mgr(o), a != 0);
    /// `bitmap a->GetTexture(screen)`.
    bg_bitmap_texture => |o, a, b, c, d, f| bitmap_texture(a as usize, screen(bg_mgr(o)) as u32) as isize;
    /// `bitmap a->SetTexture(texture b, screen)`.
    bg_bitmap_set_texture => |o, a, b, c, d, f| { bitmap_set_texture(a as usize, b as usize, screen(bg_mgr(o)) as u32); 0 };
    /// The combo box's window's height.
    combo_q_window_height => |o, a, b, c, d, f| window_size(ctl_mgr(o as usize), true);
    /// `bitmap a->GetTexture(ctl->GetScreenIndex())->GetWidth()`.
    obj_bitmap_texture_width => |o, a, b, c, d, f| texture_size(bitmap_texture(a as usize, screen(ctl_mgr(o as usize)) as u32), false) as isize;
    /// The window's size of the manager `d` (the controls table's).
    tbl_window_width => |o, a, b, c, d, f| window_size(d as usize, false);
    tbl_window_height => |o, a, b, c, d, f| window_size(d as usize, true);
    /// The window's size of the form `o`'s manager.
    form_window_width => |o, a, b, c, d, f| window_size(form_mgr(o as usize), false);
    form_window_height => |o, a, b, c, d, f| window_size(form_mgr(o as usize), true);
    /// `ee_dx7r_set_blending(m->GetRasterizer()->mDX7, a, b, m->GetScreen())` (o the manager).
    mgr_set_blending => |o, a, b, c, d, f| {
        let dx7 = *((mgr_call(o as usize, M::Rasterizer) as *const *mut EeDx7Rasterizer).add(1));
        ee_dx7r_set_blending(dx7, a as c_ulong, b as c_ulong, screen(o as usize));
        0
    };
    /// `*(GE2DPoint*)f = (the manager's drag bar bitmap's x scale, y scale)` (o the slider).
    slider_drag_bar_scale => |o, a, b, c, d, f| {
        let bar = bmp(direct::manager_call(ctl_mgr(o as usize) as Cpp, M::Bitmap, 10, 0, 0) as usize);
        let (x, y) = (ee_ge_bmp_getf(bar, EeGeBmpFloat::XScale), ee_ge_bmp_getf(bar, EeGeBmpFloat::YScale));
        *f = x;
        *f.add(1) = y;
        0
    };
    /// The database files' open, read (b the bytes, c their count) and close (o the file).
    file_open_o => |o, a, b, c, d, f| { file_open(o as usize); 0 };
    file_read_o => |o, a, b, c, d, f| file_read(o as usize, EeUiShimU8Out(b as *mut u8), c as c_ulong) as isize;
    file_close_o => |o, a, b, c, d, f| { file_close(o as usize); 0 };
    /// The same with the file `a` (the controls table's and the font table's).
    file_open_a => |o, a, b, c, d, f| { file_open(a as usize); 0 };
    file_close_a => |o, a, b, c, d, f| { file_close(a as usize); 0 };
}

// ---- the hot keys' events, the event makers' callbacks (typed shims)

fn hot_key_set(key: usize, which: isize, event: usize) {
    crate::lle_hosts::chains::hot_key_call(
        key as Cpp,
        crate::hotkeyobj::EeUiHotKeyCall::SetEvent,
        which,
        event as isize,
    );
}
/// `key->SetJustPressedEvent(event)`.
pub(crate) fn hot_key_set_just_pressed(key: usize, event: usize) {
    hot_key_set(key, 1, event)
}
/// `key->SetPressedEvent(event)`.
pub(crate) fn hot_key_set_pressed(key: usize, event: usize) {
    hot_key_set(key, 2, event)
}
/// `key->SetJustUnpressedEvent(event)`.
pub(crate) fn hot_key_set_just_unpressed(key: usize, event: usize) {
    hot_key_set(key, 3, event)
}
/// `key->SetDoublePressedEvent(event)`.
pub(crate) fn hot_key_set_double_pressed(key: usize, event: usize) {
    hot_key_set(key, 0, event)
}
/// `((UIEvent* (*)(UIManager*, unsigned long))callback)(m, id)`.
///
/// # Safety
/// `callback` is such a C++ function.
pub(crate) unsafe fn callback_manager(callback: usize, m: usize, id: u32) -> usize {
    // SAFETY: the contract
    unsafe { core::mem::transmute::<usize, unsafe extern "C" fn(usize, c_ulong) -> usize>(callback)(m, id as c_ulong) }
}
/// `((UIEvent* (*)(UIForm*, unsigned long))callback)(form, id)`.
///
/// # Safety
/// `callback` is such a C++ function.
pub(crate) unsafe fn callback_form(callback: usize, form: usize, id: u32) -> usize {
    // SAFETY: the contract
    unsafe { callback_manager(callback, form, id) }
}

/// platform/PlatWindow.h (the platform layer's export).
///
/// cbindgen:ignore
mod plat {
    extern "C" {
        pub(super) fn PlatTextInputCancel(window: *mut core::ffi::c_void);
    }
}
use plat::PlatTextInputCancel;

ops! {
    /// `((UIEntity*)a)->GetType() == kControlTypeButton` (the entity's type is its first member).
    group_is_button => |o, a, b, c, d, f| (*(a as *const c_ulong) == crate::ids::UIControlType::kControlTypeButton as c_ulong) as isize;
    /// `((UIControl*)a)->UIEntity::GetType()`.
    form_ctl_entity_type => |o, a, b, c, d, f| *(a as *const c_ulong) as isize;
    /// `theForm->GetManager()->GetStringTable()->GetString(b, *(UWideString*)a)` (o the control).
    ctl_help_string => |o, a, b, c, d, f| { super::own::mgr_string(0, b as c_ulong as u32, a as usize); 0 };
    /// `ctl->GetRasterizer()->Draw(ctl->CopiedBgRhombus(), ctl->GetScreenIndex())`.
    ctl_draw_copied_bg => |o, a, b, c, d, f| {
        let m = ctl_mgr(o as usize);
        let dx7 = *((mgr_call(m, M::Rasterizer) as *const *mut EeDx7Rasterizer).add(1));
        let rhombus = direct::with_fields(o, |r: &mut EeUiControlFields| r.mCopiedBgRhombus as usize).unwrap_or(0);
        ee_render::dx7::draw_ffi::ee_dx7r_draw_rhombus(dx7, screen(m), rhombus as _);
        0
    };
    /// `PlatTextInputCancel(e->GetRasterizer()->GetWindow(e->GetScreenIndex())->GetOSRepresentation())`.
    edit_text_input_cancel => |o, a, b, c, d, f| {
        let window = (*rast_screen(ctl_mgr(o as usize))).window as usize;
        PlatTextInputCancel(ee_render::ge::smallobj::ee_ge_win_os(plain(window)));
        0
    };
    /// `new UWideString((const char*)a)` (a label's line; `label_string_delete` frees it).
    label_string_new => |o, a, b, c, d, f| ee_render::ge::cppobj::owned::wstr_new_text(a as *const core::ffi::c_char) as isize;
    /// `delete (UWideString*)a`.
    label_string_delete => |o, a, b, c, d, f| { ee_render::ge::cppobj::owned::wstr_delete(a as usize); 0 };
    /// `*(UWideString*)a = *(const UWideString*)b`.
    label_string_assign => |o, a, b, c, d, f| {
        ee_base::ustring::ee_uwstring_assign(ee_render::ge::cppobj::wstr(a as usize), ee_render::ge::cppobj::wstr(b as usize));
        0
    };
}

// ---- Batch A: remaining toolkit C++ shims moved to Rust (User Interface.cpp) ----

/// Sound manager / game db externs (linked into the game; `lle_ge.rs` is excluded under `test`/`no_cpp`).
///
/// cbindgen:ignore
mod ext {
    use core::ffi::{c_char, c_long, c_void};

    extern "C" {
        pub(super) fn ee_sound_manager_load(m: *const c_void, name: *const c_char, cat: u32, max: u32) -> u32;
        pub(super) fn ee_sound_manager_unload(m: *const c_void, id: u32) -> i32;
        pub(super) fn ee_sound_manager_play(
            m: *const c_void,
            id: u32,
            vol: f32,
            pan: f32,
            pitch: f32,
            looping: bool,
        ) -> u32;
        pub(super) fn ee_sound_manager_play_node(
            m: *const c_void,
            id: u32,
            vol: f32,
            pan: f32,
            pitch: f32,
            looping: bool,
        ) -> *mut c_void;
        pub(super) fn ee_sound_manager_stop_node(m: *const c_void, node: *mut c_void, flag: bool) -> i32;
        pub(super) fn ee_sound_manager_node_set_parameters(
            m: *const c_void,
            node: *mut c_void,
            vol: f32,
            pan: f32,
            pitch: f32,
        ) -> i32;
        pub(super) fn ee_sound_node_reference(node: *mut c_void);
        pub(super) fn ee_sound_node_dereference(node: *mut c_void);
        pub(super) fn ee_gamecpp_db_find_file(path: *mut c_void, name: *const c_char, out: *mut *mut c_void) -> c_long;
        pub(super) fn ee_uicpp_form_bg_delete(o: *mut c_void, a: isize, b: isize, c: isize, d: isize, f: *mut f32);
    }
}

/// `EeSoundWide`: preserves all-ones sentinel values (`-1`, `-2`) on LP64.
fn sound_wide(v: u32) -> c_ulong {
    if v >= 0xffff_fffe {
        v as i32 as c_long as c_ulong
    } else {
        v as c_ulong
    }
}

/// `m->GetSoundManager()`.
fn mgr_sound(m: usize) -> *mut c_void {
    mgr_call(m, M::SoundManager) as *mut c_void
}

/// C++-layout `UIBackgroundTable`: `EeUiBgTableFields` base + `UString mTextureFile`.
#[repr(C)]
struct RustBgTable {
    fields: crate::bgtableobj::EeUiBgTableFields,
    texture_file: ee_render::ge::cppobj::CppUString,
}

/// Allocates and initializes a `UITextureBackground` base in Rust (`UIBitmapBackground`, `UITiledBackground`, `UIBFull`).
unsafe fn bg_make_base(
    t: &RustBgTable,
    form: *mut c_void,
    desc: *const crate::bgobj::EeUiTextureDescription,
) -> *mut crate::bgobj::EeUiBackgroundFields {
    // SAFETY: zeroed record initialized by ee_ui_bg_init + ee_ui_bg_texture
    unsafe {
        let bg = Box::into_raw(Box::new(core::mem::zeroed::<crate::bgobj::EeUiBackgroundFields>()));
        crate::bgobj::ee_ui_bg_init(
            bg,
            bg.cast(),
            Some(crate::lle_bg_edit::ee_ui_background_host),
            t.fields.mBackgroundID,
            &t.fields.mLayout,
            form,
            t.fields.mDrawPriority,
            t.fields.mVisible,
            bg.cast(),
        );
        crate::bgobj::ee_ui_bg_texture(
            bg,
            &t.fields.mTextureRect.bottom,
            desc,
            str_text(&t.texture_file as *const _ as usize),
        );
        bg
    }
}

/// Rust-owned `UIBackground` maker for `bgt_make` (`kind`: 0 bitmap, 1 tiled, 2 full).
///
/// # Safety
/// `a` is a live `RustBgTable`, `b` a live `UIForm`, `c` a live `EeUiTextureDescription`.
pub(crate) unsafe fn bgt_make_rust(
    kind: u8,
    a: isize,
    b: isize,
    c: isize,
    tiling: isize,
    across: f32,
    down: f32,
) -> isize {
    use crate::bgobj::{ee_ui_bg_call, EeUiBgCall, EeUiBgKind};
    // SAFETY: the caller's contract
    unsafe {
        let t = &*(a as *const RustBgTable);
        let bg = bg_make_base(t, b as *mut c_void, c as *const crate::bgobj::EeUiTextureDescription);
        match kind {
            0 => {
                ee_ui_bg_call(bg, EeUiBgCall::BitmapInit, 0, 0, core::ptr::null_mut());
                (*bg).mKind = EeUiBgKind::Bitmap;
            }
            1 => {
                ee_ui_bg_call(bg, EeUiBgCall::BitmapInit, 0, 0, core::ptr::null_mut());
                let mut f = [across, down, 0.0, 0.0];
                ee_ui_bg_call(bg, EeUiBgCall::TiledInit, tiling, 0, f.as_mut_ptr());
                (*bg).mKind = EeUiBgKind::Tiled;
            }
            _ => {
                ee_ui_bg_call(
                    bg,
                    EeUiBgCall::BFullInit,
                    t.fields.mNumCols as isize,
                    t.fields.mNumRows as isize,
                    core::ptr::null_mut(),
                );
                (*bg).mKind = EeUiBgKind::BFull;
            }
        }
        bg as isize
    }
}

/// Rust-owned `UIFileSearch` (`FSFileSpec mFile; FSFileSpec mDirectory;`).
struct RustFileSearch {
    file: ee_base::fs::spec::TempSpec,
    directory: ee_base::fs::spec::TempSpec,
}

fn fs_startup(directory: bool) -> *const ee_base::fs::spec::EeFsString {
    ee_base::ustring::ee_ustring_startup_path(directory).cast()
}

/// C++-layout `UIHotKey`: `UIEntity` (4 bytes + 4 pad) + `EeUiHotKeyFields`.
#[repr(C)]
struct RustHotKey {
    entity_type: c_ulong,
    fields: crate::hotkeyobj::EeUiHotKeyFields,
}

thread_local! {
    /// `sUIFormHelpString`: the UI thread's shared help string.
    static HELP_STRING: core::cell::RefCell<Option<ee_base::ustring::EeUWideStringObj>> =
        const { core::cell::RefCell::new(None) };
    /// `sUIManagerKey`: the UI thread's translated key character.
    static MANAGER_KEY: core::cell::RefCell<Option<ee_base::ustring::EeUWideStringObj>> =
        const { core::cell::RefCell::new(None) };
    /// `sFace`: the UI thread's font face lookup string.
    static FONT_FACE: core::cell::RefCell<Option<ee_base::ustring::EeUWideStringObj>> =
        const { core::cell::RefCell::new(None) };
}

fn with_tl_wstr<R>(
    cell: &'static std::thread::LocalKey<core::cell::RefCell<Option<ee_base::ustring::EeUWideStringObj>>>,
    f: impl FnOnce(&mut ee_base::ustring::EeUWideStringObj) -> R,
) -> R {
    cell.with(|c| {
        let mut guard = c.borrow_mut();
        let obj = guard
            .get_or_insert_with(|| ee_base::ustring::EeUWideStringObj { rec: ee_base::ustring::ee_uwstring_new() });
        f(obj)
    })
}

// ---- Typed shims moved to `lle_cpp.rs` `rust:` ----

pub(crate) fn key_copy(key: usize) {
    with_tl_wstr(&MANAGER_KEY, |s| {
        // SAFETY: live record and C string
        unsafe { ee_base::ustring::ee_uwstring_copy_text(s.rec, key as *const core::ffi::c_char, 1) };
    });
}

pub(crate) fn form_translated_key(form: usize, repeat: i32) -> c_long {
    let text = with_tl_wstr(&MANAGER_KEY, |s| {
        // SAFETY: live record
        unsafe { ee_base::ustring::ee_uwstring_text(s.rec) }
    });
    // SAFETY: live form and NUL-terminated text
    unsafe {
        crate::formobj::ee_ui_form_virtual(
            form as *mut c_void,
            crate::formobj::EeUiFormSlot::UpdateTranslatedKey,
            text as isize,
            repeat as i16 as isize,
            core::ptr::null_mut(),
        ) as c_long
    }
}

pub(crate) fn es_verify(line: u32, expression: EeUiShimText) {
    let expr = c_text(expression);
    // SAFETY: NUL-terminated C strings
    unsafe { ee_base::error::ee_error_verify(c"User Interface.cpp".as_ptr(), line as c_ulong, expr.as_ptr()) };
}

pub(crate) fn instance_reference(instance: usize) {
    // SAFETY: live SESMInstanceNode
    unsafe { ext::ee_sound_node_reference(instance as *mut c_void) };
}

pub(crate) fn instance_dereference(instance: usize) {
    // SAFETY: live SESMInstanceNode
    unsafe { ext::ee_sound_node_dereference(instance as *mut c_void) };
}

/// `ee_gamecpp_db_find_file(path, *directory + name, file)`.
///
/// # Safety
/// `file` is writable; `path` and `directory` are live.
pub(crate) unsafe fn db_find(
    path: usize,
    directory: usize,
    name: EeUiShimText,
    file: crate::lle_cpp::EeUiShimPtrOut,
) -> c_long {
    // SAFETY: the contract
    unsafe {
        let p = str_text(directory);
        let dir = if p.is_null() { &[] } else { core::ffi::CStr::from_ptr(p).to_bytes() };
        let tail = c_text(name);
        let mut combined = Vec::with_capacity(dir.len() + tail.as_bytes().len() + 1);
        combined.extend_from_slice(dir);
        combined.extend_from_slice(tail.as_bytes());
        combined.push(0);
        ext::ee_gamecpp_db_find_file(path as *mut c_void, combined.as_ptr().cast(), file.0.cast())
    }
}

pub(crate) fn form_help_clear() {
    with_tl_wstr(&HELP_STRING, |s| {
        // SAFETY: live record
        unsafe { ee_base::ustring::ee_uwstring_assign_text(s.rec, c"".as_ptr()) };
    });
}

pub(crate) fn control_help_string(control: usize) -> bool {
    with_tl_wstr(&HELP_STRING, |s| {
        direct::control_call(control as Cpp, crate::controlobj::EeUiControlCall::HelpString, s as *mut _ as isize, 0)
            != 0
    })
}

pub(crate) fn event_initialize(event: usize) {
    // SAFETY: live UIEvent
    unsafe {
        crate::eventobj::ee_ui_event_call(
            crate::eventobj::fields_of(event as *mut c_void),
            Some(crate::lle_manager::ee_ui_event_host),
            crate::eventobj::EeUiEventCall::Initialize,
        );
    }
}

pub(crate) fn event_uninitialize(event: usize) {
    // SAFETY: live UIEvent
    unsafe {
        crate::eventobj::ee_ui_event_call(
            crate::eventobj::fields_of(event as *mut c_void),
            Some(crate::lle_manager::ee_ui_event_host),
            crate::eventobj::EeUiEventCall::Uninitialize,
        );
    }
}

fn table_bitmap_kind(t: usize, m: usize, kind: usize, left: f32, top: f32, right: f32, bottom: f32) -> usize {
    // SAFETY: `t` is a live `UIControlsTable` (one pointer to `EeUiControlsTable`)
    unsafe {
        let rust = *(t as *const *const crate::tableobj::EeUiControlsTable);
        let d = &*crate::tableobj::ee_ui_controls_table_data(rust);
        let (name_ptr, alpha, tex_rect) = match kind {
            0 => (d.names[0], d.fields.normal_has_alpha, &d.normal_rect),
            1 => (d.names[1], d.fields.pressed_has_alpha, &d.pressed_rect),
            _ => (d.names[2], d.fields.focused_has_alpha, &d.focused_rect),
        };
        let rect = ee_base::math::types::GeRectangle { bottom, left, right, top };
        let mut name = ee_base::ustring::EeUStringObj { rec: ee_base::ustring::ee_ustring_new_text(name_ptr) };
        let bmp = crate::lle_table::create_bitmap(
            &mut super::Ffi,
            m,
            &rect as *const _ as usize,
            &name as *const _ as usize,
            alpha,
            tex_rect as *const _ as usize,
        );
        name.free();
        bmp
    }
}

pub(crate) fn table_bitmap_normal(t: usize, m: usize, left: f32, top: f32, right: f32, bottom: f32) -> usize {
    table_bitmap_kind(t, m, 0, left, top, right, bottom)
}
pub(crate) fn table_bitmap_pressed(t: usize, m: usize, left: f32, top: f32, right: f32, bottom: f32) -> usize {
    table_bitmap_kind(t, m, 1, left, top, right, bottom)
}
pub(crate) fn table_bitmap_focused(t: usize, m: usize, left: f32, top: f32, right: f32, bottom: f32) -> usize {
    table_bitmap_kind(t, m, 2, left, top, right, bottom)
}

/// `path->FindFile(UString(name), *outFile)`.
///
/// # Safety
/// `name` is a C string, `path` a live `FSPath`, `out` writable.
pub(crate) unsafe fn fl_find_file(name: isize, path: isize, out: &mut *mut c_void) -> isize {
    // SAFETY: the contract
    unsafe {
        ee_base::fs::path_obj::path_find_file_status(path as *mut c_void, name as *const core::ffi::c_char, out)
            as isize
    }
}

// ---- Host table ops (`lle_hosts_tables.rs` `x`) ----

ops! {
    /// `new UIBackgroundTable(*fields, textureFile)`.
    bgt_new => |o, a, b, c, d, f| {
        let fields = *(a as *const crate::bgtableobj::EeUiBgTableFields);
        let rec = ee_base::ustring::ee_ustring_new_text(b as *const core::ffi::c_char);
        Box::into_raw(Box::new(RustBgTable {
            fields,
            texture_file: ee_render::ge::cppobj::CppUString { rec },
        })) as isize
    };
    /// `delete (UIBackgroundTable*)a`.
    bgt_delete => |o, a, b, c, d, f| {
        if a != 0 {
            let mut boxed = Box::from_raw(a as *mut RustBgTable);
            boxed.texture_file.free();
        }
        0
    };
    /// `s->GetSoundManager()->Load(*(const UString*)a, 0, 1)`.
    button_sound_load => |o, a, b, c, d, f| {
        sound_wide(ext::ee_sound_manager_load(mgr_sound(ctl_mgr(o as usize)), str_text(a as usize), 0, 1)) as isize
    };
    /// `s->GetSoundManager()->Unload(a)`.
    button_sound_unload => |o, a, b, c, d, f| {
        ext::ee_sound_manager_unload(mgr_sound(ctl_mgr(o as usize)), a as c_ulong as u32);
        0
    };
    /// `s->GetSoundManager()->Play(a, 1.0, 0.0, 1.0, false, NULL)`.
    button_sound_play => |o, a, b, c, d, f| {
        ext::ee_sound_manager_play(mgr_sound(ctl_mgr(o as usize)), a as c_ulong as u32, 1.0, 0.0, 1.0, false);
        0
    };
    /// `((GEBitmap*)a)->ComputeStretchedCoordsAndScale(dest, dest, src, s->GetScreenIndex())`.
    button_bitmap_stretch => |o, a, b, c, d, f| {
        let pair = |v: isize| [f32::from_bits((v as u64 >> 32) as u32), f32::from_bits(v as u64 as u32)];
        let (s0, s1) = (pair(c), pair(d));
        let dest = [*f, *f.add(1), *f.add(2), *f.add(3)];
        let src = [s0[0], s0[1], s1[0], s1[1]];
        ee_ge_bmp_stretch(
            bmp(a as usize),
            dest.as_ptr().cast(),
            dest.as_ptr().cast(),
            src.as_ptr().cast(),
            screen(ctl_mgr(o as usize)),
        );
        0
    };
    /// `((UITextLabel*)a)->SetText(*(const UWideString*)b)`.
    button_label_set_text => |o, a, b, c, d, f| {
        let text = ee_render::ge::cppobj::wstr_text(b as usize);
        direct::label_call(a as Cpp, crate::labelobj::EeUiLabelCall::SetText, text as isize, 1);
        0
    };
    /// `((UIManager*)d)->GetFormByID(a)`.
    tbl_form_by_id => |o, a, b, c, d, f| direct::form_by_id(d as Cpp, a as c_ulong) as isize;
    /// `new UIControlsTable((EeUiControlsTable*)a)`.
    tbl_wrap => |o, a, b, c, d, f| Box::into_raw(Box::new(a as *mut crate::tableobj::EeUiControlsTable)) as isize;
    /// `delete (UIControlsTable*)a`.
    tbl_delete => |o, a, b, c, d, f| {
        if a != 0 {
            let boxed = Box::from_raw(a as *mut *mut crate::tableobj::EeUiControlsTable);
            crate::tableobj::ee_ui_controls_table_free(*boxed);
        }
        0
    };
    /// `new UIFileSearch`.
    fl_search_new => |o, a, b, c, d, f| {
        let (sv, sd) = (fs_startup(false), fs_startup(true));
        let mut s = Box::new(RustFileSearch {
            file: ee_base::fs::spec::TempSpec::new(),
            directory: ee_base::fs::spec::TempSpec::new(),
        });
        ee_base::fs::spec::ee_fs_spec_init(&mut s.file.0, sv, sd);
        ee_base::fs::spec::ee_fs_spec_init(&mut s.directory.0, sv, sd);
        Box::into_raw(s) as isize
    };
    /// `delete (UIFileSearch*)a`.
    fl_search_delete => |o, a, b, c, d, f| {
        if a != 0 {
            drop(Box::from_raw(a as *mut RustFileSearch));
        }
        0
    };
    /// `((FSPath*)a)->GetDirectoryCount()`.
    fl_dir_count => |o, a, b, c, d, f| {
        let rust = (*(a as *const ee_render::ge::cppobj::CppCounted)).rust;
        ee_base::fs::path_obj::ee_fs_path_count(rust.cast(), true) as isize
    };
    /// `path b->GetDirectory(c, search a->mDirectory); search->mDirectory.GetFirstFile(search->mFile)`.
    fl_dir_first => |o, a, b, c, d, f| {
        let s = &mut *(a as *mut RustFileSearch);
        let rust = (*(b as *const ee_render::ge::cppobj::CppCounted)).rust;
        ee_base::fs::path_obj::ee_fs_path_get(rust.cast(), true, c as c_ulong, (&mut s.directory.0 as *mut EeFsSpec).cast());
        ee_base::fs::spec::ee_fs_spec_first_file(
            &mut s.directory.0,
            c"*.*".as_ptr(),
            &mut s.file.0,
            fs_startup(false),
            fs_startup(true),
        ) as isize
    };
    /// `search->mDirectory.GetNextFile(search->mFile)`.
    fl_next => |o, a, b, c, d, f| {
        let s = &mut *(a as *mut RustFileSearch);
        ee_base::fs::spec::ee_fs_spec_next_file(&mut s.directory.0, &mut s.file.0) as isize
    };
    /// `search->mDirectory.GetFirstFile(search->mFile)`.
    fl_rewind => |o, a, b, c, d, f| {
        let s = &mut *(a as *mut RustFileSearch);
        ee_base::fs::spec::ee_fs_spec_first_file(
            &mut s.directory.0,
            c"*.*".as_ptr(),
            &mut s.file.0,
            fs_startup(false),
            fs_startup(true),
        );
        0
    };
    /// `strlen(search->mFile.GetFile())`.
    fl_name_length => |o, a, b, c, d, f| {
        let s = &*(a as *const RustFileSearch);
        core::ffi::CStr::from_ptr(s.file.0.file.string()).to_bytes().len() as isize
    };
    /// `snprintf(b, c, "%s", (const char*)search->mFile.GetFile())`.
    fl_name_copy => |o, a, b, c, d, f| {
        let cap = c as usize;
        if cap > 0 {
            let s = &*(a as *const RustFileSearch);
            let bytes = core::ffi::CStr::from_ptr(s.file.0.file.string()).to_bytes();
            let n = bytes.len().min(cap - 1);
            let dst = b as *mut u8;
            core::ptr::copy_nonoverlapping(bytes.as_ptr(), dst, n);
            *dst.add(n) = 0;
        }
        0
    };
    /// `UIFontTable` `FontName`: string table `b` -> `new UString` copy.
    font_name => |o, a, b, c, d, f| {
        let copy = ee_render::ge::cppobj::owned::str_new();
        with_tl_wstr(&FONT_FACE, |face| {
            super::own::mgr_string(a as usize, b as c_ulong as u32, face as *mut _ as usize);
            let text = ee_base::ustring::ee_uwstring_text(face.rec);
            let len = ee_base::ustring::ee_uwstring_length(face.rec);
            ee_base::ustring::ee_ustring_copy_text(ee_render::ge::cppobj::ustr(copy), text, 0, len, 0, true);
        });
        copy as isize
    };
    /// `delete (UString*)a`.
    font_name_delete => |o, a, b, c, d, f| {
        ee_render::ge::cppobj::owned::str_delete(a as usize);
        0
    };
    /// `ee_ge_font_compare(((GEFont*)a)->mRust, b, c, (u32)d, (u32)(d >> 32))`.
    font_compare => |o, a, b, c, d, f| {
        ee_render::ge::smallobj::ee_ge_font_compare(
            counted(a as usize),
            b as *const c_void,
            c as c_ulong,
            (d as u32) as c_ulong,
            ((d as u64) >> 32) as c_ulong,
        ) as isize
    };
    /// `static_cast<UITextLabel*>(a)->SetText(sUIFormHelpString, true)`.
    form_help_set_text => |o, a, b, c, d, f| {
        let text = with_tl_wstr(&HELP_STRING, |s| ee_base::ustring::ee_uwstring_text(s.rec));
        direct::label_call(a as Cpp, crate::labelobj::EeUiLabelCall::SetText, text as isize, 1);
        0
    };
    /// `new UIEntityGroup`.
    form_group_new => |o, a, b, c, d, f| {
        let g = Box::into_raw(Box::new(core::ptr::null_mut::<crate::groupobj::EeUiEntityGroup>()));
        *g = crate::groupobj::ee_ui_entity_group_new(g.cast(), Some(crate::lle_hosts::ee_ui_group_host));
        g as isize
    };
    /// `delete (UIEntityGroup*)a`.
    form_group_delete => |o, a, b, c, d, f| {
        if a != 0 {
            let g = Box::from_raw(a as *mut *mut crate::groupobj::EeUiEntityGroup);
            crate::groupobj::ee_ui_entity_group_free(*g);
        }
        0
    };
    /// `delete (UIBackground*)a`: Rust-owned standard backgrounds freed here, C++ subclasses via C++ delete.
    form_bg_delete => |o, a, b, c, d, f| {
        use crate::bgobj::{ee_ui_bg_free, ee_ui_bg_virtual, EeUiBackgroundFields, EeUiBgKind, EeUiBgSlot};
        if a != 0 {
            let bg = a as *mut EeUiBackgroundFields;
            match (*bg).mKind {
                EeUiBgKind::Bitmap | EeUiBgKind::Tiled | EeUiBgKind::BFull => {
                    ee_ui_bg_virtual(bg, EeUiBgSlot::Release, core::ptr::null_mut());
                    ee_ui_bg_free(bg);
                    drop(Box::from_raw(bg));
                }
                _ => ext::ee_uicpp_form_bg_delete(o, a, b, c, d, f),
            }
        }
        0
    };
    /// `new UIEvent(EeUiEventKind::WheelScroll)`.
    form_wheel_event_new => |o, a, b, c, d, f| {
        crate::eventobj::event_new(crate::eventobj::EeUiEventKind::WheelScroll, 0, 0, 0) as isize
    };
    /// `theForm->GetManager()->StartMusic(UWideString((const char*)a))`.
    form_music_start => |o, a, b, c, d, f| {
        direct::manager_call(form_mgr(o as usize) as Cpp, M::StartMusic, a, 0, 0);
        0
    };
    /// `((GERhombus*)a)->SetColor(((UITextLabel*)b)->GetGEText()->GetFgColor())`.
    form_rhombus_label_color => |o, a, b, c, d, f| {
        let text = direct::label_call(b as Cpp, crate::labelobj::EeUiLabelCall::Text, 0, 0).unwrap_or(0) as usize;
        let color = ee_render::ge::smallobj::ee_ge_text_color(plain(text), true);
        let c = [*color, *color.add(1), *color.add(2)];
        let p = c.as_ptr().cast();
        ee_render::ge::prim::ee_ge_prim_vertices4(
            plain(a as usize),
            ee_render::ge::bmpobj::EeGeBmpOp::VertexSetColor,
            p,
            p,
            p,
            p,
        );
        0
    };
    /// `static_cast<EeUiHotKeyFields*>(new UIHotKey)` (static `sHotKey` table only).
    hk_new => |o, a, b, c, d, f| {
        let hk = Box::into_raw(Box::new(RustHotKey {
            entity_type: 0,
            fields: core::mem::zeroed(),
        }));
        let fields = core::ptr::addr_of_mut!((*hk).fields);
        crate::hotkeyobj::ee_ui_hotkey_init(fields, Some(crate::lle_hosts::ee_ui_hotkey_host), hk.cast());
        fields as isize
    };
    /// `delete static_cast<UIHotKey*>(reinterpret_cast<EeUiHotKeyFields*>(a))` (static `sHotKey` table only).
    hk_delete => |o, a, b, c, d, f| {
        if a != 0 {
            let offset = core::mem::offset_of!(RustHotKey, fields);
            let hk = (a as usize - offset) as *mut RustHotKey;
            crate::hotkeyobj::ee_ui_hotkey_call(
                core::ptr::addr_of_mut!((*hk).fields),
                crate::hotkeyobj::EeUiHotKeyCall::Release,
                0,
                0,
            );
            drop(Box::from_raw(hk));
        }
        0
    };
    /// `*LBS->mCopiedText = *LBS->mText`.
    lbs_copy_text => |o, a, b, c, d, f| {
        ee_render::ge::smallobj::ee_ge_text_assign(plain(direct::list_text(o, 1)), plain(direct::list_text(o, 0)));
        0
    };
    /// `LBS->mCopiedText->SetLocation(GE2DPoint(f[0], f[1]))`.
    lbs_text_at => |o, a, b, c, d, f| {
        let loc = ee_render::ge::smallobj::ee_ge_text_location(plain(direct::list_text(o, 1)));
        (*loc).x = *f;
        (*loc).y = *f.add(1);
        0
    };
    /// `LBS->mCopiedText->SetText(LBS->mCopyLineArray[a])`.
    lbs_text_line => |o, a, b, c, d, f| {
        let line = direct::list_copy_line(o, a as usize);
        ee_render::ge::smallobj::ee_ge_text_set_text(plain(direct::list_text(o, 1)), line as *const c_void);
        0
    };
    /// `LBS->GetForm()->DrawClippedText(UIObjHost::Rect(f), LBS->mCopiedText, LBS)`.
    lbs_draw_clipped => |o, a, b, c, d, f| {
        let form = direct::with_fields(o, |r| r.mForm).unwrap_or(core::ptr::null_mut());
        let mut rect = [*f, *f.add(1), *f.add(2), *f.add(3)];
        direct::form_call_f(form, F::DrawClippedText, direct::list_text(o, 1) as isize, o as isize, &mut rect)
    };
    /// `SOUNDS->Stop(INSTANCE, false)`.
    mgr_sound_stop => |o, a, b, c, d, f| {
        ext::ee_sound_manager_stop_node(mgr_sound(o as usize), a as *mut c_void, false);
        0
    };
    /// `SOUNDS->Unload((long)a)`.
    mgr_sound_unload => |o, a, b, c, d, f| {
        ext::ee_sound_manager_unload(mgr_sound(o as usize), a as c_long as u32);
        0
    };
    /// `SOUNDS->Load((const char*)a, 0, 1)`.
    mgr_sound_load => |o, a, b, c, d, f| {
        sound_wide(ext::ee_sound_manager_load(mgr_sound(o as usize), a as *const core::ffi::c_char, 0, 1)) as isize
    };
    /// `SOUNDS->PlayAndReturnReferencedNode((long)a, f[0], 0.0, 1.0, true, NULL)`.
    mgr_sound_play => |o, a, b, c, d, f| {
        ext::ee_sound_manager_play_node(mgr_sound(o as usize), a as c_long as u32, *f, 0.0, 1.0, true) as isize
    };
    /// `new GEFontBitmap(TM->GetRasterizer(), (GEFont*)a, TM->GetScreen())`.
    tbl_font_bitmap_new => |o, a, b, c, d, f| {
        let rast = mgr_call(d as usize, M::Rasterizer) as *mut c_void;
        ee_render::ge::cppobj::made::font_bitmap_make(rast, a as *mut c_void, screen(d as usize));
        0
    };
    /// `new GEFont(*(const UString*)a, d, b, c)` + `Reference()`.
    font_create_ref => |o, a, b, c, d, f| {
        let font = ee_render::ge::cppobj::made::font_make(a as *const c_void, d as c_ulong, b as c_ulong, c as c_ulong);
        crate::lle_hosts::chains::ref_reference(font as usize);
        font as isize
    };
    /// `SOUNDS->SetSoundParameters(INSTANCE, f[0], 0.0, 1.0)`.
    mgr_sound_parameters => |o, a, b, c, d, f| {
        ext::ee_sound_manager_node_set_parameters(mgr_sound(o as usize), a as *mut c_void, *f, 0.0, 1.0);
        0
    };
}
