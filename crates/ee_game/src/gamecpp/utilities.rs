//! The game's helpers (game core lane, round 10, lane D; was EEGameUtilities.cpp's bodies): the local player's
//! sound, the load or sync failure's report (with the game state's checksum), the display devices' list, a graphic
//! object's frame sound, the camera-space point, the click confirmation effect, the ground or tile under a screen
//! point, the first selected unit and leaving the game. Each C++ call or member is a one-statement case of
//! EEGameUtilities.cpp's `EECore10OpD`.
//!
//! None of it is simulation code: the sounds, the report, the devices, the camera point and the effects run on the
//! UI and graphics threads (only a live game reaches them: the tour).
#![allow(clippy::not_unsafe_ptr_arg_deref, clippy::missing_safety_doc)]

use std::ffi::CStr;

use ee_base::error::checksum::ErrorChecksum;
use ee_base::math::types::{Ge2DPoint, Ge3DPoint};

use super::P;

/// `kGraphicEffectCommandConfirmationMouseClickNoUnit`, `...Unit`.
const EFFECT_CLICK_NO_UNIT: i64 = 0xd1;
const EFFECT_CLICK_UNIT: i64 = 0xd3;
/// `kServerStateOpen`, `kServerStateRunning`, `kServerStatePaused`.
const SERVER_OPEN: i64 = 0;
const SERVER_RUNNING: i64 = 3;
const SERVER_PAUSED: i64 = 4;
/// The video memory assumed at least (three buffers of 640 x 480 x 16 bits, about).
const VIDEO_MEMORY_MINIMUM: u32 = 0x3e8000;

/// `GEVideoMode`.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct EeGamecppVideoMode {
    pub width: u32,
    pub height: u32,
    pub refresh_rate: u32,
    pub bit_count: u32,
    pub pixel_format: ee_render::gestate::PixelFormatId,
}

impl From<ee_render::dx7::screen::VideoMode> for EeGamecppVideoMode {
    fn from(mode: ee_render::dx7::screen::VideoMode) -> Self {
        Self {
            width: mode.mWidth,
            height: mode.mHeight,
            refresh_rate: mode.mRefreshRate,
            bit_count: mode.mBitCount,
            pixel_format: mode.mPixelFormat,
        }
    }
}

#[cfg(test)]
fn c_string(bytes: &[u8]) -> std::ffi::CString {
    let end = bytes.iter().position(|&b| b == 0).unwrap_or(bytes.len());
    std::ffi::CString::new(&bytes[..end]).unwrap_or_default()
}

/// Adds `gWorld.Checksum` and the UI's random seed to `checksum`.
pub(crate) fn world_checksum(checksum: &mut ErrorChecksum, sim_world: &ee_sim::World) {
    #[cfg(not(test))]
    {
        crate::rts::world::ffi::checksum_direct(super::records::world_handle(&sim_world.shared), checksum, sim_world);
        let seed = super::records::user_interface().seed();
        checksum.add(b"EEWorld", seed);
    }
    #[cfg(test)]
    let _ = checksum;
}

/// The text a report appends after the checksum: `ok`, else whether the errors are listed (verbose) or not.
pub fn checksum_verdict(ok: bool, verbose: bool) -> &'static [u8] {
    if ok {
        b" (checksum OK)"
    } else if verbose {
        b" (wrong checksum, see error log)"
    } else {
        b" (wrong checksum, game saved in release so extended info not available)"
    }
}

/// `EEReportLoadFailure`: the message in the main game form; with a checksum, the game state's checksum (under the
/// world's read lock when asked) and whether it matches `expected`, its differences logged in verbose mode.
pub fn report_load_failure(message: &CStr, lock: bool, expected: Option<&ErrorChecksum>, sim_world: &ee_sim::World) {
    let mut text = message.to_bytes().to_vec();
    if let Some(expected) = expected {
        let verbose = expected.verbose;
        let mut state = ErrorChecksum::new(verbose);
        if lock {
            super::world_read_lock(true);
        }
        world_checksum(&mut state, sim_world);
        if lock {
            super::world_read_lock(false);
        }
        let total = state.total();
        text.extend_from_slice(format!(" Game state checksum: {total} ").as_bytes());
        let (ok, errors) = expected.compare(&state);
        text.extend_from_slice(checksum_verdict(ok, verbose));
        if !ok {
            let mut debug = text.clone();
            if verbose {
                debug.extend_from_slice(b" (wrong checksum, see following errors)\r\n");
            }
            debug_out(&debug);
            if verbose {
                for err in &errors {
                    debug_out(err);
                }
                debug_out(b"End checksum errors");
            }
        }
    }
    if crate::ui_runtime::ui_objects::ready_manager().is_some() {
        #[cfg(not(test))]
        {
            let end = text.iter().position(|&b| b == 0).unwrap_or(text.len());
            // The diagnostic list is hidden. Only the load-failure line (0x1c) ever receives text.
            crate::iced_ui::hud_model::record_label(crate::iced_ui::hud::CTL_ERROR_LOG, &text[..end]);
        }
    }
}

