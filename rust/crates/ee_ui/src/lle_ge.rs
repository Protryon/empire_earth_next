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
