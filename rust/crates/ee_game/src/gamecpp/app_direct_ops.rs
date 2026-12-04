//! `EEMap.cpp` (`EECore9OpB2`) and `Empire Earth.cpp` (`EECommandLineOp`, `EEGameStateOp`, `ee_gamecpp`,
//! `EEStartupOp`, `EECore10OpD`) host cases answered directly in Rust (sim round 2).
#![allow(clippy::unnecessary_cast)] // c_long and c_ulong are 32 bits on Windows, 64 on LP64
#![allow(clippy::too_many_lines)]

use core::ffi::{c_char, c_long, c_ulong, c_void, CStr};
use core::ptr::{addr_of, addr_of_mut};

use ee_base::fs::archive_obj::EeFsArchiveObj;
use ee_base::fs::cppfile;
use ee_base::fs::path_obj::{self, EeFsPath};
use ee_base::fs::spec::{EeFsSpec, EeFsString};
use ee_base::math::types::{Ge3DLine, GeVector};
use ee_base::records::{Ge3DPoint, GeColor};
use ee_base::ustring::{
    ee_ustring_assign_text, ee_ustring_init_text, ee_ustring_startup_path, ee_ustring_text, ee_uwstring_assign,
    ee_uwstring_assign_text, ee_uwstring_length, ee_uwstring_text, EeUStringObj, EeUWideString, EeUWideStringObj,
};
use ee_render::dx7::scrobj::{ee_dx7sc_current_mode_index, ee_dx7sc_flag, ee_dx7sc_mode_count, ee_dx7sc_set_mode};
use ee_render::dx7::surfobj::{
    ee_dx7sf_bytes_per_row, ee_dx7sf_clear, ee_dx7sf_copy_to, ee_dx7sf_lock, ee_dx7sf_memory, ee_dx7sf_unlock,
};
use ee_render::ge::cppobj;
use ee_render::ge::smallobj::{ee_ge_win_os, ee_ge_win_resize, ee_ge_win_size};
use ee_render::ge::texobj_tex::{ee_ge_tex_get, EeGeTexVal};
use ee_render::ge::texture_ffi::ee_ge_pack_color_float;
use ee_sim::world::layout::layout;

use super::db_media::{self, EeGameTerrain};
use super::global_objects as gobj;
use super::globals as g;
use super::records as rec;
use super::{wstr, EeGameCpp as O, P};
use crate::rts::ge_direct as ge;
use crate::rts::minimap::EeRtsMiniMapFields;
use crate::screens::fs_direct;

/// cbindgen:ignore
mod sys {
    use core::ffi::{c_char, c_long, c_ulong, c_void};
    extern "C" {
        pub fn ee_gamecpp_report_load_failure(text: *const c_char, is_failure: bool, checksum: *const c_void);
        pub fn ee_units_player_rest(player: *mut c_void, what: u32, a: u64, b: i64, c: i64) -> i64;
        pub fn ee_units_player_virtual(
            refs: *const c_void,
            op: i32,
            obj: *mut c_void,
            a: i64,
            b: i64,
            base: bool,
        ) -> i64;
        pub fn ee_screens_aes_load_templates(manager: *mut c_void, file: *mut c_void) -> c_long;
        pub fn ee_screens_ui_construct(rec: *mut c_void);
        pub fn ee_screens_ui_destroy(rec: *mut c_void);
        pub fn ee_rts_minimap_construct(map: *mut c_void, player: *mut c_void, screen: *mut c_void);
        pub fn ee_rts_minimap_destruct(map: *mut c_void);
        pub fn ee_scenario_en_manager(m: *mut c_void, op: u32);
        pub fn ee_scenario_en_round(m: *mut c_void, op: u32, effect: *const c_void, a: c_long, b: c_long);
        pub fn ee_ui_font_table_host(
            obj: *mut c_void,
            op: ee_ui::obj::EeUiOp,
            a: isize,
            b: isize,
            c: isize,
            d: isize,
            f: *mut f32,
        ) -> isize;
        pub fn ee_net_initialize() -> i32;
        pub fn ee_netmsg_register_builder(
            first: u8,
            last: u8,
            builder: Option<unsafe extern "C" fn(*mut u8) -> *mut c_void>,
        );
        pub fn ee_units_dm_body(what: i32, a: *mut c_void, b: i64, c: i64, d: i64) -> i64;
        pub fn ee_gamecpp_tech_load_file(tree: *mut c_void, file: *mut c_void) -> c_long;
        pub fn ee_screens_civm_load(file: usize, kind: i32) -> c_long;
        pub fn ee_screens_ui_run(ui: *mut c_void) -> c_long;
        pub fn ee_gamecpp_ps_validate(file: *mut c_void, error: *mut c_void) -> c_long;
        pub fn ee_campaign_load(campaign: *mut c_void, file: *const c_char, error: *mut c_void, check: bool) -> bool;
        pub fn ee_screens_ui_post(ui: *const c_void, msg: u32, p1: *mut c_void, p2: *mut c_void) -> i32;
        pub fn ee_rts_graphics_shutdown(g: *mut c_void);
        pub fn ee_rts_graphics_set_surface(g: *mut c_void, s: *mut c_void);
        pub fn ee_rts_mouse_pointer_post(msg: u32, surface: *mut c_void);
        pub fn ee_gfx_geffect_sort_media(data: *const *mut c_void, size: usize);
        pub static ee_db_media: ee_data::db_tables::EeDbPtrTable;
        pub fn gx_game_size(percent: c_ulong, windowed: bool, out_w: *mut c_ulong, out_h: *mut c_ulong);
        pub fn PlatWindowShow(win: *mut c_void, show: i32);
        pub fn PlatWindowRaise(win: *mut c_void);
        pub fn PlatWindowSetFixedSize(win: *mut c_void, fixed: i32);
        pub fn PlatTextInputStart(win: *mut c_void, x: i32, y: i32, w: i32, h: i32);
        pub fn PlatWindowGetDisplayLogicalSize(win: *mut c_void, w: *mut i32, h: *mut i32) -> i32;
        pub fn PlatMessageShow(title: *const c_char, text: *const c_char, flags: u32);
        pub fn PlatPathGetAttributes(path: *const c_char) -> u32;
        pub fn ee_world_layout_fill(out: *mut ee_sim::world::EeWorldLayout);
        pub fn ee_units_unit_new() -> u64;
        pub fn ee_units_cu_cpp_pool(op: i32, unit: *mut c_void, a: u64, b: i64, c: i64) -> i64;
    }
}

fn startup(directory: bool) -> *const EeFsString {
    ee_ustring_startup_path(directory) as *const EeFsString
}

struct TempUStr(EeFsString);
impl TempUStr {
    fn from_cstr(c: *const c_char) -> Self {
        let mut s = EeFsString::blank();
        // SAFETY: fresh record + live C string
        unsafe { ee_ustring_init_text(s.us(), c) };
        Self(s)
    }
    fn from_bytes(b: &[u8]) -> Self {
        let mut z = b.to_vec();
        z.push(0);
        Self::from_cstr(z.as_ptr().cast())
    }
}
impl Drop for TempUStr {
    fn drop(&mut self) {
        // SAFETY: owned record
        unsafe { self.0.free() };
    }
}

fn path_of(path: usize) -> *mut EeFsPath {
    // SAFETY: live `FSPath*`
    unsafe { cppobj::counted::<EeFsPath>(path) }
}

fn cbytes(addr: i64) -> &'static [u8] {
    let p = addr as usize as *const c_char;
    if p.is_null() {
        b""
    } else {
        // SAFETY: live NUL-terminated string
        unsafe { CStr::from_ptr(p) }.to_bytes()
    }
}

fn ustring_global_bytes(g: *const c_void) -> &'static [u8] {
    // SAFETY: live global `UString`
    unsafe {
        let p = ee_ustring_text((*(g as *const EeUStringObj)).rec);
        if p.is_null() {
            b""
        } else {
            CStr::from_ptr(p).to_bytes()
        }
    }
}

fn wide_global_rec(g: *const c_void) -> *mut ee_base::ustring::EeUWideString {
    // SAFETY: live global `UWideString`
    unsafe { (*(g as *const EeUWideStringObj)).rec }
}

fn fwrite_bytes(file: P, bytes: &[u8]) {
    if file != 0 && !bytes.is_empty() {
        // SAFETY: live `FILE*`
        unsafe { libc::fwrite(bytes.as_ptr().cast(), 1, bytes.len(), file as *mut libc::FILE) };
    }
}

fn tex_surface(tex: *mut c_void) -> P {
    // SAFETY: live `GETexture*`
    unsafe { ee_ge_tex_get(cppobj::counted(tex as usize), EeGeTexVal::Surface) as P }
}

fn mm_fields<'a>(mm: P) -> &'a EeRtsMiniMapFields {
    // SAFETY: live `EEMiniMap*`
    unsafe { &*(mm as *const EeRtsMiniMapFields) }
}

fn pack_a4r4g4b4(c: GeColor) -> i64 {
    ee_ge_pack_color_float(2, c.red, c.green, c.blue, 1.0) as i64
}

fn game_window_rust() -> *mut ee_render::ge::smallobj::EeGeWin {
    // SAFETY: live `gGameWindow`
    unsafe { cppobj::plain(*addr_of!(g::gGameWindow) as usize) }
}

fn screen_dx7_at(id: c_ulong) -> *mut ee_render::dx7::scrobj::EeDx7Screen {
    // SAFETY: live `gRasterizer`
    let rast = unsafe { *addr_of!(g::gRasterizer) } as usize;
    ge::screen_dx7(ge::rs(rast, id).screen as usize)
}

fn debug_out_bytes(bytes: &[u8]) {
    let mut cut = bytes[..bytes.len().min(1023)].to_vec();
    cut.push(0);
    // SAFETY: NUL-terminated text + startup paths
    unsafe {
        ee_base::error::ee_error_debug_out(
            cut.as_ptr().cast(),
            ee_ustring_startup_path(false).cast(),
            ee_ustring_startup_path(true).cast(),
        )
    };
}

