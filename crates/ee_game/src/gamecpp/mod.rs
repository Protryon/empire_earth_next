//! The game's own bodies in Rust over the C++ objects (game core lane, round 7): each C++ call or member a body makes
//! is one host operation ([`EeGameCpp`]), answered by a one-statement case of `ee_gamecpp` / `ee_gamecpp_f`
//! (`src/Empire Earth/Empire Earth/Empire Earth.cpp`; EEGameOps.cpp until game core round 25, whose cases
//! went to Rust: gameops_direct.rs). The pattern of the EE-SIM driver's hosts (`sim_driver::sim_ops`):
//! `p` the object, `a` the integer (and pointer) arguments, `f` the float arguments; a pointer is answered as an
//! integer, a float by `ee_gamecpp_f`.
//!
//! Plain members are read and written in place through the C++ classes' Rust records (`EeUnitsUnitFields`,
//! `EeCalamityFields`, ...: one case answers the base's address). The GE value types cross as their Rust mirrors
//! (`Ge3DPoint`, `GeTransformation`: the C++ casts the pointer back), and their algorithms are ee_base's, the ones the
//! C++ inlines forward to.
//!
//! Every C++ call that writes a capture record is made from Rust in the order the C++ made it.

// the C++'s own casts (`long` and `unsigned long` are 32-bit here, 64-bit on LP64), literals, products and
// loops, kept as written
#![allow(
    clippy::unnecessary_cast,
    clippy::excessive_precision,
    clippy::approx_constant,
    clippy::neg_multiply,
    clippy::assign_op_pattern,
    clippy::needless_range_loop,
    clippy::too_many_arguments
)]

pub mod calamity;
pub mod calamity_capture;
pub mod calamity_objects;
pub mod editor_actions_host;
pub mod game_actions_cpp_host;
pub(crate) mod gameops_direct;
mod gfxops_direct;
pub(crate) use gfxops_direct::window_size as game_window_size;
pub(crate) mod ghost_preview;
pub mod graphics;
pub mod message;
pub mod startup;
pub mod state;
pub(crate) mod texture_manager;
pub mod unit_ai_host;
pub mod unit_class_host;
pub mod unit_complex_host;
pub mod world;

// ---- round 9, lane A: the render objects (EERenderObject.cpp, the Graphics Thread's units)
pub mod picker;
pub mod render_object;
//
//

// ---- round 9, lane B: the effects' host and the map (EEEffectHost.cpp, Map)
pub mod calamity_hosts;
pub mod effect_host;
pub mod map;
pub mod minimap;
pub mod tile;
//
//

// ---- round 9, lane C: the persistent helpers (Persistent)
pub mod persist_parts;
pub mod persist_save;
pub mod persist_world;
pub mod persistent;
pub mod player_alloc;
mod player_archive;
pub mod player_hosts;
pub mod records;
//
//

// ---- round 9, lane D: the session, the civilization builder and the tech tree (Communications, Civ Builder, Tech Tree)
pub mod server;
pub mod sim_calls;
//
//

// ---- round 9, lane E: the entry points, the start screen, the fixture's host (Empire Earth)
pub mod entry;
pub(crate) mod unit_objs;
//
//

// ---- round 10, lane A: the Graphics Thread (EEGraphics.cpp's RenderTo, EEROUnits.cpp and the other draw units)
pub mod render_to;
pub mod ro_units;
pub mod ro_views;
//

// ---- round 10, lane B: the Database, the Tech Tree's loads and copies, Persistent
pub mod db_media;
pub mod db_text;
pub mod tech_capture;
//
//

// ---- round 10, lane C: Communications, the Civilization Builder's area effects and captures, Calamities, Map
pub mod mrecord;
pub mod msg_capture;
//
//

// ---- round 10, lane D: the Empire Earth directory's managers and utilities
pub mod camera_host;
pub mod cheats;
pub(crate) mod rmap_host;
/// cbindgen:ignore
#[cfg(not(test))]
pub(crate) mod scenario_host;
pub(crate) mod scenario_text;
#[cfg(not(test))]
pub(crate) mod scenario_world;
pub mod utilities;
pub mod weather;
//
//

// ---- round 10, lane E: the entry, the start screen, the test drivers
/// cbindgen:ignore
pub mod saved_games;
/// cbindgen:ignore
pub mod start_screen;
/// cbindgen:ignore
pub mod world_stats;
//
//

// ---- round 11, lane A: the Graphics Thread and the Map
pub mod fx_world;
pub mod map_more;
pub mod ro_lists;
pub mod ro_misc;
pub mod ro_models;
pub mod ro_raster;
//
//

// ---- round 11, lane B: the Empire Earth directory's managers, the camera, the app captures
pub mod ambient_io;
pub(crate) mod app_direct;
pub(crate) mod app_direct_ops;
pub mod camera_io;
pub mod music_io;
pub mod options;
pub mod preferences;
pub mod stats_capture;
pub mod stats_history;
//
//

// ---- round 11, lane C: Communications, Calamities, Database, Tech Tree, Persistent
pub mod calamity_io;
pub mod msg_host;
pub mod msg_objs;
pub mod net;
pub mod persist_text;
pub mod session_objs;
// ---- game core round 24: the messages' strings and chat lines (were EEMessage.cpp's cases)
pub mod msg_direct;
pub mod server_direct;
pub mod wstr;
//
//

// ---- round 11, lane E: the test drivers, the entry, the world
//
//

// ---- round 12, fork A: the Graphics Thread and the Map (EECore11OpA)
#[cfg(test)]
mod cpp_consts_tests;
//
//

