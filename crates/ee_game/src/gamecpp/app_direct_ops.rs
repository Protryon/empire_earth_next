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

    pub(crate) fn data_path_find_file(_: P, _: &mut FileHandle, _sim_world: &mut ee_sim::World) -> i32 {
        0
    }
    pub(crate) fn st_player_is_local_name(_: P, _sim_world: &mut ee_sim::World) -> bool {
        false
    }
    pub(crate) fn message_show_error(_: P, _: P, _sim_world: &mut ee_sim::World) {}
    pub(crate) fn window_resize(_: u32, _: u32, _sim_world: &mut ee_sim::World) {}
    pub(crate) fn display_logical_size(_: &mut i32, _: &mut i32) -> i32 {
        0
    }
    pub(crate) fn game_size_from_preferences(_sim_world: &mut ee_sim::World) {}
    pub(crate) fn screen_mode_count(_: u32) -> u32 {
        0
    }
    pub(crate) fn screen_set_mode(_: &ee_render::renderer::system::Graphics, _: u32, _: u32) {}
    pub(crate) fn screen_current_mode_index() -> i64 {
        0
    }
    pub(crate) fn data_archive_present(_sim_world: &mut ee_sim::World) -> bool {
        false
    }
    pub(crate) fn pl_add_pending_units(
        _: &crate::sim_world::WorldCell,
        _: P,
        _: bool,
        _: bool,
        _sim_world: &mut ee_sim::World,
    ) {
    }
    pub(crate) fn mouse_set_window_bounds(_sim_world: &mut ee_sim::World) {}
    pub(crate) fn screen_mode(_: u32, _: Option<u32>) -> ee_render::dx7::screen::VideoMode {
        Default::default()
    }
    pub(crate) fn screen_desktop_rect() -> ee_base::math::types::GeRectangle {
        Default::default()
    }
    pub(crate) fn window_client_origin(_sim_world: &mut ee_sim::World) -> ee_base::math::types::Ge2DPoint {
        Default::default()
    }
    pub(crate) fn new_data_preloading(
        _: &'static crate::sim_world::WorldCell,
        _: &std::sync::Arc<ee_sim::world::game_hooks::SharedWorld>,
        _sim_world: &mut ee_sim::World,
    ) {
    }
    pub(crate) fn preload_delete(_: &ee_sim::world::preload::PreloadQueue, _sim_world: &mut ee_sim::World) {}
    pub(crate) fn new_user_interface(
        _: &'static crate::sim_world::WorldCell,
        _: ee_sim::rmap::object::GeneratorCatalog,
        _: &std::sync::Arc<ee_sim::world::game_hooks::SharedWorld>,
    ) {
    }
    pub(crate) fn user_interface_delete(_sim_world: &mut ee_sim::World) {}
    pub(crate) fn w_delete_influence(_sim_world: &mut ee_sim::World) {}
    pub(crate) fn w_create_influence_table(_: P, _sim_world: &mut ee_sim::World) {}
    pub(crate) fn st_delete_effects(_: P, _sim_world: &mut ee_sim::World) {}
    pub(crate) fn w_set_effect_manager(_: P, _sim_world: &mut ee_sim::World) {}
    pub(crate) fn pref_set_rasterizer_name(_sim_world: &mut ee_sim::World) {}
    pub(crate) fn rasterizer_is_preferred(_sim_world: &mut ee_sim::World) -> bool {
        false
    }
    pub(crate) fn rast_activate_screen(
        _: &ee_render::renderer::system::Graphics,
        _: bool,
        _: ee_render::gestate::PixelFormatId,
        _sim_world: &mut ee_sim::World,
    ) -> i64 {
        0
    }
    pub(crate) fn screen_capture(_: &ee_render::renderer::system::Graphics, _sim_world: &mut ee_sim::World) -> i64 {
        0
    }
    pub(crate) fn screen_release_window(_: &ee_render::renderer::system::Graphics, _sim_world: &mut ee_sim::World) {}
    pub(crate) fn st_delete_scenario(_: &crate::sim_world::WorldCell, _: P, _sim_world: &mut ee_sim::World) {}
    pub(crate) fn w_delete_scenario(_: &crate::sim_world::WorldCell, _sim_world: &mut ee_sim::World) {}
    pub(crate) fn w_create_minimap(_: &ee_sim::app::minimap_state::MiniMap, _sim_world: &mut ee_sim::World) {}
    pub(crate) fn ge_initialize(_: &ee_render::renderer::system::Graphics, _sim_world: &mut ee_sim::World) -> i64 {
        0
    }
    pub(crate) fn create_game_window(_: f32, _: f32, _: u32, _: u32, _: u32, _sim_world: &mut ee_sim::World) -> i64 {
        0
    }
    pub(crate) fn delete_game_window(_sim_world: &mut ee_sim::World) {}
    pub(crate) fn st_delete_map(_: &crate::sim_world::WorldCell, _: P, _sim_world: &mut ee_sim::World) {}
    pub(crate) fn new_graphics(
        _: &'static crate::sim_world::WorldCell,
        _: &std::sync::Arc<ee_sim::world::game_hooks::SharedWorld>,
    ) {
    }
}