/// Answers an `EeGameCpp` op from `EEMap.cpp` or `Empire Earth.cpp` in Rust; `None` falls through to C++.
pub(crate) fn int(op: O, p: P, a: &[i64; 8], f: &[f32; 8]) -> Option<i64> {
    // SAFETY: each arm mirrors the original C++ statement on live game objects
    unsafe {
        Some(match op {
            // ---- EEMap.cpp (EECore9OpB2)
            O::MpFileReadUlong => {
                let mut read: c_ulong = 0;
                cppfile::file_read(
                    p as *mut c_void,
                    a[0] as usize as *mut u8,
                    core::mem::size_of::<c_ulong>() as c_ulong,
                    &mut read,
                ) as i64
            }
            O::MpDumpTitle => {
                fwrite_bytes(
                    p,
                    b"OUT OF SYNCH DUMP: ************************************************* MAP *********************************\n\n",
                );
                0
            }
            O::MpDumpTileTitle => {
                let s = format!("Tile X({}), Y({})\n", a[0] as c_long, a[1] as c_long);
                fwrite_bytes(p, s.as_bytes());
                0
            }
            O::MpDumpNewLine => {
                fwrite_bytes(p, b"\n");
                0
            }
            O::MpTerrainTextureSet => {
                let t = db_media::terrain_get(a[0] as c_long);
                (*(t as *const EeGameTerrain)).members.mTextureSetID as c_ulong as i64
            }
            O::MpTerrainTextureSetOf => (*(p as *const EeGameTerrain)).members.mTextureSetID as c_ulong as i64,
            O::MpTerrainAttach => {
                db_media::ee_gamecpp_db_terrain_attach(p as *mut c_void, a[0] as usize as *mut c_void);
                0
            }
            O::MpTerrainSetTextureSet => {
                (*(p as *mut EeGameTerrain)).members.mTextureSetID = a[0] as c_ulong as c_long;
                0
            }
            O::MpTileVecData => {
                let ptrs = p as *const *const c_long;
                let (begin, end) = (*ptrs, *ptrs.add(1));
                if begin.is_null() || end <= begin {
                    0
                } else {
                    begin as usize as i64
                }
            }
            O::MpTileVecSize => {
                let ptrs = p as *const *const [c_long; 2];
                let (begin, end) = (*ptrs, *ptrs.add(1));
                if begin.is_null() || end <= begin {
                    0
                } else {
                    end.offset_from(begin) as i64
                }
            }
            O::MpOrthographic => gobj::pref().mB5D6 as i64,
            O::MpDenormalizePerspective => {
                let vp = &*super::rast::game_viewport();
                let pt = *(a[0] as usize as *const Ge3DPoint);
                *(a[1] as usize as *mut Ge3DPoint) = vp.denormalize_perspective_point(pt, f[0]);
                0
            }
            O::MpDenormalizeOrthographic => {
                let vp = &*super::rast::game_viewport();
                let pt = *(a[0] as usize as *const Ge3DPoint);
                *(a[1] as usize as *mut Ge3DPoint) = vp.denormalize_orthographic_point(pt);
                0
            }
            O::MpLineDefine => {
                let line = &mut *(a[0] as usize as *mut Ge3DLine);
                let p0 = *(a[1] as usize as *const Ge3DPoint);
                let p1 = *(a[2] as usize as *const Ge3DPoint);
                *line = Ge3DLine { start: p0, direction: GeVector::new(p1.x - p0.x, p1.y - p0.y, p1.z - p0.z) };
                0
            }
            O::MpLineSolveForZ => {
                let line = &*(a[0] as usize as *const Ge3DLine);
                match line.solve_for_z_point(f[0]) {
                    Some((t, pt)) => {
                        *(a[1] as usize as *mut f32) = t;
                        *(a[2] as usize as *mut Ge3DPoint) = pt;
                        1
                    }
                    None => 0,
                }
            }
            O::MmUnitLock => {
                ee_dx7sf_lock(ge::sf(mm_fields(p).mUnitSurface as usize));
                0
            }
            O::MmUnitUnlock => {
                ee_dx7sf_unlock(ge::sf(mm_fields(p).mUnitSurface as usize));
                0
            }
            O::MmUnitMemory => ee_dx7sf_memory(ge::sf(mm_fields(p).mUnitSurface as usize)) as usize as i64,
            O::MmUnitBytesPerRow => ee_dx7sf_bytes_per_row(ge::sf(mm_fields(p).mUnitSurface as usize)) as i64,
            O::MmUnitCopyToWorld => {
                let rect = a[0] as usize as *const f32;
                let dst = tex_surface(mm_fields(p).mWorldTexture.cast());
                ee_dx7sf_copy_to(ge::sf(mm_fields(p).mUnitSurface as usize), dst as *mut c_void, rect, rect, false);
                0
            }
            O::MmUnitClear => {
                ee_dx7sf_clear(
                    ge::sf(mm_fields(p).mUnitSurface as usize),
                    core::ptr::null(),
                    a[0] as usize as *const f32,
                    1.0,
                );
                0
            }
            O::MmTerrainLock => {
                let sf = tex_surface(mm_fields(p).mTerrainTexture.cast());
                ee_dx7sf_lock(ge::sf(sf));
                0
            }
            O::MmTerrainUnlock => {
                let sf = tex_surface(mm_fields(p).mTerrainTexture.cast());
                ee_dx7sf_unlock(ge::sf(sf));
                0
            }
            O::MmTerrainMemory => {
                let sf = tex_surface(mm_fields(p).mTerrainTexture.cast());
                ee_dx7sf_memory(ge::sf(sf)) as usize as i64
            }
            O::MmTerrainBytesPerRow => {
                let sf = tex_surface(mm_fields(p).mTerrainTexture.cast());
                ee_dx7sf_bytes_per_row(ge::sf(sf)) as i64
            }
            O::MmPackShade => pack_a4r4g4b4((*ee_sim::units::player_objects::objects_of(p as u64)).mShadeColor),
            O::MmPackPlayerColor => pack_a4r4g4b4((*ee_sim::units::player_objects::objects_of(p as u64)).mColor),
            O::MmTileDoppCount => super::map::tile_doppelgangers(p).len() as i64,
            O::MmTileDopp => super::map::tile_doppelgangers(p)[a[0] as usize] as i64,
            O::MmTerrainColor => {
                *(a[1] as usize as *mut GeColor) = db_media::terrain_color(a[0] as c_long);
                0
            }
            O::TlImageSetTile => {
                (*(p as *mut ee_sim::units::obj_fields::EeUnitsDopFields)).mTile = a[0] as usize as *mut _;
                0
            }
            O::TlDumpImage => {
                let s = format!("Doppelganger {} has unit id of {}\n", a[0] as c_ulong, a[1] as c_ulong);
                fwrite_bytes(p, s.as_bytes());
                0
            }
            O::TlWriteUlong => {
                let v = a[0] as c_ulong;
                let mut written: c_ulong = 0;
                cppfile::file_write(
                    p as *mut c_void,
                    (&v as *const c_ulong).cast(),
                    core::mem::size_of::<c_ulong>() as c_ulong,
                    &mut written,
                ) as i64
            }

            // ---- Empire Earth.cpp (EECommandLineOp)
            O::EntrySetPlayerName => {
                ee_uwstring_assign_text(wide_global_rec(gobj::gPlayerName.0.cast()), a[0] as usize as *const c_char);
                0
            }
            O::EntrySetHostGameName => {
                let host = (addr_of!(gobj::gGamePreferences) as usize + gobj::SET_HOST_GAME_NAME) as P;
                ee_uwstring_assign_text(wstr::state(host), a[0] as usize as *const c_char);
                0
            }
            O::EntryPushMainMenu => {
                let mgr = (*addr_of!(g::gUIManager)).cast();
                let form = ee_ui::direct::form_by_id(mgr, crate::screens::ui_ids::EEFormID::kFormMainMenu as c_ulong);
                ee_ui::direct::manager_call(mgr, ee_ui::managerobj::EeUiManagerCall::Push, form as isize, 0, 0);
                0
            }
            O::EntryPostAction => {
                crate::screens::es_direct::post_action(p);
                0
            }
            O::EntryOpenSavedGame => {
                let mut full = b"Saved Games\\".to_vec();
                full.extend_from_slice(cbytes(a[0]));
                let name = TempUStr::from_bytes(&full);
                let path = path_of(*addr_of!(g::gDataPath) as usize);
                path_obj::ee_fs_path_find_file(
                    path,
                    &name.0,
                    a[1] as usize as *mut *mut EeFsSpec,
                    core::ptr::null_mut(),
                ) as i64
            }
            O::EntryOptionsWriteLock => {
                let lock = rec::g_world() + layout().world_lobby_options as usize + gobj::OPT_LOCK;
                ee_base::ts::ee_ts_lock_write((*(lock as *const *const c_void)).cast());
                0
            }
            O::EntryOptionsWriteUnlock => {
                let lock = rec::g_world() + layout().world_lobby_options as usize + gobj::OPT_LOCK;
                ee_base::ts::ee_ts_lock_write_unlock((*(lock as *const *const c_void)).cast());
                0
            }
            O::EntryOptionsMapTypeOf => {
                let spec = &*(p as *const EeFsSpec);
                let map_type = rec::g_world() + layout().world_lobby_options as usize + gobj::OPT_MAP_TYPE;
                wstr::assign(map_type, spec.file.bytes());
                0
            }
            O::UsgSetDirectory => {
                let spec = p as *mut EeFsSpec;
                let mut dir = (*startup(true)).bytes().to_vec();
                dir.extend_from_slice(cbytes(a[0]));
                dir.push(0);
                ee_ustring_assign_text((*spec).directory.us(), dir.as_ptr().cast());
                0
            }
            O::UsgDelete => {
                cppfile::file_delete(p as *mut c_void);
                0
            }
            O::UsgCreate => {
                cppfile::file_create(p as *mut c_void);
                0
            }
            O::UsgFOpenWrite => cppfile::ee_fs_file_fopen(p as *mut EeFsSpec, c"w".as_ptr()) as i64,
            O::UsgPuts => {
                let fp = (*(p as *const EeFsSpec)).stream;
                if !fp.is_null() {
                    libc::fputs(a[0] as usize as *const c_char, fp.cast());
                }
                0
            }
            O::UsgFlush => {
                let fp = (*(p as *const EeFsSpec)).stream;
                if !fp.is_null() {
                    libc::fflush(fp.cast());
                }
                0
            }
            O::UsgFirstFile => cppfile::ee_fs_file_first_file(
                p as *mut EeFsSpec,
                a[0] as usize as *const c_char,
                a[1] as usize as *mut EeFsSpec,
                startup(false),
                startup(true),
            ) as i64,
            O::UsgFileName => ee_ustring_text((*(p as *const EeFsSpec)).file.rec) as usize as i64,

            // ---- Empire Earth.cpp (EEGameStateOp)
            O::OptPlayer => gobj::opt_slot(p, a[0] as u32) as i64,
            O::OptMapType => (p + gobj::OPT_MAP_TYPE) as i64,
            O::OptCampaignNameLength => ee_uwstring_length(wstr::state(p + gobj::OPT_CAMPAIGN_NAME)) as i64,
            O::OptCopyCampaignName => {
                ee_uwstring_assign(
                    wstr::state(p + gobj::OPT_CAMPAIGN_NAME),
                    wstr::state(a[0] as usize + gobj::OPT_CAMPAIGN_NAME),
                );
                0
            }
            O::OptCopyScenarioName => {
                ee_uwstring_assign(
                    wstr::state(p + gobj::OPT_SCENARIO_NAME),
                    wstr::state(a[0] as usize + gobj::OPT_SCENARIO_NAME),
                );
                0
            }
            O::OptSetMapName => {
                ee_uwstring_assign(wstr::state(p + gobj::OPT_MAP_NAME), wstr::state(a[0] as usize));
                0
            }
            O::ResString => wstr::resource(p, a[0] as c_long as i64),
            O::ResStringVerify => {
                let r = wstr::resource(p, a[0] as c_long as i64);
                if r != 0 {
                    ee_base::error::ee_error_verify(
                        c"Empire Earth.cpp".as_ptr(),
                        a[1] as c_long as c_ulong,
                        c"GetString == keseOK".as_ptr(),
                    );
                }
                0
            }
            O::StrFormatFileError => {
                let head = wstr::bytes(p);
                let tail = wstr::bytes(a[0] as usize);
                let mut out = head;
                out.extend_from_slice(b"\n\"");
                out.extend_from_slice(&tail);
                out.push(b'"');
                wstr::assign(p, &out);
                0
            }
            O::StrAssignEmpty => {
                ee_uwstring_assign_text(wstr::state(p), c"".as_ptr());
                0
            }
            O::ArchiveNew => fs_direct::archive_new() as i64,
            O::ArchiveDelete => {
                fs_direct::archive_delete(p);
                0
            }
            O::ArchiveSet => {
                fs_direct::archive_set(p, a[0] as usize);
                0
            }
            O::DataPathAddArchive => {
                fs_direct::data_add_archive(p);
                0
            }
            O::DataPathFindFile => {
                let text = ee_uwstring_text(wstr::state(a[0] as usize));
                let name = TempUStr::from_cstr(text);
                let path = path_of(*addr_of!(g::gDataPath) as usize);
                path_obj::ee_fs_path_find_file(
                    path,
                    &name.0,
                    a[1] as usize as *mut *mut EeFsSpec,
                    core::ptr::null_mut(),
                ) as i64
            }
            O::FileSpecSetVolumeStartup => {
                fs_direct::set_volume_startup(p as *mut EeFsSpec);
                0
            }
            O::FileSpecSetStartupData => {
                let tail: &[u8] = if a[0] != 0 { b"data\\Saved Games\\" } else { b"data\\Scenarios\\" };
                fs_direct::set_directory_startup(p as *mut EeFsSpec, tail);
                0
            }
            O::FileSpecSetFileW => {
                let text = ee_uwstring_text(wstr::state(a[0] as usize));
                ee_ustring_assign_text((*(p as *mut EeFsSpec)).file.us(), text);
                0
            }
            O::CampaignFileName => {
                let mut full = b"Campaigns\\".to_vec();
                full.extend_from_slice(&wstr::bytes(a[0] as usize + gobj::OPT_CAMPAIGN_NAME));
                full.extend_from_slice(ustring_global_bytes(addr_of!(gobj::gCampaignExtension).cast()));
                wstr::assign(p, &full);
                0
            }
            O::CampaignLoad => {
                let file = ee_uwstring_text(wstr::state(a[0] as usize));
                sys::ee_campaign_load(p as *mut c_void, file, a[1] as usize as *mut c_void, false) as i64
            }
            O::ValidateSaveGameFile => {
                sys::ee_gamecpp_ps_validate(p as *mut c_void, a[0] as usize as *mut c_void) as i64
            }
            O::PlSetNameFromSlot => {
                let dst = &(*ee_sim::units::player_objects::names_of(p as u64)).mName;
                let name_off = gobj::opt_slot_name(0, 0) - gobj::opt_slot(0, 0);
                let src = wstr::state(a[0] as usize + name_off);
                ee_uwstring_assign(dst.rec, src);
                0
            }
            O::PlSetCivilizationPoints => {
                let civ = crate::civilization::fields(ee_sim::units::player_objects::civilization_of(p as u64) as P);
                civ.mMaxPoints = a[0] as c_ulong;
                civ.mAvailablePoints = a[0] as c_ulong;
                0
            }
            O::LobbyMapTypeScenDefault => {
                let mut full = b"ScenDefault".to_vec();
                full.extend_from_slice(ustring_global_bytes(addr_of!(gobj::gScenarioExtension).cast()));
                let map_type = rec::g_world() + layout().world_lobby_options as usize + gobj::OPT_MAP_TYPE;
                wstr::assign(map_type, &full);
                0
            }

            // ---- Empire Earth.cpp (ee_gamecpp)
            O::WCampaignNameLength => {
                ee_uwstring_length(wstr::state(p + layout().world_game_options as usize + gobj::OPT_CAMPAIGN_NAME))
                    as i64
            }
            O::LobbyCampaignNameLength => ee_uwstring_length(wstr::state(
                rec::g_world() + layout().world_lobby_options as usize + gobj::OPT_CAMPAIGN_NAME,
            )) as i64,
            O::StPlayerIsLocalName => {
                let pl_name = ee_uwstring_text((*ee_sim::units::player_objects::names_of(p as u64)).mName.rec);
                let other = if a[0] != 0 {
                    ee_uwstring_text(wide_global_rec(gobj::gWonPlayerName.0.cast()))
                } else {
                    ee_uwstring_text(wide_global_rec(gobj::gPlayerName.0.cast()))
                };
                (ee_base::plat_core::string::PlatMbsICmp(pl_name.cast(), other.cast()) == 0) as i64
            }
            O::ReportGameLoaded => {
                let checksum = p + gobj::STATE_CHECKSUM;
                sys::ee_gamecpp_report_load_failure(c"Game loaded.".as_ptr(), false, checksum as *const c_void);
                0
            }
            O::PlEffectMedia => {
                let eff = ee_render::gfx::geffect_table::ee_gfx_geffect_get(a[0] as c_ulong) as usize;
                if eff == 0 {
                    0
                } else {
                    (eff + layout().graphic_effect_fields as usize - core::mem::size_of::<usize>()) as i64
                }
            }
            O::PlClassName => {
                let cls = rec::uc_at(a[0] as usize);
                let name_off = layout().class_links as usize
                    + core::mem::size_of::<ee_sim::world::unit_class_fields::EeUnitsUnitClassLinks>()
                    + core::mem::size_of::<usize>();
                ee_ustring_text((*((cls + name_off) as *const EeUStringObj)).rec) as usize as i64
            }
            O::PlCivSetName => {
                let civ = crate::civilization::fields(ee_sim::units::player_objects::civilization_of(p as u64) as P);
                ee_uwstring_assign(civ.mName.ws(), wstr::state(a[0] as usize));
                civ.mUnchanged = false;
                0
            }
            O::HumanGetName => {
                let src = (*ee_sim::units::player_objects::names_of(p as u64)).mHumanName.rec;
                ee_uwstring_assign(wstr::state(a[0] as usize), src);
                0
            }
            O::HumanSetName => {
                let dst = (*ee_sim::units::player_objects::names_of(p as u64)).mHumanName.rec;
                ee_uwstring_assign(dst, wstr::state(a[0] as usize));
                0
            }
            O::UiEditorForm => crate::screens::ui_objects::editor_form() as usize as i64,
            O::StrNew => {
                Box::into_raw(Box::new(EeUWideStringObj { rec: ee_base::ustring::ee_uwstring_new() })) as usize as i64
            }
            O::StrFree => {
                let obj = Box::from_raw(p as *mut EeUWideStringObj);
                ee_base::ustring::ee_uwstring_delete(obj.rec);
                0
            }
            O::StrComputerName => {
                wstr::resource(p, ee_base::string_ids::IDS_COMPUTER as i64);
                0
            }
            O::GfxEffectLoad => {
                let eff = ee_render::gfx::geffect_table::ee_gfx_geffect_get(a[0] as c_long as c_ulong) as usize;
                if eff != 0 {
                    crate::preload_media::effect_load(eff, a[1] != 0);
                }
                0
            }
            O::GfxEffectUnload => {
                let eff = ee_render::gfx::geffect_table::ee_gfx_geffect_get(a[0] as c_long as c_ulong) as usize;
                if eff != 0 {
                    crate::preload_media::effect_unload(eff);
                }
                0
            }
            O::SoundObjectLoad => {
                let s = crate::preload_media::sound_get(a[0] as c_long as c_ulong);
                if s != 0 {
                    crate::preload_media::ee_media_load(s as *mut c_void, true);
                }
                0
            }
            O::SoundObjectUnload => {
                let s = crate::preload_media::sound_get(a[0] as c_long as c_ulong);
                if s != 0 {
                    crate::preload_media::ee_media_load(s as *mut c_void, false);
                }
                0
            }
            O::DumpBlankLines => {
                let fp = (*(p as *const EeFsSpec)).stream;
                if !fp.is_null() {
                    fwrite_bytes(fp as usize, b"\n\n");
                }
                0
            }
            O::DumpLeakTitle => {
                let fp = (*(p as *const EeFsSpec)).stream;
                if !fp.is_null() {
                    fwrite_bytes(fp as usize, b"REFERENCE COUNTED MEMORY LEAKS\n\n");
                }
                0
            }

            // ---- Empire Earth.cpp (EEStartupOp)
            O::WindowHide => {
                sys::PlatWindowShow(ee_ge_win_os(game_window_rust()), 0);
                0
            }
            O::MessageShowError => {
                let text = ee_uwstring_text(wstr::state(p));
                let title = ee_uwstring_text(wstr::state(a[0] as usize));
                // PLAT_MESSAGE_ERROR (1) | PLAT_MESSAGE_SYSTEM_MODAL (4) | PLAT_MESSAGE_FOREGROUND (8)
                sys::PlatMessageShow(text, title, 1 | 4 | 8);
                0
            }
            O::PrefFullScreen => gobj::pref().mFullScreen as i64,
            O::WindowResize => {
                ee_ge_win_resize(game_window_rust(), a[0] as c_ulong, a[1] as c_ulong);
                0
            }
            O::WindowHeight => ee_ge_win_size(game_window_rust(), true) as i64,
            O::WindowRaise => {
                sys::PlatWindowRaise(ee_ge_win_os(game_window_rust()));
                0
            }
            O::WindowSetFixedSize => {
                sys::PlatWindowSetFixedSize(ee_ge_win_os(game_window_rust()), 1);
                0
            }
            O::WindowTextInputStart => {
                sys::PlatTextInputStart(ee_ge_win_os(game_window_rust()), 0, 0, 0, 0);
                0
            }
            O::DisplayLogicalSize => sys::PlatWindowGetDisplayLogicalSize(
                core::ptr::null_mut(),
                a[0] as usize as *mut i32,
                a[1] as usize as *mut i32,
            ) as i64,
            O::GameSizeFromPreferences => {
                let pr = (gobj::pref() as *const crate::app::settings::EeAppSettingsFields)
                    as *mut crate::app::settings::EeAppSettingsFields;
                sys::gx_game_size(
                    (*pr).mUIScale as c_ulong,
                    !(*pr).mFullScreen,
                    core::ptr::addr_of_mut!((*pr).mGameWindowWidth),
                    core::ptr::addr_of_mut!((*pr).mGameWindowHeight),
                );
                0
            }
            O::RectRoundToNearest => {
                let r = &mut *(a[0] as usize as *mut ee_base::math::types::GeRectangle);
                r.left = r.left.round_ties_even();
                r.top = r.top.round_ties_even();
                r.right = r.right.round_ties_even();
                r.bottom = r.bottom.round_ties_even();
                0
            }
            O::ScreenModeCount => ee_dx7sc_mode_count(screen_dx7_at(a[0] as c_ulong)) as i64,
            O::ScreenSetMode => {
                ee_dx7sc_set_mode(screen_dx7_at(a[0] as c_ulong), a[1] as c_ulong);
                0
            }
            O::ScreenCurrentModeIndex => {
                ee_dx7sc_current_mode_index(screen_dx7_at(gobj::pref().mScreenID as c_ulong)) as i64
            }
            O::Screen32BitDevice => ee_dx7sc_flag(screen_dx7_at(gobj::pref().mScreenID as c_ulong), 5) as i64,
            O::Screen32BitTexture => ee_dx7sc_flag(screen_dx7_at(gobj::pref().mScreenID as c_ulong), 6) as i64,
            O::DebugVideoModeActive => {
                debug_out_bytes(b"!::EESetVideoMode: Requested video mode is already active.\n");
                0
            }
            O::DebugVideoModeChanged => {
                let m = &*(a[0] as usize as *const super::utilities::EeGamecppVideoMode);
                let s = format!(
                    "!::EESetVideoMode: Video mode changed to {}x{}x{} at {}Hz.\n",
                    m.width, m.height, m.bit_count, m.refresh_rate
                );
                debug_out_bytes(s.as_bytes());
                0
            }
            O::UStrNew => {
                Box::into_raw(Box::new(EeUStringObj { rec: ee_base::ustring::ee_ustring_new() })) as usize as i64
            }
            O::UStrFree => {
                let obj = Box::from_raw(p as *mut EeUStringObj);
                ee_base::ustring::ee_ustring_delete(obj.rec);
                0
            }
            O::UStrFromW => {
                ee_ustring_assign_text(wstr::narrow::state(p), ee_uwstring_text(wstr::state(a[0] as usize)));
                0
            }
            O::FsPathAddArchive => {
                path_obj::ee_fs_path_add_archive(path_of(p), a[0] as usize as *const EeFsArchiveObj, true);
                0
            }
            O::FsPathAddDirectory => {
                fs_direct::path_add_directory(p, a[0] as usize);
                0
            }
            O::FileSpecSetArchiveName => {
                let mut name = b"data".to_vec();
                name.extend_from_slice(ustring_global_bytes(addr_of!(gobj::gU530B88).cast()));
                name.push(0);
                ee_ustring_assign_text((*(p as *mut EeFsSpec)).file.us(), name.as_ptr().cast());
                0
            }
            O::FileSpecSetCivilizationDir => {
                fs_direct::set_directory_startup(p as *mut EeFsSpec, b"Users\\default\\Civilizations\\");
                0
            }
            O::FileSpecSetUserCivilizationsDir => {
                let mut tail = b"Users\\default\\".to_vec();
                tail.extend_from_slice(&wstr::bytes(a[0] as usize));
                tail.push(b'\\');
                fs_direct::set_directory_startup(p as *mut EeFsSpec, &tail);
                0
            }
            O::FileSpecIsDirectory => ee_base::fs::spec::ee_fs_spec_is_directory(p as *mut EeFsSpec) as i64,
            O::FileSpecCreateDirectory => {
                ee_base::fs::spec::ee_fs_spec_create_directory(p as *mut EeFsSpec);
                0
            }
            O::DataArchivePresent => {
                let mut path = (*startup(false)).bytes().to_vec();
                path.extend_from_slice((*startup(true)).bytes());
                path.extend_from_slice(b"data\\data");
                path.extend_from_slice(ustring_global_bytes(addr_of!(gobj::gU530B88).cast()));
                path.push(0);
                (sys::PlatPathGetAttributes(path.as_ptr().cast()) != u32::MAX) as i64
            }
            O::SetDataPath => {
                *core::ptr::addr_of_mut!(g::gDataPath) = p as *mut c_void;
                0
            }
            O::SetCivPath => {
                *core::ptr::addr_of_mut!(g::gCivilizationDataPath) = p as *mut c_void;
                0
            }
            O::StrFormatMusicFolder => {
                let mut path = (*startup(false)).bytes().to_vec();
                path.extend_from_slice((*startup(true)).bytes());
                path.extend_from_slice(b"Data\\Music\\");
                wstr::assign(p, &path);
                0
            }
            O::UStrHasSoundExtension => {
                let b = wstr::narrow::bytes(p);
                let ok = b.len() > 4
                    && (b[b.len() - 4..].eq_ignore_ascii_case(b".wav")
                        || b[b.len() - 4..].eq_ignore_ascii_case(b".mp3"));
                ok as i64
            }
            O::UStrWithExtension => {
                let mut b = wstr::narrow::bytes(a[0] as usize);
                b.extend_from_slice(if a[1] != 0 { b".mp3" } else { b".wav" });
                wstr::narrow::assign(p, &b);
                0
            }
            O::DbLoadGfxEffects => crate::preload_media::ee_preload_load_effects(p as *mut c_void) as i64,
            O::DbLoadTechTree => {
                sys::ee_gamecpp_tech_load_file(addr_of!(gobj::gTechTree) as *mut c_void, p as *mut c_void) as i64
            }
            O::DbLoadPremadeCivs => sys::ee_screens_civm_load(p, 1) as i64,
            O::EntrySpecFirstFile => {
                let pat = ee_ustring_text(wstr::narrow::state(a[0] as usize));
                cppfile::ee_fs_file_first_file(
                    p as *mut EeFsSpec,
                    pat,
                    a[1] as usize as *mut EeFsSpec,
                    startup(false),
                    startup(true),
                ) as i64
            }
            O::EntrySpecNextFile => {
                cppfile::ee_fs_file_next_file(p as *mut EeFsSpec, a[0] as usize as *mut EeFsSpec) as i64
            }
            O::EntrySpecFileIsNot => {
                let f = ee_ustring_text((*(p as *const EeFsSpec)).file.rec);
                (ee_base::plat_core::string::PlatStrICmp(f, a[0] as usize as *const c_char) != 0) as i64
            }
            O::EntrySpecFullPath => {
                let s = &*(p as *const EeFsSpec);
                let mut full = s.volume.bytes().to_vec();
                full.extend_from_slice(s.directory.bytes());
                full.extend_from_slice(s.file.bytes());
                wstr::narrow::assign(a[0] as usize, &full);
                0
            }
            O::EntryUStrData => ee_ustring_text(wstr::narrow::state(p)) as usize as i64,
            O::EntryUStrSet => {
                ee_ustring_assign_text(wstr::narrow::state(p), a[0] as usize as *const c_char);
                0
            }
            O::EntryStrData => ee_uwstring_text(wstr::state(p)) as usize as i64,
            O::EntryVersionTrim => {
                let rec = *addr_of!(gobj::gGameVersion).cast::<*mut EeUWideString>();
                let ptr = ee_uwstring_text(rec);
                if !ptr.is_null() {
                    let b = CStr::from_ptr(ptr).to_bytes();
                    let pos = b.iter().position(|&c| c == b'v').unwrap_or(b.len());
                    let trimmed = if pos < b.len() { &b[pos..] } else { b"" };
                    let mut z = trimmed.to_vec();
                    z.push(0);
                    ee_uwstring_assign_text(rec, z.as_ptr().cast());
                }
                0
            }
            O::EntryVersionAppend => {
                ee_base::ustring::ee_uwstring_append(
                    *addr_of!(gobj::gGameVersion).cast::<*mut EeUWideString>(),
                    a[0] as usize as *const c_char,
                );
                0
            }
            O::C12GameWindowSize => {
                let w = *addr_of!(g::gGameWindow);
                if w.is_null() {
                    0
                } else {
                    ee_ge_win_size(cppobj::plain(w as usize), a[0] != 0) as i64
                }
            }
            O::RunUserInterface => sys::ee_screens_ui_run(*addr_of!(g::gUserInterface)) as i64,

            // ---- Empire Earth.cpp (EECore10OpD)
            O::DuCameraInverseApply => {
                let inv = (*super::rast::game_viewport()).camera_inverse;
                let pt = *(p as *const Ge3DPoint);
                *(a[0] as usize as *mut Ge3DPoint) = inv.apply_point(pt);
                0
            }
            O::DuCameraNormalize => {
                let vp = &*super::rast::game_viewport();
                let pt = *(a[0] as usize as *const Ge3DPoint);
                let (out, depth) = vp.normalize_camera_point(pt, !gobj::pref().mB5D6);
                *(a[1] as usize as *mut Ge3DPoint) = out;
                *(a[2] as usize as *mut f32) = depth;
                0
            }
            O::DuIsClient => (crate::gamecpp::net::global().is_client()) as i64,
            O::DuServerState => {
                crate::gamecpp::net::global().sv_get(ee_net::net::ffi_server::EeNetSvGet::GameState) as i64
            }

            O::MusicObjectsClear => {
                crate::preload_media::clear_songs();
                0
            }
            O::TileSetUnitListPool => {
                crate::rts::tile::set_unit_list_pool_size(a[0] as c_ulong, a[1] as c_ulong);
                0
            }
            O::TileReleaseUnitListPool => {
                crate::rts::tile::release_unit_list_pool();
                0
            }
            O::TerrainTypesUnload => {
                ee_data::tables::ee_data_list_clear(ee_data::tables::EeDataList::TerrainTypes);
                0
            }
            O::WorldTableClear => {
                ee_data::tables::ee_data_world_clear();
                0
            }
            O::MmUiUpdate => {
                #[cfg(not(test))]
                crate::screens::mini_map_calls::ffi::ee_screens_mm_update(p);
                0
            }
            O::MmPackDark => {
                let mut c = [0.0f32; 3];
                ee_data::tables::ee_data_player_color(a[0] as c_ulong as usize, 2, c.as_mut_ptr());
                ee_ge_pack_color_float(2, c[0], c[1], c[2], 1.0) as i64
            }
            O::MmPackColor2 => {
                let mut c = [0.0f32; 3];
                ee_data::tables::ee_data_player_color(a[0] as c_ulong as usize, 1, c.as_mut_ptr());
                ee_ge_pack_color_float(2, c[0], c[1], c[2], 1.0) as i64
            }
            O::MpTypeCount => ee_data::tables::ee_data_list_count(ee_data::tables::EeDataList::TerrainTypes) as i64,
            O::MpTypeGet => {
                ee_data::tables::ee_data_list_get(ee_data::tables::EeDataList::TerrainTypes, a[0] as c_ulong as usize)
                    as usize as i64
            }
            O::MpTypeColorSet => {
                let t = ee_data::tables::ee_data_list_get(
                    ee_data::tables::EeDataList::TerrainTypes,
                    a[0] as c_long as c_ulong as usize,
                ) as *const ee_data::tables::EeDataTerrainTypeFields;
                (*t).mColorSetID as i64
            }
            O::MpColorAt => {
                let colors = ee_data::db_tables::terrain_colors();
                let entry = colors.at(a[0] as c_ulong as usize) as *const db_media::EeGameTerrainColor;
                *(a[1] as usize as *mut ee_base::records::GeColor) = (*entry).mColor;
                0
            }
            O::DkModelCenter => {
                let model = *((p + ee_render::gfx::effect_reads::layout().complex_scale as usize
                    - core::mem::size_of::<usize>()) as *const usize);
                let m = ee_render::ge::cppobj::counted::<ee_render::ge::modobj::EeGeModel>(model);
                let center = ee_render::ge::modobj::ee_ge_mod_ptr(m, ee_render::ge::modobj::EeGeModPtr::Center)
                    as *const ee_base::math::types::Ge3DPoint;
                *(a[0] as usize as *mut ee_base::math::types::Ge3DPoint) = *center;
                0
            }
            O::OptAssign => {
                super::options::ee_gamecpp_options_assign(p as *mut c_void, a[0] as usize as *const c_void);
                0
            }
            O::UiSetLoadingText => {
                crate::screens::ui_objects::ui_set_loading_text(a[0] as c_long);
                0
            }
            O::WOptionsPlayerColorFix => {
                let pl = rec::g_player(a[0] as usize);
                let color = (*ee_sim::units::player_objects::objects_of(pl as u64)).mColor;
                let idx = ee_data::tables::ee_data_player_color_find(color.red, color.green, color.blue) as c_ulong;
                let opts = p + layout().world_game_options as usize;
                let slot =
                    gobj::opt_slot(opts, (a[0] - 1) as u32) as *mut crate::app::game_options::EeAppOptionsPlayerFields;
                (*slot).mColor = idx;
                0
            }
            O::PlAddPendingUnits => {
                let lists = (*ee_sim::units::player_objects::objects_of(p as u64)).mGroupLists;
                crate::rts::units::ffi::ee_rts_eeplayer_add_pending_units(
                    p as *mut c_void,
                    lists as *mut c_void,
                    a[0] != 0,
                    a[1] != 0,
                );
                0
            }
            O::PlLoadButtons => {
                ee_sim::units::host_fwd::player_class_media(
                    p as u64,
                    a[0] as c_long,
                    ee_sim::units::upgrade_media::EE_UNITS_UPGRADE_MEDIA_LOAD_BUTTONS,
                );
                0
            }
            O::PlUnloadClassMedia => {
                ee_sim::units::host_fwd::player_class_media(
                    p as u64,
                    a[0] as c_long,
                    ee_sim::units::upgrade_media::EE_UNITS_UPGRADE_MEDIA_UNLOAD,
                );
                0
            }
            O::PlUnloadClassButtons => {
                ee_sim::units::host_fwd::player_class_media(
                    p as u64,
                    a[0] as c_long,
                    ee_sim::units::upgrade_media::EE_UNITS_UPGRADE_MEDIA_UNLOAD_BUTTONS,
                );
                0
            }
            O::PlColorIsPlayerColor => {
                let mut c = [0.0f32; 3];
                ee_data::tables::ee_data_player_color(a[0] as c_ulong as usize, 0, c.as_mut_ptr());
                let pl_c = (*ee_sim::units::player_objects::objects_of(p as u64)).mColor;
                i64::from(c[0] == pl_c.red && c[1] == pl_c.green && c[2] == pl_c.blue)
            }
            O::PlSetPlayerColor => {
                let mut c = [0.0f32; 3];
                ee_data::tables::ee_data_player_color(a[0] as c_ulong as usize, 0, c.as_mut_ptr());
                let po = ee_sim::units::player_objects::objects_of(p as u64);
                ee_sim::units::player_rest::ee_units_player_set_color(
                    core::ptr::addr_of_mut!((*po).mColor).cast(),
                    core::ptr::addr_of_mut!((*po).mShadeColor).cast(),
                    &c,
                );
                0
            }
            O::WsStatsSet => {
                super::msg_direct::statistics_record(rec::g_player(a[0] as usize), 0, a[1] as c_long, a[2] as c_long);
                0
            }
            O::ModelsRemoveAll => {
                let mm = *(*addr_of!(g::gModelManager) as *const *mut ee_render::ge::manobj::EeGeModelManager);
                ee_render::ge::manobj::ee_ge_modman_remove_all(mm);
                0
            }
            O::TexturesRemoveAll => {
                let tm = *(*addr_of!(g::gTextureManager) as *const *mut ee_render::ge::texobj::EeGeTextureManager);
                ee_render::ge::texobj::ee_ge_texman_remove_all(tm);
                0
            }
            O::TexturesRefreshAll => {
                let tm = *(*addr_of!(g::gTextureManager) as *const *mut ee_render::ge::texobj::EeGeTextureManager);
                ee_render::ge::texobj::ee_ge_texman_refresh_all(tm) as i64
            }
            O::ConductorSetChannelGroups => {
                let mixer = *addr_of!(g::gConductor) as *mut ee_audio::sound::mixerobj::EeSoundMixer;
                let c = ee_audio::sound::mixerobj::ee_sound_mixer_conductor(mixer);
                ee_audio::sound::conductorobj::ee_sound_conductor_set_channel_group_count(c, a[0] as c_ulong as u32)
                    as i64
            }
            O::ConductorSetState => {
                let mixer = *addr_of!(g::gConductor) as *mut ee_audio::sound::mixerobj::EeSoundMixer;
                let c = ee_audio::sound::mixerobj::ee_sound_mixer_conductor(mixer);
                ee_audio::sound::conductorobj::ee_sound_conductor_set_state(c, a[0] as c_long as u32) as i64
            }
            O::ConductorSetReverb => {
                let mixer = *addr_of!(g::gConductor) as *mut ee_audio::sound::mixerobj::EeSoundMixer;
                let c = ee_audio::sound::mixerobj::ee_sound_mixer_conductor(mixer);
                ee_audio::sound::conductorobj::ee_sound_conductor_set_reverb(c, a[0] as c_long as u32);
                0
            }
            O::ConductorSetVolumePref => {
                let mixer = *addr_of!(g::gConductor) as *mut ee_audio::sound::mixerobj::EeSoundMixer;
                let c = ee_audio::sound::mixerobj::ee_sound_mixer_conductor(mixer);
                ee_audio::sound::conductorobj::ee_sound_conductor_set_volume(c, gobj::pref().mMusicVolume);
                0
            }
            O::ConductorSetIntensity0 => {
                let mixer = *addr_of!(g::gConductor) as *mut ee_audio::sound::mixerobj::EeSoundMixer;
                let c = ee_audio::sound::mixerobj::ee_sound_mixer_conductor(mixer);
                ee_audio::sound::conductorobj::ee_sound_conductor_set_intensity(c, 0, false);
                0
            }
            O::ConductorSetMusicFolder => {
                let mixer = *addr_of!(g::gConductor) as *mut ee_audio::sound::mixerobj::EeSoundMixer;
                let c = ee_audio::sound::mixerobj::ee_sound_mixer_conductor(mixer);
                let text = ee_base::ustring::ee_uwstring_text(super::wstr::state(p));
                ee_audio::sound::conductorobj::ee_sound_conductor_set_music_folder(c, text) as i64
            }
            O::RunFsInitialize => {
                let mut empty = ee_base::fs::spec::EeFsString::blank();
                ee_base::fs::spec::ee_fs_initialize(
                    &empty,
                    ee_base::ustring::ee_ustring_startup_path(false).cast(),
                    ee_base::ustring::ee_ustring_startup_path(true).cast(),
                );
                empty.free();
                0
            }
            O::DuPlaySound => {
                let s = &*(p as *const crate::preload_media::EeGameSound);
                let sm = *addr_of!(g::gSoundManager) as *const ee_audio::sound::managerobj::EeSoundManager;
                ee_audio::sound::managerobj::ee_sound_manager_play(
                    sm,
                    s.members.mSampleID as u32,
                    s.fields.mVolume,
                    0.0,
                    1.0,
                    false,
                ) as i64
            }
            O::DuSound1Frame => {
                let go = &*(p as *const crate::preload_media::EeGameGraphicObject);
                go.fields.mSound1Frames[a[0] as usize] as i64
            }
            O::DuSound2Frame => {
                let go = &*(p as *const crate::preload_media::EeGameGraphicObject);
                go.fields.mSound2Frames[a[0] as usize] as i64
            }
            O::DuSound1 => {
                let go = &*(p as *const crate::preload_media::EeGameGraphicObject);
                go.mSounds1[a[0] as usize] as usize as i64
            }
            O::DuSound2 => {
                let go = &*(p as *const crate::preload_media::EeGameGraphicObject);
                go.mSounds2[a[0] as usize] as usize as i64
            }
            O::DuNodeSample => {
                let sm = *addr_of!(g::gSoundManager) as *const ee_audio::sound::managerobj::EeSoundManager;
                ee_audio::sound::managerobj::ee_sound_manager_node_sample_id(sm, p as *mut _) as i64
            }
            O::DuNodeLooping => {
                let sm = *addr_of!(g::gSoundManager) as *const ee_audio::sound::managerobj::EeSoundManager;
                ee_audio::sound::managerobj::ee_sound_manager_node_is_looping(sm, p as *mut _) as i64
            }
            O::DuNodeSetParameters => {
                let sm = *addr_of!(g::gSoundManager) as *const ee_audio::sound::managerobj::EeSoundManager;
                ee_audio::sound::managerobj::ee_sound_manager_node_set_parameters(sm, p as *mut _, f[0], f[1], f[2]);
                0
            }
            O::DuNodeStop => {
                let sm = *addr_of!(g::gSoundManager) as *const ee_audio::sound::managerobj::EeSoundManager;
                ee_audio::sound::managerobj::ee_sound_manager_stop_node(sm, p as *mut _, a[0] != 0);
                0
            }
            // ---- Empire Earth.cpp (sound, graphics, mouse, db, archives)
            O::SoundSetPath => {
                ee_audio::sound::managerobj::ee_sound_manager_set_path(
                    (*addr_of!(g::gSoundManager)).cast(),
                    *addr_of!(g::gDataPath),
                );
                0
            }
            O::SoundSetMuted => {
                ee_audio::sound::managerobj::ee_sound_manager_set_muted(
                    (*addr_of!(g::gSoundManager)).cast(),
                    a[0] != 0,
                );
                0
            }
            O::NewSoundManager => {
                *core::ptr::addr_of_mut!(g::gSoundManager) = ee_audio::sound::managerobj::ee_sound_manager_new(
                    *addr_of!(g::gDataPath),
                    (*addr_of!(g::gConductor)).cast(),
                    50,
                    0,
                )
                .cast();
                0
            }
            O::SoundSetMaxChannels => {
                ee_audio::sound::managerobj::ee_sound_manager_set_max_channels(
                    (*addr_of!(g::gSoundManager)).cast(),
                    a[0] as c_ulong as u32,
                );
                0
            }
            O::SoundSetMasterVolumePref => {
                ee_audio::sound::managerobj::ee_sound_manager_set_master_volume(
                    (*addr_of!(g::gSoundManager)).cast(),
                    gobj::pref().mSoundVolume,
                );
                0
            }
            O::SoundSetCategoryPriority => {
                ee_audio::sound::managerobj::ee_sound_manager_set_category_priority(
                    (*addr_of!(g::gSoundManager)).cast(),
                    a[0] as c_ulong as u32,
                    a[1] as c_long as u32,
                );
                0
            }
            O::SoundSetCategoryPercentage => {
                ee_audio::sound::managerobj::ee_sound_manager_set_category_percentage(
                    (*addr_of!(g::gSoundManager)).cast(),
                    a[0] as c_ulong as u32,
                    f[0],
                );
                0
            }
            O::SoundSetLatency => {
                ee_audio::sound::managerobj::ee_sound_manager_set_latency(
                    (*addr_of!(g::gSoundManager)).cast(),
                    a[0] as c_ulong as u32,
                );
                0
            }
            O::SoundStopOneShots => {
                ee_audio::sound::managerobj::ee_sound_manager_stop_all_one_shots((*addr_of!(g::gSoundManager)).cast());
                0
            }
            O::SoundManagerDestroy => {
                let sm = core::mem::replace(&mut *core::ptr::addr_of_mut!(g::gSoundManager), core::ptr::null_mut());
                ee_audio::sound::managerobj::ee_sound_manager_free(sm.cast());
                0
            }
            O::SoundPoolDump => 0,
            O::SoundLoad => {
                let text = ee_ustring_text(wstr::narrow::state(p));
                let r = ee_audio::sound::managerobj::ee_sound_manager_load(
                    (*addr_of!(g::gSoundManager)).cast(),
                    text,
                    a[0] as c_ulong as u32,
                    1,
                );
                if r >= 0xffff_fffeu32 {
                    r as i32 as c_long as c_ulong as i64
                } else {
                    r as i64
                }
            }
            O::SoundPlaySample => {
                let r = ee_audio::sound::managerobj::ee_sound_manager_play(
                    (*addr_of!(g::gSoundManager)).cast(),
                    a[0] as c_ulong as u32,
                    1.0,
                    0.0,
                    1.0,
                    false,
                );
                if r >= 0xffff_fffeu32 {
                    r as i32 as c_long as c_ulong as i64
                } else {
                    r as i64
                }
            }
            O::SoundRegisterOneShot => {
                ee_audio::sound::managerobj::ee_sound_manager_register_one_shot(
                    (*addr_of!(g::gSoundManager)).cast(),
                    a[0] as c_ulong as u32,
                    a[1] as c_ulong as u32,
                );
                0
            }
            O::UiPostUpdateBackground => {
                sys::ee_screens_ui_post(
                    (*addr_of!(g::gUserInterface)).cast(),
                    0x403,
                    core::ptr::null_mut(),
                    core::ptr::null_mut(),
                );
                0
            }
            O::UiPostPauseInformation => {
                sys::ee_screens_ui_post(
                    (*addr_of!(g::gUserInterface)).cast(),
                    0x427,
                    (a[0] != 0) as usize as *mut c_void,
                    core::ptr::null_mut(),
                );
                0
            }
            O::GraphicsReleaseScene => {
                super::scenario_host::graphics_post(0x504, 0);
                0
            }
            O::GraphicsInitialiseScene => {
                super::scenario_host::graphics_post(0x503, 0);
                0
            }
            O::GfxShutdown => {
                sys::ee_rts_graphics_shutdown(*addr_of!(g::gGraphics));
                0
            }
            O::MousePointerPostSurface => {
                let sid = gobj::pref().mScreenID as c_ulong;
                let surf = super::rast::rast_on(sid).primary_surface();
                sys::ee_rts_mouse_pointer_post(0x405, surf);
                0
            }
            O::GfxSetSecondarySurface => {
                let sid = gobj::pref().mScreenID as c_ulong;
                let surf = super::rast::rast_on(sid).secondary_surface();
                sys::ee_rts_graphics_set_surface(*addr_of!(g::gGraphics), surf);
                0
            }
            O::RastPrimaryPresent => (!super::rast::rast_on(a[0] as c_ulong).primary_surface().is_null()) as i64,
            O::RastSecondaryPresent => (!super::rast::rast_on(a[0] as c_ulong).secondary_surface().is_null()) as i64,
            O::MouseSetWindowBounds => {
                let win = *addr_of!(g::gGameWindow) as usize;
                let w = ee_ge_win_size(cppobj::plain(win), false) as f32;
                let h = ee_ge_win_size(cppobj::plain(win), true) as f32;
                let mouse = *addr_of!(g::gMouse) as *mut crate::rts::mouse::EeRtsMouseFields;
                (*mouse).mBounds = ee_base::records::GeRectangle { left: 0.0, top: 0.0, right: w, bottom: h };
                0
            }
            O::MouseSetPositionXY => {
                let mouse = *addr_of!(g::gMouse) as *mut crate::rts::mouse::EeRtsMouseFields;
                (*mouse).mPosition = ee_base::records::Ge2DPoint { x: f[0], y: f[1] };
                ee_render::gfx::ffi::ee_gfx_mouse_clamp(&mut (*mouse).mPosition, &(*mouse).mBounds);
                0
            }
            O::MouseSetSensitivityPref => {
                let mouse = *addr_of!(g::gMouse) as *mut crate::rts::mouse::EeRtsMouseFields;
                (*mouse).mSensitivity = gobj::pref().mMouseSensitivity;
                0
            }
            O::GfxEffectsSortMedia => {
                let tbl = &*addr_of!(sys::ee_db_media);
                sys::ee_gfx_geffect_sort_media(tbl.mData.cast(), tbl.mSize);
                0
            }
            O::EntryArchiveCount => path_obj::ee_fs_path_count(path_of(*addr_of!(g::gDataPath) as usize), false) as i64,
            O::MemFileRewind => {
                let st = (*(p as *const ee_base::fs::spec::EeFsMemFileObj)).state;
                ee_base::fs::ffi::ee_fs_mem_set_position(st, 0, 0);
                0
            }
            O::RastPrimaryClear => {
                let surf = super::rast::rast_on(a[0] as c_ulong).primary_surface() as usize;
                let rect = *(a[1] as usize as *const [f32; 4]);
                let black = [0.0f32; 4];
                ee_dx7sf_clear(
                    cppobj::counted::<ee_render::dx7::surfobj::EeDx7Surface>(surf),
                    rect.as_ptr(),
                    black.as_ptr(),
                    1.0,
                );
                0
            }
            O::RastSecondaryClear => {
                let surf = super::rast::rast_on(a[0] as c_ulong).secondary_surface() as usize;
                let rect = *(a[1] as usize as *const [f32; 4]);
                let black = [0.0f32; 4];
                ee_dx7sf_clear(
                    cppobj::counted::<ee_render::dx7::surfobj::EeDx7Surface>(surf),
                    rect.as_ptr(),
                    black.as_ptr(),
                    1.0,
                );
                0
            }
            O::ScreenCurrentMode => {
                let scr = super::rast::screen_dx7(super::rast::rast_on(a[0] as c_ulong).screen_object());
                let mode = ee_render::dx7::scrobj::ee_dx7sc_current_mode(scr);
                *(a[1] as usize as *mut ee_render::dx7::screen::VideoMode) = *mode;
                0
            }
            O::ScreenMode => {
                let scr = super::rast::screen_dx7(super::rast::rast_on(a[0] as c_ulong).screen_object());
                let mode = ee_render::dx7::scrobj::ee_dx7sc_mode(scr, a[1] as c_ulong);
                *(a[2] as usize as *mut ee_render::dx7::screen::VideoMode) = *mode;
                0
            }
            O::ScreenDesktopRect => {
                let sid = gobj::pref().mScreenID as c_ulong;
                let scr = super::rast::screen_dx7(super::rast::rast_on(sid).screen_object());
                let rect = ee_render::dx7::scrobj::ee_dx7sc_desktop_rectangle(scr);
                core::ptr::copy_nonoverlapping(rect, a[0] as usize as *mut f32, 4);
                0
            }
            O::UiSetLeftHandedPref => {
                ee_ui::lle_manager::ee_ui_mouse_set_left_handed(!gobj::pref().mRightHandMouseOrientation);
                0
            }
            O::UiSetBorderColors => {
                let dark = [f[0], f[1], f[2], 1.0f32];
                let light = [f[3], f[4], f[5], 1.0f32];
                ee_ui::lle_control::ee_ui_set_border_colors(dark.as_ptr(), light.as_ptr());
                0
            }
            O::PreloadShutdown => {
                let pre = *addr_of!(g::gDataPreLoading) as *const crate::preload::EePreloadFields;
                super::startup::ee_gamecpp_startup_quit_thread((*pre).mThread.cast(), (*pre).mThreadDone.cast());
                0
            }
            O::SoundMaxChannels => {
                ee_audio::sound::managerobj::ee_sound_manager_mixer_value((*addr_of!(g::gSoundManager)).cast(), 0)
                    as i64
            }
            O::LogAfterGone => {
                let id = rec::rts(p).mUnitID;
                eprintln!("EE-UNITLIST: placement after a unit no longer in the list (id {id:08x}), from the head");
                0
            }
            O::LogSkipRemoved => {
                let id = rec::rts(p).mUnitID;
                let cls = rec::un(p).mUnitClass as usize;
                let name_ptr = *((cls
                    + layout().class_links as usize
                    + core::mem::size_of::<ee_sim::world::unit_class_fields::EeUnitsUnitClassLinks>()
                    + core::mem::size_of::<usize>()) as *const *const c_char);
                let name = if name_ptr.is_null() { "" } else { CStr::from_ptr(name_ptr).to_str().unwrap_or("") };
                let x = rec::rts(p).mTileX;
                let y = rec::rts(p).mTileY;
                eprintln!("EE-UNITLIST: placement skips a removed unit (id {id:08x}, {name}, tile {x},{y})");
                0
            }
            O::UnIsFoundation => {
                let cx = rec::un(p).mComplexUnit as usize;
                i64::from(cx != 0 && rec::cx(cx).mIsFoundation)
            }
            O::MusicStart => {
                #[cfg(not(test))]
                super::music_io::request_start(*addr_of!(g::gMusicManager));
                0
            }
            O::MusicStop => {
                super::music_io::ee_musiccpp_request_stop(*addr_of!(g::gMusicManager));
                0
            }
            O::MusicSetIntensity => {
                let m = *addr_of!(g::gMusicManager);
                ee_audio::sound::music_ffi::ee_music_request_intensity(m.cast(), a[0] as u32);
                let mem = m as *const super::music_io::EeGamecppMusicMembers;
                ee_base::ts::ee_ts_event_set((*mem).mEvents[4]);
                0
            }
            O::WindowClientOrigin => {
                let origin = *ee_render::ge::smallobj::ee_ge_win_origin(game_window_rust());
                *(a[0] as usize as *mut ee_base::math::types::Ge2DPoint) = origin;
                0
            }
            O::ViewportSetViewRectangle => {
                ee_render::geval::viewport_ffi::ee_ge_viewport_set_view_rectangle(
                    core::ptr::addr_of_mut!(gobj::gViewport).cast(),
                    a[0] as usize as *const ee_base::math::types::GeRectangle,
                );
                0
            }
            O::IsMouseResume => {
                ee_base::input::system::ee_input_mouse_resume_window(ee_base::input::system::system_mouse());
                0
            }
            O::IsMouseSuspend => {
                ee_base::input::system::ee_input_mouse_suspend_window(ee_base::input::system::system_mouse());
                0
            }
            O::IsKeyboardResume => {
                ee_base::input::system::ee_input_keyboard_resume_now(ee_base::input::system::system_keyboard());
                0
            }
            O::IsKeyboardSuspend => {
                ee_base::input::ffi::ee_input_keyboard_suspend(ee_base::input::system::system_keyboard());
                0
            }
            O::DsEffectReference => {
                ee_render::gfx::effect_obj::ee_gfx_effect_reference(
                    p as *mut ee_render::gfx::effect_obj::EeGfxEffectHead,
                );
                0
            }
            O::DsEffectRelease => {
                ee_render::gfx::effect_obj::ee_gfx_effect_release(
                    p as *mut ee_render::gfx::effect_obj::EeGfxEffectHead,
                );
                0
            }
            O::DsEffectHandle => {
                let head = p as *const ee_render::gfx::effect_obj::EeGfxEffectHead;
                (*(*head).record).handle as i64
            }
            O::DsTileCount => {
                let head = p as *const ee_render::gfx::effect_obj::EeGfxEffectHead;
                ee_render::gfx::ffi_effect::ee_gfx_storm_tile_count((*head).record) as i64
            }
            O::DsRectLoad => {
                let file = a[0] as usize as *mut c_void;
                ee_base::math::u2d::ee_u2d_rect_io(file, cppfile::file_is_open(file), p as *mut c_void, false, false)
                    as i64
            }
            O::DsRectSave => {
                let file = a[0] as usize as *mut c_void;
                ee_base::math::u2d::ee_u2d_rect_io(file, cppfile::file_is_open(file), p as *mut c_void, false, true)
                    as i64
            }
            O::DsPointLoad => {
                ee_base::math::u2d::ee_u2d_point_io(a[0] as usize as *mut c_void, p as *mut c_void, false, false) as i64
            }
            O::DsPointSave => {
                ee_base::math::u2d::ee_u2d_point_io(a[0] as usize as *mut c_void, p as *mut c_void, false, true) as i64
            }
            O::DuDebugOut => {
                debug_out_bytes(cbytes(a[0]));
                0
            }
            O::DuClientConnected => {
                i64::from(!ee_net::net::ffi_client::ee_net_cl_connection(super::net::global().client).is_null())
            }
            // ---- startup database loads & managers (sim round 5, were Empire Earth.cpp EEStartupOp)
            O::DbLoadStartingResources => db_load_list(p, ee_data::tables::EeDataList::StartingResources),
            O::DbLoadUnitBehavior => db_load_list(p, ee_data::tables::EeDataList::UnitBehaviors),
            O::DbLoadColorTable => db_load_list(p, ee_data::tables::EeDataList::Colors),
            O::DbLoadTerrainType => db_load_list(p, ee_data::tables::EeDataList::TerrainTypes),
            O::DbLoadUpgrade => db_load_list(p, ee_data::tables::EeDataList::Upgrades),
            O::DbLoadGameVariant => db_load_list(p, ee_data::tables::EeDataList::GameVariants),
            O::DbLoadWorld => {
                ee_data::tables::ee_data_world_clear();
                let res = db_media::read_records(
                    p,
                    ee_data::tables::ee_data_world_record_size(),
                    &mut |count| {
                        ee_data::tables::ee_data_world_begin(count as usize);
                        true
                    },
                    &mut |_| {},
                    &mut |i, rec| ee_data::tables::ee_data_world_load(i as usize, rec),
                    true,
                );
                let speed = ee_data::tables::ee_data_world_entry(
                    ee_data::world_constants::EEWorldConstant::kWorldGameSpeedDefault as u32,
                )
                .mFloatValue;
                (*rec::state_fields(core::ptr::addr_of_mut!(gobj::gGameState) as P)).mGameSpeed = speed;
                res
            }
            O::DbLoadFamily => {
                let percents = core::cell::RefCell::new(Vec::<i32>::new());
                let mut total_count: u32 = 0;
                let mut counted = false;
                const COLS: usize = ee_sim::combat::DAMAGE_COLUMNS;
                ee_sim::combat::damage_table::ee_combat_damage_table_clear();
                let res = db_media::read_records(
                    p,
                    ee_data::tables::ee_data_damage_table_record_size(),
                    &mut |count| {
                        total_count = count as u32;
                        counted = true;
                        percents.borrow_mut().resize(count as usize * COLS, 0);
                        true
                    },
                    &mut |_| {},
                    &mut |i, rec| {
                        let mut v = percents.borrow_mut();
                        ee_data::tables::ee_data_damage_table_from_record(rec, v.as_mut_ptr().add(i as usize * COLS));
                    },
                    false,
                );
                if counted {
                    let v = percents.into_inner();
                    let dmg_scale = ee_data::tables::ee_data_world_entry(
                        ee_data::world_constants::EEWorldConstant::kWorldDifficultyDamageScale as u32,
                    );
                    let ptr = if v.is_empty() { core::ptr::null() } else { v.as_ptr() as *const [i32; COLS] };
                    ee_sim::combat::damage_table::ee_combat_damage_table_load(
                        ptr,
                        total_count,
                        0.01f32,
                        dmg_scale.mFloatValue,
                        dmg_scale.mFloatValue2,
                    );
                }
                res
            }
            O::DbLoadAIUnitTargeting => db_media::read_records(
                p,
                ee_data::tables::ee_data_ai_targeting_record_size(),
                &mut |count| ee_data::tables::ee_data_ai_targeting_begin(count as usize),
                &mut |_| {},
                &mut |i, rec| ee_data::tables::ee_data_ai_targeting_load(i as usize, rec),
                false,
            ),
            O::DbLoadWeaponToHit => db_media::read_records(
                p,
                ee_data::tables::ee_data_to_hit_record_size(),
                &mut |count| count == 6,
                &mut |_| {},
                &mut |i, rec| ee_data::tables::ee_data_to_hit_load(i as usize, rec),
                false,
            ),
            O::DbLoadCalamity => {
                let mgr = super::calamity_objects::calamity_manager_get_or_init() as *mut c_void;
                super::calamity_objects::ee_gamecpp_calamity_load_classes(mgr, p as *mut c_void) as i64
            }
            O::DbLoadUnitSet => {
                ee_sim::app::unit_sets::ee_unit_sets_clear();
                let res = db_media::read_records(
                    p,
                    ee_sim::app::unit_sets::ee_unit_sets_record_size(),
                    &mut |_| true,
                    &mut |_| {},
                    &mut |_, rec| ee_sim::app::unit_sets::ee_unit_sets_load(rec),
                    false,
                );
                ee_sim::app::unit_sets::ee_unit_sets_link();
                res
            }
            O::DbLoadAreaEffect => {
                sys::ee_screens_aes_load_templates(core::ptr::addr_of_mut!(gobj::gAEManager).cast(), p as *mut c_void)
                    as i64
            }
            O::DbLoadCPBehavior => db_media::read_records(
                p,
                ee_data::tables::ee_data_cp_behavior_record_size(),
                &mut |_| true,
                &mut |_| {},
                &mut |_, rec| ee_data::tables::ee_data_cp_behavior_load(rec),
                false,
            ),
            O::CalamityManagerDestroy => {
                super::calamity_objects::calamity_manager_destroy();
                0
            }
            O::SeInitialize => {
                ee_audio::sound::mixerobj::ee_sound_initialize(core::ptr::null(), *addr_of!(g::gGameWindow)) as i64
            }
            O::SoundsPoolInit => 0,
            O::NewMusicManager => {
                let mut m = Box::new(core::mem::zeroed::<super::music_io::EeGamecppMusicMembers>());
                m.mConductor =
                    ee_audio::sound::mixerobj::ee_sound_mixer_conductor((*addr_of!(g::gConductor)).cast()).cast();
                let ptr = Box::into_raw(m) as *mut c_void;
                super::music_io::ee_gamecpp_music_init(ptr, 0);
                *core::ptr::addr_of_mut!(g::gMusicManager) = ptr;
                0
            }
            O::MusicManagerDelete => {
                let ptr = core::ptr::replace(core::ptr::addr_of_mut!(g::gMusicManager), core::ptr::null_mut());
                if !ptr.is_null() {
                    super::music_io::ee_gamecpp_music_destroy(ptr);
                    drop(Box::from_raw(ptr as *mut super::music_io::EeGamecppMusicMembers));
                }
                0
            }
            O::NewDataPreLoading => {
                let ptr =
                    Box::into_raw(Box::new(core::mem::zeroed::<crate::preload::EePreloadFields>())) as *mut c_void;
                crate::preload::ee_preload_construct(ptr, 0);
                *core::ptr::addr_of_mut!(g::gDataPreLoading) = ptr;
                0
            }
            O::PreloadDelete => {
                let ptr = core::ptr::replace(core::ptr::addr_of_mut!(g::gDataPreLoading), core::ptr::null_mut());
                if !ptr.is_null() {
                    crate::preload::ee_preload_destruct(ptr);
                    drop(Box::from_raw(ptr as *mut crate::preload::EePreloadFields));
                }
                0
            }
            O::NewArtificialIntelligence => {
                *core::ptr::addr_of_mut!(g::gArtificialIntelligence) = Box::into_raw(Box::new(0u8)).cast();
                0
            }
            O::DeleteArtificialIntelligence => {
                let ptr =
                    core::ptr::replace(core::ptr::addr_of_mut!(g::gArtificialIntelligence), core::ptr::null_mut());
                if !ptr.is_null() {
                    drop(Box::from_raw(ptr as *mut u8));
                }
                0
            }
            O::NewCheatCodes => {
                let ptr = Box::into_raw(Box::new(super::cheats::ee_gamecpp_cheats_new())).cast();
                *core::ptr::addr_of_mut!(g::gCheatCodes) = ptr;
                0
            }
            O::DeleteCheatCodes => {
                let ptr = core::ptr::replace(core::ptr::addr_of_mut!(g::gCheatCodes), core::ptr::null_mut());
                if !ptr.is_null() {
                    let inner = *(ptr as *mut *mut ee_sim::app::cheats::EeAppCheats);
                    ee_sim::app::cheats_ffi::ee_app_cheats_free(inner);
                    drop(Box::from_raw(ptr as *mut *mut ee_sim::app::cheats::EeAppCheats));
                }
                0
            }
            O::NewUserInterface => {
                let ptr = Box::into_raw(Box::new(core::mem::zeroed::<
                    crate::screens::ui_objects::EeScreensUserInterfaceFields,
                >()))
                .cast();
                sys::ee_screens_ui_construct(ptr);
                *core::ptr::addr_of_mut!(g::gUserInterface) = ptr;
                0
            }
            O::UserInterfaceDelete => {
                let ptr = core::ptr::replace(core::ptr::addr_of_mut!(g::gUserInterface), core::ptr::null_mut());
                if !ptr.is_null() {
                    sys::ee_screens_ui_destroy(ptr);
                    drop(Box::from_raw(ptr as *mut crate::screens::ui_objects::EeScreensUserInterfaceFields));
                }
                0
            }
            // ---- storm / path / continent ops (sim round 5, were Empire Earth.cpp EECore10OpD2)
            O::DsLargestLand => largest_continent(1),
            O::DsLargestAny => largest_continent(0),
            O::DsLargestWater => largest_continent(2),
            O::DsRandomCliff => {
                let cm = core::ptr::addr_of_mut!(gobj::gContinentManager) as *mut ee_sim::astar::cm::EeAStarCmRecord;
                let phys = *addr_of!(g::gPhysics) as *mut crate::physics::EePhysicsObject;
                let rnd = core::ptr::addr_of_mut!((*phys).random) as usize as u64;
                ee_sim::astar::cm_queries::ee_astar_cmq_random_area(cm, true, 3, rnd, 0) as i64
            }
            O::DsRandomHill => {
                let cm = core::ptr::addr_of_mut!(gobj::gContinentManager) as *mut ee_sim::astar::cm::EeAStarCmRecord;
                let phys = *addr_of!(g::gPhysics) as *mut crate::physics::EePhysicsObject;
                let rnd = core::ptr::addr_of_mut!((*phys).random) as usize as u64;
                ee_sim::astar::cm_queries::ee_astar_cmq_random_area(cm, false, 7, rnd, 0) as i64
            }
            O::DsPointsNew => Box::into_raw(Box::new(Vec::<[c_long; 2]>::new())) as usize as i64,
            O::DsPointsDelete => {
                if p != 0 {
                    drop(Box::from_raw(p as *mut Vec<[c_long; 2]>));
                }
                0
            }
            O::DsFindPath => {
                let pm = *(core::ptr::addr_of!(gobj::gPathManager) as *const *mut ee_sim::astar::pm::EePathManager);
                let map = rec::g_rts().mMap as usize as u64;
                ee_sim::astar::pm_entry::ee_path_find_path_into(
                    pm,
                    0,
                    map,
                    p as *const ee_sim::astar::hull::EeHullPoint,
                    a[4] as usize as *const ee_sim::astar::hull::EeHullPoint,
                    a[0] as usize as *const ee_sim::astar::area_geom::EeHullRect,
                    4,
                    0x6e,
                    a[2] as u64,
                    a[1] as usize as *mut c_void,
                    a[3] as usize as *mut c_void,
                    ds_push_tile,
                    ds_clear_tiles,
                );
                0
            }
            O::DsCreateWeather => {
                let tiles = &*(p as *const Vec<[c_long; 2]>);
                let eff_mgr =
                    *(rec::g_fields().mEffectManager as *const *mut ee_render::gfx::ffi_manager::EeGfxEffectManager);
                let ptr = if tiles.is_empty() { core::ptr::null() } else { tiles.as_ptr() as *const c_long };
                super::fx_world::ee_gamecpp_fw_weather(
                    eff_mgr,
                    ptr,
                    tiles.len(),
                    a[0] as usize as *mut c_void,
                    a[1] as usize as *mut u32,
                );
                0
            }
            O::DsCancelRequest => {
                let pm = *(core::ptr::addr_of!(gobj::gPathManager) as *const *mut ee_sim::astar::pm::EePathManager);
                ee_sim::astar::pm::ee_path_manager_call_values(
                    pm,
                    8,
                    p as u64,
                    0,
                    core::ptr::null(),
                    0,
                    core::ptr::null_mut(),
                );
                0
            }
            O::DsRequestPath => {
                let pm = *(core::ptr::addr_of!(gobj::gPathManager) as *const *mut ee_sim::astar::pm::EePathManager);
                let from = *(p as *const [c_long; 2]);
                let to = *(a[2] as usize as *const [c_long; 2]);
                let vals: [i64; 8] = [0, from[0] as i64, from[1] as i64, to[0] as i64, to[1] as i64, 1, 500, 0];
                ee_sim::astar::pm::ee_path_manager_call_values(
                    pm,
                    14,
                    a[1] as u64,
                    a[0] as u64,
                    vals.as_ptr(),
                    vals.len(),
                    core::ptr::null_mut(),
                )
            }
            // ---- utilities / checksum ops (sim round 5, were Empire Earth.cpp EECore10OpD)
            O::DuNewChecksum => {
                let c = *(p as *const *mut ee_base::error::checksum::EeErrorChecksum);
                let verbose = ee_base::error::checksum::ee_error_checksum_verbose(c);
                Box::into_raw(Box::new(ee_base::error::checksum::ee_error_checksum_new(verbose))) as usize as i64
            }
            O::DuWorldChecksum => {
                crate::rts::world::ffi::ee_rts_world_checksum(
                    core::ptr::addr_of_mut!(gobj::gWorld).cast(),
                    p as *mut c_void,
                );
                let seed = rec::user_interface().mRandomSeed;
                let c = *(p as *const *mut ee_base::error::checksum::EeErrorChecksum);
                ee_base::error::checksum::ee_error_checksum_add(c, c"EEWorld".as_ptr(), seed);
                0
            }
            O::DuChecksumTotal => {
                let c = *(p as *const *mut ee_base::error::checksum::EeErrorChecksum);
                ee_base::error::checksum::ee_error_checksum_total(c) as i64
            }
            O::DuChecksumCompare => {
                let c1 = *(p as *const *mut ee_base::error::checksum::EeErrorChecksum);
                let c2 = *(a[0] as usize as *const *mut ee_base::error::checksum::EeErrorChecksum);
                i64::from(ee_base::error::checksum::ee_error_checksum_compare(
                    c1,
                    c2,
                    du_push_error,
                    a[1] as usize as *mut c_void,
                ))
            }
            O::DuChecksumVerbose => {
                let c = *(p as *const *mut ee_base::error::checksum::EeErrorChecksum);
                i64::from(ee_base::error::checksum::ee_error_checksum_verbose(c))
            }
            O::DuChecksumDelete => {
                if p != 0 {
                    let b = Box::from_raw(p as *mut *mut ee_base::error::checksum::EeErrorChecksum);
                    ee_base::error::checksum::ee_error_checksum_free(*b);
                }
                0
            }
            O::DuErrorsNew => Box::into_raw(Box::new(Vec::<std::ffi::CString>::new())) as usize as i64,
            O::DuErrorsDelete => {
                if p != 0 {
                    drop(Box::from_raw(p as *mut Vec<std::ffi::CString>));
                }
                0
            }
            O::DuErrorCount => (*(p as *const Vec<std::ffi::CString>)).len() as i64,
            O::DuErrorAt => (&*(p as *const Vec<std::ffi::CString>))[a[0] as usize].as_ptr() as usize as i64,
            O::DuSetErrorString => {
                let ws = EeUWideStringObj::from_bytes(CStr::from_ptr(a[0] as usize as *const c_char).to_bytes());
                crate::screens::hud_more_ffi::ee_screens_mff_set_error(
                    crate::screens::ui_objects::main_game_form() as usize,
                    0x1c,
                    core::ptr::addr_of!(ws) as usize,
                );
                0
            }
            O::DuNotifyDisconnect => {
                let val: u32 = 1;
                let msg = crate::lle::nemsg::make_fixed(36, &val, 1) as *mut c_void;
                super::net::global().local_input(msg, 0xff);
                0
            }
            // ---- world / state / options / campaign progress ops (sim round 5, were Empire Earth.cpp ee_gamecpp / EEGameStateOp)
            O::WDeleteInfluence => {
                let tbl = rec::world(p).mInfluenceTable as *mut InfluenceTableObj;
                if !tbl.is_null() {
                    let b = Box::from_raw(tbl);
                    ee_sim::cp::ffi::ee_cp_influence_free(b.table);
                }
                0
            }
            O::WCreateInfluenceTable => {
                let old = rec::world(p).mInfluenceTable as *mut InfluenceTableObj;
                if !old.is_null() {
                    let b = Box::from_raw(old);
                    ee_sim::cp::ffi::ee_cp_influence_free(b.table);
                }
                let map_size = (*(a[0] as usize as *const ee_sim::world::map_fields::EeUnitsRtsMapFields)).mSize;
                let num_players = rec::world_rts(p).mNumPlayers;
                let new_tbl = Box::into_raw(Box::new(InfluenceTableObj {
                    table: ee_sim::cp::ffi::ee_cp_influence_new(map_size as u32, 9, num_players as u32),
                    region_size: 9,
                    num_players,
                }));
                rec::world(p).mInfluenceTable = new_tbl.cast();
                0
            }
            O::StNewEffectManager => {
                Box::into_raw(Box::new(ee_render::gfx::ffi_manager::ee_gfx_manager_new())) as usize as i64
            }
            O::StDeleteEffects => {
                if p != 0 {
                    let b = Box::from_raw(p as *mut *mut ee_render::gfx::ffi_manager::EeGfxEffectManager);
                    ee_render::gfx::ffi_manager::ee_gfx_manager_free(*b);
                }
                0
            }
            O::WSetEffectManager => {
                let old = rec::world(p).mEffectManager as *mut *mut ee_render::gfx::ffi_manager::EeGfxEffectManager;
                if !old.is_null() {
                    let b = Box::from_raw(old);
                    ee_render::gfx::ffi_manager::ee_gfx_manager_free(*b);
                }
                rec::world(p).mEffectManager = a[0] as usize as *mut _;
                0
            }
            O::CampaignProgressNew => {
                Box::into_raw(Box::new(crate::campaign::ee_campaign_progress_new())) as usize as i64
            }
            O::CampaignProgressDelete => {
                if p != 0 {
                    let b = Box::from_raw(p as *mut *mut crate::campaign::EeCampaignProgress);
                    crate::campaign::ee_campaign_progress_free(*b);
                }
                0
            }
            O::CampaignRestoreCivilization => {
                let prog = *(p as *const *mut crate::campaign::EeCampaignProgress);
                let opts = rec::state_options_ptr(a[0] as P);
                let camp = ee_uwstring_text(*(opts.wrapping_add(gobj::OPT_CAMPAIGN_NAME) as *const *mut EeUWideString));
                let scen = ee_uwstring_text(*(opts.wrapping_add(gobj::OPT_SCENARIO_NAME) as *const *mut EeUWideString));
                let csum = rec::state_options(a[0] as P).mCampaignChecksum;
                crate::campaign::ee_campaign_progress_restore(prog, c"default".as_ptr(), camp, scen, csum);
                0
            }
            O::WCopyGameOptions => {
                super::options::ee_gamecpp_options_assign(
                    rec::world_options_ptr(p) as *mut c_void,
                    rec::state_options_ptr(core::ptr::addr_of!(gobj::gGameState) as P) as *const c_void,
                );
                0
            }
            O::OptPlayerAssign => {
                opt_player_assign(p, a[0] as P);
                0
            }
            O::WOptionsPlayerGet => {
                let src = gobj::opt_slot(rec::world_options_ptr(p), a[0] as u32);
                opt_player_assign(a[1] as P, src);
                0
            }
            O::WOptionsPlayerSet => {
                let dst = gobj::opt_slot(rec::world_options_ptr(p), a[0] as u32);
                opt_player_assign(dst, a[1] as P);
                0
            }
            O::OptionsPlayerNew => {
                let mut slot =
                    Box::new(OptPlayerObj { fields: core::mem::zeroed(), name: EeUWideStringObj::from_bytes(b"") });
                crate::app::ffi::ee_app_options_player_default(&mut slot.fields);
                Box::into_raw(slot) as usize as i64
            }
            O::OptionsPlayerDelete => {
                if p != 0 {
                    drop(Box::from_raw(p as *mut OptPlayerObj));
                }
                0
            }
            // ---- entry / net / sight / tech / picker / minimap / tile ops (sim round 5)
            O::EntrySpecVecNew => Box::into_raw(Box::new(Vec::<*mut EeFsSpec>::new())) as usize as i64,
            O::EntrySpecVecDelete => {
                if p != 0 {
                    let v = Box::from_raw(p as *mut Vec<*mut EeFsSpec>);
                    for s in *v {
                        ee_base::fs::path_obj::delete_found_file(s.cast());
                    }
                }
                0
            }
            O::EntrySpecVecPush => {
                let s = ee_base::fs::path_obj::spec_object_new() as *mut EeFsSpec;
                ee_base::fs::spec::ee_fs_spec_init_copy(s, a[0] as usize as *const EeFsSpec);
                (&mut *(p as *mut Vec<*mut EeFsSpec>)).push(s);
                0
            }
            O::EntrySpecVecSort => {
                (&mut *(p as *mut Vec<*mut EeFsSpec>)).sort_by(|x, y| {
                    let bx = CStr::from_ptr(ee_ustring_text((**x).file.rec)).to_bytes();
                    let by = CStr::from_ptr(ee_ustring_text((**y).file.rec)).to_bytes();
                    bx.cmp(by)
                });
                0
            }
            O::EntrySpecVecSize => (&*(p as *const Vec<*mut EeFsSpec>)).len() as i64,
            O::EntrySpecVecGet => {
                let src = (&*(p as *const Vec<*mut EeFsSpec>))[a[0] as usize];
                ee_base::fs::spec::ee_fs_spec_assign(a[1] as usize as *mut EeFsSpec, src);
                0
            }
            O::EntryArchiveTimestamp => {
                let path = path_of(*addr_of!(g::gDataPath) as usize);
                let arch = path_obj::ee_fs_path_archive(path, a[0] as c_ulong);
                i64::from(
                    ee_base::fs::ffi::ee_fs_archive_get_tag(
                        (*arch).table,
                        c"Timestamp".as_ptr(),
                        assign_wstr_tag,
                        p as *mut c_void,
                    ) == 0,
                )
            }
            O::RunNewResource => {
                let lang = ee_base::util::strings::ee_util_resource_strings_language();
                let lang = if lang != 0 { lang } else { ee_base::util::system::ee_util_os_language() };
                let ptr = Box::into_raw(Box::new(ResourceFileObj {
                    module: a[0] as usize as *mut c_void,
                    language: lang,
                    owns_module: false,
                }))
                .cast();
                *core::ptr::addr_of_mut!(g::gResource) = ptr;
                i64::from(!ptr.is_null())
            }
            O::DeleteResource => {
                let ptr = *addr_of!(g::gResource);
                if !ptr.is_null() {
                    drop(Box::from_raw(ptr as *mut ResourceFileObj));
                }
                0
            }
            O::EntryClientSetTries => {
                ee_net::net::ffi_client::ee_net_cl_set_max_num_connection_trys(
                    super::net::global().client,
                    a[0] as u32,
                );
                0
            }
            O::EntryClientStartThreads => {
                ee_net::net::ffi_client::ee_net_cl_start_threads(super::net::global().client);
                0
            }
            O::EntryServerStartThreads => {
                ee_net::net::ffi_server::ee_net_sv_start_threads(super::net::global().server);
                0
            }
            O::EntryServerStopPing => {
                super::net::global().sv_set(ee_net::net::ffi_server::EeNetSvSet::Ping, 0);
                0
            }
            O::SightRevealScopeNew => {
                crate::sight_capture::ee_app_sight_open_whole(18, core::ptr::null());
                1
            }
            O::SightScopeDelete => {
                if p != 0 {
                    crate::sight_capture::ee_app_sight_close();
                }
                0
            }
            O::PlNewPatrolGoal => ee_sim::units::goal_calls::ee_units_goal_new_io(
                9,
                true,
                ee_sim::units::rust_goal::EE_UNITS_GOAL_NEW_PATROL,
                a[0] as u64,
                p as u64,
                core::ptr::null_mut(),
            ) as usize as i64,
            O::TechApplySaved => {
                ee_sim::tech::nodes::ee_tech_walk_tree(
                    p as *mut _,
                    crate::tech_tree::host::ee_gamecpp_tech_host,
                    ee_sim::tech::nodes::EeTechTreeOp::ApplySavedState,
                    p as *mut _,
                    i32::from(rec::g_fields().mLoadingSavedGame),
                    1,
                    core::ptr::null_mut(),
                );
                0
            }
            O::PickerLock => {
                super::h(O::PkLock, super::picker::unit_picker(), &[]);
                0
            }
            O::PickerUnlock => {
                super::h(O::PkUnlock, super::picker::unit_picker(), &[]);
                0
            }
            O::MiniMapDelete => {
                let ptr = *addr_of!(g::gMiniMap) as *mut EeRtsMiniMapFields;
                if !ptr.is_null() {
                    crate::app::minimap_ffi::ee_app_minimap_free((*ptr).mRust);
                    sys::ee_rts_minimap_destruct(ptr.cast());
                    drop(Box::from_raw(ptr));
                }
                0
            }
            O::TlLoadImage => sys::ee_units_dm_body(
                ee_sim::units::dm_body::EE_UNITS_DM_DO_LOAD,
                a[2] as usize as *mut c_void,
                a[0],
                a[1],
                0,
            ),
            // ---- Sim Round 6: remaining EeGameCpp ops from Empire Earth.cpp
            O::StChecksumReset => {
                let c = *((p + gobj::STATE_CHECKSUM) as *const *mut ee_base::error::checksum::EeErrorChecksum);
                ee_base::error::checksum::ee_error_checksum_clear(c);
                ee_base::error::checksum::ee_error_checksum_set_verbose(c, false);
                0
            }
            O::WSetMap => {
                let rts = p as *mut ee_sim::records::EeRtsWorldFields;
                let old = (*rts).mMap as P;
                if old != 0 {
                    super::h(O::StDeleteMap, old, &[]);
                }
                (*rts).mMap = (a[0] as usize as *mut c_void).cast();
                0
            }
            O::PlUpgradeLoadMedia => {
                let upg = ee_sim::units::player_upgrades::at(p as u64, a[0] as usize)
                    as *mut super::unit_class_host::EeUnitClassUpgradeObj;
                if !upg.is_null() {
                    super::unit_class_host::upgrade_media(
                        upg,
                        ee_sim::units::upgrade_media::EE_UNITS_UPGRADE_MEDIA_LOAD,
                        a[1] as c_long,
                        p as *mut c_void,
                        core::ptr::null_mut(),
                    );
                }
                0
            }
            O::PlUpgradeUnloadMedia => {
                let upg = ee_sim::units::player_upgrades::at(p as u64, a[0] as usize)
                    as *mut super::unit_class_host::EeUnitClassUpgradeObj;
                if !upg.is_null() {
                    super::unit_class_host::upgrade_media(
                        upg,
                        ee_sim::units::upgrade_media::EE_UNITS_UPGRADE_MEDIA_UNLOAD,
                        0,
                        p as *mut c_void,
                        core::ptr::null_mut(),
                    );
                }
                0
            }
            O::PlDumpCount => {
                let upg = p as *const super::unit_class_host::EeUnitClassUpgradeObj;
                let count = (*upg).fields.mMediaCount;
                if count > 0 {
                    let cls = (*upg).links.mUnitClass as usize;
                    let name_ptr = ee_ustring_text((*super::unit_class_host::uc_name(cls)).rec);
                    let name = if name_ptr.is_null() { b"" } else { CStr::from_ptr(name_ptr).to_bytes() };
                    let file = (*(a[0] as usize as *const EeFsSpec)).stream as P;
                    let mut out = Vec::with_capacity(name.len() + 40);
                    out.push(b'\t');
                    out.extend_from_slice(name);
                    out.extend_from_slice(format!(" has a media count of {count}\n").as_bytes());
                    fwrite_bytes(file, &out);
                }
                0
            }
            O::WsPlayer => {
                let pl = rec::g_player(a[0] as usize);
                let pl_name_obj =
                    (pl + core::mem::offset_of!(ee_sim::world::heads::PlayerHead, names)) as *const EeUWideStringObj;
                let cmp_name_obj = a[1] as usize as *const EeUWideStringObj;
                let pl_text = ee_uwstring_text((*pl_name_obj).rec);
                let cmp_text = ee_uwstring_text((*cmp_name_obj).rec);
                let same_name = if pl_text.is_null() || cmp_text.is_null() {
                    pl_text.is_null() && cmp_text.is_null()
                } else {
                    CStr::from_ptr(pl_text).to_bytes() == CStr::from_ptr(cmp_text).to_bytes()
                };
                let stats_ptr = *((pl + core::mem::offset_of!(ee_sim::world::heads::PlayerHead, statistics))
                    as *const *mut ee_sim::units::player_stats::EeUnitsPlayerStats);
                let out = a[2] as usize as *mut ee_sim::app::statistics_ffi::EeAppStatsPlayer;
                *out = ee_sim::app::statistics_ffi::EeAppStatsPlayer {
                    id: (*rec::pl_rts(pl)).mPlayerID,
                    human: *(pl as *const ee_sim::units::player_kind::EeUnitsPlayerKindTag)
                        == ee_sim::units::player_kind::EeUnitsPlayerKindTag::Human,
                    default_name: same_name,
                    observer: (*rec::pl_rts(pl)).mObserverMode,
                    disconnected: (*rec::pl_saved(pl)).mDisconnected,
                    result: (*rec::pl_saved(pl)).mGameResult,
                    stats: stats_ptr,
                };
                0
            }
            O::PrefSetRasterizerName => {
                let rast = *addr_of!(g::gRasterizer) as *const *mut ee_render::ge::rastobj::EeGeRasterizer;
                let rname = ee_render::ge::rastobj::ee_ge_rast_get(*rast, ee_render::ge::rastobj::EeGeRastVal::Name)
                    as *const EeUStringObj;
                let dst =
                    (addr_of!(gobj::gGamePreferences) as usize + gobj::SET_RASTERIZER_NAME) as *const EeUStringObj;
                ee_ustring_assign_text((*dst).rec, ee_ustring_text((*rname).rec));
                0
            }
            O::RasterizerIsPreferred => {
                let rast = *addr_of!(g::gRasterizer) as *const *mut ee_render::ge::rastobj::EeGeRasterizer;
                let rname = ee_render::ge::rastobj::ee_ge_rast_get(*rast, ee_render::ge::rastobj::EeGeRastVal::Name)
                    as *const EeUStringObj;
                let pref =
                    (addr_of!(gobj::gGamePreferences) as usize + gobj::SET_RASTERIZER_NAME) as *const EeUStringObj;
                let a_ptr = ee_ustring_text((*rname).rec);
                let b_ptr = ee_ustring_text((*pref).rec);
                let eq = if a_ptr.is_null() || b_ptr.is_null() {
                    a_ptr.is_null() && b_ptr.is_null()
                } else {
                    CStr::from_ptr(a_ptr).to_bytes() == CStr::from_ptr(b_ptr).to_bytes()
                };
                i64::from(eq)
            }
            O::RastActivateScreen => {
                let rast = *addr_of!(g::gRasterizer) as *const [*mut c_void; 2];
                let dx7 = (*rast)[1] as *mut ee_render::dx7::rastobj::EeDx7Rasterizer;
                let win = *addr_of!(g::gGameWindow);
                let win_rust = game_window_rust();
                let pr = gobj::pref();
                ee_render::dx7::rastobj::ee_dx7r_activate_screen(
                    dx7,
                    pr.mScreenID as c_ulong,
                    *addr_of!(g::gTextureManager),
                    win,
                    ee_ge_win_size(win_rust, false) as u32,
                    ee_ge_win_size(win_rust, true) as u32,
                    pr.mScreenMode as u32,
                    a[0] != 0,
                    a[1] as u32,
                ) as i64
            }
            O::ScreenCapture => {
                let pr = gobj::pref();
                ee_render::dx7::scrobj::ee_dx7sc_capture(
                    screen_dx7_at(pr.mScreenID as c_ulong),
                    *addr_of!(g::gGameWindow),
                    pr.mFullScreen,
                ) as i64
            }
            O::ScreenReleaseWindow => {
                let pr = gobj::pref();
                ee_render::dx7::scrobj::ee_dx7sc_release(
                    screen_dx7_at(pr.mScreenID as c_ulong),
                    *addr_of!(g::gGameWindow),
                );
                0
            }
            O::RegisterShutdownPersistents => {
                ee_base::util::system::ee_util_register_shutdown(shutdown_persistents) as i64
            }
            // ---- Sim Round 7: remaining EeGameCpp ops from Empire Earth.cpp
            O::StNewEnvironmentManager => {
                let obj = Box::into_raw(Box::new(core::mem::zeroed::<ee_sim::records::EeEnvironmentFields>()));
                super::weather::ee_gamecpp_env_init(obj.cast());
                obj as usize as i64
            }
            O::StDeleteEnvironment => {
                if p != 0 {
                    super::weather::ee_gamecpp_env_delete_storms(p as *mut c_void);
                    drop(Box::from_raw(p as *mut ee_sim::records::EeEnvironmentFields));
                }
                0
            }
            O::WDeleteEnvironment => {
                let env = rec::world(p).mEnvironmentManager;
                if !env.is_null() {
                    super::weather::ee_gamecpp_env_delete_storms(env.cast());
                    drop(Box::from_raw(env as *mut ee_sim::records::EeEnvironmentFields));
                }
                0
            }
            O::StNewScenarioManager => scenario_manager_new() as usize as i64,
            O::StDeleteScenario => {
                scenario_manager_delete(p as *mut ScenarioManagerObj);
                0
            }
            O::WDeleteScenario => {
                scenario_manager_delete(rec::world(p).mScenarioManager as *mut ScenarioManagerObj);
                0
            }
            O::GhostDelete => {
                #[cfg(not(test))]
                if p != 0 {
                    let obj = p as *mut super::unit_ai_host::EeGhostUnitObj;
                    ee_sim::units::ghost_more::ee_units_ghost_more(
                        ee_sim::units::ghost_more::EE_UNITS_GHOST_M_DO_DESTROY,
                        obj.cast(),
                        core::ptr::null_mut(),
                        0,
                        0,
                    );
                    drop(Box::from_raw(obj));
                }
                0
            }
            O::WCreateMiniMap => {
                let old = *addr_of!(g::gMiniMap) as *mut EeRtsMiniMapFields;
                if !old.is_null() {
                    crate::app::minimap_ffi::ee_app_minimap_free((*old).mRust);
                    sys::ee_rts_minimap_destruct(old.cast());
                    drop(Box::from_raw(old));
                }
                let mm = Box::into_raw(Box::new(core::mem::zeroed::<EeRtsMiniMapFields>()));
                let rast = ee_render::ge::rastobj::ee_ge_rast_active() as usize;
                let screen_idx = *(gobj::gScreenIndex.0 as *const c_ulong);
                let screen = ge::rs(rast, screen_idx).screen;
                let state = a[0] as usize as *const ee_sim::records::EeGameStateFields;
                let player = super::state::ee_gamecpp_state_player((*state).mLocalPlayer);
                sys::ee_rts_minimap_construct(mm.cast(), player, screen);
                super::minimap::ee_gamecpp_minimap_construct(mm.cast(), core::ptr::null_mut());
                *addr_of_mut!(g::gMiniMap) = mm.cast();
                let map = (*(p as *const ee_sim::records::EeRtsWorldFields)).mMap;
                super::minimap::ee_gamecpp_minimap_set_map(mm.cast(), map.cast());
                #[cfg(not(test))]
                crate::screens::mini_map_calls::ffi::ee_screens_mm_update(mm as usize);
                0
            }
            O::GeInitialize => ee_render::ge::startup::ee_ge_initialize(*addr_of!(g::gInstance)) as i64,
            O::NewTextureManager => {
                let slot = Box::into_raw(Box::new(core::ptr::null_mut::<ee_render::ge::texobj::EeGeTextureManager>()));
                *slot = ee_render::ge::game_hosts::ee_ge_game_texman_new(slot.cast(), *addr_of!(g::gDataPath));
                *addr_of_mut!(g::gTextureManager) = slot.cast();
                0
            }
            O::DeleteTextureManager => {
                let old = core::mem::replace(&mut *addr_of_mut!(g::gTextureManager), core::ptr::null_mut());
                if !old.is_null() {
                    let slot = old as *mut *mut ee_render::ge::texobj::EeGeTextureManager;
                    ee_render::ge::texobj::ee_ge_texman_free(*slot);
                    drop(Box::from_raw(slot));
                }
                0
            }
            O::NewModelManager => {
                let slot = Box::into_raw(Box::new(core::ptr::null_mut::<ee_render::ge::manobj::EeGeModelManager>()));
                *slot = ee_render::ge::game_hosts::ee_ge_game_modman_new(slot.cast(), *addr_of!(g::gDataPath));
                *addr_of_mut!(g::gModelManager) = slot.cast();
                0
            }
            O::DeleteModelManager => {
                let old = core::mem::replace(&mut *addr_of_mut!(g::gModelManager), core::ptr::null_mut());
                if !old.is_null() {
                    let slot = old as *mut *mut ee_render::ge::manobj::EeGeModelManager;
                    ee_render::ge::manobj::ee_ge_modman_free(*slot);
                    drop(Box::from_raw(slot));
                }
                0
            }
            O::MouseLoad => {
                let pr = gobj::pref();
                let rast = *addr_of!(g::gRasterizer) as usize;
                let screen = ge::rs(rast, pr.mScreenID as c_ulong).screen;
                super::ro_views::ee_gamecpp_mo_load(*addr_of!(g::gMouse), screen) as i64
            }
            O::MouseRelease => {
                super::ro_views::ee_gamecpp_mo_release(*addr_of!(g::gMouse));
                0
            }
            O::NewUIManager => {
                let pr = gobj::pref();
                *addr_of_mut!(g::gUIManager) = crate::screens::ui_make::ui_manager_new(
                    *addr_of!(g::gRasterizer),
                    (pr.mScreenMode + 1) as c_ulong,
                    pr.mScreenID as c_ulong,
                );
                0
            }
            O::DeleteUIManager => {
                let mgr = core::ptr::replace(addr_of_mut!(g::gUIManager), core::ptr::null_mut());
                crate::screens::ui_make::ui_manager_delete(mgr);
                0
            }
            O::CreateGameWindow => ee_render::ge::game_hosts::ee_dx7sc_game_create_window(
                f[0],
                f[1],
                a[0] as c_ulong,
                a[1] as c_ulong,
                c"Empire Earth: The Art of Conquest".as_ptr(),
                a[2] as c_ulong,
                addr_of_mut!(g::gGameWindow),
            ) as i64,
            O::DeleteGameWindow => {
                let win = core::ptr::replace(addr_of_mut!(g::gGameWindow), core::ptr::null_mut());
                ee_render::ge::game_hosts::ge_win_delete(win);
                0
            }
            O::MpNewTextureSet => {
                let t = &*(p as *const ee_data::tables::EeDataTerrainFields);
                ee_render::ge::game_hosts::tset_make(
                    t.mColumns as c_ulong,
                    t.mRows as c_ulong,
                    t.mTextureTileCoverage as c_ulong,
                ) as usize as i64
            }
            O::FontCreate => ee_ui::fonttableobj::ee_ui_font_tables(
                ee_ui::fonttableobj::EeUiFontsCall::FindOrCreateFont,
                p as isize,
                a[0] as isize,
                2,
                a[1] as isize,
                Some(sys::ee_ui_font_table_host),
            ) as i64,
            O::EntryNeInitialize => sys::ee_net_initialize() as i64,
            O::EntryRegisterEeMessages => {
                sys::ee_netmsg_register_builder(0x41, 0xfd, Some(build_ee_msg));
                0
            }
            O::MpTileVecNew => Box::into_raw(Box::new(PtrVec::<[c_long; 2]>::new())) as usize as i64,
            O::MpTileVecDelete => {
                if p != 0 {
                    drop(Box::from_raw(p as *mut PtrVec<[c_long; 2]>));
                }
                0
            }
            O::MpTileVecClear => {
                if p != 0 {
                    (*(p as *mut PtrVec<[c_long; 2]>)).clear();
                }
                0
            }
            O::PlHotKeyRemove => {
                let form = rec::ui_manager().mMainGameForm;
                let keys = ee_ui::lle_form::ee_ui_form_pack_keys(
                    ee_base::lle_enums::ISKeyCode::kKeyD as c_ulong,
                    ee_base::lle_enums::ISKeyCode::kKeyControl as c_ulong,
                    ee_base::lle_enums::ISKeyCode::kKeyNone as c_ulong,
                    ee_base::lle_enums::ISKeyCode::kKeyNone as c_ulong,
                );
                ee_ui::direct::form_call(form, ee_ui::formobj::EeUiFormCall::RemoveHotKeyKeys, keys, 0);
                0
            }
            O::UiEditorClearSelection => {
                #[cfg(not(test))]
                {
                    let se = crate::screens::editor_form_ffi::editor_rust();
                    crate::screens::editor_form_ffi::ee_screens_sefm_call(
                        se,
                        crate::screens::editor_form::EE_SCREENS_SEFM_CLEAR_SELECTION,
                        0,
                        core::ptr::null_mut(),
                        core::ptr::null(),
                    );
                }
                0
            }
            O::EntryProcessOnMainMenu => {
                let main_menu = ee_ui::direct::form_by_id(ee_ui::direct::manager_of(core::ptr::null_mut()), 12); // kFormMainMenu
                ee_ui::eventobj::ee_ui_event_process(
                    (p + 16) as *mut ee_ui::eventobj::EeUiEventFields,
                    main_menu,
                    core::ptr::null_mut(),
                );
                0
            }
            O::TlEraseImage => {
                let off = layout().tile_stride as usize - 3 * core::mem::size_of::<usize>();
                let v = &mut *((p + off) as *mut [*mut *mut c_void; 3]);
                let idx = a[0] as usize;
                let len = v[1].offset_from(v[0]) as usize;
                if idx < len {
                    core::ptr::copy(v[0].add(idx + 1), v[0].add(idx), len - idx - 1);
                    v[1] = v[1].sub(1);
                }
                0
            }
            O::PlHotKeyAdd => {
                let form = rec::ui_manager().mMainGameForm;
                let form_obj = ee_ui::direct::find(ee_ui::direct::Kind::Form, form) as *const ee_ui::formobj::EeUiForm;
                let ev_id =
                    crate::screens::hot_keys::ee_screens_hot_key_unit_selection(a[0] as i32, false, false, false);
                let ev = if ev_id == 0 {
                    core::ptr::null_mut()
                } else {
                    ee_ui::eventobj::event_new(ee_ui::eventobj::EeUiEventKind::Screen, ev_id as usize, 0, 0)
                };
                if !form_obj.is_null() {
                    ee_ui::formobj::ee_ui_form_add_hot_key(
                        form_obj,
                        ee_base::lle_enums::ISKeyCode::kKeyD as c_ulong,
                        ee_base::lle_enums::ISKeyCode::kKeyControl as c_ulong,
                        ee_base::lle_enums::ISKeyCode::kKeyNone as c_ulong,
                        ee_base::lle_enums::ISKeyCode::kKeyNone as c_ulong,
                        ev,
                        core::ptr::null_mut(),
                        core::ptr::null_mut(),
                        core::ptr::null_mut(),
                        0,
                        false,
                    );
                }
                0
            }
            O::EntryRegisterNeMessages => {
                unsafe extern "C" fn ne_bytes_new(size: usize) -> *mut u8 {
                    libc::malloc(size.max(1)).cast()
                }
                unsafe extern "C" fn ne_bytes_delete(bytes: *mut u8) {
                    if !bytes.is_null() {
                        libc::free(bytes.cast());
                    }
                }
                static NE_CPP_CALLS: crate::lle::nemsg::EeNeCppCalls =
                    crate::lle::nemsg::EeNeCppCalls { bytes_new: ne_bytes_new, bytes_delete: ne_bytes_delete };
                crate::lle::nemsg::ee_ne_cpp_register(&NE_CPP_CALLS);
                #[cfg(not(test))]
                sys::ee_netmsg_register_builder(0x20, 0x3c, Some(crate::lle::netrecord::ee_ne_record_build));
                0
            }
            O::NewChatAction => {
                #[cfg(not(test))]
                {
                    let act = super::game_actions_cpp_host::ga_new(crate::screens::game_actions::EE_SCREENS_GA_CHAT)
                        as *mut super::game_actions_cpp_host::EeARustObj;
                    let rec_msg = &*(p as *const super::mrecord::EeGamecppMRecord);
                    ee_uwstring_assign((*act).text.rec, rec_msg.string.rec);
                    (*act).fields.mFromLocalPlayer = a[0] != 0;
                    act as usize as i64
                }
                #[cfg(test)]
                0
            }
            O::EntryNewJoinOrHost => {
                #[cfg(not(test))]
                {
                    let act = super::game_actions_cpp_host::ga_new(crate::screens::game_actions::EE_SCREENS_GA_JOIN)
                        as *mut super::game_actions_cpp_host::EeARustObj;
                    (*act).fields.mJoinMode = a[0] as i32;
                    ee_uwstring_assign_text((*act).player_name.rec, a[1] as usize as *const c_char);
                    ee_uwstring_assign_text((*act).game_name.rec, a[2] as usize as *const c_char);
                    act as usize as i64
                }
                #[cfg(test)]
                0
            }
            O::EntryNewClient => {
                *addr_of_mut!(g::gCommunications) = super::session_objs::client_new();
                0
            }
            O::EntryNewServer => {
                let adapter = gobj::pref().mNetworkAdapter as c_ulong;
                *addr_of_mut!(g::gCommunications) =
                    super::session_objs::server_new(c"EEName".as_ptr(), adapter, 0, 0, true, true);
                0
            }
            O::CommDelete | O::EntryDeleteCommunicationsKeep => {
                super::session_objs::comms_delete(*addr_of!(g::gCommunications));
                0
            }
            O::CommDeleteDetached => {
                let c = core::ptr::replace(addr_of_mut!(g::gCommunications), core::ptr::null_mut());
                super::session_objs::comms_delete(c);
                0
            }
            O::StDeleteMap => {
                super::map_more::map_delete(p as *mut c_void);
                0
            }
            O::StNewMap => {
                let terrain = *addr_of!(g::gDefaultTerrain);
                super::map_more::map_new(a[0] as c_long, a[1] as c_long, a[2] as c_ulong, terrain) as usize as i64
            }
            O::StNewEmptyMap => super::map_more::map_new_empty() as usize as i64,
            // ---- Sim Round 10: last 17 EeGameCpp ops from Empire Earth.cpp
            O::WorldLayoutRegister => {
                use crate::gamecpp::scenario_host::EeScenarioManagerLayout;
                use crate::gamecpp::unit_class_host::EeUnitClassUpgradeObj;
                use crate::physics::{EePhysicsMembers, EePhysicsObject};
                use crate::preload_media::{
                    EeGameGraphicEffect, EeGameGraphicObject, EeGameMusicObject, EeGameSound, EeGameSoundMembers,
                };
                use core::mem::{offset_of, size_of};
                use ee_sim::scenario::elements::EeScenarioManagerData;
                use ee_sim::world::heads::{MapHead, UnitClassHead};
                use ee_sim::world::map_fields::EeMapObjects;
                #[repr(C)]
                struct EeTileObj {
                    terrain_type: c_long,
                    units: *mut c_void,
                    visibility: *mut u32,
                    height: f32,
                    ai_value: i8,
                    doppelgangers: [*mut c_void; 3],
                }
                const _: () = assert!(
                    size_of::<EeTileObj>() - 3 * size_of::<*mut c_void>() == offset_of!(EeTileObj, doppelgangers)
                );
                let mut layout = ee_sim::world::EeWorldLayout::default();
                sys::ee_world_layout_fill(&mut layout);
                layout.size = size_of::<ee_sim::world::EeWorldLayout>() as u64;
                layout.tile_stride = size_of::<EeTileObj>() as u64;
                layout.tile_terrain_type = offset_of!(EeTileObj, terrain_type) as u64;
                layout.tile_units = offset_of!(EeTileObj, units) as u64;
                layout.tile_visibility = offset_of!(EeTileObj, visibility) as u64;
                layout.tile_height = offset_of!(EeTileObj, height) as u64;
                layout.tile_ai_value = offset_of!(EeTileObj, ai_value) as u64;
                layout.unit_node_unit = offset_of!(crate::rts::tile::TileUnitNode, unit) as u64;
                layout.unit_node_next = offset_of!(crate::rts::tile::TileUnitNode, next) as u64;
                layout.unit_class_fields = offset_of!(UnitClassHead, fields) as u64;
                layout.class_links = offset_of!(UnitClassHead, links) as u64;
                layout.rts_world_fields = offset_of!(gobj::WorldM, rts) as u64;
                layout.world_fields = offset_of!(gobj::WorldM, fields) as u64;
                layout.world_game_options = offset_of!(gobj::WorldM, mGameOptions) as u64;
                layout.world_lobby_options = offset_of!(gobj::WorldM, mLobbyOptions) as u64;
                layout.world_voting = offset_of!(gobj::WorldM, mVoting) as u64;
                layout.world_units_first = offset_of!(gobj::WorldM, mUnits) as u64;
                layout.world_address = addr_of!(gobj::gWorld) as u64;
                layout.unit_class_table = addr_of!(gobj::gUnitClassTable) as u64;
                layout.map_tiles = (offset_of!(MapHead, objects) + offset_of!(EeMapObjects, mTiles)) as u64;
                layout.map_tile_array = (offset_of!(MapHead, objects) + offset_of!(EeMapObjects, mTileArray)) as u64;
                layout.map_visibility_words =
                    (offset_of!(MapHead, objects) + offset_of!(EeMapObjects, mVisibilityWords)) as u64;
                layout.map_unit_regions =
                    (offset_of!(MapHead, objects) + offset_of!(EeMapObjects, mUnitRegions)) as u64;
                layout.tech_host = crate::tech_tree::host::ee_gamecpp_tech_host as *const () as usize as u64;
                layout.physics_pointer = addr_of!(g::gPhysics) as u64;
                layout.physics_saved = offset_of!(EePhysicsObject, saved) as u64;
                layout.physics_random = offset_of!(EePhysicsObject, random) as u64;
                layout.physics_inputs = (offset_of!(EePhysicsObject, members)
                    + offset_of!(EePhysicsMembers, mInputMessagesProcessed))
                    as u64;
                layout.effect_detail = gobj::gEffectDetail.0 as usize as u64;
                layout.stats_links = offset_of!(EeUnitClassUpgradeObj, links) as u64;
                layout.stats_fields = offset_of!(EeUnitClassUpgradeObj, fields) as u64;
                layout.upgrade_levels = offset_of!(EeUnitClassUpgradeObj, mLevels) as u64;
                layout.scenario_last_chat = (offset_of!(EeScenarioManagerLayout, mData)
                    + offset_of!(EeScenarioManagerData, mLastChatText))
                    as u64;
                layout.graphic_effect_fields = offset_of!(EeGameGraphicEffect, fields) as u64;
                layout.graphic_object_fields = offset_of!(EeGameGraphicObject, fields) as u64;
                layout.music_fields = offset_of!(EeGameMusicObject, fields) as u64;
                layout.sound_sample_id =
                    (offset_of!(EeGameSound, members) + offset_of!(EeGameSoundMembers, mSampleID)) as u64;
                assert!(
                    ee_sim::world::layout::set(layout),
                    "EE-WORLD-LAYOUT: Rust refused the layout (stale rust/sim/world.h or second different layout)"
                );
                0
            }
            O::PlHerdsPush => {
                (*(p as *mut Vec<usize>)).push(a[0] as usize);
                0
            }
            O::MemFileNew => {
                super::persistent::MemFile::new_with(a[0] as usize, a[1] != 0, a[2] as usize).into_raw() as i64
            }
            O::MemFileDelete => {
                super::persistent::MemFile::free(p);
                0
            }
            O::PwUnitCreate => sys::ee_units_unit_new() as i64,
            O::FileSpecNew => path_obj::spec_object_new() as usize as i64,
            O::CampaignNew => crate::campaign_host::campaign_new() as i64,
            O::CampaignDelete => {
                crate::campaign_host::campaign_delete(p);
                0
            }
            O::PersistRegister => {
                super::persistent::register_persistent(p as *mut c_void);
                0
            }
            O::NewFsPath => path_obj::path_object_new() as usize as i64,
            O::NewGraphics => {
                let sid = gobj::pref().mScreenID as c_ulong;
                let obj = Box::into_raw(Box::new(core::mem::zeroed::<crate::rts::graphics::EeRtsGraphicsFields>()));
                crate::rts::graphics::ee_rts_graphics_construct(
                    obj.cast(),
                    *addr_of!(g::gRasterizer),
                    sid,
                    *addr_of!(g::gMouse),
                    *addr_of!(g::gUIManager),
                    ee_dx7sc_flag(screen_dx7_at(sid), 1),
                    0,
                );
                *addr_of_mut!(g::gGraphics) = obj.cast();
                0
            }
            O::GfxDelete => {
                let ptr = core::mem::replace(&mut *addr_of_mut!(g::gGraphics), core::ptr::null_mut());
                if !ptr.is_null() {
                    crate::rts::graphics::ee_rts_graphics_destruct(ptr);
                    drop(Box::from_raw(ptr as *mut crate::rts::graphics::EeRtsGraphicsFields));
                }
                0
            }
            O::DoppelgangerSetPool | O::DoppelgangerSetComplexPool => 0,
            O::NodePoolDumpStats => sys::ee_units_cu_cpp_pool(
                ee_sim::units::u12a_small::EE_UNITS_CU_T_NODE_POOL_DUMP_STATS,
                core::ptr::null_mut(),
                0,
                0,
                0,
            ),
            O::MpDeleteTiles => {
                super::map::map_delete_tiles(p);
                0
            }
            O::MpNewTiles => {
                super::map::map_new_tiles(p, a[0] as usize);
                0
            }
            _ => return None,
        })
    }
}