// ---- round 12, fork B: Player, Physics Thread, Data Pre-Loading, Campaign, Random Map (EECore11OpE)
//
//

// ---- round 12, fork C: Communications, Calamities, Database, Tech Tree, Persistent (EECore11OpC)
//
//

// ---- round 12, fork D: the Empire Earth directory (EECore11OpB)
//
/// cbindgen:ignore
pub mod globals;
pub mod posix_main;
pub mod teams;
/// cbindgen:ignore
pub mod window_pump;
//

// ---- round 13, fork A: the Empire Earth directory's start-up, globals and managers (EEStartupOp)
//
pub mod global_objects;
//

// ---- round 13, fork B: the world, the game state, Physics Thread, Player, Random Map, Campaign, Data Pre-Loading (EECore11OpE)
//
//

// ---- round 13, fork C: the test drivers, the actions, the Graphics Thread and the Map (EECore9OpA)
//
pub mod rast;
//

// ---- round 13, fork D: Communications, Persistent, Database, Tech Tree, Calamities, Civilization Builder (EECore11OpC2)
//
//

use ee_base::fs::FileHandle;
use ee_base::fs::ResultCode as _;
use ee_base::math::types::{Ge3DPoint, GeTransformation};

/// The host operations. Each names the C++ it runs (see Empire Earth.cpp for the exact call).
#[repr(u32)]
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum EeGameCpp {
    // Compatibility calls shared by game controllers.
    CommDelete = 3,
    CommDeleteDetached,
    EntryClientStartThreads = 6,
    EntryDeleteCommunicationsKeep,
    OptPlayer,
}

pub use EeGameCpp as O;

/// An object as the host passes it (a C++ pointer; 0 is NULL).
pub type P = usize;

/// Player `pl`'s `mColor` (red, green, blue; its `EeUnitsPlayerObjects` record).
pub fn pcolor(pl: P, sim_world: &ee_sim::World) -> [f32; 3] {
    let c = records::with_player(pl, |p| p.objects.mColor, sim_world);
    [c.red, c.green, c.blue]
}

/// `EEUnit::Reference()` on a unit (its head's counter; were EEContagionManager.cpp's `CgUnitReference`).
pub(crate) fn unit_reference(owner: &dyn ee_sim::world::game_hooks::GameWorld, u: P, sim_world: &mut ee_sim::World) {
    ee_sim::units::cu_fwd_view::unit_reference_in(owner, u as u64, sim_world);
}

/// `EEUnit::Dereference()` on a unit (the count down, or its `LastDereference`; were `CgUnitDereference`).
pub(crate) fn unit_dereference(owner: &dyn ee_sim::world::game_hooks::GameWorld, u: P, sim_world: &mut ee_sim::World) {
    // SAFETY: as `unit_reference`
    ee_sim::units::cu_fwd_view::release_unit_ref_in(owner, u as u64, sim_world)
}

enum HostCmd<'a> {
    FwriteBytes(FileHandle, &'a [u8]),
    #[cfg(not(test))]
    RastClear(
        &'a ee_render::renderer::system::Graphics,
        Option<ee_render::ge::cppobj::SurfaceShell>,
        ee_base::math::types::GeRectangle,
    ),
    #[cfg(not(test))]
    DeleteUiManager(*mut std::ffi::c_void),
    #[cfg(not(test))]
    UiEditorClearSelection,
    MessageShow(&'a std::ffi::CStr, &'a std::ffi::CStr, u32),
}

fn exec_host(cmd: HostCmd<'_>, sim_world: &mut ee_sim::World) -> isize {
    match cmd {
        HostCmd::FwriteBytes(file, bytes) => file.with(|f| f.spec_mut().write_stream(bytes)) as isize,
        #[cfg(not(test))]
        HostCmd::RastClear(graphics, surf, rect) => {
            use ee_render::dx7::gx::RawHost;
            let surface = surf.expect("a surface");
            let surface = surface.surface();
            graphics.with_gx(|gx| surface.fill(gx, &mut RawHost, Some(rect), [0.0; 3], 1.0));
            0
        }
        #[cfg(not(test))]
        HostCmd::DeleteUiManager(mgr) => {
            crate::ui_runtime::ui_make::ui_manager_delete(mgr, sim_world);
            0
        }
        #[cfg(not(test))]
        HostCmd::UiEditorClearSelection => {
            crate::editor::editor_form_ffi::run_form_command(
                crate::editor::editor_form::FormCommand::ClearSelection,
                sim_world,
            );
            0
        }
        HostCmd::MessageShow(title, text, flags) => {
            ee_base::plat_core::message::show_message(title, text, flags);
            0
        }
    }
}

pub(crate) fn message_show(title: &std::ffi::CStr, text: &std::ffi::CStr, flags: u32, sim_world: &mut ee_sim::World) {
    exec_host(HostCmd::MessageShow(title, text, flags), sim_world);
}
pub(crate) fn gfx_resume_pause(resume: bool) {
    #[cfg(not(test))]
    let _ = crate::rts::graphics::request_pause(!resume);
    #[cfg(test)]
    let _ = resume;
}
pub(crate) fn campaign_load_file(campaign: P, file_str: P, err: P, sim_world: &mut ee_sim::World) -> bool {
    crate::campaign::campaign_load(campaign, &wstr::bytes(file_str), err, false, sim_world)
}
pub(crate) fn urandom_int(rng: &mut ee_base::random::LcgRandom, lo: i32, hi: i32) -> i32 {
    rng.generate_int(lo, hi)
}
/// A held surface's reference given back (`surface->Dereference()`), on the graphics thread's terms.
pub(crate) fn release_surface(
    graphics: &ee_render::renderer::system::Graphics,
    surface: ee_render::ge::cppobj::HeldSurface,
) {
    crate::rts::graphics::release(graphics, crate::rts::graphics::Release::Surface(surface));
}

