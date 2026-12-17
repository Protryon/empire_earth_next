//! Direct Rust app/startup/world lifecycle helpers (were `EEMap.cpp` and `Empire Earth.cpp`
//! `EECommandLineOp`, `EEGameStateOp`, `ee_gamecpp`, `EEStartupOp`, `EECore10OpD` host cases).
#![allow(clippy::unnecessary_cast)] // c_long and c_ulong are 32 bits on Windows, 64 on LP64
#![allow(clippy::too_many_lines)]

#[cfg(not(test))]
pub(crate) use imp::*;
#[cfg(test)]
pub(crate) use stubs::*;

#[cfg(test)]
mod stubs {

    use super::super::P;
    use ee_base::fs::FileHandle;

    pub(crate) fn data_path_find_file(_: P, _: &mut FileHandle) -> i32 {
        0
    }
    pub(crate) fn st_player_is_local_name(_: P) -> bool {
        false
    }
    pub(crate) fn message_show_error(_: P, _: P) {}
    pub(crate) fn window_resize(_: u32, _: u32) {}
    pub(crate) fn display_logical_size(_: &mut i32, _: &mut i32) -> i32 {
        0
    }
    pub(crate) fn game_size_from_preferences() {}
    pub(crate) fn screen_mode_count(_: u32) -> u32 {
        0
    }
    pub(crate) fn screen_set_mode(_: u32, _: u32) {}
    pub(crate) fn screen_current_mode_index() -> i64 {
        0
    }
    pub(crate) fn data_archive_present() -> bool {
        false
    }
    pub(crate) fn pl_add_pending_units(_: &crate::sim_world::WorldCell, _: P, _: bool, _: bool) {}
    pub(crate) fn mouse_set_window_bounds() {}
    pub(crate) fn screen_mode(_: u32, _: Option<u32>) -> ee_render::dx7::screen::VideoMode {
        Default::default()
    }
    pub(crate) fn screen_desktop_rect() -> ee_base::math::types::GeRectangle {
        Default::default()
    }
    pub(crate) fn window_client_origin() -> ee_base::math::types::Ge2DPoint {
        Default::default()
    }
    pub(crate) fn new_data_preloading(
        _: &'static crate::sim_world::WorldCell,
        _: &std::sync::Arc<ee_sim::world::game_hooks::SharedWorld>,
    ) {
    }
    pub(crate) fn preload_delete(_: &ee_sim::world::preload::PreloadQueue) {}
    pub(crate) fn new_user_interface(
        _: &'static crate::sim_world::WorldCell,
        _: ee_sim::rmap::object::GeneratorCatalog,
        _: &std::sync::Arc<ee_sim::world::game_hooks::SharedWorld>,
    ) {
    }
    pub(crate) fn user_interface_delete() {}
    pub(crate) fn w_delete_influence() {}
    pub(crate) fn w_create_influence_table(_: P) {}
    pub(crate) fn st_delete_effects(_: P) {}
    pub(crate) fn w_set_effect_manager(_: P) {}
    pub(crate) fn tech_apply_saved(_: P) {}
    pub(crate) fn pref_set_rasterizer_name() {}
    pub(crate) fn rasterizer_is_preferred() -> bool {
        false
    }
    pub(crate) fn rast_activate_screen(_: bool, _: u32) -> i64 {
        0
    }
    pub(crate) fn screen_capture() -> i64 {
        0
    }
    pub(crate) fn screen_release_window() {}
    pub(crate) fn st_delete_scenario(_: &crate::sim_world::WorldCell, _: P) {}
    pub(crate) fn w_delete_scenario(_: &crate::sim_world::WorldCell) {}
    pub(crate) fn w_create_minimap(_: &ee_sim::app::minimap_state::MiniMap, _: P) {}
    pub(crate) fn ge_initialize() -> i64 {
        0
    }
    pub(crate) fn create_game_window(_: f32, _: f32, _: u32, _: u32, _: u32) -> i64 {
        0
    }
    pub(crate) fn delete_game_window() {}
    pub(crate) fn st_delete_map(_: &crate::sim_world::WorldCell, _: P) {}
    pub(crate) fn new_graphics(
        _: &'static crate::sim_world::WorldCell,
        _: &std::sync::Arc<ee_sim::world::game_hooks::SharedWorld>,
    ) {
    }
}