#[repr(C)]
struct ResourceFileObj {
    module: *mut c_void,
    language: u16,
    owns_module: bool,
}

#[repr(C)]
struct ScenarioManagerObj {
    fields: ee_sim::scenario::manager::EeScenarioManagerFields,
    k008: crate::app::camera::EeAppCameraKey,
    data: ee_sim::scenario::elements::EeScenarioManagerData,
    messages: ee_sim::scenario::elements::EeScenarioMessages,
    media_strings: [EeUWideStringObj; 7],
}

unsafe fn scenario_manager_new() -> *mut ScenarioManagerObj {
    let mut obj: ScenarioManagerObj = core::mem::zeroed();
    obj.k008.mT00 = ee_base::math::types::GeTransformation::IDENTITY;
    obj.k008.mT40 = ee_base::math::types::GeTransformation::IDENTITY;
    obj.data.mExportFileName.rec = ee_base::ustring::ee_uwstring_new();
    obj.data.mLastChatText.rec = ee_base::ustring::ee_uwstring_new();
    for s in &mut obj.media_strings {
        s.rec = ee_base::ustring::ee_uwstring_new();
    }
    let ptr = Box::into_raw(Box::new(obj));
    (*ptr).fields.mTimedEffects = ee_sim::scenario::ffi::ee_scenario_timed_new().cast();
    (*ptr).fields.mLists = ee_sim::scenario::manager::ee_scenario_lists_new().cast();
    sys::ee_scenario_en_manager(ptr.cast(), ee_sim::scenario::entry::EE_SCENARIO_MN_RESET);
    ptr
}