/// Loads or unloads an `EEMedia` handle (`EEGraphicObject` / `EESoundObject` / etc.).
pub(crate) fn media_load(p: P, load: bool) -> i32 {
    crate::preload_media::media_load_inner(p, load)
}

/// Loads or unloads a sound object by sound-table index.
pub(crate) fn sound_object_load(id: i32, load: bool) {
    let s = crate::preload_media::sound_get(id as u32);
    if s != 0 {
        media_load(s, load);
    }
}

/// Only the initialized part of the file can be read, and only during this call.
pub(crate) fn with_mem_bytes<R>(p: FileHandle, read: impl FnOnce(&[u8]) -> R) -> R {
    p.with(|file| read(file.as_memory().expect("a memory file").state().contents()))
}

/// Rewinds an `FSFile` handle to byte offset 0 (`kFileOriginBegin`).
pub(crate) fn cpp_file_rewind(p: FileHandle) {
    let _ = p.set_position(0, 0, false);
}

/// Reads bytes from an `FSFile` handle.
pub(crate) fn cpp_file_read_bytes(p: FileHandle, buf: &mut [u8]) -> i32 {
    p.with(|f| f.as_file_mut().read(buf).code()) as i32
}

/// Writes bytes to an `FSFile` handle.
pub(crate) fn cpp_file_write_bytes(mut p: FileHandle, buf: &[u8]) -> i32 {
    ee_base::fs::FsWrite::write_bytes(&mut p, buf).code()
}

/// Whether the scenario editor brush highlight is shown.
pub(crate) fn brush_highlight_shown() -> bool {
    #[cfg(not(test))]
    {
        crate::editor::editor_form_ffi::editor_snapshot().brush.shown
    }
    #[cfg(test)]
    false
}

/// Whether unit `u` is a complex unit currently marked as a foundation.
pub(crate) fn is_foundation(u: P, sim_world: &ee_sim::World) -> bool {
    let cx = records::complex_of(u, sim_world);
    cx != 0 && crate::gamecpp::records::with_unit(cx, |rec| rec.complex.mIsFoundation, sim_world)
}

/// Sets player `pl`'s color and shade color from the player color table at `color_index`.
pub(crate) fn set_player_color(pl: P, color_index: usize, sim_world: &mut ee_sim::World) {
    let c = ee_data::tables::player_color(color_index, 0);
    records::with_player_mut(
        pl,
        |p| {
            let po = &mut p.objects;
            ee_sim::units::player_rest::set_player_color(&mut po.mColor, &mut po.mShadeColor, c);
        },
        sim_world,
    );
}

/// Writes `bytes` to the `FOpen` stream of a live `FSFileSpec*` (`fwrite`).
pub(crate) fn fwrite_bytes(file: FileHandle, bytes: &[u8], sim_world: &mut ee_sim::World) {
    if !file.is_null() && !bytes.is_empty() {
        exec_host(HostCmd::FwriteBytes(file, bytes), sim_world);
    }
}

/// Generates a uniform float in `[0, 1)` from a live `LcgRandom`.
pub(crate) fn urandom_generate(rng: &mut ee_base::random::LcgRandom) -> f32 {
    rng.generate()
}

/// Current local time of day.
pub(crate) fn time_of_day() -> ee_base::time::TimeOfDay {
    ee_base::time::time_of_day()
}

/// Saves or loads a calamity (`ee_gamecpp_calamity_io`).
pub(crate) fn calamity_io_call(
    db: &ee_sim::tech::calamity_record::Calamities,
    calamity: P,
    file: ee_base::fs::FileHandle,
    loading: bool,
    sim_world: &ee_sim::World,
) -> i32 {
    calamity_io::ee_gamecpp_calamity_io(db, core::ptr::with_exposed_provenance_mut(calamity), file, loading, sim_world)
}

pub fn h(op: O, p: P, a: &[i64]) -> i64 {
    hf(op, p, a, &[])
}

/// An operation with integer and float arguments (retained for external game controllers).
pub fn hf(op: O, p: P, a: &[i64], _f: &[f32]) -> i64 {
    let a0 = a.first().copied().unwrap_or(0);
    match op {
        O::CommDelete | O::EntryDeleteCommunicationsKeep => {
            comm_delete(false);
            0
        }
        O::CommDeleteDetached => {
            comm_delete(true);
            0
        }
        O::EntryClientStartThreads => {
            entry_client_start_threads();
            0
        }
        O::OptPlayer => global_objects::opt_slot(p, a0 as u32) as i64,
    }
}

/// `player->GetName()`: the player's name (empty for no player).
pub fn player_name(pl: P, sim_world: &ee_sim::World) -> Vec<u8> {
    crate::civilization::profile::Text::Name.read(pl as u64, sim_world)
}

pub fn hp(op: O, p: P, a: &[i64]) -> P {
    h(op, p, a) as P
}

/// A pointer to a Rust value the C++ reads or writes for the call's duration (as an argument).
pub fn ptr<T>(x: &mut T) -> i64 {
    x as *mut T as usize as i64
}

/// A pointer to a Rust value the C++ only reads.
pub fn cptr<T>(x: &T) -> i64 {
    x as *const T as usize as i64
}

/// A pointer argument.
pub fn pa(p: P) -> i64 {
    p as i64
}

/// A C++ object the Rust made (its `new` op) and deletes when it goes (its `delete` op, on the object).
pub struct Owned(pub P, O);