fn debug_out(text: &[u8]) {
    let end = text.iter().position(|&b| b == 0).unwrap_or(text.len());
    ee_base::error::debug_out(&text[..end]);
}

/// Whether a video mode is listed: 16 bits (32 when the screen supports it), at least 640 x 480, not the last
/// mode's size and depth again.
pub fn mode_listed(mode: &EeGamecppVideoMode, last: &EeGamecppVideoMode, supports_32: bool) -> bool {
    (mode.bit_count == 16 || (mode.bit_count == 32 && supports_32))
        && mode.width >= 640
        && mode.height >= 480
        && (mode.bit_count != last.bit_count || mode.height != last.height || mode.width != last.width)
}

/// Whether three buffers of the mode fit the video memory (when it is known).
pub fn mode_fits(mode: &EeGamecppVideoMode, memory: Option<u32>) -> bool {
    match memory {
        Some(m) => m >= (mode.bit_count / 8).wrapping_mul(mode.height).wrapping_mul(mode.width).wrapping_mul(3),
        None => true,
    }
}

/// A mode's name ("640 x 480 x 16 Bit").
pub fn mode_name(mode: &EeGamecppVideoMode) -> String {
    format!("{} x {} x {} Bit", mode.width, mode.height, mode.bit_count)
}

/// A listed mode of a display screen (the original's `EEDisplayMode`: the settings' line, the mode, its index).
pub struct DisplayMode {
    pub name: Vec<u8>,
    pub mode: EeGamecppVideoMode,
    pub index: u32,
}

/// A screen of a display rasterizer (`EEDisplayScreen`): its name, listed modes and `GERasterizer` screen index.
pub struct DisplayScreen {
    pub name: Vec<u8>,
    pub modes: Vec<DisplayMode>,
    pub index: u32,
}

/// A rasterizer that activates (`EEDisplayRasterizer`): its name, screens and `GERasterizer` index.
pub struct DisplayRasterizer {
    pub name: Vec<u8>,
    pub screens: Vec<DisplayScreen>,
    pub index: u32,
}

/// The display devices (the original's `gDisplayRasterizers`, LLE/UI round 11: Rust's whole).
static DISPLAY: std::sync::Mutex<Vec<DisplayRasterizer>> = std::sync::Mutex::new(Vec::new());

/// The display devices handed to `f`.
pub fn display_list<R>(f: impl FnOnce(&mut Vec<DisplayRasterizer>) -> R) -> R {
    f(&mut DISPLAY.lock().unwrap_or_else(|e| e.into_inner()))
}

/// `gDisplayRasterizers.clear()`.
pub fn display_clear() {
    display_list(|d| d.clear());
}

/// `EEEnumerateDisplayDevices`: every rasterizer that activates, its screens, and their 16-bit (and supported
/// 32-bit) modes of at least 640 x 480 whose three buffers fit the video memory; nothing while one is active.
pub fn enumerate_display_devices(graphics: &ee_render::renderer::system::Graphics) {
    let mut last = EeGamecppVideoMode {
        pixel_format: ee_render::gestate::PixelFormatId::A8R8G8B8,
        ..EeGamecppVideoMode::default()
    };
    use ee_render::ge::rastobj::{active, list};
    if active().is_some() {
        return;
    }
    display_clear();
    for i in 0..list::count() as i64 {
        let rasterizer = list::get(i as usize);
        if graphics.with_gx(|gx| super::rast::rast_of(rasterizer, 0).activate(gx)) != 0 {
            continue;
        }
        let name = super::rast::rast_of(rasterizer, 0).name();
        let mut screens = Vec::new();
        for j in 0..super::rast::rast_of(rasterizer, 0).screen_count() as i64 {
            let on_screen = super::rast::rast_of(rasterizer, j as u32);
            let (name, supports_32, modes) = super::gfxops_direct::dx7_screen_info(on_screen);
            let mut screen = DisplayScreen { name, modes: Vec::new(), index: j as u32 };
            let memory = graphics.with_gx(|gx| on_screen.total_video_memory(gx));
            let known = memory.is_some();
            let memory = memory.unwrap_or(0).max(VIDEO_MEMORY_MINIMUM);
            for (k, mode) in modes {
                if mode_listed(&mode, &last, mode.bit_count == 32 && supports_32)
                    && mode_fits(&mode, known.then_some(memory))
                {
                    screen.modes.push(DisplayMode { name: mode_name(&mode).into_bytes(), mode, index: k });
                }
                last = mode;
            }
            screens.push(screen);
        }
        display_list(|d| d.push(DisplayRasterizer { name, screens, index: i as u32 }));
        graphics.with_gx(|gx| super::rast::rast_of(rasterizer, 0).deactivate(gx));
    }
}