unsafe fn scenario_manager_delete(ptr: *mut ScenarioManagerObj) {
    if ptr.is_null() {
        return;
    }
    sys::ee_scenario_en_round(ptr.cast(), ee_sim::scenario::entry::EE_SCENARIO_MN_DESTROY, core::ptr::null(), 0, 0);
    ee_sim::scenario::manager::ee_scenario_lists_free((*ptr).fields.mLists.cast());
    ee_sim::scenario::elements::ee_scenario_messages_free(&mut (*ptr).messages);
    ee_sim::scenario::elements::ee_scenario_manager_data_free(&mut (*ptr).data);
    ee_base::ustring::ee_uwstring_delete((*ptr).data.mExportFileName.rec);
    ee_base::ustring::ee_uwstring_delete((*ptr).data.mLastChatText.rec);
    for s in &(*ptr).media_strings {
        ee_base::ustring::ee_uwstring_delete(s.rec);
    }
    drop(Box::from_raw(ptr));
}

unsafe extern "C" fn build_ee_msg(memory: *mut u8) -> *mut c_void {
    super::msg_objs::ee_gamecpp_msg_build(memory.cast())
}

/// Rust-owned `std::vector<T>`-layout buffer (`{ begin, end, cap_end }`), compatible with `{ begin, end }` readers.
#[repr(C)]
struct PtrVec<T> {
    begin: *mut T,
    end: *mut T,
    cap_end: *mut T,
}