impl Owned {
    pub fn new(make: O, delete: O) -> Owned {
        Owned(hp(make, 0, &[]), delete)
    }
}

impl Drop for Owned {
    fn drop(&mut self) {
        h(self.1, self.0, &[]);
    }
}

/// An owned native handle freed by a direct typed Rust drop function.
pub(crate) struct OwnedPtr(pub P, fn(P));

impl OwnedPtr {
    pub(crate) fn new(p: P, free_fn: fn(P)) -> Self {
        Self(p, free_fn)
    }
}

impl Drop for OwnedPtr {
    fn drop(&mut self) {
        (self.1)(self.0);
    }
}

/// A new file spec ([`file_spec_new`]) freed on drop.
pub(crate) struct OwnedSpec(FileHandle);

impl OwnedSpec {
    pub(crate) fn new() -> Self {
        Self(file_spec_new())
    }

    /// The spec's handle (the spec stays this one's).
    pub(crate) fn handle(&self) -> FileHandle {
        self.0
    }
}

impl Drop for OwnedSpec {
    fn drop(&mut self) {
        file_spec_delete(self.0);
    }
}

/// Locks or unlocks `gWorld.mLobbyOptions`'s write lock.
pub(crate) fn entry_options_write_lock(lock: bool, shared: &ee_sim::world::game_hooks::SharedWorld) {
    let l = ts_lock(global_objects::options_lock(records::lobby_options_ptr(shared)));
    if lock {
        l.write_lock();
    } else {
        l.write_unlock();
    }
}

/// Allocates a new `FSArchive` handle.
pub(crate) fn archive_new() -> P {
    #[cfg(not(test))]
    {
        crate::ui_host::fs_direct::archive_new()
    }
    #[cfg(test)]
    0
}

/// Frees an `FSArchive` handle.
pub(crate) fn archive_delete(p: P) {
    #[cfg(not(test))]
    crate::ui_host::fs_direct::archive_delete(p);
    #[cfg(test)]
    let _ = p;
}

/// Allocates a new `FSFileSpec` handle.
pub(crate) fn file_spec_new() -> FileHandle {
    ee_base::fs::path_obj::spec_object_new()
}

/// Frees an `FSFileSpec` or memory file handle (`delete_found_file`; NULL: nothing).
pub(crate) fn file_spec_delete(p: FileHandle) {
    p.free();
}

/// Sets a file spec's volume to the startup volume.
pub(crate) fn set_volume_startup(spec: FileHandle) {
    #[cfg(not(test))]
    crate::ui_host::fs_direct::set_volume_startup(spec);
    #[cfg(test)]
    let _ = spec;
}

/// Allocates a new `UWideString` handle.
pub(crate) fn str_new() -> P {
    Box::into_raw(Box::new(ee_base::ustring::UWideString::new())) as P
}

/// Frees a `UWideString` handle allocated by `str_new`.
pub(crate) fn str_free(p: P) {
    let mut obj = take_boxed::<ee_base::ustring::UWideString>(p);
    wstr::free_wide(&mut obj);
}

/// Loads or unloads a player's class media/buttons.
pub(crate) fn player_class_media(
    owner: &dyn ee_sim::world::game_hooks::GameWorld,
    pl: P,
    class_id: i32,
    op: ee_sim::units::upgrade_media::Request,
    sim_world: &mut ee_sim::World,
) {
    ee_sim::units::upgrade_media::UpgradeRequest::slot(pl as u64, class_id as u32 as usize, op)
        .submit(owner, sim_world);
}

/// Sets `gMouse`'s position and clamps to its bounds.
pub(crate) fn mouse_set_position_xy(x: f32, y: f32) {
    crate::rts::mouse::with(|m| m.set_position(ee_base::math::types::Ge2DPoint { x, y }));
}

/// Quits the data preloading thread.
pub(crate) fn preload_shutdown(preload: &ee_sim::world::preload::PreloadQueue) {
    crate::preload::shutdown(preload);
}

/// Write the same prefix as fputs, bounded by the borrowed string.
pub(crate) fn write_dump_text(file: FileHandle, text: &str, sim_world: &mut ee_sim::World) {
    fwrite_bytes(file, text.split('\0').next().unwrap_or_default().as_bytes(), sim_world);
}

/// Frees `gArtificialIntelligence`.
pub(crate) fn delete_artificial_intelligence() {
    let ptr = globals::swap!(gArtificialIntelligence, core::ptr::null_mut());
    if !ptr.is_null() {
        drop(take_boxed::<u8>(ptr as P));
    }
}

/// Frees `gCheatCodes`.
pub(crate) fn delete_cheat_codes() {
    let ptr = globals::swap!(gCheatCodes, core::ptr::null_mut());
    if !ptr.is_null() {
        let outer = take_boxed::<*mut ee_sim::app::cheats::EeAppCheats>(ptr as P);
        if !(*outer).is_null() {
            drop(take_boxed::<ee_sim::app::cheats::EeAppCheats>(*outer as P));
        }
    }
}

#[repr(C)]
struct OptPlayerObj {
    fields: ee_sim::app::options_fields::EeAppOptionsPlayerFields,
    name: ee_base::ustring::UWideString,
}

/// Allocates a default `EEGameOptionsPlayer` handle.
pub(crate) fn options_player_new() -> P {
    let slot = Box::new(OptPlayerObj {
        fields: crate::app::game_options::player_default(),
        name: ee_base::ustring::UWideString::from_bytes(b""),
    });
    Box::into_raw(slot) as P
}