#[cfg(not(test))]
mod imp {
    use core::ffi::c_void;
    use core::ptr::addr_of;

    use ee_base::fs::spec::TempSpec;
    use ee_base::fs::FileHandle;
    use ee_base::ustring::{startup_path, UString};
    use ee_render::dx7::gx::{RawGx, RawHost};

    use super::super::global_objects as gobj;
    use super::super::globals as g;
    use super::super::rast::rast_on;
    use super::super::records as rec;
    use super::super::{wstr, P};

    /// cbindgen:ignore
    mod sys {
        pub(crate) use crate::screens::ui_objects_ffi::ee_screens_ui_construct;
        pub(crate) use crate::screens::ui_objects_ffi::ee_screens_ui_destroy;

        pub(crate) use ee_base::plat_core::message::show_message;
        pub(crate) use ee_base::plat_winit::primary_display_logical_size;
        pub(crate) use ee_render::gx::ffi::game_size;
    }

    #[inline]
    fn ptr<T>(h: usize) -> *mut T {
        core::ptr::with_exposed_provenance_mut(h)
    }

    #[inline]
    fn cptr<T>(h: usize) -> *const T {
        core::ptr::with_exposed_provenance(h)
    }

    fn startup(directory: bool) -> UString {
        startup_path(directory)
    }

    fn ustring_global_bytes(g: *const c_void) -> Vec<u8> {
        wstr::narrow::bytes(g as usize)
    }

    fn game_window_rust() -> *mut ee_render::ge::smallobj::GameWindow {
        super::super::cppobj_plain(g::get!(gGameWindow) as usize)
    }

