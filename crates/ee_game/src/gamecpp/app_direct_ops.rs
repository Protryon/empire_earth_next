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
    pub(crate) fn new_data_preloading(_: &'static crate::sim_world::WorldCell, _sim_world: &mut ee_sim::World) {}
    pub(crate) fn preload_delete(_: &crate::preload_queue::PreloadQueue, _sim_world: &mut ee_sim::World) {}
    pub(crate) fn new_user_interface(
        _: &'static crate::sim_world::WorldCell,
        _: ee_sim::rmap::object::GeneratorCatalog,
        _: &std::sync::Arc<ee_sim::world::game_hooks::SharedWorld>,
    ) {
    }
    pub(crate) fn user_interface_delete(_sim_world: &mut ee_sim::World) {}
    pub(crate) fn st_delete_effects(_: P, _sim_world: &mut ee_sim::World) {}
    pub(crate) fn w_set_effect_manager(_: P, _sim_world: &mut ee_sim::World) {}
    pub(crate) fn st_delete_scenario(_: &crate::sim_world::WorldCell, _: P, _sim_world: &mut ee_sim::World) {}
    pub(crate) fn w_delete_scenario(_: &crate::sim_world::WorldCell, _sim_world: &mut ee_sim::World) {}
    pub(crate) fn w_create_minimap(_: &crate::rts::minimap::Published, _sim_world: &mut ee_sim::World) {}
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

    use ee_base::fs::FileHandle;
    use ee_base::ustring::startup_path;

    use super::super::global_objects as gobj;
    use super::super::records as rec;
    use super::super::{wstr, P};

    /// cbindgen:ignore
    mod sys {
        pub(crate) use crate::ui_runtime::ui_objects_ffi::ee_screens_ui_construct;
        pub(crate) use crate::ui_runtime::ui_objects_ffi::ee_screens_ui_destroy;

        pub(crate) use ee_base::plat_core::message::show_message;
        pub(crate) use ee_base::plat_winit::primary_display_logical_size;
    }

    /// `gGameWindow`, which these calls need made.
    fn made_game_window() -> ee_render::window::SharedWindow {
        super::super::game_window().expect("the game window")
    }

    enum AppCmd<'a> {
        DataPathFindFile(P, &'a mut FileHandle),
        StPlayerIsLocalName(P),
        MessageShowError(P, P),
        WindowResize(u32, u32),
        GameSizeFromPreferences,
        DataAddArchive(crate::menu::file_archive::ArchiveKey),
        DataArchivePresent,

        MouseSetWindowBounds,
        PreloadDelete(&'a crate::preload_queue::PreloadQueue),
        StDeleteEffects(P),
        WSetEffectManager(P),
        WCreateMiniMap(&'a crate::rts::minimap::Published),
        CreateGameWindow(f32, f32, u32, u32, u32),
        DeleteGameWindow,
        StDeleteMap(&'a crate::sim_world::WorldCell, P),
    }

    fn exec(cmd: AppCmd<'_>, sim_world: &mut ee_sim::World) -> i64 {
        match cmd {
            AppCmd::DataPathFindFile(name_h, out) => {
                let name = wstr::bytes(name_h);
                let found = crate::gamecpp::startup::with_data_path(|path| path.find_owned(&name))
                    .unwrap_or(Err(ee_base::fs::Error::NotFound));
                let (spec, r) = match found {
                    Ok(found) => (found.into_handle(), 0),
                    Err(error) => (FileHandle::NULL, error.code()),
                };
                *out = spec;
                r as i64
            }
            AppCmd::StPlayerIsLocalName(pl) => {
                let owned = std::ffi::CString::new(crate::civilization::profile::Text::Name.read(pl as u64, sim_world))
                    .unwrap_or_default();
                let other = wstr::c_string(gobj::settings_addr() + gobj::SET_PLAYER_NAME);
                let other = other.as_deref().unwrap_or(c"");
                ee_base::plat_core::utf8::compare_folded(owned.as_bytes(), other.to_bytes()).is_eq() as i64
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
                use ee_render::renderer::modes;
                let display = modes::display_info();
                gobj::with_settings_mut(|s| {
                    (s.mGameWindowWidth, s.mGameWindowHeight) =
                        modes::game_size(&display, s.mUIScale as u32, !s.mFullScreen);
                });
                0
            }
            AppCmd::DataAddArchive(archive) => {
                crate::gamecpp::startup::with_data_path_mut(|data| {
                    crate::menu::file_archive::with(archive, |a| data.add_archive(a, true))
                });
                0
            }
            AppCmd::DataArchivePresent => {
                let mut path = startup_path(false).to_vec();
                path.extend_from_slice(startup_path(true));
                path.extend_from_slice(b"data\\data");
                // `gU530B88`, the saved-game extension: set once to ".ssa" at start-up
                path.extend_from_slice(b".ssa");
                ee_base::plat_sys::game_file::attributes(&path).is_ok() as i64
            }
            AppCmd::MouseSetWindowBounds => {
                let (width, height) = super::super::published_window_size().expect("the game window");
                let (w, h) = (width as f32, height as f32);
                crate::rts::mouse::with(|m| {
                    m.set_bounds(ee_base::math::types::GeRectangle { left: 0.0, top: 0.0, right: w, bottom: h }, false)
                });
                0
            }
            AppCmd::PreloadDelete(preload) => {
                crate::preload::ee_preload_destruct(preload);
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
                rec::with_world_fields_mut(&sim_world.shared, |r| r.mEffectManager = mgr);
                // the state transfers its unique, live manager slot here
                if let Some(active) = crate::gamecpp::fx_world::manager_in(mgr) {
                    active.activate();
                }
                0
            }
            AppCmd::WCreateMiniMap(minimap) => {
                let map = rec::world_rts(&sim_world.shared).mMap;
                crate::rts::minimap::install(minimap, sim_world);
                super::super::minimap::ee_gamecpp_minimap_set_map(minimap, map as P, sim_world);
                0
            }
            AppCmd::CreateGameWindow(x, y, w, h, flags) => {
                let title = "Empire Earth: The Art of Conquest";
                match ee_render::window::create_game_window(x, y, w, h, title, flags) {
                    Some(window) => {
                        drop(super::super::set_game_window(Some(window)));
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
                super::super::map_more::map_delete(owner, p as usize, sim_world);
                0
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
    pub(crate) fn data_add_archive(archive: crate::menu::file_archive::ArchiveKey, sim_world: &mut ee_sim::World) {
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
        if let Some(player) = ee_sim::ids::PlayerHandle::from_raw(pl) {
            ee_sim::units::player_units::add_pending_units(owner, player, a, b, sim_world);
        }
    }
    pub(crate) fn mouse_set_window_bounds(sim_world: &mut ee_sim::World) {
        exec(AppCmd::MouseSetWindowBounds, sim_world);
    }
    pub(crate) fn new_data_preloading(owner: &'static crate::sim_world::WorldCell, sim_world: &mut ee_sim::World) {
        crate::preload::ee_preload_construct(owner, ee_base::ts::ThreadPriority::Normal, sim_world);
    }
    pub(crate) fn preload_delete(preload: &crate::preload_queue::PreloadQueue, sim_world: &mut ee_sim::World) {
        exec(AppCmd::PreloadDelete(preload), sim_world);
    }
    pub(crate) fn new_user_interface(
        owner: &'static crate::sim_world::WorldCell,
        generators: ee_sim::rmap::object::GeneratorCatalog,
        session: &std::sync::Arc<ee_sim::world::game_hooks::SharedWorld>,
    ) {
        sys::ee_screens_ui_construct(owner, generators, session);
    }
    pub(crate) fn user_interface_delete(sim_world: &mut ee_sim::World) {
        if let Some(ui) = crate::ui_runtime::ui_objects::ui() {
            sys::ee_screens_ui_destroy(&ui, sim_world);
        }
    }
    pub(crate) fn st_delete_effects(p: P, sim_world: &mut ee_sim::World) {
        exec(AppCmd::StDeleteEffects(p), sim_world);
    }
    pub(crate) fn w_set_effect_manager(mgr: P, sim_world: &mut ee_sim::World) {
        exec(AppCmd::WSetEffectManager(mgr), sim_world);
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
        st_delete_scenario(owner, crate::gamecpp::records::world_fields(&sim_world.shared).mScenarioManager, sim_world);
    }
    pub(crate) fn w_create_minimap(minimap: &crate::rts::minimap::Published, sim_world: &mut ee_sim::World) {
        exec(AppCmd::WCreateMiniMap(minimap), sim_world);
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
        let obj = crate::rts::graphics::allocate();
        crate::rts::graphics::construct_direct(owner, shared.clone(), obj, ee_base::ts::ThreadPriority::Normal);
    }

    pub(crate) fn scenario_manager_new(
        _owner: &crate::sim_world::WorldCell,
        sim_world: &mut ee_sim::World,
    ) -> ee_sim::ids::ScenarioManagerId {
        ee_sim::scenario::entry::create_manager(sim_world)
    }
}