/// Frees an `EEGameOptionsPlayer` handle.
pub(crate) fn options_player_delete(p: P) {
    if p != 0 {
        drop(take_boxed::<OptPlayerObj>(p));
    }
}

/// Starts the network client threads.
pub(crate) fn entry_client_start_threads() {
    if let Some(c) = net::global().client {
        c.start_threads().ok();
    }
}

/// Replaces `world.mMap`, deleting any previous map.
pub(crate) fn world_set_map(owner: &crate::sim_world::WorldCell, w: P, map: P, sim_world: &mut ee_sim::World) {
    let _ = w;
    let old = records::world_rts(&sim_world.shared).mMap as P;
    if old != 0 {
        app_direct_ops::st_delete_map(owner, old, sim_world);
    }
    records::with_world_rts_mut(&sim_world.shared, |r| r.mMap = core::ptr::with_exposed_provenance_mut(map));
}

pub(crate) use weather::delete_manager as delete_environment;

/// Allocates a new `EEScenarioManager` handle.
pub(crate) fn new_scenario_manager(owner: &crate::sim_world::WorldCell, sim_world: &mut ee_sim::World) -> P {
    #[cfg(test)]
    let _ = owner;
    #[cfg(not(test))]
    {
        app_direct_ops::scenario_manager_new(owner, sim_world) as P
    }
    #[cfg(test)]
    0
}

/// Creates a new client communications object in `gCommunications`.
pub(crate) fn entry_new_client(world_cell: &'static crate::sim_world::WorldCell) {
    session_objs::client_new(world_cell);
}

/// Creates a new server communications object in `gCommunications`.
pub(crate) fn entry_new_server(world_cell: &'static crate::sim_world::WorldCell) {
    let adapter = global_objects::with_settings(|p| p.mNetworkAdapter as u32);
    session_objs::server_new(b"EEName", adapter, 0, 0, true, true, world_cell);
}

/// Deletes `gCommunications` (clearing the global when `detach` is true).
pub(crate) fn comm_delete(detach: bool) {
    let c =
        if detach { globals::swap!(gCommunications, core::ptr::null_mut()) } else { globals::get!(gCommunications) };
    session_objs::comms_delete(c as P);
}

pub(crate) use crate::campaign::{campaign_delete, campaign_new};

/// Deletes `gGraphics`.
pub(crate) fn gfx_delete(sim_world: &mut ee_sim::World) {
    #[cfg(not(test))]
    {
        let ptr = globals::swap!(gGraphics, core::ptr::null_mut());
        if !ptr.is_null() {
            if let Some(graphics) = crate::rts::graphics::GraphicsId::from_raw(ptr as usize) {
                crate::rts::graphics::destruct_direct(graphics, sim_world);
            }
            drop(take_boxed::<crate::rts::graphics::EeRtsGraphicsFields>(ptr as P));
        }
    }
}

/// Computes sound attenuation/pan/pitch at `at` for `volume`.
pub(crate) fn compute_sound(volume: f32, at: [f32; 3], sim_world: &ee_sim::World) -> [f32; 3] {
    ee_sim::units::uu_ffi::compute_sound_in(volume, at, sim_world)
}

/// Sets `gViewport`'s view rectangle.
pub(crate) fn viewport_set_view_rect(
    camera: &ee_sim::world::camera_targets::CameraTargets,
    rect: &ee_base::math::types::GeRectangle,
) {
    let vp = rast::update_game_viewport(|vp| {
        vp.set_view_rectangle(rect);
        *vp
    });
    rast::publish_projection(camera, &vp);
}

pub(crate) enum ColorTarget {
    Display,
    Texture,
}

/// Queries 32-bit support on the selected screen.
pub(crate) fn screen_supports_32(target: ColorTarget, sid: u32) -> bool {
    #[cfg(not(test))]
    {
        rast::rast_on(sid)
            .with_display(|display| match target {
                ColorTarget::Display => display.device32,
                ColorTarget::Texture => display.texture32,
            })
            .unwrap_or(false)
    }
    #[cfg(test)]
    {
        let _ = (target, sid);
        false
    }
}

/// Clears the primary (`secondary=false`) or secondary (`secondary=true`) surface of `screen` to black.
pub(crate) fn rast_clear(
    graphics: &ee_render::renderer::system::Graphics,
    secondary: bool,
    screen: u32,
    rect: &ee_base::math::types::GeRectangle,
    sim_world: &mut ee_sim::World,
) {
    #[cfg(not(test))]
    {
        let r = rast::rast_on(screen);
        let surf = if secondary { r.secondary_surface() } else { r.primary_surface() };
        exec_host(HostCmd::RastClear(graphics, surf, *rect), sim_world);
    }
    #[cfg(test)]
    let _ = (graphics, secondary, screen, rect);
}

/// Loads or unloads a player's unit-class upgrade media.
pub(crate) fn pl_upgrade_media(
    owner: &dyn ee_sim::world::game_hooks::GameWorld,
    pl: P,
    idx: usize,
    load: bool,
    on_demand: i32,
    sim_world: &mut ee_sim::World,
) {
    use ee_sim::units::upgrade_media::Request;
    let request = if load { Request::Load(on_demand) } else { Request::Unload };
    ee_sim::units::upgrade_media::UpgradeRequest::slot(pl as u64, idx, request).submit(owner, sim_world);
}

/// OS window actions on `gGameWindow`: 0=hide, 1=raise, 2=set_fixed_size, 3=text_input_start.
pub(crate) fn window_os_op(op: u8) {
    #[cfg(not(test))]
    {
        let Some(os) = ee_base::plat_winit::GameWindow::current() else { return };
        if globals::get!(gGameWindow).is_null() {
            return;
        }
        match op {
            0 => os.show(false),
            1 => os.raise(),
            2 => os.set_fixed_size(true),
            3 => ee_base::plat_winit::start_text_input(),
            _ => {}
        }
    }
    #[cfg(test)]
    let _ = op;
}

