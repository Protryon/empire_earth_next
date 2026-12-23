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
use ee_sim::ids::UnitHandleKey;

/// `kGraphicEffectCommandConfirmationMouseClickNoUnit`, `...Unit`.
const EFFECT_CLICK_NO_UNIT: i64 = 0xd1;
const EFFECT_CLICK_UNIT: i64 = 0xd3;
/// `kServerStateOpen`, `kServerStateRunning`, `kServerStatePaused`.
const SERVER_OPEN: i64 = 0;
const SERVER_RUNNING: i64 = 3;
const SERVER_PAUSED: i64 = 4;
/// The renderer's name and the display's in the settings' lists: there is one of each.
pub const RENDERER_NAME: &str = "Direct3D Hardware TnL";
pub const DISPLAY_NAME: &str = "wgpu display";

#[cfg(test)]
fn c_string(bytes: &[u8]) -> std::ffi::CString {
    let end = bytes.iter().position(|&b| b == 0).unwrap_or(bytes.len());
    std::ffi::CString::new(&bytes[..end]).unwrap_or_default()
}

/// Adds `gWorld.Checksum` and the UI's random seed to `checksum`.
pub(crate) fn world_checksum(checksum: &mut ErrorChecksum, sim_world: &ee_sim::World) {
    #[cfg(not(test))]
    {
        crate::rts::world::ffi::checksum_direct(checksum, sim_world);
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
    let node_sample = || playing.and_then(|(m, n)| m.node_sample_id(n));
    let node_looping = || playing.and_then(|(m, n)| m.node_is_looping(n)).unwrap_or(false);
    let set_parameters = |[v, pan, pitch]: [f32; 3]| {
        if let Some((m, n)) = playing {
            let _ = m.node_set_parameters(n, v, pan, pitch);
        }
    };
    let graphic = crate::preload_media::graphic(go, sim_world);
    let Some(graphic) = graphic.filter(|graphic| anim < graphic.sounds[0].len()) else { return result };
    let sound =
        |index: usize| ee_sim::world::unit_class_fields::SoundObjectHandle::from_raw(graphic.sounds[index][anim]);
    let (first, first_frame) = (sound(0), graphic.fields.mSound1Frames[anim]);
    let (second, second_frame) = (sound(1), graphic.fields.mSound2Frames[anim]);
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
    unit: impl UnitHandleKey,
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
    unit: impl UnitHandleKey,
    sim_world: &mut ee_sim::World,
) {
    let unit = unit.key();
    let mut at = *location;
    let graphic = if unit.is_none() {
        let graphic = session.graphic_effects.id(EFFECT_CLICK_NO_UNIT as u32);
        at.z = super::map::terrain_in(sim_world).mesh_z(at.x, at.y);
        graphic
    } else {
        let graphic = session.graphic_effects.id(EFFECT_CLICK_UNIT as u32);
        let target = if crate::gamecpp::gameops_direct::has_tile_node(unit, sim_world) {
            crate::gamecpp::records::complex_unit(unit, sim_world)
        } else {
            unit
        };
        at = crate::gamecpp::gameops_direct::unit_position(target, sim_world);
        graphic
    };
    let made = super::fx_world::create(
        graphic,
        super::fx_world::EffectSite::UnitToPoint { unit, at, goal_index: 0 },
        sim_world,
    );
    let local = crate::gamecpp::map::local(sim_world);
    let id = super::records::player_rts(local, sim_world).mPlayerID;
    if let Some(handle) = made {
        super::fx_world::set_local(handle, id as i32, sim_world);
    }
}

/// `EEGetFirstSelectedUnit`: the local player's first selected unit; None when nothing is selected.
pub fn first_selected_unit(
    _owner: &dyn ee_sim::world::game_hooks::GameWorld,
    sim_world: &ee_sim::World,
) -> Option<ee_sim::ids::UnitHandle> {
    let player = crate::gamecpp::map::local(sim_world);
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
    (key, position): (Option<ee_sim::ids::TileHandle>, Option<T>),
    closest: impl FnOnce() -> (Option<ee_sim::ids::TileHandle>, T),
) -> GroundPick<'_, T> {
    if let Some((position, tile)) = position.zip(world.tile_by_handle(key)) {
        return GroundPick { hit: true, position, tile: Some(tile) };
    }
    let (key, position) = closest();
    GroundPick { hit: false, position, tile: world.tile_by_handle(key) }
}

pub(crate) fn point_tile_xy(screen: Ge2DPoint, water: bool, world: &ee_sim::World) -> GroundPick<'_, [i32; 2]> {
    point_tile_xy_on(super::map::map_in(world), screen, water, world)
}

pub(super) fn point_tile_xy_on(
    map: Option<ee_sim::ids::MapHandle>,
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
    map: Option<ee_sim::ids::MapHandle>,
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
        if super::net::global().client.is_some_and(|client| client.is_connected()) {
            if super::session_objs::with_current_client(|t| t.mIsServerLost) {
                let me = sim_world.world_record.mCurrentPlayer;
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
        let pick = resolve_ground_pick(&world, (ee_sim::ids::TileHandle::from_u64(key), Some([2, 4])), || {
            panic!("unexpected fallback")
        });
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
        let pick =
            resolve_ground_pick(&world, (None, Some([-1, 0])), || (ee_sim::ids::TileHandle::from_u64(key), [0, 0]));
        assert!(!pick.hit);
        assert_eq!(pick.position, [0, 0]);
        assert_eq!(pick.tile.unwrap().height(), 3.0);

        let empty = resolve_ground_pick(&world, (None, None), || (None, [3, 5]));
        assert!(!empty.hit);
        assert!(empty.tile.is_none());
        assert_eq!(empty.position, [3, 5]);
    }

    #[test]
    fn the_report() {
        assert_eq!(checksum_verdict(true, true), b" (checksum OK)");
        assert_eq!(checksum_verdict(false, true), b" (wrong checksum, see error log)");
        assert_eq!(c_string(b"a\0b").as_bytes(), b"a");
    }
}