    enum AppCmd<'a> {
        DataPathFindFile(P, &'a mut FileHandle),
        StPlayerIsLocalName(P),
        MessageShowError(P, P),
        WindowResize(u32, u32),
        GameSizeFromPreferences,
        DataAddArchive(P),
        DataArchivePresent,

        MouseSetWindowBounds,
        WindowClientOrigin(&'a mut ee_base::math::types::Ge2DPoint),
        PreloadDelete(&'a ee_sim::world::preload::PreloadQueue),
        WDeleteInfluence,
        WCreateInfluenceTable(P),
        StDeleteEffects(P),
        WSetEffectManager(P),
        TechApplySaved(P),
        PrefSetRasterizerName,
        RasterizerIsPreferred,
        RastActivateScreen(bool, u32),
        ScreenCapture,
        ScreenReleaseWindow(u32),
        WCreateMiniMap(&'a ee_sim::app::minimap_state::MiniMap, P),
        GeInitialize,
        CreateGameWindow(f32, f32, u32, u32, u32),
        DeleteGameWindow,
        StDeleteMap(&'a crate::sim_world::WorldCell, P),
    }

    fn exec(cmd: AppCmd<'_>) -> i64 {
        // SAFETY: each arm operates on live game/startup/world objects owned by the game globals
        unsafe {
            match cmd {
                AppCmd::DataPathFindFile(name_h, out) => {
                    let name = ee_base::ustring::UString::from_bytes(&wstr::bytes(name_h));
                    let mut dir = TempSpec::startup();
                    let found = crate::gamecpp::startup::with_data_path(|path| path.find_file(&name, &mut dir.0))
                        .unwrap_or(Err(ee_base::fs::Error::NotFound));
                    let (spec, r) = match found {
                        Ok(found) => (found.into_handle(), 0),
                        Err(error) => (FileHandle::NULL, error.code()),
                    };
                    *out = spec;
                    r as i64
                }
                AppCmd::StPlayerIsLocalName(pl) => {
                    let owned = std::ffi::CString::new(
                        crate::civilization::profile::Text::Name.read(crate::sim_world::cell(), pl as u64),
                    )
                    .unwrap_or_default();
                    let other = wstr::c_string(gobj::settings_addr() + gobj::SET_PLAYER_NAME);
                    let other = other.as_deref().unwrap_or(c"");
                    (ee_base::plat_core::string::compare_ignore_case(owned.as_bytes(), other.to_bytes()) == 0) as i64
                }
                AppCmd::MessageShowError(text_h, title_h) => {
                    // The platform dialog can process nested UI events that change either string.
                    let text = wstr::c_string(text_h);
                    let title = wstr::c_string(title_h);
                    // PLAT_MESSAGE_ERROR (1) | PLAT_MESSAGE_SYSTEM_MODAL (4) | PLAT_MESSAGE_FOREGROUND (8)
                    sys::show_message(text.as_deref().unwrap_or(c""), title.as_deref().unwrap_or(c""), 1 | 4 | 8);
                    0
                }
                AppCmd::WindowResize(w, h) => {
                    (*game_window_rust()).resize(w, h);
                    0
                }
                AppCmd::GameSizeFromPreferences => {
                    // game_size is ee_render's arithmetic: it cannot reach the settings again
                    gobj::with_settings_mut(|s| {
                        (s.mGameWindowWidth, s.mGameWindowHeight) = sys::game_size(s.mUIScale as u32, !s.mFullScreen);
                    });
                    0
                }
                AppCmd::DataAddArchive(archive) => {
                    crate::gamecpp::startup::with_data_path_mut(|data| {
                        crate::screens::file_archive::with(archive, |a| data.add_archive(a, true))
                    });
                    0
                }
                AppCmd::DataArchivePresent => {
                    let mut path = startup(false).bytes().to_vec();
                    path.extend_from_slice(startup(true).bytes());
                    path.extend_from_slice(b"data\\data");
                    path.extend_from_slice(&ustring_global_bytes(addr_of!(gobj::gU530B88).cast()));
                    ee_base::plat_sys::game_file::attributes(&path).is_ok() as i64
                }

                AppCmd::MouseSetWindowBounds => {
                    let window = &*game_window_rust();
                    let (w, h) = (window.width() as f32, window.height() as f32);
                    crate::rts::mouse::with(|m| {
                        m.set_bounds(
                            ee_base::math::types::GeRectangle { left: 0.0, top: 0.0, right: w, bottom: h },
                            false,
                        )
                    });
                    0
                }
                AppCmd::WindowClientOrigin(out) => {
                    if let Some(window) = game_window_rust().as_mut() {
                        *out = *window.origin();
                    }
                    0
                }
                AppCmd::PreloadDelete(preload) => {
                    let ptr = g::swap!(gDataPreLoading, core::ptr::null_mut());
                    crate::preload::ee_preload_destruct(preload, ptr);
                    0
                }
                AppCmd::WDeleteInfluence => {
                    let tbl = crate::gamecpp::records::world_fields().mInfluenceTable as *mut InfluenceTableObj;
                    if !tbl.is_null() {
                        drop(Box::from_raw(tbl));
                    }
                    0
                }
                AppCmd::WCreateInfluenceTable(map_h) => {
                    let old = crate::gamecpp::records::world_fields().mInfluenceTable as *mut InfluenceTableObj;
                    if !old.is_null() {
                        drop(Box::from_raw(old));
                    }
                    let map_size = crate::rts::map::map_ref(map_h).rts.mSize;
                    let num_players = crate::gamecpp::records::world_rts().mNumPlayers;
                    let new_tbl = Box::into_raw(Box::new(InfluenceTableObj {
                        table: Box::new(ee_sim::cp::influence::EeCpInfluence::new(
                            map_size as u32,
                            9,
                            num_players as u32,
                        )),
                        region_size: 9,
                        num_players,
                    }));
                    crate::gamecpp::records::with_world_fields_mut(|r| r.mInfluenceTable = new_tbl.cast());
                    0
                }
                AppCmd::StDeleteEffects(p) => {
                    if p != 0 {
                        let b = Box::from_raw(p as *mut *mut ee_render::gfx::manager_obj::EeGfxEffectManager);
                        crate::sim_world::WorldScope::with_current(|scope| {
                            ee_render::gfx::manager_obj::ee_gfx_manager_free(scope.token(), *b)
                        });
                    }
                    0
                }
                AppCmd::WSetEffectManager(mgr) => {
                    let old = crate::gamecpp::records::world_fields().mEffectManager
                        as *mut *mut ee_render::gfx::manager_obj::EeGfxEffectManager;
                    if !old.is_null() {
                        let b = Box::from_raw(old);
                        crate::sim_world::WorldScope::with_current(|scope| {
                            ee_render::gfx::manager_obj::ee_gfx_manager_free(scope.token(), *b)
                        });
                    }
                    crate::gamecpp::records::with_world_fields_mut(|r| r.mEffectManager = ptr(mgr));
                    if mgr != 0 {
                        // SAFETY: the state transfers its unique, live manager slot here.
                        let manager: *mut ee_render::gfx::manager_obj::EeGfxEffectManager = *rec::at_head_mut(mgr, 0);
                        if let Some(active) = manager.as_mut() {
                            active.activate();
                        }
                    }
                    0
                }
                AppCmd::TechApplySaved(p) => {
                    crate::tech_tree::host::tree(p)
                        .apply_saved_state(crate::gamecpp::records::world_fields().mLoadingSavedGame, true);
                    0
                }
                AppCmd::PrefSetRasterizerName => {
                    let rname = (*crate::gamecpp::rast::rasterizer_objects().0).name() as *const UString;
                    let dst = (addr_of!(gobj::gGamePreferences) as usize + gobj::SET_RASTERIZER_NAME) as *mut UString;
                    (*dst).assign_bytes((*rname).bytes());
                    0
                }
                AppCmd::RasterizerIsPreferred => {
                    let rname = (*crate::gamecpp::rast::rasterizer_objects().0).name() as *const UString;
                    let pref =
                        (addr_of!(gobj::gGamePreferences) as usize + gobj::SET_RASTERIZER_NAME) as *const UString;
                    let (a, b) = (&*rname, &*pref);
                    let eq = if a.is_allocated() && b.is_allocated() {
                        a.bytes() == b.bytes()
                    } else {
                        !a.is_allocated() && !b.is_allocated()
                    };
                    i64::from(eq)
                }
                AppCmd::RastActivateScreen(full, format) => {
                    let dx7 = crate::gamecpp::rast::rasterizer_objects().1;
                    let win = g::get!(gGameWindow);
                    let win_rust = game_window_rust();
                    let (sid, mode) = gobj::with_settings(|p| (p.mScreenID as u32, p.mScreenMode as u32));
                    let Some(manager) = crate::gamecpp::texture_manager::current() else {
                        return ee_base::fs::Error::NotFound.code() as i64;
                    };
                    (*dx7).activate_screen(
                        sid,
                        manager.address(),
                        win,
                        (*win_rust).width(),
                        (*win_rust).height(),
                        mode,
                        full,
                        format,
                    ) as i64
                }
                AppCmd::ScreenCapture => {
                    let (sid, full) = gobj::with_settings(|p| (p.mScreenID as u32, p.mFullScreen));
                    rast_on(sid)
                        .with_display(|screen| {
                            ee_render::dx7::scrobj::EeDx7Screen::capture(
                                screen,
                                &mut RawGx,
                                &mut RawHost,
                                g::get!(gGameWindow),
                                full,
                            ) as i64
                        })
                        .expect("capture requires a display")
                }
                AppCmd::ScreenReleaseWindow(sid) => {
                    rast_on(sid).with_display(|screen| {
                        ee_render::dx7::scrobj::EeDx7Screen::release(
                            screen,
                            &mut RawGx,
                            &mut RawHost,
                            g::get!(gGameWindow),
                        );
                    });
                    0
                }
                AppCmd::WCreateMiniMap(minimap, w) => {
                    let map = (*(cptr::<ee_sim::records::EeRtsWorldFields>(w))).mMap;
                    crate::rts::minimap::install(minimap);
                    super::super::minimap::ee_gamecpp_minimap_set_map(map as P);
                    0
                }
                AppCmd::GeInitialize => ee_render::ge::startup::initialize_game() as i64,
                AppCmd::CreateGameWindow(x, y, w, h, flags) => {
                    let mut win = g::get!(gGameWindow);
                    let r = ee_render::ge::game_hosts::create_game_window(
                        x,
                        y,
                        w,
                        h,
                        "Empire Earth: The Art of Conquest",
                        flags,
                        &mut win,
                    ) as i64;
                    g::set!(gGameWindow, win);
                    r
                }
                AppCmd::DeleteGameWindow => {
                    let win = g::swap!(gGameWindow, core::ptr::null_mut());
                    ee_render::ge::game_hosts::delete_game_window(win);
                    0
                }
                AppCmd::StDeleteMap(owner, p) => {
                    super::super::map_more::map_delete(owner, ptr(p));
                    0
                }
            }
        }
    }

    pub(crate) fn data_path_find_file(name: P, out: &mut FileHandle) -> i32 {
        exec(AppCmd::DataPathFindFile(name, out)) as i32
    }
    pub(crate) fn st_player_is_local_name(pl: P) -> bool {
        exec(AppCmd::StPlayerIsLocalName(pl)) != 0
    }
    pub(crate) fn message_show_error(text: P, title: P) {
        exec(AppCmd::MessageShowError(text, title));
    }
    pub(crate) fn window_resize(w: u32, h: u32) {
        exec(AppCmd::WindowResize(w, h));
    }
    pub(crate) fn display_logical_size(w: &mut i32, h: &mut i32) -> i32 {
        let Some(size) = sys::primary_display_logical_size() else { return 0 };
        (*w, *h) = size;
        1
    }
    pub(crate) fn game_size_from_preferences() {
        exec(AppCmd::GameSizeFromPreferences);
    }
    pub(crate) fn screen_mode_count(sid: u32) -> u32 {
        rast_on(sid).with_display(|screen| screen.mode_count()).unwrap_or_default()
    }
    pub(crate) fn screen_set_mode(sid: u32, idx: u32) {
        rast_on(sid).with_display(|screen| {
            screen.set_mode(&mut RawGx, &mut RawHost, idx);
        });
    }
    pub(crate) fn screen_current_mode_index() -> i64 {
        let sid = gobj::with_settings(|p| p.mScreenID as u32);
        rast_on(sid).with_display(|screen| i64::from(screen.current_mode)).unwrap_or_default()
    }
    pub(crate) fn data_add_archive(archive: P) {
        exec(AppCmd::DataAddArchive(archive));
    }
    pub(crate) fn data_archive_present() -> bool {
        exec(AppCmd::DataArchivePresent) != 0
    }
    pub(crate) fn pl_add_pending_units(owner: &crate::sim_world::WorldCell, pl: P, a: bool, b: bool) {
        ee_sim::units::player_units::add_pending_units(owner, pl as u64, a, b);
    }
    pub(crate) fn mouse_set_window_bounds() {
        exec(AppCmd::MouseSetWindowBounds);
    }
    /// With no index, return the current mode. Missing screens and unavailable
    /// modes report the zero mode used by the headless renderer.
    pub(crate) fn screen_mode(sid: u32, index: Option<u32>) -> ee_render::dx7::screen::VideoMode {
        rast_on(sid).with_display(|screen| screen.video_mode(index.unwrap_or(screen.current_mode))).unwrap_or_default()
    }
    pub(crate) fn screen_desktop_rect() -> ee_base::math::types::GeRectangle {
        let sid = gobj::with_settings(|p| p.mScreenID as u32);
        rast_on(sid)
            .with_display(|screen| {
                let [bottom, left, right, top] = *screen.desktop_rectangle();
                ee_base::math::types::GeRectangle { bottom, left, right, top }
            })
            .unwrap_or_default()
    }
    pub(crate) fn window_client_origin() -> ee_base::math::types::Ge2DPoint {
        let mut origin = ee_base::math::types::Ge2DPoint::default();
        exec(AppCmd::WindowClientOrigin(&mut origin));
        origin
    }
    pub(crate) fn new_data_preloading(
        owner: &'static crate::sim_world::WorldCell,
        shared: &std::sync::Arc<ee_sim::world::game_hooks::SharedWorld>,
    ) {
        g::set!(
            gDataPreLoading,
            crate::preload::ee_preload_construct(owner, shared, ee_base::ts::ThreadPriority::Normal)
        );
    }
    pub(crate) fn preload_delete(preload: &ee_sim::world::preload::PreloadQueue) {
        exec(AppCmd::PreloadDelete(preload));
    }
    pub(crate) fn new_user_interface(
        owner: &'static crate::sim_world::WorldCell,
        generators: ee_sim::rmap::object::GeneratorCatalog,
        session: &std::sync::Arc<ee_sim::world::game_hooks::SharedWorld>,
    ) {
        let ptr = sys::ee_screens_ui_construct(owner, generators, session);
        g::set!(gUserInterface, ptr.cast());
    }
    pub(crate) fn user_interface_delete() {
        let ptr = g::swap!(gUserInterface, core::ptr::null_mut());
        if !ptr.is_null() {
            sys::ee_screens_ui_destroy(ptr.cast());
        }
    }
    pub(crate) fn w_delete_influence() {
        exec(AppCmd::WDeleteInfluence);
    }
    pub(crate) fn w_create_influence_table(map: P) {
        exec(AppCmd::WCreateInfluenceTable(map));
    }
    pub(crate) fn st_delete_effects(p: P) {
        exec(AppCmd::StDeleteEffects(p));
    }
    pub(crate) fn w_set_effect_manager(mgr: P) {
        exec(AppCmd::WSetEffectManager(mgr));
    }
    pub(crate) fn tech_apply_saved(p: P) {
        exec(AppCmd::TechApplySaved(p));
    }
    pub(crate) fn pref_set_rasterizer_name() {
        exec(AppCmd::PrefSetRasterizerName);
    }
    pub(crate) fn rasterizer_is_preferred() -> bool {
        exec(AppCmd::RasterizerIsPreferred) != 0
    }
    pub(crate) fn rast_activate_screen(full: bool, format: u32) -> i64 {
        exec(AppCmd::RastActivateScreen(full, format))
    }
    pub(crate) fn screen_capture() -> i64 {
        exec(AppCmd::ScreenCapture)
    }
    pub(crate) fn screen_release_window() {
        release_window_on(gobj::with_settings(|p| p.mScreenID as u32));
    }
    pub(crate) fn release_window_on(screen: u32) {
        exec(AppCmd::ScreenReleaseWindow(screen));
    }
    pub(crate) fn st_delete_scenario(owner: &crate::sim_world::WorldCell, p: P) {
        if let Some(id) = ee_sim::ids::ScenarioManagerId::from_raw(p as u64) {
            crate::gamecpp::scenario_host::release_media(
                owner,
                ee_sim::scenario::manager_compose::MediaRelease::retire(id),
            );
        }
    }
    pub(crate) fn w_delete_scenario(owner: &crate::sim_world::WorldCell) {
        st_delete_scenario(owner, crate::gamecpp::records::world_fields().mScenarioManager.addr());
    }
    pub(crate) fn w_create_minimap(minimap: &ee_sim::app::minimap_state::MiniMap, w: P) {
        exec(AppCmd::WCreateMiniMap(minimap, w));
    }
    pub(crate) fn ge_initialize() -> i64 {
        exec(AppCmd::GeInitialize)
    }
    pub(crate) fn create_game_window(x: f32, y: f32, w: u32, h: u32, flags: u32) -> i64 {
        exec(AppCmd::CreateGameWindow(x, y, w, h, flags))
    }
    pub(crate) fn delete_game_window() {
        exec(AppCmd::DeleteGameWindow);
    }
    pub(crate) fn st_delete_map(owner: &crate::sim_world::WorldCell, p: P) {
        exec(AppCmd::StDeleteMap(owner, p));
    }
    pub(crate) fn new_graphics(
        owner: &'static crate::sim_world::WorldCell,
        shared: &std::sync::Arc<ee_sim::world::game_hooks::SharedWorld>,
    ) {
        let sid = gobj::with_settings(|p| p.mScreenID as u32);
        let obj = Box::into_raw(Box::<crate::rts::graphics::EeRtsGraphicsFields>::default());
        crate::rts::graphics::construct_direct(
            owner,
            shared.clone(),
            obj as usize,
            g::get!(gRasterizer) as usize,
            sid,
            g::get!(gMouse) as usize,
            ee_base::ts::ThreadPriority::Normal,
        );
        g::set!(gGraphics, obj.cast());
    }

    pub(crate) fn scenario_manager_new(owner: &crate::sim_world::WorldCell) -> *mut c_void {
        let id = owner.update(std::panic::Location::caller(), ee_sim::scenario::entry::create_manager);
        id.to_raw() as usize as *mut c_void
    }

    #[repr(C)]
    struct InfluenceTableObj {
        table: Box<ee_sim::cp::influence::EeCpInfluence>,
        region_size: i32,
        num_players: u32,
    }
}