#[cfg(not(test))]
mod imp {
    use core::ffi::c_void;

    use ee_base::fs::spec::TempSpec;
    use ee_base::fs::FileHandle;
    use ee_base::ustring::{startup_path, UString};
    use ee_render::dx7::gx::RawHost;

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

    fn startup(directory: bool) -> UString {
        startup_path(directory)
    }

    /// `gGamePreferences.GetSettings().mRasterizerName`.
    fn preferred_rasterizer_name<'a>() -> &'a mut UString {
        rec::at_head_mut(gobj::settings_addr(), gobj::SET_RASTERIZER_NAME)
    }

    /// `gGameWindow`, which these calls need made.
    fn made_game_window() -> ee_render::ge::cppobj::WindowShell {
        super::super::game_window().expect("the game window")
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
        PrefSetRasterizerName,
        RasterizerIsPreferred,
        RastActivateScreen(&'a ee_render::renderer::system::Graphics, bool, ee_render::gestate::PixelFormatId),
        ScreenCapture(&'a ee_render::renderer::system::Graphics),
        ScreenReleaseWindow(&'a ee_render::renderer::system::Graphics, u32),
        WCreateMiniMap(&'a ee_sim::app::minimap_state::MiniMap),
        GeInitialize(&'a ee_render::renderer::system::Graphics),
        CreateGameWindow(f32, f32, u32, u32, u32),
        DeleteGameWindow,
        StDeleteMap(&'a crate::sim_world::WorldCell, P),
    }

    fn exec(cmd: AppCmd<'_>, sim_world: &mut ee_sim::World) -> i64 {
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
                    let owned =
                        std::ffi::CString::new(crate::civilization::profile::Text::Name.read(pl as u64, sim_world))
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
                    made_game_window().get().resize(w, h);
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
                    // `gU530B88`, the saved-game extension: set once to ".ssa" at start-up
                    path.extend_from_slice(b".ssa");
                    ee_base::plat_sys::game_file::attributes(&path).is_ok() as i64
                }

                AppCmd::MouseSetWindowBounds => {
                    let window = made_game_window().get();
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
                    if let Some(window) = super::super::game_window() {
                        *out = *window.get().origin();
                    }
                    0
                }
                AppCmd::PreloadDelete(preload) => {
                    let ptr = g::swap!(gDataPreLoading, core::ptr::null_mut());
                    crate::preload::ee_preload_destruct(preload, ptr);
                    0
                }
                AppCmd::WDeleteInfluence => {
                    let tbl = crate::gamecpp::records::world_fields(&sim_world.shared).mInfluenceTable
                        as *mut InfluenceTableObj;
                    if !tbl.is_null() {
                        drop(Box::from_raw(tbl));
                    }
                    0
                }
                AppCmd::WCreateInfluenceTable(map_h) => {
                    let old = crate::gamecpp::records::world_fields(&sim_world.shared).mInfluenceTable
                        as *mut InfluenceTableObj;
                    if !old.is_null() {
                        drop(Box::from_raw(old));
                    }
                    let map_size = crate::rts::map::map_ref(map_h).rts.mSize;
                    let num_players = crate::gamecpp::records::world_rts(&sim_world.shared).mNumPlayers;
                    let new_tbl = Box::into_raw(Box::new(InfluenceTableObj {
                        table: Box::new(ee_sim::cp::influence::EeCpInfluence::new(
                            map_size as u32,
                            9,
                            num_players as u32,
                        )),
                        region_size: 9,
                        num_players,
                    }));
                    crate::gamecpp::records::with_world_fields_mut(&sim_world.shared, |r| {
                        r.mInfluenceTable = new_tbl.cast()
                    });
                    0
                }
                AppCmd::StDeleteEffects(p) => {
                    crate::sim_world::WorldScope::outputs(sim_world)
                        .apply(|scope| crate::gamecpp::fx_world::free_slot(scope.token(), p, sim_world));
                    0
                }
                AppCmd::WSetEffectManager(mgr) => {
                    let old = rec::world_fields(&sim_world.shared).mEffectManager as P;
                    crate::sim_world::WorldScope::outputs(sim_world)
                        .apply(|scope| crate::gamecpp::fx_world::free_slot(scope.token(), old, sim_world));
                    rec::with_world_fields_mut(&sim_world.shared, |r| r.mEffectManager = ptr(mgr));
                    // the state transfers its unique, live manager slot here
                    if let Some(active) = crate::gamecpp::fx_world::manager_in(mgr) {
                        active.activate();
                    }
                    0
                }
                AppCmd::PrefSetRasterizerName => {
                    rast_on(0).with_name(|name| preferred_rasterizer_name().assign_bytes(name.bytes()));
                    0
                }
                AppCmd::RasterizerIsPreferred => {
                    let eq = rast_on(0).with_name(|a| {
                        let b = preferred_rasterizer_name();
                        if a.is_allocated() && b.is_allocated() {
                            a.bytes() == b.bytes()
                        } else {
                            !a.is_allocated() && !b.is_allocated()
                        }
                    });
                    i64::from(eq)
                }
                AppCmd::RastActivateScreen(graphics, full, format) => {
                    let window = made_game_window();
                    let (sid, mode) = gobj::with_settings(|p| (p.mScreenID as u32, p.mScreenMode as u32));
                    let Some(manager) = crate::gamecpp::texture_manager::current() else {
                        return ee_base::fs::Error::NotFound.code() as i64;
                    };
                    let manager = manager.shell();
                    graphics.with_gx(|gx| {
                        rast_on(sid).with_pair(|base, dx7| {
                            dx7.activate_screen(
                                gx,
                                base,
                                sid,
                                manager,
                                window,
                                window.get().width(),
                                window.get().height(),
                                mode,
                                full,
                                format,
                            )
                        })
                    }) as i64
                }
                AppCmd::ScreenCapture(graphics) => {
                    let (sid, full) = gobj::with_settings(|p| (p.mScreenID as u32, p.mFullScreen));
                    rast_on(sid)
                        .with_display(|screen| {
                            graphics.with_gx(|gx| {
                                ee_render::dx7::scrobj::EeDx7Screen::capture(
                                    screen,
                                    gx,
                                    &mut RawHost,
                                    super::super::game_window().expect("the game window"),
                                    full,
                                )
                            }) as i64
                        })
                        .expect("capture requires a display")
                }
                AppCmd::ScreenReleaseWindow(graphics, sid) => {
                    rast_on(sid).with_display(|screen| {
                        graphics.with_gx(|gx| {
                            ee_render::dx7::scrobj::EeDx7Screen::release(
                                screen,
                                gx,
                                &mut RawHost,
                                super::super::game_window().expect("the game window"),
                            )
                        });
                    });
                    0
                }
                AppCmd::WCreateMiniMap(minimap) => {
                    let map = rec::world_rts(&sim_world.shared).mMap;
                    crate::rts::minimap::install(minimap);
                    super::super::minimap::ee_gamecpp_minimap_set_map(map as P, sim_world);
                    0
                }
                AppCmd::GeInitialize(graphics) => {
                    graphics.with_gx(|gx| ee_render::ge::startup::initialize_game(gx)) as i64
                }
                AppCmd::CreateGameWindow(x, y, w, h, flags) => {
                    let title = "Empire Earth: The Art of Conquest";
                    match ee_render::ge::game_hosts::create_game_window(x, y, w, h, title, flags) {
                        Some(window) => {
                            // (the original overwrote a previous window without deleting it)
                            std::mem::forget(super::super::set_game_window(Some(window)));
                            0
                        }
                        None => 1,
                    }
                }
                AppCmd::DeleteGameWindow => {
                    drop(super::super::set_game_window(None));
                    0
                }
                AppCmd::StDeleteMap(owner, p) => {
                    super::super::map_more::map_delete(owner, ptr(p), sim_world);
                    0
                }
            }
        }
    }

    pub(crate) fn data_path_find_file(name: P, out: &mut FileHandle, sim_world: &mut ee_sim::World) -> i32 {
        exec(AppCmd::DataPathFindFile(name, out), sim_world) as i32
    }
    pub(crate) fn st_player_is_local_name(pl: P, sim_world: &mut ee_sim::World) -> bool {
        exec(AppCmd::StPlayerIsLocalName(pl), sim_world) != 0
    }
    pub(crate) fn message_show_error(text: P, title: P, sim_world: &mut ee_sim::World) {
        exec(AppCmd::MessageShowError(text, title), sim_world);
    }
    pub(crate) fn window_resize(w: u32, h: u32, sim_world: &mut ee_sim::World) {
        exec(AppCmd::WindowResize(w, h), sim_world);
    }
    pub(crate) fn display_logical_size(w: &mut i32, h: &mut i32) -> i32 {
        let Some(size) = sys::primary_display_logical_size() else { return 0 };
        (*w, *h) = size;
        1
    }
    pub(crate) fn game_size_from_preferences(sim_world: &mut ee_sim::World) {
        exec(AppCmd::GameSizeFromPreferences, sim_world);
    }
    pub(crate) fn screen_mode_count(sid: u32) -> u32 {
        rast_on(sid).with_display(|screen| screen.mode_count()).unwrap_or_default()
    }
    pub(crate) fn screen_set_mode(graphics: &ee_render::renderer::system::Graphics, sid: u32, idx: u32) {
        rast_on(sid).with_display(|screen| {
            graphics.with_gx(|gx| screen.set_mode(gx, &mut RawHost, idx));
        });
    }
    pub(crate) fn screen_current_mode_index() -> i64 {
        let sid = gobj::with_settings(|p| p.mScreenID as u32);
        rast_on(sid).with_display(|screen| i64::from(screen.current_mode)).unwrap_or_default()
    }
    pub(crate) fn data_add_archive(archive: P, sim_world: &mut ee_sim::World) {
        exec(AppCmd::DataAddArchive(archive), sim_world);
    }
    pub(crate) fn data_archive_present(sim_world: &mut ee_sim::World) -> bool {
        exec(AppCmd::DataArchivePresent, sim_world) != 0
    }
    pub(crate) fn pl_add_pending_units(
        owner: &crate::sim_world::WorldCell,
        pl: P,
        a: bool,
        b: bool,
        sim_world: &mut ee_sim::World,
    ) {
        ee_sim::units::player_units::add_pending_units(owner, pl as u64, a, b, sim_world);
    }
    pub(crate) fn mouse_set_window_bounds(sim_world: &mut ee_sim::World) {
        exec(AppCmd::MouseSetWindowBounds, sim_world);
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
    pub(crate) fn window_client_origin(sim_world: &mut ee_sim::World) -> ee_base::math::types::Ge2DPoint {
        let mut origin = ee_base::math::types::Ge2DPoint::default();
        exec(AppCmd::WindowClientOrigin(&mut origin), sim_world);
        origin
    }
    pub(crate) fn new_data_preloading(
        owner: &'static crate::sim_world::WorldCell,
        shared: &std::sync::Arc<ee_sim::world::game_hooks::SharedWorld>,
        sim_world: &mut ee_sim::World,
    ) {
        g::set!(
            gDataPreLoading,
            crate::preload::ee_preload_construct(owner, shared, ee_base::ts::ThreadPriority::Normal, sim_world)
        );
    }
    pub(crate) fn preload_delete(preload: &ee_sim::world::preload::PreloadQueue, sim_world: &mut ee_sim::World) {
        exec(AppCmd::PreloadDelete(preload), sim_world);
    }
    pub(crate) fn new_user_interface(
        owner: &'static crate::sim_world::WorldCell,
        generators: ee_sim::rmap::object::GeneratorCatalog,
        session: &std::sync::Arc<ee_sim::world::game_hooks::SharedWorld>,
    ) {
        let ptr = sys::ee_screens_ui_construct(owner, generators, session);
        g::set!(gUserInterface, ptr.cast());
    }
    pub(crate) fn user_interface_delete(sim_world: &mut ee_sim::World) {
        let ptr = g::swap!(gUserInterface, core::ptr::null_mut());
        if !ptr.is_null() {
            sys::ee_screens_ui_destroy(ptr.cast(), sim_world);
        }
    }
    pub(crate) fn w_delete_influence(sim_world: &mut ee_sim::World) {
        exec(AppCmd::WDeleteInfluence, sim_world);
    }
    pub(crate) fn w_create_influence_table(map: P, sim_world: &mut ee_sim::World) {
        exec(AppCmd::WCreateInfluenceTable(map), sim_world);
    }
    pub(crate) fn st_delete_effects(p: P, sim_world: &mut ee_sim::World) {
        exec(AppCmd::StDeleteEffects(p), sim_world);
    }
    pub(crate) fn w_set_effect_manager(mgr: P, sim_world: &mut ee_sim::World) {
        exec(AppCmd::WSetEffectManager(mgr), sim_world);
    }
    pub(crate) fn pref_set_rasterizer_name(sim_world: &mut ee_sim::World) {
        exec(AppCmd::PrefSetRasterizerName, sim_world);
    }
    pub(crate) fn rasterizer_is_preferred(sim_world: &mut ee_sim::World) -> bool {
        exec(AppCmd::RasterizerIsPreferred, sim_world) != 0
    }
    pub(crate) fn rast_activate_screen(
        graphics: &ee_render::renderer::system::Graphics,
        full: bool,
        format: ee_render::gestate::PixelFormatId,
        sim_world: &mut ee_sim::World,
    ) -> i64 {
        exec(AppCmd::RastActivateScreen(graphics, full, format), sim_world)
    }
    pub(crate) fn screen_capture(
        graphics: &ee_render::renderer::system::Graphics,
        sim_world: &mut ee_sim::World,
    ) -> i64 {
        exec(AppCmd::ScreenCapture(graphics), sim_world)
    }
    pub(crate) fn screen_release_window(
        graphics: &ee_render::renderer::system::Graphics,
        sim_world: &mut ee_sim::World,
    ) {
        release_window_on(graphics, gobj::with_settings(|p| p.mScreenID as u32), sim_world);
    }
    pub(crate) fn release_window_on(
        graphics: &ee_render::renderer::system::Graphics,
        screen: u32,
        sim_world: &mut ee_sim::World,
    ) {
        exec(AppCmd::ScreenReleaseWindow(graphics, screen), sim_world);
    }
    pub(crate) fn st_delete_scenario(owner: &crate::sim_world::WorldCell, p: P, sim_world: &mut ee_sim::World) {
        if let Some(id) = ee_sim::ids::ScenarioManagerId::from_raw(p as u64) {
            crate::gamecpp::scenario_host::release_media(
                owner,
                ee_sim::scenario::manager_compose::MediaRelease::retire(id),
                sim_world,
            );
        }
    }
    pub(crate) fn w_delete_scenario(owner: &crate::sim_world::WorldCell, sim_world: &mut ee_sim::World) {
        st_delete_scenario(
            owner,
            crate::gamecpp::records::world_fields(&sim_world.shared).mScenarioManager.addr(),
            sim_world,
        );
    }
    pub(crate) fn w_create_minimap(minimap: &ee_sim::app::minimap_state::MiniMap, sim_world: &mut ee_sim::World) {
        exec(AppCmd::WCreateMiniMap(minimap), sim_world);
    }
    pub(crate) fn ge_initialize(
        graphics: &ee_render::renderer::system::Graphics,
        sim_world: &mut ee_sim::World,
    ) -> i64 {
        exec(AppCmd::GeInitialize(graphics), sim_world)
    }
    pub(crate) fn create_game_window(x: f32, y: f32, w: u32, h: u32, flags: u32, sim_world: &mut ee_sim::World) -> i64 {
        exec(AppCmd::CreateGameWindow(x, y, w, h, flags), sim_world)
    }
    pub(crate) fn delete_game_window(sim_world: &mut ee_sim::World) {
        exec(AppCmd::DeleteGameWindow, sim_world);
    }
    pub(crate) fn st_delete_map(owner: &crate::sim_world::WorldCell, p: P, sim_world: &mut ee_sim::World) {
        exec(AppCmd::StDeleteMap(owner, p), sim_world);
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
            crate::rts::graphics::GraphicsId::from_raw(obj as usize).expect("a boxed graphics record"),
            crate::gamecpp::rast::current(),
            sid,
            g::get!(gMouse) as usize,
            ee_base::ts::ThreadPriority::Normal,
        );
        g::set!(gGraphics, obj.cast());
    }

    pub(crate) fn scenario_manager_new(
        _owner: &crate::sim_world::WorldCell,
        sim_world: &mut ee_sim::World,
    ) -> *mut c_void {
        let id = ee_sim::scenario::entry::create_manager(sim_world);
        id.to_raw() as usize as *mut c_void
    }

    #[repr(C)]
    struct InfluenceTableObj {
        table: Box<ee_sim::cp::influence::EeCpInfluence>,
        region_size: i32,
        num_players: u32,
    }
}