impl<T: Copy> PtrVec<T> {
    fn new() -> Self {
        Self { begin: core::ptr::null_mut(), end: core::ptr::null_mut(), cap_end: core::ptr::null_mut() }
    }

    unsafe fn with_vec<R>(&mut self, f: impl FnOnce(&mut Vec<T>) -> R) -> R {
        let mut v = if self.begin.is_null() {
            Vec::new()
        } else {
            let len = self.end.offset_from(self.begin) as usize;
            let cap = self.cap_end.offset_from(self.begin) as usize;
            Vec::from_raw_parts(self.begin, len, cap)
        };
        let r = f(&mut v);
        let mut v = core::mem::ManuallyDrop::new(v);
        if v.capacity() == 0 {
            self.begin = core::ptr::null_mut();
            self.end = core::ptr::null_mut();
            self.cap_end = core::ptr::null_mut();
        } else {
            self.begin = v.as_mut_ptr();
            self.end = self.begin.add(v.len());
            self.cap_end = self.begin.add(v.capacity());
        }
        r
    }

    unsafe fn clear(&mut self) {
        self.with_vec(|v| v.clear());
    }

    unsafe fn assign(&mut self, src: &[T]) {
        self.with_vec(|v| {
            v.clear();
            v.extend_from_slice(src);
        });
    }
}