/// Returns a shared reference to a live `ReadWriteLock` handle.
pub(crate) fn ts_lock<'a>(lock: P) -> &'a ee_base::ts::ReadWriteLock {
    records::at_head_mut::<ee_base::ts::ReadWriteLock>(lock, 0)
}

/// The game window's owner: None before the window is made and after it is deleted. `gGameWindow` publishes its
/// key to readers of the legacy slot.
static GAME_WINDOW: std::sync::Mutex<Option<ee_render::ge::game_hosts::OwnedWindow>> = std::sync::Mutex::new(None);

/// `gGameWindow`: the game window, or None before the window is made and after it is deleted.
#[cfg_attr(test, allow(dead_code))]
pub(crate) fn game_window() -> Option<ee_render::ge::cppobj::WindowShell> {
    GAME_WINDOW.lock().unwrap_or_else(|e| e.into_inner()).as_ref().map(|window| window.shell())
}

/// Read both published dimensions without borrowing the window during a platform call.
pub(crate) fn published_window_size() -> Option<(u32, u32)> {
    let owner = GAME_WINDOW.lock().unwrap_or_else(|e| e.into_inner());
    let key = owner.as_ref()?.shell().handle();
    ee_render::ge::smallobj::window_client_size(key)
}

/// Publish the window key in the legacy pointer slot. Consumers only compare the token.
/// The previous owner is returned to the caller for teardown.
#[cfg_attr(test, allow(dead_code))]
pub(crate) fn set_game_window(
    window: Option<ee_render::ge::game_hosts::OwnedWindow>,
) -> Option<ee_render::ge::game_hosts::OwnedWindow> {
    let address = window
        .as_ref()
        .map_or(core::ptr::null_mut(), |window| core::ptr::without_provenance_mut(window.shell().handle()));
    let mut owner = GAME_WINDOW.lock().unwrap_or_else(|e| e.into_inner());
    globals::set!(gGameWindow, address);
    std::mem::replace(&mut *owner, window)
}

/// Reclaims a `Box<T>` previously leaked with `Box::into_raw`.
pub(crate) fn take_boxed<T>(p: P) -> Box<T> {
    // SAFETY: `p` was created by `Box::into_raw::<T>` and is uniquely owned here
    unsafe { Box::from_raw(core::ptr::with_exposed_provenance_mut::<T>(p)) }
}

/// One of the effects' draw queues (`queues_draw`'s pass), named by where in the frame it is drawn.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub(crate) enum EffectQueue {
    /// Pass 2: with the ground shadows.
    Ground,
    /// Pass 3: EEE3DGoal's 2D text overlay (R3.7 in-world 2D), with the unit labels.
    Labels,
    /// Pass 4: with the terrain.
    Terrain,
    /// Pass 5: with the units.
    Units,
    /// Pass 6: with the water.
    Water,
}

impl EffectQueue {
    /// `queues_draw`'s pass number.
    fn pass(self) -> u32 {
        match self {
            Self::Ground => 2,
            Self::Labels => 3,
            Self::Terrain => 4,
            Self::Units => 5,
            Self::Water => 6,
        }
    }
}

/// Draws the effects of `queue` (`queues_draw`) in the graphics system the caller holds. The 3D queues are drawn in
/// the effects' scene block; the labels' queue is 2D and is not.
pub(crate) fn effect_queues_draw_in(g: &mut ee_render::renderer::system::System, queue: EffectQueue) {
    let record = queue != EffectQueue::Labels;
    if record {
        ro_models::held::scene_effects(g, true);
    }
    ee_render::gfx::effect_obj::queues_draw(g, queue.pass());
    if record {
        ro_models::held::scene_effects(g, false);
    }
}

/// Acquires or releases [`crate::sim_world::WorldCell`] for reading.
pub(crate) fn world_read_lock(lock: bool) {
    if !crate::sim_world::is_lock_ready() {
        return;
    }
    if lock {
        crate::sim_world::read_lock();
    } else {
        crate::sim_world::read_unlock();
    }
}

/// Acquires or releases [`crate::sim_world::WorldCell`] for writing.
pub(crate) fn world_write_lock(lock: bool) {
    if !crate::sim_world::is_lock_ready() {
        return;
    }
    // Paired legacy calls can run inside a command that already owns the
    // writer. Only the outer owner may release it. A read guard alone still
    // cannot be upgraded to a writer.
    thread_local! {
        static NESTED_WRITES: std::cell::Cell<usize> = const { std::cell::Cell::new(0) };
    }
    if lock {
        if crate::sim_world::held_depths().1 != 0 {
            NESTED_WRITES.with(|depth| depth.set(depth.get() + 1));
        } else {
            crate::sim_world::write_lock();
        }
    } else if NESTED_WRITES.with(|depth| depth.get() != 0) {
        NESTED_WRITES.with(|depth| depth.set(depth.get() - 1));
    } else {
        crate::sim_world::write_unlock();
    }
}

/// RAII shared read guard on [`crate::sim_world::WorldCell`]: acquires a read lock only when the
/// lock is active and the calling thread does not already hold a read or write guard on `World`.
pub(crate) struct WorldReadGuard {
    acquired: bool,
}

impl WorldReadGuard {
    pub(crate) fn acquire() -> Self {
        if !crate::sim_world::is_lock_ready() || crate::sim_world::is_locked_on_current_thread() {
            return Self { acquired: false };
        }
        crate::sim_world::read_lock();
        Self { acquired: true }
    }
}