/// The volume, pan and pitch of a sound at a location (falloff 4).
fn parameters(
    sound: ee_sim::world::unit_class_fields::SoundObjectHandle,
    location: &Ge3DPoint,
    sim_world: &ee_sim::World,
) -> [f32; 3] {
    let volume = crate::gamecpp::gameops_direct::so_volume(sound);
    super::compute_sound(volume, [location.x, location.y, location.z], sim_world)
}

/// `PlayAnimationSound`: an animation frame's sound at a location started, restarted or updated; the referenced
/// instance now playing (the given one when nothing changes).
pub fn play_animation_sound(
    loc: &Ge3DPoint,
    go: P,
    animation: i32,
    node: P,
    frame: u32,
    start: bool,
    sim_world: &ee_sim::World,
) -> P {
    let mut result = node;
    if node != 0 {
        ee_audio::sound::objects::node_reference(node);
    }
    let anim = animation as usize;
    // the manager and the node (`None` without either: the C++ answered the defaults)
    let playing = ee_audio::sound::managerobj::current().zip(ee_audio::sound::managerobj::Node::from_raw(node));
    let node_sample = || playing.and_then(|(m, n)| m.node_sample_id(n)).unwrap_or(u32::MAX) as i64;
    let node_looping = || playing.and_then(|(m, n)| m.node_is_looping(n)).unwrap_or(false);
    let set_parameters = |[v, pan, pitch]: [f32; 3]| {
        if let Some((m, n)) = playing {
            let _ = m.node_set_parameters(n, v, pan, pitch);
        }
    };
    let Some(Some([(first, first_frame), (second, second_frame)])) = crate::preload_media::with_graphic(go, |record| {
        Some([
            (*record.mSounds1.get(anim)?, record.fields.mSound1Frames[anim]),
            (record.mSounds2[anim], record.fields.mSound2Frames[anim]),
        ])
        .map(|sounds| {
            sounds.map(|(sound, frame)| (ee_sim::world::unit_class_fields::SoundObjectHandle::from_raw(sound), frame))
        })
    }) else {
        return result;
    };
    if start {
        let sound = if frame == first_frame {
            first
        } else if frame != second_frame {
            return result;
        } else {
            second
        };
        if sound.is_null() {
            return result;
        }
        if super::app_direct::sound_sample(sound) == node_sample() {
            let [v, pan, pitch] = parameters(sound, loc, sim_world);
            if node_looping() {
                set_parameters([v, pan, pitch]);
                return result;
            }
            if node != 0 {
                ee_audio::sound::objects::node_dereference(node);
            }
            result = crate::gamecpp::gameops_direct::so_play_node(sound, [v, pan, pitch]);
        } else {
            let finish = !node_looping();
            if let Some((m, n)) = playing {
                m.stop_node(n, finish);
            }
            // the reference taken above dropped, as the same-sample branch does
            if node != 0 {
                ee_audio::sound::objects::node_dereference(node);
            }
            let [v, pan, pitch] = parameters(sound, loc, sim_world);
            result = crate::gamecpp::gameops_direct::so_play_node(sound, [v, pan, pitch]);
        }
    } else if node != 0 {
        let sample = node_sample();
        let mut sound = first;
        if sound.is_null() || sample != super::app_direct::sound_sample(sound) {
            sound = second;
            if sound.is_null() || sample != super::app_direct::sound_sample(sound) {
                sound = ee_sim::world::unit_class_fields::SoundObjectHandle::NONE;
            }
        }
        if !sound.is_null() {
            set_parameters(parameters(sound, loc, sim_world));
        }
    }
    result
}