impl<T> Drop for PtrVec<T> {
    fn drop(&mut self) {
        if !self.begin.is_null() {
            // SAFETY: owned by `with_vec`
            unsafe {
                let len = self.end.offset_from(self.begin) as usize;
                let cap = self.cap_end.offset_from(self.begin) as usize;
                drop(Vec::from_raw_parts(self.begin, len, cap));
            }
        }
    }
}

/// cbindgen:ignore
#[cfg(not(test))]
#[no_mangle]
pub unsafe extern "C" fn ee_units_uu_host_tiles_new() -> *mut c_void {
    Box::into_raw(Box::new(PtrVec::<[c_long; 2]>::new())).cast()
}

/// cbindgen:ignore
#[cfg(not(test))]
#[no_mangle]
pub unsafe extern "C" fn ee_units_uu_host_tiles_delete(tiles: *mut c_void) {
    if !tiles.is_null() {
        drop(Box::from_raw(tiles as *mut PtrVec<[c_long; 2]>));
    }
}

/// cbindgen:ignore
#[cfg(not(test))]
#[no_mangle]
pub unsafe extern "C" fn ee_units_uu_host_tiles_set(out: *mut c_void, tiles: *const [c_long; 2], count: u32) {
    let slice = if count == 0 { &[] } else { core::slice::from_raw_parts(tiles, count as usize) };
    (*(out as *mut PtrVec<[c_long; 2]>)).assign(slice);
}