impl Drop for WorldReadGuard {
    fn drop(&mut self) {
        if self.acquired {
            crate::sim_world::read_unlock();
        }
    }
}

/// Runs `f` while holding a scoped shared read guard on `World`.
pub(crate) fn with_world_read_lock<R>(f: impl FnOnce() -> R) -> R {
    let _guard = WorldReadGuard::acquire();
    f()
}

/// `gOrthographicView`.
pub(crate) fn orthographic() -> bool {
    global_objects::with_settings(|p| p.mB5D6)
}

/// `unit->GetUnitID()` (0 for no unit).
pub(crate) fn unit_id(unit: P, sim_world: &ee_sim::World) -> i64 {
    if unit == 0 {
        0
    } else {
        records::with_unit_in(unit, |u| u.rts.mUnitID as i64, sim_world)
    }
}

/// `player->GetPlayerID()`.
pub(crate) fn player_id(pl: P, sim_world: &ee_sim::World) -> i64 {
    i64::from(records::player_id(pl, sim_world))
}

/// `EEUnitCast<EEComplexUnit>(u)`.
pub(crate) fn complex_cast(u: P, sim_world: &ee_sim::World) -> P {
    complex_cast_in(u, sim_world)
}
pub(crate) fn complex_cast_in(u: P, sim_world: &ee_sim::World) -> P {
    if u == 0 {
        return 0;
    }
    let kind = records::with_unit_in(u, |unit| unit.rts.mObjectKind.mValue as usize, sim_world);
    if ee_sim::units::kinds::EE_UNIT_OBJECT_KINDS[kind] & ee_sim::units::kinds::EE_OBJECT_KIND_COMPLEX_UNIT != 0 {
        u
    } else {
        0
    }
}

/// `unit->GetUnitClass()`'s record.
pub(crate) fn unit_class_of<'a>(
    unit: P,
    sim_world: &ee_sim::World,
) -> &'a ee_sim::world::unit_class_fields::EeUnitsUnitClassFields {
    records::uc(records::unit_class(unit, sim_world))
}

/// `cx->mGoalQueues[index].mGoals`.
pub(crate) fn with_goal_queue<R>(
    _owner: &dyn ee_sim::world::game_hooks::GameWorld,
    cx: P,
    index: usize,
    read: impl FnOnce(&ee_sim::units::goals::EeUnitsGoalQueue) -> R,
    sim_world: &ee_sim::World,
) -> R {
    ee_sim::units::goals::with_queue_in(sim_world, cx as u64, index, read).expect("live unit goal queue")
}

pub(crate) fn goal_kind(goal: P, sim_world: &ee_sim::World) -> u8 {
    ee_sim::units::goal_obj::goal_kind_at_in(sim_world, goal)
}

/// `EERustGoalCast(goal, kind)`: returns `goal` when it is of `kind`, else 0.
pub(crate) fn goal_cast(
    _owner: &dyn ee_sim::world::game_hooks::GameWorld,
    goal: P,
    kind: u8,
    sim_world: &ee_sim::World,
) -> P {
    if goal != 0 && goal_kind(goal, sim_world) == kind {
        goal
    } else {
        0
    }
}

/// A packed snapshot of a locked 32-bit GE surface.
pub(crate) fn surface_pixels(
    graphics: &ee_render::renderer::system::Graphics,
    surface: ee_render::ge::cppobj::SurfaceShell,
) -> Option<Vec<u32>> {
    #[cfg(not(test))]
    {
        crate::rts::ge_direct::surf_pixels(graphics, surface)
    }
    #[cfg(test)]
    {
        let _ = (graphics, surface);
        None
    }
}

/// Render target pixel format (`ge_direct::desc(render_target(screen)).mPixelFormat`).
pub(crate) fn target_pixel_format(screen: u32) -> ee_render::gestate::PixelFormatId {
    #[cfg(not(test))]
    {
        let rt = rast::rast_on(screen).render_target().expect("a render target");
        crate::rts::ge_direct::desc(rt).mPixelFormat
    }
    #[cfg(test)]
    {
        let _ = screen;
        ee_render::gestate::PixelFormatId::A8R8G8B8
    }
}

/// Render target pixel depth (`ge_direct::desc(render_target(screen)).mPixelDepth`).
pub(crate) fn target_pixel_depth(screen: u32) -> i64 {
    #[cfg(not(test))]
    {
        let rt = rast::rast_on(screen).render_target().expect("a render target");
        crate::rts::ge_direct::desc(rt).mPixelDepth as i64
    }
    #[cfg(test)]
    {
        let _ = screen;
        0
    }
}

/// Rewinds a live `MemoryFile` to byte offset 0.
pub(crate) fn mem_file_rewind(file: FileHandle) {
    let _ = file.with(|f| f.as_memory_mut().expect("a memory file").state_mut().set_position(0, 0));
}

/// Copies an `EEGameOptionsPlayer` slot (`fields` + `mName`).
pub(crate) fn opt_player_assign(dst: P, src: P) {
    {
        let value = crate::gamecpp::records::options_player(src);
        crate::gamecpp::records::edit_options_player(dst, |r| *r = value);
    }
    wstr::assign_from(global_objects::opt_player_name(dst), global_objects::opt_player_name(src));
}

/// Posts an action to the event/screen dispatcher (`es_direct::post_action`).
pub(crate) fn post_action(action: P, sim_world: &mut ee_sim::World) {
    #[cfg(not(test))]
    crate::editor::es_direct::post_action(action, sim_world);
    #[cfg(test)]
    let _ = action;
}