/// `EEOrderAtCursor`: the click confirmation at the ground point under the cursor.
pub fn order_at_cursor(
    owner: &crate::sim_world::WorldCell,
    session: &ee_sim::world::game_hooks::SharedWorld,
    screen: &Ge2DPoint,
    unit: P,
    sim_world: &mut ee_sim::World,
) {
    let point = point_unit_or_tile(*screen, true, sim_world).position;
    make_click_effect(owner, session, &point, unit, sim_world);
}

/// `EEMakeCalamityEffect`: the local-only click confirmation on a unit or on the ground.
pub fn make_click_effect(
    _owner: &crate::sim_world::WorldCell,
    session: &ee_sim::world::game_hooks::SharedWorld,
    location: &Ge3DPoint,
    u: P,
    sim_world: &mut ee_sim::World,
) {
    let mut at = *location;
    let graphic = if u == 0 {
        let graphic = session.graphic_effects.id(EFFECT_CLICK_NO_UNIT as u32);
        at.z = super::map::terrain_in(sim_world).mesh_z(at.x, at.y);
        graphic
    } else {
        let graphic = session.graphic_effects.id(EFFECT_CLICK_UNIT as u32);
        let target = if crate::gamecpp::gameops_direct::has_tile_node(u, sim_world) {
            crate::gamecpp::records::complex_of_in(u, sim_world)
        } else {
            u
        };
        at = crate::gamecpp::gameops_direct::unit_position(target, sim_world);
        graphic
    };
    let made = super::fx_world::create(
        graphic,
        super::fx_world::EffectSite::UnitToPoint { unit: u as u64, at, goal_index: 0 },
        sim_world,
    );
    let flare = super::fx_world::find(made.handle.unwrap_or(0), sim_world);
    let local = crate::gamecpp::map::local_player(sim_world);
    let id = super::records::player_rts(local, sim_world).mPlayerID;
    super::fx_world::set_local(flare, id as i32);
}

/// `EEGetFirstSelectedUnit`: the local player's first selected unit; None when nothing is selected.
pub fn first_selected_unit(
    _owner: &dyn ee_sim::world::game_hooks::GameWorld,
    sim_world: &ee_sim::World,
) -> Option<u64> {
    let player = crate::gamecpp::map::local_player(sim_world);
    super::message::with_selected_members(player, |members| members.first().copied(), sim_world)
}

/// A miss still has a position and may have a closest tile. Only a direct
/// intersection with a playable tile counts as a hit.
pub(crate) struct GroundPick<'w, T> {
    pub hit: bool,
    pub position: T,
    pub tile: Option<&'w ee_sim::world::Tile>,
}

fn resolve_ground_pick<T>(
    world: &ee_sim::World,
    (key, position): (P, Option<T>),
    closest: impl FnOnce() -> (P, T),
) -> GroundPick<'_, T> {
    if let Some((position, tile)) = position.zip(world.tile_by_handle(key as u64)) {
        return GroundPick { hit: true, position, tile: Some(tile) };
    }
    let (key, position) = closest();
    GroundPick { hit: false, position, tile: world.tile_by_handle(key as u64) }
}

pub(crate) fn point_tile_xy(screen: Ge2DPoint, water: bool, world: &ee_sim::World) -> GroundPick<'_, [i32; 2]> {
    point_tile_xy_on(super::map::map_in(world), screen, water, world)
}

pub(super) fn point_tile_xy_on(
    map: P,
    screen: Ge2DPoint,
    water: bool,
    world: &ee_sim::World,
) -> GroundPick<'_, [i32; 2]> {
    let (key, position) = super::map_more::pick_tile(map, screen, water, world);
    resolve_ground_pick(world, (key, position.map(|(x, y)| [x, y])), || {
        let (tile, x, y) = super::map::closest_tile(map, screen, world);
        (tile, [x, y])
    })
}

/// On a miss use the centre of the closest tile at terrain height.
pub(crate) fn point_unit_or_tile(screen: Ge2DPoint, water: bool, world: &ee_sim::World) -> GroundPick<'_, Ge3DPoint> {
    point_unit_or_tile_on(super::map::map_in(world), screen, water, world)
}

pub(super) fn point_unit_or_tile_on(
    map: P,
    screen: Ge2DPoint,
    water: bool,
    world: &ee_sim::World,
) -> GroundPick<'_, Ge3DPoint> {
    resolve_ground_pick(world, super::map_more::location_at(map, screen, water, world), || {
        let (tile, x, y) = super::map::closest_tile(map, screen, world);
        let px = x as f32 + 0.5;
        let py = y as f32 + 0.5;
        let pz = crate::rts::map::read_terrain(map, |t| t.mesh_z(px, py), world);
        (tile, Ge3DPoint::new(px, py, pz))
    })
}