/// cbindgen:ignore
#[cfg(not(test))]
#[no_mangle]
pub unsafe extern "C" fn ee_units_uu_host_units_new() -> *mut c_void {
    Box::into_raw(Box::new(PtrVec::<usize>::new())).cast()
}

/// cbindgen:ignore
#[cfg(not(test))]
#[no_mangle]
pub unsafe extern "C" fn ee_units_uu_host_units_delete(units: *mut c_void) {
    if !units.is_null() {
        drop(Box::from_raw(units as *mut PtrVec<usize>));
    }
}

/// cbindgen:ignore
#[cfg(not(test))]
#[no_mangle]
pub unsafe extern "C" fn ee_units_uu_host_units_set(out: *mut c_void, units: *const u64, count: u32) {
    let v = &mut *(out as *mut PtrVec<usize>);
    v.with_vec(|buf| {
        buf.clear();
        buf.reserve(count as usize);
        for i in 0..count as usize {
            buf.push(*units.add(i) as usize);
        }
    });
}

#[repr(C)]
struct GePhysicalModelObj {
    m_location: ee_base::math::types::GeTransformation,
    m_model: *mut c_void,
    m_scale: f32,
    m_frame: c_ulong,
}

/// `EEComplexUnit::mPhysicalModel.Intersects(...)` for `ee_sim::combat::cg_context` (was `Empire Earth.cpp`).
/// cbindgen:ignore
#[cfg(not(test))]
#[no_mangle]
pub unsafe extern "C" fn ee_units_cgq_intersects(
    context: *mut c_void,
    candidate: u64,
    line: *const [f32; 6],
    segment: i32,
    lod: u32,
    scale: f32,
) -> i32 {
    let pm_off = layout().complex_location as usize;
    let a = &*((*(context as *const usize) + pm_off) as *const GePhysicalModelObj);
    let b = &*((candidate as usize + pm_off) as *const GePhysicalModelObj);
    let l = if segment != 0 {
        let f = *line;
        Ge3DLine { start: Ge3DPoint { x: f[0], y: f[1], z: f[2] }, direction: GeVector { x: f[3], y: f[4], z: f[5] } }
    } else {
        core::mem::zeroed()
    };
    i32::from(ee_render::ge::physical_walk::ee_ge_physical_scaled_walk(
        ee_render::ge::physical_walk::ee_ge_physical_table(),
        &a.m_location,
        a.m_model,
        a.m_scale,
        a.m_frame,
        &b.m_location,
        b.m_model,
        b.m_frame,
        &l,
        segment != 0,
        lod as c_ulong,
        b.m_scale,
        b.m_scale,
        b.m_scale * scale,
    ))
}