/// Binds an archive to a file spec (`fs_direct::archive_set`).
pub(crate) fn archive_set(archive: P, file: FileHandle) {
    #[cfg(not(test))]
    crate::ui_host::fs_direct::archive_set_file(archive, file);
    #[cfg(test)]
    let _ = (archive, file);
}

/// Sets a file spec's directory to `<startup> + tail` (`fs_direct::set_directory_startup`).
pub(crate) fn set_directory_startup(spec: FileHandle, tail: &[u8]) {
    #[cfg(not(test))]
    crate::ui_host::fs_direct::set_directory_startup(spec, tail);
    #[cfg(test)]
    let _ = (spec, tail);
}

/// Returns the scenario editor form handle (0 when absent or under tests).
pub(crate) fn editor_form() -> P {
    #[cfg(not(test))]
    {
        crate::ui_runtime::ui_objects::editor_form() as usize
    }
    #[cfg(test)]
    0
}

/// Constructs `gMouse` (`ge_direct::mouse_new`).
pub(crate) fn mouse_new() {
    #[cfg(not(test))]
    crate::rts::ge_direct::mouse_new();
}

/// Destroys `gMouse` (`ge_direct::mouse_delete`).
pub(crate) fn mouse_delete() {
    #[cfg(not(test))]
    crate::rts::ge_direct::mouse_delete();
}

/// Creates `gUIManager`.
pub(crate) fn new_ui_manager(
    owner: &'static crate::sim_world::WorldCell,
    session: std::sync::Arc<ee_sim::world::game_hooks::SharedWorld>,
    sim_world: &mut ee_sim::World,
) {
    #[cfg(test)]
    let _ = (owner, session);
    #[cfg(not(test))]
    {
        let mgr = crate::ui_runtime::ui_make::ui_manager_new(owner, session, sim_world);
        globals::set!(gUIManager, mgr);
    }
}

/// Deletes `gUIManager`.
pub(crate) fn delete_ui_manager(sim_world: &mut ee_sim::World) {
    #[cfg(not(test))]
    {
        let mgr = globals::gUIManager.swap(core::ptr::null_mut(), core::sync::atomic::Ordering::Relaxed);
        exec_host(HostCmd::DeleteUiManager(mgr), sim_world);
    }
}

/// Clears the scenario editor selection if active.
pub(crate) fn ui_editor_clear_selection(sim_world: &mut ee_sim::World) {
    #[cfg(not(test))]
    {
        exec_host(HostCmd::UiEditorClearSelection, sim_world);
    }
}

/// Sets a player's civilization name from a `UWideString` handle and marks it modified.
pub(crate) fn pl_civ_set_name(pl: P, name: P, sim_world: &mut ee_sim::World) {
    let name = wstr::bytes(name);
    crate::civilization::profile::Change::Civilization(&name).apply(pl as u64, sim_world);
}

/// Copies a player's `mHumanName` into `dst` (`UWideString` handle).
pub(crate) fn human_get_name(pl: P, dst: P) {
    let names = records::at_head_mut::<ee_sim::units::player_objects::EeUnitsPlayerNames>(
        ee_sim::units::player_objects::names_of(pl as u64) as P,
        0,
    );
    wstr::assign(dst, names.mHumanName.bytes());
}

/// Assigns a player's `mHumanName` from `src` (`UWideString` handle).
pub(crate) fn human_set_name(pl: P, src: P) {
    let names = records::at_head_mut::<ee_sim::units::player_objects::EeUnitsPlayerNames>(
        ee_sim::units::player_objects::names_of(pl as u64) as P,
        0,
    );
    names.mHumanName.assign_bytes(&wstr::bytes(src));
}

/// `((FSFileSpec*)spec)->SetFile(name)` (the spec's record, ee_base fs spec.rs).
pub(crate) fn spec_set_file(spec: FileHandle, name: &[u8]) {
    spec.with(|f| f.spec_mut().file.assign_bytes(name));
}

/// `spec->SetDirectory(gStartupDirectory + subdir)`.
pub(crate) fn spec_set_startup_dir(spec: FileHandle, subdir: &[u8]) {
    let mut dir = ee_base::ustring::startup_path(true).bytes().to_vec();
    dir.extend_from_slice(subdir);
    spec.with(|f| f.spec_mut().directory.assign_bytes(&dir));
}

/// `((FSFileSpec*)spec)->Create()`.
pub(crate) fn spec_create(spec: FileHandle) {
    let _ = spec.create();
}

/// A transformation's position.
pub fn position(t: &GeTransformation) -> Ge3DPoint {
    Ge3DPoint::new(t.x(), t.y(), t.z())
}

/// `SetX`, `SetY`, `SetZ` of a transformation.
pub fn set_position(t: &mut GeTransformation, x: f32, y: f32, z: f32) {
    t.m[0][3] = x;
    t.m[1][3] = y;
    t.m[2][3] = z;
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_positions_are_column_three() {
        let mut t = GeTransformation::IDENTITY;
        set_position(&mut t, 1.0, 2.0, 3.0);
        assert_eq!(position(&t), Ge3DPoint::new(1.0, 2.0, 3.0));
        assert_eq!(t.m[3], [0.0, 0.0, 0.0, 1.0]);
        let mut x = 5i32;
        assert_eq!(ptr(&mut x) as usize, &x as *const i32 as usize);
    }

    #[test]
    #[should_panic(expected = "no C++")]
    fn a_host_call_in_a_test_is_a_bug() {
        crate::gamecpp::gameops_direct::world_addr(0, &[], &[]);
    }
}