/// `EEExitGame`: a client removes itself (the server lost) or tells the server; the server posts the removal of
/// every player when the game is open, running or paused.
pub fn exit_game(sim_world: &mut ee_sim::World) {
    if super::net::global().is_client() {
        if super::net::global().client.and_then(|c| c.connection()).is_some_and(|c| c != 0) {
            if super::session_objs::with_current_client(|t| t.mIsServerLost) {
                let me = crate::gamecpp::records::world_fields(&sim_world.shared).mCurrentPlayer;
                super::session_objs::remove_player(me as u8, false, false, true, sim_world);
            } else {
                let val: u32 = 1;
                let msg = crate::lle::nemsg::make_fixed(36, &[val]);
                super::net::global().local_input(msg, 0xff).ok();
            }
        }
    } else {
        let state = super::net::global().sv_get(ee_net::net::ffi_server::EeNetSvGet::GameState) as i64;
        if state == SERVER_OPEN || state == SERVER_RUNNING || state == SERVER_PAUSED {
            let action = super::app_direct::remove_player_action(0xfe, true);
            super::post_action(action, sim_world);
            super::game_actions_cpp_host::release(action, sim_world);
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn direct_pick_keeps_the_original_tile_when_a_replacement_map_is_staged() {
        let mut world = ee_sim::World::new();
        let mut map = Box::new(ee_sim::world::Map::new(1.0));
        world.name_map(&mut map);
        map.reserve_tiles(1);
        let (_, key) = map.take_next_tile(3.0).unwrap();
        world.install_map(map);
        world.install_map(Box::new(ee_sim::world::Map::new(1.0)));
        let pick = resolve_ground_pick(&world, (key as P, Some([2, 4])), || panic!("unexpected fallback"));
        assert!(pick.hit);
        assert_eq!(pick.position, [2, 4]);
        assert_eq!(pick.tile.unwrap().as_handle(), key);
    }

    #[test]
    fn mesh_intersection_outside_the_grid_uses_the_closest_tile_but_reports_a_miss() {
        let mut world = ee_sim::World::new();
        let mut map = Box::new(ee_sim::world::Map::new(1.0));
        world.name_map(&mut map);
        map.reserve_tiles(1);
        let (_, key) = map.take_next_tile(3.0).unwrap();
        world.install_map(map);
        let pick = resolve_ground_pick(&world, (0, Some([-1, 0])), || (key as P, [0, 0]));
        assert!(!pick.hit);
        assert_eq!(pick.position, [0, 0]);
        assert_eq!(pick.tile.unwrap().height(), 3.0);

        let empty = resolve_ground_pick(&world, (0, None), || (0, [3, 5]));
        assert!(!empty.hit);
        assert!(empty.tile.is_none());
        assert_eq!(empty.position, [3, 5]);
    }

    fn mode(width: u32, height: u32, bit_count: u32) -> EeGamecppVideoMode {
        EeGamecppVideoMode { width, height, bit_count, ..EeGamecppVideoMode::default() }
    }

    #[test]
    fn the_listed_modes_are_the_cpps() {
        let none = EeGamecppVideoMode::default();
        assert!(mode_listed(&mode(640, 480, 16), &none, false));
        assert!(!mode_listed(&mode(640, 480, 32), &none, false));
        assert!(mode_listed(&mode(640, 480, 32), &none, true));
        assert!(!mode_listed(&mode(320, 240, 16), &none, false));
        assert!(!mode_listed(&mode(800, 600, 16), &mode(800, 600, 16), false));
        assert!(mode_fits(&mode(800, 600, 16), Some(VIDEO_MEMORY_MINIMUM)));
        assert!(!mode_fits(&mode(1600, 1200, 32), Some(VIDEO_MEMORY_MINIMUM)));
        assert!(mode_fits(&mode(1600, 1200, 32), None));
        assert_eq!(mode_name(&mode(1024, 768, 32)), "1024 x 768 x 32 Bit");
        assert_eq!(std::mem::size_of::<EeGamecppVideoMode>(), 5 * std::mem::size_of::<u32>());
    }

    #[test]
    fn the_report() {
        assert_eq!(checksum_verdict(true, true), b" (checksum OK)");
        assert_eq!(checksum_verdict(false, true), b" (wrong checksum, see error log)");
        assert_eq!(c_string(b"a\0b").as_bytes(), b"a");
    }
}