unsafe extern "C" fn assign_wstr_tag(ctx: *mut c_void, text: *const c_char) {
    // SAFETY: live UWideString* and NUL-terminated C string from archive tag
    let ws = *(ctx as *const *mut EeUWideString);
    ee_uwstring_assign_text(ws, text);
}

#[repr(C)]
struct InfluenceTableObj {
    table: *mut ee_sim::cp::influence::EeCpInfluence,
    region_size: c_long,
    num_players: c_ulong,
}

#[repr(C)]
struct OptPlayerObj {
    fields: ee_sim::app::options_fields::EeAppOptionsPlayerFields,
    name: EeUWideStringObj,
}

unsafe fn opt_player_assign(dst: P, src: P) {
    *rec::opt_player_fields(dst) = *rec::opt_player_fields(src);
    let dst_name = *(gobj::opt_player_name(dst) as *const *mut EeUWideString);
    let src_name = *(gobj::opt_player_name(src) as *const *mut EeUWideString);
    ee_uwstring_assign(dst_name, src_name);
}

unsafe fn largest_continent(kind: c_long) -> i64 {
    let cm = core::ptr::addr_of_mut!(gobj::gContinentManager) as *mut ee_sim::astar::cm::EeAStarCmRecord;
    let idx = ee_sim::astar::cm_queries::ee_astar_cmq_largest_continent(cm, kind) as u16 as usize;
    let mut n: usize = 0;
    let ptr = ee_sim::astar::cm::ee_astar_cm_table(cm, ee_sim::astar::cm::EeAStarCmTable::Continents, &mut n);
    *ptr.add(idx) as i64
}

extern "C" fn ds_push_tile(list: *mut c_void, x: i32, y: i32) {
    // SAFETY: live Vec<[c_long; 2]> from DsPointsNew
    unsafe { (*(list as *mut Vec<[c_long; 2]>)).push([x as c_long, y as c_long]) };
}

extern "C" fn ds_clear_tiles(list: *mut c_void) {
    // SAFETY: live Vec<[c_long; 2]> from DsPointsNew
    unsafe { (*(list as *mut Vec<[c_long; 2]>)).clear() };
}

extern "C" fn du_push_error(ctx: *mut c_void, text: *const c_char) {
    // SAFETY: live Vec<CString> from DuErrorsNew + C string from ee_error_checksum_compare
    let bytes = unsafe { CStr::from_ptr(text).to_bytes() };
    let cstr = std::ffi::CString::new(bytes).unwrap_or_default();
    unsafe { (*(ctx as *mut Vec<std::ffi::CString>)).push(cstr) };
}

unsafe extern "C" fn shutdown_persistents(_: bool) {
    loop {
        let p = ee_base::fs::persistent_list::ee_fs_persistent_take();
        if p.is_null() {
            break;
        }
        // SAFETY: live persistent object registered via FSPersistentList
        super::persistent::ee_gamecpp_persistent_delete(p);
    }
}

/// `EEDbLoadList(inFile, inList)`: loads a fixed-record database list into `ee_data`.
fn db_load_list(file: P, list: ee_data::tables::EeDataList) -> i64 {
    db_media::read_records(
        file,
        ee_data::tables::ee_data_list_record_size(list),
        &mut |count| {
            ee_data::tables::ee_data_list_begin(list, count as usize);
            true
        },
        &mut |_| {},
        // SAFETY: `rec` points to `ee_data_list_record_size(list)` bytes.
        &mut |i, rec| unsafe { ee_data::tables::ee_data_list_load(list, i as usize, rec) },
        false,
    )
}

/// `EEWorld::CheckGameOver`'s host (was `ee_units_game_over_host` in `Empire Earth.cpp`).
/// cbindgen:ignore
#[cfg(not(test))]
#[no_mangle]
pub unsafe extern "C" fn ee_units_game_over_host(op: i32, a: i64, b: i64) -> i64 {
    use ee_sim::units::game_over_host::*;
    match op {
        EE_UNITS_GAME_OVER_DEFEAT_RULE => i64::from(ee_data::ffi::game_rules().game_options.defeat_without_recovery),
        EE_UNITS_GAME_OVER_TEAM_STATE => crate::civilization::ee_gamecpp_wonder_state(a as usize) as i64,
        EE_UNITS_GAME_OVER_IS_HUMAN => {
            let pl = rec::g_player(a as usize);
            i64::from(
                *(pl as *const ee_sim::units::player_kind::EeUnitsPlayerKindTag)
                    == ee_sim::units::player_kind::EeUnitsPlayerKindTag::Human,
            )
        }
        EE_UNITS_GAME_OVER_REMOVE => {
            crate::gamecpp::world::ee_gamecpp_world_remove_player(rec::g_world() as *mut c_void, b != 0, a as c_ulong);
            0
        }
        EE_UNITS_GAME_OVER_SET_RESULT => {
            let pl = rec::g_player(a as usize);
            sys::ee_units_player_rest(
                pl as *mut c_void,
                ee_sim::units::player_rest::EE_UNITS_PLAYER_REST_SET_GAME_RESULT,
                0,
                b as c_long as i64,
                0,
            );
            0
        }
        EE_UNITS_GAME_OVER_CAN_TRAIN => {
            let pl = rec::g_player(a as usize);
            let tech = (*ee_sim::units::player_objects::objects_of(pl as u64)).mTechnologies;
            let citizen = if tech.is_null() {
                core::ptr::null_mut()
            } else {
                crate::tech_tree::objects::ee_gamecpp_tech_obj_get(
                    tech.cast(),
                    ee_sim::tech_tree_ids::EETechTreeTechID::kTechCitizen as c_long,
                )
            };
            if citizen.is_null() {
                1
            } else if let Some(refs) = ee_sim::units::player::refs_of(pl as u64) {
                i64::from(
                    sys::ee_units_player_virtual(
                        core::ptr::from_ref(&refs).cast(),
                        ee_sim::units::player::EE_UNITS_PLAYER_CAN_AFFORD,
                        citizen,
                        ee_sim::unit_ids::EEUnitTypeID::kUnitTypeCitizen as i64,
                        1,
                        true,
                    ) != 0,
                )
            } else {
                0
            }
        }
        _ => 0,
    }
}
